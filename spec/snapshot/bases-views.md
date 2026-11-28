# S-04 Views（关键片段）

- URL: https://obsidian.md/help/bases/views
- 源仓库交叉核对: `obsidianmd/obsidian-help` `en/Bases/Views.md` @ master
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

## 视图与引入版本（原文 Layout 表，对应 SPEC_LOCK §4）

| Layout | 原文 Description | App version |
|---|---|---|
| Table | Display files as rows in a table. | **1.9** |
| Cards | Display files as a grid of cards. | **1.9** |
| List | Display files as a list with bulleted or numbered markers. | **1.10** |
| Kanban | Display files as cards organized into columns based on a grouped property. | **1.14** |
| Map | Display files as pins on an interactive map. **Requires the Maps plugin.** | **1.10** |

> "Additional layouts can be added by Community plugins."

- Kanban = 核心视图（ADR §3.9），**不得宣称「规范覆盖仅剩 map」**。
- Map 需 Maps 插件；v1 不实现但空态不崩 → `availability: v1-not-planned`。

## filters 连词语义（对应 SPEC_LOCK §5）

> - **All the following are true** is an `and` statement.
> - **Any of the following are true** is an `or` statement.
> - **None of the following are true** is a `not` statement.

原文未载明三者并存时的容忍度 → `and/or/not` 并存按 ADR §3.5 宽松默认 + 警告，标 `PENDING_§6-9`。

## 嵌入（非目标措辞，ADR §3.9）

> "You can embed base files in any other file using the `![[File.base]]` syntax."
> "To specify the default view for an embed use `![[File.base#View]]`."
