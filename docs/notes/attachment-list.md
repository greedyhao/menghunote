# 全部附件窗口（设置 → 同步 →「查看所有附件…」）

> 2026-11-28。补的是**只读查看**：设置页原来只有「扫描 / 清理」未引用资产，
> 看不到 `assets` 表里到底有哪些附件、被谁引用、哪些只是占位。

## 入口与行为

- 设置 →「同步」→「未引用资产」行 →「查看所有附件…」。
- 覆盖层标题「全部附件」；打开时后台读取，不阻塞 UI；支持「刷新」「关闭」、
  点遮罩关闭、`Esc`（先关附件窗口，再关设置）。
- 列表列出**全部** `assets` 行，包括：
  - 已引用（`asset_refs` 有行）；
  - 未引用（有本地字节、没有引用，GC 候选）；
  - 仅占位（`data IS NULL`，尚未下载/同步）。
- 每行显示：展示名（优先取正文 Markdown 链接文字里的原文件名；正文未物化/没有
  链接时回退 `附件-<hash8>.<ext>`）、媒体类型、字节大小、状态、引用次数，以及
  引用它的笔记标题（最多 3 个，其余显示「等 N 篇」）。
- 排序：已引用 → 未引用 → 仅占位（同组按内容哈希），便于先看正常附件、再看清理候选。
- **只读**：不提供删除/保存；删除仍走同一区域的「扫描 / 清理…」二次确认。
- **图片预览（2026-11-29）**：点击图片行（媒体类型 `image/*`、`application/octet-stream`
  或无媒体类型，且有本地字节）打开全窗口预览覆盖层：标题（展示名/媒体/大小）、
  等比 contain 的图片、关闭按钮；点击任意处或 `Esc` 关闭，列表保持打开。
  - 解码在 `cx.background_executor()` 上跑（主线程不读库/不解码），复用
    `editor::object_image::decode_image` 的预算与格式边界：PNG/JPEG/WebP/GIF 首帧；
  - SVG / PDF / 其它格式显示「不是可预览的图片」；字节损坏/超预算显示错误原文；
    本机没有字节显示「可能尚未同步」；
  - 预览状态带代次：关闭/切换行/关闭设置后，迟到的解码结果被丢弃；
  - 只按媒体类型粗筛，真实格式按字节判定（不信任扩展名，不执行 SVG）。

## 数据与代码

| 层 | 位置 | 说明 |
| --- | --- | --- |
| storage 只读 API | `crates/storage/src/read_api.rs` `list_asset_usage` | `list_assets` 全量 + `asset_refs JOIN notes` 的引用次数/标题 + 已物化正文链接文字；不加载 `data` |
| app 状态 | `crates/app/src/onboarding/attachment_list.rs` | 加载/失败/空态、摘要、展示名/媒体标签/状态、引用标题行；纯状态单测 |
| AppRoot | `crates/app/src/onboarding/app_root.rs` | 后台读取（代次防过期）、覆盖层渲染、Esc/遮罩/关闭、设置关闭时清理 |
| i18n | `crates/i18n/src/msg.rs` / `catalog.rs` | `settings.attachment_list.*` 中英文 |

### selector（测试用，业务不得依赖）

`settings-attachment-list-open`、`attachment-list-panel`、`attachment-list-list`、
`attachment-list-summary`、`attachment-list-count`、`attachment-list-loading`、
`attachment-list-empty`、`attachment-list-error`、`attachment-list-refresh`、
`attachment-list-close`、`attachment-row-<i>`；
预览：`attachment-preview-overlay`、`attachment-preview-panel`、
`attachment-preview-image`、`attachment-preview-status`、`attachment-preview-close`。

## 已知限制

- `assets` 表没有原文件名字段；展示名优先从已物化正文的 Markdown 链接文字恢复，
  正文未物化/链接缺失时才回退 `附件-<hash8>.<ext>`。
- 列表是只读视图；保存附件仍通过正文 `asset://` 链接点击（选择目录保存）。
- 不做分页/虚拟滚动；附件很多时一次性渲染全部行（首版可接受，后续按需优化）。
- 预览一次只解码一张，没有跨次缓存（关闭即释放）；大图按预算拒绝，不降采样。
- 预览不缩放/不平移：只有 contain 适配；需要看像素细节仍走正文图片的「放大」。
- 引用标题来自 `notes.title`；已删除笔记的历史引用仍可能显示标题。

## 验证

- `crates/storage`：`asset_store::tests::list_asset_usage_includes_all_assets_and_reference_titles`
- `crates/app` 单测：`onboarding::attachment_list::tests` 5 个（含可预览判定 +
  预览状态文案）
- `crates/app/tests/sync_ui_product.rs`：`local_vault_attachment_list_shows_all_assets`
  （真实本地库 + AppRoot 设置页 → 打开窗口 → 2 行 → 关闭）+
  `local_vault_attachment_list_previews_images`（插入真实 PNG → 点图片行 →
  后台解码 → 覆盖层出图 → 关闭后列表仍在）
