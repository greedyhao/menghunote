//! 选区上的成对符号自动补齐规则（**纯函数**，不碰 GPUI / 控制器）。
//!
//! 只有一条规则：[`selection_pair_for_typed`] 回答"选区非空时输入这个字符，另一侧
//! 该补什么"。上下文过滤（代码块/表格/HTML 行、平台打字 vs 粘贴、IME 组合）与
//! 真正产生编辑都在 app/编辑器层，本模块保持可单测。
//!
//! ## 为什么折叠 caret 不在这里配对
//!
//! 折叠 caret 的反引号配对已有专门实现（`menghunote_editor::backtick_action`，含
//! fenced block 补全与"跳过自动补的闭引号"）；其它符号若在这里给折叠 caret 补
//! 一对，会和用户"插一个左括号再自己打右括号"的习惯打架。所以
//! `selection_empty == true` 一律返回 `None`，交给既有路径。

/// 一对要补的符号（`open` 插在选区起点，`close` 插在选区终点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionPair {
    /// 左符号（插在选区起点之前）。
    pub open: &'static str,
    /// 右符号（插在选区终点之后）。
    pub close: &'static str,
}

/// 选区非空时，输入 `text` 该补的一对符号；不该补返回 `None`。
///
/// - 只接受**恰好一个字符**的输入：`(`→`)`、`[`→`]`、`{`→`}`、`<`→`>`、
///   `` ` ``→`` ` ``；其它字符返回 `None`（保持普通输入/替换）；
/// - `selection_empty == true` 一律 `None`（折叠 caret 的配对留给现有反引号逻辑，
///   其它字符保持普通输入）。
#[must_use]
pub fn selection_pair_for_typed(text: &str, selection_empty: bool) -> Option<SelectionPair> {
    if selection_empty {
        return None;
    }
    let mut chars = text.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let (open, close) = match ch {
        '(' => ("(", ")"),
        '[' => ("[", "]"),
        '{' => ("{", "}"),
        '<' => ("<", ">"),
        '`' => ("`", "`"),
        _ => return None,
    };
    Some(SelectionPair { open, close })
}

#[cfg(test)]
mod tests {
    use super::{selection_pair_for_typed, SelectionPair};

    #[test]
    fn each_supported_bracket_has_its_pair_on_non_empty_selection() {
        for (typed, open, close) in [
            ("(", "(", ")"),
            ("[", "[", "]"),
            ("{", "{", "}"),
            ("<", "<", ">"),
            ("`", "`", "`"),
        ] {
            assert_eq!(
                selection_pair_for_typed(typed, false),
                Some(SelectionPair { open, close }),
                "{typed} 在选区上必须补成对"
            );
        }
    }

    #[test]
    fn collapsed_caret_never_pairs_here() {
        // 折叠 caret 的配对交给既有反引号逻辑 / 普通输入，本规则不参与。
        assert_eq!(selection_pair_for_typed("(", true), None);
        assert_eq!(selection_pair_for_typed("`", true), None);
    }

    #[test]
    fn only_single_character_and_supported_symbols_pair() {
        assert_eq!(selection_pair_for_typed("((", false), None, "多字符不配对");
        assert_eq!(selection_pair_for_typed("", false), None, "空串不配对");
        assert_eq!(selection_pair_for_typed("a", false), None, "普通字母不配对");
        assert_eq!(selection_pair_for_typed(")", false), None, "闭符号不配对");
        assert_eq!(
            selection_pair_for_typed("（", false),
            None,
            "全角括号不配对"
        );
    }
}
