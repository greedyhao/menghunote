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

use menghunote_bases_core::ast::Expr;
use menghunote_bases_core::dependency::ColumnConsumers;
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

#[cfg(test)]
mod tests {
    use super::{build_consumers, referenced_targets, FormulaDecl};
    use std::collections::HashMap;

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
}
