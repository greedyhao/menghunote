//! 设置页「未引用资产」清理的 UI 状态（ADR 0019 §4 的**本机**未引用清理）。
//!
//! 真正的扫描/删除在 `menghunote-storage`：`plan_asset_gc` 只读；`purge_asset_gc`
//! 在一个 `BEGIN IMMEDIATE` 事务里重新扫描保护根，只删本机、无保护根、且
//! `orphan_since <= now - grace` 的 `assets` 字节。本模块只做**状态机 + 文案**，
//! 不读库、不 spawn、不碰 GPUI，便于单测。
//!
//! 产品边界（用户 2026-11-27 确认）：
//! - 只做**本机**清理，不碰 relay/wire/schema；
//! - 首次扫描只标记候选（`orphan_since = now`），宽限期后再删；
//! - 保护根解析失败（fail-closed）时一个字节都不删。

use menghunote_storage::{AssetGcPlan, AssetGcPurgeReport, ASSET_GC_DEFAULT_GRACE_SECS};

use crate::dev_sync::vault_size::format_bytes;

/// 设置页「未引用资产」的交互阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetGcPhase {
    /// 还没扫描过。
    #[default]
    Idle,
    /// 后台扫描中。
    Scanning,
    /// 已拿到计划，等待用户决定。
    Ready,
    /// 用户点了「清理…」，等待二次确认。
    Confirming,
    /// 后台清理中。
    Purging,
    /// 刚完成一次清理（显示结果，直到下一次扫描）。
    Done,
    /// 失败（错误原文在 `error`）。
    Failed,
}

/// 设置页「未引用资产」区域的完整状态。
#[derive(Debug, Clone, Default)]
pub struct AssetGcState {
    /// 当前阶段。
    pub phase: AssetGcPhase,
    /// 最近一次只读计划。
    pub plan: Option<AssetGcPlan>,
    /// 最近一次清理结果。
    pub report: Option<AssetGcPurgeReport>,
    /// 失败原因（错误原文，不翻译）。
    pub error: Option<String>,
}

impl AssetGcState {
    /// 开始扫描：进入 `Scanning`，清掉旧结果/错误。
    pub fn begin_scan(&mut self) {
        self.phase = AssetGcPhase::Scanning;
        self.report = None;
        self.error = None;
    }

    /// 扫描完成：保存计划并进入 `Ready`。
    pub fn scan_finished(&mut self, plan: AssetGcPlan) {
        self.phase = AssetGcPhase::Ready;
        self.plan = Some(plan);
        self.report = None;
        self.error = None;
    }

    /// 点「清理…」：只有存在可立即清理候选时才进入二次确认。
    ///
    /// 返回是否真的进入确认态（调用方据此决定要不要重绘）。
    pub fn begin_confirm(&mut self) -> bool {
        if !self.can_clean() {
            return false;
        }
        self.phase = AssetGcPhase::Confirming;
        true
    }

    /// 确认清理：进入 `Purging`。
    pub fn begin_purge(&mut self) -> bool {
        if self.phase != AssetGcPhase::Confirming {
            return false;
        }
        self.phase = AssetGcPhase::Purging;
        self.error = None;
        true
    }

    /// 清理完成：保存结果并进入 `Done`。
    pub fn purge_finished(&mut self, report: AssetGcPurgeReport) {
        self.phase = AssetGcPhase::Done;
        self.report = Some(report);
        self.error = None;
    }

    /// 失败：保留已有计划，进入 `Failed`。
    pub fn fail(&mut self, error: impl Into<String>) {
        self.phase = AssetGcPhase::Failed;
        self.error = Some(error.into());
    }

    /// 取消二次确认，回到 `Ready`。
    pub fn cancel_confirm(&mut self) {
        if self.phase == AssetGcPhase::Confirming {
            self.phase = AssetGcPhase::Ready;
        }
    }

    /// 是否正在后台跑（扫描/清理）。
    #[must_use]
    pub fn busy(&self) -> bool {
        matches!(self.phase, AssetGcPhase::Scanning | AssetGcPhase::Purging)
    }

    /// 「扫描」是否可点。
    #[must_use]
    pub fn can_scan(&self) -> bool {
        !self.busy()
    }

    /// 「清理…」是否可点：有计划、没有 fail-closed、且存在候选（首次只标记，不删除）。
    #[must_use]
    pub fn can_clean(&self) -> bool {
        matches!(self.phase, AssetGcPhase::Ready | AssetGcPhase::Confirming)
            && self
                .plan
                .as_ref()
                .is_some_and(|plan| !plan.fail_closed && plan.report.candidate_count > 0)
    }

    /// 本次清理是否只会**标记**（候选都还在宽限期，一个字节都不会删）。
    #[must_use]
    pub fn mark_only(&self) -> bool {
        self.plan.as_ref().is_some_and(|plan| {
            !plan.fail_closed && plan.report.candidate_count > 0 && plan.eligible_count == 0
        })
    }

    /// 是否处于二次确认态（显示「确认清理 / 取消」）。
    #[must_use]
    pub fn confirming(&self) -> bool {
        self.phase == AssetGcPhase::Confirming
    }

    /// 一行状态文案（固定标签走 i18n，数字/字节/错误原文不翻译）。
    #[must_use]
    pub fn status_line(&self) -> String {
        if let Some(error) = &self.error {
            return crate::ui_text::settings_asset_gc_error(error);
        }
        match self.phase {
            AssetGcPhase::Scanning => return crate::ui_text::settings_asset_gc_scanning(),
            AssetGcPhase::Purging => return crate::ui_text::settings_asset_gc_purging(),
            _ => {}
        }
        if let Some(report) = &self.report {
            if report.fail_closed {
                return crate::ui_text::settings_asset_gc_fail_closed();
            }
            // 首次清理只标记时不要显示「已清理 0 个 / 0 B」这种容易误解的行。
            if report.purged_count == 0 && report.marked_count > 0 {
                return crate::ui_text::settings_asset_gc_marked(
                    report.marked_count,
                    ASSET_GC_DEFAULT_GRACE_SECS / (24 * 60 * 60),
                );
            }
            let mut line = crate::ui_text::settings_asset_gc_done(
                report.purged_count,
                &format_bytes(report.purged_bytes),
            );
            if report.marked_count > 0 {
                line.push_str(" · ");
                line.push_str(&crate::ui_text::settings_asset_gc_marked(
                    report.marked_count,
                    ASSET_GC_DEFAULT_GRACE_SECS / (24 * 60 * 60),
                ));
            }
            return line;
        }
        let Some(plan) = &self.plan else {
            return crate::ui_text::settings_asset_gc_hint(
                ASSET_GC_DEFAULT_GRACE_SECS / (24 * 60 * 60),
            );
        };
        if plan.fail_closed {
            return crate::ui_text::settings_asset_gc_fail_closed();
        }
        if plan.report.candidate_count == 0 {
            // 没有候选：区分「真的没有资产」与「有资产但都被保护根挡住」。
            // 后者正是「附件列表里看得到、扫描却没有候选」的常见原因，必须给出计数。
            if plan.report.total_assets == 0 {
                return crate::ui_text::settings_asset_gc_empty();
            }
            return crate::ui_text::settings_asset_gc_protected(
                plan.report.total_assets,
                plan.report.protected_by_refs,
                plan.report.protected_by_versions,
                plan.report.protected_by_sync,
                plan.report.protected_by_baseline,
                plan.report.protected_by_no_bytes,
            );
        }
        // 有候选就必须显示计划，即使都还在宽限期（eligible = 0）：否则用户会以为
        // 「扫描没找到附件」，而附件列表里明明列着这些未引用资产。
        crate::ui_text::settings_asset_gc_plan(
            plan.report.candidate_count,
            &format_bytes(plan.report.candidate_bytes),
            plan.eligible_count,
            &format_bytes(plan.eligible_bytes),
            plan.within_grace_count,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use menghunote_storage::{AssetGcCandidate, AssetGcReport};

    fn plan_with(eligible: bool) -> AssetGcPlan {
        let mut report = AssetGcReport {
            candidate_count: 1,
            candidate_bytes: 2048,
            ..AssetGcReport::default()
        };
        report.candidates.push(AssetGcCandidate {
            hash: [7; 32],
            byte_len: 2048,
            media_type: Some("image/png".to_owned()),
            orphan_since: if eligible { Some(0) } else { Some(1_000) },
        });
        AssetGcPlan {
            report,
            now_unix: 2_000,
            grace_secs: 100,
            eligible_count: u64::from(eligible),
            eligible_bytes: if eligible { 2048 } else { 0 },
            within_grace_count: u64::from(!eligible),
            within_grace_bytes: if eligible { 0 } else { 2048 },
            fail_closed: false,
        }
    }

    #[test]
    fn idle_shows_hint_and_disables_clean() {
        let state = AssetGcState::default();
        assert!(state.can_scan());
        assert!(!state.can_clean());
        assert!(state.status_line().contains("7"));
    }

    #[test]
    fn first_scan_shows_plan_and_allows_marking_within_grace() {
        // 回归：首次扫描的孤儿 `orphan_since = NULL`，eligible = 0。旧实现显示
        // 「没有未引用资产」并禁用「清理…」，与「全部附件」窗口里的未引用行矛盾，
        // 而且永远无法首次标记（清理是唯一标记入口）。
        let mut state = AssetGcState::default();
        state.begin_scan();
        assert!(state.busy());
        assert!(!state.can_scan());
        state.scan_finished(plan_with(false));
        assert_eq!(state.phase, AssetGcPhase::Ready);
        assert!(state.can_clean(), "宽限期候选也必须能进入标记流程");
        assert!(state.mark_only(), "没有可立即清理候选 = 本次只标记");
        let line = state.status_line();
        assert!(line.contains('1'), "状态行必须显示候选数：{line}");
        assert!(line.contains("2048") || line.contains("2.0 KiB"), "{line}");
        assert!(state.begin_confirm());
        assert!(state.begin_purge());
        state.purge_finished(AssetGcPurgeReport {
            marked_count: 1,
            ..AssetGcPurgeReport::default()
        });
        let line = state.status_line();
        assert!(line.contains('1'), "标记结果必须显示数量：{line}");
        assert!(
            !line.contains("已清理 0"),
            "只标记时不得显示「已清理 0」：{line}"
        );
    }

    #[test]
    fn no_candidates_explains_protection_roots_instead_of_claiming_empty() {
        // 附件列表里看得到、扫描却没有候选：必须解释是被保护根挡住，而不是
        // 一句「没有未引用资产」。
        let mut report = AssetGcReport {
            total_assets: 8,
            assets_with_data: 8,
            protected_by_refs: 2,
            protected_by_versions: 5,
            protected_by_sync: 1,
            protected_by_baseline: 0,
            protected_by_no_bytes: 0,
            protected_total: 8,
            ..AssetGcReport::default()
        };
        report.candidate_count = 0;
        let plan = AssetGcPlan {
            report,
            now_unix: 2_000,
            grace_secs: 100,
            ..AssetGcPlan::default()
        };
        let mut state = AssetGcState::default();
        state.scan_finished(plan);
        assert!(!state.can_clean(), "没有候选时不能清理");
        let line = state.status_line();
        assert!(line.contains('8'), "必须显示资产总数：{line}");
        assert!(line.contains('5'), "必须显示历史版本保护数：{line}");
        assert!(!line.contains("没有未引用资产"), "不能声称没有附件：{line}");
    }

    #[test]
    fn empty_library_reports_empty_state() {
        let mut state = AssetGcState::default();
        state.scan_finished(AssetGcPlan {
            report: AssetGcReport::default(),
            now_unix: 2_000,
            grace_secs: 100,
            ..AssetGcPlan::default()
        });
        assert!(!state.can_clean());
        assert!(state.status_line().contains("没有未引用资产"));
    }

    #[test]
    fn eligible_plan_requires_confirmation_before_purge() {
        let mut state = AssetGcState::default();
        state.scan_finished(plan_with(true));
        assert!(state.can_clean());
        assert!(!state.begin_purge(), "Ready 不能直接开始清理");
        assert!(state.begin_confirm());
        assert!(state.confirming());
        assert!(state.can_clean());
        assert!(state.begin_purge());
        assert!(state.busy());
        assert!(!state.can_scan());
        state.purge_finished(AssetGcPurgeReport {
            purged_count: 1,
            purged_bytes: 2048,
            ..AssetGcPurgeReport::default()
        });
        assert_eq!(state.phase, AssetGcPhase::Done);
        assert!(state.status_line().contains("1"));
    }

    #[test]
    fn cancel_confirm_returns_to_ready_without_purging() {
        let mut state = AssetGcState::default();
        state.scan_finished(plan_with(true));
        state.begin_confirm();
        state.cancel_confirm();
        assert_eq!(state.phase, AssetGcPhase::Ready);
        assert!(!state.confirming());
    }

    #[test]
    fn fail_keeps_plan_and_shows_error() {
        let mut state = AssetGcState::default();
        state.scan_finished(plan_with(true));
        state.fail("库忙");
        assert_eq!(state.phase, AssetGcPhase::Failed);
        assert!(state.plan.is_some());
        assert!(state.status_line().contains("库忙"));
    }

    #[test]
    fn fail_closed_plan_never_enables_clean() {
        let mut plan = plan_with(true);
        plan.fail_closed = true;
        let mut state = AssetGcState::default();
        state.scan_finished(plan);
        assert!(!state.can_clean());
        assert!(!state.status_line().is_empty());
    }
}
