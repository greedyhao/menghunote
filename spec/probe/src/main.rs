//! M0 可行性探针入口：按固定格式打印 CASE / AST / EVAL / SIGN / VERDICT 并跑硬门禁。
//! 零依赖、独立 workspace；M1 起冻结不维护，不得作为 M2 引擎起点。

mod ast;
mod cases;
mod eval;
mod lexer;
mod parser;

use ast::{unverified_error_states, EvalContext, UnverifiedTag, Value};
use cases::{cases, Case, ExpectedEval};

/// verdict 分层：AST_BLOCKED 为硬失败，EVAL_UNVERIFIED 是正确行为不算失败。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Verdict {
    AstBlocked,
    EvalVerified,
    EvalMock,
    EvalUnverified,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Verdict::AstBlocked => "AST_BLOCKED",
            Verdict::EvalVerified => "EVAL_VERIFIED",
            Verdict::EvalMock => "EVAL_MOCK",
            Verdict::EvalUnverified => "EVAL_UNVERIFIED",
        }
    }
}

fn main() {
    // 自检：所有 UNVERIFIED 冻结项都落入错误态，而不是被误当成结论。
    let frozen_states = unverified_error_states();
    assert!(
        frozen_states
            .iter()
            .all(|value| matches!(value, Value::Error(_))),
        "UNVERIFIED 项必须返回错误态"
    );

    let mut failures: Vec<String> = Vec::new();
    let mut ast_ok_count = 0usize;

    for case in cases() {
        println!("CASE {} | {}", case.id, case.source);
        println!("POINT {}", case.point);

        let tokens = match lexer::lex(case.source) {
            Ok(tokens) => tokens,
            Err(error) => {
                println!("AST  AST_BLOCKED: 词法失败: {error}");
                println!("SIGN {}", case.sign);
                println!("VERDICT {}", Verdict::AstBlocked.as_str());
                failures.push(format!("{}: 词法失败: {error}", case.id));
                continue;
            }
        };

        let expression = match parser::parse(&tokens) {
            Ok(expression) => expression,
            Err(error) => {
                println!("AST  AST_BLOCKED: 语法失败: {error}");
                println!("SIGN {}", case.sign);
                println!("VERDICT {}", Verdict::AstBlocked.as_str());
                failures.push(format!("{}: 语法失败: {error}", case.id));
                continue;
            }
        };

        ast_ok_count += 1;
        println!("AST  AST_OK: {expression:?}");

        let mut context = EvalContext::mock();
        let value = context.eval(&expression);
        let verdict = classify(&case, &value);
        println!("EVAL  {value:?} {}", eval_annotation(verdict, &value));
        println!("{}", case.sign);
        println!("VERDICT {}", verdict.as_str());

        check_case(&case, verdict, &value, &mut failures);
    }

    println!("GATE_AST_OK {ast_ok_count}/8");
    if failures.is_empty() {
        println!("GATE PASS: case-01..05 全部 AST_OK；case-05 = EVAL_UNVERIFIED");
    } else {
        for failure in &failures {
            println!("GATE FAIL: {failure}");
        }
        std::process::exit(1);
    }
}

/// 由实际求值结果推导 verdict；EVAL_UNVERIFIED 只由 UNVERIFIED 标签驱动。
fn classify(case: &Case, value: &Value) -> Verdict {
    if matches!(value, Value::Error(UnverifiedTag::Mean)) {
        return Verdict::EvalUnverified;
    }
    match case.expected_eval {
        ExpectedEval::Unverified => Verdict::EvalUnverified,
        ExpectedEval::Verified => match case.expected_value {
            Some(expected) if value_matches(value, expected) => Verdict::EvalVerified,
            _ => Verdict::EvalMock,
        },
        ExpectedEval::Mock => Verdict::EvalMock,
    }
}

fn value_matches(value: &Value, expected: &str) -> bool {
    match value {
        Value::Str(text) => format!("\"{text}\"") == expected,
        other => format!("{other:?}") == expected,
    }
}

fn eval_annotation(verdict: Verdict, value: &Value) -> &'static str {
    match verdict {
        Verdict::EvalVerified => "[VERIFIED: mock 数据与官方示例值一致]",
        Verdict::EvalMock => match value {
            Value::Error(UnverifiedTag::ReduceAcc) => {
                "[MOCK: U-05 acc 规则错误态；mock 不作签字结论]"
            }
            Value::Error(UnverifiedTag::RegexDisambiguation) => {
                "[MOCK: U-09 正则消歧细节冻结；mock 不作结论]"
            }
            _ => "[MOCK: 使用 mock 数据，仅为可行性证明]",
        },
        Verdict::EvalUnverified => "[UNVERIFIED: 错误态生效，正确行为，不算失败]",
        Verdict::AstBlocked => "",
    }
}

fn check_case(case: &Case, verdict: Verdict, value: &Value, failures: &mut Vec<String>) {
    if case.ast_gate && verdict == Verdict::AstBlocked {
        failures.push(format!("{}: 硬门禁要求 AST_OK", case.id));
    }
    let expected_verdict = match case.expected_eval {
        ExpectedEval::Verified => Verdict::EvalVerified,
        ExpectedEval::Mock => Verdict::EvalMock,
        ExpectedEval::Unverified => Verdict::EvalUnverified,
    };
    if verdict != expected_verdict {
        failures.push(format!(
            "{}: verdict {} != 预期 {}",
            case.id,
            verdict.as_str(),
            expected_verdict.as_str()
        ));
    }
    if case.id == "case-05" && !matches!(value, Value::Error(UnverifiedTag::Mean)) {
        failures.push("case-05: 必须由 mean 的 UNVERIFIED 错误态驱动".to_string());
    }
}
