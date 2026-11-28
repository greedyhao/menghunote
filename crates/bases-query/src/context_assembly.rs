//! 求值上下文装配（ADR 0027 §3.8：Clock + This + Rng + 注入 + 预算）。
//!
//! - `SeededRng`：query 内 seeded xorshift（零外部依赖、可复现），实现 core::Rng；
//!   `fresh_rng` 暴露入口，刷新时机交 M3；
//! - `SystemClock`：调用方无测试时钟时的默认实现（query 可读系统时间，core 不可）；
//! - `assemble`：把 typed 视图 / Clock / This / Rng / 绑定组装成 core::EvalContext。

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use menghunote_bases_core::context::{Clock, EvalContext, NoteLookup, Rng, ThisRef};
use menghunote_bases_core::value::Value;

/// seeded xorshift64 随机源（可复现，零外部依赖）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeededRng {
    /// 当前状态（非零）。
    state: u64,
}

impl SeededRng {
    /// 用种子构造；种子为 0 时替换为固定非零值（xorshift 全零会停滞）。
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    /// 下一次原始 u64（xorshift64*）。
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

impl Rng for SeededRng {
    fn next_f64(&mut self) -> f64 {
        // 取高 53 位映射到 [0, 1)，浮点可精确表示。
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// 新建一个可复现 RNG（刷新时机由调用方/M3 决定）。
#[must_use]
pub fn fresh_rng(seed: u64) -> SeededRng {
    SeededRng::new(seed)
}

/// 默认系统时钟（query 层可读系统时间；core 只认 [`Clock`] trait）。
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<FixedOffset> {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs() as i64);
        DateTime::<Utc>::from_timestamp(secs, 0)
            .unwrap_or_default()
            .fixed_offset()
    }

    fn today(&self) -> NaiveDate {
        Utc::now().date_naive()
    }
}

/// 装配参数（clock / rng / notes 共用同一生命周期，对齐 `EvalContext<'a>`）。
pub struct Assembly<'a> {
    /// `this` 上下文（默认 MainView）。
    pub this: ThisRef,
    /// 时钟。
    pub clock: &'a dyn Clock,
    /// 随机源。
    pub rng: &'a mut dyn Rng,
    /// 跨笔记查找（可选）。
    pub notes: Option<&'a dyn NoteLookup>,
    /// 注入绑定（note / file / this / formula / values 等）。
    pub bindings: BTreeMap<String, Value>,
}

/// 把参数装配成 core 求值上下文（M2 上层调用入口）。
#[must_use]
pub fn assemble<'a>(params: Assembly<'a>) -> EvalContext<'a> {
    let mut ctx = EvalContext::new(params.this, params.clock, params.rng);
    if let Some(notes) = params.notes {
        ctx = ctx.with_notes(notes);
    }
    for (name, value) in params.bindings {
        ctx.bind(name, value);
    }
    ctx
}

#[cfg(test)]
mod tests {
    use super::{assemble, fresh_rng, Assembly, SeededRng, SystemClock};
    use menghunote_bases_core::context::{Clock, Rng, ThisRef};
    use menghunote_bases_core::value::Value;
    use std::collections::BTreeMap;

    #[test]
    fn seeded_rng_is_reproducible() {
        let mut a = fresh_rng(42);
        let mut b = SeededRng::new(42);
        for _ in 0..10 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = fresh_rng(43);
        assert_ne!(c.next_u64(), fresh_rng(42).next_u64());
    }

    #[test]
    fn rng_output_in_unit_interval() {
        let mut rng = fresh_rng(7);
        for _ in 0..1000 {
            let value = rng.next_f64();
            assert!((0.0..1.0).contains(&value));
        }
    }

    #[test]
    fn assemble_injects_bindings_and_this() {
        let clock = SystemClock;
        let mut rng = fresh_rng(1);
        let mut bindings = BTreeMap::new();
        bindings.insert(
            "values".to_owned(),
            Value::checked_list(vec![Value::Number(1.0)]),
        );
        let ctx = assemble(Assembly {
            this: ThisRef::Embedded,
            clock: &clock,
            rng: &mut rng,
            notes: None,
            bindings,
        });
        assert_eq!(ctx.this, ThisRef::Embedded);
        assert!(ctx.bindings.contains_key("values"));
        let _ = clock.today();
    }
}
