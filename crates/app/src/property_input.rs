//! 属性面板的行内输入框模块（所有属性类型共用）。
//!
//! 为什么要单独包一层：[`RenameInput`] 已经具备单行编辑、IME、选区、`Ctrl+A/C/X/V`
//! 与 Enter/Esc 语义；属性面板需要的额外语义只有一条——**失焦即提交**。如果让
//! 每种属性类型各自监听焦点，会出现「文本提交了、列表没提交」这类不一致，所以
//! 统一收敛到 [`PropertyInput`]：
//!
//! - `Enter`（[`RenameEvent::Commit`]）→ [`PropertyInputEvent::Commit`]；
//! - `Esc`（[`RenameEvent::Cancel`]）→ [`PropertyInputEvent::Cancel`]；
//! - 焦点离开输入框（[`Window::on_focus_out`]）→ **立即**发哪个 `Commit`，不需要
//!   用户按 Enter；
//! - 一旦提交/取消就置 `closed`，同一只输入框不会再发第二次（Enter 与随后的
//!   失焦不会重复写库）。

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, EventEmitter, Focusable as _, IntoElement, Render, Subscription, Window,
};

use crate::sidebar_rename::{RenameEvent, RenameInput};

/// 属性输入框对面板的事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyInputEvent {
    /// 提交当前文本（Enter / 失焦 / `RenameEvent::Blank` 都归一到这里）。
    ///
    /// 面板负责按字段与属性类型校验/规范化（空 key 拒绝、Number 非数字放弃等）。
    Commit(String),
    /// 用户按 `Esc` 取消：面板丢弃输入，不写库。
    Cancel,
    /// 输入文本变了（每次键入/删除/粘贴）。面板据此重绘补全下拉；不写库。
    Changed,
}

/// 「失焦即保存」的单行输入框；key 与 value 共用同一套。
pub struct PropertyInput {
    /// 真正的输入法/选区/键盘实现（复用侧栏重命名，不复制第二套 IME）。
    input: Entity<RenameInput>,
    /// 最近一次文本快照：`Changed` 时更新，`Commit` 时作为载荷来源。
    ///
    /// 不直接写库的原因：`Changed` 每个按键都发，属性面板只能在一段输入结束后
    /// 写一次（一条撤销组），否则每敲一个字都会重写整段 frontmatter。
    cached: String,
    /// 已经发过 Commit/Cancel：失焦回调不再重复发。
    closed: bool,
    /// 转发 RenameInput 的 Commit/Cancel/Changed；必须活着，否则事件到不了面板。
    _events: Subscription,
    /// 失焦监听（`focus()` 时才注册：先有 Window 才能挂窗口级焦点监听）。
    focus_out: Option<Subscription>,
}

impl PropertyInput {
    /// 用 `initial` 建输入框并**全选**（点击属性即替换，Obsidian 行为）。
    pub fn new(initial: &str, cx: &mut Context<Self>) -> Self {
        // 无框输入：外框由属性面板的整行字段提供（避免固定宽度的大盒子 + 框中框）。
        let input = cx.new(|cx| RenameInput::new_cell_selected_frameless(initial, cx));
        let events = cx.subscribe(
            &input,
            |this: &mut Self, _input, event: &RenameEvent, cx| {
                this.on_rename_event(event, cx);
            },
        );
        Self {
            input,
            cached: initial.to_owned(),
            closed: false,
            _events: events,
            focus_out: None,
        }
    }

    /// 把焦点给输入框；首次聚焦时挂上失焦监听。
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus_out.is_none() {
            let handle = self.input.read(cx).focus_handle(cx);
            let weak = cx.weak_entity();
            let subscription = window.on_focus_out(&handle, cx, move |_event, _window, cx| {
                // 实体已释放（面板切到别的属性/关闭输入）时什么都不做。
                if let Some(this) = weak.upgrade() {
                    this.update(cx, |input, cx| input.commit_from_blur(cx));
                }
            });
            self.focus_out = Some(subscription);
        }
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    /// 最近一次提交/变更后的文本（面板在“先保存旧输入”时读取）。
    pub fn text(&self, _cx: &App) -> String {
        self.cached.clone()
    }

    /// 直接从输入框取当前文本（比缓存更实时；不含尚未上屏的 IME preedit）。
    pub fn take_text(&self, cx: &App) -> String {
        self.input.read(cx).text().to_owned()
    }

    fn on_rename_event(&mut self, event: &RenameEvent, cx: &mut Context<Self>) {
        match event {
            RenameEvent::Changed => {
                // 只更新缓存，不写库：每次按键都重写 frontmatter 会产生一串撤销组。
                self.cached = self.input.read(cx).text().to_owned();
                cx.emit(PropertyInputEvent::Changed);
            }
            RenameEvent::Commit(text) => self.commit(text.clone(), cx),
            // Cell 模式下 RenameInput 不会发 Blank；保留兜底：空文本按 Commit 走，
            // 由面板决定拒绝（比如空 key）还是写入空值（列表 → `[]`）。
            RenameEvent::Blank => {
                let text = self.input.read(cx).text().to_owned();
                self.commit(text, cx);
            }
            RenameEvent::Cancel => self.cancel(cx),
            // 点输入框外面由 `on_focus_out` 统一提交；候选下拉等弹层也在
            // 输入框外面，这里不能抢跑（否则选候选项会先提交一次半截文本）。
            RenameEvent::Blur => {}
            // 属性输入框不支持跳格；Tab 按 Enter 语义提交，行为可预期。
            RenameEvent::Advance { text, .. } => self.commit(text.clone(), cx),
        }
    }

    fn commit(&mut self, text: String, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.cached = text.clone();
        cx.emit(PropertyInputEvent::Commit(text));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        self.closed = true;
        cx.emit(PropertyInputEvent::Cancel);
    }

    /// 失焦回调：立即提交当前文本（不要求 Enter）。
    fn commit_from_blur(&mut self, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        let text = self.input.read(cx).text().to_owned();
        self.commit(text, cx);
    }
}

impl EventEmitter<PropertyInputEvent> for PropertyInput {}

impl Render for PropertyInput {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.input.clone()
    }
}
