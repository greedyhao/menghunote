# ADR 0036：Android 平台后端（路线 B）

- 日期：2026-11-29
- 状态：**已决（用户拍板）**；P0 + P1/P2 已落地：vendor `longbridge/gpui-mobile`
  后 GPUI 真实界面已在 Android 模拟器运行并通过触摸与窄屏截图验收（2026-11-30），
  并在荣耀平板真机确认可启动运行、触摸输入正常（同日，见 ADR 0037）。
  P3–P5（IME 长文本实测、存储根/真机安全区、发布签名）仍待验收。
- 关联：[ADR 0035](0035-touch-first-input.md)（触摸优先输入；其文末「Android 落地路径」是本文前置）、
  [ADR 0037](0037-tablet-and-stylus.md)（平板尺寸与手写笔独立输入，本文后续）、
  [ADR 0004](0004-gpui-kit.md)（`gpui-kit =0.11.0` 精确 pin）、`AGENTS.md` §1 / §2.3

## 背景

ADR 0035 已把「移动端适配」拆成两步：触摸输入通道 + 窄屏紧凑布局（已落地），
**Android 原生后端后置**。本 ADR 决定后者的落地路线。

2026-11-29 实测（Windows，NDK 28.0.12674087，`aarch64-linux-android`）：

| 命令 | 结果 |
| --- | --- |
| `cargo check --target aarch64-linux-android -p menghunote-i18n` | 通过 |
| `cargo check --target aarch64-linux-android -p menghunote-storage` | 通过（含 bundled SQLite / rusqlite / loro / zstd 的 C 交叉编译，43.64s） |
| `cargo check --target aarch64-linux-android -p menghunote-app --no-default-features` | 失败：`error[E0433]: cannot find 'platform' in 'gpui'`（`crates/app/src/main.rs:105`） |

失败根因不是链接器或构建配置：

- `gpui-kit-0.11.0/src/lib.rs:132-142` 与 `Cargo.toml:320,330` 把 `platform` 模块及其依赖
  门控在 `cfg(not(any(target_os = "ios", target_os = "android")))` 之后 → Android 目标下
  **没有 `gpui::platform::application()`**；
- 但 `gpui-pre-0.3.14/src/gpui.rs:139` 有 `pub use platform::*;`，经 `gpui-kit` 的
  `pub use ::gpui::*`，**`Platform` / `PlatformWindow` / `Application::with_platform` 等全部
  平台 trait 在 Android 目标下依然可达**；
- `gpui-kit` 自身的 crate 文档明确写：「On desktop and web, `application` opens the platform.
  **Mobile applications supply their backend to `Application::with_platform`.**」

即：**上游为移动端预留了自定义平台后端的官方入口，不需要 fork `gpui-kit` / `gpui-pre`。**

另外，上游自带可直接参考的实现：`gpui-pre/src/platform/test/` 的 `TestPlatform`（约 1795 行，
覆盖 `Platform` / `PlatformWindow` / `PlatformDisplay` / `PlatformDispatcher`），
以及 `platform.rs:1679` 的 `NoopTextSystem`；`OperatingSystem::Android` 枚举也已存在。
`gpui-pre` 的渲染由平台窗口的 `draw(&Scene)` 提供，因此 Android 后端必须自己接
`ANativeWindow` + wgpu(Vulkan/GLES) surface，这是本路线最难的一段。

## 决策

**选路线 B：在本仓库内新建 Android 平台后端 crate，通过
`Application::with_platform(Rc<dyn Platform>)` 接入，复用现有 GPUI UI、ADR 0035 的触摸通道
与窄屏抽屉。** 不 fork 上游、不换 UI 框架、不引入 `gpui-fast`。

首版功能范围（用户同日拍板）：**只读浏览** —— 打开本地 vault、渲染笔记列表与正文，
不做编辑、不做同步。

构建口径：

| 项 | 取值 |
| --- | --- |
| ABI | **仅 `arm64-v8a`**（`aarch64-linux-android`，真机主流；模拟器/32 位后置） |
| `minSdk` | **26**（Android 8.0；便于 v3 签名与 NDK 28），`targetSdk` 34 |
| NDK | `28.0.12674087`，`aarch64-linux-android34-clang` |
| SDK / 工具 | platforms `android-34`、build-tools `35.0.1`（aapt2 / zipalign / apksigner 0.9） |
| 签名 | 开发期用 `%USERPROFILE%\.android\debug.keystore`（alias `androiddebugkey`），
  `apksigner` v1+v2+v3；发布密钥不进 git |

**与 `AGENTS.md` §1 的冲突点（已由用户本次拍板覆盖）**：契约写的是「桌面端优先，后续平台
macOS / Linux」「不为未落地平台提前抽象」，Android 不在原路线图内。本次用户明确要求 Android 包，
属于对路线图的显式扩展；本 ADR 记录该扩展，**不修改 `AGENTS.md` 正文**，后续若要长期纳入
路线图再单独走契约变更。

## 分阶段落地（每阶段有独立可验证出口）

| 阶段 | 内容 | 出口 |
| --- | --- | --- |
| **P0** 宿主与工具链 | `android/` 壳工程（Activity / NativeActivity）+ Rust `cdylib` 入口 + JNI 桥 + 交叉编译环境脚本 + zipalign/apksigner 签名 | **产出已签名、可安装、能启动的 APK**，日志可见 Rust 侧初始化 |
| **P1** 平台层骨架 | 新建 `crates/platform-android`：实现 `Platform` / `PlatformWindow` / `PlatformDisplay` / `PlatformDispatcher`，先复用 `NoopTextSystem` 与 no-op `draw`；`main.rs` 按 `cfg(target_os = "android")` 走 `Application::with_platform` | `cargo build --target aarch64-linux-android -p menghunote-app` 通过；APK 启动后 app 初始化不崩 |
| **P2** 渲染 | `ANativeWindow` → wgpu(Vulkan/GLES) surface，实现 `draw(&Scene)` + `sprite_atlas` + 真实 `PlatformTextSystem`（系统字体 / `AssetManager`） | 手机上能看到现有 GPUI 界面 |
| **P3** 输入与 IME | `MotionEvent` → `PlatformInput::Touch(TouchEvent)`（**复用 ADR 0035 的手势/抽屉，应用层零改动**）；`InputConnection` → `ImeInput` | 触摸可点/可滚/长按菜单，软键盘可输入 |
| **P4** 存储与只读首版 | `Vault` 根目录改到 `Context.getFilesDir()`；关闭编辑/同步入口只保留只读浏览 | 能打开真实 SQLite vault 并浏览笔记 |
| **P5** 真机验收 | 状态栏/导航栏安全区、抽屉宽度、DPI、`MENGHUNOTE_TOUCH` 等价降级开关 | 真机截图 + 验收记录 |

## P0 实施记录（2026-11-29，已验收）

新增内容全部收敛在 `android/`、`crates/android-bridge/`、`scripts/android/`，桌面构建路径不变：

| 文件 | 作用 |
| --- | --- |
| `crates/android-bridge/` | JNI `cdylib` → `libmenghunote_android.so`；只读查 `notes.title`（`WHERE deleted=0`，最多 50 条），不写库、不触发迁移。依赖只挂在 `cfg(target_os="android")` |
| `android/app/src/main/` | `MainActivity.java` + `AndroidManifest.xml`（`com.menghunote.app`，minSdk 26 / targetSdk 34） |
| `scripts/android/env.ps1` | NDK 28 交叉编译环境变量（dot-source 使用，不写进 `.cargo/config.toml`，避免机器路径入库） |
| `scripts/android/build-apk.ps1` | **离线**打包：javac → d8 → aapt2 link → 注入 dex/so → 调用签名脚本；不用 Gradle / AGP / 联网 |
| `scripts/android/sign-apk.ps1` | `zipalign -p -f 4` → `apksigner sign` → `verify` → 可选 `adb install -r` |
| `.gitignore` | 新增 `/android/build/` |

可复现命令（PowerShell）：

```powershell
. scripts\android\env.ps1
cargo build --release --target aarch64-linux-android -p menghunote-android-bridge
powershell -ExecutionPolicy Bypass -File scripts\android\build-apk.ps1 -Configuration Release -Install
```

验收实测：

- `cargo build --release --target aarch64-linux-android -p menghunote-android-bridge` 通过（35.59s），
  `.so` 2,605,056 B；`llvm-readelf` = ELF64 / AArch64，`llvm-nm -D` 导出
  `Java_com_menghunote_app_MainActivity_notesSummary`；
- `aapt2 dump badging`：`com.menghunote.app` / versionName `0.2.0` / minSdk 26 / targetSdk 34 /
  `native-code: arm64-v8a` / launchable `MainActivity`；
- `zipalign -c -p 4` 通过；APK 条目含 `classes.dex`、`lib/arm64-v8a/libmenghunote_android.so`；
- `apksigner verify`：v2 + v3 = true，1 个签名者（Android Debug 证书，RSA 2048）。
  minSdk 26 下 apksigner **自动跳过 v1**，属预期行为，Android 8.0+ 认 v2；
- 产物：`android/build/out/menghunote-0.2.0-arm64-v8a-signed.apk`（2,617,831 B）。

**设备实装实测**（AVD `Medium_Phone_API_35`，`ro.product.cpu.abilist=x86_64,arm64-v8a`，
WHPX 加速）：

- `adb install -r` → `Success`；`am start` 后进程存活，logcat 有
  `ActivityTaskManager: Displayed com.menghunote.app/.MainActivity`，无 `AndroidRuntime` /
  `UnsatisfiedLinkError`；首屏显示 `menghunote 0.2.0 | arm64-v8a` 与 `SQLite 3.54.1`，
  证明 JNI 与 Rust 侧 SQLite 在设备上真实运行。
- **真实 vault 只读浏览**：把仓库测试生成的
  `target/win-test/a-localappdata/vault.sqlite3`（`PRAGMA wal_checkpoint(TRUNCATE)` 后自包含，
  5 条笔记）`adb push` 到应用专属外部目录，重启后界面正确列出
  「未命名画布.excalidraw / 2026-11-19 / 未命名笔记 / testre1 / kjkjk」。

**限制（必须显式说明）**：

- P0 的界面是宿主侧 `TextView` 占位，只读列出 vault 里的笔记标题，用来验证
  「NDK → .so → APK → 签名 → 安装」整条链路；**它不是 GPUI 界面，也不含编辑/同步**。
  真正的桌面 UI 要到 P2（wgpu surface）之后才会出现。
- 宿主当前**优先读 `getExternalFilesDir(null)/vault.sqlite3`**、回退 `getFilesDir()`：
  外部专属目录免存储权限且 `adb push` 可直接写入，P0 用它做可验证性；
  这是临时取舍，P4 必须收敛到单一存储根（决策表里的 `Context.getFilesDir()`）。
- 签名用的是 `~/.android/debug.keystore`（Android Debug 证书），**仅供开发/自装**；
  分发前需另生成 release 密钥，且密钥绝不入库。

## 后果与风险

- **正面**：现有 UI、触摸识别器、窄屏抽屉、headless 测试、SQLite 数据格式全部复用；
  `gpui-kit` 精确 pin 机制不变（2026-12-15 已整体升到 1.0.0 / 官方 `gpui 0.3.0`，
  `crates/gpui-mobile` 与 `crates/android-bridge` 的 pin 同步更新），升级路径不受影响；
 上游预留了官方接入点。
- **负面 / 风险**（⚠️ 下面前两条关于「必须自研平台层 / wgpu 是数人月」的估算，
  已被文末「补充调研」推翻；保留原文以便追溯，实际风险以补充调研为准）：
  - `Platform` 约 70 个必需方法、`PlatformWindow` 约 50 个必需方法，另有
    `PlatformDisplay` / `PlatformDispatcher` / `PlatformTextSystem` / `PlatformAtlas`；
    即便参考 `TestPlatform` 也是千行级实现。
  - **P2 渲染是最大不确定性**：wgpu 在 Android 的 surface 生命周期、Vulkan 驱动可用性、
    文字 shaping 与字体加载都需真机验证；桌面端的 `gpui-pre-windows` 渲染器不能直接搬。
  - Android 生命周期（后台/旋转/进程重建）与 GPUI 的 `!Send` 单线程模型需要在 P1 就定好。
  - `raw-window-handle` 的 Android 句柄、`android_native_app_glue` 事件循环要自己桥接。
- **回滚**：新代码全部收敛在 `crates/platform-android` 与 `android/` 目录 + `main.rs` 的
  `#[cfg(target_os = "android")]` 分支；桌面构建路径逐字节不变，删除两个目录与分支即回退。
- **冻结项**：U-01..U-12（`spec/SPEC_LOCK.md` §6）不受影响；不改存储格式/schema、不改
  `AGENTS.md`、不改既有依赖版本（`Cargo.lock` 仅新增 `jni` / `jni-sys` / `combine` 等
  Android 侧条目，实测 +106 行 / 0 删除）。

## 不做（本 ADR 明确排除）

- ❌ 路线 A（Compose/WebView 重写 UI）：用户已否决。
- ❌ 路线 D（GPUI wasm web 后端塞进 WebView）：`rusqlite(bundled C)` / `loro` / `tantivy` /
  TCP+rustls 在 wasm 下不可用，等于重写数据层。
- ❌ 直接 `cargo build --target aarch64-linux-android -p menghunote-app`：上游 `platform` 门控，
  已实测失败。
- ❌ 首版做编辑 / 同步 / 发布密钥。

## 补充调研（2026-11-29 23:40）：社区已有 GPUI 移动端平台层

用户指出「不是有 `gpui-mobile` 做移动端适配吗」。核查后确认：**上一轮漏查了 crates.io /
社区生态，只查了本机 registry 与 `gpui-kit` 上游源码，导致「必须自研平台层」的判断错误。**
`gpui-kit` 本身确实不导出 Android `platform`（背景节仍成立），但社区已有完整实现。

### 已核实的事实

| 项 | 实测 |
| --- | --- |
| `gpui-mobile` 0.1.0 | crates.io 2026-03-03，`itsbalamurali/gpui-mobile`；11,718 行；对齐 **Zed 主干 `gpui`** 血脉（不是本项目 `gpui-pre`），按 §1「互不兼容的多条血脉」直接排除 |
| `gpui-pre-mobile` 0.1.0 | crates.io 2026-09-15，**`longbridge/gpui-mobile`**、发布者 `huacnlee` —— 与本项目 `gpui-kit` **同一家**；33,241 行 / 165 文件；Android = wgpu Vulkan/GL + NDK `ANativeWindow` + cosmic-text，含触摸/惯性滚动/键盘/安全区/暗色/TalkBack |
| crates.io manifest | `gpui-pre = "=0.3.5"`、`gpui-pre-wgpu = "=0.3.5"`（精确）；README 却写 `=0.3.4`，**文档与发布物不一致，以 manifest 为准** |
| 本项目 | `gpui-kit =0.11.0` → `gpui-pre =0.3.14`、`gpui-pre-wgpu =0.3.14`（`Cargo.lock` 实测） |
| 直接加依赖 | **Cargo 解算失败（exit 101）**：`failed to select a version for gpui-pre`，`=0.3.5` 与 `=0.3.14` 无交集。隔离探针在 `.review-tmp/mobile-probe/`（不进 git），未改动项目依赖 |
| GitHub main（比 crates.io 新） | `gpui-pre = "=0.3.10"` / `gpui-pre-wgpu = "=0.3.10"`；2026-11-03 commit `7548ebc`「Upgrade gpui-pre to 0.3.10 and Android host fixes」；仓库活跃，有 Huawei / OnePlus Android 16 真机验证 |
| 0.3.10 → 0.3.14 接口差 | 对比两版 `platform.rs`：`Platform` **+3**（`debug_state` / `on_power_mode_change` / `power_mode`）、`PlatformWindow` **+7**（native view / titlebar / corner radii 相关）；**这 10 个全部带默认实现，无需实现**；`PlatformDisplay` / `PlatformDispatcher` / `PlatformTextSystem` / `PlatformAtlas` / `InputHandler` **0 变化、0 删除** |

### 隔离编译实测（2026-11-29，已通过）

在 `.review-tmp/gpui-mobile-upstream/`（`git clone --depth 1` @ `7548ebc`，加独立
`[workspace]` 空表，**未进主仓、未改项目任何依赖**）做版本对齐后：

```bash
cargo check --target aarch64-linux-android --lib --no-default-features
# Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.78s
```

对齐共 5 处改动：

| # | 改动 |
| --- | --- |
| 1 | `Cargo.toml` 4 处 `=0.3.10` → `=0.3.14`（`gpui-pre` ×2、`gpui-pre-wgpu` ×2，含 dev-dep） |
| 2 | 去掉 `[patch.crates-io] gpui-pre-wgpu = { path = "vendor/gpui-pre-wgpu" }`（只服务 `offscreen`） |
| 3 | `offscreen = ["gpui_wgpu/offscreen", "dep:image"]` → `["dep:image"]`，首版禁用 `offscreen` |
| 4 | `src/android/window.rs:1405`：`WgpuContext::new(instance, &surface, None)` → 补一个
  `&WgpuSurfaceConfig`（0.3.14 的新签名），**这是唯一的代码改动** |
| 5 | 隔离目录加 `[workspace]` 空表（进主仓后由根 workspace 管理，不需要） |

首轮编译在 wgpu 30 / cosmic-text / accesskit / `gpui-pre-wgpu 0.3.14` 全绿后只报这
1 个 `E0061`；修掉后 `cargo check` 通过（仅剩 `package.homepage is redundant` 的无害警告）。

**残留事项**：占位 `WgpuSurfaceConfig { size: 1×1 }` 只用于 probe surface 选 adapter，
真机阶段要换成实际窗口尺寸；`src/ios/window.rs:771` 有同一处调用，本项目只做 Android，
未验证；上游 `.cargo/config.toml` 的 `RUST_FONTCONFIG_DLOPEN=on` 在 vendor 进主仓后
需在主仓保留，否则 Android 构建可能链接 fontconfig 失败。

### 对决策的修正

路线 **B 不变**（用 GPUI 平台后端、复用现有 UI），但 **P1/P2/P3 的实现方式从「自研 ~120 个
trait 方法 + wgpu surface」改为「集成 `longbridge/gpui-mobile`」**；「数人周~数人月」的
估算作废。P0 已产出的 JNI cdylib / 离线打包链 / 签名脚本仍可复用，但宿主 Activity 要换成
它的 `dev.gpui.mobile.GpuiInputActivity`（host-driven 路径）或 `android-activity` 的 NativeActivity。

剩余待解决的是**集成口径**，不是从零实现：

1. **版本**：crates.io 版 pin 0.3.5 直接冲突；现实路径是用 **GitHub main（0.3.10）vendor
   到仓库**，把 `gpui-pre` / `gpui-pre-wgpu` 改到 `=0.3.14`。
   ⚠️ **下方实测推翻了「补 10 个方法」的说法**：那 10 个新增 trait 方法在 0.3.14
   **全部带默认实现**，一处都不用补；真正要改的代码只有 `WgpuContext::new` 一处。
   main 的 `[patch.crates-io] gpui-pre-wgpu = { path = "vendor/gpui-pre-wgpu" }`
   只服务 `offscreen` feature，首版可禁用该功能并去掉 patch。
   仓库已有 vendored `crates/excalidraw` 的先例，做法一致。
2. **许可证**：`GPL-3.0-or-later OR AGPL-3.0-or-later OR Apache-2.0` 三选一，本仓 MIT。
   需显式选 **Apache-2.0** 分支、随 vendor 带 LICENSE 并在 ADR 记录；
   不选 GPL/AGPL 分支（会改变分发义务）。
3. **features**：crates.io 版 `default` 一次开了 30 个 feature（camera / webview /
   location / …），集成必须 `default-features = false`。
4. **成熟度**：0.1.0、146 下载、README 自称 experimental，且明说
   「Switching to gpui-pre does not complete mobile IME composition, accessibility,
   or the mobile lifecycle hooks」（无障碍后来在 main 上补了）。按实验依赖对待。
5. **不降级整套**：为迁就 0.3.5 把 `gpui-kit` 退回旧版会撤销 2026-11-25 已验收的
   `0.11.0` 整套升级（含 vendored `crates/excalidraw`），违反 ADR 0004 的升级机制，
   **不采纳**。

按 `AGENTS.md` §2.3，「依赖引入或替换（尤其引入重依赖）」与许可证取舍属必须决策事项，
因此**本 ADR 不擅自引入该依赖**；待用户确认集成口径后再修订本 ADR 并实施 P1。

## 集成实施记录（2026-11-30，已验收）

用户裁定：按「集成 gpui-mobile」口径推进到可安装、可截图的安卓包。

### 落地内容

| 项 | 结果 |
| --- | --- |
| vendor | `longbridge/gpui-mobile` main @`7548ebc` → `crates/gpui-mobile/`，`src/` + 对齐后的 `Cargo.toml` + 三份 LICENSE；许可证显式选 **Apache-2.0** |
| 版本 | `gpui-pre` / `gpui-pre-wgpu` 四处 `=0.3.10` → `=0.3.14`；去掉只服务 `offscreen` 的 `[patch.crates-io]`；`default-features = false` |
| 唯一上游代码改动 | `src/android/window.rs:1405` 的 `WgpuContext::new` 补 `&WgpuSurfaceConfig`（0.3.14 新签名）；0.3.10→0.3.14 新增的 10 个 trait 方法全有默认实现，无需补 |
| 环境 | 根 `.cargo/config.toml` 保留 `RUST_FONTCONFIG_DLOPEN=on`，Android 链接 fontconfig 正常 |
| 入口 | `crates/android-bridge` 复用同一 so：`android_main` → `jni::init_platform` → `Application::with_platform(shared.into_rc()).run(...)` → `gpui_kit::init(cx)` → `open_window` 打开 `AppRoot` + `gpui_kit::component::Root`；桌面入口 `main.rs` 未改 |
| 字体 | `crates/app/src/editor/theme.rs` 加 `cfg` 分支：Windows 仍为 `Microsoft YaHei UI` / `Consolas` 逐字节不变；Android 为 `Roboto` / `Noto Sans Mono`（gpui-mobile 的 `CosmicTextSystem::new("Roboto")` 注册名） |
| 宿主 | `android/app/src/main/java/dev/gpui/mobile/GpuiInputActivity.java` + manifest 指向它；P0 的 `MainActivity.java` 已移除；`GpuiPlatformView` 依赖被禁用的 camera/video feature，未引入（只产生无害 `ClassNotFoundException` 警告） |
| 构建 | `scripts/android/{env,build-apk,sign-apk}.ps1` 离线手工链（javac → d8 → aapt2 → 注入 dex/so → zipalign → apksigner） |

### 崩溃定位与转译层补丁（关键）

首次 GPUI 包在 `AppRoot::new` 阶段 SIGSEGV。tombstone 显示
`pc 0xca7a1c` 落在 `gpui_mobile::android::accesskit_adapter::run_callback` 的
**第一条指令**，上一帧是 x86_64 的 `art_jni_trampoline`：

- 该回调由 `env.register_native_methods(... fn_ptr: run_callback ...)` 注册；
- 本机 AVD 是 **x86_64 系统镜像 + `libndk_translation.so` arm64 转译**，
  ART 在宿主 ABI 上直接调用 arm64 函数指针 → `SEGV_ACCERR`；
- 这不是 UI / AppRoot 的缺陷（最小 ProbeView 同样崩在此处），真 arm64 设备不会触发。

**本地补丁**（`crates/gpui-mobile/src/android/accessibility.rs`）：读取系统属性
`ro.dalvik.vm.native.bridge`，非空时在 `accessibility::init` / `update` 提前返回，
跳过 AccessKit 注册；真机该属性为空，上游 TalkBack 行为逐字节不变。

### 窄屏适配补丁

首屏截图暴露欢迎页固定 280px 左栏把右栏压到约 135px，中文逐字换行。
`crates/app/src/onboarding/app_root.rs::render_welcome` 改为接收 `Window`：
宽度 < 720px（与 `AppShell::COMPACT_BREAKPOINT` 一致）时左栏改 144px 高、
右栏占满宽度并缩小内边距；没有已保存仓库时直接省略左栏。桌面宽度路径不变。

### 验收（AVD `Medium_Phone_API_35`）

- `cargo build --release --target aarch64-linux-android -p menghunote-android-bridge` 通过；
  `cargo check -p menghunote-app -p menghunote-android-bridge`（Windows）通过。
- 首版产物（未 strip，用于运行时截图验收）`android/build/out/menghunote-0.2.0-arm64-v8a-signed.apk`，
  111,784,423 B，SHA-256 `C2715D6FBBD33D9225BA3939617B44A7D9F131D583AD0F82FFEDC742985EDEA7`；
  **已被下方裁剪版取代**，但代码与裁剪版一致（只差符号表）；
  `zipalign -c -p 4` 通过，`apksigner verify` v2/v3 为 true；debug 证书仅自装。
- `adb install -r` Success；启动后进程常驻，无 FATAL/PANIC；日志确认
  `native bridge 'libndk_translation.so' active — skipping AccessKit registration`。
- 截图：`.review-tmp/android-app-root-final.png` = 欢迎页三张卡片完整可读；
  `.review-tmp/android-app-root-final-2.png` = 点击「新建本地仓库」后卡片展开、
  路径框显示 `/data/user/0/com.menghunote.app/files/...`、「创建并打开」按钮可用，
  触摸事件链路有效。
- 模拟器中系统弹出的「Try out your stylus」触控笔引导与其余浮动菜单属于 AVD 系统 UI，
  点 Cancel / 空白处即消失，非应用界面。

### 仍未做

P3 长文本 IME 组合输入真机实测、P4 `filesDir` 持久化与真实 vault 在 GPUI 界面中的
读写、P5 真机安全区/DPI 验收、release 签名密钥与包体裁剪（当前 so 未 strip，~111 MB）、
`src/ios/window.rs` 的同签名调用未验证。

### 包体裁剪（2026-11-30 续）

用户取消模拟器后台任务后不再启动 AVD；以下均为静态验收。

`scripts/android/build-apk.ps1` 在 Release 打包时新增 `-NoStrip` 可选开关：
默认把 Cargo 产出的 `.so` **复制到 `android/build/native/` 后用 NDK
`llvm-strip --strip-unneeded` 裁剪**，并用 `llvm-nm -D` 断言
`android_main` 与 `Java_dev_gpui_mobile_GpuiInputActivity_nativeIme` 仍在动态符号表中。
原 `target/aarch64-linux-android/release/*.so` 不改动，保留崩溃符号化能力。

- `.so`：111,754,496 B → 78,260,264 B（106.6 MiB → 74.6 MiB）；
  ELF64 / AArch64 / `DYN`，JNI 导出符号 5 个全部保留。
- 最终签名 APK `android/build/out/menghunote-0.2.0-arm64-v8a-signed.apk`：
  **78,287,335 B**，SHA-256
  `CA1C503BAE434928069FDDD162B696AF7B4BEE1BAA211E5BC353FBB47FD415DF`。
- `aapt2 dump badging`：`com.menghunote.app` / 0.2.0 / minSdk 26 / targetSdk 34 /
  `launchable-activity=dev.gpui.mobile.GpuiInputActivity`；
  `zipalign -c -p 4` 通过；`apksigner verify` v2=true / v3=true（minSdk 26 下 v1 跳过）。
- 从 APK 内解出的 `.so` 重新 `llvm-nm -D` 验证 JNI 符号齐全。
- **注意**：运行时截图验收用的是裁剪前的 `C2715D6F…` 包；裁剪版只做静态验收，
  未在模拟器重装（用户已取消模拟器任务），真机首次安装时建议再跑一次启动检查。

发布分发仍必须换掉 debug 证书：`sign-apk.ps1` 已支持 `-Keystore/-Alias/-StorePass/-KeyPass`，
密钥不入库；当前签名为 `C=US, O=Android, CN=Android Debug`，仅供自装。

> 本节记录的是 2026-11-30 当时的裁剪版包；之后手写笔版、提交前整理版又各重出过，
> 最终交付包的体积与哈希见 [ADR 0037](0037-tablet-and-stylus.md)。

## 2026-12-15：随 gpui-kit 1.0.0 迁到官方 GPUI 0.3.0

`gpui-kit 1.0.0` 的默认后端从 `gpui-pre 0.3.16` 换成官方独立发布的
`gpui 0.3.0`（`gpui_platform` / `gpui_platform_ios` / `gpui_renderer_wgpu` 同步为
`=0.3.0`）。官方 `gpui_platform` 尚无 Android 后端，因此 vendored
`crates/gpui-mobile` 继续提供 Android 的 `Platform` 实现，但内核改为官方
`gpui 0.3.0` + `gpui_renderer_wgpu 0.3.0`（Cargo 里用 `gpui_wgpu` 别名保持源码路径）：

- `gpui-pre-mobile` 包名保持不变以缩小改动面，内部四处 `gpui` pin 改为官方
  `gpui = "=0.3.0"`，`gpui_wgpu` 改为 `gpui_renderer_wgpu = "=0.3.0"`；
- 官方 `gpui 0.3.0` 依赖 `accesskit 0.24.1`，`accesskit_android` 从 `0.9.1`
  **回退到 `0.7.5`** 以对齐同一条 `TreeUpdate`/Handler 类型路径；0.7.5 与 0.9.1
  的 public API 与 Java/dex 字节此前已核对一致；
- `PlatformAtlas` 新增 `take_glyphs_invalidated`（0.3.16 已要求 `remove_where` /
  `texture_bytes`，vendored 的 Android/iOS `FallbackAtlas` 一并补齐）；
- iOS 侧同步修复：`WgpuContext::new` 补 `&WgpuSurfaceConfig`、`wgpu` 30 → 31.0.1、
  `ShapedGlyphs::with_capacity`、默认窗口改用异步 `open_window` 任务；
- 跨目标验证：`cargo check -p gpui-pre-mobile --target aarch64-linux-android` 与
  `--target aarch64-apple-ios` 均通过；宿主桌面 `cargo check -p gpui-pre-mobile`
  通过。完整 Android APK 仍需在带 NDK 的构建机复验（本机缺 NDK，android-bridge
  的 C 依赖在 `cargo check` 阶段即失败于缺少 `aarch64-linux-android-clang`）。

## 2026-12-21：官方 GPUI 0.3.0 下 Android 启动闪退修复

**现象**：0.4.0（`gpui-kit 1.0.0` / 官方 `gpui 0.3.0`）APK 在 Android 上打开即退出，
画面黑屏或直接回到桌面。模拟器 `Medium_Phone_API_35` 复现 logcat：

```
W/menghunote: gpui::text_system: failed to load font Font { family: "DejaVu Sans Mono", … }
E/menghunote: PANIC at gpui-0.3.0/src/text_system.rs:629:13:
failed to resolve font 'DejaVu Sans Mono' or any of the fallbacks:
.ZedMono, .ZedSans, Helvetica, Segoe UI, Ubuntu, Adwaita Sans, Cantarell, Noto Sans,
DejaVu Sans, Arial
```

### 根因 1：GPUI 固定回退链在 Android 上一个族都不存在

`gpui-component 1.0.0` 初始化主题时（`gpui_kit::init` 内 `Theme::change`）探测默认等宽族
`DejaVu Sans Mono`（非 macOS / Windows 的默认值）。GPUI 0.3.0 的 `resolve_font` 对解析
不到的族名**直接 panic**，而它的固定回退链（`.ZedMono → .ZedSans → Helvetica → Segoe UI →
Ubuntu → Adwaita Sans → Cantarell → Noto Sans → DejaVu Sans → Arial`）在 Android 全空：
`gpui-mobile` 只装载 `/system/fonts` 下的 `Roboto` / `Droid Sans` / `Droid Sans Mono` 等
真实族名。0.3.0 之前启动路径没有触发这段默认等宽探测，所以只在画布阶段暴露（见 ADR 0037）。

**修复**：新增 `crates/gpui-mobile/src/android/text_system.rs` 的 `AndroidTextSystem` 包装
`CosmicTextSystem`，仅覆写 `PlatformTextSystem::font_id`，在解析前做族名别名：

- 等宽类（`DejaVu Sans Mono`、`monospace`、`Noto Sans Mono`、`Consolas`、`Menlo`、
  `Cascadia Mono/Code` 等）→ `Droid Sans Mono`（缺失时退 `Roboto`）；
- 比例类（`Noto Sans`、`DejaVu Sans`、`Helvetica`、`Arial`、`Segoe UI`、`Ubuntu`、
  `Adwaita Sans`、`Cantarell`、`Microsoft YaHei UI`）→ `Roboto`。

因此任何未知族都会沿 GPUI 回退链落到 `Helvetica → Roboto` 而非 panic；同时
`DejaVu Sans Mono` 解析为 `Droid Sans Mono`，而探测用的不存在的族落到 `Roboto`，
gpui-component 的字体探针会判定默认等宽可用并保留、等宽语义不丢。**不**别名
`.ZedMono` / `.ZedSans` / `Lilex` / `IBM Plex Sans`（否则探测族与默认等宽解析成同一字体会把
主题等宽族退成 `.SystemUIFont`）。

### 根因 2：`flush_main_thread_tasks` 持平台状态锁执行队列任务导致首帧自锁

修掉字体后进程不再退出，但停在 `NATIVE_INITIALIZED = true` 后：`android_main` 0% CPU、
无心跳、画面全黑。官方 GPUI 0.3.0 把 `App::open_window` 改成异步任务，首帧
`window.draw` 在 `platform.flush_main_thread_tasks()` 里同步执行；而
`AndroidPlatform::flush_main_thread_tasks` 原来是 `self.state.lock().dispatcher.flush_main_thread_tasks()`，
执行任务期间一直持有平台 `state` 互斥锁。绘制/建视图回调 `Platform::text_system()` 等方法
再次请求同一把锁，形成自死锁。

**修复**：先 `let dispatcher = self.state.lock().dispatcher.clone();` 释放锁，再
`dispatcher.flush_main_thread_tasks();`；同时去掉只被测试使用的 `AndroidPlatform::text_system`
固有方法，测试改走 `Platform::text_system`。

### 验证（AVD `Medium_Phone_API_35`，`-gpu host` + AMD Vulkan）

- 清空应用数据冷启动：正常显示欢迎页（新建/打开/同步远程仓库三入口），无 panic；
- 保留已有实例数据启动：直接打开原画布并渲染内容，底部心跳持续
  （`run_event_loop: heartbeat … init_done=true, active=true`）；
- logcat 仅剩 `gpui-kit-font-that-is-not-installed` 的探测警告（已由回退链解析到 Roboto，
  不 panic）与随包 emoji 字体缺失警告；进程稳定存活；
- 最终签名包 `android/build/out/menghunote-0.4.0-arm64-v8a-signed.apk`
  （78,394,781 B，SHA-256 `9281422D3E001D860D2066EAACE8D7C581BA4496E695F1DBF4B6A6D517C0691C`）；
- 模拟器复验通过；荣耀真机待用户复验。
