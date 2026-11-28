//! 求值器：postfix 链 + thunk 作用域 + 全函数分组 + 单格错误隔离（ADR 0027 §3.4/§3.8）。
//!
//! 顶层 [`eval_cell`] 把任何 `Err` 收敛为 `Value::Error`，不冒泡整表崩溃；
//! parser/eval 业务路径不 `unwrap`，`expect` 必带上下文；所有递归受步数预算约束。
//! U-02 `file.basename`、U-03 渲染值比较、U-04 对象字面量均在生产路径返回错误态。

use std::cmp::Ordering;

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};

use crate::ast::{Arg, BinOp, Expr, Lit, UnOp};
use crate::context::{EvalContext, NoteView};
use crate::error::{EvalError, ResourceLimitKind, UnverifiedTag};
use crate::functions::ArgModeTable;
use crate::limits::{StepBudget, MAX_STRING_BYTES};
use crate::parser::parse;
use crate::scope::Environment;
use crate::value::{
    format_number, parse_duration, DurationValue, FileRef, HtmlValue, IconRef, ImageRef, LinkRef,
    RegexValue, UrlRef, Value,
};
use crate::value_ops::{index_of, is_truthy, member_of, type_name, values_compare, values_equal};

/// 求值器：持有上下文可变借用与步数预算。
pub struct Evaluator<'a, 'b> {
    /// 调用方装配的上下文。
    ctx: &'b mut EvalContext<'a>,
    /// 步数预算。
    budget: StepBudget,
}

impl<'a, 'b> Evaluator<'a, 'b> {
    /// 用默认步数预算构造求值器。
    #[must_use]
    pub fn new(ctx: &'b mut EvalContext<'a>) -> Self {
        Self {
            ctx,
            budget: StepBudget::default(),
        }
    }

    /// 用自定义步数预算构造（资源上限测试用）。
    #[must_use]
    pub fn with_budget(ctx: &'b mut EvalContext<'a>, budget: StepBudget) -> Self {
        Self { ctx, budget }
    }

    /// 消费一步；预算耗尽返回错误态。
    fn step(&mut self) -> Result<(), EvalError> {
        if self.budget.consume() {
            Ok(())
        } else {
            Err(EvalError::resource(ResourceLimitKind::EvalSteps))
        }
    }

    /// 求值单个表达式节点。
    pub fn eval(&mut self, expr: &Expr, env: &mut Environment) -> Result<Value, EvalError> {
        self.step()?;
        match expr {
            Expr::Lit(lit) => self.eval_lit(lit),
            Expr::Ident(name) => self.eval_ident(name, env),
            Expr::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(item, env)?);
                }
                Ok(Value::checked_list(values))
            }
            // U-04：对象字面量仅保留 AST 形状，求值返回错误态。
            Expr::Object(_) => Err(EvalError::unverified(UnverifiedTag::object_literal())),
            Expr::Unary(op, operand) => {
                let value = self.eval(operand, env)?;
                self.eval_unary(*op, value)
            }
            Expr::Binary(op, left, right) => self.eval_binary(*op, left, right, env),
            Expr::Member(receiver, name) => {
                let value = self.eval(receiver, env)?;
                self.eval_member(value, name)
            }
            Expr::Index(receiver, index) => {
                let value = self.eval(receiver, env)?;
                let index_value = self.eval(index, env)?;
                index_of(&value, &index_value)
            }
            Expr::Method(receiver, name, args) => {
                let value = self.eval(receiver, env)?;
                self.eval_method(value, name, args, env)
            }
            Expr::Call(name, args) => self.eval_call(name, args, env),
        }
    }

    /// 字面量：正则在此编译，backref/lookaround 编译失败即错误态。
    fn eval_lit(&self, lit: &Lit) -> Result<Value, EvalError> {
        Ok(match lit {
            Lit::Null => Value::Null,
            Lit::Bool(flag) => Value::Bool(*flag),
            Lit::Number(number) => Value::Number(*number),
            Lit::Str(text) => Value::Str(text.clone()),
            Lit::Regex { pattern, flags } => Value::Regex(RegexValue::compile(pattern, flags)?),
        })
    }

    /// 标识符：先查 thunk 环境（内层遮蔽外层 U-11），再查注入的全局绑定。
    fn eval_ident(&self, name: &str, env: &Environment) -> Result<Value, EvalError> {
        if let Some(value) = env.lookup(name) {
            return Ok(value.clone());
        }
        if let Some(value) = self.ctx.bindings.get(name) {
            return Ok(value.clone());
        }
        Err(EvalError::UnknownIdent(name.to_owned()))
    }

    /// 一元运算。
    fn eval_unary(&self, op: UnOp, value: Value) -> Result<Value, EvalError> {
        match op {
            UnOp::Not => Ok(Value::Bool(!truthy(&value)?)),
            UnOp::Neg => match value {
                Value::Number(number) => Ok(Value::Number(-number)),
                Value::Duration(duration) => Ok(Value::Duration(DurationValue::new(
                    -duration.millis,
                    duration.text,
                ))),
                other => Err(EvalError::TypeError(format!(
                    "{} 不支持一元负号",
                    type_name(&other)
                ))),
            },
        }
    }

    /// 二元运算（`&&` / `||` 惰性短路；其余求值两侧）。
    fn eval_binary(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        // 短路：&& 左侧假直接返回左侧，|| 左侧真直接返回左侧。
        if matches!(op, BinOp::And | BinOp::Or) {
            let lhs = self.eval(left, env)?;
            let is_true = truthy(&lhs)?;
            match op {
                BinOp::And if !is_true => return Ok(lhs),
                BinOp::Or if is_true => return Ok(lhs),
                _ => return self.eval(right, env),
            }
        }
        let lhs = self.eval(left, env)?;
        let rhs = self.eval(right, env)?;
        match op {
            BinOp::Eq => Ok(Value::Bool(values_equal(&lhs, &rhs)?)),
            BinOp::NotEq => Ok(Value::Bool(!values_equal(&lhs, &rhs)?)),
            BinOp::Lt => Ok(Value::Bool(values_compare(&lhs, &rhs)?.is_lt())),
            BinOp::Le => Ok(Value::Bool(values_compare(&lhs, &rhs)?.is_le())),
            BinOp::Gt => Ok(Value::Bool(values_compare(&lhs, &rhs)?.is_gt())),
            BinOp::Ge => Ok(Value::Bool(values_compare(&lhs, &rhs)?.is_ge())),
            BinOp::Add => self.numeric_or_concat(lhs, rhs, true),
            BinOp::Sub => self.numeric_binary(lhs, rhs, |a, b| a - b),
            BinOp::Mul => self.numeric_binary(lhs, rhs, |a, b| a * b),
            BinOp::Div => {
                let (a, b) = self.as_two_numbers(lhs, rhs)?;
                if b == 0.0 {
                    Err(EvalError::Numeric("除以零".to_owned()))
                } else {
                    Ok(Value::Number(a / b))
                }
            }
            BinOp::Mod => {
                let (a, b) = self.as_two_numbers(lhs, rhs)?;
                if b == 0.0 {
                    Err(EvalError::Numeric("取模除数为零".to_owned()))
                } else {
                    Ok(Value::Number(a % b))
                }
            }
            BinOp::And | BinOp::Or => {
                unreachable!("短路分支已处理 && / ||")
            }
        }
    }

    /// 数值二元（duration 在左时按标量运算，见 SPEC_LOCK §2.1 duration 边界）。
    fn numeric_binary(
        &self,
        left: Value,
        right: Value,
        op: fn(f64, f64) -> f64,
    ) -> Result<Value, EvalError> {
        if let Value::Duration(duration) = &left {
            let factor = match &right {
                Value::Number(number) => *number,
                other => {
                    return Err(EvalError::TypeError(format!(
                        "duration 只能与 number 运算，实际 {}",
                        type_name(other)
                    )));
                }
            };
            let scaled = duration
                .clone()
                .scaled(factor)
                .ok_or_else(|| EvalError::Numeric("duration 标量运算溢出".to_owned()))?;
            return Ok(Value::Duration(scaled));
        }
        let (a, b) = self.as_two_numbers(left, right)?;
        Ok(Value::Number(op(a, b)))
    }

    /// `+`：两边都是 Str 时字符串拼接；否则数值相加。
    fn numeric_or_concat(
        &self,
        left: Value,
        right: Value,
        allow_concat: bool,
    ) -> Result<Value, EvalError> {
        if allow_concat {
            if let (Value::Str(a), Value::Str(b)) = (&left, &right) {
                return Ok(Value::Str(format!("{a}{b}")));
            }
        }
        self.numeric_binary(left, right, |a, b| a + b)
    }

    /// 把两个 Value 转成数字（非数值错误态）。
    fn as_two_numbers(&self, left: Value, right: Value) -> Result<(f64, f64), EvalError> {
        Ok((as_number(&left)?, as_number(&right)?))
    }

    /// 成员字段访问（按接收值运行时类型分派）。
    fn eval_member(&mut self, receiver: Value, name: &str) -> Result<Value, EvalError> {
        match receiver {
            Value::Error(err) => Err(err),
            Value::Object(_) => member_of(&receiver, name),
            Value::File(_) => self.file_field(&receiver, name),
            Value::Str(_) if name == "length" => {
                let Value::Str(text) = &receiver else {
                    unreachable!()
                };
                Ok(Value::Number(text.chars().count() as f64))
            }
            Value::Url(_) if name == "length" => {
                let Value::Url(url) = &receiver else {
                    unreachable!()
                };
                Ok(Value::Number(url.url.chars().count() as f64))
            }
            Value::List(_) if name == "length" => {
                let Value::List(items) = &receiver else {
                    unreachable!()
                };
                Ok(Value::Number(items.len() as f64))
            }
            Value::Date(_) | Value::DateTime(_) => self.date_field(&receiver, name),
            other => Err(EvalError::TypeError(format!(
                "{} 不支持字段 `{name}`",
                type_name(&other)
            ))),
        }
    }

    /// 方法调用：按接收值运行时类型分派到各函数分组。
    fn eval_method(
        &mut self,
        receiver: Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        self.step()?;
        // Any 分组（isTruthy / isType / toString）适用于所有类型，先统一拦截。
        match name {
            "isTruthy" => return Ok(Value::Bool(truthy(&receiver)?)),
            "isType" => {
                let values = self.eager_args(args, env)?;
                let Some(Value::Str(kind)) = values.first() else {
                    return Err(EvalError::TypeError("isType 参数须为字符串".to_owned()));
                };
                return Ok(Value::Bool(type_name(&receiver) == kind));
            }
            "toString" => return display_value(&receiver).map(Value::Str),
            _ => {}
        }
        match receiver {
            Value::Str(_) | Value::Url(_) => self.string_method(&receiver, name, args, env),
            Value::Number(_) => self.number_method(&receiver, name, args, env),
            Value::Date(_) | Value::DateTime(_) => self.date_method(&receiver, name, args, env),
            Value::List(_) => self.list_method(&receiver, name, args, env),
            Value::Object(_) => self.object_method(&receiver, name, args, env),
            Value::Link(_) => self.link_method(&receiver, name, args, env),
            Value::File(_) => self.file_method(&receiver, name, args, env),
            Value::Regex(_) => self.regex_method(&receiver, name, args, env),
            Value::Error(err) => Err(err),
            other => Err(EvalError::UnknownFunction(format!(
                "{}.{}()",
                type_name(&other),
                name
            ))),
        }
    }

    /// 求值所有 Eager 实参（thunk 参数在对应处理器里按元素求值）。
    fn eager_args(&mut self, args: &[Arg], env: &mut Environment) -> Result<Vec<Value>, EvalError> {
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.eval(arg.expr(), env)?);
        }
        Ok(values)
    }

    // ==================== File 分组 ====================

    /// 取 File 对应的 NoteView（跨笔记随机访问）；无 lookup 上下文返回错误态。
    fn note_of(&self, file: &FileRef) -> Result<NoteView, EvalError> {
        self.ctx
            .notes
            .and_then(|lookup| lookup.note_by_id(&file.note_id))
            .ok_or_else(|| {
                EvalError::UnknownIdent(format!("无法读取文件 note_id={}", file.note_id))
            })
    }

    /// 把路径/字符串/File 参数解析为 File 值。
    fn resolve_file(&self, value: &Value) -> Result<Value, EvalError> {
        match value {
            Value::File(_) => Ok(value.clone()),
            Value::Str(path) => {
                if self.ctx.notes.is_none() {
                    return Err(EvalError::UnknownIdent(
                        "无跨笔记上下文，无法解析文件".to_owned(),
                    ));
                }
                let lookup = self.ctx.notes.expect("已检查 notes 非空");
                let found = lookup.note_by_path(path).or_else(|| {
                    lookup
                        .resolve_link(path)
                        .and_then(|id| lookup.note_by_id(&id))
                });
                found
                    .map(|note| note.file_ref_value())
                    .ok_or_else(|| EvalError::UnknownIdent(format!("找不到文件：{path}")))
            }
            Value::Link(link) => {
                let lookup = self.ctx.notes.ok_or_else(|| {
                    EvalError::UnknownIdent("无跨笔记上下文，asFile 无法解析".to_owned())
                })?;
                lookup
                    .resolve_link(&link.target)
                    .and_then(|id| lookup.note_by_id(&id))
                    .map(|note| note.file_ref_value())
                    .ok_or_else(|| {
                        EvalError::UnknownIdent(format!("链接未指向有效本地文件：{}", link.target))
                    })
            }
            other => Err(EvalError::TypeError(format!(
                "{} 不能解析为 File",
                type_name(other)
            ))),
        }
    }

    /// file.* 字段。U-02 `file.basename` 在此返回冻结错误态。
    fn file_field(&mut self, receiver: &Value, name: &str) -> Result<Value, EvalError> {
        let Value::File(file) = receiver else {
            return Err(EvalError::TypeError(
                "file 字段接收者必须是 File".to_owned(),
            ));
        };
        match name {
            "name" => Ok(Value::Str(file.title.clone())),
            "path" => Ok(Value::Str(file.path.clone())),
            "folder" => Ok(Value::Str(
                file.path
                    .rsplit_once('/')
                    .map_or_else(String::new, |(folder, _)| folder.to_owned()),
            )),
            "ext" => Ok(Value::Str(
                file.title
                    .rsplit_once('.')
                    .map_or_else(String::new, |(_, ext)| ext.to_owned()),
            )),
            "file" => Ok(receiver.clone()),
            "size" => Ok(Value::Number(self.note_of(file)?.size_bytes as f64)),
            "ctime" => Ok(self
                .note_of(file)?
                .ctime
                .map_or(Value::Null, Value::DateTime)),
            "mtime" => Ok(self
                .note_of(file)?
                .mtime
                .map_or(Value::Null, Value::DateTime)),
            "basename" => Err(EvalError::unverified(UnverifiedTag::file_basename())),
            "properties" => Ok(Value::Object(self.note_of(file)?.properties)),
            "tags" => Ok(Value::checked_list(
                self.note_of(file)?
                    .tags
                    .into_iter()
                    .map(Value::Str)
                    .collect(),
            )),
            "links" => Ok(link_list(self.note_of(file)?.links)),
            "embeds" => Ok(link_list(self.note_of(file)?.embeds)),
            "backlinks" => Ok(link_list(self.note_of(file)?.backlinks)),
            other => Err(EvalError::UnknownIdent(format!("未知 file 字段：{other}"))),
        }
    }

    /// file.* 方法。
    fn file_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let Value::File(file) = receiver else {
            return Err(EvalError::TypeError(
                "file 方法接收者必须是 File".to_owned(),
            ));
        };
        let note = self.note_of(file)?;
        match name {
            "asLink" => {
                let args = self.eager_args(args, env)?;
                let display = args.first().and_then(|v| match v {
                    Value::Str(text) => Some(text.clone()),
                    _ => None,
                });
                Ok(Value::Link(LinkRef::new(note.path.clone(), display)))
            }
            "hasTag" => {
                let args = self.eager_args(args, env)?;
                if args.is_empty() {
                    return Ok(Value::Bool(false));
                }
                for wanted in &args {
                    let Value::Str(tag) = wanted else {
                        return Err(EvalError::TypeError("hasTag 参数须为字符串".to_owned()));
                    };
                    let prefix = format!("{tag}/");
                    if note.tags.iter().any(|t| t == tag || t.starts_with(&prefix)) {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            "hasProperty" => {
                let args = self.eager_args(args, env)?;
                let Some(Value::Str(key)) = args.first() else {
                    return Err(EvalError::TypeError(
                        "hasProperty 参数须为字符串".to_owned(),
                    ));
                };
                Ok(Value::Bool(note.properties.contains_key(key)))
            }
            "inFolder" => {
                let args = self.eager_args(args, env)?;
                let Some(Value::Str(folder)) = args.first() else {
                    return Err(EvalError::TypeError("inFolder 参数须为字符串".to_owned()));
                };
                let folder = folder.trim_end_matches('/');
                let path = &file.path;
                Ok(Value::Bool(
                    path == folder || path.starts_with(&format!("{folder}/")),
                ))
            }
            "hasLink" => {
                let args = self.eager_args(args, env)?;
                let Some(target) = args.first() else {
                    return Err(EvalError::TypeError("hasLink 缺参数".to_owned()));
                };
                let target_path = match target {
                    Value::Str(text) => text.clone(),
                    Value::File(other) => other.path.clone(),
                    _ => {
                        return Err(EvalError::TypeError(
                            "hasLink 参数须为 file | string".to_owned(),
                        ));
                    }
                };
                let normalized = normalize_target(&target_path);
                Ok(Value::Bool(
                    note.links
                        .iter()
                        .any(|link| normalize_target(&link.target) == normalized),
                ))
            }
            other => Err(EvalError::UnknownFunction(format!("file.{other}()"))),
        }
    }

    // ==================== Link 分组 ====================

    fn link_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let Value::Link(link) = receiver else {
            return Err(EvalError::TypeError("Link 方法接收者类型错误".to_owned()));
        };
        match name {
            "asFile" => self.resolve_file(receiver),
            "linksTo" => {
                let args = self.eager_args(args, env)?;
                let Some(other) = args.first() else {
                    return Err(EvalError::TypeError("linksTo 缺参数".to_owned()));
                };
                let lookup = self.ctx.notes.ok_or_else(|| {
                    EvalError::UnknownIdent("无跨笔记上下文，linksTo 无法解析".to_owned())
                })?;
                let Some(source_id) = lookup.resolve_link(&link.target) else {
                    return Ok(Value::Bool(false));
                };
                let source = lookup.note_by_id(&source_id).ok_or_else(|| {
                    EvalError::UnknownIdent(format!("无法读取 source note_id={source_id}"))
                })?;
                let target_path = match other {
                    Value::File(file) => file.path.clone(),
                    Value::Str(text) => text.clone(),
                    _ => {
                        return Err(EvalError::TypeError(
                            "linksTo 参数须为 file | string".to_owned(),
                        ));
                    }
                };
                let normalized = normalize_target(&target_path);
                Ok(Value::Bool(
                    source
                        .links
                        .iter()
                        .any(|l| normalize_target(&l.target) == normalized),
                ))
            }
            other => Err(EvalError::UnknownFunction(format!("link.{other}()"))),
        }
    }

    // ==================== Object / Regexp 分组 ====================

    fn object_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        _env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let Value::Object(map) = receiver else {
            return Err(EvalError::TypeError("Object 方法接收者类型错误".to_owned()));
        };
        if !args.is_empty() {
            self.step()?;
        }
        match name {
            "isEmpty" => Ok(Value::Bool(map.is_empty())),
            "keys" => Ok(Value::checked_list(
                map.keys().cloned().map(Value::Str).collect(),
            )),
            "values" => Ok(Value::checked_list(map.values().cloned().collect())),
            other => Err(EvalError::UnknownFunction(format!("object.{other}()"))),
        }
    }

    fn regex_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let Value::Regex(regex) = receiver else {
            return Err(EvalError::TypeError("Regexp 方法接收者类型错误".to_owned()));
        };
        match name {
            "matches" => {
                let args = self.eager_args(args, env)?;
                let Some(Value::Str(subject)) = args.first() else {
                    return Err(EvalError::TypeError("matches 参数须为字符串".to_owned()));
                };
                regex.check_subject(subject)?;
                Ok(Value::Bool(regex.regex().is_match(subject)))
            }
            other => Err(EvalError::UnknownFunction(format!("regexp.{other}()"))),
        }
    }

    // ==================== String 分组（URL 复用） ====================

    fn string_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let text = match receiver {
            Value::Str(text) => text.clone(),
            Value::Url(url) => url.url.clone(),
            _ => return Err(EvalError::TypeError("String 方法接收者类型错误".to_owned())),
        };
        // 无参方法。
        match name {
            "isEmpty" => return Ok(Value::Bool(text.is_empty())),
            "lower" => return Ok(Value::Str(text.to_lowercase())),
            "upper" => return Ok(Value::Str(text.to_uppercase())),
            "reverse" => return Ok(Value::Str(text.chars().rev().collect())),
            "trim" => return Ok(Value::Str(text.trim().to_owned())),
            "title" => {
                // 每个词首字母大写；其它字符（含连续空格/制表符）原样保留。
                let mut out = String::with_capacity(text.len());
                let mut at_word_start = true;
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        at_word_start = true;
                        out.push(ch);
                    } else if at_word_start {
                        out.extend(ch.to_uppercase());
                        at_word_start = false;
                    } else {
                        out.push(ch);
                    }
                }
                return Ok(Value::Str(out));
            }
            _ => {}
        }
        let args = self.eager_args(args, env)?;
        match name {
            "contains" => {
                let needle = as_str(args.first())?;
                Ok(Value::Bool(text.contains(needle)))
            }
            "containsAll" => {
                let needles = collect_strings(&args)?;
                Ok(Value::Bool(needles.iter().all(|n| text.contains(*n))))
            }
            "containsAny" => {
                let needles = collect_strings(&args)?;
                Ok(Value::Bool(needles.iter().any(|n| text.contains(*n))))
            }
            "startsWith" => Ok(Value::Bool(text.starts_with(as_str(args.first())?))),
            "endsWith" => Ok(Value::Bool(text.ends_with(as_str(args.first())?))),
            "repeat" => {
                let raw = as_number_arg(args.first())?;
                let count = non_negative_integer(raw, "repeat 次数")?;
                if text.len().saturating_mul(count) > MAX_STRING_BYTES {
                    return Err(EvalError::resource(ResourceLimitKind::StringLen));
                }
                Ok(Value::Str(text.repeat(count)))
            }
            "slice" => {
                let start = slice_index_arg(args.first())?;
                let chars: Vec<char> = text.chars().collect();
                let len = chars.len() as isize;
                let from = normalize_slice_index(start, len);
                let to = match args.get(1) {
                    Some(value) => normalize_slice_index(slice_index_arg(Some(value))?, len),
                    None => chars.len(),
                };
                if to <= from {
                    return Ok(Value::Str(String::new()));
                }
                Ok(Value::Str(chars[from..to].iter().collect()))
            }
            "split" => {
                let limit = args
                    .get(1)
                    .map(|v| as_number(v).map(|n| n as usize))
                    .transpose()?;
                let parts: Vec<String> = match args.first() {
                    Some(Value::Str(sep)) => text.split(sep).map(str::to_owned).collect(),
                    Some(Value::Regex(regex)) => {
                        regex.check_subject(&text)?;
                        regex.regex().split(&text).map(str::to_owned).collect()
                    }
                    Some(other) => {
                        return Err(EvalError::TypeError(format!(
                            "split 分隔符须为 string | Regexp，实际 {}",
                            type_name(other)
                        )));
                    }
                    None => {
                        return Err(EvalError::TypeError(
                            "split 缺分隔符（签名要求 string | Regexp）".to_owned(),
                        ));
                    }
                };
                let limited: Vec<Value> = parts
                    .into_iter()
                    .take(limit.unwrap_or(usize::MAX))
                    .map(Value::Str)
                    .collect();
                Ok(Value::checked_list(limited))
            }
            "replace" => {
                let replacement = as_str(args.get(1))?;
                match args.first() {
                    Some(Value::Str(pattern)) => Ok(Value::Str(text.replace(pattern, replacement))),
                    Some(Value::Regex(regex)) => {
                        regex.check_subject(&text)?;
                        let engine = regex.regex();
                        let replaced = if regex.is_global() {
                            engine.replace_all(&text, |caps: &regex::Captures| {
                                expand_replacement(replacement, caps)
                            })
                        } else {
                            engine.replace(&text, |caps: &regex::Captures| {
                                expand_replacement(replacement, caps)
                            })
                        };
                        Ok(Value::Str(replaced.into_owned()))
                    }
                    Some(other) => Err(EvalError::TypeError(format!(
                        "replace pattern 须为 string | Regexp，实际 {}",
                        type_name(other)
                    ))),
                    None => Err(EvalError::TypeError("replace 缺 pattern".to_owned())),
                }
            }
            other => Err(EvalError::UnknownFunction(format!("string.{other}()"))),
        }
    }

    // ==================== Number 分组 ====================

    fn number_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let number = as_number(receiver)?;
        match name {
            "isEmpty" => return Ok(Value::Bool(false)),
            "abs" => return Ok(Value::Number(number.abs())),
            "ceil" => return Ok(Value::Number(number.ceil())),
            "floor" => return Ok(Value::Number(number.floor())),
            _ => {}
        }
        let args = self.eager_args(args, env)?;
        match name {
            "round" => {
                let digits = match args.first() {
                    Some(value) => {
                        let raw = as_number(value)?;
                        if !raw.is_finite() || raw.fract() != 0.0 || raw.abs() > 100.0 {
                            return Err(EvalError::Numeric(format!(
                                "round 位数须为 -100..=100 的整数，实际 {raw}"
                            )));
                        }
                        raw as i32
                    }
                    None => 0,
                };
                let factor = 10_f64.powi(digits);
                Ok(Value::Number((number * factor).round() / factor))
            }
            "toFixed" => {
                let raw = as_number_arg(args.first())?;
                if !raw.is_finite() || raw.fract() != 0.0 || !(0.0..=100.0).contains(&raw) {
                    return Err(EvalError::Numeric(format!(
                        "toFixed 精度须为 0..=100 的整数，实际 {raw}"
                    )));
                }
                if !number.is_finite() {
                    return Err(EvalError::Numeric("非有限数不可 toFixed".to_owned()));
                }
                let precision = raw as usize;
                Ok(Value::Str(format!("{number:.precision$}")))
            }
            other => Err(EvalError::UnknownFunction(format!("number.{other}()"))),
        }
    }

    // ==================== Date 分组 ====================

    fn date_field(&self, receiver: &Value, name: &str) -> Result<Value, EvalError> {
        let (year, month, day, hour, minute, second, millisecond) = date_parts(receiver)?;
        Ok(match name {
            "year" => Value::Number(year as f64),
            "month" => Value::Number(month as f64),
            "day" => Value::Number(day as f64),
            "hour" => Value::Number(hour as f64),
            "minute" => Value::Number(minute as f64),
            "second" => Value::Number(second as f64),
            "millisecond" => Value::Number(millisecond as f64),
            other => return Err(EvalError::UnknownIdent(format!("未知 date 字段：{other}"))),
        })
    }

    fn date_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        match name {
            "isEmpty" => return Ok(Value::Bool(false)),
            "date" => {
                return Ok(match receiver {
                    Value::Date(date) => Value::Date(*date),
                    Value::DateTime(dt) => Value::Date(dt.date_naive()),
                    _ => return Err(EvalError::TypeError("date() 接收者类型错误".to_owned())),
                });
            }
            "time" => {
                let (_, _, _, hour, minute, second, _) = date_parts(receiver)?;
                return Ok(Value::Str(format!("{hour:02}:{minute:02}:{second:02}")));
            }
            _ => {}
        }
        let args = self.eager_args(args, env)?;
        match name {
            "format" => {
                let fmt = as_str(args.first())?;
                Ok(Value::Str(format_date(receiver, fmt)?))
            }
            "relative" => {
                let target_millis = date_millis(receiver)?;
                let now_millis = self.ctx.clock.now().timestamp_millis();
                Ok(Value::Str(relative_text(target_millis, now_millis)))
            }
            other => Err(EvalError::UnknownFunction(format!("date.{other}()"))),
        }
    }

    // ==================== List 分组（thunk 三函数 + mean） ====================

    fn list_method(
        &mut self,
        receiver: &Value,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        let Value::List(items) = receiver else {
            return Err(EvalError::TypeError("List 方法接收者类型错误".to_owned()));
        };
        match name {
            "isEmpty" => return Ok(Value::Bool(items.is_empty())),
            "length" => return Ok(Value::Number(items.len() as f64)),
            "flat" => {
                let mut out = Vec::new();
                for item in items {
                    match item {
                        Value::List(inner) => out.extend(inner.iter().cloned()),
                        _ => out.push(item.clone()),
                    }
                }
                return Ok(Value::checked_list(out));
            }
            "reverse" => {
                let mut out = items.clone();
                out.reverse();
                return Ok(Value::checked_list(out));
            }
            "sort" => {
                // 排序只能在无副作用副本上；比较错误态（U-03 等）直接冒泡。
                let mut out = items.clone();
                let mut error: Option<EvalError> = None;
                out.sort_by(|a, b| match values_compare(a, b) {
                    Ok(ordering) => ordering,
                    Err(err) => {
                        if error.is_none() {
                            error = Some(err);
                        }
                        Ordering::Equal
                    }
                });
                return match error {
                    Some(err) => Err(err),
                    None => Ok(Value::checked_list(out)),
                };
            }
            "unique" => {
                let mut out: Vec<Value> = Vec::new();
                for item in items {
                    let mut exists = false;
                    for seen in &out {
                        if values_equal(seen, item)? {
                            exists = true;
                            break;
                        }
                    }
                    if !exists {
                        out.push(item.clone());
                    }
                }
                return Ok(Value::checked_list(out));
            }
            "mean" => {
                if items.is_empty() {
                    return Err(EvalError::Numeric(
                        "mean() 空列表未载明，按错误态处理".to_owned(),
                    ));
                }
                let mut sum = 0.0;
                for item in items {
                    sum += as_number(item)?;
                }
                return Ok(Value::Number(sum / items.len() as f64));
            }
            "map" | "filter" | "reduce" => {}
            _ => {}
        }
        // thunk 三函数：参数 0 是 thunk（ArgModeTable 单一来源）。
        if matches!(name, "map" | "filter" | "reduce") {
            let Some(thunk) = args.first() else {
                return Err(EvalError::TypeError(format!("{name}() 缺表达式参数")));
            };
            if !matches!(thunk, Arg::Thunk(_)) {
                return Err(EvalError::Internal(format!("{name} 第 1 参应为 Thunk")));
            }
            let thunk_expr = thunk.expr();
            if name == "reduce" {
                let Some(initial) = args.get(1) else {
                    return Err(EvalError::Numeric(
                        "reduce() 空列表/缺初值未载明，按错误态处理".to_owned(),
                    ));
                };
                if items.is_empty() {
                    return Err(EvalError::Numeric(
                        "reduce() 空列表未载明，按错误态处理".to_owned(),
                    ));
                }
                let mut acc = self.eval(initial.expr(), env)?;
                for (index, item) in items.iter().enumerate() {
                    self.step()?;
                    let pushed = env.push_all(vec![
                        ("value".to_owned(), item.clone()),
                        ("index".to_owned(), Value::Number(index as f64)),
                        ("acc".to_owned(), acc),
                    ]);
                    let result = self.eval(thunk_expr, env);
                    env.pop_n(pushed);
                    acc = result?;
                }
                return Ok(acc);
            }
            let mut out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                self.step()?;
                let pushed = env.push_all(vec![
                    ("value".to_owned(), item.clone()),
                    ("index".to_owned(), Value::Number(index as f64)),
                ]);
                let result = self.eval(thunk_expr, env);
                env.pop_n(pushed);
                let value = result?;
                if name == "filter" {
                    if truthy(&value)? {
                        out.push(item.clone());
                    }
                } else {
                    out.push(value);
                }
            }
            return Ok(Value::checked_list(out));
        }
        let args = self.eager_args(args, env)?;
        match name {
            "contains" => {
                let mut found = false;
                if let Some(needle) = args.first() {
                    for item in items {
                        if values_equal(item, needle)? {
                            found = true;
                            break;
                        }
                    }
                }
                Ok(Value::Bool(found))
            }
            "containsAll" => {
                let mut all = true;
                for needle in &args {
                    let mut found = false;
                    for item in items {
                        if values_equal(item, needle)? {
                            found = true;
                            break;
                        }
                    }
                    if !found {
                        all = false;
                        break;
                    }
                }
                Ok(Value::Bool(all))
            }
            "containsAny" => {
                let mut any = false;
                for needle in &args {
                    for item in items {
                        if values_equal(item, needle)? {
                            any = true;
                            break;
                        }
                    }
                    if any {
                        break;
                    }
                }
                Ok(Value::Bool(any))
            }
            "join" => {
                let sep = as_str(args.first())?;
                let parts: Vec<String> =
                    items.iter().map(display_value).collect::<Result<_, _>>()?;
                Ok(Value::Str(parts.join(sep)))
            }
            "slice" => {
                let start = slice_index_arg(args.first())?;
                let len = items.len() as isize;
                let from = normalize_slice_index(start, len);
                let to = match args.get(1) {
                    Some(value) => normalize_slice_index(slice_index_arg(Some(value))?, len),
                    None => items.len(),
                };
                if to <= from {
                    return Ok(Value::checked_list(Vec::new()));
                }
                Ok(Value::checked_list(items[from..to].to_vec()))
            }
            other => Err(EvalError::UnknownFunction(format!("list.{other}()"))),
        }
    }

    // ==================== Global 分组 ====================

    fn eval_call(
        &mut self,
        name: &str,
        args: &[Arg],
        env: &mut Environment,
    ) -> Result<Value, EvalError> {
        self.step()?;
        match name {
            "if" => {
                let Some(condition) = args.first() else {
                    return Err(EvalError::TypeError("if() 缺条件".to_owned()));
                };
                // condition 是 Eager；true/false 分支是 Thunk（U-06 惰性）。
                let cond_value = self.eval(condition.expr(), env)?;
                let branch = if truthy(&cond_value)? {
                    args.get(1)
                } else {
                    args.get(2)
                };
                match branch {
                    Some(arg) => self.eval(arg.expr(), env),
                    None => Ok(Value::Null), // 省略 falseResult 默认 null
                }
            }
            "list" => {
                let args = self.eager_args(args, env)?;
                match args.first() {
                    Some(Value::List(items)) => Ok(Value::checked_list(items.clone())),
                    Some(value) => Ok(Value::checked_list(vec![value.clone()])),
                    None => Err(EvalError::TypeError(
                        "list() 缺参数（签名要求 element: any）".to_owned(),
                    )),
                }
            }
            "file" => {
                let args = self.eager_args(args, env)?;
                let Some(value) = args.first() else {
                    return Err(EvalError::TypeError("file() 缺参数".to_owned()));
                };
                self.resolve_file(value)
            }
            "link" => {
                let args = self.eager_args(args, env)?;
                let Some(value) = args.first() else {
                    return Err(EvalError::TypeError("link() 缺参数".to_owned()));
                };
                let display = match args.get(1) {
                    Some(value) => Some(display_value(value)?),
                    None => None,
                };
                match value {
                    // URL 原文返回 URL 值；其余字符串按链接引用构造，不要求目标已存在
                    //（`link()` 的签名是构造 Link，不是解析文件；解析由 `file()`/`asFile()` 负责）。
                    Value::Str(path) if is_url(path) => Ok(Value::Url(UrlRef::new(path.clone()))),
                    Value::Url(_) => Ok(value.clone()),
                    Value::Str(path) => Ok(Value::Link(LinkRef::new(path.clone(), display))),
                    Value::File(file) => Ok(Value::Link(LinkRef::new(file.path.clone(), display))),
                    other => Err(EvalError::TypeError(format!(
                        "link() 参数须为 string | file，实际 {}",
                        type_name(other)
                    ))),
                }
            }
            "now" => Ok(Value::DateTime(self.ctx.clock.now())),
            "today" => Ok(Value::Date(self.ctx.clock.today())),
            "random" => Ok(Value::Number(self.ctx.rng.next_f64())),
            "date" => {
                let args = self.eager_args(args, env)?;
                let Some(Value::Str(text)) = args.first() else {
                    return Err(EvalError::TypeError("date() 参数须为字符串".to_owned()));
                };
                parse_date_text(text).map(Value::Date)
            }
            "duration" => {
                let args = self.eager_args(args, env)?;
                let Some(Value::Str(text)) = args.first() else {
                    return Err(EvalError::TypeError("duration() 参数须为字符串".to_owned()));
                };
                Ok(Value::Duration(parse_duration(text)?))
            }
            "html" => {
                let args = self.eager_args(args, env)?;
                Ok(Value::Html(HtmlValue::new(as_str(args.first())?)))
            }
            "image" => {
                let args = self.eager_args(args, env)?;
                let path = match args.first() {
                    Some(Value::Str(text)) => text.clone(),
                    Some(Value::File(file)) => file.path.clone(),
                    Some(Value::Url(url)) => url.url.clone(),
                    _ => return Err(EvalError::TypeError("image() 参数类型错误".to_owned())),
                };
                Ok(Value::Image(ImageRef::new(path)))
            }
            "icon" => {
                let args = self.eager_args(args, env)?;
                Ok(Value::Icon(IconRef::new(as_str(args.first())?)))
            }
            "escapeHTML" => {
                let args = self.eager_args(args, env)?;
                Ok(Value::Str(escape_html(as_str(args.first())?)))
            }
            "number" => {
                let args = self.eager_args(args, env)?;
                let Some(value) = args.first() else {
                    return Err(EvalError::TypeError("number() 缺参数".to_owned()));
                };
                match value {
                    Value::Number(_) => Ok(value.clone()),
                    Value::Bool(flag) => Ok(Value::Number(if *flag { 1.0 } else { 0.0 })),
                    Value::Str(text) => {
                        let parsed: f64 = text.trim().parse().map_err(|_| {
                            EvalError::Numeric(format!("number() 非法数值串：{text}"))
                        })?;
                        if parsed.is_finite() {
                            Ok(Value::Number(parsed))
                        } else {
                            Err(EvalError::Numeric(format!(
                                "number() 非法数值串（非有限数）：{text}"
                            )))
                        }
                    }
                    Value::Date(_) | Value::DateTime(_) => {
                        Ok(Value::Number(date_millis(value)? as f64))
                    }
                    other => Err(EvalError::TypeError(format!(
                        "number() 不支持 {}",
                        type_name(other)
                    ))),
                }
            }
            "max" | "min" => {
                let args = self.eager_args(args, env)?;
                if args.is_empty() {
                    return Err(EvalError::Numeric(format!("{name}() 缺参数")));
                }
                let numbers: Vec<f64> = args.iter().map(as_number).collect::<Result<_, _>>()?;
                let chosen = if name == "max" {
                    numbers.into_iter().fold(f64::NEG_INFINITY, f64::max)
                } else {
                    numbers.into_iter().fold(f64::INFINITY, f64::min)
                };
                Ok(Value::Number(chosen))
            }
            other => {
                // 未知函数解析成 AST，求值时错误态；thunk 参数仍保持惰性不求值。
                Err(EvalError::UnknownFunction(format!(
                    "{other}()（{} 个参数，ArgMode={:?}）",
                    args.len(),
                    ArgModeTable::mode(other, 0)
                )))
            }
        }
    }
}

/// 顶层单格求值：parse → eval → 任何错误收敛为 `Value::Error`（单格隔离）。
pub fn eval_cell(source: &str, ctx: &mut EvalContext<'_>) -> Value {
    let expr = match parse(source) {
        Ok(expr) => expr,
        Err(err) => return Value::Error(err),
    };
    let mut evaluator = Evaluator::new(ctx);
    let mut env = Environment::new();
    match evaluator.eval(&expr, &mut env) {
        Ok(value) => value,
        Err(err) => Value::Error(err),
    }
}

/// 顶层带步数预算的单格求值（资源上限测试用）。
pub fn eval_cell_with_budget(source: &str, ctx: &mut EvalContext<'_>, budget: StepBudget) -> Value {
    let expr = match parse(source) {
        Ok(expr) => expr,
        Err(err) => return Value::Error(err),
    };
    let mut evaluator = Evaluator::with_budget(ctx, budget);
    let mut env = Environment::new();
    match evaluator.eval(&expr, &mut env) {
        Ok(value) => value,
        Err(err) => Value::Error(err),
    }
}

// ==================== 纯辅助函数 ====================

/// truthy 封装：Error 值直接冒泡为错误（不静默当假）。
fn truthy(value: &Value) -> Result<bool, EvalError> {
    if let Value::Error(err) = value {
        return Err(err.clone());
    }
    Ok(is_truthy(value))
}

/// 转 f64（Number 直取，其余错误态）。
fn as_number(value: &Value) -> Result<f64, EvalError> {
    match value {
        Value::Number(number) => Ok(*number),
        Value::Error(err) => Err(err.clone()),
        other => Err(EvalError::TypeError(format!(
            "期望 number，实际 {}",
            type_name(other)
        ))),
    }
}

/// 转 f64（Option 版：缺失参数报错）。
fn as_number_arg(value: Option<&Value>) -> Result<f64, EvalError> {
    match value {
        Some(value) => as_number(value),
        None => Err(EvalError::TypeError("缺少数值参数".to_owned())),
    }
}

/// 转 &str。
fn as_str(value: Option<&Value>) -> Result<&str, EvalError> {
    match value {
        Some(Value::Str(text)) => Ok(text),
        Some(Value::Error(err)) => Err(err.clone()),
        Some(other) => Err(EvalError::TypeError(format!(
            "期望 string，实际 {}",
            type_name(other)
        ))),
        None => Err(EvalError::TypeError("缺少字符串参数".to_owned())),
    }
}

/// 把一串值收集为字符串切片（逐项校验类型）。
fn collect_strings(values: &[Value]) -> Result<Vec<&str>, EvalError> {
    values.iter().map(|value| as_str(Some(value))).collect()
}

/// 值的展示串（`join` / `toString` / table 单元格展示共用口径）。
///
/// 只覆盖「可转字符串」的标量：`Str` 原文、`Url` 原文、`Number` 走
/// [`crate::value::format_number`]（`3.0 → "3"`）、`Bool` 的 `true` / `false`、
/// `Null` 的 `null`。其余类型（`List` / `Object` / `File` / `Date` / …）**不猜**
/// 展示形态，返回类型错误；需要渲染的调用方自行决定回退文本。
///
/// # Errors
/// 值为错误态时原样传播；该类型不可转字符串时返回 [`EvalError::TypeError`]。
pub fn display_value(value: &Value) -> Result<String, EvalError> {
    match value {
        Value::Str(text) => Ok(text.clone()),
        Value::Url(url) => Ok(url.url.clone()),
        Value::Number(number) => format_number(*number),
        Value::Bool(flag) => Ok(flag.to_string()),
        Value::Null => Ok("null".to_owned()),
        Value::Error(err) => Err(err.clone()),
        other => Err(EvalError::TypeError(format!(
            "{} 不可转字符串",
            type_name(other)
        ))),
    }
}

/// 链接目标归一化（与 M1 `normalize_link_target` 同口径）。
fn normalize_target(target: &str) -> String {
    target
        .trim()
        .trim_end_matches(".md")
        .trim_matches('/')
        .to_lowercase()
}

/// Link 列表值。
fn link_list(links: Vec<LinkRef>) -> Value {
    Value::checked_list(links.into_iter().map(Value::Link).collect())
}

/// 是否为 URL 字符串。
fn is_url(text: &str) -> bool {
    text.starts_with("http://") || text.starts_with("https://")
}

/// JS `slice` 口径的下标归一：负索引从末尾算，越界按边界截断（不报错）。
fn normalize_slice_index(index: isize, len: isize) -> usize {
    let resolved = if index < 0 { len + index } else { index };
    resolved.clamp(0, len) as usize
}

/// `slice` 下标参数：必须是有限数（小数向零截断，与 JS ToInteger 一致）。
fn slice_index_arg(value: Option<&Value>) -> Result<isize, EvalError> {
    let number = as_number_arg(value)?;
    if !number.is_finite() {
        return Err(EvalError::TypeError(format!(
            "slice 下标须为有限数，实际 {number}"
        )));
    }
    let truncated = number.trunc();
    if truncated < isize::MIN as f64 || truncated > isize::MAX as f64 {
        return Err(EvalError::IndexOutOfBounds(format!(
            "slice 下标超出范围：{number}"
        )));
    }
    Ok(truncated as isize)
}

/// 非负整数参数（`repeat` 次数等）：负数 / 小数 / 非有限数一律错误态。
fn non_negative_integer(number: f64, what: &str) -> Result<usize, EvalError> {
    if !number.is_finite() || number < 0.0 || number.fract() != 0.0 {
        return Err(EvalError::TypeError(format!(
            "{what}须为非负整数，实际 {number}"
        )));
    }
    if number > usize::MAX as f64 {
        return Err(EvalError::IndexOutOfBounds(format!(
            "{what}超出范围：{number}"
        )));
    }
    Ok(number as usize)
}

/// 展开 `$1` 捕获组替换。
fn expand_replacement(replacement: &str, caps: &regex::Captures) -> String {
    let mut out = String::new();
    let mut chars = replacement.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '$' {
            match chars.peek().copied() {
                Some('$') => {
                    chars.next();
                    out.push('$');
                }
                Some(digit) if digit.is_ascii_digit() => {
                    chars.next();
                    let index = digit.to_digit(10).unwrap_or(0) as usize;
                    if let Some(matched) = caps.get(index) {
                        out.push_str(matched.as_str());
                    }
                }
                _ => out.push('$'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// 日期字段元组 `(year, month, day, hour, minute, second, millisecond)`。
type DateParts = (i32, u32, u32, u32, u32, u32, u32);

/// 提取日期字段。
fn date_parts(value: &Value) -> Result<DateParts, EvalError> {
    match value {
        Value::Date(date) => Ok((date.year(), date.month(), date.day(), 0, 0, 0, 0)),
        Value::DateTime(dt) => Ok((
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
            dt.timestamp_subsec_millis(),
        )),
        other => Err(EvalError::TypeError(format!(
            "期望 date | datetime，实际 {}",
            type_name(other)
        ))),
    }
}

/// 日期转毫秒（用于 number() 与 relative()）。
fn date_millis(value: &Value) -> Result<i64, EvalError> {
    match value {
        Value::Date(date) => Ok(date
            .and_hms_opt(0, 0, 0)
            .map(|dt| dt.and_utc().timestamp_millis())
            .unwrap_or(0)),
        Value::DateTime(dt) => Ok(dt.timestamp_millis()),
        other => Err(EvalError::TypeError(format!(
            "期望 date，实际 {}",
            type_name(other)
        ))),
    }
}

/// 解析 `YYYY-MM-DD` 或 `YYYY-MM-DD HH:mm:ss`。
///
/// 官方签名的输入格式是后者；日期部分是真实用法必需。时间部分只校验格式并丢弃
/// （返回类型是 date），多余字段一律错误态，不静默吞掉。
fn parse_date_text(text: &str) -> Result<NaiveDate, EvalError> {
    let trimmed = text.trim();
    let mut parts = trimmed.split_whitespace();
    let Some(date_part) = parts.next() else {
        return Err(EvalError::Numeric("date() 空字符串".to_owned()));
    };
    let date = NaiveDate::parse_from_str(date_part, "%Y-%m-%d").map_err(|_| {
        EvalError::Numeric(format!(
            "date() 无法解析日期：{text}（期望 YYYY-MM-DD [HH:mm:ss]）"
        ))
    })?;
    if let Some(time_part) = parts.next() {
        NaiveTime::parse_from_str(time_part, "%H:%M:%S").map_err(|_| {
            EvalError::Numeric(format!("date() 无法解析时间：{time_part}（期望 HH:mm:ss）"))
        })?;
        if parts.next().is_some() {
            return Err(EvalError::Numeric(format!("date() 参数多余：{text}")));
        }
    }
    Ok(date)
}

/// Moment.js 子集格式化（YYYY / MM / DD / HH / mm / ss / SSS）。
fn format_date(value: &Value, fmt: &str) -> Result<String, EvalError> {
    let (year, month, day, hour, minute, second, millisecond) = date_parts(value)?;
    let mut out = fmt.to_owned();
    for (token, replacement) in [
        ("YYYY", format!("{year:04}")),
        ("MM", format!("{month:02}")),
        ("DD", format!("{day:02}")),
        ("HH", format!("{hour:02}")),
        ("mm", format!("{minute:02}")),
        ("ss", format!("{second:02}")),
        ("SSS", format!("{millisecond:03}")),
    ] {
        out = out.replace(token, &replacement);
    }
    Ok(out)
}

/// 相对时间文案（简化：秒/分/时/天）。
fn relative_text(target_millis: i64, now_millis: i64) -> String {
    let delta_secs = (now_millis - target_millis) / 1000;
    let (amount, unit) = if delta_secs.abs() < 60 {
        (delta_secs, "second")
    } else if delta_secs.abs() < 3600 {
        (delta_secs / 60, "minute")
    } else if delta_secs.abs() < 86_400 {
        (delta_secs / 3600, "hour")
    } else {
        (delta_secs / 86_400, "day")
    };
    let plural = if amount.abs() == 1 { "" } else { "s" };
    if amount >= 0 {
        format!("{amount} {unit}{plural} ago")
    } else {
        format!("in {} {unit}{plural}", -amount)
    }
}

/// HTML 转义。
fn escape_html(text: &str) -> String {
    text.chars()
        .flat_map(|ch| match ch {
            '&' => "&amp;".chars().collect::<Vec<_>>(),
            '<' => "&lt;".chars().collect(),
            '>' => "&gt;".chars().collect(),
            '"' => "&quot;".chars().collect(),
            '\'' => "&#39;".chars().collect(),
            other => vec![other],
        })
        .collect()
}
