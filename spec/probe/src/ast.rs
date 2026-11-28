//! AST 与值的最小骨架（M0 探针专用，M2 不得复制本文件）。
//! 不变量：Member / Index / Method 的接收者是任意 Expr，链可任意长；PropPath 不是节点。

use std::collections::BTreeMap;

/// 字面量。Regex 字面量在词法阶段完成 `/` 消歧后进入 AST。
#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Regex { body: String, flags: String },
}

/// 二元运算符。
#[derive(Clone, Debug, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
}

/// 一元运算符。
#[derive(Clone, Debug, PartialEq)]
pub enum UnOp {
    Not,
    Neg,
}

/// 全局函数名（if / file / list / image 等）。
#[derive(Clone, Debug, PartialEq)]
pub struct FuncName(pub String);

/// 实参：Eager 立即求值，Thunk 在子环境延迟求值。
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Eager(Box<Expr>),
    Thunk(Box<Expr>),
}

/// 表达式节点：postfix 链 + thunk 参数。
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Lit(Lit),
    Ident(String),
    List(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Method(Box<Expr>, String, Vec<Arg>),
    Call(FuncName, Vec<Arg>),
}

/// UNVERIFIED 项标签：命中即返回 Error，绝不产出签字结论。
#[derive(Clone, Debug, PartialEq)]
pub enum UnverifiedTag {
    Mean,
    Basename,
    ReduceAcc,
    NestedThunkShadowing,
    RegexDisambiguation,
    IfShortCircuit,
    ObjectLiteral,
    RenderValueComparison,
}

/// mock 求值的最小值域（不是 M2 的完整 Value 类型系统）。
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    List(Vec<Value>),
    Object(BTreeMap<String, Value>),
    Unknown,
    Error(UnverifiedTag),
}

/// 一层作用域帧：thunk 每次在子环境求值。
#[derive(Clone, Debug, Default)]
pub struct ScopeFrame {
    pub bindings: BTreeMap<String, Value>,
}

/// 求值上下文：notes / scope / budget。
#[derive(Clone, Debug)]
pub struct EvalContext {
    pub notes: BTreeMap<String, BTreeMap<String, Value>>,
    pub scope: Vec<ScopeFrame>,
    pub budget: usize,
}

/// 全部 UNVERIFIED 冻结项的错误态映射：M0 只证明它们都能落入 `Value::Error`，
/// 不产出任何签字结论；M2 不得复制本函数。
pub fn unverified_error_states() -> [Value; 8] {
    [
        Value::Error(UnverifiedTag::Mean),
        Value::Error(UnverifiedTag::Basename),
        Value::Error(UnverifiedTag::ReduceAcc),
        Value::Error(UnverifiedTag::NestedThunkShadowing),
        Value::Error(UnverifiedTag::RegexDisambiguation),
        Value::Error(UnverifiedTag::IfShortCircuit),
        Value::Error(UnverifiedTag::ObjectLiteral),
        Value::Error(UnverifiedTag::RenderValueComparison),
    ]
}

impl Default for EvalContext {
    /// 构造带最小 mock 数据的上下文；price=100 / age=10 使 case-02 得到 100/10 -> "10.00"。
    fn default() -> Self {
        let mut note = BTreeMap::new();
        note.insert("x".to_string(), Value::Str("y".to_string()));
        note.insert("price".to_string(), Value::Number(100.0));
        note.insert("age".to_string(), Value::Number(10.0));

        let mut notes = BTreeMap::new();
        notes.insert("current".to_string(), note);

        Self {
            notes,
            scope: Vec::new(),
            budget: 4096,
        }
    }
}
