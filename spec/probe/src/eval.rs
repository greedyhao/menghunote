//! mock 求值上下文：证明 AST 可承载例式，并让 UNVERIFIED 项返回错误态。
//! 本文件不是引擎实现；任何 EVAL_MOCK 结果都不作为签字结论。

use std::collections::BTreeMap;

use crate::ast::{Arg, BinOp, EvalContext, Expr, Lit, ScopeFrame, UnOp, UnverifiedTag, Value};

impl EvalContext {
    /// 构造带最小 mock 数据的上下文；仅用于探针，不参与任何签字。
    pub fn mock() -> Self {
        Self::default()
    }

    /// 每步消耗一点预算，预算耗尽返回 Unknown（错误态的一种），不挂死。
    fn tick(&mut self) -> bool {
        if self.budget == 0 {
            false
        } else {
            self.budget -= 1;
            true
        }
    }

    /// 在子环境求值 thunk；新帧放在 scope 栈顶，实现嵌套遮蔽的模拟。
    fn eval_thunk(&mut self, arg: &Arg, bindings: BTreeMap<String, Value>) -> Value {
        let expression = match arg {
            Arg::Thunk(expression) => expression,
            Arg::Eager(expression) => expression,
        };
        let mut child = self.clone();
        child.scope.push(ScopeFrame { bindings });
        child.eval(expression)
    }

    /// 对表达式求值并返回 mock 值。
    pub fn eval(&mut self, expression: &Expr) -> Value {
        if !self.tick() {
            return Value::Unknown;
        }

        match expression {
            Expr::Lit(literal) => match literal {
                Lit::Null => Value::Null,
                Lit::Bool(value) => Value::Bool(*value),
                Lit::Number(value) => Value::Number(*value),
                Lit::Str(value) => Value::Str(value.clone()),
                // 正则消歧细节 U-09 冻结；只保留字面量形态，不产出语义结论。
                Lit::Regex { body, flags } => Value::Str(format!("/{body}/{flags}")),
            },
            Expr::Ident(name) => self.eval_ident(name),
            Expr::List(items) => Value::List(items.iter().map(|item| self.eval(item)).collect()),
            // 对象字面量形态 U-04 冻结：返回错误态而非结论。
            Expr::Object(_) => Value::Error(UnverifiedTag::ObjectLiteral),
            Expr::Unary(operator, inner) => {
                let value = self.eval(inner);
                if let Value::Error(tag) = value {
                    return Value::Error(tag);
                }
                match operator {
                    UnOp::Not => Value::Bool(!truthy(&value)),
                    UnOp::Neg => match value {
                        Value::Number(number) => Value::Number(-number),
                        _ => Value::Unknown,
                    },
                }
            }
            Expr::Binary(operator, left, right) => {
                let left_value = self.eval(left);
                if let Value::Error(tag) = left_value {
                    return Value::Error(tag);
                }
                let right_value = self.eval(right);
                if let Value::Error(tag) = right_value {
                    return Value::Error(tag);
                }
                self.eval_binary(operator, &left_value, &right_value)
            }
            Expr::Member(receiver, name) => {
                let value = self.eval(receiver);
                self.eval_member(&value, name)
            }
            Expr::Index(receiver, index) => {
                let value = self.eval(receiver);
                if let Value::Error(tag) = value {
                    return Value::Error(tag);
                }
                let index_value = self.eval(index);
                if let Value::Error(tag) = index_value {
                    return Value::Error(tag);
                }
                self.eval_index(&value, &index_value)
            }
            Expr::Method(receiver, name, args) => {
                let value = self.eval(receiver);
                if let Value::Error(tag) = value {
                    return Value::Error(tag);
                }
                self.eval_method(&value, name, args)
            }
            Expr::Call(name, args) => self.eval_call(&name.0, args),
        }
    }

    /// 标识符：先在 thunk 作用域（逆序）查找，再回落到 mock 全局绑定。
    fn eval_ident(&mut self, name: &str) -> Value {
        for frame in self.scope.iter().rev() {
            if let Some(value) = frame.bindings.get(name) {
                return value.clone();
            }
        }

        match name {
            "note" | "this" => {
                Value::Object(self.notes.get("current").cloned().unwrap_or_default())
            }
            "file" => {
                let mut file = BTreeMap::new();
                file.insert("__kind".to_string(), Value::Str("file".to_string()));
                file.insert(
                    "tags".to_string(),
                    Value::List(vec![
                        Value::Str("a".to_string()),
                        Value::Str("a/b".to_string()),
                    ]),
                );
                Value::Object(file)
            }
            "tasks" => Value::List(vec![
                Value::Str("[[A]]".to_string()),
                Value::Str("[[B]]".to_string()),
            ]),
            "project" => Value::Str("[[A]]".to_string()),
            "price" | "age" | "x" => self
                .notes
                .get("current")
                .and_then(|note| note.get(name))
                .cloned()
                .unwrap_or(Value::Unknown),
            // values 是 summary 绑定名，顶层未绑定 -> Unknown（mean 仍会返回 Error）。
            _ => Value::Unknown,
        }
    }

    fn eval_binary(&self, operator: &BinOp, left: &Value, right: &Value) -> Value {
        match operator {
            BinOp::Eq => Value::Bool(left == right),
            BinOp::Ne => Value::Bool(left != right),
            BinOp::And => Value::Bool(truthy(left) && truthy(right)),
            BinOp::Or => Value::Bool(truthy(left) || truthy(right)),
            BinOp::Add => match (left, right) {
                (Value::Str(a), Value::Str(b)) => Value::Str(format!("{a}{b}")),
                (Value::Number(a), Value::Number(b)) => Value::Number(a + b),
                _ => Value::Unknown,
            },
            BinOp::Sub => self.number_pair(left, right, |a, b| a - b),
            BinOp::Mul => self.number_pair(left, right, |a, b| a * b),
            BinOp::Div => {
                self.number_pair(left, right, |a, b| if b == 0.0 { f64::NAN } else { a / b })
            }
            BinOp::Mod => self.number_pair(left, right, |a, b| a % b),
            BinOp::Lt => self.compare_pair(left, right, |order| order < 0),
            BinOp::Gt => self.compare_pair(left, right, |order| order > 0),
            BinOp::Le => self.compare_pair(left, right, |order| order <= 0),
            BinOp::Ge => self.compare_pair(left, right, |order| order >= 0),
        }
    }

    fn number_pair<F>(&self, left: &Value, right: &Value, operation: F) -> Value
    where
        F: Fn(f64, f64) -> f64,
    {
        match (left, right) {
            (Value::Number(a), Value::Number(b)) => Value::Number(operation(*a, *b)),
            _ => Value::Unknown,
        }
    }

    fn compare_pair<F>(&self, left: &Value, right: &Value, predicate: F) -> Value
    where
        F: Fn(i32) -> bool,
    {
        let order = match (left, right) {
            (Value::Number(a), Value::Number(b)) => a.partial_cmp(b),
            (Value::Str(a), Value::Str(b)) => a.partial_cmp(b),
            _ => None,
        };
        match order {
            Some(std::cmp::Ordering::Less) => Value::Bool(predicate(-1)),
            Some(std::cmp::Ordering::Equal) => Value::Bool(predicate(0)),
            Some(std::cmp::Ordering::Greater) => Value::Bool(predicate(1)),
            None => Value::Unknown,
        }
    }

    /// 字段访问：官方把 `list.length` / `string.length` 定义为字段而非方法。
    fn eval_member(&self, value: &Value, name: &str) -> Value {
        match value {
            Value::Object(map) => map.get(name).cloned().unwrap_or(Value::Unknown),
            Value::Str(text) if name == "length" => Value::Number(text.chars().count() as f64),
            Value::List(items) if name == "length" => Value::Number(items.len() as f64),
            Value::Error(tag) => Value::Error(tag.clone()),
            _ => Value::Unknown,
        }
    }

    fn eval_index(&mut self, value: &Value, index: &Value) -> Value {
        match (value, index) {
            (Value::List(items), Value::Number(position)) => {
                let position = *position;
                if position < 0.0 || position.fract() != 0.0 {
                    return Value::Unknown;
                }
                items
                    .get(position as usize)
                    .cloned()
                    .unwrap_or(Value::Unknown)
            }
            (Value::Object(map), Value::Str(key)) => {
                map.get(key).cloned().unwrap_or(Value::Unknown)
            }
            _ => Value::Unknown,
        }
    }

    /// 方法调用：filter / map / reduce 的参数通过 eval_thunk 在子环境求值。
    fn eval_method(&mut self, receiver: &Value, name: &str, args: &[Arg]) -> Value {
        match name {
            "mean" => Value::Error(UnverifiedTag::Mean),
            "basename" => Value::Error(UnverifiedTag::Basename),
            "toString" => Value::Str(value_to_string(receiver)),
            "toFixed" => self.eval_to_fixed(receiver, args),
            "round" => self.eval_round(receiver, args),
            "length" => match receiver {
                Value::Str(text) => Value::Number(text.chars().count() as f64),
                Value::List(items) => Value::Number(items.len() as f64),
                _ => Value::Unknown,
            },
            "hasTag" => self.eval_has_tag(receiver, args),
            "asFile" => mock_file_from(receiver),
            "map" => self.eval_map(receiver, args),
            "filter" => self.eval_filter(receiver, args),
            // acc 初值 / 绑定顺序 U-05 冻结：返回错误态，不作为结论。
            "reduce" => Value::Error(UnverifiedTag::ReduceAcc),
            "replace" => self.eval_replace(receiver, args),
            _ => Value::Unknown,
        }
    }

    fn eval_to_fixed(&mut self, receiver: &Value, args: &[Arg]) -> Value {
        let precision = match args.first() {
            Some(arg) => match self.eval_arg(arg) {
                Value::Number(number) => number as usize,
                _ => return Value::Unknown,
            },
            None => return Value::Unknown,
        };
        match receiver {
            Value::Number(number) => Value::Str(format!("{number:.precision$}")),
            _ => Value::Unknown,
        }
    }

    fn eval_round(&mut self, receiver: &Value, args: &[Arg]) -> Value {
        let digits = match args.first() {
            Some(arg) => match self.eval_arg(arg) {
                Value::Number(number) => number as i32,
                _ => return Value::Unknown,
            },
            None => 0,
        };
        match receiver {
            Value::Number(number) => {
                let factor = 10_f64.powi(digits);
                Value::Number((number * factor).round() / factor)
            }
            _ => Value::Unknown,
        }
    }

    fn eval_has_tag(&mut self, receiver: &Value, args: &[Arg]) -> Value {
        let tags = match receiver {
            Value::Object(map) => match map.get("tags") {
                Some(Value::List(items)) => items.clone(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let mut matched = false;
        for arg in args {
            let Value::Str(tag) = self.eval_arg(arg) else {
                continue;
            };
            let nested_prefix = format!("{tag}/");
            if tags.iter().any(|item| match item {
                Value::Str(value) => value == &tag || value.starts_with(&nested_prefix),
                _ => false,
            }) {
                matched = true;
            }
        }
        Value::Bool(matched)
    }

    fn eval_map(&mut self, receiver: &Value, args: &[Arg]) -> Value {
        let items = match receiver {
            Value::List(items) => items.clone(),
            _ => return Value::Unknown,
        };
        let Some(transform) = args.first() else {
            return Value::Unknown;
        };
        let mut output = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let mut bindings = BTreeMap::new();
            bindings.insert("value".to_string(), item.clone());
            bindings.insert("index".to_string(), Value::Number(position as f64));
            output.push(self.eval_thunk(transform, bindings));
        }
        Value::List(output)
    }

    fn eval_filter(&mut self, receiver: &Value, args: &[Arg]) -> Value {
        let items = match receiver {
            Value::List(items) => items.clone(),
            _ => return Value::Unknown,
        };
        let Some(predicate) = args.first() else {
            return Value::Unknown;
        };
        let mut output = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let mut bindings = BTreeMap::new();
            bindings.insert("value".to_string(), item.clone());
            bindings.insert("index".to_string(), Value::Number(position as f64));
            let keep = self.eval_thunk(predicate, bindings);
            if truthy(&keep) {
                output.push(item.clone());
            }
        }
        Value::List(output)
    }

    fn eval_replace(&mut self, receiver: &Value, args: &[Arg]) -> Value {
        let Value::Str(source) = receiver else {
            return Value::Unknown;
        };
        let Some(pattern_arg) = args.first() else {
            return Value::Unknown;
        };
        let Some(replacement_arg) = args.get(1) else {
            return Value::Unknown;
        };

        // 正则字面量直接从 AST 取 pattern，避免把它降级为普通 Str。
        // U-09 消歧细节仍冻结：这里只演示可解析与 /g 形态，不产出签字结论。
        let pattern_expression = match pattern_arg {
            Arg::Eager(expression) => Some(expression.as_ref()),
            Arg::Thunk(expression) => Some(expression.as_ref()),
        };
        let (body, global) = match pattern_expression {
            Some(Expr::Lit(Lit::Regex { body, flags })) => (body.clone(), flags.contains('g')),
            _ => match self.eval_arg(pattern_arg) {
                Value::Str(text) => (text, true),
                _ => return Value::Unknown,
            },
        };
        let replacement = self.eval_arg(replacement_arg);
        let Value::Str(replacement) = replacement else {
            return Value::Unknown;
        };
        if global {
            Value::Str(source.replace(&body, &replacement))
        } else {
            Value::Str(source.replacen(&body, &replacement, 1))
        }
    }

    /// 全局函数：list 是 case-03 的锚点；if 的短路 U-06 冻结返回错误态。
    fn eval_call(&mut self, name: &str, args: &[Arg]) -> Value {
        match name {
            "list" => {
                let Some(arg) = args.first() else {
                    return Value::Unknown;
                };
                let value = self.eval_arg(arg);
                match value {
                    Value::List(_) => value,
                    Value::Unknown => Value::List(vec![Value::Unknown]),
                    other => Value::List(vec![other]),
                }
            }
            "if" => Value::Error(UnverifiedTag::IfShortCircuit),
            _ => Value::Unknown,
        }
    }

    fn eval_arg(&mut self, arg: &Arg) -> Value {
        match arg {
            Arg::Eager(expression) => self.eval(expression),
            Arg::Thunk(expression) => {
                let mut child = self.clone();
                child.eval(expression)
            }
        }
    }
}

/// mock Link -> File：只给出稳定的假 properties，不产出任何签字结论。
fn mock_file_from(receiver: &Value) -> Value {
    let already_file = matches!(
        receiver,
        Value::Object(map) if map.get("__kind") == Some(&Value::Str("file".to_string()))
    );
    if already_file {
        return receiver.clone();
    }
    let text = match receiver {
        Value::Str(text) => text.clone(),
        _ => "[[unknown]]".to_string(),
    };
    let (status, hours) = if text.contains('A') {
        ("In progress", 8.0)
    } else if text.contains('B') {
        ("Done", 2.0)
    } else {
        ("No status", 0.0)
    };
    let mut properties = BTreeMap::new();
    properties.insert("status".to_string(), Value::Str(status.to_string()));
    properties.insert("hours".to_string(), Value::Number(hours));
    let mut file = BTreeMap::new();
    file.insert("__kind".to_string(), Value::Str("file".to_string()));
    file.insert("properties".to_string(), Value::Object(properties));
    Value::Object(file)
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::Str(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".to_string(),
        _ => "unknown".to_string(),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Null | Value::Unknown => false,
        Value::Number(number) => *number != 0.0,
        Value::Str(text) => !text.is_empty(),
        Value::List(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
        Value::Error(_) => false,
    }
}
