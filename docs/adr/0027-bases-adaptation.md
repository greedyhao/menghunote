# ADR 0027 — Bases 适配：数据真源与表达式引擎（v1 基线）

- 状态：**已决**；**M0 / M1 / M2 已实现**，**M3 引擎层（M3a–M3d）已完成**（2026-11-23），
  M3e（app table 渲染 + 筛选器）已完成并真机确认，M3f（kanban 分组 + 拖拽改分组）已实现
  （2026-11-24）；**M4 已完成**（视图管理 / 重命名 / groupBy/summaries/limit 配置 UI），
  **M5 导入/导出已完成**（2026-11-24/25），真实社区 `.base` 差分与 **M6 待做**；
  M3 动工前三项裁定见 §6.3（kanban 等价渲染 / 视图调整写回 / filters 并存宽松）；
  **只读呈现边界见 §6.3-E（2026-11-24 用户裁定）**
- 决策者：用户（产品负责人）；设计修正来自 2026-11-22 外部评审与线上官方文档预检
- 关联：[ADR 0001](0001-storage-format.md)（SQLite 单库真源 / Markdown 单向导出）、
  [ADR 0002](0002-editor-core.md)（正文与会话）、[ADR 0005](0005-search-index.md)（全文索引）、
  [ADR 0019](0019-markdown-parser-and-assets.md)（Markdown parser / 链接物化）、`AGENTS.md` §1 / §3.1 / §5
- 前身：[`docs/outdated/bases-adaptation-plan.md`](../outdated/bases-adaptation-plan.md)
  （2026-11-21 裁决 + 2026-11-22 评审修订草案，结论已全部并入本文，归档后仅作追溯）
- **本 ADR 是 Bases v1 的唯一权威依据**；草案、评审原文与未签字快照均不作为状态依据（`AGENTS.md` §3.1）。

> ✅ **规范核对（M0）已执行**（2026-11-22，Obsidian 1.15.1 / 2026-11-12）：版本基线、
> 函数表、类型表、视图矩阵、filters 矩阵与 UNVERIFIED 冻结清单见 `spec/SPEC_LOCK.md`，
> 快照片段见 `spec/snapshot/`，探针见 `spec/probe/`。本文标 `[UNVERIFIED]` 的项
> **不是结论**，实现一律走错误态；解冻项以 §6.1 / §6.2 / §6.3 的裁定为准。
>
> 本文**不含工期承诺**：§8 的 M0–M6 只是阶段编号与依赖顺序。

---

## 1. 背景

本应用要为 Obsidian Bases 的 `.base` 文件提供读取、渲染与单元格编辑。既有事实：

- 持久化真源是 **SQLite 单库（WAL）**，Markdown 只做单向导出，不做外部编辑、不监听文件（ADR 0001）；
- `notes` / `tree` / `links` / `tags` 已有物化，`links` 当前只有 `kind='wiki'`，frontmatter 无结构化物化；
- 当前 `crates/app/src/export.rs` 固定导出 `<标题>.md`，`Books.base` 会变成 `Books.base.md`，Obsidian 不认；
- 仓库**没有 Bases 代码**，本 ADR 只冻结设计边界，不代表已实现。

2026-11-22 外部评审发现：草案的 §3.3 / §3.4 是按「自由函数 + 属性路径」想象写的，
与线上真实规范（方法链 + 延迟求值 + 跨笔记 rollup）有实质缺口，另有三个未覆盖场景。
本 ADR 一并冻结这些修正，避免 M0 探针阶段撞墙。

## 2. 选项

- **A. `.base` 本体**
  - A1 独立配置文件 + 文件 watcher：与 ADR 0001「单库真源、不监听文件」冲突，同步/版本/冲突要另做一套。
  - **A2 库内普通文档**：body 存 YAML 文本，随库同步、版本、搜索。→ **选 A2**。
- **B. 行数据**
  - B1 新建 `bases-index` 或扫文件系统：第二份索引，失效与一致性成本高。
  - **B2 查 storage 现有物化 + storage 变更事件驱动**。→ **选 B2**。
- **C. `.base` 配置写回**
  - C1 完整可视化编辑 + 格式保留写回：要处理注释、引号风格、YAML 锚点/别名/重复键，且会重写用户手改的 YAML。
  - C2 v1 只读渲染，切源码模式手改，走普通文档保存。
  - **C1-lite（2026-11-23 用户裁定，覆盖原 C2）**：**视图级最小编辑必须持久化写回**——
    表头排序（`sort`）与筛选增删（`filters`）跟 Obsidian 体验一致；完整配置可视化编辑
    （`formulas` / `properties` / `views` 结构等）仍不做，长尾继续源码模式手改。
    写回采用**目标字段最小文本区间替换**（只改 `views[i].sort` / `views[i].filters` 对应区间，
    其余字节逐字节保留），并发与 round-trip 复用 §3.7 目标 2 的乐观校验；M3 实现取
    「当前正文与写回计划快照逐字节相同」，**不用**异步 durable 水位（见 §6.3-B 边界 3）。
    → **选 C1-lite**（原 C2 的「配置只读」裁决作废，见 §6.3-B）。
- **D. 单元格写回**
  - D1 属性面板整段重写 frontmatter → 丢用户注释/引号，只作已知差异。
  - **D2 目标笔记文本区间替换** → **选 D2**。
  - D3 只读 → 失去 Bases 核心双向价值，仅作缩范围备选，不推荐。
- **E. 表达式引擎**（评审后修订）
  - E1 `Call(FuncName, Vec<Expr>)` + `Prop(PropPath)`：表示不了 `(price / age).toFixed(2)`、
    `list(project)[0].asFile().properties.status`、`tasks.map(...).reduce(acc + value, 0)`；
    而 M0 探针 `file.hasTag("a")` 本身就是方法调用，**第一阶段就会撞墙**。
  - **E2 postfix 链 + thunk 参数 + 作用域环境**。→ **选 E2**。
- **F. rollup**
  - F1 后置：任务/项目类 base 大面积失效，等于「既承诺又不补」。
  - **F2 v1 纳入，求值上下文支持跨行随机访问**。→ **选 F2**。
- **G. `.base` 自身是否作为行**
  - G1 跟随 Obsidian（`.base` 会出现在结果里）：本应用 `.base` 正文是 YAML，
    `[[x]]` / `#tag` 会产出幻影链接与标签，全文搜索会命中 filter 文本。
  - **G2 主动排除并列为已知差异**。→ **选 G2**。

## 3. 结论

### 3.1 核心边界（不可破）

1. `.base` 不是第二套文件真源；它是库内文档。
2. 行数据来自 storage 物化表，不另建 `bases-index`，不引入 `notify`。
3. Obsidian 直接打开的前提是磁盘存在 `.base` 文件；本应用通过**导入/导出**提供，不做实时文件监听。
4. UI 不解析表达式；`bases-core` 零 UI / 零 IO，输入是「`.base` 文本 + 一组 `NoteRecord` + 注入的求值上下文」。
5. `.base` **只写视图级字段**（`sort` / `filters` 等有官方视图字段的调整），单元格只写目标笔记；
   两件事的测试与风险分开（2026-11-23 用户裁定，见 §6.3-B）。
6. 求值上下文允许**跨行随机访问**调用方提供的 `NoteRecord`，但 core 仍不碰文件系统。
7. 单格求值失败 → 该格错误态，不冒泡成整表崩溃。

三层：`bases-ui`（gpui-kit 0.12.0）/ `bases-query`（只读查询层）/ `bases-core`（语义、词法、语法、AST、求值、类型、函数表、依赖图、资源上限）。

### 3.2 文档类型契约、行源与互操作

唯一判定入口是纯函数 `doc_kind(title) -> DocKind`，`title.ends_with(".base")` 且大小写敏感；
`.base.md` 是普通笔记，不做隐式转换。数据层与 UI 都调它，UI 不得自行猜。

- **行源硬规则**：`doc_kind == Base` 默认**不进入行源**，其正文**不参与**
  `file.links` / `file.embeds` / `file.tags` / 反向链接的物化。
  这是**主动的产品决策，不是与 Obsidian 对齐**（见 §5.2），必须进已知差异清单。
- `.base` 正文仍纳入全文索引（原裁决保留）；「filter 文本会被搜到」是已知差异，
  是否连全文索引一起排除列为 §6 未决。
- 打开 YAML 解析失败 → 源码视图 + 错误提示，不丢内容；视图 ⇄ 源码双向切换。
- **导出**：`doc_kind == Base` 时文件名保留 `.base`，内容写 body YAML，不追加 `.md`。
- **导入**：文件选择/拖入 `.base` → 新建标题为 `*.base` 的文档；重名生成 `Books (2).base`，不覆盖。

### 3.3 值类型

```rust
enum Value {
    Null, Bool(bool), Number(f64), Str(String),
    Date(DateOnly), DateTime(DateTime<FixedOffset>), Duration(DurationValue),
    List(Vec<Value>),
    Object(BTreeMap<String, Value>),           // obj["k"] / obj.k / file.properties
    Link(LinkRef), File(FileRef), Url(UrlRef),
    Regex(RegexValue),                         // /abc/g；词法需消歧「/」是除号还是正则
    Html(HtmlValue), Image(ImageRef), Icon(IconRef), // 渲染值
    Unknown,
}
```

`[线上已核实]` Functions 页按 Any / Date / String / Number / List / Link / URL / File / Object /
Regular expression 分组；`duration()` / `html()` / `image()` / `icon()` 分别返回对应值类型。
`Object` 是 `obj["k"]`、`file.properties` 与 `file.properties.isEmpty()` 的前提。
`Html` / `Image` / `Icon` 参与 `==` / 比较 / 排序的规则 `[UNVERIFIED]`，未确认前按 `Unknown` 错误态。

语义表需补 `file.properties`（Object，全量 frontmatter）与 `file.file`（File 对象）。
`file.basename` **不在**官方 File properties 表中，`[UNVERIFIED]`，见 §5.2。

### 3.4 表达式 AST：postfix 链 + thunk

真实 Bases 是「方法链 + 延迟求值 + 跨笔记 rollup」的语言。`[线上已核实]` 官方例式：
`(price / age).toFixed(2)`、`list(project)[0].asFile().properties.status`、
`tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)`、
`tasks.filter(value.asFile().properties.status != "Done").length`、
`values.mean().round(3)`、`(123).toString()`、`"a:b:c:d".replace(/:/g, "-")`。

```rust
enum Expr {
    Lit(Lit),                              // 含 Regex 字面量
    Ident(ScopedName),                     // note.x / file.name / formula.y / this.z
                                           // 以及 thunk 内的 value / index / acc / values
    List(Vec<Expr>),
    Object(Vec<(String, Expr)>),           // [UNVERIFIED] 对象字面量形态
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, String),             // 任意 Expr 上的 .name
    Index(Box<Expr>, Box<Expr>),           // 任意 Expr 上的 [expr]，含 note["price"]
    Method(Box<Expr>, String, Vec<Arg>),   // 任意 Expr 上的 .name(args)
    Call(FuncName, Vec<Arg>),              // 全局函数 if()/file()/list()/image()/...
}

enum Arg { Eager(Box<Expr>), Thunk(Box<Expr>) }
```

1. `Member` / `Index` / `Method` 的接收者是任意 `Expr`，链可任意长；`PropPath` 不再是独立节点。
   方法调用按接收值的运行时类型分派（Functions 页 "Bases functions follow JavaScript behavior"）。
2. `filter` / `map` / `reduce` 的参数走 `Arg::Thunk`。`[线上已核实]`
   `list.filter(value: Boolean): list` 明载 `value` / `index` 隐式绑定；求值器提供**作用域环境**，
   thunk 每次在子环境求值，而非先算出值再传入。
   `reduce` 的 `acc` 绑定、`if()` 短路、嵌套 thunk 遮蔽、**`/` 词法消歧与 `mean()` 采纳**
   已于 2026-11-23 由用户逐项裁定解冻（见 §3.5 与 §6.2），按裁定语义实现。
3. 自定义 summary 的 `values` 是**绑定名**，绑定为「结果集中该列全部值组成的 List」；
   `values.filter(...)` / `values.mean()` 走同一套方法链，`filter` 参数仍按元素延迟求值。
4. 词法：`/` 既作除号又作正则定界符，按**前一个 token 是否处于表达式起始可接受位置**消歧；
   正则体内部不做表达式解析。该启发式于 2026-11-23 解冻（§6.2），M2 须以 fuzz/proptest 收敛。
5. **函数表以应用内探针为准**：`values.mean()` 出现在 syntax 示例，但 Functions 页 List type
   未列 `mean()`，官方文档自相矛盾。M0 逐条探针（名称 / 参数 / 返回类型 / 边界行为）。
   该矛盾项于 2026-11-23 由用户裁定「采纳 syntax 示例」解冻（§6.2）。

### 3.5 M2 引擎解冻语义（2026-11-23 用户裁定，见 §6.2）

以下五项原为 `[UNVERIFIED]`，经用户逐项拍板解冻；语义以本表为准，属**本应用定义**，不是官方核实结论：

| 项 | 解冻后语义（本应用定义） | 已知差异 / 边界 |
|---|---|---|
| `values.mean()` | 实现 `mean(): number`，取 List 算术平均；非数值元素与空列表由 M2 定义明确错误态 | 官方 Functions 页 List 组无此项，依 syntax 示例采纳；与 Obsidian 可能行为不同 |
| `reduce` 的 `acc` | 依 Functions 页：`reduce(expression: Any, acc: Any)`，`acc` 为累加器、`value` 当前元素、`index` 索引，初值=第二参数；例 `[1,2,3].reduce(acc + value, 0) → 6` | 空列表行为、非数值累加未载，按本应用错误态处理 |
| `if()` 短路 | **惰性求值**：只求值选中分支，未选分支不求值 | 官方未载，属本应用选择 |
| `/` 词法消歧 | 按 §3.4-4 启发式：前一个 token 处于表达式起始可接受位置 → 正则，否则除号 | M2 须 fuzz/proptest 收敛 |
| 嵌套 thunk 遮蔽 | **内层遮蔽外层**（词法作用域惯例）：子环境同名绑定覆盖外层 | 官方未载，属本应用选择 |

### 3.5 filters

- `[线上已核实]` 全局 `filters` 与 view `filters` "will be concatenated with an `AND`"。
- `[线上已核实]` 允许「单条 string」或「递归 filter object」两形态；object
  "may contain one of `and`, `or`, or `not`"，值为异构列表；`not` = "None of the following are true"。
- **顶层裸列表**：官方未载明，「默认按 and」是超出文档的假设 → `[UNVERIFIED]`，
  确认前不静默按 and 处理，进错误态或明确警告。
- **互斥处理取宽松**：`and` / `or` / `not` 并存时，v1 默认**取其一 + 警告 + 源码位置提示**
  （Obsidian 容忍度未核实，严格拒绝可能打不开真实文件）；是否改严格拒绝列为 §6 未决。

### 3.6 公式依赖与跨笔记失效图

解析 `formula.*` 引用 → 拓扑排序 → 循环明确报错不进入求值 → 单公式错误只影响该列/该格。
rollup 把依赖图从「公式 → 公式」扩成「公式 → 文件引用」：

- `A` 行公式读 `B` 的 frontmatter，`B` 改变要失效 `A`，失效图**跨笔记**；
- 除公式环外还要检测 `A → B → A` 的 `properties` / `asFile()` 引用环；
- 依赖图是 §3.8 按行脏标记与缓存设计的输入，不是「补个函数」。

### 3.7 写回：两个目标

| | 目标 1：`.base` 文件本体 | 目标 2：单元格 → 目标笔记 frontmatter |
|---|---|---|
| 改什么 | **仅视图级字段**：`sort` / `filters`（列序按官方 `order` 字段；完整配置编辑不做） | 被查询那篇笔记的某个属性 |
| 谁触发 | 用户点表头排序 / 增删筛选条件 | 用户点表格单元格编辑 |
| 丢失风险 | `.base` 自身的注释/引号/锚点 | **目标笔记** frontmatter 的注释/引号 |
| v1 是否必须 | **是（仅视图级）**：2026-11-23 用户裁定持久化，跟 Obsidian 体验一致（§6.3-B） | **是**：Bases 的核心交互 |

**目标 1 定稿（2026-11-23 修订，覆盖原「只读」裁决）**：视图级最小编辑（表头排序 / 筛选增删）
必须写回 `.base`，因此需要**目标字段最小文本区间替换**：只改 `views[i].sort` / `views[i].filters`
对应区间，其余字节（注释/引号/锚点/重复键/未知字段/空行）逐字节保留；**完整配置可视化编辑
仍不做**，`formulas` / `properties` / `views` 结构等长尾继续源码模式手改。
写回并发与 round-trip 复用目标 2 的**正文快照（逐字节）**乐观校验与「重新解析值类型不变」门禁；
写回失败只报告、不整段重写。列宽等**无官方 `.base` 字段**的调整不持久化（进 §3.10 差异清单）。

**目标 2 定稿**：只写目标笔记 frontmatter，采用**文本区间替换**；验收对**被编辑的那篇笔记**
做文本 diff —— 除目标值区间外逐字节一致、注释数量与内容不变、引号风格/空行/未知字段不变、
新增键追加在 mapping 末尾。四个前置场景必须一起设计：

| 场景 | v1 规则 |
|---|---|
| **并发** | body 是协同文本，「读文本 → 算区间 → 替换」之间远端合并会让偏移漂移。用 `body_seq` **乐观校验**，失败则重算区间后重试（CRDT 锚定区间列为备选），定义重试上限与冲突提示 |
| **无 frontmatter / 非法 / flow-style** | **收窄**：仅「块式 mapping 且能唯一定位目标键」允许编辑；`--- {a: 1} ---`、解析失败、无 frontmatter 一律该格**只读 + 提示**；自动插入 frontmatter 段不进 v1 |
| **可编辑列白名单** | 只有**目标笔记 frontmatter 直连属性**可编辑；`file.*`、`formula.*`、合并后的 `file.tags`、rollup 结果一律只读（「写哪」有歧义） |
| **round-trip** | 编辑后重新解析，**值类型必须不变**；日期 / 列表 / 布尔 / 多行串的 YAML 形态逐条进测试轨道② |

### 3.8 求值上下文、注入与重算

- 上下文 = 全量 `NoteRecord` 的**随机访问视图**（按 path / `Link` 解析，由 `bases-query` 备好传入）
  + `Clock` + `This` + **`Rng`** + 资源预算。`[线上已核实]` `this` 三种上下文：主视图 = base 文件自身、
  嵌入 = 宿主文件、侧栏 = 活动文件；`random()` 每次加载视图刷新、切换视图也变，必须注入才能写可复现 fixture。
- **rollup 刷新语义由本应用定义**：`[线上已核实]` 官方标注 `file.backlinks` 与 `file.properties`
  "Does not automatically refresh results when the vault is changed"，Formulas 页也写「只编辑被链接笔记时
  可能要重开 base 才更新」。v1 定为：行所属笔记变更 → 立即失效该行；被链接笔记变更 →
  按 §3.6 依赖图失效引用它的行；`file.backlinks` 在大库性能重，单独给预算与提示。
  是否复刻 Obsidian「仅重开才刷新」列为 §6 未决。
- **事件与重算**：storage 变更事件**合并 / 去抖**，按**行脏标记**重算，明确「哪些事件让哪些行、
  哪些列失效」，否则打字触发重算风暴。
- **资源预算**：YAML 深度 / AST 深度 / 列表长度 / 求值规模，外加**正则时间与回溯预算**
  （Regexp 已在规范内）与**跨笔记 lookup 防环**。资源上限解决「不挂死」，**不等于性能**。

### 3.9 视图与配置写回 UX

`[线上已核实]` Views 布局：table 1.9、cards 1.9、list 1.10、**Kanban 1.14（核心视图）**、
map 1.10（需 Maps 插件）；syntax 页 `groupOrder` 的官方示例本身就是 `type: kanban`。
因此「未知 type 给空态」会被高频触发。

- 未知 / 未实现 type **保留配置、不崩**；**kanban 已裁定用 table 等价渲染**（按 `groupBy`
  分组呈现，不做看板拖拽），但**排在 M3 最后实现**（§6.3-A）。
- **视图调整持久化（2026-11-23 用户裁定，§6.3-B）**：表头排序（`sort`）与筛选增删（`filters`）
  写回 `.base` 视图字段，与 Obsidian 体验一致；列宽等**无官方 `.base` 字段**的调整不持久化
  （进 §3.10 差异清单），列序按官方 `order` 字段持久化。写回走 §3.7 目标 1 的
  **目标字段最小文本区间替换**，不整段重写 YAML。
- 非目标措辞明确为 `![[File.base]]`、`![[File.base#View]]` 与 language 为 `base` 的 code block。

### 3.10 v1 范围与已知差异

**纳入**：读 `.base` 与 table/cards/list；filters（含并存宽松，§6.3-C）；formulas + 循环/引用环检测；
postfix AST + thunk；rollup；补齐值类型；properties/displayName；summaries；
groupBy/groupOrder/order/sort/limit；**视图级写回（表头排序 / 筛选增删，§6.3-B）**；
**kanban table 等价渲染（§6.3-A，M3 最后实现）**；
`this`；单元格区间替换（含四前置场景）；行源排除与物化规则；未知项错误降级；资源上限与预算；
Clock/This/Rng 注入；事件去抖与按行脏标记；导入/导出 + 源码模式；`doc_kind`；发布门禁级性能 smoke。

**不做**：`.base` **完整**配置可视化编辑/格式化（仅视图级最小写回）；map / 插件视图、看板拖拽；跨库/远程库；
Dataview 内联字段；锚点/别名编辑；文件 watcher；嵌入 base；非块式 frontmatter 的自动插入修复；
属性类型注册表（`types.json`）导入。

**已知差异清单（发布必须附）**：`file.ctime/mtime/size` 为库内文档时间/正文字节；`.base` 行源排除；
`.base` 正文进全文索引；属性类型注册表导致的类型推断差异（`pages: "123"` 在 Obsidian 按注册表是
number，本应用推断为 string，排序/比较/汇总结果静默不同）；`file.backlinks` / rollup 刷新语义；
**列宽等无官方字段的视图调整不持久化**；**kanban 以 table 等价渲染（非看板）**；
**filters `and`/`or`/`not` 并存时按 `and → or → not` 取第一个并警告**；
flow-style frontmatter 只读；map / 插件视图缺失。
**不能宣称「规范覆盖仅剩 map」** —— Kanban 已是核心视图。

### 3.11 规范基线机制

M0 现场核实版本与发布日期 → 写入 `spec/SPEC_LOCK.md` + 本地存档 `spec/snapshot/`
（`obsidian-help` commit 只作增强，不是依赖；存档前查 license 兼容性）。
函数表 / 类型表以**应用内探针**逐条签字，未核实标 `UNVERIFIED` 并走错误态。
v1 **只承诺锁定快照**；后续 drift 复查产生的新差异进差异清单，不悄悄改承诺。

## 4. 后果

**正面**：core 零 IO 使语义层可纯函数测试；**视图级写回限定在 `sort` / `filters` 的最小文本区间替换**，
YAML 格式保留的风险面被收窄到「定位 + 替换两个视图字段」，完整配置写回仍不做；
postfix 链 + thunk 在动工前对齐真实规范，避免 M0 探针即返工；写回拆两个目标后风险与测试各自独立。

**代价与风险**：rollup 让求值上下文、缓存与失效图从「逐行独立」变成「跨笔记图」，是本 ADR 最重的复杂度；
`.base` 行源排除是与 Obsidian 的**永久行为差异**；属性类型注册表差异会让排序/汇总静默不一致；
未知函数与 `UNVERIFIED` 项在真实社区 `.base` 上会产生较多错误态，需要差异清单兜底；
**视图级写回重新引入 YAML 区间定位、并发漂移与 round-trip 风险**（原 C2 已把该风险归零，
2026-11-23 用户裁定重新纳入，范围限定为 `views[i].sort` / `views[i].filters`）。

**不可逆点**：`.base` 作为库内文档与 `doc_kind` 判定一旦写入用户数据，改回「文件真源」需要迁移；
单元格写回直接改用户 frontmatter 文本，视图级写回直接改 `.base` 正文，区间算错都会丢内容。

**回滚**：v1 实现前可退回「视图调整仅会话级、单元格只读」；已有用户数据后只能靠区间替换 + 字节 diff +
`body_seq` 乐观校验兜底，不能靠整段重写修复。

## 5. 评审结论并入（2026-11-22）

> 原始评审记录与代码快照按 `AGENTS.md` §3.1 **未落库**；「必须修」清单与收口条件已完整并入本节，
> **本 ADR 是唯一权威依据**（体例同 [ADR 0006](0006-sync-v1.md) §28 / §31 / §35）。
> 评审总评「骨架与裁决站得住，但 §3.3/§3.4 引擎草案与真实规范有实质缺口」——
> 本 ADR 保留骨架，重写引擎部分。

### 5.1 P0 阻断项与处置

| P0 | 问题 | 处置 | 落点 |
|---|---|---|---|
| 1 | AST 撑不起真实公式（方法链、调用结果上的链、延迟求值参数） | 改 postfix 链 + `Arg::Thunk` + 作用域环境；`Regex` 词法消歧；M0 探针追加 3 条例式 | §3.4 / §7 |
| 2 | rollup 是官方主打功能，草案只字未提 | rollup 进 v1；补 `file.properties` / `file.file`；`Value` 补 Object 与渲染值；定义自己的刷新语义 | §3.3 / §3.6 / §3.8 |
| 3 | 行源没排除 `.base` + YAML 物化污染 | 行源排除 + 不参与链接/标签物化；作为主动差异公开 | §3.2 / §3.10 |
| 4 | 单元格写回缺并发 / 无 frontmatter / 白名单 | `body_seq` 乐观校验；块式 mapping 收窄；可编辑白名单；round-trip 值类型不变 | §3.7 / §7 轨道⑥ |
| 5 | 属性类型注册表缺失 | 列入已知差异；轨道④覆盖 `types.json` 案例；是否随导入读取待决 | §3.10 / §6 |

同时吸收：kanban 已是核心视图（§3.9）、配置写回 UX 后果（§3.9；2026-11-23 由 §6.3-B 改为视图级写回）、顶层裸列表与互斥宽松（§3.5）、
函数表以应用为准（§3.4）、Rng 注入 / 正则预算 / lookup 防环（§3.8）、事件去抖与按行脏标记（§3.8）、
性能 smoke 发布门禁（§7）、`UVERIFIED` → `UNVERIFIED` 拼写修正与 `发布前` / `延后` 措辞对齐。

### 5.2 线上核实：纠正评审两处断言

2026-11-22 抓取 `obsidian.md/help/{bases/syntax, bases/functions, formulas, bases/views, properties, tags}`
及官方论坛核实，以下两处**不采纳评审原文**：

1. **「Obsidian 里 `.base` 不出现在查询结果」不成立**。syntax 页写
   "By default a base includes every file in the vault"，官方论坛有「希望默认隐藏 `.base` 自身」
   的 feature request，说明它**会**作为行出现。因此 §3.2 的排除是**主动差异**，不是对齐。
2. **`file.basename` 未在官方 File properties 表列出**（该表为 `backlinks / ctime / embeds / ext /
   file / folder / links / mtime / name / path / properties / size / tags`）。
   把它与 `file.properties` / `file.file` 并列为官方属性属实误 → `[UNVERIFIED]`，M0 应用内探针。
   **2026-11-23 M2 解冻批次不含此项**，`file.basename` 仍保持 FROZEN 错误态（见 §6.2）。

另确认：`values.mean().round(3)` 在 syntax 示例、Functions 页 List type 无 `mean()`（文档自相矛盾，
2026-11-23 由用户裁定采纳示例解冻，见 §3.5 / §6.2）；
`types.json` 官方 help 未载路径、社区实测确认为 `{"types":{"pages":"number",...}}` 全库映射
（按 Text 存的数字不能在 Base 里求和/平均）—— 风险成立，路径待核。
**参考链接修正**：Formulas 的真实地址是 `https://obsidian.md/help/formulas`（草案写成
`/help/bases/formulas`，抓取为空）。

### 5.3 事实分级与 UNVERIFIED 口径

`[线上已核实]` = 2026-11-22 官方文档确认，可直接用于设计；`[UNVERIFIED]` = 文档未载明、
自相矛盾或需应用内确认。两者**都不替代 M0 现场签字**。
仍待应用内探针：候选锚点的发布日期与该版 changelog、`not` 非常规形态、顶层裸列表语义、
`and` / `or` / `not` 并存时应用的容忍度、`.BASE` 大小写、code block 内 `[[x]]` / `#tag` 是否计入、
对象字面量形态、`reduce` 的 `acc` 规则、各渲染值的相等性/排序语义、snapshot 的 license 兼容性。

## 6. 未决事项（M0 前拍板，不构成本 ADR 结论）

1. M0 现场核实版本号/发布日期/快照，写入 `spec/SPEC_LOCK.md` 与 `spec/snapshot/`；查 license。
2. `obsidian-help` 是否能拿到 commit（拿不到不阻塞）。
3. `file.tags/links/embeds/backlinks/properties` 是否全部进 v1；若砍，同步改承诺与差异清单。
4. ~~`.base` 源码模式切换的 UI 入口与错误态文案。~~
   **已决 2026-11-23（§6.3-D）**：默认 Table 视图 + 顶部工具条（视图切换 / 「编辑源码」/
   筛选 chips）；解析失败或含锚点 → 源码视图 + 顶部错误条（消息 + 字节区间），不丢内容；
   kanban **暂不实现**（用户裁定：等 bases 其它功能都做完再开发），显示空态、保留配置。
5. `UNVERIFIED` 清单的冻结方式与责任人。
6. rollup 刷新语义：按依赖图即时失效，还是复刻 Obsidian「仅重开才刷新」。
7. ~~kanban 是否用 table 等价渲染（配置本质是 `groupBy` + `groupOrder`）。~~
   **已决 2026-11-23（§6.3-A）**：table 等价渲染，**排在 M3 最后实现**。
8. ~~配置只读 UX：表头排序 / 列宽列序是会话级临时态，还是禁用并提示。~~
   **已决 2026-11-23（§6.3-B）**：视图调整**持久化写回** `.base`（表头排序 / 筛选增删），
   跟 Obsidian 体验一致；列宽等无官方字段的调整不持久化。
9. ~~`and` / `or` / `not` 并存：宽松 + 警告（当前默认）还是严格拒绝。~~
   **已决 2026-11-23（§6.3-C）**：**选 A 宽松**，按 `and` → `or` → `not` 顺序取第一个，
   其余忽略 + 警告 + 源码位置提示。
10. 属性类型注册表：是否随导入读取 `types.json`，类型推断差异是否单列 v1.1 跟进。
11. `.base` 正文是否纳入全文索引 / 图谱（filter 文本污染搜索）。
12. 性能 smoke 的 N 值与「打字期间不全表重算」的判定方式。
13. M0 签字分层：先签名称 / 签名 / 返回类型 + P0 边界，长尾边界在引擎实现阶段补。

**范围调整原则**：任何缩范围动作必须**同步修改 §3.10「纳入」与「已知差异清单」**，
不能既承诺又不补，也不能把未做项藏进别的阶段；缩范围只由依赖与验收结果驱动，不由时间驱动。

### 6.1 用户逐项裁定（2026-11-23，M1 动工前）

以下四项由用户拍板，**均与本文既有默认口径一致，不构成承诺变更、不缩范围**：
U-02 / U-05 冻结项不受影响，仍按 §5.3 与 `spec/SPEC_LOCK.md` §6 保持 UNVERIFIED 错误态。

| §6 项 | 裁定 | 与本文口径的关系 | 对 M1 的约束 |
|---|---|---|---|
| A · frontmatter 缓存形态（§3.7） | 存**原始文本 + 字节 span**，typed 解析推迟 M2 | 契合 §3.7「文本区间替换 + round-trip 值类型不变」 | M1 新缓存只存 raw 值与区间，不建类型化列 |
| B · §6-3 `file.*` 范围 | `tags/links/embeds/backlinks/properties` **全进 v1** | 同 §3.10 已纳入范围 | M1 建齐五字段物化与语义表；backlinks 按 §3.8 给预算 |
| C · §6-6 rollup 刷新 | **按依赖图即时失效** | 同 §3.8 v1 定义 | M1 数据层预留跨笔记依赖边与失效接口（不实现重算） |
| D · §6-11 `.base` 正文全文索引 | **保持纳入**，差异清单保留 | 同 §3.2 现状 | M1 物化规则不改全文索引行为 |

`types.json`（§6-10）按本文默认 v1 不读取、列已知差异；kanban 渲染（§6-7）、
配置只读 UX（§6-8）、并存宽严（§6-9）**已于 2026-11-23 由 §6.3 裁定**（不在本次 M1 裁定内）。

### 6.2 UNVERIFIED 解冻裁定（2026-11-23 07:58，M2 动工前）

用户以产品负责人身份逐项裁定以下五项**解冻**，覆盖 00:16「矛盾即冻结」裁定中涉及这五项的部分；
**U-02 `file.basename` 不在本次解冻清单，仍保持 FROZEN**（§5.2）。本裁定属规范取舍，语义按 §3.5 执行，
已同步 `spec/SPEC_LOCK.md` §6 冻结表状态、§2.1/§2.6 签字行与探针证据索引。

| 项 | 解冻依据（用户裁定） | 落库语义（§3.5） |
|---|---|---|
| U-01 `values.mean()` | 采纳 syntax 页示例，尽管 Functions 页 List 组无此项 | `mean(): number`，算术平均；空/非数值错误态 |
| U-05 `reduce` acc | Functions 页有完整签名与可跑示例 | 依官方签名，acc 累加器/value 当前元素/初值第二参数 |
| U-06 `if()` 短路 | 用户拍板惰性 | 只求值选中分支 |
| U-09 `/` 词法消歧 | 解冻 ADR §3.4 已有启发式 | 按前 token 位置消歧 + fuzz 收敛 |
| U-11 嵌套 thunk 遮蔽 | 用户拍板内层遮蔽 | 词法作用域惯例 |

**仍冻结**：U-02（file.basename）、U-03（渲染值比较）、U-04（对象字面量）、U-07/08（filters 形态/并存）、
U-10（types.json）、U-12（About 页）。U-05 解冻不等于 U-11 之外其它边界自动解冻。
> 2026-11-23 15:35 追加：**U-08 的「并存」部分已由 §6.3-C 解冻**（宽松 + 顺序），
> U-08 的 `not` 非常规形态仍按错误态；U-07 顶层裸列表仍冻结。

### 6.3 用户逐项裁定（2026-11-23 15:35，M3 动工前）

用户以产品负责人身份对 §6 三项拍板。**A/B 两项改变本文既有口径（B 直接覆盖原 C2「配置只读」裁决），
C 项沿用既有默认**；按「范围调整原则」，§3.1 / §3.7 / §3.9 / §3.10 / §4 / §7 已同步改写，
`spec/SPEC_LOCK.md` §4/§5/§6 对应签字行同步更新。

| §6 项 | 裁定 | 落库语义 | 影响面 |
|---|---|---|---|
| A · §6-7 kanban | **table 等价渲染**（按 `groupBy` 分组呈现），**排在 M3 最后实现** | 保留配置、不崩、可读；不做看板列/卡片拖拽 | §3.9 / §3.10 差异清单；M3 范围 |
| B · §6-8 配置只读 UX | **视图调整要保存，跟 Obsidian 体验一致** | 表头排序（`sort`）与筛选增删（`filters`）**写回** `.base` 视图字段；采用目标字段最小文本区间替换（其余字节逐字节保留）；列宽等无官方字段不持久化，列序按 `order` | **覆盖原 C2**；§3.1-5 / §3.7 目标 1 / §3.9 / §3.10 / §4 / §7 轨道③⑥ |
| C · §6-9 filters 并存 | **选 A（宽松）**，按 `and` → `or` → `not` 顺序取第一个 | 其余键忽略 + 警告 + 源码位置提示；进差异清单；不静默按 and 合并 | §3.5 落地；`spec/SPEC_LOCK.md` U-08 状态转已决 |

**B 项的技术边界（不因写回而扩大）**：

1. 写回目标是**当前活动视图**的 `views[i].sort` / `views[i].filters`；无 `views` 时的全局字段
   写回位置由 M3 核对官方 schema 后定（不在本次裁定内）。
2. 写回走**文档正文编辑**（A2 库内文档 + 现有 EditRequest/undo 路径），不是独立文件写入器；
   一次视图调整 = 一个撤销组。
3. 并发：比较**写回计划所基于的正文快照**与当前正文（逐字节）；不同则重载而不是覆盖，
   round-trip 门禁 = 写回后重新解析，视图字段值类型不变、其余 YAML 逐字节一致。
   **不用 `durable_head_seq`**：它是异步 flush 水位，写回成功后立即读取仍是旧值，会把下一次
   修改误判成「文档已变化」而丢弃（2026-11-24 修复）。内容相同正是「字节区间仍有效」的充要条件。
4. **完整配置可视化编辑仍不做**：`formulas` / `properties` / `views` 结构等长尾继续源码模式手改。

**C 项的实现口径**：`and` / `or` / `not` 并存时按固定顺序 `and` → `or` → `not` 取第一个存在的键，
其余键忽略并产生警告（带源码 span）；顶层裸列表（U-07）仍按 §3.5 走错误态/明确警告，不静默按 and。

**未在本次裁定内**：`types.json`（§6-10，v1 不读取）、性能 smoke 的 N 值（§6-12）、
`.base` 源码模式 UI 入口与文案（§6-4，M3 设计时定）、U-02/U-03/U-04/U-07/U-10/U-12 冻结项。

## 7. 验收门与测试轨道

| 轨道 | 内容 | 门禁 |
|---|---|---|
| ① 规范一致性 | M0 快照逐条 fixture；lexer/parser fuzz + proptest | CI |
| ② 目标笔记 frontmatter 字节 diff | 除目标值区间外字节一致；编辑后 re-parse 值类型不变（日期/列表/布尔/多行串） | CI |
| ③ `.base` 源码模式 + 互操作 | **视图调整写回只改目标字段区间（其余逐字节一致）**；只读打开不重写；源码保存逐字节保留；导入 → 导出字节 round-trip | CI |
| ④ Obsidian 差分抽样 | 20–30 个真实社区 `.base`（含 kanban、rollup、类型注册表案例）；验收 = 行集合 / 顺序 / 单元格值等价（扣除已知差异），不比像素 | 发布门禁，不做 CI |
| ⑤ 资源上限 | 畸形 YAML、超深 AST、超长列表、正则回溯预算、lookup 引用环 | CI |
| ⑥ 单元格编辑 × 远端合并并发 | `body_seq` 乐观校验失败后重算区间、不写错位置；白名单外列只读；**视图写回同门禁（并发漂移 + 重算重试）** | CI |
| ⑦ 性能 smoke | 1 万笔记 × 20 公式列 < N 秒（N 由 §6 未决 12 拍板）；打字期间不触发全表重算 | 发布门禁 |

验收：任意合法 `.base` 打开不崩能渲染；解析失败进源码视图不丢内容；单格失败不炸整表；
§3.4 官方例式全部能 `parse → 求值 → 打印`；rollup 结果与被链接笔记 frontmatter 一致且按依赖图失效；
`.base` 自身不出现在任何视图行集合；单元格编辑后目标笔记除目标值区间外字节一致、白名单外只读；
**视图调整写回后 `.base` 除目标字段区间外逐字节一致、重新解析视图字段值类型不变**；
只读打开不重写、源码保存不格式化；循环公式/引用环明确报错；`UNVERIFIED` 返回错误态；
`file.*` 差异清单完整；资源上限触发返回错误态不挂死。

## 8. 实施阶段（仅编号，不含工期）

| 阶段 | 交付 | 前置 / 门禁 |
|---|---|---|
| M0 规范锁定 | 现场核实版本 + 本地存档 + 函数/类型/视图逐条签字 + fixture + 表达式探针 | 无 |
| M1 数据层 | frontmatter 缓存、tags 合并、links/embeds 物化、`file.*` 语义表、Object/File 表示 | M0 的类型与函数签字 |
| M2 表达式引擎 | 词法 / postfix AST / thunk 求值 + 类型系统 + 注入 + rollup 上下文 + 依赖图与资源上限 | M0 + M1（可随机访问的 `NoteRecord` 视图） |
| M3 table | summaries、groupOrder、order/sort/groupBy/limit、视图降级、**视图级写回（sort/filters，§6.3-B）**、**kanban table 等价渲染（§6.3-A，最后实现）** | M2 |
| M4 cards/list + 视图/配置 UI | **已完成（2026-11-24，并二次对齐 Obsidian）**：cards/list、表头吸顶、分组折叠、列宽；视图下拉（搜索/布局图标/＋添加 4 种布局）；配置视图（名称/布局/行高/默认/复制/删除）；**右键列头**在鼠标位置弹出浮动菜单（隐藏列/汇总…/排序 A→Z/Z→A/清除排序/编辑属性…；ⓘ 仅视觉提示），汇总按列配置；看板新建先显示「添加列」空态、选分组属性后出列；筛选面板支持递归条件组（ALL/ANY/NOT）；普通笔记支持 `![[X.base]]` / fenced ```base 的**完整交互嵌入**（同一 BaseView：视图切换、排序、筛选、分组、属性、视图配置、行点击打开、新建），工具条右侧 `</>` 切回 Markdown 源码；工具栏启用态高亮；**不做单元格编辑**（§6.3-E） | M3 |
| M5 互操作 + 验收 | **`.base` 导出（2026-11-24）与导入（2026-11-25：拖入侧栏、逐字节落库、导入→导出同字节、同名追加不覆盖）已完成**；真实社区 `.base` 差分待做 | M1–M4 |
| M6 打磨 | 用户文档、已知差异清单、打包 | M1–M5 门禁全过 |

**M0 阶段产出**：`spec/SPEC_LOCK.md` + `spec/snapshot/`；函数表逐条签字（以应用内探针为准）；
类型系统确认；filters 组合矩阵（含裸列表与并存行为）；每个 `views[].type` 一条 fixture（含 kanban
与未知类型降级）；最小 `parse → 求值 → 打印` 探针跑通
`note.x == "y" && file.hasTag("a")`、`(price / age).toFixed(2)`、
`list(project)[0].asFile().properties.status`、
`tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)`、`values.mean().round(3)`。
探针是 M0 唯一需要写代码的产出；M0 不进入实现阶段。

## 9. 一句话

**`.base` 是库内文档、行数据查物化、core 零 IO、配置仅视图级写回、单元格只写目标笔记**——
其中「配置只读」于 2026-11-23 由用户裁定收窄为「仅视图级最小写回（`sort` / `filters`）」，
完整配置可视化编辑仍不做（§6.3-B）；引擎必须按「方法链 + 延迟求值 + 跨笔记 rollup」的真实规范来设计，
并且所有未核实的规范行为一律以 `UNVERIFIED` 错误态收口，不猜。

## 10. 实施记录（2026-11-23）

> 设计与签字仍以本 ADR 与 `spec/SPEC_LOCK.md` 为准；本节只记录**实现事实**、本次收口取舍与
> 已知限制，不重新做决策。完整模块地图与限制表见
> [`docs/notes/bases-m2.md`](../notes/bases-m2.md)。

| 阶段 | 状态 | 落点 |
|---|---|---|
| M0 规范锁定 | **已完成** | `spec/SPEC_LOCK.md` + `spec/snapshot/` + `spec/probe/` + `spec/fixtures/{expressions,views,filters}` |
| M1 数据层 | **已完成** | `crates/storage` Bases 物化（schema v5：frontmatter 原文+span、tags、links/embeds、依赖边、`bases_seq` 守卫、`.base` 门控） |
| M2 表达式引擎 | **已完成** | `crates/bases-core`（零 IO 语义层）+ `crates/bases-query`（只读查询层） |
| M3 引擎层（M3a–M3d） | **已完成** | `crates/bases-query::{config,filters,table,writeback}`（`.base` 配置 + span、filters、table 查询模型、视图写回计划） |
| M3e | **已完成（真机已验证：表格可见，2026-11-23 用户确认）** | `crates/app/src/bases/{model,view}.rs` + `AppShell` 接线（Obsidian 风格工具条 / 结构化筛选器 / 写回 / 源码切换 / 错误态）；71 lib + 20 headless 测试 |
| M3f | **已完成（2026-11-24，用户裁定覆盖原「后置」）** | kanban 按 `groupBy` 分列显示卡片，拖动卡片改目标笔记 frontmatter 分组属性（`note.*`/裸属性；`file.*`/`formula.*` 只读） |
| M4 | **已完成（2026-11-24）** | 视图下拉 + 配置视图面板 + 列头菜单/按列汇总（对齐 Obsidian 操作顺序）；M5 导入/导出已完成，真实社区 `.base` 差分待做；M6 未做 |

**M2 交付对照 §8**：词法（`/` 消歧）、postfix AST + `Arg::Thunk`、thunk 求值与作用域、17 变体
类型系统与类型规则、生成/消费两侧注入（`Clock` / `Rng` / `ThisRef` / `NoteLookup`）、
rollup（`asFile` / `file.properties` / `file.tags|links|embeds|backlinks`）、依赖图
（失效传播 / 环检测 / 公式列拓扑序）、资源上限与预算全部落地；求解顺序与写回不在 M2。

**本次收口新增/修正（均为实现层，不改 §3 承诺）**：

1. **公式列拓扑序与引用环**（§3.6）：`formula_references` 提取 `formula.*`，`formula_order`
   给出依赖在前顺序、有环返回闭合序列 `DependencyCycle`（不进入求值）；`consumers_to_edges`
   把列级消费者压成笔记级边，复用 `detect_cycles` 检出 A→B→A 的 `properties`/`asFile()` 环。
2. **注入装配**（§3.4-1 / §3.8）：`bases-query::bindings` 提供 `this_note`（主视图/嵌入/侧栏
   三上下文）与 `row_bindings`（`note` / `file` / `this` / `formula`）；缺 `this` 时不伪造绑定，
   求值落 `UnknownIdent` 错误态。
3. **函数边界修正**：`string/list.slice` 原先 `end < start` 会 panic，现按官方
   「follow JavaScript behavior」口径截断/返回空；`repeat` 不再静默截断（超 1 MiB 报
   `ResourceLimit(StringLen)`）；`split` 缺分隔符、`list()` 缺元素、`toFixed`/`round` 非法位数、
   `number()` 非有限数、`date()` 尾部垃圾一律错误态；`link(path)` 改为按签名构造链接（不要求
   目标已存在）；`title()` 不再折叠原有空白。
4. **测试轨道**：轨道①补 parser fuzz/proptest（任意源码不 panic、AST 深度、结构化生成、
   parse→eval 不 panic）；新增 `m2_acceptance` 端到端（M1 raw → `NotesView` → 注入 → 求值，
   rollup 值 = frontmatter、公式按拓扑序逐列求值、环先报错）。

**验证**（本机 Linux，`cargo 1.99.1`）：

```bash
cargo fmt --all
cargo clippy -p menghunote-bases-core -p menghunote-bases-query --all-targets -- -D warnings
cargo test  -p menghunote-bases-core -p menghunote-bases-query   # 137 passed / 0 failed
```

**已知限制（发布前并入 §3.10 差异清单，本次不改承诺）**：`date.format` 仅 Moment 子集
（`YYYY/MM/DD/HH/mm/ss/SSS`，未知 token 原样保留）；正则无 backref/lookaround（RE2）；
`replace` 捕获组仅 `$1..$9`；`toFixed` 舍入模型与 JS 末位可能不同；`icon()` 不校验 Lucide
名称；`file.ctime/mtime` 因 M1 未物化文档时间返回 `Null`；混合类型排序/比较保守错误态。
`types.json`（§6-10）仍不读取。

**M3 动工前裁定（2026-11-23 15:35，§6.3）对实施的影响**（**未开工**，仅登记范围）：

1. **kanban**：M3 视图渲染增加「`type: kanban` → 按 `groupBy` 分组的 table 等价渲染」分支，
   **排在 M3 最后实现**；不做看板列/卡片拖拽，差异清单注明「kanban 以表格呈现」。
2. **视图调整写回**：M3 增加「表头排序 / 筛选增删 → 写回 `.base` 视图字段」，
   采用目标字段最小文本区间替换 + 正文快照（逐字节）乐观校验 + 写回后 re-parse 门禁；
   完整配置可视化编辑仍不做。该项**覆盖原 C2「配置只读」裁决**，§3.1-5 / §3.7 目标 1 /
   §3.9 / §3.10 / §4 / §7 轨道③⑥ 已同步改写。
3. **filters 并存**：M3 filters 求值器按 `and` → `or` → `not` 顺序取第一个存在的键，
   其余忽略 + 警告 + 源码位置提示；顶层裸列表（U-07）仍走错误态/明确警告。

M2 代码（`crates/bases-core` / `crates/bases-query`）**不受本次裁定影响**，无返工；
`docs/notes/bases-m2.md` §6「未做」清单中的 M3 项按上述口径执行。

### 6.3-D `.base` 视图入口（2026-11-23，用户接受提案）

- **默认 Table 视图**：打开 `.base` 文档时渲染表格（列头 / 行 / 分组 / 汇总行），
  顶部工具条含：视图切换 tabs（`views[].name` 或 `type`）、当前排序指示、筛选 chips、
  「编辑源码」；
- **源码模式**：普通编辑器 + 顶部「表格视图」返回；源码保存逐字节保留原 YAML
  （只读打开不重写；写回只走 §6.3-B 的目标字段最小替换）；
- **错误态**：配置解析失败 / 含 YAML 锚点别名 → **源码视图 + 顶部错误条**
  （消息 + 字节区间定位），不丢内容、不静默按空配置渲染；
- **写回交互**：表头点击排序（`ASC → DESC → 无` 循环）、筛选 chips 增删 →
  `writeback::plan_view_change` → 一次 `EditRequest`（一个撤销组）+
  正文快照乐观校验（当前 source 与写回计划快照逐字节相同才写）；校验失败提示「文档已变化」
  并重载，不覆盖他人修改；
- **kanban（2026-11-24 用户裁定覆盖原「后置」）**：按 `groupBy` 分列显示卡片，
  可拖动卡片到另一列改目标笔记 frontmatter 分组属性（`note.*`/裸属性；`file.*`/`formula.*` 只读）；
- **工具条参考 Obsidian Bases 表格界面**（2026-11-23 用户截图）：视图选择器 + 结果计数 +
  「排序 / 分组 / 筛选 / 属性 / 搜索 / 新建」动作行；表头 `ⓘ` + 列名 + 排序箭头；底部汇总行；
- **侧栏「＋ 数据库」快捷创建**（2026-11-23 用户追加）：新建 `.base` 文档并直接以表格视图打开，
  默认配置 = 一个 table 视图 + `file.name` 列；标题去重后缀拼在 `.base` **之前**
  （`未命名.base` / `未命名 2.base`），保证 `doc_kind` 仍判定为 Base；
- **筛选器结构化构建**（2026-11-23 用户追加）：组合器（满足所有/任一/均不成立）+
  条件行「属性选择器（带搜索，文件属性 / 笔记属性 / 公式分组）→ 操作符 → 值」+
  「＋ 添加筛选器」；不手写条件；现有手写条件可解析时转成条件行，不可解析时保持只读
  chips + 「编辑源码」提示（不丢内容）；属性/操作符列表有界可滚动；值字段按属性提供
  值选择器（标题/路径/文件夹/扩展名/标签/链接目标 + 手动输入兜底）；
- **写回范围**：排序（`sort`）、筛选（`filters`）、列顺序（`order`）持久化；**分组（`groupBy`）
  v1 只读**（写回 API 未覆盖 `groupBy`，面板提示「编辑源码」）；**搜索是客户端临时过滤**
  （不持久化）；「新建」走现有笔记创建路径；
- 列宽不持久化；完整配置可视化编辑（`formulas` / `properties` / `views` 结构）仍不做。

### 6.3-E 只读呈现边界（2026-11-24，用户裁定）

- `.base` 的 **table / cards / list 是只读呈现**：**不做**单元格编辑、行内新增、
  行删除/复制；原 M4 计划里的「可编辑白名单 / 单元格并发 / frontmatter 文本 diff」移出范围。
- **kanban 例外（2026-11-24 用户追加）**：按 `groupBy` 分列显示卡片，**可拖动卡片到另一列
  改变分组**；写回目标笔记 frontmatter 的 `groupBy` 属性（`note.*` 或裸属性）。
  `file.*` / `formula.*` / 表达式分组不支持拖动（不移动文件、不改公式），卡片仍可点击打开。
- **行点击 = 打开对应笔记**（已有）；**「＋新建」= 走现有笔记创建路径**（已有），
  不在 base 内直接建行。
- 与 Obsidian Bases 对齐的重点转为：**视图管理**（新建/重命名/复制/删除）、
  **视图配置**（`groupBy` / 汇总 / `limit`）、导入导出。
- **已完成（2026-11-24）**：cards/list 真实只读布局、表头吸顶、分组折叠/展开、
  列头 `ⓘ` 菜单（升/降序、清除排序、重置列宽、隐藏列）、列宽拖拽、表头拖拽换列。
- M4 范围相应改为「cards/list 呈现 + 视图/配置 UI（只读单元格）」；kanban 拖拽单独在 M3f 交付。
- 写回仍只覆盖 `sort` / `filters` / `order`；`groupBy` 等配置写回需要扩展 `ViewChange`
  时另行裁定（视图增删改涉及 `views` 数组结构，风险更高）。

**M3 引擎层交付（2026-11-23）**：`bases-query` 新增四个模块，完整记录见
[`docs/notes/bases-m3.md`](../notes/bases-m3.md)：

1. **`config`（M3a）**：`.base` YAML → `BaseConfig`/`BaseView`/`FilterNode`，每个视图字段带
   半开字节区间（`ViewFieldSpans`，含整段区间与列号），供 §6.3-B 最小写回；U-07 错误态、
   U-08 并存按 §6.3-C 收窄 + 警告；资源上限（YAML 深度 64 / 列表 1000 / 字符串 64 KiB）。
   依赖 `marked-yaml 0.8`（span 保留型、纯 Rust）；**锚点/别名不支持**（源码视图 + 错误提示）。
2. **`filters`（M3b）**：`and`/`or`/`not` 短路求值、全局+视图 AND、空列表空真值、
   `Value::Error` → 带 span 的 `FilterEvalError`（不静默当 false）。
3. **`table`（M3c）**：列 → 行源（`doc_kind` 排除 `.base`）→ 公式拓扑 → filters → 单元格 →
   多键排序 → limit → groupBy/groupOrder → summaries；map/未知 type 空态降级；kanban 与
   table 同路径（§6.3-A）；单格/单行错误隔离；裸属性名（官方 `(price / age)`）与 `this`
   绑定（由调用方解析）。
4. **`writeback`（M3d）**：`sort`/`filters`/`order` 的**目标字段最小文本区间替换** +
   `apply_edit` + `verify_round_trip`（re-parse 语义相等 + 区间外逐字节一致 + 视图数量不变）；
   flow-style 视图等无法安全替换的形态明确报错。

**验证**：`cargo test -p menghunote-bases-core -p menghunote-bases-query` = **219 passed**
（core 47+31+5+5；query lib 126 + 集成 5）；fmt/clippy 干净。

**M3e 交付（2026-11-23，2026-11-24 真机确认表格可见 + 筛选器）**：`crates/app/src/bases/{model,view}.rs` +
`AppShell` 接线（Obsidian 风格工具条：视图选择器 / 结果计数 / 排序 / 分组 / 筛选 / 属性 /
搜索 / 新建；表头 `ⓘ` + 列名 + 排序箭头；分组段 + 汇总行；错误条 / 空态；源码模式与
EditorView 共享会话；写回 `sort`/`filters`/`order` + **正文快照**乐观校验）。筛选器为
结构化构建器（组合器 + 属性/操作符/值选择器 + 有界滚动列表）。测试：app `bases` lib
**71 passed**（model 20 + view 51）、`headless_bases` **20 passed**、i18n 16 passed；
workspace 3077 passed；fmt/clippy 干净。**M3f（kanban）已实现（2026-11-24，分组 + 拖拽改分组）**。
