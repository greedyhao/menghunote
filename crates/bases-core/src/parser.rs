//! 递归下降 parser：postfix 链 + thunk 参数 + 深度预算（ADR 0027 §3.4）。
//!
//! 优先级（低→高）：`||` → `&&` → `== !=` → `< <= > >=` → `+ -` → `* / %`
//! → 一元 `! -` → postfix(`Member/Index/Method` 任意长链) → primary。
//! 二元左结合、postfix 左结合、一元右结合。
//!
//! 正则字面量编译不在 parser：这里只把 `/pattern/flags` 存成 [`Lit::Regex`]，
//! 编译与 backref/lookaround 拒绝在求值时由 `RegexValue::compile` 完成。

use crate::ast::{Arg, BinOp, Expr, Lit, UnOp};
use crate::error::{EvalError, ResourceLimitKind};
use crate::functions::ArgModeTable;
use crate::lexer::{tokenize, Token, TokenKind};
use crate::limits::MAX_AST_DEPTH;

/// 表达式 parser。
pub struct Parser {
    /// token 序列（末尾含 Eof）。
    tokens: Vec<Token>,
    /// 当前 token 位置。
    pos: usize,
    /// 当前递归深度（防超深 AST 爆栈）。
    depth: usize,
}

impl Parser {
    /// 从源码构造 parser 并完成词法。
    ///
    /// # Errors
    /// 词法错误返回 `EvalError::Syntax`。
    pub fn new(source: &str) -> Result<Self, EvalError> {
        Ok(Self {
            tokens: tokenize(source)?,
            pos: 0,
            depth: 0,
        })
    }

    /// 解析单个完整表达式；末尾必须恰好是 `Eof`。
    ///
    /// # Errors
    /// 语法错误 / AST 超深返回对应错误态。
    pub fn parse(mut self) -> Result<Expr, EvalError> {
        let expr = self.parse_expression()?;
        if self.current_kind() != TokenKind::Eof {
            return Err(EvalError::Syntax(format!(
                "表达式后有多余 token：{:?}",
                self.current_kind()
            )));
        }
        Ok(expr)
    }

    /// 便捷入口：解析源码串。
    ///
    /// # Errors
    /// 同 [`Self::parse`]。
    pub fn parse_source(source: &str) -> Result<Expr, EvalError> {
        Self::new(source)?.parse()
    }

    /// 进入一层递归；超过 `MAX_AST_DEPTH` 立即错误态。
    fn enter(&mut self) -> Result<(), EvalError> {
        self.depth += 1;
        if self.depth > MAX_AST_DEPTH {
            return Err(EvalError::resource(ResourceLimitKind::AstDepth));
        }
        Ok(())
    }

    /// 退出一层递归（错误路径 depth 不必精确回退：parser 一次性使用）。
    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// 当前 token 种类。
    fn current_kind(&self) -> TokenKind {
        self.tokens
            .get(self.pos)
            .map_or(TokenKind::Eof, |token| token.kind.clone())
    }

    /// 前进一个 token。
    fn advance(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }

    /// 当前 token 是否为指定种类。
    fn at(&self, kind: &TokenKind) -> bool {
        self.tokens
            .get(self.pos)
            .is_some_and(|token| &token.kind == kind)
    }

    /// 期待并消费指定 token。
    fn expect(&mut self, kind: TokenKind) -> Result<(), EvalError> {
        if self.at(&kind) {
            self.advance();
            Ok(())
        } else {
            Err(EvalError::Syntax(format!(
                "期待 {kind:?}，实际 {:?}",
                self.current_kind()
            )))
        }
    }

    /// 期待并返回一个标识符名。
    fn expect_ident(&mut self) -> Result<String, EvalError> {
        match self.current_kind() {
            TokenKind::Ident(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(EvalError::Syntax(format!("期待标识符，实际 {other:?}"))),
        }
    }

    // === 优先级阶梯（低 → 高）===

    /// `||`。
    fn parse_expression(&mut self) -> Result<Expr, EvalError> {
        self.enter()?;
        let result = self.parse_or();
        self.leave();
        result
    }

    fn parse_or(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_and()?;
        let mut count = 1usize;
        while self.at(&TokenKind::OrOr) {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Binary(BinOp::Or, Box::new(left), Box::new(right));
            count += 1;
            Self::check_chain(count)?;
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_equality()?;
        let mut count = 1usize;
        while self.at(&TokenKind::AndAnd) {
            self.advance();
            let right = self.parse_equality()?;
            left = Expr::Binary(BinOp::And, Box::new(left), Box::new(right));
            count += 1;
            Self::check_chain(count)?;
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_comparison()?;
        let mut count = 1usize;
        loop {
            let op = match self.current_kind() {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::NotEq => BinOp::NotEq,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
            count += 1;
            Self::check_chain(count)?;
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_additive()?;
        let mut count = 1usize;
        loop {
            let op = match self.current_kind() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Le => BinOp::Le,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::Ge => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let right = self.parse_additive()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
            count += 1;
            Self::check_chain(count)?;
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_multiplicative()?;
        let mut count = 1usize;
        loop {
            let op = match self.current_kind() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplicative()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
            count += 1;
            Self::check_chain(count)?;
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_unary()?;
        let mut count = 1usize;
        loop {
            let op = match self.current_kind() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
            count += 1;
            Self::check_chain(count)?;
        }
        Ok(left)
    }

    /// 一元 `!` / `-`（右结合）。
    fn parse_unary(&mut self) -> Result<Expr, EvalError> {
        self.enter()?;
        let result = self.parse_unary_inner();
        self.leave();
        result
    }

    fn parse_unary_inner(&mut self) -> Result<Expr, EvalError> {
        let op = match self.current_kind() {
            TokenKind::Bang => Some(UnOp::Not),
            TokenKind::Minus => Some(UnOp::Neg),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let operand = self.parse_unary()?;
            return Ok(Expr::Unary(op, Box::new(operand)));
        }
        self.parse_postfix()
    }

    /// postfix 链：`Member` / `Index` / `Method` 任意长、左结合。
    fn parse_postfix(&mut self) -> Result<Expr, EvalError> {
        let mut expr = self.parse_primary()?;
        let mut chain = 1usize;
        loop {
            match self.current_kind() {
                TokenKind::Dot => {
                    self.advance();
                    let name = self.expect_ident()?;
                    if self.at(&TokenKind::LParen) {
                        let args = self.parse_args(&name)?;
                        expr = Expr::Method(Box::new(expr), name, args);
                    } else {
                        expr = Expr::Member(Box::new(expr), name);
                    }
                }
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expression()?;
                    self.expect(TokenKind::RBracket)?;
                    expr = Expr::Index(Box::new(expr), Box::new(index));
                }
                _ => break,
            }
            chain += 1;
            Self::check_chain(chain)?;
        }
        Ok(expr)
    }

    /// primary：字面量 / 标识符 / 列表 / 对象 / 括号 / 全局函数调用。
    fn parse_primary(&mut self) -> Result<Expr, EvalError> {
        self.enter()?;
        let result = self.parse_primary_inner();
        self.leave();
        result
    }

    fn parse_primary_inner(&mut self) -> Result<Expr, EvalError> {
        match self.current_kind() {
            TokenKind::Number(number) => {
                self.advance();
                Ok(Expr::Lit(Lit::Number(number)))
            }
            TokenKind::Str(text) => {
                self.advance();
                Ok(Expr::Lit(Lit::Str(text)))
            }
            TokenKind::Regex { pattern, flags } => {
                self.advance();
                Ok(Expr::Lit(Lit::Regex { pattern, flags }))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Lit(Lit::Bool(true)))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Lit(Lit::Bool(false)))
            }
            TokenKind::Null => {
                self.advance();
                Ok(Expr::Lit(Lit::Null))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.at(&TokenKind::LParen) {
                    let args = self.parse_args(&name)?;
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                if !self.at(&TokenKind::RBracket) {
                    loop {
                        items.push(self.parse_expression()?);
                        if self.at(&TokenKind::Comma) {
                            self.advance();
                            if self.at(&TokenKind::RBracket) {
                                break; // 允许尾逗号
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect(TokenKind::RBracket)?;
                Ok(Expr::List(items))
            }
            TokenKind::LBrace => {
                self.advance();
                let mut entries = Vec::new();
                if !self.at(&TokenKind::RBrace) {
                    loop {
                        let key = match self.current_kind() {
                            TokenKind::Str(text) => {
                                self.advance();
                                text
                            }
                            TokenKind::Ident(name) => {
                                self.advance();
                                name
                            }
                            other => {
                                return Err(EvalError::Syntax(format!(
                                    "对象字面量的键须为字符串或标识符，实际 {other:?}"
                                )));
                            }
                        };
                        self.expect(TokenKind::Colon)?;
                        let value = self.parse_expression()?;
                        entries.push((key, value));
                        if self.at(&TokenKind::Comma) {
                            self.advance();
                            if self.at(&TokenKind::RBrace) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.expect(TokenKind::RBrace)?;
                Ok(Expr::Object(entries))
            }
            other => Err(EvalError::Syntax(format!(
                "表达式起始位置出现意外 token：{other:?}"
            ))),
        }
    }

    /// 解析 `(arg1, arg2, ...)`：用 `ArgModeTable` 决定每个参数是 Eager 还是 Thunk。
    fn parse_args(&mut self, name: &str) -> Result<Vec<Arg>, EvalError> {
        self.expect(TokenKind::LParen)?;
        let mut args = Vec::new();
        if !self.at(&TokenKind::RParen) {
            loop {
                let index = args.len();
                let expr = Box::new(self.parse_expression()?);
                args.push(ArgModeTable::wrap(name, index, expr));
                if self.at(&TokenKind::Comma) {
                    self.advance();
                    if self.at(&TokenKind::RParen) {
                        break; // 允许尾逗号
                    }
                    continue;
                }
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        Ok(args)
    }

    /// 链条长度上限（与 AST 深度同数量级，防横向爆栈式构造）。
    fn check_chain(length: usize) -> Result<(), EvalError> {
        if length > MAX_AST_DEPTH {
            Err(EvalError::resource(ResourceLimitKind::AstDepth))
        } else {
            Ok(())
        }
    }
}

/// 便捷入口：解析源码串为 AST。
///
/// # Errors
/// 同 [`Parser::parse`]。
pub fn parse(source: &str) -> Result<Expr, EvalError> {
    Parser::parse_source(source)
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::ast::{Arg, BinOp, Expr, Lit};

    /// M0 八条例式（全部应 AST_OK）。
    const CASES: [&str; 8] = [
        "note.x == \"y\" && file.hasTag(\"a\")",
        "(price / age).toFixed(2)",
        "list(project)[0].asFile().properties.status",
        "tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)",
        "values.mean().round(3)",
        "tasks.filter(value.asFile().properties.status != \"Done\").length",
        "(123).toString()",
        "\"a:b:c:d\".replace(/:/g, \"-\")",
    ];

    #[test]
    fn all_eight_signed_examples_parse() {
        for source in CASES {
            let ast = parse(source).unwrap_or_else(|err| panic!("AST_OK 失败 {source:?}: {err}"));
            assert!(ast.depth() >= 1, "{source:?}");
        }
    }

    #[test]
    fn case_02_division_and_case_08_regex() {
        let ast = parse(CASES[1]).expect("case-02");
        assert!(
            matches!(ast, Expr::Method(_, _, _)),
            "case-02 应为 toFixed 方法调用"
        );
        let ast = parse(CASES[7]).expect("case-08");
        assert!(matches!(ast, Expr::Method(_, _, _)));
    }

    #[test]
    fn thunk_positions_are_wired() {
        let ast = parse("tasks.map(value + 1).reduce(acc + value, 0)").expect("map/reduce");
        // reduce 外层：第 1 参 Thunk，第 2 参 Eager。
        let Expr::Method(reduce_receiver, reduce_name, reduce_args) = ast else {
            panic!("期望 reduce 方法");
        };
        assert_eq!(reduce_name, "reduce");
        assert!(matches!(reduce_args[0], Arg::Thunk(_)));
        assert!(matches!(reduce_args[1], Arg::Eager(_)));
        // map 是 reduce 的接收者（链式调用），其第 1 参也是 Thunk。
        let Expr::Method(_, map_name, map_args) = *reduce_receiver else {
            panic!("期望 map 方法作为 reduce 接收者");
        };
        assert_eq!(map_name, "map");
        assert!(matches!(map_args[0], Arg::Thunk(_)));
    }

    #[test]
    fn if_branches_are_thunks_condition_eager() {
        let ast = parse("if(x > 0, \"yes\", \"no\")").expect("if");
        let Expr::Call(name, args) = ast else {
            panic!("期望 if 调用");
        };
        assert_eq!(name, "if");
        assert!(matches!(args[0], Arg::Eager(_)));
        assert!(matches!(args[1], Arg::Thunk(_)));
        assert!(matches!(args[2], Arg::Thunk(_)));
    }

    #[test]
    fn postfix_chain_is_left_associative() {
        let ast = parse("a.b.c[0].d()").expect("长链");
        // 最外层是 Method(d)，其接收者是 Index，Index 接收者是 Member(b) 的 Member(c)。
        assert!(matches!(ast, Expr::Method(_, _, _)));
    }

    #[test]
    fn binary_precedence_and_associativity() {
        // 1 + 2 * 3 == 7 → 顶层是 Eq，左侧 Add，Add 右侧 Mul。
        let ast = parse("1 + 2 * 3 == 7").expect("优先级");
        let Expr::Binary(BinOp::Eq, left, _) = ast else {
            panic!("顶层应为 ==");
        };
        let Expr::Binary(BinOp::Add, _, right) = *left else {
            panic!("左侧应为 +");
        };
        assert!(matches!(*right, Expr::Binary(BinOp::Mul, _, _)));
    }

    #[test]
    fn deeply_nested_source_is_error_not_stack_overflow() {
        let source = format!("{}1{}", "(".repeat(200), ")".repeat(200));
        let err = parse(&source).expect_err("超深 AST 必须错误态");
        assert!(format!("{err}").contains("资源超限") || format!("{err}").contains("AstDepth"));
    }

    #[test]
    fn object_literal_parses_but_is_u04_at_eval() {
        // U-04 冻结的是求值语义，AST 形状仍保留。
        let ast = parse("{\"k\": 1}").expect("对象字面量 AST");
        assert!(matches!(ast, Expr::Object(_)));
    }

    #[test]
    fn regex_literal_keeps_pattern_and_flags() {
        let ast = parse("/a\\/b/gi").expect("正则字面量");
        match ast {
            Expr::Lit(Lit::Regex { pattern, flags }) => {
                assert_eq!(pattern, "a/b");
                assert_eq!(flags, "gi");
            }
            other => panic!("期望正则字面量，实际 {other:?}"),
        }
    }
}
