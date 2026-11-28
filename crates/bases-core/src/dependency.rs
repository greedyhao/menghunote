//! 跨笔记依赖图纯算法（ADR 0027 §3.6 / §6.1-C）。
//!
//! 只做纯图计算，不碰 storage/IO：
//! - [`invalidate`]：给定变更笔记，沿**入边** BFS 传播到所有引用它的笔记，
//!   `to_note_id = None` 的边不传播，结果去重；
//! - [`detect_cycles`]：DFS 三色标记检测环，返回 `A → B → A` 的 note_id 序列；
//! - [`lookup_depth_guard`]：lookup 深度 + visited 防环双保险（轨道⑤）。
//!
//! query 层负责把 M1 边表 + 内存列级映射喂进来，并把 [`InvalidatedCell`] 映射成
//! `storage::InvalidatedRow`；本模块不依赖 storage。

use std::collections::{HashMap, HashSet, VecDeque};

use crate::error::{EvalError, ResourceLimitKind};
use crate::limits::MAX_LOOKUP_DEPTH;

/// 一条有向依赖边：`from` 依赖 `to`（`from` 读取 `to` 的属性/文件）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DependencyEdge {
    /// 依赖方（读取者）。
    pub from: String,
    /// 被依赖方（被读取者）；`None` 表示未解析目标，不参与传播。
    pub to: Option<String>,
}

impl DependencyEdge {
    /// 构造已解析的边。
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: Some(to.into()),
        }
    }

    /// 构造未解析目标边（`to_note_id = NULL`）。
    #[must_use]
    pub fn unresolved(from: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: None,
        }
    }
}

/// 一行需要失效的结果（core 侧；query 映射到 `storage::InvalidatedRow`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InvalidatedCell {
    /// 行所属笔记（依赖方）。
    pub note_id: String,
    /// 被失效的列名。
    pub column: String,
}

/// 列级消费者索引：`target_note → [(reader_note, column)]`。
///
/// query 由「公式静态解析 + M1 边表 join」在内存构建，不落 M1 schema。
pub type ColumnConsumers = HashMap<String, Vec<(String, String)>>;

/// 入边 BFS 传播：变更 `changed` 中的笔记时，所有（传递）引用它的行都要失效。
///
/// - `to_note_id = None` 的边不产生跨笔记失效；
/// - 结果按 `(note_id, column)` 去重；
/// - 空输入返回空结果；visited 防环不会死循环。
#[must_use]
pub fn invalidate(
    edges: &[DependencyEdge],
    consumers: &ColumnConsumers,
    changed: &[String],
) -> Vec<InvalidatedCell> {
    if changed.is_empty() {
        return Vec::new();
    }

    // 反向邻接：被读取者 → 读取者集合（入边传播）。
    let mut incoming: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in edges {
        if let Some(to) = &edge.to {
            incoming
                .entry(to.as_str())
                .or_default()
                .push(edge.from.as_str());
        }
    }

    let mut visited_notes: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = changed.iter().cloned().collect();
    let mut result_set: HashSet<InvalidatedCell> = HashSet::new();

    while let Some(current) = queue.pop_front() {
        let readers: Vec<String> = incoming
            .get(current.as_str())
            .map(|list| list.iter().map(|s| (*s).to_owned()).collect())
            .unwrap_or_default();

        // 列级失效：只有登记了「读取者 + 列」的行才进结果。
        if let Some(rows) = consumers.get(&current) {
            for (reader, column) in rows {
                result_set.insert(InvalidatedCell {
                    note_id: reader.clone(),
                    column: column.clone(),
                });
            }
        }

        for reader in readers {
            if visited_notes.insert(reader.clone()) {
                queue.push_back(reader);
            }
        }
    }

    let mut result: Vec<InvalidatedCell> = result_set.into_iter().collect();
    result.sort_by(|a, b| (&a.note_id, &a.column).cmp(&(&b.note_id, &b.column)));
    result
}

/// DFS 三色环检测：返回每个环的 note_id 序列（`A → B → A`，首尾同一节点）。
///
/// 仅遍历已解析边；未解析目标不入图。多个环按发现顺序返回，环内节点去重。
#[must_use]
pub fn detect_cycles(edges: &[DependencyEdge]) -> Vec<Vec<String>> {
    let mut graph: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut nodes: Vec<&str> = Vec::new();
    let mut seen_nodes: HashSet<&str> = HashSet::new();
    for edge in edges {
        if let Some(to) = &edge.to {
            if seen_nodes.insert(edge.from.as_str()) {
                nodes.push(edge.from.as_str());
            }
            if seen_nodes.insert(to.as_str()) {
                nodes.push(to.as_str());
            }
            graph
                .entry(edge.from.as_str())
                .or_default()
                .push(to.as_str());
        }
    }

    let mut color: HashMap<&str, DetectColor> = HashMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();
    let mut reported: HashSet<Vec<String>> = HashSet::new();

    for node in nodes {
        if color.get(node).copied().unwrap_or(DetectColor::White) == DetectColor::White {
            dfs(
                node,
                &graph,
                &mut color,
                &mut stack,
                &mut cycles,
                &mut reported,
            );
        }
    }
    cycles
}

/// DFS 辅助（递归深度受节点数约束；调用方保证边表规模受控）。
fn dfs<'a>(
    node: &'a str,
    graph: &HashMap<&'a str, Vec<&'a str>>,
    color: &mut HashMap<&'a str, DetectColor>,
    stack: &mut Vec<String>,
    cycles: &mut Vec<Vec<String>>,
    reported: &mut HashSet<Vec<String>>,
) {
    color.insert(node, DetectColor::Gray);
    stack.push(node.to_owned());
    if let Some(neighbors) = graph.get(node) {
        for &next in neighbors {
            match color.get(next).copied().unwrap_or(DetectColor::White) {
                DetectColor::White => dfs(next, graph, color, stack, cycles, reported),
                DetectColor::Gray => {
                    // 找到回边：截取栈中从 next 到当前的部分，闭合成环。
                    if let Some(start) = stack.iter().position(|item| item == next) {
                        let mut cycle: Vec<String> = stack[start..].to_vec();
                        cycle.push(next.to_owned());
                        let canonical = canonical_cycle(&cycle);
                        if reported.insert(canonical) {
                            cycles.push(cycle);
                        }
                    }
                }
                DetectColor::Black => {}
            }
        }
    }
    stack.pop();
    color.insert(node, DetectColor::Black);
}

/// DFS 颜色（独立定义以缩小可见面）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum DetectColor {
    White,
    Gray,
    Black,
}

/// 环的规范化表示（旋转到最小节点起头）用于去重。
fn canonical_cycle(cycle: &[String]) -> Vec<String> {
    if cycle.len() < 2 {
        return cycle.to_vec();
    }
    let body = &cycle[..cycle.len() - 1]; // 去掉闭合的尾节点
    let min_index = body
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.cmp(b))
        .map_or(0, |(index, _)| index);
    let mut canonical: Vec<String> = body[min_index..]
        .iter()
        .chain(body[..min_index].iter())
        .cloned()
        .collect();
    canonical.push(canonical[0].clone());
    canonical
}

/// lookup 防环守卫：跟踪已访问 note_id，深度不得超过 `MAX_LOOKUP_DEPTH`。
///
/// # Errors
/// 深度超限返回 `ResourceLimit(LookupDepth)`；检测到环（重复 note_id）也返回同错误态。
pub fn lookup_depth_guard(visited: &mut Vec<String>, next: &str) -> Result<(), EvalError> {
    if visited.len() >= MAX_LOOKUP_DEPTH {
        return Err(EvalError::resource(ResourceLimitKind::LookupDepth));
    }
    if visited.iter().any(|id| id == next) {
        return Err(EvalError::resource(ResourceLimitKind::LookupDepth));
    }
    visited.push(next.to_owned());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{detect_cycles, invalidate, lookup_depth_guard, ColumnConsumers, DependencyEdge};
    use crate::error::{EvalError, ResourceLimitKind};
    use crate::limits::MAX_LOOKUP_DEPTH;

    #[test]
    fn invalidate_propagates_through_incoming_edges_deduped() {
        // A 读 B，C 读 A；B 变更 → A 失效 → C 失效。
        let edges = vec![
            DependencyEdge::new("A", "B"),
            DependencyEdge::new("C", "A"),
            DependencyEdge::new("D", "B"),
        ];
        let mut consumers = ColumnConsumers::new();
        consumers.insert(
            "B".to_owned(),
            vec![
                ("A".to_owned(), "formula_x".to_owned()),
                ("D".to_owned(), "col_z".to_owned()),
            ],
        );
        consumers.insert(
            "A".to_owned(),
            vec![("C".to_owned(), "formula_y".to_owned())],
        );

        let rows = invalidate(&edges, &consumers, &["B".to_owned()]);
        assert_eq!(rows.len(), 3, "A/C/D 都应失效");
        assert!(rows
            .iter()
            .any(|r| r.note_id == "A" && r.column == "formula_x"));
        assert!(rows
            .iter()
            .any(|r| r.note_id == "C" && r.column == "formula_y"));
        assert!(rows.iter().any(|r| r.note_id == "D" && r.column == "col_z"));
    }

    #[test]
    fn unresolved_edges_do_not_propagate() {
        let edges = vec![
            DependencyEdge::unresolved("A"),
            DependencyEdge::new("B", "A"),
        ];
        let mut consumers = ColumnConsumers::new();
        consumers.insert("A".to_owned(), vec![("B".to_owned(), "f".to_owned())]);
        let rows = invalidate(&edges, &consumers, &["A".to_owned()]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].note_id, "B");
    }

    #[test]
    fn empty_change_is_noop() {
        let rows = invalidate(&[], &ColumnConsumers::new(), &[]);
        assert!(rows.is_empty());
    }

    #[test]
    fn detect_cycle_returns_a_to_b_to_a() {
        let edges = vec![
            DependencyEdge::new("A", "B"),
            DependencyEdge::new("B", "C"),
            DependencyEdge::new("C", "A"),
        ];
        let cycles = detect_cycles(&edges);
        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].first(), cycles[0].last(), "环须闭合");
        assert_eq!(cycles[0].len(), 4);
    }

    #[test]
    fn acyclic_graph_returns_no_cycles() {
        let edges = vec![DependencyEdge::new("A", "B"), DependencyEdge::new("B", "C")];
        assert!(detect_cycles(&edges).is_empty());
    }

    #[test]
    fn lookup_guard_stops_cycles_and_depth() {
        let mut visited = Vec::new();
        assert!(lookup_depth_guard(&mut visited, "A").is_ok());
        assert!(lookup_depth_guard(&mut visited, "B").is_ok());
        assert_eq!(
            lookup_depth_guard(&mut visited, "A"),
            Err(EvalError::resource(ResourceLimitKind::LookupDepth)),
            "重复访问即环"
        );
        let mut deep: Vec<String> = (0..MAX_LOOKUP_DEPTH).map(|i| format!("n{i}")).collect();
        assert_eq!(
            lookup_depth_guard(&mut deep, "overflow"),
            Err(EvalError::resource(ResourceLimitKind::LookupDepth))
        );
    }
}
