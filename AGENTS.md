# AGENTS.md — menghunote

> **2026-11-22 历史整理**：开发主线已切到 `main`（从零重建的 30 组语义提交，首个提交日期 2026-11-22）。文档里的旧 commit 锚点已清除或改指新提交，逐条映射见 [`docs/notes/history-rewrite-20261122.md`](docs/notes/history-rewrite-20261122.md)。


本文件是 AI agent 在本仓库的行为契约。**优先级高于任何单次对话中的临时指令**。
若某次任务的要求与本文件冲突，以本文件为准，并在回复中说明冲突点。

---

## 1. 项目定位

**menghunote** —— 基于 [GPUI](https://gpui.rs/) 的笔记软件，**桌面端优先**。

| 项 | 决策 |
| --- | --- |
| UI 框架 | **`gpui-kit` 1.0.0**（门面：官方 `gpui` 0.3.0 + `gpui-base` + `gpui-component`；2026-11-10 起用 GPUI Kit，2026-12-15 升到 1.0.0，见 ADR 0004） |
| 语言 | Rust（edition 2021+） |
| **编辑模型** | **Typora 式原位所见即所得**：编辑器内文本即 Markdown 源码（`**` 等标记真实存在，默认不绘制、光标进入时显现）；持久化真源是 SQLite 单库（见 ADR 0001）。详见 [`docs/briefs/0002-editor-core.md`](docs/briefs/0002-editor-core.md) |
| 首要平台 | **Windows 桌面**（开发机即 Windows） |
| 后续平台 | macOS / Linux（架构上预留，但**不为未落地平台提前抽象**） |
| 存储 | **SQLite 单库（WAL）为持久化真源**；Markdown 仅单向导出（不做外部编辑、不监听文件）。详见 [`docs/adr/0001-storage-format.md`](docs/adr/0001-storage-format.md) |
| 同步 | **设计必须支持**多设备同步 + 用户自建中心服务器；实现可后置，但数据模型现在就要留口 |

> **Windows 现实约束**：GPUI 的 Windows 后端相对较新，跨平台细节（图形后端、崩溃上报、输入法）仍在磨合。
> 因此：**每完成一个可见特性就立刻在 Windows 上跑一遍**，不要攒到最后；
> 平台相关代码必须收敛在 `cfg(target_os = ...)` 或独立模块内，禁止散落在业务逻辑里。

> **依赖基线（ADR 0004，2026-11-10 切换到 GPUI Kit，2026-12-15 升到 1.0.0）**：
> ```toml
> [dependencies]
> # 别名把 lib 名固定成 `gpui`：代码里 `use gpui::*` 与 `gpui::platform::application()` 都靠它
> gpui = { package = "gpui-kit", version = "=1.0.0" }   # 精确 pin
> ```
> - `gpui-kit` 是 **longbridge 的 meta crate**：1.0.0 起默认内核是 **Zed 官方独立发布的 `gpui 0.3.0`**
>   （配套 `gpui_platform` / `gpui_platform_*` / `gpui_renderer_wgpu` =0.3.0），不再是
>   `gpui-pre` 快照；配套 `gpui-base` / `gpui-component` / `gpui-kit-assets` = **1.0.0**。
>   Cargo feature 名 `gpui-pre` 仍保留，但现在选择的是官方 `gpui`；不要据此去找 `gpui-pre` crate；
> - 选它的理由是**未来能直接用 `gpui-component` 的组件与测试基座**，不是"比 zed 新鲜"；
> - **升级机制（重要）**：`gpui-kit` 自己精确 pin 官方 GPUI 全套（`gpui = "=0.3.0"` 等），但
>   `gpui-base` / `gpui-component` / `gpui-kit-assets` 在 kit 的清单里是 **caret（`^1.0.0`）**——
>   也就是说 `cargo update -p gpui-base` 能在 kit 不动的情况下把 base 挪到 kit 未验证过的组合。
>   真正焊死整套的是**本项目 Cargo.toml 的 `"=1.0.0"` + 提交进仓库的 `Cargo.lock`**。
>   升级做法：**只改 `gpui-kit` 版本** → 让 cargo 重新解算整套 → 跑三绿 + UI smoke + 真机验 → 提交（含 lockfile）；
>   **禁止**单独 `cargo update -p gpui-base` 或手工指定 base/component 版本。
>   **`crates/excalidraw` 是 vendored 源码，自带一处 `gpui-kit = "=1.0.0"` 精确 pin（普通 + dev 依赖），
>   升级时必须与 `crates/app` 同步改，否则会出现两套 GPUI 类型**（ADR 0025 后果节）；
>   **`crates/gpui-mobile` 与 `crates/android-bridge` 直接 pin 官方 `gpui = "=0.3.0"`；
>   vendored 移动端另 pin `gpui_renderer_wgpu = "=0.3.0"`（别名 `gpui_wgpu`）与
>   `accesskit_android = "0.7.5"`（对齐官方 gpui 的 accesskit 0.24.1），同样必须同步**（ADR 0036）。
>   实测 `cargo tree -i gpui` 全仓（含 Android 目标）只有 **0.3.0** 一套。
> - `gpui-kit` 额外提供可选的 **`gpui-fast`** 后端（`gpui-fast* 0.1.23`）；本项目**不启用**，
>   继续用默认的官方 GPUI 语义（默认 feature = `gpui-pre` + `component` + `assets` + `x11` + `web-threads`）。
> - 平台入口从 `gpui_platform::application()` 变成 **`gpui::platform::application()`**
>   （迁移分支 `feat/gpui-kit`；探针结论：0 签名变化、0 trait 不匹配、仅 1 处平台入口）；
> - **官方 GPUI 已发布 `0.3.0`**（2026-12-09）；2026-10 的 `0.2.2` 是上一版旧基线，不要混用。

> ⚠️ **生态分叉风险（选型前必读）**：GPUI 已分裂成**互不兼容**的多条血脉，各自的 `Element` / `Entity` 类型不能混用：
>
> | 血脉 | crate | 备注 |
> | --- | --- | --- |
> | **官方 GPUI（本项目现状）** | `gpui` + `gpui_platform` / `gpui_platform_*` / `gpui_renderer_wgpu` | Zed 官方独立发布，**0.3.0**；`gpui-kit 1.0.0` 默认内核 |
> | **longbridge 组件系（本项目现状）** | `gpui-kit` → `gpui` / `gpui-base` / `gpui-component` | 组件最丰富；`gpui-kit` 只是门面，**内核是官方 `gpui 0.3.0`** |
> | 快照血脉（旧基线） | `gpui-pre`（+ `gpui-pre-platform` 等） | 0.3.16，1.0 前使用；已从依赖树移除，勿再引回 |
> | 旧基线（已弃用） | `gpui-unofficial` + `gpui-platform-gpui-unofficial` | 1.27，迁移前用；已切走，勿再引回 |
> | GPUI 官方旧版 | `gpui` 0.2.2 | 2025-10 的上一版官方发布，已被 0.3.0 取代 |
> | 可选加速后端 | `gpui-fast*` 0.1.23 | `gpui-kit` 的 `gpui-fast` feature；本项目未启用 |
> | gpui-ce 系 | `gpui_ce_components` | 另一分支 |
>
> **含义**：`Element` / `Entity` 等类型**只在同一血脉内兼容**；本项目现在用 `gpui-kit`
> （内核官方 `gpui 0.3.0`），可以复用 `gpui-component` 的组件，但**不能**混入 `gpui-pre` 快照、
> `gpui-unofficial` 或 `gpui 0.2.2` 的类型。判定方法：写一个 5 行骨架直接编译验证，
> **不要只相信依赖图推断**。

---

## 2. 模型与委派路由（本文件最重要的一节）

### 2.1 两个引擎的定位

| 引擎 | 实际 id | 上下文 | 角色 |
| --- | --- | --- | --- |
| **DeepSeek** | `bluetrum/deepseek-v4.1-flash-1017` | **1,000,000** | **主力干活的**。快、便宜、能整仓吞入。一般事情全交给它。 |
| **GPT** | `bluetrum/gpt-6.1-sol` | 272,000 | **决策者**。参数更重、判断更稳。只用来做决策与攻坚。 |

选择依据不是"哪个更强"，而是**成本曲线**：
- DeepSeek 有 1M 上下文，把整个仓库丢进去也不心疼 → 适合**执行**（实现、批量修改、测试）。
- GPT 参数更大但窗口只有 272k → 适合**判断**（架构取舍、疑难诊断、方案评审），且必须喂**提炼过的决策简报**而非原始堆料。

> ⛔ **反直觉但重要**：正因为 DeepSeek 有 1M 窗口，**大范围上下文整合交给它**；
> 别把整仓库塞给 GPT —— 272k 装不下，且塞进去反而稀释判断力。

### 2.2 机制映射（这是硬约束，不是偏好）

关键事实：**`spawn_teammate` 没有 `provider` / `model` 参数**，teammate 一律继承会话默认模型（即 DeepSeek）。
只有 `subagent` / `subagent_fork` / `workflow` 的 `agent()` 能指定模型。

因此"一般 → spawn_teammate，复杂 → subagent"这条路由**由工具 schema 强制成立**，不存在走错的可能，
但也意味着：**想找 GPT 就只有一条路，想开 teammate 就只能是 DeepSeek。**

| 需求 | 用什么 | 模型如何确定 |
| --- | --- | --- |
| 一般开发、并行实现、批量机械改动 | `spawn_teammate` | 无需指定，继承 `bluetrum/deepseek-v4.1-flash-1017` |
| 单点决策咨询（只出判断，不写文件） | `subagent` | `provider: "bluetrum"`, `model: "gpt-6.1-sol"` |
| 需要继承**当前会话上下文**再决策 | `subagent_fork` | 同上 |
| 多个决策点并行 / 大批量交叉复核 | `workflow` 内 `agent()` | `opts.provider` / `opts.model` 同上 |

本环境 `allowedModels` 只放行这两个模型：
`bluetrum/gpt-6.1-sol`、`bluetrum/deepseek-v4.1-flash-1017`。
**调用 GPT 时 `provider` 与 `model` 必须成对给出**，缺一不可。

> ⚠️ **会话级限制（踩过一次，别再踩）**：模型选择授权由 Settings →「Model selection」→
> 「Allow agents to choose models for Subagents」控制，且**仅对新会话生效**——它是写入会话日志的 durable 决策。
> 若当前会话创建早于该配置，`subagent` 会报 `child LLM route "..." is not allowed for this Session`。
> 处理方式：**新开会话**，不要尝试改会话日志绕过。
> 判定依据：报错含 `without a recorded model-selection policy` = 本会话无授权，重试无用。
> teammate 不受此限制（只继承父路由）。

### 2.3 什么叫"需要决策或复杂" → 升级 GPT

命中**任意一条**即升级。有疑问时**倾向升级一次**，但不要重复升级同一问题。

**架构与不可逆选择**
- 模块边界划分、crate 拆分/合并、依赖引入或替换（尤其引入重依赖）
- **数据模型 / schema / 磁盘格式**：一旦写入用户数据，迁移成本极高
- 同步/合并方案（CRDT vs OT vs 单向覆盖）、冲突解决语义
- 编辑器内核路线（增量解析、rope/文本缓冲、渲染管线、光标与选区模型）
- 线程与异步模型（GPUI 的 `cx.spawn` / executor / 主线程约束怎么用）

**疑难与高风险**
- 性能病理：卡顿、掉帧、大文档渲染、内存增长 —— **需要先设计度量方法**的问题
- 疑难 bug：DeepSeek 连续 **2 轮**（最多 3 轮）未收敛 → 升级，别耗
- 安全与加密（本地加密、密钥派生、敏感数据落盘）
- 高风险 diff 评审：触及存储格式、并发、数据迁移的改动
- 跨模块重构方案（"怎么改"的规划，而非执行）

**需求与产品**
- 需求歧义、产品取舍、交互范式选择
- 两个方案都可行且各有代价 —— 这类**必须**让 GPT 拍板，不要自己随机选

### 2.4 什么叫"一般的事情" → 交给 DeepSeek teammate

- 常规 UI 布局、组件、样式、主题、间距
- **按既有模式**实现 CRUD、命令、快捷键、菜单项
- 单元测试、集成测试、快照测试、测试夹具
- 文档、注释、README、commit message、PR 描述
- 机械性批量改动：重命名、替换、格式化、升级调用点
- 脚手架、构建配置、CI 脚本
- 缺陷复现与最小化（复现出来交给 GPT 定位，或自己修掉）
- 在**已定方案**下逐条落地

> 判定口诀：**"怎么做"已有定论 → DeepSeek；"该怎么做"尚无定论 → GPT。**
> 决策一旦产生，立刻把结论写进仓库（ADR 或代码注释），后续执行就不再问 GPT。

### 2.5 调用范式

**A. 一般开发 → teammate（DeepSeek）**

```jsonc
spawn_teammate({
  name: "editor-ui",                 // 小写连字符，唯一
  description: "实现笔记列表与编辑器视图",
  context: "fresh",                  // fresh=不带我的历史；fork=继承我的上下文
  prompt: "<完整自包含任务书：目标、验收标准、写作用域、禁区>"
})
```

要点：
- **prompt 必须自包含** —— teammate 看不到你的对话历史（除非 `context: "fork"`）。
- 明确**写作用域**（允许改哪些文件/目录），并与其他 teammate **不重叠**。
- 一个 teammate 一个可交付的垂直切片，不要按"层"切（避免互相阻塞）。

**B. 决策 → subagent（GPT）**

```jsonc
subagent({
  description: "decide storage format",     // 3-5 词
  provider: "bluetrum",
  model: "gpt-6.1-sol",
  reasoning_effort: "max",                  // gpt-6.1-sol 仅支持 low / max；决策用 max
  prompt: "<决策简报，见 §2.6>"
})
```

**C. 需要我的上下文再决策 → subagent_fork**

同上，但 `subagent_fork` 自动继承已完成对话，**简报里不必复述背景**，只写"要你决断什么"。

**D. 多决策点并行 → workflow**

```js
const d1 = await agent("<存储格式决策简报>", {
  label: "decide: storage", phase: "decisions",
  provider: "bluetrum", model: "gpt-6.1-sol",
});
const d2 = await agent("<同步模型决策简报>", {
  label: "decide: sync", phase: "decisions",
  provider: "bluetrum", model: "gpt-6.1-sol",
});
```

只有在**确实有 3+ 个独立决策点**时才上 workflow；2 个以内直接开 subagent 更省事。

### 2.6 决策简报模板（喂 GPT 用）

GPT 看不到仓库时，简报质量决定决策质量。**必须**包含：

```
【问题】一句话说明要决断什么（要具体，不要"设计架构"这种）
【约束】平台/依赖/性能/工期/不可逆点；已知的硬性限制
【现状】相关代码路径与行号，或"仓库为空，全新项目"
【候选方案】2-4 个，各 1-2 句，附主要代价
【已排除】考虑过但不选的方向及原因（避免 GPT 重复提）
【产出要求】推荐方案 + 理由 + 风险/回滚方式 + 落地步骤（可执行粒度）
```

**不要**把整个仓库源码贴给 GPT。要贴就给 3-5 个关键文件的最相关片段 + 结构摘要。

### 2.7 禁止事项

- ❌ 用 `spawn_teammate` 求决策 —— 它只能是 DeepSeek，拿不到 GPT。
- ❌ 为机械改动开 GPT —— 贵且慢，这是 DeepSeek 的活。
- ❌ 把整仓源码灌给 GPT —— 272k 装不下，且降低判断质量。
- ❌ 同时开 3 个以上 GPT 决策 subagent —— 串行更省，决策往往有依赖。
- ❌ 同一问题反复升级 —— 升级前先把上一轮的结论落库，带着结论问，别重来。
- ❌ 让两个 teammate 写同一批文件 —— 写作用域必须不相交。
- ❌ 在没确认方案前让 teammate 大改存储层 —— 先决策，后执行。

---

## 3. 协作纪律（Agent Teams）

- **Lead（主会话）** 负责：路由判断、任务拆分、最终集成、`fmt`/`clippy`/`test` 把关、review 全部 diff。
- **teammate** 负责：各自写作用域内的实现与自测，完成后回报改动文件与验证结果。
- 共享任务板：`team_task_create` → 认领 → 完成后回写结论；存在依赖时用 `blocked_by`。
- 并行度：一般 2-3 个 teammate 为佳。超过 4 个时先问自己是不是该先做决策。
- **写作用域不相交**是硬要求；若冲突，先拆文件再并行。
- 交付前 Lead 必须亲自跑构建与测试，不接受"teammate 说通过了"。
- **所有改动在 git 下进行**：提交前必须 `cargo fmt` + `clippy --all-targets -- -D warnings` + `test` 通过；
  提交信息用中文讲清"为什么"，一次提交只做一件事；**禁止** `git commit --amend` 或改写他人历史。
  Lead review 一律看 `git diff`，不再接受"仓库无 git、无法给 diff"。
- **UI / 交互类改动必须先真机验证再提交**：单元测试证明不了"看起来对不对"（光标形状、候选窗位置、选区像素）。
  未验证的改动用 `wip:` 前缀提交，验证通过后再补一个正式提交；**不要**把未验证的东西混进已验证节点。
  （教训：早期一次「先提交后验证」的产物随后被下一次提交整体推翻。）
- **发布点用 annotated tag 标记**（首个：`v0.1-slice6` = 切片 6 真机验收通过的完整闭环）。
  需要回滚、对照或复现时 `git checkout <tag>`；tag 只打"已被真人验过"的状态，不打 WIP。
- **版本发布同步更新 [`CHANGELOG.md`](CHANGELOG.md)**：按 Keep a Changelog 1.1.0 的
  Added / Changed / Deprecated / Removed / Fixed / Security 分类与 ISO 8601 日期记录发布日期与
  更新摘要，版本号遵循 SemVer；`0.4.0` 起每次发布随版本提交一并更新。

### 3.1 评审材料入库分级（2026-11-22 定）

判据一句话：**三个月后还有人会照这份文档做决策吗？** 是 → 进 git 且写进对应 ADR；否 → 本地临时目录、用完即删。

| 类型 | 处置 |
| --- | --- |
| 喂模型的整仓代码快照、评审包、分片稿、1M/272K 上下文稿、评审索引、度量与硬化过程记录 | **不进 git**：放 `/.review-tmp/`（已 `.gitignore`），用完删除 |
| 正式评审结论（BLOCK / APPROVE、阻断清单、安全裁决） | **进 git 但不单独堆目录**：结论直接写进对应 ADR 的一节（ADR 0006 §28/§31/§35 是范例），ADR 即唯一权威依据 |
| 评审中间态、给模型的过程稿与往返记录 | **不进 git** |

- `docs/reviews/` 已于 2026-11-22 取消：`v0.4` 阶段三份安全评审原文删除，结论本就并入 ADR 0006；
  回溯原文用 `git show 0.1.0:docs/reviews/<file>`（tag `0.1.0` = `origin/main`，整理后仍是主线祖先）。
- 需要留存历史证据时放 `docs/outdated/` 并在索引登记，**不要新建一级目录**。
- 不要把整仓源码贴进 `docs/`；评审稿体积必须受控（历史上曾因 8.1 MB 快照被整批清理）。

### 3.2 本地 git 备份不写入文档（2026-12-06 定）

**规则**：本地 git 备份产物只留本机，**任何入库文档与 commit message 都不得描述**。
回退 / 对照一律用会随仓库分发的发布点 tag（§3）；历史整理只记随仓库分发的 git 事实。

- **禁止写入**：备份分支名与清单、备份 tag 名、`git checkout backup/*` / `git branch -f … backup/*`
  一类回滚命令，以及「原始版本见 / 可从备份检出 / 经备份分支可达 / 需要 diff 时用备份分支」等查证指引；
  旧哈希只标注「已不再对应当前主线」「仅作追溯用」，不给依赖本地备份的查证路径。
- **只留本地**：放 `/.workbuddy/memory/`（`/.workbuddy/` 已被 `.gitignore` 排除）或
  `/.review-tmp/`（临时，用完即删）；不入库、不进 commit message。
- **仍可写入**：整理次数 / 组数 / 提交数、基线哈希、`origin/main` 关系、tag 未移动，
  以及 ADR / 账本里的旧→新映射（不含备份产物名）。
- **边界**：本节只管本地 git 备份。产品语义的 Backup 页 / `BackupRequired` / SQLite backup API /
  恢复码与运维备份属于功能与 ADR 内容，照常描述，不受本节约束。
- 改完文档自查：`git grep -n -E 'backup/(dev|main|wip|before)|backup 分支|备份分支|sync-backup' -- '*.md' ':(exclude)AGENTS.md'`；
  有输出即违反本节，无输出时 `git grep` 退出码为 1（正常）。排除 `AGENTS.md` 是因为本节自身要引用这些模式。

---

## 4. 代码约定

- `cargo fmt` 必须干净；`cargo clippy -- -D warnings` 必须通过。
- 错误处理：库层用 `thiserror` 定义错误枚举，应用层用 `anyhow` 汇总；**禁止**在业务路径 `unwrap()`（`expect()` 需带上下文信息）。
- GPUI 视图：一个视图一个模块，`Render` 实现保持纯渲染，副作用走 `cx.spawn` / 事件。
- 状态变更集中在少量可测的 state 类型上，UI 只做投影；便于后续加 undo/redo。
- 平台相关代码进 `#[cfg(target_os = "...")]` 或 `platform/` 模块，业务层不得出现平台分支。
- **异步/后台任务的测试必须等明确收敛点**（`DurableAck`、物化完成、事件收尾），**禁止**用 sleep 或"事件队列为空"当收敛判据——
  后者会把后台异步事件当成 bug（历史教训：B 物化事件与断言窗口重叠，5% 偶发）。
- 新依赖需在提交信息里说明理由与替代方案（重依赖须先经 GPT 评审）。
- 注释与文档用**中文**；标识符用英文。

---

## 5. 规划中的仓库结构（待确认，勿当既成事实）

```
menghunote/
├─ crates/
│  ├─ app/        # 桌面入口、窗口、GPUI Element、native 输入/shape/executor 适配
│  ├─ ui/         # 可复用视图与主题（后补）
│  ├─ editor/     # 编辑器纯模型：Rope 镜像、选择、ProjectionMap、IME 输入文档（不含 GPUI）
│  ├─ i18n/       # 纯 i18n：Locale/消息 id/静态 catalog/t·t_with·t_count（零外部依赖、无 GPUI）
│  ├─ plugin-api/ # 纯插件 manifest/host 契约：PluginId/Manifest/Capability/HostServices（serde + i18n，无 GPUI/storage/sync）
│  ├─ text/       # 唯一坐标/单位原语：SourceByte/UnicodeScalar/InputUtf16/DisplayByte、SourceRange、CoordError
│  ├─ core/       # 领域模型（后补，暂未落地）
│  └─ storage/    # SQLite/CRDT/物化/同步 + session（EditorDocumentPort 的串行 reducer）
├─ docs/
│  ├─ briefs/     # 决策简报（喂给 GPT 的输入，提案阶段）
│  └─ adr/        # 架构决策记录（GPT 决策的结论落地处）
└─ AGENTS.md
```

**依赖方向（ADR 0003 + ADR 0006 + ADR 0020，禁止成环，含 dev-dependency）**：
`app → editor/storage/text/gpui/sync/i18n`（`app` 可依赖 `plugin-api`；P2 注册表尚未消费它）；
`plugin-api` **不依赖** GPUI/storage/sync/relay/editor（仅 `serde` + 纯 `i18n`，无 IO/加载器）；
`i18n` **不依赖** GPUI/storage/sync/editor（纯 Rust、零外部依赖）；
`editor → storage/text`；`storage → text/loro/rusqlite`；
`sync → storage + sync-proto`；`relay → sync-proto`；`sync-proto` 纯类型（serde，无 IO/crypto/Loro/SQLite）；
`text → unicode-segmentation`；`storage → markdown`（仅 L2 正文链接物化/重写，markdown 不反向依赖 storage）。`storage` **不依赖** `editor`/`sync`；`editor`/`storage`/`text` **不依赖** GPUI；
`relay` **不依赖** storage/Loro/Tantivy。

**决策落地规则**：GPT 给出的每个架构级结论，都要在 `docs/adr/NNNN-*.md` 留一页
（背景 / 选项 / 结论 / 后果）。这样后续执行不再重复问 GPT。

---

## 6. 构建与验证

**已实测通过（2026-11-08，cargo 1.99.1 / rustc 1.99.1 / Windows）**：

```bash
cargo build -p menghunote-app     # ✅ 冷构建约 3m50s
cargo run   -p menghunote-app     # 默认 sync-ui → AppRoot 同步向导（Welcome/Create/Join）
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test  --all
```

> ⚠️ **沙箱内拉依赖会失败（已踩过）**：在本会话的受限沙箱里执行 `cargo build`，拉依赖阶段会报
> `schannel: AcquireCredentialsHandle failed: SEC_E_NO_CREDENTIALS (0x8009030e)`。
> 已定位**不是网络问题**（Python/OpenSSL 与 `git` 均可正常访问 crates.io，实测返回 200），
> 而是受限进程无法访问 Windows 用户凭证库。
> **处理方式（2026-11-25 修正）**：`cargo build` / `cargo fmt` / `cargo test` **本身不需要**
> `danger-full-access`。日常构建先走普通 workspace 沙箱；若卡在 registry 缓存写权限（Linux 上表现为
> `~/.cargo/registry/... Permission denied (os error 13)`），依赖已缓存时加 `--offline` 即可。
> 只有确实需要下载新依赖/写 `~/.cargo` 时，才对**那一条**命令按工具审批流程单独申请；
> **不要把 `danger-full-access` 当成日常构建前提**。
> 若不明原因又出现网络类报错，先跑 `python -c "import urllib.request; print(urllib.request.urlopen('https://index.crates.io/config.json', timeout=15).status)"`
> 区分"网络不通"与"沙箱阻挡 TLS"。

**同步 UI 的 feature 矩阵（2026-11-18，P1 同步产品化）**：

```bash
cargo build -p menghunote-app                  # 默认 = sync-ui → AppRoot 同步向导（Welcome/Create/Join）
cargo test  -p menghunote-app                  # 默认（sync-ui）测试
cargo test  -p menghunote-app --features dev-sync    # dev：local_dev / --dev-sync* CLI / 测试 setup / V2 管理
cargo test  -p menghunote-app --no-default-features  # 旧默认：纯 dev vault（无同步 UI）
```

- `sync-ui` 是 **default feature**，产品构建只需要它；`sync` 只提供协议/能力、不含 UI；
- `dev-sync` = `sync-ui` + `local_dev` 许可 + dev CLI/setup + localhost relay 门禁 +
  V2 管理实验入口。**产品构建不得启用 `dev-sync`**；
- 默认构建仍必须 `mode_allowed(LocalDev) == false`（链接/表单入口也会明确拒绝）；
- 细节与 cfg 分类见 [`docs/notes/sync-product-p1.md`](docs/notes/sync-product-p1.md)。

Lead 在给出"完成"结论前，必须实际执行并贴出结果。

> ⚠️ **本机构建环境的第二个坑（2026-11-09 实测）**：cargo 启动的子进程（build script / test binary）
> **不能写 `%TEMP%`**（`Access denied, os error 5`；bash/python 不受影响）。由此产生两条固定做法，勿随手回退：
> 1. 根 `Cargo.toml` 的 `[profile.dev.package.libsqlite3-sys] debug = false`：`cl.exe` 在 build script 上下文里
>    带 `-Z7`/`-Zi` 编译 `sqlite3.c` 必报 `D8050 ... failed to get command line into debug records`。
>    删掉该节会直接构建失败（已反证）；换到可写环境后可删。
>    同因还有 `[profile.dev.package.stacker] debug = false`（`loro → pest → pest_stack_guard → stacker`，
>    stacker 带 `src/arch/windows.c`）。**今后任何带 C 源的新依赖撞到 D8050，都按同样方式单包覆盖并注明理由**，
>    不要用全局 `debug = false`（会连 Rust 依赖的调试信息一起关掉）。
>    2026-11-10 又命中第三个：`zstd-sys`（`tantivy → zstd`），已加 `[profile.dev.package.zstd-sys] debug = false`；
>    注意探针用的独立 crate 不触发，**只有本仓 target 下会撞**。
> 2. 测试临时目录用 `CARGO_TARGET_TMPDIR`（`target/tmp`），**不要**用 `tempfile::tempdir()`。

> ⚠️ **别让管道吞掉退出码**：`cargo build | tail -40` 的退出码来自 `tail`，构建失败也会显示成功。
> 用 `cargo build ...; echo "EXIT=${PIPESTATUS[0]}"`，或干脆不加管道。这类"假通过"会把失败带进下游。

> ⚠️ **UI 自动化前先清旧进程**：Windows 上残留的 `menghunote-app.exe` 会占用 exe，`cargo build` 报
> `拒绝访问 (os error 5)`，若脚本不检查退出码就会继续跑——**截图与日志全部来自旧二进制**。
> 固定做法：先 `Stop-Process -Name menghunote-app -Force` → 确认 `cargo build` EXIT=0 → 再启动。
> 2026-11-10 踩过一次，差点把旧截图当成折叠功能的证据。

> ⚠️ **UI 自动化用真实鼠标事件**：`PostMessage(WM_MOUSEMOVE/WM_LBUTTON...)` 注入点击会丢事件
> （同一坐标时到时不到），截图/断言会假失败。用 `SetCursorPos` + `mouse_event`/`SendInput` 走真实输入路径；
> `PrintWindow` 也可能拿到上一帧 surface，断言前先等一帧或重抓。
> 另外本机会有其它前台窗口（含 DSH GUI）抢焦点，`SetForegroundWindow` 可能"假成功"、点击打到别处——
> 点击前用 `HWND_TOPMOST` 强制置顶；出现"点了完全没反应"先查这个，别先怀疑业务代码。

> **UI 逻辑测试（2026-11-13 起）**：`cargo test -p menghunote-app --test headless_ui`
> （`#[gpui::test]` + `TestAppContext`，真实 `AppShell` + 临时 dev vault，无窗口渲染并断言布局/状态）。
> 它**替代不了真机**：像素、IME、DPI、真实窗口管理仍必须用 `ui_smoke.ps1` 在 Windows 上真机验。
> Linux 跑该测试需装 `libxkbcommon-dev libxkbcommon-x11-dev`（Debian 系名），细节见
> [`docs/notes/ui-headless-tests.md`](docs/notes/ui-headless-tests.md)。

> ⚠️ **`target/` 会无限膨胀（2026-12-08 实测）**：cargo 1.100 把**所有** unit 产物写进
> `target/debug/build/<pkg>-<hash>/out/`（`target/debug/deps/` 已不再生成），
> **每个 feature / profile 组合一份，cargo 从不回收旧 hash**。本机曾累积到
> `target/debug/build` **73G**（其中 `menghunote-app` 30G、`menghunote-sync` 8G、
> `menghunote-storage`/`menghunote-relay` 各 4.4G），加上 `target/debug/incremental` 30G，
> 直接把 245G 的盘撑满（`No space left on device`，连 `bash` 都起不来）。
> 空间告急时**按包保留最新 2 份、删掉其余 hash**（被删的包 cargo 只会重编它自己）：
>
> ```bash
> for p in menghunote-app menghunote-sync menghunote-storage menghunote-relay \
>          gpui-excalidraw menghunote-editor gpui-component gpui merman-render gpui-base; do
>   d=target/debug/build/$p
>   [ -d "$d" ] && ls -td "$d"/*/ | tail -n +3 | xargs -r rm -rf
> done
> rm -rf target/debug/incremental    # 另可回收约 30G；代价是下次全量重编
> ```
>
> 别用 `cargo clean` 当日常手段（整仓重编 >20 分钟）；也不要删 `target/debug/build` 里
> **带 `links` 的原生依赖**（`libsqlite3-sys` / `ring` / `zstd-sys` / `stacker`）的最新目录，
> 否则要重编 C 源。

---

## 7. 待决策清单（交给 GPT）

按优先级；括号内为决策类型。

1. ~~**本地存储格式 + 数据流架构**~~ —— **已决**（2026-11-08，`gpt-6.1-sol`）：见 [`docs/adr/0001-storage-format.md`](docs/adr/0001-storage-format.md)。输入为 [`docs/briefs/0003-storage-sync-consolidated.md`](docs/briefs/0003-storage-sync-consolidated.md)；原简报已移至 `docs/outdated/0001-storage-format.md`（已作废）。
2. ~~**编辑器内核：Typora 式所见即所得**~~ —— **已决**（2026-11-09，`gpt-6.1-sol`）：见 [`docs/adr/0002-editor-core.md`](docs/adr/0002-editor-core.md)。选**源码投影编辑器**（A，按语义块布局）；C 只作内部 v0/alpha，**v1 必须含行内标记隐藏与进入显现**。
3. GPUI 状态管理与异步模型在本项目的规范用法 —— *(架构)*
4. 笔记领域模型（笔记/块/标签/双链/查询的抽象粒度） —— *(数据模型)*
5. ~~**撤销/重做与命令栈设计**~~ —— **已决**（并入 [ADR 0002](docs/adr/0002-editor-core.md) §8）：单一正文 `UndoManager`（本 peer）、750 ms 同向合并、远端 import 不进本地 Undo 项但须被变换、v1 100 组且不跨重启。
6. ~~同步协议的服务器职责边界（relay-only vs 存 snapshot）~~ —— **已决**（并入 ADR 0001）：持久**密文**中继 + 密文快照/manifest；relay 不解析明文、不见密钥、不做搜索。
7. ~~**模块边界与依赖方向（crate 拆分）**~~ —— **已决**（2026-11-09，`gpt-6.1-sol`）：见 [`docs/adr/0003-module-boundaries.md`](docs/adr/0003-module-boundaries.md)。新建 `crates/text` 收口坐标/单位；会话端口放 `storage::session`；`editor → storage/text`。
8. ~~**同步/加密 v1 的实现契约**~~ —— **已决**（2026-11-11，`gpt-6.1-sol`，max）：见 [`docs/adr/0006-sync-v1.md`](docs/adr/0006-sync-v1.md)。输入 [`docs/outdated/0004-sync-v1.md`](docs/outdated/0004-sync-v1.md)；冻结 MNE1 信封（196B header + AAD + HKDF 域）、密钥槽/DPAPI/恢复码、Ed25519 设备鉴权 + HPKE grant、relay API/DDL/游标、两 checkpoint GC、`key_epoch` 轮换；wire 不可静默变更。

---

## 8. 当前状态

> **同步/加密 v1 交接入口（2026-11-13）**：见 [`docs/outdated/0007-sync-handoff.md`](docs/outdated/0007-sync-handoff.md)。
> 三个阻断已修：ASSET 来源认证/覆盖实证 + post-activation + Linux 封装（整理前历史）；
> 同一 durable E1 跨两轮 e2e 与三条 e2e 去脚本化。
> 本机（Linux）基线：`cargo test --workspace --exclude menghunote-app` = **1006 passed**；sync = **417 passed**。
> **`v0.4-sync` 已由 GPT 复审 APPROVE 并打 annotated tag**（无必修项；非生产，仅 localhost 开发验收）；
> tag **未移动**，仍指向整理前历史；旧锚点映射见 `docs/notes/history-rewrite-20261122.md`。
> **Windows 实机已由用户于 2026-11-13 实测通过**（产品代码与 `v0.4-sync` tag 树一致；命令/计数未逐条留档，复跑命令见 0007 §5）。
> v0.4 **只支持修复后新建的 vault/身份**，旧开发 vault 失效（旧签名 checkpoint 无法仅靠本地版本拒绝隔离）。
> 后置：`task-123`（**已完成**，见 2026-11-18/19 条目）、`task-124`（metadata 事件认证对账/续读）。
> `task-121`（relay reservation 复用）**已完成**（2026-11-18）：同字节跨 reservation
> （rotation/checkpoint/普通）`PUT parts` 幂等复用、对象只存一份且不重复计费；不同字节
> 仍 `PART_CONFLICT`，补缺失分片仍要求同一预算来源；**wire/错误码/schema 未变**。
> 详见 [`docs/notes/task-121-relay-reservation-reuse.md`](docs/notes/task-121-relay-reservation-reuse.md)。
> `task-122`（验证修订 2）**已完成**（2026-11-19，未 commit）：`CheckpointCommit`
> v2 追加 `validation_digest`（`SHA256(MN/v1/checkpoint-validation\0 || CDE(...))`），
> 9 字段 v1 仍可解码，但**所有消费者都显式拒绝**——relay publish、bootstrap、rotation apply、
> checkpoint manifest 都 `require_current_validation()` 拒绝 v1；relay 行只落 v2，
> bootstrap/activation/GC 只选 v2 published，GC 不足两份 v2 即 blocked；本地
> coverage/verified receipt 升 v3/v2 并加 HMAC-SHA256，密钥
> `HKDF(K_epoch, salt=vault_id, info=MN/v1/checkpoint-receipt-key\0)`，MAC 域
> `MN/v1/checkpoint-receipt-mac\0`，旧回执/篡改回执一律 fail-closed。
> **完整预算框架明确未做**（范围过大，只完成 1–3；无 quota 代码改动）。
> 测试：sync-proto **64** / relay **380** / sync **617** / app `--features dev-sync` **680**；
> `e2e_rotation_two_rounds` = `TWO_ROUND_EXIT=0`。详见
> [`docs/notes/task-122-validation-v2.md`](docs/notes/task-122-validation-v2.md)。
> Linux 开发适配见 ADR 0008（0600 裸主钥，安全弱于 DPAPI，不宣称等价）。
> **dev-only 同步 UI（ADR 0009）Phase 1 已完成**：真实 AppShell 内面板 + 持闸 SyncOnce +
> 活动文档 adopt；面板「发布基线」、设备列表/「移除设备（不轮换）」已接通。
> **UI 初始化（ADR 0011 S1–S3，2026-11-14，当前 `4ea5ed0`）**：`AppRoot` 同窗根视图；
> Create/Join 向导（恢复码一次性展示+备份确认、失败恢复、实例目录锁/公开配置），
> 真实用户不再需要 CLI/env；命令行仅保留自动化/恢复兼容。
> **自动同步（ADR 0012 S1–S3，2026-11-13，当前 `4ea5ed0`）**：两阶段（网络不持闸、
> integrate/adopt 短持闸）+ 编辑 debounce 2s/周期 45s/退避 + 状态栏 + 重启待应用恢复；
> 手动同步与发布/设备命令优先。并行测试改为显式事件收敛（连续 10 次全绿）。
> **轮换 UI（ADR 0009 Phase 2 / 切片 6a–6b）**：设备面板「轮换密钥…」/「应用轮换」、
> 确认/警告、可选恢复码重封装、signed revoke；轮换期间整段持闸，成功后重建活动视图切新 epoch。
> **生产 relay 机制（ADR 0013 S1–S3b）**：ProfileV2 的 `local_dev|remote_tls`、唯一 URL parser、
> durable `sync.control_pin`（record+bootstrap 各自 rev/CAS）、`RelayContext` 统一全部操作、
> remote Create/Join 走受限 `InitSession`、安全指纹与 SecurityPaused、启动 pending 对账；
> 离线 TLS harness 真跑。**真实鉴权 relay/Windows/DPAPI/TLS 系统根仍未验，不打生产 tag。**
> （2026-11-27 补记：真实 TLS 已在 Linux 客户端走通 create/publish/invite/join/双向同步；
> Windows DPAPI/系统信任根组合仍待验，见 [`docs/notes/real-tls-acceptance-20261127.md`](docs/notes/real-tls-acceptance-20261127.md)。）
> **Stage A Windows 真机验收通过（2026-11-27）**：设备改名（Join 设备只能改自己、
> 另一台可见）、附件链接保存与加固、15–20 MiB 保存 UI 响应均由用户 Windows 真机确认；
> 这 4 项 `wip:` 改动在 2026-11-28 历史整理中并入 第 19 组 `578e74f`（设备名）与 第 21 组 `cab0902`（附件保存）；
> 验收事实不变，见
> [`docs/notes/stage-a-acceptance-20261127.md`](docs/notes/stage-a-acceptance-20261127.md)。
> **侧栏右键菜单/文件夹递归删除（2026-11-27）**：底部动作行避让、目录菜单 4 项、
> 递归软删除整棵子树、恢复祖先链已在 第 23 组 `88a74ea` 实现；用户确认侧栏测试正常，
> Linux headless 13+10 用例全绿，Windows 像素/DPI 不作为本轮门禁。记录见
> [`docs/notes/sidebar-context-menu-plan.md`](docs/notes/sidebar-context-menu-plan.md) §9。
> **附件链接点击保存（2026-11-26）**：正文 `asset://<64 小写 hex>` 链接点击不再弹
> 「打开外部链接」，而是选择目录后把本机已验证字节按原文件名保存（重名追加 `-2`）；
> 资产未下载/只有占位时提示先同步，不执行附件。保存走后台 executor，`create_new`
> 独占创建（不覆盖/不跟随符号链接）；非法 `asset:` scheme 明确拒绝，不落入可确认的
> 外部打开；文件名清洗含 Windows 保留名前缀与 200B UTF-8 截断。回归：
> `link::asset_links_*`、`attachment::link_markdown_recovers_original_file_name`、
> `attachment::download_name_is_sanitized_and_unique`。
> **附件**：旧的侧栏「插入附件…」路径输入条**已移除**；粘贴（`Ctrl+V`/`Ctrl+Shift+V`）
> 与拖放是唯一导入入口（ADR 0019 §8）。剪贴板分流优先级：本应用元数据文本 → 文件 →
> 图片 → 普通文本；每批 ≤10 文件 / ≤100 MiB / 单资产 ≤20 MiB，整批一个撤销组；
> 内容寻址去重；正文提交后按 `asset://` 扫描**整篇对账** `asset_refs`；本机未引用资产清理见下文（relay/跨设备 GC 仍后置）。
> **Windows 真机（2026-11-14，用户确认）**：dev-sync Create/Join/自动同步闭环正常；
> TLS/remote_tls 未测（按用户要求后置）。
> **邀请链接（ADR 0014 S1）**：创建端生成 15min 一次性 `mn-pair://join?...`（token 仅
> fragment）；加入端 redeem 为 PENDING（durable、可重启，token 不落盘）；创建端批准后
> 加入端取 self grant/bootstrap 进 Main。
> **多 vault（ADR 0014 S2–S3b）**：relay schema 11、22 张租户表带 `vault_id` +
> `VaultScope`、v1→v10→v11 迁移；`/v2` 全数据面 + 一次性创建票据 + v2 租户鉴权/限流；
> 客户端 `api_version`、`mn-pair://create` 票据创建、同 relay 多实例、v2 邀请链接 `api=2`。
> **ManagementCapV2（ADR 0015 S4a–S4c + ADR 0016 S4d1a/b，2026-11-14，当前 `abb4cbd`）**：
> schema 12；relay 控制提交链/CAS/dedup、Upgrade/Cap/Device/Invite/rotation/Recovery 全链路；
> 客户端库已能回放控制链、选择 cap、realm3 鉴权、ApprovalEnvelope 双签、submit/回执/重放。
> **S4d1c App 管理 UI + S4d2 relay 审批收件箱已实现**（见 ADR 0016 实施记录）；
> relay schema 14（approval_jobs/signatures）；真实 vault 未启用 V2、TLS/Windows 未验。
> **V2 管理 UI 默认隐藏**：个人用户使用 V1 设备列表/邀请/移除即可；设置页只在
> `MENGHUNOTE_EXPERIMENTAL_V2=1` 时显示 V2 管理区（实验）。
> **内嵌 Web 管理 + 旧入口移除（ADR 0018 S1–S4b，2026-11-16，当前为 12 组语义提交）**：
> S1 独立 admin listener/token/session/CSRF/Host 白名单；S2 schema 13 `vault_registry` +
> 原子 claim/cancel；S3 fenced 在线删除（admission + 事务复核、WS 关闭、分批可恢复 purge）；
> S4a 最小 Web 管理页面（列表/详情/创建领取链接/取消/删除确认）；S4b 移除旧入口：
> `POST /v2/admin/create-tickets`、`sync::admin_ticket`、App「管理员创建」/admin secret、
> 主 CLI `delete-vault`、`dev_server --issue-ticket`。App Create 只保留「粘贴创建链接」；
> `status` 改为只读 existing-only（不迁移/不建库）。首次配置改为 Web 管理面
> 「创建领取链接」→ App 粘贴；手工步骤见
> [`docs/notes/dev-sync-manual-test.md`](docs/notes/dev-sync-manual-test.md) 的 S4b 章节。
> 测试：relay 380 / sync 618 / app 默认 **546** / `--features dev-sync` **697** / `--no-default-features` **418** / i18n **16** / plugin-api **24** / storage **201** / editor 287 / markdown 45。
> **Markdown/列表（ADR 0019 S1，2026-11-16）**：新增纯 crate `crates/markdown`
> （`pulldown-cmark = "=0.13.6"`，default-features=false），列表块树/投影/GPUI
> gutter/hanging indent/Enter 同级与空项退出；图片 Object Block 只读预览（S2a）。
> 回归：无空格 `-`/`1.`/`#` 不成块、列表缩进不画引用条、空列表 Backspace 只删空格、
> 删到纯数字后不残留惰性续行缩进/空缩进行、空白行不继承列表缩进。
> **S2b（2026-11-16）**：粘贴/拖放导入、资产入库、单事务插入、引用对账、旧路径输入条
> 移除已完成（ADR 0019 §8）；Mermaid/表格 Object 与物理资产 GC 仍后置（S3）。
> S2a：整行图片 Object 投影（占位符 U+FFFC）、后台受控解码（PNG/JPEG/WebP/GIF、
> 边长≤8192/16MP/128MiB、LRU 128MiB）、选中不展开源码、工具条编辑/复制、
> 缺失/损坏降级占位；headless 7 个图片集成测试。
> S2b 测试：app 默认 **183** / `--features dev-sync` **414**；storage+editor+markdown+text
> **361**；新增 `headless_import`（10：粘贴 PNG/同图去重/多文件单事务+撤销重做/失败整批
> 回滚/文本与强制文本/IME/对账幂等/拖放/SVG/持闸）、`attachment` 单测 6、
> `editor::clipboard` 单测 6、`replace_asset_refs` 单测 4。
> 历史整理（2026-11-16）：97 个提交整理为 12 组语义提交；
> `v0.4-sync` tag 未移动；`v0.5-sync-web` 打在整理前 12 组 tip。
> **同步 UI 收口（2026-11-16，整理后归入 `72358b9` + 后续微调）**：主界面不常驻 DevSyncPanel；
> 侧栏动作行（＋笔记/＋文件夹/导出）移到列表上方；唯一的「⚙ 设置」在侧栏底部，
> 打开 AppRoot 设置页（relay/实例/安全指纹 + 可展开的同步面板）；底栏只保留紧凑同步状态
> （点击仍可打开 AppShell 测试用同步设置页），不再有独立齿轮。侧栏旧状态移除；
> `sync-status` / `settings-panel` / `settings-close` / `settings-toggle-sync` 为固定 selector。
> worker/持闸/协议未动。
> **同步卡死修复（2026-11-16，整理后归入 `72358b9`）**：窗口激活回调把
> `scheduler.on_network_recovered` 的 `Start` 决策丢弃，scheduler 留在 Running 但没人派发；
> 手动同步永远 `单操作在途`，重启后激活再次触发。现改为退回 pending（清
> `last_auto_start`），下一拍 tick 正常派发；另保留“无真实 op 时清理陈旧轮次”保险。
> 回归：`window_activation_never_leaves_scheduler_running_without_dispatch`。
> **同步 TLS 握手分类 + 安全暂停出口（2026-11-25）**：现场 `received fatal alert:
> UnrecognisedName`（入口按 SNI 回 alert 112）被错误归入 `SyncError::Tls` →
> `SecurityPaused`，一次瞬时告警就把自动同步永久停住（只能重启）。现拆开：
> `Tls` 只表示**本地证书校验失败**（链/主机名/有效期/信任根，仍不重试）；
> 对端 alert / 握手协议失败改为 `TlsHandshake`（`is_retryable()`），按网络错误
> 5/10/20…退避，握手未建立、没有任何信任事实变化。另补安全暂停唯一人工出口：
> 设置 →「安全」→ 指纹区 `settings-security-retry`「我已核对，重试同步」
> （只清内存暂停，不清 pin/信任，本轮仍完整校验）。详见 ADR 0013 §4 实施记录；
> 回归：`tls_peer_alert_retries_with_backoff_instead_of_pausing`、
> `security_review_retry_clears_only_the_in_memory_pause`、
> `dev_sync_autosync::status_line_selector_and_manual_regressions`。
> **用户可见时间统一本地化（2026-11-25）**：三类时间原来都显示 **UTC**
> （ADR 0012 早期"dev-only 不引时区依赖"的遗留，UTC+8 下比本地时间早 8 小时）：
> ① 底栏「已同步 HH:MM」→ `hhmm_local`（`hhmm_utc` 已删）；② 管理面 cap 生效/过期
> 与审批签署/截止 → `format_unix_local`（去掉 "UTC" 后缀，`format_unix_utc` /
> `civil_from_days` 已删）；③ 导出目录名 → 本地时间戳，并新增
> `unique_timestamp_label`（重名/DST 回拨的同一墙钟秒加 `-2`/`-3`，不覆盖既有导出）。
> `chrono` 早已是 app 直接依赖，不再有"不引时区依赖"的约束。
> 回归：`hhmm_local_is_local_time_not_utc_and_zero_padded`、
> `unix_formatter_uses_local_time_and_known_dates`、
> `timestamp_is_fixed_width_and_uses_local_time`、
> `unique_timestamp_label_avoids_existing_export_directories`。
> **同步传输诊断日志（2026-11-25）**：`crates/sync` 新增 `trace`（有界 256 条环形缓冲，
> 脱敏）：http 层记请求/连接/TLS/读写字节与耗时，relay 层记路径/状态/字节，pull/push/
> asset/catchup/integrate 记阶段与计数；Prepare/Integrate/Finish/`sync_once` 失败时
> `dump_recent(40)` 打印最近轨迹（30s 节流），`MENGHUNOTE_TRACE_SYNC=1` 实时打印 Info。
> 只记公开事实（方法/路径/耗时/字节/错误文本），不含 token/明文/密钥。详见
> `docs/notes/dev-sync-manual-test.md` §3.1。
> **同步 UI 可观测性（2026-11-25）**：设置 →「同步」新增「同步日志…」覆盖层
> （`settings-sync-log`/`sync-log-panel`）：快照进程内 trace（最近 256 条，默认全部），
> 支持 `INFO/WARN/ERROR` 筛选、刷新、复制全部（与 stderr dump 同形）；Esc 先关日志再关设置。
> 同一分类新增只读「仓库大小」行（`settings-vault-size`）：主库+WAL、`assets.byte_len`
> 之和、未 ACK 的 outbox 行数、待应用 inbox 行数；口径见 `crates/app/src/dev_sync/vault_size.rs`。
> **设备名随控制链（ADR 0028，S0–S5 + 修订 B）**：用户选 A（V1 控制链新 kind
> `device.profile`，协调升级），2026-11-26 修订 B 增加**设备自签** `device.profile.self`：
> 任何 active 设备**只能改自己**的名字，不需要管理审批；管理设备也不能改其它设备。
> `DeviceProfileV1`（trim 1..=64 字符、`updated_at` 单调）+ 两个互不复用签名域
> （`MN/v1/device-profile\0` / `MN/v1/device-profile-self\0`）；relay schema **v17**
> （`devices.display_name`/`profile_updated_at`/`profile_signer` +
> `vaults.control_format` + `log.device_id`，14→17 纯新增列）+ `POST /device-profiles`（管理/自签 + CAS +
> 幂等）+ 管理页设备表；客户端 replay 验签投影 `MemberView.display_name`；Join 设备
> 只有本机行渲染「改名…」；其它设备没有入口。
> **旧客户端 replay 到未知 kind 会 fail-stop：relay 必须先升级、所有设备随后一起升级**；
> `/state` 字段 16 `control_format`（1/2/3）已实现：新客户端在 replay 前拒绝更高格式，
> 旧 relay 不返回该字段按 1。回归：`dev_local::rename_device_*`、
> `join_device_renames_itself_and_peer_sees_it`、
> `renamed_device_name_is_visible_on_the_other_device`、`migration_v15`、
> `relay/tests/device_profile.rs`（管理 6 + 自签 3）。
> 评审修复：relay 强制 `profile.encode() == 原始字节`（验签/落库/去重同源）、
> 客户端 `updated_at = max(now, current+1)`、名字拒绝零宽/BiDi/行分隔符。
> 改名端点有 kill switch：`RELAY_ALLOW_DEVICE_PROFILE=0/false` 时 `POST /device-profiles`
> 直接 403，不必回滚 schema/客户端。
> **relay 同步日志按设备归属（schema v17）**：`log.device_id`（认证 actor）+ 索引
> `log_device`，管理页「同步日志（最近 50 条）」显示设备名/短 id/kind/时间；`[req]`
> 请求日志带 `device=<短 id>`；`/log` wire 响应不变。详见
> `docs/adr/0028-device-profile-on-control-chain.md`。
> **relay 传输 keep-alive（ADR 0030，2026-11-26）**：现场大差异同步反复
> `TLS 握手失败（≈19.2s）`，根因是每个请求新建 TCP+TLS。`StdTcpTransport` 现对
> 所有方法复用单条 keep-alive 连接，按 Content-Length/chunked 分帧读响应；GET/HEAD
> 复用失败重连一次，POST/PUT 复用失败直接返回错误（不隐式重放），连接/握手可重试
> 错误重试一次（`Tls` 证书失败不重试）。回归：`http_transport::get_requests_reuse_*`、
> `post_requests_reuse_*`、`write_reuse_failure_is_not_retried`、`keep_alive_reconnects_*`、
> `chunked_response_*`；`SharedTransportPool` 跨阶段复用（app worker 持有，fork 独立空池）。
> 评审加固：响应体 32 MiB 硬上限、
> 拒绝非法/冲突 `Content-Length`、跳过 `1xx`（拒绝 `101`）、空闲 25s 丢弃。详见
> `docs/adr/0030-relay-http-keepalive.md`。
> **同步多页拉取（2026-11-26）**：`sync_once` 改走 `pull_all`，一轮只读一次
> `/state`，连续消费最多 8 页（页未满/无进展提前停）；每页仍单独 durable 提交
> cursor/inbox，控制链缓存跨页复用，避免每页重复 `/state`+`/control`。
> 单页 `pull` 语义保留（测试/精确一页调用方）。回归：`pull_all_consumes_multiple_pages_*`。
> **两阶段多页拉取 + 追平续批（2026-12-05）**：两阶段 Prepare 原先走单页
> `pull_with_state`（一轮最多 256 条），多页只接进了旧 `sync_once`——现场日志
> （一轮拉 256 条、下一轮再拉 7 条）证明点一次「同步」追不平远端差异。现在 Prepare
> 改走 `pull_all_with_state`（复用 ADR 0033 的 `/state`，一轮最多 8 页，与
> `sync_once` 对齐）；`Backlog` 增加 `remote_pending`
> （`confirmed_highwater - received_seq`），成功轮收尾只要 inbox 或远端落后还有量
> 且本轮有进展，就续批——**手动轮同样续**，不再把剩余留给 45s 周期轮；零进展仍转
> `NoProgress`。回归：`two_phase_prepare_consumes_multiple_pages_in_one_round`、
> `manual_round_continues_while_remote_pages_remain`、
> `caught_up_round_does_not_schedule_continuation`、
> `durable_backlog_reports_known_remote_events`。
> **两阶段 `/state` 复用（ADR 0033，2026-11-27）**：Prepare 的 state 直接传给
> `pull_with_state`；Finish ACK 的 state 直接传给 `members_with_state`，两阶段不再各
> 多读一次 `/state`；仍走回滚/auth_rev/epoch 校验，不跨 client/轮次缓存 state。
> 两阶段 SyncOnce 的 Finish 直接下发 `DevicesListed`，宿主不再补发 `ListDevices`；
> 若成员刷新失败（`members=None`），宿主必须回退 `ListDevices`（`devices_refreshed`）。
> **真实 TLS 验收（2026-11-27）**：用户提供的一次性 v2 创建票据已在
> `https://<relay-host>`（地址已脱敏，真实域名见运维私档）走通 create → publish → invite → join → 双向同步；
> Linux 客户端 + 系统信任根，真实 TLS 下 keep-alive/UPDATE 预取可用。Windows 侧本日
> 真机确认；25s 代理空闲、401/403、4 worker 握手计数当时仍待 U5/U8（2026-12-15 已在
> Linux 真实 TLS 补验 25s 空闲、403/吊销重认证、轮换 apply、650s soak 与 worker 握手；
> 401 由 `http_relay.rs` 单元测试覆盖，见下方「Linux P0 同步矩阵」）。
> 结果见 [`docs/notes/real-tls-acceptance-20261127.md`](docs/notes/real-tls-acceptance-20261127.md)。
> 当前持久实例：vault `576939cb0e81bc4c170f4528eb914297`，A/B 在
> `.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297/`（仓库内、已 `.gitignore`；
> 旧 `49e23f25` 的 `target/tmp` 实例已被清理），A 恢复码 0600 保留；夹具接口见
> [`docs/notes/real-tls-acceptance-20261127.md`](docs/notes/real-tls-acceptance-20261127.md)。
> 真实 TLS worker 池实测：24 条 UPDATE → `update_prefetch=24`、整轮只新增 **5 次**
> TLS 握手（主路径 + 4 worker），7.00s；`tls_handshake_count()` 为只读诊断。
> 第一次票据的本地实例是临时目录、已删除，不能再作为 A 使用。
> **缓存/预取指标（2026-11-27）**：`PullReport` 增加 `page_prefetch_hits` /
> `asset_prefetch_hits` / `update_prefetch_hits` / `control_cache_hits` / `token_cache_hits`；
> 同步摘要和 `[sync] prepare` 日志直接打印，用于判断缓存是否真的生效；`[sync] pull` 只打印页/资产/UPDATE 预取指标。
> **跨轮 token 缓存（ADR 0032，2026-11-26）**：app worker 复用短期设备 token；
> 安装要求 origin/vault/device/API 一致且剩余 >60s，`/state.auth_rev` 不匹配或
> 401/403 时清缓存重认证；TTL 用 `expires_at - server_time` 推本机 `Instant`，
> 不受墙钟偏移影响；token 不实现 `Debug`。回归：
> `control_cache_is_reused_across_sync_rounds`（同时断言 token 命中）。
> **跨轮控制链缓存（ADR 0031，2026-11-26）**：app worker 通过
> `RelayContext::with_control_cache` 复用已验证控制链；只在 pin/instance/manager/API
> 吻合时安装，安装后仍由 `/state` 的 `control_rev/auth_rev/epoch` 校验，不缓存 token、
> 不跳过签名/成员校验。错误路径不 join 慢预取；ASSET 预取仅瞬态/鉴权错误回退串行。
> 回归：`control_cache_is_reused_across_sync_rounds`、
> `control_cache_hits_only_after_full_compatibility_and_builder_order_is_safe`。
> **同步分片并发预取（ADR 0029，2026-11-26）**：`fetch_object_inner` /
> `verify_update_event` 先并发取分片（≤4，读路径 only），再串行验签/解密/落库；
> 只有具体 `HttpRelayClient` 提供只读 fork（共享已刷新 bearer token，不共享控制链/
> pin），fake 自动回退串行；wire/schema 未变，trace 增 `prefetch` scope。
> **页级预取已完成**：`pull_all` 在消费当前页时后台拉下一页；成功页先提交 cursor/高水位
> 再 join，最后一页不预取；预取失败回退串行。fork 前 token 余量不足 5 分钟会提前续期。
> **跨对象 UPDATE 预取**：同一页 4 个长驻 worker（各一条独立 keep-alive 连接，跨对象复用），
> 消费后滚动补位；仍按事件顺序验签/解密/落库，失败只回退该对象串行。
> 现场 84 条 UPDATE 实测 pull **2165ms**（4 worker、约 77ms RTT、无新增 TLS）。回归：
> `multiple_updates_in_one_page_use_cross_object_prefetch`。
> 跨对象资产预取已完成：同一页最多 2 个 ASSET/64MiB 并发下载+验证，失败回退串行。
> 回归：`multipart_asset_download_uses_parallel_prefetch_and_stays_byte_exact`
> （9 MiB / 3 片）、`pull_all_consumes_multiple_pages_*`。详见
> `docs/adr/0029-parallel-part-prefetch.md`。
> **图片对象交互（2026-11-17）**：悬浮/选中显示 Obsidian 式两按钮「放大」「编辑源码」；
> 放大按钮或已选中图片再次单击打开遮罩（点击/Esc 关闭）；图片 hitbox 悬停手形；
> 原「复制 Markdown」按钮移除以保持两按钮。
> **Windows 剪贴板 BMP（2026-11-17）**：CF_DIB 经 GPUI 转 BMP，`stage_image` 落库前
> 统一转 PNG（`image` 增加 `bmp` feature），粘贴写出 `![粘贴图片.png](asset://…)`
> 并投影成图片对象；CF_DIBV5 仍是缺口。
> **普通链接打开（2026-11-17）**：`[text](url)` 解析 destination，按可见文本区间命中，
> **单击即打开**（Ctrl/Cmd 同样打开），悬停手形；末尾边界不误触；其它 scheme 明确拒绝。
> **交互修复（2026-11-17）**：设置页按窗口高度限高并可滚动；wiki 链接悬停手形、
> 末尾边界不跳转、点击仅命中 display 可见区间（修复上一行误跳）；右键菜单动作后
> 吞掉同一次手势的 mouse-up，修复根目录笔记/文件夹右键重命名被立刻提交。
> **表格拖拽反馈（2026-11-17，S3b6）**：点列/行把手立即选中整列/整行（半透明填充+
> 强调边框，把手变色）；拖动超过 3px 只在表头顶线/表格左线显示一个跟随指针的小块
> ghost +「第 N → 第 M」文案（不复制整行/整列），插入线/落点同步；Esc/点外清除选中，
> 单元格点击优先；drop 后选中移动到新下标。
> **实测修正（2026-11-17）**：单元格改为单击即进入**原地浮层编辑**，表格始终完整
> 显示、不再压成一行 cell 文本；复用 RenameInput 的 IME，Enter/Esc/点外/Tab 走同一
> 提交路径；编辑时隐藏原 cell 文字与正文选区/光标，避免重影/双光标。
> 图片遮罩支持滚轮 0.5–4.0 缩放并阻断底层滚动；图谱滚轮也阻断穿透。
> **S3b5 表格拖拽重排（2026-11-17）**：悬浮/选中表格显示列顶部 / 数据行左侧把手，
> 拖动按槽位重排行/列，插入线提示，Esc/拖出取消；一次释放一个 EditRequest + undo，
> caret 不变、表格仍为 Object；行尾换行留在槽位，列重排对齐一起移动。
> **图谱 G0+G1（2026-11-17）**：`GraphModel`（tree+notes 节点、已解析 wiki 边、去重权重、
> 自环/未解析/悬空统计、确定性圆周布局、800/3000 上限）+ 侧栏「图谱」全屏覆盖层；
> 平移/缩放/悬停邻居/点节点打开笔记。
> **图谱 G2（2026-11-17）**：局部图 depth 1–3（默认 2，无当前笔记回退全库）、
> 文件夹/标签/未解析过滤、搜索定位/居中/Enter 打开、LOD、方向箭头；未解析只画
> 灰色虚线占位（不可打开），不自动建笔记。大库后台布局/缓存仍待 G3。
> **Mermaid M1（2026-11-17）**：`merman 0.10.0` 精确 pin（all-diagrams+complete-svg，
> 不引 ELK/Node/WebView）；`render_svg` 输入/输出上限 + catch_unwind + SVG 形状校验；
> 11 个渲染测试。
> **Mermaid M2（2026-11-17）**：```mermaid fenced block 投影为 Object；后台线程
> `ResvgSafe` SVG → GPUI `SvgRenderer` 光栅化，per-view LRU 64MiB/64 项；渲染中占位、
> 失败回退源码、工具条「编辑源码/重新渲染」；无新增依赖。**光标/选区在 block 内时
> 保持完整源码可编辑、不投影 Object，布局回落到普通 fenced code 行高（不再出现
> “大光标”）；**非空选区跨过 block 时仍保持 Object 并正常渲染**，拖选不会突然
> 切源码/变长；空 Mermaid 永远显示源码、不出现“等待渲染”占位。**
> **Mermaid M3a（2026-11-18，暗色 + CJK 回退）**：`render_svg_for_preview(source,
> ThemeId)` 用 merman 内置主题编译器绑定 `RenderRequest::with_theme`——
> 浅色 `ThemePreset::EditorLight`、深色 `EditorDark`；`MermaidService` 的 `Job`/
> `RenderFn` 携带 `ThemeId`，worker 按 key 的主题渲染（不读全局状态），浅/深色
> key 各渲染一次、切主题旧 key 失效、切回命中缓存。编译预设前把
> `Microsoft YaHei` / `Noto Sans CJK SC` 插入 SVG 字体栈（通用族仍在最后；
> 不引入字体文件/依赖）；真实中文标签在 headless 深色 AppShell 下占位 → Ready，
> 真实 `SvgRenderer` 光栅化有文字墨迹（对照空标签 0 像素）。浅色侧 `A-->B` 的
> 自然尺寸由 168×156 → 168×162（EditorLight 排版），headless 几何断言已同步。
> 测试：app 默认 **380** / `--features dev-sync` **626**；mermaid 单测 16、
> mermaid_preview 12、headless_mermaid 5 + headless_mermaid_theme 1；fmt/clippy 干净。
> **导出 / 子进程超时隔离仍待 M3 后续；Windows 真机字体回退观感未验。**
> **反引号补全（2026-11-17）**：普通输入自动配对、成对中间跳过、行首 ``` 自动补
> fenced block；表格/代码块/HTML/IME 组合中不触发，一次按键一个撤销组。
> **资产 GC dry-run（2026-11-17）**：storage 只读扫描候选，保护根=正文引用/历史版本/
> 同步 outbox/无本地字节/baseline journal；保护根解析不确定时整次 fail-closed；
> 只报告，不物理删除、不改 orphan_since/schema。
> **全部附件窗口（2026-11-28）**：设置 →「同步」→「查看所有附件…」打开只读覆盖层；
> storage `list_asset_usage` 列出全部 `assets`（已引用/未引用/仅占位）+ 引用次数与
> 笔记标题，app 侧 `onboarding::attachment_list` 做状态/摘要，AppRoot 后台读取并渲染；
> 原文件名未入库，展示名优先取已物化正文的 Markdown 链接文字，缺失才回退
> `附件-<hash8>.<ext>`；删除仍走扫描/清理二次确认。
> 回归：storage `list_asset_usage_includes_all_assets_and_reference_titles`、app
> `attachment_list` 3、`sync_ui_product::local_vault_attachment_list_shows_all_assets`。
> 详见 [`docs/notes/attachment-list.md`](docs/notes/attachment-list.md)。
> **附件预览与 GC 首次标记（2026-11-29）**：「全部附件」点击图片行打开预览覆盖层
> （后台解码 PNG/JPEG/WebP/GIF 首帧；点击任意处 / `Esc` / 关闭按钮退出，列表保持
> 打开）；首次扫描的孤儿（`orphan_since = NULL`）现在显示候选计划并允许「清理…」
> 只标记（不删除），候选为 0 时列出正文引用/历史版本/同步队列/基线/占位计数，不再
> 误报「没有未引用资产」而附件列表却有未引用行。
> 回归：app `dev_sync::asset_gc` 8、`onboarding::attachment_list` 5、
> `sync_ui_product::local_vault_asset_gc_first_scan_marks_candidates_instead_of_empty` /
> `local_vault_attachment_list_previews_images`。
> **表格 cell 行内 Markdown（2026-11-17，S3b7）**：cell 非编辑时渲染粗体/斜体/
> 删除线/行内代码/普通链接，编辑浮层仍显示源码；`\|` 在行内代码里仍是字面 `|`；
> 不支持块级/图片/合并单元格/富文本；cell 链接单击打开（不做 Ctrl/右键）。
> 编辑器内部灰色状态条已移除，保存/同步状态统一由 shell 底栏承担。
> 列表项（含引用内列表）的行内 Markdown 有 app headless 回归，光标在行尾也不会显露标记。
> 侧栏提示（未解析链接/导入错误）移到「图谱」入口**上方**，不再把图谱顶上去。
> 设置覆盖层拦截滚轮/触控板滚动，滚设置页不再带动底层笔记滚动。
> V2 管理 UI 默认隐藏（`MENGHUNOTE_EXPERIMENTAL_V2=1` 才显示）；个人路径回到 V1。
> 设备页默认只保留设备列表/邀请/移除；轮换入口默认隐藏（`MENGHUNOTE_EXPERIMENTAL_ROTATION=1`）。
> **S3b3/S3b4 表格删除与右键插入（2026-11-17）**：表格浮层增删行/删列
>（表头不删、至少保留 1 列、删除后修正选中格）；编辑器右键「插入 → 表格」，
> 默认 2 列 × 1 数据行，一条 EditRequest，右键不移动 caret。拖拽重排仍未做。
> **S3b2 表格单元格编辑（2026-11-17）**：单击选中格、再次点击/F2/Enter 就地编辑；
> 编辑态 display 只显示该 cell 文本，草稿只写镜像，提交/`Tab` 一条 `EditRequest`，
> `Esc` 零请求恢复；未转义 `|` 写 `\|`；加行/加列/任务/图片回归通过。删除行列、
> 拖拽重排仍未做。
> **S3b1 表格加行/加列（2026-11-17）**：表格右下角浮层「+ 行」「+ 列」；只插入
> 不替换，加列同时扩表头/分隔行/所有数据行；一次点击一个 EditRequest/undo 组，
> caret 不落进表格内部。单元格编辑、删除行列、拖拽仍是 S3b2。
> **S3a 表格 Object（2026-11-17）**：GFM 表格解析成 `TableBlock`（表头/分隔行/数据行/
> cell 源码区间/对齐），图片与表格共用 `ObjectBlock` 投影；只读表格自绘、整块选中、
> 工具条「编辑源码」/Esc 往返；单元格编辑、加行加列、拖拽仍是 S3b。
> **S3 任务列表（2026-11-17）**：任务框 `[ ]`/`[x]` 解析出精确源码区间，
> 隐藏态自绘复选框；点击只发一个 `EditRequest` 切换 3 字节（不动 caret/其它字节），
> 进 undo；嵌套/有序/`[X]` 独立切换。表格 Object、物理资产 GC 仍未做。
> **Wiki L2（2026-11-17）**：L2a 正文 B 事务按解析结果重建 `links`（`kind='wiki'`，
> 当前结构树解析 `to_note_id`，未解析写 NULL）+ 状态栏「反向链接 N」右侧面板；
> L2b 重命名联动改写（仅解析到该笔记的 target；alias/heading/路径保留；活动来源走
> 活动 driver 防 stale 覆盖；失败只报告不回滚）。未做持久化重试入口。
> **Wiki 双链 L1（2026-11-17）**：`[[Note]]` / `[[Note|alias]]` / `[[Folder/Note]]` /
> `[[Note#Heading]]` / `[[#Heading]]` 解析、投影隐藏括号、单击打开、unresolved 灰色波浪线；
> 目标解析按路径精确 > 标题（大小写不敏感）> 最短路径，歧义/无匹配只提示不自动建。
> 代码/围栏/转义/`![[...]]` 不解析；links 物化/反向链接/重命名联动（L2）仍后置。
> **Windows 真机（Web 管理/claim/App 粘贴）与真实 TLS relay 未验；S4d1c/S4d2 已实现
> （Linux headless + relay 测试），真实 V2 vault/TLS/Windows 仍待验。**

- **脚手架已就位**：Cargo workspace + `crates/app`（空窗口），依赖基线**已编译验证通过**。
- **版本管理**：当前主分支 **`main`**（2026-11-22 从零重建：整理前 `dev` 的 **303 个提交**
  按主题合并为 **30 组语义提交**；首个提交日期 **2026-11-22**，是独立 root，不与旧历史共祖；
  最终 tree 与整理前 tip `9e666d1` **逐字节一致**）。逐条映射与验证见
  [`docs/notes/history-rewrite-20261122.md`](docs/notes/history-rewrite-20261122.md)。
  旧 `dev` 分支保持原状，仅作历史参照，**不再作为开发主线**。
  6 个 annotated tag（`v0.1-slice6` / `v0.2-gpui-kit` / `v0.3-search` / `v0.4-sync` /
  `v0.5-sync-web` 等）**均未移动**，仍指向整理前历史；
  tag 只打"已被真人验过"的状态。
  文档里的旧 commit 锚点已**清除**（历史文档）或**改指新语义提交**（当前状态）；
  `docs/notes/history-rewrite-20261113.md` / `history-rewrite-20261116.md` /
  `commit-attribution.md` 三份历史账本保留原哈希以便追溯。
  **2026-11-28 第二次整理（保留云端基座）**：以 `origin/main` / tag `0.1.0`（`d52f841`）为基线，
  把其后 **161 个未推送提交按主题合并为 29 组语义提交**；`main` 共 **60 个提交**，
  `origin/main` 是祖先、push 为快进；云端之后 29 个提交的 message 与 tree 均不含整理前旧哈希，
  文档锚点已改指这些语义组。
  整理结果已推送，`origin/main` 与本地同步。
  **2026-12-06 第三次整理（未推送段）**：以 `origin/main` = `b3939c3` 为基线，把其后
  **33 个未推送提交按主题合并为 8 组语义提交**；历史整理后 `main` = `b926db8`，共 **71 个提交 /
  ahead origin 8**，`origin/main` 仍是祖先、push 快进无需 force；最终 tree 与整理前逐字节一致，
  tag 未移动。
  **当前版本 `0.4.0`（2026-12-20，annotated tag `0.4.0`）**：`Cargo.toml` `[workspace.package] version` 由
  `0.3.0` 升为 `0.4.0`，16 个 `menghunote-*` crate 通过 `version.workspace = true` 继承，
  设置页 About 由 `env!("CARGO_PKG_VERSION")` 读取（GPUI Kit 版本构建期读 `Cargo.lock`）；
  Android `versionName` 同步为 `0.4.0`、`versionCode` 为 `3`。`0.3.0`（lightweight `a60410a`）、
  `0.2.0` 未移动。仍非生产放行版本。发布摘要与后续版本记录见 [`CHANGELOG.md`](CHANGELOG.md)。
  **2026-12-20 第四次整理（未推送段）**：以 `origin/main` = tag `0.3.0`（`a60410a`）为基线，
  将其后本地提交整理为 **5 组语义提交**（合并 0.13.0 中间升级、关于页版本硬编码修正与文档清理），
  整理后 `main` 共 77 个提交；随后发布 `0.4.0`（当前 `main` 共 **78 个提交 / ahead origin 6**，
  `origin/main` 仍是祖先、push 快进无需 force）。
  `target/`（体积很大，本机已超 100G）与本地 vault 不入库；**Lead review 一律看 `git diff`**，提交前必须三绿。
- 已落盘：[`AGENTS.md`](AGENTS.md)、[`docs/outdated/0000-kickoff.md`](docs/outdated/0000-kickoff.md)、
  [`0001-storage-format.md`](docs/outdated/0001-storage-format.md)（**已作废**）、
  [`0002-editor-core.md`](docs/briefs/0002-editor-core.md)（含附录 A–E 实测事实）、
  [`0003-storage-sync-consolidated.md`](docs/briefs/0003-storage-sync-consolidated.md)、
  [`docs/adr/0001-storage-format.md`](docs/adr/0001-storage-format.md)、
  [`docs/adr/0002-editor-core.md`](docs/adr/0002-editor-core.md)、
  [`docs/adr/0003-module-boundaries.md`](docs/adr/0003-module-boundaries.md)。
- **已验证（2026-11-09）**：`gpui-component` **0.9.0** 依赖 **`gpui-pre` 0.3.11 + `gpui-base` 0.9.0**（longbridge 血缘），
  与本基线 `gpui-unofficial` 1.27 **不同源**，`Element` / `Entity` 类型不可互换 → **不可混用**。
  探测方式：一次性临时包（自带 `[workspace]`）+ `cargo tree`，只验不提交，已完成并删除。
- **下一步（按 [ADR 0003](docs/adr/0003-module-boundaries.md) 的 6 个切片）**：
  ① ~~切片 1「text 收口」~~ **已完成并验收**（2026-11-09）：`crates/text` 是唯一实现（四个坐标 + `SourceRange` + 唯一 `CoordError`），`storage → text`，无重复自由函数；
  ② **协议已冻结**：`crates/storage/src/session/protocol.rs`（ADR 0002 §9 的消息集，`pub mod session`）；
  ~~切片 2（storage 会话核）~~、~~切片 3（editor 纯模型）~~、~~切片 4a（自动 flush 调度 + B 物化驱动）~~ **均已完成并验收**；
  ③ ~~切片 4（无头端到端）~~ **已完成并验收** → **S0 通过**；
      ~~切片 5a（app 单 Element，首次 GPUI）~~ **已完成并验收**（identity 渲染 / 命中 / 选区 / 滚动，截图已核）；
      ~~切片 6a（storage composition 闸门）~~、~~6b 支撑（driver undo/redo 转发）~~、~~切片 6b（IME 输入闭环，自动化部分）~~、~~切片 6c（grapheme 删除 API）~~、~~切片 6d（app 退格/Delete 接线）~~ **均已完成并验收**；
      真机发现并修复：空行上折叠光标被误画成选区高亮；软折行选区整体右移 14px（根因是 `PAD_X` 在几何与绘制两处各加一次）。
      **I-beam 的教训（三次尝试后定稿）**：① 在 paint 里采样 `mouse_position()` → 无重绘就漏判；② 自建根容器 `on_mouse_move` 状态机 → 整体失效。两者都是"没先查框架"。
      **正确做法是 gpui 原生机制**：`prepaint` 里 `insert_hitbox`，`paint` 里 `set_cursor_style(IBeam, &hitbox)`，由框架在命中链变化时调 `reset_cursor_style` 自动切换。
      **以后遇到"悬停/交互态"这类需求，先查框架有没有一等公民 API（hitbox、hover、cursor 都属于此类），再考虑自建。**
      **IME 真机验收通过**（2026-11-10，用户确认）：微软拼音打字、候选窗跟随光标、`Esc` 取消、空格上屏、`Ctrl+Z` / `Ctrl+Shift+Z` 均正常 → **切片 6 关闭**（task-14 complete）。
      **已知缺口**：ADR 0001 §3.2 的「克隆备份必须换新 `peer_id`」尚未验证（`peer_id` 不入库，属设备身份/同步切片）。
      **多进程并发写同一库**：当前生产只有一个 Vault / 一条写连接，不会自争锁；但 `synchronous=FULL` + 慢盘下，
      第二个 Vault 并发写可能耗尽 5s `busy_timeout`（写者饥饿，早期诊断）。将来做备份/迁移进程并发写时，
      需在 Vault 写入路径加**有界** BUSY 重试，并接受"错误延迟变长、可能掩盖持续冲突"的代价。
- **S2 源码投影编辑器已完成（2026-11-10，真机验收）**：Markdown 语义扫描 → `ProjectionMap` 真实省略 →
  `EditorController` 输出 display 文本/双向映射 → app 按投影渲染（隐藏标记、caret 进入显现、命中映射）→
  语义样式（粗体/斜体/行内代码/删除线/链接）→ 块级度量（h1–h6 字号、围栏代码等宽、逐行行高）。
  **编辑与移动都走 display 语义**：退格/Delete/方向键先取可见 grapheme，再映射成最小 source 区间——否则会删到
  隐藏的 `**` 或把 caret 落进标记中间。**允许删除"已显现的"标记**（此时它是可见文本，等同直接改源码）。
  **空标题特例（2026-11-24）**：标题只有标记（`## ` / `##   `，内容为空或全空白）时标记
  **永不隐藏**——否则 caret 离开后整行消失、与空行无法区分；块级语义仍是标题。
  引用块缩进/左侧竖条已完成（`text_left_for_row` 收口，绘制/命中共用一套左边界）。
  已知未做：其它块级样式（列表项符号需要 Replace/Object 段）、`***`/同种定界符嵌套、跨行行内。
- **S3 导出已完成（2026-11-10）**：整库单向导出 Markdown 到 `<vault>/export/<时间戳>/`，文件名清洗（Windows 非法字符 / 尾空格点 / 空标题 / 大小写不敏感去重）
  与目录结构镜像；导出取 `BodyDoc::text()`（源文）**不是** UI 的 display 文本；后台执行，2000 篇 1126ms，导出期间 UI 可交互。
- **S4 检索已完成（2026-11-11，真机验收）**：`crates/search`（Tantivy 0.27 + cang-jie `ForSearch`，
  analyzer = 去空白 token + LowerCaser）+ `IndexManager`（代目录 + meta 指针发布、启动对账、
  查询前新快照做墓碑终检并扩候选、事件增量 + debounce）；app 侧 Ctrl+K 浮层、**自绘 IME 输入**
  （`search_input.rs`；`gpui-component` 的 Input 无 `EntityInputHandler`，文本输入必须自绘）、
  snippet 高亮、↑/↓/Enter/点击跳转、点空白关闭、Ctrl+A 全选（Ctrl+C/X/V 明确 v1 不做）。
  **教训**：`WM_CHAR` 注入绕过 IME，自动化能打字 ≠ 输入法可用；文本输入控件必须真机验。
- **S5 检索体验（2026-11-11，真机验收）**：总计/单行→多行摘要（命中行全量、单行 160B 截断 + 省略号）、
  `Aa` 大小写敏感与 `整词`（关=子串，trigram 召回 + 原文校验）开关、两阶段重建进度条、按笔记分组折叠（默认 3 行）。
  索引 schema v2：**索引体积约 2.5×**；查询 p95 全量多行摘要后 **27.8–39.9ms**（仍 <50ms 门槛）。
  **批量物化（S6）**：逐篇物化瓶颈是"每篇一个事务"（占 97.9%），改 `reconcile_batched`（200/批）后
  2000 篇物化 46.8s→0.38s、进程启动→索引就绪 **44.2s→6.2s**；首建剩余主成本是建索引（1.7–2.4s）。
- **同步/加密（S7）进行中（2026-11-11，ADR 0006）**：`crates/sync-proto`（MNE1 信封/CDE/错误码/limits）→
  `crates/sync`（根/KEK/槽/DPAPI/HPKE/设备证书）→ `crates/relay`（axum+SQLite 密文中继）→ storage 桥 →
  bootstrap/GC → 轮换 → Windows 两设备验收。v1 必做含两 checkpoint GC、恢复码、独立管理权；附件只做最小分片传输，UI 后置。
- **UI 框架已切 GPUI Kit（2026-11-10，ADR 0004，真机验收）**：`gpui = { package = "gpui-kit", version = "=0.10.0" }`（精确 pin），
  平台入口 `gpui::platform::application()`；`text`/`editor`/`storage` **零改动**。
  探针结论：0 签名变化、0 trait 不匹配、仅 1 处平台入口；迁移后三绿 329 用例 + UI smoke 10/10 + 用户真机 IME/DPI 通过。
  迁移/探针 worktree 与临时分支已清理；**升级必须整套对齐**，见 §1 依赖基线。
- **应用级主题（ADR 0021 P1/P2，2026-11-18，`d41c7f3`）**：
  `crates/app/src/theme.rs` 定义 `ThemeMode { Light, Dark, System }` / `ThemeId` / 91 个语义 token；
  内置浅色**逐色等于**迁移前硬编码（零视觉回归），新增深色；全局 `ThemeState`（`RwLock`）+
  `current_theme()` / `theme_id()` / `set_mode()` / `apply_system_appearance()`；
  `editor::theme::*` 的 81 个取色函数保留为兼容包装（读当前主题，600+ 调用点零改动）。
  `ThemeMode::System` 用 `observe_window_appearance` 跟随 OS（`AppShell` / `AppRoot` 各订阅一次），
  启动无窗口回退浅色；**默认模式 = System**。本机偏好 `theme.json`（`MENGHUNOTE_THEME_PATH` /
  `%LOCALAPPDATA%\menghunote` / `$XDG_CONFIG_HOME/menghunote`），只存 `mode`（+ 可选 `theme_id`），
  原子写、损坏/未知回退 System、不阻塞启动、不同步/不写正文。
  设置页「外观」（浅色/深色/跟随系统）在 AppRoot 设置页（标题下）与 AppShell 设置页底部；
  切换立即生效、不重建编辑器、不丢选区/滚动/撤销栈、不产生 `EditRequest`。
  Mermaid 缓存 key 的 `PREVIEW_THEME` 改为真实 `theme_id`（切主题重渲染一次）；图谱/表格/任务框/
  图片遮罩/工具条/状态栏/侧栏全部从 token 取色；4 处散落遮罩 `rgba` 已收口。
  测试：app 默认 **363** / `--features dev-sync` **608**；新增 `headless_theme`（4）与
  `headless_theme_ui`（1，dev-sync）+ theme 单测 7；fmt/clippy 干净。
  已知限制：自定义主题包（P5）后置；Mermaid SVG 内容暗色配色属 M3；真实 OS 外观切换/像素/DPI
  仍需 Windows 真机验；默认 demo 构建（无 `dev-sync`）没有设置页（仍默认跟随系统）。
- **i18n 基础设施 + 首批迁移（ADR 0020 P1，2026-11-18，`d41c7f3`）**：
  新增纯 crate `crates/i18n`（`menghunote-i18n`，零外部依赖、不依赖 GPUI）：
  `Locale { ZhCn, En }`（`LC_ALL`→`LANG` 解析；未知/`C`/缺失回退中文，Windows 无
  `LANG` 等价默认 `zh-CN`）+ `LocaleMode { ZhCn, En, System }`；消息 id 常量
  （`settings.*`/`sidebar.*`/`editor.menu.*`/`status.*`，宏生成 `ALL`）+ 静态
  中英 catalog；`t(id)` 回退链 **当前语言 → 英文 → 中文 → key 本身**、
  `t_with` `{name}` 插值、`t_count` 英文 `one/other` 两 key 复数（中文同形）。
  **不引入 fluent 等重依赖**（最终格式选型留到插件 API 冻结前，ADR 0020 §8/§9）。
  本机偏好 `language.json`（`MENGHUNOTE_LANGUAGE_PATH` / 平台配置目录），只存
  locale（`system`/`zh-CN`/`en`），原子写、损坏回退 `System`、不同步/不写正文；
  `main.rs` 启动调 `language_settings::init_from_disk()`。
  设置页「语言 / Language」（中文 / English / 跟随系统）与「外观」并排（同一设置页），
  切换立即生效、只重绘，不重建编辑器、不丢选区/滚动/撤销栈、不产生 `EditRequest`。
  首批迁移：设置页固定文案（外观/语言/同步区标题、按钮、错误/提示）、侧栏
  （笔记/新建/文件夹/导出/图谱/设置/反向链接标题与空态）、编辑器右键菜单
  （插入/表格/打开链接/复制链接/复制 Markdown）、状态栏固定提示（反向链接/同步）；
  动态数据/路径/错误原文不翻译。详细覆盖与未迁移清单见 ADR 0020 §9.4/§9.5。
  测试：i18n **16**；app 默认 **374** / `--features dev-sync` **620**（新增
  `headless_language` 3、`headless_language_ui` 1、`language_settings`/`ui_text`
  单测 8）；fmt/clippy 干净。已知限制：不订阅 OS 语言切换（需重启/重选跟随系统）；
  未迁移页面在英文界面仍显示中文。
- **插件契约 + 第一方模块注册表（ADR 0020 P2，2026-11-18）**：
  新增纯 crate `crates/plugin-api`（`menghunote-plugin-api`；运行时仅 `serde` +
  纯 `menghunote-i18n`，零 GPUI/storage/sync）：`PluginId`（小写字母/数字/`.`/`-`，
  1–64，首尾非分隔符）、`PluginVersion`（`major.minor.patch`）、`ApiVersion`（`u16`，
  当前只支持 `1`）、`PluginManifest`（id/name/version/api_version/locales/
  capabilities/commands/panels/settings）与 collect-all `validate`；8 个 capability
  （snake_case；未知能力 serde 拒绝）；`HostServices` + notes read/write、settings、
  notifications 最小 object-safe trait（host 自有类型，不暴露 SQLite/密钥/GPUI）。
  **不实现加载器/运行时/安装/命令执行/授权 UI/签名**；manifest 校验失败必须
  拒绝加载（未来加载器的契约，本切片无加载路径）。
  `crates/app/src/modules.rs` 只读注册表固定顺序 `Sync → Mermaid → ImportExport →
  Graph`；Sync `compiled` 仅 `dev-sync`（**P1 后改为跟随 `sync-ui`，见下条**），Mermaid/
  ImportExport/Graph 总是编入且无 feature gate；`enabled` 本切片恒等于 `compiled`，
  无运行时开关/设置页 UI，未新增 Cargo feature 裁剪。
  测试：plugin-api **24**（17 单测 + 7 JSON 集成）；app 默认 **384** /
  `--features dev-sync` **630**（各 +4 `modules` 单测；P2 前 380/626）；
  fmt/clippy 干净。已知限制：manifest/API schema 未冻结；`locales` 跟随 i18n
  当前 `zh-CN`/`en`；Network/Filesystem/Clipboard/Commands 只声明无接口。

- **同步产品化 P1（2026-11-18，`sync-ui` 拆出并设为默认）**：
  `crates/app/Cargo.toml` 新增 `sync-ui = ["sync", "dep:serde", "dep:serde_json",
  "dep:zeroize"]`，`dev-sync = ["sync-ui"]`，`default = ["sync-ui"]`；
  `onboarding`/`dev_sync` 模块从 `dev-sync` 改为 `sync-ui` 门禁，`main.rs` 默认
  进入 `AppRoot`（产品 Welcome/Create/Join），显式 `--dev-sync*` 仍只在 `dev-sync`。
  `local_dev` 许可、dev CLI/setup、localhost relay 门禁、V2 管理区仍保留在 `dev-sync`；
  默认构建 `mode_allowed(LocalDev)=false`，创建链接/提交创建/邀请兑换三处 UI 明确拒绝。
  测试：app 默认 **497** / `--features dev-sync` **655** / `--no-default-features` **406**
  （旧默认不变）；新增 `tests/sync_ui_product.rs` 3 个 headless；fmt/clippy 干净。
  数据目录/迁移与 UI 去 DEV 标注**已由 P2 完成**（见下条）；TLS/DPAPI 真机仍后置；
  详见 [`docs/notes/sync-product-p1.md`](docs/notes/sync-product-p1.md)。
- **模板 / 日记：两个第一方核心插件（2026-11-18）**：
  **模板就是普通笔记**——不建独立表、不隐藏文件夹、不做保留名、不做搜索/图谱过滤；
  模板文件夹是可配置的普通目录（默认 `模板`，支持多级），其子树下任意笔记都是模板；
  日记模板可以是任意普通笔记（精确路径，不要求和模板文件夹一致）。
  占位符：`{{date}}`/`{{time}}`/`{{title}}` + `{{date:FORMAT}}`/`{{time:FORMAT}}`
  （token `YYYY YY MM M DD D HH H mm m ss s`，本地时间，最长匹配；未知占位符原样保留，
  不 panic）；不做日期偏移/脚本/正则。日记模板复用同一引擎，默认格式取模板插件设置。
  入口与行为：编辑器右键「插入 → 模板…」→ 覆盖层选择器（自绘 IME 搜索框、输入过滤、
  ↑/↓、Enter、点击、Esc），选中后把渲染后的正文插入 caret（**有选区则替换**，一次
  `EditRequest`/一个撤销组，走现有 `insert_text`；模板笔记不移动、不复制资产）；
  侧栏第二动作行「从模板新建…」（默认模板标题、**只在根级去重**、不覆盖、
  创建后打开）与「今日日记」：按 `folder + date_format` 计算路径（`/` 生成子目录，
  标题 = 最后一段），已存在直接打开，不存在时**一条结构提交**创建缺少的目录+笔记，
  模板丢失非阻塞提示 + 空日记；插件关闭时入口整行隐藏。
  设置：只写本机 `templates.json` / `daily-notes.json`（原子写、损坏回退、不同步、
  不写正文）；AppRoot 设置页卡片**末尾**追加「模板」「日记」两区（不挪动既有同步/
  实例/relay 控件位置；`settings-templates*` / `settings-daily-notes*` 固定 selector；
  自绘 IME 字段 Enter 保存、Esc 放弃；显示日期/时间示例），AppShell 的 dev-sync 设置页
  同样追加。新增 `templates.*` / `daily_notes.*` 中英文案（渲染/测试统一走 `ui_text`）。
  不改 sync/relay/storage/schema/wire；`chrono = 0.4`（`clock`）显式加入 app，lock 里仍是
  **0.4.45**（只多一条 `menghunote-app → chrono` 依赖边）。
  测试：app 默认 **497** / `--features dev-sync` **655** / `--no-default-features` **406**；
  i18n **16**；
  新增 `headless_templates` 7、`headless_notes_plugins_ui` 2（`sync-ui` 产品构建）、
  `templates` 单测 7、`daily_notes` 单测 7、`ui_text` 1；fmt/clippy 干净。
  已知限制：路径精确/大小写敏感；无相对日期/日历/
  周期笔记；设置字段不做失焦自动保存；设置不参与多设备同步。详见
  [`docs/notes/templates-daily-notes.md`](docs/notes/templates-daily-notes.md)。

- **Bases 普通笔记嵌入（2026-11-25，`wip`）**：
  `![[X.base]]` 整行独占 → 编辑器投影成只读表格 Object（表头 + 前 50 行，
  超出显示「还有 N 行」），点击打开目标 `.base`；宿主按 `BaseEmbedRequested`
  回填快照，错误/找不到显示占位；不写回、不实时订阅底层变化。
  另支持 fenced ` ```base ` 内联 YAML 嵌入（同一套只读表格；光标进入块内显示源码）；
  工具栏已启用功能（排序/分组/筛选/搜索）文字用强调色高亮。
  测试：app lib **740**、`headless_bases` **32**（含文件/内联嵌入快照 + 点击打开）、
  workspace **3375 passed / 0 failed**；UI 未真机验收，`wip:`。

- **Bases P0 互操作/筛选/看板空态（2026-11-25，整理后 第 16 组 `537f34d`）**：
  `.base` 导入（拖入侧栏 / `import_base_file`；纯解码校验、逐字节落库、导入→导出
  round-trip、同名 ` 2` 不覆盖）；嵌套筛选组纯模型 `bases/filter_tree.rs`（35 单测）
  与属性值模型 `bases/property_values.rs`（32 单测，`note.*` 候选 + 类型归一化已接
  筛选值选择器）；嵌套筛选组已接面板（递归组、ALL/ANY/NOT、加条件/子组、删组）；
  看板新建先显示「添加列」空态，选分组属性后出列再拖卡片。
  测试：app lib **736 passed**、`headless_bases` **30**、`headless_base_import` **4**；
  UI/拖放/看板空态未真机验收，仍 `wip:`。

- **日记日期格式预设（2026-11-25）**：
  设置 → 日记新增「日期格式预设」行：平铺 `YYYY-MM-DD` / 按年月 `YYYY/MM/YYYY-MM-DD`
  （推荐、新装默认）/ 按年月日 `YYYY/MM/DD`；点击即原子写 `daily-notes.json`，同步
  日期格式输入框与「今天的日记」示例行。自定义格式仍可手打（Enter 提交）；不匹配
  预设时三个按钮都不高亮。预设由 `date_format` 反推，**不新增持久字段、不升 JSON
  版本**；路径仍由 `note_path` 计算（`/` 生成子目录），引擎未改。
  `DEFAULT_DAILY_DATE_FORMAT` 改为 `YYYY/MM/YYYY-MM-DD`，只影响无配置文件/缺字段的
  回退；已有 `daily-notes.json` 的 `date_format` 原样保留，不迁移、不重写。
  不做平铺日记自动迁移（后续切片）。新增 i18n `daily_notes.presets_label` /
  `preset_flat` / `preset_year_month` / `preset_year_month_day` / `preset_recommended`。
  测试：app 默认全量 **1043 passed / 0 failed（71 suites）**、`daily_notes` 单测 **13**、
  `headless_notes_plugins_ui` **6**（含预设写盘/幂等/自定义用例）、`headless_templates`
  **8**、`headless_daily_template_picker` **2**、i18n **16**；`--features dev-sync`
  定向 **6**；fmt/clippy 干净。**Windows 真机（按钮观感/点击/输入框同步）未验，wip 提交。**
  详见 [`docs/notes/templates-daily-notes.md`](docs/notes/templates-daily-notes.md) §7.1。

- **笔记属性 / YAML frontmatter（2026-11-19）**：
  笔记第 0 行输入完 `---` 就**立即**补成 `---\n\n---\n`（不用 Enter）；「笔记属性」
  面板作为正文顶部块（随正文滚动，不固定在窗口上方；可折叠、可一键清除全部属性；
  key/value 行内编辑、添加、删除），源码 frontmatter 永远隐藏，初始 caret 落在正文起点；
  正文起点 Backspace 不会删到隐藏的 `---`。正文里的 `---` 投影成空行 + 自绘分隔线。
  每次提交一条整篇替换（一个撤销组），写回后 caret 回正文起点。
  纯解析/渲染在 `crates/editor/src/model/frontmatter.rs`；面板在
  `crates/app/src/note_properties.rs`；文案 `properties.*`。
  测试：editor **292** / app 默认 **577** / `--features dev-sync` **728** /
  `--no-default-features` **455**；新增 `headless_excalidraw` 9 个属性/分隔线用例。
  已知限制：属性很多时面板整体下推正文；只支持常用 YAML 子集；编辑会重写整段
  frontmatter（注释/空行不保留）。**2026-11-23 起**支持属性类型（文本/数字/复选框/
  日期/列表；**显式类型表**，默认 Text、手动切换、vault 级按 key 生效）、`tags`
  系统固定类型、Text/Tags 历史值补全、属性右键菜单，所有属性输入框**失焦即保存**
  （`property_input.rs` 统一），详见下方新条目。

- **笔记顶部标题 / 路径 / 前进后退（2026-11-19）**：
  笔记主体顶部固定 header：`← →` 历史按钮 + `文件夹 / 子文件夹 / 标题` 路径面包屑 +
  可编辑大标题；点标题进入 `RenameInput::new_note_title`，提交走与侧栏 F2 相同的
  `commit_rename_node`，侧栏/文件名同步。历史只存 `node_id`（上限 100、forward 分支丢弃），
  鼠标侧键 `MouseButton::Navigate(Back/Forward)` 在根视图接收，整个窗口生效。
  selector：`note-header` / `note-path` / `note-title` / `note-title-edit` /
  `note-nav-back` / `note-nav-forward`。**按钮禁用态（2026-11-24）**：没有对应历史时
  文字用 `text_disabled` 灰色、不挂 hover/点击回调（点击被完全拒绝）；刚启动只有
  当前一篇 → 前后都禁用，后退过之后前进才可用、回到最新一篇又变灰。
  测试：app 默认 **577** / `--features dev-sync` **728** / `--no-default-features` **455**；
  新增 `headless_excalidraw` 2 个 header/history 用例（该计数是当时快照，最新见 0024/0025 条目）。
  已知限制：header 固定不随正文滚动；面包屑只读；历史不跨重启；无多标签页。详见
  [`docs/notes/note-header-navigation.md`](docs/notes/note-header-navigation.md)。

- **重命名输入：IME 光标 / 失焦即保存 / 同文件夹重名拒绝（2026-11-24）**：
  真机反馈（截图 `任务gen'z.base` + 候选窗）三处修复，全部收敛在
  `crates/app/src/sidebar_rename.rs` + `shell.rs`：
  ① IME 组合在名字中间时 caret/候选窗跟着 preedit 内部光标（`GCS_CURSORPOS`），
  不再画到整个名字末尾/输入框最左边；`bounds_for_range` 返回真实 caret 矩形，
  组合/上屏/取消都 `invalidate_character_coordinates`；
  ② 新增 `RenameEvent::Blur`：窗口**捕获阶段**检测"点在输入框外面"，宿主按"失焦即保存"
  提交（标题 + 侧栏行内重命名），所以点 `.base` 表格/侧栏空白/状态栏都会立即落库，
  不必切换笔记；`Esc` 仍只取消，组合中不提交；
  ③ 同一文件夹下笔记标题唯一（trim + 小写；只比笔记，目录与笔记同名仍允许）：
  标题/侧栏重命名与拖放移动都拒绝并保持编辑态/原位，新建去重函数统一同一口径。
  测试：`sidebar_rename` 单测 + shell 单测、`headless_note_title` 3、
  `headless_sidebar_interactions` 2；app 默认 **535** / `--features dev-sync` **695**
  / `--no-default-features` **458**（`dev_identity::app_shell_uses_identity_peer_for_structure_and_session`
  与 `onboarding_create_link::settings_show_api_version_and_public_pin` 是本机
  Linux 基线既有失败，已用 stash 在 HEAD 上复现）。详见
  [`docs/notes/rename-ime-and-duplicate-names.md`](docs/notes/rename-ime-and-duplicate-names.md)。

- **属性行内编辑框 + 侧栏底部占位（2026-11-24）**：真机反馈两处 UI 修正：
  ① 属性 value 编辑从"固定 300px、悬在行中间的浮层"改成 **Obsidian 式整行字段**
  （`property-edit`：行宽 - 16、高 26、左侧类型图标 + key 只读 + 竖分隔线 + 右侧输入框；
  输入框 `new_cell_selected_frameless` 不再自带白底/边框；List/Tags 的「逗号分隔」提示
  留在字段右端）；补全下拉改为与值输入同左边界、右边缘拉到面板内边距；
  key 编辑仍是 key 格上的小浮层。
  ② `AppRoot` 的底部动作行（vault 切换器 + 设置）绝对定位盖在侧栏底部，
  原来提示文字会从两按钮的 6px 缝隙透出；`AppRoot` 用
  `AppShell::set_host_bottom_overlay_top(62)` 告知动作行顶边，AppShell 侧栏
  `pb(62 - 24)`（自己状态栏 24）提前收住；直接构造 AppShell 不留白。
  测试：`headless_properties` 16（新增 `value_editor_spans_the_row_instead_of_a_fixed_width_box`）、
  `headless_sidebar_interactions` 13（新增 `host_bottom_action_row_reserves_sidebar_space`）；
  fmt/clippy 三套 feature 干净。详见
  [`docs/notes/note-properties.md`](docs/notes/note-properties.md) §3.2、
  [`docs/notes/ui-refactor-settings-ribbon-sort.md`](docs/notes/ui-refactor-settings-ribbon-sort.md) §2。

- **笔记本地编辑历史（ADR 0024 H1，2026-11-19）**：
  笔记右键「历史记录…」→ 本机时间线覆盖层（按时间倒序，来源/标题，只读预览）；
  「恢复为新笔记」创建根级 `原标题（历史）` 并整篇写正文，不覆盖当前、不改 CRDT 历史。
  捕获：`AppShell` 2s 周期 timer（源文变化才写，首次打开只设基线）+ 切笔记/关窗 flush；
  storage 用 v1 `versions` 表 + migration v4（`source`/`device_id`/`body_hash`），
  `body_zstd` 存 zstd(UTF-8 Markdown)，`asset_hashes` 沿用 asset_gc 口径，
  每篇保留最近 200 个版本/90 天（同事务裁剪），只追加、不查 relay。
  selector：`note-history` / `note-history-panel` / `note-history-row-<N>` /
  `note-history-preview` / `note-history-restore` / `note-history-close` /
  `note-history-empty`；菜单为笔记第 2 项（`menu-item-1`，可读 `menu-item-history`）。
  测试：storage **206** / app 默认 **592** / dev-sync **743** / no-default **470**；
  新增 `storage/tests/history.rs` 5、`headless_note_history.rs` 6。
  已知限制：2s 轮询不是严格 debounce；无 diff/分页/搜索/跨设备；恢复只复制正文，
  资产字节不复制。详见 [`docs/notes/note-history.md`](docs/notes/note-history.md)。

- **Excalidraw 嵌入预览（ADR 0025 后续切片，2026-11-19）**：
  普通 Markdown 整行 `![[目标.excalidraw]]`（支持 `|别名`）解析为 `ObjectKind::Drawing`，
  投影成一个图片式 Object（隐藏源码）；`ImageService` 用合成 key
  `drawing://<theme>/<target>` 请求，宿主 `vault_asset_provider` 在后台线程解析目标
  （路径唯一优先/标题唯一兜底）、读正文、`scene_json_to_png` 导出 PNG 再解码；
  缺失/失败显示「画布笔记不存在 / 画布预览加载中… / 画布预览失败」占位。
  单击预览发 `EditorEvent::WikiLinkRequested` 打开目标画布笔记（不移动 caret/不进源码）；
  无悬浮工具条；混排行内、代码/引用/列表/缩进里的 `![[...]]` 不解析。
  解析在 `crates/markdown`（`DrawingSpan`），模型在
  `crates/editor/src/model/markdown.rs`（`MarkdownDrawing`），绘制在
  `crates/app/src/editor/view.rs`，PNG helper 在 `crates/app/src/drawing.rs`。
  测试：markdown **53** / editor **299** / app 默认 **592** / dev-sync **743**；
  新增 `headless_excalidraw_embed` 2、`headless_excalidraw` 2（真实 provider 渲染 + 点击打开）。
  已知限制：预览缓存 key 只含 theme+target（目标画布在别处改后同视图可能看到旧图）；
  无 DPI 重新渲染；真实 Windows 像素/DPI 待验。详见
  [`docs/notes/excalidraw-embed.md`](docs/notes/excalidraw-embed.md)。

- **画布离开自动保存 + 空画布嵌入（2026-11-27，真机反馈修复）**：
  真机反馈「画了没自动保存、重开空白」「`![[...]]` 显示画布笔记不存在」。根因两处：
  ① 「切换笔记 / 重命名 / 删除 / 关窗」直接丢弃覆盖层，不写正文；② 新建画布正文是
  空串，`scene_json_to_png` 把空串当损坏 → provider 返回 `None` → 占位「画布笔记不存在」。
  现在所有会丢弃覆盖层的离开路径先 `autosave_drawing_overlay`：有未提交改动就整篇
  写回活动编辑器（一条 `EditRequest`/一个撤销组），序列化或写入失败则**中止离开**
  （覆盖层保留）；「关闭（不保存）」仍显式丢弃。空串/纯空白按**空场景**导出空白
  PNG（嵌入显示空白画布，不再误报不存在）。重命名/删除**其它**节点不再误丢当前画布。
  **普通笔记转写 `![[note]]`（2026-11-28）**：markdown 解析所有整行
  `![[...]]`（`EmbedKind::Drawing/Base/Note`）；`EditorController` 仍用
  `ObjectKind::Drawing` 承载“整行嵌入”，app 按 kind 分支。普通笔记由宿主创建
  **只读 `EditorView` 子视图**（`EditorView::new_read_only`）：完整 Markdown 渲染、
  默认 360px 内滚动、右上角常驻放大按钮切换 720px、点击打开目标/`#标题`、禁止
  递归转写；目标缺失/自嵌入只写占位文案；已知媒体后缀继续按普通文本（wiki 图片/
  附件嵌入尚未做）。改名联动复用 `drawing_embed_sources_for_title`（普通笔记目标也扫）。
  回归：`headless_note_embed` 5、`headless_excalidraw` 33、storage `rename_links` 11、markdown/editor
  `drawing_tests` 全绿。**Windows 真机复验待用户。**
  **画布手写笔/触摸输入仲裁（ADR 0034，2026-11-28）**：Windows 平台子类化
  `WM_POINTER`，只接管画布矩形内开始的 pointer；笔 → 合成鼠标（合成期间
  `with_pen_event` 标记，物理鼠标在笔落下期间屏蔽），触摸 → 单指平移 / 双指
  `pinch_zoom`，不落笔；`GetMessageExtraInfo` + 最近 pointer 过滤兼容鼠标，
  **不调用 `EnableMouseInPointer`**（它会改物理鼠标且不可回滚）。画布新增
  `canvas_origin`/`canvas_bounds`/`pinch_zoom`/`.on_pinch`，`AppShell::render` 每帧
  同步画布矩形并消费触摸队列。
  **手写模式（同日增补）**：状态栏「手写模式：开/关」可手动切换；笔进入画布范围
  （`PEN_NEAR`）时自动开启，平台层先进入保护再等 `AppShell` 同步编辑器状态。
  模式开启后画布只放行笔（以及不产生线条的 Selection/Hand）；鼠标在画布内不能
  落笔，笔在画布范围内时触摸不 pan/zoom（手掌抑制），画布外鼠标/触摸仍正常。
  手动关闭后笔未离开画布前不会反复自动开启。压感/倾斜/橡皮擦/笔按钮仍后置。
  见 `docs/adr/0034-stylus-input-reservation.md` 与 `docs/notes/canvas-touch-input.md`。
  **触摸优先输入 + 窄屏紧凑布局（ADR 0035，2026-11-29）**：平台层安装时用 COM
  `IDirectManipulationManager::Deactivate` 停用 gpui 自带的 DirectManipulation
  （否则触摸被它整体截走、坐标还取鼠标位置），自己接 `WM_POINTER`：画布矩形内仍是
  单指平移/双指捏合/轻触合成左键；矩形外把 `gpui::TouchEvent` 喂给 gpui 的跨平台
  触摸识别器（轻触 → 合成鼠标按下+抬起，拖动 → 像素级滚动 + 惯性，长按 →
  `LongPressEvent`）。界面上的**双指轻触**（两指都不拖动、900ms 内全部抬起）由
  `TouchRouter` 判定为**右键菜单**（两指中点；拖动/超时/三指/先拖动过都不弹，
  画布内两指仍是捏合），经 `request_context_menu` 队列交给 app 合成右键按下。
  `AppShell::pump_touch_input` 用 **`window.defer`** 分发
  （render 期间实体被 lease，直接分发会 double-lease panic）；长按监听挂在根的
  1×1 `canvas` 的 paint 上（`Window::on_mouse_event` 只能在 paint 期间注册），
  下一帧合成右键按下复用既有右键菜单。物理鼠标/键盘/IME 路径逐字节不变；
  `MENGHUNOTE_TOUCH=pointer|dmanip|off` 可回退。窄于 **720** 逻辑像素时图标栏+侧栏
  收进左侧抽屉（标题栏「☰」/点遮罩收起，打开笔记自动收起）。headless：
  `headless_touch` 10（轻触打开/落 caret、拖动滚动、长按菜单、双指轻触菜单、
  鼠标与键盘回归、420×860 抽屉开合）+ `platform::touch` 单测 19。Android 原生后端仍不存在
  （需 GPUI 平台后端 + 存储根目录 + 软键盘 IME），见 `docs/adr/0035-touch-first-input.md`。
  **画布改名联动内嵌 + 缺失块编辑（2026-11-27 真机反馈）**：重命名画布笔记后，
  全库正文里的 `![[旧名.excalidraw]]` / `.base` 自动改写成新标题（storage
  `drawing_embed_sources_for_title` 扫全库正文，活动笔记走
  `rewrite_drawing_embed_targets`；保留路径前缀/别名；此前只改 `[[wiki]]`，
  改名后旧嵌入显示「画布笔记不存在」）。内嵌画布是**整行块**（`ObjectPaint.rect`
  铺满内容宽、`preview_rect` 只画预览图），右上角**常驻「⤢ 放大」**按钮（不依赖
  hover，每个可见画布一枚 `drawing-zoom-<i>`），不给「编辑源码」；点预览打开目标，
  点整行右侧空白只选中块、不跳转、不落 caret（选中块时隐藏 caret）。行内重命名
  默认**只选主名、不选 `.excalidraw`/`.base` 后缀**；
  用户手动改后缀时允许提交，但提示「笔记类型可能随之改变」（不自动保留后缀）。
  回归：`headless_excalidraw::renaming_canvas_rewrites_existing_embeds`、
  `embedded_drawing_toolbar_offers_zoom_but_not_edit_source`、
  `clicking_embedded_drawing_row_blank_selects_block_without_caret`、
  `removing_canvas_suffix_warns_but_is_allowed`、storage `rename_links` 10 个。
  **手写笔无原生支持**：GPUI 只暴露鼠标事件，无压感/倾斜/橡皮擦；自由笔用速度
  模拟压感（`simulate_pressure`）。真压感需要平台层 `WM_POINTER` + GPUI 事件扩展。
  **画布重命名让位（2026-11-27 真机反馈）**：画布打开时侧栏 F2/右键「重命名」
  与顶部标题重命名会让覆盖层暂时不渲染，焦点归行内输入框（vendor 每帧自抢焦点，
  否则键入全进画布、文件名改不了）；`drawing_yields_to_modal()` 加入
  `editing.is_some() || title_edit.is_some()`。回归：
  `headless_excalidraw::renaming_a_canvas_note_keeps_keys_in_the_rename_input`；
  画布 31 / 侧栏交互 13 / ui 9 / wiki 重命名 2 全绿。
  **注意**：行内重命名默认全选整段标题，直接输入会替换掉 `.excalidraw` 后缀；
  若希望自动保留后缀，需要再改 rename 提交逻辑（本轮未做）。
  **Object 命中改为 rect-strict（2026-11-27 真机反馈）**：点击内嵌画布块末尾的空白
  会误打开目标画布；根因是 `geometry.object_at` 只按行命中（整行都算对象块）。
  现改为必须落在 `ObjectPaint.rect` 内，块右侧空白/上下内边距正常落 caret；
  图片/表格/Mermaid/Base 同一入口一并收紧（表格单元格仍按 cell rect 命中）。
  回归：`headless_excalidraw::clicking_whitespace_around_embedded_drawing_does_not_open_it`、
  `headless_images::clicking_whitespace_around_an_image_does_not_select_it`；
  图片 13 / excalidraw 27 / 表格 49 / ui 9 / import 11 / bases 35 / mermaid 5 全绿。
  **Windows 真机复验待用户（点块右侧/下方空白不应选中或打开）**。
  **`Ctrl/Cmd+S` 直接保存正文**（2026-11-27 追加）：覆盖层在捕获阶段拦截 vendor
  的「Save to…」文件对话框，把场景 JSON 写回活动编辑器并**保持覆盖层打开**、
  清除脏标记；写回失败保留覆盖层并提示。vendor 工具栏的「Save to…」菜单项仍是
  **导出场景文件**，不写笔记正文。
  测试：`headless_excalidraw` **26**（新增切换自动保存、关窗自动保存、空画布嵌入
  空白预览、`Ctrl+S` 就地保存且不弹 vendor 对话框）、`drawing::tests` **10**；
  fmt/clippy 干净。**Windows 真机复验待用户（画布内画几笔 → 直接切笔记或关窗 →
  重开；`Ctrl+S` 不应弹保存路径；嵌入空画布应显示空白）**。详见
  [`docs/notes/excalidraw.md`](docs/notes/excalidraw.md) §8、
  [`docs/notes/excalidraw-embed.md`](docs/notes/excalidraw-embed.md) §1。
  **左下角配置带 + 画笔/形状“下一笔样式”面板（2026-12-01）**：主菜单从左上角移到
  左下角，与撤销/重做、缩放排成一行；属性面板改为左下角、浮在配置带正上方。无选区时
  画笔/矩形/菱形/椭圆/箭头/直线工具显示“下一笔样式”面板（`legend-stroke-width` /
  `legend-stroke-style` / `legend-sloppiness` / `legend-pressure` / `opacity-slider`），
  控件写入 `document.style`，下一次落笔直接继承；选中元素的面板行为不变。切换绘图
  工具会**清空选区**（否则面板显示旧元素样式，用户在真机上要的是下笔前调线宽）。
  Pressure 只是“按速度模拟”开关（`labels.pressure` 各语言沿用英文 `Pressure`，
  与上游/参考截图一致），**默认关闭**：开着时线宽被运笔速度带着走、面板里选的粗细
  不明显（真机反馈），真实压感仍后置；预览与落笔改用同一条 `streamline_points` +
  `free_draw_outline`（`canvas::InkStyle`），不再“画时细、松手粗”。面板**默认收起**，
  由底栏调色板按钮 `tool-style-toggle`（仅绘图工具出现，展开时高亮）展开/收起，
  面板自身不带关闭按钮；画笔宽度 5 档
  `width-hairline/slim/thin/bold/extra`（0.25/0.5/1/2/4，形状仍 3 档）。面板高度上限用
  **画布内容区**高度（`self.viewport`，已扣侧栏/顶栏原点），不是整窗高度。回归：
  `ui_ui_integration::drawing_tools_open_a_style_panel_at_the_bottom_left`、
  `the_footer_style_toggle_opens_and_closes_the_tool_panel`、
  `the_main_menu_and_preferences_open_from_the_bottom_left`、
  `the_style_panel_anchors_to_the_embedded_canvas_not_the_window`、
  `render::constant_width_ink_follows_the_stroke_width_setting`；vendor 48 UI +
  app `headless_excalidraw` 34 全绿。**Windows 真机观感待用户验收**。
  **画布跟随远端刷新（2026-12-02，真机反馈「笔记不重开就不更新」）**：另一台开着
  同一画布时，远端 adopt 只更新隐藏的 `EditorView`，覆盖层是打开时的快照，必须
  重开笔记才看到新内容。现在覆盖层打开期间每 500ms 跟踪一拍：正文被外部改过时，
  干净则重载场景（保留本机 zoom/scroll/主题），脏则保留本机笔迹并提示一次冲突、
  暂停后台刷新。脏判定只比**场景内容**（基线用默认 appState 序列化），平移/缩放
  视口不算改动，否则会误判冲突而停止刷新。**不做定时自动保存**（用户决定）：
  写回正文仍只有「保存并关闭」/`Ctrl+S`/离开画布三条显式路径。回归：
  `headless_excalidraw::external_body_update_refreshes_the_open_canvas_without_reopening`、
  `a_dirty_canvas_keeps_local_ink_and_does_not_overwrite_remote_updates`、
  `panning_the_canvas_is_not_dirty_and_still_follows_remote_updates`、
  `drawing::tests::reload_from_external_preserves_the_local_viewport`（画布 37）；
  另修 `dev_sync_ui` 的 `AppShellEvent` 穷尽匹配（侧栏折叠事件新增后
  `--features dev-sync` 测试编不过）。**两机同步观感待 Windows 真机验收**。
  **内嵌画布预览跟随更新（2026-12-02）**：`![[x.excalidraw]]` 预览原来只在
  `EditorView` 重建时重渲染（目标保存后要重开笔记）。现在 `AppShell` 构造期订阅
  库变更事件（`Vault::subscribe_events`，500ms 排空），收到
  `StorageEvent::BodyMaterialized { note_id }` 且活动笔记正嵌入该笔记时，调
  `EditorView::invalidate_drawing_preview(target)` → `ImageService::invalidate`
  （带失效代数，在途旧结果丢弃）→ 下一帧重渲染。回归：
  `headless_excalidraw::embedded_canvas_preview_follows_a_target_body_update`、
  `editor::object_image::tests::invalidate_drops_the_cached_preview_and_reloads_the_new_bytes`
  （画布 38、app 默认 1269）。**Windows 真机观感待验收**。

- **i18n 文案迁移收口（2026-11-27）**：ADR 0020 §9.5 的文案项全部迁完——
  图谱/搜索 **44**、同步面板 **168**、onboarding **117**、编辑器 **47**、
  侧栏/历史/回收站 **86**、设置页/指纹 **65**，合计 **528** key（中英各 528 条；
  catalog 总计 **906** 条/语言）。中文逐字不变、动态数据/错误原文/日志不译、
  `debug_selector` 未变；各切片测试与 app 默认 **1199** / dev-sync **1349** 全绿。
  剩余仅非文案项：日期/数字/相对时间格式化、RTL、字体/CJK 换行、复数
  `zero/few/many`、插件运行时命名空间装载；以及错误原文边界
  （`layout.rs` / `*FailureKind::hint` / `sanitize` 的 `{detail}` 等）。
  **Windows 英文界面观感待用户真机验收。**

- **i18n 剩余迁移 · 设置页/指纹（2026-11-27）**：
  `settings.*` 追加 **65** key（vault_manager 21 / fingerprint 22 / v2 5 / save 4 /
  security 4 / api_version 3 / copy 3 / templates+daily_notes+vault_path 3；
  中英各 65 条，catalog 841→906）：设置页/仓库管理/快捷键/指纹区、V2 实验区、
  保存/复制/安全暂停 notice。删除 `fingerprint::{NOT_TRUSTED,
  FINGERPRINT_NOTICE}` 两个 `pub const`；`settings_copy_public` 的 `label` 改
  `&str`；占位符 ALLOWED 70→81。中文逐字不变（57 条回查，含 13 连续空格与多行
  复制文本）；`debug_selector` 零改动；`templates.rs`/`daily_notes.rs` 复核后无
  遗留 UI 文案（剩余中文是落库默认目录名与日志）。未迁：`render_vault_menu`、
  兜底库名、Error 页 public fields、校验错误原文。
  测试：i18n **16**、`headless_ui` **9**、`headless_language_ui`(dev-sync) **1**、
  app 默认 **1199** / dev-sync **1349** 全绿；fmt/clippy 干净。

- **i18n 剩余迁移 · 侧栏/历史/回收站（2026-11-27）**：
  `sidebar.*` **53** + `history.*` **22** + `trash.*` **11** = **86** key
  （中英各 86 条）：右键菜单、重命名/链接联动提示、导入/导出提示、拖放移动结果、
  历史记录覆盖层、回收站覆盖层。删除 `note_history.rs` 6 个与 `trash.rs` 14 个
  `pub const`，改为 `ui_text` 取文案；`render_menu` 的 `label` 改 `String`；
  占位符 ALLOWED 60→70。中文逐字不变（86/86 回查）；`debug_selector` 零改动；
  `sidebar_rename.rs` 未改（提示在 shell 渲染）。未迁：`write_structure` 动态
  action、`ImportSource::label`（切片外）、错误原文、未命名笔记标题。
  测试：i18n **16**、`headless_sidebar_sort` **8**、`headless_ui` **9**、
  `headless_trash` **10**、app 默认 **1198** / dev-sync **1348** 全绿；
  fmt/clippy 干净。英文菜单项比中文宽（`MENU_WIDTH=148`），**Windows 真机观感待验收**。

- **i18n 剩余迁移 · 编辑器（2026-11-27）**：
  编辑器固定文案迁到 `editor.*` **47** key（image 3 / canvas 3 / mermaid 3 /
  table 6 / copy 4 / attachment 5 / link 11 / insert 11 / empty 1；中英各 47 条）：
  外部链接确认框、复制链接/Markdown/图片/代码 notice、表格工具条、图片/画布/
  Mermaid 状态占位、附件链接保存、插入/粘贴提示、编辑器空态。
  `TableStructureAction/TableDeleteAxis::label` 改走 `ui_text`；`{:?}` 两处改
  `{reason}`（输出逐字一致）；占位符 ALLOWED 57→60。中文逐字不变（47/47 回查）；
  `debug_selector` 多重集未变；`shell.rs` 只改空态一行。未迁：表格拖拽 ghost、
  links 物化错误原文、`.base` 加载占位、诊断日志。
  注意：英文表格按钮比中文宽，固定 34/46px 可能裁剪，需 Windows 真机观感验收。
  测试：i18n **16**、`app --lib editor` **123**、`headless_ui` **9**、app 默认
  **1197** / dev-sync **1347** 全绿；fmt/clippy 干净。

- **i18n 剩余迁移 · onboarding（2026-11-27）**：
  Welcome/Create/Join/InvitePending/Working/Backup/Error 七页固定文案迁到
  `onboarding.*` **117** key（welcome 23 / common 5 / create 16 / join 21 /
  invite 17 / working 8 / backup 19 / error 8；中英各 117 条）。
  `RetryKind/WorkingKind/CreateStage/JoinStage/InviteStage::label`、
  `backup_invite_ttl_text`、`join_dev_notice`、`welcome_action_card` 与 5 处
  `FormInput` placeholder 改走 `ui_text`；`WorkingState.stage` 改 `Option<String>`；
  删除 `INVITE_EMPTY_HINT`。中文逐字不变（117/117 对齐，含连续空格与 `·`/`｜`）；
  `debug_selector` 多重集 92 个与迁移前一致；`layout.rs` 错误 Display 与
  `*FailureKind::hint` 技术细节原文保持不译。
  测试：i18n **16**、`onboarding_create_link`(dev-sync) **8**、`sync_ui_product`
  **11**、app 默认 **1196** / dev-sync **1346** 全绿；fmt/clippy 干净。
  **Windows 英文界面观感待用户验收。**

- **i18n 剩余迁移 · 同步面板（2026-11-27）**：
  `dev_sync/panel.rs` + `dev_sync/state.rs` 的同步面板固定文案迁到 `sync_panel.*`
  **168** key（25 子命名空间；中英各 168 条）。`CommandKind/BusyReason/Phase/
  DevSyncState/CloseState::label` 改为经 `ui_text` 取文案（返回 `String`）；
  `task_label` 改 `PanelTask` 枚举（不再拿译文当状态比较）；删除 6 个文案
  `pub const`。中文逐字不变（状态行 `｜`/`：` 拼接有 byte-exact 单测）；
  设备名/id/指纹/路径/错误原文不翻译；占位符 ALLOWED 40→57。
  测试：i18n **16**、`dev_sync_ui`（dev-sync）**5**、`app --lib dev_sync` **60**、
  app 默认 **1195** / dev-sync **1345** 全绿；fmt/clippy（默认 + dev-sync）干净。
  注意：英文面板比中文高约 98px，dev-sync 设置卡片里语言行余量约 5px；改英文文案
  需重跑 `headless_language_ui`。**Windows 英文界面观感待用户验收**。

- **i18n 剩余迁移 · 图谱 + 搜索浮层（2026-11-27）**：
  关系图谱覆盖层（标题/范围/过滤器/搜索框/空态/复位关闭/统计 hint/notice）与
  搜索浮层（占位/状态行/计数/命中/折叠/整词/索引阶段）的固定文案迁到
  `crates/i18n`：`graph.*` **26** + `search.*` **18**（中英各 44 条），经
  `ui_text` 取文案；中文逐字不变，英文自然翻译；动态数据/错误原文不翻译。
  顺带把 `SearchInput` 占位改为构造参数（`search_input.rs`）、`BuildPhase::label`
  与图谱覆盖层渲染（`shell.rs` 图谱段）改走 `ui_text`。占位符 ALLOWED 26→40。
  测试：i18n **16**、`headless_graph` **17**、`app --lib graph` **36**、app 全量
  exit 0；fmt/clippy 干净。ADR 0020 §9.5 未迁移清单已同步（图谱/搜索已划掉）。
  **Windows 真机观感（英文界面）待用户验收**。

- **本地未引用资产 GC（2026-11-27，用户裁定本机 MVP）**：
  只清**本机** `assets` 里没有任何保护根（`asset_refs` 任意 `body_seq`/`versions.asset_hashes`/
  同步 outbox/baseline journal/无字节占位）的字节；**不碰 relay/wire/schema**。
  `orphan_since` 懒标记 + 默认 7 天宽限期：首次扫描只标记，过期后才删；
  已重新被引用/保护的旧标记在事务内清回 NULL。保护根解析失败一律 fail-closed，
  整次不写；`Vault::purge_asset_gc` 在单个 `BEGIN IMMEDIATE` 事务里重新扫描并只删
  `assets` 行（候选无引用，FK 安全；每轮 ≤4096）。
  设置页「同步 → 未引用资产」（`settings-asset-gc*`）：后台扫描 → 显示候选/可清理/
  宽限期 → 二次确认清理；完成后刷新仓库大小。文案中英 i18n。
  测试：storage `asset_gc` **14**（新增 6）、app 状态机 **6**、
  `sync_ui_product::local_vault_asset_gc_scan_then_clean` **1**；fmt/clippy 干净。
  **Windows 真机观感待用户验收**。完整 lifecycle（墓碑/设备 ACK/relay 回收）仍后置；
  详见 [`docs/notes/asset-gc-local.md`](docs/notes/asset-gc-local.md)。

- **vault 新建 / 切换 / 路径选择（2026-11-20）**：
  默认 vault 不再写 `%LOCALAPPDATA%`：Create/Join 实例目录默认
  `%USERPROFILE%\Documents\menghunote\instances\<id>`（Linux/macOS
  `$HOME/Documents/menghunote/instances/<id>`；Documents 不存在则
  `$HOME/menghunote/instances/<id>`），本地库默认同根 `local/vault.sqlite3`；
  两个表单加「浏览…」（`cx.prompt_for_paths`，目录选择），仍要求绝对路径 +
  不存在/空目录（`validate_instance_directory` 不变）；`sync.json` 与旧 `vault_path`
  原样保留、不迁移。
  设置 →「实例」每行新增「打开」：`AppShell::close_all`（有界排空/flush）→ 释放旧
  `InstanceLock` → 关设置 → 打开目标实例（成功写 active + `startup.json` mode=sync；
  失败进既有 Error 页；目标就是当前实例 = no-op）；新增「返回欢迎页」
  「新建同步 vault…」「加入同步 vault…」，均先关旧 Main 再回 Welcome / 进 Create /
  Join 表单，**不热切当前 worker**。
  Welcome 本地入口可编辑库文件路径（`app-root-local-path` + 浏览）；文件不存在时按钮明确
  「新建本地 vault」（`open_local_vault_at` 建空库、不播种 demo），成功后把实际路径写进
  `startup.json` 的可选 `local_vault_path`（旧 `{version,mode}` 仍可读；旧格式 + 旧数据根
  `local/vault.sqlite3` 仍存在时继续打开旧库，不"丢库"）。
  selector：`settings-instance-<i>-open` / `settings-back-welcome` /
  `settings-new-sync-vault` / `settings-join-sync-vault` / `app-root-dir-browse` /
  `app-root-join-dir-browse` / `app-root-local-path` / `app-root-local-browse`。
  实现：`onboarding/{app_root,layout}.rs`；新增 `headless_vault_switch` 9（产品默认）/
  7（dev-sync；本地 2 用例仅产品构建）；layout 单测 +5。
  测试：app 默认 **652** / `--features dev-sync` **799** / `--no-default-features` **501**；
  `--lib onboarding` 计数见各分类；fmt/clippy（dev-sync all-targets `-D warnings`）干净。
  已知限制：headless 不弹真实系统对话框（浏览按钮真机未验）；切换是同步关+开，大库首帧
  可能短暂停顿；`close_all` 只请求停止同步 worker（不 join，与关窗一致）；不迁移旧
  LOCALAPPDATA 下的 vault。详见
  [`docs/notes/vault-management.md`](docs/notes/vault-management.md)。

- **同步 UI 修复与 Windows release 控制台（2026-11-20）**：
  - remote_tls 不再要求「我确认要连接远程服务器（HTTPS）」勾选：Create/Join/设置全部
    去掉 `remote_consent` 字段、selector 与提交校验；仍由权威 parser 强制 HTTPS
    canonical origin 与独立 pin 校验。
  - DEV 勾选/`DEV 状态`提示/「同意开发同步」错误只存在于 `dev-sync` 构建；产品
    Create/Join 不渲染、不要求，产品不再出现 DEV ONLY 文案。
  - 邀请 PENDING 等待页每 **5s** 自动调用 `check_invite`（`busy` 防重叠；失败保留页面），
    手动「检查状态」保留；事件泵在等待页保持存活，离开后自清 `pump_started`。
  - 底栏 `sync-status` 在 AppRoot 托管的 Main 里发
    `AppShellEvent::OpenSyncSettings`，由 AppRoot 打开设置并选中 `SettingsSection::Sync`；
    不再打开 AppShell 旧组合设置页（同步下方不再混入外观/语言/模板）。direct AppShell
    测试仍保留旧 `settings_host_managed = false` 路径。
  - `main.rs` 加 `#![cfg_attr(all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows")]`：Windows release 不再弹终端窗口；debug 构建保留
    控制台日志。
  新增/重写测试：`onboarding_invite` 自动检查、`sync_ui_product` 产品无 DEV 勾选、
  `headless_vault_switch` 状态栏打开 AppRoot 同步设置、`dev_sync_ui` host-managed 事件。
  **relay 模式不再手选**（2026-11-20 追加）：设置/Join 去掉 `settings-mode-*` /
  `app-root-join-mode-*` 单选，`infer_relay_mode` 按地址自动识别（https → remote_tls，
  http → local_dev 仅 dev-sync），保存/提交仍走同一权威 parser；设置→实例的长文案
  拆成三行短说明并改为垂直 `settings-instances` 容器，去掉带连续空格的漂浮排版。
  测试：app 默认 **652** / `--features dev-sync` **799** / no-default **501**；fmt/clippy 干净。
  已知限制：TLS/Windows 真机仍未验；direct AppShell 旧设置页仅测试兼容。

- **vault 切换器 / 标题输入 / 编辑器交互 / 快捷键 / 画布入口（2026-11-20）**：
  - 左下角 `app-root-vault-switcher`：当前 vault 名 + `▾`，菜单列实例（当前 ✓）、
    `管理仓库…`；管理仓库覆盖层 `app-root-vault-manager` 提供打开/设为默认/新建同步/
    加入同步/返回欢迎页。设置里的「实例」分类已移除；切换仍是 close_all → 释放锁 →
    开目标，不重启。
  - 笔记顶部标题：`Ctrl/Cmd+V` 粘贴（单行过滤）、点击按位置落 caret、新建普通笔记
    自动进入标题编辑并全选默认名；点正文仍还给正文焦点。
  - 编辑器：Shift+单击扩选；单击改为 mouse-up 落 caret（避免按下就闪语法/蓝选）；
    `Ctrl+B` / `Ctrl+I` 包裹/取消/折叠插入成对标记，一次 `EditRequest`/撤销组。
  - 设置 →「快捷键」：7 个命令可改绑、冲突红标/汇总、单行恢复默认、立即生效；
    `shortcuts.json` 原子写；命令默认值与接线见 `docs/notes/shortcuts.md`。
  - 画布从侧栏顶部动作行移到最左 ribbon（`ribbon-canvas`），图标用
    Excalidraw `logoMark.svg`；`sidebar-new-drawing` selector 保留在 ribbon 按钮上。
  - IME 回归：`headless_ime_preedit` 用 F8 真实走 `update_preedit` → `paint_preedit`，
    断言 `preedit_paint_count > 0`；paint 增加 selection 起点兜底，防止组合串静默不画。
  - relay 部署与“默认只发 app、relay 改动需显式提醒”记入
    [`docs/adr/0026-relay-deployment-and-client-releases.md`](docs/adr/0026-relay-deployment-and-client-releases.md)。
  - 标题编辑保持 **28px BOLD / 48px 行高**（编辑态不再上移）、统一 `cursor_text()` 文本光标、
    双击按词选（`word_range_at`，CJK+ASCII 连续词、空白/标点/emoji 只选自身）；About 文案
    改为 **`GPUI Kit 0.10.0`**（中英 catalog 同步）。
  - 侧栏拖放落点改为目标行**最近的祖先文件夹**（文件夹行 = 自身、子笔记/子文件夹行 = 父文件夹、
    根级笔记行 = 根）：文件夹展开后的整个目录范围都能拖入，嵌套时落到最近一层文件夹；
    自指/后代仍拒绝，一次合法移动只写一次结构。
  - 正文 IME preedit 的 caret 改画在**组合串末尾**（不再同时画在起点）；正文 caret 约 **530 ms**
    闪烁（复用 50 ms pump 推进，输入/点击/聚焦重置，组合期间常亮）。
  - 标题 / 重命名输入框 caret 同样约 **530 ms** 闪烁（独立 timer；输入/点击/移动重置，
    `caret_blink_visible` 供 headless 断言）。
  - Main 左下角改为**一行**动作（`app-root-bottom-actions`）：vault 切换器占剩余宽度 +
    紧凑「设置」按钮，两按钮同一底边/行高；`app-root-settings` / `app-root-vault-switcher`
    selector 不变，窄窗口宽度夹紧。
  测试：app 默认 **740** / `--features dev-sync` **891** / no-default **575**；storage **274** / sync **634**；本轮硬化记录已于 2026-11-22 文档整理时清理（见 git 历史）。
  后续同批追加：
  - Welcome 重做 Obsidian 式仓库选择页：`welcome-vault-list` 左栏列同步实例+本地库并直接打开；
    右栏 `welcome-new-local` / `welcome-open-local` / `welcome-sync-remote`；同步远程只用一条
    `mn-pair://create|join` 链接自动识别，不再手填 relay/vault/恢复码。管理仓库只保留一个统一入口。
  - 新建文件夹立即进入行内重命名；点其它行/正文/空白确认。侧栏笔记/文件夹可用原生
    `on_drag`/`on_drop` 拖入文件夹或根级，一次 `write_structure("移动节点")`，拒绝自指/后代。
  - 标题栏支持鼠标拖动正/反向选字；正文 caret 只在正文聚焦时绘制，避免标题+正文双光标。
  - 编辑器补 `Ctrl+←/→` 按词移动、`Ctrl+Shift+←/→` 按词扩选、`Ctrl+L` 选当前行、
    `Ctrl+Home/End` 文件首尾、`Ctrl+Shift+Home/End` 扩到首尾、`Esc` 折叠选区。
  - IME 根因：`shape_line` 空 runs 零字形；`text_runs_for_line` 空 spans 生成覆盖全文的
    Plain run，`headless_ime_preedit` 回归。详见
    [`docs/notes/welcome-vault-picker.md`](docs/notes/welcome-vault-picker.md)、
    [`docs/notes/editor-selection-and-keys.md`](docs/notes/editor-selection-and-keys.md)。
  - **仓库自定义命名**：`InstanceEntry.display_name: Option<String>`（serde default，配置仍 v2，
    旧配置缺字段回退目录名）；Welcome 同步表单 `welcome-sync-name`，管理仓库
    `vault-manager-rename-<i>` 行内改名，空白=清除回退；不改目录/`vault_path`/身份。
  - **回收站**：ribbon `ribbon-trash` + `trash-panel` 列表/恢复；复用
    `StructureWriter::restore_note`，回原父级、不自动打开；彻底删除因多设备语义未定**未做**。
    详见 [`docs/notes/trash.md`](docs/notes/trash.md)。
  - **代码块语法高亮/灰底/复制**：`pulldown-cmark` 暴露 `CodeBlockSpan`，`syntect`（纯 Rust）
    输出 token 颜色；只经 `glyph::shape_row_code` 改颜色，不改布局/编辑/选区；
    10 个主题 token、块级 + display 两级缓存、超 256 KiB 降级无色。代码块整块铺
    `code_bg` 灰色圆角底；光标/选区不在块内时右上角浮出 `code-copy-<i>` 复制按钮
    （只复制围栏内源码、不动 caret；组合/对象块不显示）。不引入 TextView/tree-sitter/C；
    详见 [`docs/notes/code-highlight.md`](docs/notes/code-highlight.md)。
  - **IME 组合串推移**：preedit 先插入 `composition_display()` 的临时布局文本再折行，
    后续文字被真实推移/折行（不再叠字）；`Controller` source/选区不变，跨行替换也进入临时布局；行度量沿用原 display 行，提交后修正。
    headless 断言布局文本、串尾 caret 与取消无残留。
  - **标题/单元格复制**：`Ctrl+C`/`Cmd+C` 复制选区、`Ctrl+X`/`Cmd+X` 剪切并删除选区
    （`text_shortcuts::copy_shortcut/cut_shortcut`）；搜索框/向导仍保持不支持剪贴板。
  - **同步 Phase 1A（已落地）**：批量 inbox 单事务 + `BEGIN IMMEDIATE` + skipped 窗口
    有界扫描；按文档聚合正文 integrate（`load_head` 预检、同 doc 多轮合并自愈物理乱序、
    选批防饥饿、整批一次 integrated 前缀）；`baseline_apply` 单次 snapshot 解码 +
    detached oplog 合并，5/20 MiB gate 从秒级降到 35/110 ms；remote-known VV 同事务
    落 meta 修复已有库 tombstone。Release 实测 5000 单文档 integrate 147s→275ms、
    20 篇 14.9s→0.76s。Phase 1B（checkpoint 快速追赶）**已实现 MVP（2026-11-22）**，
    N_min=25k / 16 MiB 机会性上限 / 3 s 持闸见
    [`docs/notes/sync-fast-catchup-plan.md`](docs/notes/sync-fast-catchup-plan.md) §9；
    当时的评审材料已于 2026-11-22 文档整理时清理（见 git 历史）。
  已知限制：UI/拖拽/IME/标题/快捷键录制尚未 Windows 真机验收；TLS 已由用户验证但未做安全审计。

- **UI 重构：设置分类导航 / 最左侧图标栏 / 侧栏排序（2026-11-18，Obsidian 风格）**：
  **设置页（产品 AppRoot）** 从一张长卡片拆成「左侧分类导航 + 右侧只渲染当前分类」：
  `appearance`（默认）/ `language` / `templates` / `daily_notes` / `sync` / `instances` /
  `relay` / `security` / `about`；固定 selector `settings-nav` / `settings-nav-<section>` /
  `settings-section-<section>`，旧 `settings-theme-*` / `settings-language-*` /
  `settings-templates*` / `settings-daily-notes*` 在对应分类打开时仍存在；保存/关闭/错误/提示
  固定在底栏（任何分类可达）；分类只记本次会话（不持久化）；覆盖层限高 + 滚轮隔离保持，
  内容区独立滚动、左导航固定。`SettingsSection` + `render_settings` 的 section 分派在
  `onboarding/app_root.rs`；**AppShell 的 dev-sync 设置页不拆**（行为不变）。
  **最左侧图标栏（ribbon）**：侧栏左边 44px（`RIBBON_WIDTH`），只放快捷操作
  `ribbon-daily` / `ribbon-template` / `ribbon-graph` / `ribbon-search`，复用
  `open_daily_note` / `open_template_picker(NewNote)` / `open_graph` / `open_search`；
  **设置不在 ribbon**（仍在侧栏底部 `app-root-settings`，AppRoot 的绝对定位按 `RIBBON_WIDTH`
  右移）。原第二行文字按钮（「从模板新建…」「今日日记」）移除，旧 selector 作为兼容别名
  挂在外层包装（同一按钮）。图标是 `crates/app/assets/icons/*.svg`（lucide）+
  `include_bytes!` + `gpui::svg().data()` + 主题 token 着色，**不新增依赖边**（不引
  `gpui_component`），hover 背景/手形 + 自绘 tooltip。
  **侧栏排序**：`list_tree`（rank 顺序，同步/导出用）语义不变；新增
  `list_tree_sorted(vault, TreeSort)`：**每个层级目录永远在笔记前**，同组按
  `name_asc`（默认）/ `name_desc` / `updated_newest|oldest` / `created_newest|oldest`；
  `TreeEntry` 增加 `created_at` / `updated_at`（`notes` 表 join，目录为 `None`）；
  中文按码点、大小写不敏感 + 原串 + node_id 兜底。侧栏标题行「排序」按钮 `sidebar-sort`
  + 菜单 `sidebar-sort-menu` / `sidebar-sort-<key>`（当前项 ✓、点空白关闭）；切换只重建树，
  按 node_id 保住折叠/选中/打开笔记。本机 `sidebar.json`（`MENGHUNOTE_SIDEBAR_PATH` 可覆盖，
  原子写、损坏回退默认、不同步、不写正文；读盘收敛在产品根视图 `AppRoot::new`
  （`AppShell` 构造期不读盘，保证 headless 测试的默认顺序不随本机残留文件变化））。
  测试：`tree_view` +6（目录优先/六键/大小写中文/时间戳/父子连续/删除/键往返）、
  `headless_sidebar_sort` 8（ribbon 布局与动作复用、排序菜单、六键写盘、折叠/选中保持、
  偏好往返与损坏回退、启动读盘）、`onboarding_ui` +1（设置导航 9 分类/只渲染当前分类/
  旧 selector/内容区限高/会话记忆）；既有测试按新展示顺序更新（demo 树 0 目录 / 1 目录内
  笔记 / 2 根级笔记），窄窗口表格测试窗口 +44px（ribbon 宽度）。
  实测：app 默认 **505** / `--features dev-sync` **664** / storage **201** / i18n **16**；
  fmt/clippy 干净。设置页输入框只在**聚焦**时绘制选区（`set_text` 全选不再让未聚焦
  字段看起来像整页被选中）。详情见
  [`docs/notes/ui-refactor-settings-ribbon-sort.md`](docs/notes/ui-refactor-settings-ribbon-sort.md)。

- **设置页插件总开关 / 分界线 / 同步直显（2026-11-18，Obsidian 风格续）**：
  产品 `AppRoot` 设置页左栏改为「固定分类（外观/语言/同步/实例/Relay/安全/插件/关于）→
  `settings-nav-divider`（1px 主题线，不可点）→ 已启用的插件分类（模板/日记）」。
  新增固定分类 `plugins`（`settings-nav-plugins` / `settings-section-plugins`）：参考
  Obsidian「核心插件」页，只列**有运行时开关**的模板/日记（`settings-plugin-templates*` /
  `settings-plugin-daily_notes*`），开关直接读写 `templates.json` / `daily-notes.json` 的
  `enabled`（无第二份状态、不改 JSON 格式）；关闭后左栏分类立即消失，停在被关闭的插件
  分类时自动回退到「插件」页，ribbon 入口继续按同一份 `enabled` 隐藏。同步分类删除
  「展开/收起」状态与标题行，选中即渲染面板；`settings-toggle-sync` 保留为同步内容容器，
  内部 `dev-sync-*` selector 不变。`SettingsSection` 新增 `Plugins` 并区分
  `FIXED` / `PLUGIN_SECTIONS`（`ALL` 更新为 10 项）；新文案走 `ui_text` + `settings.plugins.*`
  中英文。测试：app 默认 **509** / `--features dev-sync` **668** / i18n **16**；
  新增 `headless_notes_plugins_ui` 2（插件页开关/写盘/重启读盘/回退）与
  `app_root` 分类分组单测 1（`FIXED`/`PLUGIN_SECTIONS`/`ALL` 关系）；插件行改为
  Obsidian 式「标题 + 说明 + 右侧胶囊开关」（不再有按钮文字/「已启用」重复行），
  开关轨道开=accent、关=灰，`-state` 仅作开关锚点。设置字段首次打开不再预选
  （`RenameInput::new_at_end`，光标在末尾；点击字段不再全选），避免「整页被选中」观感。
  fmt/clippy 干净。
  详情见 [`docs/notes/ui-refactor-settings-ribbon-sort.md`](docs/notes/ui-refactor-settings-ribbon-sort.md)。

- **同步产品化 P2 / A 组第一切片（2026-11-18，数据目录产品化 + 旧数据保守迁移 + 去 DEV 标注）**：
  **数据目录产品化**：默认同步目录 `menghunote-dev` → **`menghunote`**，公开配置
  `dev-sync.json` → **`sync.json`**（Windows `%LOCALAPPDATA%\menghunote\sync.json`、
  Linux `$XDG_CONFIG_HOME/menghunote/sync.json` + `$XDG_DATA_HOME/menghunote/instances/`）；
  `ProfileLayout::new` 显式路径语义不变，`env` 注入（HOME/XDG/LOCALAPPDATA）仍可用于测试；
  实例目录里 `vault.sqlite3` / `dev-identity.bin` **本轮不改名**。
  **旧数据保守迁移**：`AppRoot::boot` 调 `ProfileLayout::migrate_legacy_profile()`——
  新 `sync.json` 不存在、旧 `menghunote-dev/dev-sync.json` 存在时，把**同一份公开实例
  列表**原子写到新配置（v1 只在内存升 v2；新增 `ProfileStore::read_with_origin` /
  `read_only`，旧文件不回写）；`vault_path` 原样保留（**不移动/不复制** instances、
  身份、库），旧目录/旧配置**不删不改**；新配置存在 → 一律以新配置为准（幂等，重复启动
  逐字节不变）；旧配置损坏/版本不支持 → 不重建不覆盖，`AppRoot` 进 **GUI Error 页**
  （`旧同步配置无法迁移` + 旧路径 + 可重试），不再无提示退出/白屏；产品构建里的旧
  `local_dev` 因 `parse_for_build`/`mode_allowed` 不适用 → **只跳过迁移**、不写新配置、
  **不悄悄改** `remote_tls`，旧文件保留，产品正常进 Welcome。
  **去 DEV 标注（产品 `sync-ui` 构建）**：`AppRoot` 各页顶部 `DEV ONLY · 开发同步…`
  横幅 `banner_text` 改为 `Option<Div>`（产品 `None`，不挂节点；`dev-sync` 保留，
  selector `app-root-dev-banner`）；同步面板固定行（`dev_sync/panel.rs::header_line`）
  产品构建改中性「同步面板」（新 key `settings.sync.panel_title`，selector
  `dev-sync-header`），`dev-sync` 保留 `DEV ONLY / 非生产 / localhost` 红字；Welcome
  旧「继续本地（DEV ONLY，无同步）」的 `allow_local_vault = cfg!(feature = "dev-sync")`
  在 A 组第二切片被反转：产品构建改显示「仅本地使用」（见下条）；`main.rs` 向导启动日志删掉
  `DEV ONLY / localhost`；动态 relay 地址（127.0.0.1 等）照实显示；删除无调用的
  `settings.sync.dev_title`，`settings.sync.dev_banner` 仍供 `dev-sync` 使用。
  `--dev-sync*` CLI / localhost setup / V2 管理 / 轮换实验入口继续只在 `dev-sync`；
  TLS/relay 协议/schema/wire/身份文件均未动。
  测试：app 默认 **518** / `--features dev-sync` **675** / `--no-default-features`
  **构建通过**（406 计数未变）/ i18n **16**；新增 layout 单测 5（显式布局不迁移、
  复制公开列表且库/身份不动、新配置优先、坏旧配置不重建、产品跳过旧 local_dev）+
  `dev-sync` 额外 1（v1 旧文件不回写）+ panel 单测 1；`sync_ui_product` 3 → **6**
  （启动迁移 + 坏旧配置 GUI Error 页 + 旧 local_dev 正常进 Welcome），
  `onboarding_ui` +1（dev 构建保留横幅/本地入口）。表单输入（向导/设置 relay）预填
  改为光标在末尾、不预选；鼠标点击折叠选区到末尾，避免「打开即全选、点击取消不了」。
  fmt/clippy 干净。已知限制：迁移只在 `AppRoot` 启动引导执行；并发首次启动的
  rename 覆盖窗口未加文件锁；身份/库文件改名仍后置；创建表单既有
  「开发同步」同意文案与 `remote_tls` 的「DEV 状态」提示不在本切片、未改。
  详见 [`docs/notes/sync-product-p2.md`](docs/notes/sync-product-p2.md)。

- **同步产品化 A 组第二切片：产品「仅本地使用（不同步）」入口（2026-11-18）**：
  产品默认构建（`sync-ui`，无 `dev-sync`）的 Welcome 新增 **`app-root-local`**
  「仅本地使用（不同步）」：不联网、不建同步实例、不写 `sync.json`/身份文件，
  一条本地笔记路径即刻可用。**文案按构建区分**（`AppRoot::local_entry_label()` 是渲染与
  测试唯一来源）：产品「仅本地使用（不同步）」，`dev-sync` 保留旧
  「继续本地（DEV ONLY，无同步）」（同一 selector；旧 dev 行为/演示树不变）。
  `AppRootOptions::discover` 两种构建都 `allow_local_vault = true`；
  `for_test`/显式构造仍默认关闭（既有 Welcome 测试契约不变），要测时显式打开。
  **本地库路径**：`ProfileLayout` 数据根（`instances/` 上一级）下
  **`local/vault.sqlite3`** ——Windows `%LOCALAPPDATA%\menghunote\local\vault.sqlite3`、
  Linux `$XDG_DATA_HOME/menghunote/local/vault.sqlite3`；新增
  `ProfileLayout::data_root/local_dir/local_vault_path` 与 `onboarding::LOCAL_DIR_NAME`，
  `dev_vault::open_local_vault_at` = `open_vault_at_with_peer_opts(path, 1, false)`
  （**不播种 demo**、已有库直接复用、目录不存在时创建、不覆盖）。
  **打开后**：`AppShell::new`（无同步面板/worker/自动同步）+ Main 顶部固定提示条
  `app-root-local-mode`「本地模式：不同步」；不出现 `sync-status`/`dev-sync-panel`/
  `app-root-dev-banner`；设置/侧栏/编辑器/模板/日记照常。打不开本地库 →
  `set_error` 进 GUI Error 页（`local.open_failed_title`，不静默退出、不覆盖坏库）。
  **数据安全**：不写 `sync.json`、不建 `instances/`、不写 `dev-identity.bin`、
  不取实例目录锁（不影响同步实例锁；本地模式本轮不加新锁）。
  i18n：新增 `local.*` 10 条消息 + 中英 catalog（`ui_text::local_*`），渲染无新中文字面量。
  测试：app 默认 **518 → 522** / `--features dev-sync` **675 → 677** / i18n **16**；
  新增产品 headless 2（点击入口→Main/库创建/无 sync.json/无身份/无 demo/再次启动复用；
  坏库→Error 页），`sync_ui_product` 旧「产品不得出现 app-root-local」断言反转为必现，
  `onboarding_ui` dev 入口文案断言、layout 单测 2、`ui_text` 中英单测 1；
  fmt/clippy 干净。已知限制：本地库无新增进程锁（并发打开依赖 SQLite `busy_timeout`）；
  本地库不登记、不参与同步、无「转同步实例」导入；重启不自动进本地 Main（无配置记录，
  需再点入口）；旧 dev vault 不搬迁；UI 像素/DPI/IME 与 Windows 真机未验。
  详见 [`docs/notes/sync-product-a2.md`](docs/notes/sync-product-a2.md)。

- **日记模板笔记选择器（P1 日常体验，2026-11-19，未 commit）**：
  设置页「日记」的模板字段**保留手填输入框**（仍可精确输入任意普通笔记路径），旁边新增
  「选择模板笔记…」按钮（`settings-daily-notes-pick-template`）。点击打开独立覆盖层
  `DailyTemplatePicker`（与「插入模板」选择器的业务语义分离，只复用 IME 搜索框/覆盖层样式）：
  - 候选 = 当前库**全部普通笔记**（`TreeEntry::is_note()`；不按模板文件夹过滤、不加隐藏/
    保留名规则），按完整路径大小写不敏感字典序；每行标题 + 相对路径；
  - 搜索框（复用 `RenameInput`，标题/路径子串匹配）、`↑/↓`、`Enter`、点击、`Esc`、
    点空白关闭；当前 `template` 在列表里时默认选中并显示「✓ 当前」
    （`daily-template-picker-current`）；
  - 选中后按 `normalize_note_path` 规整 → **写回模板字段并立即原子写**
    `daily-notes.json`（`set_preferences`）→ 关闭选择器；空库/无候选时只显示空态，
    **不发选中事件、不写空路径、不 panic**；手填输入框仍原样可用（清空 = 无模板）。
  固定 selector：`settings-daily-notes-pick-template`、`daily-template-picker` /
  `-panel` / `-search` / `-list` / `-empty` / `item-<i>` / `-current`。
  选择器由宿主持有/渲染：产品 `AppRoot` 设置页与 dev-sync `AppShell` 设置页各挂一份
  （`AppShell` 只新增只读 `tree_snapshot()` 访问器与 UI 接线，无同步/relay/storage/
  schema/wire 改动）；设置关闭/重新打开时清空，不残留。新增 `daily_notes.*` 7 条
  中英文案（全部经 `ui_text`）。测试：app 默认 **522 → 526** /
  `--features dev-sync` **677 → 680** / i18n **16**；新增
  `headless_daily_template_picker` 2（产品构建：全库候选/搜索/Enter+点击写盘/当前标记/
  Esc+点空白不写/关闭重开不残留/手填仍可用；两种构建：空库空态不写盘）+
  `daily_notes` 单测 2（候选/排序/过滤）；fmt/clippy 干净。已知限制：只列当前库已有
  普通笔记（不支持新建/虚拟候选）；路径仍精确/大小写敏感；Windows 真机像素/IME 未验；
  AppShell 设置页宿主只做编译级覆盖（交互 e2e 走 AppRoot 设置页）。详见
  [`docs/notes/templates-daily-notes.md`](docs/notes/templates-daily-notes.md) §8.1。

- **插件启停单一入口 + 设置底栏按分类收敛 + 设置字段点击不选中（2026-11-19，ADR 0023）**：
  设置 →「插件」页的 `settings-plugin-<id>-toggle` 是模板/日记**唯一**启停入口；插件自己的
  设置分类（模板/日记）移除重复的「启用模板 / 启用日记」按钮、状态文本与
  `EnabledChanged` 事件（`TemplatesSettingsEvent` 整体删除；`DailyNotesSettingsEvent`
  只剩 `PickTemplateRequested`）。旧 selector `settings-templates-toggle` /
  `settings-daily-notes-toggle` 及 `-state` 删除，测试改为断言不存在并通过插件页总开关
  写盘/隐藏分类；程序化停用当前插件分类仍回退到「插件」页。
  设置底栏不再对所有分类显示「保存模式/relay（重启后生效）」：只有「Relay」分类渲染
  `settings-save`（文案「保存 relay 设置（重启后生效）」）、`settings-cancel`、
  `settings-error` / `settings-notice`；其它分类只显示 `settings-close`，避免让外观/
  语言/插件设置看起来需要保存或重启。`settings-error` 不再显示「无错误」占位；
  relay 默认提示文案限定为 relay（中英文同步）。
  设置字段单击**不再全选**：`RenameInput::focus_for_edit` 只聚焦并把光标放到末尾；
  需要替换整段用 `Ctrl+A`/拖选（`headless_notes_plugins_ui` 断言单击后输入是追加）。
  测试：app 默认 **526** / `--features dev-sync` **680**；新增
  `docs/adr/0023-plugin-toggle-and-settings-save.md`；fmt/clippy 干净。详见 ADR 0023。

- **笔记编辑历史：本地优先（2026-11-19，ADR 0024，已决待实现）**：
  用户确认先做**本机历史**，跨设备一致时间线后置。数据源是本地 `loro_updates` + snapshot，
  **不查询 relay 旧日志**；版本按编辑会话捕获（停止输入约 2s / 切换笔记 / 关闭窗口 /
  同步导入完成），保存压缩正文快照与时间/设备/来源/op 范围。入口为笔记「历史记录…」时间线
  覆盖层，点击版本只读预览；恢复默认**恢复为新笔记**（append-only，不覆盖当前、不改写
  CRDT 历史）。v1 默认保留最近 200 个版本或 90 天，不做自动物理裁剪 UI。跨设备一致历史
  需要独立加密 history log，后续单独排期；回收站/裁剪/归属仍按
  `docs/briefs/0006-history-and-trash.md`。详见
  [`docs/adr/0024-local-note-history.md`](docs/adr/0024-local-note-history.md)。

- **task-123 审计：默认「只吊销」与轮换 opt-in 已在树内（2026-11-19）**：
  ADR 0010 早已落地独立吊销：relay `POST .../devices/{device}/revoke` 只写
  `devices.status='revoked'` + `auth_rev += 1`，**不**推进 `control_rev`、不换 epoch、
  不冻结 vault；被移除设备 challenge/旧 token/WS/approve 全部 `403 REVOKED`，
  同 device_id 重新 redeem `409 ID_CONFLICT`。客户端默认 `DevLocal::revoke_device` 只吊销，
  轮换唯一入口仍是显式 `DevLocal::rotate`。本轮补验收断言（epoch/control_rev 不变、
  重复幂等、其余设备继续同步、显式 rotate 才换 epoch、被移除设备不拿 grant）与契约注释，
  wire/错误码/schema 未变。测试：relay **380** / sync **618** / sync-proto **64**。
  详见 [`docs/notes/task-123-revoke-only-rotation-opt-in.md`](docs/notes/task-123-revoke-only-rotation-opt-in.md)。

- **P1：本地/同步入口重启恢复 + 设置分类记忆（2026-11-19）**：
  本机 `startup.json`（数据根，原子写/损坏回退/不同步）记录 `mode=local|sync`：
  上次本地 → 重启直接打开 `<数据根>/local/vault.sqlite3` 进 Main（**不读 sync.json、
  不联网、不建库**）；本地库不存在 → Welcome + `app-root-notice` 明确提示，不自动建库；
  同步实例打开成功写 `sync`，之后沿用 active 实例自动打开。设置页分类记忆 `settings-ui.json`
  （只存短名，原子写/损坏/未知回退 `appearance`）；已关闭插件分类 clamp 到 `plugins`，
  且 clamp 不回写磁盘。产品 `AppRoot` 生效；`AppShell` dev-sync 设置页未改。
  测试：app 默认 **546** / `--features dev-sync` **697**（`startup_resume` 9 产品 / 5 dev-sync，
  onboarding_ui +1，layout/app_root 单测 +5）。详见
  [`docs/notes/startup-resume-settings-memory.md`](docs/notes/startup-resume-settings-memory.md)。

- **P1：模板/日记相对日期（2026-11-19）**：
  `{{date:-1d}}` / `{{date:+1d}}` / `{{date:+1w}}` / `{{date:-1m}}` / `{{date:+1y}}`，
  可带格式 `{{date:-1m:YYYY/MM/DD}}`；偏移 = 可选 `+/-` + 1–2 位数字 + `d/w/m/y`，
  先判偏移再判格式。纯函数 `RelativeDateOffset::{parse,looks_like_offset,apply}` 与
  `DateTimeParts::{add_days,add_months,add_years}`；跨月/跨年/闰日/月末对齐正确；
  非法偏移（空、`+d`、`1x`、`1.5d`、`123d`、大写单位、越界）**原样保留**、不 panic。
  日记纯 API `note_path_for_offset` / `note_path_for(offset_days)`（越界 `OutOfRange`）。
  设置 hint 中英文说明语法；未做日历覆盖层、周期笔记、昨天/明天入口。
  测试：headless_templates +1、templates/daily_notes 单测 +5；app 默认 **546** /
  dev-sync **697** / i18n **16**。详见 [`docs/notes/templates-daily-notes.md`](docs/notes/templates-daily-notes.md)。

- **GPUI Kit 升级 0.9.1 → 0.10.0（2026-11-19）**：
  按 ADR 0004 的升级规则只改 `gpui-kit` 版本并让 cargo 重解整套：`gpui-kit` / `gpui-base` /
  `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` 全部 **0.10.0**，
  `gpui-pre` 仍为 **0.3.12**（kit 自身精确 pin），`gpui-fast*` 0.1.14 → 0.1.17。
  `crates/app/Cargo.toml` 两处 `gpui = { package = "gpui-kit", version = "=0.10.0" }`
  （普通 + `test-support` dev-dependency），`Cargo.lock` 一并提交。
  本机 Linux 验证：`cargo check -p menghunote-app --all-targets --features dev-sync` 通过；
  app 默认 **546** / `--features dev-sync` **697**；fmt/clippy 干净。
  **Windows 真机 UI smoke（IME/DPI/窗口）仍需用户验收**；未改业务代码。

- **画布笔记 / Excalidraw（2026-11-19，第一方编入模块）**：
  vendor `gpui-excalidraw 0.1.9` 到 `crates/excalidraw`，`gpui-kit` 精确 pin 到
  **=0.10.0**；上游 `on_scroll_wheel` 改为 `on_scroll`，`HelpIcon.svg`/`helpIcon.svg`
  大小写冲突只保留一份并做大小写不敏感查找。应用侧 `AppAssets` 叠加手绘图标与
  GPUI Kit 默认资产，启动注册 Excalifont/Virgil。
  画布是**普通笔记**：标题 `.excalidraw` 后缀（大小写不敏感）即识别，正文存
  `.excalidraw` JSON；**不新增** note kind/schema/sync 消息。打开时普通
  `EditorView` + **内容区** Excalidraw 覆盖层（侧栏可见；vendor 命中按 `canvas`
  原点校正 `local_point`，绘制加回原点，中键拖动平移）；保存 = 整篇 replace-all 写回正文（一条 `EditRequest`/一个撤销组），
  关闭不保存 = 正文零变化；关闭后显示**占位页**（绝不把 JSON 源码铺到编辑区），
  「打开画布」/再点同一行重新进画布；重命名为 `.excalidraw` 时立即重开。
  侧栏「画布」新建 `未命名画布.excalidraw`（序号在后缀前）。
  覆盖层只占编辑器内容区，侧栏/底栏保持可见。`![[xxx.excalidraw]]` 嵌入预览、
  文件导入/导出 UI、真实第三方插件运行时均未做。
  测试：app 默认 **577** / `--features dev-sync` **728** / `--no-default-features`
  **455**；gpui-excalidraw **301**；i18n **16**；plugin-api **24**；fmt/clippy 干净。
  **Windows 真机（DPI/输入法/画布点哪画哪/工具栏观感）尚未验。**

- **应用图标（2026-11-19）**：用户提供 512×512 SVG 母版，已放
  `crates/app/assets/app-icon.svg`；预生成 `app-icon-256.png`（运行时窗口/任务栏）、
  `app-icon-512.png`（大图/安装包）与 `app-icon.ico`（16/24/32/48/64/128/256）。
  `app_icon::window_icon()` 解码 PNG → `WindowOptions.icon`，失败不阻塞窗口；
  app 不新增 SVG 运行时依赖。`build.rs` 在 **Windows 目标**用 `embed-resource` 把
  `app-icon.rc` → `assets/app-icon.ico` 嵌进 exe（**资源 ID 必须是数字 1**，GPUI
  Windows 后端按 `PCWSTR(1)` 取图标；MSVC 自动找 SDK `rc.exe`，GNU 回退
  `windres`；Linux/macOS 跳过）；找不到资源编译器会明确失败，不静默无图标。
  **Windows 真机构建仍需验**；macOS `.icns` 未做。
  测试：`app_icon` 2 个；app 默认 **566**。

- **Bases 适配 M1 数据层 + M2 表达式引擎（ADR 0027，2026-11-23）**：
  **M1** 落 `crates/storage` Bases 物化（schema v5）：`frontmatter` 原文 + 字节 span、
  `tags`（note_tags 仍为 CRDT 权威）、`links`/`embeds`、依赖边、`bases_seq` 水位守卫；
  `.base` 文档按 `doc_kind` 门控**不进行源、不参与链接/标签物化**（主动差异），但正文
  仍进全文索引；文档时间未物化 → `file.ctime/mtime` 为 `Null`（已知差异）。
  **M2** 新增两个 crate：`crates/bases-core`（零 IO 语义层：lexer/parser/postfix AST +
  `Arg::Thunk`、17 变体 `Value` + 类型规则、10 函数分组 + Global、thunk 作用域、
  `Clock`/`Rng`/`ThisRef`/`NoteLookup` 注入 trait、依赖图纯算法、资源上限）与
  `crates/bases-query`（只读层：raw→typed、`NotesView`、上下文装配、`row_bindings` 注入
  `note/file/this/formula`、rollup、公式列拓扑序 `formula_order` 与引用环、
  `DependencyInvalidator` 实现、错误态映射）。U-01/U-05/U-06/U-09/U-11 按 ADR §6.2 解冻
  正向生效；U-02/U-03/U-04/U-07/U-08/U-10 保持错误态。
  本次收口：`slice` 越界/`end<start` 不再 panic（按官方 follow JavaScript behavior 截断）、
  `repeat` 超限报 `StringLen`、`split`/`list`/`round`/`toFixed`/`number`/`date` 非法参数
  错误态、`link(path)` 按签名构造不要求目标存在、`title` 不折叠空白；补 parser proptest
  与 `m2_acceptance` 端到端（M1 raw → NotesView → 注入 → 求值）。
  测试：`cargo test -p menghunote-bases-core -p menghunote-bases-query` = **137 passed**
  （core lib 47 / eval 31 / lexer proptest 5 / parser proptest 5 / query lib 44 /
  m2_acceptance 5）；fmt/clippy 干净。已知限制（`date.format` Moment 子集、正则无
  backref/lookaround、`$1..$9`、`icon()` 不校验、混合类型比较错误态）见
  [`docs/notes/bases-m2.md`](docs/notes/bases-m2.md)，M6 发布前并入 ADR §3.10 差异清单。
  **M3 引擎层已完成（M3a–M3d，2026-11-23）**：`bases-query` 新增
  `config`（`.base` YAML → `BaseConfig`/`BaseView`/`FilterNode`，每字段带半开字节区间；
  `marked-yaml 0.8` span 保留型依赖；U-07 错误态、U-08 并存按 §6.3-C 收窄 + 警告；
  YAML 深度 64 / 列表 1000 / 字符串 64 KiB）、`filters`（and/or/not 短路、全局+视图 AND、
  空列表空真值、错误带 span 传播）、`table`（列 → 行源 `doc_kind` 排除 `.base` → 公式拓扑 →
  filters → 单元格 → 多键排序 → limit → groupBy/groupOrder → summaries；map/未知 type 空态降级；
  kanban 与 table 同路径；单格/单行错误隔离；裸属性名 `(price / age)` 与 `this` 绑定由调用方解析）、
  `writeback`（sort/filters/order 目标字段最小文本区间替换 + `apply_edit` +
  `verify_round_trip`：re-parse 语义相等 + 区间外逐字节一致 + 视图数量不变；flow-style 明确报错）。
  测试：`cargo test -p menghunote-bases-core -p menghunote-bases-query` = **219 passed**
  （core 47+31+5+5；query 126+5）；fmt/clippy 干净。详见
  [`docs/notes/bases-m3.md`](docs/notes/bases-m3.md)。
  **M3e 已完成（真机已验证：表格可见，2026-11-23 用户确认）**：app 内 table 视图（`crates/app/src/bases/{model,view}.rs` +
  `AppShell` 接线）——Obsidian 风格工具条（视图选择器 / 结果计数 / 排序 / 分组 / 筛选 / 属性 /
  搜索 / 新建）、表头 `ⓘ` + 列名 + 排序箭头、分组段 + 汇总行、源码模式与 EditorView 共享会话、
  写回 `sort`/`filters`/`order` + **正文快照（逐字节）乐观校验**（不用异步 durable 水位）；
  侧栏「＋ 数据库」快捷创建 `.base`；kanban 按 `groupBy` 分列 + 拖拽改目标笔记分组属性；
  筛选器结构化构建（属性选择器带搜索 / 12 种操作符 / 组合器 / 按属性的值选择器 /
  列表可滚动，不手写条件）；cards/list 真实只读布局；表头吸顶、分组折叠、列宽拖拽、
  列头 `ⓘ` 菜单、表头拖拽换列；kanban 分组列 + 拖拽改分组；**视图管理（新建/复制/删除/
  类型切换/＋看板/重命名）+ groupBy/summaries/limit 配置 UI**；视图下拉搜索/布局图标/
  ＋添加 4 种布局 + 配置视图（名称/布局/行高/默认/复制/删除）+ 右键列头**鼠标位置浮动菜单**（隐藏列/汇总…/
  排序 A→Z/Z→A/清除排序/编辑属性…，汇总按列；ⓘ 仅视觉提示）；`.base` 导出为 `<标题>.base` 原始 YAML；
  app `bases` lib **276 passed** + `headless_bases` **32 passed** + `headless_base_import` **4 passed**，fmt/clippy 干净；
  列宽/行高/默认视图只保存在本会话（不写 `.base`）；M4 已完成，`.base` 导入/差分待做。
  **M4 起未做**：cards/list 单元格编辑、并发校验、白名单、frontmatter 文本区间写回；
  导入导出互操作、真实社区 `.base` 差分；用户文档/差异清单定稿、性能 smoke。

- **日常体验修复（2026-11-23）**：
  - **属性类型（显式）**：`PropertyType { Text, Number, Checkbox, Date, List, Tags }`；
    类型**不再按值推断**，而是存在 vault `meta` 表键 `menghunote.property_types.v1`
    （`property_types.rs`，纯文本 hex 格式，不新增 schema、不改同步 wire、本机不同步）。
    所有属性默认 Text，面板类型图标/右键菜单手动切换；类型**按属性 key 全局生效**
    （vault 内同名属性一起变）。`tags` 是系统保留 key，固定 Tags，不读/不写类型表、
    不能切换。面板类型菜单做规范转换；复选框直接点击切换；日期选择器
    （`property-date-picker`，切月/今天）；List/Tags 支持带引号项的 flow sequence。
    新增 `property_input.rs` 统一所有属性输入框的**失焦即保存**（Enter 仍保存、Esc
    取消，一次输入一条整篇替换/一个撤销组）。
  - **属性补全 + 右键菜单**：Text/Tags 的 value 输入按前缀实时弹全库历史值
    （`property_suggestions.rs` 读 `note_frontmatter_prop` 去重缓存，首次查询、提交
    后补缓存；Tags 点选合并进逗号列表）。右键类型图标 = 属性类型/剪切/复制/粘贴/移除；
    右键 key = 剪切/复制/粘贴（无属性类型）；`tags` 行没有属性类型项。菜单挂在面板根，
    避免被后续行盖住；剪贴板项复制 `key: value`，剪切=复制+删除，粘贴可插入新属性
    或替换当前 value。
    已知限制：只支持 flow list（无块列表/嵌套）、类型表本机不参与多设备同步、
    重写不保留注释、多行值不支持；补全只读已物化值，缓存不随外部同步自动失效。
    详见 [`docs/notes/note-properties.md`](docs/notes/note-properties.md)。
  - **正文输入一致性**：`Ctrl+A/X/C/V` 与标题输入框共用 `text_shortcuts` 语义
    （Ctrl+A 有 frontmatter 时从正文起选，不选隐藏 `---`；Ctrl+X 复制+删除一次
    撤销组）；右键菜单新增「剪切/复制/粘贴/全选」+ 分隔线 + 原「插入」；
    正文双击按词选（`word_select.rs` 与标题共用 `word_range_at`）。
  - **配对符号**：选区非空时输入 `( [ { < `` ` `` 在另一侧自动补齐（`editor/pair.rs`
    纯规则 + `EditorController::wrap_selection` 一次 `EditRequest`，内层选区保持）；
    折叠 caret 的反引号规则不变，代码块/表格/HTML 行不补。
  - **图片复制**：选中图片对象 `Ctrl+C`/右键「复制」优先写图片二进制（同时带
    Markdown 文本项，粘回本应用仍还原链接），字节缺失才退回 Markdown。
  - **图片上下文**：列表续行/任务续行/引用/行首缩进的整行图片也投影成 Object
    （对象行继承引用/列表缩进）；在文字行尾/行中粘贴图片时自动补换行使其独占一行，
    不再留下行内 `![...](asset://…)` 源码。行内混排图片（文字与图片同一行）v1 仍
    保持源码。
  - **任务列表**：任务项隐藏态不再画列表圆点，只画自绘复选框（display 以
    `TASK_BOX_DISPLAY` 开头）；`- [ ]` **后必须有空格/Tab** 才算任务框（行尾裸
    `- [ ]` 按普通列表项保留字面 `[ ]`）。`- `、`[ ]` 和 `]` 后那一个空格作为整体
    marker，caret/选区落在其中任意位置都整段显现源码；任务项回车继续创建
    未勾选复选框（有序任务沿用下一个编号）。
  - **wiki 链接补全**：正文输入未闭合 `[[query` 时弹全库笔记浮层（标题 + 目录），
    `wiki_suggest.rs` 从侧栏树建共享索引，匹配 = 标题前缀 > 包含 > 模糊子序列 >
    路径；↑/↓/Enter/点击插入 `[[标题]]`（一次 EditRequest），Esc 关闭且同 query
    不自动弹回；代码块/表格编辑/对象源码编辑内不触发。未做 `#`/`^`/`|` 的
    二级补全，详见 [`docs/notes/backlog-wiki-links-graph.md`](docs/notes/backlog-wiki-links-graph.md)。
  - **回收站彻底删除 + 保留期限**：行内「彻底删除」二次确认后先
    `StructureDoc::purge_node` 再 `purge_note_rows` 清本地投影（links/chunks/versions/
    outbox/notes/正文 loro 文档）；设置新增「回收站」分类，保留 7/15/30 天/永不删除
    （本机 `trash.json`，默认 7 天），打开回收站或启动时自动清理超期行。
  - **弹层右键穿透**：回收站/设置/模板/日记/历史/搜索/图谱/图片放大/外链确认等
    覆盖层根加 `occlude()` + 右键 `stop_propagation`，右键不再落到下面笔记。
  - **IME 组合帧**：复选框与图片/表格对象的 display 区间都映射到
    `composition_display()` 再绘制，输入时复选框不再消失、列表下方图片不再被画到
    列表行上；代码块灰底同样继续绘制。
  - **IME 代码块灰底**：组合期间按 `CompositionDisplay` 映射代码块 display 区间，
    灰底不再消失（语法高亮仍按原规则在组合帧关闭）。
  - **字体/空格**：正文、标题、侧栏、设置页改用比例字体 **Microsoft YaHei UI**；
    代码块/行内代码仍用 Consolas。等宽字体导致的空格过宽问题消除。
    详见 [`docs/notes/typography.md`](docs/notes/typography.md)。
  - 测试：app 全量、editor、markdown、i18n 全绿；新增 `headless_properties`（11）、
    `headless_clipboard`（6）、`headless_pairs`（3）、`headless_wiki_suggest`（3）、
    图片上下文/任务/粘贴隔离用例；
    fmt/clippy 干净。**Windows 真机观感（字体/复选框/图片/剪贴板）仍需用户验收。**

- **GPUI Kit 升级 0.10.0 → 0.11.0（2026-11-25）**：
  按 ADR 0004 的升级规则只改 `gpui-kit` 版本并让 cargo 重解整套：`gpui-kit` / `gpui-base` /
  `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` 全部 **0.11.0**；
  `gpui-pre` 由 kit 精确 pin 到 **0.3.14**（Zed 快照 `f126950`）；`gpui-fast*` 0.1.17 → 0.1.19
  （kit 新增的可选 `gpui-fast` 后端**未启用**，仍走 `gpui-pre` 语义）。
  `crates/app` 两处 `=0.11.0`；**`crates/excalidraw`（vendor `gpui-excalidraw 0.1.9`）普通 + dev
  两处 `gpui-kit` pin 同步到 `=0.11.0`**，与 app 共享同一份 lock；上游 crates.io/GitHub 没有
  0.11 适配版本，vendor 源码零改动即可编译（只改 pin）。
  代码适配：`gpui-pre 0.3.14` 新增 `impl<T: Element> IntoElement for T`，app 里 4 处手写
  `impl IntoElement for …Element`（`EditorElement` / `FormInputElement` / `SearchElement` /
  `RenameElement`）与之冲突，已删除（原实现就是 `self`）。
  **命中语义变化**：0.3.14 起 `occlude()` 真正拦下点击（0.3.12 下 mouse-up 还会落到遮罩下层），
  `dev_identity` / `dev_sync_intents` / `dev_sync_adoption` / `dev_sync_sync_once` /
  `dev_sync_publish` 中依赖"关闭设置页 + 同时点到下层"的用例已改为先 `close_settings` 再操作；
  产品行为不变（设置页就是模态，点背景只关闭设置）。
  About 文案中英 `GPUI Kit 0.11.0` 同步。
  测试：app 默认 **1043** / `--features dev-sync` **1194** / `--no-default-features` **875**；
  excalidraw **301**；workspace（除 app/excalidraw）**2217**；fmt/clippy 干净。
  **Windows 真机 UI smoke（IME/DPI/窗口/画布点哪画哪）仍需用户验收**。

- **侧栏多选 + 整组拖拽（2026-11-25）**：
  - **Shift+点击** = 从锚点到点击行的**可见区间**多选（折叠目录内的行不参与区间）；
    **Alt / Ctrl / Cmd+点击** = 切换单行（Obsidian 用 Alt、资源管理器用 Ctrl，两种都收）；
    两种多选都**不打开**笔记（活动文档保持不动），与 Obsidian 文件列表一致。
  - 锚点是这次多选的第一次点击，连续 Shift+点击在同一锚点上重算区间；普通点击重新
    开始一次单选。点侧栏空白 = 放弃多选（单选 lead 不动）；右键行 = 把多选收起到该行
    （v1 菜单还没有批量动作，避免"菜单只作用一行、背景还亮着多选"）。
  - 状态：`selected_node_id` 仍是唯一 lead（新建/重命名/F2 语义不变），多选集合
    `multi_selection` + `multi_anchor`；**不变量**：集合必须包含 lead 才生效
    （`multi_selection_active`），所以任何"按 node_id 打开笔记"的程序路径自然让旧多选失效；
    `refresh_tree` 后 `prune_multi_selection` 摘掉已删节点。测试访问器
    `multi_selected_node_ids()`；渲染标记 `tree-row-<i>-multi`（浅底；已打开的笔记仍是
    蓝底 `-selected`）。
  - **整组拖拽**：多选生效且从选中的行起拖 → payload 带整组（`SidebarDrag.nodes: Arc<Vec<…>>`，
    渲染时整组只算一次，避免大范围多选 O(n²) 克隆）；组件里去掉"父级也在集合里"的项
    （拖目录时子树跟着走，不会把子项拆出来）。drop 走 `move_nodes_to_parent`：与单项同一套
    校验（目标必须是目录、不能是自己/后代）、已在目标里的项跳过、笔记在目标目录重名
    （含批次内两篇同名）**整批拒绝**，合法时**一次结构提交**搬完整批 + 提示「已移动 N 项」；
    单项拖拽仍走原 `move_node_to_parent`（行为/文案零变化）。
  - 测试：新增 `tests/headless_sidebar_multiselect.rs` **10 条**（范围/锚点复用/普通点与
    点空白清理/Alt·Ctrl 切换/目录行范围且不折叠/右键收起/整组拖拽/未选中行只拖自己/
    目录+子项去重/批内重名拒绝）+ `shell` 单测 `multi_select_range` **2 条**；
    app 默认全量、fmt/clippy 干净。**Windows 真机观感（多选浅底、拖拽 ghost、修饰键）
    仍需用户验收**。

- **列表 Tab/Shift+Tab + 空项回车（2026-11-25）**：
  - **空项 Enter**：嵌套层反缩进到父 item 的 marker 列（“去到上一级”）；顶级删掉
    整行列表标记（任务项连同 `[ ]` 与尾随空白，保留引用前缀），不再无限续写空 item。
    空复选框与空普通项同一规则（修复真机反馈“空复选框回车一直创建新列表”）。
  - **Tab / Shift+Tab**：把 caret/选区覆盖的 item 整段源码行（首行 + 续行 + 子项）
    整体平移——Tab 缩进到上一个同级 item 的内容列（`- ` → 2 空格、`1. ` → 3 空格），
    Shift+Tab 反缩进到父 item 的 marker 列；顶级 Shift+Tab 与首个同级 item 的 Tab
    是 no-op（按键仍被列表吞掉，不插字面制表符）；一次按键一个 `EditRequest`，
    caret/选区按行首位移映射；代码块/表格/HTML 行不接管。
  - **CommonMark 限制**：空普通项不能打断段落（`- a\n  - ` 会被解析成上一项的续行），
    这类缩进先做一次候选解析并跳过（no-op）；任务项与有内容的项不受影响。
  - 测试：editor `list_indent` **17** / `list_enter` **14**；app `headless_lists` **9**
    （Tab/Shift+Tab 落库、空复选框顶级/嵌套回车）；fmt/clippy 干净。
    **Windows 真机观感（Tab 缩进/反缩进、可见层级）仍需用户验收。**

- **文档状态同步（2026-11-28）**：修正 README（15 个 crate、34 篇 ADR、当前三绿/clippy 说明、
  功能表、Bases crate 与依赖方向）、ADR 0021（P1/P2 已实现）、ADR 0024（H1 已实现、H2 回收站已实现）、
  ADR 0025（嵌入预览已实现）、ADR 0027（M5 导入/导出已完成）、`docs/briefs/0006-history-and-trash.md`
  （H1/H2 已实现）、`docs/notes/bases-m2.md` / `bases-m3.md`（M3e/M3f 状态）、`docs/notes/trash.md`
  （本机资产 GC 已实现）。本次实测（Linux）：`cargo fmt --all -- --check`、
  `cargo clippy --workspace --all-targets -- -D warnings` 通过；app 默认 **1222** /
  `--features dev-sync` **1371** / 其余 workspace **2615** 测试通过、0 failed；真实 TLS 用例
  默认 `#[ignore]`。生产门禁仍是 Windows+TLS+DPAPI 组合、吊销/轮换/relay 重启缓存失效与 soak；
  盘点与待办见 [`docs/notes/backlog-20261128.md`](docs/notes/backlog-20261128.md)。

- **GPUI Kit 升级 0.11.0 → 0.12.0（2026-12-03）**：
  按 ADR 0004 的升级规则只改 `gpui-kit` 版本并让 cargo 重解整套：`gpui-kit` / `gpui-base` /
  `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` 全部 **0.12.0**；
  `gpui-pre` 由 kit 精确 pin 到 **0.3.15**（Zed 快照 `a36d485`）；`gpui-fast*` 0.1.19 → 0.1.20
  （可选后端**未启用**，仍走 `gpui-pre` 语义；0.12.0 起 `gpui-pre` 变成默认开启的 feature）。
  `crates/app` 两处 `=0.12.0`；**`crates/excalidraw`（vendor `gpui-excalidraw 0.1.9`）普通 + dev
  两处 pin 同步到 `=0.12.0`**；**`crates/gpui-mobile`（`gpui-pre` / `gpui-pre-wgpu` 四处）与
  `crates/android-bridge`（`gpui-pre` / `gpui-kit` 两处）同步到 `=0.3.15` / `=0.12.0`**，
  全仓只有一套 `gpui-pre 0.3.15`（`cargo tree -i gpui-pre` 实测）。
  **Android 侧另有一个依赖级修正**：`crates/gpui-mobile` 的 `accesskit_android` 0.7.5 →
  **0.9.1**——`gpui-pre 0.3.15` 把 `accesskit` 从 0.24 升到 **0.25.2**，而 0.7.5 钉 0.24.1，
  vendored accesskit 注入层跨两版传 `TreeUpdate`/Handler，Android 编译必失败；0.9.1 的
  accesskit/consumer 要求正好 0.25.2/0.39.2（`cargo tree --target aarch64-linux-android`
  -p gpui-pre-mobile` 实测各只有一套；0.7.5→0.9.1 的 public API 与 dex/Java 字节未变，只改依赖）。
  业务代码：**零改动**（0.3.14 → 0.3.15 的公开 API 只有新增：`App::text_scale_factor` /
  `on_text_scale_factor_change`、`Animation::with_steps`、`Window::request_keyed_measured_layout`；
  删除项均为 `pub(crate)`/测试专用；`WgpuContext::new` 签名不变）。
  传递依赖被动升级：`resvg` / `usvg` 0.46 → 0.49、`notify` 8 → 9、`imagesize` 0.14 → 0.15、
  新增 `harfrust` / `tiny-skia 0.12`；excalidraw 自己 pin 的 `resvg 0.45.1` 保持两套（vendored
  源码不动）。
  About 文案中英 `GPUI Kit 0.12.0` 同步。
  验证（Linux 本机，`--offline`）：`cargo check -p menghunote-app --all-targets`（默认 /
  `--features dev-sync` / `--no-default-features`）、`-p gpui-excalidraw --all-targets`、
  `-p gpui-pre-mobile`、`-p menghunote-android-bridge` 全部通过；测试 app 默认 **1298** /
  `--features dev-sync` **1468**（6 ignored）/ `--no-default-features` **1078** /
  `gpui-excalidraw` **468** / 其余 workspace **2362**（7 ignored），0 failed；
  `cargo fmt --all -- --check` 与 `clippy --workspace --all-targets -D warnings` 干净。
  **Windows 真机 UI smoke（IME/DPI/窗口/画布点哪画哪/工具栏观感）仍需用户验收**；
  Android 目标（`gpui-pre-wgpu` 0.3.15）本机无法交叉编译，静态核对 `WgpuSurfaceConfig` /
  `WgpuContext::new` 签名未变，仍需在 Android 构建机复验。

- **GPUI Kit 升级 0.12.0 → 0.13.0（2026-12-08）**：
  按 ADR 0004 的升级规则只改 `gpui-kit` 版本并让 cargo 重解整套：`gpui-kit` / `gpui-base` /
  `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` 全部 **0.13.0**；
  `gpui-pre` 由 kit 精确 pin 到 **0.3.16**；`gpui-fast*` 0.1.20 → **0.1.22**（可选后端**未启用**）。
  `crates/app` 两处 `=0.13.0`；**`crates/excalidraw` 普通 + dev 两处 pin 同步到 `=0.13.0`**；
  **`crates/gpui-mobile`（`gpui-pre` / `gpui-pre-wgpu` 四处）与 `crates/android-bridge`
  （`gpui-pre` / `gpui-kit` 两处）同步到 `=0.3.16` / `=0.13.0`**，全仓只有一套
  `gpui-pre 0.3.16`（`cargo tree -i gpui-pre` 实测）。`accesskit_android` **不需要动**
  （0.3.16 仍精确依赖 `accesskit 0.25.2` / `accesskit_consumer 0.39.2`，与 0.3.15 相同）。
  **唯一命中本仓的 breaking change 是 `App::open_window` 异步化**：返回
  `Task<Result<WindowHandle<V>>>`，**drop 即取消开窗**；三条启动路径统一收口到
  `crates/app/src/main.rs` 的 `finish_open_window`（spawn 任务 await，**成功后才**
  `cx.activate(true)`，失败仍走 `eprintln!` 中文出口；**不用** `detach_and_log_err`——
  本应用没装 logger 会静默）。`crates/android-bridge` 改 `.detach_and_log_err(cx)`（进 logcat）；
  `crates/excalidraw` example 用 `detach_and_log_err`、3 处集成测试用
  `cx.foreground_executor().block_test(opened)` 同步驱动（48 个 `#[gpui_kit::test]` 未少）。
  其余 breaking change 均未命中（`open_dialog` 返回 `DialogId` / tree-sitter 0.27 /
  `TextMark.script` / `BlockNode::Root.align+indent` 本仓 0 调用）。`crates/gpui-mobile` 的
  `offscreen`（feature 默认关、0 调用点）**未适配**，已在 vendored 头注释记明须改 async。
  传递依赖被动升级：`taffy` 0.15 → **0.16.1**、`chrono` → **`jiff 0.2`**（gpui-pre 内部）、
  移除 `gpui-pre-collections` / `gpui-pre-ztracing`、新增 `gpui-pre-d3d11` 与 `jiff*`。
  About 文案中英 `GPUI Kit 0.13.0` 同步。
  验证（Linux 本机）：测试 app 默认 **1276** / `--features dev-sync` **1423**（3 ignored）/
  `--no-default-features` **1076** / `gpui-excalidraw` **312** / 其余 workspace **2382**（7 ignored），
  0 failed；`cargo fmt --all -- --check` 与 `clippy --workspace --all-targets -D warnings` 干净。
  **Windows 真机 UI smoke 仍需用户验收**；Android 目标本机无法交叉编译，已静态核对
  `Platform::open_window` trait 签名未变，仍需 Android 构建机复验。

- **GPUI Kit 升级 0.13.0 → 1.0.0（2026-12-15）**：
  `gpui-kit 1.0.0` 起默认内核从 `gpui-pre 0.3.16` 换为 **Zed 官方独立发布的 `gpui 0.3.0`**
  （`gpui_platform` / `gpui_renderer_wgpu` 等同步 `=0.3.0`）；`gpui-kit` / `gpui-base` /
  `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` = **1.0.0**；
  `gpui-fast*` 0.1.20/0.1.22 → **0.1.23**（可选后端仍未启用）。`crates/app` 两处与
  `crates/excalidraw` 普通 + dev 两处 pin 同步 `=1.0.0`；`crates/android-bridge` 改为
  `gpui = "=0.3.0"` + `gpui-kit = "=1.0.0"`；`crates/gpui-mobile`（包名仍 `gpui-pre-mobile`）
  的 `gpui` 四处改官方 `=0.3.0`，`gpui_wgpu` 两处改 `gpui_renderer_wgpu =0.3.0`，
  iOS `wgpu` 30 → 31.0.1；`accesskit_android` 0.9.1 → **0.7.5**（对齐官方 gpui 的
  `accesskit 0.24.1` / consumer 0.38.x）。`gpui-pre` 内核包已从 `Cargo.lock` 消失，
  仅 `gpui-pre-macros 0.3.16` 仍是 kit 的宏依赖；`cargo tree -i gpui`（宿主与
  `aarch64-linux-android` 目标）实测只有 **0.3.0** 一套。
  桌面 app / excalidraw 的 GPUI 源码**零改动**；1.0.0 的 breaking（`IconName`
  non_exhaustive、`Colorize::mix`、`Sheet::title` `'static`、`assets/bundled`）本仓均未命中。
  vendored 平台层补齐 Android/iOS `FallbackAtlas` 的 `remove_where` / `texture_bytes` /
  `take_glyphs_invalidated`；iOS 同时修 `WgpuContext::new(&config)`、`wgpu 31.0.1`、
  `ShapedGlyphs::with_capacity` 与异步 `open_window`。`cargo check -p gpui-pre-mobile
  --target aarch64-linux-android` 与 `--target aarch64-apple-ios` 均通过；
  `gpui-kit` / `gpui-component` 在 `aarch64-linux-android` 目标下也通过检查。
  `Cargo.lock` 主要传递升级：`wgpu` / `naga` 30 → **31.0.1**；新增官方 GPUI 家族，
  移除 `gpui-pre*` 与 `gpui-pre-reqwest`。About 中英文 `GPUI Kit 1.0.0` 同步
  （2026-12-16 起改为从 `Cargo.lock` 自动绑定，见下一条）。
  验证（Linux 本机，cargo/rustc 1.100.0）：`cargo check --workspace --all-targets` 通过；
  测试 app 默认 **1276** / `--features dev-sync` **1423**（7 ignored）/
  `--no-default-features` **1076** / `gpui-excalidraw --all-targets` **311** /
  其余 workspace **2383**（7 ignored），**0 failed**；`cargo fmt --all -- --check` 与
  `clippy --workspace --all-targets -D warnings` 干净。
  **Windows 真机 UI smoke 仍需用户验收**；**完整 Android APK 需带 NDK 的构建机复验**：
  本机缺 NDK，`cargo check -p menghunote-android-bridge --target aarch64-linux-android`
  在 C 依赖 `zstd-sys` 处失败于缺少 `aarch64-linux-android-clang`，未编到 bridge 自身代码。
  详见 ADR 0004「2026-12-15 升级记录」。

- **关于页 GPUI Kit 版本改为编译期绑定（2026-12-16）**：
  `crates/app/build.rs` 从 workspace `Cargo.lock` 解析唯一 `gpui-kit` 版本，注入
  `MENGHUNOTE_GPUI_KIT_VERSION`（找不到锁文件/包/唯一版本时构建失败；`rerun-if-changed`
  监听锁文件）；`crates/app/src/ui_text.rs` 的 `GPUI_KIT_VERSION` 使用该值，
  `settings_about_version` 同时插值 app 版本与 `{gpui_kit_version}`；
  `settings.about.version` 中英改为占位符模板，关于页不再手写 GPUI Kit 版本。
  `settings.about.hint` 中英同步“Cargo 清单与依赖锁文件”。`ui_text` 单测独立读
  `Cargo.lock` 断言常量与中英渲染均等于锁定版本且无未替换占位符。
  验证：`cargo test -p menghunote-i18n`（16）与
  `about_version_uses_the_locked_gpui_kit_version` 通过，关于页中英渲染均为
  `GPUI Kit 1.0.0`；`target/debug/menghunote-app` 已重新构建。

- **Linux P0 同步矩阵（2026-12-15）**：在真实 TLS relay（系统信任根）上补齐 SYNC-02：
  吊销后 `REVOKED` 显式失败 + 存活设备 403 清缓存重认证、密钥轮换到 epoch 2 后
  apply 继续同步、25s keep-alive 空闲淘汰、`MN_REAL_SOAK_SECS=650` 连续 **176 轮**
  soak；另在本地 TLS harness（`dev-relay`）新增 `DevRelay::restart()` 与
  `crates/sync/tests/relay_restart.rs`，验证 relay 重启/断连后带共享连接池与缓存继续
  双向同步（harness 验签放行，仅证明连接/重连语义）。401 清缓存重认证仍由
  `http_relay.rs` 单元测试覆盖（真实 relay 上 `auth_rev` 前进触发 403 `REVOKED`，
  同一重试路径）。持久实例改放仓库 `.acceptance/real-tls-576939cb0e81bc4c170f4528eb914297`
  （已 `.gitignore`，含密钥材料不入库；不再放 `target/` 避免被清理），当前 epoch 2
  并含一台已吊销的临时设备 C；本轮三条既有真实 TLS 用例亦重跑通过。剩余 Windows 专属：
  DPAPI、Windows 系统证书存储、真机 UI。详见
  [`docs/notes/real-tls-acceptance-20261127.md`](docs/notes/real-tls-acceptance-20261127.md)
  末尾「2026-12-15 Linux P0 同步矩阵」。
