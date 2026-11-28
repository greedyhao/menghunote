//! 跨笔记依赖边持久化（ADR 0027 §6.1-C：rollup 按依赖图即时失效）。
//!
//! M1 只做两件事：
//! 1. 把 B 事务解析出的 `link` / `embed` 边写进 `bases_dependency_edge`；
//! 2. 为 M2 的 `formula_file` / `property_ref` / `as_file` 预留 CHECK 值（在 v5.sql）。
//!
//! **不实现**依赖图重算 / 循环检测 / 失效传播：`DependencyInvalidator` 的签名在
//! T05 已落地签名，本模块仍不实现传播/重算：只负责"边"这个数据事实。

use crate::error::StorageError;
use crate::links::{LinkKind, ResolvedLink};

/// 一条待落库的依赖边。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DependencyEdge {
    /// 目标笔记（未解析为 `None`）。
    pub to_note_id: Option<String>,
    /// 边类型：`link` / `embed`（M1 只产生这两个）。
    pub edge_kind: &'static str,
    /// 链接原始目标（去 `#heading` / `|alias` 后）。
    pub target: String,
    /// 整条链接在 body_md 里的起始字节（含 `[[` / `![[`）。
    pub start_byte: u64,
    /// 结束字节（不含）。
    pub end_byte: u64,
}

/// 把正文链接/嵌入投影成依赖边。
///
/// 与 `links` 表的写入共用同一份解析结果，避免两次解析产生口径漂移；
/// `.base` 文档的门控在 B 事务层完成（不写边），这里只做纯映射。
pub(crate) fn edges_from_links(links: &[ResolvedLink]) -> Vec<DependencyEdge> {
    links
        .iter()
        .map(|link| DependencyEdge {
            to_note_id: link.to_note_id.clone(),
            // links.kind 的 'wiki' 在依赖图里叫 'link'（schema CHECK 用后者）。
            edge_kind: match link.kind {
                LinkKind::Wiki => "link",
                LinkKind::Embed => "embed",
            },
            target: link.target.clone(),
            start_byte: link.span_start,
            end_byte: link.span_end,
        })
        .collect()
}

/// 一条需要失效的结果行（M2 求值器按 `(note_id, column)` 做行脏标记）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidatedRow {
    /// 行所属笔记。
    pub note_id: String,
    /// 被失效的列名（公式列 / 属性列）。
    pub column: String,
}

/// 跨笔记依赖图的失效接口（ADR 0027 §6.1-C / §3.6）。
///
/// **M1 只冻结签名，不实现重算**：本应用选「按依赖图即时失效」，而重算属于 M2
/// 引擎范围。这里把 API 形状钉住，M2 可直接实现，不必改 storage 的读取契约。
pub trait DependencyInvalidator {
    /// 给定本轮变更的笔记，返回所有需要失效的结果行。
    ///
    /// 实现方按 `bases_dependency_edge` 的入边传播；未解析目标（`to_note_id = NULL`）
    /// 不产生跨笔记失效。空输入返回空结果。
    fn invalidate(&self, changed: &[String]) -> Result<Vec<InvalidatedRow>, StorageError>;

    /// 检测依赖环（`A → B → A`），每个环按 note_id 序列给出；无环返回空。
    ///
    /// M1 不检查 M2 的公式引用环，接口只为"公式与文件引用统一检测"预留位置。
    fn detect_cycles(&self) -> Result<Vec<Vec<String>>, StorageError>;
}

#[cfg(test)]
mod tests {
    use super::edges_from_links;
    use crate::links::{LinkKind, ResolvedLink};

    #[test]
    fn maps_both_kinds_with_byte_spans() {
        let links = vec![
            ResolvedLink {
                span_start: 0,
                span_end: 7,
                target: "A".to_owned(),
                to_note_id: Some("n1".to_owned()),
                kind: LinkKind::Wiki,
            },
            ResolvedLink {
                span_start: 10,
                span_end: 20,
                target: "中文😀".to_owned(),
                to_note_id: None,
                kind: LinkKind::Embed,
            },
        ];
        let edges = edges_from_links(&links);
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[0].edge_kind, "link");
        assert_eq!(edges[1].edge_kind, "embed");
        assert_eq!(edges[1].target, "中文😀");
        assert_eq!((edges[1].start_byte, edges[1].end_byte), (10, 20));
    }
}
