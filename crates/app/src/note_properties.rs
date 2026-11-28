//! 笔记开头 YAML frontmatter 的属性面板（Obsidian 风格）。
//!
//! 源码里的 `---\nkey: value\n---` 由 `menghunote-editor` 隐藏，不再铺成正文；
//! 本视图在编辑器上方渲染「笔记属性」行，并把编辑写回同一份源文（一条整篇替换，
//! 沿用现有 `EditorView::replace_source_text`，因此只有一个撤销组）。
//!
//! ## 类型系统（本文件负责投影，纯规则在 `menghunote-markdown`）
//!
//! 类型**显式保存在 vault 级类型表**（[`crate::property_types`]），不再从 value
//! 推断：所有属性默认 [`PropertyType::Text`]，用户通过行首类型菜单手动切换；
//! `tags` 是系统保留 key，永远是 [`PropertyType::Tags`]，菜单对它不可用。
//!
//! | 类型 | 图标 | 编辑方式 | 写回规范形式 |
//! | --- | --- | --- | --- |
//! | Text | ≡ | 行内输入 + 历史值补全 | 原文（不再自动加引号） |
//! | Number | # | 行内输入 | 数字字面量原样，非法输入放弃 |
//! | Checkbox | ☑ | 点方框切换 | `true` / `false` |
//! | Date | ◷ | 日期选择器 | `YYYY-MM-DD` |
//! | List | ☰ | 行内输入（逗号分隔） | `render_list`（`[a, b]`） |
//! | Tags | ＃ | 行内输入（逗号分隔）+ 标签补全 | `render_list`（`[a, b]`） |
//!
//! 输入框统一用 [`PropertyInput`]（包一层侧栏重命名的 IME 输入框），
//! **失焦即保存**是默认行为，Enter 仍然保存，Esc 取消。
//! 编辑 key 时按 vault 已有属性名补全（点选后直接进入 value 编辑）；编辑 value 时
//! 按同 key 的历史值补全（Text / Tags）。

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, App, Context, Entity, IntoElement, MouseButton, MouseDownEvent, Render,
    SharedString, Subscription, WeakEntity, Window,
};

use menghunote_editor::model::frontmatter::{self, Frontmatter, FrontmatterProperty, PropertyType};

use crate::editor::theme;
use crate::editor::view::EditorView;
use crate::property_input::{PropertyInput, PropertyInputEvent};
use crate::ui_text;

const HEADER_HEIGHT: f32 = 28.0;
const ROW_HEIGHT: f32 = 28.0;
const ICON_WIDTH: f32 = 22.0;
const KEY_WIDTH: f32 = 108.0;
/// 行内编辑字段的高度（比行高少 2px，上下各留 1px 让边框不贴行边）。
const EDIT_HEIGHT: f32 = ROW_HEIGHT - 2.0;
/// 属性行内容的左右内边距（与 `render_row` 的 `px_2` 一致）。
const ROW_PAD_X: f32 = 8.0;
/// 行内编辑字段里 key 段的宽度：左内边距 + 类型图标 + 间距 + key 列 + 右内边距。
const KEY_SEGMENT_WIDTH: f32 = ROW_PAD_X + ICON_WIDTH + 8.0 + KEY_WIDTH + ROW_PAD_X;
/// 值输入 / 补全下拉的左边界（面板坐标）：行内边距 + key 段。
const VALUE_COLUMN_LEFT: f32 = ROW_PAD_X + KEY_SEGMENT_WIDTH;
/// 历史值补全下拉：行高（`absolute`，不参与面板高度；宽度由左右边界拉伸）。
const SUGGESTION_ROW_HEIGHT: f32 = 24.0;
/// key 补全下拉的宽度：比 key 列宽（key 列只有 108px，太窄放不下较长的属性名）。
/// 固定宽度不跟面板拉伸，避免下拉横跨整个编辑器。
const KEY_SUGGESTION_WIDTH: f32 = 220.0;
/// 属性右键菜单：宽度 / 行高 / 内边距（绝对定位，不参与面板高度）。
const MENU_WIDTH: f32 = 150.0;
const MENU_ROW_HEIGHT: f32 = 24.0;
const MENU_PADDING: f32 = 4.0;

/// 类型菜单：5 个选项 + 内边距；浮层是 `absolute`，不参与 `panel_height`。
const TYPE_MENU_WIDTH: f32 = 132.0;
const TYPE_MENU_OPTION_HEIGHT: f32 = 24.0;
const TYPE_MENU_PADDING: f32 = 4.0;
const TYPE_MENU_HEIGHT: f32 = TYPE_MENU_OPTION_HEIGHT * 5.0 + TYPE_MENU_PADDING * 2.0;

/// 日期选择器浮层（同样 `absolute`，不改变面板高度）。
const DATE_PICKER_WIDTH: f32 = 224.0;
const DATE_PICKER_HEIGHT: f32 = 232.0;
const DATE_CELL_WIDTH: f32 = 28.0;
const DATE_CELL_HEIGHT: f32 = 24.0;

/// 类型菜单里的选项顺序（也是图标/文案的固定展示顺序）。
const TYPE_OPTIONS: [PropertyType; 5] = [
    PropertyType::Text,
    PropertyType::Number,
    PropertyType::Checkbox,
    PropertyType::Date,
    PropertyType::List,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PropertyField {
    Key,
    Value,
}

/// 右键落在属性的哪个区域：类型图标（含类型菜单）或 key 文本（普通剪贴板菜单）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PropertyContextTarget {
    TypeIcon,
    Key,
}

/// 属性行右键菜单（绝对定位在行内，靠近落点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PropertyContextMenu {
    index: usize,
    target: PropertyContextTarget,
    /// 「属性类型」子菜单是否展开（右键类型图标才可能为 true）。
    type_submenu: bool,
}

struct PropertyEdit {
    index: usize,
    field: PropertyField,
    input: Entity<PropertyInput>,
    /// 列表/日期等类型给输入框的提示（`properties_list_hint`）；Text/Number 没有。
    hint: Option<String>,
    /// 订阅必须活着，否则输入框的 Commit/Cancel 到不了面板。
    _events: Subscription,
}

/// 日期选择器的打开状态；月份只在浮层内部切换，不写库。
struct DatePickerState {
    index: usize,
    year: i32,
    month: u32,
    /// 当前属性值解析出的日期（用于高亮）；没有值时不高亮。
    selected: Option<(i32, u32, u32)>,
}

/// 一篇笔记的属性面板；每篇笔记一个实体，跟随 `EditorView` 重建。
pub struct NotePropertiesPanel {
    view: WeakEntity<EditorView>,
    edit: Option<PropertyEdit>,
    /// 打开类型菜单的属性下标（`property-type-menu`）。
    type_menu: Option<usize>,
    /// 打开日期选择器的属性下标（`property-date-picker`）。
    date_picker: Option<DatePickerState>,
    /// 属性行右键菜单（类型图标 / key 两种目标）。
    context_menu: Option<PropertyContextMenu>,
    /// 面板是否折叠；折叠后只保留标题行，正文随之上移。
    collapsed: bool,
    _view_observation: Subscription,
}

impl NotePropertiesPanel {
    pub fn new(view: WeakEntity<EditorView>, cx: &mut Context<Self>) -> Self {
        let view_entity = view.upgrade().expect("属性面板只会在编辑器视图存活时创建");
        let observation = cx.observe(&view_entity, move |panel, view, cx| {
            // 外部改动（同步/撤销/画布保存）后索引可能过期；frontmatter 消失时
            // 连输入框/浮层一起清掉，避免对着过期行写回。只清编辑态，不动选区。
            if panel.edit.is_some()
                || panel.type_menu.is_some()
                || panel.date_picker.is_some()
                || panel.context_menu.is_some()
            {
                let source = view.read(cx).source_text();
                if frontmatter::parse(&source).is_none() {
                    panel.edit = None;
                    panel.type_menu = None;
                    panel.date_picker = None;
                    panel.context_menu = None;
                }
            }
            cx.notify();
        });
        Self {
            view,
            edit: None,
            type_menu: None,
            date_picker: None,
            context_menu: None,
            collapsed: false,
            _view_observation: observation,
        }
    }

    fn source(&self, cx: &App) -> Option<String> {
        self.view.upgrade().map(|view| view.read(cx).source_text())
    }

    /// 面板是否折叠（父视图布局读取；不读 `EditorView`，避免重入借用）。
    #[must_use]
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// 折叠后的固定高度（只保留标题行）。
    #[must_use]
    pub fn collapsed_height() -> f32 {
        8.0 + HEADER_HEIGHT + 4.0 + 1.0
    }

    /// 面板占用高度（0 = 没有 frontmatter 或视图已释放）。
    ///
    /// 类型菜单/日期选择器都是 `absolute` 浮层，**不参与**这个高度：打开浮层时
    /// 正文不能跳动。折叠/清除/增删属性的高度公式也保持不变。
    #[must_use]
    pub fn height(&self, cx: &App) -> f32 {
        let Some(source) = self.source(cx) else {
            return 0.0;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return 0.0;
        };
        if self.collapsed {
            Self::collapsed_height()
        } else {
            panel_height(&frontmatter)
        }
    }

    fn toggle_collapsed(&mut self, cx: &mut Context<Self>) {
        // 折叠前先把未提交的输入保存掉：失焦保存是默认行为，面板内动也一样。
        self.finish_edit(cx);
        self.collapsed = !self.collapsed;
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        // 父视图按高度给正文留位，折叠后必须让 EditorView 重新布局。
        if let Some(view) = self.view.upgrade() {
            view.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    /// 「清除笔记属性」：只清空属性行，保留 frontmatter 分隔符（面板仍可继续添加）。
    fn clear_properties(&mut self, cx: &mut Context<Self>) {
        self.finish_edit(cx);
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        if frontmatter.properties.is_empty() {
            return;
        }
        self.write_properties(&frontmatter, &[], cx);
    }

    /// 打开某条属性的输入框。
    ///
    /// 已有输入框时**先按旧字段提交当前文本**再开新的：否则点另一行会把刚敲的
    /// 内容直接丢掉（失焦保存的另一半——焦点切换发生在同一只按下手势里，
    /// 不能只等窗口的失焦回调）。提交后重新解析 source，行下标仍然稳定。
    fn begin_edit(
        &mut self,
        index: usize,
        field: PropertyField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        self.finish_edit(cx);
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let Some(property) = frontmatter.properties.get(index) else {
            return;
        };
        let property_type = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx).property_type(&property.key)
        });
        let (initial, hint) = match field {
            PropertyField::Key => (property.key.clone(), None),
            PropertyField::Value => match property_type {
                PropertyType::Text => (frontmatter::unquote_text(&property.value), None),
                PropertyType::Number => (property.value.trim().to_owned(), None),
                PropertyType::List | PropertyType::Tags => (
                    frontmatter::parse_list(&property.value)
                        .map(|items| items.join(", "))
                        .unwrap_or_else(|| property.value.trim().to_owned()),
                    Some(ui_text::properties_list_hint()),
                ),
                // 复选框/日期不打开文本输入；走各自的控件。
                PropertyType::Checkbox | PropertyType::Date => return,
            },
        };
        let input = cx.new(|cx| PropertyInput::new(&initial, cx));
        let events = cx.subscribe(
            &input,
            move |panel, source: Entity<PropertyInput>, event: &PropertyInputEvent, cx| {
                // 只接受“当前”输入框的事件：旧输入框被替换后它的迟到事件不能
                // 把新输入框的编辑态清掉（begin_edit/finish_edit 会丢弃旧实体，
                // 但窗口失焦回调可能在同一帧里排队，这里再兜一层）。
                if panel.edit.as_ref().map(|edit| edit.input.entity_id())
                    != Some(source.entity_id())
                {
                    return;
                }
                match event {
                    PropertyInputEvent::Commit(text) => {
                        let Some(edit) = panel.edit.take() else {
                            return;
                        };
                        let (index, field) = (edit.index, edit.field);
                        drop(edit);
                        panel.commit_text(index, field, text.clone(), cx);
                    }
                    PropertyInputEvent::Cancel => {
                        panel.edit = None;
                        cx.notify();
                    }
                    // 只重绘（补全下拉按当前文本实时过滤）；不写库。
                    PropertyInputEvent::Changed => cx.notify(),
                }
            },
        );
        input.update(cx, |input, cx| input.focus(window, cx));
        self.edit = Some(PropertyEdit {
            index,
            field,
            input,
            hint,
            _events: events,
        });
        cx.notify();
    }

    /// 把当前输入框的文本按旧字段提交；没有输入框时无操作。
    fn finish_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.take() else {
            return;
        };
        let text = edit.input.read(cx).text(cx);
        let (index, field) = (edit.index, edit.field);
        // 先丢弃旧输入框再写回：它的失焦监听随实体一起消失，避免同一段文本
        // 在“显式提交 + 随后失焦”下写两次。
        drop(edit);
        self.commit_text(index, field, text, cx);
    }

    /// 一次属性提交：按字段与**显式类型表**规范化后写回。
    fn commit_text(
        &mut self,
        index: usize,
        field: PropertyField,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.source(cx) else {
            cx.notify();
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            cx.notify();
            return;
        };
        let property_type = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx)
                .property_type(frontmatter.properties.get(index).map_or("", |p| &p.key))
        });
        let property_key = frontmatter
            .properties
            .get(index)
            .map_or_else(String::new, |property| property.key.clone());
        let mut properties = frontmatter.properties.clone();
        let Some(property) = properties.get_mut(index) else {
            cx.notify();
            return;
        };
        match field {
            PropertyField::Key => {
                let key = text.trim();
                if key.is_empty() {
                    // 空 key 破坏 YAML 结构：放弃这次编辑（面板仍可重新输入）。
                    cx.notify();
                    return;
                }
                property.key = key.to_owned();
                // 新 key 还没物化，也补进本次会话的 key 补全缓存（其它笔记可用）。
                if let Some(view) = self.view.upgrade() {
                    view.read(cx).remember_property_key(key);
                }
            }
            PropertyField::Value => {
                let next = match property_type {
                    // 类型显式保存在类型表里，Text 不再需要靠引号“保住”类型。
                    PropertyType::Text => text,
                    PropertyType::Number => {
                        let value = text.trim();
                        if !frontmatter::is_number_literal(value) {
                            // 数字属性输错不写库：保持旧值，相当于放弃这次输入。
                            cx.notify();
                            return;
                        }
                        value.to_owned()
                    }
                    PropertyType::List | PropertyType::Tags => {
                        let items = split_list_input(&text);
                        frontmatter::render_list(&items)
                    }
                    // 复选框/日期没有文本输入路径。
                    PropertyType::Checkbox | PropertyType::Date => {
                        cx.notify();
                        return;
                    }
                };
                property.value = next.clone();
                if let Some(view) = self.view.upgrade() {
                    view.read(cx)
                        .remember_property_value(&property_key, property_type, &next);
                }
            }
        }
        self.write_properties(&frontmatter, &properties, cx);
    }

    fn add_property(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_edit(cx);
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let mut properties = frontmatter.properties.clone();
        let key = unique_key(&properties, "property");
        properties.push(FrontmatterProperty {
            key,
            value: String::new(),
            line: 0..0,
            key_range: 0..0,
            value_range: 0..0,
        });
        let index = properties.len() - 1;
        self.write_properties(&frontmatter, &properties, cx);
        self.begin_edit(index, PropertyField::Key, window, cx);
    }

    fn delete_property(&mut self, index: usize, cx: &mut Context<Self>) {
        self.finish_edit(cx);
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let mut properties = frontmatter.properties.clone();
        if index >= properties.len() {
            return;
        }
        properties.remove(index);
        self.write_properties(&frontmatter, &properties, cx);
    }

    fn write_properties(
        &mut self,
        frontmatter: &Frontmatter,
        properties: &[FrontmatterProperty],
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.source(cx) else {
            return;
        };
        let next = frontmatter.with_properties(&source, properties);
        let Some(view) = self.view.upgrade() else {
            return;
        };
        let applied = view.update(cx, |view, cx| {
            let applied = view.replace_source_text(&next, cx);
            if applied {
                view.move_caret_to_body_start(cx);
            }
            applied
        });
        if !applied {
            eprintln!("[menghunote] 属性面板写回被编辑器拒绝");
        }
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 类型菜单
    // ------------------------------------------------------------------

    /// 点行首类型图标：开/关该行的类型菜单（同一图标再点一次收起）。
    fn toggle_type_menu(&mut self, index: usize, cx: &mut Context<Self>) {
        // 打开菜单前先保存正在编辑的文本，菜单操作基于最新值转换。
        self.finish_edit(cx);
        self.date_picker = None;
        // `tags` 是系统固定类型：不打开类型菜单。
        if self.property_key(index, cx).as_deref() == Some(crate::property_types::TAGS_KEY) {
            self.type_menu = None;
            cx.notify();
            return;
        }
        self.type_menu = if self.type_menu == Some(index) {
            None
        } else {
            Some(index)
        };
        cx.notify();
    }

    /// 选中一个类型：把当前值转换成该类型的规范值，**一次**写回后关菜单。
    fn set_property_type(&mut self, index: usize, target: PropertyType, cx: &mut Context<Self>) {
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        self.finish_edit(cx);
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let mut properties = frontmatter.properties.clone();
        let Some(property) = properties.get_mut(index) else {
            return;
        };
        if property.key == crate::property_types::TAGS_KEY || target == PropertyType::Tags {
            self.type_menu = None;
            cx.notify();
            return;
        }
        if let Some(view) = self.view.upgrade() {
            if !view
                .read(cx)
                .set_property_type_for_key(&property.key, target)
            {
                eprintln!(
                    "[menghunote] 属性类型未变化或保存失败：key={:?} type={}",
                    property.key,
                    target.as_str()
                );
            }
        }
        property.value = canonical_value_for_type(target, &property.value);
        self.write_properties(&frontmatter, &properties, cx);
    }

    /// 打开属性行右键菜单（类型图标 / key 两种目标）。
    fn open_context_menu(
        &mut self,
        index: usize,
        target: PropertyContextTarget,
        cx: &mut Context<Self>,
    ) {
        self.finish_edit(cx);
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = Some(PropertyContextMenu {
            index,
            target,
            type_submenu: false,
        });
        cx.notify();
    }

    fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    /// 属性行右键菜单：类型图标含「属性类型」子菜单；key 只有剪切/复制/粘贴。
    fn render_context_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.context_menu?;
        let index = menu.index;
        let source = self.source(cx)?;
        let frontmatter = frontmatter::parse(&source)?;
        let property = frontmatter.properties.get(index)?;
        let is_tags = property.key == crate::property_types::TAGS_KEY;
        let left = match menu.target {
            PropertyContextTarget::TypeIcon => px(ICON_WIDTH),
            PropertyContextTarget::Key => px(ICON_WIDTH + 8.0),
        };
        let top = px(8.0 + HEADER_HEIGHT + index as f32 * ROW_HEIGHT + ROW_HEIGHT + 2.0);
        let mut panel = div()
            .id("property-context-menu")
            .debug_selector(|| "property-context-menu".to_string())
            .absolute()
            .left(px(0.0))
            .top(px(0.0))
            .w(px(MENU_WIDTH))
            .p(px(MENU_PADDING))
            .flex()
            .flex_col()
            .gap(px(1.0))
            .rounded_md()
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::menu_bg())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_panel, _event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                }),
            );
        if menu.target == PropertyContextTarget::TypeIcon && !is_tags {
            panel = panel.child(menu_item(
                "property-context-type",
                ui_text::properties_type_menu(),
                false,
                cx.listener(|panel, _event: &MouseDownEvent, _window, cx| {
                    if let Some(menu) = panel.context_menu.as_mut() {
                        menu.type_submenu = !menu.type_submenu;
                    }
                    cx.notify();
                    cx.stop_propagation();
                }),
            ));
            panel = panel.child(menu_separator());
        }
        panel = panel
            .child(menu_item(
                "property-context-cut",
                ui_text::editor_menu_cut(),
                false,
                cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                    panel.cut_property(index, cx);
                    cx.stop_propagation();
                }),
            ))
            .child(menu_item(
                "property-context-copy",
                ui_text::editor_menu_copy(),
                false,
                cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                    panel.copy_property(index, cx);
                    cx.stop_propagation();
                }),
            ))
            .child(menu_item(
                "property-context-paste",
                ui_text::editor_menu_paste(),
                false,
                cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                    panel.paste_property(index, cx);
                    cx.stop_propagation();
                }),
            ));
        if menu.target == PropertyContextTarget::TypeIcon {
            panel = panel.child(menu_separator()).child(menu_item(
                "property-context-remove",
                ui_text::properties_remove(),
                true,
                cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                    panel.delete_property(index, cx);
                    cx.stop_propagation();
                }),
            ));
        }

        let mut row = div().absolute().left(left).top(top).child(panel);
        if menu.target == PropertyContextTarget::TypeIcon && menu.type_submenu && !is_tags {
            let current = self.view.upgrade().map_or(PropertyType::Text, |view| {
                view.read(cx).property_type(&property.key)
            });
            let mut submenu = div()
                .id("property-type-submenu")
                .debug_selector(|| "property-type-submenu".to_string())
                .absolute()
                .left(px(MENU_WIDTH + 4.0))
                .top(px(0.0))
                .w(px(MENU_WIDTH))
                .p(px(MENU_PADDING))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .rounded_md()
                .border_1()
                .border_color(theme::input_border())
                .bg(theme::menu_bg())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_panel, _event: &MouseDownEvent, _window, cx| {
                        cx.stop_propagation();
                    }),
                );
            // 顺序对齐截图：复选框 / 日期 / 列表 / 数字 / 文本（标签是系统类型，
            // 不出现在切换菜单里）。
            for option in [
                PropertyType::Checkbox,
                PropertyType::Date,
                PropertyType::List,
                PropertyType::Number,
                PropertyType::Text,
            ] {
                let checked = current == option;
                let label = if checked {
                    format!("{} ✓", type_option_label(option))
                } else {
                    type_option_label(option)
                };
                let selector = format!("property-type-submenu-{}", type_option_slug(option));
                submenu = submenu.child(menu_item_owned(
                    selector,
                    label,
                    false,
                    cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                        panel.set_property_type(index, option, cx);
                        panel.context_menu = None;
                        cx.stop_propagation();
                    }),
                ));
            }
            row = row.child(submenu);
        }
        Some(row.into_any_element())
    }

    /// 复制一条属性（`key: value` 文本）到剪贴板。
    fn copy_property(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(text) = self.property_clipboard_text(index, cx) else {
            return;
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.context_menu = None;
        cx.notify();
    }

    /// 剪切 = 复制 + 删除属性（一次写回）。
    fn cut_property(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(text) = self.property_clipboard_text(index, cx) else {
            return;
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.delete_property(index, cx);
    }

    /// 粘贴一条属性：剪贴板是 `key: value` 就插入新属性；否则作为当前值替换。
    fn paste_property(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.context_menu = None;
        let line = text.lines().next().unwrap_or_default().trim().to_owned();
        if line.is_empty() {
            cx.notify();
            return;
        }
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let mut properties = frontmatter.properties.clone();
        if index >= properties.len() {
            return;
        }
        match line.split_once(':') {
            Some((key, value)) if !key.trim().is_empty() => {
                let key = key.trim().to_owned();
                if properties.iter().any(|property| property.key == key) {
                    eprintln!("[menghunote] 粘贴属性被拒：key 已存在 {key:?}");
                    cx.notify();
                    return;
                }
                let value = value.trim().to_owned();
                properties.insert(
                    index + 1,
                    FrontmatterProperty {
                        key,
                        value,
                        line: 0..0,
                        key_range: 0..0,
                        value_range: 0..0,
                    },
                );
            }
            _ => {
                properties[index].value = line;
            }
        }
        self.write_properties(&frontmatter, &properties, cx);
    }

    fn property_clipboard_text(&self, index: usize, cx: &App) -> Option<String> {
        let source = self.source(cx)?;
        let frontmatter = frontmatter::parse(&source)?;
        let property = frontmatter.properties.get(index)?;
        Some(format!("{}: {}", property.key, property.value))
    }

    /// 当前下标属性的 key（借不到时 `None`）。
    fn property_key(&self, index: usize, cx: &App) -> Option<String> {
        let source = self.source(cx)?;
        let frontmatter = frontmatter::parse(&source)?;
        frontmatter
            .properties
            .get(index)
            .map(|property| property.key.clone())
    }

    // ------------------------------------------------------------------
    // 复选框 / 日期
    // ------------------------------------------------------------------

    /// 复选框：`true ↔ false` 一次写回（本轮校验见 [`PropertyType::infer`]）。
    fn toggle_checkbox(&mut self, index: usize, cx: &mut Context<Self>) {
        self.finish_edit(cx);
        self.type_menu = None;
        self.date_picker = None;
        self.context_menu = None;
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let mut properties = frontmatter.properties.clone();
        let Some(property) = properties.get_mut(index) else {
            return;
        };
        let property_type = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx).property_type(&property.key)
        });
        if property_type != PropertyType::Checkbox {
            return;
        }
        let current = frontmatter::parse_bool(&property.value).unwrap_or(false);
        property.value = if current { "false" } else { "true" }.to_owned();
        self.write_properties(&frontmatter, &properties, cx);
    }

    /// 打开日期选择器；初始月份 = 当前值所在月（没有值 = 今天所在月）。
    fn open_date_picker(&mut self, index: usize, cx: &mut Context<Self>) {
        self.finish_edit(cx);
        self.type_menu = None;
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let Some(property) = frontmatter.properties.get(index) else {
            return;
        };
        let property_type = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx).property_type(&property.key)
        });
        if property_type != PropertyType::Date {
            return;
        }
        let today = chrono::Local::now().date_naive();
        let selected = frontmatter::parse_date(&property.value);
        let (year, month) = selected
            .map(|(year, month, _)| (year, month))
            .unwrap_or((today.year(), today.month()));
        self.date_picker = Some(DatePickerState {
            index,
            year,
            month,
            selected,
        });
        cx.notify();
    }

    /// 只切月份，不写库、不关浮层。
    fn shift_month(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(picker) = self.date_picker.as_mut() else {
            return;
        };
        if forward {
            if picker.month == 12 {
                picker.year += 1;
                picker.month = 1;
            } else {
                picker.month += 1;
            }
        } else if picker.month == 1 {
            if picker.year > 1 {
                picker.year -= 1;
                picker.month = 12;
            }
        } else {
            picker.month -= 1;
        }
        cx.notify();
    }

    /// 点日期或「今天」：写回 `YYYY-MM-DD` 并关浮层（一次撤销组）。
    fn choose_date(&mut self, date: (i32, u32, u32), cx: &mut Context<Self>) {
        let Some(picker) = self.date_picker.take() else {
            return;
        };
        let index = picker.index;
        let Some(source) = self.source(cx) else {
            return;
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return;
        };
        let mut properties = frontmatter.properties.clone();
        let Some(property) = properties.get_mut(index) else {
            return;
        };
        property.value = format!("{:04}-{:02}-{:02}", date.0, date.1, date.2);
        self.write_properties(&frontmatter, &properties, cx);
    }

    // ------------------------------------------------------------------
    // 渲染
    // ------------------------------------------------------------------

    fn render_header(&self, property_count: usize, cx: &mut Context<Self>) -> AnyElement {
        let collapsed = self.collapsed;
        div()
            .h(px(HEADER_HEIGHT))
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id("properties-collapse")
                    .debug_selector(|| "properties-collapse".to_string())
                    .w(px(18.0))
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::sidebar_selected_bg()))
                    .text_size(px(12.0))
                    .text_color(theme::status_bar_text())
                    .child(if collapsed { "▸" } else { "▾" })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|panel, _event: &MouseDownEvent, _window, cx| {
                            panel.toggle_collapsed(cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::text_color())
                    .child(SharedString::from(ui_text::properties_title())),
            )
            .when(property_count > 0, |this| {
                this.child(
                    div()
                        .id("properties-clear")
                        .debug_selector(|| "properties-clear".to_string())
                        .h(px(20.0))
                        .px_2()
                        .flex()
                        .items_center()
                        .rounded_sm()
                        .text_size(px(11.0))
                        .text_color(theme::status_bar_text())
                        .cursor_pointer()
                        .hover(|style| style.text_color(theme::danger_text()))
                        .child("清除")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|panel, _event: &MouseDownEvent, _window, cx| {
                                panel.clear_properties(cx);
                                cx.stop_propagation();
                            }),
                        ),
                )
            })
            .into_any_element()
    }

    /// 行首类型图标：点击开该行的类型菜单。
    fn render_type_icon(
        &self,
        index: usize,
        property_type: PropertyType,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(SharedString::from(format!("property-type-{index}")))
            .debug_selector(move || format!("property-type-{index}"))
            .w(px(ICON_WIDTH))
            .h(px(20.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .text_size(px(12.0))
            .text_color(theme::status_bar_text())
            .cursor_pointer()
            .hover(|style| style.bg(theme::sidebar_selected_bg()))
            .child(SharedString::from(type_icon(property_type)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                    panel.toggle_type_menu(index, cx);
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                    panel.open_context_menu(index, PropertyContextTarget::TypeIcon, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    /// value 单元格：按推断类型决定是文本、复选框还是日期入口。
    fn render_value_cell(
        &self,
        index: usize,
        property: &FrontmatterProperty,
        property_type: PropertyType,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let value = property.value.trim();
        let empty = Frontmatter::is_empty_value(value);
        let cell = div()
            .id(SharedString::from(format!("property-value-{index}")))
            .debug_selector(move || format!("property-value-{index}"))
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .overflow_hidden()
            .text_ellipsis()
            .text_size(px(12.0))
            .text_color(if empty {
                theme::status_bar_text()
            } else {
                theme::text_color()
            });
        match property_type {
            PropertyType::Checkbox => {
                // 不打开文本输入：点方框直接切换 true/false。
                let checked = frontmatter::parse_bool(value).unwrap_or(false);
                cell.child(
                    div()
                        .id(SharedString::from(format!("property-check-{index}")))
                        .debug_selector(move || format!("property-check-{index}"))
                        .w(px(14.0))
                        .h(px(14.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_sm()
                        .border_1()
                        .border_color(if checked {
                            theme::task_box_checked_border()
                        } else {
                            theme::task_box_border()
                        })
                        .bg(if checked {
                            theme::task_box_checked_bg()
                        } else {
                            theme::task_box_bg()
                        })
                        .text_size(px(10.0))
                        .text_color(theme::task_box_check())
                        .cursor_pointer()
                        .when(checked, |this| this.child("✓"))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                                panel.toggle_checkbox(index, cx);
                                cx.stop_propagation();
                            }),
                        ),
                )
            }
            PropertyType::Date => cell
                .cursor_pointer()
                .child(SharedString::from(display_value(property_type, value)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                        panel.open_date_picker(index, cx);
                        cx.stop_propagation();
                    }),
                ),
            PropertyType::Text | PropertyType::Number | PropertyType::List | PropertyType::Tags => {
                cell.cursor_pointer()
                    .child(SharedString::from(display_value(property_type, value)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, window, cx| {
                            panel.begin_edit(index, PropertyField::Value, window, cx);
                            cx.stop_propagation();
                        }),
                    )
            }
        }
        .into_any_element()
    }

    /// 编辑 value 时的历史值补全候选（只对 Text / 系统 Tags 生效）。
    ///
    /// 过滤按**输入前缀**实时做：Text 用整段文本；Tags 用最后一个逗号后的片段。
    /// 列表按 `views` 返回的顺序截断到 8 条，避免浮层过高。
    fn value_suggestion_items(&self, edit: &PropertyEdit, cx: &App) -> Vec<String> {
        if edit.field != PropertyField::Value {
            return Vec::new();
        }
        let Some(view) = self.view.upgrade() else {
            return Vec::new();
        };
        let Some(key) = self.property_key(edit.index, cx) else {
            return Vec::new();
        };
        let property_type = view.read(cx).property_type(&key);
        if !property_type.uses_value_suggestions() {
            return Vec::new();
        }
        let current = edit.input.read(cx).text(cx);
        let prefix = if property_type == PropertyType::Tags {
            current.rsplit(',').next().unwrap_or_default().trim()
        } else {
            current.trim()
        }
        .to_lowercase();
        view.read(cx)
            .property_suggestion_values(&key, property_type)
            .into_iter()
            .filter(|value| value.to_lowercase().starts_with(&prefix))
            .take(8)
            .collect()
    }

    /// 编辑 key 时的候选：全库出现过的属性名，按不区分大小写的前缀过滤。
    ///
    /// **排除当前笔记里已有的 key**（含正在编辑的这一条）：同一篇笔记里重复 key
    /// 会破坏 YAML 语义，把已有 key 再补全一次也没有意义。
    fn key_suggestion_items(&self, edit: &PropertyEdit, cx: &App) -> Vec<(String, PropertyType)> {
        if edit.field != PropertyField::Key {
            return Vec::new();
        }
        let Some(view) = self.view.upgrade() else {
            return Vec::new();
        };
        let Some(source) = self.source(cx) else {
            return Vec::new();
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return Vec::new();
        };
        let existing: HashSet<&str> = frontmatter
            .properties
            .iter()
            .map(|property| property.key.as_str())
            .collect();
        let current = edit.input.read(cx).text(cx);
        let prefix = current.trim().to_lowercase();
        view.read(cx)
            .property_suggestion_keys()
            .into_iter()
            .filter(|key| !existing.contains(key.as_str()))
            .filter(|key| key.to_lowercase().starts_with(&prefix))
            .take(8)
            .map(|key| {
                let property_type = view.read(cx).property_type(&key);
                (key, property_type)
            })
            .collect()
    }

    /// 补全下拉浮层：key 用全库属性名，value 用历史值；`absolute` 不参与面板高度。
    fn render_suggestions(
        &self,
        edit: &PropertyEdit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match edit.field {
            PropertyField::Key => self.render_key_suggestions(edit, cx),
            PropertyField::Value => self.render_value_suggestions(edit, cx),
        }
    }

    /// 补全下拉浮层：贴在当前 value 输入框正下方；`absolute` 不参与面板高度。
    fn render_value_suggestions(
        &self,
        edit: &PropertyEdit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let items = self.value_suggestion_items(edit, cx);
        if items.is_empty() {
            return None;
        }
        let edit_index = edit.index;
        // 贴在整行字段下面、与值输入同一条左边界，并拉伸到面板右内边距
        // （Obsidian 的补全下拉就是这样对齐的；固定 240px 会在宽面板里显得突兀）。
        let left = px(VALUE_COLUMN_LEFT);
        let top = px(ROW_PAD_X + HEADER_HEIGHT + edit_index as f32 * ROW_HEIGHT + ROW_HEIGHT + 2.0);
        let mut list = div()
            .id("property-suggestions")
            .debug_selector(|| "property-suggestions".to_string())
            .absolute()
            .left(left)
            .right(px(ROW_PAD_X))
            .top(top)
            .p(px(4.0))
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::menu_bg())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_panel, _event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                }),
            );
        for (item_index, item) in items.into_iter().enumerate() {
            let selector = format!("property-suggestion-{item_index}");
            list = list.child(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .h(px(SUGGESTION_ROW_HEIGHT))
                    .flex()
                    .items_center()
                    .px_2()
                    .rounded_sm()
                    .text_size(px(12.0))
                    .text_color(theme::text_color())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::sidebar_selected_bg()))
                    .child(SharedString::from(item.clone()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                            panel.apply_value_suggestion(edit_index, item.clone(), cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        Some(list.into_any_element())
    }

    /// key 补全下拉：与 key 输入浮层同一条左边界，每项显示类型图标 + 属性名。
    ///
    /// 宽度固定为 [`KEY_SUGGESTION_WIDTH`]，不跟随面板拉伸（否则一条属性名会横跨
    /// 整个编辑器，跟属性行的视觉结构不符）。
    fn render_key_suggestions(
        &self,
        edit: &PropertyEdit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let items = self.key_suggestion_items(edit, cx);
        if items.is_empty() {
            return None;
        }
        let edit_index = edit.index;
        let left = px(ICON_WIDTH + ROW_PAD_X);
        let top = px(ROW_PAD_X + HEADER_HEIGHT + edit_index as f32 * ROW_HEIGHT + ROW_HEIGHT + 2.0);
        let mut list = div()
            .id("property-key-suggestions")
            .debug_selector(|| "property-key-suggestions".to_string())
            .absolute()
            .left(left)
            .top(top)
            .w(px(KEY_SUGGESTION_WIDTH))
            .p(px(4.0))
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::menu_bg())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_panel, _event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                }),
            );
        for (item_index, (key, property_type)) in items.into_iter().enumerate() {
            let selector = format!("property-key-suggestion-{item_index}");
            list = list.child(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .h(px(SUGGESTION_ROW_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px_2()
                    .rounded_sm()
                    .text_size(px(12.0))
                    .text_color(theme::text_color())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::sidebar_selected_bg()))
                    .child(
                        div()
                            .w(px(14.0))
                            .flex_shrink_0()
                            .text_color(theme::status_bar_text())
                            .child(type_icon(property_type)),
                    )
                    .child(SharedString::from(key.clone()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, window, cx| {
                            panel.apply_key_suggestion(edit_index, key.clone(), window, cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        Some(list.into_any_element())
    }

    /// 点选 key 补全：写入 key 后直接进入 value 编辑（Obsidian 同款：先选属性名，
    /// 紧接着填写值）。Checkbox / Date 类型没有文本值输入，`begin_edit` 会直接返回。
    fn apply_key_suggestion(
        &mut self,
        index: usize,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.edit.take().is_none() {
            return;
        }
        self.commit_text(index, PropertyField::Key, key, cx);
        self.begin_edit(index, PropertyField::Value, window, cx);
    }

    /// 点补全项：Text 直接作为新值；Tags 合并进当前逗号列表（当前片段是前缀则替换）。
    /// 选择后立即提交并关闭输入框（与 Obsidian 点选建议的“填值”语义等价）。
    fn apply_value_suggestion(&mut self, index: usize, suggestion: String, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.take() else {
            return;
        };
        let current = edit.input.read(cx).text(cx);
        let property_type = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx)
                .property_type(&self.property_key(index, cx).unwrap_or_default())
        });
        let text = if property_type == PropertyType::Tags {
            let mut items = split_list_input(&current);
            if let Some(last) = items.last() {
                if !last.is_empty() && suggestion.to_lowercase().starts_with(&last.to_lowercase()) {
                    items.pop();
                }
            }
            if !items
                .iter()
                .any(|item| item.eq_ignore_ascii_case(&suggestion))
            {
                items.push(suggestion);
            }
            items.join(", ")
        } else {
            suggestion
        };
        drop(edit);
        self.commit_text(index, PropertyField::Value, text, cx);
    }

    fn render_row(
        &self,
        index: usize,
        property: &FrontmatterProperty,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let property_type = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx).property_type(&property.key)
        });
        // 值编辑 = 整行字段（Obsidian 式）；key 编辑仍是盖在 key 格上的小浮层。
        if self
            .edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PropertyField::Value)
        {
            return self.render_value_edit_row(index, property, property_type, cx);
        }
        div()
            .id(SharedString::from(format!("property-row-{index}")))
            .debug_selector(move || format!("property-row-{index}"))
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .h(px(ROW_HEIGHT))
            .gap_2()
            .px_2()
            .rounded_sm()
            .hover(|style| style.bg(theme::sidebar_selected_bg()))
            .child(self.render_type_icon(index, property_type, cx))
            .child(
                div()
                    .id(SharedString::from(format!("property-key-{index}")))
                    .debug_selector(move || format!("property-key-{index}"))
                    .w(px(KEY_WIDTH))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .text_color(theme::text_color())
                    .cursor_pointer()
                    .child(SharedString::from(property.key.clone()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, window, cx| {
                            panel.begin_edit(index, PropertyField::Key, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                            panel.open_context_menu(index, PropertyContextTarget::Key, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(self.render_value_cell(index, property, property_type, cx))
            .child(
                div()
                    .id(SharedString::from(format!("property-delete-{index}")))
                    .debug_selector(move || format!("property-delete-{index}"))
                    .w(px(20.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .text_size(px(13.0))
                    .text_color(theme::status_bar_text())
                    .cursor_pointer()
                    .hover(|style| style.text_color(theme::danger_text()))
                    .child("×")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                            panel.delete_property(index, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .into_any_element()
    }

    /// 行内 value 编辑字段（Obsidian 式）：整行一个圆角字段，左边是类型图标 + key
    /// （只读），右边是输入框（+ List/Tags 的「逗号分隔」提示）。
    ///
    /// 为什么不用固定宽度的浮层：属性面板横跨整个编辑器，300px 的浮层悬在行中间、
    /// 比文字长出一大截（真机反馈）；整行字段与行对齐、随窗口伸缩、不再有"框中框"。
    fn render_value_edit_row(
        &self,
        index: usize,
        property: &FrontmatterProperty,
        property_type: PropertyType,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(edit) = self
            .edit
            .as_ref()
            .filter(|edit| edit.index == index && edit.field == PropertyField::Value)
        else {
            return div().into_any_element();
        };
        let input = edit.input.clone();
        let hint = edit.hint.clone();
        let key = property.key.clone();
        div()
            .id(SharedString::from(format!("property-row-{index}")))
            .debug_selector(move || format!("property-row-{index}"))
            .flex()
            .flex_row()
            .items_center()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PAD_X))
            .child(
                div()
                    .id("property-edit")
                    .debug_selector(|| "property-edit".to_string())
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(px(EDIT_HEIGHT))
                    .w_full()
                    .min_w(px(0.0))
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::input_border())
                    .bg(theme::input_bg())
                    .overflow_hidden()
                    // 编辑框吃掉非文本按键，避免 Enter/Backspace 冒泡回正文
                    // （与 key 浮层同一套守卫）。
                    .on_key_down(cx.listener(Self::swallow_edit_keys))
                    .child(
                        div()
                            .flex_shrink_0()
                            .h_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(ROW_PAD_X))
                            .border_r(px(1.0))
                            .border_color(theme::sidebar_border())
                            .text_size(px(12.0))
                            .text_color(theme::status_bar_text())
                            .child(SharedString::from(type_icon(property_type)))
                            .child(
                                div()
                                    .w(px(KEY_WIDTH))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .text_color(theme::text_color())
                                    .child(SharedString::from(key)),
                            ),
                    )
                    .child(div().flex_1().min_w(px(0.0)).h_full().child(input))
                    .when_some(hint, |this, hint| {
                        this.child(
                            div()
                                .flex_shrink_0()
                                .px(px(ROW_PAD_X))
                                .text_size(px(10.0))
                                .text_color(theme::status_bar_text())
                                .child(SharedString::from(hint)),
                        )
                    }),
            )
            .into_any_element()
    }

    /// 编辑框吞掉非文本按键：`RenameInput` 提交后同一只 Enter 还会被正文的
    /// `on_key_down` 再处理一次（把换行插进刚写回的正文）；Backspace/方向键同理。
    ///
    /// **普通字符必须放行**：GPUI 在 key down 的传播没被 stop 时才会把
    /// `key_char` 交给输入法/输入框处理（`Window::dispatch_keystroke`）。
    fn swallow_edit_keys(
        _panel: &mut Self,
        event: &gpui::KeyDownEvent,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let plain_text = keystroke
            .key_char
            .as_ref()
            .is_some_and(|text| !text.chars().any(char::is_control))
            && !keystroke.modifiers.control
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.platform;
        if !plain_text {
            cx.stop_propagation();
        }
    }

    /// 类型菜单浮层：绝对定位在面板内（不改变面板高度）。
    fn render_type_menu(
        &self,
        index: usize,
        panel_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(source) = self.source(cx) else {
            return div().into_any_element();
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return div().into_any_element();
        };
        let Some(property) = frontmatter.properties.get(index) else {
            return div().into_any_element();
        };
        if property.key == crate::property_types::TAGS_KEY {
            return div().into_any_element();
        }
        let current = self.view.upgrade().map_or(PropertyType::Text, |view| {
            view.read(cx).property_type(&property.key)
        });
        let top = overlay_top(index, TYPE_MENU_HEIGHT, panel_height);
        let mut menu = div()
            .id("property-type-menu")
            .debug_selector(|| "property-type-menu".to_string())
            .absolute()
            .left(px(8.0))
            .top(px(top))
            .w(px(TYPE_MENU_WIDTH))
            .p(px(TYPE_MENU_PADDING))
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::menu_bg())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_panel, _event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                }),
            );
        for option in TYPE_OPTIONS {
            let label = type_option_label(option);
            let selector = format!("property-type-option-{}", type_option_slug(option));
            menu = menu.child(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .h(px(TYPE_MENU_OPTION_HEIGHT))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .rounded_sm()
                    .text_size(px(12.0))
                    .text_color(theme::text_color())
                    .cursor_pointer()
                    .when(option == current, |this| {
                        this.bg(theme::sidebar_selected_bg())
                    })
                    .hover(|style| style.bg(theme::sidebar_selected_bg()))
                    .child(SharedString::from(type_icon(option)))
                    .child(SharedString::from(label))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                            panel.set_property_type(index, option, cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        menu.into_any_element()
    }

    /// 日期选择器浮层：头部切月 + 星期行 + 6×7 日期格 + 「今天」。
    fn render_date_picker(
        &self,
        picker: &DatePickerState,
        panel_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let year = picker.year;
        let month = picker.month;
        let selected = picker.selected;
        let lead = NaiveDate::from_ymd_opt(year, month, 1)
            .map(|date| date.weekday().num_days_from_monday() as usize)
            .unwrap_or(0);
        let days = days_in_month(year, month);
        let top = overlay_top(picker.index, DATE_PICKER_HEIGHT, panel_height);

        let header = div()
            .h(px(22.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(date_picker_button(
                "property-date-prev",
                "‹",
                cx.listener(|panel, _event: &MouseDownEvent, _window, cx| {
                    panel.shift_month(false, cx);
                    cx.stop_propagation();
                }),
            ))
            .child(
                div()
                    .flex_1()
                    .text_center()
                    .text_size(px(12.0))
                    .text_color(theme::text_color())
                    .child(SharedString::from(format!("{year:04} 年 {month} 月"))),
            )
            .child(date_picker_button(
                "property-date-next",
                "›",
                cx.listener(|panel, _event: &MouseDownEvent, _window, cx| {
                    panel.shift_month(true, cx);
                    cx.stop_propagation();
                }),
            ));

        let mut weekdays = div().h(px(18.0)).flex().flex_row();
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .w(px(DATE_CELL_WIDTH))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .text_color(theme::status_bar_text())
                    .child(label),
            );
        }

        let mut grid = div().flex().flex_col();
        for week in 0..6usize {
            let mut row = div().flex().flex_row();
            for weekday in 0..7usize {
                let cell = week * 7 + weekday;
                let day = cell as i64 - lead as i64 + 1;
                if day < 1 || day > i64::from(days) {
                    // 非本月空白格：不渲染点击（避免点到相邻月份）。
                    row = row.child(div().w(px(DATE_CELL_WIDTH)).h(px(DATE_CELL_HEIGHT)));
                    continue;
                }
                let day = day as u32;
                let is_selected = selected == Some((year, month, day));
                let selector = format!("property-date-day-{day}");
                row = row.child(
                    div()
                        .id(SharedString::from(selector.clone()))
                        .debug_selector(move || selector.clone())
                        .w(px(DATE_CELL_WIDTH))
                        .h(px(DATE_CELL_HEIGHT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_sm()
                        .text_size(px(11.0))
                        .text_color(theme::text_color())
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::sidebar_selected_bg()))
                        .when(is_selected, |this| {
                            this.bg(theme::search_toggle_active())
                                .text_color(theme::search_toggle_active_text())
                        })
                        .child(SharedString::from(day.to_string()))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                                panel.choose_date((year, month, day), cx);
                                cx.stop_propagation();
                            }),
                        ),
                );
            }
            grid = grid.child(row);
        }

        let today = chrono::Local::now().date_naive();
        let today_date = (today.year(), today.month(), today.day());
        let container = div()
            .id("property-date-picker")
            .debug_selector(|| "property-date-picker".to_string())
            .absolute()
            .left(px(ICON_WIDTH + KEY_WIDTH + 12.0))
            .top(px(top))
            .w(px(DATE_PICKER_WIDTH))
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .rounded_md()
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::menu_bg())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_panel, _event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                }),
            )
            .child(header)
            .child(weekdays)
            .child(grid)
            .child(
                div()
                    .id("property-date-today")
                    .debug_selector(|| "property-date-today".to_string())
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .text_size(px(11.0))
                    .text_color(theme::text_color())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::sidebar_selected_bg()))
                    .child(SharedString::from(ui_text::properties_today()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _event: &MouseDownEvent, _window, cx| {
                            panel.choose_date(today_date, cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        container.into_any_element()
    }

    fn render_edit_overlay(&self, edit: &PropertyEdit, cx: &mut Context<Self>) -> AnyElement {
        // 只有 key 用浮层：值编辑是整行字段（`render_value_edit_row`）。
        debug_assert_eq!(edit.field, PropertyField::Key);
        let left = px(ICON_WIDTH + ROW_PAD_X);
        let top = px(ROW_PAD_X + HEADER_HEIGHT + edit.index as f32 * ROW_HEIGHT + 2.0);
        let input = edit.input.clone();
        div()
            .id("property-edit")
            .debug_selector(|| "property-edit".to_string())
            // 属性输入框“吃掉”的按键不再冒泡到编辑器（提交那一刻输入框已释放，
            // 只有面板还活着能拦住冒泡）。
            .on_key_down(cx.listener(Self::swallow_edit_keys))
            .absolute()
            .left(left)
            .top(top)
            .w(px(KEY_WIDTH + ROW_PAD_X))
            .h(px(EDIT_HEIGHT))
            .flex()
            .flex_row()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::input_border())
                    .bg(theme::input_bg())
                    .child(input),
            )
            .into_any_element()
    }
}

impl Render for NotePropertiesPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(source) = self.source(cx) else {
            return div().into_any_element();
        };
        let Some(frontmatter) = frontmatter::parse(&source) else {
            return div().into_any_element();
        };
        let height = if self.collapsed {
            Self::collapsed_height()
        } else {
            panel_height(&frontmatter)
        };
        let mut panel = div()
            .id("note-properties")
            .debug_selector(|| "note-properties".to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .px_2()
            .pt_2()
            .pb_1()
            .border_b(px(1.0))
            .border_color(theme::sidebar_border())
            .bg(theme::window_bg())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|panel, _event: &MouseDownEvent, _window, cx| {
                    // 点面板空白处 = 关掉浮层（行/按钮会 stop_propagation，不会走到这里）。
                    if panel.type_menu.is_some() || panel.date_picker.is_some() {
                        panel.type_menu = None;
                        panel.date_picker = None;
                        cx.notify();
                    }
                    panel.close_context_menu(cx);
                    cx.stop_propagation();
                }),
            )
            .child(self.render_header(frontmatter.properties.len(), cx));
        if !self.collapsed {
            for (index, property) in frontmatter.properties.iter().enumerate() {
                panel = panel.child(self.render_row(index, property, cx));
            }
            panel = panel.child(
                div()
                    .id("properties-add")
                    .debug_selector(|| "properties-add".to_string())
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .rounded_sm()
                    .text_size(px(12.0))
                    .text_color(theme::status_bar_text())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::sidebar_selected_bg()))
                    .child("+")
                    .child(SharedString::from(ui_text::properties_add()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|panel, _event: &MouseDownEvent, window, cx| {
                            panel.add_property(window, cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        // 浮层最后添加：绘制/命中都在行之上；`absolute` 不参与高度计算。
        if !self.collapsed {
            if let Some(index) = self.type_menu {
                panel = panel.child(self.render_type_menu(index, height, cx));
            }
            if let Some(picker) = self.date_picker.as_ref() {
                panel = panel.child(self.render_date_picker(picker, height, cx));
            }
        }
        if let Some(edit) = &self.edit {
            // 值编辑字段由 `render_row` 画在行内；这里只补 key 的浮层与补全下拉。
            if edit.field == PropertyField::Key {
                panel = panel.child(self.render_edit_overlay(edit, cx));
            }
            if let Some(suggestions) = self.render_suggestions(edit, cx) {
                panel = panel.child(suggestions);
            }
        }
        if let Some(menu) = self.render_context_menu(cx) {
            panel = panel.child(menu);
        }
        panel.into_any_element()
    }
}

/// 属性面板的自然高度（像素）：与 `render` 的 `pt/header/rows/add/pb/border` 一致。
///
/// `EditorView` 用它把正文整体下移，面板因此像正文里的一个块一样随滚动移动。
/// 新增的类型菜单 / 日期选择器都是 `absolute` 浮层，**不进入**这个公式。
#[must_use]
pub fn panel_height(frontmatter: &Frontmatter) -> f32 {
    let rows = frontmatter.properties.len() as f32 * ROW_HEIGHT;
    8.0 + HEADER_HEIGHT + rows + 26.0 + 4.0 + 1.0
}

fn type_icon(property_type: PropertyType) -> &'static str {
    match property_type {
        PropertyType::Text => "≡",
        PropertyType::Number => "#",
        PropertyType::Checkbox => "☑",
        PropertyType::Date => "◷",
        PropertyType::List => "☰",
        PropertyType::Tags => "＃",
    }
}

fn type_option_slug(property_type: PropertyType) -> &'static str {
    match property_type {
        PropertyType::Text => "text",
        PropertyType::Number => "number",
        PropertyType::Checkbox => "checkbox",
        PropertyType::Date => "date",
        PropertyType::List => "list",
        PropertyType::Tags => "tags",
    }
}

fn type_option_label(property_type: PropertyType) -> String {
    match property_type {
        PropertyType::Text => ui_text::properties_type_text(),
        PropertyType::Number => ui_text::properties_type_number(),
        PropertyType::Checkbox => ui_text::properties_type_checkbox(),
        PropertyType::Date => ui_text::properties_type_date(),
        PropertyType::List => ui_text::properties_type_list(),
        PropertyType::Tags => ui_text::properties_type_text(),
    }
}

/// 类型转换的规范值（面板「类型菜单」与单元测试共用同一份规则）。
fn canonical_value_for_type(target: PropertyType, current: &str) -> String {
    match target {
        PropertyType::Text => frontmatter::unquote_text(current),
        PropertyType::Number => {
            let value = current.trim();
            if frontmatter::is_number_literal(value) {
                value.to_owned()
            } else {
                "0".to_owned()
            }
        }
        PropertyType::Checkbox => {
            if frontmatter::parse_bool(current) == Some(true) {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        PropertyType::Date => {
            if frontmatter::parse_date(current).is_some() {
                current.trim().to_owned()
            } else {
                today_string()
            }
        }
        PropertyType::List | PropertyType::Tags => match frontmatter::parse_list(current) {
            Some(items) => frontmatter::render_list(&items),
            None => frontmatter::render_list(&split_list_input(current)),
        },
    }
}

/// 面板上显示给用户看的可读文本（不写回；空值显示「没有值」）。
fn display_value(property_type: PropertyType, value: &str) -> String {
    if Frontmatter::is_empty_value(value) {
        return ui_text::properties_no_value();
    }
    let display = match property_type {
        PropertyType::Text => frontmatter::unquote_text(value),
        PropertyType::List | PropertyType::Tags => frontmatter::parse_list(value)
            .map(|items| items.join(", "))
            .unwrap_or_else(|| value.to_owned()),
        _ => value.to_owned(),
    };
    if display.is_empty() {
        ui_text::properties_no_value()
    } else {
        display
    }
}

/// 文本输入框的预填值：Text 去引号、List 去 `[]` 用 `, ` 连接，其余原值。
fn split_list_input(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

fn today_string() -> String {
    chrono::Local::now()
        .date_naive()
        .format("%Y-%m-%d")
        .to_string()
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|date| date.pred_opt())
        .map(|date| date.day())
        .unwrap_or(31)
}

/// 浮层的纵坐标：优先贴在行下方，面板底部放不下时整体上移，但不出面板顶部。
fn overlay_top(index: usize, overlay_height: f32, panel_height: f32) -> f32 {
    let row_top = 8.0 + HEADER_HEIGHT + index as f32 * ROW_HEIGHT;
    let preferred = row_top + ROW_HEIGHT;
    preferred.min((panel_height - overlay_height).max(8.0))
}

fn date_picker_button(
    selector: &'static str,
    label: &'static str,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(selector)
        .debug_selector(move || selector.to_string())
        .w(px(20.0))
        .h(px(20.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .text_size(px(13.0))
        .text_color(theme::text_color())
        .cursor_pointer()
        .hover(|style| style.bg(theme::sidebar_selected_bg()))
        .child(label)
        .on_mouse_down(MouseButton::Left, listener)
        .into_any_element()
}

/// 属性右键菜单的一行。
fn menu_item(
    selector: &'static str,
    label: String,
    danger: bool,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    menu_item_owned(selector.to_owned(), label, danger, listener)
}

/// 同上，selector 动态（类型子菜单 5 项）。
fn menu_item_owned(
    selector: String,
    label: String,
    danger: bool,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let debug = selector.clone();
    div()
        .id(SharedString::from(selector))
        .debug_selector(move || debug.clone())
        .h(px(MENU_ROW_HEIGHT))
        .flex()
        .items_center()
        .px_2()
        .rounded_sm()
        .text_size(px(12.0))
        .text_color(if danger {
            theme::danger_text()
        } else {
            theme::text_color()
        })
        .cursor_pointer()
        .hover(|style| style.bg(theme::sidebar_selected_bg()))
        .child(SharedString::from(label))
        .on_mouse_down(MouseButton::Left, listener)
        .into_any_element()
}

fn menu_separator() -> AnyElement {
    div()
        .h(px(1.0))
        .w_full()
        .bg(theme::sidebar_border())
        .into_any_element()
}

fn unique_key(properties: &[FrontmatterProperty], base: &str) -> String {
    if !properties.iter().any(|property| property.key == base) {
        return base.to_owned();
    }
    for suffix in 2.. {
        let key = format!("{base}_{suffix}");
        if !properties.iter().any(|property| property.key == key) {
            return key;
        }
    }
    unreachable!("unbounded suffix loop")
}
