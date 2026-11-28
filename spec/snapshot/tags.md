# S-06 Tags（关键片段）

- URL: https://obsidian.md/help/tags
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

## 标签来源（对应 ADR §3.2 行源规则）

> "To create a tag, enter a hash symbol (`#`) in the editor, followed by a keyword."
> "You can also add tags using the `tags` property. Tags in YAML should always be formatted as a list."

## 嵌套标签与 hasTag（对应 SPEC_LOCK §2 File 组）

> "In Bases, nested tags are recognized by the `hasTag` function, so `file.hasTag("a")` will match
> both `#a` and `#a/b`."

- 与 S-02 的 `file.hasTag(...values: string): boolean`「含嵌套标签」互相印证 → 签字状态可 P0_SIGNED。

## 标签格式

- 允许：字母 / 数字 / `_` / `-` / `/`（嵌套）/ Unicode 与 emoji；必须含至少一个非数字字符。
