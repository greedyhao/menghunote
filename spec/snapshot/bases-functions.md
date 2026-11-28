# S-02 Functions（关键片段：10 分组签名表）

- URL: https://obsidian.md/help/bases/functions （渲染页稀疏，JS 渲染）
- 可读取别名: https://help.obsidian.md/bases/functions
- 完整签名取自源仓库: `obsidianmd/obsidian-help` `en/Bases/Functions.md` @
  `578f73ccb32a0eb52e955dd59e241a6c7123b755`（2026-11-22 获取）
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

> 原文关键断言："Bases functions follow JavaScript behavior. For complete reference documentation,
> refer to MDN Web Docs." —— 但 M0 不据此推断未载明边界，一律 UNVERIFIED 错误态。

## 官方 10 分组标题（原文）

> Any / Date / String / Number / List / Link / URL / File / Object / Regular expression
>（另有 Global 全局组，不计入「10 分组」但 M0 一并签字）

## Global（全局）

| 函数 | 签名 | 边界/行为（原文要点） |
|---|---|---|
| `escapeHTML()` | `escapeHTML(html: string): string` | 转义以便安全嵌入 HTML |
| `date()` | `date(date: string): date` | 格式 `YYYY-MM-DD HH:mm:ss` |
| `duration()` | `duration(value: string): duration` | 标量运算时 duration 必须在左：`duration('5h') * 2` |
| `file()` | `file(path: string \| file \| url): file` | 返回文件对象 |
| `html()` | `html(html: string): html` | 返回渲染 HTML 的值 |
| `if()` | `if(condition: any, trueResult: any, falseResult?: any): any` | 省略 falseResult 默认 `null`；**短路行为未载明 → U-06** |
| `image()` | `image(path: string \| file \| url): image` | 返回渲染图片的值 |
| `icon()` | `icon(name: string): icon` | Lucide 图标名 |
| `link()` | `link(path: string \| file, display?: value): Link \| URL` | 路径是 URL 则返回 URL 对象 |
| `list()` | `list(element: any): List` | 列表原样返回，否则包成单元素列表 |
| `max()` / `min()` | `max(value1: number, value2: number...): number` / `min(...)` | 可变参数 |
| `number()` | `number(input: any): number` | 日期→毫秒、布尔→1/0、非法字符串→error |
| `now()` / `today()` / `random()` | `now(): date` / `today(): date` / `random(): number` | random 每次加载视图/切换视图刷新 |

## Any type

| 函数 | 签名 |
|---|---|
| `isTruthy()` | `any.isTruthy(): boolean` |
| `isType()` | `any.isType(type: string): boolean` |
| `toString()` | `any.toString(): string`（原文例 `(123).toString()` → `"123"`） |

## Date type

字段：`date.year` `date.month` `date.day` `date.hour` `date.minute` `date.second` `date.millisecond`（均 number）。

| 函数 | 签名 |
|---|---|
| `date()` | `date.date(): date` |
| `format()` | `date.format(format: string): string`（Moment.js 格式串） |
| `time()` | `date.time(): string` |
| `relative()` | `date.relative(): string`（如 `3 days ago`） |
| `isEmpty()` | `date.isEmpty(): boolean`（返回 false） |

## String type

字段：`string.length: number`。

| 函数 | 签名 |
|---|---|
| `contains()` | `string.contains(value: string): boolean` |
| `containsAll()` | `string.containsAll(...values: string): boolean` |
| `containsAny()` | `string.containsAny(...values: string): boolean` |
| `endsWith()` | `string.endsWith(query: string): boolean` |
| `isEmpty()` | `string.isEmpty(): boolean` |
| `lower()` | `string.lower(): string` |
| `replace()` | `string.replace(pattern: string \| Regexp, replacement: string): string`；原文：`"a:b:c:d".replace(/:/g, "-")` → `"a-b-c-d"`；正则 `g` 决定全局替换 |
| `repeat()` | `string.repeat(count: number): string` |
| `reverse()` | `string.reverse(): string` |
| `slice()` | `string.slice(start: number, end?: number): string` |
| `split()` | `string.split(separator: string \| Regexp, n?: number): list` |
| `startsWith()` | `string.startsWith(query: string): boolean` |
| `title()` | `string.title(): string` |
| `trim()` | `string.trim(): string` |

## Number type

| 函数 | 签名 |
|---|---|
| `abs()` | `number.abs(): number` |
| `ceil()` | `number.ceil(): number` |
| `floor()` | `number.floor(): number` |
| `isEmpty()` | `number.isEmpty(): boolean` |
| `round()` | `number.round(digits: number): number`（`digits` 可选，原文签名如此） |
| `toFixed()` | `number.toFixed(precision: number): string` |

## List type

字段：`list.length: number`。

| 函数 | 签名 | 边界/行为（原文要点） |
|---|---|---|
| `contains()` | `list.contains(value: any): boolean` | — |
| `containsAll()` | `list.containsAll(...values: any): boolean` | — |
| `containsAny()` | `list.containsAny(...values: any): boolean` | — |
| `filter()` | `list.filter(value: Boolean): list` | 明载 `value` / `index` 隐式绑定；例 `[1,2,3,4].filter(value > 2)` → `[3,4]` |
| `flat()` | `list.flat(): list` | — |
| `isEmpty()` | `list.isEmpty(): boolean` | — |
| `join()` | `list.join(separator: string): string` | — |
| `map()` | `list.map(value: Any): list` | 明载 `value` / `index` 隐式绑定 |
| `reduce()` | `list.reduce(expression: Any, acc: Any): Any` | `value`/`index`/`acc` 绑定；例 `[1,2,3].reduce(acc + value, 0)` → `6`。**acc 初值/绑定顺序细节 U-05 仍冻结** |
| `reverse()` | `list.reverse(): list` | 原文：in place |
| `slice()` | `list.slice(start: number, end?: number): list` | — |
| `sort()` | `list.sort(): list` | 小→大 |
| `unique()` | `list.unique(): list` | — |

**关键反证**：本 List 分组**没有 `mean()`**。syntax 页 S-01 的 `values.mean().round(3)` 与之矛盾 → U-01 保持 UNVERIFIED，
探针 case-05 必须 `EVAL_UNVERIFIED`。

## Link type

| 函数 | 签名 |
|---|---|
| `asFile()` | `link.asFile(): file`（链接指向有效本地文件时返回 file） |
| `linksTo()` | `link.linksTo(file): boolean` |

## URL type

原文："URLs can use all functions of the String type, but not the functions of the Link type."（无专属函数）

## File type

字段（**注意本表含 `file.basename`，与 S-01 的 File properties 表矛盾 → U-02 冻结**）：
`file.name` `file.basename` `file.path` `file.folder` `file.ext` `file.size` `file.properties`
`file.tags` `file.links` `file.ctime` `file.mtime`。

| 函数 | 签名 | 边界/行为（原文要点） |
|---|---|---|
| `asLink()` | `file.asLink(display?: string): Link` | — |
| `hasLink()` | `file.hasLink(otherFile: file \| string): boolean` | — |
| `hasProperty()` | `file.hasProperty(name: string): boolean` | — |
| `hasTag()` | `file.hasTag(...values: string): boolean` | 含嵌套标签，如 `#tag1/a` |
| `inFolder()` | `file.inFolder(folder: string): boolean` | 含子文件夹 |

## Object type

| 函数 | 签名 |
|---|---|
| `isEmpty()` | `object.isEmpty(): boolean`（例 `file.properties.isEmpty()`） |
| `keys()` | `object.keys(): list` |
| `values()` | `object.values(): list` |

## Regular expression type

| 函数 | 签名 |
|---|---|
| `matches()` | `regexp.matches(value: string): boolean`（例 `/abc/.matches("abcde")` → `true`） |
