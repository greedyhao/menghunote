//! Bases 表达式引擎的纯语义层（ADR 0027 M2）。
//!
//! 零 IO / 零 UI / 零 storage / 零 gpui：输入是「表达式源码 + 注入的上下文」，
//! 输出是 [`Value`]。所有递归受 [`limits`] 预算约束，单格失败收敛为值错误态。

pub mod ast;
pub mod context;
pub mod dependency;
pub mod error;
pub mod eval;
pub mod functions;
pub mod lexer;
pub mod limits;
pub mod parser;
pub mod scope;
pub mod value;
pub mod value_ops;

pub use ast::{Arg, BinOp, Expr, Lit, ScopedName, UnOp};
pub use context::{
    Clock, EvalContext, FixedClock, FixedRng, NoNotes, NoteLookup, NoteView, Rng, ThisRef,
};
pub use dependency::{
    detect_cycles, invalidate, lookup_depth_guard, topological_order, ColumnConsumers,
    DependencyCycle, DependencyEdge, InvalidatedCell,
};
pub use error::{
    EvalError, ResourceLimitKind, UnverifiedTag, UNVERIFIED_U02_FILE_BASENAME,
    UNVERIFIED_U03_RENDER_COMPARISON, UNVERIFIED_U04_OBJECT_LITERAL,
    UNVERIFIED_U07_BARE_LIST_FILTER, UNVERIFIED_U08_FILTER_COEXIST, UNVERIFIED_U10_TYPES_JSON,
};
pub use eval::{eval_cell, eval_cell_with_budget, Evaluator};
pub use functions::{ArgMode, ArgModeTable};
pub use limits::{
    StepBudget, MAX_AST_DEPTH, MAX_EVAL_STEPS, MAX_LIST_LEN, MAX_LOOKUP_DEPTH,
    MAX_REGEX_MATCHES_PER_CALL, MAX_REGEX_PATTERN_BYTES, MAX_REGEX_SUBJECT_BYTES, MAX_STRING_BYTES,
    REGEX_DFA_SIZE_LIMIT, REGEX_SIZE_LIMIT,
};
pub use scope::{Environment, ScopeFrame};
pub use value::{
    DurationValue, FileRef, HtmlValue, IconRef, ImageRef, LinkRef, RegexValue, UrlRef, Value,
};
