# Bases M2 表达式引擎实施记录

> 权威依据：[`docs/adr/0027-bases-adaptation.md`](../adr/0027-bases-adaptation.md)（设计）与
> [`spec/SPEC_LOCK.md`](../../spec/SPEC_LOCK.md)（规范签字）。本文件只记录 **M2 实施事实**、
> 本次收口的取舍与已知限制，不重新做决策；与 ADR 冲突时以 ADR 为准。

## 1. 范围与交付

ADR §8 的 M2 交付是「词法 / postfix AST / thunk 求值 + 类型系统 + 注入 + rollup 上下文 +
依赖图与资源上限」。两个 crate：

| crate | 职责 | 硬边界 |
|---|---|---|
| `crates/bases-core` | 语义层：lexer、parser、AST、`Value`、类型规则、求值器、函数表、作用域、注入 trait、纯图算法、资源上限 | **零 IO / 零 storage / 零 UI / 零系统时间 / 零系统随机源** |
| `crates/bases-query` | 只读查询层：raw→typed、`NotesView`、上下文装配、`this`/行绑定、rollup、公式图、`DependencyInvalidator` 实现、错误态映射 | 不含求值语义；依赖方向 `query → core + storage`，storage 不反向依赖 |

依赖方向与 ADR 0003 一致（含 dev-dependency 不成环）；`bases-core` 仅依赖 `thiserror`、
`chrono`、`regex`，`proptest` 只在 dev-dependency。

## 2. 模块地图（M2 已落地）

| 模块 | 内容 |
|---|---|
| `bases-core::lexer` | token、UTF-8 半开字节 span、`/` 正则/除号消歧（U-09）、转义与 flags |
| `bases-core::ast` / `parser` | postfix 链 `Member/Index/Method`、`Arg::{Eager,Thunk}`、优先级、AST 深度预算 128、`ArgModeTable` 单一来源 |
| `bases-core::value` / `value_ops` | 17 变体 + `Error`；`==/!=` 与 `< <= > >=`、排序、真值；U-02/U-03/U-04 错误态 |
| `bases-core::eval` | 10 函数分组 + Global；`if` 惰性（U-06）、`filter/map/reduce` thunk 与 `value/index/acc` 绑定、`mean`（U-01）、内层遮蔽（U-11）；单格错误收敛 `Value::Error` |
| `bases-core::scope` | 绑定栈（thunk 子环境 push/pop，内层遮蔽外层） |
| `bases-core::context` | `Clock` / `Rng` / `ThisRef` / `NoteLookup` / `NoteView`；测试用 `FixedClock` / `FixedRng` / `NoNotes` |
| `bases-core::dependency` | 入边失效传播、`detect_cycles`、**拓扑序 `topological_order`**、lookup 深度/环守卫 |
| `bases-core::limits` | AST 128 / List 10 000 / 正则 pattern 512B、size·dfa 1 MiB、subject 1 MiB、匹配 10 000 次 / lookup 64 / 步数 100 000 / **字符串 1 MiB** |
| `bases-query::raw_to_typed` | frontmatter 原文保守推断（U-10 不读 `types.json`） |
| `bases-query::notes_view` | M1 `NoteRecordRaw` → `NoteView`，`note_id` / path·title（歧义 None）索引，实现 `NoteLookup` |
| `bases-query::context_assembly` | `assemble` / `SeededRng`（xorshift64*）/ `SystemClock` / 刷新入口 |
| `bases-query::bindings` | **`this_note`（三上下文）与 `row_bindings`（`note`/`file`/`this`/`formula`）** |
| `bases-query::rollup` | `by_link` / `as_file` / `note_by_id`，归一化口径与 M1 `resolve_link_target` 一致 |
| `bases-query::formula_graph` | `referenced_targets` / `build_consumers` / **`formula_references` / `formula_order` / `consumers_to_edges`** |
| `bases-query::invalidator` / `error_map` | `storage::DependencyInvalidator` 实现；core 错误 → storage 未核实标签 |

## 3. 本次收口（2026-11-23）

### 3.1 公式依赖：拓扑序 + 环检测

ADR §3.6 要求「解析 `formula.*` 引用 → 拓扑排序 → 循环明确报错不进入求值」：

- `formula_references(source)` 只认 `Member(Ident("formula"), name)`，递归走 thunk 实参；
  `formula.a.b` 只取 `formula.a`；
- `formula_order(decls)`：节点 = 列名（去重、空列名跳过），引用不在声明集内视为外部引用忽略；
  同列名声明合并引用；有环返回 `DependencyCycle { nodes }`（首尾闭合）；
- `consumers_to_edges` 把「target → [(reader, column)]」压成笔记级 **reader 依赖 target** 边，
  可直接喂 `detect_cycles` 检出 A→B→A 的 `properties`/`asFile()` 引用环；
- 拓扑序在同层按字典序出队，输入相同输出确定（可复现测试）。

### 3.2 注入：`this` 与行绑定

ADR §3.4-1 的 `note.x` / `file.name` / `formula.y` / `this.z` 与 §3.8 的 `this` 三上下文，
此前只有 trait/enum、没有装配入口；本次补 `bases-query::bindings`：

| 绑定 | 值 | 缺失时 |
|---|---|---|
| `note` | 本行 frontmatter `Object` | 始终存在（可为空 Object） |
| `file` | 本行 `File`（`note_id/title/path`） | 始终存在 |
| `this` | `this_note(ThisRef, base, host, active)` 选中笔记的 `File` | **不插键** → 求值 `UnknownIdent` 错误态，不伪造空值 |
| `formula` | 已按拓扑序算好的公式值 `Object` | 空表不插键 |

`values`（summary 绑定）属 M3，不在本模块。

### 3.3 函数边界修正（实现与签名对齐）

| 项 | 修正前 | 修正后 |
|---|---|---|
| `string/list.slice` | `end < start` 或越界会 **panic**；越界直接错误态 | 与 JS/官方「follow JavaScript behavior」一致：负索引从末尾算、越界截断、`end < start` 返回空；非有限下标才错误态 |
| `string.repeat` | 次数静默 `min(10_000)` 截断 | 负数/小数错误态；结果超 1 MiB → `ResourceLimit(StringLen)` |
| `string.split` | 缺分隔符时静默按字符切分 | 缺参错误态（签名要求 `string \| Regexp`） |
| `list()` | 无参返回空列表 | 缺参错误态（签名要求 `element: any`） |
| `link(path)` | 字符串路径必须能解析到本地文件，否则错误 | 按签名构造 `Link`（不要求目标存在）；URL 字符串 → `Url`；`display` 接受任意可展示值 |
| `round` / `toFixed` | 位数负数/超大静默饱和或产出 NaN | 位数须为有限整数（`round` `-100..=100`、`toFixed` `0..=100`），否则错误态 |
| `number("NaN")` / `number("inf")` | 返回非有限数 | 错误态（非法串） |
| `date()` | 只取首个空白段，尾部垃圾静默忽略 | 严格 `YYYY-MM-DD [HH:mm:ss]`，多余字段/非法时间错误态 |
| `string.title()` | `split_whitespace + join(" ")` 折叠原有空白 | 每词首字母大写，其余字符（连续空格等）原样保留 |

新增回归 9 个（`bases-core/tests/eval_tests.rs`，22 → 31），覆盖上述边界。

## 4. 验收与测试

命令（本机 Linux，`cargo 1.99.1`）：

```bash
cargo fmt --all
cargo clippy -p menghunote-bases-core -p menghunote-bases-query --all-targets -- -D warnings
cargo test  -p menghunote-bases-core -p menghunote-bases-query
```

结果（2026-11-23）：**137 passed / 0 failed**，clippy 与 fmt 干净。

| 套件 | 数量 | 覆盖 |
|---|---|---|
| `bases-core` lib | 47 | 类型/图算法/预算/作用域/argmode 等单测（含拓扑序 9） |
| `bases-core` `eval_tests` | 31 | 8 条官方例式 + 解冻正向 + 冻结错误态 + 轨道⑤资源上限 + 函数边界 |
| `bases-core` `lexer_proptest` | 5 | 任意源码不 panic、span、`/` 消歧定式、正则体 |
| `bases-core` `parser_proptest` | 5 | 任意源码 parse 不 panic、AST 深度、结构化生成必成功、parse→eval 不 panic |
| `bases-query` lib | 44 | raw→typed、NotesView、rollup、公式图（含拓扑/环 10）、bindings 10、失效器、错误映射 |
| `bases-query` `m2_acceptance` | 5 | **M1 raw → NotesView → 注入 → 求值端到端**：rollup 值 = frontmatter、`this` 缺失错误态、公式拓扑逐列求值、环先报错、消费者边检出 A↔B |

验收项与 ADR §7 的映射：

- 8 条官方例式全部 `parse → 求值 → 打印`（`eval_tests`，含 case-06 原样源码）；
- rollup 结果与被链接笔记 frontmatter 一致（`m2_acceptance::rollup_as_file_properties_match_m1_frontmatter`）；
- 循环公式/引用环明确报错且不进入求值（`formula_cycle_is_reported_before_evaluation` 等）；
- 单格失败不炸整表（`eval_cell` 收敛 + 各冻结项错误态用例）；
- 资源上限触发错误态不挂死（轨道⑤ 5 个用例）；
- `UNVERIFIED` 项返回错误态（U-02/U-03/U-04/U-07 常量与用例）。

## 5. 已知限制（M6 发布前并入 ADR §3.10 差异清单）

| 项 | 事实 | 影响 |
|---|---|---|
| `date.format()` | 只实现 Moment 子集 `YYYY/MM/DD/HH/mm/ss/SSS`，未知 token 原样保留 | 复杂格式（`dddd`、`MMM`、时区 token）显示原文 |
| 正则 | `regex` 为 RE2 线性时间引擎，不支持 backref/lookaround | 这类 pattern 编译失败 → 错误态（已在 SPEC_LOCK 记录） |
| `replace` 捕获组 | 支持 `$1..$9` 与 `$$`；不支持 `$10` / `$<name>` | 几十个以上捕获组或命名组不展开 |
| `toFixed` | 用 Rust 定点格式化 | JS `toFixed` 的舍入模型（binary 表示）极少数末位可能不同 |
| `icon()` | 不校验是否为受支持 Lucide 名称（core 无图标表） | 渲染层需自行处理未知图标 |
| `file.ctime/mtime` | M1 未物化文档时间 → `Null` | 与 Obsidian 文件时间语义不同（ADR §3.10 已列） |
| `sort()` / 比较 | 混合类型、Bool/Object/Null/Url/Regex/Duration 比较未载明 → 错误态 | 真实社区 `.base` 可能出现错误格（保守不猜） |
| `$`/`upper()` | 额外实现了官方表未列的 `upper()` | 非承诺项，保留不影响兼容 |
| lookup 防环 | `lookup_depth_guard` 为纯函数，当前 eval 路径的跨笔记读取只做单层 `asFile`，未递归遍历 properties | 深层相对引用由 M3 的数据装配/依赖图约束 |
| `link()` display | 只接受可展示值（字符串/数字/布尔/URL/Null） | List/Object/日期作为 display 为错误态 |

## 6. 未做（M3 起的范围；历史清单，当前完成状态见 bases-m3.md 与 ADR 0027 §10）

> **M3 动工前三项已裁定**（ADR §6.3，2026-11-23）：kanban 用 table 等价渲染（**排在 M3 最后实现**）；
> **视图调整持久化写回**（表头排序 / 筛选增删，覆盖原 C2「配置只读」）；filters 并存宽松，
> 按 `and` → `or` → `not` 取第一个。下列 M3 项按此口径执行。

- `.base` YAML 解析与配置模型、filters（`and`/`or`/`not`、裸列表 U-07、并存 U-08）、
  `properties`/`displayName`、summaries、`groupBy/groupOrder/order/sort/limit`；
- table/cards/list/kanban 视图与降级、**视图级写回（sort/filters）**、事件去抖与按行脏标记重算（UI 层）；
- cards/list 单元格编辑、`body_seq` 乐观校验、白名单、frontmatter 文本区间写回（M4）；
- 导入/导出互操作、`doc_kind`、`.base` 全文索引/图谱规则（M5）；
- 用户文档与差异清单定稿（M6）。

## 7. 提交锚点（按语义提交，不写死哈希）

- `fix(bases): 修正 slice 越界 panic 与函数边界静默偏差`
- `feat(bases): 公式列拓扑序、formula 引用与跨笔记环边`
- `feat(bases): 单行求值注入绑定 note/file/this/formula`
- `test(bases): parser fuzz/proptest（轨道①）`
- `test(bases): M2 端到端验收集成`
- `docs(bases): M2 实施记录与 ADR/AGENTS 状态`
