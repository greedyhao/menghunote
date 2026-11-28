# ADR 0034：手写笔/触摸输入仲裁（压感后置）

- 日期：2026-11-28
- 状态：已决（指针仲裁 + 手写模式已实现；压感/倾斜/橡皮擦后置）
- 关联：[ADR 0025](0025-excalidraw-canvas-notes.md)、[`docs/notes/excalidraw.md`](../notes/excalidraw.md)、[`docs/notes/canvas-touch-input.md`](../notes/canvas-touch-input.md)

## 背景

画布（vendored Excalidraw）只接收 GPUI 的鼠标事件：位置、按键、修饰键。
GPUI 的 Windows 后端只处理 `WM_MOUSE*`，不处理 `WM_POINTER*`；Windows 默认会把
触摸/笔的 pointer 消息经 `DefWindowProc` 提升成兼容鼠标。结果：

- 触摸拖动会落笔，无法平移画布；
- 双指捏合无法缩放；
- 笔和触摸的兼容鼠标混在一起，无法按输入类型仲裁。

用户要求：**手写笔输入时屏蔽鼠标**，让触摸可以拖动/缩放画布，优化移动设备体验。
压感/倾斜/橡皮擦仍后置。

## 决策

1. **app 平台层窗口子类化**（`crates/app/src/platform/touch.rs`，仅
   `cfg(windows)`）：
   - 保存原 `WndProc`，拦截 `WM_POINTERDOWN/UPDATE/UP`；
   - `GetPointerType` 区分 `PT_PEN` / `PT_TOUCH`；其它 pointer 类型（触控板等）
     原样交回原 `WndProc`；
   - **只接管画布矩形内开始的** `PT_PEN`/`PT_TOUCH`（`Editor::canvas_bounds` 每帧
     由 `AppShell` 同步）；画布外继续交回原 `WndProc`，侧栏/设置/编辑器仍按普通
     鼠标工作；画布内的笔/触摸返回 `0`，**不调用 `DefWindowProc`**，从源头阻止
     兼容鼠标提升；
   - 画布内的触摸用 pointer id 跟踪：第一指必须在画布内，第二指可跨边界；
     从画布外开始的触摸不会半路被画布截胡；
   - 额外用 `GetMessageExtraInfo`（`0xFF515700` 段）过滤仍可能出现的兼容鼠标，
     且只在最近 500ms 真有触摸/笔 pointer 时过滤，避免误伤触控板点击。
2. **笔 → 合成鼠标**：`PT_PEN` 的 down/update/up 直接调用原 `WndProc` 的
   `WM_LBUTTONDOWN/MOUSEMOVE/LBUTTONUP`，复用画布现有鼠标绘制路径；坐标用
   client **物理**像素（GPUI 的 Windows 入口会再转逻辑，避免 150% DPI 偏移）。
   笔落下期间物理鼠标消息被丢弃；`WM_POINTERDOWN` 的隐式 pointer capture 保证
   移出窗口仍能收到 up，**不额外 SetCapture**（鼠标捕捉可能触发
   `WM_POINTERCAPTURECHANGED` 打断笔）。抬起/取消捕捉时补 mouse-up。
3. **触摸 → 跨平台手势队列**：
   - 单指超过 4px 阈值后开始平移（`PanStart/Move/End`）；
   - 双指按距离比产生 `Pinch { center, factor }`；
   - 双指结束后直到全部抬起都不再启动单指平移，避免松手跳变；
   - `AppShell::render` 每帧消费队列，减去画布原点后直接调用
     `Editor::start_pan` / `on_canvas_mouse_move` / `on_canvas_mouse_up` /
     `pinch_zoom`；触摸**不落笔**。
4. **画布**：新增 `Editor::canvas_origin()` 与 `pinch_zoom(x, y, factor)`
   （以局部坐标为中心、0.05–8x），并给画布区域挂 `.on_pinch`，触控板 pinch
   也走同一套缩放。
5. **兼容性**：不涉及 schema / relay / wire；非 Windows 平台
   `install`/`drain`/`set_handwriting_mode` 为空操作，headless 测试不受影响。

## 手写模式（2026-11-28 增补）

手写时手掌/手腕在抬笔、落笔瞬间容易误触。新增**手写模式**：

- **手动**：画布状态栏显示「手写模式：开/关」，点击切换；状态保存在画布
  `Editor`，关闭画布即复位。
- **自动**：笔进入画布范围（hover 或落下）时 `PEN_NEAR` 置位并产生一次性
  `PEN_DETECTED` 信号；`AppShell::render` 消费后自动开启。平台层在检测到笔的
  同一刻先进入保护，避免自动模式下一帧才生效的间隙。
- **落笔仲裁**：
  - 笔合成鼠标事件由 `gpui_excalidraw::ui::input::with_pen_event` 标记；
    画布 `allows_mouse_drawing()` 只放行笔（以及不产生线条的 Selection/Hand）。
  - 手写模式 + 笔在画布范围内时，平台层丢弃画布内的物理鼠标按下/移动和触摸；
    画布外（侧栏/状态栏/设置）仍可用鼠标。鼠标抬起放行，避免卡键。
  - 触摸在笔落下时始终忽略；笔在画布范围内时也不 pan/zoom（手掌抑制）。
  - 手动关闭后，笔未离开画布前不会再次自动开启；笔离开再进入会重新自动开启。
- **不落笔**：触摸永远不产生画线；鼠标在非 Selection/Hand 工具下被画布拒绝；
  笔仍按当前工具绘制/选择/平移。

## 后果

- 触摸拖动平移、双指捏合缩放；手写笔落下时物理鼠标被屏蔽，笔仍可绘制。
- 手写模式开启后鼠标/触摸不能落笔；笔在画布范围内时触摸也不会 pan/zoom，
  抬笔/落笔瞬间的手掌接触被抑制。
- 触摸不再产生兼容鼠标，因此不会误画/误点；触摸点击画布暂不选中（后续可补）。
- 压感、倾斜、橡皮擦、笔按钮仍未实现；`simulate_pressure` 仍是速度模拟。
- Windows 子类化是平台适配，**必须真机验证**；Linux headless 只覆盖手势数学与
  画布缩放，不覆盖 Win32 消息路径。
- 触摸只驱动画布覆盖层；侧栏/编辑器/工具栏仍以鼠标/笔为主，移动端完整交互后置。

## 不在本轮

- 压力曲线、倾斜、笔刷预设、橡皮擦手势；
- 触摸点击选中/长按菜单/双指平移；
- 任何“看起来像压感”的 UI 暗示。
