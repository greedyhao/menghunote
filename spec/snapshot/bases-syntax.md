# S-01 Bases syntax（关键片段）

- URL: https://obsidian.md/help/bases/syntax
- 源仓库交叉核对: `obsidianmd/obsidian-help` `en/Bases/Bases syntax.md` @ master
- 抓取日期: 2026-11-22
- ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED（见 INDEX.md 许可证处置）

> 仅摘与 M0 签字直接相关的短句与小表；完整页面不入库。

## filters 形态（对应 SPEC_LOCK §5）

> "The `filters` section contains either a single filter statement as a string, or a recursively defined filter object. Filter objects may contain one of `and`, `or`, or `not`. These keys are a heterogeneous list of other filter objects or filter statements in strings."

> "These two sections are functionally equivalent and when evaluating for a view they will be concatenated with an `AND`."

原文示例（节选）：

```yaml
filters:
  or:
    - file.hasTag("tag")
    - and:
        - file.hasTag("book")
        - file.hasLink("Textbook")
    - not:
        - file.hasTag("book")
        - file.inFolder("Required Reading")
```

- `not` 语义（Views 页 S-04 原文）："None of the following are true"。
- **顶层裸列表**：本页只列「单 string」与「递归 object」两形态，未载明顶层裸列表 → UNVERIFIED。

## 公式与汇总示例（对应 SPEC_LOCK §2 / §6）

```yaml
formulas:
  formatted_price: 'if(price, price.toFixed(2) + " dollars")'
  ppu: "(price / age).toFixed(2)"
summaries:
  customAverage: 'values.mean().round(3)'
```

> "In summary formulas, the `values` key word is a list containing all of the values for that property across every note in the result set."

- `values.mean()` 在此出现，但 Functions 页（S-02）List type 未列 `mean()` → 文档自相矛盾，U-01 保持 UNVERIFIED。

## 视图配置（对应 SPEC_LOCK §4）

```yaml
views:
  - type: kanban
    name: Projects
    groupBy:
      property: note.status
      direction: ASC
    groupOrder:
      - Planned
      - In progress
      - Done
```

> "`groupOrder` specifies the order and visibility of groups. If present, only groups whose values are listed are shown, in that order. An empty list hides all groups."

## File properties 表（对应 SPEC_LOCK §6 U-02）

| Property | Type | Description（节录） |
|---|---|---|
| `file.backlinks` | List | ... Does not automatically refresh results when the vault is changed. |
| `file.ctime` | Date | Created time |
| `file.embeds` | List | List of all embeds in the note |
| `file.ext` | String | File extension |
| `file.file` | File | File object, only usable in specific functions |
| `file.folder` | String | Path of the file folder |
| `file.links` | List | List of all internal links in the note, including frontmatter |
| `file.mtime` | Date | Modified time |
| `file.name` | String | File name |
| `file.path` | String | Path of the file |
| `file.properties` | Object | All properties on the file. Note: Does not automatically refresh results when the vault is changed. |
| `file.size` | Number | File size |
| `file.tags` | List | List of all tags in the file content and frontmatter |

- **本表不含 `file.basename`**；但 Functions 页 S-02 的 File type Fields 表含之 → 官方两页自相矛盾，U-02 保持 UNVERIFIED。

## 运算符（对应 SPEC_LOCK §2）

- Arithmetic: `+` `-` `*` `/` `%` `( )`
- Comparison: `==` `!=` `>` `<` `>=` `<=`；"Equal and not equal can be used with any kind of value"
- Boolean: `!` `&&` `||`
