//! 首批迁移的固定 UI 文案（ADR 0020 P1）。
//!
//! 这一层是**渲染与测试共用的唯一取文案入口**：侧栏（菜单/重命名/导入/导出/
//! 拖放移动）/笔记历史覆盖层/回收站覆盖层/状态栏/编辑器右键菜单/
//! 编辑器对象占位（图片/画布/Mermaid）/表格工具条/复制提示/附件保存/链接错误与
//! 外部链接确认框/插入闸门/编辑器空态/设置页/模板/日记/仅本地/仓库名/Wiki 关系
//! 图谱/搜索浮层/同步面板/onboarding 页面的固定文案都从这里取，
//! 渲染代码不再出现中文字面量。这样：
//!
//! - 切换语言只需改全局 [`menghunote_i18n::set_mode`] + 重绘；
//! - headless 测试断言的就是渲染实际使用的字符串（不是另抄一份期望值）；
//! - 动态数据（笔记标题、路径、错误原文、同步状态行、未解析 target）**不经过这里**，
//!   原样展示。
//!
//! 未迁移清单一律写进 ADR 0020 §9.5，不在这里偷偷扩张。

use menghunote_i18n::{msg, t, t_count, t_with};

/// 构建期由 `crates/app/build.rs` 从 `Cargo.lock` 解析出的实际 `gpui-kit` 版本。
///
/// 关于页只能使用这个值，禁止在 catalog/渲染代码里手写 GPUI Kit 版本号。
pub const GPUI_KIT_VERSION: &str = env!("MENGHUNOTE_GPUI_KIT_VERSION");

// ---------------------------------------------------------------------------
// 侧栏
// ---------------------------------------------------------------------------

/// 侧栏标题「笔记」。
#[must_use]
pub fn sidebar_notes() -> String {
    t(msg::sidebar::NOTES)
}

/// 侧栏「＋ 笔记」。
#[must_use]
pub fn sidebar_new_note() -> String {
    t(msg::sidebar::NEW_NOTE)
}

/// 侧栏「＋ 文件夹」。
#[must_use]
pub fn sidebar_new_folder() -> String {
    t(msg::sidebar::NEW_FOLDER)
}

/// 侧栏「＋ 数据库」（新建 `.base` 表格文档）。
#[must_use]
pub fn sidebar_new_base() -> String {
    t(msg::sidebar::NEW_BASE)
}

/// 侧栏「画布」（新建 `.excalidraw` 画布笔记）。
#[must_use]
pub fn sidebar_new_drawing() -> String {
    t(msg::sidebar::NEW_DRAWING)
}

/// 侧栏「导出」。
#[must_use]
pub fn sidebar_export() -> String {
    t(msg::sidebar::EXPORT)
}

/// 侧栏「导出中…」。
#[must_use]
pub fn sidebar_exporting() -> String {
    t(msg::sidebar::EXPORTING)
}

/// 侧栏「图谱」入口。
#[must_use]
pub fn sidebar_graph() -> String {
    t(msg::sidebar::GRAPH)
}

/// 侧栏底部「⚙ 设置」。
#[must_use]
pub fn sidebar_settings() -> String {
    t(msg::sidebar::SETTINGS)
}

/// 反向链接面板标题（含数量；英文 `1 backlink` / `N backlinks`）。
#[must_use]
pub fn sidebar_backlinks(count: usize) -> String {
    t_count(
        msg::sidebar::BACKLINKS_ONE,
        msg::sidebar::BACKLINKS_OTHER,
        count as u64,
    )
}

/// 反向链接面板空态「没有反向链接」。
#[must_use]
pub fn sidebar_backlinks_empty() -> String {
    t(msg::sidebar::BACKLINKS_EMPTY)
}

// ---- 最左侧图标栏（ribbon）/ 侧栏排序 ----

/// ribbon「今日日记」。
#[must_use]
pub fn sidebar_ribbon_daily() -> String {
    t(msg::sidebar::RIBBON_DAILY)
}

/// ribbon「从模板新建」。
#[must_use]
pub fn sidebar_ribbon_template() -> String {
    t(msg::sidebar::RIBBON_TEMPLATE)
}

/// ribbon「图谱」。
#[must_use]
pub fn sidebar_ribbon_graph() -> String {
    t(msg::sidebar::RIBBON_GRAPH)
}

/// ribbon「搜索（Ctrl+K）」。
#[must_use]
pub fn sidebar_ribbon_search() -> String {
    t(msg::sidebar::RIBBON_SEARCH)
}

/// 侧栏排序按钮文字「排序」。
#[must_use]
pub fn sidebar_sort_title() -> String {
    t(msg::sidebar::SORT_TITLE)
}

/// 排序键展示名（菜单项与测试共用同一份文案）。
///
/// 参数是存储层的稳定短名（[`menghunote_storage::TreeSort::as_str`]），未知值原样返回，
/// 保证"加了排序键却没加翻译"不会 panic。
#[must_use]
pub fn sidebar_sort_label(key: &str) -> String {
    match key {
        "name_asc" => t(msg::sidebar::SORT_NAME_ASC),
        "name_desc" => t(msg::sidebar::SORT_NAME_DESC),
        "updated_newest" => t(msg::sidebar::SORT_UPDATED_NEWEST),
        "updated_oldest" => t(msg::sidebar::SORT_UPDATED_OLDEST),
        "created_newest" => t(msg::sidebar::SORT_CREATED_NEWEST),
        "created_oldest" => t(msg::sidebar::SORT_CREATED_OLDEST),
        other => other.to_owned(),
    }
}

// ---------------------------------------------------------------------------
// 侧栏（ADR 0020 §9.5「侧栏其它」）：右键菜单 / 重命名 / 导入 / 导出 / 新建 /
// 删除 / 拖放移动 / 结构门禁 / 反向链接来源
//
// 全部是固定文案；笔记标题、文件夹名、路径、错误原文、计数由调用方原样传入，
// 不翻译。中文与迁移前逐字一致。
// ---------------------------------------------------------------------------

/// 右键菜单「重命名」。
#[must_use]
pub fn sidebar_menu_rename() -> String {
    t(msg::sidebar::MENU_RENAME)
}

/// 右键菜单（目录 / 笔记）「新建笔记」。
#[must_use]
pub fn sidebar_menu_new_note() -> String {
    t(msg::sidebar::MENU_NEW_NOTE)
}

/// 右键菜单（目录）「新建文件夹」。
#[must_use]
pub fn sidebar_menu_new_folder() -> String {
    t(msg::sidebar::MENU_NEW_FOLDER)
}

/// 右键菜单「删除」。
#[must_use]
pub fn sidebar_menu_delete() -> String {
    t(msg::sidebar::MENU_DELETE)
}

/// 右键菜单二次确认态「确认删除」。
#[must_use]
pub fn sidebar_menu_confirm_delete() -> String {
    t(msg::sidebar::MENU_CONFIRM_DELETE)
}

/// 右键菜单二次确认态（目录）「确认删除文件夹」。
#[must_use]
pub fn sidebar_menu_confirm_delete_folder() -> String {
    t(msg::sidebar::MENU_CONFIRM_DELETE_FOLDER)
}

/// 重命名输入框错误：标题不能为空。
#[must_use]
pub fn sidebar_rename_blank_title() -> String {
    t(msg::sidebar::RENAME_BLANK_TITLE)
}

/// 重命名拒绝：同一文件夹里已有同名笔记（`duplicate` 是已有标题，不翻译）。
#[must_use]
pub fn sidebar_rename_duplicate(duplicate: &str) -> String {
    t_with(msg::sidebar::RENAME_DUPLICATE, &[("duplicate", duplicate)])
}

/// 重命名提示：会同时更新多少条 wiki 链接（英文单复数走 `t_count`）。
#[must_use]
pub fn sidebar_rename_links_pending(count: usize) -> String {
    t_count(
        msg::sidebar::RENAME_LINKS_PENDING_ONE,
        msg::sidebar::RENAME_LINKS_PENDING_OTHER,
        count as u64,
    )
}

/// 重命名成功但读取待更新链接失败（`title` 是新标题，不翻译）。
#[must_use]
pub fn sidebar_rename_links_read_failed(title: &str) -> String {
    t_with(msg::sidebar::RENAME_LINKS_READ_FAILED, &[("title", title)])
}

/// 重命名 + wiki 链接联动结果（篇/条/失败计数与「可重试」后缀都是动态值）。
#[must_use]
pub fn sidebar_rename_links_rewritten(
    title: &str,
    updated: usize,
    links: usize,
    failed: usize,
    retry: &str,
) -> String {
    t_with(
        msg::sidebar::RENAME_LINKS_REWRITTEN,
        &[
            ("title", title),
            ("updated", &updated.to_string()),
            ("links", &links.to_string()),
            ("failed", &failed.to_string()),
            ("retry", retry),
        ],
    )
}

/// 重命名时类型后缀改变（空串显示为「—」）：允许提交，但提醒笔记类型可能变化。
#[must_use]
pub fn sidebar_rename_suffix_changed(from: &str, to: &str) -> String {
    let from = if from.is_empty() { "—" } else { from };
    let to = if to.is_empty() { "—" } else { to };
    t_with(
        msg::sidebar::RENAME_SUFFIX_CHANGED,
        &[("from", from), ("to", to)],
    )
}

/// 链接联动失败篇数非零时的后缀「（可重试）」。
#[must_use]
pub fn sidebar_rename_retry_suffix() -> String {
    t(msg::sidebar::RENAME_RETRY_SUFFIX)
}

/// F2 重命名提示：先在左侧选中一行。
#[must_use]
pub fn sidebar_rename_select_first() -> String {
    t(msg::sidebar::RENAME_SELECT_FIRST)
}

/// F2 重命名提示：选中的节点已不在列表里。
#[must_use]
pub fn sidebar_rename_selection_missing() -> String {
    t(msg::sidebar::RENAME_SELECTION_MISSING)
}

/// 粘贴/拖放导入成功提示（`source` 是来源短标签，来源本身不翻译）。
///
/// 附件个数决定英文单复数（`t_count_with`），字节/引用条数是动态值。
#[must_use]
pub fn sidebar_import_attachments(source: &str, items: usize, bytes: u64, refs: usize) -> String {
    let bytes = bytes.to_string();
    let refs = refs.to_string();
    t_count_with(
        msg::sidebar::IMPORT_ATTACHMENTS_ONE,
        msg::sidebar::IMPORT_ATTACHMENTS_OTHER,
        items as u64,
        &[("source", source), ("bytes", &bytes), ("refs", &refs)],
    )
}

/// 粘贴/拖放导入失败提示（`reason` 是编辑器给出的错误原文，不翻译）。
#[must_use]
pub fn sidebar_import_failed(source: &str, reason: &str) -> String {
    t_with(
        msg::sidebar::IMPORT_FAILED,
        &[("source", source), ("reason", reason)],
    )
}

/// 导入外部 `.base` 成功（`title` 是最终标题，不翻译）。
#[must_use]
pub fn sidebar_import_base_imported(title: &str) -> String {
    t_with(msg::sidebar::IMPORT_BASE_IMPORTED, &[("title", title)])
}

/// 导入外部 `.base` 失败（`error` 是错误原文，不翻译）。
#[must_use]
pub fn sidebar_import_base_failed(error: &str) -> String {
    t_with(msg::sidebar::IMPORT_BASE_FAILED, &[("error", error)])
}

/// 一次拖入多个 `.base` 且全部成功（英文单复数走 `t_count`）。
#[must_use]
pub fn sidebar_import_base_batch(imported: usize) -> String {
    t_count(
        msg::sidebar::IMPORT_BASE_BATCH_ONE,
        msg::sidebar::IMPORT_BASE_BATCH_OTHER,
        imported as u64,
    )
}

/// 一次拖入多个 `.base` 且部分失败。
#[must_use]
pub fn sidebar_import_base_batch_mixed(imported: usize, failed: usize) -> String {
    t_with(
        msg::sidebar::IMPORT_BASE_BATCH_MIXED,
        &[
            ("imported", &imported.to_string()),
            ("failed", &failed.to_string()),
        ],
    )
}

/// 导出提示：上一次导出还没结束。
#[must_use]
pub fn sidebar_export_in_progress() -> String {
    t(msg::sidebar::EXPORT_IN_PROGRESS)
}

/// 导出提示：找不到库所在目录。
#[must_use]
pub fn sidebar_export_no_vault_dir() -> String {
    t(msg::sidebar::EXPORT_NO_VAULT_DIR)
}

/// 导出提示：正在导出…。
#[must_use]
pub fn sidebar_export_starting() -> String {
    t(msg::sidebar::EXPORT_STARTING)
}

/// 导出失败：建导出目录失败（`path` / `error` 是动态值）。
#[must_use]
pub fn sidebar_export_create_dir_failed(path: &str, error: &str) -> String {
    t_with(
        msg::sidebar::EXPORT_CREATE_DIR_FAILED,
        &[("path", path), ("error", error)],
    )
}

/// 导出失败（`error` 是错误原文）。
#[must_use]
pub fn sidebar_export_failed(error: &str) -> String {
    t_with(msg::sidebar::EXPORT_FAILED, &[("error", error)])
}

/// 导出完成：成功篇数 + 目标目录（篇数决定英文单复数，路径是动态值）。
#[must_use]
pub fn sidebar_export_done(count: usize, path: &str) -> String {
    t_count_with(
        msg::sidebar::EXPORT_DONE_ONE,
        msg::sidebar::EXPORT_DONE_OTHER,
        count as u64,
        &[("path", path)],
    )
}

/// 导出完成但有失败条目（篇数 / 路径 / 失败条数都是动态值）。
#[must_use]
pub fn sidebar_export_done_with_failures(count: usize, path: &str, failed: usize) -> String {
    let failed = failed.to_string();
    t_count_with(
        msg::sidebar::EXPORT_DONE_WITH_FAILURES_ONE,
        msg::sidebar::EXPORT_DONE_WITH_FAILURES_OTHER,
        count as u64,
        &[("path", path), ("failed", &failed)],
    )
}

/// 新建成功但列表投影暂时看不到（稍后刷新）。
#[must_use]
pub fn sidebar_create_not_visible() -> String {
    t(msg::sidebar::CREATE_NOT_VISIBLE)
}

/// 新建 `.base` 表格并打开成功（`title` 是最终标题）。
#[must_use]
pub fn sidebar_create_base_created(title: &str) -> String {
    t_with(msg::sidebar::CREATE_BASE_CREATED, &[("title", title)])
}

/// 删除文件夹结果（无笔记）。
#[must_use]
pub fn sidebar_delete_folder(title: &str) -> String {
    t_with(msg::sidebar::DELETE_FOLDER, &[("title", title)])
}

/// 删除文件夹结果（`notes` 篇笔记一起进了回收站；篇数决定英文单复数）。
#[must_use]
pub fn sidebar_delete_folder_with_notes(title: &str, notes: usize) -> String {
    t_count_with(
        msg::sidebar::DELETE_FOLDER_WITH_NOTES_ONE,
        msg::sidebar::DELETE_FOLDER_WITH_NOTES_OTHER,
        notes as u64,
        &[("title", title)],
    )
}

/// 删除文件夹失败：侧栏树里找不到该目录。
#[must_use]
pub fn sidebar_delete_folder_missing() -> String {
    t(msg::sidebar::DELETE_FOLDER_MISSING)
}

/// 删除前正文没排空：保存未完成，稍后再删除。
#[must_use]
pub fn sidebar_delete_save_pending() -> String {
    t(msg::sidebar::DELETE_SAVE_PENDING)
}

/// 拖放移动：要移动的节点已不在列表里。
#[must_use]
pub fn sidebar_move_node_missing() -> String {
    t(msg::sidebar::MOVE_NODE_MISSING)
}

/// 拖放移动：目标文件夹已不存在。
#[must_use]
pub fn sidebar_move_target_missing() -> String {
    t(msg::sidebar::MOVE_TARGET_MISSING)
}

/// 拖放移动拒绝：目标不是文件夹（`title` 是目标标题）。
#[must_use]
pub fn sidebar_move_not_folder(title: &str) -> String {
    t_with(msg::sidebar::MOVE_NOT_FOLDER, &[("title", title)])
}

/// 拖放移动拒绝：不能拖到自己上面。
#[must_use]
pub fn sidebar_move_onto_self() -> String {
    t(msg::sidebar::MOVE_ONTO_SELF)
}

/// 拖放移动拒绝：不能移进自己的子文件夹（`title` 是被拖节点标题）。
#[must_use]
pub fn sidebar_move_into_descendant(title: &str) -> String {
    t_with(msg::sidebar::MOVE_INTO_DESCENDANT, &[("title", title)])
}

/// 拖放移动：节点已经在该位置（`title` 是节点标题）。
#[must_use]
pub fn sidebar_move_already_there(title: &str) -> String {
    t_with(msg::sidebar::MOVE_ALREADY_THERE, &[("title", title)])
}

/// 拖放移动拒绝：目标文件夹已有同名笔记（`duplicate` 是已有标题）。
#[must_use]
pub fn sidebar_move_duplicate(duplicate: &str) -> String {
    t_with(msg::sidebar::MOVE_DUPLICATE, &[("duplicate", duplicate)])
}

/// 多选拖放：选中的节点都已经在该位置。
#[must_use]
pub fn sidebar_move_all_there() -> String {
    t(msg::sidebar::MOVE_ALL_THERE)
}

/// 多选拖放拒绝：批次内两篇同名（`title` 是撞名标题）。
#[must_use]
pub fn sidebar_move_batch_duplicate(title: &str) -> String {
    t_with(msg::sidebar::MOVE_BATCH_DUPLICATE, &[("title", title)])
}

/// 批量移动结果（`count` 是移动项数；英文单复数走 `t_count`）。
#[must_use]
pub fn sidebar_move_moved(count: usize) -> String {
    t_count(
        msg::sidebar::MOVE_MOVED_ONE,
        msg::sidebar::MOVE_MOVED_OTHER,
        count as u64,
    )
}

/// 结构写入门禁：同步进行中，稍后再改结构。
#[must_use]
pub fn sidebar_structure_sync_frozen() -> String {
    t(msg::sidebar::STRUCTURE_SYNC_FROZEN)
}

/// 读取侧栏树失败。
#[must_use]
pub fn sidebar_tree_load_failed() -> String {
    t(msg::sidebar::TREE_LOAD_FAILED)
}

/// 反向链接面板：来源笔记已不存在。
#[must_use]
pub fn sidebar_backlinks_source_missing() -> String {
    t(msg::sidebar::BACKLINKS_SOURCE_MISSING)
}

// ---------------------------------------------------------------------------
// 状态栏
// ---------------------------------------------------------------------------

/// 状态栏「反向链接 N」（英文单复数同 [`sidebar_backlinks`]）。
#[must_use]
pub fn status_backlinks(count: usize) -> String {
    t_count(
        msg::status::BACKLINKS_ONE,
        msg::status::BACKLINKS_OTHER,
        count as u64,
    )
}

/// 状态栏同步前缀：「同步：{status}」。
///
/// `status` 是同步 worker 产出的**动态状态行**（本切片不翻译，原样嵌入）。
#[must_use]
pub fn status_sync(status: &str) -> String {
    t_with(msg::status::SYNC, &[("status", status)])
}

/// 状态栏「同步：需处理」。
#[must_use]
pub fn status_sync_attention() -> String {
    t(msg::status::SYNC_ATTENTION)
}

// ---------------------------------------------------------------------------
// 编辑器右键菜单
// ---------------------------------------------------------------------------

/// 右键菜单分组标题「插入」。
#[must_use]
pub fn editor_menu_insert() -> String {
    t(msg::editor_menu::INSERT)
}

/// 右键菜单「表格」。
#[must_use]
pub fn editor_menu_table() -> String {
    t(msg::editor_menu::TABLE)
}

/// 链接菜单「打开链接」。
#[must_use]
pub fn editor_menu_open_link() -> String {
    t(msg::editor_menu::OPEN_LINK)
}

/// 链接菜单「复制链接」。
#[must_use]
pub fn editor_menu_copy_link() -> String {
    t(msg::editor_menu::COPY_LINK)
}

/// 链接菜单「复制 Markdown」。
#[must_use]
pub fn editor_menu_copy_markdown() -> String {
    t(msg::editor_menu::COPY_MARKDOWN)
}

/// 右键菜单「剪切」。
#[must_use]
pub fn editor_menu_cut() -> String {
    t(msg::editor_menu::CUT)
}

/// 右键菜单「复制」。
#[must_use]
pub fn editor_menu_copy() -> String {
    t(msg::editor_menu::COPY)
}

/// 右键菜单「粘贴」。
#[must_use]
pub fn editor_menu_paste() -> String {
    t(msg::editor_menu::PASTE)
}

/// 右键菜单「全选」。
#[must_use]
pub fn editor_menu_select_all() -> String {
    t(msg::editor_menu::SELECT_ALL)
}

// ---------------------------------------------------------------------------
// 编辑器：对象状态占位 / 表格工具条 / 复制提示 / 附件 / 链接 / 插入 / 空态
//
// 固定文案；对象文字（alt/alias）、路径、标题、错误原文、数字由调用方原样
// 传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5「编辑器」）。
// ---------------------------------------------------------------------------

/// 图片 Object 占位：加载中。
#[must_use]
pub fn editor_image_loading() -> String {
    t(msg::editor_image::LOADING)
}

/// 图片 Object 占位：缺失或待同步。
#[must_use]
pub fn editor_image_missing() -> String {
    t(msg::editor_image::MISSING)
}

/// 图片 Object 占位：无法预览。
#[must_use]
pub fn editor_image_failed() -> String {
    t(msg::editor_image::FAILED)
}

/// 画布 Object 占位：预览加载中。
#[must_use]
pub fn editor_canvas_loading() -> String {
    t(msg::editor_canvas::LOADING)
}

/// 画布 Object 占位：画布笔记不存在。
#[must_use]
pub fn editor_canvas_missing() -> String {
    t(msg::editor_canvas::MISSING)
}

/// 画布 Object 占位：预览失败。
#[must_use]
pub fn editor_canvas_failed() -> String {
    t(msg::editor_canvas::FAILED)
}

/// Mermaid Object 占位：等待光标移出后渲染。
#[must_use]
pub fn editor_mermaid_waiting() -> String {
    t(msg::editor_mermaid::WAITING)
}

/// Mermaid Object 占位：渲染中。
#[must_use]
pub fn editor_mermaid_loading() -> String {
    t(msg::editor_mermaid::LOADING)
}

/// Mermaid Object 占位：渲染失败。
#[must_use]
pub fn editor_mermaid_failed() -> String {
    t(msg::editor_mermaid::FAILED)
}

/// 表格结构动作日志名「加行」。
#[must_use]
pub fn editor_table_add_row() -> String {
    t(msg::editor_table::ADD_ROW)
}

/// 表格结构动作日志名「加列」。
#[must_use]
pub fn editor_table_add_column() -> String {
    t(msg::editor_table::ADD_COLUMN)
}

/// 表格工具条「删除行」。
#[must_use]
pub fn editor_table_delete_row() -> String {
    t(msg::editor_table::DELETE_ROW)
}

/// 表格工具条「删除列」。
#[must_use]
pub fn editor_table_delete_column() -> String {
    t(msg::editor_table::DELETE_COLUMN)
}

/// 表格工具条「+ 行」。
#[must_use]
pub fn editor_table_insert_row() -> String {
    t(msg::editor_table::INSERT_ROW)
}

/// 表格工具条「+ 列」。
#[must_use]
pub fn editor_table_insert_column() -> String {
    t(msg::editor_table::INSERT_COLUMN)
}

/// 复制链接成功 notice。
#[must_use]
pub fn editor_copy_link() -> String {
    t(msg::editor_copy::LINK)
}

/// 复制 Markdown 成功 notice。
#[must_use]
pub fn editor_copy_markdown() -> String {
    t(msg::editor_copy::MARKDOWN)
}

/// 复制图片成功 notice。
#[must_use]
pub fn editor_copy_image() -> String {
    t(msg::editor_copy::IMAGE)
}

/// 复制代码成功 notice。
#[must_use]
pub fn editor_copy_code() -> String {
    t(msg::editor_copy::CODE)
}

/// 附件链接非法（`asset://` 哈希格式不对）。
#[must_use]
pub fn editor_attachment_invalid_link() -> String {
    t(msg::editor_attachment::INVALID_LINK)
}

/// 保存附件的目录选择框标题。
#[must_use]
pub fn editor_attachment_pick_folder() -> String {
    t(msg::editor_attachment::PICK_FOLDER)
}

/// 附件已保存（`actual` 是落盘后的实际文件名）。
#[must_use]
pub fn editor_attachment_saved(actual: &str) -> String {
    t_with(msg::editor_attachment::SAVED, &[("actual", actual)])
}

/// 附件字节尚未下载到本机。
#[must_use]
pub fn editor_attachment_not_downloaded() -> String {
    t(msg::editor_attachment::NOT_DOWNLOADED)
}

/// 保存附件失败（`error` 是错误原文，不翻译）。
#[must_use]
pub fn editor_attachment_save_failed(error: &str) -> String {
    t_with(msg::editor_attachment::SAVE_FAILED, &[("error", error)])
}

/// 链接目标为空。
#[must_use]
pub fn editor_link_target_empty() -> String {
    t(msg::editor_link::TARGET_EMPTY)
}

/// 链接标题为空。
#[must_use]
pub fn editor_link_heading_empty() -> String {
    t(msg::editor_link::HEADING_EMPTY)
}

/// 未找到标题（`wanted` 是用户链接里的标题原文）。
#[must_use]
pub fn editor_link_heading_not_found(wanted: &str) -> String {
    t_with(msg::editor_link::HEADING_NOT_FOUND, &[("wanted", wanted)])
}

/// 构造链接改写请求失败（`error` 是错误原文）。
#[must_use]
pub fn editor_link_rewrite_compose_failed(error: &str) -> String {
    t_with(
        msg::editor_link::REWRITE_COMPOSE_FAILED,
        &[("error", error)],
    )
}

/// 链接改写请求未被受理。
#[must_use]
pub fn editor_link_rewrite_not_accepted() -> String {
    t(msg::editor_link::REWRITE_NOT_ACCEPTED)
}

/// 链接改写被拒（`reason` 是拒绝原因原文）。
#[must_use]
pub fn editor_link_rewrite_denied(reason: &str) -> String {
    t_with(msg::editor_link::REWRITE_DENIED, &[("reason", reason)])
}

/// 外部链接确认框标题。
#[must_use]
pub fn editor_link_confirm_title() -> String {
    t(msg::editor_link::CONFIRM_TITLE)
}

/// 外部链接确认框「取消」。
#[must_use]
pub fn editor_link_confirm_cancel() -> String {
    t(msg::editor_link::CONFIRM_CANCEL)
}

/// 外部链接确认框「打开」。
#[must_use]
pub fn editor_link_confirm_open() -> String {
    t(msg::editor_link::CONFIRM_OPEN)
}

/// 外部链接确认框「目标：<target>」（`target` 已由调用方裁成 scheme[:host]）。
#[must_use]
pub fn editor_link_confirm_target(target: &str) -> String {
    t_with(msg::editor_link::CONFIRM_TARGET, &[("target", target)])
}

/// 外部链接确认框「记住此 scheme（仅本机）」。
#[must_use]
pub fn editor_link_confirm_remember() -> String {
    t(msg::editor_link::CONFIRM_REMEMBER)
}

/// 链接改写闸门：同步持闸中，未改写当前笔记。
#[must_use]
pub fn editor_insert_sync_gate_rewrite() -> String {
    t(msg::editor_insert::SYNC_GATE_REWRITE)
}

/// 链接改写闸门：输入法组合中，未改写当前笔记。
#[must_use]
pub fn editor_insert_ime_rewrite() -> String {
    t(msg::editor_insert::IME_REWRITE)
}

/// 粘贴/拖放闸门：同步持闸中。
#[must_use]
pub fn editor_insert_sync_gate_paste() -> String {
    t(msg::editor_insert::SYNC_GATE_PASTE)
}

/// 粘贴/拖放闸门：输入法组合中。
#[must_use]
pub fn editor_insert_ime_paste() -> String {
    t(msg::editor_insert::IME_PASTE)
}

/// 粘贴/拖放闸门：单元格编辑中。
#[must_use]
pub fn editor_insert_cell_edit() -> String {
    t(msg::editor_insert::CELL_EDIT)
}

/// 剪贴板里没有可插入的内容。
#[must_use]
pub fn editor_insert_clipboard_empty() -> String {
    t(msg::editor_insert::CLIPBOARD_EMPTY)
}

/// 插入点已变化，请重试。
#[must_use]
pub fn editor_insert_anchor_changed() -> String {
    t(msg::editor_insert::ANCHOR_CHANGED)
}

/// 插入失败（`error` 是错误原文）。
#[must_use]
pub fn editor_insert_failed(error: &str) -> String {
    t_with(msg::editor_insert::FAILED, &[("error", error)])
}

/// 插入被拒（`reason` 是拒绝原因原文）。
#[must_use]
pub fn editor_insert_rejected(reason: &str) -> String {
    t_with(msg::editor_insert::REJECTED, &[("reason", reason)])
}

/// 插入基准过期（`live_rev` 是当前 live 版本号）。
#[must_use]
pub fn editor_insert_stale(live_rev: u64) -> String {
    t_with(
        msg::editor_insert::STALE,
        &[("live_rev", &live_rev.to_string())],
    )
}

/// 插入未生效（输入被冻结或编辑请求为空）。
#[must_use]
pub fn editor_insert_not_applied() -> String {
    t(msg::editor_insert::NOT_APPLIED)
}

/// 编辑器空态「没有打开的笔记（从左侧选一篇）」。
#[must_use]
pub fn editor_empty_no_note() -> String {
    t(msg::editor_empty::NO_NOTE)
}

// ---------------------------------------------------------------------------
// 画布笔记（`.excalidraw`）+ Excalidraw 覆盖层
// ---------------------------------------------------------------------------

/// 覆盖层顶部 bar 标题「画布 · <标题>」。
#[must_use]
pub fn drawing_bar_title(title: &str) -> String {
    t_with(msg::drawing::BAR_TITLE, &[("title", title)])
}

/// 覆盖层「保存并关闭」。
#[must_use]
pub fn drawing_save() -> String {
    t(msg::drawing::SAVE)
}

/// 覆盖层「关闭（不保存）」。
#[must_use]
pub fn drawing_close() -> String {
    t(msg::drawing::CLOSE)
}

/// 画布手写模式开关文案。
#[must_use]
pub fn drawing_handwriting(enabled: bool) -> String {
    t(if enabled {
        msg::drawing::HANDWRITING_ON
    } else {
        msg::drawing::HANDWRITING_OFF
    })
}

/// 保存成功提示。
#[must_use]
pub fn drawing_saved() -> String {
    t(msg::drawing::SAVED)
}

/// 保存失败提示（`reason` 是错误原文，不翻译）。
#[must_use]
pub fn drawing_save_failed(reason: &str) -> String {
    t_with(msg::drawing::SAVE_FAILED, &[("reason", reason)])
}

/// 画布在别处被更新、而本机还有未保存改动时的提示。
#[must_use]
pub fn drawing_remote_conflict() -> String {
    t(msg::drawing::REMOTE_CONFLICT)
}

/// 画布关闭后的占位标题（**不显示 JSON 源码**）。
#[must_use]
pub fn drawing_placeholder() -> String {
    t(msg::drawing::PLACEHOLDER)
}

/// 画布关闭后的占位说明。
#[must_use]
pub fn drawing_placeholder_hint() -> String {
    t(msg::drawing::PLACEHOLDER_HINT)
}

/// 占位页「打开画布」。
#[must_use]
pub fn drawing_open() -> String {
    t(msg::drawing::OPEN)
}

// ---------------------------------------------------------------------------
// 设置页（AppShell 与 AppRoot 共用）
// ---------------------------------------------------------------------------

/// AppShell 同步设置页标题「设置 · 同步」。
#[must_use]
pub fn settings_sync_title() -> String {
    t(msg::settings::SYNC_TITLE)
}

/// 产品构建里同步面板的中性标题「同步面板」（**不含 DEV 标注**）。
#[must_use]
pub fn settings_sync_panel_title() -> String {
    t(msg::settings::SYNC_PANEL_TITLE)
}

/// 同步分类里没有可用面板时的说明。
#[must_use]
pub fn settings_sync_unavailable() -> String {
    t(msg::settings::SYNC_UNAVAILABLE)
}

/// 设置页「关闭」。
#[must_use]
pub fn settings_close() -> String {
    t(msg::settings::CLOSE)
}

/// 设置页「保存模式/relay（重启后生效）」。
#[must_use]
pub fn settings_save() -> String {
    t(msg::settings::SAVE)
}

/// 设置页「关闭（不保存）」。
#[must_use]
pub fn settings_close_without_save() -> String {
    t(msg::settings::CLOSE_WITHOUT_SAVE)
}

/// 设置页错误区没有错误时的占位「无错误」。
#[must_use]
pub fn settings_error_none() -> String {
    t(msg::settings::ERROR_NONE)
}

/// 设置页默认提示（保存后重启生效/秘密不要分享）。
#[must_use]
pub fn settings_notice_default() -> String {
    t(msg::settings::NOTICE_DEFAULT)
}

/// 没有 active 实例时的内联提示。
#[must_use]
pub fn settings_no_active_hint() -> String {
    t(msg::settings::NO_ACTIVE_HINT)
}

/// 保存时没有 active 实例的内联错误。
#[must_use]
pub fn settings_no_active_save_error() -> String {
    t(msg::settings::NO_ACTIVE_SAVE_ERROR)
}

/// 配置里还没有实例时的提示。
#[must_use]
pub fn settings_no_instances_hint() -> String {
    t(msg::settings::NO_INSTANCES_HINT)
}

/// 实例列表区标题。
#[must_use]
pub fn settings_instances_title() -> String {
    t(msg::settings::INSTANCES_TITLE)
}

/// relay 模式与地址区标题。
#[must_use]
pub fn settings_relay_title() -> String {
    t(msg::settings::RELAY_TITLE)
}

/// relay 模式的只读自动识别说明（设置页顶部；不再有可点选项）。
#[must_use]
pub fn settings_relay_auto_mode() -> String {
    t(msg::settings::RELAY_AUTO_MODE)
}

/// `local_dev` 模式的约束提示。
#[must_use]
pub fn settings_relay_local_hint() -> String {
    t(msg::settings::RELAY_LOCAL_HINT)
}

/// `remote_tls` 模式的约束提示。
#[must_use]
pub fn settings_relay_remote_hint() -> String {
    t(msg::settings::RELAY_REMOTE_HINT)
}

/// 开发警示条（`DEV ONLY · 开发同步…`）：**只在 `dev-sync` 构建渲染**
///（AppRoot 各页顶部；产品构建不挂这个节点）。
#[must_use]
pub fn settings_sync_dev_banner() -> String {
    t(msg::settings::SYNC_DEV_BANNER)
}

/// 「设为默认」按钮。
#[must_use]
pub fn settings_set_active() -> String {
    t(msg::settings::SET_ACTIVE)
}

/// 「当前默认」按钮（已 active）。
#[must_use]
pub fn settings_active_now() -> String {
    t(msg::settings::ACTIVE_NOW)
}

/// 实例角色「实例」。
#[must_use]
pub fn settings_instance() -> String {
    t(msg::settings::INSTANCE)
}

/// 实例行标题：`{role} · 本机实例 {id}`（`role` 由上面两个函数给出）。
#[must_use]
pub fn settings_instance_row(role: &str, id: &str) -> String {
    t_with(msg::settings::INSTANCE_ROW, &[("role", role), ("id", id)])
}

/// 「复制」按钮。
#[must_use]
pub fn settings_copy() -> String {
    t(msg::settings::COPY)
}

/// 公开信息区标题。
#[must_use]
pub fn settings_public_title() -> String {
    t(msg::settings::PUBLIC_TITLE)
}

/// 安全指纹区标题。
#[must_use]
pub fn settings_fingerprint_title() -> String {
    t(msg::settings::FINGERPRINT_TITLE)
}

/// 尚未打开实例时的指纹占位。
#[must_use]
pub fn settings_fingerprint_unopened() -> String {
    t(msg::settings::FINGERPRINT_UNOPENED)
}

/// 安全暂停后的「我已核对，重试同步」按钮（只清内存暂停，不清 pin/信任）。
#[must_use]
pub fn settings_security_retry() -> String {
    t(msg::settings::SECURITY_RETRY)
}

/// 同步分类里的「同步日志…」入口（打开日志覆盖层）。
#[must_use]
pub fn settings_sync_log_open() -> String {
    t(msg::settings::SYNC_LOG_OPEN)
}

/// 同步日志覆盖层标题。
#[must_use]
pub fn settings_sync_log_title() -> String {
    t(msg::settings::SYNC_LOG_TITLE)
}

/// 同步日志覆盖层说明（进程内/脱敏/stderr）。
#[must_use]
pub fn settings_sync_log_hint() -> String {
    t(msg::settings::SYNC_LOG_HINT)
}

/// 同步日志空态。
#[must_use]
pub fn settings_sync_log_empty() -> String {
    t(msg::settings::SYNC_LOG_EMPTY)
}

/// 日志等级筛选：全部。
#[must_use]
pub fn settings_sync_log_level_all() -> String {
    t(msg::settings::SYNC_LOG_LEVEL_ALL)
}

/// 日志等级筛选：信息。
#[must_use]
pub fn settings_sync_log_level_info() -> String {
    t(msg::settings::SYNC_LOG_LEVEL_INFO)
}

/// 日志等级筛选：警告。
#[must_use]
pub fn settings_sync_log_level_warn() -> String {
    t(msg::settings::SYNC_LOG_LEVEL_WARN)
}

/// 日志等级筛选：错误。
#[must_use]
pub fn settings_sync_log_level_error() -> String {
    t(msg::settings::SYNC_LOG_LEVEL_ERROR)
}

/// 日志覆盖层「刷新」。
#[must_use]
pub fn settings_sync_log_refresh() -> String {
    t(msg::settings::SYNC_LOG_REFRESH)
}

/// 日志覆盖层「复制全部」。
#[must_use]
pub fn settings_sync_log_copy() -> String {
    t(msg::settings::SYNC_LOG_COPY)
}

/// 复制成功提示。
#[must_use]
pub fn settings_sync_log_copied() -> String {
    t(msg::settings::SYNC_LOG_COPIED)
}

/// 日志覆盖层「关闭」。
#[must_use]
pub fn settings_sync_log_close() -> String {
    t(msg::settings::SYNC_LOG_CLOSE)
}

/// 仓库大小行（数字/单位由调用方格式化，固定标签走 i18n）。
#[must_use]
pub fn settings_vault_size_line(
    db: &str,
    wal: &str,
    assets: &str,
    outbox: u64,
    inbox: u64,
) -> String {
    let outbox = outbox.to_string();
    let inbox = inbox.to_string();
    t_with(
        msg::settings::VAULT_SIZE_LINE,
        &[
            ("db", db),
            ("wal", wal),
            ("assets", assets),
            ("outbox", &outbox),
            ("inbox", &inbox),
        ],
    )
}

/// 仓库大小不可用时的占位文案。
#[must_use]
pub fn settings_vault_size_unavailable() -> String {
    t(msg::settings::VAULT_SIZE_UNAVAILABLE)
}

/// 设置页「未引用资产」标题。
#[must_use]
pub fn settings_asset_gc_title() -> String {
    t(msg::settings::ASSET_GC_TITLE)
}

/// 「未引用资产」说明（含宽限期天数）。
#[must_use]
pub fn settings_asset_gc_hint(days: i64) -> String {
    t_with(msg::settings::ASSET_GC_HINT, &[("days", &days.to_string())])
}

/// 「扫描」按钮。
#[must_use]
pub fn settings_asset_gc_scan() -> String {
    t(msg::settings::ASSET_GC_SCAN)
}

/// 「扫描中…」。
#[must_use]
pub fn settings_asset_gc_scanning() -> String {
    t(msg::settings::ASSET_GC_SCANNING)
}

/// 「清理中…」。
#[must_use]
pub fn settings_asset_gc_purging() -> String {
    t(msg::settings::ASSET_GC_PURGING)
}

/// 「清理…」按钮。
#[must_use]
pub fn settings_asset_gc_clean() -> String {
    t(msg::settings::ASSET_GC_CLEAN)
}

/// 「确认清理」。
#[must_use]
pub fn settings_asset_gc_confirm() -> String {
    t(msg::settings::ASSET_GC_CONFIRM)
}

/// 「取消」。
#[must_use]
pub fn settings_asset_gc_cancel() -> String {
    t(msg::settings::ASSET_GC_CANCEL)
}

/// 没有未引用资产。
#[must_use]
pub fn settings_asset_gc_empty() -> String {
    t(msg::settings::ASSET_GC_EMPTY)
}

/// 计划摘要（候选/可立即清理/宽限期）。
#[must_use]
pub fn settings_asset_gc_plan(
    count: u64,
    bytes: &str,
    eligible: u64,
    eligible_bytes: &str,
    within: u64,
) -> String {
    let count = count.to_string();
    let eligible = eligible.to_string();
    let within = within.to_string();
    t_with(
        msg::settings::ASSET_GC_PLAN,
        &[
            ("count", &count),
            ("bytes", bytes),
            ("eligible", &eligible),
            ("eligible_bytes", eligible_bytes),
            ("within", &within),
        ],
    )
}

/// 清理完成摘要。
#[must_use]
pub fn settings_asset_gc_done(count: u64, bytes: &str) -> String {
    let count = count.to_string();
    t_with(
        msg::settings::ASSET_GC_DONE,
        &[("count", &count), ("bytes", bytes)],
    )
}

/// 首次扫描只标记时的摘要。
#[must_use]
pub fn settings_asset_gc_marked(count: u64, days: i64) -> String {
    let count = count.to_string();
    let days = days.to_string();
    t_with(
        msg::settings::ASSET_GC_MARKED,
        &[("count", &count), ("days", &days)],
    )
}

/// 保护根解析失败（fail-closed）。
#[must_use]
pub fn settings_asset_gc_fail_closed() -> String {
    t(msg::settings::ASSET_GC_FAIL_CLOSED)
}

/// 清理失败（错误原文不翻译）。
#[must_use]
pub fn settings_asset_gc_error(reason: &str) -> String {
    t_with(msg::settings::ASSET_GC_ERROR, &[("reason", reason)])
}

/// 没有候选时的保护根明细（说明「附件列表里看得到但扫描没有候选」）。
#[must_use]
pub fn settings_asset_gc_protected(
    total: u64,
    refs: u64,
    versions: u64,
    sync: u64,
    baseline: u64,
    missing: u64,
) -> String {
    let total = total.to_string();
    let refs = refs.to_string();
    let versions = versions.to_string();
    let sync = sync.to_string();
    let baseline = baseline.to_string();
    let missing = missing.to_string();
    t_with(
        msg::settings::ASSET_GC_PROTECTED,
        &[
            ("total", &total),
            ("refs", &refs),
            ("versions", &versions),
            ("sync", &sync),
            ("baseline", &baseline),
            ("missing", &missing),
        ],
    )
}

/// 首次清理只标记（不删除）时的二次确认说明。
#[must_use]
pub fn settings_asset_gc_mark_only(count: u64, days: i64) -> String {
    let count = count.to_string();
    let days = days.to_string();
    t_with(
        msg::settings::ASSET_GC_MARK_ONLY,
        &[("count", &count), ("days", &days)],
    )
}

/// 「查看所有附件…」按钮。
#[must_use]
pub fn settings_attachment_list_open() -> String {
    t(msg::settings::ATTACHMENT_LIST_OPEN)
}

/// 全部附件窗口标题。
#[must_use]
pub fn settings_attachment_list_title() -> String {
    t(msg::settings::ATTACHMENT_LIST_TITLE)
}

/// 全部附件窗口说明。
#[must_use]
pub fn settings_attachment_list_hint() -> String {
    t(msg::settings::ATTACHMENT_LIST_HINT)
}

/// 「刷新」。
#[must_use]
pub fn settings_attachment_list_refresh() -> String {
    t(msg::settings::ATTACHMENT_LIST_REFRESH)
}

/// 「关闭」。
#[must_use]
pub fn settings_attachment_list_close() -> String {
    t(msg::settings::ATTACHMENT_LIST_CLOSE)
}

/// 读取附件列表。
#[must_use]
pub fn settings_attachment_list_loading() -> String {
    t(msg::settings::ATTACHMENT_LIST_LOADING)
}

/// 没有附件。
#[must_use]
pub fn settings_attachment_list_empty() -> String {
    t(msg::settings::ATTACHMENT_LIST_EMPTY)
}

/// 读取附件列表失败（错误原文不翻译）。
#[must_use]
pub fn settings_attachment_list_error(reason: &str) -> String {
    t_with(msg::settings::ATTACHMENT_LIST_ERROR, &[("reason", reason)])
}

/// 附件列表摘要。
#[must_use]
pub fn settings_attachment_list_summary(
    total: usize,
    bytes: &str,
    referenced: usize,
    unreferenced: usize,
    missing: usize,
) -> String {
    let total = total.to_string();
    let referenced = referenced.to_string();
    let unreferenced = unreferenced.to_string();
    let missing = missing.to_string();
    t_with(
        msg::settings::ATTACHMENT_LIST_SUMMARY,
        &[
            ("total", &total),
            ("bytes", bytes),
            ("referenced", &referenced),
            ("unreferenced", &unreferenced),
            ("missing", &missing),
        ],
    )
}

/// 已引用。
#[must_use]
pub fn settings_attachment_list_referenced() -> String {
    t(msg::settings::ATTACHMENT_LIST_REFERENCED)
}

/// 未引用。
#[must_use]
pub fn settings_attachment_list_unreferenced() -> String {
    t(msg::settings::ATTACHMENT_LIST_UNREFERENCED)
}

/// 仅占位（未下载）。
#[must_use]
pub fn settings_attachment_list_missing() -> String {
    t(msg::settings::ATTACHMENT_LIST_MISSING)
}

/// 未引用且已标记待清理。
#[must_use]
pub fn settings_attachment_list_orphan() -> String {
    t(msg::settings::ATTACHMENT_LIST_ORPHAN)
}

/// 引用次数。
#[must_use]
pub fn settings_attachment_list_refs(count: u64) -> String {
    let count = count.to_string();
    t_with(msg::settings::ATTACHMENT_LIST_REFS, &[("count", &count)])
}

/// 引用它的笔记标题。
#[must_use]
pub fn settings_attachment_list_notes(titles: &str) -> String {
    t_with(msg::settings::ATTACHMENT_LIST_NOTES, &[("titles", titles)])
}

/// 还有更多引用笔记。
#[must_use]
pub fn settings_attachment_list_more(count: usize) -> String {
    let count = count.to_string();
    t_with(msg::settings::ATTACHMENT_LIST_MORE, &[("count", &count)])
}

/// 附件没有原文件名时的显示名。
#[must_use]
pub fn settings_attachment_list_name(hash: &str) -> String {
    t_with(msg::settings::ATTACHMENT_LIST_NAME, &[("hash", hash)])
}

/// 媒体类型未知。
#[must_use]
pub fn settings_attachment_list_unknown() -> String {
    t(msg::settings::ATTACHMENT_LIST_UNKNOWN)
}

/// 附件预览标题。
#[must_use]
pub fn settings_attachment_preview_title() -> String {
    t(msg::settings::ATTACHMENT_PREVIEW_TITLE)
}

/// 附件预览关闭提示。
#[must_use]
pub fn settings_attachment_preview_hint() -> String {
    t(msg::settings::ATTACHMENT_PREVIEW_HINT)
}

/// 附件预览解码中。
#[must_use]
pub fn settings_attachment_preview_loading() -> String {
    t(msg::settings::ATTACHMENT_PREVIEW_LOADING)
}

/// 附件预览：不是可预览的图片。
#[must_use]
pub fn settings_attachment_preview_unsupported() -> String {
    t(msg::settings::ATTACHMENT_PREVIEW_UNSUPPORTED)
}

/// 附件预览失败（错误原文不翻译）。
#[must_use]
pub fn settings_attachment_preview_failed(reason: &str) -> String {
    t_with(
        msg::settings::ATTACHMENT_PREVIEW_FAILED,
        &[("reason", reason)],
    )
}

/// 附件预览：本机没有字节。
#[must_use]
pub fn settings_attachment_preview_missing() -> String {
    t(msg::settings::ATTACHMENT_PREVIEW_MISSING)
}

/// 附件预览「关闭」。
#[must_use]
pub fn settings_attachment_preview_close() -> String {
    t(msg::settings::ATTACHMENT_PREVIEW_CLOSE)
}

/// 实例未打开时的指纹占位。
#[must_use]
pub fn settings_fingerprint_instance_closed() -> String {
    t(msg::settings::FINGERPRINT_INSTANCE_CLOSED)
}

/// 实例未打开时的指纹占位（详细版：说明切换默认/保存模式只写配置）。
#[must_use]
pub fn settings_fingerprint_instance_closed_detail() -> String {
    t(msg::settings::FINGERPRINT_INSTANCE_CLOSED_DETAIL)
}

/// `vault_id` 只读行。
#[must_use]
pub fn settings_vault_id(id: &str) -> String {
    t_with(msg::settings::VAULT_ID, &[("id", id)])
}

/// `device_id` 只读行。
#[must_use]
pub fn settings_device_id(id: &str) -> String {
    t_with(msg::settings::DEVICE_ID, &[("id", id)])
}

/// 库文件路径只读行（路径本身不翻译）。
#[must_use]
pub fn settings_vault_path(path: &str) -> String {
    t_with(msg::settings::VAULT_PATH, &[("path", path)])
}

/// 「库路径」标签（复制公开值的 notice 里用；路径值本身不翻译）。
#[must_use]
pub fn settings_vault_path_label() -> String {
    t(msg::settings::VAULT_PATH_LABEL)
}

// ---------------------------------------------------------------------------
// 设置页剩余（管理仓库 / V2 实验区 / API 面 / 保存与复制提示 / 安全指纹）
// ---------------------------------------------------------------------------

/// 「管理仓库」覆盖层标题。
#[must_use]
pub fn settings_vault_manager_title() -> String {
    t(msg::settings::VAULT_MANAGER_TITLE)
}

/// 管理仓库空态（提示粘贴创建/邀请链接）。
#[must_use]
pub fn settings_vault_manager_empty() -> String {
    t(msg::settings::VAULT_MANAGER_EMPTY)
}

/// 实例行「打开」按钮。
#[must_use]
pub fn settings_vault_manager_open() -> String {
    t(msg::settings::VAULT_MANAGER_OPEN)
}

/// 实例行「已打开」按钮（当前打开的实例）。
#[must_use]
pub fn settings_vault_manager_opened() -> String {
    t(msg::settings::VAULT_MANAGER_OPENED)
}

/// 管理仓库「同步远程仓库…」按钮。
#[must_use]
pub fn settings_vault_manager_sync_remote() -> String {
    t(msg::settings::VAULT_MANAGER_SYNC_REMOTE)
}

/// 管理仓库「返回欢迎页」按钮。
#[must_use]
pub fn settings_vault_manager_back_welcome() -> String {
    t(msg::settings::VAULT_MANAGER_BACK_WELCOME)
}

/// 管理仓库说明行（切换/重命名语义）。
#[must_use]
pub fn settings_vault_manager_hint() -> String {
    t(msg::settings::VAULT_MANAGER_HINT)
}

/// 实例行次要信息：`API {api} · {mode} · vault_id {vault_id}`（值都是公开标识）。
#[must_use]
pub fn settings_vault_manager_row_meta(api: &str, mode: &str, vault_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_ROW_META,
        &[("api", api), ("mode", mode), ("vault_id", vault_id)],
    )
}

/// 配置读取失败（先按内存列表显示，不改写配置）。
#[must_use]
pub fn settings_vault_manager_config_read_failed(error: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_CONFIG_READ_FAILED,
        &[("error", error)],
    )
}

/// 实例不存在（配置没有被改动）。
#[must_use]
pub fn settings_vault_manager_instance_missing(instance_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_INSTANCE_MISSING,
        &[("instance_id", instance_id)],
    )
}

/// 实例不存在（提示重新打开管理仓库）。
#[must_use]
pub fn settings_vault_manager_instance_missing_reopen(instance_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_INSTANCE_MISSING_REOPEN,
        &[("instance_id", instance_id)],
    )
}

/// 重命名写盘失败（名称没有被改动）。
#[must_use]
pub fn settings_vault_manager_rename_save_failed(error: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_RENAME_SAVE_FAILED,
        &[("error", error)],
    )
}

/// 重命名成功（只改显示名）。
#[must_use]
pub fn settings_vault_manager_renamed(display: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_RENAMED,
        &[("display", display)],
    )
}

/// 清除自定义名称（显示回退目录名）。
#[must_use]
pub fn settings_vault_manager_rename_cleared(display: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_RENAME_CLEARED,
        &[("display", display)],
    )
}

/// 目标已是当前打开的 vault（管理仓库内的 no-op 提示）。
#[must_use]
pub fn settings_vault_manager_already_open(instance_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_ALREADY_OPEN,
        &[("instance_id", instance_id)],
    )
}

/// 目标已是当前打开的 vault（主界面的 no-op 提示）。
#[must_use]
pub fn settings_vault_manager_already_open_notice(instance_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_ALREADY_OPEN_NOTICE,
        &[("instance_id", instance_id)],
    )
}

/// 「设为默认」写盘失败（active 没有被改动）。
#[must_use]
pub fn settings_vault_manager_set_default_failed(error: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_SET_DEFAULT_FAILED,
        &[("error", error)],
    )
}

/// 「设为默认」但已经是默认实例。
#[must_use]
pub fn settings_vault_manager_already_default(instance_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_ALREADY_DEFAULT,
        &[("instance_id", instance_id)],
    )
}

/// 「设为默认」成功（重启后生效）。
#[must_use]
pub fn settings_vault_manager_default_set(instance_id: &str) -> String {
    t_with(
        msg::settings::VAULT_MANAGER_DEFAULT_SET,
        &[("instance_id", instance_id)],
    )
}

/// 「同步远程仓库…」入口提示（统一链接表单）。
#[must_use]
pub fn settings_vault_manager_sync_remote_notice() -> String {
    t(msg::settings::VAULT_MANAGER_SYNC_REMOTE_NOTICE)
}

/// 「返回欢迎页」结果提示。
#[must_use]
pub fn settings_vault_manager_back_welcome_notice() -> String {
    t(msg::settings::VAULT_MANAGER_BACK_WELCOME_NOTICE)
}

/// V2 管理区标题（已展开）。
#[must_use]
pub fn settings_v2_title_expanded() -> String {
    t(msg::settings::V2_TITLE_EXPANDED)
}

/// V2 管理区标题（默认收起）。
#[must_use]
pub fn settings_v2_title_collapsed() -> String {
    t(msg::settings::V2_TITLE_COLLAPSED)
}

/// V2 管理区「收起」。
#[must_use]
pub fn settings_v2_collapse() -> String {
    t(msg::settings::V2_COLLAPSE)
}

/// V2 管理区「展开」。
#[must_use]
pub fn settings_v2_expand() -> String {
    t(msg::settings::V2_EXPAND)
}

/// V2 管理面板不可用（没有真实库路径/管理执行体）。
#[must_use]
pub fn settings_v2_unavailable() -> String {
    t(msg::settings::V2_UNAVAILABLE)
}

/// API 面说明行（`{api}` / `{creation}` 是动态值）。
#[must_use]
pub fn settings_api_version_line(api: &str, creation: &str) -> String {
    t_with(
        msg::settings::API_VERSION_LINE,
        &[("api", api), ("creation", creation)],
    )
}

/// API 面：v1（setup secret 创建）。
#[must_use]
pub fn settings_api_version_v1_creation() -> String {
    t(msg::settings::API_VERSION_V1_CREATION)
}

/// API 面：v2（一次性票据创建）。
#[must_use]
pub fn settings_api_version_v2_creation() -> String {
    t(msg::settings::API_VERSION_V2_CREATION)
}

/// 保存时配置里找不到 active 实例。
#[must_use]
pub fn settings_save_instance_missing(instance_id: &str) -> String {
    t_with(
        msg::settings::SAVE_INSTANCE_MISSING,
        &[("instance_id", instance_id)],
    )
}

/// 配置保存失败（库/身份/pin 未改动）。
#[must_use]
pub fn settings_save_config_failed(error: &str) -> String {
    t_with(msg::settings::SAVE_CONFIG_FAILED, &[("error", error)])
}

/// relay 模式已保存（重启后生效）。
#[must_use]
pub fn settings_save_mode_saved(mode: &str) -> String {
    t_with(msg::settings::SAVE_MODE_SAVED, &[("mode", mode)])
}

/// relay 已保存（重启后生效）。
#[must_use]
pub fn settings_save_saved() -> String {
    t(msg::settings::SAVE_SAVED)
}

/// 复制公开值的 notice（`{label}` 是动态标签）。
#[must_use]
pub fn settings_copy_public_notice(label: &str) -> String {
    t_with(msg::settings::COPY_PUBLIC_NOTICE, &[("label", label)])
}

/// 安全指纹不可复制（设置面板未打开）。
#[must_use]
pub fn settings_copy_fingerprint_unavailable() -> String {
    t(msg::settings::COPY_FINGERPRINT_UNAVAILABLE)
}

/// 已复制安全指纹的 notice。
#[must_use]
pub fn settings_copy_fingerprint_notice() -> String {
    t(msg::settings::COPY_FINGERPRINT_NOTICE)
}

/// 安全暂停重试不可用（没有打开的实例）。
#[must_use]
pub fn settings_security_retry_unavailable() -> String {
    t(msg::settings::SECURITY_RETRY_UNAVAILABLE)
}

/// 安全暂停重试的结果 notice。
#[must_use]
pub fn settings_security_retry_notice() -> String {
    t(msg::settings::SECURITY_RETRY_NOTICE)
}

/// 错误类别行：安全暂停（类别名 + 说明都是动态值）。
#[must_use]
pub fn settings_security_category_paused(label: &str, hint: &str) -> String {
    t_with(
        msg::settings::SECURITY_CATEGORY_PAUSED,
        &[("label", label), ("hint", hint)],
    )
}

/// 错误类别行：无安全暂停。
#[must_use]
pub fn settings_security_category_none() -> String {
    t(msg::settings::SECURITY_CATEGORY_NONE)
}

/// 安全指纹区固定说明（换服务器/清 pin 都不自动发生）。
#[must_use]
pub fn settings_fingerprint_notice() -> String {
    t(msg::settings::FINGERPRINT_NOTICE)
}

/// 无 durable pin 时的固定文案（不提供自动信任）。
#[must_use]
pub fn settings_fingerprint_not_trusted() -> String {
    t(msg::settings::FINGERPRINT_NOT_TRUSTED)
}

/// 有 pin 时的标题行。
#[must_use]
pub fn settings_fingerprint_pin_headline() -> String {
    t(msg::settings::FINGERPRINT_PIN_HEADLINE)
}

/// pin 损坏时的标题行（`{detail}` 是错误原文）。
#[must_use]
pub fn settings_fingerprint_corrupt_headline(detail: &str) -> String {
    t_with(
        msg::settings::FINGERPRINT_CORRUPT_HEADLINE,
        &[("detail", detail)],
    )
}

/// 尚未读取 pin 时的标题行（`{detail}` 是原因原文）。
#[must_use]
pub fn settings_fingerprint_unavailable_headline(detail: &str) -> String {
    t_with(
        msg::settings::FINGERPRINT_UNAVAILABLE_HEADLINE,
        &[("detail", detail)],
    )
}

/// 「复制安全指纹（公开值）」按钮。
#[must_use]
pub fn settings_fingerprint_copy() -> String {
    t(msg::settings::FINGERPRINT_COPY)
}

/// 配置里的 vault_id 不是 32 位十六进制（无法读取 pin）。
#[must_use]
pub fn settings_fingerprint_invalid_vault_id() -> String {
    t(msg::settings::FINGERPRINT_INVALID_VAULT_ID)
}

/// 没有 record hash 时的明确下界说明。
#[must_use]
pub fn settings_fingerprint_no_record_hash() -> String {
    t(msg::settings::FINGERPRINT_NO_RECORD_HASH)
}

/// 没有 bootstrap 锚时的说明。
#[must_use]
pub fn settings_fingerprint_no_anchor() -> String {
    t(msg::settings::FINGERPRINT_NO_ANCHOR)
}

/// 指纹明细行标签：模式。
#[must_use]
pub fn settings_fingerprint_label_mode() -> String {
    t(msg::settings::FINGERPRINT_LABEL_MODE)
}

/// 指纹明细行标签：canonical origin。
#[must_use]
pub fn settings_fingerprint_label_origin() -> String {
    t(msg::settings::FINGERPRINT_LABEL_ORIGIN)
}

/// 指纹明细行标签：relay instance。
#[must_use]
pub fn settings_fingerprint_label_instance() -> String {
    t(msg::settings::FINGERPRINT_LABEL_INSTANCE)
}

/// 指纹明细行标签：control record。
#[must_use]
pub fn settings_fingerprint_label_record() -> String {
    t(msg::settings::FINGERPRINT_LABEL_RECORD)
}

/// 指纹明细行标签：bootstrap 锚。
#[must_use]
pub fn settings_fingerprint_label_bootstrap() -> String {
    t(msg::settings::FINGERPRINT_LABEL_BOOTSTRAP)
}

/// 指纹明细行「record」的值（rev/hash 是动态公开值）。
#[must_use]
pub fn settings_fingerprint_record_value(rev: u64, hash: &str) -> String {
    t_with(
        msg::settings::FINGERPRINT_RECORD_VALUE,
        &[("rev", &rev.to_string()), ("hash", hash)],
    )
}

/// 指纹明细行「bootstrap」的值（rev/epoch/log_id/hash 都是动态公开值）。
#[must_use]
pub fn settings_fingerprint_bootstrap_value(
    rev: u64,
    epoch: u64,
    log_id: &str,
    hash: &str,
) -> String {
    t_with(
        msg::settings::FINGERPRINT_BOOTSTRAP_VALUE,
        &[
            ("rev", &rev.to_string()),
            ("epoch", &epoch.to_string()),
            ("log_id", log_id),
            ("hash", hash),
        ],
    )
}

/// 复制按钮的完整公开文本（多行；不含任何秘密）。
#[must_use]
pub fn settings_fingerprint_copy_text(
    mode: &str,
    origin: &str,
    instance_id: &str,
    rev: u64,
    hash: &str,
) -> String {
    t_with(
        msg::settings::FINGERPRINT_COPY_TEXT,
        &[
            ("mode", mode),
            ("origin", origin),
            ("instance_id", instance_id),
            ("rev", &rev.to_string()),
            ("hash", hash),
        ],
    )
}

/// 复制文本里没有 record hash 时的占位。
#[must_use]
pub fn settings_fingerprint_copy_no_hash() -> String {
    t(msg::settings::FINGERPRINT_COPY_NO_HASH)
}

/// 复制文本里的 bootstrap 行。
#[must_use]
pub fn settings_fingerprint_copy_bootstrap(
    rev: u64,
    epoch: u64,
    log_id: &str,
    hash: &str,
) -> String {
    t_with(
        msg::settings::FINGERPRINT_COPY_BOOTSTRAP,
        &[
            ("rev", &rev.to_string()),
            ("epoch", &epoch.to_string()),
            ("log_id", log_id),
            ("hash", hash),
        ],
    )
}

/// 复制文本里没有 bootstrap 锚时的行。
#[must_use]
pub fn settings_fingerprint_copy_bootstrap_none() -> String {
    t(msg::settings::FINGERPRINT_COPY_BOOTSTRAP_NONE)
}

/// 复制文本：pin 损坏（`{detail}` 是错误原文）。
#[must_use]
pub fn settings_fingerprint_corrupt_copy(detail: &str) -> String {
    t_with(
        msg::settings::FINGERPRINT_CORRUPT_COPY,
        &[("detail", detail)],
    )
}

/// 复制文本：尚未读取 pin（`{detail}` 是原因原文）。
#[must_use]
pub fn settings_fingerprint_unavailable_copy(detail: &str) -> String {
    t_with(
        msg::settings::FINGERPRINT_UNAVAILABLE_COPY,
        &[("detail", detail)],
    )
}

/// 模板设置面板尚未初始化。
#[must_use]
pub fn settings_templates_uninitialized() -> String {
    t(msg::settings::TEMPLATES_UNINITIALIZED)
}

/// 日记设置面板尚未初始化。
#[must_use]
pub fn settings_daily_notes_uninitialized() -> String {
    t(msg::settings::DAILY_NOTES_UNINITIALIZED)
}

// ---------------------------------------------------------------------------
// 模板插件（第一方，ADR 0020 扩展：正文/路径不翻译）
// ---------------------------------------------------------------------------

/// 侧栏「从模板新建…」。
#[must_use]
pub fn sidebar_new_from_template() -> String {
    t(msg::templates::NEW_FROM_TEMPLATE)
}

/// 编辑器右键菜单「插入 → 模板…」。
#[must_use]
pub fn editor_menu_template() -> String {
    t(msg::templates::INSERT_MENU)
}

/// 设置页「模板」区标题。
#[must_use]
pub fn templates_title() -> String {
    t(msg::templates::TITLE)
}

/// 设置页「模板」区提示（普通笔记/本机设置）。
#[must_use]
pub fn templates_hint() -> String {
    t(msg::templates::HINT)
}

/// 模板插件未启用时的提示。
#[must_use]
pub fn templates_disabled_hint() -> String {
    t(msg::templates::DISABLED_HINT)
}

/// 「模板文件夹」字段名。
#[must_use]
pub fn templates_folder_label() -> String {
    t(msg::templates::FOLDER_LABEL)
}

/// 「日期格式」字段名。
#[must_use]
pub fn templates_date_format_label() -> String {
    t(msg::templates::DATE_FORMAT_LABEL)
}

/// 「时间格式」字段名。
#[must_use]
pub fn templates_time_format_label() -> String {
    t(msg::templates::TIME_FORMAT_LABEL)
}

/// 日期/时间示例行。
#[must_use]
pub fn templates_example(example: &str) -> String {
    t_with(msg::templates::EXAMPLE, &[("example", example)])
}

/// 模板设置已保存。
#[must_use]
pub fn templates_saved() -> String {
    t(msg::templates::SAVED)
}

/// 字段为空/无效，未保存。
#[must_use]
pub fn templates_rejected() -> String {
    t(msg::templates::REJECTED)
}

/// 选择器标题「插入模板」。
#[must_use]
pub fn templates_picker_title_insert() -> String {
    t(msg::templates::PICKER_TITLE_INSERT)
}

/// 选择器标题「从模板新建」。
#[must_use]
pub fn templates_picker_title_new() -> String {
    t(msg::templates::PICKER_TITLE_NEW)
}

/// 选择器操作提示（↑/↓/Enter/Esc）。
#[must_use]
pub fn templates_picker_hint() -> String {
    t(msg::templates::PICKER_HINT)
}

/// 选择器搜索框标签。
#[must_use]
pub fn templates_picker_search() -> String {
    t(msg::templates::PICKER_SEARCH)
}

/// 空态：模板文件夹不存在。
#[must_use]
pub fn templates_empty_missing(folder: &str) -> String {
    t_with(msg::templates::EMPTY_MISSING, &[("folder", folder)])
}

/// 空态：模板文件夹为空。
#[must_use]
pub fn templates_empty_folder(folder: &str) -> String {
    t_with(msg::templates::EMPTY_FOLDER, &[("folder", folder)])
}

/// 空态：没有匹配项。
#[must_use]
pub fn templates_empty_no_match() -> String {
    t(msg::templates::EMPTY_NO_MATCH)
}

/// 空态：未配置模板文件夹。
#[must_use]
pub fn templates_empty_no_folder() -> String {
    t(msg::templates::EMPTY_NO_FOLDER)
}

/// 空态：没有打开的笔记（不能插入）。
#[must_use]
pub fn templates_empty_no_note() -> String {
    t(msg::templates::EMPTY_NO_NOTE)
}

/// 已插入模板（`name` 是相对路径）。
#[must_use]
pub fn templates_inserted(name: &str) -> String {
    t_with(msg::templates::INSERTED, &[("name", name)])
}

/// 已从模板新建（`title` 是新标题）。
#[must_use]
pub fn templates_created(title: &str) -> String {
    t_with(msg::templates::CREATED, &[("title", title)])
}

/// 新建成功但正文写入失败。
#[must_use]
pub fn templates_created_insert_failed(title: &str) -> String {
    t_with(msg::templates::CREATED_INSERT_FAILED, &[("title", title)])
}

/// 当前无法插入模板。
#[must_use]
pub fn templates_insert_failed() -> String {
    t(msg::templates::INSERT_FAILED)
}

/// 模板正文为空，未插入。
#[must_use]
pub fn templates_empty_body() -> String {
    t(msg::templates::EMPTY_BODY)
}

/// 从模板新建失败（结构写入被拒绝/出错）。
#[must_use]
pub fn templates_write_failed() -> String {
    t(msg::templates::WRITE_FAILED)
}

/// 读取模板正文失败（`reason` 是错误原文，不翻译）。
#[must_use]
pub fn templates_read_failed(reason: &str) -> String {
    t_with(msg::templates::READ_FAILED, &[("reason", reason)])
}

// ---------------------------------------------------------------------------
// 日记插件（第一方）
// ---------------------------------------------------------------------------

/// 侧栏「今日日记」。
#[must_use]
pub fn sidebar_daily_note() -> String {
    t(msg::daily_notes::OPEN_TODAY)
}

/// 设置页「日记」区标题。
#[must_use]
pub fn daily_notes_title() -> String {
    t(msg::daily_notes::TITLE)
}

/// 设置页「日记」区提示。
#[must_use]
pub fn daily_notes_hint() -> String {
    t(msg::daily_notes::HINT)
}

/// 日记插件未启用时的提示。
#[must_use]
pub fn daily_notes_disabled_hint() -> String {
    t(msg::daily_notes::DISABLED_HINT)
}

/// 「日记文件夹」字段名。
#[must_use]
pub fn daily_notes_folder_label() -> String {
    t(msg::daily_notes::FOLDER_LABEL)
}

/// 「日期格式」字段名。
#[must_use]
pub fn daily_notes_date_format_label() -> String {
    t(msg::daily_notes::DATE_FORMAT_LABEL)
}

/// 「日期格式预设」小标题（点击即保存）。
#[must_use]
pub fn daily_notes_presets_label() -> String {
    t(msg::daily_notes::PRESETS_LABEL)
}

/// 预设「平铺」（`YYYY-MM-DD`，不建子目录）。
#[must_use]
pub fn daily_notes_preset_flat() -> String {
    t(msg::daily_notes::PRESET_FLAT)
}

/// 预设「按年月」（`YYYY/MM/YYYY-MM-DD`，推荐/新装默认）。
#[must_use]
pub fn daily_notes_preset_year_month() -> String {
    t(msg::daily_notes::PRESET_YEAR_MONTH)
}

/// 预设「按年月日」（`YYYY/MM/DD`）。
#[must_use]
pub fn daily_notes_preset_year_month_day() -> String {
    t(msg::daily_notes::PRESET_YEAR_MONTH_DAY)
}

/// 「推荐」小标签（只贴在推荐预设上）。
#[must_use]
pub fn daily_notes_preset_recommended() -> String {
    t(msg::daily_notes::PRESET_RECOMMENDED)
}

/// 「日记模板路径」字段名。
#[must_use]
pub fn daily_notes_template_label() -> String {
    t(msg::daily_notes::TEMPLATE_LABEL)
}

/// 模板路径提示（可空/任意普通笔记）。
#[must_use]
pub fn daily_notes_template_hint() -> String {
    t(msg::daily_notes::TEMPLATE_HINT)
}

/// 今天路径示例。
#[must_use]
pub fn daily_notes_example(path: &str) -> String {
    t_with(msg::daily_notes::EXAMPLE, &[("path", path)])
}

/// 日记设置已保存。
#[must_use]
pub fn daily_notes_saved() -> String {
    t(msg::daily_notes::SAVED)
}

/// 字段为空/无效，未保存。
#[must_use]
pub fn daily_notes_rejected() -> String {
    t(msg::daily_notes::REJECTED)
}

/// 已打开今日日记（`path` 是完整路径）。
#[must_use]
pub fn daily_notes_opened(path: &str) -> String {
    t_with(msg::daily_notes::OPENED, &[("path", path)])
}

/// 已创建今日日记。
#[must_use]
pub fn daily_notes_created(path: &str) -> String {
    t_with(msg::daily_notes::CREATED, &[("path", path)])
}

/// 创建今日日记失败（`reason` 不翻译）。
#[must_use]
pub fn daily_notes_create_failed(reason: &str) -> String {
    t_with(msg::daily_notes::CREATE_FAILED, &[("reason", reason)])
}

/// 日记模板丢失（已创建空日记）。
#[must_use]
pub fn daily_notes_template_missing(path: &str) -> String {
    t_with(msg::daily_notes::TEMPLATE_MISSING, &[("path", path)])
}

/// 日期格式没有产出有效笔记名。
#[must_use]
pub fn daily_notes_invalid_path() -> String {
    t(msg::daily_notes::INVALID_PATH)
}

/// 相对日期偏移越界（未来日历 UI 用；当前侧栏入口不会触发）。
#[must_use]
pub fn daily_notes_out_of_range() -> String {
    t(msg::daily_notes::OUT_OF_RANGE)
}

/// 日记结构写入被拒绝/出错（通用原因，具体见 stderr）。
#[must_use]
pub fn daily_notes_write_failed() -> String {
    t(msg::daily_notes::WRITE_FAILED)
}

/// 设置页「选择模板笔记…」按钮。
#[must_use]
pub fn daily_notes_pick_template() -> String {
    t(msg::daily_notes::PICK_TEMPLATE)
}

/// 笔记选择器标题「选择日记模板」。
#[must_use]
pub fn daily_notes_picker_title() -> String {
    t(msg::daily_notes::PICKER_TITLE)
}

/// 笔记选择器操作提示（↑/↓/Enter/Esc）。
#[must_use]
pub fn daily_notes_picker_hint() -> String {
    t(msg::daily_notes::PICKER_HINT)
}

/// 笔记选择器搜索框标签。
#[must_use]
pub fn daily_notes_picker_search() -> String {
    t(msg::daily_notes::PICKER_SEARCH)
}

/// 「当前」（标记当前已选模板）。
#[must_use]
pub fn daily_notes_picker_current() -> String {
    t(msg::daily_notes::PICKER_CURRENT)
}

/// 空态：库里还没有任何笔记。
#[must_use]
pub fn daily_notes_picker_empty_library() -> String {
    t(msg::daily_notes::PICKER_EMPTY_LIBRARY)
}

/// 空态：搜索没有匹配的笔记。
#[must_use]
pub fn daily_notes_picker_empty_match() -> String {
    t(msg::daily_notes::PICKER_EMPTY_MATCH)
}

// ---------------------------------------------------------------------------
// 仅本地使用（不同步）：产品入口 + dev-sync 开发入口 + 主界面提示/错误页
// ---------------------------------------------------------------------------

/// Welcome 本地区块标题「没有同步需求？」。
#[must_use]
pub fn local_welcome_title() -> String {
    t(msg::local::WELCOME_TITLE)
}

/// Welcome：本地库说明（不联网、不创建同步实例、不参与同步）。
#[must_use]
pub fn local_welcome_hint() -> String {
    t(msg::local::WELCOME_HINT)
}

/// Welcome：本地库实际路径（`{path}` 是公开路径，不经过翻译）。
#[must_use]
pub fn local_path_hint(path: &str) -> String {
    t_with(msg::local::PATH_HINT, &[("path", path)])
}

/// **产品构建**入口文案「仅本地使用（不同步）」。
#[must_use]
pub fn local_action() -> String {
    t(msg::local::ACTION)
}

/// **dev-sync 构建**开发入口文案「继续本地（DEV ONLY，无同步）」。
#[must_use]
pub fn local_dev_action() -> String {
    t(msg::local::DEV_ACTION)
}

/// dev-sync 开发入口说明（打开默认 dev vault；仅供开发）。
#[must_use]
pub fn local_dev_hint() -> String {
    t(msg::local::DEV_HINT)
}

/// 主界面提示「本地模式：不同步」。
#[must_use]
pub fn local_mode_notice() -> String {
    t(msg::local::MODE_NOTICE)
}

/// 启动时上次的本地库已不存在（`{path}` 是公开路径）：回 Welcome 的明确提示。
#[must_use]
pub fn local_resume_missing(path: &str) -> String {
    t_with(msg::local::RESUME_MISSING, &[("path", path)])
}

/// 产品构建打开本地库失败的 Error 页标题。
#[must_use]
pub fn local_open_failed_title() -> String {
    t(msg::local::OPEN_FAILED_TITLE)
}

/// dev-sync 构建打开 dev vault 失败的 Error 页标题（保留开发措辞）。
#[must_use]
pub fn local_dev_open_failed_title() -> String {
    t(msg::local::DEV_OPEN_FAILED_TITLE)
}

/// Error 页公开字段标签「目录」。
#[must_use]
pub fn local_dir_label() -> String {
    t(msg::local::DIR_LABEL)
}

// ---------------------------------------------------------------------------
// 用户自定义仓库名称（Welcome 统一同步表单 + 管理仓库「重命名」）
// ---------------------------------------------------------------------------

/// Welcome 同步表单 / 管理仓库重命名的字段标签「仓库名称」。
#[must_use]
pub fn vault_name_label() -> String {
    t(msg::vault::NAME_LABEL)
}

/// 「仓库名称」输入框占位：留空则使用目录名。
#[must_use]
pub fn vault_name_placeholder() -> String {
    t(msg::vault::NAME_PLACEHOLDER)
}

/// 管理仓库每行的「重命名」按钮/标题。
#[must_use]
pub fn vault_rename() -> String {
    t(msg::vault::RENAME)
}

/// 重命名行内输入的「保存」。
#[must_use]
pub fn vault_rename_save() -> String {
    t(msg::vault::RENAME_SAVE)
}

/// 重命名行内输入的「取消」（Esc 等价）。
#[must_use]
pub fn vault_rename_cancel() -> String {
    t(msg::vault::RENAME_CANCEL)
}

// ---------------------------------------------------------------------------
// 设置页左侧分类导航 / 关于（AppRoot 产品设置）
// ---------------------------------------------------------------------------

/// 设置导航标题「设置」。
#[must_use]
pub fn settings_nav_title() -> String {
    t(msg::settings::NAV_TITLE)
}

/// 导航项「外观」。
#[must_use]
pub fn settings_nav_appearance() -> String {
    t(msg::settings::NAV_APPEARANCE)
}

/// 导航项「语言」。
#[must_use]
pub fn settings_nav_language() -> String {
    t(msg::settings::NAV_LANGUAGE)
}

/// 导航项「快捷键」。
#[must_use]
pub fn settings_nav_shortcuts() -> String {
    t(msg::settings::NAV_SHORTCUTS)
}

/// 导航项「模板」。
#[must_use]
pub fn settings_nav_templates() -> String {
    t(msg::settings::NAV_TEMPLATES)
}

/// 导航项「日记」。
#[must_use]
pub fn settings_nav_daily_notes() -> String {
    t(msg::settings::NAV_DAILY_NOTES)
}

/// 导航项「同步」。
#[must_use]
pub fn settings_nav_sync() -> String {
    t(msg::settings::NAV_SYNC)
}

/// 导航项「实例」。
#[must_use]
pub fn settings_nav_instances() -> String {
    t(msg::settings::NAV_INSTANCES)
}

/// 导航项「Relay」。
#[must_use]
pub fn settings_nav_relay() -> String {
    t(msg::settings::NAV_RELAY)
}

/// 导航项「安全」。
#[must_use]
pub fn settings_nav_security() -> String {
    t(msg::settings::NAV_SECURITY)
}

/// 导航项「插件」（固定分类；只列第一方核心插件）。
#[must_use]
pub fn settings_nav_plugins() -> String {
    t(msg::settings::NAV_PLUGINS)
}

/// 导航项「关于」。
#[must_use]
pub fn settings_nav_about() -> String {
    t(msg::settings::NAV_ABOUT)
}

// ---- 「插件」分类：第一方核心插件总开关 ----

/// 「插件」分类标题（核心插件）。
#[must_use]
pub fn settings_plugins_title() -> String {
    t(msg::settings::PLUGINS_TITLE)
}

/// 「插件」分类说明（关闭后立即隐藏分类与侧栏入口；本机偏好）。
#[must_use]
pub fn settings_plugins_hint() -> String {
    t(msg::settings::PLUGINS_HINT)
}

/// 模板插件说明。
#[must_use]
pub fn settings_plugins_templates_description() -> String {
    t(msg::settings::PLUGINS_TEMPLATES_DESCRIPTION)
}

/// 日记插件说明。
#[must_use]
pub fn settings_plugins_daily_notes_description() -> String {
    t(msg::settings::PLUGINS_DAILY_NOTES_DESCRIPTION)
}

/// 插件开关状态「已启用」。
#[must_use]
pub fn settings_plugins_enabled() -> String {
    t(msg::settings::PLUGINS_ENABLED)
}

/// 插件开关状态「已停用」。
#[must_use]
pub fn settings_plugins_disabled() -> String {
    t(msg::settings::PLUGINS_DISABLED)
}

/// 「关于」区标题。
#[must_use]
pub fn settings_about_title() -> String {
    t(msg::settings::ABOUT_TITLE)
}

/// 「关于」区版本行（`{version}` = Cargo 包版本；GPUI Kit 版本来自构建期解析的锁定版本）。
#[must_use]
pub fn settings_about_version(version: &str) -> String {
    t_with(
        msg::settings::ABOUT_VERSION,
        &[("version", version), ("gpui_kit_version", GPUI_KIT_VERSION)],
    )
}

/// 「关于」区构建行（`{build}` = 编译期 feature 列表）。
#[must_use]
pub fn settings_about_build(build: &str) -> String {
    t_with(msg::settings::ABOUT_BUILD, &[("build", build)])
}

/// 「关于」区说明（只读、不改行为）。
#[must_use]
pub fn settings_about_hint() -> String {
    t(msg::settings::ABOUT_HINT)
}

// ---------------------------------------------------------------------------
// 笔记属性（YAML frontmatter 面板）
// ---------------------------------------------------------------------------

/// 属性面板标题「笔记属性」。
#[must_use]
pub fn properties_title() -> String {
    t(msg::properties::TITLE)
}

/// 「添加笔记属性」。
#[must_use]
pub fn properties_add() -> String {
    t(msg::properties::ADD)
}

/// 空值占位「没有值」。
#[must_use]
pub fn properties_no_value() -> String {
    t(msg::properties::NO_VALUE)
}

/// 属性类型「文本」。
#[must_use]
pub fn properties_type_text() -> String {
    t(msg::properties::TYPE_TEXT)
}

/// 属性类型「数字」。
#[must_use]
pub fn properties_type_number() -> String {
    t(msg::properties::TYPE_NUMBER)
}

/// 属性类型「复选框」。
#[must_use]
pub fn properties_type_checkbox() -> String {
    t(msg::properties::TYPE_CHECKBOX)
}

/// 属性类型「日期」。
#[must_use]
pub fn properties_type_date() -> String {
    t(msg::properties::TYPE_DATE)
}

/// 属性类型「列表」。
#[must_use]
pub fn properties_type_list() -> String {
    t(msg::properties::TYPE_LIST)
}

/// 日期选择器「今天」。
#[must_use]
pub fn properties_today() -> String {
    t(msg::properties::TODAY)
}

/// 列表属性输入提示。
#[must_use]
pub fn properties_list_hint() -> String {
    t(msg::properties::LIST_HINT)
}

/// 日期属性输入提示。
#[must_use]
pub fn properties_date_hint() -> String {
    t(msg::properties::DATE_HINT)
}

/// 属性右键菜单「移除」。
#[must_use]
pub fn properties_remove() -> String {
    t(msg::properties::REMOVE)
}

/// 属性右键菜单「属性类型」。
#[must_use]
pub fn properties_type_menu() -> String {
    t(msg::properties::TYPE_MENU)
}

/// `[[` 补全底部提示：`#` 链接标题。
#[must_use]
pub fn editor_wiki_heading_hint() -> String {
    t(msg::editor_menu::WIKI_HEADING_HINT)
}

/// `[[` 补全底部提示：`^` 链接文本块。
#[must_use]
pub fn editor_wiki_block_hint() -> String {
    t(msg::editor_menu::WIKI_BLOCK_HINT)
}

/// `[[` 补全底部提示：`|` 指定显示文本。
#[must_use]
pub fn editor_wiki_alias_hint() -> String {
    t(msg::editor_menu::WIKI_ALIAS_HINT)
}

/// 设置页分类「回收站」。
#[must_use]
pub fn settings_nav_trash() -> String {
    t(msg::settings::NAV_TRASH)
}

/// 回收站设置区标题。
#[must_use]
pub fn settings_trash_title() -> String {
    t(msg::settings::TRASH_TITLE)
}

/// 回收站「保留时间」。
#[must_use]
pub fn settings_trash_retention() -> String {
    t(msg::settings::TRASH_RETENTION)
}

/// 回收站保留策略说明。
#[must_use]
pub fn settings_trash_hint() -> String {
    t(msg::settings::TRASH_HINT)
}

/// 保留 7 天。
#[must_use]
pub fn settings_trash_7d() -> String {
    t(msg::settings::TRASH_7D)
}

/// 保留 15 天。
#[must_use]
pub fn settings_trash_15d() -> String {
    t(msg::settings::TRASH_15D)
}

/// 保留 30 天。
#[must_use]
pub fn settings_trash_30d() -> String {
    t(msg::settings::TRASH_30D)
}

/// 永不删除。
#[must_use]
pub fn settings_trash_never() -> String {
    t(msg::settings::TRASH_NEVER)
}

/// 「当前：<策略>」。
#[must_use]
pub fn settings_trash_current(value: &str) -> String {
    t_with(msg::settings::TRASH_CURRENT, &[("name", value)])
}

/// 回收站行「彻底删除」。
#[must_use]
pub fn trash_purge() -> String {
    t(msg::trash::PURGE)
}

/// 回收站行「确认彻底删除」。
#[must_use]
pub fn trash_purge_confirm() -> String {
    t(msg::trash::PURGE_CONFIRM)
}

/// 彻底删除成功提示。
#[must_use]
pub fn trash_purged() -> String {
    t(msg::trash::PURGED)
}

/// 彻底删除失败提示。
#[must_use]
pub fn trash_purge_failed() -> String {
    t(msg::trash::PURGE_FAILED)
}

// ---------------------------------------------------------------------------
// 笔记历史覆盖层（ADR 0024 H1）
//
// 标题 / 空态 / 预览提示 / 恢复 notice；历史标题、时间戳、设备 id、错误原文
// 都是动态值，原样传入不翻译。
// ---------------------------------------------------------------------------

/// 右键菜单「历史记录…」。
#[must_use]
pub fn history_menu_label() -> String {
    t(msg::history::MENU_LABEL)
}

/// 覆盖层标题「历史记录」。
#[must_use]
pub fn history_panel_title() -> String {
    t(msg::history::PANEL_TITLE)
}

/// 空态：本机还没有任何版本。
#[must_use]
pub fn history_empty() -> String {
    t(msg::history::EMPTY)
}

/// 没选中版本时的预览提示。
#[must_use]
pub fn history_preview_hint() -> String {
    t(msg::history::PREVIEW_HINT)
}

/// 预览区表头占位「只读预览」。
#[must_use]
pub fn history_read_only_preview() -> String {
    t(msg::history::READ_ONLY_PREVIEW)
}

/// 该版本正文为空。
#[must_use]
pub fn history_empty_body() -> String {
    t(msg::history::EMPTY_BODY)
}

/// 「恢复为新笔记」按钮。
#[must_use]
pub fn history_restore_label() -> String {
    t(msg::history::RESTORE_LABEL)
}

/// 「关闭」按钮。
#[must_use]
pub fn history_close() -> String {
    t(msg::history::CLOSE)
}

/// 恢复成功提示（`title` 是新笔记标题，不翻译）。
#[must_use]
pub fn history_restored(title: &str) -> String {
    t_with(msg::history::RESTORED, &[("title", title)])
}

/// 恢复失败：编辑器拒绝整篇替换（`title` 是标题）。
#[must_use]
pub fn history_restore_rejected(title: &str) -> String {
    t_with(msg::history::RESTORE_REJECTED, &[("title", title)])
}

/// 恢复失败：新笔记没有出现在列表里。
#[must_use]
pub fn history_restore_list_failed() -> String {
    t(msg::history::RESTORE_LIST_FAILED)
}

/// 恢复失败：无法打开新笔记。
#[must_use]
pub fn history_restore_open_failed() -> String {
    t(msg::history::RESTORE_OPEN_FAILED)
}

/// 捕获失败提示（正文保存不受影响）。
#[must_use]
pub fn history_capture_failed() -> String {
    t(msg::history::CAPTURE_FAILED)
}

/// 加载失败（`error` 是错误原文）。
#[must_use]
pub fn history_load_failed(error: &str) -> String {
    t_with(msg::history::LOAD_FAILED, &[("error", error)])
}

/// 该历史版本已不存在。
#[must_use]
pub fn history_version_missing() -> String {
    t(msg::history::VERSION_MISSING)
}

/// 读取历史版本正文失败（`error` 是错误原文）。
#[must_use]
pub fn history_read_version_failed(error: &str) -> String {
    t_with(msg::history::READ_VERSION_FAILED, &[("error", error)])
}

/// 树里暂时找不到该笔记时的标题回退。
#[must_use]
pub fn history_note_fallback_title() -> String {
    t(msg::history::NOTE_FALLBACK_TITLE)
}

/// 历史标题为空（旧数据/异常）时的恢复基名。
#[must_use]
pub fn history_empty_title_fallback() -> String {
    t(msg::history::EMPTY_TITLE_FALLBACK)
}

/// 历史版本恢复后的标题：`{stem}（历史）{suffix}`。
///
/// 画布笔记的 `stem` / `suffix` 由调用方拆好（`.excalidraw` 后缀要保留在括号之后），
/// 两段都是动态值。
#[must_use]
pub fn history_restore_title(stem: &str, suffix: &str) -> String {
    t_with(
        msg::history::RESTORE_TITLE,
        &[("stem", stem), ("suffix", suffix)],
    )
}

/// 来源展示名「本机」。
#[must_use]
pub fn history_source_local() -> String {
    t(msg::history::SOURCE_LOCAL)
}

/// 来源展示名「同步」。
#[must_use]
pub fn history_source_sync() -> String {
    t(msg::history::SOURCE_SYNC)
}

/// 来源展示名「基线」。
#[must_use]
pub fn history_source_checkpoint() -> String {
    t(msg::history::SOURCE_CHECKPOINT)
}

// ---------------------------------------------------------------------------
// 回收站覆盖层（P0：查看 + 恢复 + 彻底删除）
//
// 标题 / 空态 / 行按钮 / 恢复与彻底删除 notice；笔记标题、时间戳、父级路径、
// 错误原文都是动态值，原样传入不翻译。
// ---------------------------------------------------------------------------

/// 回收站面板标题（ribbon 悬停提示复用）。
#[must_use]
pub fn trash_panel_title() -> String {
    t(msg::trash::PANEL_TITLE)
}

/// 回收站空态。
#[must_use]
pub fn trash_empty() -> String {
    t(msg::trash::EMPTY)
}

/// 根级笔记的父级展示文案。
#[must_use]
pub fn trash_root_label() -> String {
    t(msg::trash::ROOT_LABEL)
}

/// 行内「恢复」按钮。
#[must_use]
pub fn trash_restore() -> String {
    t(msg::trash::RESTORE)
}

/// 「关闭」按钮。
#[must_use]
pub fn trash_close() -> String {
    t(msg::trash::CLOSE)
}

/// 恢复成功提示。
#[must_use]
pub fn trash_restored() -> String {
    t(msg::trash::RESTORED)
}

/// 恢复失败兜底提示。
#[must_use]
pub fn trash_restore_failed() -> String {
    t(msg::trash::RESTORE_FAILED)
}

/// 同步在途时恢复被冻结的提示。
#[must_use]
pub fn trash_restore_sync_frozen() -> String {
    t(msg::trash::RESTORE_SYNC_FROZEN)
}

/// 结构提交成功但投影里找不到该节点。
#[must_use]
pub fn trash_restore_list_failed() -> String {
    t(msg::trash::RESTORE_LIST_FAILED)
}

/// 读取删除列表失败时的前置提示。
#[must_use]
pub fn trash_load_failed() -> String {
    t(msg::trash::LOAD_FAILED)
}

/// 读取删除列表失败（`error` 是错误原文）。
#[must_use]
pub fn trash_load_failed_detail(error: &str) -> String {
    t_with(msg::trash::LOAD_FAILED_DETAIL, &[("error", error)])
}

// ---------------------------------------------------------------------------
// Wiki 关系图谱覆盖层
// ---------------------------------------------------------------------------

/// 图谱覆盖层标题「图谱」。
#[must_use]
pub fn graph_title() -> String {
    t(msg::graph::TITLE)
}

/// 范围 chip「局部」。
#[must_use]
pub fn graph_scope_local() -> String {
    t(msg::graph::SCOPE_LOCAL)
}

/// 范围 chip「全库」。
#[must_use]
pub fn graph_scope_full() -> String {
    t(msg::graph::SCOPE_FULL)
}

/// 「复位」按钮。
#[must_use]
pub fn graph_reset() -> String {
    t(msg::graph::RESET)
}

/// 「关闭」按钮。
#[must_use]
pub fn graph_close() -> String {
    t(msg::graph::CLOSE)
}

/// 过滤条「文件夹」标签。
#[must_use]
pub fn graph_filter_folder() -> String {
    t(msg::graph::FILTER_FOLDER)
}

/// 过滤条「标签」标签。
#[must_use]
pub fn graph_filter_tags() -> String {
    t(msg::graph::FILTER_TAGS)
}

/// 过滤 chip「全部」（文件夹/标签通用）。
#[must_use]
pub fn graph_filter_all() -> String {
    t(msg::graph::FILTER_ALL)
}

/// 过滤条空标签提示「无标签」。
#[must_use]
pub fn graph_filter_no_tags() -> String {
    t(msg::graph::FILTER_NO_TAGS)
}

/// 过滤 chip「未解析」（虚线占位开关）。
#[must_use]
pub fn graph_filter_unresolved() -> String {
    t(msg::graph::FILTER_UNRESOLVED)
}

/// 过滤 chip「方向」（箭头开关）。
#[must_use]
pub fn graph_filter_arrows() -> String {
    t(msg::graph::FILTER_ARROWS)
}

/// 图谱搜索 `Enter` 没有匹配时的提示。
#[must_use]
pub fn graph_search_no_match() -> String {
    t(msg::graph::SEARCH_NO_MATCH)
}

/// 没有打开的笔记时切「局部」的提示（保持全库图）。
#[must_use]
pub fn graph_notice_no_active_note() -> String {
    t(msg::graph::NOTICE_NO_ACTIVE_NOTE)
}

/// 点开的节点在结构树里已不存在。
#[must_use]
pub fn graph_notice_note_missing() -> String {
    t(msg::graph::NOTICE_NOTE_MISSING)
}

/// 点未解析占位时的提示（`target` 是链接原文，不翻译）。
#[must_use]
pub fn graph_notice_unresolved_link(target: &str) -> String {
    t_with(msg::graph::NOTICE_UNRESOLVED_LINK, &[("target", target)])
}

/// 图谱构建失败（`reason` 是错误原文，不翻译）。
#[must_use]
pub fn graph_error_build_failed(reason: &str) -> String {
    t_with(msg::graph::ERROR_BUILD_FAILED, &[("reason", reason)])
}

/// 空图 + 有过滤隐藏：`当前过滤下没有可显示的节点（整库 N 篇）`。
#[must_use]
pub fn graph_hint_empty_filtered(count: u64) -> String {
    t_with(
        msg::graph::HINT_EMPTY_FILTERED,
        &[("count", count.to_string().as_str())],
    )
}

/// 空图提示（没有笔记）。
#[must_use]
pub fn graph_hint_empty() -> String {
    t(msg::graph::HINT_EMPTY)
}

/// 统计行前缀 + 全库计数：`全库 · 节点 N · 边 N · 未解析 N`。
#[must_use]
pub fn graph_hint_scope_full(nodes: u64, edges: u64, unresolved: u64) -> String {
    t_with(
        msg::graph::HINT_SCOPE_FULL,
        &[
            ("nodes", nodes.to_string().as_str()),
            ("edges", edges.to_string().as_str()),
            ("unresolved", unresolved.to_string().as_str()),
        ],
    )
}

/// 统计行前缀 + 局部图计数：`局部 N 跳 · 节点 N · 边 N · 未解析 N`。
#[must_use]
pub fn graph_hint_scope_local(depth: u64, nodes: u64, edges: u64, unresolved: u64) -> String {
    t_with(
        msg::graph::HINT_SCOPE_LOCAL,
        &[
            ("depth", depth.to_string().as_str()),
            ("nodes", nodes.to_string().as_str()),
            ("edges", edges.to_string().as_str()),
            ("unresolved", unresolved.to_string().as_str()),
        ],
    )
}

/// 统计行追加段：自环条数（不画边）。
#[must_use]
pub fn graph_hint_self_links(count: u64) -> String {
    t_with(
        msg::graph::HINT_SELF_LINKS,
        &[("count", count.to_string().as_str())],
    )
}

/// 统计行追加段：悬空链接条数（不画边）。
#[must_use]
pub fn graph_hint_dangling(count: u64) -> String {
    t_with(
        msg::graph::HINT_DANGLING,
        &[("count", count.to_string().as_str())],
    )
}

/// 统计行追加段：全库图被上限截断。
#[must_use]
pub fn graph_hint_truncated_full(
    shown_nodes: u64,
    shown_edges: u64,
    total_nodes: u64,
    total_edges: u64,
) -> String {
    t_with(
        msg::graph::HINT_TRUNCATED_FULL,
        &[
            ("shown_nodes", shown_nodes.to_string().as_str()),
            ("shown_edges", shown_edges.to_string().as_str()),
            ("total_nodes", total_nodes.to_string().as_str()),
            ("total_edges", total_edges.to_string().as_str()),
        ],
    )
}

/// 统计行追加段：局部图被上限截断。
#[must_use]
pub fn graph_hint_truncated_local(
    shown_nodes: u64,
    shown_edges: u64,
    total_nodes: u64,
    total_edges: u64,
) -> String {
    t_with(
        msg::graph::HINT_TRUNCATED_LOCAL,
        &[
            ("shown_nodes", shown_nodes.to_string().as_str()),
            ("shown_edges", shown_edges.to_string().as_str()),
            ("total_nodes", total_nodes.to_string().as_str()),
            ("total_edges", total_edges.to_string().as_str()),
        ],
    )
}

/// 统计行追加段：被 scope/过滤隐藏的节点数。
#[must_use]
pub fn graph_hint_hidden_nodes(count: u64) -> String {
    t_with(
        msg::graph::HINT_HIDDEN_NODES,
        &[("count", count.to_string().as_str())],
    )
}

/// 统计行追加段：未解析占位节点数。
#[must_use]
pub fn graph_hint_ghosts(count: u64) -> String {
    t_with(
        msg::graph::HINT_GHOSTS,
        &[("count", count.to_string().as_str())],
    )
}

// ---------------------------------------------------------------------------
// 搜索浮层（Ctrl+K）
// ---------------------------------------------------------------------------

/// 搜索输入框占位「搜索笔记…」（搜索浮层与图谱搜索框共用）。
#[must_use]
pub fn search_placeholder() -> String {
    t(msg::search::PLACEHOLDER)
}

/// 「整词」开关。
#[must_use]
pub fn search_toggle_whole_word() -> String {
    t(msg::search::TOGGLE_WHOLE_WORD)
}

/// 分组标题「展开」。
#[must_use]
pub fn search_fold_expand() -> String {
    t(msg::search::FOLD_EXPAND)
}

/// 分组标题「收起」。
#[must_use]
pub fn search_fold_collapse() -> String {
    t(msg::search::FOLD_COLLAPSE)
}

/// 分组标题右侧命中计数（英文 `1 match` / `N matches`）。
#[must_use]
pub fn search_hits(count: u64) -> String {
    t_count(msg::search::HITS_ONE, msg::search::HITS_OTHER, count)
}

/// 没有命中时的状态行文案。
#[must_use]
pub fn search_count_empty() -> String {
    t(msg::search::COUNT_EMPTY)
}

/// 命中总数文案（0 走 [`search_count_empty`]；英文 `1 result` / `N results`）。
#[must_use]
pub fn search_count(total: u64) -> String {
    if total == 0 {
        return search_count_empty();
    }
    t_count(msg::search::COUNT_ONE, msg::search::COUNT_OTHER, total)
}

/// 折叠态还有多少行没显示（点标题展开）。
#[must_use]
pub fn search_collapsed_hint(remaining: u64) -> String {
    t_count(
        msg::search::COLLAPSED_HINT_ONE,
        msg::search::COLLAPSED_HINT_OTHER,
        remaining,
    )
}

/// 索引准备中（总数未知）。
#[must_use]
pub fn search_status_preparing() -> String {
    t(msg::search::STATUS_PREPARING)
}

/// 索引降级（`reason` 是降级原因原文，不翻译）。
#[must_use]
pub fn search_status_degraded(reason: &str) -> String {
    t_with(msg::search::STATUS_DEGRADED, &[("reason", reason)])
}

/// 构建进度（阶段 + 已处理/总数）。
#[must_use]
pub fn search_status_progress(phase: &str, done: u64, total: u64) -> String {
    t_with(
        msg::search::STATUS_PROGRESS,
        &[
            ("phase", phase),
            ("done", done.to_string().as_str()),
            ("total", total.to_string().as_str()),
        ],
    )
}

/// 构建进度（总数未知：只显示阶段名）。
#[must_use]
pub fn search_status_progress_unknown(phase: &str) -> String {
    t_with(msg::search::STATUS_PROGRESS_UNKNOWN, &[("phase", phase)])
}

/// 确定进度行的「阶段（百分比）」后缀。
#[must_use]
pub fn search_status_progress_percent(label: &str, percent: u64) -> String {
    t_with(
        msg::search::STATUS_PROGRESS_PERCENT,
        &[("label", label), ("percent", percent.to_string().as_str())],
    )
}

/// 索引阶段「补齐正文」。
#[must_use]
pub fn search_phase_materialize() -> String {
    t(msg::search::PHASE_MATERIALIZE)
}

/// 索引阶段「建立索引」。
#[must_use]
pub fn search_phase_index() -> String {
    t(msg::search::PHASE_INDEX)
}

// ---------------------------------------------------------------------------
// 同步面板（dev-sync / sync-ui）
//
// 状态行/命令名/阶段/设备列表/邀请/审批/轮换确认的固定文案都从这里取；
// 动态数据（设备名、设备 id、指纹、relay 地址、op 编号、错误原文）原样传入，
// 不翻译。数量走 `t_count`（`*.one` / `*.other`）。
// ---------------------------------------------------------------------------

/// `t_count` + 额外占位符：先按 `count == 1` 选模板，再一次性插值全部参数。
///
/// 同步面板的「吊销 N 台」既需要英文单复数（`*.one` / `*.other`），又要把调用方
/// 提供的固定警告原文插进同一句，所以不能直接用只填 `{count}` 的 [`t_count`]。
fn t_count_with(one: &str, other: &str, count: u64, extra: &[(&str, &str)]) -> String {
    let id = if count == 1 { one } else { other };
    let count = count.to_string();
    let mut args = Vec::with_capacity(extra.len() + 1);
    args.push(("count", count.as_str()));
    args.extend_from_slice(extra);
    t_with(id, &args)
}

/// 同步面板文案：DEV ONLY / 非生产 / localhost
#[must_use]
pub fn sync_panel_banner_dev() -> String {
    t(msg::sync_panel::BANNER_DEV)
}

/// 同步面板文案：已有操作在途（单操作串行），等面板回到空闲再点
#[must_use]
pub fn sync_panel_block_reason_busy() -> String {
    t(msg::sync_panel::BLOCK_REASON_BUSY)
}

/// 同步面板文案：还没有读到本机设备身份（面板打开后会自动刷新设备列表），请稍后再试
#[must_use]
pub fn sync_panel_block_reason_no_identity() -> String {
    t(msg::sync_panel::BLOCK_REASON_NO_IDENTITY)
}

/// 同步面板文案：dev-sync worker 已停止（请重启实例）
#[must_use]
pub fn sync_panel_block_reason_worker_stopped() -> String {
    t(msg::sync_panel::BLOCK_REASON_WORKER_STOPPED)
}

/// 同步面板文案：确认应用
#[must_use]
pub fn sync_panel_button_apply_confirm() -> String {
    t(msg::sync_panel::BUTTON_APPLY_CONFIRM)
}

/// 同步面板文案：应用轮换
#[must_use]
pub fn sync_panel_button_apply_epoch() -> String {
    t(msg::sync_panel::BUTTON_APPLY_EPOCH)
}

/// 同步面板文案：批准…
#[must_use]
pub fn sync_panel_button_approve() -> String {
    t(msg::sync_panel::BUTTON_APPROVE)
}

/// 同步面板文案：确认批准
#[must_use]
pub fn sync_panel_button_approve_confirm() -> String {
    t(msg::sync_panel::BUTTON_APPROVE_CONFIRM)
}

/// 同步面板文案：取消
#[must_use]
pub fn sync_panel_button_cancel() -> String {
    t(msg::sync_panel::BUTTON_CANCEL)
}

/// 同步面板文案：复制邀请链接
#[must_use]
pub fn sync_panel_button_copy_invite() -> String {
    t(msg::sync_panel::BUTTON_COPY_INVITE)
}

/// 同步面板文案：邀请设备…
#[must_use]
pub fn sync_panel_button_invite() -> String {
    t(msg::sync_panel::BUTTON_INVITE)
}

/// 同步面板文案：重试发布基线
#[must_use]
pub fn sync_panel_button_publish_retry() -> String {
    t(msg::sync_panel::BUTTON_PUBLISH_RETRY)
}

/// 同步面板文案：刷新设备
#[must_use]
pub fn sync_panel_button_refresh_devices() -> String {
    t(msg::sync_panel::BUTTON_REFRESH_DEVICES)
}

/// 同步面板文案：改名…
#[must_use]
pub fn sync_panel_button_rename() -> String {
    t(msg::sync_panel::BUTTON_RENAME)
}

/// 同步面板文案：移除设备（不轮换密钥）
#[must_use]
pub fn sync_panel_button_revoke() -> String {
    t(msg::sync_panel::BUTTON_REVOKE)
}

/// 同步面板文案：确认移除
#[must_use]
pub fn sync_panel_button_revoke_confirm() -> String {
    t(msg::sync_panel::BUTTON_REVOKE_CONFIRM)
}

/// 同步面板文案：轮换密钥…
#[must_use]
pub fn sync_panel_button_rotate() -> String {
    t(msg::sync_panel::BUTTON_ROTATE)
}

/// 同步面板文案：确认轮换
#[must_use]
pub fn sync_panel_button_rotate_confirm() -> String {
    t(msg::sync_panel::BUTTON_ROTATE_CONFIRM)
}

/// 同步面板文案：保存
#[must_use]
pub fn sync_panel_button_save() -> String {
    t(msg::sync_panel::BUTTON_SAVE)
}

/// 同步面板文案：停止
#[must_use]
pub fn sync_panel_button_stop() -> String {
    t(msg::sync_panel::BUTTON_STOP)
}

/// 同步面板文案：同步
#[must_use]
pub fn sync_panel_button_sync() -> String {
    t(msg::sync_panel::BUTTON_SYNC)
}

/// 同步面板文案：已超时/取消，等待 worker 真实收尾（不派发第二操作）
#[must_use]
pub fn sync_panel_busy_cancelling() -> String {
    t(msg::sync_panel::BUSY_CANCELLING)
}

/// 同步面板文案：正在关闭，不再接受新命令
#[must_use]
pub fn sync_panel_busy_closing() -> String {
    t(msg::sync_panel::BUSY_CLOSING)
}

/// 同步面板文案：没有可取消的操作
#[must_use]
pub fn sync_panel_busy_idle() -> String {
    t(msg::sync_panel::BUSY_IDLE)
}

/// 同步面板文案：已有操作在途（单操作串行）
#[must_use]
pub fn sync_panel_busy_in_flight() -> String {
    t(msg::sync_panel::BUSY_IN_FLIGHT)
}

/// 同步面板文案：{reason}（当前 {op}）
#[must_use]
pub fn sync_panel_busy_with_current(reason: &str, op: &str) -> String {
    t_with(
        msg::sync_panel::BUSY_WITH_CURRENT,
        &[("reason", reason), ("op", op)],
    )
}

/// 同步面板文案：worker 已停止
#[must_use]
pub fn sync_panel_busy_worker_stopped() -> String {
    t(msg::sync_panel::BUSY_WORKER_STOPPED)
}

/// 同步面板文案：不可关闭：{reason}
#[must_use]
pub fn sync_panel_close_blocked(reason: &str) -> String {
    t_with(msg::sync_panel::CLOSE_BLOCKED, &[("reason", reason)])
}

/// 同步面板文案：等待 durable 确认
#[must_use]
pub fn sync_panel_close_pending() -> String {
    t(msg::sync_panel::CLOSE_PENDING)
}

/// 同步面板文案：可关闭
#[must_use]
pub fn sync_panel_close_ready() -> String {
    t(msg::sync_panel::CLOSE_READY)
}

/// 同步面板文案：目标 durable 未确认：{reason}
#[must_use]
pub fn sync_panel_close_target_unconfirmed(reason: &str) -> String {
    t_with(
        msg::sync_panel::CLOSE_TARGET_UNCONFIRMED,
        &[("reason", reason)],
    )
}

/// 同步面板文案：worker 已停止，在途操作的 durable 确认未到达
#[must_use]
pub fn sync_panel_close_worker_stopped() -> String {
    t(msg::sync_panel::CLOSE_WORKER_STOPPED)
}

/// 同步面板文案：应用新 epoch
#[must_use]
pub fn sync_panel_command_apply_epoch() -> String {
    t(msg::sync_panel::COMMAND_APPLY_EPOCH)
}

/// 同步面板文案：批准设备
#[must_use]
pub fn sync_panel_command_approve_device() -> String {
    t(msg::sync_panel::COMMAND_APPROVE_DEVICE)
}

/// 同步面板文案：取消
#[must_use]
pub fn sync_panel_command_cancel() -> String {
    t(msg::sync_panel::COMMAND_CANCEL)
}

/// 同步面板文案：创建
#[must_use]
pub fn sync_panel_command_create() -> String {
    t(msg::sync_panel::COMMAND_CREATE)
}

/// 同步面板文案：生成邀请
#[must_use]
pub fn sync_panel_command_create_invite() -> String {
    t(msg::sync_panel::COMMAND_CREATE_INVITE)
}

/// 同步面板文案：加入
#[must_use]
pub fn sync_panel_command_join() -> String {
    t(msg::sync_panel::COMMAND_JOIN)
}

/// 同步面板文案：刷新设备
#[must_use]
pub fn sync_panel_command_list_devices() -> String {
    t(msg::sync_panel::COMMAND_LIST_DEVICES)
}

/// 同步面板文案：发布初始基线
#[must_use]
pub fn sync_panel_command_publish_initial_pair() -> String {
    t(msg::sync_panel::COMMAND_PUBLISH_INITIAL_PAIR)
}

/// 同步面板文案：修改设备名
#[must_use]
pub fn sync_panel_command_rename_device() -> String {
    t(msg::sync_panel::COMMAND_RENAME_DEVICE)
}

/// 同步面板文案：恢复
#[must_use]
pub fn sync_panel_command_resume() -> String {
    t(msg::sync_panel::COMMAND_RESUME)
}

/// 同步面板文案：移除设备
#[must_use]
pub fn sync_panel_command_revoke_device() -> String {
    t(msg::sync_panel::COMMAND_REVOKE_DEVICE)
}

/// 同步面板文案：轮换
#[must_use]
pub fn sync_panel_command_rotate() -> String {
    t(msg::sync_panel::COMMAND_ROTATE)
}

/// 同步面板文案：停止
#[must_use]
pub fn sync_panel_command_stop() -> String {
    t(msg::sync_panel::COMMAND_STOP)
}

/// 同步面板文案：同步一次
#[must_use]
pub fn sync_panel_command_sync_once() -> String {
    t(msg::sync_panel::COMMAND_SYNC_ONCE)
}

/// 同步面板文案：同步一次（无会话）
#[must_use]
pub fn sync_panel_command_sync_once_no_session() -> String {
    t(msg::sync_panel::COMMAND_SYNC_ONCE_NO_SESSION)
}

/// 同步面板文案：同步一次（两阶段）
#[must_use]
pub fn sync_panel_command_sync_two_phase() -> String {
    t(msg::sync_panel::COMMAND_SYNC_TWO_PHASE)
}

/// 同步面板文案：设备列表：尚未读到（点「刷新设备」重试）
#[must_use]
pub fn sync_panel_devices_empty() -> String {
    t(msg::sync_panel::DEVICES_EMPTY)
}

/// 同步面板文案：指纹 {digest}
#[must_use]
pub fn sync_panel_devices_fingerprint(digest: &str) -> String {
    t_with(msg::sync_panel::DEVICES_FINGERPRINT, &[("digest", digest)])
}

/// 同步面板文案：指纹 —
#[must_use]
pub fn sync_panel_devices_fingerprint_unknown() -> String {
    t(msg::sync_panel::DEVICES_FINGERPRINT_UNKNOWN)
}

/// 同步面板文案：丢失设备时，在另一台设备上点「移除」即可；移除只阻断它继续访问 relay。
#[must_use]
pub fn sync_panel_devices_hint_manager() -> String {
    t(msg::sync_panel::DEVICES_HINT_MANAGER)
}

/// 同步面板文案：改名只能改本机；任何设备（含管理设备）都不能改其它设备的名字。
#[must_use]
pub fn sync_panel_devices_hint_non_manager() -> String {
    t(msg::sync_panel::DEVICES_HINT_NON_MANAGER)
}

/// 同步面板文案： · 本机
#[must_use]
pub fn sync_panel_devices_self() -> String {
    t(msg::sync_panel::DEVICES_SELF)
}

/// 同步面板文案：设备
#[must_use]
pub fn sync_panel_devices_title() -> String {
    t(msg::sync_panel::DEVICES_TITLE)
}

/// 同步面板文案：批准设备 {id}｜sign {sign}｜hpke {hpke}（请与加入端显示的短 hash 逐字核对）
#[must_use]
pub fn sync_panel_approve_confirm_text(id: &str, sign: &str, hpke: &str) -> String {
    t_with(
        msg::sync_panel::APPROVE_CONFIRM_TEXT,
        &[("id", id), ("sign", sign), ("hpke", hpke)],
    )
}

/// 同步面板文案：确认批准这台设备？
#[must_use]
pub fn sync_panel_approve_confirm_title() -> String {
    t(msg::sync_panel::APPROVE_CONFIRM_TITLE)
}

/// 同步面板文案：已批准 {short}（指纹 {fingerprint}）：请在加入端点「检查状态」导入基线
#[must_use]
pub fn sync_panel_approve_done_changed(short: &str, fingerprint: &str) -> String {
    t_with(
        msg::sync_panel::APPROVE_DONE_CHANGED,
        &[("short", short), ("fingerprint", fingerprint)],
    )
}

/// 同步面板文案：{short} 此前已批准（幂等；未重复签名，指纹 {fingerprint}）
#[must_use]
pub fn sync_panel_approve_done_unchanged(short: &str, fingerprint: &str) -> String {
    t_with(
        msg::sync_panel::APPROVE_DONE_UNCHANGED,
        &[("short", short), ("fingerprint", fingerprint)],
    )
}

/// 同步面板文案：未展开批准：本机没有管理密钥
#[must_use]
pub fn sync_panel_approve_no_manage_key() -> String {
    t(msg::sync_panel::APPROVE_NO_MANAGE_KEY)
}

/// 同步面板文案：等待确认批准：请与加入端核对设备 id 与 sign/hpke 短 hash，再点「确认批准」
#[must_use]
pub fn sync_panel_approve_pending_notice() -> String {
    t(msg::sync_panel::APPROVE_PENDING_NOTICE)
}

/// 同步面板文案：当前没有打开的笔记；apply 需要先在活动文档上持闸冻结（请先打开一篇笔记再试）
#[must_use]
pub fn sync_panel_apply_block_reason_no_document() -> String {
    t(msg::sync_panel::APPLY_BLOCK_REASON_NO_DOCUMENT)
}

/// 同步面板文案：已取消应用新 epoch：没有写入任何内容
#[must_use]
pub fn sync_panel_apply_cancelled() -> String {
    t(msg::sync_panel::APPLY_CANCELLED)
}

/// 同步面板文案：应用新 epoch 需要重新验证授权并导入基线；期间输入会冻结。是否继续？
#[must_use]
pub fn sync_panel_apply_confirm_text() -> String {
    t(msg::sync_panel::APPLY_CONFIRM_TEXT)
}

/// 同步面板文案：未展开应用新 epoch 确认：{reason}
#[must_use]
pub fn sync_panel_apply_not_confirmed(reason: &str) -> String {
    t_with(msg::sync_panel::APPLY_NOT_CONFIRMED, &[("reason", reason)])
}

/// 同步面板文案：应用新 epoch 未提交：{reason}
#[must_use]
pub fn sync_panel_apply_not_submitted(reason: &str) -> String {
    t_with(msg::sync_panel::APPLY_NOT_SUBMITTED, &[("reason", reason)])
}

/// 同步面板文案：等待确认：应用新 epoch 会重新验证授权并导入基线（期间输入冻结）
#[must_use]
pub fn sync_panel_apply_pending_notice() -> String {
    t(msg::sync_panel::APPLY_PENDING_NOTICE)
}

/// 同步面板文案：请求应用新 epoch：由 AppShell 持闸后派发 worker
#[must_use]
pub fn sync_panel_apply_requested() -> String {
    t(msg::sync_panel::APPLY_REQUESTED)
}

/// 同步面板文案：最近错误：{error}
#[must_use]
pub fn sync_panel_error_line(error: &str) -> String {
    t_with(msg::sync_panel::ERROR_LINE, &[("error", error)])
}

/// 同步面板文案：最近错误：无
#[must_use]
pub fn sync_panel_error_none() -> String {
    t(msg::sync_panel::ERROR_NONE)
}

/// 同步面板文案：最近操作：{notice}
#[must_use]
pub fn sync_panel_notice_line(notice: &str) -> String {
    t_with(msg::sync_panel::NOTICE_LINE, &[("notice", notice)])
}

/// 同步面板文案：最近操作：无
#[must_use]
pub fn sync_panel_notice_none() -> String {
    t(msg::sync_panel::NOTICE_NONE)
}

/// 同步面板文案：有操作在途：等收尾后再生成邀请
#[must_use]
pub fn sync_panel_invite_blocked_busy() -> String {
    t(msg::sync_panel::INVITE_BLOCKED_BUSY)
}

/// 同步面板文案：创建端尚未发布初始基线（Create 会自动发布，失败可重试）：请先在同步面板点「重试发布基线」，成功前邀请链接不会生成
#[must_use]
pub fn sync_panel_invite_blocked_no_baseline() -> String {
    t(msg::sync_panel::INVITE_BLOCKED_NO_BASELINE)
}

/// 同步面板文案：本机没有管理密钥（Join/邀请加入的设备）：不能生成邀请链接
#[must_use]
pub fn sync_panel_invite_blocked_no_manage_key() -> String {
    t(msg::sync_panel::INVITE_BLOCKED_NO_MANAGE_KEY)
}

/// 同步面板文案：同步/轮换在途：等收尾后再生成邀请
#[must_use]
pub fn sync_panel_invite_blocked_syncing() -> String {
    t(msg::sync_panel::INVITE_BLOCKED_SYNCING)
}

/// 同步面板文案：worker 已停止：不能生成邀请
#[must_use]
pub fn sync_panel_invite_blocked_worker_stopped() -> String {
    t(msg::sync_panel::INVITE_BLOCKED_WORKER_STOPPED)
}

/// 同步面板文案：已复制邀请链接；关闭面板即失效（链接不再显示）
#[must_use]
pub fn sync_panel_invite_copied() -> String {
    t(msg::sync_panel::INVITE_COPIED)
}

/// 同步面板文案：已复制邀请链接（含一次性 token，默认 15 分钟内有效）：只私发给要加入的那台设备；不要截图/公开发布，剪贴板历史可能保留副本。面板已隐藏链接，关闭面板即失效
#[must_use]
pub fn sync_panel_invite_copied_notice() -> String {
    t(msg::sync_panel::INVITE_COPIED_NOTICE)
}

/// 同步面板文案：链接明文不会显示在面板上：只通过「复制邀请链接」进剪贴板（一次性 token）
#[must_use]
pub fn sync_panel_invite_hidden() -> String {
    t(msg::sync_panel::INVITE_HIDDEN)
}

/// 同步面板文案：还没有可复制的邀请链接：请先点「邀请设备…」
#[must_use]
pub fn sync_panel_invite_no_link() -> String {
    t(msg::sync_panel::INVITE_NO_LINK)
}

/// 同步面板文案：未生成邀请：{reason}
#[must_use]
pub fn sync_panel_invite_not_created(reason: &str) -> String {
    t_with(msg::sync_panel::INVITE_NOT_CREATED, &[("reason", reason)])
}

/// 同步面板文案：邀请设备（单 vault；创建者批准后生效）
#[must_use]
pub fn sync_panel_invite_title() -> String {
    t(msg::sync_panel::INVITE_TITLE)
}

/// 同步面板文案：邀请已过期：请重新生成
#[must_use]
pub fn sync_panel_invite_ttl_expired() -> String {
    t(msg::sync_panel::INVITE_TTL_EXPIRED)
}

/// 同步面板文案：邀请 {minutes} 分 {seconds} 秒内有效（一次性；含令牌，关闭面板即丢）
#[must_use]
pub fn sync_panel_invite_ttl_remaining(minutes: u64, seconds: u64) -> String {
    t_with(
        msg::sync_panel::INVITE_TTL_REMAINING,
        &[
            ("minutes", minutes.to_string().as_str()),
            ("seconds", seconds.to_string().as_str()),
        ],
    )
}

/// 同步面板文案：落盘
#[must_use]
pub fn sync_panel_phase_durability() -> String {
    t(msg::sync_panel::PHASE_DURABILITY)
}

/// 同步面板文案：整合
#[must_use]
pub fn sync_panel_phase_integrating() -> String {
    t(msg::sync_panel::PHASE_INTEGRATING)
}

/// 同步面板文案：准备
#[must_use]
pub fn sync_panel_phase_preparing() -> String {
    t(msg::sync_panel::PHASE_PREPARING)
}

/// 同步面板文案：拉取
#[must_use]
pub fn sync_panel_phase_pulling() -> String {
    t(msg::sync_panel::PHASE_PULLING)
}

/// 同步面板文案：推送
#[must_use]
pub fn sync_panel_phase_pushing() -> String {
    t(msg::sync_panel::PHASE_PUSHING)
}

/// 同步面板文案：传输
#[must_use]
pub fn sync_panel_phase_transport() -> String {
    t(msg::sync_panel::PHASE_TRANSPORT)
}

/// 同步面板文案：发布基线：{reason}
#[must_use]
pub fn sync_panel_publish_blocked(reason: &str) -> String {
    t_with(msg::sync_panel::PUBLISH_BLOCKED, &[("reason", reason)])
}

/// 同步面板文案：发布基线：本机没有管理密钥（Join 设备不能发布）；请用 Create 设备发布
#[must_use]
pub fn sync_panel_publish_blocked_no_manage_key() -> String {
    t(msg::sync_panel::PUBLISH_BLOCKED_NO_MANAGE_KEY)
}

/// 同步面板文案：初始基线未发布：创建后会自动发布，失败可重试（重试需要先打开一篇笔记）
#[must_use]
pub fn sync_panel_publish_hint_missing() -> String {
    t(msg::sync_panel::PUBLISH_HINT_MISSING)
}

/// 同步面板文案：初始基线在创建时自动发布；基线已就绪时此面板不显示发布按钮
#[must_use]
pub fn sync_panel_publish_hint_ready() -> String {
    t(msg::sync_panel::PUBLISH_HINT_READY)
}

/// 同步面板文案：请求发布基线：由 AppShell 持闸后派发 worker
#[must_use]
pub fn sync_panel_publish_requested() -> String {
    t(msg::sync_panel::PUBLISH_REQUESTED)
}

/// 同步面板文案：已排队：{label} {op}
#[must_use]
pub fn sync_panel_queue_accepted(label: &str, op: &str) -> String {
    t_with(
        msg::sync_panel::QUEUE_ACCEPTED,
        &[("label", label), ("op", op)],
    )
}

/// 同步面板文案：已拒绝：{label}（{reason}）
#[must_use]
pub fn sync_panel_queue_rejected(label: &str, reason: &str) -> String {
    t_with(
        msg::sync_panel::QUEUE_REJECTED,
        &[("label", label), ("reason", reason)],
    )
}

/// 同步面板文案：relay：{relay}
#[must_use]
pub fn sync_panel_relay(relay: &str) -> String {
    t_with(msg::sync_panel::RELAY, &[("relay", relay)])
}

/// 同步面板文案：修改设备名：已有操作在途（单操作串行），等空闲再试
#[must_use]
pub fn sync_panel_rename_busy() -> String {
    t(msg::sync_panel::RENAME_BUSY)
}

/// 同步面板文案：设备名必须为 1..=64 个可见字符（不能含换行/控制字符）
#[must_use]
pub fn sync_panel_rename_invalid() -> String {
    t(msg::sync_panel::RENAME_INVALID)
}

/// 同步面板文案：正在修改 {short} 的名字（1–64 字符）
#[must_use]
pub fn sync_panel_rename_notice(short: &str) -> String {
    t_with(msg::sync_panel::RENAME_NOTICE, &[("short", short)])
}

/// 同步面板文案：设备名（1–64 个字符）
#[must_use]
pub fn sync_panel_rename_placeholder() -> String {
    t(msg::sync_panel::RENAME_PLACEHOLDER)
}

/// 同步面板文案：修改 {short} 的名字（1–64 字符；公开元数据，不要填秘密）
#[must_use]
pub fn sync_panel_rename_prompt(short: &str) -> String {
    t_with(msg::sync_panel::RENAME_PROMPT, &[("short", short)])
}

/// 同步面板文案：只能修改本机名字，不能修改其它设备的名字
#[must_use]
pub fn sync_panel_rename_self_only() -> String {
    t(msg::sync_panel::RENAME_SELF_ONLY)
}

/// 同步面板文案：{text}（超时后真实收尾，未丢弃）
#[must_use]
pub fn sync_panel_result_late(text: &str) -> String {
    t_with(msg::sync_panel::RESULT_LATE, &[("text", text)])
}

/// 同步面板文案：确认移除 {short}？
#[must_use]
pub fn sync_panel_revoke_confirm(short: &str) -> String {
    t_with(msg::sync_panel::REVOKE_CONFIRM, &[("short", short)])
}

/// 同步面板文案：已移除 {short}（仅断访问）；认证已刷新，下次同步会重新认证
#[must_use]
pub fn sync_panel_revoke_done_changed(short: &str) -> String {
    t_with(msg::sync_panel::REVOKE_DONE_CHANGED, &[("short", short)])
}

/// 同步面板文案：已移除 {short}（仅断访问）；此前已撤销，认证未再次推进
#[must_use]
pub fn sync_panel_revoke_done_unchanged(short: &str) -> String {
    t_with(msg::sync_panel::REVOKE_DONE_UNCHANGED, &[("short", short)])
}

/// 同步面板文案：移除 {short} 失败：{reason}
#[must_use]
pub fn sync_panel_revoke_failed(short: &str, reason: &str) -> String {
    t_with(
        msg::sync_panel::REVOKE_FAILED,
        &[("short", short), ("reason", reason)],
    )
}

/// 同步面板文案：本机没有管理密钥（Join 设备）：无法移除设备；请用 Create 设备或最新恢复码
#[must_use]
pub fn sync_panel_revoke_no_manage_key() -> String {
    t(msg::sync_panel::REVOKE_NO_MANAGE_KEY)
}

/// 同步面板文案：等待确认：移除 {short}（仅断访问）
#[must_use]
pub fn sync_panel_revoke_pending_notice(short: &str) -> String {
    t_with(msg::sync_panel::REVOKE_PENDING_NOTICE, &[("short", short)])
}

/// 同步面板文案：不能移除本机设备（会立即自断同步与管理访问）
#[must_use]
pub fn sync_panel_revoke_self() -> String {
    t(msg::sync_panel::REVOKE_SELF)
}

/// 同步面板文案：移除设备（不轮换密钥）：仅阻断它对 relay 的访问；旧数据/旧 root 仍可能被解密；管理材料不会被撤销；请保留最新恢复码。
#[must_use]
pub fn sync_panel_revoke_warning() -> String {
    t(msg::sync_panel::REVOKE_WARNING)
}

/// 同步面板文案：轮换可用：会重新加密整库并生成两份候选基线（被移除设备仍可解旧数据）
#[must_use]
pub fn sync_panel_rotate_available_hint() -> String {
    t(msg::sync_panel::ROTATE_AVAILABLE_HINT)
}

/// 同步面板文案：当前没有打开的笔记；轮换需要先在活动文档上持闸冻结（请先打开一篇笔记再试）
#[must_use]
pub fn sync_panel_rotate_block_reason_no_document() -> String {
    t(msg::sync_panel::ROTATE_BLOCK_REASON_NO_DOCUMENT)
}

/// 同步面板文案：本机没有管理密钥（Join 设备不能发起轮换）；请用 Create 设备发起
#[must_use]
pub fn sync_panel_rotate_block_reason_no_manage_key() -> String {
    t(msg::sync_panel::ROTATE_BLOCK_REASON_NO_MANAGE_KEY)
}

/// 同步面板文案：轮换不可用：{reason}
#[must_use]
pub fn sync_panel_rotate_blocked(reason: &str) -> String {
    t_with(msg::sync_panel::ROTATE_BLOCKED, &[("reason", reason)])
}

/// 同步面板文案：已取消轮换：没有写入任何内容（epoch/身份不变）
#[must_use]
pub fn sync_panel_rotate_cancelled() -> String {
    t(msg::sync_panel::ROTATE_CANCELLED)
}

/// 同步面板文案：轮换会用新密钥重新加密整库，并生成两份候选基线；旧 epoch 数据不能再被新设备解密；被移除设备仍可解其已获得的数据；轮换期间输入会冻结。是否继续？
#[must_use]
pub fn sync_panel_rotate_confirm_text() -> String {
    t(msg::sync_panel::ROTATE_CONFIRM_TEXT)
}

/// 同步面板文案：轮换后新设备将无法用恢复码加入
#[must_use]
pub fn sync_panel_rotate_no_recovery_warning() -> String {
    t(msg::sync_panel::ROTATE_NO_RECOVERY_WARNING)
}

/// 同步面板文案：未展开轮换确认：{reason}
#[must_use]
pub fn sync_panel_rotate_not_confirmed(reason: &str) -> String {
    t_with(msg::sync_panel::ROTATE_NOT_CONFIRMED, &[("reason", reason)])
}

/// 同步面板文案：轮换未提交：{reason}
#[must_use]
pub fn sync_panel_rotate_not_submitted(reason: &str) -> String {
    t_with(msg::sync_panel::ROTATE_NOT_SUBMITTED, &[("reason", reason)])
}

/// 同步面板文案：等待确认：轮换会用新密钥重新加密整库（期间输入冻结、自动同步暂停）
#[must_use]
pub fn sync_panel_rotate_pending_notice() -> String {
    t(msg::sync_panel::ROTATE_PENDING_NOTICE)
}

/// 同步面板文案：已勾选重新封装恢复码：请粘贴/输入当前恢复码（空则不提交轮换）
#[must_use]
pub fn sync_panel_rotate_recovery_empty_warning() -> String {
    t(msg::sync_panel::ROTATE_RECOVERY_EMPTY_WARNING)
}

/// 同步面板文案：当前恢复码（遮罩输入；只用于本次重封，提交后立即清空）
#[must_use]
pub fn sync_panel_rotate_recovery_label() -> String {
    t(msg::sync_panel::ROTATE_RECOVERY_LABEL)
}

/// 同步面板文案：当前恢复码 mnrec1…（只用于本次重封）
#[must_use]
pub fn sync_panel_rotate_recovery_placeholder() -> String {
    t(msg::sync_panel::ROTATE_RECOVERY_PLACEHOLDER)
}

/// 同步面板文案：重新封装恢复码（推荐）
#[must_use]
pub fn sync_panel_rotate_reissue() -> String {
    t(msg::sync_panel::ROTATE_REISSUE)
}

/// 同步面板文案：恢复码将随新 epoch 重封，提交后输入框立即清空
#[must_use]
pub fn sync_panel_rotate_reissue_hint() -> String {
    t(msg::sync_panel::ROTATE_REISSUE_HINT)
}

/// 同步面板文案：请求轮换：恢复码将随新 epoch 重封（吊销 {count} 台）；由 AppShell 持闸后派发 worker
#[must_use]
pub fn sync_panel_rotate_requested(count: u64) -> String {
    t_count(
        msg::sync_panel::ROTATE_REQUESTED_ONE,
        msg::sync_panel::ROTATE_REQUESTED_OTHER,
        count,
    )
}

/// 同步面板文案：请求轮换：不重封恢复码（吊销 {count} 台）——{warning}；由 AppShell 持闸后派发 worker
#[must_use]
pub fn sync_panel_rotate_requested_no_reissue(count: u64) -> String {
    let warning = sync_panel_rotate_no_recovery_warning();
    t_count_with(
        msg::sync_panel::ROTATE_REQUESTED_NO_REISSUE_ONE,
        msg::sync_panel::ROTATE_REQUESTED_NO_REISSUE_OTHER,
        count,
        &[("warning", warning.as_str())],
    )
}

/// 同步面板文案：同时把已移除设备写入签名撤销列表
#[must_use]
pub fn sync_panel_rotate_revoke() -> String {
    t(msg::sync_panel::ROTATE_REVOKE)
}

/// 同步面板文案：已移除设备 {count} 台会被写进本次 signed revoke 列表（不手选，按列表状态）
#[must_use]
pub fn sync_panel_rotate_revoked_count(count: u64) -> String {
    t_count(
        msg::sync_panel::ROTATE_REVOKED_COUNT_ONE,
        msg::sync_panel::ROTATE_REVOKED_COUNT_OTHER,
        count,
    )
}

/// 同步面板文案：轮换中（申请/候选/激活/推广）：{detail}
#[must_use]
pub fn sync_panel_rotate_stage_line(detail: &str) -> String {
    t_with(msg::sync_panel::ROTATE_STAGE_LINE, &[("detail", detail)])
}

/// 同步面板文案：轮换中（申请/候选/激活/推广）
#[must_use]
pub fn sync_panel_rotate_stages() -> String {
    t(msg::sync_panel::ROTATE_STAGES)
}

/// 同步面板文案：等待 worker
#[must_use]
pub fn sync_panel_rotate_waiting_worker() -> String {
    t(msg::sync_panel::ROTATE_WAITING_WORKER)
}

/// 同步面板文案：执行中：{label} {op}
#[must_use]
pub fn sync_panel_state_busy(label: &str, op: &str) -> String {
    t_with(msg::sync_panel::STATE_BUSY, &[("label", label), ("op", op)])
}

/// 同步面板文案：已请求取消（执行体不可中断，操作已结束）
#[must_use]
pub fn sync_panel_state_cancel_requested() -> String {
    t(msg::sync_panel::STATE_CANCEL_REQUESTED)
}

/// 同步面板文案：取消中：等待 worker 真实收尾（{op}，闸门保持持有）
#[must_use]
pub fn sync_panel_state_cancelling(op: &str) -> String {
    t_with(msg::sync_panel::STATE_CANCELLING, &[("op", op)])
}

/// 同步面板文案：关闭中
#[must_use]
pub fn sync_panel_state_closing() -> String {
    t(msg::sync_panel::STATE_CLOSING)
}

/// 同步面板文案：失败：{reason}
#[must_use]
pub fn sync_panel_state_failed(reason: &str) -> String {
    t_with(msg::sync_panel::STATE_FAILED, &[("reason", reason)])
}

/// 同步面板文案：等待落盘
#[must_use]
pub fn sync_panel_state_flushing() -> String {
    t(msg::sync_panel::STATE_FLUSHING)
}

/// 同步面板文案：已暂停：{reason}
#[must_use]
pub fn sync_panel_state_paused(reason: &str) -> String {
    t_with(msg::sync_panel::STATE_PAUSED, &[("reason", reason)])
}

/// 同步面板文案：就绪
#[must_use]
pub fn sync_panel_state_ready() -> String {
    t(msg::sync_panel::STATE_READY)
}

/// 同步面板文案：对账中
#[must_use]
pub fn sync_panel_state_reconciling() -> String {
    t(msg::sync_panel::STATE_RECONCILING)
}

/// 同步面板文案：初始化中
#[must_use]
pub fn sync_panel_state_setup() -> String {
    t(msg::sync_panel::STATE_SETUP)
}

/// 同步面板文案：未初始化
#[must_use]
pub fn sync_panel_state_uninitialized() -> String {
    t(msg::sync_panel::STATE_UNINITIALIZED)
}

/// 同步面板文案：等待恢复码备份确认
#[must_use]
pub fn sync_panel_state_waiting_backup() -> String {
    t(msg::sync_panel::STATE_WAITING_BACKUP)
}

/// 同步面板文案：等待输入法结束
#[must_use]
pub fn sync_panel_state_waiting_ime() -> String {
    t(msg::sync_panel::STATE_WAITING_IME)
}

/// 同步面板文案：｜关闭：{close}
#[must_use]
pub fn sync_panel_state_line_close(close: &str) -> String {
    t_with(msg::sync_panel::STATE_LINE_CLOSE, &[("close", close)])
}

/// 同步面板文案：｜在途 {label} {op}
#[must_use]
pub fn sync_panel_state_line_in_flight(label: &str, op: &str) -> String {
    t_with(
        msg::sync_panel::STATE_LINE_IN_FLIGHT,
        &[("label", label), ("op", op)],
    )
}

/// 同步面板文案：状态：{status}
#[must_use]
pub fn sync_panel_state_line_prefix(status: &str) -> String {
    t_with(msg::sync_panel::STATE_LINE_PREFIX, &[("status", status)])
}

/// 同步面板文案：｜{label}：{detail}
#[must_use]
pub fn sync_panel_state_line_progress(label: &str, detail: &str) -> String {
    t_with(
        msg::sync_panel::STATE_LINE_PROGRESS,
        &[("label", label), ("detail", detail)],
    )
}

/// 同步面板文案：可用
#[must_use]
pub fn sync_panel_status_active() -> String {
    t(msg::sync_panel::STATUS_ACTIVE)
}

/// 同步面板文案：已过期
#[must_use]
pub fn sync_panel_status_expired() -> String {
    t(msg::sync_panel::STATUS_EXPIRED)
}

/// 同步面板文案：待批准
#[must_use]
pub fn sync_panel_status_pending() -> String {
    t(msg::sync_panel::STATUS_PENDING)
}

/// 同步面板文案：已移除
#[must_use]
pub fn sync_panel_status_revoked() -> String {
    t(msg::sync_panel::STATUS_REVOKED)
}

/// 同步面板文案：同步：空闲
#[must_use]
pub fn sync_panel_sync_idle() -> String {
    t(msg::sync_panel::SYNC_IDLE)
}

/// 同步面板文案：{task}：{line}
#[must_use]
pub fn sync_panel_sync_line(task: &str, line: &str) -> String {
    t_with(
        msg::sync_panel::SYNC_LINE,
        &[("task", task), ("line", line)],
    )
}

/// 同步面板文案：请求同步：由 AppShell 持闸后派发 worker
#[must_use]
pub fn sync_panel_sync_requested() -> String {
    t(msg::sync_panel::SYNC_REQUESTED)
}

/// 同步面板文案：应用 epoch
#[must_use]
pub fn sync_panel_task_apply_epoch() -> String {
    t(msg::sync_panel::TASK_APPLY_EPOCH)
}

/// 同步面板文案：自动同步
#[must_use]
pub fn sync_panel_task_auto_sync() -> String {
    t(msg::sync_panel::TASK_AUTO_SYNC)
}

/// 同步面板文案：发布
#[must_use]
pub fn sync_panel_task_publish() -> String {
    t(msg::sync_panel::TASK_PUBLISH)
}

/// 同步面板文案：轮换
#[must_use]
pub fn sync_panel_task_rotate() -> String {
    t(msg::sync_panel::TASK_ROTATE)
}

/// 同步面板文案：同步
#[must_use]
pub fn sync_panel_task_sync() -> String {
    t(msg::sync_panel::TASK_SYNC)
}

// ---------------------------------------------------------------------------
// Onboarding · Welcome（仓库选择页）
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// Welcome 控件未就绪
#[must_use]
pub fn onboarding_welcome_controls_not_ready() -> String {
    t(msg::onboarding_welcome::CONTROLS_NOT_READY)
}

/// 本地仓库
#[must_use]
pub fn onboarding_welcome_local_vault_fallback() -> String {
    t(msg::onboarding_welcome::LOCAL_VAULT_FALLBACK)
}

/// 本地仓库 · {name}
#[must_use]
pub fn onboarding_welcome_local_vault_row(name: &str) -> String {
    t_with(msg::onboarding_welcome::LOCAL_VAULT_ROW, &[("name", name)])
}

/// 还没有仓库：从右侧新建本地仓库，或同步远程仓库。
#[must_use]
pub fn onboarding_welcome_empty() -> String {
    t(msg::onboarding_welcome::EMPTY)
}

/// 已保存的仓库
#[must_use]
pub fn onboarding_welcome_saved_vaults() -> String {
    t(msg::onboarding_welcome::SAVED_VAULTS)
}

/// 仓库
#[must_use]
pub fn onboarding_welcome_section_vault() -> String {
    t(msg::onboarding_welcome::SECTION_VAULT)
}

/// 新建本地仓库
#[must_use]
pub fn onboarding_welcome_new_local_title() -> String {
    t(msg::onboarding_welcome::NEW_LOCAL_TITLE)
}

/// 选择一个目录，在其中创建空的 vault.sqlite3（不播种演示内容）
#[must_use]
pub fn onboarding_welcome_new_local_hint() -> String {
    t(msg::onboarding_welcome::NEW_LOCAL_HINT)
}

/// 目录（绝对路径；将在其中创建 vault.sqlite3；已有库请改用「打开本地仓库」）
#[must_use]
pub fn onboarding_welcome_new_local_dir_label() -> String {
    t(msg::onboarding_welcome::NEW_LOCAL_DIR_LABEL)
}

/// 创建并打开
#[must_use]
pub fn onboarding_welcome_new_local_create() -> String {
    t(msg::onboarding_welcome::NEW_LOCAL_CREATE)
}

/// 打开本地仓库
#[must_use]
pub fn onboarding_welcome_open_local_title() -> String {
    t(msg::onboarding_welcome::OPEN_LOCAL_TITLE)
}

/// 打开已有的 vault.sqlite3；缺失时明确报错，不会新建
#[must_use]
pub fn onboarding_welcome_open_local_hint() -> String {
    t(msg::onboarding_welcome::OPEN_LOCAL_HINT)
}

/// 库文件（vault.sqlite3；也可以选目录，提交时自动补 vault.sqlite3）
#[must_use]
pub fn onboarding_welcome_open_local_file_label() -> String {
    t(msg::onboarding_welcome::OPEN_LOCAL_FILE_LABEL)
}

/// 打开
#[must_use]
pub fn onboarding_welcome_open_local_open() -> String {
    t(msg::onboarding_welcome::OPEN_LOCAL_OPEN)
}

/// 同步远程仓库
#[must_use]
pub fn onboarding_welcome_sync_remote_title() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_TITLE)
}

/// 粘贴 mn-pair://create 或 mn-pair://join 链接；自动识别创建/加入，不用手填 relay/vault/恢复码
#[must_use]
pub fn onboarding_welcome_sync_remote_hint() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_HINT)
}

/// 链接（只粘贴一条；创建票据 mn-pair://create 或邀请链接 mn-pair://join）
#[must_use]
pub fn onboarding_welcome_sync_remote_link_label() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_LINK_LABEL)
}

/// 链接严格解析：不是 mn-pair://create / mn-pair://join 的形式、票据/令牌不合法时会在本页内联报错，不联网、不建文件。
#[must_use]
pub fn onboarding_welcome_sync_remote_link_hint() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_LINK_HINT)
}

/// 实例目录（绝对路径；默认在用户文档目录，可修改/浏览；目录内固定 vault.sqlite3）
#[must_use]
pub fn onboarding_welcome_sync_remote_dir_label() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_DIR_LABEL)
}

/// {label}（可选；只影响显示，不改变实例目录）
#[must_use]
pub fn onboarding_welcome_sync_remote_name_label(label: &str) -> String {
    t_with(
        msg::onboarding_welcome::SYNC_REMOTE_NAME_LABEL,
        &[("label", label)],
    )
}

/// 我理解这是开发同步（DEV ONLY / localhost / 非生产），并同意继续
#[must_use]
pub fn onboarding_welcome_sync_remote_consent() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_CONSENT)
}

/// 继续
#[must_use]
pub fn onboarding_welcome_sync_remote_continue() -> String {
    t(msg::onboarding_welcome::SYNC_REMOTE_CONTINUE)
}

/// 粘贴 mn-pair://create 或 mn-pair://join 链接
#[must_use]
pub fn onboarding_welcome_sync_link_placeholder() -> String {
    t(msg::onboarding_welcome::SYNC_LINK_PLACEHOLDER)
}
// ---------------------------------------------------------------------------
// Onboarding · 跨页共用
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 内部状态不一致：请返回欢迎页重试。
#[must_use]
pub fn onboarding_common_state_mismatch() -> String {
    t(msg::onboarding_common::STATE_MISMATCH)
}

/// 上次使用
#[must_use]
pub fn onboarding_common_last_used() -> String {
    t(msg::onboarding_common::LAST_USED)
}

/// 浏览…
#[must_use]
pub fn onboarding_common_browse() -> String {
    t(msg::onboarding_common::BROWSE)
}

/// 返回
#[must_use]
pub fn onboarding_common_back() -> String {
    t(msg::onboarding_common::BACK)
}

/// 复制恢复码（有风险）
#[must_use]
pub fn onboarding_common_copy_recovery_code() -> String {
    t(msg::onboarding_common::COPY_RECOVERY_CODE)
}
// ---------------------------------------------------------------------------
// Onboarding · Create 表单
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 没有待填写的创建表单
#[must_use]
pub fn onboarding_create_empty() -> String {
    t(msg::onboarding_create::EMPTY)
}

/// 用创建链接创建同步实例（v2 一次性票据）
#[must_use]
pub fn onboarding_create_title() -> String {
    t(msg::onboarding_create::TITLE)
}

/// 创建链接（粘贴 mn-pair://create?…&vault=…#ticket=… 后点「应用创建链接」）
#[must_use]
pub fn onboarding_create_link_section() -> String {
    t(msg::onboarding_create::LINK_SECTION)
}

/// 应用创建链接
#[must_use]
pub fn onboarding_create_apply_link() -> String {
    t(msg::onboarding_create::APPLY_LINK)
}

/// 移除链接
#[must_use]
pub fn onboarding_create_clear_link() -> String {
    t(msg::onboarding_create::CLEAR_LINK)
}

/// 一次性票据（默认 15 分钟内有效）：只在内存里提交一次；不写配置/日志，失败不消费票据，但本次界面里的票据会随提交移除（可重新粘贴同一链接）。创建成功后会先到备份页（恢复码只显示一次），配置写入 api_version=2。
#[must_use]
pub fn onboarding_create_ticket_warning() -> String {
    t(msg::onboarding_create::TICKET_WARNING)
}

/// relay：{relay}   ·   vault_id：{id}   ·   API 面：v2
#[must_use]
pub fn onboarding_create_facts(relay: &str, id: &str) -> String {
    t_with(
        msg::onboarding_create::FACTS,
        &[("relay", relay), ("id", id)],
    )
}

/// DEV 状态：remote_tls 初始化已接线（production TLS + 受限初始化，未在真实 relay / Windows 上验证）。不会忽略证书，也不提供私有 CA 导入（请自行安装系统根）。
#[must_use]
pub fn onboarding_create_dev_notice() -> String {
    t(msg::onboarding_create::DEV_NOTICE)
}

/// 尚未应用创建链接：创建授权只来自链接 fragment 里的一次性票据；App 不接收管理凭证/setup secret，也不需要填 vault_id/TTL。
#[must_use]
pub fn onboarding_create_no_link_hint() -> String {
    t(msg::onboarding_create::NO_LINK_HINT)
}

/// 实例目录（绝对路径；默认在用户文档目录，可修改/浏览；目录内固定 vault.sqlite3 / dev-identity.bin）
#[must_use]
pub fn onboarding_create_dir_label() -> String {
    t(msg::onboarding_create::DIR_LABEL)
}

/// 我理解这是开发同步（DEV ONLY / localhost / 非生产），并同意创建
#[must_use]
pub fn onboarding_create_consent() -> String {
    t(msg::onboarding_create::CONSENT)
}

/// 用一次性票据创建
#[must_use]
pub fn onboarding_create_submit() -> String {
    t(msg::onboarding_create::SUBMIT)
}

/// 粘贴创建链接 mn-pair://create?...
#[must_use]
pub fn onboarding_create_link_placeholder() -> String {
    t(msg::onboarding_create::LINK_PLACEHOLDER)
}

/// 正在用一次性票据创建 vault（genesis + 初始恢复槽）…
#[must_use]
pub fn onboarding_create_stage_genesis() -> String {
    t(msg::onboarding_create::STAGE_GENESIS)
}

/// 正在持久化设备身份（受保护）…
#[must_use]
pub fn onboarding_create_stage_persist_identity() -> String {
    t(msg::onboarding_create::STAGE_PERSIST_IDENTITY)
}

/// 正在自动发布初始基线（同步 + 两份 checkpoint）…
#[must_use]
pub fn onboarding_create_stage_publish_baseline() -> String {
    t(msg::onboarding_create::STAGE_PUBLISH_BASELINE)
}
// ---------------------------------------------------------------------------
// Onboarding · Join 表单
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 没有待填写的加入表单
#[must_use]
pub fn onboarding_join_empty() -> String {
    t(msg::onboarding_join::EMPTY)
}

/// 加入已有同步实例（Join）
#[must_use]
pub fn onboarding_join_title() -> String {
    t(msg::onboarding_join::TITLE)
}

/// 本机没有这个设备身份：这是「加入」，不是登录——会用恢复码/邀请自批一个新的普通设备身份（没有管理私钥），不会覆盖创建者或其它设备。
#[must_use]
pub fn onboarding_join_intro() -> String {
    t(msg::onboarding_join::INTRO)
}

/// ① 粘贴邀请链接（推荐；创建者「复制邀请链接」得到）
#[must_use]
pub fn onboarding_join_invite_label() -> String {
    t(msg::onboarding_join::INVITE_LABEL)
}

/// 邀请只到「待批准」：创建者必须在设备管理里核对指纹并批准，本机才拿到数据；链接含一次性令牌，兑换后输入框立即清空、不落盘、不进日志。粘贴邀请后只需要再确认实例目录，relay/vault_id/恢复码可留空。
#[must_use]
pub fn onboarding_join_invite_hint() -> String {
    t(msg::onboarding_join::INVITE_HINT)
}

/// —— 或者手动输入以下信息（恢复码加入）——
#[must_use]
pub fn onboarding_join_manual_divider() -> String {
    t(msg::onboarding_join::MANUAL_DIVIDER)
}

/// relay 地址（按地址自动识别：https → remote_tls；http loopback → local_dev，仅 dev-sync）
#[must_use]
pub fn onboarding_join_relay_label() -> String {
    t(msg::onboarding_join::RELAY_LABEL)
}

/// remote_tls 只接受 HTTPS canonical origin；local_dev 只允许明文 loopback（仅 dev-sync）。非法地址内联报错，不联网。
#[must_use]
pub fn onboarding_join_relay_hint() -> String {
    t(msg::onboarding_join::RELAY_HINT)
}

/// vault_id（32 位十六进制；创建者实例的公开标识）
#[must_use]
pub fn onboarding_join_vault_id_label() -> String {
    t(msg::onboarding_join::VAULT_ID_LABEL)
}

/// vault_id 是公开标识，不遮罩；恢复码才是秘密，千万不要贴进这个框。
#[must_use]
pub fn onboarding_join_vault_id_hint() -> String {
    t(msg::onboarding_join::VAULT_ID_HINT)
}

/// 恢复码（走恢复码加入时填写；mnrec1…、遮罩、不落盘）
#[must_use]
pub fn onboarding_join_recovery_label() -> String {
    t(msg::onboarding_join::RECOVERY_LABEL)
}

/// 可粘贴（Ctrl+V / Shift+Insert）、可全选（Ctrl+A）、Tab 切换字段；提交后输入框立即清空，只在后台线程内存里存在。
#[must_use]
pub fn onboarding_join_recovery_hint() -> String {
    t(msg::onboarding_join::RECOVERY_HINT)
}

/// 实例目录（绝对路径；默认在用户文档目录，可修改/浏览；必须尚不存在或空目录；目录内固定 vault.sqlite3 / dev-identity.bin）
#[must_use]
pub fn onboarding_join_dir_label() -> String {
    t(msg::onboarding_join::DIR_LABEL)
}

/// 与 Create 同一套目录校验与实例锁：已有库/身份/其它文件一律拒绝，不覆盖。
#[must_use]
pub fn onboarding_join_dir_hint() -> String {
    t(msg::onboarding_join::DIR_HINT)
}

/// 加入
#[must_use]
pub fn onboarding_join_submit() -> String {
    t(msg::onboarding_join::SUBMIT)
}

/// DEV 状态：relay 初始化已接线（local_dev / remote_tls；production TLS + 受限初始化，未在真实 relay / Windows 上验证）。不会忽略证书，也不提供私有 CA 导入（请自行安装系统根）。
#[must_use]
pub fn onboarding_join_dev_notice() -> String {
    t(msg::onboarding_join::DEV_NOTICE)
}

/// 32 位十六进制 vault_id
#[must_use]
pub fn onboarding_join_vault_id_placeholder() -> String {
    t(msg::onboarding_join::VAULT_ID_PLACEHOLDER)
}

/// 恢复码 mnrec1…
#[must_use]
pub fn onboarding_join_recovery_placeholder() -> String {
    t(msg::onboarding_join::RECOVERY_PLACEHOLDER)
}

/// 粘贴邀请链接（mn-pair://join?...&pin=…#token=…）后不需要恢复码
#[must_use]
pub fn onboarding_join_invite_placeholder() -> String {
    t(msg::onboarding_join::INVITE_PLACEHOLDER)
}

/// 正在用恢复码自批设备并导入基线（bootstrap）…
#[must_use]
pub fn onboarding_join_stage_bootstrap() -> String {
    t(msg::onboarding_join::STAGE_BOOTSTRAP)
}

/// 正在持久化设备身份（受保护）…
#[must_use]
pub fn onboarding_join_stage_persist_identity() -> String {
    t(msg::onboarding_join::STAGE_PERSIST_IDENTITY)
}
// ---------------------------------------------------------------------------
// Onboarding · 邀请等待页
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 没有等待批准的邀请
#[must_use]
pub fn onboarding_invite_empty() -> String {
    t(msg::onboarding_invite::EMPTY)
}

/// 内部状态不一致：请返回欢迎页重新粘贴邀请链接。
#[must_use]
pub fn onboarding_invite_state_mismatch() -> String {
    t(msg::onboarding_invite::STATE_MISMATCH)
}

/// 等待创建者批准：请在创建端设备面板核对指纹后点「批准…」
#[must_use]
pub fn onboarding_invite_default_status() -> String {
    t(msg::onboarding_invite::DEFAULT_STATUS)
}

/// 等待创建者批准（邀请加入）
#[must_use]
pub fn onboarding_invite_title() -> String {
    t(msg::onboarding_invite::TITLE)
}

/// 当前状态：待批准（PENDING）——本机还没有数据访问权，也没有写入身份/配置
#[must_use]
pub fn onboarding_invite_pending_section() -> String {
    t(msg::onboarding_invite::PENDING_SECTION)
}

/// relay：{relay}（{mode}）
#[must_use]
pub fn onboarding_invite_facts_relay(relay: &str, mode: &str) -> String {
    t_with(
        msg::onboarding_invite::FACTS_RELAY,
        &[("relay", relay), ("mode", mode)],
    )
}

/// vault：{id}
#[must_use]
pub fn onboarding_invite_facts_vault(id: &str) -> String {
    t_with(msg::onboarding_invite::FACTS_VAULT, &[("id", id)])
}

/// 本机设备：{id}
#[must_use]
pub fn onboarding_invite_facts_device(id: &str) -> String {
    t_with(msg::onboarding_invite::FACTS_DEVICE, &[("id", id)])
}

/// 设备指纹：{fingerprint}（与创建端确认框逐字核对）
#[must_use]
pub fn onboarding_invite_facts_fingerprint(fingerprint: &str) -> String {
    t_with(
        msg::onboarding_invite::FACTS_FINGERPRINT,
        &[("fingerprint", fingerprint)],
    )
}

/// sign 短 hash：{sign}｜hpke 短 hash：{hpke}
#[must_use]
pub fn onboarding_invite_facts_hashes(sign: &str, hpke: &str) -> String {
    t_with(
        msg::onboarding_invite::FACTS_HASHES,
        &[("sign", sign), ("hpke", hpke)],
    )
}

/// 邀请有效期：约 {minutes} 分钟（过期只影响兑换；已经兑换的等待不受影响）
#[must_use]
pub fn onboarding_invite_facts_ttl(minutes: u64) -> String {
    t_with(
        msg::onboarding_invite::FACTS_TTL,
        &[("minutes", minutes.to_string().as_str())],
    )
}

/// PENDING 已 durable 保存：关闭窗口后再粘贴同一链接可继续等待/检查，不会重复兑换；身份与配置只会在 bootstrap 成功后写入。
#[must_use]
pub fn onboarding_invite_pending_hint() -> String {
    t(msg::onboarding_invite::PENDING_HINT)
}

/// 检查状态
#[must_use]
pub fn onboarding_invite_check() -> String {
    t(msg::onboarding_invite::CHECK)
}

/// 返回（保留 PENDING）
#[must_use]
pub fn onboarding_invite_back() -> String {
    t(msg::onboarding_invite::BACK)
}

/// 正在兑换邀请（relay 上只产生待批准设备）…
#[must_use]
pub fn onboarding_invite_stage_redeeming() -> String {
    t(msg::onboarding_invite::STAGE_REDEEMING)
}

/// 正在检查批准状态并导入基线（bootstrap）…
#[must_use]
pub fn onboarding_invite_stage_checking() -> String {
    t(msg::onboarding_invite::STAGE_CHECKING)
}

/// 正在持久化设备身份（受保护）…
#[must_use]
pub fn onboarding_invite_stage_persist_identity() -> String {
    t(msg::onboarding_invite::STAGE_PERSIST_IDENTITY)
}
// ---------------------------------------------------------------------------
// Onboarding · Working 进度页
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 正在创建同步实例…
#[must_use]
pub fn onboarding_working_title_create() -> String {
    t(msg::onboarding_working::TITLE_CREATE)
}

/// 正在加入同步实例…
#[must_use]
pub fn onboarding_working_title_join() -> String {
    t(msg::onboarding_working::TITLE_JOIN)
}

/// 正在处理邀请加入…
#[must_use]
pub fn onboarding_working_title_invite() -> String {
    t(msg::onboarding_working::TITLE_INVITE)
}

/// genesis/身份落盘都在专用线程；UI 不冻结。关窗会被拦截，等真实收尾后成功仍会展示恢复码。
#[must_use]
pub fn onboarding_working_hint_create() -> String {
    t(msg::onboarding_working::HINT_CREATE)
}

/// 恢复码自批/bootstrap/身份落盘都在专用线程；UI 不冻结。关窗会被拦截，等真实收尾（成功直接进入主界面）。
#[must_use]
pub fn onboarding_working_hint_join() -> String {
    t(msg::onboarding_working::HINT_JOIN)
}

/// 邀请兑换/检查都在专用线程；兑换只产生待批准设备（PENDING），不会自动获得数据访问权。关窗会被拦截，等真实收尾。
#[must_use]
pub fn onboarding_working_hint_invite() -> String {
    t(msg::onboarding_working::HINT_INVITE)
}

/// 正在联系后台 worker…
#[must_use]
pub fn onboarding_working_no_progress() -> String {
    t(msg::onboarding_working::NO_PROGRESS)
}

/// 取消（等真实收尾）
#[must_use]
pub fn onboarding_working_cancel() -> String {
    t(msg::onboarding_working::CANCEL)
}
// ---------------------------------------------------------------------------
// Onboarding · 备份恢复码页
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 没有待备份的实例
#[must_use]
pub fn onboarding_backup_empty() -> String {
    t(msg::onboarding_backup::EMPTY)
}

/// 备份恢复码（只显示这一次）
#[must_use]
pub fn onboarding_backup_title() -> String {
    t(msg::onboarding_backup::TITLE)
}

/// 恢复码拥有数据/管理恢复能力：离开本页后不再显示、不落盘、不进日志。请抄写或复制到应用之外的离线位置。
#[must_use]
pub fn onboarding_backup_warning() -> String {
    t(msg::onboarding_backup::WARNING)
}

/// vault_id：{id}
#[must_use]
pub fn onboarding_backup_vault_id(id: &str) -> String {
    t_with(msg::onboarding_backup::VAULT_ID, &[("id", id)])
}

/// relay 终端里的 relay_instance_id 是服务器实例标识，不是这个 vault_id；                         当前 relay 仍是单 vault。
#[must_use]
pub fn onboarding_backup_relay_note() -> String {
    t(msg::onboarding_backup::RELAY_NOTE)
}

/// 初始基线已自动发布：可直接复制邀请链接给其他设备（加入端不再缺基线）。
#[must_use]
pub fn onboarding_backup_baseline_published() -> String {
    t(msg::onboarding_backup::BASELINE_PUBLISHED)
}

/// 基线未发布（创建时自动发布失败）：实例/恢复码已保留。请先点「继续进入主界面」，新建或打开一篇笔记后在同步面板点「重试发布基线」；发布成功前邀请链接不会生成（本地前置检查会挡住）。
#[must_use]
pub fn onboarding_backup_baseline_missing() -> String {
    t(msg::onboarding_backup::BASELINE_MISSING)
}

/// 创建告警：{warning}
#[must_use]
pub fn onboarding_backup_create_warning(warning: &str) -> String {
    t_with(
        msg::onboarding_backup::CREATE_WARNING,
        &[("warning", warning)],
    )
}

/// 已复制：剪贴板历史可能保留副本，备份后请清空。
#[must_use]
pub fn onboarding_backup_copied_hint() -> String {
    t(msg::onboarding_backup::COPIED_HINT)
}

/// 邀请其他设备（初始基线在 Create 内自动发布；不要求先发布笔记）
#[must_use]
pub fn onboarding_backup_invite_section() -> String {
    t(msg::onboarding_backup::INVITE_SECTION)
}

/// 「复制邀请链接」生成 v2 一次性邀请（默认 15 分钟），其他设备粘贴链接后是 PENDING，需在本机设备面板批准。链接含 token：只在剪贴板里，UI 不显示明文；只私发，不要截图/公开发布。
#[must_use]
pub fn onboarding_backup_invite_hint() -> String {
    t(msg::onboarding_backup::INVITE_HINT)
}

/// 正在生成邀请链接…
#[must_use]
pub fn onboarding_backup_invite_busy() -> String {
    t(msg::onboarding_backup::INVITE_BUSY)
}

/// 重新生成并复制邀请链接
#[must_use]
pub fn onboarding_backup_invite_regenerate() -> String {
    t(msg::onboarding_backup::INVITE_REGENERATE)
}

/// 复制邀请链接给其他设备
#[must_use]
pub fn onboarding_backup_invite_copy() -> String {
    t(msg::onboarding_backup::INVITE_COPY)
}

/// 已复制邀请链接：token 只在剪贴板，本页不显示明文；再次点击会生成并复制一张新链接（旧的作废）。
#[must_use]
pub fn onboarding_backup_invite_copied() -> String {
    t(msg::onboarding_backup::INVITE_COPIED)
}

/// 邀请已过期：请重新点「复制邀请链接」生成新的
#[must_use]
pub fn onboarding_backup_invite_ttl_expired() -> String {
    t(msg::onboarding_backup::INVITE_TTL_EXPIRED)
}

/// 邀请 {minutes} 分 {seconds} 秒内有效（一次性；链接含 token，只私发给要加入的设备）
#[must_use]
pub fn onboarding_backup_invite_ttl_remaining(minutes: u64, seconds: u64) -> String {
    t_with(
        msg::onboarding_backup::INVITE_TTL_REMAINING,
        &[
            ("minutes", minutes.to_string().as_str()),
            ("seconds", seconds.to_string().as_str()),
        ],
    )
}

/// 已在应用之外备份恢复码
#[must_use]
pub fn onboarding_backup_confirm_checkbox() -> String {
    t(msg::onboarding_backup::CONFIRM_CHECKBOX)
}

/// 继续进入主界面
#[must_use]
pub fn onboarding_backup_continue() -> String {
    t(msg::onboarding_backup::CONTINUE)
}
// ---------------------------------------------------------------------------
// Onboarding · Error 页
//
// 固定文案；动态数据（仓库名/路径/relay/vault_id/恢复码/指纹/数字/错误原文）
// 由调用方原样传入，不翻译。中文与迁移前逐字一致（ADR 0020 §9.5）。
// ---------------------------------------------------------------------------

/// 错误
#[must_use]
pub fn onboarding_error_title() -> String {
    t(msg::onboarding_error::TITLE)
}

/// 没有错误详情
#[must_use]
pub fn onboarding_error_no_detail() -> String {
    t(msg::onboarding_error::NO_DETAIL)
}

/// 返回欢迎页
#[must_use]
pub fn onboarding_error_back_welcome() -> String {
    t(msg::onboarding_error::BACK_WELCOME)
}

/// 本次实例的恢复码（仍未备份到配置之外）
#[must_use]
pub fn onboarding_error_recovery_label() -> String {
    t(msg::onboarding_error::RECOVERY_LABEL)
}

/// 重新读取配置
#[must_use]
pub fn onboarding_error_retry_reload_config() -> String {
    t(msg::onboarding_error::RETRY_RELOAD_CONFIG)
}

/// 重试打开
#[must_use]
pub fn onboarding_error_retry_open_instance() -> String {
    t(msg::onboarding_error::RETRY_OPEN_INSTANCE)
}

/// 重试保存
#[must_use]
pub fn onboarding_error_retry_save_profile() -> String {
    t(msg::onboarding_error::RETRY_SAVE_PROFILE)
}

/// 返回表单重试
#[must_use]
pub fn onboarding_error_retry_create_form() -> String {
    t(msg::onboarding_error::RETRY_CREATE_FORM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use menghunote_i18n::{lock_for_test, Locale, LocaleMode};

    /// 在测试侧独立读取一次锁文件，确认构建期注入值与真正解算的依赖版本一致。
    fn locked_gpui_kit_version(lock: &str) -> &str {
        lock.split("[[package]]")
            .skip(1)
            .find_map(|block| {
                let name = block.lines().find_map(|line| {
                    line.trim()
                        .strip_prefix("name = \"")
                        .and_then(|rest| rest.strip_suffix('"'))
                });
                if name != Some("gpui-kit") {
                    return None;
                }
                block.lines().find_map(|line| {
                    line.trim()
                        .strip_prefix("version = \"")
                        .and_then(|rest| rest.strip_suffix('"'))
                })
            })
            .expect("Cargo.lock 中应有唯一一个 gpui-kit 包")
    }

    #[test]
    fn about_version_uses_the_locked_gpui_kit_version() {
        let guard = lock_for_test();
        let locked = locked_gpui_kit_version(include_str!("../../../Cargo.lock"));

        assert_eq!(
            GPUI_KIT_VERSION, locked,
            "关于页的 GPUI Kit 版本必须等于 Cargo.lock 中实际解算的 gpui-kit 版本"
        );

        for locale in [Locale::ZhCn, Locale::En] {
            guard.reset(locale);
            let rendered = settings_about_version("9.9.9");
            assert!(
                rendered.contains(&format!("GPUI Kit {locked}")),
                "关于页文案应使用锁定版本，实际为：{rendered}"
            );
            assert!(
                rendered.contains("9.9.9"),
                "应用版本仍应正常插值：{rendered}"
            );
            assert!(
                !rendered.contains("{version}") && !rendered.contains("{gpui_kit_version}"),
                "关于页文案不应残留未替换占位符：{rendered}"
            );
        }
    }

    #[test]
    fn migrated_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(sidebar_notes(), "笔记");
        assert_eq!(sidebar_new_note(), "＋ 笔记");
        assert_eq!(sidebar_new_folder(), "＋ 文件夹");
        assert_eq!(sidebar_new_base(), "＋ 数据库");
        assert_eq!(sidebar_export(), "导出");
        assert_eq!(sidebar_exporting(), "导出中…");
        assert_eq!(sidebar_graph(), "图谱");
        assert_eq!(sidebar_settings(), "⚙ 设置");
        assert_eq!(editor_menu_insert(), "插入");
        assert_eq!(editor_menu_table(), "表格");
        assert_eq!(editor_menu_open_link(), "打开链接");
        assert_eq!(editor_menu_copy_markdown(), "复制 Markdown");
        assert_eq!(status_sync_attention(), "同步：需处理");
        assert_eq!(status_sync("已接收"), "同步：已接收");

        guard.reset(Locale::En);
        assert_eq!(sidebar_notes(), "Notes");
        assert_eq!(sidebar_new_note(), "+ Note");
        assert_eq!(sidebar_new_folder(), "+ Folder");
        assert_eq!(sidebar_new_base(), "+ Database");
        assert_eq!(sidebar_export(), "Export");
        assert_eq!(sidebar_exporting(), "Exporting…");
        assert_eq!(sidebar_graph(), "Graph");
        assert_eq!(sidebar_settings(), "⚙ Settings");
        assert_eq!(editor_menu_insert(), "Insert");
        assert_eq!(editor_menu_table(), "Table");
        assert_eq!(editor_menu_open_link(), "Open link");
        assert_eq!(editor_menu_copy_markdown(), "Copy Markdown");
        assert_eq!(status_sync_attention(), "Sync: action needed");
        assert_eq!(status_sync("received"), "Sync: received");
    }

    #[test]
    fn notes_plugin_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(sidebar_new_from_template(), "从模板新建…");
        assert_eq!(sidebar_daily_note(), "今日日记");
        assert_eq!(settings_nav_plugins(), "插件");
        assert_eq!(settings_plugins_title(), "核心插件");
        assert_eq!(settings_plugins_enabled(), "已启用");
        assert_eq!(settings_plugins_disabled(), "已停用");
        assert_eq!(
            settings_sync_unavailable(),
            "当前没有打开的实例：同步面板只对已打开的实例可用。"
        );
        assert_eq!(editor_menu_template(), "模板…");
        assert_eq!(templates_title(), "模板");
        assert!(
            templates_hint().contains("{{date:-1d}}")
                && templates_hint().contains("{{date:-1m:YYYY/MM/DD}}"),
            "模板设置 hint 必须说明相对日期语法"
        );
        assert_eq!(
            templates_example("2026-11-18 08:14"),
            "示例：2026-11-18 08:14（当前设置）"
        );
        assert_eq!(
            templates_empty_missing("模板"),
            "模板文件夹「模板」不存在（不会自动创建）"
        );
        assert_eq!(templates_empty_no_match(), "没有匹配的模板");
        assert_eq!(templates_inserted("日记模板"), "已插入模板「日记模板」");
        assert_eq!(templates_created("周记 2"), "已从模板新建「周记 2」");
        assert_eq!(templates_read_failed("io"), "读取模板正文失败：io");
        assert_eq!(daily_notes_title(), "日记");
        assert!(
            daily_notes_hint().contains("{{date:-1d}}")
                && daily_notes_hint().contains("{{date:+1d}}"),
            "日记设置 hint 必须说明相对日期语法"
        );
        assert!(
            daily_notes_hint().contains("预设")
                && daily_notes_hint().contains("YYYY/MM/YYYY-MM-DD"),
            "日记设置 hint 必须说明日期格式预设与按年月示例"
        );
        assert_eq!(daily_notes_presets_label(), "日期格式预设（点击即保存）");
        assert_eq!(daily_notes_preset_flat(), "平铺");
        assert_eq!(daily_notes_preset_year_month(), "按年月");
        assert_eq!(daily_notes_preset_year_month_day(), "按年月日");
        assert_eq!(daily_notes_preset_recommended(), "推荐");
        assert_eq!(
            daily_notes_out_of_range(),
            "相对日期偏移超出范围（检查日历/日期设置）"
        );
        assert_eq!(
            daily_notes_example("日记/2026-11-18"),
            "今天的日记：日记/2026-11-18"
        );
        assert_eq!(
            daily_notes_created("日记/2026-11-18"),
            "已创建今日日记「日记/2026-11-18」"
        );
        assert_eq!(
            daily_notes_template_missing("模板/日记模板"),
            "日记模板「模板/日记模板」不存在：已创建空日记（可在设置页修正路径）"
        );
        assert_eq!(daily_notes_pick_template(), "选择模板笔记…");
        assert_eq!(daily_notes_picker_title(), "选择日记模板");
        assert_eq!(daily_notes_picker_search(), "搜索");
        assert_eq!(daily_notes_picker_current(), "当前");
        assert_eq!(
            daily_notes_picker_empty_library(),
            "库中还没有笔记；先新建一篇笔记，再选择日记模板"
        );
        assert_eq!(daily_notes_picker_empty_match(), "没有匹配的笔记");

        guard.reset(Locale::En);
        assert_eq!(sidebar_new_from_template(), "New from template…");
        assert_eq!(sidebar_daily_note(), "Today");
        assert_eq!(settings_nav_plugins(), "Plugins");
        assert_eq!(settings_plugins_title(), "Core plugins");
        assert_eq!(settings_plugins_enabled(), "Enabled");
        assert_eq!(settings_plugins_disabled(), "Disabled");
        assert_eq!(editor_menu_template(), "Template…");
        assert_eq!(templates_title(), "Templates");
        assert!(
            templates_hint().contains("{{date:-1d}}") && templates_hint().contains("{{date:+1w}}"),
            "English template hint must document relative dates"
        );
        assert_eq!(
            templates_example("2026-11-18 08:14"),
            "Example: 2026-11-18 08:14 (current settings)"
        );
        assert_eq!(
            templates_empty_missing("Templates"),
            "Template folder \"Templates\" does not exist (never created automatically)"
        );
        assert_eq!(templates_empty_no_match(), "No matching templates");
        assert_eq!(templates_inserted("Weekly"), "Inserted template \"Weekly\"");
        assert_eq!(
            templates_created("Weekly 2"),
            "Created \"Weekly 2\" from a template"
        );
        assert_eq!(daily_notes_title(), "Daily notes");
        assert!(
            daily_notes_hint().contains("{{date:-1d}}")
                && daily_notes_hint().contains("{{date:+1d}}"),
            "English daily-notes hint must document relative dates"
        );
        assert!(
            daily_notes_hint().contains("presets")
                && daily_notes_hint().contains("YYYY/MM/YYYY-MM-DD"),
            "English daily-notes hint must document the date-format presets"
        );
        assert_eq!(
            daily_notes_presets_label(),
            "Date format presets (click to save)"
        );
        assert_eq!(daily_notes_preset_flat(), "Flat");
        assert_eq!(daily_notes_preset_year_month(), "Year / month");
        assert_eq!(daily_notes_preset_year_month_day(), "Year / month / day");
        assert_eq!(daily_notes_preset_recommended(), "Recommended");
        assert_eq!(
            daily_notes_out_of_range(),
            "The relative date offset is out of range (check the calendar/date settings)"
        );
        assert_eq!(
            daily_notes_example("Daily/2026-11-18"),
            "Today's daily note: Daily/2026-11-18"
        );
        assert_eq!(daily_notes_pick_template(), "Choose template note…");
        assert_eq!(daily_notes_picker_title(), "Choose daily template");
        assert_eq!(daily_notes_picker_search(), "Search");
        assert_eq!(daily_notes_picker_current(), "Current");
        assert_eq!(
            daily_notes_picker_empty_library(),
            "No notes in the library yet; create a note first, then choose a daily template"
        );
        assert_eq!(daily_notes_picker_empty_match(), "No matching notes");
    }

    #[test]
    fn local_only_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(local_action(), "仅本地使用（不同步）");
        assert_eq!(local_dev_action(), "继续本地（DEV ONLY，无同步）");
        assert_eq!(local_mode_notice(), "本地模式：不同步");
        assert_eq!(local_open_failed_title(), "无法打开本地笔记库");
        assert_eq!(local_dir_label(), "目录");
        assert_eq!(local_welcome_title(), "没有同步需求？");
        assert_eq!(
            local_path_hint("/data/menghunote/local/vault.sqlite3"),
            "本地库：/data/menghunote/local/vault.sqlite3"
        );
        assert_eq!(
            local_resume_missing("/data/menghunote/local/vault.sqlite3"),
            "上次使用的本地笔记库不存在：/data/menghunote/local/vault.sqlite3；已回到欢迎页（不会自动新建库）"
        );

        guard.reset(Locale::En);
        assert_eq!(local_action(), "Use locally only (no sync)");
        assert_eq!(local_dev_action(), "Continue locally (DEV ONLY, no sync)");
        assert_eq!(local_mode_notice(), "Local mode: not synced");
        assert_eq!(local_open_failed_title(), "Unable to open the local vault");
        assert_eq!(local_dir_label(), "Directory");
        assert_eq!(local_welcome_title(), "Don't need sync?");
        assert_eq!(
            local_path_hint("/data/menghunote/local/vault.sqlite3"),
            "Local vault: /data/menghunote/local/vault.sqlite3"
        );
        assert_eq!(
            local_resume_missing("/data/menghunote/local/vault.sqlite3"),
            "The local vault from last time is missing: /data/menghunote/local/vault.sqlite3; returned to Welcome (no vault was created)"
        );
    }

    #[test]
    fn backlink_labels_use_english_plural_forms() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(sidebar_backlinks(1), "反向链接 1");
        assert_eq!(sidebar_backlinks(3), "反向链接 3");
        assert_eq!(status_backlinks(0), "反向链接 0");
        assert_eq!(sidebar_backlinks_empty(), "没有反向链接");

        guard.reset(Locale::En);
        assert_eq!(sidebar_backlinks(1), "1 backlink");
        assert_eq!(sidebar_backlinks(3), "3 backlinks");
        assert_eq!(status_backlinks(0), "0 backlinks");
        assert_eq!(sidebar_backlinks_empty(), "No backlinks");
    }

    #[test]
    fn settings_labels_are_templates_not_concatenations() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(
            settings_instance_row(&settings_instance(), "abc"),
            "实例 · 本机实例 abc"
        );
        assert_eq!(settings_vault_path("/tmp/a.db"), "库文件：/tmp/a.db");
        assert_eq!(settings_vault_id("v1"), "vault_id：v1");
        assert_eq!(settings_sync_title(), "设置 · 同步");
        assert_eq!(settings_sync_panel_title(), "同步面板");
        assert_eq!(settings_save(), "保存 relay 设置（重启后生效）");

        guard.reset(Locale::En);
        assert_eq!(
            settings_instance_row(&settings_active_now(), "abc"),
            "Active · local instance abc"
        );
        assert_eq!(settings_vault_path("/tmp/a.db"), "Vault file: /tmp/a.db");
        assert_eq!(settings_vault_id("v1"), "vault_id: v1");
        assert_eq!(settings_sync_title(), "Settings · Sync");
        assert_eq!(settings_sync_panel_title(), "Sync panel");
        assert_eq!(
            settings_save(),
            "Save relay settings (takes effect after restart)"
        );
    }

    /// 设置页剩余文案（管理仓库 / V2 实验区 / API 面 / 保存与复制提示 / 安全指纹）：
    /// 中文与迁移前**逐字一致**（含连续空格、全角标点、`「」`、`·`、`\n`），
    /// 动态值（实例 id/显示名/错误原文/公开指纹）原样嵌入。
    #[test]
    fn settings_page_remainder_follows_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(settings_vault_manager_title(), "管理仓库");
        assert_eq!(
            settings_vault_manager_empty(),
            "还没有已保存的 vault；可以点「同步远程仓库…」粘贴创建/邀请链接。"
        );
        assert_eq!(settings_vault_manager_open(), "打开");
        assert_eq!(settings_vault_manager_opened(), "已打开");
        assert_eq!(
            settings_active_now(),
            "当前默认",
            "管理仓库复用设置页的「当前默认」"
        );
        assert_eq!(
            settings_set_active(),
            "设为默认",
            "管理仓库复用设置页的「设为默认」"
        );
        assert_eq!(settings_vault_manager_sync_remote(), "同步远程仓库…");
        assert_eq!(settings_vault_manager_back_welcome(), "返回欢迎页");
        assert_eq!(
            settings_vault_manager_hint(),
            "切换 = 先 flush 关闭当前库并释放实例锁，再打开目标 vault；不重启应用、不热切换 worker。「重命名」只改显示名（sync.json），不移动目录、不改库路径、不碰实例锁。"
        );
        assert_eq!(
            settings_vault_manager_row_meta("v1", "remote_tls", "01234567"),
            "API v1 · remote_tls · vault_id 01234567"
        );
        assert_eq!(
            settings_vault_manager_config_read_failed("io"),
            "配置读取失败：io；先按内存里的列表显示，不自动重建、不改写配置"
        );
        assert_eq!(
            settings_vault_manager_instance_missing("inst-a"),
            "实例不存在：inst-a；配置没有被改动"
        );
        assert_eq!(
            settings_vault_manager_instance_missing_reopen("inst-a"),
            "实例不存在：inst-a；配置没有被改动，请重新打开管理仓库"
        );
        assert_eq!(
            settings_vault_manager_rename_save_failed("io"),
            "配置保存失败：io；名称没有被改动（磁盘原样保留），可修正后重试（不会动实例目录/库/实例锁）"
        );
        assert_eq!(
            settings_vault_manager_renamed("研究"),
            "已保存仓库名称「研究」到 sync.json：只改显示，目录/库路径/实例锁/同步 worker 都没有变化。"
        );
        assert_eq!(
            settings_vault_manager_rename_cleared("研究"),
            "已清除自定义名称：显示回退为目录名「研究」（只改显示，目录/路径没有变化）。"
        );
        assert_eq!(
            settings_vault_manager_already_open("inst-a"),
            "「inst-a」已经是当前打开的 vault：不重建、不重新加载。"
        );
        assert_eq!(
            settings_vault_manager_already_open_notice("inst-a"),
            "「inst-a」已经是当前打开的 vault：不重建、不重新加载（当前库保持不变）。"
        );
        assert_eq!(
            settings_vault_manager_set_default_failed("io"),
            "配置保存失败：io；active 没有被改动，可修正后重试（不会动实例目录）"
        );
        assert_eq!(
            settings_vault_manager_already_default("inst-a"),
            "「inst-a」已经是默认实例：重启后生效（仍会打开它；当前界面不变）。要立刻切换请点同一行的「打开」（关旧开新，不重启）。"
        );
        assert_eq!(
            settings_vault_manager_default_set("inst-a"),
            "已将「inst-a」设为默认：重启后生效；当前主界面保持不变，不热切换 Vault/worker。要立刻切换请点同一行的「打开」（关旧开新，不重启）。"
        );
        assert_eq!(
            settings_vault_manager_sync_remote_notice(),
            "同步远程仓库：粘贴 mn-pair://create（创建票据）或 mn-pair://join（邀请加入）             链接，自动识别；不再需要手填 relay/vault_id/恢复码。"
        );
        assert_eq!(
            settings_vault_manager_back_welcome_notice(),
            "已返回欢迎页：当前笔记库已关闭（已 flush），实例列表仍在；可重新打开、新建或加入 vault。"
        );
        assert_eq!(
            settings_v2_title_expanded(),
            "管理（实验：V2 控制面 / 通道 A 双签，已展开）"
        );
        assert_eq!(
            settings_v2_title_collapsed(),
            "管理（实验：V2 控制面 / 通道 A 双签，默认收起）"
        );
        assert_eq!(settings_v2_collapse(), "收起");
        assert_eq!(settings_v2_expand(), "展开");
        assert_eq!(
            settings_v2_unavailable(),
            "管理面板不可用：当前实例没有真实库路径/管理执行体"
        );
        assert_eq!(
            settings_api_version_line("v2", &settings_api_version_v2_creation()),
            "API 面：v2（一次性票据创建；面在创建时固定，v1/v2 不能混用）"
        );
        assert_eq!(settings_api_version_v1_creation(), "setup secret 创建");
        assert_eq!(settings_api_version_v2_creation(), "一次性票据创建");
        assert_eq!(
            settings_save_instance_missing("inst-a"),
            "配置里找不到 active 实例「inst-a」；请重新打开设置（不自动改配置）"
        );
        assert_eq!(
            settings_save_config_failed("denied"),
            "配置保存失败：denied；库/身份/pin 都没有被改动，也没有重建实例。修正配置目录权限后可重试保存（不要重新 Create/Join）"
        );
        assert_eq!(
            settings_save_mode_saved("remote_tls"),
            "relay 模式已保存为 remote_tls：重启后生效（当前窗口仍是旧模式/旧地址，不热切换）。不会清 pin、不会自动信任新服务器；换 relay instance 请建新实例或重新 Join。"
        );
        assert_eq!(
            settings_save_saved(),
            "relay 已保存：重启后生效。当前窗口仍使用旧 relay（不热切换 Vault/worker）；实例没有重建，pin 没有被清。"
        );
        assert_eq!(
            settings_copy_public_notice(&settings_vault_path_label()),
            "已复制 库路径（公开标识，可给协作者）；不要分享 setup secret、恢复码、根密钥或设备私钥。"
        );
        assert_eq!(settings_vault_path_label(), "库路径");
        assert_eq!(
            settings_copy_fingerprint_unavailable(),
            "安全指纹不可复制：设置面板未打开（不改配置/不联网）"
        );
        assert_eq!(
            settings_copy_fingerprint_notice(),
            "已复制安全指纹（公开值：模式/origin/instance/rev/hash）；它不含 token/恢复码/主密钥，可给协作者带外核对。换服务器/清 pin 不会自动发生。"
        );
        assert_eq!(
            settings_security_retry_unavailable(),
            "安全暂停重试不可用：当前没有打开的实例"
        );
        assert_eq!(
            settings_security_retry_notice(),
            "已按你的核对结果重试同步：本轮仍完整校验 TLS/安全指纹；不会自动清 pin/信任。"
        );
        assert_eq!(
            settings_security_category_paused("Tls", "证书校验失败"),
            "错误类别：安全暂停（Tls）· 证书校验失败"
        );
        assert_eq!(
            settings_security_category_none(),
            "错误类别：无安全暂停（换服务器/清 pin 都不会自动发生）"
        );
        assert_eq!(
            settings_fingerprint_notice(),
            "换服务器 / 清 pin 都不会自动发生：它们是独立的新实例或重新 Join；本页只读。"
        );
        assert_eq!(
            settings_fingerprint_not_trusted(),
            "未建立信任（NeedsTrust）：还没有 durable 控制 pin；不会自动信任，也不提供「信任并继续」。"
        );
        assert_eq!(
            settings_fingerprint_pin_headline(),
            "已提交 durable 控制 pin（下面全部是公开值）"
        );
        assert_eq!(
            settings_fingerprint_corrupt_headline("字节损坏"),
            "控制 pin 损坏（PinCorrupt）：同步停止，不自动重建/清 pin；请人工核对（字节损坏）"
        );
        assert_eq!(
            settings_fingerprint_unavailable_headline("该实例未打开"),
            "尚未读取 pin 指纹：该实例未打开"
        );
        assert_eq!(settings_fingerprint_copy(), "复制安全指纹（公开值）");
        assert_eq!(
            settings_fingerprint_invalid_vault_id(),
            "配置里的 vault_id 不是 32 位十六进制，无法读取 pin"
        );
        assert_eq!(
            settings_fingerprint_no_record_hash(),
            "（无 hash：只有 rev 下界，禁止前进/同 rev 校验）"
        );
        assert_eq!(
            settings_fingerprint_no_anchor(),
            "无锚（首次 genesis 还没有历史锚）"
        );
        assert_eq!(settings_fingerprint_label_mode(), "模式");
        assert_eq!(settings_fingerprint_label_origin(), "canonical origin");
        assert_eq!(settings_fingerprint_label_instance(), "relay instance");
        assert_eq!(settings_fingerprint_label_record(), "record");
        assert_eq!(settings_fingerprint_label_bootstrap(), "bootstrap");
        assert_eq!(
            settings_fingerprint_record_value(21, "01234567…"),
            "rev 21 · hash 01234567…"
        );
        assert_eq!(
            settings_fingerprint_bootstrap_value(7, 3, "01234567…", "76543210…"),
            "rev 7 · epoch 3 · log_id 01234567… · hash 76543210…"
        );
        assert_eq!(
            settings_fingerprint_copy_text("remote_tls", "https://relay.example", "aa", 21, "bb"),
            "relay 模式：remote_tls\ncanonical origin：https://relay.example\nrelay instance：aa\nrecord：rev 21 · hash bb\n"
        );
        assert_eq!(settings_fingerprint_copy_no_hash(), "（无）");
        assert_eq!(
            settings_fingerprint_copy_bootstrap(7, 3, "aa", "bb"),
            "bootstrap：rev 7 · epoch 3 · log_id aa · hash bb\n"
        );
        assert_eq!(
            settings_fingerprint_copy_bootstrap_none(),
            "bootstrap：无锚\n"
        );
        assert_eq!(
            settings_fingerprint_corrupt_copy("字节损坏"),
            "控制 pin 损坏（PinCorrupt）：字节损坏；不自动重建/清 pin"
        );
        assert_eq!(
            settings_fingerprint_unavailable_copy("该实例未打开"),
            "尚未读取 pin 指纹：该实例未打开"
        );
        assert_eq!(
            settings_templates_uninitialized(),
            "模板设置尚未初始化（重新打开设置页）"
        );
        assert_eq!(
            settings_daily_notes_uninitialized(),
            "日记设置尚未初始化（重新打开设置页）"
        );

        guard.reset(Locale::En);
        assert_eq!(settings_vault_manager_title(), "Manage vaults");
        assert_eq!(settings_vault_manager_open(), "Open");
        assert_eq!(settings_vault_manager_opened(), "Opened");
        assert_eq!(settings_vault_manager_sync_remote(), "Sync a remote vault…");
        assert_eq!(
            settings_vault_manager_row_meta("v1", "remote_tls", "01234567"),
            "API v1 · remote_tls · vault_id 01234567"
        );
        assert_eq!(
            settings_v2_unavailable(),
            "Management panel unavailable: the current instance has no real vault path or management host"
        );
        assert_eq!(
            settings_api_version_line("v1", &settings_api_version_v1_creation()),
            "API surface: v1 (created with a setup secret; the surface is fixed at creation, v1/v2 cannot be mixed)"
        );
        assert_eq!(
            settings_copy_public_notice(&settings_vault_path_label()),
            "Copied Vault path (a public identifier you may share with collaborators); never share the setup secret, recovery code, root key or device private key."
        );
        assert_eq!(
            settings_security_category_none(),
            "Error category: no security pause (changing servers or clearing the pin never happens automatically)"
        );
        assert_eq!(settings_fingerprint_label_mode(), "Mode", "英文明细行标签");
        assert_eq!(
            settings_fingerprint_copy_text("remote_tls", "https://relay.example", "aa", 21, "bb"),
            "relay mode: remote_tls\ncanonical origin: https://relay.example\nrelay instance: aa\nrecord: rev 21 · hash bb\n"
        );
        assert_eq!(settings_fingerprint_copy_no_hash(), "(none)");
        assert_eq!(
            settings_fingerprint_copy_bootstrap_none(),
            "bootstrap: no anchor\n"
        );
        assert_eq!(
            settings_templates_uninitialized(),
            "Templates settings are not initialized (reopen the settings page)"
        );
    }

    /// 用户自定义仓库名称：中文默认 + 英文 key 都有（Welcome 表单/管理仓库共用）。
    #[test]
    fn vault_name_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(vault_name_label(), "仓库名称");
        assert_eq!(vault_name_placeholder(), "留空则使用目录名");
        assert_eq!(vault_rename(), "重命名");
        assert_eq!(vault_rename_save(), "保存");
        assert_eq!(vault_rename_cancel(), "取消");

        guard.reset(Locale::En);
        assert_eq!(vault_name_label(), "Vault name");
        assert_eq!(
            vault_name_placeholder(),
            "Leave blank to use the folder name"
        );
        assert_eq!(vault_rename(), "Rename");
        assert_eq!(vault_rename_save(), "Save");
        assert_eq!(vault_rename_cancel(), "Cancel");
    }

    /// 图谱覆盖层固定文案（中文与迁移前逐字一致；英文为自然翻译）。
    #[test]
    fn graph_overlay_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(graph_title(), "图谱");
        assert_eq!(graph_scope_local(), "局部");
        assert_eq!(graph_scope_full(), "全库");
        assert_eq!(graph_reset(), "复位");
        assert_eq!(graph_close(), "关闭");
        assert_eq!(graph_filter_folder(), "文件夹");
        assert_eq!(graph_filter_tags(), "标签");
        assert_eq!(graph_filter_all(), "全部");
        assert_eq!(graph_filter_no_tags(), "无标签");
        assert_eq!(graph_filter_unresolved(), "未解析");
        assert_eq!(graph_filter_arrows(), "方向");
        assert_eq!(graph_search_no_match(), "没有匹配的笔记");
        assert_eq!(
            graph_notice_no_active_note(),
            "没有打开的笔记，已显示全库图"
        );
        assert_eq!(graph_notice_note_missing(), "笔记已不存在");
        assert_eq!(
            graph_notice_unresolved_link("某笔记"),
            "未解析链接：某笔记（不会自动建笔记）"
        );
        assert_eq!(graph_error_build_failed("boom"), "图谱构建失败：boom");
        assert_eq!(
            graph_hint_empty_filtered(3),
            "当前过滤下没有可显示的节点（整库 3 篇）"
        );
        assert_eq!(
            graph_hint_empty(),
            "图谱是空的：先写一篇笔记，再用 [[双链]] 连起来"
        );
        assert_eq!(
            graph_hint_scope_local(2, 5, 4, 1),
            "局部 2 跳 · 节点 5 · 边 4 · 未解析 1"
        );
        assert_eq!(
            graph_hint_scope_full(5, 4, 1),
            "全库 · 节点 5 · 边 4 · 未解析 1"
        );
        assert_eq!(graph_hint_self_links(1), " · 自环 1（不画）");
        assert_eq!(graph_hint_dangling(2), " · 悬空 2（不画）");
        assert_eq!(
            graph_hint_truncated_local(2, 1, 10, 8),
            " · 超过显示上限，只画前 2 个节点 / 1 条边（范围内 10 / 8）"
        );
        assert_eq!(
            graph_hint_truncated_full(2, 1, 10, 8),
            " · 超过显示上限，只画前 2 个节点 / 1 条边（整库 10 / 8）"
        );
        assert_eq!(graph_hint_hidden_nodes(2), " · 已隐藏 2 个节点");
        assert_eq!(graph_hint_ghosts(1), " · 未解析占位 1");

        guard.reset(Locale::En);
        assert_eq!(graph_title(), "Graph");
        assert_eq!(graph_scope_local(), "Local");
        assert_eq!(graph_scope_full(), "Vault");
        assert_eq!(graph_reset(), "Reset");
        assert_eq!(graph_close(), "Close");
        assert_eq!(graph_filter_folder(), "Folder");
        assert_eq!(graph_filter_tags(), "Tags");
        assert_eq!(graph_filter_all(), "All");
        assert_eq!(graph_filter_no_tags(), "No tags");
        assert_eq!(graph_filter_unresolved(), "Unresolved");
        assert_eq!(graph_filter_arrows(), "Arrows");
        assert_eq!(graph_search_no_match(), "No matching notes");
        assert_eq!(
            graph_notice_no_active_note(),
            "No note is open — showing the vault graph"
        );
        assert_eq!(graph_notice_note_missing(), "That note no longer exists");
        assert_eq!(
            graph_notice_unresolved_link("Some note"),
            "Unresolved link: Some note (no note will be created automatically)"
        );
        assert_eq!(
            graph_error_build_failed("boom"),
            "Failed to build graph: boom"
        );
        assert_eq!(
            graph_hint_empty_filtered(3),
            "No nodes to show under the current filters (3 in the vault)"
        );
        assert_eq!(
            graph_hint_empty(),
            "The graph is empty: write a note, then link notes with [[wiki links]]"
        );
        assert_eq!(
            graph_hint_scope_local(2, 5, 4, 1),
            "Local depth 2 · Nodes 5 · Edges 4 · Unresolved 1"
        );
        assert_eq!(
            graph_hint_scope_full(5, 4, 1),
            "Vault · Nodes 5 · Edges 4 · Unresolved 1"
        );
        assert_eq!(graph_hint_self_links(1), " · Self-links 1 (not drawn)");
        assert_eq!(graph_hint_dangling(2), " · Dangling links 2 (not drawn)");
        assert_eq!(
            graph_hint_truncated_local(2, 1, 10, 8),
            " · Over the display limit: showing 2 of 10 nodes / 1 of 8 edges (within range)"
        );
        assert_eq!(
            graph_hint_truncated_full(2, 1, 10, 8),
            " · Over the display limit: showing 2 of 10 nodes / 1 of 8 edges (vault)"
        );
        assert_eq!(graph_hint_hidden_nodes(2), " · Hidden nodes 2");
        assert_eq!(graph_hint_ghosts(1), " · Unresolved placeholders 1");
    }

    /// 搜索浮层固定文案（中文与迁移前逐字一致；英文用 `one`/`other` 两条 key）。
    #[test]
    fn search_overlay_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(search_placeholder(), "搜索笔记…");
        assert_eq!(search_toggle_whole_word(), "整词");
        assert_eq!(search_fold_expand(), "展开");
        assert_eq!(search_fold_collapse(), "收起");
        assert_eq!(search_hits(1), "1 处命中");
        assert_eq!(search_hits(6), "6 处命中");
        assert_eq!(search_count_empty(), "没有匹配的笔记");
        assert_eq!(search_count(0), "没有匹配的笔记");
        assert_eq!(search_count(1), "1 条结果");
        assert_eq!(search_count(42), "42 条结果");
        assert_eq!(search_collapsed_hint(3), "还有 3 行，点标题展开");
        assert_eq!(search_status_preparing(), "索引准备中…");
        assert_eq!(search_status_degraded("缺 3 篇"), "索引降级：缺 3 篇");
        assert_eq!(
            search_status_progress("建立索引", 320, 2000),
            "建立索引 320/2000"
        );
        assert_eq!(search_status_progress_unknown("建立索引"), "建立索引…");
        assert_eq!(
            search_status_progress_percent("建立索引 320/2000", 16),
            "建立索引 320/2000（16%）"
        );
        assert_eq!(search_phase_materialize(), "补齐正文");
        assert_eq!(search_phase_index(), "建立索引");

        guard.reset(Locale::En);
        assert_eq!(search_placeholder(), "Search notes…");
        assert_eq!(search_toggle_whole_word(), "Full word");
        assert_eq!(search_fold_expand(), "Expand");
        assert_eq!(search_fold_collapse(), "Collapse");
        assert_eq!(search_hits(1), "1 match");
        assert_eq!(search_hits(6), "6 matches");
        assert_eq!(search_count_empty(), "No matching notes");
        assert_eq!(search_count(0), "No matching notes");
        assert_eq!(search_count(1), "1 result");
        assert_eq!(search_count(42), "42 results");
        assert_eq!(
            search_collapsed_hint(1),
            "1 more line — click the title to expand"
        );
        assert_eq!(
            search_collapsed_hint(3),
            "3 more lines — click the title to expand"
        );
        assert_eq!(search_status_preparing(), "Preparing index…");
        assert_eq!(
            search_status_degraded("3 notes missing"),
            "Index degraded: 3 notes missing"
        );
        assert_eq!(
            search_status_progress("Building index", 320, 2000),
            "Building index 320/2000"
        );
        assert_eq!(
            search_status_progress_unknown("Building index"),
            "Building index…"
        );
        assert_eq!(
            search_status_progress_percent("Building index 320/2000", 16),
            "Building index 320/2000 (16%)"
        );
        assert_eq!(search_phase_materialize(), "Catching up note text");
        assert_eq!(search_phase_index(), "Building index");
    }

    #[test]
    fn sync_panel_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(sync_panel_banner_dev(), "DEV ONLY / 非生产 / localhost");
        assert_eq!(sync_panel_button_sync(), "同步");
        assert_eq!(sync_panel_button_stop(), "停止");
        assert_eq!(sync_panel_button_publish_retry(), "重试发布基线");
        assert_eq!(sync_panel_button_revoke(), "移除设备（不轮换密钥）");
        assert_eq!(sync_panel_command_sync_once(), "同步一次");
        assert_eq!(sync_panel_command_sync_two_phase(), "同步一次（两阶段）");
        assert_eq!(sync_panel_command_apply_epoch(), "应用新 epoch");
        assert_eq!(sync_panel_busy_in_flight(), "已有操作在途（单操作串行）");
        assert_eq!(
            sync_panel_busy_with_current("已有操作在途（单操作串行）", "#3"),
            "已有操作在途（单操作串行）（当前 #3）"
        );
        assert_eq!(sync_panel_close_pending(), "等待 durable 确认");
        assert_eq!(sync_panel_close_ready(), "可关闭");
        assert_eq!(
            sync_panel_close_blocked("durable 未确认"),
            "不可关闭：durable 未确认"
        );
        assert_eq!(sync_panel_phase_pushing(), "推送");
        assert_eq!(sync_panel_state_uninitialized(), "未初始化");
        assert_eq!(
            sync_panel_state_busy("同步一次", "#3"),
            "执行中：同步一次 #3"
        );
        assert_eq!(
            sync_panel_state_cancelling("#3"),
            "取消中：等待 worker 真实收尾（#3，闸门保持持有）"
        );
        assert_eq!(sync_panel_state_paused("已取消"), "已暂停：已取消");
        assert_eq!(sync_panel_state_failed("boom"), "失败：boom");
        assert_eq!(sync_panel_error_none(), "最近错误：无");
        assert_eq!(sync_panel_notice_none(), "最近操作：无");
        assert_eq!(
            sync_panel_relay("http://127.0.0.1:1"),
            "relay：http://127.0.0.1:1"
        );
        assert_eq!(sync_panel_task_sync(), "同步");
        assert_eq!(sync_panel_task_auto_sync(), "自动同步");
        assert_eq!(sync_panel_sync_idle(), "同步：空闲");
        assert_eq!(
            sync_panel_sync_line("轮换", "已持闸，worker 整合中（#2）"),
            "轮换：已持闸，worker 整合中（#2）"
        );
        assert_eq!(sync_panel_devices_title(), "设备");
        assert_eq!(sync_panel_devices_self(), " · 本机");
        assert_eq!(sync_panel_status_active(), "可用");
        assert_eq!(sync_panel_status_revoked(), "已移除");
        assert_eq!(sync_panel_devices_fingerprint("deadbeef"), "指纹 deadbeef");
        assert_eq!(sync_panel_devices_fingerprint_unknown(), "指纹 —");
        assert_eq!(
            sync_panel_invite_ttl_remaining(14, 5),
            "邀请 14 分 5 秒内有效（一次性；含令牌，关闭面板即丢）"
        );
        assert_eq!(sync_panel_invite_ttl_expired(), "邀请已过期：请重新生成");
        assert_eq!(
            sync_panel_approve_confirm_text("abcd", "1111", "2222"),
            "批准设备 abcd｜sign 1111｜hpke 2222（请与加入端显示的短 hash 逐字核对）"
        );
        assert_eq!(
            sync_panel_rotate_confirm_text(),
            "轮换会用新密钥重新加密整库，并生成两份候选基线；旧 epoch 数据不能再被新设备解密；\
             被移除设备仍可解其已获得的数据；轮换期间输入会冻结。是否继续？"
        );
        assert_eq!(
            sync_panel_rotate_no_recovery_warning(),
            "轮换后新设备将无法用恢复码加入"
        );
        assert_eq!(sync_panel_rotate_stages(), "轮换中（申请/候选/激活/推广）");
        assert_eq!(
            sync_panel_rotate_stage_line("整合中"),
            "轮换中（申请/候选/激活/推广）：整合中"
        );
        assert_eq!(
            sync_panel_rotate_requested(1),
            "请求轮换：恢复码将随新 epoch 重封（吊销 1 台）；由 AppShell 持闸后派发 worker"
        );
        assert_eq!(
            sync_panel_rotate_requested_no_reissue(2),
            "请求轮换：不重封恢复码（吊销 2 台）——轮换后新设备将无法用恢复码加入；由 AppShell 持闸后派发 worker"
        );
        assert_eq!(
            sync_panel_apply_confirm_text(),
            "应用新 epoch 需要重新验证授权并导入基线；期间输入会冻结。是否继续？"
        );
        assert_eq!(
            sync_panel_result_late("已同步 1 个 head"),
            "已同步 1 个 head（超时后真实收尾，未丢弃）"
        );
        assert_eq!(
            sync_panel_revoke_done_unchanged("abababab"),
            "已移除 abababab（仅断访问）；此前已撤销，认证未再次推进"
        );

        guard.reset(Locale::En);
        assert_eq!(
            sync_panel_banner_dev(),
            "DEV ONLY / non-production / localhost"
        );
        assert_eq!(sync_panel_button_sync(), "Sync");
        assert_eq!(sync_panel_command_sync_once(), "Sync once");
        assert_eq!(
            sync_panel_busy_in_flight(),
            "Another operation is already in flight (single operation at a time)"
        );
        assert_eq!(
            sync_panel_busy_with_current(
                "Another operation is already in flight (single operation at a time)",
                "#3"
            ),
            "Another operation is already in flight (single operation at a time) (currently #3)"
        );
        assert_eq!(sync_panel_close_ready(), "Ready to close");
        assert_eq!(
            sync_panel_close_blocked("durable unconfirmed"),
            "Cannot close: durable unconfirmed"
        );
        assert_eq!(sync_panel_phase_pushing(), "Pushing");
        assert_eq!(
            sync_panel_state_busy("Sync once", "#3"),
            "Running: Sync once #3"
        );
        assert_eq!(sync_panel_error_none(), "Last error: none");
        assert_eq!(sync_panel_notice_none(), "Last action: none");
        assert_eq!(sync_panel_task_auto_sync(), "Auto sync");
        assert_eq!(sync_panel_sync_idle(), "Sync: idle");
        assert_eq!(sync_panel_devices_self(), " · this device");
        assert_eq!(sync_panel_status_active(), "Active");
        assert_eq!(
            sync_panel_invite_ttl_remaining(14, 5),
            "The invite is valid for 14 min 5 s (one-time; contains a token and is lost when the panel closes)"
        );
        assert_eq!(
            sync_panel_rotate_requested(1),
            "Rotation requested: the recovery code will be rewrapped under the new epoch (revoking 1 device); AppShell holds the gate, then dispatches the worker"
        );
        assert_eq!(
            sync_panel_rotate_requested(2),
            "Rotation requested: the recovery code will be rewrapped under the new epoch (revoking 2 devices); AppShell holds the gate, then dispatches the worker"
        );
        assert_eq!(
            sync_panel_revoke_done_unchanged("abababab"),
            "Removed abababab (access only); it was already revoked, so credentials were not advanced again"
        );
    }

    /// 状态行是**拼接**出来的：模板 + 动态值必须与迁移前逐字一致（含全角分隔符）。
    #[test]
    fn sync_panel_state_line_is_byte_exact() {
        let guard = lock_for_test();
        guard.reset(Locale::ZhCn);

        let mut line = sync_panel_state_line_prefix("执行中：同步一次 #3");
        line.push_str(&sync_panel_state_line_in_flight("同步一次", "#3"));
        line.push_str(&sync_panel_state_line_progress("推送", "推送 2 条"));
        line.push_str(&sync_panel_state_line_close("等待 durable 确认"));
        assert_eq!(
            line,
            "状态：执行中：同步一次 #3｜在途 同步一次 #3｜推送：推送 2 条｜关闭：等待 durable 确认"
        );
    }

    /// onboarding 页面固定文案（中文与迁移前逐字一致；英文自然翻译）。
    ///
    /// 覆盖 Welcome/Create/Join/邀请等待/Working/备份恢复码/Error 七个页面的
    /// 代表性文案与模板：`·`/`｜`/`——`/全角冒号/连续空格都必须逐字保留。
    #[test]
    fn onboarding_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(onboarding_welcome_saved_vaults(), "已保存的仓库");
        assert_eq!(onboarding_welcome_local_vault_row("v"), "本地仓库 · v");
        assert_eq!(onboarding_common_browse(), "浏览…");
        assert_eq!(
            onboarding_create_facts("http://r", "abc"),
            "relay：http://r   ·   vault_id：abc   ·   API 面：v2"
        );
        assert_eq!(
            onboarding_join_manual_divider(),
            "—— 或者手动输入以下信息（恢复码加入）——"
        );
        assert_eq!(
            onboarding_invite_facts_relay("http://r", "remote_tls"),
            "relay：http://r（remote_tls）"
        );
        assert_eq!(
            onboarding_invite_facts_hashes("aa", "bb"),
            "sign 短 hash：aa｜hpke 短 hash：bb"
        );
        assert_eq!(
            onboarding_backup_relay_note(),
            "relay 终端里的 relay_instance_id 是服务器实例标识，不是这个 vault_id；                         当前 relay 仍是单 vault。"
        );
        assert_eq!(
            onboarding_backup_invite_ttl_remaining(14, 5),
            "邀请 14 分 5 秒内有效（一次性；链接含 token，只私发给要加入的设备）"
        );
        assert_eq!(onboarding_error_retry_save_profile(), "重试保存");
        assert_eq!(onboarding_working_cancel(), "取消（等真实收尾）");
        assert_eq!(
            onboarding_create_stage_genesis(),
            "正在用一次性票据创建 vault（genesis + 初始恢复槽）…"
        );

        guard.reset(Locale::En);
        assert_eq!(onboarding_welcome_saved_vaults(), "Saved vaults");
        assert_eq!(onboarding_welcome_local_vault_row("v"), "Local vault · v");
        assert_eq!(onboarding_common_browse(), "Browse…");
        assert_eq!(
            onboarding_create_facts("http://r", "abc"),
            "relay: http://r   ·   vault_id: abc   ·   API surface: v2"
        );
        assert_eq!(
            onboarding_join_manual_divider(),
            "—— or enter the following manually (join with recovery code) ——"
        );
        assert_eq!(
            onboarding_invite_facts_relay("http://r", "remote_tls"),
            "relay: http://r (remote_tls)"
        );
        assert_eq!(
            onboarding_invite_facts_hashes("aa", "bb"),
            "sign short hash: aa｜hpke short hash: bb"
        );
        assert_eq!(
            onboarding_backup_relay_note(),
            "relay_instance_id in the relay terminal is the server instance identifier, not this vault_id; the relay is still single-vault."
        );
        assert_eq!(
            onboarding_backup_invite_ttl_remaining(14, 5),
            "The invite is valid for 14 min 5 s (one-time; the link contains a token, share it privately only with the device that is joining)"
        );
        assert_eq!(onboarding_error_retry_save_profile(), "Retry saving");
        assert_eq!(
            onboarding_working_cancel(),
            "Cancel (wait for real completion)"
        );
        assert_eq!(
            onboarding_create_stage_genesis(),
            "Creating the vault with the one-time ticket (genesis + initial recovery slot)…"
        );
    }

    /// 编辑器切片固定文案（中文与迁移前逐字一致；英文自然翻译）。
    ///
    /// 覆盖对象状态占位 / 表格工具条 / 复制 notice / 附件保存 / 链接错误与
    /// 确认框 / 插入闸门 / 空态：`…`、`（）`、`「」`、`：`、`+ ` 前缀都逐字保留；
    /// 动态值（文件名/错误原文/标题/live_rev）原样嵌入。
    #[test]
    fn editor_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(editor_image_loading(), "图片加载中…");
        assert_eq!(editor_image_missing(), "图片缺失或待同步");
        assert_eq!(editor_image_failed(), "图片无法预览");
        assert_eq!(editor_canvas_loading(), "画布预览加载中…");
        assert_eq!(editor_canvas_missing(), "画布笔记不存在");
        assert_eq!(editor_canvas_failed(), "画布预览失败");
        assert_eq!(editor_mermaid_waiting(), "等待光标移出后渲染…");
        assert_eq!(editor_mermaid_loading(), "Mermaid 渲染中…");
        assert_eq!(editor_mermaid_failed(), "Mermaid 渲染失败");
        assert_eq!(editor_table_add_row(), "加行");
        assert_eq!(editor_table_add_column(), "加列");
        assert_eq!(editor_table_delete_row(), "删除行");
        assert_eq!(editor_table_delete_column(), "删除列");
        assert_eq!(editor_table_insert_row(), "+ 行");
        assert_eq!(editor_table_insert_column(), "+ 列");
        assert_eq!(editor_copy_link(), "已复制链接");
        assert_eq!(editor_copy_markdown(), "已复制 Markdown");
        assert_eq!(editor_copy_image(), "已复制图片");
        assert_eq!(editor_copy_code(), "已复制代码");
        assert_eq!(
            editor_attachment_invalid_link(),
            "无效的附件链接（asset:// 需要 64 位小写哈希）"
        );
        assert_eq!(editor_attachment_pick_folder(), "选择保存附件的文件夹");
        assert_eq!(
            editor_attachment_saved("附件-0123abcd.png"),
            "已保存附件：附件-0123abcd.png"
        );
        assert_eq!(
            editor_attachment_not_downloaded(),
            "附件字节尚未下载到本机，请先同步"
        );
        assert_eq!(
            editor_attachment_save_failed("磁盘已满"),
            "保存附件失败：磁盘已满"
        );
        assert_eq!(editor_link_target_empty(), "链接目标为空");
        assert_eq!(editor_link_heading_empty(), "链接标题为空");
        assert_eq!(editor_link_heading_not_found("标题"), "未找到标题「标题」");
        assert_eq!(
            editor_link_rewrite_compose_failed("越界"),
            "构造链接改写请求失败：越界"
        );
        assert_eq!(editor_link_rewrite_not_accepted(), "链接改写请求未被受理");
        assert_eq!(
            editor_link_rewrite_denied("CompositionActive"),
            "链接改写被拒：CompositionActive"
        );
        assert_eq!(editor_link_confirm_title(), "打开外部链接？");
        assert_eq!(editor_link_confirm_cancel(), "取消");
        assert_eq!(editor_link_confirm_open(), "打开");
        assert_eq!(
            editor_link_confirm_target("file://host"),
            "目标：file://host"
        );
        assert_eq!(editor_link_confirm_remember(), "记住此 scheme（仅本机）");
        assert_eq!(
            editor_insert_sync_gate_rewrite(),
            "同步持闸中，未改写当前笔记"
        );
        assert_eq!(editor_insert_ime_rewrite(), "输入法组合中，未改写当前笔记");
        assert_eq!(
            editor_insert_sync_gate_paste(),
            "同步持闸中，暂不能粘贴/拖放导入"
        );
        assert_eq!(editor_insert_ime_paste(), "输入法组合中：请先上屏或按 Esc");
        assert_eq!(
            editor_insert_cell_edit(),
            "单元格编辑中：请先提交（Enter）或取消（Esc）"
        );
        assert_eq!(editor_insert_clipboard_empty(), "剪贴板里没有可插入的内容");
        assert_eq!(editor_insert_anchor_changed(), "插入点已变化，请重试");
        assert_eq!(editor_insert_failed("越界"), "插入失败：越界");
        assert_eq!(
            editor_insert_rejected("CompositionActive"),
            "插入被拒（CompositionActive）"
        );
        assert_eq!(editor_insert_stale(42), "插入基准过期（当前 live_rev=42）");
        assert_eq!(
            editor_insert_not_applied(),
            "插入未生效（输入被冻结或编辑请求为空）"
        );
        assert_eq!(editor_empty_no_note(), "没有打开的笔记（从左侧选一篇）");

        guard.reset(Locale::En);
        assert_eq!(editor_image_loading(), "Loading image…");
        assert_eq!(editor_image_missing(), "Image missing or not yet synced");
        assert_eq!(editor_image_failed(), "Image preview unavailable");
        assert_eq!(editor_canvas_loading(), "Loading canvas preview…");
        assert_eq!(editor_canvas_missing(), "Canvas note not found");
        assert_eq!(editor_canvas_failed(), "Canvas preview failed");
        assert_eq!(
            editor_mermaid_waiting(),
            "Waiting for the cursor to leave before rendering…"
        );
        assert_eq!(editor_mermaid_loading(), "Rendering Mermaid…");
        assert_eq!(editor_mermaid_failed(), "Mermaid rendering failed");
        assert_eq!(editor_table_add_row(), "Add row");
        assert_eq!(editor_table_add_column(), "Add column");
        assert_eq!(editor_table_delete_row(), "Delete row");
        assert_eq!(editor_table_delete_column(), "Delete column");
        assert_eq!(editor_table_insert_row(), "+ Row");
        assert_eq!(editor_table_insert_column(), "+ Column");
        assert_eq!(editor_copy_link(), "Link copied");
        assert_eq!(editor_copy_markdown(), "Markdown copied");
        assert_eq!(editor_copy_image(), "Image copied");
        assert_eq!(editor_copy_code(), "Code copied");
        assert_eq!(
            editor_attachment_invalid_link(),
            "Invalid attachment link (asset:// needs a 64-character lowercase hash)"
        );
        assert_eq!(
            editor_attachment_pick_folder(),
            "Choose a folder to save the attachment"
        );
        assert_eq!(
            editor_attachment_saved("attachment-0123abcd.png"),
            "Attachment saved: attachment-0123abcd.png"
        );
        assert_eq!(
            editor_attachment_not_downloaded(),
            "The attachment bytes are not downloaded on this device yet; sync first"
        );
        assert_eq!(
            editor_attachment_save_failed("disk full"),
            "Saving the attachment failed: disk full"
        );
        assert_eq!(editor_link_target_empty(), "Link target is empty");
        assert_eq!(editor_link_heading_empty(), "Link heading is empty");
        assert_eq!(
            editor_link_heading_not_found("Heading"),
            "Heading \"Heading\" not found"
        );
        assert_eq!(
            editor_link_rewrite_compose_failed("out of range"),
            "Failed to build the link rewrite request: out of range"
        );
        assert_eq!(
            editor_link_rewrite_not_accepted(),
            "The link rewrite request was not accepted"
        );
        assert_eq!(
            editor_link_rewrite_denied("CompositionActive"),
            "Link rewrite rejected: CompositionActive"
        );
        assert_eq!(editor_link_confirm_title(), "Open external link?");
        assert_eq!(editor_link_confirm_cancel(), "Cancel");
        assert_eq!(editor_link_confirm_open(), "Open");
        assert_eq!(
            editor_link_confirm_target("file://host"),
            "Target: file://host"
        );
        assert_eq!(
            editor_link_confirm_remember(),
            "Remember this scheme (this device only)"
        );
        assert_eq!(
            editor_insert_sync_gate_rewrite(),
            "Sync gate is held; the current note was not rewritten"
        );
        assert_eq!(
            editor_insert_ime_rewrite(),
            "IME composition is active; the current note was not rewritten"
        );
        assert_eq!(
            editor_insert_sync_gate_paste(),
            "Sync gate is held; paste/drop import is unavailable right now"
        );
        assert_eq!(
            editor_insert_ime_paste(),
            "IME composition is active: commit the text or press Esc first"
        );
        assert_eq!(
            editor_insert_cell_edit(),
            "Table cell editing is active: commit with Enter or cancel with Esc first"
        );
        assert_eq!(
            editor_insert_clipboard_empty(),
            "There is nothing in the clipboard that can be inserted"
        );
        assert_eq!(
            editor_insert_anchor_changed(),
            "The insertion point changed; please try again"
        );
        assert_eq!(
            editor_insert_failed("out of range"),
            "Insertion failed: out of range"
        );
        assert_eq!(
            editor_insert_rejected("CompositionActive"),
            "Insertion rejected (CompositionActive)"
        );
        assert_eq!(
            editor_insert_stale(42),
            "Insertion base is stale (current live_rev=42)"
        );
        assert_eq!(
            editor_insert_not_applied(),
            "Insertion did not take effect (input is frozen or the edit request was empty)"
        );
        assert_eq!(
            editor_empty_no_note(),
            "No note open (select one from the sidebar)"
        );
    }

    /// 侧栏 / 历史 / 回收站切片固定文案（中文与迁移前逐字一致；英文自然翻译）。
    ///
    /// 覆盖右键菜单 / 重命名错误与联动提示 / 导入导出 / 删除移动 / 历史覆盖层 /
    /// 回收站覆盖层：`…`、`（）`、`「」`、`：`、`；` 与「篇 / 条」空格都逐字保留；
    /// 动态值（标题/名字/路径/错误原文/计数）原样嵌入。
    #[test]
    fn sidebar_history_trash_labels_follow_the_global_locale() {
        let guard = lock_for_test();

        guard.reset(Locale::ZhCn);
        assert_eq!(sidebar_menu_rename(), "重命名");
        assert_eq!(sidebar_menu_new_note(), "新建笔记");
        assert_eq!(sidebar_menu_new_folder(), "新建文件夹");
        assert_eq!(sidebar_menu_delete(), "删除");
        assert_eq!(sidebar_menu_confirm_delete(), "确认删除");
        assert_eq!(sidebar_menu_confirm_delete_folder(), "确认删除文件夹");
        assert_eq!(sidebar_rename_blank_title(), "标题不能为空");
        assert_eq!(
            sidebar_rename_duplicate("旧标题"),
            "同一文件夹里已有笔记「旧标题」，请换个名字"
        );
        assert_eq!(sidebar_rename_links_pending(3), "将同时更新 3 条链接");
        assert_eq!(
            sidebar_rename_links_read_failed("新标题"),
            "已重命名为「新标题」；读取待更新链接失败（详见 stderr）"
        );
        assert_eq!(
            sidebar_rename_links_rewritten("新标题", 2, 5, 1, "（可重试）"),
            "已重命名为「新标题」；更新 2 篇 / 5 条链接，失败 1 篇（可重试）"
        );
        assert_eq!(
            sidebar_rename_links_rewritten("新标题", 2, 5, 0, ""),
            "已重命名为「新标题」；更新 2 篇 / 5 条链接，失败 0 篇"
        );
        assert_eq!(sidebar_rename_retry_suffix(), "（可重试）");
        assert_eq!(sidebar_rename_select_first(), "先在左侧选中一行，再按 F2");
        assert_eq!(sidebar_rename_selection_missing(), "选中的节点已不在列表里");
        assert_eq!(
            sidebar_import_attachments("粘贴", 2, 1024, 3),
            "已粘贴 2 个附件（1024 字节，引用 3 条）"
        );
        assert_eq!(
            sidebar_import_failed("拖放", "不支持的图片格式"),
            "拖放失败：不支持的图片格式"
        );
        assert_eq!(
            sidebar_import_base_imported("数据.base"),
            "已导入「数据.base」"
        );
        assert_eq!(
            sidebar_import_base_failed("非法 UTF-8"),
            "导入 .base 失败：非法 UTF-8"
        );
        assert_eq!(sidebar_import_base_batch(3), "已导入 3 个 .base 文件");
        assert_eq!(
            sidebar_import_base_batch_mixed(2, 1),
            "导入完成：成功 2 个，失败 1 个"
        );
        assert_eq!(sidebar_export_in_progress(), "导出正在进行中…");
        assert_eq!(sidebar_export_no_vault_dir(), "找不到库所在目录，无法导出");
        assert_eq!(sidebar_export_starting(), "正在导出…");
        assert_eq!(
            sidebar_export_create_dir_failed("/vault/export", "权限不足"),
            "建导出目录失败 /vault/export：权限不足"
        );
        assert_eq!(sidebar_export_failed("磁盘已满"), "导出失败：磁盘已满");
        assert_eq!(
            sidebar_export_done(12, "/vault/export/20261127"),
            "已导出 12 篇到 /vault/export/20261127"
        );
        assert_eq!(
            sidebar_export_done_with_failures(12, "/vault/export/20261127", 2),
            "已导出 12 篇到 /vault/export/20261127，失败 2 条"
        );
        assert_eq!(
            sidebar_create_not_visible(),
            "新建成功，但列表里暂时看不到（稍后刷新）"
        );
        assert_eq!(sidebar_create_base_created("数据库"), "已创建「数据库」");
        assert_eq!(sidebar_delete_folder("项目"), "已删除文件夹「项目」");
        assert_eq!(
            sidebar_delete_folder_with_notes("项目", 3),
            "已删除文件夹「项目」（3 篇笔记已移入回收站）"
        );
        assert_eq!(
            sidebar_delete_folder_missing(),
            "删除失败：侧栏树里找不到该目录"
        );
        assert_eq!(sidebar_delete_save_pending(), "保存未完成，稍后再删除");
        assert_eq!(sidebar_move_node_missing(), "要移动的节点已不在列表里");
        assert_eq!(sidebar_move_target_missing(), "目标文件夹已不存在");
        assert_eq!(
            sidebar_move_not_folder("笔记A"),
            "「笔记A」不是文件夹，不能作为拖放目标（可拖到文件夹或侧栏空白处）"
        );
        assert_eq!(sidebar_move_onto_self(), "不能把节点拖到它自己上面");
        assert_eq!(
            sidebar_move_into_descendant("项目"),
            "不能把「项目」移进它自己的子文件夹"
        );
        assert_eq!(sidebar_move_already_there("项目"), "「项目」已经在该位置");
        assert_eq!(
            sidebar_move_duplicate("笔记A"),
            "目标文件夹里已有同名笔记「笔记A」，不能移动"
        );
        assert_eq!(sidebar_move_all_there(), "选中的节点都已经在该位置");
        assert_eq!(
            sidebar_move_batch_duplicate("笔记A"),
            "要移动的笔记里有两篇同名「笔记A」，先把名字区分开"
        );
        assert_eq!(sidebar_move_moved(4), "已移动 4 项");
        assert_eq!(sidebar_structure_sync_frozen(), "同步进行中，稍后再改结构");
        assert_eq!(sidebar_tree_load_failed(), "读取笔记树失败（详见 stderr）");
        assert_eq!(sidebar_backlinks_source_missing(), "来源笔记已不存在");

        assert_eq!(history_menu_label(), "历史记录…");
        assert_eq!(history_panel_title(), "历史记录");
        assert_eq!(
            history_empty(),
            "还没有本机历史版本（编辑停止约 2 秒后会自动记录）"
        );
        assert_eq!(history_preview_hint(), "选择左侧版本以只读预览");
        assert_eq!(history_read_only_preview(), "只读预览");
        assert_eq!(history_empty_body(), "（该版本正文为空）");
        assert_eq!(history_restore_label(), "恢复为新笔记");
        assert_eq!(history_close(), "关闭");
        assert_eq!(
            history_restored("标题（历史）"),
            "已恢复为新笔记「标题（历史）」"
        );
        assert_eq!(
            history_restore_rejected("标题（历史）"),
            "恢复失败：「标题（历史）」正文写入被拒绝"
        );
        assert_eq!(
            history_restore_list_failed(),
            "恢复失败：新笔记没有出现在列表里"
        );
        assert_eq!(history_restore_open_failed(), "恢复失败：无法打开新笔记");
        assert_eq!(
            history_capture_failed(),
            "历史版本写入失败（正文保存不受影响）"
        );
        assert_eq!(
            history_load_failed("database is locked"),
            "历史记录加载失败：database is locked"
        );
        assert_eq!(history_version_missing(), "该历史版本已不存在");
        assert_eq!(history_read_version_failed("io"), "读取历史版本失败：io");
        assert_eq!(history_note_fallback_title(), "笔记");
        assert_eq!(history_empty_title_fallback(), "历史笔记");
        assert_eq!(history_restore_title("旧标题", ""), "旧标题（历史）");
        assert_eq!(
            history_restore_title("流程图", ".excalidraw"),
            "流程图（历史）.excalidraw"
        );
        assert_eq!(history_source_local(), "本机");
        assert_eq!(history_source_sync(), "同步");
        assert_eq!(history_source_checkpoint(), "基线");

        assert_eq!(trash_panel_title(), "回收站");
        assert_eq!(trash_empty(), "回收站是空的");
        assert_eq!(trash_root_label(), "根目录");
        assert_eq!(trash_restore(), "恢复");
        assert_eq!(trash_close(), "关闭");
        assert_eq!(trash_restored(), "已恢复");
        assert_eq!(trash_restore_failed(), "恢复失败（详见 stderr）");
        assert_eq!(trash_restore_sync_frozen(), "同步进行中，稍后再恢复");
        assert_eq!(trash_restore_list_failed(), "恢复失败：笔记没有出现在侧栏");
        assert_eq!(trash_load_failed(), "回收站加载失败");
        assert_eq!(
            trash_load_failed_detail("database is locked"),
            "回收站加载失败：database is locked"
        );
        assert_eq!(trash_purge(), "彻底删除");
        assert_eq!(trash_purge_confirm(), "确认彻底删除");
        assert_eq!(trash_purged(), "已彻底删除");
        assert_eq!(trash_purge_failed(), "彻底删除失败（详见 stderr）");

        guard.reset(Locale::En);
        assert_eq!(sidebar_menu_rename(), "Rename");
        assert_eq!(
            sidebar_menu_confirm_delete_folder(),
            "Confirm folder delete"
        );
        assert_eq!(sidebar_rename_blank_title(), "The title cannot be empty");
        assert_eq!(
            sidebar_rename_duplicate("Old title"),
            "A note named \"Old title\" already exists in this folder; choose another name"
        );
        assert_eq!(
            sidebar_rename_links_pending(1),
            "1 link will also be updated"
        );
        assert_eq!(
            sidebar_rename_links_pending(3),
            "3 links will also be updated"
        );
        assert_eq!(
            sidebar_rename_links_rewritten("New title", 2, 5, 0, ""),
            "Renamed to \"New title\"; updated 2 notes / 5 links, 0 notes failed"
        );
        assert_eq!(
            sidebar_import_attachments("Paste", 1, 1024, 3),
            "Paste: 1 attachment imported (1024 bytes, 3 references)"
        );
        assert_eq!(
            sidebar_import_attachments("Paste", 2, 1024, 3),
            "Paste: 2 attachments imported (1024 bytes, 3 references)"
        );
        assert_eq!(
            sidebar_export_in_progress(),
            "An export is already running…"
        );
        assert_eq!(sidebar_export_starting(), "Exporting…");
        assert_eq!(
            sidebar_export_done_with_failures(1, "/vault/export/x", 2),
            "Exported 1 note to /vault/export/x, 2 failed"
        );
        assert_eq!(
            sidebar_export_done_with_failures(12, "/vault/export/x", 2),
            "Exported 12 notes to /vault/export/x, 2 failed"
        );
        assert_eq!(
            sidebar_move_not_folder("Note A"),
            "\"Note A\" is not a folder and cannot be a drop target (drop onto a folder or the sidebar blank area)"
        );
        assert_eq!(sidebar_move_moved(4), "Moved 4 items");
        assert_eq!(
            sidebar_move_batch_duplicate("Note A"),
            "Two of the notes to move are named \"Note A\"; rename one of them first"
        );
        assert_eq!(history_menu_label(), "History…");
        assert_eq!(
            history_empty(),
            "No local history versions yet (one is recorded about 2 seconds after editing stops)"
        );
        assert_eq!(
            history_restore_title("Flowchart", ".excalidraw"),
            "Flowchart (history).excalidraw"
        );
        assert_eq!(
            history_restored("Title (history)"),
            "Restored as new note \"Title (history)\""
        );
        assert_eq!(history_source_checkpoint(), "Baseline");
        assert_eq!(trash_panel_title(), "Trash");
        assert_eq!(trash_empty(), "The trash is empty");
        assert_eq!(trash_root_label(), "Root folder");
        assert_eq!(trash_restored(), "Restored");
        assert_eq!(
            trash_restore_failed(),
            "Restore failed (see stderr for details)"
        );
        assert_eq!(
            trash_load_failed_detail("database is locked"),
            "Failed to load the trash: database is locked"
        );
    }

    #[test]
    fn reset_guard_keeps_modes_consistent() {
        let guard = lock_for_test();
        guard.reset(Locale::En);
        assert_eq!(menghunote_i18n::mode(), LocaleMode::En);
        assert_eq!(menghunote_i18n::current_locale(), Locale::En);
    }
}
