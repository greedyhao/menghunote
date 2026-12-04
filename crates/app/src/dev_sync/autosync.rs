//! **自动同步接线**（ADR 0012 S3）：把 S1 的纯调度器、S2a/S2b 的两阶段流程与状态 UX
//! 组合成宿主可直接使用的形态。
//!
//! ## 分工（硬边界）
//!
//! | 谁 | 负责 |
//! | --- | --- |
//! | [`Scheduler`]（S1） | **只**回答"现在该不该启动一次自动同步"（合并 pending/退避/最小间隔） |
//! | 本模块 | 时刻表（启动合并、失焦降频、跨操作续批）、失败分类、常驻状态投影 |
//! | `AppShell` | 真正派发/推进两阶段状态机、持闸、IME 等待与 defer、窗口生命周期 |
//!
//! 本模块**不碰** GPUI、不碰网络、不碰库：`Backlog`（待发送/待应用计数）由宿主用
//! [`durable_backlog`] 从 SQLite 读出后喂进来，时钟经 [`OperationClock`] 注入
//! （测试用手动时钟，生产用 [`super::service::SystemOperationClock`]）。
//!
//! ## 与 ADR 0012「调度」的对应
//!
//! - 启动（进入 Main / 重启后检测到 durable 待办）合并一次：[`AutoSync::prime_startup`]；
//! - 本地编辑 `DurableAck` 尾缘 2s：[`AutoSync::on_local_durable`]（远端 adopt 不触发）；
//! - 周期 45s、失焦 60s：[`AutoSync::on_activation`]；
//! - 自动启动间隔 ≥5s、失败退避 5/10/20/40…300s + 可注入 jitter：由 [`Scheduler`] 保证；
//! - 自动请求遇到 Held/单操作：宿主先 `set_host_busy(true)` 跳过，或派发被拒时
//!   [`AutoSync::on_busy`]（合并成一条"稍后重试"）；
//! - 跨操作公平续批：[`AutoSync::finish_round`] 用**真实剩余**（durable inbox）与
//!   "本轮是否有进展"决定继续还是暂停这一轮（[`StatusState::NoProgress`]）。
//!
//! ## 状态 UX（不打扰）
//!
//! [`SyncStatus`] 是**纯投影**：`line()` 给常驻状态行（`sync-status`），`error_line()`
//! 只在"需要处理 / 交付失败仍冻结"时给出（`sync-status-error`）。每轮成功不弹 toast、
//! 不抢焦点；"已接收"与"已应用"分别用 `inbox`（待应用）与 `deferred` 如实显示。

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::scheduler::{
    Decision, Finished, LocalEditAck, Scheduler, SchedulerConfig, SkipReason, Trigger,
    DEFAULT_PERIOD,
};
use super::service::OperationClock;

/// 失焦后的周期（ADR 0012：可降到 60s）。
pub const UNFOCUSED_PERIOD: Duration = Duration::from_secs(60);
/// NeedGate 之后等"输入法自然结束/空闲"的上限。
///
/// 拿不到空闲就 **defer**：不强制结束组合、释放单操作槽，稍后再试（持闸只覆盖
/// integrate+adopt，网络阶段本来就不冻结输入）。
pub const GATE_IDLE_DEFER: Duration = Duration::from_secs(2);
/// 自动请求遇到 Held/单操作在途时的重试延迟（不抢占已开始的事务）。
pub const BUSY_RETRY_DELAY: Duration = Duration::from_secs(1);
/// 跨操作续批的合并延迟（真正的最小启动间隔由 [`Scheduler`] 的 5s 保证）。
pub const CONTINUATION_DELAY: Duration = Duration::from_secs(1);
/// 待发送/待应用计数的刷新节流（避免每 40ms 查一次 SQLite）。
pub const STATUS_REFRESH: Duration = Duration::from_secs(1);

/// 一轮同步是谁发起的（手动/自动共用同一条单操作槽与两阶段状态机）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpOrigin {
    /// 用户点「同步」/「发布基线」（或测试显式调用）。
    Manual,
    /// 调度器自动发起。
    Auto,
}

impl OpOrigin {
    /// 是否自动发起。
    #[must_use]
    pub const fn is_auto(self) -> bool {
        matches!(self, Self::Auto)
    }
}

/// durable 待办计数（宿主从 SQLite 读出后喂进来）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Backlog {
    /// `sync_outbox` 里 `pending` + `encrypted` 的行数（待发送）。
    pub outbox: u64,
    /// `sync_inbox` 里已验证、落在 durable 连续前缀内、尚未集成的行数（已接收·待应用）。
    pub inbox: u64,
    /// **已知远端**还没拉下来的事件数（`confirmed_highwater - received_seq`）。
    ///
    /// 与 `inbox` 不同：这些事件**还没到本地**（不是"已接收·待应用"）。它只在
    /// 上一轮 pull 命中页上限（`MAX_PULL_PAGES` = 8 页）后才可能 > 0——一轮只拉
    /// 一页会把大差异切碎，用户必须反复点「同步」。收尾时用它决定"立刻续批"
    /// （手动/自动都续），直到本地游标追平已知远端头。
    pub remote_pending: u64,
}

impl Backlog {
    /// 是否还有任何已知待办（启动/聚焦探测的判据）。
    ///
    /// 包含"已知远端落后"：上一轮 pull 命中页上限时，重启/重新聚焦也应该继续追平，
    /// 不能只等 45s 周期。
    #[must_use]
    pub const fn has_work(self) -> bool {
        self.outbox > 0 || self.inbox > 0 || self.remote_pending > 0
    }
}

/// 从库读出 durable 待办计数（只读；失败按 0 处理，不阻塞 UI）。
///
/// 为什么不用 `pending_encryption/pending_send`：它们带 `limit`，拿不到总数；
/// 状态行要的是**真实**的"待发送 N"。
#[must_use]
pub fn durable_backlog(vault: &menghunote_storage::Vault) -> Backlog {
    let outbox = vault
        .query(
            "SELECT COUNT(*) FROM sync_outbox WHERE state IN ('pending','encrypted')",
            &[],
        )
        .ok()
        .and_then(|rows| {
            rows.first().and_then(|row| match row.first() {
                Some(menghunote_storage::Value::Integer(value)) => {
                    Some(u64::try_from(*value).unwrap_or(0))
                }
                _ => None,
            })
        })
        .unwrap_or(0);
    let inbox = menghunote_storage::count_inbox_ready(vault).unwrap_or(0);
    // 已知远端头 - 本地已接收前缀：> 0 表示上一轮 pull 没追平（页上限/中断）。
    // 读失败按 0 处理：宁可少续一批，也不能因为诊断读失败卡住调度。
    let remote_pending = menghunote_storage::sync_cursor_state(vault)
        .ok()
        .and_then(|cursor| {
            cursor
                .confirmed_highwater
                .map(|highwater| highwater.saturating_sub(cursor.received_seq))
        })
        .unwrap_or(0);
    Backlog {
        outbox,
        inbox,
        remote_pending,
    }
}

/// 安全暂停的**脱敏类别**（ADR 0013 §4：状态栏只显示类别，不显示秘密/原始响应）。
///
/// 这些错误都表示"本地信任事实与 relay 不一致/不可证明"，**不是**网络抖动：
/// 自动重试与重新连接不会让它们变好，必须人工核对指纹/配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityCategory {
    /// 缺少可证明的信任锚（无 pin/下界不足/身份缺锚）。
    NeedsTrust,
    /// durable pin 损坏/版本未知/vault 绑定不符。
    PinCorrupt,
    /// 控制链内容不一致（换 genesis/重写链/同 rev 换 hash）。
    Equivocation,
    /// 控制链回退（新 head rev 低于已提交 pin）。
    ControlRollback,
    /// relay 实例与本地 pin 不一致（疑似换实例）。
    InstanceMismatch,
    /// TLS 校验失败（证书链/主机名/有效期/信任根）。
    Tls,
    /// 传输安全策略拒绝（明文/跨 origin/HTTPS 降级等确定性拒绝）。
    TransportPolicy,
}

impl SecurityCategory {
    /// 状态栏/设置页中文短标签（脱敏；不含原始错误细节）。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NeedsTrust => "需要建立信任（NeedsTrust）",
            Self::PinCorrupt => "控制 pin 损坏（PinCorrupt）",
            Self::Equivocation => "控制链不一致（Equivocation）",
            Self::ControlRollback => "控制链回退（ControlRollback）",
            Self::InstanceMismatch => "relay 实例不一致（InstanceMismatch）",
            Self::Tls => "TLS 校验失败",
            Self::TransportPolicy => "传输安全策略拒绝",
        }
    }

    /// 稳定英文短名（日志/测试断言用）。
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NeedsTrust => "needs_trust",
            Self::PinCorrupt => "pin_corrupt",
            Self::Equivocation => "equivocation",
            Self::ControlRollback => "control_rollback",
            Self::InstanceMismatch => "instance_mismatch",
            Self::Tls => "tls",
            Self::TransportPolicy => "transport_policy",
        }
    }

    /// 设置页「安全指纹」旁边的可操作提示（**不提供**自动清 pin/强制信任）。
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::NeedsTrust => {
                "还没有可证明的信任锚：请在「设置 → 安全指纹」核对后按新实例/重新 Join 处理；不会自动信任"
            }
            Self::PinCorrupt => {
                "控制 pin 损坏：停止同步，保留 vault/身份/pin；请人工核对，不自动重建/清 pin"
            }
            Self::Equivocation => {
                "控制链与本地 pin 不一致：停止同步并保留全部数据；请人工核对，不覆盖赢家"
            }
            Self::ControlRollback => {
                "relay 控制链回退：停止同步；请人工确认服务器是否被回滚，不自动重新信任"
            }
            Self::InstanceMismatch => {
                "relay 实例与本地 pin 不一致：换服务器需新建实例或重新 Join，不自动清 pin"
            }
            Self::Tls => {
                "TLS 端点认证失败：核对服务器域名/证书/系统时间；不提供忽略证书或一键信任"
            }
            Self::TransportPolicy => {
                "传输安全策略拒绝（明文/跨 origin/降级）：核对 relay URL 与模式；策略不会自动放宽"
            }
        }
    }
}

/// 失败分类：只有**明确可重试**的才退避重试；安全类进入 `SecurityPaused`；
/// 其余永久错误进入"需要处理"（两者不混为一谈，ADR 0013 §4）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureClass {
    /// 瞬时/并发错误（传输、5xx、BUSY、head CAS…）：退避后自动重试。
    Retryable,
    /// 信任/TLS/pin 类安全错误：**不自动重试、不重新连接**，进入 `SecurityPaused`。
    Security(SecurityCategory),
    /// 非安全的永久错误（鉴权/签名/epoch/游标等）：不自动重试，等人工处理。
    NeedsAttention,
}

/// 把**类型化**的 `SyncError` 映射成失败分类（ADR 0013 §4）。
///
/// 顺序很重要：先认 `is_retryable()`（网络/并发），再认安全变体，其余才是
/// `NeedsAttention`——这样"网络错误退避 / 安全错误暂停"不会互相污染。
#[must_use]
pub fn classify_sync_error(error: &menghunote_sync::error::SyncError) -> FailureClass {
    use menghunote_sync::error::SyncError as E;
    if error.is_retryable() {
        return FailureClass::Retryable;
    }
    match error {
        E::NeedsTrust(_) => FailureClass::Security(SecurityCategory::NeedsTrust),
        E::PinCorrupt(_) => FailureClass::Security(SecurityCategory::PinCorrupt),
        E::Equivocation(_) => FailureClass::Security(SecurityCategory::Equivocation),
        E::ControlRollback { .. } => FailureClass::Security(SecurityCategory::ControlRollback),
        E::InstanceMismatch => FailureClass::Security(SecurityCategory::InstanceMismatch),
        E::Tls(_) => FailureClass::Security(SecurityCategory::Tls),
        E::TransportPolicy(_) => FailureClass::Security(SecurityCategory::TransportPolicy),
        _ => FailureClass::NeedsAttention,
    }
}

/// 把 worker 的失败文案分类（`SyncError` 的 `Display` 前缀；不含 secret）。
///
/// 为什么按文案而不是类型：worker 只把 `String` 交给事件通道（S1/S2 的既有边界），
/// 这里按 `SyncError` 的稳定错误前缀保守判定——**未知一律不重试**（fail-safe），
/// 避免自动路径反复撞同一面墙。
#[must_use]
pub fn classify_failure(message: &str) -> FailureClass {
    // 1) 明确瞬时的传输/并发错误（`SyncError::is_retryable()` 对应的稳定前缀）。
    for marker in [
        "relay 传输失败",
        // 对端 TLS alert / 握手协议失败：握手没有建立、没有信任任何身份，常见于
        // SNI 被入口拒绝、链路干扰、隧道/反代抖动 —— 退避重试，**不能**当成
        // "证书不可信"永久安全暂停（否则一次瞬时告警就把同步停在原地）。
        "relay TLS 握手失败",
        "head CAS 冲突",
        "系统随机源失败",
        "本地存储失败：snapshot busy",
    ] {
        if message.contains(marker) {
            return FailureClass::Retryable;
        }
    }
    // 2) 安全类：TLS/信任/pin/控制链/实例/传输策略——**确定性拒绝**，不自动重试。
    //    必须在 HTTP/业务码判断之前：这些错误的文案不会与瞬时错误前缀重叠。
    for (marker, category) in [
        ("TLS 校验失败", SecurityCategory::Tls),
        ("传输策略拒绝", SecurityCategory::TransportPolicy),
        ("需要建立信任", SecurityCategory::NeedsTrust),
        ("控制 pin 损坏", SecurityCategory::PinCorrupt),
        ("控制链内容不一致", SecurityCategory::Equivocation),
        ("控制链回退", SecurityCategory::ControlRollback),
        (
            "relay 实例与本地 pin 不一致",
            SecurityCategory::InstanceMismatch,
        ),
    ] {
        if message.contains(marker) {
            return FailureClass::Security(category);
        }
    }
    // 3) HTTP 5xx / 408 / 429：relay 侧瞬时不可用。
    if let Some(rest) = message.split("relay HTTP 状态 ").nth(1) {
        let code: u16 = rest
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        if (500..600).contains(&code) || code == 408 || code == 429 {
            return FailureClass::Retryable;
        }
    }
    // 4) relay 业务错误码里只有 4 个是可重试的（见 `ErrorCode::retryable`）。
    if let Some(rest) = message.split("relay 拒绝：").nth(1) {
        let code: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if matches!(
            code.as_str(),
            "BUSY" | "OBJECT_BUSY" | "TOO_MANY_REQUESTS" | "INTERNAL"
        ) {
            return FailureClass::Retryable;
        }
    }
    FailureClass::NeedsAttention
}

/// 脱敏/截断失败原因（状态行只显示一行）。
fn sanitized_reason(message: &str) -> String {
    let one_line = message
        .split(['\n', '\r'])
        .next()
        .unwrap_or(message)
        .trim()
        .to_owned();
    if one_line.chars().count() > 120 {
        let mut truncated: String = one_line.chars().take(120).collect();
        truncated.push('…');
        truncated
    } else {
        one_line
    }
}

/// 常驻状态的主状态（互斥；附加计数另存于 [`SyncStatus`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusState {
    /// 还没有过任何一轮（新实例/刚进 Main）。
    Idle,
    /// 一轮正在跑（`auto = true` 显示"自动同步中"）。
    Syncing {
        /// 是否自动发起。
        auto: bool,
    },
    /// 最近一轮成功（`at` 是墙钟时刻；状态行显示 `HH:MM`）。
    Synced {
        /// 成功时刻。
        at: SystemTime,
    },
    /// 可重试失败后的退避窗口。
    Retry {
        /// 退避到期时间。
        until: Instant,
        /// 连续第几次失败（1 起）。
        attempt: u32,
    },
    /// 安全暂停（ADR 0013 §4）：信任/TLS/pin 类错误，**不自动重试、不重新连接**。
    ///
    /// 与 [`Self::Retry`]（网络退避）严格分开：进入本状态后自动调度停止，手动同步也会
    /// 被明确拒绝并指向「设置 → 安全指纹」；不自动清 pin、不盲信。
    SecurityPaused {
        /// 脱敏类别（状态栏只显示它）。
        category: SecurityCategory,
        /// 脱敏细节（一行；不含 secret/wire 原文）。
        reason: String,
    },
    /// 需要人工处理（不会自动重试）。
    NeedsAttention {
        /// 脱敏原因。
        reason: String,
    },
    /// 续批暂停：durable 待应用还在，但本轮零进展（等新依赖/新数据）。
    NoProgress {
        /// 还剩多少待应用。
        remaining: u64,
    },
}

/// 常驻状态投影（`sync-status` / `sync-status-error` 的唯一来源）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncStatus {
    /// 主状态。
    pub state: StatusState,
    /// durable 待发送（outbox `pending` + `encrypted`）。
    pub outbox: u64,
    /// durable 已接收·待应用（inbox verified 且落在连续前缀内）。
    pub inbox: u64,
    /// 最近一轮 worker 报告的 deferred（真实剩余，不跨 deferred 提前 ACK）。
    pub deferred: u64,
    /// 交付失败但仍持有闸门时的说明（fail-closed；只有它才显示"冻结"）。
    pub frozen: Option<String>,
}

impl Default for SyncStatus {
    fn default() -> Self {
        Self {
            state: StatusState::Idle,
            outbox: 0,
            inbox: 0,
            deferred: 0,
            frozen: None,
        }
    }
}

impl SyncStatus {
    /// 常驻状态行文案（一行；不打扰、不弹 toast）。
    ///
    /// `now` 只用于把退避窗口换算成"还有多少秒"。
    #[must_use]
    pub fn line(&self, now: Instant) -> String {
        if let Some(reason) = &self.frozen {
            return format!("需要处理：收尾未完成（编辑器保持冻结）· {reason}");
        }
        let mut text = match &self.state {
            StatusState::Idle => "尚未同步".to_owned(),
            StatusState::Syncing { auto: true } => "自动同步中".to_owned(),
            StatusState::Syncing { auto: false } => "同步中".to_owned(),
            StatusState::Synced { at } => format!("已同步 {}", hhmm_local(*at)),
            StatusState::Retry { until, attempt } => {
                let remaining = until.saturating_duration_since(now);
                format!(
                    "重试于 {:.0}s 后（第 {attempt} 次失败）",
                    remaining.as_secs_f64().ceil().max(0.0)
                )
            }
            StatusState::SecurityPaused { category, .. } => {
                format!("需要处理：安全暂停（{}）", category.label())
            }
            StatusState::NeedsAttention { reason } => format!("需要处理：{reason}"),
            StatusState::NoProgress { remaining } => {
                format!("已接收·待应用 {remaining}（续批暂停：无进展）")
            }
        };
        // 计数只在主状态没表达它时才追加（"收到"≠"已应用"，两个数分开）。
        let already_shows_pending = matches!(
            self.state,
            StatusState::NoProgress { .. }
                | StatusState::NeedsAttention { .. }
                | StatusState::SecurityPaused { .. }
        );
        if !already_shows_pending {
            if self.inbox > 0 {
                text.push_str(&format!(" · 已接收·待应用 {}", self.inbox));
            }
            if self.outbox > 0 {
                text.push_str(&format!(" · 待发送 {}", self.outbox));
            }
        }
        text
    }

    /// 需要用户处理的那一行（`None` = 不显示，避免每轮成功/普通退避刷屏）。
    #[must_use]
    pub fn error_line(&self) -> Option<String> {
        if let Some(reason) = &self.frozen {
            return Some(format!(
                "需要处理：{reason}；闸门仍持有（编辑器保持冻结），点「同步」重试收尾"
            ));
        }
        match &self.state {
            StatusState::SecurityPaused { category, reason } => Some(format!(
                "需要处理：安全暂停（{}）· {reason}；{}；请到「设置 → 安全指纹」核对后点\
                 「我已核对，重试同步」（不会自动清 pin/信任，也不会自动重试）",
                category.label(),
                category.hint()
            )),
            StatusState::NeedsAttention { reason } => {
                Some(format!("需要处理：{reason}；可点「同步」重试"))
            }
            _ => None,
        }
    }

    /// 是否显示"同步中"（面板按钮置灰/提示用）。
    #[must_use]
    pub fn is_syncing(&self) -> bool {
        matches!(self.state, StatusState::Syncing { .. })
    }
}

/// `HH:MM`（**本地时间**；状态行显示"最近一轮成功"的墙钟时刻）。
///
/// 2026-11-25 从 UTC 改为本地时间：桌面状态栏显示 UTC 会让用户以为时间错了
/// （UTC+8 下 13:54 实际是 21:54）。`chrono` 早已是 app 的直接依赖（模板/日记），
/// 不再受"不引时区依赖"的旧约束；偏移按**该时刻**取，跨 DST 也正确。
#[must_use]
pub fn hhmm_local(at: SystemTime) -> String {
    let seconds = at
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
    let utc = chrono::DateTime::from_timestamp(seconds, 0).unwrap_or_default();
    utc.with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string()
}

/// 自动同步的配置（周期/debounce/失焦/退避 jitter/时钟/ticker）。
#[derive(Debug, Clone, Copy)]
pub struct AutoSyncConfig {
    /// 聚焦时的周期（构造时夹到 30–60s）。
    pub period: Duration,
    /// 失焦后的周期（默认 60s）。
    pub unfocused_period: Duration,
    /// 本地编辑尾缘 debounce（默认 2s）。
    pub debounce: Duration,
    /// 两次自动启动的最小间隔（默认 5s）。
    pub min_start_interval: Duration,
    /// 可重试失败的退避 jitter（`attempt` = 第几次失败）。
    pub backoff_jitter: fn(u32) -> Duration,
    /// NeedGate 后等空闲的上限（超时即 defer）。
    pub gate_idle_defer: Duration,
    /// 是否运行墙钟 ticker（生产 `true`；测试 `false` + 显式 tick）。
    pub ticker: bool,
}

impl Default for AutoSyncConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoSyncConfig {
    /// 生产默认（45s / 60s / 2s / 5s / 2s / 无 jitter / ticker on）。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            period: DEFAULT_PERIOD,
            unfocused_period: UNFOCUSED_PERIOD,
            debounce: super::scheduler::DEFAULT_DEBOUNCE,
            min_start_interval: super::scheduler::DEFAULT_MIN_START_INTERVAL,
            backoff_jitter: |_| Duration::ZERO,
            gate_idle_defer: GATE_IDLE_DEFER,
            ticker: true,
        }
    }

    /// 测试用：同一套默认，但**关闭墙钟 ticker**（显式 `dev_sync_auto_tick`）。
    #[must_use]
    pub const fn no_ticker(mut self) -> Self {
        self.ticker = false;
        self
    }

    /// 换周期（[`SchedulerConfig::with_period`] 的夹取语义）。
    #[must_use]
    pub fn with_period(mut self, period: Duration) -> Self {
        self.period = period.clamp(super::scheduler::PERIOD_MIN, super::scheduler::PERIOD_MAX);
        self
    }

    /// 换退避 jitter。
    #[must_use]
    pub fn with_backoff_jitter(mut self, jitter: fn(u32) -> Duration) -> Self {
        self.backoff_jitter = jitter;
        self
    }

    /// 换"等 IME 空闲"的上限。
    #[must_use]
    pub fn with_gate_idle_defer(mut self, defer: Duration) -> Self {
        self.gate_idle_defer = defer;
        self
    }

    /// 换成纯调度器配置。
    #[must_use]
    fn scheduler_config(self) -> SchedulerConfig {
        SchedulerConfig::new()
            .with_period(self.period)
            .with_debounce(self.debounce)
            .with_backoff_jitter(self.backoff_jitter)
    }
}

/// 一轮的起始记账（续批要判断"有没有进展"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RoundTicket {
    /// 本轮触发来源。
    trigger: Trigger,
    /// 起始时的 durable 待办（`inbox_before` 用来算"应用了没有"）。
    before: Backlog,
    /// worker 在 `NeedGate` 上报的 durable 已接收数。
    stored: usize,
    /// worker 在 `NeedGate`/`Integrated` 上报的 deferred（真实剩余）。
    deferred: usize,
    /// worker 在 `Integrated` 上报的本轮已应用数。
    integrated: usize,
}

/// 一轮结束的事实（宿主从报告/事件里折算后交给 [`AutoSync::finish_round`]）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoundOutcome {
    /// 本轮是否成功（拿到 worker 的 Ok 且没有 pending_error）。
    pub success: bool,
    /// 失败原因（脱敏；成功时 `None`）。
    pub error: Option<String>,
    /// 本轮是因为"拿不到 IME 空闲"主动 defer 的（**不是失败**，不计退避）。
    pub deferred_by_gate: bool,
    /// 交付失败且闸门仍持有（fail-closed；状态行必须显示冻结说明）。
    pub frozen: Option<String>,
}

/// 自动同步接线本体（纯逻辑 + 注入时钟；GPUI/IO 全在宿主）。
#[derive(Clone)]
pub struct AutoSync {
    config: AutoSyncConfig,
    clock: Arc<dyn OperationClock>,
    scheduler: Scheduler,
    status: SyncStatus,
    /// 在途一轮的来源（`None` = 没有自动/手动轮在跑）。
    origin: Option<OpOrigin>,
    /// 在途一轮的起始记账。
    round: Option<RoundTicket>,
    /// 启动合并还没兑现（构造时发现 durable 待办，第一次 tick 才真正 on_startup）。
    startup_pending: bool,
    /// 自动轮在跑时用户点了「同步」：本轮结束后立即补一次手动轮。
    manual_requested: bool,
    /// 已人工停止（关窗）：此后不再自动启动。
    stopped: bool,
    /// 窗口是否处于激活（焦点）状态：失焦降频到 [`AutoSyncConfig::unfocused_period`]。
    focus_active: bool,
    /// NeedGate 之后开始等"IME 自然结束/空闲"的时刻（`None` = 还没到 NeedGate）。
    gate_wait_since: Option<Instant>,
    /// 下一次刷新滚动计数的最早时刻（节流）。
    next_status_refresh: Option<Instant>,
    /// 有一个本地编辑还没等到它的 `DurableAck`。
    local_edit_pending: bool,
}

impl AutoSync {
    /// 以显式配置 + 注入时钟构造（`now` 只用于周期起点/退避基准）。
    #[must_use]
    pub fn new(config: AutoSyncConfig, clock: Arc<dyn OperationClock>, now: Instant) -> Self {
        Self {
            config,
            clock,
            scheduler: Scheduler::with_config(config.scheduler_config(), now),
            status: SyncStatus::default(),
            origin: None,
            round: None,
            startup_pending: false,
            manual_requested: false,
            stopped: false,
            // 首帧还没收到窗口激活回调：按"激活"处理（周期 45s，不是 60s）。
            focus_active: true,
            gate_wait_since: None,
            next_status_refresh: None,
            local_edit_pending: false,
        }
    }

    /// 生产默认（系统单调时钟；墙钟 ticker 由宿主决定是否跑）。
    #[must_use]
    pub fn with_system_clock(now: Instant) -> Self {
        Self::new(
            AutoSyncConfig::new(),
            Arc::new(super::service::SystemOperationClock),
            now,
        )
    }

    /// 配置。
    #[must_use]
    pub const fn config(&self) -> &AutoSyncConfig {
        &self.config
    }

    /// 注入时钟的当前时刻（宿主的 tick 用它，测试用同一份手动时钟）。
    #[must_use]
    pub fn now(&self) -> Instant {
        self.clock.now()
    }

    /// 是否运行墙钟 ticker。
    #[must_use]
    pub const fn ticker_enabled(&self) -> bool {
        self.config.ticker && !self.stopped
    }

    /// 是否已停止（关窗）。
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// 调度器只读投影（测试断言用）。
    #[must_use]
    pub const fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    /// 常驻状态投影。
    #[must_use]
    pub const fn status(&self) -> &SyncStatus {
        &self.status
    }

    /// 当前安全暂停的类别（`None` = 没有安全暂停；设置页「错误类别」用）。
    #[must_use]
    pub const fn security_category(&self) -> Option<SecurityCategory> {
        match &self.status.state {
            StatusState::SecurityPaused { category, .. } => Some(*category),
            _ => None,
        }
    }

    /// 在途一轮的来源（`None` = 空闲）。
    #[must_use]
    pub const fn origin(&self) -> Option<OpOrigin> {
        self.origin
    }

    /// 手动轮是否已排队等自动轮收尾（"可合并"语义）。
    #[must_use]
    pub const fn manual_queued(&self) -> bool {
        self.manual_requested
    }

    /// 关窗/切库：停止调度（不再自动启动；已在途的操作由 S1/S2 的安全收尾语义处理）。
    pub fn stop(&mut self) {
        self.stopped = true;
        self.startup_pending = false;
    }

    /// 进入 Main / 重启后的启动合并：只有存在 durable 待办时才排一次。
    ///
    /// 返回 `true` 表示"有待办、已经排队"（宿主可据此在状态行显示"待同步"）。
    ///
    /// 为什么不在构造里立刻 `on_startup`：构造期派发会重入宿主状态机；这里只登记，
    /// 第一次 [`Self::tick`] 才真正走调度决策（生产 ticker 40ms 后、测试显式 tick）。
    pub fn prime_startup(&mut self, backlog: Backlog, now: Instant) -> bool {
        self.observe_backlog(backlog, now);
        if self.stopped || !backlog.has_work() {
            return false;
        }
        self.startup_pending = true;
        true
    }

    /// 启动合并是否还等着第一拍兑现（测试断言用）。
    #[must_use]
    pub const fn startup_queued(&self) -> bool {
        self.startup_pending
    }

    /// 刷新 durable 待办计数（宿主节流后调用；状态行/续批判据都读它）。
    pub fn observe_backlog(&mut self, backlog: Backlog, now: Instant) {
        self.status.outbox = backlog.outbox;
        self.status.inbox = backlog.inbox;
        self.next_status_refresh = Some(now + STATUS_REFRESH);
    }

    /// 计数刷新是否到期（宿主用它决定要不要再查一次 SQLite）。
    #[must_use]
    pub fn status_refresh_due(&self, now: Instant) -> bool {
        self.next_status_refresh.is_none_or(|at| now >= at)
    }

    /// 窗口激活变化：失焦降到 60s；重新聚焦时若有 durable 待办，合并一次探测。
    pub fn on_activation(&mut self, active: bool, now: Instant) {
        self.focus_active = active;
        let period = if active {
            self.config.period
        } else {
            self.config.unfocused_period
        };
        self.scheduler.set_period(period, now);
        if active
            && !self.stopped
            && self.status.inbox > 0
            && self.origin.is_none()
            && !matches!(self.status.state, StatusState::SecurityPaused { .. })
        {
            // 激活回调里**不能**只把 Decision 丢掉：`on_network_recovered` 命中 pending
            // 时会返回 Start 并把 scheduler 置为 Running，但这里没有派发上下文。
            // 结果就是“scheduler 假 Running、origin 仍为空”，手动同步永远 Wait(Running)，
            // 重启后窗口激活再次触发、再次卡住（2026-11-16 A 实例的实测根因）。
            // 这里把启动退回 pending，由下一拍 tick 统一派发。
            let decision = self.scheduler.on_network_recovered(now);
            if decision.is_start() {
                // 没人派发这次 Start：退回 pending，并清掉“已启动”的时间戳，
                // 让下一拍 tick 立刻真正启动（不受 5s 最小间隔误伤）。
                self.scheduler.cancel_start_without_dispatch(now);
            }
        }
    }

    /// 宿主把"外部提交闸门/单操作位被占用"转成调度器的 busy 标记。
    pub fn set_host_busy(&mut self, busy: bool) {
        self.scheduler.set_host_busy(busy);
    }

    /// 本地编辑已 `DurableAck`：尾缘 2s debounce（远端 adopt 不触发）。
    pub fn on_local_durable(&mut self, now: Instant) -> Decision {
        self.local_edit_pending = false;
        if self.stopped {
            return Decision::Wait(SkipReason::Paused);
        }
        self.scheduler
            .on_local_edit(LocalEditAck::local_durable(), now)
    }

    /// 有一个本地编辑但还没 durable：等它的 ACK（同一次编辑只记一次）。
    pub fn note_local_edit_pending(&mut self) {
        self.local_edit_pending = true;
    }

    /// 是否有本地编辑还在等 `DurableAck`。
    #[must_use]
    pub const fn local_edit_pending(&self) -> bool {
        self.local_edit_pending
    }

    /// 启动合并（测试/宿主显式调用）：等价于第一拍兑现 [`Self::prime_startup`]。
    ///
    /// 生产不需要单独调它（[`Self::tick`] 会兑现），测试在"断言 Startup 决策"时用它。
    pub fn on_startup(&mut self, now: Instant) -> Decision {
        self.startup_pending = false;
        self.scheduler.on_startup(now)
    }

    /// 时间推进一拍（生产 ticker / 测试显式调用）：先兑现启动合并，再走调度决策。
    pub fn tick(&mut self, now: Instant) -> Decision {
        if self.stopped {
            return Decision::Wait(SkipReason::Paused);
        }
        if self.startup_pending {
            self.startup_pending = false;
            return self.scheduler.on_startup(now);
        }
        self.scheduler.on_tick(now)
    }

    /// 自动派发被宿主拒绝（Busy/Held/worker 停止）：合并成一条"稍后重试"。
    pub fn on_busy(&mut self, now: Instant) -> Decision {
        self.scheduler.on_busy_retry(now, BUSY_RETRY_DELAY)
    }

    /// 调度器已经决策 `Start`，但宿主在派发前发现单操作位被占（设备命令/关闭中）：
    /// 先把这次启动**退回**（不能在没派发的情况下假装 `Running`），再合并"稍后重试"。
    pub fn on_busy_after_start(&mut self, now: Instant) -> Decision {
        let _ = self.scheduler.on_finished_idle(Finished::Success, now);
        self.on_busy(now)
    }

    /// 用户手动点「同步」：最高优先级（可绕过一次网络退避，不能绕过单操作/Held）。
    ///
    /// - 自动轮在跑：只登记"合并"，返回 `Wait(Running)`（不派发第二条）；
    /// - "需要处理"的失败被用户显式重试：先清掉暂停再按手动语义启动。
    pub fn request_manual(&mut self, now: Instant) -> Decision {
        if self.origin == Some(OpOrigin::Auto) {
            self.manual_requested = true;
            return Decision::Wait(SkipReason::Running);
        }
        if let Some(origin) = self.origin {
            // 已经有一轮手动/发布在跑：单操作，不排队第二条。
            return Decision::Wait(match origin {
                OpOrigin::Manual | OpOrigin::Auto => SkipReason::Running,
            });
        }
        // 安全暂停不是"用户点一下就能重试"的普通暂停：不自动清 pin、不盲信（ADR 0013 §4）。
        if matches!(self.status.state, StatusState::SecurityPaused { .. }) {
            return Decision::Wait(SkipReason::SecurityPaused);
        }
        let decision = if self.scheduler.is_paused() {
            self.scheduler.retry_after_attention(now)
        } else {
            self.scheduler.on_manual(now)
        };
        if decision.is_start() {
            self.origin = Some(OpOrigin::Manual);
            self.status.frozen = None;
            self.status.state = StatusState::Syncing { auto: false };
        }
        decision
    }

    /// 用户显式要求"核对后重试"：只清**内存里**的安全暂停，不清 durable pin/信任、
    /// 不改配置；随后调用方走正常手动同步，本轮仍完整校验 TLS/控制链。
    ///
    /// 返回是否真的清掉了一个安全暂停（`false` = 当前没有安全暂停）。
    pub fn clear_security_pause(&mut self) -> bool {
        if !matches!(self.status.state, StatusState::SecurityPaused { .. }) {
            return false;
        }
        self.status.state = StatusState::Idle;
        self.status.frozen = None;
        // 只清暂停，不在这里派发：调用方随后按手动语义启动一轮（本轮仍完整校验）。
        self.scheduler.clear_pause();
        true
    }

    /// 清理"没有真实操作、但记账里还有一轮"的陈旧状态。
    ///
    /// 只在宿主已确认 **没有 ActiveSyncOnce / 没有 worker in_flight** 时调用：
    /// - `origin` 残留：按 abort 撤销，不计失败/不退避；
    /// - 只有 scheduler `running` 残留：成功收尾把 running 清掉，最多留下一条 pending。
    ///
    /// 有真实 op（`dev_sync_sync` / service `in_flight`）时宿主不会调用本方法，
    /// 因此不会误杀正常同步。
    pub fn recover_stale_round(&mut self, now: Instant) -> bool {
        if self.origin.is_some() {
            self.abort_round(now);
            return true;
        }
        if self.scheduler.is_running() {
            self.status.state = StatusState::Idle;
            let _ = self.scheduler.on_finished_idle(Finished::Success, now);
            return true;
        }
        false
    }

    /// 派发被拒/没有真的跑起来：撤回本轮登记（不计失败、不退避）。
    pub fn abort_round(&mut self, now: Instant) {
        if self.origin.take().is_some() {
            self.round = None;
            self.gate_wait_since = None;
            self.status.state = StatusState::Idle;
            let _ = self.scheduler.on_finished_idle(Finished::Success, now);
        }
    }

    /// 自动轮在跑时用户点了「同步」：登记合并，不派发。返回 `true` = 已排队。
    pub fn queue_manual(&mut self) -> bool {
        if self.origin.is_some() {
            self.manual_requested = true;
            return true;
        }
        false
    }

    /// 取走"合并的手动请求"（自动轮收尾后宿主用它补一次手动轮）。
    pub fn take_manual_request(&mut self) -> bool {
        std::mem::take(&mut self.manual_requested)
    }

    /// 自动轮即将派发：登记起始记账与"同步中"状态。
    pub fn begin_auto_round(&mut self, trigger: Trigger, backlog: Backlog) {
        self.origin = Some(OpOrigin::Auto);
        self.round = Some(RoundTicket {
            trigger,
            before: backlog,
            stored: 0,
            deferred: 0,
            integrated: 0,
        });
        self.status.outbox = backlog.outbox;
        self.status.inbox = backlog.inbox;
        self.status.frozen = None;
        self.status.state = StatusState::Syncing { auto: true };
        self.gate_wait_since = None;
    }

    /// 手动轮即将派发：登记来源（手动轮不进自动退避）。
    pub fn begin_manual_round(&mut self, backlog: Backlog) {
        self.origin = Some(OpOrigin::Manual);
        self.round = Some(RoundTicket {
            trigger: Trigger::Manual,
            before: backlog,
            stored: 0,
            deferred: 0,
            integrated: 0,
        });
        self.status.outbox = backlog.outbox;
        self.status.inbox = backlog.inbox;
        self.status.frozen = None;
        self.status.state = StatusState::Syncing { auto: false };
        self.gate_wait_since = None;
    }

    /// worker 在 `NeedGate` 上报的计数（`stored` = 已接收待应用，`deferred` = 仍待应用）。
    pub fn note_need_gate(&mut self, stored: usize, deferred: usize) {
        if let Some(round) = self.round.as_mut() {
            round.stored = stored;
            round.deferred = deferred;
        }
        self.status.inbox = self.status.inbox.max(deferred as u64);
        self.status.deferred = deferred as u64;
    }

    /// worker 在 `Integrated` 上报的计数（本轮已应用 / 仍 deferred）。
    pub fn note_integrated(&mut self, integrated: usize, deferred: usize) {
        if let Some(round) = self.round.as_mut() {
            round.integrated = integrated;
            round.deferred = deferred;
        }
        self.status.deferred = deferred as u64;
    }

    /// 进入 NeedGate 的等待：宿主开始观察"输入法是否自然结束"。
    pub fn note_gate_wait(&mut self, now: Instant) {
        if self.gate_wait_since.is_none() {
            self.gate_wait_since = Some(now);
        }
    }

    /// NeedGate 之后等空闲的剩余允许时间（`None` = 还没开始等）。
    #[must_use]
    pub fn gate_wait_remaining(&self, now: Instant) -> Option<Duration> {
        let since = self.gate_wait_since?;
        Some(
            self.config
                .gate_idle_defer
                .saturating_sub(now.saturating_duration_since(since)),
        )
    }

    /// 等不到 IME 空闲 → defer 记账（**不强制结束组合**、不 append）。
    ///
    /// 这里只更新状态；single-op 槽与调度器要等 worker 的真实终态回来后由
    /// [`Self::finish_round`] 统一收尾（defer 不算失败、不退避）。
    pub fn note_gate_deferred(&mut self, remaining: u64) {
        self.status.deferred = remaining;
        if remaining > 0 {
            self.status.state = StatusState::NoProgress { remaining };
        }
    }

    /// 一轮收尾：更新状态 + 自动退避/续批（**不**在本拍重入派发）。
    pub fn finish_round(
        &mut self,
        outcome: RoundOutcome,
        backlog: Backlog,
        now: Instant,
    ) -> Decision {
        // 清掉在途标记；本轮来源（手动/自动）不再影响续批：两者都应该把这一波
        // 已知差异追平（见下面的成功分支）。
        let _origin = self.origin.take();
        let round = self.round.take();
        self.gate_wait_since = None;
        // 1) durable 事实优先：状态行显示的是库里的真实计数，不是本轮报告。
        self.status.outbox = backlog.outbox;
        self.status.inbox = backlog.inbox;
        self.status.deferred = round.as_ref().map_or(0, |round| round.deferred as u64);
        self.status.frozen = outcome.frozen.clone();

        if let Some(frozen) = outcome.frozen {
            // 交付失败仍持有闸门：保持冻结说明（fail-closed），不再自动重试。
            self.status.state = StatusState::NeedsAttention {
                reason: sanitized_reason(&frozen),
            };
            self.scheduler
                .on_finished(Finished::failure_permanent(sanitized_reason(&frozen)), now);
            return Decision::Idle;
        }

        if outcome.success {
            self.status.state = StatusState::Synced {
                at: SystemTime::now(),
            };
            let settled = self.scheduler.on_finished_idle(Finished::Success, now);
            // 2) 跨操作公平续批：还有 durable 待应用或已知远端落后才考虑继续；
            //    有进展才继续。手动轮同样续批——用户点一次「同步」就应该把这一波
            //    差异追平，而不是把剩下的留给 45s 周期轮（2026-12 现场回归：
            //    Prepare 一轮只拉一页导致"要点好几次同步"）。
            let remaining = backlog.inbox;
            if remaining > 0 || backlog.remote_pending > 0 {
                let progress = round
                    .as_ref()
                    .is_some_and(|round| round_progress(round, backlog));
                if progress {
                    self.status.state = StatusState::Synced {
                        at: SystemTime::now(),
                    };
                    return self.scheduler.on_continuation(now, CONTINUATION_DELAY);
                }
                // 连续无进展：暂停这一轮，如实显示剩余（等新依赖/新数据）。
                if remaining > 0 {
                    self.status.state = StatusState::NoProgress { remaining };
                    return Decision::Idle;
                }
            }
            return settled;
        }

        // 3) defer（拿不到 IME 空闲）：不算失败、不退避；清掉本轮占用后稍后续批。
        if outcome.deferred_by_gate {
            let remaining = backlog.inbox;
            self.status.state = if remaining > 0 {
                StatusState::NoProgress { remaining }
            } else {
                StatusState::Synced {
                    at: SystemTime::now(),
                }
            };
            let settled = self.scheduler.on_finished_idle(Finished::Success, now);
            if remaining > 0 {
                return self.scheduler.on_continuation(now, CONTINUATION_DELAY);
            }
            return settled;
        }
        let message = outcome.error.unwrap_or_else(|| "同步失败".to_owned());
        let reason = sanitized_reason(&message);
        match classify_failure(&message) {
            FailureClass::Retryable => {
                let decision = self
                    .scheduler
                    .on_finished_idle(Finished::failure_retryable(reason), now);
                self.status.state = StatusState::Retry {
                    until: self.scheduler.backoff_until().unwrap_or(now),
                    attempt: self.scheduler.attempt(),
                };
                decision
            }
            FailureClass::Security(category) => {
                // 停止自动重试/不重新连接；保留 vault/身份/pin，允许本地编辑。
                self.scheduler
                    .on_finished(Finished::failure_permanent(reason.clone()), now);
                self.status.state = StatusState::SecurityPaused { category, reason };
                Decision::Wait(SkipReason::SecurityPaused)
            }
            FailureClass::NeedsAttention => {
                self.scheduler
                    .on_finished(Finished::failure_permanent(reason.clone()), now);
                self.status.state = StatusState::NeedsAttention { reason };
                Decision::Wait(SkipReason::Paused)
            }
        }
    }

    /// 一次"没有新派发"的收尾（例如交付失败后的重试收尾）成功：把状态行从
    /// 冻结/需要处理恢复成已同步。
    pub fn note_recovery(&mut self, backlog: Backlog, now: Instant) {
        self.status.frozen = None;
        self.status.outbox = backlog.outbox;
        self.status.inbox = backlog.inbox;
        self.status.state = StatusState::Synced {
            at: SystemTime::now(),
        };
        // 用户显式重试成功 = 之前的"需要处理"已解除。
        if self.scheduler.is_paused() {
            self.scheduler.resume(now);
        }
    }
}

/// 本轮"有没有进展"：应用了对象、或 durable 待应用真的变少了（不是"拉到了就算"）。
fn round_progress(round: &RoundTicket, backlog: Backlog) -> bool {
    round.integrated > 0 || backlog.inbox < round.before.inbox
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn failure_classification_is_conservative() {
        for retryable in [
            "同步失败（Prepare）：relay 传输失败：connection reset",
            // 现场回归：入口按 SNI 拒绝时的 TLS alert 必须是可重试，而不是安全暂停。
            "同步失败（Prepare）：relay TLS 握手失败：received fatal alert: UnrecognisedName",
            "同步失败（Integrate）：head CAS 冲突：d 期望 1 实际 2",
            "同步失败（Prepare）：relay HTTP 状态 503 服务不可用",
            "同步失败（Prepare）：relay HTTP 状态 408",
            "同步失败（Prepare）：relay 拒绝：BUSY",
            "同步失败（Prepare）：relay 拒绝：INTERNAL",
        ] {
            assert_eq!(
                classify_failure(retryable),
                FailureClass::Retryable,
                "{retryable}"
            );
        }
        // 安全类：**不**与网络退避混淆，全部归入 SecurityPaused 的类别。
        for (message, category) in [
            (
                "同步失败（Prepare）：TLS 校验失败：certificate expired",
                SecurityCategory::Tls,
            ),
            (
                "同步失败（Prepare）：传输策略拒绝：plaintext http",
                SecurityCategory::TransportPolicy,
            ),
            (
                "同步失败（Prepare）：需要建立信任（不盲信继续）：no pin",
                SecurityCategory::NeedsTrust,
            ),
            (
                "同步失败（Prepare）：控制 pin 损坏：bad bytes",
                SecurityCategory::PinCorrupt,
            ),
            (
                "同步失败（Prepare）：控制链内容不一致（equivocation）：genesis replaced",
                SecurityCategory::Equivocation,
            ),
            (
                "同步失败（Integrate）：控制链回退：本地 pin rev=3，收到 rev=2",
                SecurityCategory::ControlRollback,
            ),
            (
                "同步失败（Prepare）：relay 实例与本地 pin 不一致（疑似换实例或静默回滚）",
                SecurityCategory::InstanceMismatch,
            ),
        ] {
            assert_eq!(
                classify_failure(message),
                FailureClass::Security(category),
                "{message}"
            );
        }
        for permanent in [
            "同步失败（Prepare）：relay 拒绝：UNAUTHORIZED",
            "同步失败（Prepare）：relay 拒绝：EPOCH",
            "同步失败（Prepare）：签名验证失败",
            "同步失败（Prepare）：同步暂停：游标过期",
            "同步失败（Prepare）：同步已取消：在外部集成前停止（未追加任何本地行）",
            "同步失败（Integrate）：结构投影失败：tree/notes",
            "未知错误",
        ] {
            assert_eq!(
                classify_failure(permanent),
                FailureClass::NeedsAttention,
                "{permanent}"
            );
        }
    }

    /// 类型化映射（ADR 0013 §4）：每个 `SyncError` 都必须落到 Network(Retryable) /
    /// Security / Other(NeedsAttention) 三类之一，且安全类不误判成退避。
    #[test]
    fn typed_sync_errors_map_to_network_or_security_pauses() {
        use menghunote_sync::error::SyncError as E;

        let network = [
            E::Transport("connection reset"),
            // 对端 alert / 握手失败：握手没建立、没有信任结论 → 退避重试。
            E::TlsHandshake("received fatal alert: UnrecognisedName".to_owned()),
            E::Random,
            E::HeadConflict {
                doc_id: "d".to_owned(),
                expected: 1,
                actual: 2,
            },
            E::RelayApi {
                code: "BUSY".to_owned(),
                retryable: true,
                current_epoch: None,
                current_control_rev: None,
                bootstrap_hint: None,
            },
        ];
        for error in network {
            assert_eq!(
                classify_sync_error(&error),
                FailureClass::Retryable,
                "网络/瞬时错误必须退避：{error:?}"
            );
        }

        let security = [
            (E::NeedsTrust("no pin"), SecurityCategory::NeedsTrust),
            (E::PinCorrupt("bad bytes"), SecurityCategory::PinCorrupt),
            (E::Equivocation("replaced"), SecurityCategory::Equivocation),
            (
                E::ControlRollback {
                    expected: 3,
                    actual: 2,
                },
                SecurityCategory::ControlRollback,
            ),
            (E::InstanceMismatch, SecurityCategory::InstanceMismatch),
            (
                E::Tls("certificate expired".to_owned()),
                SecurityCategory::Tls,
            ),
            (
                E::TransportPolicy("plaintext http".to_owned()),
                SecurityCategory::TransportPolicy,
            ),
        ];
        for (error, category) in security {
            assert_eq!(
                classify_sync_error(&error),
                FailureClass::Security(category),
                "安全错误必须暂停而不是退避：{error:?}"
            );
        }

        let other = [
            E::Signature,
            E::RelayApi {
                code: "UNAUTHORIZED".to_owned(),
                retryable: false,
                current_epoch: None,
                current_control_rev: None,
                bootstrap_hint: None,
            },
            E::Unsupported("not implemented"),
        ];
        for error in other {
            assert_eq!(
                classify_sync_error(&error),
                FailureClass::NeedsAttention,
                "非安全永久错误保持 NeedsAttention：{error:?}"
            );
        }
    }

    #[test]
    fn hhmm_local_is_local_time_not_utc_and_zero_padded() {
        // 09:05:59 UTC：状态行必须显示**本机时区**的墙钟时间（UTC+8 下是 17:05），
        // 而不是 UTC（旧实现显示 09:05，用户会以为时间错了）。
        let at = UNIX_EPOCH + Duration::from_secs(9 * 3600 + 5 * 60 + 59);
        let local = hhmm_local(at);
        assert_eq!(local.len(), 5, "必须是 HH:MM：{local}");
        assert_eq!(&local[2..3], ":", "{local}");
        let utc = chrono::DateTime::<chrono::Utc>::from(at)
            .format("%H:%M")
            .to_string();
        let offset = chrono::Local::now().offset().local_minus_utc();
        if offset == 0 {
            assert_eq!(local, utc, "UTC 机器上本地时间等于 UTC");
        } else {
            assert_ne!(
                local, utc,
                "必须显示本地时间，不能再是 UTC：{local} vs {utc}"
            );
        }
    }

    #[test]
    fn status_line_separates_received_from_applied_and_never_shows_toasts() {
        let now = Instant::now();
        let mut status = SyncStatus::default();
        assert_eq!(status.line(now), "尚未同步");
        assert_eq!(status.error_line(), None, "空闲不显示打扰行");

        status.inbox = 3;
        assert_eq!(status.line(now), "尚未同步 · 已接收·待应用 3");
        assert_eq!(status.error_line(), None);

        status.outbox = 2;
        assert!(status.line(now).contains("待发送 2"));

        let synced_at = UNIX_EPOCH + Duration::from_secs(8 * 3600 + 42 * 60);
        status.state = StatusState::Synced { at: synced_at };
        assert_eq!(
            status.line(now),
            format!(
                "已同步 {} · 已接收·待应用 3 · 待发送 2",
                hhmm_local(synced_at)
            )
        );

        status.state = StatusState::Retry {
            until: now + Duration::from_secs(20),
            attempt: 2,
        };
        let line = status.line(now);
        assert!(line.starts_with("重试于 "), "{line}");
        assert!(line.contains("第 2 次失败"), "{line}");
        assert_eq!(status.error_line(), None, "普通退避不显示打扰行");

        status.state = StatusState::SecurityPaused {
            category: SecurityCategory::Tls,
            reason: "certificate expired".to_owned(),
        };
        let line = status.line(now);
        assert_eq!(line, "需要处理：安全暂停（TLS 校验失败）", "{line}");
        let error_line = status.error_line().expect("安全暂停必须给出一行可操作提示");
        assert!(error_line.contains("安全指纹"), "{error_line}");
        assert!(error_line.contains("不会自动清 pin"), "{error_line}");
        assert!(
            !error_line.contains("可点「同步」重试"),
            "安全暂停不得引导盲点重试"
        );

        status.state = StatusState::NeedsAttention {
            reason: "签名验证失败".to_owned(),
        };
        assert_eq!(status.line(now), "需要处理：签名验证失败");
        assert!(status
            .error_line()
            .expect("需要处理行")
            .contains("可点「同步」重试"));

        status.frozen = Some("交付已落盘变化失败".to_owned());
        assert!(status.line(now).contains("编辑器保持冻结"));
        assert!(status.error_line().expect("冻结行").contains("重试收尾"));
    }

    /// 测试时钟：`now = base + offset`（显式推进，不 sleep）。
    #[derive(Clone)]
    struct TestClock {
        base: Instant,
        offset: Arc<Mutex<Duration>>,
    }

    impl TestClock {
        fn new() -> Self {
            Self {
                base: Instant::now(),
                offset: Arc::new(Mutex::new(Duration::ZERO)),
            }
        }

        fn advance(&self, by: Duration) {
            *self.offset.lock().expect("测试时钟锁") += by;
        }
    }

    impl OperationClock for TestClock {
        fn now(&self) -> Instant {
            self.base + *self.offset.lock().expect("测试时钟锁")
        }
    }

    fn auto_with(clock: &TestClock, config: AutoSyncConfig) -> AutoSync {
        AutoSync::new(config, Arc::new(clock.clone()), clock.now())
    }

    #[test]
    fn retryable_failures_back_off_with_injected_jitter_and_defer_does_not_count() {
        let clock = TestClock::new();
        let auto = auto_with(
            &clock,
            AutoSyncConfig::new()
                .no_ticker()
                .with_backoff_jitter(|attempt| Duration::from_millis(u64::from(attempt) * 1000)),
        );
        let mut auto = auto;
        let backlog = Backlog {
            outbox: 1,
            inbox: 0,
            remote_pending: 0,
        };
        let trigger = Trigger::Startup;
        auto.begin_auto_round(trigger, backlog);
        let t0 = clock.now();
        let decision = auto.finish_round(
            RoundOutcome {
                success: false,
                error: Some("同步失败（Prepare）：relay 传输失败：reset".to_owned()),
                deferred_by_gate: false,
                frozen: None,
            },
            backlog,
            clock.now(),
        );
        assert!(matches!(decision, Decision::Wait(SkipReason::Backoff)));
        assert_eq!(auto.scheduler().attempt(), 1);
        assert_eq!(
            auto.scheduler().backoff_until(),
            Some(t0 + Duration::from_secs(5) + Duration::from_millis(1000)),
            "退避必须含注入的 jitter"
        );

        // 退避到期 → 第二轮（第 2 次失败：10s + 2s jitter）。
        clock.advance(Duration::from_secs(6));
        assert!(auto.tick(clock.now()).is_start());
        let t1 = clock.now();
        auto.begin_auto_round(Trigger::BackoffRetry, backlog);
        let second = auto.finish_round(
            RoundOutcome {
                success: false,
                error: Some("同步失败（Prepare）：relay HTTP 状态 503".to_owned()),
                deferred_by_gate: false,
                frozen: None,
            },
            backlog,
            t1,
        );
        assert!(!second.is_start(), "可重试失败不立刻启动：{second:?}");
        assert_eq!(auto.scheduler().attempt(), 2);
        assert_eq!(
            auto.scheduler().backoff_until(),
            Some(t1 + Duration::from_secs(10) + Duration::from_millis(2000))
        );

        // defer（拿不到 IME 空闲）不算失败、不退避。
        clock.advance(Duration::from_secs(20));
        assert!(auto.tick(clock.now()).is_start());
        auto.begin_auto_round(Trigger::BackoffRetry, backlog);
        auto.note_gate_wait(clock.now());
        auto.note_gate_deferred(1);
        let decision = auto.finish_round(
            RoundOutcome {
                success: false,
                error: None,
                deferred_by_gate: true,
                frozen: None,
            },
            Backlog {
                outbox: 1,
                inbox: 1,
                remote_pending: 0,
            },
            clock.now(),
        );
        // defer 说明网络阶段其实是通的：退避计数清零、不进退避（不是"失败"）。
        assert_eq!(auto.scheduler().attempt(), 0, "defer 不累计失败");
        assert_eq!(auto.scheduler().backoff_until(), None, "defer 不退避");
        assert!(matches!(
            auto.status().state,
            StatusState::NoProgress { remaining: 1 }
        ));
        assert!(!decision.is_start(), "defer 只排续批，不立刻启动");
    }

    /// 安全错误 → `SecurityPaused`：自动调度停止、手动也被拒绝；
    /// 网络错误仍按 5/10/20… 退避（两类不混）。
    #[test]
    fn security_pause_stops_auto_retry_and_refuses_manual_while_network_backs_off() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let backlog = Backlog {
            outbox: 1,
            inbox: 0,
            remote_pending: 0,
        };
        let start = clock.now();
        assert!(auto.on_startup(start).is_start());
        auto.begin_auto_round(Trigger::Startup, backlog);
        let failed_at = start + Duration::from_secs(1);
        let decision = auto.finish_round(
            RoundOutcome {
                success: false,
                error: Some("同步失败（Prepare）：TLS 校验失败：certificate expired".to_owned()),
                deferred_by_gate: false,
                frozen: None,
            },
            backlog,
            failed_at,
        );
        assert_eq!(decision, Decision::Wait(SkipReason::SecurityPaused));
        assert_eq!(
            auto.security_category(),
            Some(SecurityCategory::Tls),
            "状态必须带脱敏类别"
        );
        assert!(matches!(
            auto.status().state,
            StatusState::SecurityPaused {
                category: SecurityCategory::Tls,
                ..
            }
        ));
        assert!(auto.scheduler().is_paused(), "自动调度必须停止");
        assert!(auto.status().line(failed_at).contains("需要处理：安全暂停"));
        assert!(auto
            .status()
            .error_line()
            .expect("安全暂停行")
            .contains("不会自动清 pin"));

        // 手动同步也明确拒绝（不自动清 pin/不盲信），不派发任何一轮。
        assert_eq!(
            auto.request_manual(failed_at + Duration::from_secs(1)),
            Decision::Wait(SkipReason::SecurityPaused)
        );
        assert_eq!(auto.origin(), None, "被拒绝的手动请求不得登记为新轮");

        // 时间推进/周期到期也不会重新连接。
        clock.advance(Duration::from_secs(120));
        assert!(!auto.tick(clock.now()).is_start());
        assert!(!auto.tick(clock.now()).is_start());

        // 对照：网络错误仍然退避（不是 SecurityPaused）。
        let mut network = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let start = clock.now();
        assert!(network.on_startup(start).is_start());
        network.begin_auto_round(Trigger::Startup, backlog);
        let decision = network.finish_round(
            RoundOutcome {
                success: false,
                error: Some("同步失败（Prepare）：relay 传输失败：connection reset".to_owned()),
                deferred_by_gate: false,
                frozen: None,
            },
            backlog,
            start + Duration::from_secs(1),
        );
        assert_eq!(decision, Decision::Wait(SkipReason::Backoff));
        assert_eq!(network.security_category(), None);
        assert!(matches!(network.status().state, StatusState::Retry { .. }));
        assert!(!network.scheduler().is_paused(), "网络错误不得停掉调度器");
    }

    /// 现场回归（`UnrecognisedName`）：对端 TLS alert 只退避，**不**进入安全暂停。
    #[test]
    fn tls_peer_alert_retries_with_backoff_instead_of_pausing() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let backlog = Backlog {
            outbox: 1,
            inbox: 0,
            remote_pending: 0,
        };
        let start = clock.now();
        assert!(auto.on_startup(start).is_start());
        auto.begin_auto_round(Trigger::Startup, backlog);
        let decision = auto.finish_round(
            RoundOutcome {
                success: false,
                error: Some(
                    "同步失败（Prepare）：relay TLS 握手失败：received fatal alert: UnrecognisedName"
                        .to_owned(),
                ),
                deferred_by_gate: false,
                frozen: None,
            },
            backlog,
            start + Duration::from_secs(1),
        );
        assert_eq!(decision, Decision::Wait(SkipReason::Backoff));
        assert_eq!(auto.security_category(), None, "握手 alert 不是安全暂停");
        assert!(!auto.scheduler().is_paused(), "调度器必须继续退避重试");
        assert!(matches!(auto.status().state, StatusState::Retry { .. }));

        // 退避到期后自动再试一次：不会停在原地等人工处理（退避带 jitter，按窗口推进）。
        let until = auto
            .scheduler()
            .backoff_until()
            .expect("可重试失败必须进退避");
        clock.advance(until.saturating_duration_since(clock.now()) + Duration::from_secs(1));
        assert!(auto.tick(clock.now()).is_start());
    }

    /// 安全暂停的人工出口：只清内存暂停（不清 pin/信任），清完手动同步可以启动。
    #[test]
    fn security_review_retry_clears_only_the_in_memory_pause() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let backlog = Backlog {
            outbox: 1,
            inbox: 0,
            remote_pending: 0,
        };
        let start = clock.now();
        assert!(auto.on_startup(start).is_start());
        auto.begin_auto_round(Trigger::Startup, backlog);
        let failed_at = start + Duration::from_secs(1);
        let decision = auto.finish_round(
            RoundOutcome {
                success: false,
                error: Some("同步失败（Prepare）：TLS 校验失败：certificate expired".to_owned()),
                deferred_by_gate: false,
                frozen: None,
            },
            backlog,
            failed_at,
        );
        assert_eq!(decision, Decision::Wait(SkipReason::SecurityPaused));
        assert_eq!(auto.security_category(), Some(SecurityCategory::Tls));

        assert!(
            auto.clear_security_pause(),
            "安全暂停必须能被人工核对后清除"
        );
        assert_eq!(auto.security_category(), None);
        assert!(!auto.scheduler().is_paused());
        assert!(matches!(auto.status().state, StatusState::Idle));
        assert!(
            !auto.clear_security_pause(),
            "没有安全暂停时返回 false（不假报已处理）"
        );

        // 清完后手动同步可启动；信任/ pin 没有被改动，本轮仍走完整校验。
        let decision = auto.request_manual(failed_at + Duration::from_secs(2));
        assert!(decision.is_start(), "{decision:?}");
        assert_eq!(auto.origin(), Some(OpOrigin::Manual));
    }

    #[test]
    fn continuation_respects_the_five_second_minimum_and_stops_without_progress() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let backlog = Backlog {
            outbox: 0,
            inbox: 2,
            remote_pending: 0,
        };
        let start = clock.now();
        // 必须由调度器真的启动一次（最小启动间隔才以这次为基准）。
        assert!(auto.on_startup(start).is_start());
        auto.begin_auto_round(Trigger::Startup, backlog);
        auto.note_integrated(1, 1);
        // 有进展（integrated>0）→ 续批 pending。
        let decision = auto.finish_round(
            RoundOutcome {
                success: true,
                error: None,
                deferred_by_gate: false,
                frozen: None,
            },
            Backlog {
                outbox: 0,
                inbox: 1,
                remote_pending: 0,
            },
            start + Duration::from_secs(1),
        );
        assert!(!decision.is_start());
        assert!(
            auto.scheduler().next_deadline().is_some(),
            "续批必须留一个 pending"
        );
        // 最小启动间隔 5s：4s 后还不启动，5s 后才启动。
        assert!(!matches!(
            auto.tick(start + Duration::from_secs(4)),
            Decision::Start(_)
        ));
        let mut now = start + Duration::from_secs(5);
        let mut started = false;
        for _ in 0..6 {
            if auto.tick(now).is_start() {
                started = true;
                break;
            }
            now += Duration::from_secs(1);
        }
        assert!(started, "有进展时下一批必须启动");

        // 第二轮零进展 → 暂停这一轮，如实显示剩余，不再排续批。
        auto.begin_auto_round(
            Trigger::Continuation,
            Backlog {
                outbox: 0,
                inbox: 1,
                remote_pending: 0,
            },
        );
        auto.note_integrated(0, 1);
        let decision = auto.finish_round(
            RoundOutcome {
                success: true,
                error: None,
                deferred_by_gate: false,
                frozen: None,
            },
            Backlog {
                outbox: 0,
                inbox: 1,
                remote_pending: 0,
            },
            now + Duration::from_secs(1),
        );
        assert!(matches!(decision, Decision::Idle), "零进展不排续批");
        assert!(matches!(
            auto.status().state,
            StatusState::NoProgress { remaining: 1 }
        ));
        assert!(auto.status().line(now).contains("续批暂停：无进展"));
    }

    /// 远端还有已知未拉取的事件（上一轮命中页上限）：手动轮收尾后也必须立刻续批，
    /// 不能把剩下的留给 45s 周期轮（现场回归：Prepare 一轮只拉一页，用户要点好几次同步）。
    #[test]
    fn manual_round_continues_while_remote_pages_remain() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let before = Backlog {
            outbox: 0,
            inbox: 0,
            remote_pending: 7,
        };
        let start = clock.now();
        assert!(auto.request_manual(start).is_start());
        auto.begin_manual_round(before);
        // 本轮拉走并应用了 256 条，但远端已知还有 7 条（highwater-received = 7）。
        auto.note_integrated(256, 0);
        let decision = auto.finish_round(
            RoundOutcome {
                success: true,
                ..RoundOutcome::default()
            },
            Backlog {
                outbox: 0,
                inbox: 0,
                remote_pending: 7,
            },
            start + Duration::from_secs(1),
        );
        assert!(!decision.is_start(), "收尾路径不重入派发：{decision:?}");
        assert!(
            matches!(decision, Decision::Wait(SkipReason::NotDue)),
            "必须留下续批 pending：{decision:?}"
        );
        assert!(
            auto.status().error_line().is_none(),
            "还没追平但不是失败，不能显示需要处理"
        );
        // 续批延迟（1s）后真的会启动下一轮。
        let next = auto.tick(start + Duration::from_secs(2));
        assert!(
            matches!(next, Decision::Start(Trigger::Continuation)),
            "续批必须启动下一轮：{next:?}"
        );
    }

    /// 追平（远端没有待拉取、inbox 也清空）后不排续批：避免空转。
    #[test]
    fn caught_up_round_does_not_schedule_continuation() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let start = clock.now();
        assert!(auto.request_manual(start).is_start());
        auto.begin_manual_round(Backlog {
            outbox: 0,
            inbox: 0,
            remote_pending: 3,
        });
        auto.note_integrated(3, 0);
        let decision = auto.finish_round(
            RoundOutcome {
                success: true,
                ..RoundOutcome::default()
            },
            Backlog {
                outbox: 0,
                inbox: 0,
                remote_pending: 0,
            },
            start + Duration::from_secs(1),
        );
        assert!(matches!(decision, Decision::Idle), "{decision:?}");
        assert!(
            !matches!(
                auto.tick(start + Duration::from_secs(2)),
                Decision::Start(_)
            ),
            "追平后不应再启动一轮"
        );
    }

    /// `durable_backlog` 把 durable 计数与"已知远端落后"一起读出来；读失败不阻塞。
    #[test]
    fn durable_backlog_reports_known_remote_events() {
        // 单元测试拿不到集成测试的 `CARGO_TARGET_TMPDIR`，沿用 storage 单测的固定做法：
        // 临时根放 `target/tmp`（不用 %TEMP%，本机 cargo 子进程对它无写权限）。
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("autosync-backlog-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("创建 target/tmp 下的测试根目录失败");
        let dir = tempfile::Builder::new()
            .prefix("vault-")
            .tempdir_in(&root)
            .expect("创建临时目录失败");
        let vault = menghunote_storage::Vault::open(dir.path().join("vault.sqlite3"))
            .expect("打开临时 vault 失败");

        // 新库：没有任何待办。
        assert_eq!(durable_backlog(&vault), Backlog::default());

        // 上一轮 pull 看到了远端头 7、本地只收到 3：还剩 4 条没拉下来。
        vault
            .set_meta(
                menghunote_storage::META_SYNC_RECEIVED_SEQ,
                &3u64.to_be_bytes(),
            )
            .expect("写 received");
        menghunote_storage::set_confirmed_highwater(&vault, 7).expect("写 highwater");
        let backlog = durable_backlog(&vault);
        assert_eq!(backlog.remote_pending, 4);
        assert!(backlog.has_work(), "已知远端落后也算待办");

        // 追平后归零（高水位不倒退，received 前进）。
        vault
            .set_meta(
                menghunote_storage::META_SYNC_RECEIVED_SEQ,
                &7u64.to_be_bytes(),
            )
            .expect("写 received");
        assert_eq!(durable_backlog(&vault).remote_pending, 0);
        assert!(!durable_backlog(&vault).has_work());
    }

    #[test]
    fn manual_merges_into_a_running_auto_round_and_is_never_preempted() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let backlog = Backlog {
            outbox: 1,
            inbox: 0,
            remote_pending: 0,
        };
        auto.begin_auto_round(Trigger::Startup, backlog);
        // 自动轮在跑：手动点击只合并，不派发第二条。
        assert!(auto.queue_manual());
        assert!(auto.manual_queued());
        assert_eq!(
            auto.request_manual(clock.now()),
            Decision::Wait(SkipReason::Running)
        );
        assert!(auto.take_manual_request(), "合并的请求必须能被取走");
        assert!(!auto.manual_queued());
        // 收尾成功后回到"已同步"。
        let _ = auto.finish_round(
            RoundOutcome {
                success: true,
                error: None,
                deferred_by_gate: false,
                frozen: None,
            },
            Backlog {
                outbox: 0,
                inbox: 0,
                remote_pending: 0,
            },
            clock.now(),
        );
        assert!(matches!(auto.status().state, StatusState::Synced { .. }));
        assert_eq!(auto.status().error_line(), None);
    }

    #[test]
    fn busy_after_start_does_not_leave_a_fake_running_state() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        assert_eq!(auto.tick(clock.now()), Decision::Idle);
        // 调度器已经决策 Start（模拟宿主刚被设备命令占住）。
        auto.on_startup(clock.now());
        auto.on_busy_after_start(clock.now());
        assert!(!auto.scheduler().is_running(), "没有派发就不能留在 Running");
        assert!(
            auto.scheduler().next_deadline().is_some(),
            "必须留下一条稍后重试的 pending"
        );
    }

    #[test]
    fn status_refresh_is_throttled_to_one_second() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        assert!(auto.status_refresh_due(clock.now()));
        auto.observe_backlog(
            Backlog {
                outbox: 2,
                inbox: 3,
                remote_pending: 0,
            },
            clock.now(),
        );
        assert!(!auto.status_refresh_due(clock.now()));
        assert_eq!(auto.status().outbox, 2);
        assert_eq!(auto.status().inbox, 3);
        clock.advance(Duration::from_secs(1));
        assert!(auto.status_refresh_due(clock.now()));
    }

    #[test]
    fn status_line_shows_no_progress_with_real_remaining() {
        let now = Instant::now();
        let status = SyncStatus {
            state: StatusState::NoProgress { remaining: 7 },
            inbox: 7,
            deferred: 7,
            ..SyncStatus::default()
        };
        assert_eq!(status.line(now), "已接收·待应用 7（续批暂停：无进展）");
        assert_eq!(status.error_line(), None);
    }

    #[test]
    fn stale_round_bookkeeping_can_be_recovered_without_a_real_op() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        let backlog = Backlog {
            outbox: 301,
            inbox: 15,
            remote_pending: 0,
        };
        auto.begin_auto_round(Trigger::Startup, backlog);
        assert!(auto.origin().is_some());
        assert!(auto.recover_stale_round(clock.now()));
        assert_eq!(auto.origin(), None);
        assert!(!auto.scheduler().is_running());
        assert!(matches!(auto.status().state, StatusState::Idle));
    }

    #[test]
    fn window_activation_never_leaves_scheduler_running_without_dispatch() {
        let clock = TestClock::new();
        let mut auto = auto_with(&clock, AutoSyncConfig::new().no_ticker());
        auto.observe_backlog(
            Backlog {
                outbox: 0,
                inbox: 15,
                remote_pending: 0,
            },
            clock.now(),
        );
        // 窗口激活先于第一拍 tick：必须只排队，不能把 scheduler 留在 Running。
        auto.on_activation(true, clock.now());
        assert!(
            !auto.scheduler().is_running(),
            "激活回调不能留下没有宿主派发的 Running"
        );
        // 下一拍才真正 Start，由宿主派发。
        assert!(matches!(
            auto.tick(clock.now()),
            Decision::Start(Trigger::NetworkRecovered)
        ));
    }
}
