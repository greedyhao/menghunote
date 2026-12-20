# menghunote

基于 [GPUI](https://gpui.rs/) 的**桌面端优先**笔记软件，**Windows 为首要平台**，使用 Rust 开发。

编辑器采用 **Typora 式原位所见即所得**：编辑器里的文本就是 Markdown 源码，`**` 等语法标记真实存在、默认隐藏，光标进入时才显现。**SQLite 单库（WAL）是持久化的唯一真源**，Markdown 只做单向导出，不做外部文件编辑或监听。

> 这是个人/实验性项目。端到端加密同步与自建 relay 已实现并默认启用同步 UI；真实 relay TLS 已有 Linux 验收（2026-11-27），但按 [`AGENTS.md`](AGENTS.md) §8：Windows DPAPI / 系统信任根组合、多设备真机仍待验，**不打生产 tag**，请勿用于生产数据。
>
> [`AGENTS.md`](AGENTS.md) 是本仓库的**行为契约**，优先级高于任何临时指令；架构取舍、依赖基线、当前状态与协作纪律都以它为准。

## 主要功能

| 领域 | 已实现 |
| --- | --- |
| 编辑 | 源码投影 WYSIWYG（隐藏标记 / caret 进入显现）、语义样式、按块渲染（标题字号、代码块等宽、可变行高）、表格对象（增删行列、单元格就地编辑、行内 Markdown、拖拽重排）、任务列表、列表 Tab/Shift+Tab、属性类型与历史值补全、IME 输入闭环、撤销/重做、常用快捷键 |
| 组织 | 侧栏笔记树与文件夹、多文档切换、目录折叠、行内重命名（F2 / 右键）、拖拽移动、多选与整组拖拽、右键新建/两步删除、文件夹递归删除、仓库（vault）新建与切换、回收站、笔记本地编辑历史、模板/日记 |
| 检索 | `Ctrl+K` 全文检索（Tantivy + 中文分词）、结果总数、大小写与整词开关、重建进度条、按笔记分组折叠、多行摘要、跳转命中行 |
| 富内容 | 图片/附件粘贴与拖放（内容寻址去重、整篇引用对账）、Markdown 链接点击打开、Wiki 双链 `[[Note]]` 与反向链接、关系图谱、Mermaid 预览、代码块语法高亮、Excalidraw 画布笔记（`.excalidraw`，触摸/手写笔仲裁）、普通笔记 `![[note]]` 只读转写、Bases 数据库（表格/卡片/列表/看板）、YAML frontmatter 属性面板 |
| 外观与扩展 | 应用级主题（浅色 / 深色 / 跟随系统）、中英 i18n、第一方插件（模板 / 日记）、设置分类导航、快捷图标栏、侧栏排序 |
| 同步 | 端到端加密同步（HPKE / Ed25519 / Argon2id / 恢复码、设备吊销、密钥轮换、设备改名、checkpoint 快速追赶）、自建 relay（多 vault、邀请链接、双签审批）、自动同步两阶段持闸、跨轮控制链/token 缓存、分片/页/UPDATE/ASSET 预取、整库导出 Markdown |
| 工程质量 | 原生 headless UI 测试（`#[gpui::test]`）、进程内 relay e2e、golden vector / wire 契约测试、Windows UI 冒烟脚本 |

## 技术栈

| 层 | 选型 |
| --- | --- |
| UI | **`gpui-kit =1.0.0`**（门面：官方 `gpui 0.3.0` + `gpui-base` + `gpui-component`），平台入口 `gpui::platform::application()`；精确 pin，升级必须整套对齐（见 ADR 0004） |
| 语言 / 构建 | Rust edition 2021，Cargo workspace（16 个 crate） |
| 存储 | SQLite 单库 WAL（`rusqlite` bundled）+ Loro 分区 CRDT；本地明文，Markdown 单向导出 |
| 检索 | Tantivy 0.27 + cang-jie `ForSearch`（索引可丢弃、可从 SQL 重建） |
| Markdown | `pulldown-cmark` 语义扫描、syntect 只读语法高亮、merman Mermaid 渲染 |
| Bases | `bases-core` 表达式引擎（零 IO）+ `bases-query` 查询/写回层；`.base` 配置与 Obsidian 1.15.1 对齐（ADR 0027） |
| 画布 | vendor 的 `gpui-excalidraw 0.1.9`（MIT，见 [`crates/excalidraw/README.md`](crates/excalidraw/README.md)） |
| 同步 / 加密 | `sync-proto` CBOR wire 契约、HPKE / Ed25519 / Argon2id / XChaCha20-Poly1305、rustls + axum relay；见 [`crates/relay/README.md`](crates/relay/README.md) |

## 快速开始

### 前置条件

- **Windows 桌面**（首要平台；macOS / Linux 仅在架构上预留，不为未落地平台提前抽象）。
- Rust stable（edition 2021）、MSVC 构建工具、可用的 C 编译器（`libsqlite3-sys` 用 `bundled` 编译 `sqlite3.c`）。
- 首次构建会编译整棵 GPUI 依赖树，耗时较长；`target/` 体积很大（仓库 `.gitignore` 已排除）。

> `Cargo.toml` 里对 `libsqlite3-sys` / `stacker` / `zstd-sys` / `ring` 关掉了 dev 调试信息，并为 dev 设了 `debug = "line-tables-only"`：这是本机 `cl.exe` 的 D8050 问题与测试二进制体积的实测规避，**不要随手删**；原因写在 `Cargo.toml` 注释里。

### 构建与运行

```bash
# 默认构建（default = ["sync-ui"]，启动进入 AppRoot 同步向导）
cargo build -p menghunote-app
cargo run   -p menghunote-app

# 不带同步 UI 的编辑器（旧 dev vault 入口，适合编辑器/IME 冒烟）
cargo build -p menghunote-app --no-default-features

# dev 专用同步能力（localhost relay / V2 管理实验 UI；正式构建不得启用）
cargo build -p menghunote-app --features dev-sync
```

### 验证（提交前三绿）

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

> **当前验证基线（2026-11-28，Linux）**：`cargo fmt --all -- --check` 与
> `cargo clippy --workspace --all-targets -- -D warnings` 通过；app 默认 / `--features dev-sync`
> 与其余 workspace 测试均 0 failed。真实 TLS 验收用例默认 `#[ignore]`，需要按
> [`docs/notes/real-tls-acceptance-20261127.md`](docs/notes/real-tls-acceptance-20261127.md)
> 提供票据/实例环境。

UI 改动另需按 [`scripts/README.md`](scripts/README.md) 跑 `ui_smoke.ps1` 做 Windows 真机验证——单元测试证明不了光标形状、候选窗位置、选区像素。

## workspace 结构

| crate | 职责 |
| --- | --- |
| `crates/app` | 应用壳、侧栏、设置、同步 UI、主题、插件、headless 测试 |
| `crates/editor` | 编辑器内核：语义扫描、投影映射、光标/选区、块级布局 |
| `crates/markdown` / `crates/text` | Markdown 语义层 / 文本坐标与范围（四坐标唯一实现） |
| `crates/storage` | SQLite 真源、投影表、CRDT 会话、只读快照与同步桥 |
| `crates/bases-core` / `crates/bases-query` | Bases 表达式引擎（纯语义）/ 只读查询与视图写回计划 |
| `crates/search` | Tantivy 索引管理器（代目录发布、启动对账、增量事件） |
| `crates/sync-proto` | 冻结的 CBOR wire / golden vector / 控制链契约 |
| `crates/sync` | 同步引擎、密钥与设备身份、加密中继客户端 |
| `crates/relay` | 自建密文中继（生产二进制 + admin CLI） |
| `crates/dev-relay` | 仅测试用的进程内 relay harness（`publish = false`） |
| `crates/guide` | 开发期文档工具：生成用户手册与 SVG 界面图（`publish = false`，不进产品二进制） |
| `crates/i18n` / `crates/plugin-api` | 纯基础设施：本地化 catalog / 插件 manifest 契约 |
| `crates/excalidraw` | vendor 的 Excalidraw 视图（MIT） |

依赖方向见 [ADR 0003](docs/adr/0003-module-boundaries.md)：`app → editor/storage/text/gpui/sync/i18n`（可依赖 `plugin-api`）；`editor → storage/text`；`storage → text`；`bases-query → bases-core + storage + markdown`；反向不允许。

## 文档导航

| 位置 | 内容 |
| --- | --- |
| [`AGENTS.md`](AGENTS.md) | **行为契约**：项目定位、模型/委派路由、依赖基线、当前状态、协作与提交纪律。优先级最高 |
| [`CHANGELOG.md`](CHANGELOG.md) | 版本发布记录：发布日期与各版本更新摘要（Keep a Changelog / SemVer） |
| [`docs/adr/`](docs/adr/) | 34 篇架构决策记录（「为什么这样做」），不作为操作手册 |
| [`docs/notes/`](docs/notes/) | 阶段性研发记录、功能说明、历史整理账本 |
| [`docs/notes/backlog-20261128.md`](docs/notes/backlog-20261128.md) | 2026-11-28 项目盘点与待开发需求分级 |
| [`docs/guides/`](docs/guides/README.md) | 可操作指南：用户手册（[`user-manual.md`](docs/guides/user-manual.md)，界面图由 `cargo run -p menghunote-guide` 生成）与部署指南 |
| [`docs/notes/guide-pipeline.md`](docs/notes/guide-pipeline.md) | 用户手册生成流水线：为什么不用 headless 截图、怎么重生成、界面改了怎么办 |
| 评审结论 | 不单独设目录，直接并入对应 [ADR 0006](docs/adr/0006-sync-v1.md) §28/§31/§35；一次性评审材料不入库，见 `AGENTS.md` §3.1 |
| [`docs/outdated/`](docs/outdated/README.md) | **已作废 / 被取代**文档的归档，仅用于追溯，不作当前状态依据 |
| [`scripts/README.md`](scripts/README.md) | 开发期自动化脚本（UI 冒烟等） |

2026-11-22 文档整理时，Phase 1A/1B 期间生成的一次性评审稿与代码快照（约 8.1 MB）已删除；正式评审结论已并入对应 ADR。

## 分支与历史

- **当前版本 `0.4.0`（2026-12-20，annotated tag `0.4.0`）**：`Cargo.toml` 的 `[workspace.package] version` 由 `0.3.0` 升为 `0.4.0`，16 个 `menghunote-*` crate 通过 `version.workspace = true` 继承；设置页 About 由 `env!("CARGO_PKG_VERSION")` 自动显示。发布摘要见 [`CHANGELOG.md`](CHANGELOG.md)；`0.3.0`（lightweight `a60410a`）、`0.2.0` 与指向云端基座 `d52f841` 的 lightweight tag `0.1.0` 均未移动。**仍非生产放行版本**，请勿用于生产数据。
- **`0.4.0` 主要变化**：`gpui-kit` 升至 `1.0.0` 并迁到官方 GPUI `0.3.0` 内核，关于页版本改为构建期读 `Cargo.lock`；新增由代码生成的用户手册与矢量界面图；补齐 Linux 真实 TLS 的 P0 同步异常矩阵验收；修复嵌入 `.base` 表格高度与滚动跟随；清理测试硬编码与过期文档。
- **`main`** 是开发主线：2026-11-22 从零重建为 **30 组主题语义提交**（独立 root）；2026-11-28 以 `origin/main` / tag `0.1.0` 为云端基座，把其后 **161 个提交整理为 29 组语义提交**；2026-12-06 再以 `origin/main` = `b3939c3` 为基线，把其后 **33 个未推送提交整理为 8 组语义提交**（历史整理后 `main` 共 71 个提交 / ahead origin 8）；2026-12-20 以 `origin/main` = tag `0.3.0`（`a60410a`）为基线，把其后本地提交整理为 **5 组语义提交**，随后发布 `0.4.0`（当前 `main` 共 **78 个提交**，发布前 ahead origin 6）。`origin/main` 是祖先，后续 push 为快进、无需 force。
- 6 个早期 annotated tag（`v0.1-slice6` … `v0.5-sync-web`）与 `0.2.0`、`0.3.0` 均未移动。
- 逐组映射、tag 状态与验证结果见 [`docs/notes/history-rewrite-20261122.md`](docs/notes/history-rewrite-20261122.md)；2026-11-28 与 2026-12-06 两次的组映射见各语义提交的 message。

## 开发约定（摘要）

- 提交前 `cargo fmt` + `clippy --all-targets -- -D warnings` + `test` 三绿；Lead 亲自跑构建与测试，review 一律看 `git diff`。
- 一次提交只做一件事；提交信息用中文讲清「为什么」。禁止 `git commit --amend` 或改写他人历史。
- **UI / 交互类改动必须先 Windows 真机验证再提交**；未验证的改动用 `wip:` 前缀，验证通过后再补正式提交。
- 发布点用 annotated tag 标记，只打「已被真人验过」的状态。
- 平台相关代码收敛在 `#[cfg(target_os = "...")]` 或 `platform/` 模块，业务层不得出现平台分支。
- `target/`（体积很大）与本地 vault 不入库。

完整规则见 [`AGENTS.md` §3 协作纪律](AGENTS.md)。
