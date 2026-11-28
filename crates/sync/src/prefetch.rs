//! 只读分片并发预取（ADR 0029）。
//!
//! 只并行 **GET 分片**；验签/解密/落库/控制链全部保持串行，因此不改变任何持久化
//! 或冲突语义。只有具体 [`HttpRelayClient`] 能提供并发 fork（共享已刷新的 bearer
//! token）；测试 fake / 其它实现自动回退串行。并发度上限 4，避免打爆 relay 的
//! 入口限流；**峰值内存仍是 O(part_count)**（所有分片都要留给后续串行验签/解密），
//! 4 只是同时在途的请求数。大对象流式化时需同时改这里与 `fetch_object_inner`。

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use menghunote_sync_proto::ObjectType;

use crate::http_relay::{HttpRelayClient, SystemClock};
use crate::http_transport::StdTcpTransport;
use crate::relay::RelayClient;
use crate::{trace, ObjectId, SyncError};

const MAX_WORKERS: usize = 4;

/// 取 `[0, part_count)` 全部分片（串行或并发，返回顺序与分片号一致）。
pub(crate) fn fetch_parts<C: RelayClient + ?Sized>(
    client: &mut C,
    object_id: &ObjectId,
    part_count: u32,
    object_type: ObjectType,
) -> Result<Vec<Vec<u8>>, SyncError> {
    fetch_range(client, object_id, 0, part_count, object_type)
}

/// 取 `[start, end)` 分片（用于已单独读过第 0 片的自描述对象）。
pub(crate) fn fetch_range<C: RelayClient + ?Sized>(
    client: &mut C,
    object_id: &ObjectId,
    start: u32,
    end: u32,
    object_type: ObjectType,
) -> Result<Vec<Vec<u8>>, SyncError> {
    if start >= end {
        return Ok(Vec::new());
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .min(MAX_WORKERS)
        .min(usize::try_from(end - start).unwrap_or(usize::MAX));
    if workers <= 1 {
        return fetch_serial(client, object_id, start, end, object_type);
    }
    let http = client
        .as_prefetch_client()
        .and_then(|any| any.downcast_mut::<HttpRelayClient<StdTcpTransport, SystemClock>>());
    let Some(http) = http else {
        return fetch_serial(client, object_id, start, end, object_type);
    };
    let forks = http.forks_for_prefetch(workers)?;
    fetch_parallel(forks, object_id, start, end, object_type)
}

fn fetch_serial<C: RelayClient + ?Sized>(
    client: &mut C,
    object_id: &ObjectId,
    start: u32,
    end: u32,
    object_type: ObjectType,
) -> Result<Vec<Vec<u8>>, SyncError> {
    let mut out = Vec::with_capacity(usize::try_from(end - start).unwrap_or(0));
    for index in start..end {
        let started = Instant::now();
        match client.part(object_id, index) {
            Ok(bytes) => {
                trace::info(
                    "prefetch",
                    format!(
                        "{object_type:?} 分片 {index} {}B（串行 {:.1}ms）",
                        bytes.len(),
                        started.elapsed().as_secs_f64() * 1000.0
                    ),
                );
                out.push(bytes);
            }
            Err(error) => {
                trace::error(
                    "prefetch",
                    format!("{object_type:?} 分片 {index} 下载失败：{error}"),
                );
                return Err(error);
            }
        }
    }
    Ok(out)
}

fn fetch_parallel(
    forks: Vec<HttpRelayClient<StdTcpTransport, SystemClock>>,
    object_id: &ObjectId,
    start: u32,
    end: u32,
    object_type: ObjectType,
) -> Result<Vec<Vec<u8>>, SyncError> {
    let total = usize::try_from(end - start).unwrap_or(0);
    let next = AtomicU32::new(start);
    let results: Mutex<Vec<Option<Vec<u8>>>> = Mutex::new(vec![None; total]);
    let error: Mutex<Option<SyncError>> = Mutex::new(None);
    let aborted = AtomicBool::new(false);
    let object_hex = crate::ids::hex_of(object_id);

    std::thread::scope(|scope| {
        for mut fork in forks {
            let next = &next;
            let results = &results;
            let error = &error;
            let aborted = &aborted;
            let object_hex = &object_hex;
            scope.spawn(move || loop {
                if aborted.load(Ordering::Relaxed) {
                    break;
                }
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= end {
                    break;
                }
                let started = Instant::now();
                match fork.part(object_id, index) {
                    Ok(bytes) => {
                        trace::info(
                            "prefetch",
                            format!(
                                "{object_type:?} 分片 {index} {}B（并发 {:.1}ms，object={}）",
                                bytes.len(),
                                started.elapsed().as_secs_f64() * 1000.0,
                                &object_hex[..16]
                            ),
                        );
                        let slot = usize::try_from(index - start).unwrap_or(0);
                        results.lock().expect("prefetch result lock")[slot] = Some(bytes);
                    }
                    Err(failure) => {
                        trace::error(
                            "prefetch",
                            format!(
                                "{object_type:?} 分片 {index} 下载失败（object={}）：{failure}",
                                &object_hex[..16]
                            ),
                        );
                        // 保留首个失败原因；其余 worker 只看到 aborted 标志退出。
                        let mut guard = error.lock().expect("prefetch error lock");
                        if guard.is_none() {
                            *guard = Some(failure);
                        }
                        drop(guard);
                        aborted.store(true, Ordering::Release);
                        break;
                    }
                }
            });
        }
    });

    if let Some(failure) = error.into_inner().expect("prefetch error lock") {
        return Err(failure);
    }
    let mut out = Vec::with_capacity(total);
    for slot in results.into_inner().expect("prefetch result lock") {
        out.push(slot.ok_or(SyncError::Object("并发预取缺片（worker 提前退出）"))?);
    }
    Ok(out)
}
