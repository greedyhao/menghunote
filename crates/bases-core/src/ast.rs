//! Bases 表达式 AST：postfix 链 + thunk 参数（ADR 0027 §3.4，选 E2）。
//!
//! `Member` / `Index` / `Method` 的接收者是任意 `Expr`，链可任意长；
//! `PropPath` 不再是独立节点。`Arg::Thunk` 让 filter/map/reduce 的参数按元素延迟求值。

/// 字面量（`Regex` 在此只存 pattern/flags 文本，编译在求值时做）。
#[derive(Debug, Clone, PartialEq)]
pub enum Lit {
    /// `null`。
    Null,
    /// `true` / `false`。
    Bool(bool),
    /// 数字。
    Number(f64),
    /// 字符串。
    Str(String),
    /// 正则字面量 `/pattern/flags`。
    Regex { pattern: String, flags: String },
}

/// 作用域名：简单标识符（`note` / `file` / `this` / `formula` / `value` / `index` / `acc` / `values`）。
///
/// `note.x` 这类点路径由 [`Expr::Member`] 表达，不是 `ScopedName` 的一部分。
pub type ScopedName = String;

/// 一元运算符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    /// `!`。
    Not,
    /// `-`。
    Neg,
}

/// 二元运算符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `||`。
    Or,
    /// `&&`。
    And,
    /// `==`。
    Eq,
    /// `!=`。
    NotEq,
    /// `<`。
    Lt,
    /// `<=`。
    Le,
    /// `>`。
    Gt,
    /// `>=`。
    Ge,
    /// `+`。
    Add,
    /// `-`。
    Sub,
    /// `*`。
    Mul,
    /// `/`。
    Div,
    /// `%`。
    Mod,
}

/// 函数实参：`Eager` 立即求值，`Thunk` 由求值器在子环境按需求值。
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// 立即求值参数。
    Eager(Box<Expr>),
    /// 延迟求值参数（filter/map/reduce/if 分支）。
    Thunk(Box<Expr>),
}

impl Arg {
    /// 取参数内的表达式。
    #[must_use]
    pub const fn expr(&self) -> &Expr {
        match self {
            Self::Eager(expr) | Self::Thunk(expr) => expr,
        }
    }
}

/// 表达式节点。
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// 字面量。
    Lit(Lit),
    /// 标识符（含 thunk 隐式绑定）。
    Ident(ScopedName),
    /// 列表字面量 `[a, b]`。
    List(Vec<Expr>),
    /// 对象字面量 `{"k": v}`：仅保留 AST 形状，求值时 U-04 错误态。
    Object(Vec<(String, Expr)>),
    /// 一元运算。
    Unary(UnOp, Box<Expr>),
    /// 二元运算（左结合）。
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// 成员访问 `recv.name`（任意接收者）。
    Member(Box<Expr>, String),
    /// 索引访问 `recv[index]`（任意接收者）。
    Index(Box<Expr>, Box<Expr>),
    /// 方法调用 `recv.name(args)`（按接收值运行时类型分派）。
    Method(Box<Expr>, String, Vec<Arg>),
    /// 全局函数/构造器调用 `name(args)`。
    Call(String, Vec<Arg>),
}

impl Expr {
    /// AST 节点深度（叶子为 1），用于资源上限测试与断言。
    #[must_use]
    pub fn depth(&self) -> usize {
        match self {
            Self::Lit(_) | Self::Ident(_) => 1,
            Self::List(items) => 1 + items.iter().map(Self::depth).max().unwrap_or(0),
            Self::Object(entries) => {
                1 + entries
                    .iter()
                    .map(|(_, expr)| Self::depth(expr))
                    .max()
                    .unwrap_or(0)
            }
            Self::Unary(_, operand) => 1 + operand.depth(),
            Self::Binary(_, left, right) => 1 + left.depth().max(right.depth()),
            Self::Member(receiver, _) => 1 + receiver.depth(),
            Self::Index(receiver, index) => 1 + receiver.depth().max(index.depth()),
            Self::Method(receiver, _, args) => {
                1 + args
                    .iter()
                    .map(|arg| arg.expr().depth())
                    .max()
                    .unwrap_or(0)
                    .max(receiver.depth())
            }
            Self::Call(_, args) => 1 + args.iter().map(|arg| arg.expr().depth()).max().unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Arg, Expr, Lit};

    #[test]
    fn depth_counts_nested_nodes() {
        let expr = Expr::Binary(
            crate::ast::BinOp::Add,
            Box::new(Expr::Lit(Lit::Number(1.0))),
            Box::new(Expr::Lit(Lit::Number(2.0))),
        );
        assert_eq!(expr.depth(), 2);
        let list = Expr::List(vec![expr, Expr::Ident("x".to_owned())]);
        assert_eq!(list.depth(), 3);
    }

    #[test]
    fn arg_exposes_inner_expr() {
        let expr = Expr::Lit(Lit::Bool(true));
        let arg = Arg::Thunk(Box::new(expr.clone()));
        assert_eq!(arg.expr(), &expr);
    }
}
