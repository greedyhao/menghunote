# SPEC_LOCK — Bases 适配 M0 规范锁定（v1 基线）

> 本文件是 ADR 0027 在 M0 阶段的**签字落地**，不是新决策。权威依据仍是
> `docs/adr/0027-bases-adaptation.md`；本文件只记录现场核实结果、逐条签字状态、
> UNVERIFIED 冻结与探针证据。`docs/outdated/bases-adaptation-plan.md` 仅追溯，不作依据。

## 0. 状态与权威声明

| 项 | 值 |
|---|---|
| 阶段 | **M0 规范锁定**（ADR 0027 §8）；M0 不进入实现阶段 |
| 权威依据 | `docs/adr/0027-bases-adaptation.md`（已决，待实现） |
| 行为契约 | `AGENTS.md`，优先级高于本文件；冲突以 `AGENTS.md` 为准 |
| 核实对象版本 | Obsidian **1.15.1 Desktop (Public)** / **2026-11-12**（详见 §1，状态 `LOCKED`） |
| 文档基线 | `obsidianmd/obsidian-help` master `ced32050c0d9d1e1f8d3faa19a8ba8474d75a32d`（2026-11-19T22:38:15Z）；`en/Bases/Functions.md` 最近提交 `578f73ccb32a0eb52e955dd59e241a6c7123b755` |
| 核实方式 | 联网抓官方 help 页 + 源仓库 markdown 交叉核对；**本环境无法运行 Obsidian 应用**，应用内项一律不擅自转正 |
| 签字状态枚举 | `SIGNED`（全签）/ `P0_SIGNED`（名称+签名+返回类型+P0 边界，长尾 M2 补，**M0 默认档**）/ `UNVERIFIED`（错误态） |
| UNVERIFIED 冻结责任人 | **寇豆码（Kou，software-engineer，Task #3 执行人）**；解冻批准 = team-lead |
| 存档策略 | `spec/snapshot/` 只存筛选后关键片段 + URL + 日期；整页 HTML 与模型快照 `NOT_ARCHIVED`，见 `spec/snapshot/INDEX.md` |
| 探针边界 | M0 唯一代码产出；零依赖、独立 workspace、不进根 workspace、不是 M2 引擎起点 |

**硬约束（沿用 ADR，不重开）**：`.base` 是库内文档、行数据查物化、core 零 IO、
**配置仅视图级写回（`sort` / `filters`，ADR §6.3-B）**、单元格只写目标笔记；
凡未核实项走 `UNVERIFIED` 错误态，不猜。

## 1. 版本基线

表头：字段 | 值 | 来源/证据 | 核实方式 | 核实日期 | 核实人 | 状态(CANDIDATE/LOCKED)

| 字段 | 值 | 来源/证据 | 核实方式 | 核实日期 | 核实人 | 状态(CANDIDATE/LOCKED) |
|---|---|---|---|---|---|---|
| 产品 | Obsidian | `obsidian.md/help` 页脚与 URL | 官方 help 页现场抓取 | 2026-11-22 | 寇豆码 | LOCKED |
| 版本号 | 1.15.1 | `changelog-1.15.1.md` 原文 "Obsidian 1.15.1 Desktop (Public)" | WebFetch 官方 changelog 专页 | 2026-11-22 | 寇豆码 | LOCKED |
| 发布日期 | 2026-11-12 | 同上原文 "November 12, 2026"；总览页 URL 路径 `/2026-11-12-desktop-v1.15.1/` | WebFetch 官方 changelog 总览页 + 专页交叉核对 | 2026-11-22 | 寇豆码 | LOCKED |
| 发布渠道 | public Desktop | changelog 专页标题 "(Public)" | WebFetch | 2026-11-22 | 寇豆码 | LOCKED |
| 同版 catalyst | 1.15.1 / 2026-11-03 | `release-notes-1.15.1.md` 总览页条目 | WebFetch | 2026-11-22 | 寇豆码 | LOCKED（记为另一渠道事实） |
| 前序 public | 1.15 / 2026-11-02 | changelog 总览页 | WebFetch | 2026-11-22 | 寇豆码 | LOCKED |
| 文档源 commit | `ced32050...`（master）；Functions.md `578f73cc...` | GitHub API `obsidianmd/obsidian-help` | curl + API | 2026-11-22 | 寇豆码 | LOCKED（仅作快照证据，非产品版本） |
| types.json 官方路径 | **未载明** | `/help/properties` 与 `/help/plugins/properties` 均无路径 | WebFetch 两页核查 | 2026-11-22 | 寇豆码 | **UNVERIFIED**（§6 U-10，不阻塞） |
| 应用内 About 页版本号 | 无法核实 | 本环境无法运行 Obsidian 应用 | — | 2026-11-22 | 寇豆码 | **UNVERIFIED**（改由官方 changelog 锁定，如实记录偏差） |

> 说明：ADR §5.3 曾把 `1.15.1 / 2026-11-12` 标为「候选锚点」，M0 现场核实后**由官方 changelog
> 转正为 LOCKED**（非沿用转述）；「应用内 About 页」路径无法执行的事实不隐藏，单列一行。

## 2. 函数签字表（10 分组）

表头：分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期

- 全部签字人/日期如无特别说明 = **寇豆码 / 2026-11-22**。
- 官方来源 URL 简写：`F` = https://obsidian.md/help/bases/functions ；`S` = https://obsidian.md/help/bases/syntax ；
  `X` = https://obsidian.md/help/formulas ；`T` = https://obsidian.md/help/tags 。
- 签名/返回类型取自官方 Functions 页；`mean()` 不在该页，单列 UNVERIFIED 行。
- 「探针结论」列：`case-NN` 指向 §8 证据索引；`—` 表示 M0 未列该函数的运行时探针（仅文档签字，长尾边界 M2 补）。

### 2.1 Global（全局函数，M0 一并签字）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Global | `escapeHTML()` | `escapeHTML(html: string)` | string | 转义特殊字符以安全嵌入 HTML | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `date()` | `date(date: string)` | date | 输入格式 `YYYY-MM-DD HH:mm:ss` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `duration()` | `duration(value: string)` | duration | 标量运算时 duration 必须在左：`duration('5h') * 2` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `file()` | `file(path: string \| file \| url)` | file | 按路径/文件/URL 返回文件对象 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `html()` | `html(html: string)` | html | 返回渲染 HTML 的值；相等/比较/排序语义 U-03 错误态 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `if()` | `if(condition: any, trueResult: any, falseResult?: any)` | any | 省略 falseResult 默认 `null`；**惰性求值**（2026-11-23 U-06 解冻） | F | — | P0_SIGNED | 寇豆码 / 2026-11-23 |
| Global | `image()` | `image(path: string \| file \| url)` | image | 返回渲染图片的值；相等/比较/排序语义 U-03 错误态 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `icon()` | `icon(name: string)` | icon | 名称须为受支持 Lucide 图标；相等/比较/排序语义 U-03 错误态 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `link()` | `link(path: string \| file, display?: value)` | Link \| URL | URL 路径返回 URL 对象，否则 Link | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `list()` | `list(element: any)` | List | 列表原样返回；否则包成单元素列表 | F | case-03 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `max()` | `max(value1: number, value2: number...)` | number | 可变参数取最大 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `min()` | `min(value1: number, value2: number...)` | number | 可变参数取最小 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `now()` | `now(): void` | date | 当前时刻；刷新语义见 ADR §3.8 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `number()` | `number(input: any)` | number | 日期→毫秒、布尔→1/0、非法串→error | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `today()` | `today(): void` | date | 当日，时间部分为午夜 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Global | `random()` | `random(): void` | number | 0–1；视图加载/切换时刷新（需 Rng 注入） | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.2 Any（Any type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Any | `isTruthy()` | `any.isTruthy()` | boolean | 值强制转布尔；例 `(1).isTruthy()` → `true` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Any | `isType()` | `any.isType(type: string)` | boolean | 按给定类型判断；例 `"x".isType("string")` → `true` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Any | `toString()` | `any.toString()` | string | 例 `(123).toString()` → `"123"` | F | case-07 | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.3 Date（Date type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Date | 字段 | `date.year/month/day/hour/minute/second/millisecond` | number | year; month 1–12; day 月内日; hour 0–23; minute/second 0–59; millisecond 0–999 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Date | `date()` | `date.date()` | date | 去掉时间部分的 date | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Date | `format()` | `date.format(format: string)` | string | Moment.js 格式串；例 `"YYYY-MM-DD"` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Date | `time()` | `date.time()` | string | 时间部分字符串 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Date | `relative()` | `date.relative()` | string | 与当前时刻的可读比较（如 `3 days ago`） | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Date | `isEmpty()` | `date.isEmpty()` | boolean | 恒返回 false | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.4 String（String type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| String | 字段 | `string.length` | number | 字符数 | F | case-06 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `contains()` | `string.contains(value: string)` | boolean | 子串判断 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `containsAll()` | `string.containsAll(...values: string)` | boolean | 含全部子串 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `containsAny()` | `string.containsAny(...values: string)` | boolean | 含任一子串 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `endsWith()` | `string.endsWith(query: string)` | boolean | 后缀判断 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `isEmpty()` | `string.isEmpty()` | boolean | 空串或不存在 → true | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `lower()` | `string.lower()` | string | 转小写 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `replace()` | `string.replace(pattern: string \| Regexp, replacement: string)` | string | 字符串 pattern 全替换；正则 `g` 决定全局；支持 `$1` 捕获组 | F | case-08 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `repeat()` | `string.repeat(count: number)` | string | 重复 count 次 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `reverse()` | `string.reverse()` | string | 字符反转 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `slice()` | `string.slice(start: number, end?: number)` | string | start 含、end 不含；省略 end 到末尾 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `split()` | `string.split(separator: string \| Regexp, n?: number)` | list | 可选只取前 n 个元素 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `startsWith()` | `string.startsWith(query: string)` | boolean | 前缀判断 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `title()` | `string.title()` | string | 每词首字母大写 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| String | `trim()` | `string.trim()` | string | 去两端空白 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.5 Number（Number type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Number | `abs()` | `number.abs()` | number | 绝对值 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Number | `ceil()` | `number.ceil()` | number | 向上取整 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Number | `floor()` | `number.floor()` | number | 向下取整 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Number | `isEmpty()` | `number.isEmpty()` | boolean | 数字不存在 → true | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Number | `round()` | `number.round(digits: number)` | number | digits 可选；例 `(2.3333).round(2)` → `2.33` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Number | `toFixed()` | `number.toFixed(precision: number)` | string | 定点表示；例 `(3.14159).toFixed(2)` → `"3.14"` | F | case-02 | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.6 List（List type）——含核心 thunk 三函数

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| List | 字段 | `list.length` | number | 元素个数 | F | case-06 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `contains()` | `list.contains(value: any)` | boolean | 元素存在性 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `containsAll()` | `list.containsAll(...values: any)` | boolean | 含全部元素 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `containsAny()` | `list.containsAny(...values: any)` | boolean | 含任一元素 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `filter()` | `list.filter(value: Boolean)` | list | **明载 `value` / `index` 隐式绑定，参数走 Thunk**；例 `[1,2,3,4].filter(value > 2)` → `[3,4]` | F / X | case-06 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `flat()` | `list.flat()` | list | 扁平化一层（原文 one-level 例） | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `isEmpty()` | `list.isEmpty()` | boolean | 无元素 → true | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `join()` | `list.join(separator: string)` | string | 以分隔符连接 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `map()` | `list.map(value: Any)` | list | **明载 `value` / `index` 隐式绑定，参数走 Thunk**；例 `[1,2,3,4].map(value + 1)` → `[2,3,4,5]` | F / X | case-04 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `reduce()` | `list.reduce(expression: Any, acc: Any)` | Any | `value`/`index`/`acc` 绑定；例 `[1,2,3].reduce(acc + value, 0)` → `6`；**acc 累加器/value 元素/初值第二参数**（2026-11-23 U-05 解冻） | F / X | case-04（旧错误态证据） | P0_SIGNED | 寇豆码 / 2026-11-23 |
| List | `reverse()` | `list.reverse()` | list | 原文：in place | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `slice()` | `list.slice(start: number, end?: number)` | list | 浅拷贝片段，start 含 end 不含 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `sort()` | `list.sort()` | list | 小→大 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `unique()` | `list.unique()` | list | 去重 | F / X | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `mean()` | `list.mean()`（2026-11-23 用户裁定采纳 syntax 示例） | number | 算术平均；空列表/非数值元素错误态（本应用定义） | S（示例）/ F（缺失） | case-05（旧 UNVERIFIED 证据） | **SIGNED 2026-11-23**（ADR §6.2） | 寇豆码 / 2026-11-23 |

### 2.7 Link（Link type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Link | `asFile()` | `link.asFile()` | file | 链接指向有效本地文件时返回 file，否则按 Unknown 错误态 | F / X | case-03 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Link | `linksTo()` | `link.linksTo(file)` | boolean | 该链接指向的文件是否链到给定 file | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.8 URL（URL type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| URL | （无专属函数） | 可用全部 String type 函数，**不可用 Link type 函数** | — | 原文明确此约束 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.9 File（File type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| File | 字段 | `file.name / file.path / file.folder / file.ext` | string | 文件名/相对库根全路径/父文件夹路径/扩展名 | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.size` | number | 字节数；本应用为库内文档正文字节（已知差异） | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.ctime / file.mtime` | date | 创建/修改时间；本应用为库内文档时间（已知差异） | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.tags` | list | 文件标签（含 inline tags）；v1 承诺纳入，不改 ADR §3.10 | F / S / T | case-01 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.links` | list | 文内内部链接（syntax 页明载含 frontmatter） | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.embeds` | list | 文内所有嵌入；syntax 页 File properties 表列出 | S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.backlinks` | list | 反向链接；性能重；不自动刷新（已知差异） | S / X | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.properties` | object | 全量 frontmatter；不自动刷新；v1 承诺纳入 | F / S | case-03 / case-04 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.file` | file | 文件对象，仅特定函数可用 | S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | 字段 | `file.basename` | `string`（Functions 页）/ 缺失（syntax 页） | **官方两页矛盾**：Functions 页列此项，syntax 页 File properties 表无此项；按 U-02 错误态，不签字转正 | F（列）/ S（缺） | — | **UNVERIFIED** | 寇豆码 / 2026-11-22 |
| File | `asLink()` | `file.asLink(display?: string)` | Link | 返回可点击链接 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | `hasLink()` | `file.hasLink(otherFile: file \| string)` | boolean | 本文件是否链向其他文件/路径 | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | `hasProperty()` | `file.hasProperty(name: string)` | boolean | 是否存在指定属性 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | `hasTag()` | `file.hasTag(...values: string)` | boolean | **含嵌套标签**：`file.hasTag("a")` 同时匹配 `#a` 与 `#a/b` | F / T | case-01 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| File | `inFolder()` | `file.inFolder(folder: string)` | boolean | 含子文件夹 | F / S | — | P0_SIGNED | 寇豆码 / 2026-11-22 |

### 2.10 Object（Object type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Object | `isEmpty()` | `object.isEmpty()` | boolean | 无自有属性 → true；例 `file.properties.isEmpty()` | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Object | `keys()` | `object.keys()` | list | 键列表 | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Object | `values()` | `object.values()` | list | 值列表（与 summary 的 `values` 绑定名区分） | F | — | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Object | 字面量 | `{"name": "value"}` | — | Formulas 页有示例但 ADR §3.4 标 `[UNVERIFIED]` → U-04 冻结，不转正 | X（示例） | — | **UNVERIFIED** | 寇豆码 / 2026-11-22 |

### 2.11 Regular expression（Regular expression type）

| 分组 | 名称 | 参数签名 | 返回类型 | 边界行为(P0必签) | 官方来源URL | 探针结论 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|---|---|
| Regular expression | `matches()` | `regexp.matches(value: string)` | boolean | 例 `/abc/.matches("abcde")` → `true`；`/` 词法消歧见 §6 U-09 | F | case-08（正则字面量） | P0_SIGNED | 寇豆码 / 2026-11-22 |

> 字段访问 `obj.k` / `obj["k"]` / `file.properties` 的官方依据见 S-01「Objects and lists」段；
> 不是独立函数，随 Object 分组一并签字。

## 3. 类型签字表（Value 全变体）

表头：变体 | Rust 形状（ADR §3.3） | 官方依据 | 相等/比较/排序语义 | 签字状态 | 签字人/日期

| 变体 | Rust 形状（ADR §3.3） | 官方依据 | 相等/比较/排序语义 | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|
| Null | `Null` | `if()` 省略 falseResult 默认 `null`（F） | 官方仅载默认值，未载比较规则 → 按 Unknown 错误态处理比较 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Bool | `Bool(bool)` | `"true"`/`"false"` 原语（S）；`true.isType("boolean")`（F） | 布尔运算 `! && \|\|`；等值 `== !=` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Number | `Number(f64)` | 原语（S/X）；`number()`（F） | 算术、比较、排序（小→大）全签 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Str | `Str(String)` | 原语（S/X）；String type（F） | 字典序排序、`== !=`、子串语义全签 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Date | `Date(DateOnly)` | `date()`/`today()`（F） | 日期比较 `> < >= <=`；排序 old→new | P0_SIGNED | 寇豆码 / 2026-11-22 |
| DateTime | `DateTime<FixedOffset>` | `now()`（F）；`file.ctime/mtime` 为 date | 同 Date 比较规则；时区细节长尾 M2 补 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Duration | `DurationValue` | `duration()`（F） | 标量运算时 duration 必须在左；duration 间比较长尾 M2 补 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| List | `List(Vec<Value>)` | `[1,2,3]`（S/X）；List type（F） | `contains` / `==`（未载明细）；索引 0-based | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Object | `Object(BTreeMap<String, Value>)` | `file.properties`（F/S）；`obj.k` / `obj["k"]`（S） | `isEmpty` / `keys` / `values`；等值语义长尾 M2 补 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Link | `Link(LinkRef)` | `link()`（F）；S「Files and links」段 | **官方明载** `== !=`：同文件或链接文本相同即等；可与 file/`this` 比较、可在 list contains 中 | SIGNED | 寇豆码 / 2026-11-22 |
| File | `File(FileRef)` | `file()`（F）；File type fields（F/S） | `file.asLink()`；与 Link 的等价规则见上 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Url | `Url(UrlRef)` | `link()` 对 URL 返回 URL（F）；S「URLs」段 | 可用 String 函数、不可用 Link 函数；等值语义长尾 M2 补 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Regex | `RegexValue` | `/abc/`（F）；S「Types」段；S-02 `matches()` | 作为 pattern 参与 `replace` / `split`；`/` 词法消歧 U-09 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Html | `HtmlValue` | `html()`（F） | **相等/比较/排序语义未载明 → U-03，按 Unknown 错误态** | **UNVERIFIED** | 寇豆码 / 2026-11-22 |
| Image | `ImageRef` | `image()`（F） | **相等/比较/排序语义未载明 → U-03，按 Unknown 错误态** | **UNVERIFIED** | 寇豆码 / 2026-11-22 |
| Icon | `IconRef` | `icon()`（F） | **相等/比较/排序语义未载明 → U-03，按 Unknown 错误态** | **UNVERIFIED** | 寇豆码 / 2026-11-22 |
| Unknown | `Unknown` | ADR §3.3 兜底变体（非官方类型） | 一切未核实/未知函数与未知类型统一错误态，不猜 | P0_SIGNED | 寇豆码 / 2026-11-22 |
| Error | `Error(UnverifiedTag)` | 探针 AST 骨架（§8）；M0 错误态载体 | UNVERIFIED 项返回 Error 而非结论；不进 M2 引擎代码 | P0_SIGNED | 寇豆码 / 2026-11-22 |

> 官方 Functions 页按 Any/Date/String/Number/List/Link/URL/File/Object/Regular expression 分组，
> 与 ADR §3.3 的 10 类声明一致；Global 函数与 Html/Image/Icon 渲染值单列，不改变 ADR 的类型表。

## 4. 视图矩阵（6 行）

表头：type | 官方引入版本 | 官方来源URL | v1 策略 | 配置 fixture | 签字状态 | 签字人/日期

| type | 官方引入版本 | 官方来源URL | v1 策略 | 配置 fixture | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|
| `table` | 1.9 | https://obsidian.md/help/bases/views | v1 纳入（M3 实现）；summaries/groupOrder/order/sort/groupBy/limit | `views/table.base.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| `cards` | 1.9 | 同上 | v1 纳入（M4 实现） | `views/cards.base.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| `list` | 1.10 | 同上 | v1 纳入（M4 实现） | `views/list.base.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| `kanban` | **1.14（核心视图）** | 同上 | v1 纳入（M3 实现）；**渲染策略已决（ADR §6.3-A）：table 等价渲染（按 `groupBy` 分组），排在 M3 最后实现**；不做看板拖拽；配置本质是 `groupBy` + `groupOrder` | `views/kanban.base.yaml`（含 `render_policy: table-equivalent`） | P0_SIGNED | 寇豆码 / 2026-11-22（2026-11-23 裁定） |
| `map` | 1.10（需 Maps 插件） | 同上 | **`RECORDED_DEGRADATION`**：v1 不做，但保留配置、空态不崩（`availability: v1-not-planned`） | `views/map.base.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| 未知 / 未实现 type | — | 官方允许插件新增 layout（`views` 页） | **保留配置、空态、不崩**（高频触发）；不宣称「规范覆盖仅剩 map」 | `views/unknown.base.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |

## 5. filters 组合矩阵

表头：形态 | 官方载明 | 官方来源URL | v1 策略 | fixture | 签字状态 | 签字人/日期

| 形态 | 官方载明 | 官方来源URL | v1 策略 | fixture | 签字状态 | 签字人/日期 |
|---|---|---|---|---|---|---|
| 单 string | "a single filter statement as a string" | S-01 / https://obsidian.md/help/bases/syntax | v1 纳入 | `filters/single-string.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| 递归 object（`and` / `or` / `not`） | "may contain one of `and`, `or`, or `not`"；异构列表；`not` = "None of the following are true" | S-01 / S-04 | v1 纳入；`not` 非常规形态另见 U-08 | `filters/and.yaml` `or.yaml` `not.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| 全局 + view AND 拼接 | "will be concatenated with an `AND`" | S-01 | v1 纳入 | `filters/global-plus-view.yaml` | P0_SIGNED | 寇豆码 / 2026-11-22 |
| 顶层裸列表 | **官方未载明** | S-01（仅列两形态） | `sign: UNVERIFIED`：错误态或明确警告，**不静默按 and** | `filters/bare-list.yaml` | **UNVERIFIED** | 寇豆码 / 2026-11-22 |
| `and`/`or`/`not` 并存 | 官方只写 "one of"，容忍度未核实 | S-01 | **已决（ADR §6.3-C）：宽松，按 `and` → `or` → `not` 顺序取第一个存在的键，其余忽略 + 警告 + 源码位置提示** | `filters/coexist.yaml` | SIGNED（2026-11-23 裁定） | 寇豆码 / 2026-11-23 |
| `not` 非常规形态 | 官方仅给「列表 of 条件」形态 | S-01 / S-04 | U-08 的 `not` 非常规形态仍冻结：错误态，不猜（并存部分已由 §6.3-C 解冻） | `filters/not.yaml`（正规范例）+ §6 U-08 | **UNVERIFIED** | 寇豆码 / 2026-11-22 |

## 6. UNVERIFIED 冻结清单

表头：编号(U-01…) | 项 | 矛盾/未载明点 | 冻结方式 | 责任人 | 解冻条件 | 状态

> 责任人统一为 **寇豆码（Kou，software-engineer，Task #3 执行人）**——按 team-lead 拍板不得留空。
> 解冻批准 = **team-lead**；解冻必须同时更新本表与对应签字行，并写回 ADR 前先经 team-lead 确认。

| 编号 | 项 | 矛盾/未载明点 | 冻结方式 | 责任人 | 解冻条件 | 状态 |
|---|---|---|---|---|---|---|
| U-01 | `values.mean()` | syntax 页示例有 `values.mean().round(3)`，Functions 页 List 分组无 `mean()`，官方文档自相矛盾 | 2026-11-23 用户裁定采纳示例 → `mean(): number` 算术平均；空/非数值错误态 | 寇豆码 | — | **UNFROZEN 2026-11-23**（ADR §6.2） |
| U-02 | `file.basename` | Functions 页 File Fields 表列 `file.basename: string`；syntax 页 File properties 表**无此项**（ADR §5.2 依 syntax 页标 UNVERIFIED） | 两页矛盾 → 按 Unknown 错误态，不签字转正；已知差异留痕 | 寇豆码 | 两页统一，或 team-lead 批准采纳 Functions 页并同步 ADR §3.3/§5.2 | FROZEN |
| U-03 | Html / Image / Icon 相等·比较·排序语义 | 三渲染值仅载构造函数 `html()/image()/icon()`，未载 `==` / 比较 / 排序规则 | 三变体按 Unknown 错误态参与比较/排序；构造与渲染本身可签字 | 寇豆码 | 官方补载比较规则，或应用内探针确认（需 team-lead 批准） | FROZEN |
| U-04 | 对象字面量形态 | Formulas 页给 `{"name": "value"}` 示例，ADR §3.4 标 `[UNVERIFIED]`；未载键引号/尾逗号/嵌套/重复键规则 | 探针不按对象字面量求值出结论；`Object(Vec<(String, Expr)>)` 仅保留 AST 形状 | 寇豆码 | ADR §3.4 解冻或 team-lead 批准依官方文档签字 | FROZEN |
| U-05 | `reduce` 的 `acc` 规则 | Functions 页现有签名 `reduce(expression: Any, acc: Any)` 且明载 `value/index/acc` 绑定与示例；未载空列表行为 | 2026-11-23 用户裁定依 Functions 页解冻：acc 累加器/value 元素/初值第二参数；空列表错误态 | 寇豆码 | — | **UNFROZEN 2026-11-23**（ADR §6.2） |
| U-06 | `if()` 短路 | `if(condition, trueResult, falseResult?)` 明载返回值，未载是否惰性求值分支 | 2026-11-23 用户裁定惰性：只求值选中分支 | 寇豆码 | — | **UNFROZEN 2026-11-23**（ADR §6.2） |
| U-07 | 顶层裸列表 filters | 官方只载「单 string」与「递归 object」两形态 | `sign: UNVERIFIED`；错误态或明确警告，不静默按 and | 寇豆码 | 官方补载或 team-lead 拍板 | FROZEN |
| U-08 | `and`/`or`/`not` 并存 + `not` 非常规形态 | 官方 "may contain one of" 未载三者并存容忍度；`not` 仅给常规列表形态 | 2026-11-23 用户裁定：并存**宽松**，按 `and` → `or` → `not` 顺序取第一个 + 警告 + 源码位置提示；`not` 非常规形态仍错误态 | 寇豆码 | — | **UNFROZEN 2026-11-23（并存项，ADR §6.3-C）** |
| U-09 | `/` 词法消歧与正则体边界 | `/` 既作除号又作正则定界符，官方未载完整消歧规则 | 2026-11-23 用户裁定解冻 ADR §3.4 启发式（前 token 位置）；M2 须 fuzz/proptest 收敛 | 寇豆码 | — | **UNFROZEN 2026-11-23**（ADR §6.2） |
| U-10 | `types.json` 官方路径 | `/help/properties` 与 `/help/plugins/properties` 均未载明文件路径 | 已知差异（ADR §3.10 属性类型注册表差异）；路径保持 UNVERIFIED，不阻塞 | 寇豆码 | 官方补载路径或 team-lead 决定随导入读取 | FROZEN |
| U-11 | 嵌套 thunk 遮蔽（`value`/`index`/`acc`/`values`） | 官方载各绑定名，未载嵌套时的遮蔽/作用域优先级 | 2026-11-23 用户裁定内层遮蔽外层（词法作用域惯例） | 寇豆码 | — | **UNFROZEN 2026-11-23**（ADR §6.2） |
| U-12 | 应用内 About 页版本号 | 本环境无法运行 Obsidian 应用 | 由官方 changelog 锁定版本，About 页路径留 UNVERIFIED 事实 | 寇豆码 | 可在应用内核实或 team-lead 接受官方 changelog 替代 | FROZEN |

## 7. 已知差异引用（指针，不复制）

本文件**不复制** ADR 的承诺清单，只给指针；差异内容以 `docs/adr/0027-bases-adaptation.md` 为准：

| 差异主题 | ADR 指针 | 本轮核实补充 |
|---|---|---|
| `file.ctime/mtime/size` 语义 | §3.10 | 官方为文件时间/字节；本应用为库内文档时间/正文字节 |
| `.base` 行源排除 / 不参与链接·标签物化 | §3.2 / §3.10 | syntax 页 "By default a base includes every file in the vault" 印证排除是**主动差异**，非对齐 |
| `.base` 正文纳入全文索引 | §3.2 | **按 ADR 现状记录：仍纳入索引**；"filter 文本会被搜到" 属已知差异，不擅改承诺 |
| 属性类型注册表 / `types.json` | §3.10 / §6-10 | 官方未载路径（U-10）；`pages: "123"` 按注册表是 number、本应用推断 string 的差异保留 |
| `file.backlinks` / rollup 刷新语义 | §3.8 / §3.10 | Formulas 页印证「只编辑被链接笔记可能要重开 base」；v1 按 ADR 依赖图即时失效，非对齐 |
| 视图调整持久化范围 | §3.9 / §3.10 | **2026-11-23 裁定（§6.3-B）：表头排序 / 筛选增删写回 `.base`；列宽等无官方字段不持久化** |
| flow-style frontmatter 只读 | §3.7 / §3.10 | Properties 页 JSON frontmatter 会被存为 YAML，支撑收窄 |
| map / 插件视图缺失 | §3.9 / §3.10 | `map` 需 Maps 插件；6 行矩阵标 `RECORDED_DEGRADATION`；Kanban 是核心视图，不得说「仅剩 map」 |
| `file.tags/links/embeds/backlinks/properties` | §3.10 | **全部记录签字并承诺纳入 v1**，不改 ADR §3.10；见 §2.9 |
| `Array#contains` / `String#contains` 弃用（插件 API） | 新增留痕（非差异） | 1.15.1 changelog 的开发者 API 变更，与 Bases 表达式 `contains()` 不冲突，不改签字 |

## 8. 探针证据索引

- 探针 crate：`spec/probe/`（`m0-expr-probe`，零依赖、独立 `[workspace]`、不是 M2 引擎起点）。
- 运行输出：`spec/probe/OUTPUT.txt`（由 `cargo run` 重定向生成，逐条 CASE 含 id+源码 / AST 打印 / EVAL / SIGN / VERDICT）。
- 同源例式：`spec/fixtures/expressions/case-01..08.yaml` 与 `spec/probe/src/cases.rs` 一一对应（id 与源码一致）。
- verdict 枚举：`AST_BLOCKED`（硬失败，回炉不得进 M2）/ `AST_OK` / `EVAL_VERIFIED` / `EVAL_MOCK` / `EVAL_UNVERIFIED`（正确行为，不算失败）。

| # | 例式 | AST | EVAL | 语义要点 | 链接冻结项 |
|---|---|---|---|---|---|
| case-01 | `note.x == "y" && file.hasTag("a")` | AST_OK | EVAL_MOCK | Method on Ident | — |
| case-02 | `(price / age).toFixed(2)` | AST_OK | EVAL_VERIFIED | 括号 + 除号 + 链；100/10 → `"10.00"` | — |
| case-03 | `list(project)[0].asFile().properties.status` | AST_OK | EVAL_MOCK | **调用结果上的 Index / 长链（核心）** | — |
| case-04 | `tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)` | AST_OK | EVAL_MOCK | **嵌套 thunk + 作用域（核心）** | U-05 / U-11 错误态 |
| case-05 | `values.mean().round(3)` | AST_OK | **EVAL_UNVERIFIED** | mean 无官方签名 → 错误态生效的证明 | U-01 |
| case-06 | `tasks.filter(value.asFile().properties.status != "Done").length` | AST_OK | EVAL_MOCK | filter thunk + length | — |
| case-07 | `(123).toString()` | AST_OK | EVAL_VERIFIED | 接收者是 Lit；→ `"123"` | — |
| case-08 | `"a:b:c:d".replace(/:/g, "-")` | AST_OK | EVAL_MOCK | **正则字面量 + `/` 消歧（关键词法用例）** | U-09 |

**硬门禁**：case-01..05 的 AST 必须全部 `AST_OK`；case-05 必须 `EVAL_UNVERIFIED`。
任一不满足 → M0 失败，回炉重做，不得进 M2。

> **历史留证说明（2026-11-23）**：上表 EVAL verdict 与 `OUTPUT.txt` 是 **M0 冻结期**证据，
> 证明「UNVERIFIED 项确实走错误态」。U-01/U-05/U-06/U-09/U-11 已于 2026-11-23 由用户裁定解冻
> （ADR §6.2），现行语义以 ADR §3.5 与 §6 冻结表的新状态为准；**不要把旧 verdict 当成现行引擎语义**。
> 解冻后的可执行证据由 M2 引擎测试提供。

## 9. 签字记录

| 签字项 | 签字人 | 日期 | 结论 |
|---|---|---|---|
| 版本基线 1.15.1 / 2026-11-12（官方 changelog 现场核实） | 寇豆码 | 2026-11-22 | LOCKED |
| 函数表 10 分组 + Global（名称/签名/返回类型/P0 边界） | 寇豆码 | 2026-11-22 | 默认 `P0_SIGNED`；`mean()` 与 `file.basename` 等 UNVERIFIED 项除外 |
| 类型表 17 变体 + Error 错误态载体 | 寇豆码 | 2026-11-22 | Html/Image/Icon = UNVERIFIED（按 Unknown 错误态） |
| 视图矩阵 6 行 | 寇豆码 | 2026-11-22 | map = `RECORDED_DEGRADATION`；kanban 渲染策略已决（table 等价渲染，M3 最后实现，ADR §6.3-A） |
| filters 组合矩阵 6 形态 | 寇豆码 | 2026-11-22 | 裸列表 UNVERIFIED；并存已决（宽松 + `and`→`or`→`not` 顺序，ADR §6.3-C） |
| UNVERIFIED 冻结清单 U-01..U-12 | 寇豆码（冻结）/ team-lead（解冻批准） | 2026-11-22 | U-01/U-05/U-06/U-09/U-11 已解冻（§6.2）；U-08 并存项已解冻（§6.3-C）；其余 FROZEN |
| 探针 8 例式门禁 | 寇豆码 | 2026-11-22 | 见 §8 与 `spec/probe/OUTPUT.txt` |
| 已知差异引用 | 寇豆码 | 2026-11-22 | 指针 → ADR §3.10，未复制、未改承诺 |

## 10. M2 可执行证据（2026-11-23，只登记指针，不复制结论）

解冻项（U-01/U-05/U-06/U-09/U-11）与 8 条官方例式的**现行引擎语义证据**由 M2 测试提供，
不在本文件复制断言内容：

| 证据 | 位置 | 覆盖 |
|---|---|---|
| 8 例式 parse→求值→打印 + 解冻正向 + 冻结错误态 + 轨道⑤ | `crates/bases-core/tests/eval_tests.rs` | case-01..08、U-01/U-05/U-06/U-09/U-11、U-02/U-03/U-04、资源上限 |
| `/` 消歧与 lexer 不崩 | `crates/bases-core/tests/lexer_proptest.rs` | U-09 fuzz 收敛 |
| parser fuzz / AST 深度 / parse→eval 不崩 | `crates/bases-core/tests/parser_proptest.rs` | ADR §7 轨道① |
| M1 raw → NotesView → 注入 → 求值 | `crates/bases-query/tests/m2_acceptance.rs` | rollup 与 frontmatter 一致、公式拓扑、引用环 |
| 实现事实与已知限制 | `docs/notes/bases-m2.md` | 模块地图、收口取舍、限制表 |

> 本文件 §8 的 EVAL verdict 仍是 M0 冻结期证据；现行语义一律以上表 M2 测试与
> ADR §3.5 / §6.2 为准。
