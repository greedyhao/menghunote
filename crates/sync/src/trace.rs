//! 同步诊断轨迹：有界内存环形缓冲 + 失败时一次性 dump。
//!
//! 为什么需要它：真实公网同步失败时，[`SyncError::Transport`](crate::error::SyncError::Transport)
//! 只有一句静态文案（"relay 传输失败：…"），丢失了阶段/耗时/字节/底层 IO 原因，
//! 用户与我们都无法判断是 DNS、连接超时、TLS、还是大响应读超时。本模块把**脱敏**的
//! 阶段性事实记进一个有界 ring buffer：
//!
//! - 正常成功时不打扰（`Info` 只在 `MENGHUNOTE_TRACE_SYNC=1` 时实时打印）；
//! - 失败时由调用方调 [`dump_recent`] 把最近 N 条一次性打到 stderr，用户可直接粘贴；
//! - 记录同时在内存里保留，后续"同步日志" UI 可以复用 [`snapshot`]。
//!
//! ## 纪律
//!
//! - 只记录**公开/无秘密**的事实：阶段、HTTP 方法、路径、耗时、字节数、错误 kind 与
//!   错误文本；**绝不**记录 token、请求体/明文、密钥、恢复码、口令；
//! - 有界：最多 [`CAPACITY`] 条，单条消息截断到 [`MAX_MESSAGE`] 字符；
//! - 线程安全：全局 `Mutex`，中毒时继续用内层数据（日志不能把进程带崩）。

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// 环形缓冲容量（条）。
pub const CAPACITY: usize = 256;

/// 单条消息最大字符数（超出截断并加 `…`）。
pub const MAX_MESSAGE: usize = 512;

/// 诊断等级。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// 阶段/进度类事实（默认只在失败 dump 或显式 verbose 时可见）。
    Info,
    /// 可重试/可疑但未致命（例如单地址连接失败后换下一个）。
    Warn,
    /// 本轮失败原因。
    Error,
}

impl Level {
    /// 稳定短标签（日志用）。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// 一条诊断记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEvent {
    /// 相对轨迹起点的耗时（便于看超时/停顿）。
    pub at: Duration,
    /// 等级。
    pub level: Level,
    /// 作用域（`http` / `pull` / `push` / `asset` / `catchup` …）。
    pub scope: &'static str,
    /// 已脱敏、已截断的消息。
    pub message: String,
}

impl fmt::Display for TraceEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "+{:.3}s {} {}: {}",
            self.at.as_secs_f64(),
            self.level.label(),
            self.scope,
            self.message
        )
    }
}

/// 有界轨迹缓冲（不含全局状态，便于单测）。
#[derive(Debug)]
struct TraceBuffer {
    start: Instant,
    events: VecDeque<TraceEvent>,
    /// 最近一条 `Error`：环形缓冲可能被后续 Info 挤掉，失败诊断仍需稳定拿到它。
    last_error: Option<TraceEvent>,
}

impl TraceBuffer {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            events: VecDeque::with_capacity(CAPACITY),
            last_error: None,
        }
    }

    fn record(&mut self, level: Level, scope: &'static str, message: &str) -> TraceEvent {
        let at = Instant::now().saturating_duration_since(self.start);
        let message = truncate(message);
        let event = TraceEvent {
            at,
            level,
            scope,
            message,
        };
        if self.events.len() == CAPACITY {
            self.events.pop_front();
        }
        if level == Level::Error {
            self.last_error = Some(event.clone());
        }
        self.events.push_back(event.clone());
        event
    }

    fn snapshot(&self) -> Vec<TraceEvent> {
        self.events.iter().cloned().collect()
    }
}

/// 日志用路径：丢掉 query（`/log?after=<cursor>`、`/parts?reservation=<id>` 里的
/// cursor/reservation 是能力型标识，不进日志）。
#[must_use]
pub fn redact_path(path: &str) -> &str {
    path.split('?').next().unwrap_or(path)
}

/// 截断到 [`MAX_MESSAGE`] 个字符（按 `char` 计，不切坏 UTF-8）。
fn truncate(message: &str) -> String {
    if message.chars().count() <= MAX_MESSAGE {
        return message.to_owned();
    }
    let mut out: String = message.chars().take(MAX_MESSAGE).collect();
    out.push('…');
    out
}

fn buffer() -> &'static Mutex<TraceBuffer> {
    static BUFFER: OnceLock<Mutex<TraceBuffer>> = OnceLock::new();
    BUFFER.get_or_init(|| Mutex::new(TraceBuffer::new()))
}

/// 实时打印全部等级（`MENGHUNOTE_TRACE_SYNC=1`；未设置时只实时打印 warn/error）。
fn verbose() -> bool {
    static VERBOSE: OnceLock<bool> = OnceLock::new();
    *VERBOSE.get_or_init(|| {
        std::env::var("MENGHUNOTE_TRACE_SYNC")
            .ok()
            .is_some_and(|value| parse_verbose(&value))
    })
}

/// `MENGHUNOTE_TRACE_SYNC` 的真值解析：空/`0`/`false`/`no`/`off`（大小写不敏感）
/// 都视为关闭；其它非空值开启。旧实现只看变量是否存在，`=0` 也会实时打印。
fn parse_verbose(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "false" | "no" | "off"
    )
}

/// 记录一条轨迹；`Info` 在非 verbose 下只入缓冲、不实时打印。
pub fn record(level: Level, scope: &'static str, message: impl AsRef<str>) {
    let printed = {
        let mut guard = buffer()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.record(level, scope, message.as_ref())
    };
    let live = level != Level::Info || verbose();
    if live {
        eprintln!("[sync] {printed}");
    }
}

/// `Info`：阶段/进度事实。
pub fn info(scope: &'static str, message: impl AsRef<str>) {
    record(Level::Info, scope, message);
}

/// `Warn`：可疑但已降级处理（例如单个地址连接失败后改试下一个）。
pub fn warn(scope: &'static str, message: impl AsRef<str>) {
    record(Level::Warn, scope, message);
}

/// `Error`：本轮失败原因。
pub fn error(scope: &'static str, message: impl AsRef<str>) {
    record(Level::Error, scope, message);
}

/// 最近 `limit` 条轨迹（旧 → 新；`limit=0` 等价 `CAPACITY`）。
#[must_use]
pub fn snapshot_tail(limit: usize) -> Vec<TraceEvent> {
    let guard = buffer()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let events = guard.snapshot();
    let take = if limit == 0 { CAPACITY } else { limit };
    let skip = events.len().saturating_sub(take);
    events.into_iter().skip(skip).collect()
}

/// 最近一条 `Error`（不会被后续 Info 挤掉；失败诊断/测试用）。
#[must_use]
pub fn last_error() -> Option<TraceEvent> {
    buffer()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .last_error
        .clone()
}

/// 完整快照（最多 [`CAPACITY`] 条；给"同步日志" UI/测试用）。
#[must_use]
pub fn snapshot() -> Vec<TraceEvent> {
    buffer()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot()
}

/// 失败诊断的最小输出间隔：自动同步退避重试时避免每 5s 刷一遍。
const DUMP_MIN_INTERVAL: Duration = Duration::from_secs(30);

/// 失败时打印最近 `limit` 条轨迹到 stderr（30s 内重复调用只提示一次）。
///
/// 不改变任何状态；节流只影响**打印**，缓冲始终记录。
pub fn dump_recent(limit: usize) {
    static LAST_DUMP: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    let last_dump = LAST_DUMP.get_or_init(|| Mutex::new(None));
    {
        let mut last = last_dump
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(previous) = *last {
            if previous.elapsed() < DUMP_MIN_INTERVAL {
                eprintln!(
                    "[sync] （30s 内已输出过失败诊断，本次省略；MENGHUNOTE_TRACE_SYNC=1 可看逐条）"
                );
                return;
            }
        }
        *last = Some(Instant::now());
    }
    let events = snapshot_tail(limit);
    eprintln!(
        "[sync] ---- 失败诊断：最近 {} 条（{}s 前起；脱敏，可整段粘贴）----",
        events.len(),
        events.first().map_or(0.0, |event| event.at.as_secs_f64()),
    );
    for event in &events {
        eprintln!("[sync] {event}");
    }
    eprintln!("[sync] ---- 诊断结束 ----");
}

/// 当前是否开启了逐条实时打印（诊断/测试用）。
#[must_use]
pub fn is_verbose() -> bool {
    verbose()
}

/// 诊断是否为空（测试/UI 空态用）。
#[must_use]
pub fn is_empty() -> bool {
    buffer()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .events
        .is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_is_bounded_and_keeps_newest() {
        let mut buffer = TraceBuffer::new();
        for index in 0..CAPACITY + 10 {
            buffer.record(Level::Info, "test", &format!("event {index}"));
        }
        let events = buffer.snapshot();
        assert_eq!(events.len(), CAPACITY);
        assert_eq!(events.first().map(|e| e.message.as_str()), Some("event 10"));
        assert_eq!(
            events.last().map(|e| e.message.as_str()),
            Some(format!("event {}", CAPACITY + 9).as_str())
        );
    }

    #[test]
    fn verbose_env_accepts_only_truthy_values() {
        for value in ["1", "true", "yes", "on", " TRUE "] {
            assert!(parse_verbose(value), "{value:?} 应开启实时打印");
        }
        for value in ["", "0", "false", "no", "off", " FALSE "] {
            assert!(!parse_verbose(value), "{value:?} 应关闭实时打印");
        }
    }

    #[test]
    fn long_messages_are_truncated_on_char_boundaries() {
        let mut buffer = TraceBuffer::new();
        let message = "中".repeat(MAX_MESSAGE + 10);
        buffer.record(Level::Error, "test", &message);
        let event = &buffer.snapshot()[0];
        assert_eq!(event.message.chars().count(), MAX_MESSAGE + 1);
        assert!(event.message.ends_with('…'));
    }

    #[test]
    fn display_has_stable_shape() {
        let event = TraceEvent {
            at: Duration::from_millis(1234),
            level: Level::Warn,
            scope: "http",
            message: "connect timeout".to_owned(),
        };
        assert_eq!(event.to_string(), "+1.234s WARN http: connect timeout");
    }

    #[test]
    fn snapshot_tail_returns_newest_events() {
        let mut buffer = TraceBuffer::new();
        for index in 0..5 {
            buffer.record(Level::Info, "test", &format!("e{index}"));
        }
        let events: Vec<_> = buffer
            .snapshot()
            .into_iter()
            .skip(5usize.saturating_sub(2))
            .collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].message, "e4");
    }
}
