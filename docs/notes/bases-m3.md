# Bases M3 实施记录（table 视图引擎）

> 权威依据：[`docs/adr/0027-bases-adaptation.md`](../adr/0027-bases-adaptation.md)（§6.3 三项裁定、
> §8 M3、§3.5 / §3.7 / §3.9 / §3.10）与 [`spec/SPEC_LOCK.md`](../../spec/SPEC_LOCK.md)。
> 本文件记录 **M3 引擎层实施事实**、取舍与已知限制；UI 渲染（M3e）与 kanban 呈现（M3f）
> 尚未开工，见 §6。

## 1. 范围与切片

| 切片 | 内容 | 状态 |
|---|---|---|
| M3a | `.base` YAML 配置模型 + span 定位（`bases-query::config`） | **已完成** |
| M3b | filters 求值（`bases-query::filters`） | **已完成** |
| M3c | table 查询模型（`bases-query::table`） | **已完成** |
| M3d | 视图写回计划（`bases-query::writeback`） | **已完成** |
| M3e | app 内 table 视图渲染 + `.base` 文档打开/源码切换 | 未开工 |
| M3f | kanban 等价渲染（UI 最后实现，§6.3-A） | 未开工 |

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
- 并发：`body_seq` 乐观校验由调用方（app/storage）负责，本模块只做纯文本计划。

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

## 6. 未做（M3e / M3f 起）

- **M3e app 内 table 视图渲染**：`.base` 文档打开 → 表格 UI（列头排序/筛选 UI、分组、
  汇总行、降级空态）、源码模式切换、视图调整写回接线（`body_seq` + 撤销组）；
- **M3f kanban 等价渲染**：按 `groupBy` 分组的 table 呈现（§6.3-A，最后实现）；
- M4：cards/list 单元格编辑、并发校验、白名单、frontmatter 文本区间写回；
- M5：导入/导出互操作、`doc_kind` UI、真实社区 `.base` 差分；
- M6：用户文档、差异清单定稿、性能 smoke。
