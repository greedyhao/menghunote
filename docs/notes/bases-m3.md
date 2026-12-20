# Bases M3 实施记录（table 视图引擎）

> 权威依据：[`docs/adr/0027-bases-adaptation.md`](../adr/0027-bases-adaptation.md)（§6.3 三项裁定、
> §8 M3、§3.5 / §3.7 / §3.9 / §3.10）与 [`spec/SPEC_LOCK.md`](../../spec/SPEC_LOCK.md)。
> 本文件记录 **M3 引擎层实施事实**、取舍与已知限制；UI 渲染（M3e）与 kanban 呈现（M3f）
> 已实现（2026-11-23/24），状态见 §1 与 §7。

## 1. 范围与切片

| 切片 | 内容 | 状态 |
|---|---|---|
| M3a | `.base` YAML 配置模型 + span 定位（`bases-query::config`） | **已完成** |
| M3b | filters 求值（`bases-query::filters`） | **已完成** |
| M3c | table 查询模型（`bases-query::table`） | **已完成** |
| M3d | 视图写回计划（`bases-query::writeback`） | **已完成** |
| M3e | app 内 table 视图渲染 + `.base` 文档打开/源码切换 | **已完成（真机已验证：表格可见，2026-11-23 用户确认）** |
| M3f | kanban 等价渲染（UI 最后实现，§6.3-A） | **已完成（2026-11-24，见 §7）** |

依赖方向不变：`bases-query → bases-core + storage + markdown`（新增 `markdown` 仅用于
`doc_kind` 唯一判定入口）；不依赖 UI / gpui / 文件系统。

## 2. 模块与流水线

```
.base 正文
  │ config::parse_base_config（marked-yaml，span 保留）
  ▼
BaseConfig { filters, formulas, properties, views[] }
  │
  ├─ filters::evaluate_combined（全局 + 视图 AND，短路）
  ├─ table::build_table（列 → 行源 → 公式拓扑 → filters → 单元格 → 排序 → limit → 分组 → 汇总）
  └─ writeback::plan_view_change（sort/filters/order 最小文本区间替换 + round-trip 门禁）
```

### 2.1 `config`（M3a）

- 模型：`BaseConfig` / `BaseView`（type/name/limit/groupBy/groupOrder/order/sort/
  summaries/filters）/ `PropertyConfig` / `FilterNode`（Stmt/And/Or/Not，保留源码与 span）/
  `ViewFieldSpans`（sort/filters/order 的值区间 + 整段区间）/ `ByteSpan`；
- 未知视图 type → `ViewType::Unknown` **保留原文**；未知键忽略但原文不动（写回不重写整段）；
- **U-07** 顶层裸列表 filters → 错误态（`code = Some("U-07")`）；
  **U-08** `and`/`or`/`not` 并存 → 按 `and → or → not` 取第一个 + `ConfigWarning`（§6.3-C）；
- 资源上限：YAML 深度 64 / 列表 1000 项 / 字符串 64 KiB；
- span：marked-yaml 的**字符偏移**→字节偏移（中文/emoji 安全）；mapping 值起点取首个 key
  （marked-yaml 的 mapping start 指向首个 key 的冒号），尾部空白裁剪到下一个字段之前；
  视图 mapping 记录内容区间与列号（`indent`，含 `  - ` 前缀），供写回追加字段。

**依赖选型**：`marked-yaml 0.8`（span 保留型 YAML，纯 Rust，rust-analyzer 同款用途）。
替代：`serde-saphyr` / `serde_yaml` 无 span，无法做最小写回；自写子集解析器风险高。
**已知限制**：不支持 YAML 锚点/别名（marked-yaml 直接拒绝）→ 源码视图 + 错误提示，不丢内容；
重复键同样错误态（不静默取最后一个）。

### 2.2 `filters`（M3b）

- `FilterEval` trait + `evaluate`：`and` 全真 / `or` 任一真 / `not` 全假；空列表取空真值
  （`and`=true / `or`=false / `not`=true）；**短路**（后续语句不求值，不产生错误/副作用）；
- `evaluate_combined`：全局 + 视图 AND，`None` = true，全局 false 时短路不求视图；
- `EvalCellFilter`：`eval_cell` 的 `Value::Error` → 带语句 span 的 `FilterEvalError`，
  错误向上传播（不静默当 false）；
- U-07/U-08 的裁决在 config 层完成，求值层只求收窄后的树。

### 2.3 `table`（M3c）

流水线固定：列（`order`，空则 `file.name`）→ 行源（`NotesView` 全量，`doc_kind` 排除
`.base`，大小写敏感）→ 公式列（`formula_order` 拓扑序，成环整表不求值 + 一条警告）→
filters（全局+视图 AND，错误行排除 + 警告）→ 单元格（`eval_cell` + `display_value`，
错误格写错误文本 + 警告）→ 多键稳定排序（比较错误按 `Equal` + 警告）→ `limit` →
`groupBy`/`groupOrder`（空列表隐藏全部组；缺失则按 `groupBy.direction` 排序）→
`summaries`（内置 `Average/Sum/Min/Max/Count/Range` 大小写不敏感；其余公式注入
`values` 列表求值；无行 `Null`；错误隔离）。

- **降级**（§3.9 / §6.3-A）：`map` 与未知 type → 空表 + `unsupported = Some(type)`；
  `kanban` 与 `table` 同路径（table 等价渲染，不做看板拖拽）；
- **`this`**：由调用方按 §3.8 三上下文解析后传入（`None` 落 `UnknownIdent`，不伪造空值）；
- **裸属性名**：`row_bindings` 把本行 frontmatter 每个 key 绑定为顶层标识符
  （官方例式 `(price / age)`），保留名 `note/file/this/formula` 优先；
- 单元格保留 typed `Value`（UI 可做对齐/格式化），`display` 走 `display_value` 口径。

### 2.4 `writeback`（M3d）

- `ViewChange`（Sort/Filters/Order）→ `TextEdit { span, replacement }`；
- 字段存在：替换**整段区间**（key 起点 → 值终点；行首缩进在区间外，逐字节保留）；
  字段缺失：在视图内容末尾插入；`Filters(None)`：删除整段（含行首缩进与行尾换行，不留空行）；
  空 `sort`/`order` → `sort: []` / `order: []`；
- `verify_round_trip`：re-parse 成功、目标字段语义相等（忽略 span）、**区间外字节逐字节一致**、
  视图数量不变；flow-style 视图等无法安全替换的形态明确报错（不静默写坏）；
- 并发：**正文快照（逐字节）**乐观校验由调用方（app/shell）负责，本模块只做纯文本计划。

## 3. 验收与测试

```bash
cargo fmt --all
cargo clippy -p menghunote-bases-core -p menghunote-bases-query --all-targets -- -D warnings
cargo test  -p menghunote-bases-core -p menghunote-bases-query
```

结果（2026-11-23）：**219 passed / 0 failed**（core 47+31+5+5；query lib 126 + 集成 5），
fmt/clippy 干净。

| 套件 | 数量 | 覆盖 |
|---|---|---|
| `config` | 12 | 全部 spec/fixtures 视图与 filters、U-07/U-08、语法错误、资源上限、中文 span、空配置 |
| `filters` | 23 | 真值表/空列表/嵌套/短路调用计数/错误传播/全局+视图 AND/夹具/EvalCellFilter 集成 |
| `table` | 30 | 列/默认列、filter 排除与错误隔离、多键排序、limit、groupBy/groupOrder、summaries 内置与自定义、公式拓扑与成环、map/unknown 降级、kanban 等价、`.base` 行源排除、裸属性官方例式、this 注入/缺失、越界、空库 |
| `writeback` | 16 | 替换/追加/删除、空序列、序列化与转义、中文/emoji 偏移、越界/非法 span、round-trip 三类拒绝、table fixture 真实写回 |

ADR §7 轨道映射：① 规范一致性（fixtures 全解析）；③ `.base` 源码模式 + 互操作
（写回只改目标区间、其余逐字节一致）；⑤ 资源上限（YAML 深度/列表/字符串）；
⑥ 并发（写回计划纯函数 + `body_seq` 接口留给调用方）；⑦ 性能 smoke 未做（M6 门禁）。

## 4. 已知限制

| 项 | 事实 | 影响 |
|---|---|---|
| YAML 锚点/别名 | marked-yaml 拒绝 | 含锚点的 `.base` 走源码视图 + 错误提示（不丢内容）；写回不可用 |
| 重复键 | 解析器错误态 | 不静默取最后一个 |
| flow-style 视图 | 写回拒绝（无法保证最小替换） | 源码模式手改 |
| 列宽 | 无官方 `.base` 字段 | 不持久化（§6.3-B 已定） |
| `summaries` 内置名 | `Average/Sum/Min/Max/Count/Range`（大小写不敏感） | 其它值按公式求值；无行 `Null` |
| `this` | 由调用方解析后传入 | 未传时 `this.*` 落 `UnknownIdent` |
| 公式裸标识符 | 绑定本行 frontmatter | 与 `note.*` 同值；保留名优先 |
| 性能 | 未做 1 万笔记 × 20 公式列 smoke | M6 发布门禁（ADR §7 轨道⑦） |

## 5. 提交锚点（按语义提交，不写死哈希）

- `feat(bases): .base YAML 配置模型与 span 定位（M3a）`
- `feat(bases): filters 求值层（M3b）`
- `fix(bases): row_bindings 绑定裸属性名（官方 (price / age) 例式）`
- `feat(bases): table 查询模型（M3c）`
- `feat(bases): 视图写回计划（M3d）`

## 6. M3e 实施记录（app 内 table 视图）

- 模型：`crates/app/src/bases/model.rs`（`BaseDocument`：config/table/视图切换/排序循环/
  筛选语句/写回计划与提交；纯 Rust 可单测，20 测试）；
- 视图：`crates/app/src/bases/view.rs`（Obsidian 风格工具条：视图选择器 + 结果计数 +
  排序/分组/筛选/属性/搜索/新建；表头 `ⓘ` + 列名 + 排序箭头；分组段 + 汇总行；
  错误条 / 空态；**34 测试**）。写回范围：`sort` / `filters` / `order` 持久化；
  `groupBy` 只读（提示源码模式）；搜索为客户端临时过滤；「新建」走现有笔记创建；
- 接线：`AppShell` 打开 `.base` 时建 BaseView（行源 = 全量 `NoteRecord`，`this` = base 自身，
  `source` 快照）；表格/源码共享同一 EditorView 会话；写回走 `writeback` 计划 →
  `replace_source_text`（一次 EditRequest/撤销组）→ **正文快照校验**（冲突重载；不用
  `durable_head_seq`——异步 flush 水位会滞后，导致自己的下一次写回被误判）；
- 侧栏「＋ 数据库」快捷创建：新建 `.base` 并直接打开表格视图（默认 table + `file.name` 列；
  标题去重保留 `.base` 后缀）；headless 覆盖创建/去重/行源排除；
- **筛选器结构化构建**：组合器（满足所有/任一/均不成立）+ 条件行「属性选择器（带搜索，
  文件属性 15 项 / 笔记属性 / 公式分组）→ 操作符（12 种）→ 值」+「＋ 添加筛选器」；
  不手写条件；现有手写条件可解析时转条件行，不可解析时只读 chips + 源码提示；
- **筛选器修复（2026-11-24）**：属性/操作符列表改为有界滚动容器（可滚、靠后选项可命中）；
  值字段按属性提供**值选择器**（笔记标题 / 路径 / 文件夹 / 扩展名 / 标签 / 链接目标，
  带搜索 + 「手动输入…」兜底）；
- i18n：`bases.*` 中英文案；
- 测试：`cargo test -p menghunote-app --lib bases` = **71 passed**（model 20 + view 51）；
  `cargo test -p menghunote-app --test headless_bases` = **20 passed**（打开/排序/筛选构建器/
  值选择器/列顺序/搜索/新建/源码切换/错误/kanban/map/行点击/外部冲突/中文 emoji/视图 tabs）；
  新增「stale body_seq 不阻止写回」「连续筛选修改都生效」回归；
  `cargo test -p menghunote-app --lib` = 515 passed；`cargo test -p menghunote-i18n` = 16 passed；
  fmt/clippy 干净。
- 真机（Windows）：表格视图已由用户确认可见（2026-11-23）；筛选器构建器（属性/操作符/值
  选择器 + 组合器）与嵌套条件组已实现（2026-11-23/25），Windows 真机观感待验。

## 7. 后续切片状态与未做（M3f 起；2026-11-24 只读边界见 ADR §6.3-E）

> **2026-11-24 用户裁定**：table / cards / list / kanban **全部只读**；不做单元格编辑、
> 行内新增、行删除/复制；行点击打开笔记，「＋新建」= 新建笔记。M4 范围改为
> cards/list 呈现 + 视图/配置 UI。

- **M3f kanban**：已完成（2026-11-24，用户裁定覆盖原「后置」）——按 `groupBy` 分列显示
  卡片，拖动卡片改目标笔记 frontmatter 分组属性（`note.*`/裸属性）；`file.*`/`formula.*`
  不支持拖动。见 ADR §6.3-E；
- 分组（`groupBy`）编辑：**已实现**（属性循环 / 方向翻转 / limit 循环，2026-11-24）；
- 视图管理：**已完成并二次对齐 Obsidian**（视图下拉搜索 / 布局图标 / ＋添加 4 种布局；
  配置视图：名称 / 布局 / 行高（会话内）/ 默认视图（会话内）/ 复制 / 删除）；
- summaries：**按列配置**（**右键列头**在鼠标位置弹出浮动菜单 →「汇总…」→
  无/Count/Sum/Average/Min/Max/Range；ⓘ 只做视觉提示，不再点开菜单），
  不再使用全局 Σ 面板；旧 `HeaderMenuItem` 菜单移除；
- 列宽持久化、完整配置可视化编辑（`formulas` / `properties` / `views` 结构）；
- M4：cards/list 真实布局、表头吸顶、分组折叠、列宽拖拽、列头 `ⓘ` 菜单、表头拖拽换列
  **已完成（2026-11-24）**；剩视图管理（新建/重命名/复制/删除）、groupBy/汇总/limit
  配置 UI；**不做单元格编辑**；
- M5：`.base` 导出（`<标题>.base` 原始 YAML，2026-11-24）与**导入**（2026-11-25：
  拖 `.base` 到侧栏 / `AppShell::import_base_file`；纯解码校验 + 逐字节落库 +
  导入→导出 round-trip + 同名 ` 2` 不覆盖）已完成；`doc_kind` UI、真实社区 `.base`
  差分待做；
- 筛选器：**嵌套条件组**已完成（`bases/filter_tree.rs` 35 单测 + 面板递归接入：
  组内 ALL/ANY/NOT、加条件/子组、删组空组自动剔除、写回树结构；扁平 + 顶层组合器
  体验不变）；组排序/折叠、最大深度禁用态未做；
- 属性值：`bases/property_values.rs` 已完成（类型推断/日期数字复选框列表归一化/
  `note.*` 候选，32 单测），筛选值选择器已接入 `note.*` 候选并按类型归一化；
- 看板：新建/切换 kanban **不再自动设 `groupBy`**，先显示「添加列 / 选择用于分组的属性 /
  选择属性」空态；选完属性写回 `groupBy` 后出列，再拖卡片改分组；
- 普通笔记嵌入：`![[X.base]]` / ` ```base ` 都注入**完整的 BaseView 实体**（工具条
  + 表格/卡片/看板 + 面板），与打开 `.base` 文件渲染一致；排序/筛选/分组/属性/视图
  配置/视图切换都会写回目标 `.base` 正文或父笔记围栏 YAML；行点击打开目标笔记，
  「新建」走宿主创建逻辑；工具条 `</>` 把嵌入对象切回 Markdown 源码（文件嵌入是
  `![[X.base]]` 行，内联嵌入是 fenced YAML）。
  写回后立即用新源码重建嵌入视图；未做跨笔记外部修改的并发快照校验。
- 嵌入表格布局（2026-12-16 修正）：`BaseView::embedded_height` 让嵌入表格按可见行数
  收缩到内容高度（工具条 33 + 表头 31 + 行高 + 分组/汇总），上限 360、下限 96；
  打开内联面板、卡片/列表/看板或错误态回落 360 由内部滚动承接。嵌入块外框加 1px
  `table_border` + 6px 圆角，结束边界可见。编辑器 `embedded_rects` 改存**文档坐标**
  并在 render 里用当前 `scroll_y` 现算位置，且记录所有嵌入对象（不只可见行），
  修复滚动时子视图落后一帧与滚入视口先空白一帧；`EditorView` 观察 BaseView 变更
  重排正文行高。回归：`embedded_base_follows_scroll_and_shrinks_to_content`。
- 工具栏启用态：排序 / 分组 / 筛选（含嵌套）/ 搜索已配置时文字用强调色，
  面板展开时同样高亮（对齐 Obsidian）；
- M6：用户文档、差异清单定稿、性能 smoke。
