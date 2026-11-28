# 画布触摸/手写笔输入

> 2026-11-28。实现见 [ADR 0034](../adr/0034-stylus-input-reservation.md)。

## 行为

| 输入 | 画布行为 |
| --- | --- |
| 手写模式 | 状态栏「手写模式：开/关」手动切换；笔进入画布范围自动开启 |
| 鼠标（模式关） | 与之前完全一致 |
| 鼠标（模式开） | 画布内不能落笔；Selection/Hand 仍可选中/平移；画布外鼠标正常 |
| 手写笔 | 按下/移动/抬起合成鼠标，正常绘制；**笔落下期间物理鼠标被屏蔽** |
| 单指触摸 | 从画布矩形内开始，超过 4px 后平移画布；不落笔 |
| 双指触摸 | 以双指中心捏合缩放（0.05–8x）；第二指可跨出画布边界 |
| 手写模式下笔在画布范围内 | 触摸不 pan/zoom（手掌抑制）；画布内鼠标按下/移动也丢弃 |
| 画布外触摸/笔 | 继续按普通鼠标走，侧栏/设置/编辑器不受影响 |
| 触控板 | 原有滚轮/`Ctrl+滚轮`/pinch 路径；画布新增 `.on_pinch` 缩放 |
| 触摸点击 | 暂不选中（后续可补） |

## 代码路径

- `crates/app/src/platform/touch.rs`
  - 跨平台 `TouchInput` + `Gesture` 状态机（单指阈值、双指切换、取消）；
  - Windows 子类化：只接管画布矩形内开始的 `WM_POINTER*` → 笔合成鼠标 /
    触摸入队；触摸用 pointer id 跟踪，避免画布外的触摸半路被截胡；
  - 兼容鼠标过滤：`GetMessageExtraInfo` + 最近 500ms 有 pointer 才过滤；
  - `PEN_NEAR` / `PEN_DETECTED`：笔进入画布自动开启手写模式，并抑制手掌触摸；
  - `HANDWRITING_MODE`：模式开启且笔在画布范围内时，丢弃画布内物理鼠标按键；
  - `InvalidateRect` 唤醒下一帧消费队列。
- `crates/app/src/shell.rs::drain_touch_gestures`
  - 每帧取队列，减去 `Editor::canvas_origin()` 后驱动画布；
  - 画布关闭/让位模态时丢弃。
- `crates/excalidraw/src/ui/editor.rs`
  - `handwriting_mode()` / `set_handwriting_mode()` / `toggle_handwriting_mode()`；
  - `allows_mouse_drawing()`：手写模式下只放行笔（以及 Selection/Hand）；
  - `canvas_origin()`、`canvas_bounds()`、`pinch_zoom()`、画布 `.on_pinch`。
- `crates/excalidraw/src/ui/input.rs`
  - `with_pen_event()` / `is_pen_event()`：平台层合成鼠标事件时标记“这是笔”，
    画布据此区分笔和物理鼠标。
- `crates/app/src/drawing.rs`
  - `DrawingOverlay` 关闭时清空触摸队列，避免回放旧拖动。

## 为什么不用 `EnableMouseInPointer`

该函数会把**物理鼠标**也提升成 `WM_POINTER`，且进程生命周期内只能设置一次、无法
回滚；一旦子类化失败就会把鼠标一起弄坏。触摸/笔本来就发 `WM_POINTER`，子类对
`PT_PEN`/`PT_TOUCH` 返回 0（不调 `DefWindowProc`）即可阻止兼容鼠标提升。

## 已知限制

- 压感/倾斜/橡皮擦/笔按钮未实现；自由笔仍是速度模拟。
- 触摸只驱动画布；侧栏/编辑器/工具栏的触摸交互未做。
- 触摸点击不选中；双指平移未做。
- 手写模式下鼠标在画布内不能落笔；需要鼠标编辑时先手动关掉模式。
- 自动模式在笔离开画布后保持开启；手动关闭后，笔未离开画布前不会再次自动开启。
- Windows 子类化必须真机验证；Linux headless 只覆盖手势数学、画布缩放与手写模式状态机。

## 验证

- `platform::touch` 单测 4：阈值、双指切换、松手不跳变、取消。
- `gpui-excalidraw` 单测 31：`canvas_origin_is_exposed_for_touch_mapping`、
  `canvas_bounds_are_exposed_for_touch_hit_testing`、`pinch_zoom_keeps_anchor_and_clamps`、
  `handwriting_mode_blocks_mouse_drawing_but_allows_pen_and_pan_tools`、
  `pen_event_scope_is_nested_and_restored`。
- `headless_excalidraw` 33 / `headless_note_embed` 5 / `headless_ui` 9 全绿。
- Windows 交叉编译：`cargo check --target x86_64-pc-windows-gnu -p menghunote-app --no-default-features` 通过。
- **真机待验**：Windows 平板的笔/触摸、150% DPI、触摸板点击不误伤。
