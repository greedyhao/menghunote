# M0 官方文档快照来源台账（spec/snapshot/）

- 核实日期：2026-11-22（本机系统日期）
- 核实方式：`WebFetch` 抓取 `obsidian.md/help/*` 渲染页；渲染页不完整时，以该 Help 站源仓库
  `obsidianmd/obsidian-help` 的 `master` 分支 markdown 原文交叉核对（原始文件仅落本地临时区
  `/.review-tmp/snapshot-raw/`，**不进 git**）。
- 源仓库证据：`master` HEAD = `ced32050c0d9d1e1f8d3faa19a8ba8474d75a32d`（2026-11-19T22:38:15Z）；
  `en/Bases/Functions.md` 最近提交 = `578f73ccb32a0eb52e955dd59e241a6c7123b755`。
- 本目录只存**筛选后的关键片段**（短句 / 小表 / 签名表），不存整页 HTML、不存模型长输出。

## 许可证处置（统一口径）

`obsidianmd/obsidian-help` 仓库根目录无 `LICENSE` 文件，`README.md` 亦未声明开放许可
（2026-11-22 现场核对：`LICENSE` 返回 404，README 无 licence/copyright/CC BY 字样）。因此：

| 处置 | 含义 |
|---|---|
| `QUOTE_ONLY` | 仅留带出处的关键短句 / 表格片段，供规范核对与引用；每条标注 URL + 抓取日期 |
| `NOT_ARCHIVED` | **整页原文 / 完整 HTML / 模型长输出不入库**（无开放许可声明，版权归 Obsidian）；理由：许可证不兼容整页再分发，且有历史上 8.1 MB 快照被整批清理的教训（AGENTS.md §3.1） |

每张快照页首行均标注 `ARCHIVE: QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED`。

## 来源清单

| 编号 | 页面 | 官方 URL | 抓取日期 | 许可证处置 | 对应 SPEC_LOCK 章节 | 备注 |
|---|---|---|---|---|---|---|
| S-01 | Bases syntax | https://obsidian.md/help/bases/syntax | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §1 §2 §5 §7 | 渲染页完整；源仓库 `en/Bases/Bases syntax.md` 交叉核对 |
| S-02 | Functions | https://obsidian.md/help/bases/functions | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §2 §3 §6 | 渲染页 `obsidian.md` 稀疏（JS）；`help.obsidian.md` 别名可得前半；完整表取自源仓库 `en/Bases/Functions.md` |
| S-03 | Formulas | https://obsidian.md/help/formulas | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §2 §3 §7 | 真实地址为 `/help/formulas`（非 `/help/bases/formulas`） |
| S-04 | Views | https://obsidian.md/help/bases/views | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §4 | 视图 + 引入版本表 |
| S-05 | Properties | https://obsidian.md/help/properties | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §1 §7 | 属性类型清单；**未载 types.json 路径** |
| S-06 | Tags | https://obsidian.md/help/tags | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §2 §3 | `hasTag` 嵌套标签语义 |
| S-07 | Release notes | https://obsidian.md/changelog/ | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §1 | 1.15.1 Desktop / November 12, 2026 |
| S-08 | Changelog 1.15.1 | https://obsidian.md/changelog/2026-11-12-desktop-v1.15.1/ | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §1 | 版本日期锁定证据 |
| S-09 | Properties view（core plugin） | https://obsidian.md/help/plugins/properties | 2026-11-22 | QUOTE_ONLY / FULL_PAGE: NOT_ARCHIVED | §7 | types.json 路径核查：**未载明** |

## 未抓到 / 有意不抓

- `obsidian-help` 逐页 commit：只核到源仓库 master HEAD 与 Functions.md 最近提交（上列），
  其余页逐页 commit 未取，ADR §6-2 明确「拿不到不阻塞」。
- 应用内探针项（真实 Obsidian 应用行为）：本环境无法运行 Obsidian 应用，凡文档未载明或
  文档自相矛盾者保持 `UNVERIFIED`，不因抓到一段示例就转正。
