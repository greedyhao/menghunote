//! 递归下降解析器：postfix 链（Member / Index / Method）+ Thunk 参数。
//! 不解析 .base YAML；不实现类型系统与资源上限（M1/M2 范围）。

use crate::ast::{Arg, BinOp, Expr, FuncName, Lit, UnOp};
use crate::lexer::Token;

/// 需要延迟求值的函数名（ADR §3.4 / Functions 页明载 value/index/acc 绑定）。
const THUNK_CALLS: [&str; 3] = ["filter", "map", "reduce"];

/// 把 token 流解析为单个表达式；token 必须恰好耗尽。
pub fn parse(tokens: &[Token]) -> Result<Expr, String> {
    let mut parser = Parser {
        tokens,
        position: 0,
    };
    let expr = parser.parse_or()?;
    if parser.position != tokens.len() {
        return Err(format!("位置 {}: 存在多余 token", parser.position));
    }
    Ok(expr)
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn consume(&mut self, expected: &Token) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<(), String> {
        if self.consume(expected) {
            Ok(())
        } else {
            Err(format!(
                "位置 {}: 期望 {:?}，实际 {:?}",
                self.position,
                expected,
                self.peek()
            ))
        }
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while self.consume(&Token::OrOr) {
            let right = self.parse_and()?;
            left = Expr::Binary(BinOp::Or, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_equality()?;
        while self.consume(&Token::AndAnd) {
            let right = self.parse_equality()?;
            left = Expr::Binary(BinOp::And, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_comparison()?;
        loop {
            let operator = if self.consume(&Token::EqEq) {
                BinOp::Eq
            } else if self.consume(&Token::NotEq) {
                BinOp::Ne
            } else {
                break;
            };
            let right = self.parse_comparison()?;
            left = Expr::Binary(operator, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_additive()?;
        loop {
            let operator = if self.consume(&Token::Lt) {
                BinOp::Lt
            } else if self.consume(&Token::Gt) {
                BinOp::Gt
            } else if self.consume(&Token::Le) {
                BinOp::Le
            } else if self.consume(&Token::Ge) {
                BinOp::Ge
            } else {
                break;
            };
            let right = self.parse_additive()?;
            left = Expr::Binary(operator, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let operator = if self.consume(&Token::Plus) {
                BinOp::Add
            } else if self.consume(&Token::Minus) {
                BinOp::Sub
            } else {
                break;
            };
            let right = self.parse_multiplicative()?;
            left = Expr::Binary(operator, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let operator = if self.consume(&Token::Star) {
                BinOp::Mul
            } else if self.consume(&Token::Slash) {
                BinOp::Div
            } else if self.consume(&Token::Percent) {
                BinOp::Mod
            } else {
                break;
            };
            let right = self.parse_unary()?;
            left = Expr::Binary(operator, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.consume(&Token::Not) {
            return Ok(Expr::Unary(UnOp::Not, Box::new(self.parse_unary()?)));
        }
        if self.consume(&Token::Minus) {
            return Ok(Expr::Unary(UnOp::Neg, Box::new(self.parse_unary()?)));
        }
        self.parse_postfix()
    }

    /// postfix 链：任意长，接收者为任意 Expr。
    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.consume(&Token::Dot) {
                let name = match self.peek() {
                    Some(Token::Ident(name)) => {
                        let name = name.clone();
                        self.position += 1;
                        name
                    }
                    other => {
                        return Err(format!(
                            "位置 {}: `.` 后期望标识符，实际 {:?}",
                            self.position, other
                        ))
                    }
                };
                if self.peek() == Some(&Token::LParen) {
                    let args = self.parse_args(&name)?;
                    expr = Expr::Method(Box::new(expr), name, args);
                } else {
                    expr = Expr::Member(Box::new(expr), name);
                }
                continue;
            }
            if self.consume(&Token::LBracket) {
                let index = self.parse_or()?;
                self.expect(&Token::RBracket)?;
                expr = Expr::Index(Box::new(expr), Box::new(index));
                continue;
            }
            break;
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.peek().cloned() {
            Some(Token::Lit(literal)) => {
                self.position += 1;
                Ok(Expr::Lit(literal))
            }
            Some(Token::Ident(name)) => {
                self.position += 1;
                if self.peek() == Some(&Token::LParen) {
                    let args = self.parse_args(&name)?;
                    Ok(Expr::Call(FuncName(name), args))
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            Some(Token::LParen) => {
                self.position += 1;
                let inner = self.parse_or()?;
                self.expect(&Token::RParen)?;
                Ok(inner)
            }
            Some(Token::LBracket) => {
                self.position += 1;
                let mut items = Vec::new();
                if self.peek() != Some(&Token::RBracket) {
                    loop {
                        items.push(self.parse_or()?);
                        if !self.consume(&Token::Comma) {
                            break;
                        }
                    }
                }
                self.expect(&Token::RBracket)?;
                Ok(Expr::List(items))
            }
            Some(Token::LBrace) => {
                self.position += 1;
                let mut pairs = Vec::new();
                if self.peek() != Some(&Token::RBrace) {
                    loop {
                        let key = match self.peek().cloned() {
                            Some(Token::Lit(Lit::Str(value))) => {
                                self.position += 1;
                                value
                            }
                            Some(Token::Ident(value)) => {
                                self.position += 1;
                                value
                            }
                            other => {
                                return Err(format!(
                                    "位置 {}: 对象键非法: {:?}",
                                    self.position, other
                                ))
                            }
                        };
                        self.expect(&Token::Colon)?;
                        let value = self.parse_or()?;
                        pairs.push((key, value));
                        if !self.consume(&Token::Comma) {
                            break;
                        }
                    }
                }
                self.expect(&Token::RBrace)?;
                Ok(Expr::Object(pairs))
            }
            other => Err(format!(
                "位置 {}: 期望表达式起点，实际 {:?}",
                self.position, other
            )),
        }
    }

    /// 参数列表：filter / map / reduce 的参数走 Thunk，其余走 Eager。
    fn parse_args(&mut self, callee: &str) -> Result<Vec<Arg>, String> {
        self.expect(&Token::LParen)?;
        let mut args = Vec::new();
        if self.peek() != Some(&Token::RParen) {
            loop {
                let expression = Box::new(self.parse_or()?);
                let arg = if THUNK_CALLS.contains(&callee) {
                    Arg::Thunk(expression)
                } else {
                    Arg::Eager(expression)
                };
                args.push(arg);
                if !self.consume(&Token::Comma) {
                    break;
                }
            }
        }
        self.expect(&Token::RParen)?;
        Ok(args)
    }
}
