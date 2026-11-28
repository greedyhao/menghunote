//! 同步日志覆盖层的纯状态（打开时的快照 + 等级筛选 + 复制文本）。
//!
//! 数据源是 `menghunote_sync::trace` 的进程内环形缓冲（最近 256 条、脱敏）。
//! 这里只做投影，不产生/清理轨迹，也不读盘。

use std::fmt;

use menghunote_sync::trace::{self, Level, TraceEvent};

/// 日志等级筛选。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncLogFilter {
    All,
    Info,
    Warn,
    Error,
}

impl SyncLogFilter {
    /// 固定顺序（渲染/键盘遍历用）。
    pub(crate) const ALL: [Self; 4] = [Self::All, Self::Info, Self::Warn, Self::Error];

    pub(crate) const fn matches(self, level: Level) -> bool {
        match self {
            Self::All => true,
            Self::Info => matches!(level, Level::Info),
            Self::Warn => matches!(level, Level::Warn),
            Self::Error => matches!(level, Level::Error),
        }
    }

    /// 稳定的 selector 短名（`sync-log-filter-<key>`）。
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

/// 打开中的同步日志覆盖层状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SyncLogState {
    /// 打开/刷新时的轨迹快照（旧 → 新）。
    pub(crate) events: Vec<TraceEvent>,
    pub(crate) filter: SyncLogFilter,
    /// 操作提示（「已复制」/复制失败）。
    pub(crate) notice: Option<String>,
}

impl SyncLogState {
    /// 捕获当前轨迹快照（默认「全部」筛选）。
    pub(crate) fn capture() -> Self {
        Self {
            events: trace::snapshot(),
            filter: SyncLogFilter::All,
            notice: None,
        }
    }

    /// 用当前轨迹刷新（保留筛选/提示）。
    pub(crate) fn refresh(&mut self) {
        self.events = trace::snapshot();
    }

    /// 当前筛选下的事件（渲染顺序：旧 → 新）。
    pub(crate) fn filtered(&self) -> impl Iterator<Item = &TraceEvent> {
        let filter = self.filter;
        self.events
            .iter()
            .filter(move |event| filter.matches(event.level))
    }

    /// 当前筛选下有多少条（空态判断/计数文案）。
    pub(crate) fn filtered_len(&self) -> usize {
        self.filtered().count()
    }

    /// 「复制全部」的纯文本：一行一条，`[sync] +12.345s INFO http: …`。
    pub(crate) fn copy_text(&self) -> String {
        let mut text = String::new();
        for event in self.filtered() {
            text.push_str("[sync] ");
            text.push_str(&format_event(event));
            text.push('\n');
        }
        text
    }
}

/// `+12.345s INFO http: message`（复制与行内文本共用同一形状）。
pub(crate) fn format_event(event: &TraceEvent) -> String {
    format!(
        "+{:.3}s {:<5} {}: {}",
        event.at.as_secs_f64(),
        level_label(event.level),
        event.scope,
        event.message
    )
}

/// 稳定英文标签（与 trace/stderr 输出一致，不随界面语言变化）。
pub(crate) const fn level_label(level: Level) -> &'static str {
    level.label()
}

impl fmt::Display for SyncLogFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn event(at_ms: u64, level: Level, message: &str) -> TraceEvent {
        TraceEvent {
            at: Duration::from_millis(at_ms),
            level,
            scope: "http",
            message: message.to_owned(),
        }
    }

    #[test]
    fn filters_select_only_requested_levels() {
        let state = SyncLogState {
            events: vec![
                event(1, Level::Info, "i"),
                event(2, Level::Warn, "w"),
                event(3, Level::Error, "e"),
            ],
            filter: SyncLogFilter::All,
            notice: None,
        };
        assert_eq!(state.filtered_len(), 3);
        for (filter, expected) in [
            (SyncLogFilter::Info, 1),
            (SyncLogFilter::Warn, 1),
            (SyncLogFilter::Error, 1),
        ] {
            let mut filtered = state.clone();
            filtered.filter = filter;
            assert_eq!(filtered.filtered_len(), expected, "{filter}");
        }
    }

    #[test]
    fn copy_text_only_includes_filtered_rows_and_redacts_scope_shape() {
        let state = SyncLogState {
            events: vec![event(1, Level::Info, "i"), event(1234, Level::Error, "e")],
            filter: SyncLogFilter::Error,
            notice: None,
        };
        assert_eq!(
            state.copy_text(),
            "[sync] +1.234s ERROR http: e\n",
            "复制必须只含当前筛选、且与 stderr 的脱敏形状一致"
        );
    }

    #[test]
    fn format_is_fixed_width_and_uses_relative_seconds() {
        let line = format_event(&event(5, Level::Warn, "x"));
        assert_eq!(line, "+0.005s WARN  http: x");
        assert!(level_label(Level::Info) == "INFO");
    }

    #[test]
    fn filter_keys_are_unique_and_stable() {
        let mut seen = std::collections::HashSet::new();
        for filter in SyncLogFilter::ALL {
            assert!(seen.insert(filter.key()), "{} 重复", filter.key());
        }
        assert!(SyncLogFilter::All.matches(Level::Info));
        assert!(!SyncLogFilter::Error.matches(Level::Warn));
    }
}
