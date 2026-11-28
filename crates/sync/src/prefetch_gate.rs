//! 进程级预取并发闸（U16）。
//!
//! 分片/页/ASSET/UPDATE 预取会各自起线程并持有独立 keep-alive 连接；单页最坏
//! 4 个 UPDATE worker + 4 个分片线程 + 2 个 ASSET + 1 个页预取。这里给**在途
//! HTTP 请求**一个进程级上限，避免错误路径 detach 的 worker 或极端页叠加时把
//! 连接/线程/内存推到不可控。
//!
//! 只限制在途请求，不限制 worker 数量；默认 12（覆盖上述最坏形状），可用
//! `MENGHUNOTE_PREFETCH_MAX_IN_FLIGHT` 调整，最小 10（低于它会让 4 worker 的
//! 多分片请求互相等待）。

use std::sync::{Arc, Condvar, Mutex, OnceLock};

const DEFAULT_MAX_IN_FLIGHT: usize = 12;
const MIN_MAX_IN_FLIGHT: usize = 10;
const MAX_MAX_IN_FLIGHT: usize = 32;

/// 一个已获取的在途许可；drop 时归还。
pub(crate) struct PrefetchPermit {
    gate: Arc<PrefetchGate>,
}

impl Drop for PrefetchPermit {
    fn drop(&mut self) {
        let mut active = self
            .gate
            .active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *active = active.saturating_sub(1);
        self.gate.released.notify_one();
    }
}

/// 进程级并发闸。
pub(crate) struct PrefetchGate {
    limit: usize,
    active: Mutex<usize>,
    released: Condvar,
}

impl PrefetchGate {
    fn new(limit: usize) -> Self {
        Self {
            limit: limit.clamp(MIN_MAX_IN_FLIGHT, MAX_MAX_IN_FLIGHT),
            active: Mutex::new(0),
            released: Condvar::new(),
        }
    }

    /// 阻塞获取一个许可；锁内只做计数，不持锁做 IO。
    fn acquire(self: &Arc<Self>) -> PrefetchPermit {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while *active >= self.limit {
            active = self
                .released
                .wait(active)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        *active += 1;
        PrefetchPermit {
            gate: Arc::clone(self),
        }
    }

    #[cfg(test)]
    fn try_acquire(self: &Arc<Self>) -> Option<PrefetchPermit> {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *active >= self.limit {
            return None;
        }
        *active += 1;
        Some(PrefetchPermit {
            gate: Arc::clone(self),
        })
    }
}

fn global_gate() -> &'static Arc<PrefetchGate> {
    static GATE: OnceLock<Arc<PrefetchGate>> = OnceLock::new();
    GATE.get_or_init(|| {
        let limit = std::env::var("MENGHUNOTE_PREFETCH_MAX_IN_FLIGHT")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(DEFAULT_MAX_IN_FLIGHT);
        Arc::new(PrefetchGate::new(limit))
    })
}

/// 获取一个进程级预取许可；必须持有到该线程的请求结束。
pub(crate) fn acquire() -> PrefetchPermit {
    global_gate().acquire()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permit_is_released_on_drop() {
        let gate = Arc::new(PrefetchGate::new(10));
        let first = gate.try_acquire().expect("首个许可");
        assert!(gate.try_acquire().is_some(), "限额 10 应允许第二个");
        drop(first);
        // 释放后可继续获取；不依赖 sleep。
        for _ in 0..20 {
            drop(gate.try_acquire().expect("释放后仍可获取"));
        }
    }

    #[test]
    fn limit_is_clamped_to_safe_range() {
        assert_eq!(PrefetchGate::new(0).limit, MIN_MAX_IN_FLIGHT);
        assert_eq!(PrefetchGate::new(usize::MAX).limit, MAX_MAX_IN_FLIGHT);
    }
}
