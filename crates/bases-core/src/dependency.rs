//! 跨笔记依赖图纯算法（ADR 0027 §3.6 / §6.1-C）。
//!
//! 只做纯图计算，不碰 storage/IO：
//! - [`invalidate`]：给定变更笔记，沿**入边** BFS 传播到所有引用它的笔记，
//!   `to_note_id = None` 的边不传播，结果去重；
//! - [`detect_cycles`]：DFS 三色标记检测环，返回 `A → B → A` 的 note_id 序列；
//! - [`topological_order`]：Kahn 拓扑排序，依赖在前、依赖者在后，有环返回
//!   [`DependencyCycle`]（闭合序列）；
//! - [`lookup_depth_guard`]：lookup 深度 + visited 防环双保险（轨道⑤）。
//!
//! query 层负责把 M1 边表 + 内存列级映射喂进来，并把 [`InvalidatedCell`] 映射成
//! `storage::InvalidatedRow`；本模块不依赖 storage。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;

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

/// 依赖环：`nodes` 是闭合序列，首尾为同一节点（如 `A → B → A` 对应 `[A, B, A]`）。
///
/// 由 [`topological_order`] 在无法排出全序时返回；formula 求值方据此明确报错，
/// 而不是进入可能递归的求值过程（ADR 0027 §3.6）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyCycle {
    /// 环上节点（含闭合尾节点；首尾相同）。
    pub nodes: Vec<String>,
}

impl fmt::Display for DependencyCycle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "依赖环：{}", self.nodes.join(" → "))
    }
}

impl std::error::Error for DependencyCycle {}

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

/// 拓扑排序：`from` 依赖 `to` ⇒ 输出中 `to` 必须早于 `from`。
///
/// - 只处理 `nodes` 内节点（自动去重）；`to = None`、`to` 不在 `nodes` 内或
///   `from` 不在 `nodes` 内的边一律忽略（未解析目标 / 外部引用）；
/// - 同层就绪节点按字典序出队（BTreeSet），保证输入相同则输出确定；
/// - 有环返回 [`DependencyCycle`]，`nodes` 为闭合序列（首尾同一节点，含环上全部节点）；
/// - 空输入返回 `Ok(vec![])`。
///
/// # Errors
/// 图中有环时返回 [`DependencyCycle`]（求值方须停止，不得进入公式求值）。
pub fn topological_order(
    nodes: &[String],
    edges: &[DependencyEdge],
) -> Result<Vec<String>, DependencyCycle> {
    let unique_nodes: BTreeSet<String> = nodes.iter().cloned().collect();
    if unique_nodes.is_empty() {
        return Ok(Vec::new());
    }

    // 每个节点的未完成依赖数，以及「依赖 → 依赖它的节点」反向邻接。
    let mut dep_count: BTreeMap<String, usize> =
        unique_nodes.iter().map(|node| (node.clone(), 0)).collect();
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut depends_on: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut seen_edges: HashSet<(String, String)> = HashSet::new();
    for edge in edges {
        let Some(to) = &edge.to else {
            continue; // 未解析目标不参与图
        };
        if !unique_nodes.contains(to) || !unique_nodes.contains(&edge.from) {
            continue; // 外部引用不引入新节点
        }
        if !seen_edges.insert((edge.from.clone(), to.clone())) {
            continue; // 重复边只计一次，避免依赖数被抬高
        }
        let Some(count) = dep_count.get_mut(&edge.from) else {
            continue; // 上面已校验 from 在节点集内，理论不可达
        };
        *count += 1;
        dependents
            .entry(to.clone())
            .or_default()
            .insert(edge.from.clone());
        depends_on
            .entry(edge.from.clone())
            .or_default()
            .insert(to.clone());
    }

    let mut ready: BTreeSet<String> = dep_count
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(node, _)| node.clone())
        .collect();
    let mut order = Vec::with_capacity(unique_nodes.len());
    while let Some(next) = ready.pop_first() {
        if let Some(list) = dependents.get(&next) {
            for dependent in list {
                if let Some(count) = dep_count.get_mut(dependent) {
                    *count -= 1;
                    if *count == 0 {
                        ready.insert(dependent.clone());
                    }
                }
            }
        }
        order.push(next);
    }

    if order.len() == unique_nodes.len() {
        return Ok(order);
    }

    // 剩余节点都至少还依赖节点集内的另一个节点，必然落在环上。
    let remaining: Vec<String> = unique_nodes
        .iter()
        .filter(|node| dep_count.get(*node).copied().unwrap_or(0) > 0)
        .cloned()
        .collect();
    if let Some(cycle) = find_cycle(&remaining, &depends_on) {
        return Err(DependencyCycle { nodes: cycle });
    }

    // 理论不可达兜底：不 panic、不 unwrap，构造闭合序列报告首节点。
    let fallback = remaining
        .first()
        .map(|first| vec![first.clone(), first.clone()])
        .unwrap_or_default();
    Err(DependencyCycle { nodes: fallback })
}

/// 在残余图（每个节点至少剩一个未输出依赖）里 DFS 找回边，返回闭合环序列。
fn find_cycle(
    remaining: &[String],
    depends_on: &BTreeMap<String, BTreeSet<String>>,
) -> Option<Vec<String>> {
    let mut color: HashMap<&str, CycleColor> = HashMap::new();
    let mut stack: Vec<&str> = Vec::new();
    for start in remaining {
        if !color.contains_key(start.as_str()) {
            if let Some(cycle) = cycle_dfs(start.as_str(), depends_on, &mut color, &mut stack) {
                return Some(cycle);
            }
        }
    }
    None
}

/// 环检测 DFS：`Gray` 表示在当前路径上，遇到 `Gray` 邻居即截取闭环。
fn cycle_dfs<'a>(
    node: &'a str,
    depends_on: &'a BTreeMap<String, BTreeSet<String>>,
    color: &mut HashMap<&'a str, CycleColor>,
    stack: &mut Vec<&'a str>,
) -> Option<Vec<String>> {
    color.insert(node, CycleColor::Gray);
    stack.push(node);
    if let Some(neighbors) = depends_on.get(node) {
        for next in neighbors {
            match color.get(next.as_str()).copied() {
                None => {
                    if let Some(cycle) = cycle_dfs(next.as_str(), depends_on, color, stack) {
                        return Some(cycle);
                    }
                }
                Some(CycleColor::Gray) => {
                    if let Some(start) = stack.iter().position(|item| *item == next.as_str()) {
                        let mut cycle: Vec<String> = stack[start..]
                            .iter()
                            .map(|item| (*item).to_owned())
                            .collect();
                        cycle.push(next.clone());
                        return Some(cycle);
                    }
                }
                Some(CycleColor::Black) => {}
            }
        }
    }
    stack.pop();
    color.insert(node, CycleColor::Black);
    None
}

/// 环检测 DFS 颜色（与 [`DetectColor`] 分开，避免复用环上报逻辑）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum CycleColor {
    Gray,
    Black,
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
    use super::{
        detect_cycles, invalidate, lookup_depth_guard, topological_order, ColumnConsumers,
        DependencyCycle, DependencyEdge,
    };
    use crate::error::{EvalError, ResourceLimitKind};
    use crate::limits::MAX_LOOKUP_DEPTH;

    /// 便捷构造节点/期望序列。
    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    /// 便捷构造已解析边。
    fn edges(items: &[(&str, &str)]) -> Vec<DependencyEdge> {
        items
            .iter()
            .map(|(from, to)| DependencyEdge::new(*from, *to))
            .collect()
    }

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

    #[test]
    fn topological_order_puts_dependencies_first_in_chain() {
        // A 依赖 B、B 依赖 C ⇒ C 必须最先，A 最后。
        let nodes = names(&["A", "B", "C"]);
        let edges = edges(&[("A", "B"), ("B", "C")]);
        let order = topological_order(&nodes, &edges).expect("链式图无环");
        assert_eq!(order, names(&["C", "B", "A"]));
    }

    #[test]
    fn topological_order_handles_diamond() {
        // A 依赖 B/C，B/C 共同依赖 D。
        let nodes = names(&["A", "B", "C", "D"]);
        let edges = edges(&[("A", "B"), ("A", "C"), ("B", "D"), ("C", "D")]);
        let order = topological_order(&nodes, &edges).expect("菱形图无环");
        assert_eq!(order, names(&["D", "B", "C", "A"]));
        let position = |name: &str| {
            order
                .iter()
                .position(|node| node == name)
                .expect("节点必须出现在结果里")
        };
        assert!(position("D") < position("B") && position("D") < position("C"));
        assert!(position("B") < position("A") && position("C") < position("A"));
    }

    #[test]
    fn topological_order_reports_closed_cycle_with_all_nodes() {
        let nodes = names(&["A", "B", "C"]);
        let edges = edges(&[("A", "B"), ("B", "C"), ("C", "A")]);
        let cycle = topological_order(&nodes, &edges).expect_err("有环必须报错");
        assert_eq!(cycle.nodes.first(), cycle.nodes.last(), "环须闭合");
        assert_eq!(cycle.nodes.len(), 4, "A → B → C → A");
        let mut ring = cycle.nodes.clone();
        ring.sort();
        ring.dedup();
        assert_eq!(ring, names(&["A", "B", "C"]), "环须含全部环节点");
    }

    #[test]
    fn topological_order_reports_self_cycle() {
        let nodes = names(&["A"]);
        let edges = edges(&[("A", "A")]);
        let cycle = topological_order(&nodes, &edges).expect_err("自环必须报错");
        assert_eq!(cycle.nodes, names(&["A", "A"]));
    }

    #[test]
    fn dependency_cycle_display_joins_with_arrows() {
        let cycle = DependencyCycle {
            nodes: names(&["A", "B", "A"]),
        };
        assert_eq!(cycle.to_string(), "依赖环：A → B → A");
        let as_error: &dyn std::error::Error = &cycle;
        assert_eq!(as_error.to_string(), "依赖环：A → B → A");
    }

    #[test]
    fn topological_order_ignores_external_and_unresolved_edges() {
        let nodes = names(&["A", "B"]);
        let mut all_edges = edges(&[("A", "B")]);
        all_edges.push(DependencyEdge::new("A", "EXTERNAL"));
        all_edges.push(DependencyEdge::unresolved("A"));
        all_edges.push(DependencyEdge::new("GHOST", "A"));
        let order = topological_order(&nodes, &all_edges).expect("外部引用不影响排序");
        assert_eq!(order, names(&["B", "A"]));
    }

    #[test]
    fn topological_order_empty_input_is_empty() {
        assert_eq!(
            topological_order(&[], &[]).expect("空图无环"),
            Vec::<String>::new()
        );
        assert_eq!(
            topological_order(&names(&["solo"]), &[]).expect("孤立节点无环"),
            names(&["solo"])
        );
    }

    #[test]
    fn topological_order_dedupes_nodes_and_edges() {
        let nodes = names(&["A", "A", "B", "B"]);
        let edges = edges(&[("B", "A"), ("B", "A")]);
        let order = topological_order(&nodes, &edges).expect("去重后无环");
        assert_eq!(order, names(&["A", "B"]), "重复节点与边都不产生重复输出");
    }

    #[test]
    fn topological_order_is_deterministic_and_sorts_same_layer() {
        let nodes = names(&["C", "A", "B"]);
        let first = topological_order(&nodes, &[]).expect("无环");
        let second = topological_order(&nodes, &[]).expect("无环");
        assert_eq!(first, names(&["A", "B", "C"]), "同层按字典序出队");
        assert_eq!(first, second, "相同输入输出必须一致");
    }
}
