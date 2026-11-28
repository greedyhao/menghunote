# S-03 Formulas（关键片段）

- URL: https://obsidian.md/help/formulas （真实地址；草案误写的 `/help/bases/formulas` 抓取为空）
- 源仓库交叉核对: `obsidianmd/obsidian-help` `en/Bases/Formulas.md` @ master
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

> 仅摘与 M0 函数/类型/UNVERIFIED 签字直接相关的短句与例式。

## 官方例式（ADR §3.4 五条 + 探针 8 条来源）

```js
// 单值 lookup
project.asFile().properties.status
// 混合单值/列表
list(project)[0].asFile().properties.status
// rollup 求和（thunk + 作用域）
tasks.map(value.asFile().properties.hours).reduce(acc + value, 0)
// rollup 过滤计数
tasks.filter(value.asFile().properties.status != "Done").length
// 去重
tasks.map(value.asFile().properties.status).unique()
// 反链 rollup
file.backlinks.map(value.asFile().properties.hours).reduce(acc + value, 0)
```

> "Results update when the note in the row changes. If you only edit a linked note, lookups and
> rollups in the base may not update until you reopen the base."

> "`file.backlinks` is slow in large vaults."

## 类型（原文 Data types 节）

> Strings `"hello"` / `'world'`；Numbers `42` `3.14` `(2 + 2)`；Booleans `true` `false`；
> Dates 由 `date()` / `today()` / `now()` 创建；Lists `[1, 2, 3]`；Objects `{"name": "value"}`。

- 对象字面量形态：本页给出 `{"name": "value"}`，但 ADR §3.4 标 `[UNVERIFIED]`；按 team-lead 口径
  不因抓到示例就转正 → U-04 保持 UNVERIFIED。

## 循环引用

> "A formula cannot reference itself directly or indirectly through other formulas."

## 刷新语义（对应 SPEC_LOCK §7 已知差异）

> 见上方 `Results update when the note in the row changes` 段：与 ADR §3.8 记载一致，
> v1 刷新语义仍按 ADR 自行定义（依赖图即时失效），不宣称与 Obsidian 对齐。
