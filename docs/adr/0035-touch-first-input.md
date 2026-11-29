# ADR 0035：触摸优先输入（移动端适配）

- 日期：2026-11-29
- 状态：已决（触摸通道 + 长按菜单 + 窄屏紧凑布局已实现；压感、Android 原生后端后置）
- 关联：[ADR 0034](0034-stylus-input-reservation.md)（画布笔/触摸仲裁）、
  [`docs/notes/touch-input.md`](../notes/touch-input.md)、
  [`docs/notes/canvas-touch-input.md`](../notes/canvas-touch-input.md)

## 背景

用户要求「适配移动端，特别是安卓」，并明确范围：**主要是触摸输入**——触摸可以直接
拖动；有外接键盘鼠标时，键盘鼠标走原有正常逻辑。

两条硬事实决定了本 ADR 的形状：

1. **GPUI 没有 Android 后端**。`gpui-pre 0.3.14` 只提供 Windows / macOS /
   Linux(X11/Wayland) 平台实现；本机也没有 Android SDK/NDK。因此"原生安卓移植"
   不是一次切片能交付的东西（见文末「Android 落地路径」）。
2. **触摸输入本身是跨平台的**。`gpui-pre` 核心自带一套跨平台触摸识别器
   （`gestures.rs`）：轻触合成鼠标按下/抬起、拖动产生**像素级** `ScrollEvent`
   （含松手惯性）、长按产生 `LongPressEvent`、`TouchDrag` 供元素认领。它消费的
   输入是 `PlatformInput::Touch(TouchEvent)`——**任何平台后端只要喂这个事件，
   应用层就自动获得移动端交互**。

所以本 ADR 把"移动端适配"拆成两件事：**先做可跨平台复用、可自动化验证的触摸
输入通道**（本 ADR），再谈平台后端与窄屏布局（后置）。

## 现状（Windows，实测 + 源码核对）

| 事实 | 影响 |
| --- | --- |
| `gpui-pre-windows` 创建窗口时 `IDirectManipulationManager::Activate(hwnd)` | 触摸输入被 DManip 整体截走，`WM_POINTER` 到不了窗口子类；ADR 0034 的画布触摸在真机上**从未真正生效**（当时标"真机待验"） |
| DManip 产出的 `ScrollEvent.position` 取 `GetCursorPos()`（鼠标光标） | 触摸拖动会滚**鼠标所在**的元素，不是手指下的元素 |
| DManip 只做 pan/pinch，不做 tap 之外的语义 | 长按、双击、惯性都由它自己决定，应用层无法统一 |
| GPUI 核心的触摸识别器已实现 tap/pan/long-press/惯性 | 只要把 `TouchEvent` 喂进去，全部交互自动成立 |

## 决策

### 1. 平台层：自己接 `WM_POINTER`，停用 DirectManipulation

`crates/app/src/platform/touch.rs`（仅 `cfg(windows)`）在窗口子类化后，用 COM
`IDirectManipulationManager::Deactivate(hwnd)` 让窗口退出 DManip 输入接管，然后
自己把 `WM_POINTER` 转成 `gpui::TouchEvent`：

- `PT_TOUCH` → `TouchEvent { id, phase, position, predicted_position: None, force: None }`；
- `PT_PEN` → 仍合成鼠标（画布绘制路径不变，见 ADR 0034）；
- 其它 pointer 类型（触控板）原样交回原 `WndProc`。

停用 DManip 需要 `windows` crate 的 COM 接口；它是 `gpui-pre-windows` 已用的
**同一版本、同一组 feature**，不新增版本解算。

### 2. 触点归属：一个多指序列只归一个通道

新增跨平台纯状态机 `TouchRouter`（Linux 可单测）：

- 第一指落在**画布矩形内** → 整串触点归画布（平移/捏合/轻触落笔）；
- 第一指落在**其它界面** → 整串触点喂 GPUI 识别器；
- 界面上的**第二指** → 给第一指补 `Cancelled`（否则会先滚一下再弹菜单），整串进入
  "双指轻触"观察：**两指都不拖动、900ms 内全部抬起 → 在两指中点弹右键菜单**
  （`Routed::ContextMenu`）；拖动超过 8px、第三指落下、或按住超过 900ms 都不弹
  （第二指落下前第一指已经拖动过的也不算）；
- 笔落下 / 系统取消 → 给在途的 GPUI 触摸补 `Cancelled`（手掌抑制）。

双指轻触**不直接发 Win32 消息**：平台层把 `(x, y)` 放进跨平台的右键队列
（`request_context_menu`），`AppShell` 在 `window.defer` 里合成一次右键按下，
与长按共用同一条派发路径（元素级的 `on_mouse_down(Right, …)` 全部复用）。
画布内的两指仍是捏合，不参与右键判定。

"画布矩形"仍由 `AppShell::render` 每帧同步（`set_canvas_rect`），与 ADR 0034 一致。

### 3. 应用层：只做两件事

`AppShell::render` 每帧：

1. `pump_touch_input`：把平台队列里的 `TouchEvent` 原样 `window.dispatch_event`；
2. 长按 → 右键：`LongPressEvent` 监听只记位置（`pending_long_press`），下一帧合成
   一次**右键按下**，复用既有 `on_mouse_down(MouseButton::Right, …)`（侧栏行、
   编辑器正文…），菜单的几何/守卫/失焦关闭逻辑一行都不用改。

**关键约束（踩过）**：这两步都**不能在 `render` 里直接分发**——render 期间
`AppShell` 正被 lease 着，事件命中的 `cx.listener` 会再 `update` 同一实体 →
gpui double-lease panic。统一走 `window.defer(cx, …)`，回调在帧结束后跑。

### 4. 画布：保留自己的手势，补轻触

画布仍走 ADR 0034 的 `Gesture`（单指平移、双指捏合），因为 GPUI 识别器的 pan 会变成
`ScrollEvent`，而画布的 `on_scroll` 是**缩放**语义（滚轮 = 缩放），两者不能混。

新增：画布上的**轻触**（按下→抬起之间没有平移、没有第二指）合成一次左键按下 +
抬起，于是"点一下画布"= 选中/落笔，不再无响应。合成点击**不**标记为笔
（`with_pen_event` 只在笔路径使用），手写模式下仍受鼠标屏蔽保护。

### 5. 鼠标 / 键盘不受影响

物理鼠标仍走 `WM_MOUSE*`（GPUI 原生路径），键盘/IME 仍走 `WM_KEY*`/`WM_IME_*`。
本模块只处理 `PT_TOUCH`/`PT_PEN` 的 pointer 消息，且对物理鼠标消息的过滤条件与
ADR 0034 完全一致（只在最近 500ms 真有 pointer 时过滤兼容鼠标）。

### 6. 窄屏紧凑布局（移动端可用性的前置条件）

触摸通道解决"能不能点/能不能拖"，但手机竖屏（360–430dp）下侧栏 220px + 图标栏
44px 会把正文压到不足 100px，所以同批做**断点式紧凑布局**：

- 窗口宽度 < `COMPACT_BREAKPOINT (720)`：图标栏 + 侧栏收进**左侧抽屉**，正文独占宽度；
- 标题栏左侧出现「☰」(`compact-sidebar-toggle`)，展开抽屉；抽屉外遮罩点击即收起；
- 从抽屉里点开笔记 → 抽屉自动收起（`open_entry` 里判断 note）；
- 没有打开笔记时，空态页面顶部也有「☰」，否则抽屉打不开；
- 宽窗口（桌面默认 1024）渲染路径**逐字节不变**（同一个 `content` 分支的 else 侧），
  因此既有 headless 用例不受影响。

抽屉是 AppShell 根层的绝对定位覆盖层，渲染在状态栏之上、其它模态覆盖层之下；
AppRoot 的底部动作行（vault 切换 + 设置）仍是宿主覆盖层，抽屉展开时它压在抽屉底部，
与宽窗口下"覆盖在侧栏底部"的语义一致（侧栏已用 `host_bottom_overlay_top` 预留高度）。

### 7. 开关与回退

`MENGHUNOTE_TOUCH`：

| 值 | 行为 |
| --- | --- |
| 缺省 / `pointer` | 停用 DManip + 自己接 `WM_POINTER`（目标行为） |
| `dmanip` | 完全沿用 gpui 自带 DManip（触摸不进本模块，只有笔可画） |
| `off` | 不子类化窗口，触摸/笔回到 Windows 默认提升（轻触 = 点击） |

停用 DManip 失败时**不喂 `TouchEvent`**（否则会和 DManip 双滚动），只保留笔与
画布路径，并打一条明确警告。真机上一旦发现触摸拖动异常，`MENGHUNOTE_TOUCH=dmanip`
可以不重编译回退。

## 后果

### 正面

- 侧栏行、按钮、复选框、链接、表格单元格、菜单项：**轻触即点击**（合成鼠标按下/
  抬起，复用全部既有鼠标逻辑）；
- 正文：轻触落 caret、双击选词、拖动**逐像素滚动**（含松手惯性），不需要给每个
  滚动容器写触摸分支；
- 长按：侧栏行/正文弹右键菜单（移动端惯例）；
- 画布：单指平移、双指缩放、轻触选中/落笔（笔仍正常绘制）；
- 窄窗口：侧栏/图标栏收进抽屉，正文独占宽度（手机竖屏可用）；
- 鼠标/键盘路径逐字节不变；headless 测试同时覆盖触摸与鼠标两条路径。

### 负面 / 未做

- **紧凑布局只覆盖 AppShell 主界面**：`AppRoot` 的设置页/向导仍是固定宽度单列，
  窄屏下横向吃紧（后续单独收口）。
- **双指滚动未做**：双指轻触被用作右键菜单，第二指拖动会作废本串触点（不滚动），
  避免"滚一半跳一下"。
- **文本拖选未做**：拖动是滚动，不是选区；移动端选区手柄需要 `TouchDrag` 认领，
  后置。
- **压感/倾斜/橡皮擦**：仍后置（ADR 0034 已记）。
- **Android 原生后端**：见下。

## Android 落地路径（后置，不在本 ADR 决策范围内）

触摸通道已经平台无关，Android 后端只需要：

1. 新建 GPUI 平台后端（`gpui-pre` 的 `Platform`/`PlatformWindow` 实现，winit 或
   原生 `NativeActivity` + `SurfaceView`），把 `MotionEvent` 转成
   `PlatformInput::Touch(TouchEvent)`——**应用层零改动**；
2. 存储根目录改到 `Context::getFilesDir()`（`Vault` 路径目前来自公开配置）；
3. 软键盘 IME：`InputConnection` → GPUI 的 IME 事件（`ImeInput` 已有跨平台语义）；
4. 构建：`cargo-ndk` + `aarch64-linux-android` 目标 + Gradle 壳工程；
5. 紧凑布局（决策 6）已先行落地；Android 上还需要真机确认抽屉宽度/状态栏安全区。

## 验证

- `crates/app/src/platform/touch.rs` 单测 19：画布手势 4（阈值/双指/松手不跳变/取消）
  + 触点归属 12（界面→GPUI、画布→手势、第二指取消、第二指进捏合、取消只报 GPUI
  在途、重复 down 忽略、双指轻触→右键/拖动不弹/超时不弹/第三指不弹/先拖动过不弹/
  画布两指不弹）+ 模式解析 2。
- `crates/app/tests/headless_touch.rs` 10：轻触侧栏行打开笔记、轻触正文落 caret、
  向上拖动滚动、向下拖动滚回、长按弹右键菜单、双指轻触弹右键菜单、短按不弹菜单、
  鼠标点击仍正常、触摸后键盘仍可编辑、窄窗口 420×860 抽屉开合。
- Windows 交叉编译：`cargo check --target x86_64-pc-windows-gnu -p menghunote-app
  --no-default-features` 通过（`windows` crate 的 COM 调用只在 Windows 目标编译）。
- **真机待验**：Windows 平板的触摸拖动跟手程度、惯性、长按菜单位置、150% DPI、
  笔与手掌抑制；`MENGHUNOTE_TOUCH` 三个档位各跑一次。
