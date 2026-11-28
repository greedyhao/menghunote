//! Bases「列头菜单 + 汇总子菜单」的**纯状态/菜单模型**（无 GPUI、无 IO，可单测）。
//!
//! 本模块只回答三件事，供 [`super::view`] 投影（对齐 Obsidian 的列头右键菜单）：
//!
//! 1. **菜单里有哪些项、顺序如何**（[`ColumnMenuItem`] / [`column_menu_items`]）：
//!    `隐藏列 → 汇总 → 升序 → 降序 →（清除排序）→ 编辑属性`；
//! 2. **哪一项打 ✓**（[`checked`]）：只有 `SortAsc` / `SortDesc` 可能命中，且必须与
//!    当前列排序方向一致；
//! 3. **「汇总」子菜单的选项与当前选中项**（[`SummaryChoice`] / [`summary_choices`] /
//!    [`SummaryChoice::checked`]），以及子菜单的开关状态（[`ColumnMenuState`]）。
//!
//! # 边界
//!
//! - 不渲染、不布局、不读写任何外部状态；菜单/子菜单的开合只是本模块内的布尔状态，
//!   由 `view.rs` 在点击时驱动；
//! - **不产生写回计划**：排序 / 汇总 / 隐藏列的持久化由 `bases-query` 的
//!   `ViewChange` / `ViewDocChange` 负责，宿主（`shell.rs`）接线；
//! - 自定义汇总公式（不在内置表里，如 `values.sum()`）由
//!   [`SummaryChoice::from_expression`] 返回 `None` 表示「不认领」——UI 必须原样保留，
//!   不能悄悄改写成内置函数。
//!
//! # 依赖方向
//!
//! `column_menu → menghunote_bases_query::SortDirection + std`。不依赖 GPUI / storage /
//! 文件系统，可在无窗口环境单测；业务路径无 `unwrap`（越界下标一律返回 `None`，不 panic）。

use menghunote_bases_query::SortDirection;

/// 列头菜单项。
///
/// 顺序由 [`column_menu_items`] 固定；[`ColumnMenuItem::id`] 给出稳定 selector id，
/// 供 UI 测试与事件分发复用（值不随菜单项顺序变化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnMenuItem {
    /// 隐藏该列（写回 `order` 之外的可见性配置由调用方决定）。
    HideColumn,
    /// 打开「汇总」子菜单（选择该列的汇总公式）。
    Summaries,
    /// 按该列升序排序。
    SortAsc,
    /// 按该列降序排序。
    SortDesc,
    /// 清除该列的排序（仅在该列已有排序时出现）。
    ClearSort,
    /// 编辑该列的属性（打开属性/配置面板）。
    EditProperties,
}

impl ColumnMenuItem {
    /// 稳定 id（selector 用）；值不随菜单项顺序变化。
    pub const fn id(self) -> &'static str {
        match self {
            Self::HideColumn => "hide-column",
            Self::Summaries => "summaries",
            Self::SortAsc => "sort-asc",
            Self::SortDesc => "sort-desc",
            Self::ClearSort => "clear-sort",
            Self::EditProperties => "edit-properties",
        }
    }

    /// 该项是否打 ✓：只有排序项可能命中，且必须与当前方向一致。
    ///
    /// 与自由函数 [`checked`] 等价（后者是规格里的调用形态）。
    pub fn checked(self, sort_direction: Option<SortDirection>) -> bool {
        matches!(
            (self, sort_direction),
            (Self::SortAsc, Some(SortDirection::Asc)) | (Self::SortDesc, Some(SortDirection::Desc))
        )
    }
}

/// 列头菜单项列表（顺序稳定）：
///
/// - `sort_direction == None`：`[HideColumn, Summaries, SortAsc, SortDesc, EditProperties]`；
/// - `sort_direction == Some(_)`：`[HideColumn, Summaries, SortAsc, SortDesc, ClearSort,
///   EditProperties]`（「清除排序」紧跟在两个排序项之后）。
///
/// `has_summary` 是「该列当前是否已有汇总」的提示，**不改变菜单项集合**：「汇总」子菜单
/// 必须始终可达，否则没有汇总的列无法添加汇总；该标记由 UI 侧用于给「汇总」项画 ✓
/// （与排序方向正交，故不进 [`checked`]）。
pub fn column_menu_items(
    has_summary: bool,
    sort_direction: Option<SortDirection>,
) -> Vec<ColumnMenuItem> {
    // 参数有意不影响菜单项集合（见函数文档），这里显式消费以避免「未使用参数」告警。
    let _ = has_summary;
    let mut items = Vec::with_capacity(if sort_direction.is_some() { 6 } else { 5 });
    items.push(ColumnMenuItem::HideColumn);
    items.push(ColumnMenuItem::Summaries);
    items.push(ColumnMenuItem::SortAsc);
    items.push(ColumnMenuItem::SortDesc);
    if sort_direction.is_some() {
        items.push(ColumnMenuItem::ClearSort);
    }
    items.push(ColumnMenuItem::EditProperties);
    items
}

/// 菜单项是否打 ✓（规格里的自由函数形态，等价于 [`ColumnMenuItem::checked`]）。
pub fn checked(item: ColumnMenuItem, sort_direction: Option<SortDirection>) -> bool {
    item.checked(sort_direction)
}

/// 「汇总」子菜单的内置选项。
///
/// 顺序即 [`SummaryChoice::ALL`] 的顺序：`None → Count → Sum → Average → Min → Max →
/// Range`；[`SummaryChoice::id`] 是稳定 selector，[`SummaryChoice::display`] 是规范英文名
/// （`None` 的中文「无」由 UI 的 i18n 层处理，模型层不翻译）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryChoice {
    /// 无汇总（清除该列的汇总）。
    None,
    /// 计数。
    Count,
    /// 求和。
    Sum,
    /// 平均值。
    Average,
    /// 最小值。
    Min,
    /// 最大值。
    Max,
    /// 极差（最大值 - 最小值）。
    Range,
}

impl SummaryChoice {
    /// 全部内置选项（顺序稳定，`None` 在第一项）。
    pub const ALL: [SummaryChoice; 7] = [
        Self::None,
        Self::Count,
        Self::Sum,
        Self::Average,
        Self::Min,
        Self::Max,
        Self::Range,
    ];

    /// 稳定 id（selector 用）：`none` / `count` / `sum` / `average` / `min` / `max` /
    /// `range`。
    pub const fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Count => "count",
            Self::Sum => "sum",
            Self::Average => "average",
            Self::Min => "min",
            Self::Max => "max",
            Self::Range => "range",
        }
    }

    /// 规范英文名（写回 `.base` 时用的就是它）。
    ///
    /// `None` 返回 `"None"`：中文「无」由 UI 的 i18n 层处理，模型层不翻译。
    pub const fn display(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Count => "Count",
            Self::Sum => "Sum",
            Self::Average => "Average",
            Self::Min => "Min",
            Self::Max => "Max",
            Self::Range => "Range",
        }
    }

    /// 把 `.base` 里的汇总表达式解析成内置选项（**大小写不敏感 + 忽略首尾空白**）。
    ///
    /// - 命中内置名（含 `None` / `none`）→ `Some(choice)`；
    /// - 空 / 纯空白 / 自定义公式（如 `values.sum()`）→ `None`（**不认领**，UI 原样保留）。
    pub fn from_expression(expr: &str) -> Option<SummaryChoice> {
        let expr = expr.trim();
        if expr.is_empty() {
            return None;
        }
        Self::ALL
            .into_iter()
            .find(|choice| choice.display().eq_ignore_ascii_case(expr))
    }

    /// 该选项是否是当前列的汇总（用于子菜单打 ✓）。
    ///
    /// - `None`（清除汇总）**永远不打 ✓**：它是动作而不是状态；
    /// - 其它选项与当前表达式（大小写不敏感）一致时打 ✓；
    /// - 自定义公式 / 没有汇总时全部不打 ✓（不猜）。
    pub fn checked(self, current_expression: Option<&str>) -> bool {
        if self == Self::None {
            return false;
        }
        current_expression.and_then(SummaryChoice::from_expression) == Some(self)
    }
}

/// 当前列是否**已有**汇总表达式（`None` / 空 / 纯空白都算没有）。
fn has_current_expression(current_expression: Option<&str>) -> bool {
    current_expression
        .map(|expr| !expr.trim().is_empty())
        .unwrap_or(false)
}

/// 「汇总」子菜单的选项列表（顺序稳定）：
///
/// - 当前列**没有**汇总（`None` / 空 / 纯空白）：`[Count, Sum, Average, Min, Max, Range]`
///   —— 没有可清除的汇总，不出现「无」；
/// - 当前列**已有**汇总（内置名或自定义公式）：`[None, Count, Sum, Average, Min, Max,
///   Range]` —— 「无」固定第一项，提供「清除汇总」入口，其余保持 [`SummaryChoice::ALL`]
///   的顺序（当前项由 [`SummaryChoice::checked`] 打 ✓，不在列表里重排）。
pub fn summary_choices(current_expression: Option<&str>) -> Vec<SummaryChoice> {
    let mut choices = Vec::with_capacity(SummaryChoice::ALL.len());
    if has_current_expression(current_expression) {
        choices.push(SummaryChoice::None);
    }
    choices.extend(
        SummaryChoice::ALL
            .into_iter()
            .filter(|choice| *choice != SummaryChoice::None),
    );
    choices
}

/// 列头菜单 + 汇总子菜单的**开合状态**（纯状态，不渲染）。
///
/// 生命周期：`open(expr)` 打开某列的菜单（同时复位子菜单）→ 点「汇总」时
/// `open_summary_submenu()` → 选中项后用 [`ColumnMenuState::summary_choice_at`] 取回选项
/// → 任一处 `close()` 全部复位。
///
/// 这里的 `expr` 是**该列当前的汇总表达式**（`None` / 空 = 没有汇总），不是列名——
/// 它只用于生成子菜单选项与 ✓ 状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ColumnMenuState {
    /// 当前打开菜单的列汇总表达式；`None` = 菜单关闭。
    expr: Option<String>,
    /// 「汇总」子菜单是否展开（仅在菜单打开时有意义）。
    summary_submenu: bool,
}

impl ColumnMenuState {
    /// 空状态（菜单关闭、子菜单关闭）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 打开某列的菜单；`expr` 为该列当前的汇总表达式（没有汇总传空串）。
    ///
    /// 打开新列的菜单会**复位子菜单**，避免上一列展开的子菜单残留。
    pub fn open(&mut self, expr: &str) {
        self.expr = Some(expr.to_owned());
        self.summary_submenu = false;
    }

    /// 关闭菜单（同时复位子菜单）。
    pub fn close(&mut self) {
        self.expr = None;
        self.summary_submenu = false;
    }

    /// 菜单是否打开。
    pub fn is_open(&self) -> bool {
        self.expr.is_some()
    }

    /// 当前列的汇总表达式；菜单关闭时为 `None`。
    pub fn expr(&self) -> Option<&str> {
        self.expr.as_deref()
    }

    /// 展开「汇总」子菜单。
    pub fn open_summary_submenu(&mut self) {
        self.summary_submenu = true;
    }

    /// 收起「汇总」子菜单（菜单本身保持打开）。
    pub fn close_summary_submenu(&mut self) {
        self.summary_submenu = false;
    }

    /// 「汇总」子菜单是否展开。
    pub fn is_summary_submenu_open(&self) -> bool {
        self.summary_submenu
    }

    /// 子菜单第 `index` 项（0 基）；越界或子菜单/菜单未打开时返回 `None`。
    ///
    /// 选项列表与 [`summary_choices`] 一致（`None` 项只在当前列已有汇总时出现）。
    pub fn summary_choice_at(&self, index: usize) -> Option<SummaryChoice> {
        // 菜单未打开时子菜单没有意义（`open` 会复位子菜单），一律视为未打开。
        let expr = self.expr.as_deref()?;
        if !self.summary_submenu {
            return None;
        }
        summary_choices(Some(expr)).get(index).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        checked, column_menu_items, summary_choices, ColumnMenuItem, ColumnMenuState, SummaryChoice,
    };
    use menghunote_bases_query::SortDirection;

    /// 菜单项的稳定 id 列表（测试用）。
    fn ids(items: &[ColumnMenuItem]) -> Vec<&'static str> {
        items.iter().map(|item| item.id()).collect()
    }

    // ---- 列头菜单项 ----

    /// 没有排序时：隐藏列 / 汇总 / 升序 / 降序 / 编辑属性，且 id 稳定。
    #[test]
    fn column_menu_items_without_sort() {
        let items = column_menu_items(false, None);
        assert_eq!(
            items,
            vec![
                ColumnMenuItem::HideColumn,
                ColumnMenuItem::Summaries,
                ColumnMenuItem::SortAsc,
                ColumnMenuItem::SortDesc,
                ColumnMenuItem::EditProperties,
            ]
        );
        assert_eq!(
            ids(&items),
            vec![
                "hide-column",
                "summaries",
                "sort-asc",
                "sort-desc",
                "edit-properties"
            ]
        );
    }

    /// 有排序时多一个「清除排序」，位置固定在两个排序项之后。
    #[test]
    fn column_menu_items_with_sort() {
        let items = column_menu_items(true, Some(SortDirection::Asc));
        assert_eq!(
            items,
            vec![
                ColumnMenuItem::HideColumn,
                ColumnMenuItem::Summaries,
                ColumnMenuItem::SortAsc,
                ColumnMenuItem::SortDesc,
                ColumnMenuItem::ClearSort,
                ColumnMenuItem::EditProperties,
            ]
        );
        assert_eq!(
            ids(&items),
            vec![
                "hide-column",
                "summaries",
                "sort-asc",
                "sort-desc",
                "clear-sort",
                "edit-properties"
            ]
        );
        // 降序同样出现「清除排序」（是否出现只看有没有排序，不看方向）。
        assert_eq!(column_menu_items(false, Some(SortDirection::Desc)), items);
    }

    /// `has_summary` 不改变菜单项集合（汇总子菜单始终可达）；重复调用结果稳定。
    #[test]
    fn column_menu_items_ignores_has_summary() {
        assert_eq!(
            column_menu_items(true, None),
            column_menu_items(false, None)
        );
        assert_eq!(
            column_menu_items(true, Some(SortDirection::Desc)),
            column_menu_items(false, Some(SortDirection::Desc))
        );
        assert_eq!(
            column_menu_items(false, None),
            column_menu_items(false, None)
        );
    }

    /// 六个菜单项的 id 两两不同且非空（selector 唯一性）。
    #[test]
    fn column_menu_item_ids_are_unique() {
        let all = [
            ColumnMenuItem::HideColumn,
            ColumnMenuItem::Summaries,
            ColumnMenuItem::SortAsc,
            ColumnMenuItem::SortDesc,
            ColumnMenuItem::ClearSort,
            ColumnMenuItem::EditProperties,
        ];
        let mut ids: Vec<&str> = all.iter().map(|item| item.id()).collect();
        assert!(ids.iter().all(|id| !id.is_empty()));
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }

    /// checked：当前方向对应的排序项打 ✓，另一个不打。
    #[test]
    fn checked_marks_current_direction() {
        assert!(checked(ColumnMenuItem::SortAsc, Some(SortDirection::Asc)));
        assert!(!checked(ColumnMenuItem::SortDesc, Some(SortDirection::Asc)));
        assert!(checked(ColumnMenuItem::SortDesc, Some(SortDirection::Desc)));
        assert!(!checked(ColumnMenuItem::SortAsc, Some(SortDirection::Desc)));
    }

    /// 没有排序时任何一项都不打 ✓。
    #[test]
    fn checked_without_sort_checks_nothing() {
        for item in [
            ColumnMenuItem::HideColumn,
            ColumnMenuItem::Summaries,
            ColumnMenuItem::SortAsc,
            ColumnMenuItem::SortDesc,
            ColumnMenuItem::ClearSort,
            ColumnMenuItem::EditProperties,
        ] {
            assert!(!checked(item, None));
        }
    }

    /// 非排序项在两种方向下都不打 ✓（✓ 只属于排序项）。
    #[test]
    fn checked_only_applies_to_sort_items() {
        for item in [
            ColumnMenuItem::HideColumn,
            ColumnMenuItem::Summaries,
            ColumnMenuItem::ClearSort,
            ColumnMenuItem::EditProperties,
        ] {
            assert!(!checked(item, Some(SortDirection::Asc)));
            assert!(!checked(item, Some(SortDirection::Desc)));
            // 方法形态与自由函数形态等价。
            assert_eq!(
                item.checked(Some(SortDirection::Asc)),
                checked(item, Some(SortDirection::Asc))
            );
        }
    }

    // ---- SummaryChoice ----

    /// 七个选项的 id / 规范英文名固定。
    #[test]
    fn summary_choice_ids_and_display() {
        let expected = [
            ("none", "None"),
            ("count", "Count"),
            ("sum", "Sum"),
            ("average", "Average"),
            ("min", "Min"),
            ("max", "Max"),
            ("range", "Range"),
        ];
        assert_eq!(SummaryChoice::ALL.len(), expected.len());
        for (choice, (id, display)) in SummaryChoice::ALL.iter().zip(expected) {
            assert_eq!(choice.id(), id);
            assert_eq!(choice.display(), display);
        }
    }

    /// from_expression：大小写不敏感 + 忽略首尾空白。
    #[test]
    fn summary_choice_from_expression_is_case_insensitive() {
        assert_eq!(
            SummaryChoice::from_expression("sum"),
            Some(SummaryChoice::Sum)
        );
        assert_eq!(
            SummaryChoice::from_expression("  SUM  "),
            Some(SummaryChoice::Sum)
        );
        assert_eq!(
            SummaryChoice::from_expression("Average"),
            Some(SummaryChoice::Average)
        );
        assert_eq!(
            SummaryChoice::from_expression("rAnGe"),
            Some(SummaryChoice::Range)
        );
        assert_eq!(
            SummaryChoice::from_expression("none"),
            Some(SummaryChoice::None)
        );
    }

    /// from_expression：空 / 纯空白 / 自定义公式都不认领（返回 None）。
    #[test]
    fn summary_choice_from_expression_rejects_empty_and_custom() {
        assert_eq!(SummaryChoice::from_expression(""), None);
        assert_eq!(SummaryChoice::from_expression("   \t\n "), None);
        assert_eq!(SummaryChoice::from_expression("values.sum()"), None);
        assert_eq!(SummaryChoice::from_expression("count()"), None);
        assert_eq!(SummaryChoice::from_expression("Sum + 1"), None);
    }

    /// ALL 的顺序固定：None 在最前，其余按 Count → Sum → Average → Min → Max → Range。
    #[test]
    fn summary_choice_all_order() {
        assert_eq!(
            SummaryChoice::ALL,
            [
                SummaryChoice::None,
                SummaryChoice::Count,
                SummaryChoice::Sum,
                SummaryChoice::Average,
                SummaryChoice::Min,
                SummaryChoice::Max,
                SummaryChoice::Range,
            ]
        );
    }

    // ---- summary_choices ----

    /// 没有当前汇总：不出现「无」，从 Count 开始；纯空白等同于没有。
    #[test]
    fn summary_choices_without_current_value() {
        let expected = vec![
            SummaryChoice::Count,
            SummaryChoice::Sum,
            SummaryChoice::Average,
            SummaryChoice::Min,
            SummaryChoice::Max,
            SummaryChoice::Range,
        ];
        assert_eq!(summary_choices(None), expected);
        assert_eq!(summary_choices(Some("")), expected);
        assert_eq!(summary_choices(Some("   ")), expected);
        assert!(!summary_choices(None).contains(&SummaryChoice::None));
    }

    /// 已有汇总：「无」固定第一项，其后是 ALL 去掉 None（顺序不变）。
    #[test]
    fn summary_choices_with_current_value_puts_none_first() {
        let expected = vec![
            SummaryChoice::None,
            SummaryChoice::Count,
            SummaryChoice::Sum,
            SummaryChoice::Average,
            SummaryChoice::Min,
            SummaryChoice::Max,
            SummaryChoice::Range,
        ];
        assert_eq!(summary_choices(Some("Sum")), expected);
        assert_eq!(summary_choices(Some("  sum  ")), expected);
        assert_eq!(
            summary_choices(Some("Sum")).first(),
            Some(&SummaryChoice::None)
        );
    }

    /// 自定义公式也是「有当前值」：「无」仍然第一项（提供清除入口）。
    #[test]
    fn summary_choices_custom_expression_keeps_none_first() {
        let choices = summary_choices(Some("values.sum()"));
        assert_eq!(choices.first(), Some(&SummaryChoice::None));
        assert_eq!(choices.len(), SummaryChoice::ALL.len());
    }

    // ---- SummaryChoice::checked ----

    /// 当前表达式命中内置名时对应项打 ✓（大小写不敏感）。
    #[test]
    fn summary_checked_matches_builtin() {
        assert!(SummaryChoice::Sum.checked(Some("sum")));
        assert!(SummaryChoice::Sum.checked(Some(" SUM ")));
        assert!(!SummaryChoice::Sum.checked(Some("Count")));
        assert!(!SummaryChoice::Sum.checked(None));
        // 「无」是动作而不是状态，永远不打 ✓。
        assert!(!SummaryChoice::None.checked(Some("sum")));
        assert!(!SummaryChoice::None.checked(None));
    }

    /// 自定义公式 / 没有汇总时任何内置项都不打 ✓（不猜）。
    #[test]
    fn summary_checked_custom_expression_checks_nothing() {
        for choice in SummaryChoice::ALL {
            assert!(!choice.checked(Some("values.sum()")));
            assert!(!choice.checked(None));
        }
    }

    // ---- ColumnMenuState ----

    /// 默认关闭；open 记录表达式，close 复位。
    #[test]
    fn column_menu_state_open_close() {
        let mut state = ColumnMenuState::new();
        assert_eq!(state, ColumnMenuState::default());
        assert!(!state.is_open());
        assert_eq!(state.expr(), None);

        state.open("Sum");
        assert!(state.is_open());
        assert_eq!(state.expr(), Some("Sum"));

        state.close();
        assert!(!state.is_open());
        assert_eq!(state.expr(), None);
    }

    /// 打开另一列的菜单会复位子菜单，避免上一列的展开态残留。
    #[test]
    fn column_menu_state_open_resets_summary_submenu() {
        let mut state = ColumnMenuState::new();
        state.open("Sum");
        state.open_summary_submenu();
        assert!(state.is_summary_submenu_open());

        state.open("Count");
        assert!(!state.is_summary_submenu_open());
        assert_eq!(state.expr(), Some("Count"));
    }

    /// 子菜单开关：open / close / 菜单 close 时一并复位。
    #[test]
    fn column_menu_state_summary_submenu_toggle() {
        let mut state = ColumnMenuState::new();
        state.open("Sum");
        assert!(!state.is_summary_submenu_open());

        state.open_summary_submenu();
        assert!(state.is_summary_submenu_open());

        state.close_summary_submenu();
        assert!(!state.is_summary_submenu_open());

        state.open_summary_submenu();
        state.close();
        assert!(!state.is_summary_submenu_open());
        assert!(!state.is_open());
    }

    /// summary_choice_at：按子菜单选项列表取项，越界返回 None。
    #[test]
    fn column_menu_state_summary_choice_at() {
        let mut state = ColumnMenuState::new();
        state.open("Sum");
        state.open_summary_submenu();

        assert_eq!(state.summary_choice_at(0), Some(SummaryChoice::None));
        assert_eq!(state.summary_choice_at(1), Some(SummaryChoice::Count));
        assert_eq!(state.summary_choice_at(2), Some(SummaryChoice::Sum));
        assert_eq!(state.summary_choice_at(6), Some(SummaryChoice::Range));
        assert_eq!(state.summary_choice_at(7), None);
        assert_eq!(state.summary_choice_at(usize::MAX), None);
    }

    /// 没有汇总时子菜单从 Count 开始（没有「无」项）。
    #[test]
    fn column_menu_state_summary_choice_at_without_summary() {
        let mut state = ColumnMenuState::new();
        state.open("");
        state.open_summary_submenu();

        assert_eq!(state.summary_choice_at(0), Some(SummaryChoice::Count));
        assert_eq!(state.summary_choice_at(5), Some(SummaryChoice::Range));
        assert_eq!(state.summary_choice_at(6), None);
    }

    /// 子菜单或菜单未打开时 summary_choice_at 一律返回 None。
    #[test]
    fn column_menu_state_summary_choice_at_requires_open() {
        let mut state = ColumnMenuState::new();
        state.open("Sum");
        // 子菜单未展开。
        assert_eq!(state.summary_choice_at(0), None);

        state.open_summary_submenu();
        assert!(state.summary_choice_at(0).is_some());
        state.close_summary_submenu();
        assert_eq!(state.summary_choice_at(0), None);

        // 菜单关闭时即使子菜单标记为展开也不返回选项。
        let mut closed = ColumnMenuState::new();
        closed.open_summary_submenu();
        assert_eq!(closed.summary_choice_at(0), None);
    }
}
