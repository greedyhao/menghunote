//! 函数表与 **ArgModeTable 单一来源**（ADR 0027 §3.4 / SPEC_LOCK §2）。
//!
//! parser 与 eval 共用同一张表决定每个实参是 `Eager` 还是 `Thunk`，避免漂移：
//! - `if` 的 trueResult / falseResult → Thunk（condition Eager）；
//! - `filter` / `map` / `reduce` 第 1 参 → Thunk，`reduce` 第 2 参（初值）→ Eager；
//! - 其余函数 / 未知函数默认 Eager（求值时若函数名未知 → UnknownFunction 错误态）。

use crate::ast::Arg;

/// 实参求值模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgMode {
    /// 立即求值。
    Eager,
    /// 延迟求值（在注入 value/index/acc 的子环境中按需求值）。
    Thunk,
}

/// 实参模式表：parser 与 eval 的唯一权威来源。
pub struct ArgModeTable;

impl ArgModeTable {
    /// 查询函数 `name` 的第 `index` 个参数（0-based）的求值模式。
    ///
    /// 未知函数一律 `Eager`（解析成 AST，求值时 UnknownFunction 错误态）。
    #[must_use]
    pub fn mode(name: &str, index: usize) -> ArgMode {
        match name {
            // if(condition, trueResult, falseResult?) —— 分支惰性（U-06）。
            "if" => {
                if index >= 1 {
                    ArgMode::Thunk
                } else {
                    ArgMode::Eager
                }
            }
            // filter/map 的第 1 参是元素表达式；reduce 第 1 参是累加表达式。
            "filter" | "map" | "reduce" => {
                if index == 0 {
                    ArgMode::Thunk
                } else {
                    ArgMode::Eager
                }
            }
            _ => ArgMode::Eager,
        }
    }

    /// 参数是否应解析为 `Arg::Thunk`。
    #[must_use]
    pub fn is_thunk(name: &str, index: usize) -> bool {
        matches!(Self::mode(name, index), ArgMode::Thunk)
    }

    /// 把表达式按模式包装成 `Arg`（parser 与 eval 共用）。
    #[must_use]
    pub fn wrap(name: &str, index: usize, expr: Box<crate::ast::Expr>) -> Arg {
        if Self::is_thunk(name, index) {
            Arg::Thunk(expr)
        } else {
            Arg::Eager(expr)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ArgMode, ArgModeTable};

    #[test]
    fn thunk_positions_match_spec() {
        assert_eq!(ArgModeTable::mode("if", 0), ArgMode::Eager);
        assert_eq!(ArgModeTable::mode("if", 1), ArgMode::Thunk);
        assert_eq!(ArgModeTable::mode("if", 2), ArgMode::Thunk);
        assert_eq!(ArgModeTable::mode("filter", 0), ArgMode::Thunk);
        assert_eq!(ArgModeTable::mode("map", 0), ArgMode::Thunk);
        assert_eq!(ArgModeTable::mode("reduce", 0), ArgMode::Thunk);
        assert_eq!(ArgModeTable::mode("reduce", 1), ArgMode::Eager);
        assert_eq!(ArgModeTable::mode("round", 0), ArgMode::Eager);
        assert_eq!(ArgModeTable::mode("unknown_fn", 0), ArgMode::Eager);
    }
}
