//! Bases 表达式词法（ADR 0027 §3.4-4 / U-09 解冻启发式）。
//!
//! 两套 span 口径不能混：这里的 span 相对**公式源码串**；M1 `ByteRange` 相对
//! `notes.body_md`。均为 UTF-8 半开字节区间，落在 char 边界，含中文/emoji 不 panic。
//!
//! `/` 消歧：`prev_can_end_expr` 初值 `false`（表达式起始位置），遇 `/` 时
//!
//! - `false` → 正则扫描（读至下一个未转义 `/`，吞 `[a-zA-Z]*` flags，`\/` 转义，`//` 空 pattern 合法）；
//! - `true` → 除号。
//!
//! 正则体只做定界与转义，不解析表达式；实际编译交 `RegexValue::compile`。

use crate::error::EvalError;

/// 词法 token 种类。
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// 数字字面量。
    Number(f64),
    /// 字符串字面量（已解转义）。
    Str(String),
    /// 正则字面量（pattern 已解 `\/`，flags 原样）。
    Regex { pattern: String, flags: String },
    /// 标识符（含 thunk 绑定名 value/index/acc/values）。
    Ident(String),
    /// `true`。
    True,
    /// `false`。
    False,
    /// `null`。
    Null,
    /// `(`。
    LParen,
    /// `)`。
    RParen,
    /// `[`。
    LBracket,
    /// `]`。
    RBracket,
    /// `{`（对象字面量：解析成 AST，求值时 U-04 错误态）。
    LBrace,
    /// `}`。
    RBrace,
    /// `,`。
    Comma,
    /// `:`。
    Colon,
    /// `.`。
    Dot,
    /// `+`。
    Plus,
    /// `-`。
    Minus,
    /// `*`。
    Star,
    /// `/`（除号；正则由独立分支产出）。
    Slash,
    /// `%`。
    Percent,
    /// `!`。
    Bang,
    /// `==`。
    EqEq,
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
    /// `&&`。
    AndAnd,
    /// `||`。
    OrOr,
    /// 输入结束哨兵。
    Eof,
}

impl TokenKind {
    /// 该 token 是否可结束一个表达式（决定下一个 `/` 是除号还是正则定界符）。
    #[must_use]
    pub const fn can_end_expr(&self) -> bool {
        matches!(
            self,
            Self::Number(_)
                | Self::Str(_)
                | Self::Regex { .. }
                | Self::Ident(_)
                | Self::True
                | Self::False
                | Self::Null
                | Self::RParen
                | Self::RBracket
                | Self::RBrace
        )
    }
}

/// 带 UTF-8 半开字节 span 的 token。
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// token 种类。
    pub kind: TokenKind,
    /// 起始字节（含），相对公式源码串。
    pub start: usize,
    /// 结束字节（不含），相对公式源码串。
    pub end: usize,
}

/// 表达式词法器。
pub struct Lexer<'a> {
    /// 公式源码串。
    source: &'a str,
    /// 当前字节位置（始终落在 char 边界）。
    pos: usize,
    /// 前一个有效 token 是否可结束表达式；初值 `false` → 起始 `/` 判正则。
    prev_can_end_expr: bool,
}

impl<'a> Lexer<'a> {
    /// 构造词法器。
    #[must_use]
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            prev_can_end_expr: false,
        }
    }

    /// 当前 pos 处的字符（pos 越界返回 `None`）。
    fn peek_char(&self) -> Option<char> {
        self.source.get(self.pos..)?.chars().next()
    }

    /// 当前字节。
    fn peek_byte(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    /// 下一字节。
    fn peek_byte_at(&self, offset: usize) -> Option<u8> {
        self.source.as_bytes().get(self.pos + offset).copied()
    }

    /// 把源码切成 token 序列（末尾含 `Eof`）。
    ///
    /// # Errors
    /// 未闭合字符串 / 正则、未知字符返回 `EvalError::Syntax`。
    pub fn tokenize(mut self) -> Result<Vec<Token>, EvalError> {
        let mut tokens = Vec::new();
        loop {
            let token = self.next_token()?;
            let is_eof = token.kind == TokenKind::Eof;
            tokens.push(token);
            if is_eof {
                break;
            }
        }
        Ok(tokens)
    }

    /// 产出一个 token 并更新 `prev_can_end_expr`。
    fn next_token(&mut self) -> Result<Token, EvalError> {
        // 跳过空白（含换行），全部落在 char 边界。
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let start = self.pos;
        let kind = self.scan_kind()?;
        let end = self.pos;
        // 防御：任何非 EOF token 都必须推进 pos，否则 tokenize 会无限 push 直至 OOM。
        if kind != TokenKind::Eof && end == start {
            return Err(EvalError::Syntax(format!(
                "词法器停滞在字节 {start}（字符 {:?}）",
                self.peek_char()
            )));
        }
        self.prev_can_end_expr = kind.can_end_expr();
        Ok(Token { kind, start, end })
    }

    /// 扫描单个 token 的内容（不负责空白与标志更新）。
    fn scan_kind(&mut self) -> Result<TokenKind, EvalError> {
        let Some(byte) = self.peek_byte() else {
            return Ok(TokenKind::Eof);
        };
        if byte.is_ascii_digit()
            || (byte == b'.'
                && self
                    .peek_byte_at(1)
                    .is_some_and(|next| next.is_ascii_digit()))
        {
            return self.scan_number();
        }
        if byte == b'\'' || byte == b'"' {
            return self.scan_string(byte);
        }
        if byte == b'/' {
            return if self.prev_can_end_expr {
                self.pos += 1;
                Ok(TokenKind::Slash)
            } else {
                self.scan_regex()
            };
        }
        if byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii() {
            return self.scan_identifier();
        }
        self.scan_operator()
    }

    /// 数字：`123` / `1.5` / `.5`（第二个 `.` 留给后续 token，由 parser 报错）。
    fn scan_number(&mut self) -> Result<TokenKind, EvalError> {
        let mut text = String::new();
        while let Some(byte) = self.peek_byte() {
            if byte.is_ascii_digit() {
                text.push(byte as char);
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.peek_byte() == Some(b'.') {
            text.push('.');
            self.pos += 1;
            while let Some(byte) = self.peek_byte() {
                if byte.is_ascii_digit() {
                    text.push(byte as char);
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        let number = text
            .parse::<f64>()
            .map_err(|err| EvalError::Syntax(format!("数字字面量 {text:?} 解析失败：{err}")))?;
        Ok(TokenKind::Number(number))
    }

    /// 字符串：单/双引号，支持 `\n \t \r \\ \" \'` 与未知转义保留反斜杠。
    fn scan_string(&mut self, quote: u8) -> Result<TokenKind, EvalError> {
        let quote_char = quote as char;
        self.pos += 1; // 吃掉起始引号
        let mut value = String::new();
        loop {
            let Some(ch) = self.peek_char() else {
                return Err(EvalError::Syntax("字符串字面量未闭合".to_owned()));
            };
            self.pos += ch.len_utf8();
            match ch {
                c if c == quote_char => break,
                '\\' => {
                    let Some(escaped) = self.peek_char() else {
                        return Err(EvalError::Syntax("字符串转义未闭合".to_owned()));
                    };
                    self.pos += escaped.len_utf8();
                    match escaped {
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        'r' => value.push('\r'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        '\'' => value.push('\''),
                        other => {
                            value.push('\\');
                            value.push(other);
                        }
                    }
                }
                other => value.push(other),
            }
        }
        Ok(TokenKind::Str(value))
    }

    /// 正则：`/pattern/flags`；`\/` 解成 `/`，其它转义保留给 regex crate。
    fn scan_regex(&mut self) -> Result<TokenKind, EvalError> {
        self.pos += 1; // 吃掉起始 `/`
        let mut pattern = String::new();
        loop {
            let Some(ch) = self.peek_char() else {
                return Err(EvalError::Syntax(
                    "正则字面量未闭合（缺少结尾 `/`）".to_owned(),
                ));
            };
            self.pos += ch.len_utf8();
            if ch == '\\' {
                let Some(escaped) = self.peek_char() else {
                    return Err(EvalError::Syntax("正则转义未闭合".to_owned()));
                };
                self.pos += escaped.len_utf8();
                if escaped == '/' {
                    pattern.push('/');
                } else {
                    pattern.push('\\');
                    pattern.push(escaped);
                }
                continue;
            }
            if ch == '/' {
                break;
            }
            pattern.push(ch);
        }
        let mut flags = String::new();
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_alphabetic() {
                flags.push(ch);
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        Ok(TokenKind::Regex { pattern, flags })
    }

    /// 标识符：Unicode 字母/数字/`_`（属性名含中文也不 panic）。
    ///
    /// 首字符可能是 emoji 等非「字母数字」的 Unicode 字符：此时循环体一次都不
    /// 执行会让 `pos` 停滞、tokenize 死循环（proptest 抓到过）。因此无条件先消费
    /// 首字符，再继续吸收后续字母数字；保证每个 token 至少前进一个 char。
    fn scan_identifier(&mut self) -> Result<TokenKind, EvalError> {
        let mut name = String::new();
        if let Some(first) = self.peek_char() {
            name.push(first);
            self.pos += first.len_utf8();
        }
        while let Some(ch) = self.peek_char() {
            if ch.is_alphanumeric() || ch == '_' {
                name.push(ch);
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        Ok(match name.as_str() {
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            _ => TokenKind::Ident(name),
        })
    }

    /// 运算符与标点（两字符优先匹配）。
    fn scan_operator(&mut self) -> Result<TokenKind, EvalError> {
        let current = self.peek_byte().unwrap_or_default();
        let next = self.peek_byte_at(1);
        let two = match (current, next) {
            (b'=', Some(b'=')) => Some(TokenKind::EqEq),
            (b'!', Some(b'=')) => Some(TokenKind::NotEq),
            (b'<', Some(b'=')) => Some(TokenKind::Le),
            (b'>', Some(b'=')) => Some(TokenKind::Ge),
            (b'&', Some(b'&')) => Some(TokenKind::AndAnd),
            (b'|', Some(b'|')) => Some(TokenKind::OrOr),
            _ => None,
        };
        if let Some(token) = two {
            self.pos += 2;
            return Ok(token);
        }
        self.pos += 1;
        Ok(match current {
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b',' => TokenKind::Comma,
            b':' => TokenKind::Colon,
            b'.' => TokenKind::Dot,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'%' => TokenKind::Percent,
            b'!' => TokenKind::Bang,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            other => {
                return Err(EvalError::Syntax(format!(
                    "未知字符 `{}`（字节 {other}）",
                    other as char
                )));
            }
        })
    }
}

/// 便捷入口：词法分析公式源码串。
///
/// # Errors
/// 未闭合字面量 / 未知字符返回 `EvalError::Syntax`。
pub fn tokenize(source: &str) -> Result<Vec<Token>, EvalError> {
    Lexer::new(source).tokenize()
}

#[cfg(test)]
mod tests {
    use super::{tokenize, TokenKind};

    #[test]
    fn case_02_slash_after_ident_is_division() {
        let tokens = tokenize("(price / age)").expect("case-02 应可词法化");
        assert!(
            tokens.iter().any(|token| token.kind == TokenKind::Slash),
            "price/age 中的 / 必须是除号"
        );
        assert!(
            !tokens
                .iter()
                .any(|token| matches!(token.kind, TokenKind::Regex { .. })),
            "不得误判为正则"
        );
    }

    #[test]
    fn case_08_slash_after_lparen_is_regex() {
        let tokens = tokenize("\"a:b:c:d\".replace(/:/g, \"-\")").expect("case-08 应可词法化");
        let regex = tokens
            .iter()
            .find_map(|token| match &token.kind {
                TokenKind::Regex { pattern, flags } => Some((pattern.as_str(), flags.as_str())),
                _ => None,
            })
            .expect("`/:/g` 必须识别为正则");
        assert_eq!(regex, (":", "g"));
    }

    #[test]
    fn empty_pattern_and_escaped_slash() {
        let tokens = tokenize("//").expect("空 pattern 合法");
        assert!(matches!(
            &tokens[0].kind,
            TokenKind::Regex { pattern, flags } if pattern.is_empty() && flags.is_empty()
        ));
        let tokens = tokenize("/a\\/b/i").expect("转义斜杠合法");
        assert!(matches!(
            &tokens[0].kind,
            TokenKind::Regex { pattern, flags } if pattern == "a/b" && flags == "i"
        ));
    }

    #[test]
    fn spans_are_byte_based_and_char_boundaries() {
        let source = "标题 + \"😀\" / 数量";
        let tokens = tokenize(source).expect("含中文/emoji 的来源应可词法化");
        for token in &tokens {
            assert!(
                source.get(token.start..token.end).is_some(),
                "span 必须落在 char 边界：{token:?}"
            );
        }
        let token = tokens
            .iter()
            .find(|token| matches!(token.kind, TokenKind::Str(_)))
            .expect("应含字符串 token");
        assert_eq!(&source[token.start..token.end], "\"😀\"");
    }

    #[test]
    fn consecutive_divisions_do_not_become_regex() {
        let tokens = tokenize("a / b / c").expect("连续除号应可词法化");
        assert_eq!(
            tokens
                .iter()
                .filter(|token| token.kind == TokenKind::Slash)
                .count(),
            2
        );
    }
}
