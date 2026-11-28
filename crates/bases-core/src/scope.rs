//! 求值作用域环境（ADR 0027 §3.4-2 / U-11 内层遮蔽外层）。
//!
//! `Environment{frames: Vec<ScopeFrame>}` 是一个栈；lookup 从尾向头查找，
//! 因此子环境的同名绑定天然覆盖外层（词法作用域惯例，2026-11-23 用户裁定）。
//! map/filter 每元素 push(`value`,`index`)；reduce 额外 push(`acc`)；
//! `if` 只求值选中分支，不引入新绑定。

use crate::value::Value;

/// 一帧中的一个绑定。
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeFrame {
    /// 绑定名（value / index / acc / values 或全局注入名）。
    pub name: String,
    /// 绑定值。
    pub value: Value,
}

impl ScopeFrame {
    /// 构造绑定帧。
    #[must_use]
    pub fn new(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// 词法作用域环境（绑定栈，尾 = 内层）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Environment {
    /// 绑定栈；lookup 从尾向头。
    pub frames: Vec<ScopeFrame>,
}

impl Environment {
    /// 空环境。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 压入一个绑定（内层）。
    pub fn push(&mut self, name: impl Into<String>, value: Value) {
        self.frames.push(ScopeFrame::new(name, value));
    }

    /// 弹出最近一个绑定。
    pub fn pop(&mut self) {
        self.frames.pop();
    }

    /// 从内向外查找绑定；内层遮蔽外层（U-11）。
    #[must_use]
    pub fn lookup(&self, name: &str) -> Option<&Value> {
        self.frames
            .iter()
            .rev()
            .find(|frame| frame.name == name)
            .map(|frame| &frame.value)
    }

    /// 当前栈深度（用于成对 push/pop 的测试断言）。
    #[must_use]
    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    /// 压入一批绑定，返回压入数量（便于按数量回弹）。
    pub fn push_all(&mut self, bindings: Vec<(String, Value)>) -> usize {
        let count = bindings.len();
        for (name, value) in bindings {
            self.push(name, value);
        }
        count
    }

    /// 回弹 `count` 个绑定。
    pub fn pop_n(&mut self, count: usize) {
        for _ in 0..count {
            self.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Environment;
    use crate::value::Value;

    #[test]
    fn inner_binding_shadows_outer_u11() {
        let mut env = Environment::new();
        env.push("value", Value::Number(1.0));
        assert_eq!(env.lookup("value"), Some(&Value::Number(1.0)));
        // 内层 map 绑定遮蔽外层。
        env.push("value", Value::Number(10.0));
        assert_eq!(env.lookup("value"), Some(&Value::Number(10.0)));
        env.pop();
        assert_eq!(env.lookup("value"), Some(&Value::Number(1.0)));
    }

    #[test]
    fn push_all_and_pop_n_are_symmetric() {
        let mut env = Environment::new();
        let count = env.push_all(vec![
            ("value".to_owned(), Value::Number(2.0)),
            ("index".to_owned(), Value::Number(0.0)),
        ]);
        assert_eq!(env.depth(), 2);
        assert_eq!(env.lookup("index"), Some(&Value::Number(0.0)));
        env.pop_n(count);
        assert_eq!(env.depth(), 0);
        assert_eq!(env.lookup("value"), None);
    }
}
