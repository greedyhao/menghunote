//! M2 错误态载体（ADR 0027 §3.1-7 / §3.3 / SPEC_LOCK §3）。
//!
//! core 不能依赖 storage，因此自带 [`UnverifiedTag`]；query 层用 `From` 映射到
//! `storage::UnverifiedTag`，tag code 与 M1 常量同值（U-xx）。
//!
//! 冻结项只返回错误态，不实现语义：U-02 `file.basename`、U-03 渲染值比较、
//! U-04 对象字面量、U-07 顶层裸列表 filters、U-08 并存、U-10 types.json、
//! U-12 About 页。非载明边界（reduce 空列表、mean 非数值等）一并按本应用错误态。

use thiserror::Error;

/// U-02：`file.basename` 官方两页矛盾，冻结为错误态（与 M1 常量同值）。
pub const UNVERIFIED_U02_FILE_BASENAME: &str = "U-02";
/// U-03：Html / Image / Icon 相等/比较/排序语义未载明。
pub const UNVERIFIED_U03_RENDER_COMPARISON: &str = "U-03";
/// U-04：对象字面量形态未签字。
pub const UNVERIFIED_U04_OBJECT_LITERAL: &str = "U-04";
/// U-07：顶层裸列表 filters 官方未载明。
pub const UNVERIFIED_U07_BARE_LIST_FILTER: &str = "U-07";
/// U-08：`and`/`or`/`not` 并存与 `not` 非常规形态。
pub const UNVERIFIED_U08_FILTER_COEXIST: &str = "U-08";
/// U-10：`types.json` 官方路径未载明，v1 不读取。
pub const UNVERIFIED_U10_TYPES_JSON: &str = "U-10";

/// 未核实项的错误态标识：求值器据此返回错误值，而不是猜一个结论。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnverifiedTag {
    /// 冻结清单编号（U-01..U-12）。
    pub code: &'static str,
    /// 具体上下文（字段名 / 类型名 / 表达式片段）。
    pub detail: String,
}

impl UnverifiedTag {
    /// 通用构造。
    #[must_use]
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// `file.basename` 的错误态（U-02）。
    #[must_use]
    pub fn file_basename() -> Self {
        Self::new(UNVERIFIED_U02_FILE_BASENAME, "file.basename")
    }

    /// 渲染值参与比较/排序的错误态（U-03）。
    #[must_use]
    pub fn render_comparison(type_name: &str) -> Self {
        Self::new(UNVERIFIED_U03_RENDER_COMPARISON, type_name)
    }

    /// 对象字面量求值的错误态（U-04）。
    #[must_use]
    pub fn object_literal() -> Self {
        Self::new(UNVERIFIED_U04_OBJECT_LITERAL, "object literal")
    }

    /// 顶层裸列表 filters 的错误态（U-07）。
    #[must_use]
    pub fn bare_list_filter() -> Self {
        Self::new(UNVERIFIED_U07_BARE_LIST_FILTER, "bare list filter")
    }

    /// filters 并存的错误态（U-08）。
    #[must_use]
    pub fn filter_coexist() -> Self {
        Self::new(UNVERIFIED_U08_FILTER_COEXIST, "filter coexist")
    }

    /// types.json 的错误态（U-10）。
    #[must_use]
    pub fn types_json() -> Self {
        Self::new(UNVERIFIED_U10_TYPES_JSON, "types.json")
    }
}

/// 资源上限的种类（轨道⑤：超限一律错误态，不 panic 不挂死）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceLimitKind {
    /// AST 深度超过 128。
    AstDepth,
    /// List 长度超过 10_000。
    ListLen,
    /// 字符串长度（`repeat()` 结果）超过 1 MiB。
    StringLen,
    /// 正则 pattern 超过 512 字节。
    RegexPatternLen,
    /// 正则编译超出 size limit（含 backref / lookaround 不支持）。
    RegexCompile,
    /// 正则 subject 超过 1 MiB。
    RegexSubjectLen,
    /// 单函数匹配次数超过 10_000。
    RegexMatchCount,
    /// 跨笔记 lookup 深度超过 64 或检测到环。
    LookupDepth,
    /// 单格求值步数超过 100_000。
    EvalSteps,
}

/// 求值期错误：所有业务错误都收敛为它，再由 `eval_cell` 包成 `Value::Error`。
#[derive(Debug, Clone, PartialEq, Error)]
pub enum EvalError {
    /// 未核实项（冻结七项 + 非载明边界）。
    #[error("未核实项 {code}：{detail}")]
    Unverified {
        /// 冻结编号。
        code: &'static str,
        /// 上下文。
        detail: String,
    },
    /// 资源超限。
    #[error("资源超限：{kind:?}")]
    ResourceLimit {
        /// 超限种类。
        kind: ResourceLimitKind,
    },
    /// 类型不匹配。
    #[error("类型错误：{0}")]
    TypeError(String),
    /// 未知函数（解析成 AST，求值时错误态）。
    #[error("未知函数：{0}")]
    UnknownFunction(String),
    /// 未知标识符（未绑定）。
    #[error("未知标识符：{0}")]
    UnknownIdent(String),
    /// 词法/语法错误。
    #[error("语法错误：{0}")]
    Syntax(String),
    /// 数值错误（除零、NaN 边界等）。
    #[error("数值错误：{0}")]
    Numeric(String),
    /// 索引越界。
    #[error("索引越界：{0}")]
    IndexOutOfBounds(String),
    /// 正则不受支持（backref / lookaround 等）。
    #[error("正则表达式不受支持：{0}")]
    UnsupportedRegex(String),
    /// 内部不变量失败（仅用 expect 带上下文触发）。
    #[error("内部错误：{0}")]
    Internal(String),
}

impl EvalError {
    /// 由未核实标签构造错误。
    #[must_use]
    pub fn unverified(tag: UnverifiedTag) -> Self {
        Self::Unverified {
            code: tag.code,
            detail: tag.detail,
        }
    }

    /// 由资源上限种类构造错误。
    #[must_use]
    pub fn resource(kind: ResourceLimitKind) -> Self {
        Self::ResourceLimit { kind }
    }
}

#[cfg(test)]
mod tests {
    use super::{EvalError, UnverifiedTag, UNVERIFIED_U02_FILE_BASENAME};

    #[test]
    fn frozen_codes_match_m1_constants() {
        assert_eq!(
            UnverifiedTag::file_basename().code,
            UNVERIFIED_U02_FILE_BASENAME
        );
        assert_eq!(UnverifiedTag::render_comparison("Html").code, "U-03");
        assert_eq!(UnverifiedTag::object_literal().code, "U-04");
        assert_eq!(UnverifiedTag::bare_list_filter().code, "U-07");
        assert_eq!(UnverifiedTag::filter_coexist().code, "U-08");
        assert_eq!(UnverifiedTag::types_json().code, "U-10");
    }

    #[test]
    fn error_display_is_stable() {
        let err = EvalError::unverified(UnverifiedTag::file_basename());
        assert!(err.to_string().contains("U-02"));
    }
}
