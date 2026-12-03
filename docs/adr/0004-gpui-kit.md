# ADR 0004：UI 层切换到 GPUI Kit（2026-11-10）

- 状态：**已接受**（人类拍板 C）
- 决策者：人类（产品负责人）；输入来自 GPT 评估 + 编译探针
- 影响范围：仅 `crates/app` 的 GPUI 依赖与平台入口；`crates/text`、`crates/editor`、`crates/storage` **不受影响**

## 背景

当前 UI 基线是 `gpui-unofficial 1.27` + `gpui-platform-gpui-unofficial 1.27.0`（AGENTS §1）。
出现的新选项是 [**GPUI Kit**](https://github.com/longbridge/gpui-kit)（`gpui-kit 0.10.0`，2026-11-09）：
75+ 组件、UI 集成测试、无障碍、docking/表格/webview 等能力，自带 `<Editor>`、markdown 等示例。

关键事实（已核实）：

| 包 | 来源 | 说明 |
| --- | --- | --- |
| `gpui-unofficial 1.27.0` | `gpui-archipelago/gpui-unofficial` 再发布 Zed 主干 | 2026-11-04，68,744 行 |
| `gpui-pre 0.3.12` | **`zed-industries/zed` 快照 `d2a4fb6`** | 2026-11-09，70,193 行 |
| `gpui-kit 0.10.0` | longbridge meta crate | 门面 = `gpui-pre` + `gpui-base` + `gpui-component`（+assets） |

- 两者同源，只差约一周 Zed 提交；**类型互不兼容，不能混用**，只能整体替换。
- 探针（隔离 worktree，见 `task-51`）结论：`gpui-kit` 用 Cargo 别名 `gpui = { package = "gpui-kit" }` 接入后，
  **错误分类：缺失符号 1 处（平台入口）、签名变化 0、trait 不匹配 0、平台层差异 0**；
  唯一代码改动是 `gpui_platform::application()` → `gpui::platform::application()`；
  冷构建 5m39s，窗口能起，标题/样式/投影/侧栏/状态栏渲染正常。

## 选项

- **A 维持 `gpui-unofficial`**：零迁移成本；但组件、UI 测试、无障碍都要继续手搓。
- **B 只换 `gpui-pre`（跟 Zed 主干）**：同样 1 行平台入口；不带来组件，只增加回归面，**收益不足**。
- **C 换 `gpui-kit` 门面**：多拉 `gpui-base/component/assets`，换来组件生态与测试基座；迁移成本经探针证明为"重命名级"。

## 结论

**选 C**：切到 `gpui-kit 0.10.0`，**精确 pin**（`=0.10.0`），不跟随每周自动升级。

理由：

1. 探针证明迁移是**纯重命名 + 1 行平台路径**，人工预算 0.5–1 天，远低于 GPT 设定的"≤1 周"门槛；
2. 后续搜索、设置、标签页、对话框都需要输入框/列表/对话框等组件，Kit 可直接复用，避免继续手搓；
3. 现在换最便宜——`app` 才 8 千行，越晚越贵。

## 落地

1. `crates/app/Cargo.toml`：
   ```toml
   # 依赖别名保持代码里 `gpui::` 路径不变（gpui-kit 是 gpui-pre 的门面）
   gpui = { package = "gpui-kit", version = "=0.10.0" }
   ```
   删除 `gpui-unofficial` 与 `gpui-platform-gpui-unofficial`。
2. `crates/app/src/main.rs`：`gpui_platform::application()` → `gpui::platform::application()`。
3. `crates/text`、`crates/editor`、`crates/storage` **一行不改**（无 GPUI 依赖）。
4. 更新 AGENTS §1 依赖基线；保留旧分支/`backup/main-wip-20261110` 供回退。

## 验收门（全部通过才合并 `dev`）

- 三绿：`fmt` / `clippy --all-targets -D warnings` / `test --all`；
- 依赖树只剩目标血脉（无 `gpui-unofficial`）；
- 全部 UI smoke 场景：menu / delete / rename / projection / displayedit / cursorkeys / blockcaret / export；
- **人工真机**：微软拼音（预编辑、候选窗、上屏、`Esc`、组合期切焦点、undo 无残留）、方向键/退格/选区、
  `DPI 100% / 150%` 各一次、多文档切换；
- 记录冷/热启动耗时与内存粗对比（不设硬门槛，仅记录）。

## 后果与风险

- **好处**：可直接用 `gpui-component` 的输入框/列表/对话框/树/表格/docking/测试基座；`gpui-base` 的文本与布局原语可用。
- **风险**：
  - `gpui-kit` 是 longbridge 的**周更**包且 pin 死 `gpui-pre` 快照；升级需整体对齐，**禁止**只升一层；
  - 依赖图更大（`gpui-base`/`gpui-component`/assets），冷构建时间上升（探针 5m39s）；
  - 探针只证明"能编译、能起窗、能画"，**IME/DP/选区几何必须真机逐项复核**；
  - 若出现无法接受的回归，回退方式 = 恢复两条依赖 + 一行平台入口（`git revert` 即可）。
- **不在本次范围**：把自研投影编辑器替换成 Kit 的 `<Editor>`（语义不同：它不处理"隐藏标记"）。

## 相关

- 探针报告：`task-51`（隔离 worktree `../menghunote-kit-probe`，分支 `probe/gpui-kit`，未合并）；
- GPT 评估：推荐"隔离风险验证、主线不动"；本次探针证明迁移成本极低后，人类拍板整体切换。

## 追加（2026-11-11）：组件能力边界——**文本输入必须自绘**

真机验收发现：开着微软拼音时，搜索浮层的文字输入**完全无响应**，`Esc` 也被输入法消费。

根因（已核源码，不是猜测）：**`gpui-component 0.10.0` 与 `gpui-base 0.10.0` 中
`impl EntityInputHandler for …` 为 0 处**——组件的 `Input`/`TextInput` 只处理键盘事件，**没有 IME 集成**。
GPUI 的输入法链路要求焦点实体实现 `EntityInputHandler`（本项目 `RenameInput` 就是这样做的，
并已被微软拼音真机验证）。

结论与约束：

- **文本输入类控件一律自绘**（复用 `RenameInput` 的 UTF-16 / preedit / caret 做法），
  不要把 `gpui-component` 的 `Input` 用在需要输入法的地方；
- `gpui-component` 仍可用于**无输入法需求**的组件（列表、表格、对话框、菜单、docking 等）；
- 自动化用 `WM_CHAR` 注入**绕过 IME**，因此"自动化能输入"**不能**作为 IME 可用的证据；
  涉及输入法的改动必须真机验（这是本项目第二次踩到"自动化覆盖不到输入法"）。

## 2026-11-19 升级记录

按本 ADR 的升级规则，从 `gpui-kit 0.9.1` 升到 **0.10.0**（只改 kit 版本，让 cargo 重解整套）：

- `gpui-kit` / `gpui-base` / `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` = 0.10.0；
- `gpui-pre` 仍由 kit 精确 pin 在 **0.3.12**；
- `gpui-fast*` 0.1.14 → 0.1.17；
- 业务代码零改动，`cargo check`/clippy/app 测试通过；Windows 真机 UI smoke 待验收。

## 2026-11-25 升级记录：0.10.0 → 0.11.0

按本 ADR 的升级规则，只改 kit 版本 + excalidraw vendored pin，让 cargo 重解整套：

- `gpui-kit` / `gpui-base` / `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` = **0.11.0**；
- `gpui-pre` 由 kit 精确 pin 到 **0.3.14**（Zed 快照 `f126950`）；`gpui-fast*` 0.1.17 → 0.1.19；
- `crates/app` 两处 `gpui = { package = "gpui-kit", version = "=0.11.0" }`（普通 + `test-support` dev 依赖）；
- **`crates/excalidraw`（vendor `gpui-excalidraw 0.1.9`）两处 `gpui-kit` pin 同步改为 `=0.11.0`**
  （普通 + dev 依赖），与 app 共享同一份 lock；否则会出现两套 GPUI 类型；
- 业务代码：`gpui-pre 0.3.14` 新增 `impl<T: Element> IntoElement for T` blanket impl，
  `crates/app` 中 4 处手写 `impl IntoElement for …Element`（`EditorElement` / `FormInputElement` /
  `SearchElement` / `RenameElement`）与之冲突，已删除（原实现就是 `self`），并在原处留注释；
- **命中行为修正**：0.3.14 起覆盖层 `occlude()` 会真正拦下点击（0.3.12 下 mouse-up
  还会落到遮罩下方，等于「关闭设置页 + 同时点到下层」）。依赖该漏点行为的测试已改为
  先 `close_settings` 再操作下层：`dev_identity`（侧栏切文档）、`dev_sync_intents`
  （点正文 / 右键目录）、`dev_sync_adoption`（点正文聚焦）、`dev_sync_sync_once`
  （侧栏新建 / 切文档）、`dev_sync_publish`（侧栏新建）。产品侧行为不变：设置页就是
  模态，点背景只关闭设置；
- `gpui-kit 0.11.0` 新增可选 `gpui-fast` 后端（默认不启用，本项目继续走 `gpui-pre`）；
  `gpui-base` / `gpui-component 0.11.0` 的公开项相对 0.10 只有新增，未影响本仓调用点；
- 未改 storage/schema/sync/relay/wire；`About` 文案的 `GPUI Kit 0.11.0` 中英同步；
- 验证（Linux 本机）：`cargo check -p menghunote-app --all-targets --features dev-sync` 通过；
  app 默认 **1043** / `--features dev-sync` **1194** / `--no-default-features` **875**（0 failed）；
  `crates/excalidraw` **301**（16 suites，0 failed）；workspace（除 app/excalidraw）**2217**；
  `cargo fmt` / `clippy --all-targets -D warnings` 干净（见提交说明）；
- **Windows 真机 UI smoke（IME/DPI/窗口/画布点哪画哪/工具栏观感）仍需用户验收**。

## 2026-12-03 升级记录：0.11.0 → 0.12.0

按本 ADR 的升级规则，只改 kit 版本 + 各处 vendored pin，让 cargo 重解整套：

- `gpui-kit` / `gpui-base` / `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` = **0.12.0**；
- `gpui-pre` 由 kit 精确 pin 到 **0.3.15**（Zed 快照 `a36d485`）；`gpui-fast*` 0.1.19 → 0.1.20
  （可选后端**未启用**，仍走 `gpui-pre` 语义；0.12.0 起 `gpui-pre` 本身变成默认开启的 feature，
  默认 feature = `gpui-pre` + `component` + `assets` + `x11` + `web-threads`，`web-threads`
  只影响 `gpui_web`，桌面无行为变化）；
- `crates/app` 两处 `gpui = { package = "gpui-kit", version = "=0.12.0" }`（普通 + `test-support` dev 依赖）；
- **`crates/excalidraw`（vendor `gpui-excalidraw 0.1.9`）两处 pin 同步改为 `=0.12.0`**；
  **`crates/gpui-mobile`（`gpui-pre` / `gpui-pre-wgpu` 四处）与 `crates/android-bridge`
  （`gpui-pre` / `gpui-kit` 两处）同步到 `=0.3.15` / `=0.12.0`**——否则 lock 里会出现两套
  `gpui-pre`（两套 `Element`/`Entity` 类型）。实测 `cargo tree -i gpui-pre` 只有 **0.3.15** 一套；
- **`crates/gpui-mobile` 的 Android `accesskit_android` 0.7.5 → `0.9.1`**：`gpui-pre 0.3.15`
  精确依赖 `accesskit 0.25.2` / `accesskit_consumer 0.39.2`（0.3.14 是 0.24.x），而 0.7.5
  钉 `accesskit 0.24.1` → lock 里两套 `accesskit`。vendored 的 accesskit 注入层
  （`crates/gpui-mobile/src/android/accesskit_adapter.rs`）在同一条路径上既用
  `gpui::accesskit` 的 `TreeUpdate` / Handler，又用 `accesskit_android::Adapter`，跨版本
  必然类型不匹配（Android 编译失败；Linux 桌面因 cfg 掉该模块而不报）。0.9.1 的
  `accesskit` / `accesskit_consumer` 要求正好是 0.25.2 / 0.39.2，实测
  `cargo tree --target aarch64-linux-android -p gpui-pre-mobile` 的 Android 图里两者各只有一套；
  已核对 0.7.5 → 0.9.1 的 public API 与 Java/dex 字节（`Delegate.java` / `classes.dex` 哈希）
  完全一致，因此只改依赖、vendored 注入层与 dex 不动；
- 业务代码：**零改动**。0.3.14 → 0.3.15 的公开 API 只有新增（`App::text_scale_factor` /
  `App::on_text_scale_factor_change`、`Animation::with_steps`、`Window::request_keyed_measured_layout`、
  `App::is_read_without_view`），删除项都是 `pub(crate)` 或测试专用；`WgpuContext::new` /
  `WgpuSurfaceConfig` 签名未变（Android 侧只需改 pin）；
- 传递依赖被动升级：`resvg` / `usvg` 0.46 → 0.49、`notify` 8 → 9、`imagesize` 0.14 → 0.15，
  新增 `harfrust` / `tiny-skia 0.12`；`crates/excalidraw` 自己 pin 的 `resvg 0.45.1` 不动
  （vendored 源码保持原样，lock 里两套 resvg 属既有状态）；
- 未改 storage/schema/sync/relay/wire；`About` 文案中英 `GPUI Kit 0.12.0` 同步；
- 验证（Linux 本机，`--offline`）：`cargo check -p menghunote-app --all-targets`（默认 /
  `--features dev-sync` / `--no-default-features`）、`-p gpui-excalidraw --all-targets`、
  `-p gpui-pre-mobile`、`-p menghunote-android-bridge` 全部通过；
  测试 app 默认 **1298** / `--features dev-sync` **1468**（6 ignored，真实 TLS 用例）/
  `--no-default-features` **1078** / `gpui-excalidraw` **468** / 其余 workspace **2362**（7 ignored），
  0 failed；`cargo fmt --all -- --check` 与 `clippy --workspace --all-targets -D warnings` 干净；
- **Windows 真机 UI smoke（IME/DPI/窗口/画布点哪画哪/工具栏观感）仍需用户验收**；
  Android 目标本机无法交叉编译，已静态核对 `WgpuContext::new` / `WgpuSurfaceConfig` 签名未变，
  仍需在 Android 构建机复验。
