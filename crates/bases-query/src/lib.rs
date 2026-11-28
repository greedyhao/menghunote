//! Bases 只读查询层（ADR 0027 M2）。
//!
//! raw→typed 转换、NoteLookup 实现、上下文装配、rollup、
//! `storage::DependencyInvalidator` 实现、错误态映射。
//! 不含求值语义（求值只在 `menghunote-bases-core`），不依赖 UI / gpui。

pub mod bindings;
pub mod context_assembly;
pub mod error_map;
pub mod formula_graph;
pub mod invalidator;
pub mod notes_view;
pub mod raw_to_typed;
pub mod rollup;

pub use bindings::{row_bindings, this_note};
pub use context_assembly::{assemble, fresh_rng, Assembly, SeededRng, SystemClock};
pub use error_map::{is_frozen_basename, unverified_of};
pub use formula_graph::{
    build_consumers, consumers_to_edges, formula_order, formula_references, referenced_targets,
    FormulaDecl,
};
pub use invalidator::QueryInvalidator;
pub use notes_view::{raw_note_to_view, NotesView};
pub use raw_to_typed::{infer_raw_value, properties_to_object};
pub use rollup::{as_file, by_link, normalize_link_target, note_by_id};
