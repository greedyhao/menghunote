//! 轨道① lexer fuzz + U-09 `/` 消歧属性测试（ADR 0027 §7）。
//!
//! proptest 1.12 已在 Cargo.lock、仅 dev-dependency、不进产品构建。
//! 选它而非 cargo-fuzz：后者需 nightly + C 工具链，本机构建环境不满足。
//! 失败用例持久化到 `crates/bases-core/proptest-regressions/`（不写 %TEMP%）。

use menghunote_bases_core::lexer::{tokenize, TokenKind};
use proptest::prelude::*;

/// 覆盖 ASCII 符号、中文、emoji、转义与 `/` 的字符表。
const ALPHABET: &[char] = &[
    '/', '\\', '"', '\'', '(', ')', '[', ']', 'g', 'i', '1', ' ', '中', '😀', '+', '-', '*', '.',
    ',', ':',
];

/// 生成任意「可能是公式」的源码。
///
/// 用「索引 + 固定字母表」而非 `prop_oneof!(Just(char)...)`：后者在 proptest 收缩
/// Vec<char> 时对多字节字符（emoji）可能 mutate 出异常 capacity 触发巨量分配；
/// 索引策略的 shrink 始终落在 `0..ALPHABET.len()` 内，稳定且可复现。
fn arbitrary_source() -> impl Strategy<Value = String> {
    prop::collection::vec(0usize..ALPHABET.len(), 0..80).prop_map(|indices| {
        indices
            .into_iter()
            .map(|index| ALPHABET.get(index).copied().unwrap_or('/'))
            .collect()
    })
}

proptest! {
    // 失败用例持久化到 crate 内 proptest-regressions/（不写 %TEMP%）。
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: Some(std::boxed::Box::new(
            proptest::test_runner::FileFailurePersistence::WithSource("proptest-regressions"),
        )),
        .. ProptestConfig::default()
    })]

    /// 任意字节串词法化都不 panic；错误也是受控 `EvalError`，不是崩溃。
    #[test]
    fn lexer_never_panics(source in arbitrary_source()) {
        let _ = tokenize(&source);
    }

    /// 所有成功产出的 token 的 span 都落在 char 边界、且半开有序。
    #[test]
    fn spans_are_char_boundaries(source in arbitrary_source()) {
        if let Ok(tokens) = tokenize(&source) {
            for token in &tokens {
                prop_assert!(
                    source.get(token.start..token.end).is_some(),
                    "span 越界或非 char 边界：{token:?} of {source:?}"
                );
                prop_assert!(token.start <= token.end);
            }
        }
    }

    /// `/` 消歧定式一：`)` 之后的 `/` 必须是除号，绝不能吞成正则。
    #[test]
    fn slash_after_rparen_is_division(tail in "[a-zA-Z0-9 ]{0,12}") {
        let source = format!("(1)/{tail}");
        let tokens = tokenize(&source).expect("合法来源应可词法化");
        prop_assert!(
            tokens.iter().any(|token| token.kind == TokenKind::Slash),
            "右括号后必须是除号：{source:?} -> {tokens:?}"
        );
    }

    /// `/` 消歧定式二：`(` 之后紧跟 `/` 必须是正则（空 pattern 合法）。
    #[test]
    fn slash_after_lparen_is_regex(flags in "[a-zA-Z]{0,6}") {
        let source = format!("x.replace(//{flags}, \"-\")");
        let tokens = tokenize(&source).expect("空 pattern 正则应可词法化");
        prop_assert!(
            tokens
                .iter()
                .any(|token| matches!(token.kind, TokenKind::Regex { .. })),
            "左括号后必须是正则：{source:?} -> {tokens:?}"
        );
    }

    /// 正则字面量内部不再做表达式解析：pattern 中的运算符原样进入 pattern。
    #[test]
    fn regex_body_is_not_parsed(body in "[a-zA-Z0-9+\\-.*]{0,20}") {
        let source = format!("/{body}/g");
        let tokens = tokenize(&source).expect("正则字面量应可词法化");
        match &tokens[0].kind {
            TokenKind::Regex { pattern, flags } => {
                prop_assert_eq!(pattern.as_str(), body.as_str());
                prop_assert_eq!(flags.as_str(), "g");
            }
            other => prop_assert!(false, "期望正则 token，实际 {other:?}"),
        }
    }
}
