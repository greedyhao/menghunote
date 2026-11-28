//! 公式静态解析 → 列级依赖（task Q9 列级依赖，不改 M1 schema）。
//!
//! 从公式 AST 静态提取引用：
//! - `note["price"]` / `note.x` → 本笔记属性列引用（本行内，不跨笔记）；
//! - `file("路径").properties.x` / `link.asFile()...` → 跨笔记文件引用（目标 note_id 由
//!   M1 边表 join 得到）；
//! - `formula.y` → 本 base 内公式→公式依赖。
//!
//! 输出「读者笔记 → [(被引用目标, 列)]」，在内存维护 `target_note → [(reader, column)]`
//! （`ColumnConsumers`），M2 不落库、不改 M1 schema。

use std::collections::BTreeSet;

use menghunote_bases_core::ast::Expr;
use menghunote_bases_core::dependency::{
    topological_order, ColumnConsumers, DependencyCycle, DependencyEdge,
};
use menghunote_bases_core::parser::parse;

/// 从公式源码静态解析出「本公式引用了哪些裸目标文本」。
///
/// 保守口径：只收集字符串字面量目标与标识符根，不做运行时求值；
/// 解析失败返回空（单格错误态由求值器负责，这里只建依赖图）。
#[must_use]
pub fn referenced_targets(source: &str) -> Vec<String> {
    let Ok(ast) = parse(source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_targets(&ast, &mut out);
    out.sort();
    out.dedup();
    out
}

/// 递归收集 AST 中的字符串字面量与标识符根（作为可能的引用目标）。
fn collect_targets(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Lit(_) => {}
        Expr::Ident(name) => {
            // 只关心作用域根名（note/file/formula/this 及 thunk 绑定除外）。
            if !matches!(name.as_str(), "value" | "index" | "acc" | "values") {
                out.push(name.clone());
            }
        }
        Expr::List(items) => {
            for item in items {
                collect_targets(item, out);
            }
        }
        Expr::Object(entries) => {
            for (_, value) in entries {
                collect_targets(value, out);
            }
        }
        Expr::Unary(_, operand) => collect_targets(operand, out),
        Expr::Binary(_, left, right) => {
            collect_targets(left, out);
            collect_targets(right, out);
        }
        Expr::Member(receiver, name) => {
            collect_targets(receiver, out);
            // `.properties.x` 里的 x 是属性名，不作为跨笔记目标。
            if !matches!(name.as_str(), "properties" | "asFile" | "file") {
                out.push(name.clone());
            }
        }
        Expr::Index(receiver, index) => {
            collect_targets(receiver, out);
            // Index 的字符串字面量是键名（note["price"]），记录在目标集供 join 判断。
            if let Expr::Lit(menghunote_bases_core::ast::Lit::Str(key)) = index.as_ref() {
                out.push(key.clone());
            } else {
                collect_targets(index, out);
            }
        }
        Expr::Method(receiver, _, args) => {
            collect_targets(receiver, out);
            for arg in args {
                collect_targets(arg.expr(), out);
            }
        }
        Expr::Call(name, args) => {
            // `file("B")`：第 1 参字符串是目标路径，函数名为 file/link 时记录。
            if matches!(name.as_str(), "file" | "link") {
                if let Some(first) = args.first() {
                    if let Expr::Lit(menghunote_bases_core::ast::Lit::Str(target)) = first.expr() {
                        out.push(target.clone());
                    }
                }
            }
            for arg in args {
                collect_targets(arg.expr(), out);
            }
        }
    }
}

/// 从公式源码静态提取 `formula.<name>` 引用（本 base 内公式列依赖，ADR 0027 §3.6）。
///
/// 只认 `Member(Ident("formula"), name)` 形状，递归遍历全部子节点（含 thunk 实参）；
/// 结果排序去重。解析失败返回空（与 [`referenced_targets`] 同口径：单格错误态由
/// 求值器负责，这里只建依赖图）。
#[must_use]
pub fn formula_references(source: &str) -> Vec<String> {
    let Ok(ast) = parse(source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_formula_references(&ast, &mut out);
    out.sort();
    out.dedup();
    out
}

/// 递归收集 `formula.<name>` 的 `name`；`formula.a.b` 只取最近的 `formula.a`。
fn collect_formula_references(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Lit(_) | Expr::Ident(_) => {}
        Expr::List(items) => {
            for item in items {
                collect_formula_references(item, out);
            }
        }
        Expr::Object(entries) => {
            for (_, value) in entries {
                collect_formula_references(value, out);
            }
        }
        Expr::Unary(_, operand) => collect_formula_references(operand, out),
        Expr::Binary(_, left, right) => {
            collect_formula_references(left, out);
            collect_formula_references(right, out);
        }
        Expr::Member(receiver, name) => {
            if matches!(receiver.as_ref(), Expr::Ident(root) if root == "formula") {
                out.push(name.clone());
            }
            collect_formula_references(receiver, out);
        }
        Expr::Index(receiver, index) => {
            collect_formula_references(receiver, out);
            collect_formula_references(index, out);
        }
        Expr::Method(receiver, _, args) => {
            collect_formula_references(receiver, out);
            for arg in args {
                collect_formula_references(arg.expr(), out);
            }
        }
        Expr::Call(_, args) => {
            for arg in args {
                collect_formula_references(arg.expr(), out);
            }
        }
    }
}

/// 一条公式的列依赖声明（读者笔记、列名、公式源码）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaDecl {
    /// 读者笔记（含该公式列的笔记）。
    pub reader_note: String,
    /// 公式列名。
    pub column: String,
    /// 公式源码。
    pub source: String,
}

/// 由公式声明 + 「目标文本→note_id」解析函数构建列级消费者索引。
///
/// `resolve` 由调用方用 M1 `resolve_link_target` 或 NotesView 的内存解析构造；
/// 解析不到（同名歧义/未解析）的目标不建边，保守不猜。
pub fn build_consumers<F>(decls: &[FormulaDecl], resolve: F) -> ColumnConsumers
where
    F: Fn(&str) -> Option<String>,
{
    let mut consumers = ColumnConsumers::new();
    for decl in decls {
        for target in referenced_targets(&decl.source) {
            if let Some(target_note) = resolve(&target) {
                if target_note == decl.reader_note {
                    continue; // 本笔记自引用不入跨笔记边
                }
                let rows = consumers.entry(target_note).or_default();
                let entry = (decl.reader_note.clone(), decl.column.clone());
                if !rows.contains(&entry) {
                    rows.push(entry);
                }
            }
        }
    }
    consumers
}

/// 公式列拓扑序：节点是各 `decl.column`，边是 `column` 依赖 `formula.<name>`。
///
/// - 空列名跳过；同列名的多条声明合并引用（按 `column → referenced` 去重建边）；
/// - 引用名不在节点集内视为外部/未知列，忽略不建边（保守不猜）；
/// - 有环返回 [`DependencyCycle`]：调用方必须明确报错，不得进入公式求值。
///
/// # Errors
/// 公式列依赖成环（含自引用）时返回 [`DependencyCycle`]，`nodes` 为闭合序列。
pub fn formula_order(decls: &[FormulaDecl]) -> Result<Vec<String>, DependencyCycle> {
    let mut node_set: BTreeSet<String> = BTreeSet::new();
    for decl in decls {
        if !decl.column.is_empty() {
            node_set.insert(decl.column.clone());
        }
    }

    let mut edge_set: BTreeSet<(String, String)> = BTreeSet::new();
    for decl in decls {
        if decl.column.is_empty() {
            continue; // 空列名不是可排序节点
        }
        for referenced in formula_references(&decl.source) {
            if node_set.contains(&referenced) {
                edge_set.insert((decl.column.clone(), referenced));
            }
        }
    }

    let nodes: Vec<String> = node_set.into_iter().collect();
    let edges: Vec<DependencyEdge> = edge_set
        .into_iter()
        .map(|(from, to)| DependencyEdge::new(from, to))
        .collect();
    topological_order(&nodes, &edges)
}

/// 把列级消费者索引压成笔记级边：`reader` 依赖 `target`（`from = reader, to = target`）。
///
/// 忽略列名（同一 `reader → target` 只保留一条边），BTreeSet 去重并保证顺序确定；
/// 结果可直接喂给 `detect_cycles` 检测 properties/asFile 跨笔记引用环（A→B→A）。
#[must_use]
pub fn consumers_to_edges(consumers: &ColumnConsumers) -> Vec<DependencyEdge> {
    let mut pairs: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (target, readers) in consumers {
        for (reader, _column) in readers {
            pairs.insert((reader.as_str(), target.as_str()));
        }
    }
    pairs
        .into_iter()
        .map(|(reader, target)| DependencyEdge::new(reader, target))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        build_consumers, consumers_to_edges, formula_order, formula_references, referenced_targets,
        FormulaDecl,
    };
    use menghunote_bases_core::dependency::{detect_cycles, ColumnConsumers, DependencyEdge};
    use std::collections::HashMap;

    /// 构造一条公式列声明（读取笔记固定为 `N`，测试只关心列级关系）。
    fn decl(column: &str, source: &str) -> FormulaDecl {
        FormulaDecl {
            reader_note: "N".to_owned(),
            column: column.to_owned(),
            source: source.to_owned(),
        }
    }

    #[test]
    fn extracts_file_call_target_and_property_keys() {
        let targets = referenced_targets("file(\"B\").properties.status + note[\"price\"]");
        assert!(targets.iter().any(|t| t == "B"));
        assert!(targets.iter().any(|t| t == "price"));
        assert!(targets.iter().any(|t| t == "note"));
    }

    #[test]
    fn ignores_thunk_bindings() {
        let targets = referenced_targets("value + index + acc + values");
        assert!(targets.is_empty(), "thunk 隐式绑定不应作为引用目标");
    }

    #[test]
    fn malformed_formula_yields_no_targets() {
        assert!(referenced_targets("(((").is_empty());
    }

    #[test]
    fn builds_consumers_with_resolver() {
        let decls = vec![FormulaDecl {
            reader_note: "A".to_owned(),
            column: "formula_x".to_owned(),
            source: "file(\"B\").properties.status".to_owned(),
        }];
        let mut resolver = HashMap::new();
        resolver.insert("B".to_owned(), "note-b".to_owned());
        let consumers = build_consumers(&decls, |t| resolver.get(t).cloned());
        assert_eq!(
            consumers.get("note-b"),
            Some(&vec![("A".to_owned(), "formula_x".to_owned())])
        );
    }

    #[test]
    fn formula_references_only_collects_formula_members() {
        // note["beta"] / file("B") 是跨笔记引用，不是本 base 的公式列依赖。
        let refs = formula_references("formula.alpha + note[\"beta\"] + file(\"B\")");
        assert_eq!(refs, vec!["alpha".to_owned()]);
    }

    #[test]
    fn formula_references_ignores_thunk_bindings_and_malformed() {
        assert!(
            formula_references("value + index + acc + values").is_empty(),
            "thunk 隐式绑定不是 formula.* 引用"
        );
        assert!(formula_references("(((").is_empty(), "解析失败返回空");
    }

    #[test]
    fn formula_references_walks_nested_chains() {
        let refs = formula_references("formula.a + (formula.b).round(2)");
        assert_eq!(refs, vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(
            formula_references("formula.x.y"),
            vec!["x".to_owned()],
            "只取最近的 formula.<name>，更深成员是列值上的属性"
        );
    }

    #[test]
    fn formula_references_collects_inside_lists_and_calls() {
        let refs = formula_references("if(true, formula.a, [formula.b])");
        assert_eq!(refs, vec!["a".to_owned(), "b".to_owned()]);
    }

    #[test]
    fn formula_order_puts_referenced_columns_first() {
        let decls = vec![
            decl("formula_a", "formula.formula_b + 1"),
            decl("formula_b", "formula.formula_c + 1"),
            decl("formula_c", "1"),
        ];
        let order = formula_order(&decls).expect("链式公式列无环");
        assert_eq!(
            order,
            vec![
                "formula_c".to_owned(),
                "formula_b".to_owned(),
                "formula_a".to_owned()
            ]
        );
    }

    #[test]
    fn formula_order_merges_references_of_same_column() {
        // 同一列名多行声明时，引用集合合并后再排序。
        let decls = vec![
            decl("formula_a", "formula.formula_b"),
            decl("formula_a", "formula.formula_c"),
            decl("formula_b", "1"),
            decl("formula_c", "1"),
        ];
        let order = formula_order(&decls).expect("无环");
        assert_eq!(
            order,
            vec![
                "formula_b".to_owned(),
                "formula_c".to_owned(),
                "formula_a".to_owned()
            ]
        );
    }

    #[test]
    fn formula_order_rejects_cycles() {
        let decls = vec![
            decl("formula_a", "formula.formula_b"),
            decl("formula_b", "formula.formula_a"),
        ];
        // 测试只依赖模块路径，不依赖 lib.rs 顶层再导出。
        let cycle: menghunote_bases_core::dependency::DependencyCycle =
            formula_order(&decls).expect_err("公式列互引必须报错");
        assert_eq!(cycle.nodes.first(), cycle.nodes.last(), "环须闭合");
        assert_eq!(cycle.nodes.len(), 3, "A → B → A");
        assert!(cycle.nodes.iter().any(|node| node == "formula_a"));
        assert!(cycle.nodes.iter().any(|node| node == "formula_b"));

        let self_ref = vec![decl("formula_self", "formula.formula_self")];
        let cycle = formula_order(&self_ref).expect_err("自引用也算环");
        assert_eq!(
            cycle.nodes,
            vec!["formula_self".to_owned(), "formula_self".to_owned()]
        );
    }

    #[test]
    fn formula_order_ignores_unknown_references_and_empty_columns() {
        assert!(
            formula_order(&[]).expect("空输入无环").is_empty(),
            "空输入返回空序"
        );

        let decls = vec![
            decl("formula_a", "formula.formula_missing + 1"),
            decl("", "formula.formula_a"),
        ];
        let order = formula_order(&decls).expect("外部引用与空列名不建边");
        assert_eq!(order, vec!["formula_a".to_owned()]);
    }

    #[test]
    fn consumers_to_edges_reader_depends_on_target_and_dedupes() {
        let mut consumers: ColumnConsumers = HashMap::new();
        consumers.insert(
            "B".to_owned(),
            vec![
                ("A".to_owned(), "formula_x".to_owned()),
                ("A".to_owned(), "formula_y".to_owned()), // 同一 reader→target 只保留一条边
            ],
        );
        consumers.insert(
            "A".to_owned(),
            vec![("C".to_owned(), "formula_z".to_owned())],
        );
        let edges = consumers_to_edges(&consumers);
        assert_eq!(
            edges,
            vec![DependencyEdge::new("A", "B"), DependencyEdge::new("C", "A"),],
            "方向是 reader 依赖 target，且按 from/to 确定顺序"
        );
    }

    #[test]
    fn consumers_edges_form_detectable_note_cycle() {
        let mut consumers: ColumnConsumers = HashMap::new();
        consumers.insert(
            "B".to_owned(),
            vec![("A".to_owned(), "formula_x".to_owned())],
        );
        consumers.insert(
            "A".to_owned(),
            vec![("B".to_owned(), "formula_y".to_owned())],
        );
        let edges = consumers_to_edges(&consumers);
        let cycles = detect_cycles(&edges);
        assert_eq!(cycles.len(), 1, "properties/asFile 的 A→B→A 环应被检出");
        assert_eq!(cycles[0].first(), cycles[0].last(), "环须闭合");
        assert_eq!(cycles[0].len(), 3);
    }
}
