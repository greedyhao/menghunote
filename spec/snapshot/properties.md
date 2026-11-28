# S-05 Properties（关键片段）

- URL: https://obsidian.md/help/properties
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

## 属性类型（原文 Property types 节）

> "Obsidian supports the following property types: Text / List / Number / Checkbox / Date / Date & time / Tags"

> "Once a property type is assigned to a property name, all properties with that name across your vault will use the same type."

- 这正是 ADR §3.10 已知差异「属性类型注册表导致类型推断差异」的官方依据。
- **types.json 官方路径：本页未载明**，另核 `https://obsidian.md/help/plugins/properties`（S-09）
  亦未给出任何文件路径 → 保持 UNVERIFIED，记入已知差异，不阻塞（team-lead 口径 5）。

## 默认属性

> `tags` (List) / `aliases` (List) / `cssclasses` (List)

## 已弃用属性

> `tag` / `alias` / `cssclass`：deprecated in Obsidian 1.4，Support dropped in 1.9。

## 存储格式（对应 ADR §3.7 文本区间替换）

- YAML frontmatter 块式 mapping 为官方主格式；本页另载 JSON frontmatter 会被「read, interpreted, and saved as YAML」
  → 支撑 ADR §3.7「flow-style / 非块式 frontmatter 只读」收窄。
