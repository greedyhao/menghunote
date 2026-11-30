# ADR 0038：编辑器滚动上界（末尾停到中线）与右侧滚动条

- 日期：2026-11-30
- 状态：**已实现，Linux headless 通过；Windows / 平板真机观感待用户验收**
  （按 AGENTS.md §3，本轮提交用 `wip:` 前缀）
- 关联：[ADR 0035](0035-touch-first-input.md)（触摸拖动 = 滚动）、
  [ADR 0037](0037-tablet-and-stylus.md)（平板布局/触控尺寸）

## 背景

用户在平板上使用「笔记属性」展开的笔记时给出一张截图和三条反馈：

1. 属性展开后，笔记**最后一行显示不完整**，画面应该能继续往下滚；
2. 笔记长度超过画面一半时，应该允许把笔记拖动到**末尾停在画面中间**；
3. 右侧缺少**滚动条**。

源码核查：`EditorElement::prepaint` 绘制正文时从 `theme::PAD_Y` 开始，
但 `LayoutFrame::content_height` 只是行高之和；旧滚动上界是
`content_height - viewport_height`。因此滚到旧上界时，最后一行的底部落在
`视口底边 + PAD_Y` 处，必然被裁掉 8px。属性面板的高度虽然已经加进
`content_height`（`properties_inset`），但没有改变这个裁切结论。

「末尾停到中线」与「超过半屏才可拖」其实是同一条几何关系：
屏幕坐标下最后一行底部 = `PAD_Y + content_height - scroll`；令它等于
`viewport / 2`，得到 `scroll = extent - viewport / 2`。内容不足半个视口时
上界自然为 0。

## 决策

### 1. 滚动上界：末尾可以停在视口中线

`crates/app/src/editor/layout.rs` 新增三个纯函数（唯一滚动策略）：

| 函数 | 语义 |
| --- | --- |
| `scroll_extent(content_height)` | 顶部留白 + 正文高度（属性面板已包含在 `content_height` 内） |
| `scroll_ceiling(extent, viewport)` | `max(0, extent - viewport / 2)`：末尾停在中线 |
| `clamp_scroll_past_end(scroll, extent, viewport)` | `[0, ceiling]` 夹取，非有限值回顶部 |

`EditorView::clamp_scroll`、`max_scroll_y` 与 `EditorElement::prepaint` 的
可见行计算全部改用它；滚轮、触摸拖动、滚动条拖动、键盘翻页、`ensure_caret_visible`
共享同一上界。

这样同时解决两件事：滚到底时最后一行完整可见；正文超过半个视口后继续
向下拖动时，末尾可以停在画面中间。内容不足半个视口时不产生任何可拖动余量。

### 2. 右侧滚动条

- 轨道视觉宽 8px，右侧留 2px；鼠标命中区 20px（正文 `PAD_X = 14`，最多
  侵入文字右侧 6px），上下各留 4px。
- 只有 `max_scroll > 0` 时渲染；普通笔记转写（只读子视图）不渲染，避免
  debug selector 重名与小尺寸嵌入块里的拥挤。
- 滑块高度按**虚拟内容高度**（`viewport + max_scroll`）计算，最小 28px：
  正文比视口短但超过半屏时，滑块仍短于轨道，拖得动。
- 交互：点轨道空白 → 让滑块中心跳到指针并进入拖动；拖滑块 → 按指针
  **相对位移**换算滚动量（指针按在滑块哪个位置都跟手，拖出轨道也继续）。
- 命中与拖动由 `EditorElement` 的窗口级鼠标监听统一处理，滚动条本身不注册
  元素级监听；按下滚动条时 `stop_propagation`，不落 caret、不清链接提示。
- 视觉：半透明轨道 + 滑块；拖动时滑块加深，悬停略微加深；右侧边缘使用
  `CursorStyle::ResizeUpDown`。不新增主题 token（复用 `status_bar_text` 透明度），
  不引入 `gpui-component` 滚动条（它绑定 `ScrollHandle`，与本编辑器的手工
  `scroll_y` 模型不同源）。

## 验证

- 单元测试：`editor::layout::tests::scroll_ceiling_lets_the_note_end_reach_the_vertical_middle`
  （上界推导、非法值、短内容、旧/新上界对比）。
- headless 集成（真实 `AppShell` + 临时 vault，`crates/app/tests/headless_properties.rs`）：
  - `expanded_properties_let_the_last_line_reach_the_vertical_middle`：
    属性面板展开、长正文，断言 `ceiling = extent - viewport / 2`，滚到底后
    内容底部停在视口中线（±1px）。
  - `long_note_shows_a_draggable_scrollbar`：轨道/滑块同宽且滑块在轨道内；
    拖动滑块 120px 后滚动量增加；拖滚动条不改 caret；点轨道顶部跳回上方。
  - `short_note_has_no_scrollbar_and_cannot_be_dragged`：不足半屏的笔记不
    渲染滚动条、`max_scroll_y == 0`、`scroll_by` 不产生空白滚动。
- **Linux X11 真窗口补验（Xvfb :99 + XTest 合成鼠标，2026-11-30）**：
  用临时 vault（frontmatter 三行 + 80 行长正文）打开 `--no-default-features` 的
  `menghunote-app`，滚轮滚到底后最后一行完整可见、正文末尾停在视口中间附近，
  右侧滚动条滑块跟到轨道底部；在滑块上按下并拖到上方，正文随之回到顶部，
  且没有产生文本选区。截图仅作本地核验，未入库（AGENTS.md §3.1）。
- `cargo test -p menghunote-app --lib`：798 passed。
- `headless_properties` 全量 22 passed；`headless_touch` 11 passed
  （触摸拖动仍走原有的逐像素滚动，没有被滚动条监听抢走）；
  `headless_theme` / `headless_images` / `headless_links` / `headless_tables` 全绿。
- **未验**：Windows / 荣耀平板上的真实观感（滚动条宽度、拖动跟手程度、
  深色主题对比度、触摸拖动滑块的体验）。因此本轮仍用 `wip:` 提交。

## 后果与风险

- 长笔记滚到底会多出约半个视口的空白（这正是“末尾停到中线”的代价）；
  短于半个视口的笔记完全不受影响。
- 20px 命中区会在最右侧 6px 覆盖正文行尾；如果将来有按钮/链接贴到
  `PAD_X` 以内，需要改为只命中 8px 轨道或给按钮留出命中排除。
- 触摸 pan 仍由 GPUI 手势识别器转成 `ScrollEvent`（ADR 0035），
  触摸**拖动滚动条滑块**不会进入鼠标拖动路径，而是滚动正文；
  目前接受这一限制，桌面鼠标/触控板路径完整可用。
- 滚动条视觉轨道在属性面板右边界之外（面板右边 = 视口 - 14px，轨道从
  视口 - 10px 开始），但 20px 命中区会伸进面板右侧 6px；若以后面板把按钮
  贴到最右边，需要重新核对命中优先级/z 序。

## 折叠侧栏后滚动条移位（2026-12-01 用户复验）

**现象**：宽屏手动折叠左侧栏的瞬间，右侧滚动条停在正文区中间（截图里正文
已铺满整个窗口，滚动条却在旧位置），过一会儿/再次交互才跳回右边缘。

**根因**：滚动条用 `left(viewport_width - 10)` 绝对定位，而 `viewport_width`
来自上一帧 `EditorElement::prepaint` 的 `bounds`。折叠侧栏后正文区在同一帧里
变宽：`render` 先按**旧宽度**算出 `left`，随后 `prepaint` 才更新宽度——于是
这一帧滚动条停在 `旧右边缘 - 侧栏宽度`。之后没有无关重绘，它就一直错着
（用户截图即为该状态）。

**修复**：滚动条右边缘改用 `right(px(2.0))` 锚定。GPUI 的绝对定位在同一帧
布局里按**当前父容器宽度**解析 `right`，不依赖上一帧 `viewport`；水平位置与
宽度变化同帧生效。垂直的 `top`/轨道高度仍读上一帧视口高度（侧栏折叠不改
高度，暂不引入额外状态）。

**回归**（`crates/app/tests/headless_properties.rs`）：

- `collapsing_the_sidebar_keeps_the_scrollbar_on_the_right_edge`：
  长笔记 + 点 `compact-sidebar-toggle`，**只取 click 产生的那一帧**
  （不额外 `force_frame`），断言滚动条右边缘 = 正文区右边缘 - 2px；再点恢复，
  恢复后的第一帧同样对齐。用旧 `left` 实现复验会失败
  （scrollbar x=1690 vs 期望 1910）。
- `resizing_the_window_keeps_the_scrollbar_on_the_right_edge`：
  `simulate_resize` 改变窗口宽度后取第一帧，覆盖同一类“用上一帧宽度定位”
  的回归；旧实现复验同样失败。

真窗口补验（Xvfb :100 + XTest，2026-12-01）：1024×768 窗口折叠侧栏后截图，
滚动条贴住正文区右边缘；再点恢复仍对齐。真机观感仍待用户验收。
