//! 按词选择的共享规则（正文与标题/文件名输入框共用）。
//!
//! 规则只有一条：[`word_range_at`] 在给定文本里求双击位置所在"词"的字节区间。
//! 正文（[`crate::editor::view::EditorView::begin_word_selection`]）与侧栏重命名/
//! 笔记标题（`crate::sidebar_rename::RenameInput`）都调它——两份实现漂移的代价是
//! "正文双击选的词"和"标题双击选的词"不一致，用户能立刻看出来。
//!
//! 纯函数、不碰 GPUI 与编辑器状态，便于单测。

/// 双击选词：返回 `byte` 所在连续词字符的字节区间。
///
/// 词字符 = Unicode alphanumeric 或 `_`；标点/空白/emoji 作为分隔符（emoji 不是
/// alphanumeric，双击它只会选它自己的 grapheme 边界）。
///
/// `byte` 会先夹到 `text.len()`；调用方（输入框/正文）负责把它吸附到 grapheme
/// 边界，本函数不再做 grapheme 运算。
pub(crate) fn word_range_at(text: &str, byte: usize) -> (usize, usize) {
    let byte = byte.min(text.len());
    // 双击位置本身不是词字符（空白/标点/emoji）：只选这一个完整字符，
    // 不要向左右吃掉相邻单词。
    if let Some(current) = text[byte..].chars().next() {
        if !is_word_char(current) {
            return (byte, byte + current.len_utf8());
        }
    }
    let mut start = byte;
    while start > 0 {
        let Some(prev) = text[..start].chars().next_back() else {
            break;
        };
        if !is_word_char(prev) {
            break;
        }
        start -= prev.len_utf8();
    }
    let mut end = byte;
    while end < text.len() {
        let Some(next) = text[end..].chars().next() else {
            break;
        };
        if !is_word_char(next) {
            break;
        }
        end += next.len_utf8();
    }
    if start == end {
        // 空文本/文件末尾：至少给一个可见字符（或保持空）。
        if let Some(prev) = text[..byte].chars().next_back() {
            start = byte - prev.len_utf8();
        }
    }
    (start, end)
}

/// 词字符：字母 / 数字 / `_`（CJK 属 alphanumeric，因此中文连续字算一个词）。
pub(crate) fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

#[cfg(test)]
mod tests {
    #[test]
    fn double_click_word_range_handles_cjk_ascii_and_punctuation() {
        let text = "项目Alpha beta";
        let start = text.find("Alpha").unwrap();
        let (s, e) = super::word_range_at(text, start + 2);
        assert_eq!(
            &text[s..e],
            "项目Alpha",
            "CJK + ASCII 连续 alphanumeric 视为一个词"
        );
        let space = text.find(' ').unwrap();
        let (s, e) = super::word_range_at(text, space);
        assert_eq!(&text[s..e], " ", "空白双击至少选中一个字符");
        let (s, e) = super::word_range_at("😀x", 0);
        assert_eq!(&[s, e], &[0, 4], "emoji 不是词字符，双击只选自身");
    }

    #[test]
    fn double_click_word_range_handles_document_edges() {
        assert_eq!(super::word_range_at("", 0), (0, 0), "空文本不 panic");
        let text = "abc";
        assert_eq!(super::word_range_at(text, 3), (0, 3), "末尾双击选整个词");
        assert_eq!(
            super::word_range_at("a b", 2),
            (2, 3),
            "末尾的标点/词选自身"
        );
    }

    #[test]
    fn underscore_is_part_of_a_word() {
        let text = "foo_bar baz";
        assert_eq!(super::word_range_at(text, 2), (0, 7));
    }
}
