# S-08 Changelog 1.15.1 Desktop (Public)

- URL: https://obsidian.md/changelog/2026-11-12-desktop-v1.15.1/
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

## 版本头（原文）

> "Obsidian 1.15.1 Desktop (Public) - Obsidian"
> "November 12, 2026"

→ 与 S-07 总览页互相印证，SPEC_LOCK §1 版本基线 `1.15.1 / 2026-11-12` 标 `LOCKED`。

## 与 Bases 相关的变更（原文 Developers 节节录）

> "`Array#contains` and `String#contains` are deprecated. Use `includes` instead."

- 注意：该条属于**插件开发 API（Array/String 原型）**，不是 Bases 表达式函数表。
  Bases 表达式页（S-02）仍列 `string.contains()` / `list.contains()` 且未标 deprecated。
  两者不冲突但需在已知差异中留痕，不得据开发者 API 变更擅自改 Bases 签字。
- 其余条目为 Search / Performance / Editor / Sync / macOS 等，与 Bases v1 承诺无直接关系。

## 无 Bases views/functions/filters 变更

- 本次 changelog 未列出 views 新增、函数表增删改或 filters 语法变化；
  函数表 / 视图矩阵以同版本 help 页为准。
