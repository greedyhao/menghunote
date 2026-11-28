//! 只读并发预取（ADR 0029）：分片级 + 页级。
//!
//! 分片路径只并行 **GET 分片**；验签/解密/落库/控制链全部保持串行，因此不改变任何持久化
//! 或冲突语义。只有具体 [`HttpRelayClient`] 能提供并发 fork（共享已刷新的 bearer
//! token）；测试 fake / 其它实现自动回退串行。并发度上限 4，避免打爆 relay 的
//! 入口限流；**峰值内存仍是 O(part_count)**（所有分片都要留给后续串行验签/解密），
//! 4 只是同时在途的请求数。大对象流式化时需同时改这里与 `fetch_object_inner`。

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

use menghunote_sync_proto::ObjectType;

use crate::http_relay::{HttpRelayClient, SystemClock};
use crate::http_transport::StdTcpTransport;
use crate::prefetch_gate::acquire;
use crate::relay::{RelayClient, RelayLogPage};
use crate::upload::{fetch_verified_asset_data_with_cancel, AssetExpectation, VerifiedAssetFacts};
use crate::{trace, ObjectId, SyncError};
use menghunote_sync_proto::records::ObjectCommit;
use menghunote_sync_proto::VaultId;

const MAX_WORKERS: usize = 4;

/// 跨对象 ASSET 预取结果（已验签/解密，等待落库）。
pub(crate) type AssetPrefetchResult = Result<(VerifiedAssetFacts, Vec<u8>), SyncError>;
/// 跨对象 ASSET 预取线程句柄。
pub(crate) type AssetPrefetchHandle = std::thread::JoinHandle<AssetPrefetchResult>;

/// 在独立线程里预取**一个完整 ASSET**（跨对象预取，ADR 0029 后续）。
///
/// 只返回已经通过所有分片 AEAD/上下文校验的 `(facts, plaintext)`；调用方仍需按
/// 自己的 durable 记录路径写入。仅具体 `HttpRelayClient` 能 fork，其它实现回退串行。
pub(crate) fn spawn_asset_prefetch<C: RelayClient + ?Sized>(
    client: &mut C,
    root: Arc<crate::keys::RootSecretV1>,
    vault_id: VaultId,
    max_total_len: u64,
    commit: ObjectCommit,
    cancel: Arc<AtomicBool>,
) -> Option<AssetPrefetchHandle> {
    let http = client
        .as_prefetch_client()
        .and_then(|any| any.downcast_mut::<HttpRelayClient<StdTcpTransport, SystemClock>>())?;
    let mut forks = http.forks_for_prefetch(1).ok()?;
    let mut fork = forks.pop()?;
    Some(std::thread::spawn(move || {
        if cancel.load(Ordering::Relaxed) {
            return Err(SyncError::Transport("跨对象预取已取消"));
        }
        let object_id = commit.object_id;
        let expected = AssetExpectation {
            object_id: &object_id,
            object_type: commit.object_type,
            generation: commit.generation,
            message_id: Some(commit.message_id),
            sender_seq: commit.sender_seq,
            part_count: commit.part_count,
            total_len: commit.total_len,
            object_digest: &commit.object_digest,
            key_epoch: commit.key_epoch,
        };
        fetch_verified_asset_data_with_cancel(
            &mut fork,
            root.as_ref(),
            vault_id,
            max_total_len,
            &expected,
            Some(cancel.as_ref()),
        )
    }))
}

/// UPDATE 预取的固定 worker 池：每个 worker 持一条独立 keep-alive 连接。
///
/// 关键点：**不是每个对象新建 TLS**。99 条单分片 UPDATE 若每条都 fork 一次，会产生
/// 99 次握手（每条约 110ms）；4 个长驻 worker 复用 4 条连接，握手降到 4 次。
pub(crate) struct UpdatePrefetchPool {
    jobs: std::sync::mpsc::Sender<UpdatePrefetchJob>,
    receivers:
        std::collections::HashMap<ObjectId, (std::sync::mpsc::Receiver<UpdatePrefetchResult>, u64)>,
    workers: Vec<std::thread::JoinHandle<()>>,
    in_flight: usize,
}

struct UpdatePrefetchJob {
    object_id: ObjectId,
    part_count: u32,
    response: std::sync::mpsc::Sender<UpdatePrefetchResult>,
}

pub(crate) type UpdatePrefetchResult = Result<Vec<Vec<u8>>, SyncError>;

impl UpdatePrefetchPool {
    /// 已排队/在途、但主线程尚未取走的对象数。
    pub(crate) fn in_flight(&self) -> usize {
        self.in_flight
    }

    /// 入队一个对象；池已关闭/worker 全退出时返回 `false`，调用方回退串行。
    pub(crate) fn queue(
        &mut self,
        object_id: ObjectId,
        part_count: u32,
        declared_len: u64,
    ) -> bool {
        // 防御重复 object_id：已有 receiver 时直接视为成功，不重复入队、不增 in_flight。
        if self.receivers.contains_key(&object_id) {
            return true;
        }
        let (response, receiver) = std::sync::mpsc::channel();
        let job = UpdatePrefetchJob {
            object_id,
            part_count,
            response,
        };
        if self.jobs.send(job).is_err() {
            return false;
        }
        self.receivers.insert(object_id, (receiver, declared_len));
        self.in_flight = self.in_flight.saturating_add(1);
        true
    }

    /// 阻塞等待指定对象；worker 异常退出（发送端关闭）按 Transport 错误回退。
    pub(crate) fn take(&mut self, object_id: &ObjectId) -> Option<(UpdatePrefetchResult, u64)> {
        let (receiver, declared_len) = self.receivers.remove(object_id)?;
        self.in_flight = self.in_flight.saturating_sub(1);
        let result = receiver
            .recv()
            .unwrap_or_else(|_| Err(SyncError::Transport("UPDATE 预取 worker 未返回结果")));
        Some((result, declared_len))
    }

    /// 正常页结束：关闭队列并等 worker 退出（复用连接池随 fork 一起释放）。
    pub(crate) fn shutdown(mut self) {
        drop(self.jobs);
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

/// 创建 UPDATE 预取 worker 池；每个 worker 一条独立连接，跨对象复用。
///
/// 只有具体 `HttpRelayClient` 能 fork，fake / 其它实现返回 `None`，调用方串行。
pub(crate) fn spawn_update_prefetch_pool<C: RelayClient + ?Sized>(
    client: &mut C,
    workers: usize,
    cancel: Arc<AtomicBool>,
) -> Option<UpdatePrefetchPool> {
    let http = client
        .as_prefetch_client()
        .and_then(|any| any.downcast_mut::<HttpRelayClient<StdTcpTransport, SystemClock>>())?;
    let forks = http.forks_for_prefetch(workers).ok()?;
    if forks.is_empty() {
        return None;
    }
    let (jobs_tx, jobs_rx) = std::sync::mpsc::channel::<UpdatePrefetchJob>();
    let jobs_rx = Arc::new(Mutex::new(jobs_rx));
    let mut handles = Vec::with_capacity(forks.len());
    for mut fork in forks {
        let jobs_rx = Arc::clone(&jobs_rx);
        let cancel = Arc::clone(&cancel);
        handles.push(std::thread::spawn(move || loop {
            let job = {
                let rx = jobs_rx.lock().expect("UPDATE 预取队列");
                rx.recv()
            };
            let Ok(job) = job else { break };
            if cancel.load(Ordering::Relaxed) {
                let _ = job
                    .response
                    .send(Err(SyncError::Transport("跨对象 UPDATE 预取已取消")));
                continue;
            }
            let result = fetch_parts(
                &mut fork,
                &job.object_id,
                job.part_count,
                ObjectType::Update,
                Some(cancel.as_ref()),
            );
            // 主线程错误路径可能已丢弃 receiver；丢弃结果即可，不 panic。
            let _ = job.response.send(result);
        }));
    }
    Some(UpdatePrefetchPool {
        jobs: jobs_tx,
        receivers: std::collections::HashMap::new(),
        workers: handles,
        in_flight: 0,
    })
}

/// 在独立线程里预取**下一页日志**（页级预取，ADR 0029 后续）。
///
/// 只有具体 `HttpRelayClient` 能提供只读 fork；fake / 其它实现返回 `None`，调用方
/// 回退串行。失败的预取由调用方丢弃并重新用根 client 拉页（token 可能已刷新）。
pub(crate) fn spawn_page_prefetch<C: RelayClient + ?Sized>(
    client: &mut C,
    cursor: String,
    limit: u32,
) -> Option<std::thread::JoinHandle<Result<RelayLogPage, SyncError>>> {
    let http = client
        .as_prefetch_client()
        .and_then(|any| any.downcast_mut::<HttpRelayClient<StdTcpTransport, SystemClock>>())?;
    let mut forks = http.forks_for_prefetch(1).ok()?;
    let mut fork = forks.pop()?;
    Some(std::thread::spawn(move || {
        let _permit = acquire();
        fork.log(Some(&cursor), limit)
    }))
}

/// 取 `[0, part_count)` 全部分片（串行或并发，返回顺序与分片号一致）。
pub(crate) fn fetch_parts<C: RelayClient + ?Sized>(
    client: &mut C,
    object_id: &ObjectId,
    part_count: u32,
    object_type: ObjectType,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Vec<u8>>, SyncError> {
    fetch_range(client, object_id, 0, part_count, object_type, cancel)
}

/// 取 `[start, end)` 分片（用于已单独读过第 0 片的自描述对象）。
pub(crate) fn fetch_range<C: RelayClient + ?Sized>(
    client: &mut C,
    object_id: &ObjectId,
    start: u32,
    end: u32,
    object_type: ObjectType,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Vec<u8>>, SyncError> {
    if start >= end {
        return Ok(Vec::new());
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .min(MAX_WORKERS)
        .min(usize::try_from(end - start).unwrap_or(usize::MAX));
    if workers <= 1 {
        return fetch_serial(client, object_id, start, end, object_type, cancel);
    }
    let http = client
        .as_prefetch_client()
        .and_then(|any| any.downcast_mut::<HttpRelayClient<StdTcpTransport, SystemClock>>());
    let Some(http) = http else {
        return fetch_serial(client, object_id, start, end, object_type, cancel);
    };
    let forks = http.forks_for_prefetch(workers)?;
    fetch_parallel(forks, object_id, start, end, object_type, cancel)
}

fn fetch_serial<C: RelayClient + ?Sized>(
    client: &mut C,
    object_id: &ObjectId,
    start: u32,
    end: u32,
    object_type: ObjectType,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Vec<u8>>, SyncError> {
    let mut out = Vec::with_capacity(usize::try_from(end - start).unwrap_or(0));
    for index in start..end {
        if cancel.is_some_and(|cancel| cancel.load(Ordering::Relaxed)) {
            return Err(SyncError::Transport("分片预取已取消"));
        }
        let _permit = acquire();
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
    cancel: Option<&AtomicBool>,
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
                if aborted.load(Ordering::Relaxed)
                    || cancel.is_some_and(|cancel| cancel.load(Ordering::Relaxed))
                {
                    break;
                }
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= end {
                    break;
                }
                let _permit = acquire();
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

    finish_parallel(results, error, cancel, total)
}

/// 收口并发预取的结果：真实失败优先；取消导致的缺片必须是 `Transport`，不能误报
/// 成对象损坏。
fn finish_parallel(
    results: Mutex<Vec<Option<Vec<u8>>>>,
    error: Mutex<Option<SyncError>>,
    cancel: Option<&AtomicBool>,
    total: usize,
) -> Result<Vec<Vec<u8>>, SyncError> {
    if let Some(failure) = error.into_inner().expect("prefetch error lock") {
        return Err(failure);
    }
    if cancel.is_some_and(|cancel| cancel.load(Ordering::Relaxed)) {
        return Err(SyncError::Transport("分片预取已取消"));
    }
    let mut out = Vec::with_capacity(total);
    for slot in results.into_inner().expect("prefetch result lock") {
        out.push(slot.ok_or(SyncError::Object("并发预取缺片（worker 提前退出）"))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_parallel_fetch_is_transport_not_object_error() {
        let cancel = AtomicBool::new(true);
        let error = finish_parallel(Mutex::new(vec![None]), Mutex::new(None), Some(&cancel), 1);
        assert!(matches!(error, Err(SyncError::Transport("分片预取已取消"))));
    }

    #[test]
    fn duplicate_update_queue_does_not_leak_in_flight_slot() {
        let (jobs, _jobs_rx) = std::sync::mpsc::channel();
        let mut pool = UpdatePrefetchPool {
            jobs,
            receivers: std::collections::HashMap::new(),
            workers: Vec::new(),
            in_flight: 0,
        };
        let object_id = [0x42; 32];
        assert!(pool.queue(object_id, 1, 16));
        assert_eq!(pool.in_flight(), 1);
        // 异常/恶意 relay 重复同一 object_id：不能覆盖 receiver、不能再占槽位。
        assert!(pool.queue(object_id, 1, 16));
        assert_eq!(pool.in_flight(), 1, "重复 object_id 不得泄漏 in_flight");
    }

    #[test]
    fn real_parallel_error_takes_priority_over_cancellation() {
        let cancel = AtomicBool::new(true);
        let error = finish_parallel(
            Mutex::new(vec![None]),
            Mutex::new(Some(SyncError::HttpStatus(500))),
            Some(&cancel),
            1,
        );
        assert!(matches!(error, Err(SyncError::HttpStatus(500))));
    }
}
