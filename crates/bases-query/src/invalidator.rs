//! `storage::DependencyInvalidator` 实现（ADR 0027 §3.6 / §6.1-C）。
//!
//! query 在**内存**维护：
//! - M1 边表快照（`DependencyEdgeView` → core `DependencyEdge`）；
//! - 列级消费者 `target_note → [(reader_note, column)]`（由公式静态解析 + 边表 join 得出）。
//!
//! `invalidate` / `detect_cycles` 直接调 core 纯算法，本模块不做图计算，
//! 只做数据映射与 trait 实现；不改 M1 schema。

use menghunote_bases_core::dependency::{
    detect_cycles as core_detect_cycles, invalidate as core_invalidate, ColumnConsumers,
    DependencyEdge as CoreEdge, InvalidatedCell,
};
use menghunote_storage::{DependencyEdgeView, DependencyInvalidator, InvalidatedRow, StorageError};

/// 基于内存边表与列级消费者的失效器。
#[derive(Debug, Clone, Default)]
pub struct QueryInvalidator {
    /// M1 边表快照（from 依赖 to）。
    edges: Vec<CoreEdge>,
    /// 列级消费者索引。
    consumers: ColumnConsumers,
}

impl QueryInvalidator {
    /// 用 M1 边表视图构造（未解析目标保留但 core 算法不传播）。
    #[must_use]
    pub fn from_edges(edges: &[DependencyEdgeView]) -> Self {
        let mapped: Vec<CoreEdge> = edges
            .iter()
            .map(|edge| CoreEdge {
                from: edge.from_note_id.clone(),
                to: edge.to_note_id.clone(),
            })
            .collect();
        Self {
            edges: mapped,
            consumers: ColumnConsumers::new(),
        }
    }

    /// 设置列级消费者索引（由 `formula_graph::build_consumers` 产出）。
    pub fn set_consumers(&mut self, consumers: ColumnConsumers) {
        self.consumers = consumers;
    }

    /// 追加一条边（构建期用）。
    pub fn add_edge(&mut self, from: impl Into<String>, to: Option<String>) {
        self.edges.push(CoreEdge {
            from: from.into(),
            to,
        });
    }

    /// 当前边数。
    #[must_use]
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// 直接调用 core 失效算法（供不通过 trait 的场景使用）。
    #[must_use]
    pub fn invalidate_cells(&self, changed: &[String]) -> Vec<InvalidatedCell> {
        core_invalidate(&self.edges, &self.consumers, changed)
    }

    /// 直接调用 core 环检测（返回 `A → B → A` 序列）。
    #[must_use]
    pub fn cycles(&self) -> Vec<Vec<String>> {
        core_detect_cycles(&self.edges)
    }
}

impl DependencyInvalidator for QueryInvalidator {
    fn invalidate(&self, changed: &[String]) -> Result<Vec<InvalidatedRow>, StorageError> {
        // 本实现是纯内存算法，不产生 IO 错误；函数签名保留 StorageError 以对齐 M1 契约。
        let cells = core_invalidate(&self.edges, &self.consumers, changed);
        Ok(cells
            .into_iter()
            .map(|cell| InvalidatedRow {
                note_id: cell.note_id,
                column: cell.column,
            })
            .collect())
    }

    fn detect_cycles(&self) -> Result<Vec<Vec<String>>, StorageError> {
        Ok(core_detect_cycles(&self.edges))
    }
}

#[cfg(test)]
mod tests {
    use super::QueryInvalidator;
    use menghunote_bases_core::dependency::ColumnConsumers;
    use menghunote_storage::DependencyInvalidator;

    #[test]
    fn trait_invalidate_maps_cells_to_rows() {
        let mut invalidator = QueryInvalidator::default();
        invalidator.add_edge("A", Some("B".to_owned()));
        let mut consumers = ColumnConsumers::new();
        consumers.insert(
            "B".to_owned(),
            vec![("A".to_owned(), "formula_x".to_owned())],
        );
        invalidator.set_consumers(consumers);

        let rows = invalidator
            .invalidate(&["B".to_owned()])
            .expect("纯内存无 IO 错误");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].note_id, "A");
        assert_eq!(rows[0].column, "formula_x");
    }

    #[test]
    fn trait_detect_cycles_returns_closed_loop() {
        let mut invalidator = QueryInvalidator::default();
        invalidator.add_edge("A", Some("B".to_owned()));
        invalidator.add_edge("B", Some("A".to_owned()));
        let cycles = invalidator.detect_cycles().expect("纯内存无 IO 错误");
        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].first(), cycles[0].last());
    }

    #[test]
    fn unresolved_target_does_not_propagate() {
        let mut invalidator = QueryInvalidator::default();
        invalidator.add_edge("A", None); // to_note_id = NULL
        let mut consumers = ColumnConsumers::new();
        consumers.insert("A".to_owned(), vec![("X".to_owned(), "c".to_owned())]);
        invalidator.set_consumers(consumers);
        // changed=A：consumers[A] 会命中 X（A 自身被改，其消费者失效）——这是对的；
        // 但未解析边不会让 A 成为别人的传播源。这里 changed=A 也应失效 X。
        assert_eq!(invalidator.invalidate_cells(&["A".to_owned()]).len(), 1);
        // changed=别的笔记：未解析边不传播。
        assert!(invalidator.invalidate_cells(&["Z".to_owned()]).is_empty());
    }
}
