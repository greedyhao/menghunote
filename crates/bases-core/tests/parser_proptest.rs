//! 轨道① parser fuzz + 结构化生成属性测试（ADR 0027 §7「lexer/parser fuzz + proptest」）。
//!
//! 本文件收敛 parser 的以下性质：
//!
//! 1. 任意源码 `parse` 不 panic，结果只能是受控的 `Ok`/`Err`；`Ok` 的 AST 深度落在
//!    `1..=MAX_AST_DEPTH`（与 §7 轨道⑤ 的资源上限同口径）；
//! 2. 任意成功解析的 AST，`depth()` 受 `MAX_AST_DEPTH` 约束（叶子为 1）；
//! 3. 结构化生成器（递归 Strategy，深度 ≤4）产出的合法表达式必须解析成功：
//!    数字/字符串/标识符/列表/一元/二元/postfix 链/全局调用；
//! 4. 任意源码解析成功后，用固定 clock/rng、`NoNotes` 与默认预算调用 `eval_cell`
//!    不 panic、不挂死；结果允许任意 `Value`（含 `Value::Error`）。解析失败的源码
//!    必须收敛为 `Value::Error`，单格错误不得冒出整表。
//!
//! 另外补充一条「结构化生成源码求值」用例：结构化样本必然解析成功，保证第 4 条性质
//! 每个样本都真的进入求值器（任意字符源码命中 `Ok` 的比例很低，只靠它会几乎空跑）。
//!
//! 策略说明：`arbitrary_source` 复用 `tests/lexer_proptest.rs` 的「索引 + 固定字母表」
//! 写法，而不是 `prop_oneof!(Just(char)...)`——proptest 收缩 `Vec<char>` 时可能对
//! 多字节字符（中文/emoji）mutate 出异常容量而触发巨量分配；索引策略的 shrink 始终
//! 落在 `0..ALPHABET.len()` 内，稳定且可复现。
//!
//! 测试不依赖系统时间/系统随机源：clock 固定为 `2026-11-23T08:00:00+08:00`，rng 为
//! `FixedRng`（恒 0.5）。失败用例持久化配置与 `tests/lexer_proptest.rs` 一致
//! （crate 内相对路径，不写 `%TEMP%`）。

use menghunote_bases_core::context::{EvalContext, FixedClock, FixedRng, NoNotes, ThisRef};
use menghunote_bases_core::error::EvalError;
use menghunote_bases_core::eval::eval_cell;
use menghunote_bases_core::limits::MAX_AST_DEPTH;
use menghunote_bases_core::parser::parse;
use menghunote_bases_core::value::Value;
use proptest::prelude::*;

/// 固定时钟的现在时刻（测试不依赖系统时间）。
const CLOCK: &str = "2026-11-23T08:00:00+08:00";
/// 固定时钟的当日。
const TODAY: &str = "2026-11-23";

/// 任意源码的固定字母表：覆盖关键字字母、数字、运算符、分隔符、中文与 emoji。
const ALPHABET: &[char] = &[
    '(', ')', '[', ']', '{', '}', ',', ':', '.', '+', '-', '*', '/', '%', '!', '=', '<', '>', '&',
    '|', '"', '\'', '\\', ' ', '\n', '0', '1', '2', '5', '9', 'a', 'b', 'e', 'f', 'i', 'l', 'n',
    'o', 'r', 's', 't', 'u', 'x', '中', '😀',
];

/// 生成任意「可能是公式」的源码。
///
/// 用「索引 + 固定字母表」而非 `prop_oneof!(Just(char)...)`：后者在 proptest 收缩
/// `Vec<char>` 时对多字节字符（emoji）可能 mutate 出异常 capacity 触发巨量分配；
/// 索引策略的 shrink 始终落在 `0..ALPHABET.len()` 内，稳定且可复现。
fn arbitrary_source() -> impl Strategy<Value = String> {
    prop::collection::vec(0usize..ALPHABET.len(), 0..80).prop_map(|indices| {
        indices
            .into_iter()
            .map(|index| ALPHABET.get(index).copied().unwrap_or(' '))
            .collect()
    })
}

/// 结构化生成器可安全使用的标识符表。
///
/// 必须避开 `true` / `false` / `null`：它们在词法层直接成为 `True` / `False` / `Null`
/// token，不能出现在 `.name`、方法名或全局函数名位置（否则生成的源码不合法）。
/// 末尾保留一个中文标识符，覆盖 Unicode 标识符路径。
const IDENTIFIERS: &[&str] = &[
    "note", "file", "this", "formula", "value", "index", "acc", "values", "price", "age", "title",
    "path", "x", "y", "n", "a", "b", "项目",
];

/// 全局函数/构造器调用名：parser 不校验函数是否存在，只需是合法标识符。
const GLOBAL_FUNCTIONS: &[&str] = &[
    "if",
    "list",
    "file",
    "link",
    "date",
    "duration",
    "number",
    "max",
    "min",
    "now",
    "today",
    "random",
    "html",
    "image",
    "icon",
    "escapeHTML",
];

/// 一元运算符（`UnOp` 全集）。
const UNARY_OPS: &[&str] = &["!", "-"];

/// 二元运算符（`BinOp` 全集 13 个）。
const BINARY_OPS: &[&str] = &[
    "||", "&&", "==", "!=", "<", "<=", ">", ">=", "+", "-", "*", "/", "%",
];

/// 字符串字面量的内容字符表：包含必须转义的引号/反斜杠与控制字符。
const STRING_CHARS: &[char] = &[
    'a', 'Z', '0', ' ', '"', '\\', '\'', '\n', '\t', '中', '😀', '/', '-', ':',
];

/// 失败消息用的源码摘要：最多 240 个字符，避免超大生成串刷屏。
fn excerpt(source: &str) -> String {
    const LIMIT: usize = 240;
    let mut text: String = source.chars().take(LIMIT).collect();
    if text.len() < source.len() {
        text.push('…');
    }
    text
}

/// 用固定 clock/rng 与空笔记查找器求值单格。
///
/// 每个用例都新建 `EvalContext`（`FixedRng` 是 `Copy`；clock/rng 的借用需活到求值结束）。
fn eval_with_fixed_context(source: &str) -> Value {
    let clock = FixedClock::new(CLOCK, TODAY);
    let notes = NoNotes;
    let mut rng = FixedRng;
    let mut ctx = EvalContext::new(ThisRef::MainView, &clock, &mut rng).with_notes(&notes);
    eval_cell(source, &mut ctx)
}

/// 数字字面量：整数 + 少量小数（parser 只要求词法可解析）。
fn number_literal() -> BoxedStrategy<String> {
    prop_oneof![
        3 => (0u32..1000).prop_map(|value| value.to_string()),
        1 => (0u32..100).prop_map(|value| format!("{value}.25")),
    ]
    .boxed()
}

/// 双引号字符串字面量：对引号/反斜杠/控制字符做转义，保证产出的是合法源码。
fn string_literal() -> BoxedStrategy<String> {
    prop::collection::vec(0usize..STRING_CHARS.len(), 0..8)
        .prop_map(|indices| {
            let mut source = String::from("\"");
            for index in indices {
                let ch = STRING_CHARS.get(index).copied().unwrap_or('a');
                match ch {
                    '"' => source.push_str("\\\""),
                    '\\' => source.push_str("\\\\"),
                    '\'' => source.push_str("\\'"),
                    '\n' => source.push_str("\\n"),
                    '\t' => source.push_str("\\t"),
                    other => source.push(other),
                }
            }
            source.push('"');
            source
        })
        .boxed()
}

/// 标识符叶子（已排除关键字）。
fn ident_source() -> BoxedStrategy<String> {
    prop::sample::select(IDENTIFIERS)
        .prop_map(|name| name.to_owned())
        .boxed()
}

/// 叶子表达式：数字 / 字符串 / 标识符 / 三个字面量关键字。
fn leaf_source() -> BoxedStrategy<String> {
    prop_oneof![
        3 => number_literal(),
        3 => string_literal(),
        4 => ident_source(),
        1 => Just("true".to_owned()),
        1 => Just("false".to_owned()),
        1 => Just("null".to_owned()),
    ]
    .boxed()
}

/// 一元：`!expr` / `-expr`（右结合，语法上对任意子表达式都合法）。
fn unary_source(depth: u32) -> BoxedStrategy<String> {
    (prop::sample::select(UNARY_OPS), structured_source(depth))
        .prop_map(|(op, operand)| format!("{op}{operand}"))
        .boxed()
}

/// 二元：整体加括号，避免依赖优先级，并保证 `/` 左侧 token 可结束表达式
/// （词法器的 `/` 消歧只在 `prev_can_end_expr` 时判除号）。
fn binary_source(depth: u32) -> BoxedStrategy<String> {
    (
        prop::sample::select(BINARY_OPS),
        structured_source(depth),
        structured_source(depth),
    )
        .prop_map(|(op, left, right)| format!("({left} {op} {right})"))
        .boxed()
}

/// 列表字面量：`[a, b]`（允许空列表）。
fn list_source(depth: u32) -> BoxedStrategy<String> {
    prop::collection::vec(structured_source(depth), 0..3)
        .prop_map(|items| format!("[{}]", items.join(", ")))
        .boxed()
}

/// 全局调用：`if(...)` / `list(...)` / `file(...)` / `link(...)` 等。
fn call_source(depth: u32) -> BoxedStrategy<String> {
    (
        prop::sample::select(GLOBAL_FUNCTIONS),
        prop::collection::vec(structured_source(depth), 0..3),
    )
        .prop_map(|(name, args)| format!("{name}({})", args.join(", ")))
        .boxed()
}

/// postfix 链的单个后缀：`.name` / `[index]` / `.method(args)`。
fn postfix_step(depth: u32) -> BoxedStrategy<String> {
    prop_oneof![
        1 => prop::sample::select(IDENTIFIERS).prop_map(|name| format!(".{name}")),
        1 => structured_source(depth).prop_map(|index| format!("[{index}]")),
        1 => (
            prop::sample::select(IDENTIFIERS),
            prop::collection::vec(structured_source(depth), 0..3),
        )
            .prop_map(|(name, args)| format!(".{name}({})", args.join(", "))),
    ]
    .boxed()
}

/// postfix 链：基座统一加括号（`(base).name[0].m(...)`），避免数字字面量后接 `.`
/// 被词法器吞成小数（如 `1.toString` 会先扫成 `1.`），同时保持任意长链。
fn postfix_source(depth: u32) -> BoxedStrategy<String> {
    (
        structured_source(depth),
        prop::collection::vec(postfix_step(depth), 1..4),
    )
        .prop_map(|(base, steps)| {
            let mut source = format!("({base})");
            for step in steps {
                source.push_str(&step);
            }
            source
        })
        .boxed()
}

/// 结构化表达式生成器：递归深度 ≤4（`depth=0` 只出叶子）。
fn structured_source(depth: u32) -> BoxedStrategy<String> {
    if depth == 0 {
        return leaf_source();
    }
    prop_oneof![
        6 => leaf_source(),
        1 => unary_source(depth - 1),
        3 => binary_source(depth - 1),
        2 => list_source(depth - 1),
        2 => postfix_source(depth - 1),
        2 => call_source(depth - 1),
    ]
    .boxed()
}

proptest! {
    // 失败用例持久化到 crate 内相对路径（不写 %TEMP%），配置与 tests/lexer_proptest.rs 一致。
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: Some(std::boxed::Box::new(
            proptest::test_runner::FileFailurePersistence::WithSource("proptest-regressions"),
        )),
        .. ProptestConfig::default()
    })]

    /// 任意源码 parse 不 panic：结果只能是受控的 `Ok`/`Err`；`Ok` 时 AST 深度合理。
    #[test]
    fn parse_never_panics(source in arbitrary_source()) {
        match parse(&source) {
            Ok(ast) => {
                let depth = ast.depth();
                prop_assert!(
                    (1..=MAX_AST_DEPTH).contains(&depth),
                    "解析成功的 AST 深度必须落在 1..={MAX_AST_DEPTH}，实际 depth={depth}，源码={:?}",
                    excerpt(&source)
                );
            }
            Err(err) => prop_assert!(
                matches!(&err, EvalError::Syntax(_) | EvalError::ResourceLimit { .. }),
                "parse 的 Err 只能是 Syntax/ResourceLimit 受控错误，实际 {err:?}，源码={:?}",
                excerpt(&source)
            ),
        }
    }

    /// 任意成功解析的 AST：`depth()` 在 `1..=MAX_AST_DEPTH`（叶子恒为 1）。
    #[test]
    fn ast_depth_within_limit(source in arbitrary_source()) {
        if let Ok(ast) = parse(&source) {
            let depth = ast.depth();
            prop_assert!(
                depth >= 1,
                "AST 深度至少为 1（叶子），实际 depth={depth}，源码={:?}",
                excerpt(&source)
            );
            prop_assert!(
                depth <= MAX_AST_DEPTH,
                "AST 深度超限：depth={depth}，上限={MAX_AST_DEPTH}，源码={:?}",
                excerpt(&source)
            );
        }
    }

    /// 结构化生成器（深度 ≤4）产出的源码必须是合法表达式：`parse` 必须 `Ok`。
    #[test]
    fn structured_source_always_parses(source in structured_source(4)) {
        let parsed = parse(&source);
        prop_assert!(
            parsed.is_ok(),
            "结构化生成的合法源码解析失败：{:?}，源码={:?}",
            parsed.as_ref().err(),
            excerpt(&source)
        );
        if let Ok(ast) = &parsed {
            let depth = ast.depth();
            prop_assert!(
                (1..=MAX_AST_DEPTH).contains(&depth),
                "生成源码的 AST 深度越界：depth={depth}，源码={:?}",
                excerpt(&source)
            );
        }
    }

    /// 任意源码 parse 成功后，固定 clock/rng、`NoNotes` 与默认预算下 `eval_cell`
    /// 不 panic、不挂死；结果允许任意 `Value`（含 `Value::Error`）。
    #[test]
    fn eval_after_parse_never_panics(source in arbitrary_source()) {
        if parse(&source).is_ok() {
            let value = eval_with_fixed_context(&source);
            // 值语义不作断言；错误态必须带可读消息，便于定位（不是空壳错误）。
            if let Value::Error(err) = &value {
                prop_assert!(
                    !err.to_string().is_empty(),
                    "错误态的 Display 不应为空，源码={:?}",
                    excerpt(&source)
                );
            }
        } else {
            // parse 失败的源码必须收敛为错误态（单格隔离），不能 panic/挂死。
            let value = eval_with_fixed_context(&source);
            prop_assert!(
                value.is_error(),
                "解析失败的源码求值必须是 Value::Error，实际 {value:?}，源码={:?}",
                excerpt(&source)
            );
        }
    }

    /// 补充用例：结构化生成源码必然解析成功，保证求值路径每个样本都真的执行。
    #[test]
    fn structured_source_eval_never_panics(source in structured_source(4)) {
        let value = eval_with_fixed_context(&source);
        if let Value::Error(err) = &value {
            prop_assert!(
                !err.to_string().is_empty(),
                "错误态的 Display 不应为空，源码={:?}",
                excerpt(&source)
            );
        }
    }
}
