//! 资源上限常量（ADR 0027 §3.8 / §7 轨道⑤，team-lead 拍板的 Q4 数值）。
//!
//! 全部超限收敛为 `Value::Error(ResourceLimit)`，不 panic、不挂死。
//! backlinks 预算维持 `PENDING_§6-12`，本模块不编造数值/文案（M1 `BacklinksBudget` 仅留位）。

/// AST 最大嵌套深度。
pub const MAX_AST_DEPTH: usize = 128;
/// 单个 List 最大元素数。
pub const MAX_LIST_LEN: usize = 10_000;
/// 单个字符串最大字节数（`repeat()` 结果上限，防巨量分配）。
pub const MAX_STRING_BYTES: usize = 1024 * 1024;
/// 正则 pattern 最大字节数。
pub const MAX_REGEX_PATTERN_BYTES: usize = 512;
/// 正则编译 `size_limit`（1 MiB）。
pub const REGEX_SIZE_LIMIT: usize = 1024 * 1024;
/// 正则编译 `dfa_size_limit`（1 MiB）。
pub const REGEX_DFA_SIZE_LIMIT: usize = 1024 * 1024;
/// 正则 subject 最大字节数（1 MiB）。
pub const MAX_REGEX_SUBJECT_BYTES: usize = 1024 * 1024;
/// 单函数匹配次数上限。
pub const MAX_REGEX_MATCHES_PER_CALL: usize = 10_000;
/// 跨笔记 lookup 最大深度（防环：visited 集合 + 本上限双保险）。
pub const MAX_LOOKUP_DEPTH: usize = 64;
/// 单格求值步数上限。
pub const MAX_EVAL_STEPS: u64 = 100_000;

/// 求值步数计数器：每一步递归/每个函数匹配都计一次，超限即错误态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepBudget {
    remaining: u64,
}

impl Default for StepBudget {
    fn default() -> Self {
        Self::new(MAX_EVAL_STEPS)
    }
}

impl StepBudget {
    /// 以指定步数构造预算。
    #[must_use]
    pub const fn new(steps: u64) -> Self {
        Self { remaining: steps }
    }

    /// 消费一步；预算耗尽返回 `false`（调用方须立即返回错误态）。
    pub fn consume(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        true
    }

    /// 剩余步数。
    #[must_use]
    pub const fn remaining(self) -> u64 {
        self.remaining
    }

    /// 是否已耗尽。
    #[must_use]
    pub const fn exhausted(self) -> bool {
        self.remaining == 0
    }
}

#[cfg(test)]
mod tests {
    use super::{StepBudget, MAX_EVAL_STEPS};

    #[test]
    fn step_budget_never_underflows() {
        let mut budget = StepBudget::new(2);
        assert!(budget.consume());
        assert!(budget.consume());
        assert!(!budget.consume());
        assert!(budget.exhausted());
        assert_eq!(budget.remaining(), 0);
        assert_eq!(StepBudget::default().remaining(), MAX_EVAL_STEPS);
    }
}
