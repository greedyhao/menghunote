# 触摸输入与移动端布局

> 2026-11-29。设计决策见 [ADR 0035](../adr/0035-touch-first-input.md)；画布笔/触摸仲裁见
> [`canvas-touch-input.md`](./canvas-touch-input.md)（ADR 0034）。

## 行为

| 输入 | 界面（侧栏/按钮/编辑器/菜单） | 画布矩形内 |
| --- | --- | --- |
| 轻触 | 合成鼠标按下+抬起：点行打开笔记、点按钮、点复选框/链接、落 caret、双击选词 | 合成左键点击：选中/落笔 |
| 单指拖动 | 逐像素滚动（含松手惯性），不落 caret、不改选区 | 平移画布 |
| 双指轻触（<8px、<900ms） | **弹右键菜单**（两指中点；与长按同一条派发路径） | 捏合缩放（0.05–8×），不弹菜单 |
| 双指拖动 / 按住超时 / 三指 | 取消本次触摸（不滚动、不弹菜单） | 捏合缩放 |
| 长按（≥500ms） | 弹该位置的右键菜单（侧栏行/正文） | 无 |
| 手写笔 | 合成鼠标（按下/移动/抬起） | 绘制；笔落下期间物理鼠标被屏蔽 |
| 物理鼠标 | **完全不变**（`WM_MOUSE*` 原生路径） | 同左 |
| 键盘 / IME | **完全不变**（`WM_KEY*` / `WM_IME_*`） | 同左 |
| 触控板 | 原有滚轮/`Ctrl+滚轮`/pinch 路径 | pinch 缩放 |

紧凑布局（窗口窄于 **720 逻辑像素**）：

- 图标栏 + 侧栏收进**左侧抽屉**，正文占满宽度；
- 标题栏左侧出现「☰」（36×36），轻触/点击展开抽屉；点抽屉外任意处收起；
- 从抽屉里点开一篇笔记 → 抽屉自动收起；点目录只折叠，不收起；
- 没有打开笔记时，空态页面顶部同样有「☰」；
- 宽窗口（桌面默认 1024）行为与之前逐字节一致。

## 代码路径

- `crates/app/src/platform/touch.rs`
  - 跨平台 `TouchRouter`：一个多指序列只归一个通道（画布 / GPUI / 作废）；
  - 跨平台 `Gesture`：画布平移/捏合数学（ADR 0034，保留）；
  - `TouchMode` + `MENGHUNOTE_TOUCH`：`pointer`（默认）/ `dmanip` / `off`；
  - Windows 子类化：`WM_POINTER` → 画布手势或 `gpui::TouchEvent` 队列；
    安装时用 COM `IDirectManipulationManager::Deactivate` 停用 gpui 自带的
    DirectManipulation（否则触摸被它整体截走，且滚动坐标取鼠标位置）；
  - 画布轻触合成左键（不标记为笔）。
- `crates/app/src/shell.rs`
  - `pump_touch_input`：每帧取队列 → **`window.defer`** 里分发
    （`render` 期间 AppShell 正被 lease，直接分发会 double-lease panic）；
  - 长按监听挂在根上的 1×1 `canvas`（`Window::on_mouse_event` 只能在 paint 期间
    注册）→ 记 `pending_long_press` → 下一帧合成右键按下；
  - 紧凑布局：`COMPACT_BREAKPOINT` / `compact_sidebar_open` / `compact_sidebar_button`。
- `crates/app/tests/headless_touch.rs`：9 个集成用例（见「验证」）。

## 为什么停用 DirectManipulation

`gpui-pre-windows` 创建窗口时调用 `IDirectManipulationManager::Activate(hwnd)`。
之后：

1. 触摸输入被 DManip 截走，`WM_POINTER` 不会到窗口子类 → ADR 0034 的画布触摸在
   真机上从未生效（当时标"真机待验"）；
2. DManip 的事件坐标取 `GetCursorPos()`（鼠标光标），触摸屏上会滚错元素；
3. 长按/双击/惯性由 DManip 自己决定，应用层拿不到统一语义。

停用后触摸回到 `WM_POINTER`，我们把触点原样喂给 gpui 核心的跨平台识别器，
tap/pan/long-press/惯性全部由它统一实现（与 iOS/Android 同一套手感模型）。

停用失败的降级：不喂 `TouchEvent`（避免和 DManip 双滚动），只保留笔/画布路径，
并打印明确警告；`MENGHUNOTE_TOUCH=dmanip` 可显式走旧路径。

## 已踩的坑

1. **`window.on_mouse_event` 只能在 paint 阶段调用**（`debug_assert_paint`）：
   放在 `Render::render` 里会在测试直接 panic，放在 `on_children_prepainted`
   （prepaint）里也不行——必须挂在一个 `canvas` 元素的 paint 闭包里。
2. **不能在 render 里分发事件**：render 期间 `AppShell` 被 lease，事件命中的
   `cx.listener` 会再 update 同一个实体 → `double_lease_panic`。统一 `window.defer`。
3. **测试里 `run_until_parked` 不重绘**：断言 `debug_bounds` 前要先画一帧
   （`window.refresh()` + `window.draw(cx)`）。
4. 菜单用的 selector 是 `menu-item-<下标>`；`context-menu-overlay` 只有 `.id`，
   **不是** `debug_selector`，查不到。

## 已知限制

- **双指滚动**未做：界面上的第二指会作废本次触摸（不滚动）。
- **文本拖选**未做：拖动 = 滚动；移动端选区手柄需要 `TouchDrag` 认领，后置。
- **捏合缩放**只在画布内：GPUI 识别器的 pinch 尚未实现，界面缩放（字号/整体）未做。
- 压感/倾斜/橡皮擦/笔按钮仍后置（ADR 0034）。
- 紧凑布局只处理主界面（`AppShell`）：`AppRoot` 的设置页/向导仍是固定宽度单列，
  窄屏下会横向吃紧（后续单独收口）。
- **Android 原生后端不存在**：本模块只是让"触摸输入"这一层平台无关；真正上安卓还
  需要 GPUI 平台后端（`MotionEvent` → `PlatformInput::Touch`）、存储根目录、软键盘 IME
  与 Gradle/cargo-ndk 壳工程，见 ADR 0035 文末。

## 验证

```bash
cargo test -p menghunote-app --test headless_touch   # 9 passed
cargo test -p menghunote-app --lib platform::touch   # 单测 19
cargo check --target x86_64-pc-windows-gnu -p menghunote-app --no-default-features
```

headless 用例（喂的是与平台层同形的 `TouchEvent`）：

1. 轻触侧栏行打开笔记；
2. 轻触正文落 caret；
3. 向上拖动正文向下滚动，且不动 caret；
4. 向下拖动滚回；
5. 长按侧栏行弹右键菜单；抬手不关菜单；
6. 双指轻触（平台层右键请求）弹右键菜单；
7. 短按不弹菜单、按点击处理；
8. 鼠标点击仍打开笔记、不弹菜单；
9. 触摸落 caret 后键盘输入仍写进正文；
10. 窄窗口（420×860）：图标栏/侧栏收起 → 轻触「☰」展开抽屉 → 点抽屉外收起。

**Windows 真机待验**：拖动跟手程度与惯性、长按菜单位置、150% DPI、笔与手掌抑制、
`MENGHUNOTE_TOUCH` 三档各跑一次、紧凑布局在平板竖屏下的观感。
