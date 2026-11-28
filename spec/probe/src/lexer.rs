//! 最小词法器：`/` 的除号 / 正则定界符消歧是关键用例（case-08）。
//! 规则：`/` 出现在「表达式起始可接受位置」时按正则字面量，否则按除号。

use crate::ast::Lit;

/// Token 流。
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Lit(Lit),
    Ident(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Dot,
    Comma,
    Colon,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    NotEq,
    Lt,
    Gt,
    Le,
    Ge,
    AndAnd,
    OrOr,
    Not,
}

/// 把源码切成 token；失败返回带位置的错误信息。
pub fn lex(source: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    // 输入起始属于「表达式起始可接受位置」，因此 `/abc/` 在开头被识别为正则。
    let mut expr_start = true;

    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }

        if ch.is_ascii_digit() {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            if index < chars.len() && chars[index] == '.' {
                index += 1;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    index += 1;
                }
            }
            let text: String = chars[start..index].iter().collect();
            let number = text
                .parse::<f64>()
                .map_err(|error| format!("位置 {start}: 非法数字 {text}: {error}"))?;
            tokens.push(Token::Lit(Lit::Number(number)));
            expr_start = false;
            continue;
        }

        if ch == '"' || ch == '\'' {
            let quote = ch;
            index += 1;
            let mut value = String::new();
            let mut closed = false;
            while index < chars.len() {
                let current = chars[index];
                if current == '\\' && index + 1 < chars.len() {
                    let escaped = chars[index + 1];
                    match escaped {
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        other => value.push(other),
                    }
                    index += 2;
                    continue;
                }
                if current == quote {
                    index += 1;
                    closed = true;
                    break;
                }
                value.push(current);
                index += 1;
            }
            if !closed {
                return Err(format!("位置 {index}: 字符串未闭合"));
            }
            tokens.push(Token::Lit(Lit::Str(value)));
            expr_start = false;
            continue;
        }

        if ch == '/' && expr_start {
            index += 1;
            let mut body = String::new();
            let mut closed = false;
            while index < chars.len() {
                let current = chars[index];
                if current == '\\' && index + 1 < chars.len() {
                    body.push(current);
                    body.push(chars[index + 1]);
                    index += 2;
                    continue;
                }
                if current == '/' {
                    index += 1;
                    closed = true;
                    break;
                }
                body.push(current);
                index += 1;
            }
            if !closed {
                return Err(format!("位置 {index}: 正则字面量未闭合"));
            }
            let mut flags = String::new();
            while index < chars.len() && chars[index].is_ascii_alphabetic() {
                flags.push(chars[index]);
                index += 1;
            }
            tokens.push(Token::Lit(Lit::Regex { body, flags }));
            expr_start = false;
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = index;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            let name: String = chars[start..index].iter().collect();
            match name.as_str() {
                "true" => tokens.push(Token::Lit(Lit::Bool(true))),
                "false" => tokens.push(Token::Lit(Lit::Bool(false))),
                "null" => tokens.push(Token::Lit(Lit::Null)),
                _ => tokens.push(Token::Ident(name)),
            }
            // 标识符是表达式本身，其后 `/` 视为除号（如 price / age）。
            expr_start = false;
            continue;
        }

        let two = if index + 1 < chars.len() {
            Some((chars[index], chars[index + 1]))
        } else {
            None
        };

        match two {
            Some(('=', '=')) => {
                tokens.push(Token::EqEq);
                index += 2;
                expr_start = true;
                continue;
            }
            Some(('!', '=')) => {
                tokens.push(Token::NotEq);
                index += 2;
                expr_start = true;
                continue;
            }
            Some(('<', '=')) => {
                tokens.push(Token::Le);
                index += 2;
                expr_start = true;
                continue;
            }
            Some(('>', '=')) => {
                tokens.push(Token::Ge);
                index += 2;
                expr_start = true;
                continue;
            }
            Some(('&', '&')) => {
                tokens.push(Token::AndAnd);
                index += 2;
                expr_start = true;
                continue;
            }
            Some(('|', '|')) => {
                tokens.push(Token::OrOr);
                index += 2;
                expr_start = true;
                continue;
            }
            _ => {}
        }

        let (token, next_expr_start) = match ch {
            '(' => (Token::LParen, true),
            ')' => (Token::RParen, false),
            '[' => (Token::LBracket, true),
            ']' => (Token::RBracket, false),
            '{' => (Token::LBrace, true),
            '}' => (Token::RBrace, false),
            '.' => (Token::Dot, false),
            ',' => (Token::Comma, true),
            ':' => (Token::Colon, true),
            '+' => (Token::Plus, true),
            '-' => (Token::Minus, true),
            '*' => (Token::Star, true),
            '/' => (Token::Slash, true),
            '%' => (Token::Percent, true),
            '<' => (Token::Lt, true),
            '>' => (Token::Gt, true),
            '!' => (Token::Not, true),
            other => return Err(format!("位置 {index}: 无法识别的字符 {other}")),
        };
        tokens.push(token);
        expr_start = next_expr_start;
        index += 1;
    }

    Ok(tokens)
}
