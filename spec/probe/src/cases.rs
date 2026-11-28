//! 8 条官方例式，与 spec/fixtures/expressions/case-01..08.yaml 同源（id + source 一致）。

/// 期望的求值分层 verdict。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExpectedEval {
    Verified,
    Mock,
    Unverified,
}

/// 一条例式及其签字说明。
#[derive(Clone, Debug)]
pub struct Case {
    pub id: &'static str,
    pub source: &'static str,
    pub expected_eval: ExpectedEval,
    /// 仅 EVAL_VERIFIED 用例填写，供 main 校验 mock 求值确实得到官方示例值。
    pub expected_value: Option<&'static str>,
    pub sign: &'static str,
    pub point: &'static str,
    /// case-01..05 为 M0 硬门禁：AST 必须全部 AST_OK。
    pub ast_gate: bool,
}

/// 返回全部 8 条例式，顺序与 fixtures 一致。
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "case-01",
            source: r#"note.x == "y" && file.hasTag("a")"#,
            expected_eval: ExpectedEval::Mock,
            expected_value: None,
            sign: "SIGN SIGNED（方法调用签名已签字）",
            point: "Method on Ident",
            ast_gate: true,
        },
        Case {
            id: "case-02",
            source: r#"(price / age).toFixed(2)"#,
            expected_eval: ExpectedEval::Verified,
            expected_value: Some("\"10.00\""),
            sign: "SIGN P0_SIGNED（toFixed 边界已签字）",
            point: "括号 + 除号 + 链；100/10 -> \"10.00\"",
            ast_gate: true,
        },
        Case {
            id: "case-03",
            source: "list(project)[0].asFile().properties.status",
            expected_eval: ExpectedEval::Mock,
            expected_value: None,
            sign: "SIGN P0_SIGNED（asFile / properties 已签字）",
            point: "调用结果上的 Index / 任意长链（核心）",
            ast_gate: true,
        },
        Case {
            id: "case-04",
            source: "tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)",
            expected_eval: ExpectedEval::Mock,
            expected_value: None,
            sign: "SIGN P0_SIGNED；U-05 acc 规则错误态，mock 不作结论",
            point: "嵌套 thunk + 作用域环境（核心）",
            ast_gate: true,
        },
        Case {
            id: "case-05",
            source: "values.mean().round(3)",
            expected_eval: ExpectedEval::Unverified,
            expected_value: None,
            sign: "SIGN UNVERIFIED（U-01 mean 无官方签名，错误态生效）",
            point: "mean 无签名 -> EVAL_UNVERIFIED（正确行为，不算失败）",
            ast_gate: true,
        },
        Case {
            id: "case-06",
            source: r#"tasks.filter(value.asFile().properties.status != "Done").length"#,
            expected_eval: ExpectedEval::Mock,
            expected_value: None,
            sign: "SIGN P0_SIGNED（filter thunk 已签字）",
            point: "filter 参数走 Thunk + length",
            ast_gate: false,
        },
        Case {
            id: "case-07",
            source: "(123).toString()",
            expected_eval: ExpectedEval::Verified,
            expected_value: Some("\"123\""),
            sign: "SIGN P0_SIGNED（toString 已签字）",
            point: "接收者是 Lit（字面量方法调用）",
            ast_gate: false,
        },
        Case {
            id: "case-08",
            source: r#""a:b:c:d".replace(/:/g, "-")"#,
            expected_eval: ExpectedEval::Mock,
            expected_value: None,
            sign: "SIGN P0_SIGNED；U-09 正则消歧细节冻结，mock 不作结论",
            point: "正则字面量 + \"/\" 除号/正则消歧（关键词法用例）",
            ast_gate: false,
        },
    ]
}
