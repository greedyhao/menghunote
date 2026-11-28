//! Bases 表格 UI 的**纯状态/数学层**（无 GPUI、无 IO，可单测）。
//!
//! 只收拢「表格交互」里与渲染无关的数值与集合状态，供 [`super::view`] 投影：
//!
//! - [`ColumnWidths`]：列宽拖拽（begin / resize_by / finish）与自定义宽度；
//! - [`reorder_order`]：表头拖拽换列的**最终顺序**计算；
//! - [`GroupCollapse`]：分组折叠集合与可见分组过滤（保序）；
//! - [`HeaderMenuItem`] / [`header_menu_items`]：列头 ⓘ 菜单项与稳定 selector id。
//!
//! 本模块**不感知** GPUI 元素、不做布局、不读写任何外部状态；所有数量都夹在
//! [`MIN_WIDTH`]..=[`MAX_WIDTH`] 内，越界下标一律安全返回原顺序（不 panic）。
//!
//! 依赖方向：只依赖标准库集合；`view.rs` → `table_ui` → `std`。

use std::collections::{BTreeMap, BTreeSet};

/// 列宽默认值（逻辑像素）；没有自定义宽度的列用它。
pub const DEFAULT_WIDTH: f32 = 160.0;
/// 列宽下限：拖拽/设置都不会小于它。
pub const MIN_WIDTH: f32 = 80.0;
/// 列宽上限：拖拽/设置都不会大于它。
pub const MAX_WIDTH: f32 = 480.0;

/// 把宽度夹进 [`MIN_WIDTH`]..=[`MAX_WIDTH`]。
///
/// `f32::clamp` 对 NaN 会原样返回 NaN，这里由调用方先挡掉非有限值；
/// 该私有函数只处理有限输入。
fn clamp_width(width: f32) -> f32 {
    width.clamp(MIN_WIDTH, MAX_WIDTH)
}

/// 列宽表：列表达式（如 `note.status`）→ 自定义宽度。
///
/// 没有条目的列返回 [`DEFAULT_WIDTH`]；[`ColumnWidths::is_custom`] 只反映「是否写过」，
/// 与宽度是否恰好等于默认值无关（写 160 也算自定义）。拖拽期间的起始宽度在
/// [`ColumnWidths::begin_resize`] 时快照，后续 `resize_by` 都基于该快照 + 累计 delta，
/// 避免逐帧移动时把夹紧后的宽度当成新基准。
#[derive(Debug, Clone, Default)]
pub struct ColumnWidths {
    /// 自定义宽度（只存有限且已夹紧的值）。
    widths: BTreeMap<String, f32>,
    /// 正在拖拽的列：`(表达式, begin 时的宽度)`；`None` 表示没有在拖拽。
    resizing: Option<(String, f32)>,
}

impl ColumnWidths {
    /// 空表：所有列都用 [`DEFAULT_WIDTH`]。
    pub fn new() -> Self {
        Self::default()
    }

    /// 列当前宽度：自定义值优先，否则 [`DEFAULT_WIDTH`]。
    pub fn width(&self, expr: &str) -> f32 {
        self.widths.get(expr).copied().unwrap_or(DEFAULT_WIDTH)
    }

    /// 设置列宽（夹紧到 [`MIN_WIDTH`]..=[`MAX_WIDTH`]）。
    ///
    /// 非有限值（NaN / ±∞）直接忽略，避免把 NaN 写进布局。
    pub fn set_width(&mut self, expr: &str, width: f32) {
        if !width.is_finite() {
            return;
        }
        self.widths.insert(expr.to_owned(), clamp_width(width));
    }

    /// 开始拖拽列宽：快照当前宽度，作为后续 [`ColumnWidths::resize_by`] 的基准。
    pub fn begin_resize(&mut self, expr: &str) {
        let start = self.width(expr);
        self.resizing = Some((expr.to_owned(), start));
    }

    /// 基于 begin 时的宽度 + `delta` 更新列宽；没有 begin 时是 no-op。
    ///
    /// 每次调用都从**起始宽度**重算（而不是在上一次结果上叠加），所以来回拖拽
    /// 不会因为夹紧而漂移。非有限 `delta` 忽略。
    pub fn resize_by(&mut self, delta: f32) {
        // 先克隆出列名与基准宽度，避免同时持有 resizing 与 widths 的借用。
        let Some((expr, start)) = self.resizing.clone() else {
            return;
        };
        if !delta.is_finite() {
            return;
        }
        self.widths.insert(expr, clamp_width(start + delta));
    }

    /// 结束拖拽；之后 [`ColumnWidths::resize_by`] 变回 no-op（宽度保留）。
    pub fn finish_resize(&mut self) {
        self.resizing = None;
    }

    /// 清除某列的自定义宽度（回到 [`DEFAULT_WIDTH`]）；正在拖拽该列不影响其它列。
    pub fn reset(&mut self, expr: &str) {
        self.widths.remove(expr);
    }

    /// 该列是否写过自定义宽度（与当前值无关）。
    pub fn is_custom(&self, expr: &str) -> bool {
        self.widths.contains_key(expr)
    }
}

/// 计算「把 `from` 移到 `to`」之后的顺序（`to` 为**最终下标**）。
///
/// - 向前移（`from > to`）与向后移（`from < to`）语义一致：先取出，再插入到最终下标；
/// - `from == to` 返回原顺序的克隆；
/// - 任一下标越界（含空列表）返回原顺序的克隆，不 panic；
/// - 元素重复时按下标移动（不是按值）。
pub fn reorder_order(order: &[String], from: usize, to: usize) -> Vec<String> {
    if from >= order.len() || to >= order.len() {
        return order.to_vec();
    }
    let mut reordered = order.to_vec();
    let item = reordered.remove(from);
    reordered.insert(to, item);
    reordered
}

/// 分组折叠集合：记录被折叠的分组 key，**默认全部展开**。
///
/// key 是任意字符串（空串也允许，按普通 key 处理）；可见性只由折叠集合决定，
/// 分组本身的顺序由调用方给的 `keys` 决定（[`GroupCollapse::visible_groups`] 保序）。
#[derive(Debug, Clone, Default)]
pub struct GroupCollapse {
    /// 被折叠的 key 集合（有序，行为确定）。
    collapsed: BTreeSet<String>,
}

impl GroupCollapse {
    /// 空集合：所有分组展开。
    pub fn new() -> Self {
        Self::default()
    }

    /// 切换某分组的折叠状态：展开 → 折叠，折叠 → 展开。
    pub fn toggle(&mut self, key: &str) {
        let key = key.to_owned();
        // remove 返回 true 表示原先已折叠，此时只删除；否则插入。
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
    }

    /// 该分组是否折叠（没有记录 = 展开）。
    pub fn is_collapsed(&self, key: &str) -> bool {
        self.collapsed.contains(key)
    }

    /// 过滤出可见分组：**保持输入顺序**，只去掉已折叠的 key；重复 key 原样保留。
    pub fn visible_groups(&self, keys: &[String]) -> Vec<String> {
        keys.iter()
            .filter(|key| !self.is_collapsed(key))
            .cloned()
            .collect()
    }
}

/// 列头 ⓘ 菜单项。
///
/// 顺序由 [`header_menu_items`] 固定：排序相关在前，宽度/隐藏在后；
/// [`HeaderMenuItem::id`] 给出稳定 selector id，供 UI 测试与事件分发复用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderMenuItem {
    /// 升序排序。
    SortAsc,
    /// 降序排序。
    SortDesc,
    /// 清除当前排序（仅在该列已有排序时出现）。
    ClearSort,
    /// 重置列宽到默认值。
    ResetWidth,
    /// 隐藏该列。
    HideColumn,
}

impl HeaderMenuItem {
    /// 稳定 id（selector 用）；值不随菜单项顺序变化。
    pub const fn id(self) -> &'static str {
        match self {
            Self::SortAsc => "sort-asc",
            Self::SortDesc => "sort-desc",
            Self::ClearSort => "clear-sort",
            Self::ResetWidth => "reset-width",
            Self::HideColumn => "hide-column",
        }
    }
}

/// 列头菜单项列表（顺序稳定）：
///
/// - `has_sort == false`：`[SortAsc, SortDesc, ResetWidth, HideColumn]`；
/// - `has_sort == true`：`[SortAsc, SortDesc, ClearSort, ResetWidth, HideColumn]`。
pub fn header_menu_items(has_sort: bool) -> Vec<HeaderMenuItem> {
    let mut items = vec![HeaderMenuItem::SortAsc, HeaderMenuItem::SortDesc];
    if has_sort {
        items.push(HeaderMenuItem::ClearSort);
    }
    items.push(HeaderMenuItem::ResetWidth);
    items.push(HeaderMenuItem::HideColumn);
    items
}

#[cfg(test)]
mod tests {
    use super::{
        header_menu_items, reorder_order, ColumnWidths, GroupCollapse, HeaderMenuItem,
        DEFAULT_WIDTH, MAX_WIDTH, MIN_WIDTH,
    };

    /// 把 `&str` 列表转成列表达式列表（测试用）。
    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    // ---- ColumnWidths ----

    /// 新建的列宽表：所有列都是默认宽度且未自定义。
    #[test]
    fn column_widths_default_width_and_not_custom() {
        let widths = ColumnWidths::new();
        assert_eq!(widths.width("note.status"), DEFAULT_WIDTH);
        assert!(!widths.is_custom("note.status"));
    }

    /// set_width 会把宽度夹进 [MIN_WIDTH, MAX_WIDTH]，正常值原样保存。
    #[test]
    fn column_widths_set_width_clamps() {
        let mut widths = ColumnWidths::new();
        widths.set_width("tiny", 10.0);
        widths.set_width("huge", 9_999.0);
        widths.set_width("normal", 240.0);
        assert_eq!(widths.width("tiny"), MIN_WIDTH);
        assert_eq!(widths.width("huge"), MAX_WIDTH);
        assert_eq!(widths.width("normal"), 240.0);
        assert!(widths.is_custom("normal"));
    }

    /// 非有限宽度忽略，不写进表里（避免 NaN 进布局）。
    #[test]
    fn column_widths_ignores_non_finite_width() {
        let mut widths = ColumnWidths::new();
        widths.set_width("nan", f32::NAN);
        widths.set_width("inf", f32::INFINITY);
        assert!(!widths.is_custom("nan"));
        assert!(!widths.is_custom("inf"));
        assert_eq!(widths.width("nan"), DEFAULT_WIDTH);
    }

    /// begin + resize_by + finish：基于起始宽度累计 delta，夹紧后保留。
    #[test]
    fn column_widths_drag_resize_flow() {
        let mut widths = ColumnWidths::new();
        widths.begin_resize("note.status");
        widths.resize_by(40.0);
        assert_eq!(widths.width("note.status"), DEFAULT_WIDTH + 40.0);
        // 仍在同一次拖拽中：从起始宽度 160 重算 160 - 100 = 60 → 夹到 MIN。
        widths.resize_by(-100.0);
        assert_eq!(widths.width("note.status"), MIN_WIDTH);
        widths.finish_resize();
        // 结束后宽度保留，并且不再响应 resize_by。
        widths.resize_by(100.0);
        assert_eq!(widths.width("note.status"), MIN_WIDTH);
    }

    /// begin 的快照是「当前宽度」（自定义过的话从自定义值起算）。
    #[test]
    fn column_widths_begin_uses_current_custom_width() {
        let mut widths = ColumnWidths::new();
        widths.set_width("note.status", 300.0);
        widths.begin_resize("note.status");
        widths.resize_by(40.0);
        assert_eq!(widths.width("note.status"), 340.0);
    }

    /// 没有 begin 时 resize_by 是 no-op。
    #[test]
    fn column_widths_resize_without_begin_is_noop() {
        let mut widths = ColumnWidths::new();
        widths.resize_by(100.0);
        assert_eq!(widths.width("note.status"), DEFAULT_WIDTH);
        assert!(!widths.is_custom("note.status"));
        // finish 也可以在没有 begin 时调用。
        widths.finish_resize();
        assert_eq!(widths.width("note.status"), DEFAULT_WIDTH);
    }

    /// reset 清除自定义宽度，is_custom 随之变 false。
    #[test]
    fn column_widths_reset_and_is_custom() {
        let mut widths = ColumnWidths::new();
        widths.set_width("note.status", 260.0);
        assert!(widths.is_custom("note.status"));
        widths.reset("note.status");
        assert!(!widths.is_custom("note.status"));
        assert_eq!(widths.width("note.status"), DEFAULT_WIDTH);
        // reset 不存在的列也安全。
        widths.reset("missing");
        assert_eq!(widths.width("missing"), DEFAULT_WIDTH);
    }

    // ---- reorder_order ----

    /// 向后移（from < to）：元素落到 to 这个最终下标。
    #[test]
    fn reorder_order_moves_backward_to_final_index() {
        let order = keys(&["a", "b", "c", "d"]);
        let moved = reorder_order(&order, 0, 2);
        assert_eq!(moved, keys(&["b", "c", "a", "d"]));
    }

    /// 向前移（from > to）：元素落到 to 这个最终下标。
    #[test]
    fn reorder_order_moves_forward_to_final_index() {
        let order = keys(&["a", "b", "c", "d"]);
        let moved = reorder_order(&order, 3, 1);
        assert_eq!(moved, keys(&["a", "d", "b", "c"]));
    }

    /// from == to：返回原顺序的克隆。
    #[test]
    fn reorder_order_same_index_keeps_order() {
        let order = keys(&["a", "b", "c"]);
        assert_eq!(reorder_order(&order, 1, 1), order);
    }

    /// 越界（含空列表）返回原顺序，不 panic。
    #[test]
    fn reorder_order_out_of_bounds_returns_original() {
        let order = keys(&["a", "b", "c"]);
        assert_eq!(reorder_order(&order, 3, 0), order);
        assert_eq!(reorder_order(&order, 0, 3), order);
        assert_eq!(reorder_order(&order, 99, 99), order);
        let empty: Vec<String> = Vec::new();
        assert!(reorder_order(&empty, 0, 0).is_empty());
    }

    // ---- GroupCollapse ----

    /// 默认全部展开；toggle 两次回到展开。
    #[test]
    fn group_collapse_toggle_and_default_expanded() {
        let mut collapse = GroupCollapse::new();
        assert!(!collapse.is_collapsed("未开始"));
        collapse.toggle("未开始");
        assert!(collapse.is_collapsed("未开始"));
        collapse.toggle("未开始");
        assert!(!collapse.is_collapsed("未开始"));
    }

    /// visible_groups 保持输入顺序，只去掉折叠项。
    #[test]
    fn group_collapse_visible_groups_keeps_input_order() {
        let all = keys(&["进行中", "未开始", "已完成"]);
        let mut collapse = GroupCollapse::new();
        collapse.toggle("未开始");
        assert_eq!(collapse.visible_groups(&all), keys(&["进行中", "已完成"]));
        collapse.toggle("已完成");
        assert_eq!(collapse.visible_groups(&all), keys(&["进行中"]));
        collapse.toggle("进行中");
        assert!(collapse.visible_groups(&all).is_empty());
        collapse.toggle("进行中");
        collapse.toggle("未开始");
        collapse.toggle("已完成");
        assert_eq!(collapse.visible_groups(&all), all);
    }

    /// 空 key 也能作为普通分组折叠/恢复。
    #[test]
    fn group_collapse_allows_empty_key() {
        let all = keys(&["", "x"]);
        let mut collapse = GroupCollapse::new();
        collapse.toggle("");
        assert!(collapse.is_collapsed(""));
        assert_eq!(collapse.visible_groups(&all), keys(&["x"]));
        collapse.toggle("");
        assert_eq!(collapse.visible_groups(&all), all);
    }

    // ---- HeaderMenuItem ----

    /// 没有排序时：升/降序 + 重置列宽 + 隐藏列，且 id 稳定。
    #[test]
    fn header_menu_items_without_sort() {
        let items = header_menu_items(false);
        assert_eq!(
            items,
            vec![
                HeaderMenuItem::SortAsc,
                HeaderMenuItem::SortDesc,
                HeaderMenuItem::ResetWidth,
                HeaderMenuItem::HideColumn,
            ]
        );
        let ids: Vec<&str> = items.iter().map(|item| item.id()).collect();
        assert_eq!(
            ids,
            vec!["sort-asc", "sort-desc", "reset-width", "hide-column"]
        );
    }

    /// 有排序时多一个「清除排序」，位置固定在排序项之后；重复调用顺序一致。
    #[test]
    fn header_menu_items_with_sort_and_stable_ids() {
        let items = header_menu_items(true);
        assert_eq!(
            items,
            vec![
                HeaderMenuItem::SortAsc,
                HeaderMenuItem::SortDesc,
                HeaderMenuItem::ClearSort,
                HeaderMenuItem::ResetWidth,
                HeaderMenuItem::HideColumn,
            ]
        );
        let ids: Vec<&str> = items.iter().map(|item| item.id()).collect();
        assert_eq!(
            ids,
            vec![
                "sort-asc",
                "sort-desc",
                "clear-sort",
                "reset-width",
                "hide-column"
            ]
        );
        assert_eq!(header_menu_items(true), items);
    }
}
