# ADR 0037：平板尺寸适配与 Android 手写笔独立输入

- 日期：2026-11-30
- 状态：**已决（用户拍板）**；代码已落地并通过交叉编译与桌面回归，
  荣耀平板真机笔迹仍待用户验收
- 关联：[ADR 0034](0034-stylus-input-reservation.md)（Windows 笔/触摸仲裁：笔→鼠标）、
  [ADR 0035](0035-touch-first-input.md)（触摸优先 + 720px 紧凑断点）、
  [ADR 0036](0036-android-platform-backend.md)（Android GPUI 平台层）

## 背景

用户在 ADR 0036 的 GPUI Android 包上提出两点：不同屏幕尺寸（尤其平板）要能用，
荣耀平板的手写笔不要被当成手指。

源码核查结论：

| 事实 | 依据 |
| --- | --- |
| 已有唯一断点 `COMPACT_BREAKPOINT = 720.0`，`AppShell` 与欢迎页共用 | `crates/app/src/shell.rs:160`、`onboarding/app_root.rs:9234` |
| Android 窗口逻辑尺寸由 gpui-mobile 按系统密度换算，安全区已接入 | `crates/gpui-mobile/src/android/window.rs` 的 `scale_factor` / `safe_area_insets` |
| upstream gpui-mobile 只传 `id/x/y/action`，笔与手指不可区分 | `crates/gpui-mobile/src/android/mod.rs:TouchPoint`、`jni.rs` 输入分发 |
| `android-activity 0.6.1` 的 `Pointer` 已暴露 `tool_type()` / `pressure()` / `axis_value(Tilt/Orientation/Distance)` | 本地 registry 源码核对 |
| GPUI `TouchEvent` 有 `force: Option<f32>`，但没有倾斜/方位/笔键；画布落笔仍走鼠标事件 | 官方 `gpui 0.3.0/src/interactive.rs`（当时为 `gpui-pre 0.3.14`）、ADR 0034 |
| Android 标准 `MotionEvent` 提供 `TOOL_TYPE_STYLUS/ERASER`、`AXIS_PRESSURE/TILT/ORIENTATION/DISTANCE`，并有 `ACTION_CANCEL` / `FLAG_CANCELED` 掌托拒绝信号 | Android Developers 文档 |

因此荣耀手写笔**不需要私有 SDK** 即可做基础接入；压感曲线与低延迟渲染是另一档工作。

## 决策

### 1. 屏幕尺寸：沿用桌面分栏，Android 只放大触控命中区

- **不新增第二套信息架构**。逻辑宽度 `<720` 仍是紧凑单栏 + 抽屉；`>=720`
  （含横屏平板）沿用桌面侧栏 + 正文分栏。
- 仅在 `cfg(target_os = "android")` 下放大触摸命中区：
  ribbon 按钮 30→40、紧凑抽屉按钮 36→44、侧栏行 24→36、菜单项 26→36、
  底部「设置」64→80、动作行最小宽度 140→180（逻辑像素）。
- 菜单项的点击命中计算用的是同一个 `touch_dimension(...)`，
  避免「画得更大但点不中」。桌面与 headless 测试拿到原值，逐字节不变。

### 2. 手写笔：独立输入通道，不并入触摸手势

- `TouchPoint` 增加 `tool / pressure / tilt / orientation / distance`。
  `PointerTool` 区分 `Finger / Stylus / Eraser / Mouse / Palm`。
- `NativeActivity` 输入路径（`jni.rs`）：
  - `TOOL_TYPE_STYLUS` → 左键落笔；`TOOL_TYPE_ERASER` → 右键落笔；
  - `TOOL_TYPE_PALM` 一律丢弃；
  - 一支笔落下后，直到**同一 pointer id** 抬起或取消，其它触点（含手掌）全部丢弃；
  - `ACTION_CANCEL` 当作抬笔结束，防止画布一直保持按下状态；
  - 窗口销毁时清空笔状态，避免 surface 丢失 pen-up 后永久锁住输入。
- `AndroidPlatformWindow` 的 `on_touch` 回调把笔事件转成
  `MouseDown / MouseMove / MouseUp`，手指仍走 `PlatformInput::Touch`
  （tap/pan/long-press/惯性不变）。这样直接复用 ADR 0034 的画布鼠标落笔路径。

### 3. 明确不做

- 压感曲线、倾斜笔刷、方位角笔尖、笔身按键、橡皮擦尺寸；
- MotionEvent 历史点补间 / 运动预测 / front-buffer 低延迟渲染；
- 任何荣耀私有 SDK 或厂商认证（本轮只走兼容的 Android 标准事件）。

数值上 `pressure/tilt/orientation` 会被记录并打 debug 日志，方便将来接笔刷，
但**不改变当前笔画粗细**。

## 验证

- `cargo check --target aarch64-linux-android -p menghunote-android-bridge --tests`：通过，无警告。
- 新增单元测试（Android 目标）：
  - 笔的 down/move/up 只产生 Mouse 事件，坐标按 scale 换算；
  - 笔按下期间 `Palm` 触点被丢弃；
  - 反向橡皮用 `MouseButton::Right`；`ACTION_CANCEL` 仍产生 MouseUp 释放笔画。
- 桌面 `cargo test -p menghunote-app --lib`：795 passed；
  1 条 `dev_sync::service::tests::dev_local_runner_refuses_sync_once_without_a_held_gate`
  失败。已用干净 HEAD（`b3939c3`）的独立 worktree 复现同一失败，
  与本轮改动无关，按既有偏差记录，不在此 ADR 修复。
- 签名包 `android/build/out/menghunote-0.2.0-arm64-v8a-signed.apk`：
  78,291,431 B，提交前整理后重出的最终版 SHA-256
  `7C278655726AEFA21BF8F664A6AF5145E19F2DEA7810B363C10FEC417E9F4BC7`
  （上一版 `90B08D8A…A3AC3` 与它代码等价，仅因源码行号进入二进制而哈希不同）。
  `aapt2` / `zipalign -c -p 4` / `apksigner verify` v2+v3 / APK 内 JNI 符号均通过。
- 模拟器运行时（用户重新授权后，`Medium_Phone_API_35`）：
  - 手机尺寸 1080×2400、密度 420：欢迎页三卡完整，无黑屏/崩溃
    （`.review-tmp/android-stylus-phone.png`）。
  - 平板竖屏 `wm size 1600x2560 / density 320`（逻辑 800×1280）与横屏
    `2560x1600 / 320`（1280×800）：均进入桌面分栏，左栏 280 + 右侧内容
    （`android-tablet-welcome.png` / `android-tablet-landscape.png`）。
  - `adb shell input stylus motionevent DOWN/UP` 注入后，logcat 明确出现
    `pen event tool=Stylus id=0 action=0/1`，界面卡片展开、输入框聚焦；
    随后手指点击另一张卡仍正常，说明笔通道不会锁死触摸
    （`android-stylus-tap.png` / `android-pen-latch-test.png`）。
- 真机验收（2026-11-30，用户确认通过）：荣耀平板可正常启动运行、触摸输入正常；
  基础手写（落笔 / 抬笔 / 反向橡皮 / 掌托防误触）按用户反馈正常。
  压感、倾斜与低延迟笔刷不在本轮范围，未单独验收。
  模拟器是 x86_64 + arm64 转译，不能替代真机结论，故以真机为准。
- 平板布局真机补充（2026-11-30）：同一台荣耀平板上确认窄屏 / 平板布局可正常运行、
  触摸输入正常；据此把 `wip(android): 欢迎页窄屏与平板触控尺寸适配` 转为正式节点。

## 提交前整理（2026-11-30，按 AGENTS.md §3 把关）

提交前跑了完整 `fmt` / `clippy` / `test`，并把发现的问题收敛在本轮范围内：

- `cargo fmt --all -- --check`：通过（整理 7 处，其中 vendored `window.rs` 1 处）。
- `cargo clippy --all-targets -- -D warnings`：通过。修 3 处机械问题：
  vendored `momentum.rs` 的 `sort_by_key`、`target_platform.rs` 的冗余 `return`，
  以及基线 `crates/app/src/platform/touch.rs:855` 的冗余指针转换
  （rustc 1.100 新增 `unnecessary_cast` lint，与 Android 改动无关，单独成组提交）。
- `crates/app/src/editor/theme.rs` 的字体 cfg 由 `not(windows)` 收窄为
  `android` / `not(android)`：Windows 与 Android 的字体常量取值不变，
  Linux/macOS 恢复桌面原值，避免后续移植时被悄悄换成 Roboto。
  源码行号变化会进入二进制字符串，因此按最终源码重编译 `.so` 并重出签名包：
  78,291,431 B，SHA-256
  `7C278655726AEFA21BF8F664A6AF5145E19F2DEA7810B363C10FEC417E9F4BC7`；
  `aapt2` badging / `zipalign -c -p 4` / `apksigner verify` v2+v3 /
  APK 内 ELF64-AArch64 与 5 个 JNI 导出符号全部复验通过。运行时截图来自代码等价的上一版。
- vendored `Cargo.toml` 设 `doctest = false`，另把 2 处缺 import 的上游示例改为
  `rust,ignore`（与其余 93 个一致）：上游示例不是本项目的 API 契约。
- 清理早前 `menghunote-head-check` 临时 worktree 在共享 `target/` 留下的失效
  `include_str!` 绝对路径缓存（42 个 build hash 目录），恢复 `cargo test` 可运行。
- `cargo test --workspace --no-fail-fast` 仍有 **3 条基线失败**，相关源码/测试文件与
  `HEAD` 逐字节一致，其中一条此前已用干净 HEAD 的独立 worktree 复现：
  `dev_local_runner_refuses_sync_once_without_a_held_gate` 与
  `dev_local_runner_fails_before_network_when_the_vault_cannot_open`
  （断言的旧错误文本已被 storage 层新报错取代）、
  `startup_resume::deleted_local_vault_returns_to_welcome_with_explicit_notice`
  （Windows `Os { code: 32 }` 文件占用）。按既有偏差记录，不混进本轮提交修复。
- UI / 交互改动只有 AVD 运行时验收、没有荣耀平板真机，按 §3 用 `wip:` 前缀提交；
  真机验过后再补正式提交。

## 画布闪退修复（2026-11-30）

**现象**：真机上主界面、触摸都正常，但打开 `.excalidraw` 画布笔记立即闪退。

**先回答一个容易误判的问题**：不是「底层没用 gpui-pre-mobile」。证据：

- `crates/excalidraw` 的依赖是 `gpui-kit = "=1.0.0"`（2026-12-15 升级后；当时为
  `=0.13.0`），与 app 同一条官方 `gpui 0.3.0` 血脉；`Cargo.lock` 里只有一套
  `gpui`，不存在两套类型。
- 画布源码里没有 `Application` / `open_window` / `WgpuContext` / `gpui_kit::platform`
  的引用，它不创建独立窗口或渲染后端，而是作为 `AppRoot` 的子视图画在同一个
  gpui-pre-mobile 窗口里。

**根因**：Android 入口漏了桌面 `main.rs` 三条启动路径都做的两步初始化：

1. `.with_assets(AppAssets)`：画布工具栏图标来自 `IconAssets`（`crates/app/src/assets.rs`），
   只注册 gpui-pre 默认资产时这些路径找不到；
2. `gpui_excalidraw::register_hand_drawn_fonts(cx)`：画布文本元素默认
   `FontFamily::Excalifont`，字体（Excalifont / Virgil，`include_bytes!` 的 TTF）
   没有注册；cosmic-text 在 Android 上解析不到字体时直接 abort，
   与早前欢迎页 `Microsoft YaHei UI` 缺失导致 `SIGABRT` 是同一类问题。

**修复**：`crates/android-bridge` 增加 `gpui-excalidraw` path 依赖，在
`Application::with_platform(...).with_assets(AppAssets).run(...)` 中、
`gpui_kit::init(cx)` 之后调用 `register_hand_drawn_fonts(cx)`，与桌面入口完全对齐。
`Cargo.lock` 仅新增 1 行依赖记录。

**验证**：Android target 编译通过；APK 内 `.so` 确认含 `Excalifont` / `Virgil`
字体名表；新包 78,602,727 B，SHA-256
`E1BD2BB97422DCFCDEDA468538684320BD10308251CAAF7981B5BCDD0E3B9038`，
`zipalign -c -p 4`、`apksigner verify` v2+v3、JNI 符号均通过。
**结论：这两步是真实缺口（画布工具栏会空白、文本元素会失败），但不是闪退根因**——
补上之后真机仍闪退，见下一节。

## 画布闪退根因：`monospace` 字体族在 Android 解析失败（2026-11-30 第二轮）

**复现**：AVD `Medium_Phone_API_35`（`-gpu host`；软渲染 swiftshader 下 wgpu
拿不到 adapter，窗口根本起不来，与闪退无关）。打开新建画布，`adb logcat` 直接给出：

```
W/menghunote: gpui::text_system: failed to load font Font { family: "monospace", … }
E/menghunote: PANIC at gpui-pre-0.3.14/src/text_system.rs:620:13:
failed to resolve font 'monospace' or any of the fallbacks:
.ZedMono, .ZedSans, Helvetica, Segoe UI, Ubuntu, Adwaita Sans,
Cantarell, Noto Sans, DejaVu Sans, Arial
```

`TextSystem::resolve_font` 对解析不到的族名是 **panic**，不是回退到主字体；
gpui-mobile 在输入回调里 panic → `finish_event` 结束 Activity → 表现为"点开画布就闪退"。

**根因**：画布 UI 有 4 处硬编码 `.font_family("monospace")`（快捷键徽标、`AI`
标记、Mermaid 报错文本）。桌面由 fontconfig 解析这个**通用族名**；Android 的
cosmic-text 字体库只认 `gpui-mobile` 显式装载的真实族名，GPUI 的固定回退链
（`.ZedMono`/`Helvetica`/`Segoe UI`/`Ubuntu`/…）在设备上一个都不存在。

**同类地雷（同轮一并修掉）**：

| 位置 | 原值 | Android 结果 |
| --- | --- | --- |
| `editor::theme::MONO_FAMILY` | `Noto Sans Mono` | 系统只有 `DroidSansMono.ttf`，行内代码/代码块首次排版 panic |
| `ui::editor::MERMAID_CODE_FONT` | `Noto Sans Mono` | Mermaid 面板 panic |
| `ui::canvas::element_font_family` | Helvetica / Cascadia Code / Assistant / Comic Sans MS / Liberation Sans / Nunito / Lilita One / Xiaolai SC | 导入的桌面画布带这些族即 panic |

**修复**：

- `crates/excalidraw/src/ui/fonts.rs` 新增平台化 `MONO_FAMILY`（桌面
  `monospace`、Android `Droid Sans Mono`），4 处调用点改用它；
- Android 的 `theme::MONO_FAMILY` 与 `MERMAID_CODE_FONT` 改为 `Droid Sans Mono`
  （`/system/fonts/DroidSansMono.ttf` 由 `gpui-mobile` 显式装载，族名经 name 表核对）；
- `ui/canvas.rs` 抽出 `element_font_family`：Android 只请求随包注册的
  Excalifont / Virgil，其余族回落到 Excalifont —— 字形变手绘体，但文字可见、不中断。

**附带修掉的缺字形图标**：设置入口的 `⚙` 与仓库切换器的 `▾` 是 Unicode 字符，
Roboto / Droid Sans Mono 都不含这些码位，渲染成"方框叉"。设备自带
`NotoSansSymbols-Regular-Subsetted.ttf`（族名 `Noto Sans Symbols`），实测覆盖
`⚙ ▾ ✕ ▸ ⋯ ● ○ ⌘ ⇧ ⏎`；把两张子集字体加进 `gpui-mobile` 的显式字体清单后，
cosmic-text 的逐字回退即可命中，UI 文案不用改。

**验证（AVD 运行时）**：

- 新建/打开画布不再闪退，工具栏图标与空画布欢迎浮层正常绘制；
- `adb shell input stylus swipe` 注入触控笔可画出线条；「保存并关闭」写回
  2292 字节 JSON，重新打开同一笔记线条仍在（截图逐字节一致）；
- 底部「⚙ 设置」「local ▾」字形正常，logcat 无 `failed to resolve font` / panic；
- 新包 78,767,517 B，SHA-256
  `5701F6B7E425730057DDD2B59939A6930BF72185D25EC15C98FB22634A69E0D9`。

**真机复验（打开画布不再闪退、触控笔可画）待用户**，故该提交仍用 `wip:` 前缀。

## 窄屏固定侧栏开关、底部动作行折叠与画布交互收口（2026-11-30 第三轮）

**背景**：用户在荣耀平板上复验后给出三条反馈（附 Obsidian 参考截图）：

1. 参考 Obsidian，左上角要有一个**固定**的折叠左侧栏按钮；窄屏收起侧栏时，
   「设置」和「仓库管理」按钮没有一起折叠。
2. 空画布不要再显示 Excalidraw 的「saved in your browser storage / Sign up」。
3. 手写笔写完一笔后自动切回鼠标（选择工具），要重新点画笔才能继续写。

**决策与实现**：

| 问题 | 实现 | 关键 selector |
| --- | --- | --- |
| 固定侧栏开关 | 新增**紧凑布局固定顶栏**（`COMPACT_TOP_BAR_HEIGHT`，Android 44dp），在内容区**之外**；画布覆盖层只盖内容区，盖不到顶栏。抽屉从顶栏下方展开，开关始终可点。宽屏后来改为放在 ribbon 首项、不占整条顶栏（见第四轮） | `app-top-bar` / `compact-sidebar-toggle` |
| 底部动作行折叠 | `AppShell` 每次开合抽屉发 `AppShellEvent::CompactSidebarChanged(bool)`；`AppRoot` 据此在紧凑布局下**只在抽屉展开时**渲染底部动作行（仓库切换器 + 设置），收起时一起消失（也顺带解决画布左下角缩放控件被压） | `app-root-bottom-actions` / `app-root-vault-switcher` / `app-root-settings` |
| 空画布欢迎浮层 | 删除 vendor 的 `render_welcome`（浏览器存储 / Sign up 文案与原生笔记语义不符；空画布就是空白画布） | — |
| 画笔自动切回选择 | 画笔（`Tool::FreeDraw`）是**连续**工具：一笔结束不再自动切回选择；其它形状保持上游行为，`tool_locked` 继续全局生效 | — |

**顺带修掉的抽屉点击 bug**：原实现「兄弟遮罩 + 面板」两层，GPUI 的鼠标按下会分发给
光标下**所有**命中 hitbox，兄弟遮罩把面板内的点击也一起收掉——表现为"点侧栏行 /
ribbon 只会关抽屉、打不开笔记"。现在遮罩 = 抽屉容器本身（`on_mouse_down` 关抽屉），
面板 `stop_propagation`，容器只收面板外的点击。

**回归**（Linux headless，真实 `AppShell`/`AppRoot` + 临时 vault）：

- `headless_touch::compact_window_hides_sidebars_until_the_drawer_opens`（开关在顶栏内、
  抽屉从顶栏下方展开）；
- `headless_vault_switch::compact_drawer_folds_the_bottom_actions`（收起时动作行消失、
  展开时出现、再点开关收起）；
- `headless_excalidraw::compact_canvas_keeps_the_fixed_sidebar_toggle_above_the_overlay`
  （画布打开时开关仍可见、可点，且能打开抽屉）；
- `ui::editor::toolbar_tests::freedraw_stays_active_after_a_stroke_so_handwriting_continues`。

**真机复验待用户**（固定开关位置/观感、画布缩放控件不再被压、手写连续输入），
因此本轮仍用 `wip:` 前缀提交。

## 宽屏手动折叠侧栏（2026-11-30 第四轮）

**背景**：第三轮只让**窄屏**（`< 720` 紧凑布局）有折叠开关；用户在宽窗口
（桌面/横屏平板）复验时指出：「侧边栏没有主动折叠的按钮，只能在窄屏上自动折叠」。
Obsidian 的左上角开关在宽屏同样可用。

**决策**：开关按布局分派；宽屏**不占整条空白顶栏**（用户反馈：顶部空一行
很别扭，笔记应顶到窗口顶部）：

| 布局 | 开关位置 / 动作 | 状态 / 事件 |
| --- | --- | --- |
| 紧凑（`< 720`） | `app-top-bar` 固定顶栏左侧，开合左侧抽屉 | `compact_sidebar_open` / `AppShellEvent::CompactSidebarChanged(bool)` |
| 宽屏（`>= 720`） | **ribbon 首项**（Obsidian 的左上角折叠按钮），手动折叠侧栏面板，再点恢复；ribbon 保留 | `sidebar_collapsed` / `AppShellEvent::SidebarCollapsedChanged(bool)` |

- 宽屏**没有**整条空白顶栏：笔记区（`note-header`）直接顶到窗口顶部；开关是
  ribbon 的第一项，ribbon 仍在内容区之外，画布覆盖层盖不到它。
- 宽屏折叠时 `AppShell` **只不渲染侧栏面板**（笔记树/新建行/提示等），ribbon
  继续渲染、快捷入口与开关都不消失（用户反馈：「折叠的时候，侧边快捷栏不要折叠」；
  与 Obsidian 一致）。
- 宿主（`AppRoot`）分别镜像两个状态，按当前窗口宽度决定底部动作行是否可见：
  `sidebar_visible = if compact { compact_sidebar_open } else { !sidebar_collapsed }`。
  这样宽屏折叠/窄屏抽屉关闭时「仓库切换器 + 设置」都一起折叠；窗口在两种布局间
  缩放时两个状态互不串味。
- 折叠状态**不持久化**（每次启动默认展开），与既有侧栏偏好一致；需要持久化时
  再进 `sidebar.json`。

**回归**：

- `headless_touch::wide_window_toggle_manually_collapses_and_restores_the_sidebar`
  （宽屏无空白顶栏、笔记区顶到顶部；折叠后 ribbon 保留、侧栏面板/树消失、
  正文变宽左移、开关保留、再点恢复）；
- `headless_vault_switch::wide_sidebar_collapse_folds_the_bottom_actions`
  （宽屏开关在 ribbon 内；折叠时 ribbon 保留、底部动作行一起消失，展开后回来）；
- 既有窄屏用例（`compact_window_hides_sidebars_until_the_drawer_opens` /
  `compact_drawer_folds_the_bottom_actions`）继续通过。

**真机复验待用户**（宽屏折叠后的观感、折叠状态下画布/设置入口），故仍用 `wip:` 前缀。

## 启动器图标与应用名（2026-11-30）

**现象**：APK 装到平板后，桌面用系统默认图标，且图标下方不显示应用名。

**根因**：manifest 只在 `<application>` 写了 `android:label`，**没有 `android:icon`**；
`GpuiInputActivity` 自身也没有 label / icon。`aapt2 dump badging` 当时是：
`application: label='menghunote' icon=''`、`launchable-activity: label='' icon=''`——
部分启动器读 activity 元数据，于是名字与图标都拿不到。

**修复**：

- `res/values/strings.xml` 定义 `app_name = menghunote`，application 与 activity
  同时声明 `android:label` / `android:icon` / `android:roundIcon`；
- `scripts/android/gen-icons.ps1` 从桌面同一份 `crates/app/assets/app-icon-512.png`
  生成 5 个密度的 legacy 图标（内容缩到 86%，给启动器遮罩留边）与 adaptive 前景
  （108dp 画布、66dp 安全区），背景色从图标米色盘采样（`#FBF3E2`），写入
  `res/values/colors.xml`；`mipmap-anydpi-v26/ic_launcher.xml` 组合成 adaptive icon；
- `build-apk.ps1` 增加 `aapt2 compile --dir res`，link 时用
  `-R resources.zip --auto-add-overlay`（否则 `values/*.arsc.flat` 会报
  “does not override an existing resource”）。

**验证**：`aapt2 dump badging` 变为
`application-label:'menghunote'`、`application-icon-640:'res/mipmap-anydpi-v26/ic_launcher.xml'`、
`launchable-activity: label='menghunote' icon='res/mipmap-anydpi-v26/ic_launcher.xml'`；
APK 内 5 个密度的 `ic_launcher.png` / `ic_launcher_foreground.png`、adaptive XML 与
`resources.arsc` 齐全；`zipalign -c -p 4`、`apksigner` v2+v3 通过。
新包 78,767,517 B，SHA-256
`9828487D3E5E2DD703589C8D5443D44F6B70CCA3ACC5D4BCBF1D62548A23C63B`。
**真机桌面显示待用户确认**；若旧图标仍在，是启动器缓存，卸载重装或重启即可。

## 后果与风险

- 笔被当鼠标，UI 上的点击也可以由笔完成（`MouseDown.is_focusing()` 对左键为真），
  这与桌面笔行为一致。
- 若厂商把手写笔报成 `TOOL_TYPE_FINGER`（少数兼容模式），基础手写会退化回触摸；
  可通过 logcat 的 `pen ...` / `process_input_events` 日志确认 tool type。
- 手指在笔落下时被丢弃，用户在手写时无法用另一只手滚动页面——这是刻意的取舍，
  与 ADR 0034「笔输入时屏蔽其它输入」一致。
