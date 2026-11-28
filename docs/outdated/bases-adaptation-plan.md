# Bases 适配方案（2026-11-21 裁决 / 2026-11-22 评审后修订，草案）

> **已归档（2026-11-22，结论已转入 [ADR 0027](../adr/0027-bases-adaptation.md)）**：
> 本文是提案阶段草案，移入 `docs/outdated/` 保留追溯，**不作为当前状态依据**；
> Bases v1 的决策以 ADR 0027 为唯一权威依据。归档说明见 [`docs/outdated/README.md`](README.md)。
> 下方正文保留归档时原样，其中的「转 ADR 时…」等表述均为当时的计划，不再执行。

> 状态：**草案，已归档**（结论见 ADR 0027）。当前仓库没有 Bases 代码。
>
> **本文不含工期**：下文的 M0–M6 只是**阶段编号与依赖顺序**，不附带周数、工时、
> 人力假设、缓冲或时间门禁。范围调整只看「承诺了什么、验收过不过」，不看还剩多久。
> M0 转 ADR 时，§3.10 的核实结论与 §8 的待决项一并并入 ADR。
>
> **规范锚点不在本文拍死**：候选 Obsidian **1.15.1**（2026-11-12 发布）为
> 2026-11-21 现场查询结果；M0 第一条必须从应用 About 页 / 官方 release notes 现场核实
> 并写入 `spec/SPEC_LOCK.md`，不沿用任何一方给的日期。优先做**本地存档**，
> `obsidian-help` commit 只作为增强、不是依赖。
>
> **事实分级**：`[线上已核实]` = 2026-11-22 抓取 `obsidian.md/help` 官方文档确认
> （逐条见 §3.10）；`[UNVERIFIED]` = 文档未载明、文档自相矛盾或需应用内确认。
> 两者**都不替代 M0 的现场签字**；函数表以应用内探针为准，文档只作参考。

参考：
- [Bases syntax](https://obsidian.md/help/bases/syntax)
- [Functions](https://obsidian.md/help/bases/functions)
- [Formulas](https://obsidian.md/help/formulas)
- [Views](https://obsidian.md/help/bases/views)
- [Properties](https://obsidian.md/help/properties)
- [Tags](https://obsidian.md/help/tags)

---

## 1. 结论摘要

| 项 | 决策 |
|---|---|
| `.base` 本体 | **一篇普通文档**，body = YAML 文本；随库同步、版本、搜索 |
| Bases 行数据 | 查现有 `notes` / `tree` / `links` / `tags` / frontmatter 物化；**不扫文件系统、不引入 `notify`** |
| `.base` 配置写回 | **v1 不做可视化编辑**；打开默认渲染，切源码模式手改 YAML，走普通文档保存 |
| 单元格写回 | 只写**目标笔记的 frontmatter**，用目标笔记的文本区间替换 |
| 外部互操作 | 显式**导入/导出 `.base`**；当前导出固定 `.md`，必须新增规则 |
| 规范基线 | M0 现场核实 + 本地存档；候选 Obsidian 1.15.1 |
| **表达式模型** | **postfix 链**（`Member` / `Index` / `Method` 作用于任意 `Expr`）+ **thunk 参数**；不是「自由函数 + 属性路径」（§3.4） |
| **rollup** | **进 v1**：`asFile()` 跨行读目标笔记 frontmatter；求值上下文与失效规则见 §3.8 |
| **行源** | 默认排除 `doc_kind == Base`，且 `.base` 正文不参与链接/标签物化；**这是与 Obsidian 的主动差异**（§3.1、§3.10） |
| 非目标 | 文件 watcher、跨库、map / 插件视图、看板拖拽、Dataview 内联字段、`.base` 配置可视化编辑、锚点/别名编辑 |

核心边界：

1. `.base` 不是第二套文件真源；它是库内文档。
2. 行数据来自 storage 物化表，不另建 `bases-index`。
3. Obsidian 直接打开的前提是磁盘存在 `.base` 文件；本应用通过导入/导出提供，不做实时文件监听。
4. UI 不解析表达式；core 只接受「`.base` 文本 + 一组 `NoteRecord`」。
5. **`.base` 不写回配置，单元格只写目标笔记**；两件事的测试和风险分开。
6. 求值上下文允许**跨行随机访问**调用方提供的 `NoteRecord`，但 core 仍不碰文件系统（§3.8）。

---

## 2. 架构

```text
┌──────────────────────────────────────────┐
│ bases-ui      gpui-kit 0.10.0            │
│ BaseView / TableView / CardsView / List  │
│ CellRenderer / CellEditor / 跳转          │
├──────────────────────────────────────────┤
│ bases-query   只读查询层                  │
│ notes/tree/links/tags/frontmatter 物化    │
│ storage 变更事件驱动；不扫盘              │
├──────────────────────────────────────────┤
│ bases-core    ★ 零 UI/零 IO              │
│ .base 语义模型 / 词法 / 语法 / AST / 求值 │
│ 类型系统 / 函数表 / 依赖图 / 资源上限      │
└──────────────────────────────────────────┘
```

三条不可破规则：

1. `bases-core` 不 `use` UI、文件系统、Vault；输入是「`.base` 文本 + 一组 `NoteRecord` + 注入的求值上下文」。
2. UI 只消费求值结果，不解析表达式。
3. 单格求值失败 → 该格错误态，不冒泡成整表崩溃。

对规则 1 的澄清：rollup 让求值不再是「逐行独立」。`asFile()` 需要把 `Link` 解析到**另一行/另一篇笔记**的
`NoteRecord` 并读它的 frontmatter，所以求值上下文要提供按 path / link 的**随机访问视图**，由
`bases-query` 备好后传入；core 只访问这份内存集合，不自己去查库（§3.8）。

---

## 3. 文档与数据模型

### 3.1 `.base` 文档类型契约

**唯一判定入口**（纯函数、无 IO，数据层/UI 都调用它，UI 不得自行猜）：

```rust
enum DocKind { Base, Note }

fn doc_kind(title: &str) -> DocKind {
    if title.ends_with(".base") { DocKind::Base } else { DocKind::Note }
}
```

v1 只认小写 `.base`；`.base.md` 是普通笔记，不做隐式转换（避免导出成 Obsidian 不认的后缀）。
`ends_with` 大小写敏感，因此 `.BASE` / `.Base` 不识别 → `[UNVERIFIED]`：Obsidian 是否接受大写后缀，
M0 应用内探针确认；若接受，列入已知差异。`file.name` / `ext` / 库内虚拟路径的推导规则
（`Books.base` → `ext=base`；普通笔记 `ext=md`；路径是否补 `.md`）写进 §3.2 语义表。

| 场景 | 规则 |
|---|---|
| 打开 | `DocKind::Base` → `bases-ui`；YAML 解析失败 → **源码视图 + 错误提示**，不丢内容 |
| 视图 ⇄ 源码 | 双向切换；源码保存走普通文档保存 |
| 重命名去掉 `.base` | 提示一次「将失去 Base 视图」，不阻止 |
| 重命名加上 `.base` | 直接识别为 Base，无需迁移 |
| 搜索 / 图谱 / 反向链接 | 与普通笔记一致，YAML 当正文纳入全文索引；**与行源排除是两件事**，见下方与已知差异 |
| `[[Books.base]]` | 按标题正常解析，无特判 |
| 导出 | 后缀 `.base` 时保留 `.base`，内容写 body YAML；不拼 `.md` |
| 导入 | 文件选择/拖入 `.base` → 新建标题为该文件名的文档；重名生成 `Books (2).base`，不覆盖 |
| 同步/版本 | 与普通文档完全相同 |

**行源排除与物化污染（v1 硬规则）**

- `.base` 在 `notes` 表里，若不过滤，一个无 filters 的 base 会把**其他 `.base` 查成行**。
  v1 默认 `doc_kind == Base` **不进入行源**。
- `.base` 的 YAML 正文若进链接/标签物化，`filters` 字符串里的 `[[x]]` / `#tag` 会产出**幻影链接与幻影标签**，
  反向链接、图谱、全文搜索会被 filter 文本污染。v1 明确：`.base` 正文**不参与**
  `file.links` / `file.embeds` / `file.tags` / 反向链接的物化。
- **这不是「与 Obsidian 对齐」**：官方 syntax 页写 "By default a base includes every file in the vault"，
  官方论坛也有「隐藏 `.base` 自身」的 feature request，说明 Obsidian **会**把 `.base` 显示成行。
  本应用的排除是**主动的产品决策**，必须写进已知差异清单（§4）。
- `.base` 正文仍纳入全文索引（原裁决保留），但「filter 文本会被搜到」是已知差异；
  是否连全文索引一起排除，列为 §8 待决项。

### 3.2 行数据来源（不新建索引）

| Bases 属性 | 来源 | 现状/缺口 |
|---|---|---|
| `file.name` / `path` / `folder` / `ext` | `tree` + `notes`/标题推导 | 可复用；路径是库内虚拟路径；补 §3.1 的大小写与 ext 推导规则 |
| frontmatter 属性 | `notes.body_md` 正文 | **无结构化物化**；需解析缓存 |
| **`file.properties`** | frontmatter 全量映射 | **需补**：`Object` 类型，rollup 落点；官方标注「不自动刷新」 |
| **`file.file`** | 当前文件的 `File` 对象 | **需补**：官方注明「only usable in specific functions」 |
| `file.basename` | — | `[UNVERIFIED]`：官方 File properties 表**未列出**此项，M0 应用内探针确认后再决定进不进语义表 |
| 结构标签 | `note_tags`/`tags`（结构 CRDT） | 可复用 |
| 正文 `#tag` / frontmatter tags | 无 | **需扫描并与结构标签合并**；含嵌套标签（§3.10） |
| `file.links` | `links`（当前仅 `kind='wiki'`） | **需补 Markdown 链接 / frontmatter 链接**；官方明确含 frontmatter |
| `file.embeds` | 无物化 | **需补**（parser 已有 image/drawing） |
| `file.backlinks` | `links` 反向查询 | 仅 wiki；扩展 kind 后复用；官方标注「性能重 + 不自动刷新」 |
| `file.ctime/mtime` | `notes.created_at/updated_at` | **库内文档时间，不是文件系统时间**；列入已知差异 |
| `file.size` | body 字节数 | **正文字节，不是磁盘文件大小**；列入已知差异 |

**数据层补齐清单**（交付物 / 依赖）：

| 交付物 | 依赖 |
|---|---|
| frontmatter 解析 + 按 `body_seq` 失效的缓存 | 无 |
| inline `#tag` 扫描、frontmatter tags、与结构标签合并 | frontmatter 缓存 |
| Markdown links / embeds / backlinks kind 物化 | `links` 现有 schema |
| `file.*` 语义表 + 单测 | 以上三项 |
| `file.properties` / `file.file` 的 `Object` / `File` 表示 | 语义表 + §3.3 值类型 |

若 v1 不做这些，则从承诺中删除 `file.tags/links/embeds/backlinks/properties` 并列入「已知差异」；
**不能既承诺又不补**。

### 3.3 值类型（M0 逐条签字）

```rust
enum Value {
    Null, Bool(bool), Number(f64), Str(String),
    Date(DateOnly), DateTime(DateTime<FixedOffset>), Duration(DurationValue),
    List(Vec<Value>),
    Object(BTreeMap<String, Value>),          // obj["k"] / obj.k / file.properties
    Link(LinkRef), File(FileRef), Url(UrlRef),
    Regex(RegexValue),                        // /abc/g，词法需消歧「/」是除号还是正则
    Html(HtmlValue), Image(ImageRef), Icon(IconRef), // 渲染值
    Unknown,
}
```

- `[线上已核实]` Functions 页按 `Any / Date / String / Number / List / Link / URL / File / Object /
  Regular expression` 分组；`duration()`、`html()`、`image()`、`icon()` 分别返回 `duration` /
  `html` / `image` / `icon` 值；syntax 页 Types 另立 Dates and durations / Objects and lists /
  Files and links / URLs 节。
- `Object` 是 `obj["k"]`、`obj.k`、`file.properties` 与 `file.properties.isEmpty()` 的前提；
  原 `Value` 规划了 `obj["k"]` 却没有 `Object` 变体，本轮补上。
- `Html` / `Image` / `Icon` 是**渲染值**，cards 封面依赖 `image()`；它们参与 `==` / 比较 / 排序
  时的规则 `[UNVERIFIED]`，M0 探针确认，未确认前按 `Unknown` 错误态处理。
- `Regex` 需要词法支持 `/.../flags`；目前只确认 `g` flag（`replace` / `split` / `matches` 接受
  `Regexp`）。

M0 逐条核对（已核实的从清单移除，只留未决项）：

- `Duration` 的精确形态、日期加减与隐式 coercion（已知 `date + "1M"`、`now() + "1 day"`、
  两日期相减得 duration、duration 乘标量必须在左侧）；
- `not:` 是否只能列表、顶层裸列表如何解释（§3.5）；
- `Unknown` 在 `&&` / `||` / `!` / 比较中的真值；
- `file.basename` 是否存在、属性类型注册表（§3.10）、`.BASE` 大小写；
- 各渲染值的相等性/排序语义；`reduce` 的 `acc` 初值与绑定顺序。

### 3.4 表达式 AST（本轮重写）

**先给结论：真实 Bases 是「方法链 + 延迟求值 + 跨笔记 rollup」的语言，不是「自由函数 + 固定属性路径」。**
`[线上已核实]` 的官方例式：

| 例式 | 来源 |
|---|---|
| `ppu: "(price / age).toFixed(2)"` | syntax Example / Formulas |
| `formatted_price: 'if(price, price.toFixed(2) + " dollars")'` | syntax Example |
| `customAverage: 'values.mean().round(3)'` | syntax Summaries |
| `project.asFile().properties.status` | Formulas → Use properties from linked notes |
| `list(project)[0].asFile().properties.status` | 同上 |
| `tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)` | 同上 |
| `tasks.filter(value.asFile().properties.status != "Done").length` | 同上 |
| `file.backlinks.map(value.asFile().properties.hours).reduce(acc + value, 0)` | 同上 |
| `(123).toString()`、`(-5).abs()`、`(3.14159).toFixed(2)`、`now().date().format(...)` | Functions |
| `"a:b:c:d".replace(/:/g, "-")`、`/abc/.matches("abcde")` | Functions |

原草案的 `Call(FuncName, Vec<Expr>)` + `Prop(PropPath)` 表示不了：任意表达式上的方法调用、
调用结果上的成员/索引/方法链、以及按元素延迟求值且带隐式绑定的参数。
**M0 探针 `file.hasTag("a")` 本身就是方法调用**，旧模型第一阶段就会撞墙。

```rust
enum Expr {
    Lit(Lit),                              // 含 Regex 字面量
    Ident(ScopedName),                     // note.x / file.name / formula.y / this.z
                                           // 以及 thunk 内的 value / index / acc / values
    List(Vec<Expr>),
    Object(Vec<(String, Expr)>),           // [UNVERIFIED] 对象字面量形态
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, String),             // 任意 Expr 上的 .name（字段或属性）
    Index(Box<Expr>, Box<Expr>),           // 任意 Expr 上的 [expr]，含 note["price"]
    Method(Box<Expr>, String, Vec<Arg>),   // 任意 Expr 上的 .name(args)
    Call(FuncName, Vec<Arg>),              // 全局函数 if()/file()/list()/image()/...
}

enum Arg {
    Eager(Box<Expr>),                      // 调用前求值
    Thunk(Box<Expr>),                      // 带隐式绑定、按元素/按累加器延迟求值
}
```

要点：

1. `Member` / `Index` / `Method` 的接收者是**任意 `Expr`**，链可以任意长；`PropPath` 不再作为
   独立节点，属性前缀只是 `Ident` 的名字空间。方法调用按**接收值的运行时类型**分派
   （Functions 页按类型分组，并写明 "Bases functions follow JavaScript behavior"）。
2. `filter` / `map` / `reduce` 的参数走 `Arg::Thunk`。`[线上已核实]`
   `list.filter(value: Boolean): list` 的说明是 "`value` is the value of an item in the list.
   `index` is the index of the current value."；`list.map(value: Any): list` 同形。
   求值器提供**作用域环境**，thunk 每次在子环境里求值，而不是先算出一个值再传进去。
   `[UNVERIFIED]`：`reduce` 的 `acc` 初值/绑定顺序、嵌套 thunk 的遮蔽规则、`if()` 是否短路。
3. 自定义 summary 里的 `values` 是**绑定名**，绑定为「结果集中该列全部值组成的 List」
   （syntax 页原文："In summary formulas, the `values` key word is a list containing all of the
   values for that property across every note in the result set."）；`values.filter(...)` /
   `values.mean()` 走同一套方法链，其中 `filter` 的参数仍按元素延迟求值。
4. 词法：`/` 既作除号又作正则定界符，需按**前一个 token 是否处于「表达式起始可接受位置」**
   消歧；正则体内部不做表达式解析。
5. **函数表以应用为准**：`values.mean().round(3)` 出现在 syntax 页示例，但 Functions 页
   `List type` 未列 `mean()` `[线上已核实]` —— 官方文档自相矛盾。M0 必须在应用内逐条探针
   （名称、参数、返回类型、边界行为），未核实一律 `UNVERIFIED` → 该格错误态，不猜。

### 3.5 filters

- `[线上已核实]` 全局 `filters` 与 view `filters` "will be concatenated with an `AND`"。
- `[线上已核实]` `filters` 允许「单条 string」或「递归 filter object」两种形态；
  object "may contain one of `and`, `or`, or `not`"，其值是异构列表；示例里 `not` 的值均为列表。
- **顶层裸列表**：官方只载明 string | object 两形态，「列表默认按 and」是超出文档的假设
  → `[UNVERIFIED]`，M0 探针；确认前**不要静默按 and 处理**，进错误态或明确警告。
- **互斥处理改为宽松**：`and|or|not` 同时出现时，方向与文档一致，但 Obsidian 的实际容忍度
  未核实。若它「取其一」，严格拒绝会打不开真实文件 → v1 默认**取其一 + 警告 + 源码位置提示**；
  是否改为严格拒绝列为 §8 待决项。
- `[线上已核实]` `not` 语义 = "None of the following are true"（Views → Conjunctions）。

### 3.6 公式依赖与失效图

1. 解析 `formula.*` 引用；
2. 拓扑排序；
3. 循环 → 明确错误，不进入求值；
4. 每个公式的错误只影响该列/该格，不炸整表。

rollup 把依赖图从「公式 → 公式」扩成「公式 → 文件引用」：

- `A` 行公式读 `B` 的 frontmatter，`B` 改变要失效 `A` 的结果，因此失效图**跨笔记**；
- 除公式环外还要检测 `A → B → A` 的 `properties` / `asFile()` 引用环；
- 依赖图是 §3.8「按行脏标记」与缓存设计的输入，不是「补个函数」。

### 3.7 写回拆成两个目标（关键修正）

| | 目标 1：`.base` 文件本体 | 目标 2：单元格 → 目标笔记 frontmatter |
|---|---|---|
| 改什么 | `filters`/`sort`/`order`/`groupBy`/`formulas`/`properties` | 被查询那篇笔记的某个属性 |
| 谁触发 | 用户改 Base 配置 | 用户点表格单元格编辑 |
| 丢失风险 | `.base` 自身的注释/引号/锚点 | **目标笔记** frontmatter 的注释/引号 |
| v1 是否必须 | **否**：默认只读渲染，切源码模式手改 | **是**：Bases 的核心交互 |

**目标 1 定稿**：v1 不做 `.base` 配置的可视化编辑。打开默认渲染视图，可切源码模式
手改 YAML，保存走普通文档保存。因此：

- `.base` 文件只需**读**，不需要格式保留写回；
- 锚点/别名/重复键问题降级为「源码编辑器里用户自理」；
- **不需要实现 `.base` 的格式保留写回**。

**目标 2 定稿**：单元格编辑只写目标笔记的 frontmatter，采用**目标笔记文本区间替换**
（方案 b）。不能用属性面板整段重写；验收对**被编辑的那篇笔记**做文本 diff：

- 除目标值区间外逐字节一致；
- 注释数量与内容不变；
- 引号风格、空行、未知字段不变；
- 新增键追加在 mapping 末尾。

方案 a（整段重写）只允许作为已知差异；方案 c（只读）是缩范围备选，不推荐。

**目标 2 的四个前置场景**（必须一起设计，否则「区间替换」不成立）：

| 场景 | v1 规则 |
|---|---|
| **并发** | body 是协同文本，「读文本 → 算区间 → 替换」之间远端合并会让偏移漂移。用 `body_seq` **乐观校验**，失败则重算区间后重试（CRDT 锚定区间列为备选）；定义重试上限与冲突提示。测试轨道⑥覆盖 |
| **无 frontmatter / 非法 / flow-style** | v1 **收窄**：仅「块式 mapping 且能唯一定位目标键」允许编辑；`--- {a: 1} ---`、解析失败、无 frontmatter 一律该格**只读 + 提示**。自动插入 frontmatter 段不进 v1 |
| **可编辑列白名单** | 只有**目标笔记 frontmatter 直连属性**可编辑；`file.*`、`formula.*`、合并后的 `file.tags`、rollup 结果一律只读（合并 tags / rollup 存在「写哪」的歧义） |
| **round-trip** | 编辑后重新解析，**值类型必须不变**；日期 / 列表 / 布尔 / 多行串的 YAML 形态逐条进测试轨道② |

### 3.8 求值上下文、注入与重算

求值上下文不再是「单行 + Clock + This」，而是：

- **全量 `NoteRecord` 的随机访问视图**（按 path / `Link` 解析），由 `bases-query` 备好传入；
- `Clock`、`This`（主视图 = base 文件自身；嵌入 = 宿主文件；侧栏 = 活动文件，`[线上已核实]`）、
  **`Rng`**：`random()` 每次加载视图刷新、切换视图也变 `[线上已核实]`，必须注入才能写可复现 fixture；
- **资源预算**：YAML 深度 / AST 深度 / 列表长度 / 求值规模，外加**正则时间与回溯预算**
  （Regexp 已在规范内）与**跨笔记 lookup 防环**。

**rollup 的刷新语义由本应用自己定义**：`[线上已核实]` 官方 File properties 表标注
`file.backlinks` 与 `file.properties` "Does not automatically refresh results when the vault is changed"，
Formulas 页也写 "If you only edit a linked note, lookups and rollups in the base may not update until
you reopen the base."。v1 定为：

- 行所属笔记变更 → 立即失效该行；
- 被链接笔记变更 → 按 §3.6 依赖图失效**引用它的行**；
- `file.backlinks` 在大库性能重 `[线上已核实]`，单独给预算与提示；
- 是否复刻 Obsidian 的「仅重开才刷新」列为 §8 待决项。

**事件与重算**：storage 变更事件要**合并 / 去抖**，并按**行脏标记**重算（明确「哪些事件让哪些
行、哪些列失效」），否则打字期间会触发重算风暴。资源上限解决的是「不挂死」，不等于性能；
发布门禁级 smoke 单列在 §7 / §9。

### 3.9 视图降级与配置只读的 UX 后果

`[线上已核实]`（Views → Layout）：table 1.9、cards 1.9、list 1.10、**Kanban 1.14（核心视图）**、
map 1.10（需 Maps 插件）。syntax 页 `groupOrder` 的官方示例本身就是 `type: kanban`。
因此原「map / kanban 都是非目标、未知 type 给空态」会被高频触发。

- **建议（待拍板，§8）**：kanban 配置本质是 `groupBy` + `groupOrder`，用 **table 渲染同一数据集**
  并按分组展示，复用 table 渲染器，体验明显好于空态；同类第三方实现也采用
  「显示提示 + 回退到 table」的做法。未拍板前维持「未知 type 保留配置、不崩」。
- **配置只读的 UX 后果（待拍板，§8）**：Views 页工具栏有 Sort / Group / Filter / Properties，
  用户第一反应就是点表头排序、拖列宽/列序。v1 不写回配置，必须在
  **会话级临时态**（只在当前会话生效）与**禁用并提示**之间定一个；「视图调整不持久化」
  写进已知差异清单。
- **非目标措辞**：嵌入 base 明确为 `![[File.base]]`、`![[File.base#View]]` 与
  language 为 `base` 的 code block，不用含糊的「嵌入 base」。

### 3.10 线上预检结论（不替代 M0）

2026-11-22 抓取 `obsidian.md/help` 的核实结果。下列标 `[线上已核实]` 的项可直接用于设计，
但**函数/类型的最终签字仍以 M0 应用内探针为准**。

| 项 | 结论 |
|---|---|
| Duration / File / URL 独立类型；Object / Regular expression 类型分组 | 是 `[线上已核实]` |
| `html()` / `image()` / `icon()` 的返回值类型 | 是 `[线上已核实]` |
| `%`、`list[i]`、`obj["k"]` / `obj.k`、括号表达式上的方法调用 | 均存在 `[线上已核实]` |
| rollup：`asFile()` / `project.asFile().properties.status` / `file.backlinks` | 官方文档有整节 `[线上已核实]` |
| `filter` / `map` / `reduce` 的隐式 `value` / `index` / `acc` 绑定 | 是 `[线上已核实]` |
| filters 两形态、`and` / `or` / `not` 互斥方向、global+view 按 AND | 是 `[线上已核实]` |
| Link 相等性（同文件；未解析时 link text 相同）、`author == this` 跨类型相等 | 逐字一致 `[线上已核实]` |
| `this` 三种上下文（主视图 / 嵌入 / 侧栏） | 逐字一致 `[线上已核实]` |
| 嵌套标签 `file.hasTag("a")` 命中 `#a` 与 `#a/b` | Tags 页明载 `[线上已核实]` |
| `file.links` 含 frontmatter 链接；`file.backlinks` / `file.properties` 不自动刷新 | `[线上已核实]` |
| `random()` 视图加载时刷新；duration 乘标量须在左侧；`/:/g` 正则 | `[线上已核实]` |
| Kanban 1.14 核心 / list 1.10 / map 需 Maps 插件 | `[线上已核实]` |
| `values.mean().round(3)` | **文档自相矛盾**：syntax 示例有，Functions 页 List type 无 → 应用内探针 `[UNVERIFIED]` |

**与预检不一致、需纠正的三处**：

1. **「Obsidian 里 `.base` 不出现在查询结果」不成立**。syntax 页写 "By default a base includes
   every file in the vault"，官方论坛有「希望默认隐藏 `.base` 自身」的 feature request，
   说明它**会**作为行出现。本应用 §3.1 的排除是**主动差异**，不是对齐，必须进已知差异清单。
2. **`file.basename` 未在官方 File properties 表列出**（该表为 `backlinks / ctime / embeds / ext /
   file / folder / links / mtime / name / path / properties / size / tags`）。把它与
   `file.properties` / `file.file` 并列为官方属性属实误 → `[UNVERIFIED]`，M0 应用内探针。
3. **属性类型注册表**：官方 Properties 页只说「属性有 type，type 决定能存什么值」，**未载明
   `.obsidian/types.json` 路径**；社区实测确认该文件为 `{"types":{"pages":"number",...}}` 的
   全库映射，且「按 Text 存的数字不能在 Base 里求和/平均」。风险成立 → 列入已知差异，
   是否随导入读取列为 §8 待决项。

**仍为 `[UNVERIFIED]`、必须在应用内探针的项**：候选锚点 1.15.1 的发布日期与该版 changelog
（不沿用任何转述）、`not` 的非常规形态、顶层裸列表的语义、`and|or|not` 并存时 Obsidian 的
容忍度、`.BASE` 大小写、code block 内 `[[x]]` / `#tag` 是否计入、对象字面量形态、
`reduce` 的 `acc` 规则、各渲染值的相等性/排序语义、`spec/snapshot/` 的 license 兼容性。

---

## 4. v1 范围

### 纳入

- 读 `.base`、渲染 table/cards/list
- filters（global + view，AND 合并，`and/or/not`，宽松互斥 + 警告）
- formulas + 依赖排序 + 循环/引用环检测
- **postfix 链 AST + thunk 求值 + 正则词法消歧 + 作用域环境**
- **rollup**：`asFile()` 跨笔记读 frontmatter；`file.properties` / `file.file` 语义
- **值类型补齐**：`Object` / `Regex` / `Html` / `Image` / `Icon`
- properties / displayName
- views：未知 / 未实现 type 保留配置、不崩（kanban 的 table 等价降级见 §8 待决）
- `summaries`（全局 + view + 默认聚合，`values` 绑定）
- `groupBy` + `groupOrder` + `order` + `sort` + `limit`
- 值类型与函数表按 M0 **应用内探针**快照，未核实项走错误态
- `this` 主视图上下文
- 单元格编辑 → **目标笔记 frontmatter 区间替换**，含并发校验、块式 mapping 收窄、可编辑白名单、round-trip
- **行源排除 `.base` + 物化污染规则**
- 未知函数/单元格错误降级
- 资源上限（YAML 深度、AST 深度、列表长度、求值规模、**正则预算**、**lookup 防环**）
- **Clock / This / Rng 注入**、storage 事件合并去抖、按行脏标记重算
- `.base` 导入/导出 + 源码模式
- 文档类型契约（`doc_kind`）
- **发布门禁级性能 smoke**（§7）

### 不做

- `.base` 配置的可视化编辑/格式化
- map / 插件视图、看板拖拽交互（kanban 等价降级待决）
- 跨库 / 远程库
- Dataview 内联字段 `key:: value`
- 锚点/别名编辑
- 文件系统 watcher
- 嵌入 base（`![[File.base]]`、`![[File.base#View]]`、`base` code block）
- 自动插入 / 修复非块式 frontmatter
- 属性类型注册表（`types.json`）导入（待决，§8）

发布必须附**已知差异清单**，至少包含：`file.ctime/mtime/size` 的库内语义、`.base` 行源排除、
`.base` 正文进全文索引、属性类型注册表导致的类型推断差异、`file.backlinks`/rollup 刷新语义、
视图调整不持久化、flow-style frontmatter 只读、`map`/插件视图缺失。
**不能宣称「规范覆盖仅剩 map」** —— Kanban 已是核心视图。

---

## 5. 导入/导出与文档契约

当前 `crates/app/src/export.rs` 固定导出 `<标题>.md`；标题 `Books.base` 会变成
`Books.base.md`，Obsidian 不会识别为 Base。

v1 必须做：

1. **导出**：`doc_kind(title) == Base` 时，文件名保留 `.base`，内容写 body YAML；不追加 `.md`。
2. **导入**：文件选择/拖入 `.base` → 创建标题为 `*.base` 的文档，body 写原文件文本。
3. **不做**文件系统 watcher；`.base` 的实时外部编辑不在 v1。
4. 导入重名生成 `Books (2).base`，不覆盖；大小写按现有导出登记规则处理。
5. `spec/snapshot/` 存档 obsidian-help 前先查 license 兼容性（§8 未决项）。

---

## 6. 实施阶段与依赖（仅编号，不含工期）

| 阶段 | 交付 | 前置 / 门禁 |
|---|---|---|
| M0 规范锁定 | 现场核实版本 + 本地存档 + 函数/类型/视图逐条签字 + fixture + 表达式探针 | 无；产出见 §10 |
| M1 数据层 | frontmatter 缓存、tags 合并、links/embeds 物化、`file.*` 语义表、`Object`/`File` 表示 | M0 的类型与函数签字 |
| M2 表达式引擎 | 词法/postfix AST/thunk 求值 + 类型系统 + 注入 + rollup 上下文 + 依赖图与资源上限 | M0 + M1（可随机访问的 `NoteRecord` 视图） |
| M3 table | summaries、groupOrder、order/sort/groupBy/limit、视图降级 | M2 |
| M4 cards/list + 单元格编辑 | 含并发校验、块式 mapping 收窄、可编辑白名单、目标笔记文本 diff | M3 |
| M5 互操作 + 验收 | `.base` 导入/导出、文档类型契约、字节 round-trip、真实社区 `.base` 差分 | M1–M4 |
| M6 打磨 | 用户文档、已知差异清单、打包 | M1–M5 的门禁全过 |

**范围调整原则**：任何缩范围动作都必须**同步修改 §4「纳入」与「已知差异清单」**，
不能既承诺又不补，也不能把未做项藏进别的阶段。缩范围只由依赖与验收结果驱动，不由时间驱动。

---

## 7. 测试轨道

| 轨道 | 内容 | 门禁 |
|---|---|---|
| ① 规范一致性 | M0 快照逐条 fixture；**lexer/parser fuzz + proptest**（Rust 生态成本低、收益高） | CI |
| ② 目标笔记 frontmatter 字节 diff | 除目标值区间外字节一致；**编辑后 re-parse 值类型不变**（日期/列表/布尔/多行串） | CI |
| ③ `.base` 源码模式 + 互操作 | 只读打开不重写；源码保存逐字节保留；**导入 → 导出字节 round-trip** | CI |
| ④ Obsidian 差分抽样 | **20–30 个真实社区 `.base`**（含 kanban、rollup、类型注册表案例）；验收 = **行集合 / 顺序 / 单元格值等价**（扣除已知差异），**不比像素** | 发布门禁，不做 CI |
| ⑤ 资源上限 | 畸形 YAML、超深 AST、超长列表、**正则回溯预算**、**lookup 引用环** | CI |
| ⑥ **单元格编辑 × 远端合并并发** | `body_seq` 乐观校验失败后重算区间、不写错位置；白名单外列只读 | CI |
| ⑦ **性能 smoke** | 1 万笔记 × 20 公式列 < N 秒（N 由 §8 拍板）；打字期间不触发全表重算 | 发布门禁 |

验收：

- 任意合法 `.base` 打开不崩，能渲染；
- 解析失败进源码视图，不丢内容；
- 单格失败不炸整表；
- **§3.4 的官方例式全部能 `parse → 求值 → 打印`**；
- **rollup 结果与被链接笔记 frontmatter 一致；被链接笔记变更后按依赖图失效**；
- **`.base` 自身不出现在任何视图的行集合里**；
- 单元格编辑后，目标笔记除目标值区间外字节一致；白名单外的列只读；
- `.base` 在视图模式下不被重写；源码保存不格式化；
- 循环公式 / 引用环明确报错；
- `UNVERIFIED` 函数返回错误态，不猜值；
- `file.*` 已知差异清单完整；
- 资源上限触发时返回错误态，不挂死。

---

## 8. 已决事项 / 未决事项

### 已决

1. `.base` 作为文档；行数据查 storage；不建文件索引、不用 notify。
2. `.base` 配置：v1 只读渲染 + 源码模式，不做可视化写回。
3. 单元格写回：只写目标笔记 frontmatter，用目标笔记文本区间替换（方案 b）。
4. **不设工期承诺**；M0–M6 仅作阶段编号与依赖顺序（§6）。
5. 导出/导入 `.base` 是 v1 范围，不是默认成立。
6. v1 必须包含 `summaries`、`groupOrder`、global/view filters AND、未知 view 保留、全文件类型、`this`。
7. 资源上限进 v1；**性能 smoke 列为发布门禁**（§7 轨道⑦），与 §9 措辞一致。
8. 文档类型：标题后缀 `.base`，唯一 `doc_kind` 入口；不引入 note kind DDL。
9. frontmatter 物化：v1 用按 `body_seq` 失效的内存缓存，不新增表/DDL。
10. `file.ctime/mtime/size` 定义为库内文档时间/正文字节，写进已知差异。
11. `.base` 导入：文件选择 + 拖入；重名不覆盖。
12. **表达式 AST 改为 postfix 链 + thunk 参数**；`Value` 补 `Object` / `Regex` / `Html` / `Image` / `Icon`。
13. **rollup 进 v1**，求值上下文支持跨行随机访问；刷新语义按 §3.8。
14. **行源排除 `.base`，其正文不参与链接/标签物化**；该行为作为已知差异公开。
15. **单元格编辑收窄**为块式 mapping + `body_seq` 乐观校验 + 可编辑白名单 + round-trip 校验。
16. Clock / This / **Rng** 注入；storage 事件合并去抖 + 按行脏标记；正则预算 + lookup 防环。
17. 函数表以**应用内探针**为准，未核实标 `UNVERIFIED` 并走错误态（因官方文档存在矛盾）。

### 未决（M0 前必须拍板）

1. M0 现场核实版本号/发布日期/文档快照，写入 `spec/SPEC_LOCK.md` 与 `spec/snapshot/`；
   存档前查 `obsidian-help` license 兼容性。
2. `obsidian-help` 是否能拿到 commit；拿不到就只依赖本地存档，不阻塞。
3. `file.tags/links/embeds/backlinks/properties` 是否全部进 v1；若砍，更新承诺与差异清单。
4. `.base` 源码模式切换的 UI 入口与错误态文案。
5. `UNVERIFIED` 函数/类型清单的冻结方式与责任人。
6. **rollup 刷新语义**：按依赖图即时失效，还是复刻 Obsidian「仅重开才刷新」。
7. **kanban 是否用 table 等价渲染**（§3.9）。
8. **配置只读的 UX**：表头排序 / 列宽列序是「会话级临时态」还是「禁用并提示」。
9. **`and|or|not` 并存**：宽松 + 警告（当前默认）还是严格拒绝。
10. **属性类型注册表**：是否随导入读取 `types.json`；类型推断差异是否单列 v1.1 跟进。
11. **`.base` 正文是否纳入全文索引 / 图谱**（filter 文本污染搜索）。
12. **性能 smoke 的 N 值**与「打字期间不全表重算」的判定方式。
13. M0 签字分层：先签名称/签名/返回类型 + P0 边界，长尾边界在引擎实现阶段补。

---

## 9. 风险

| 风险 | 影响 | 对策 |
|---|---|---|
| **表达式引擎按「自由函数 + 属性路径」设计** | 官方例式全部 parse 不了，M0 探针即撞墙 | §3.4 postfix 链 + thunk；M0 探针追加 3 条例式 |
| **rollup 跨笔记访问** | 求值上下文 / 缓存 / 失效图整体返工 | §3.6 跨笔记依赖图 + 防环；§3.8 随机访问视图与按行脏标记 |
| **`.base` 被查成行 / YAML 污染物化** | 幻影链接与标签、搜索命中 filter 文本 | §3.1 行源排除 + 不参与物化；作为已知差异公开 |
| **单元格编辑并发偏移漂移** | 写错位置、丢用户文本 | `body_seq` 乐观校验 + 重算区间；轨道⑥ |
| **属性类型推断差异** | `pages: "123"` 在 Obsidian 是 number、本应用推断为 string，排序/比较/汇总静默不同 | 已知差异清单 + 轨道④覆盖 `types.json` 案例 |
| storage 物化不完整 | 行数据缺列/属性错 | 按 §3.2 清单补齐，否则缩承诺并同步改差异清单 |
| 目标笔记 frontmatter 被整段重写 | 丢用户注释/引号 | 区间替换 + 目标笔记字节 diff |
| `.base` 配置只读 | 用户不能可视化改 filter/sort，点表头无反应 | 源码模式；§8 未决 8 定会话态或禁用；差异清单「视图调整不持久化」 |
| Obsidian 版本漂移 | 解析/求值对不上 | M0 现场核实 + 本地存档；**v1 只承诺锁定快照**；drift 复查产生的新差异进差异清单，不悄悄改承诺 |
| 未知 view / 未知函数 | 打开即崩或空表 | 保留配置 + `Unknown` + 错误态；kanban 降级待决 |
| 大库/大表性能 | 页面卡死、打字触发重算风暴 | 资源上限 + 事件合并去抖 + 按行脏标记 + 性能 smoke 发布门禁 |
| 正则回溯 / lookup 引用环 | 求值挂死 | 正则时间/回溯预算 + 防环 + 资源上限 |
| 文件 I/O 被误解为实时同步 | 用户以为 Obsidian 改动自动进来 | 文档明确「仅导入/导出」 |

---

## 10. M0 阶段产出

1. `spec/SPEC_LOCK.md`：版本、release date、snapshot date、来源、抓取时间；本地存档 `spec/snapshot/`。
2. 函数表逐条签字（名称、参数、返回类型、边界行为），**以应用内探针为准**，未核实标
   `UNVERIFIED`，不猜（官方文档已出现 `values.mean()` 矛盾，见 §3.10）。
3. 类型系统确认：`Duration`、`Object` / `Regex` / `Html` / `Image` / `Icon`、
   `file.basename` 是否存在、属性类型注册表、`.BASE` 大小写。
4. filters 组合矩阵：三种形态 + **顶层裸列表** + `and|or|not` 并存时应用的实际行为。
5. 每个 `views[].type` 一条 fixture，**含 kanban** 与至少一个未知类型降级。
6. 最小 `parse → 求值 → 打印` 探针，跑通：
   - `note.x == "y" && file.hasTag("a")`
   - `(price / age).toFixed(2)`
   - `list(project)[0].asFile().properties.status`
   - `tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)`
   - `values.mean().round(3)`
7. 签字分层：先签名称 / 签名 / 返回类型 + 边界行为中的 P0 项；长尾边界在引擎实现阶段补齐，
   不要求 M0 一次签全。

第 6 条是 M0 唯一需要写代码的产出；其余是规范与测试数据。M0 不进入实现阶段。
