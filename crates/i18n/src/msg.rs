//! 消息 id 常量与命名空间（ADR 0020 P1）。
//!
//! 每条 UI 固定文案都有一个**稳定 id**（点分命名空间），业务代码只允许写
//! `t(msg::sidebar::NOTES)` 这类调用，不允许把中文/英文直接写进渲染逻辑。
//!
//! 命名空间约定（P1 只落地前四个）：
//!
//! | 前缀 | 用途 |
//! | --- | --- |
//! | `settings.*` | 设置页固定文案（外观/语言/同步区/按钮/错误提示） |
//! | `sidebar.*` | 侧栏与反向链接面板固定文案 |
//! | `history.*` | 笔记历史时间线覆盖层：标题/空态/预览/恢复 notice |
//! | `trash.*` | 回收站覆盖层：标题/空态/恢复与彻底删除 |
//! | `editor.menu.*` | 编辑器右键菜单固定文案 |
//! | `status.*` | 底栏固定提示 |
//! | `templates.*` | 模板插件（第一方）：侧栏/菜单/选择器/设置页固定文案 |
//! | `daily_notes.*` | 日记插件（第一方）：侧栏/设置页/提示固定文案 |
//! | `local.*` | 「仅本地使用（不同步）」入口：Welcome 文案、主界面提示、错误页 |
//! | `vault.*` | 用户自定义仓库名称：Welcome 表单字段、管理仓库「重命名」 |
//! | `onboarding.*` | onboarding 页面：Welcome 仓库选择/Create/Join 表单/邀请等待/Working/备份恢复码/Error |
//! | `graph.*` | Wiki 关系图谱覆盖层：标题/范围/过滤/搜索框/复位关闭/统计行/提示 |
//! | `search.*` | 搜索浮层：输入占位/状态行/计数/折叠/开关 |
//! | `sync_panel.*` | 同步面板：状态行/命令名/阶段/设备列表/邀请/审批/轮换确认 |
//! | `plugin.<plugin_id>.*` | **后置**：第三方插件命名空间（插件 API 冻结后再定） |
//!
//! [`ALL`] 由宏一并生成，供 catalog 一致性测试断言"常量集合 == 两个语言的
//! catalog key 集合"，避免加了常量却漏翻/加了 key 却没常量。

macro_rules! define_messages {
    ($($module:ident { $($name:ident = $id:literal;)* })*) => {
        $(
            pub mod $module {
                $(
                    #[doc = concat!("消息 id：`", $id, "`")]
                    pub const $name: &str = $id;
                )*
            }
        )*

        /// 全部消息 id（顺序与定义顺序一致；catalog 测试按集合比较）。
        pub const ALL: &[&str] = &[$($($id,)*)*];
    };
}

define_messages! {
    settings {
        NAV_TITLE = "settings.nav.title";
        NAV_APPEARANCE = "settings.nav.appearance";
        NAV_LANGUAGE = "settings.nav.language";
        NAV_SHORTCUTS = "settings.nav.shortcuts";
        NAV_TEMPLATES = "settings.nav.templates";
        NAV_DAILY_NOTES = "settings.nav.daily_notes";
        NAV_SYNC = "settings.nav.sync";
        NAV_INSTANCES = "settings.nav.instances";
        NAV_RELAY = "settings.nav.relay";
        NAV_SECURITY = "settings.nav.security";
        NAV_PLUGINS = "settings.nav.plugins";
        NAV_ABOUT = "settings.nav.about";
        NAV_TRASH = "settings.nav.trash";

        PLUGINS_TITLE = "settings.plugins.title";
        PLUGINS_HINT = "settings.plugins.hint";
        PLUGINS_TEMPLATES_DESCRIPTION = "settings.plugins.templates.description";
        PLUGINS_DAILY_NOTES_DESCRIPTION = "settings.plugins.daily_notes.description";
        PLUGINS_ENABLED = "settings.plugins.enabled";
        PLUGINS_DISABLED = "settings.plugins.disabled";

        ABOUT_TITLE = "settings.about.title";
        ABOUT_VERSION = "settings.about.version";
        ABOUT_BUILD = "settings.about.build";
        ABOUT_HINT = "settings.about.hint";

        APPEARANCE_TITLE = "settings.appearance.title";
        APPEARANCE_HINT = "settings.appearance.hint";
        APPEARANCE_LIGHT = "settings.appearance.light";
        APPEARANCE_DARK = "settings.appearance.dark";
        APPEARANCE_SYSTEM = "settings.appearance.system";
        TRASH_TITLE = "settings.trash.title";
        TRASH_RETENTION = "settings.trash.retention";
        TRASH_HINT = "settings.trash.hint";
        TRASH_7D = "settings.trash.7d";
        TRASH_15D = "settings.trash.15d";
        TRASH_30D = "settings.trash.30d";
        TRASH_NEVER = "settings.trash.never";
        TRASH_CURRENT = "settings.trash.current";
        APPEARANCE_CURRENT = "settings.appearance.current";

        LANGUAGE_TITLE = "settings.language.title";
        LANGUAGE_HINT = "settings.language.hint";
        LANGUAGE_ZH = "settings.language.zh";
        LANGUAGE_EN = "settings.language.en";
        LANGUAGE_SYSTEM = "settings.language.system";
        LANGUAGE_CURRENT = "settings.language.current";
        LANGUAGE_CURRENT_SYSTEM = "settings.language.current_system";

        SHORTCUTS_TITLE = "settings.shortcuts.title";
        SHORTCUTS_HINT = "settings.shortcuts.hint";
        SHORTCUTS_NO_CONFLICTS = "settings.shortcuts.no_conflicts";
        SHORTCUTS_CONFLICTS = "settings.shortcuts.conflicts";
        SHORTCUTS_CONFLICT_BADGE = "settings.shortcuts.conflict_badge";
        SHORTCUTS_MODIFY = "settings.shortcuts.modify";
        SHORTCUTS_RESET = "settings.shortcuts.reset";
        SHORTCUTS_CAPTURE = "settings.shortcuts.capture";
        SHORTCUTS_CAPTURE_INVALID = "settings.shortcuts.capture_invalid";
        SHORTCUTS_CAPTURE_FAILED = "settings.shortcuts.capture_failed";
        SHORTCUT_SEARCH = "settings.shortcuts.command.search";
        SHORTCUT_RENAME_NOTE = "settings.shortcuts.command.rename_note";
        SHORTCUT_FORMAT_BOLD = "settings.shortcuts.command.format_bold";
        SHORTCUT_FORMAT_ITALIC = "settings.shortcuts.command.format_italic";
        SHORTCUT_NEW_NOTE = "settings.shortcuts.command.new_note";
        SHORTCUT_TOGGLE_GRAPH = "settings.shortcuts.command.toggle_graph";
        SHORTCUT_OPEN_SETTINGS = "settings.shortcuts.command.open_settings";

        SYNC_TITLE = "settings.sync.title";
        SYNC_PANEL_TITLE = "settings.sync.panel_title";
        SYNC_DEV_BANNER = "settings.sync.dev_banner";
        SYNC_UNAVAILABLE = "settings.sync.unavailable";

        CLOSE = "settings.close";
        SAVE = "settings.save";
        CLOSE_WITHOUT_SAVE = "settings.close_without_save";
        ERROR_NONE = "settings.error_none";
        NOTICE_DEFAULT = "settings.notice.default";
        NO_ACTIVE_HINT = "settings.no_active_hint";
        NO_ACTIVE_SAVE_ERROR = "settings.no_active_save_error";
        NO_INSTANCES_HINT = "settings.no_instances_hint";
        INSTANCES_TITLE = "settings.instances.title";
        RELAY_TITLE = "settings.relay.title";
        RELAY_AUTO_MODE = "settings.relay.auto_mode";
        RELAY_LOCAL_HINT = "settings.relay.local_hint";
        RELAY_REMOTE_HINT = "settings.relay.remote_hint";
        SET_ACTIVE = "settings.set_active";
        ACTIVE_NOW = "settings.active_now";
        INSTANCE = "settings.instance";
        INSTANCE_ROW = "settings.instance_row";
        COPY = "settings.copy";
        PUBLIC_TITLE = "settings.public.title";
        FINGERPRINT_TITLE = "settings.fingerprint.title";
        FINGERPRINT_UNOPENED = "settings.fingerprint.unopened";
        FINGERPRINT_INSTANCE_CLOSED = "settings.fingerprint.instance_closed";
        FINGERPRINT_INSTANCE_CLOSED_DETAIL = "settings.fingerprint.instance_closed_detail";
        // 安全暂停后"核对完再试一次"的唯一人工出口（只清内存暂停，不清 pin/信任）。
        SECURITY_RETRY = "settings.fingerprint.retry";
        VAULT_ID = "settings.vault_id";
        DEVICE_ID = "settings.device_id";
        VAULT_PATH = "settings.vault_path";
        // 同步日志覆盖层（进程内最近 256 条诊断轨迹；打开/筛选/复制）。
        SYNC_LOG_OPEN = "settings.sync_log.open";
        SYNC_LOG_TITLE = "settings.sync_log.title";
        SYNC_LOG_HINT = "settings.sync_log.hint";
        SYNC_LOG_EMPTY = "settings.sync_log.empty";
        SYNC_LOG_LEVEL_ALL = "settings.sync_log.level_all";
        SYNC_LOG_LEVEL_INFO = "settings.sync_log.level_info";
        SYNC_LOG_LEVEL_WARN = "settings.sync_log.level_warn";
        SYNC_LOG_LEVEL_ERROR = "settings.sync_log.level_error";
        SYNC_LOG_REFRESH = "settings.sync_log.refresh";
        SYNC_LOG_COPY = "settings.sync_log.copy";
        SYNC_LOG_COPIED = "settings.sync_log.copied";
        SYNC_LOG_CLOSE = "settings.sync_log.close";
        // 仓库大小（只读统计；数字/单位动态，不翻译）。
        VAULT_SIZE_LINE = "settings.vault_size.line";
        VAULT_SIZE_UNAVAILABLE = "settings.vault_size.unavailable";
        // 本地未引用资产清理（只删本机字节；数字/宽限期动态，不翻译）。
        ASSET_GC_TITLE = "settings.asset_gc.title";
        ASSET_GC_HINT = "settings.asset_gc.hint";
        ASSET_GC_SCAN = "settings.asset_gc.scan";
        ASSET_GC_SCANNING = "settings.asset_gc.scanning";
        ASSET_GC_PURGING = "settings.asset_gc.purging";
        ASSET_GC_CLEAN = "settings.asset_gc.clean";
        ASSET_GC_CONFIRM = "settings.asset_gc.confirm";
        ASSET_GC_CANCEL = "settings.asset_gc.cancel";
        ASSET_GC_EMPTY = "settings.asset_gc.empty";
        ASSET_GC_PLAN = "settings.asset_gc.plan";
        ASSET_GC_DONE = "settings.asset_gc.done";
        ASSET_GC_MARKED = "settings.asset_gc.marked";
        ASSET_GC_FAIL_CLOSED = "settings.asset_gc.fail_closed";
        ASSET_GC_ERROR = "settings.asset_gc.error";
        ASSET_GC_PROTECTED = "settings.asset_gc.protected";
        ASSET_GC_MARK_ONLY = "settings.asset_gc.mark_only";
        // 全部附件窗口（只读列表；数字/媒体类型/哈希不翻译）。
        ATTACHMENT_LIST_OPEN = "settings.attachment_list.open";
        ATTACHMENT_LIST_TITLE = "settings.attachment_list.title";
        ATTACHMENT_LIST_HINT = "settings.attachment_list.hint";
        ATTACHMENT_LIST_REFRESH = "settings.attachment_list.refresh";
        ATTACHMENT_LIST_CLOSE = "settings.attachment_list.close";
        ATTACHMENT_LIST_LOADING = "settings.attachment_list.loading";
        ATTACHMENT_LIST_EMPTY = "settings.attachment_list.empty";
        ATTACHMENT_LIST_ERROR = "settings.attachment_list.error";
        ATTACHMENT_LIST_SUMMARY = "settings.attachment_list.summary";
        ATTACHMENT_LIST_REFERENCED = "settings.attachment_list.referenced";
        ATTACHMENT_LIST_UNREFERENCED = "settings.attachment_list.unreferenced";
        ATTACHMENT_LIST_MISSING = "settings.attachment_list.missing";
        ATTACHMENT_LIST_ORPHAN = "settings.attachment_list.orphan";
        ATTACHMENT_LIST_REFS = "settings.attachment_list.refs";
        ATTACHMENT_LIST_NOTES = "settings.attachment_list.notes";
        ATTACHMENT_LIST_MORE = "settings.attachment_list.more";
        ATTACHMENT_LIST_NAME = "settings.attachment_list.name";
        ATTACHMENT_LIST_UNKNOWN = "settings.attachment_list.unknown";
        // 附件图片预览（只读覆盖层；点击图片行打开）。
        ATTACHMENT_PREVIEW_TITLE = "settings.attachment_list.preview_title";
        ATTACHMENT_PREVIEW_HINT = "settings.attachment_list.preview_hint";
        ATTACHMENT_PREVIEW_LOADING = "settings.attachment_list.preview_loading";
        ATTACHMENT_PREVIEW_UNSUPPORTED = "settings.attachment_list.preview_unsupported";
        ATTACHMENT_PREVIEW_FAILED = "settings.attachment_list.preview_failed";
        ATTACHMENT_PREVIEW_MISSING = "settings.attachment_list.preview_missing";
        ATTACHMENT_PREVIEW_CLOSE = "settings.attachment_list.preview_close";

        // ---- 设置页剩余（2026-11-27）：管理仓库（实例列表/重命名/切换/设为默认）----
        // 动态值（实例 id/显示名/错误原文/API/mode）由调用方嵌入，不翻译。
        VAULT_MANAGER_TITLE = "settings.vault_manager.title";
        VAULT_MANAGER_EMPTY = "settings.vault_manager.empty";
        VAULT_MANAGER_OPEN = "settings.vault_manager.open";
        VAULT_MANAGER_OPENED = "settings.vault_manager.opened";
        VAULT_MANAGER_SYNC_REMOTE = "settings.vault_manager.sync_remote";
        VAULT_MANAGER_BACK_WELCOME = "settings.vault_manager.back_welcome";
        VAULT_MANAGER_HINT = "settings.vault_manager.hint";
        VAULT_MANAGER_ROW_META = "settings.vault_manager.row_meta";
        VAULT_MANAGER_CONFIG_READ_FAILED = "settings.vault_manager.config_read_failed";
        VAULT_MANAGER_INSTANCE_MISSING = "settings.vault_manager.instance_missing";
        VAULT_MANAGER_INSTANCE_MISSING_REOPEN = "settings.vault_manager.instance_missing_reopen";
        VAULT_MANAGER_RENAME_SAVE_FAILED = "settings.vault_manager.rename_save_failed";
        VAULT_MANAGER_RENAMED = "settings.vault_manager.renamed";
        VAULT_MANAGER_RENAME_CLEARED = "settings.vault_manager.rename_cleared";
        VAULT_MANAGER_ALREADY_OPEN = "settings.vault_manager.already_open";
        VAULT_MANAGER_ALREADY_OPEN_NOTICE = "settings.vault_manager.already_open_notice";
        VAULT_MANAGER_SET_DEFAULT_FAILED = "settings.vault_manager.set_default_failed";
        VAULT_MANAGER_ALREADY_DEFAULT = "settings.vault_manager.already_default";
        VAULT_MANAGER_DEFAULT_SET = "settings.vault_manager.default_set";
        VAULT_MANAGER_SYNC_REMOTE_NOTICE = "settings.vault_manager.sync_remote_notice";
        VAULT_MANAGER_BACK_WELCOME_NOTICE = "settings.vault_manager.back_welcome_notice";

        // ---- V2 管理区（实验，`MENGHUNOTE_EXPERIMENTAL_V2=1` 才渲染）----
        V2_TITLE_EXPANDED = "settings.v2.title_expanded";
        V2_TITLE_COLLAPSED = "settings.v2.title_collapsed";
        V2_COLLAPSE = "settings.v2.collapse";
        V2_EXPAND = "settings.v2.expand";
        V2_UNAVAILABLE = "settings.v2.unavailable";

        // ---- 公开信息区的 API 面说明（`api`/`creation` 是动态值）----
        API_VERSION_LINE = "settings.api_version.line";
        API_VERSION_V1_CREATION = "settings.api_version.v1_creation";
        API_VERSION_V2_CREATION = "settings.api_version.v2_creation";

        // ---- relay 保存成功/失败 notice（实例 id/mode/错误原文动态）----
        SAVE_INSTANCE_MISSING = "settings.save.instance_missing";
        SAVE_CONFIG_FAILED = "settings.save.config_failed";
        SAVE_MODE_SAVED = "settings.save.mode_saved";
        SAVE_SAVED = "settings.save.saved";

        // ---- 复制公开值的 notice（`label` 是动态值：vault_id/device_id/库路径）----
        COPY_PUBLIC_NOTICE = "settings.copy.public_notice";
        COPY_FINGERPRINT_UNAVAILABLE = "settings.copy.fingerprint_unavailable";
        COPY_FINGERPRINT_NOTICE = "settings.copy.fingerprint_notice";

        // ---- 安全暂停：类别行与「我已核对，重试同步」结果 ----
        SECURITY_RETRY_UNAVAILABLE = "settings.security.retry_unavailable";
        SECURITY_RETRY_NOTICE = "settings.security.retry_notice";
        SECURITY_CATEGORY_PAUSED = "settings.security.category_paused";
        SECURITY_CATEGORY_NONE = "settings.security.category_none";

        // ---- 安全指纹明细行/标题/复制文本（公开值，不含秘密）----
        FINGERPRINT_NOTICE = "settings.fingerprint.notice";
        FINGERPRINT_NOT_TRUSTED = "settings.fingerprint.not_trusted";
        FINGERPRINT_PIN_HEADLINE = "settings.fingerprint.pin_headline";
        FINGERPRINT_CORRUPT_HEADLINE = "settings.fingerprint.corrupt_headline";
        FINGERPRINT_UNAVAILABLE_HEADLINE = "settings.fingerprint.unavailable_headline";
        FINGERPRINT_COPY = "settings.fingerprint.copy";
        FINGERPRINT_INVALID_VAULT_ID = "settings.fingerprint.invalid_vault_id";
        FINGERPRINT_NO_RECORD_HASH = "settings.fingerprint.no_record_hash";
        FINGERPRINT_NO_ANCHOR = "settings.fingerprint.no_anchor";
        FINGERPRINT_LABEL_MODE = "settings.fingerprint.label_mode";
        FINGERPRINT_LABEL_ORIGIN = "settings.fingerprint.label_origin";
        FINGERPRINT_LABEL_INSTANCE = "settings.fingerprint.label_instance";
        FINGERPRINT_LABEL_RECORD = "settings.fingerprint.label_record";
        FINGERPRINT_LABEL_BOOTSTRAP = "settings.fingerprint.label_bootstrap";
        FINGERPRINT_RECORD_VALUE = "settings.fingerprint.record_value";
        FINGERPRINT_BOOTSTRAP_VALUE = "settings.fingerprint.bootstrap_value";
        FINGERPRINT_COPY_TEXT = "settings.fingerprint.copy_text";
        FINGERPRINT_COPY_NO_HASH = "settings.fingerprint.copy_no_hash";
        FINGERPRINT_COPY_BOOTSTRAP = "settings.fingerprint.copy_bootstrap";
        FINGERPRINT_COPY_BOOTSTRAP_NONE = "settings.fingerprint.copy_bootstrap_none";
        FINGERPRINT_CORRUPT_COPY = "settings.fingerprint.corrupt_copy";
        FINGERPRINT_UNAVAILABLE_COPY = "settings.fingerprint.unavailable_copy";

        // ---- 插件设置面板尚未初始化 / 库路径标签 ----
        TEMPLATES_UNINITIALIZED = "settings.templates.uninitialized";
        DAILY_NOTES_UNINITIALIZED = "settings.daily_notes.uninitialized";
        VAULT_PATH_LABEL = "settings.vault_path_label";
    }

    sidebar {
        NOTES = "sidebar.notes";
        NEW_NOTE = "sidebar.new_note";
        NEW_FOLDER = "sidebar.new_folder";
        // Bases（`.base` 表格）：侧栏动作行的「表格」快捷创建。
        NEW_BASE = "sidebar.new_base";
        // 画布笔记（`.excalidraw`）：侧栏动作行的「画布」按钮。
        NEW_DRAWING = "sidebar.new_drawing";
        EXPORT = "sidebar.export";
        EXPORTING = "sidebar.exporting";
        GRAPH = "sidebar.graph";
        SETTINGS = "sidebar.settings";
        BACKLINKS_ONE = "sidebar.backlinks.one";
        BACKLINKS_OTHER = "sidebar.backlinks.other";
        BACKLINKS_EMPTY = "sidebar.backlinks_empty";
        SORT_TITLE = "sidebar.sort.title";
        SORT_NAME_ASC = "sidebar.sort.name_asc";
        SORT_NAME_DESC = "sidebar.sort.name_desc";
        SORT_UPDATED_NEWEST = "sidebar.sort.updated_newest";
        SORT_UPDATED_OLDEST = "sidebar.sort.updated_oldest";
        SORT_CREATED_NEWEST = "sidebar.sort.created_newest";
        SORT_CREATED_OLDEST = "sidebar.sort.created_oldest";
        RIBBON_DAILY = "sidebar.ribbon.daily";
        RIBBON_TEMPLATE = "sidebar.ribbon.template";
        RIBBON_GRAPH = "sidebar.ribbon.graph";
        RIBBON_SEARCH = "sidebar.ribbon.search";

        // ---- 右键菜单项（目录 4 项 / 笔记 3 项）----
        MENU_RENAME = "sidebar.menu.rename";
        MENU_NEW_NOTE = "sidebar.menu.new_note";
        MENU_NEW_FOLDER = "sidebar.menu.new_folder";
        MENU_DELETE = "sidebar.menu.delete";
        MENU_CONFIRM_DELETE = "sidebar.menu.confirm_delete";
        MENU_CONFIRM_DELETE_FOLDER = "sidebar.menu.confirm_delete_folder";

        // ---- 行内重命名（输入框错误 / 提示 / 链接联动结果）----
        RENAME_BLANK_TITLE = "sidebar.rename.blank_title";
        RENAME_DUPLICATE = "sidebar.rename.duplicate";
        RENAME_LINKS_PENDING_ONE = "sidebar.rename.links_pending.one";
        RENAME_LINKS_PENDING_OTHER = "sidebar.rename.links_pending.other";
        RENAME_LINKS_READ_FAILED = "sidebar.rename.links_read_failed";
        RENAME_LINKS_REWRITTEN = "sidebar.rename.links_rewritten";
        RENAME_RETRY_SUFFIX = "sidebar.rename.retry_suffix";
        RENAME_SUFFIX_CHANGED = "sidebar.rename.suffix_changed";
        RENAME_SELECT_FIRST = "sidebar.rename.select_first";
        RENAME_SELECTION_MISSING = "sidebar.rename.selection_missing";

        // ---- 导入（粘贴/拖放附件 + 外部 `.base`）----
        IMPORT_ATTACHMENTS_ONE = "sidebar.import.attachments.one";
        IMPORT_ATTACHMENTS_OTHER = "sidebar.import.attachments.other";
        IMPORT_FAILED = "sidebar.import.failed";
        IMPORT_BASE_IMPORTED = "sidebar.import.base_imported";
        IMPORT_BASE_FAILED = "sidebar.import.base_failed";
        IMPORT_BASE_BATCH_ONE = "sidebar.import.base_batch.one";
        IMPORT_BASE_BATCH_OTHER = "sidebar.import.base_batch.other";
        IMPORT_BASE_BATCH_MIXED = "sidebar.import.base_batch_mixed";

        // ---- 导出（过程提示 / 结果 / 失败）----
        EXPORT_IN_PROGRESS = "sidebar.export.in_progress";
        EXPORT_NO_VAULT_DIR = "sidebar.export.no_vault_dir";
        EXPORT_STARTING = "sidebar.export.starting";
        EXPORT_CREATE_DIR_FAILED = "sidebar.export.create_dir_failed";
        EXPORT_FAILED = "sidebar.export.failed";
        EXPORT_DONE_ONE = "sidebar.export.done.one";
        EXPORT_DONE_OTHER = "sidebar.export.done.other";
        EXPORT_DONE_WITH_FAILURES_ONE = "sidebar.export.done_with_failures.one";
        EXPORT_DONE_WITH_FAILURES_OTHER = "sidebar.export.done_with_failures.other";

        // ---- 新建结果（列表投影滞后时的兜底提示 / 表格创建成功）----
        CREATE_NOT_VISIBLE = "sidebar.create.not_visible";
        CREATE_BASE_CREATED = "sidebar.create.base_created";

        // ---- 删除（目录递归软删的结果 / 保底提示）----
        DELETE_FOLDER = "sidebar.delete.folder";
        DELETE_FOLDER_WITH_NOTES_ONE = "sidebar.delete.folder_with_notes.one";
        DELETE_FOLDER_WITH_NOTES_OTHER = "sidebar.delete.folder_with_notes.other";
        DELETE_FOLDER_MISSING = "sidebar.delete.folder_missing";
        DELETE_SAVE_PENDING = "sidebar.delete.save_pending";

        // ---- 拖放移动（校验拒绝原因 / 批量移动结果）----
        MOVE_NODE_MISSING = "sidebar.move.node_missing";
        MOVE_TARGET_MISSING = "sidebar.move.target_missing";
        MOVE_NOT_FOLDER = "sidebar.move.not_folder";
        MOVE_ONTO_SELF = "sidebar.move.onto_self";
        MOVE_INTO_DESCENDANT = "sidebar.move.into_descendant";
        MOVE_ALREADY_THERE = "sidebar.move.already_there";
        MOVE_DUPLICATE = "sidebar.move.duplicate";
        MOVE_ALL_THERE = "sidebar.move.all_there";
        MOVE_BATCH_DUPLICATE = "sidebar.move.batch_duplicate";
        MOVE_MOVED_ONE = "sidebar.move.moved.one";
        MOVE_MOVED_OTHER = "sidebar.move.moved.other";

        // ---- 结构写入门禁 / 树读取 ----
        STRUCTURE_SYNC_FROZEN = "sidebar.structure.sync_frozen";
        TREE_LOAD_FAILED = "sidebar.tree.load_failed";

        // ---- 反向链接面板：来源笔记已失效 ----
        BACKLINKS_SOURCE_MISSING = "sidebar.backlinks.source_missing";
    }

    // 笔记历史时间线覆盖层（ADR 0024 H1）：标题 / 空态 / 预览 / 恢复 notice。
    // 历史标题、时间戳、设备 id 是动态值（`{title}` / `{error}`），不翻译。
    history {
        MENU_LABEL = "history.menu_label";
        PANEL_TITLE = "history.panel_title";
        EMPTY = "history.empty";
        PREVIEW_HINT = "history.preview_hint";
        READ_ONLY_PREVIEW = "history.read_only_preview";
        EMPTY_BODY = "history.empty_body";
        RESTORE_LABEL = "history.restore_label";
        CLOSE = "history.close";
        RESTORED = "history.restored";
        RESTORE_REJECTED = "history.restore_rejected";
        RESTORE_LIST_FAILED = "history.restore_list_failed";
        RESTORE_OPEN_FAILED = "history.restore_open_failed";
        CAPTURE_FAILED = "history.capture_failed";
        LOAD_FAILED = "history.load_failed";
        VERSION_MISSING = "history.version_missing";
        READ_VERSION_FAILED = "history.read_version_failed";
        NOTE_FALLBACK_TITLE = "history.note_fallback_title";
        EMPTY_TITLE_FALLBACK = "history.empty_title_fallback";
        RESTORE_TITLE = "history.restore_title";
        SOURCE_LOCAL = "history.source.local";
        SOURCE_SYNC = "history.source.sync";
        SOURCE_CHECKPOINT = "history.source.checkpoint";
    }

    // 画布笔记（`.excalidraw`）+ Excalidraw 覆盖层：bar 标题与两个按钮。
    // 标题是**文件名语义**（`.excalidraw` 后缀），动态部分走 `{title}` 插值。
    drawing {
        BAR_TITLE = "drawing.bar_title";
        SAVE = "drawing.save";
        CLOSE = "drawing.close";
        SAVED = "drawing.saved";
        SAVE_FAILED = "drawing.save_failed";
        REMOTE_CONFLICT = "drawing.remote_conflict";
        HANDWRITING_ON = "drawing.handwriting_on";
        HANDWRITING_OFF = "drawing.handwriting_off";
        PLACEHOLDER = "drawing.placeholder";
        PLACEHOLDER_HINT = "drawing.placeholder_hint";
        OPEN = "drawing.open";
    }

    // 笔记属性（YAML frontmatter 面板）。
    properties {
        TITLE = "properties.title";
        ADD = "properties.add";
        NO_VALUE = "properties.no_value";
        TYPE_TEXT = "properties.type.text";
        TYPE_NUMBER = "properties.type.number";
        TYPE_CHECKBOX = "properties.type.checkbox";
        TYPE_DATE = "properties.type.date";
        TYPE_LIST = "properties.type.list";
        TODAY = "properties.today";
        LIST_HINT = "properties.list_hint";
        DATE_HINT = "properties.date_hint";
        REMOVE = "properties.remove";
        TYPE_MENU = "properties.type_menu";
    }

    // Bases（`.base` 文档视图，ADR 0027 §6.3-D）：工具条 / 表格 / 错误条 / 空态固定文案。
    //
    // 动态数据（视图名 / 列名 / 错误原文 / 视图 type 原文）**不翻译**，由调用方用
    // `t_with` 的 `{name}` 插值拼进模板（catalog 测试只放行已知占位符）。
    bases {
        EDIT_SOURCE = "bases.edit_source";
        TABLE_VIEW = "bases.table_view";
        ADD_FILTER = "bases.add_filter";
        ADD_FILTER_GROUP = "bases.add_filter_group";
        FILTERS_READ_ONLY = "bases.filters_read_only";
        ERROR_TITLE = "bases.error_title";
        WARNINGS_TITLE = "bases.warnings_title";
        EMPTY_NO_VIEWS = "bases.empty.no_views";
        EMPTY_KANBAN = "bases.empty.kanban";
        EMPTY_KANBAN_NO_GROUPS = "bases.empty.kanban_no_groups";
        KANBAN_ADD_GROUP_TITLE = "bases.kanban.add_group_title";
        KANBAN_ADD_GROUP_HINT = "bases.kanban.add_group_hint";
        KANBAN_CHOOSE_PROPERTY = "bases.kanban.choose_property";
        KANBAN_NO_GROUPABLE = "bases.kanban.no_groupable";
        EMPTY_UNSUPPORTED = "bases.empty.unsupported";
        EMPTY_NO_ROWS = "bases.empty.no_rows";
        EMPTY_NO_SEARCH_MATCH = "bases.empty.no_search_match";
        SORT_ASC = "bases.sort.asc";
        SORT_DESC = "bases.sort.desc";
        SORT_EMPTY = "bases.sort.empty";
        // 列头 ⓘ 菜单项。
        COLUMN_HIDE = "bases.column.hide";
        COLUMN_SUMMARIES = "bases.column.summaries";
        COLUMN_SUMMARIES_CURRENT = "bases.column.summaries_current";
        COLUMN_SUMMARY_NONE = "bases.column.summary_none";
        COLUMN_SORT_ASC = "bases.column.sort_asc";
        COLUMN_SORT_DESC = "bases.column.sort_desc";
        COLUMN_CLEAR_SORT = "bases.column.clear_sort";
        COLUMN_EDIT_PROPERTIES = "bases.column.edit_properties";
        HEADER_SORT_ASC = "bases.header.sort_asc";
        HEADER_SORT_DESC = "bases.header.sort_desc";
        HEADER_CLEAR_SORT = "bases.header.clear_sort";
        HEADER_RESET_WIDTH = "bases.header.reset_width";
        HEADER_HIDE_COLUMN = "bases.header.hide_column";
        ADD_SORT = "bases.sort.add";
        VIEW_SELECTOR = "bases.view_selector";
        RESULT_COUNT = "bases.result_count";
        ACTION_SORT = "bases.action.sort";
        ACTION_GROUP = "bases.action.group";
        ACTION_FILTER = "bases.action.filter";
        ACTION_PROPERTIES = "bases.action.properties";
        ACTION_SUMMARIES = "bases.action.summaries";
        ACTION_SEARCH = "bases.action.search";
        ACTION_NEW_NOTE = "bases.action.new_note";
        PANEL_VIEW = "bases.panel.view";
        PANEL_SORT = "bases.panel.sort";
        PANEL_GROUP = "bases.panel.group";
        PANEL_SUMMARIES = "bases.panel.summaries";
        // 视图管理 / 视图下拉 / 配置视图面板。
        VIEW_ADD = "bases.view.add";
        VIEW_SEARCH_PLACEHOLDER = "bases.view.search_placeholder";
        VIEW_SEARCH_EMPTY = "bases.view.search_empty";
        VIEW_CONFIG = "bases.view.config";
        VIEW_NAME = "bases.view.name";
        VIEW_LAYOUT = "bases.view.layout";
        VIEW_ROW_HEIGHT = "bases.view.row_height";
        VIEW_ROW_HEIGHT_LOW = "bases.view.row_height.low";
        VIEW_ROW_HEIGHT_MEDIUM = "bases.view.row_height.medium";
        VIEW_ROW_HEIGHT_HIGH = "bases.view.row_height.high";
        VIEW_DEFAULT = "bases.view.default";
        VIEW_RENAME = "bases.view.rename";
        VIEW_RENAME_EMPTY = "bases.view.rename_empty";
        VIEW_RENAME_TOO_LONG = "bases.view.rename_too_long";
        VIEW_RENAME_DUPLICATE = "bases.view.rename_duplicate";
        VIEW_DUPLICATE = "bases.view.duplicate";
        VIEW_DELETE = "bases.view.delete";
        PANEL_FILTER = "bases.panel.filter";
        PANEL_PROPERTIES = "bases.panel.properties";
        PANEL_SEARCH = "bases.panel.search";
        CLEAR = "bases.clear";
        PROPERTIES_EMPTY = "bases.properties.empty";
        ADD_PROPERTY = "bases.properties.add";
        FILTER_EMPTY = "bases.filter.empty";
        GROUP_BY = "bases.group.by";
        GROUP_PROPERTY = "bases.group.property";
        GROUP_NONE = "bases.group.none";
        GROUP_LIMIT = "bases.group.limit";
        GROUP_LIMIT_NONE = "bases.group.limit_none";
        GROUP_CYCLE_HINT = "bases.group.cycle_hint";
        GROUP_READ_ONLY = "bases.group.read_only";
        SUMMARY_ADD = "bases.summary.add";
        SUMMARY_EMPTY = "bases.summary.empty";
        SUMMARY_NO_COLUMN = "bases.summary.no_column";
        SUMMARY_HINT = "bases.summary.hint";
        SEARCH_HINT = "bases.search.hint";

        // ---- 结构化筛选器（组合器 / 属性 / 操作符 / 值）----
        COMBINATOR_ALL = "bases.combinator.all";
        COMBINATOR_ANY = "bases.combinator.any";
        COMBINATOR_NONE = "bases.combinator.none";
        FILTER_SEARCH_PROPERTY = "bases.filter.search_property";
        FILTER_VALUE = "bases.filter.value";
        FILTER_VALUE_SELECT = "bases.filter.select_value";
        FILTER_VALUE_SEARCH = "bases.filter.search_value";
        FILTER_VALUE_MANUAL = "bases.filter.manual_value";
        FILTER_VALUE_EMPTY = "bases.filter.no_values";
        PROPERTY_GROUP_FILE = "bases.property_group.file";
        PROPERTY_GROUP_NOTE = "bases.property_group.note";
        PROPERTY_GROUP_FORMULA = "bases.property_group.formula";
        PROPERTY_FILE = "bases.property.file";
        PROPERTY_NAME = "bases.property.name";
        PROPERTY_BASENAME = "bases.property.basename";
        PROPERTY_FULLNAME = "bases.property.fullname";
        PROPERTY_PATH = "bases.property.path";
        PROPERTY_FOLDER = "bases.property.folder";
        PROPERTY_EXT = "bases.property.ext";
        PROPERTY_SIZE = "bases.property.size";
        PROPERTY_CTIME = "bases.property.ctime";
        PROPERTY_MTIME = "bases.property.mtime";
        PROPERTY_TAGS = "bases.property.tags";
        PROPERTY_LINKS = "bases.property.links";
        PROPERTY_EMBEDS = "bases.property.embeds";
        PROPERTY_BACKLINKS = "bases.property.backlinks";
        PROPERTY_PROPERTIES = "bases.property.properties";
        OPERATOR_IS = "bases.operator.is";
        OPERATOR_IS_NOT = "bases.operator.is_not";
        OPERATOR_CONTAINS = "bases.operator.contains";
        OPERATOR_DOES_NOT_CONTAIN = "bases.operator.does_not_contain";
        OPERATOR_STARTS_WITH = "bases.operator.starts_with";
        OPERATOR_ENDS_WITH = "bases.operator.ends_with";
        OPERATOR_GREATER = "bases.operator.greater";
        OPERATOR_LESS = "bases.operator.less";
        OPERATOR_GREATER_OR_EQUAL = "bases.operator.greater_or_equal";
        OPERATOR_LESS_OR_EQUAL = "bases.operator.less_or_equal";
        OPERATOR_IS_EMPTY = "bases.operator.is_empty";
        OPERATOR_IS_NOT_EMPTY = "bases.operator.is_not_empty";
    }

    editor_menu {
        INSERT = "editor.menu.insert";
        TABLE = "editor.menu.table";
        OPEN_LINK = "editor.menu.open_link";
        COPY_LINK = "editor.menu.copy_link";
        COPY_MARKDOWN = "editor.menu.copy_markdown";
        CUT = "editor.menu.cut";
        COPY = "editor.menu.copy";
        PASTE = "editor.menu.paste";
        SELECT_ALL = "editor.menu.select_all";
        WIKI_HEADING_HINT = "editor.wiki_suggestions.heading";
        WIKI_BLOCK_HINT = "editor.wiki_suggestions.block";
        WIKI_ALIAS_HINT = "editor.wiki_suggestions.alias";
    }

    // 编辑器状态占位与操作提示（ADR 0020 §9.5「编辑器」切片）。
    // 对象文字/动态数据（alt、alias、路径、标题、错误原文）不进这里。
    editor_image {
        LOADING = "editor.image.loading";
        MISSING = "editor.image.missing";
        FAILED = "editor.image.failed";
    }

    editor_canvas {
        LOADING = "editor.canvas.loading";
        MISSING = "editor.canvas.missing";
        FAILED = "editor.canvas.failed";
    }

    editor_mermaid {
        WAITING = "editor.mermaid.waiting";
        LOADING = "editor.mermaid.loading";
        FAILED = "editor.mermaid.failed";
    }

    editor_table {
        // 结构动作的日志名（与工具条按钮文案分开：按钮是「+ 行」）。
        ADD_ROW = "editor.table.add_row";
        ADD_COLUMN = "editor.table.add_column";
        DELETE_ROW = "editor.table.delete_row";
        DELETE_COLUMN = "editor.table.delete_column";
        // 表格右下角浮层的可见按钮文案。
        INSERT_ROW = "editor.table.insert_row";
        INSERT_COLUMN = "editor.table.insert_column";
    }

    editor_copy {
        LINK = "editor.copy.link";
        MARKDOWN = "editor.copy.markdown";
        IMAGE = "editor.copy.image";
        CODE = "editor.copy.code";
    }

    editor_attachment {
        INVALID_LINK = "editor.attachment.invalid_link";
        PICK_FOLDER = "editor.attachment.pick_folder";
        SAVED = "editor.attachment.saved";
        NOT_DOWNLOADED = "editor.attachment.not_downloaded";
        SAVE_FAILED = "editor.attachment.save_failed";
    }

    editor_link {
        TARGET_EMPTY = "editor.link.target_empty";
        HEADING_EMPTY = "editor.link.heading_empty";
        HEADING_NOT_FOUND = "editor.link.heading_not_found";
        REWRITE_COMPOSE_FAILED = "editor.link.rewrite_compose_failed";
        REWRITE_NOT_ACCEPTED = "editor.link.rewrite_not_accepted";
        REWRITE_DENIED = "editor.link.rewrite_denied";
        // 外部链接确认框（file:/UNC 与未知自定义 scheme）。
        CONFIRM_TITLE = "editor.link.confirm_title";
        CONFIRM_CANCEL = "editor.link.confirm_cancel";
        CONFIRM_OPEN = "editor.link.confirm_open";
        CONFIRM_TARGET = "editor.link.confirm_target";
        CONFIRM_REMEMBER = "editor.link.confirm_remember";
    }

    editor_insert {
        SYNC_GATE_REWRITE = "editor.insert.sync_gate_rewrite";
        IME_REWRITE = "editor.insert.ime_rewrite";
        SYNC_GATE_PASTE = "editor.insert.sync_gate_paste";
        IME_PASTE = "editor.insert.ime_paste";
        CELL_EDIT = "editor.insert.cell_edit";
        CLIPBOARD_EMPTY = "editor.insert.clipboard_empty";
        ANCHOR_CHANGED = "editor.insert.anchor_changed";
        FAILED = "editor.insert.failed";
        REJECTED = "editor.insert.rejected";
        STALE = "editor.insert.stale";
        NOT_APPLIED = "editor.insert.not_applied";
    }

    editor_empty {
        NO_NOTE = "editor.empty.no_note";
    }

    // 回收站覆盖层：标题 / 空态 / 行按钮 / 恢复与彻底删除 notice。
    // 笔记标题、时间戳、父级路径是动态值，不翻译。
    trash {
        PANEL_TITLE = "trash.panel_title";
        EMPTY = "trash.empty";
        ROOT_LABEL = "trash.root_label";
        RESTORE = "trash.restore";
        CLOSE = "trash.close";
        RESTORED = "trash.restored";
        RESTORE_FAILED = "trash.restore_failed";
        RESTORE_SYNC_FROZEN = "trash.restore_sync_frozen";
        RESTORE_LIST_FAILED = "trash.restore_list_failed";
        LOAD_FAILED = "trash.load_failed";
        LOAD_FAILED_DETAIL = "trash.load_failed_detail";
        PURGE = "trash.purge";
        PURGE_CONFIRM = "trash.purge_confirm";
        PURGED = "trash.purged";
        PURGE_FAILED = "trash.purge_failed";
    }

    status {
        BACKLINKS_ONE = "status.backlinks.one";
        BACKLINKS_OTHER = "status.backlinks.other";
        SYNC = "status.sync";
        SYNC_ATTENTION = "status.sync_attention";
    }

    templates {
        TITLE = "templates.title";
        HINT = "templates.hint";
        DISABLED_HINT = "templates.disabled_hint";
        FOLDER_LABEL = "templates.folder_label";
        DATE_FORMAT_LABEL = "templates.date_format_label";
        TIME_FORMAT_LABEL = "templates.time_format_label";
        EXAMPLE = "templates.example";
        SAVED = "templates.saved";
        REJECTED = "templates.rejected";
        INSERT_MENU = "templates.insert_menu";
        NEW_FROM_TEMPLATE = "templates.new_from_template";
        PICKER_TITLE_INSERT = "templates.picker_title_insert";
        PICKER_TITLE_NEW = "templates.picker_title_new";
        PICKER_HINT = "templates.picker_hint";
        PICKER_SEARCH = "templates.picker_search";
        EMPTY_MISSING = "templates.empty_missing";
        EMPTY_FOLDER = "templates.empty_folder";
        EMPTY_NO_MATCH = "templates.empty_no_match";
        EMPTY_NO_FOLDER = "templates.empty_no_folder";
        EMPTY_NO_NOTE = "templates.empty_no_note";
        INSERTED = "templates.inserted";
        CREATED = "templates.created";
        INSERT_FAILED = "templates.insert_failed";
        EMPTY_BODY = "templates.empty_body";
        CREATED_INSERT_FAILED = "templates.created_insert_failed";
        WRITE_FAILED = "templates.write_failed";
        READ_FAILED = "templates.read_failed";
    }

    daily_notes {
        TITLE = "daily_notes.title";
        HINT = "daily_notes.hint";
        DISABLED_HINT = "daily_notes.disabled_hint";
        FOLDER_LABEL = "daily_notes.folder_label";
        DATE_FORMAT_LABEL = "daily_notes.date_format_label";
        PRESETS_LABEL = "daily_notes.presets_label";
        PRESET_FLAT = "daily_notes.preset_flat";
        PRESET_YEAR_MONTH = "daily_notes.preset_year_month";
        PRESET_YEAR_MONTH_DAY = "daily_notes.preset_year_month_day";
        PRESET_RECOMMENDED = "daily_notes.preset_recommended";
        TEMPLATE_LABEL = "daily_notes.template_label";
        TEMPLATE_HINT = "daily_notes.template_hint";
        EXAMPLE = "daily_notes.example";
        SAVED = "daily_notes.saved";
        REJECTED = "daily_notes.rejected";
        OPEN_TODAY = "daily_notes.open_today";
        OPENED = "daily_notes.opened";
        CREATED = "daily_notes.created";
        CREATE_FAILED = "daily_notes.create_failed";
        TEMPLATE_MISSING = "daily_notes.template_missing";
        INVALID_PATH = "daily_notes.invalid_path";
        OUT_OF_RANGE = "daily_notes.out_of_range";
        WRITE_FAILED = "daily_notes.write_failed";
        PICK_TEMPLATE = "daily_notes.pick_template";
        PICKER_TITLE = "daily_notes.template_picker_title";
        PICKER_HINT = "daily_notes.template_picker_hint";
        PICKER_SEARCH = "daily_notes.template_picker_search";
        PICKER_CURRENT = "daily_notes.template_picker_current";
        PICKER_EMPTY_LIBRARY = "daily_notes.template_picker_empty_library";
        PICKER_EMPTY_MATCH = "daily_notes.template_picker_empty_match";
    }

    // 仅本地使用（不同步）：产品入口 + dev-sync 开发入口 + 主界面提示/错误页。
    // `*_dev_*` 只在 `dev-sync` 构建出现（旧「继续本地（DEV ONLY）」行为），
    // 产品构建用的是不带 `dev` 的一组。
    local {
        WELCOME_TITLE = "local.welcome_title";
        WELCOME_HINT = "local.welcome_hint";
        PATH_HINT = "local.path_hint";
        ACTION = "local.action";
        MODE_NOTICE = "local.mode_notice";
        RESUME_MISSING = "local.resume_missing";
        OPEN_FAILED_TITLE = "local.open_failed_title";
        DIR_LABEL = "local.dir_label";
        DEV_ACTION = "local.dev_action";
        DEV_HINT = "local.dev_hint";
        DEV_OPEN_FAILED_TITLE = "local.dev_open_failed_title";
    }

    vault {
        NAME_LABEL = "vault.name.label";
        NAME_PLACEHOLDER = "vault.name.placeholder";
        RENAME = "vault.rename";
        RENAME_SAVE = "vault.rename.save";
        RENAME_CANCEL = "vault.rename.cancel";
    }

    // ---- onboarding.welcome（onboarding 页面：Welcome 仓库选择/三张操作卡）----
    onboarding_welcome {
        CONTROLS_NOT_READY = "onboarding.welcome.controls_not_ready";
        LOCAL_VAULT_FALLBACK = "onboarding.welcome.local_vault_fallback";
        LOCAL_VAULT_ROW = "onboarding.welcome.local_vault_row";
        EMPTY = "onboarding.welcome.empty";
        SAVED_VAULTS = "onboarding.welcome.saved_vaults";
        SECTION_VAULT = "onboarding.welcome.section_vault";
        NEW_LOCAL_TITLE = "onboarding.welcome.new_local.title";
        NEW_LOCAL_HINT = "onboarding.welcome.new_local.hint";
        NEW_LOCAL_DIR_LABEL = "onboarding.welcome.new_local.dir_label";
        NEW_LOCAL_CREATE = "onboarding.welcome.new_local.create";
        OPEN_LOCAL_TITLE = "onboarding.welcome.open_local.title";
        OPEN_LOCAL_HINT = "onboarding.welcome.open_local.hint";
        OPEN_LOCAL_FILE_LABEL = "onboarding.welcome.open_local.file_label";
        OPEN_LOCAL_OPEN = "onboarding.welcome.open_local.open";
        SYNC_REMOTE_TITLE = "onboarding.welcome.sync_remote.title";
        SYNC_REMOTE_HINT = "onboarding.welcome.sync_remote.hint";
        SYNC_REMOTE_LINK_LABEL = "onboarding.welcome.sync_remote.link_label";
        SYNC_REMOTE_LINK_HINT = "onboarding.welcome.sync_remote.link_hint";
        SYNC_REMOTE_DIR_LABEL = "onboarding.welcome.sync_remote.dir_label";
        SYNC_REMOTE_NAME_LABEL = "onboarding.welcome.sync_remote.name_label";
        SYNC_REMOTE_CONSENT = "onboarding.welcome.sync_remote.consent";
        SYNC_REMOTE_CONTINUE = "onboarding.welcome.sync_remote.continue";
        SYNC_LINK_PLACEHOLDER = "onboarding.welcome.sync_link_placeholder";
    }
    // ---- onboarding.common（onboarding 页面：跨页共用文案）----
    onboarding_common {
        STATE_MISMATCH = "onboarding.common.state_mismatch";
        LAST_USED = "onboarding.common.last_used";
        BROWSE = "onboarding.common.browse";
        BACK = "onboarding.common.back";
        COPY_RECOVERY_CODE = "onboarding.common.copy_recovery_code";
    }
    // ---- onboarding.create（onboarding 页面：Create 表单）----
    onboarding_create {
        EMPTY = "onboarding.create.empty";
        TITLE = "onboarding.create.title";
        LINK_SECTION = "onboarding.create.link_section";
        APPLY_LINK = "onboarding.create.apply_link";
        CLEAR_LINK = "onboarding.create.clear_link";
        TICKET_WARNING = "onboarding.create.ticket_warning";
        FACTS = "onboarding.create.facts";
        DEV_NOTICE = "onboarding.create.dev_notice";
        NO_LINK_HINT = "onboarding.create.no_link_hint";
        DIR_LABEL = "onboarding.create.dir_label";
        CONSENT = "onboarding.create.consent";
        SUBMIT = "onboarding.create.submit";
        LINK_PLACEHOLDER = "onboarding.create.link_placeholder";
        STAGE_GENESIS = "onboarding.create.stage.genesis";
        STAGE_PERSIST_IDENTITY = "onboarding.create.stage.persist_identity";
        STAGE_PUBLISH_BASELINE = "onboarding.create.stage.publish_baseline";
    }
    // ---- onboarding.join（onboarding 页面：Join 表单）----
    onboarding_join {
        EMPTY = "onboarding.join.empty";
        TITLE = "onboarding.join.title";
        INTRO = "onboarding.join.intro";
        INVITE_LABEL = "onboarding.join.invite_label";
        INVITE_HINT = "onboarding.join.invite_hint";
        MANUAL_DIVIDER = "onboarding.join.manual_divider";
        RELAY_LABEL = "onboarding.join.relay_label";
        RELAY_HINT = "onboarding.join.relay_hint";
        VAULT_ID_LABEL = "onboarding.join.vault_id_label";
        VAULT_ID_HINT = "onboarding.join.vault_id_hint";
        RECOVERY_LABEL = "onboarding.join.recovery_label";
        RECOVERY_HINT = "onboarding.join.recovery_hint";
        DIR_LABEL = "onboarding.join.dir_label";
        DIR_HINT = "onboarding.join.dir_hint";
        SUBMIT = "onboarding.join.submit";
        DEV_NOTICE = "onboarding.join.dev_notice";
        VAULT_ID_PLACEHOLDER = "onboarding.join.vault_id_placeholder";
        RECOVERY_PLACEHOLDER = "onboarding.join.recovery_placeholder";
        INVITE_PLACEHOLDER = "onboarding.join.invite_placeholder";
        STAGE_BOOTSTRAP = "onboarding.join.stage.bootstrap";
        STAGE_PERSIST_IDENTITY = "onboarding.join.stage.persist_identity";
    }
    // ---- onboarding.invite（onboarding 页面：邀请等待页）----
    onboarding_invite {
        EMPTY = "onboarding.invite.empty";
        STATE_MISMATCH = "onboarding.invite.state_mismatch";
        DEFAULT_STATUS = "onboarding.invite.default_status";
        TITLE = "onboarding.invite.title";
        PENDING_SECTION = "onboarding.invite.pending_section";
        FACTS_RELAY = "onboarding.invite.facts_relay";
        FACTS_VAULT = "onboarding.invite.facts_vault";
        FACTS_DEVICE = "onboarding.invite.facts_device";
        FACTS_FINGERPRINT = "onboarding.invite.facts_fingerprint";
        FACTS_HASHES = "onboarding.invite.facts_hashes";
        FACTS_TTL = "onboarding.invite.facts_ttl";
        PENDING_HINT = "onboarding.invite.pending_hint";
        CHECK = "onboarding.invite.check";
        BACK = "onboarding.invite.back";
        STAGE_REDEEMING = "onboarding.invite.stage.redeeming";
        STAGE_CHECKING = "onboarding.invite.stage.checking";
        STAGE_PERSIST_IDENTITY = "onboarding.invite.stage.persist_identity";
    }
    // ---- onboarding.working（onboarding 页面：Working 进度页）----
    onboarding_working {
        TITLE_CREATE = "onboarding.working.title_create";
        TITLE_JOIN = "onboarding.working.title_join";
        TITLE_INVITE = "onboarding.working.title_invite";
        HINT_CREATE = "onboarding.working.hint_create";
        HINT_JOIN = "onboarding.working.hint_join";
        HINT_INVITE = "onboarding.working.hint_invite";
        NO_PROGRESS = "onboarding.working.no_progress";
        CANCEL = "onboarding.working.cancel";
    }
    // ---- onboarding.backup（onboarding 页面：备份恢复码页）----
    onboarding_backup {
        EMPTY = "onboarding.backup.empty";
        TITLE = "onboarding.backup.title";
        WARNING = "onboarding.backup.warning";
        VAULT_ID = "onboarding.backup.vault_id";
        RELAY_NOTE = "onboarding.backup.relay_note";
        BASELINE_PUBLISHED = "onboarding.backup.baseline_published";
        BASELINE_MISSING = "onboarding.backup.baseline_missing";
        CREATE_WARNING = "onboarding.backup.create_warning";
        COPIED_HINT = "onboarding.backup.copied_hint";
        INVITE_SECTION = "onboarding.backup.invite_section";
        INVITE_HINT = "onboarding.backup.invite_hint";
        INVITE_BUSY = "onboarding.backup.invite_busy";
        INVITE_REGENERATE = "onboarding.backup.invite_regenerate";
        INVITE_COPY = "onboarding.backup.invite_copy";
        INVITE_COPIED = "onboarding.backup.invite_copied";
        INVITE_TTL_EXPIRED = "onboarding.backup.invite_ttl_expired";
        INVITE_TTL_REMAINING = "onboarding.backup.invite_ttl_remaining";
        CONFIRM_CHECKBOX = "onboarding.backup.confirm_checkbox";
        CONTINUE = "onboarding.backup.continue";
    }
    // ---- onboarding.error（onboarding 页面：Error 页）----
    onboarding_error {
        TITLE = "onboarding.error.title";
        NO_DETAIL = "onboarding.error.no_detail";
        BACK_WELCOME = "onboarding.error.back_welcome";
        RECOVERY_LABEL = "onboarding.error.recovery_label";
        RETRY_RELOAD_CONFIG = "onboarding.error.retry.reload_config";
        RETRY_OPEN_INSTANCE = "onboarding.error.retry.open_instance";
        RETRY_SAVE_PROFILE = "onboarding.error.retry.save_profile";
        RETRY_CREATE_FORM = "onboarding.error.retry.create_form";
    }

    // Wiki 关系图谱覆盖层（G1/G2，ADR 0019）：工具条/过滤条/空态/统计行/提示。
    //
    // 动态数据（笔记标题、文件夹名、标签名、路径、数量、未解析 target、错误原文）
    // **不翻译**；数量/深度用 `t_with` 的 `{name}` 插值，模板整体留在 catalog。
    graph {
        TITLE = "graph.title";
        SCOPE_LOCAL = "graph.scope.local";
        SCOPE_FULL = "graph.scope.full";
        RESET = "graph.reset";
        CLOSE = "graph.close";
        FILTER_FOLDER = "graph.filter.folder";
        FILTER_TAGS = "graph.filter.tags";
        FILTER_ALL = "graph.filter.all";
        FILTER_NO_TAGS = "graph.filter.no_tags";
        FILTER_UNRESOLVED = "graph.filter.unresolved";
        FILTER_ARROWS = "graph.filter.arrows";
        SEARCH_NO_MATCH = "graph.search.no_match";
        NOTICE_NO_ACTIVE_NOTE = "graph.notice.no_active_note";
        NOTICE_NOTE_MISSING = "graph.notice.note_missing";
        NOTICE_UNRESOLVED_LINK = "graph.notice.unresolved_link";
        ERROR_BUILD_FAILED = "graph.error.build_failed";
        HINT_EMPTY_FILTERED = "graph.hint.empty_filtered";
        HINT_EMPTY = "graph.hint.empty";
        HINT_SCOPE_LOCAL = "graph.hint.scope_local";
        HINT_SCOPE_FULL = "graph.hint.scope_full";
        HINT_SELF_LINKS = "graph.hint.self_links";
        HINT_DANGLING = "graph.hint.dangling";
        HINT_TRUNCATED_LOCAL = "graph.hint.truncated_local";
        HINT_TRUNCATED_FULL = "graph.hint.truncated_full";
        HINT_HIDDEN_NODES = "graph.hint.hidden_nodes";
        HINT_GHOSTS = "graph.hint.ghosts";
    }

    // 搜索浮层（Ctrl+K）：输入占位/状态行/命中计数/折叠提示/「整词」开关。
    //
    // 动态数据（查询文本、笔记标题、命中行文本、失败/降级原因原文）**不翻译**；
    // 计数一律走 `t_count`（`*.one` / `*.other`）或 `t_with` 插值。
    search {
        PLACEHOLDER = "search.placeholder";
        TOGGLE_WHOLE_WORD = "search.toggle.whole_word";
        FOLD_EXPAND = "search.fold.expand";
        FOLD_COLLAPSE = "search.fold.collapse";
        HITS_ONE = "search.hits.one";
        HITS_OTHER = "search.hits.other";
        COUNT_EMPTY = "search.count.empty";
        COUNT_ONE = "search.count.one";
        COUNT_OTHER = "search.count.other";
        COLLAPSED_HINT_ONE = "search.collapsed_hint.one";
        COLLAPSED_HINT_OTHER = "search.collapsed_hint.other";
        STATUS_PREPARING = "search.status.preparing";
        STATUS_DEGRADED = "search.status.degraded";
        STATUS_PROGRESS = "search.status.progress";
        STATUS_PROGRESS_UNKNOWN = "search.status.progress_unknown";
        STATUS_PROGRESS_PERCENT = "search.status.progress_percent";
        PHASE_MATERIALIZE = "search.phase.materialize";
        PHASE_INDEX = "search.phase.index";
    }

    // 同步面板（ADR 0009/0010/0011/0014/0028）：顶部固定行、状态行、命令名/忙碌原因/
    // 进度阶段/关闭门禁、设备列表、改名、邀请、审批、轮换/应用新 epoch 确认。
    //
    // 动态数据（设备名、设备 id、指纹摘要、relay 地址、op 编号、数量、错误原文）
    // **不翻译**；数量走 `t_count`（`*.one` / `*.other`），其余动态值用 `t_with`
    // 的 `{name}` 插值，模板整体留在 catalog。
    sync_panel {
        // ---- 顶部固定行（`dev-sync` 构建的开发警示）----
        BANNER_DEV = "sync_panel.banner.dev";

        // ---- 「为什么点不动」的共享原因（轮换/应用轮换/发布基线复用）----
        BLOCK_REASON_BUSY = "sync_panel.block_reason.busy";
        BLOCK_REASON_NO_IDENTITY = "sync_panel.block_reason.no_identity";
        BLOCK_REASON_WORKER_STOPPED = "sync_panel.block_reason.worker_stopped";

        // ---- 按钮 ----
        BUTTON_APPLY_CONFIRM = "sync_panel.button.apply_confirm";
        BUTTON_APPLY_EPOCH = "sync_panel.button.apply_epoch";
        BUTTON_APPROVE = "sync_panel.button.approve";
        BUTTON_APPROVE_CONFIRM = "sync_panel.button.approve_confirm";
        BUTTON_CANCEL = "sync_panel.button.cancel";
        BUTTON_COPY_INVITE = "sync_panel.button.copy_invite";
        BUTTON_INVITE = "sync_panel.button.invite";
        BUTTON_PUBLISH_RETRY = "sync_panel.button.publish_retry";
        BUTTON_REFRESH_DEVICES = "sync_panel.button.refresh_devices";
        BUTTON_RENAME = "sync_panel.button.rename";
        BUTTON_REVOKE = "sync_panel.button.revoke";
        BUTTON_REVOKE_CONFIRM = "sync_panel.button.revoke_confirm";
        BUTTON_ROTATE = "sync_panel.button.rotate";
        BUTTON_ROTATE_CONFIRM = "sync_panel.button.rotate_confirm";
        BUTTON_SAVE = "sync_panel.button.save";
        BUTTON_STOP = "sync_panel.button.stop";
        BUTTON_SYNC = "sync_panel.button.sync";

        // ---- 忙碌原因（命令被拒绝时给面板看的原因）----
        BUSY_CANCELLING = "sync_panel.busy.cancelling";
        BUSY_CLOSING = "sync_panel.busy.closing";
        BUSY_IDLE = "sync_panel.busy.idle";
        BUSY_IN_FLIGHT = "sync_panel.busy.in_flight";
        BUSY_WITH_CURRENT = "sync_panel.busy.with_current";
        BUSY_WORKER_STOPPED = "sync_panel.busy.worker_stopped";

        // ---- 关闭门禁（状态行的「关闭：…」段）----
        CLOSE_BLOCKED = "sync_panel.close.blocked";
        CLOSE_PENDING = "sync_panel.close.pending";
        CLOSE_READY = "sync_panel.close.ready";
        CLOSE_TARGET_UNCONFIRMED = "sync_panel.close.target_unconfirmed";
        CLOSE_WORKER_STOPPED = "sync_panel.close.worker_stopped";

        // ---- 命令名（状态行「在途 …」/「已排队 …」/「已拒绝 …」用）----
        COMMAND_APPLY_EPOCH = "sync_panel.command.apply_epoch";
        COMMAND_APPROVE_DEVICE = "sync_panel.command.approve_device";
        COMMAND_CANCEL = "sync_panel.command.cancel";
        COMMAND_CREATE = "sync_panel.command.create";
        COMMAND_CREATE_INVITE = "sync_panel.command.create_invite";
        COMMAND_JOIN = "sync_panel.command.join";
        COMMAND_LIST_DEVICES = "sync_panel.command.list_devices";
        COMMAND_PUBLISH_INITIAL_PAIR = "sync_panel.command.publish_initial_pair";
        COMMAND_RENAME_DEVICE = "sync_panel.command.rename_device";
        COMMAND_RESUME = "sync_panel.command.resume";
        COMMAND_REVOKE_DEVICE = "sync_panel.command.revoke_device";
        COMMAND_ROTATE = "sync_panel.command.rotate";
        COMMAND_STOP = "sync_panel.command.stop";
        COMMAND_SYNC_ONCE = "sync_panel.command.sync_once";
        COMMAND_SYNC_ONCE_NO_SESSION = "sync_panel.command.sync_once_no_session";
        COMMAND_SYNC_TWO_PHASE = "sync_panel.command.sync_two_phase";

        // ---- 设备列表 ----
        DEVICES_EMPTY = "sync_panel.devices.empty";
        DEVICES_FINGERPRINT = "sync_panel.devices.fingerprint";
        DEVICES_FINGERPRINT_UNKNOWN = "sync_panel.devices.fingerprint_unknown";
        DEVICES_HINT_MANAGER = "sync_panel.devices.hint_manager";
        DEVICES_HINT_NON_MANAGER = "sync_panel.devices.hint_non_manager";
        DEVICES_SELF = "sync_panel.devices.self";
        DEVICES_TITLE = "sync_panel.devices.title";

        // ---- 批准设备（ADR 0014 S1）----
        APPROVE_CONFIRM_TEXT = "sync_panel.approve.confirm_text";
        APPROVE_CONFIRM_TITLE = "sync_panel.approve.confirm_title";
        APPROVE_DONE_CHANGED = "sync_panel.approve.done_changed";
        APPROVE_DONE_UNCHANGED = "sync_panel.approve.done_unchanged";
        APPROVE_NO_MANAGE_KEY = "sync_panel.approve.no_manage_key";
        APPROVE_PENDING_NOTICE = "sync_panel.approve.pending_notice";

        // ---- 应用新 epoch（B 侧）----
        APPLY_BLOCK_REASON_NO_DOCUMENT = "sync_panel.apply.block_reason.no_document";
        APPLY_CANCELLED = "sync_panel.apply.cancelled";
        APPLY_CONFIRM_TEXT = "sync_panel.apply.confirm_text";
        APPLY_NOT_CONFIRMED = "sync_panel.apply.not_confirmed";
        APPLY_NOT_SUBMITTED = "sync_panel.apply.not_submitted";
        APPLY_PENDING_NOTICE = "sync_panel.apply.pending_notice";
        APPLY_REQUESTED = "sync_panel.apply.requested";

        // ---- 最近错误 / 最近操作两行 ----
        ERROR_LINE = "sync_panel.error.line";
        ERROR_NONE = "sync_panel.error.none";
        NOTICE_LINE = "sync_panel.notice.line";
        NOTICE_NONE = "sync_panel.notice.none";

        // ---- 邀请设备（ADR 0014 S1）----
        INVITE_BLOCKED_BUSY = "sync_panel.invite.blocked.busy";
        INVITE_BLOCKED_NO_BASELINE = "sync_panel.invite.blocked.no_baseline";
        INVITE_BLOCKED_NO_MANAGE_KEY = "sync_panel.invite.blocked.no_manage_key";
        INVITE_BLOCKED_SYNCING = "sync_panel.invite.blocked.syncing";
        INVITE_BLOCKED_WORKER_STOPPED = "sync_panel.invite.blocked.worker_stopped";
        INVITE_COPIED = "sync_panel.invite.copied";
        INVITE_COPIED_NOTICE = "sync_panel.invite.copied_notice";
        INVITE_HIDDEN = "sync_panel.invite.hidden";
        INVITE_NO_LINK = "sync_panel.invite.no_link";
        INVITE_NOT_CREATED = "sync_panel.invite.not_created";
        INVITE_TITLE = "sync_panel.invite.title";
        INVITE_TTL_EXPIRED = "sync_panel.invite.ttl_expired";
        INVITE_TTL_REMAINING = "sync_panel.invite.ttl_remaining";

        // ---- 进度阶段（状态行「阶段：明细」的段首）----
        PHASE_DURABILITY = "sync_panel.phase.durability";
        PHASE_INTEGRATING = "sync_panel.phase.integrating";
        PHASE_PREPARING = "sync_panel.phase.preparing";
        PHASE_PULLING = "sync_panel.phase.pulling";
        PHASE_PUSHING = "sync_panel.phase.pushing";
        PHASE_TRANSPORT = "sync_panel.phase.transport";

        // ---- 发布初始基线 ----
        PUBLISH_BLOCKED = "sync_panel.publish.blocked";
        PUBLISH_BLOCKED_NO_MANAGE_KEY = "sync_panel.publish.blocked.no_manage_key";
        PUBLISH_HINT_MISSING = "sync_panel.publish.hint_missing";
        PUBLISH_HINT_READY = "sync_panel.publish.hint_ready";
        PUBLISH_REQUESTED = "sync_panel.publish.requested";

        // ---- 命令排队/拒绝 notice ----
        QUEUE_ACCEPTED = "sync_panel.queue.accepted";
        QUEUE_REJECTED = "sync_panel.queue.rejected";

        // ---- relay 行 ----
        RELAY = "sync_panel.relay";

        // ---- 设备改名（ADR 0028 修订 B：只能改本机）----
        RENAME_BUSY = "sync_panel.rename.busy";
        RENAME_INVALID = "sync_panel.rename.invalid";
        RENAME_NOTICE = "sync_panel.rename.notice";
        RENAME_PLACEHOLDER = "sync_panel.rename.placeholder";
        RENAME_PROMPT = "sync_panel.rename.prompt";
        RENAME_SELF_ONLY = "sync_panel.rename.self_only";

        // ---- 终态结果（超时后真实收尾）----
        RESULT_LATE = "sync_panel.result.late";

        // ---- 移除设备（不轮换密钥，ADR 0010）----
        REVOKE_CONFIRM = "sync_panel.revoke.confirm";
        REVOKE_DONE_CHANGED = "sync_panel.revoke.done_changed";
        REVOKE_DONE_UNCHANGED = "sync_panel.revoke.done_unchanged";
        REVOKE_FAILED = "sync_panel.revoke.failed";
        REVOKE_NO_MANAGE_KEY = "sync_panel.revoke.no_manage_key";
        REVOKE_PENDING_NOTICE = "sync_panel.revoke.pending_notice";
        REVOKE_SELF = "sync_panel.revoke.self";
        REVOKE_WARNING = "sync_panel.revoke.warning";

        // ---- 轮换密钥（ADR 0009 Phase 2 切片 6a-6b）----
        ROTATE_AVAILABLE_HINT = "sync_panel.rotate.available_hint";
        ROTATE_BLOCKED = "sync_panel.rotate.blocked";
        ROTATE_BLOCK_REASON_NO_DOCUMENT = "sync_panel.rotate.block_reason.no_document";
        ROTATE_BLOCK_REASON_NO_MANAGE_KEY = "sync_panel.rotate.block_reason.no_manage_key";
        ROTATE_CANCELLED = "sync_panel.rotate.cancelled";
        ROTATE_CONFIRM_TEXT = "sync_panel.rotate.confirm_text";
        ROTATE_NO_RECOVERY_WARNING = "sync_panel.rotate.no_recovery_warning";
        ROTATE_NOT_CONFIRMED = "sync_panel.rotate.not_confirmed";
        ROTATE_NOT_SUBMITTED = "sync_panel.rotate.not_submitted";
        ROTATE_PENDING_NOTICE = "sync_panel.rotate.pending_notice";
        ROTATE_RECOVERY_EMPTY_WARNING = "sync_panel.rotate.recovery_empty_warning";
        ROTATE_RECOVERY_LABEL = "sync_panel.rotate.recovery_label";
        ROTATE_RECOVERY_PLACEHOLDER = "sync_panel.rotate.recovery_placeholder";
        ROTATE_REISSUE = "sync_panel.rotate.reissue";
        ROTATE_REISSUE_HINT = "sync_panel.rotate.reissue_hint";
        ROTATE_REQUESTED_NO_REISSUE_ONE = "sync_panel.rotate.requested_no_reissue.one";
        ROTATE_REQUESTED_NO_REISSUE_OTHER = "sync_panel.rotate.requested_no_reissue.other";
        ROTATE_REQUESTED_ONE = "sync_panel.rotate.requested.one";
        ROTATE_REQUESTED_OTHER = "sync_panel.rotate.requested.other";
        ROTATE_REVOKE = "sync_panel.rotate.revoke";
        ROTATE_REVOKED_COUNT_ONE = "sync_panel.rotate.revoked_count.one";
        ROTATE_REVOKED_COUNT_OTHER = "sync_panel.rotate.revoked_count.other";
        ROTATE_STAGE_LINE = "sync_panel.rotate.stage_line";
        ROTATE_STAGES = "sync_panel.rotate.stages";
        ROTATE_WAITING_WORKER = "sync_panel.rotate.waiting_worker";

        // ---- 面板状态行（状态机 label 的固定部分）----
        STATE_BUSY = "sync_panel.state.busy";
        STATE_CANCEL_REQUESTED = "sync_panel.state.cancel_requested";
        STATE_CANCELLING = "sync_panel.state.cancelling";
        STATE_CLOSING = "sync_panel.state.closing";
        STATE_FAILED = "sync_panel.state.failed";
        STATE_FLUSHING = "sync_panel.state.flushing";
        STATE_PAUSED = "sync_panel.state.paused";
        STATE_READY = "sync_panel.state.ready";
        STATE_RECONCILING = "sync_panel.state.reconciling";
        STATE_SETUP = "sync_panel.state.setup";
        STATE_UNINITIALIZED = "sync_panel.state.uninitialized";
        STATE_WAITING_BACKUP = "sync_panel.state.waiting_backup";
        STATE_WAITING_IME = "sync_panel.state.waiting_ime";

        // ---- 状态行的拼接段（前缀 + 在途 + 进度 + 关闭）----
        STATE_LINE_CLOSE = "sync_panel.state_line.close";
        STATE_LINE_IN_FLIGHT = "sync_panel.state_line.in_flight";
        STATE_LINE_PREFIX = "sync_panel.state_line.prefix";
        STATE_LINE_PROGRESS = "sync_panel.state_line.progress";

        // ---- 设备访问状态 ----
        STATUS_ACTIVE = "sync_panel.status.active";
        STATUS_EXPIRED = "sync_panel.status.expired";
        STATUS_PENDING = "sync_panel.status.pending";
        STATUS_REVOKED = "sync_panel.status.revoked";

        // ---- 持闸任务行（同步 / 自动同步 / 发布 / 轮换 / 应用 epoch）----
        SYNC_IDLE = "sync_panel.sync.idle";
        SYNC_LINE = "sync_panel.sync.line";
        SYNC_REQUESTED = "sync_panel.sync.requested";
        TASK_APPLY_EPOCH = "sync_panel.task.apply_epoch";
        TASK_AUTO_SYNC = "sync_panel.task.auto_sync";
        TASK_PUBLISH = "sync_panel.task.publish";
        TASK_ROTATE = "sync_panel.task.rotate";
        TASK_SYNC = "sync_panel.task.sync";
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_ids_are_unique_and_namespaced() {
        let mut seen = HashSet::new();
        for id in ALL {
            assert!(seen.insert(*id), "重复的消息 id：{id}");
            assert!(id.contains('.'), "消息 id 必须带命名空间：{id}");
            assert!(
                [
                    "settings.",
                    "sidebar.",
                    "editor.menu.",
                    "editor.wiki_suggestions.",
                    "editor.image.",
                    "editor.canvas.",
                    "editor.mermaid.",
                    "editor.table.",
                    "editor.copy.",
                    "editor.attachment.",
                    "editor.link.",
                    "editor.insert.",
                    "editor.empty.",
                    "drawing.",
                    "properties.",
                    "bases.",
                    "status.",
                    "templates.",
                    "daily_notes.",
                    "history.",
                    "trash.",
                    "local.",
                    "vault.",
                    "onboarding.",
                    "graph.",
                    "search.",
                    "sync_panel.",
                    "plugin."
                ]
                .iter()
                .any(|prefix| id.starts_with(prefix)),
                "未知命名空间：{id}"
            );
            assert!(
                id.chars()
                    .all(|character| character.is_ascii_alphanumeric() || "._".contains(character)),
                "消息 id 只允许 ASCII 字母/数字/./_：{id}"
            );
        }
        assert!(!ALL.is_empty());
    }

    #[test]
    fn namespaced_constants_match_all() {
        // 抽查各命名空间至少有一个常量被登记，防止宏展开后 ALL 与模块脱节。
        assert!(ALL.contains(&settings::SYNC_TITLE));
        assert!(ALL.contains(&sidebar::NOTES));
        assert!(ALL.contains(&sidebar::MENU_RENAME));
        assert!(ALL.contains(&history::MENU_LABEL));
        assert!(ALL.contains(&trash::PANEL_TITLE));
        assert!(ALL.contains(&editor_menu::TABLE));
        assert!(ALL.contains(&bases::EDIT_SOURCE));
        assert!(ALL.contains(&status::SYNC));
        assert!(ALL.contains(&templates::TITLE));
        assert!(ALL.contains(&daily_notes::TITLE));
        assert!(ALL.contains(&local::MODE_NOTICE));
        assert!(ALL.contains(&graph::TITLE));
        assert!(ALL.contains(&search::PLACEHOLDER));
        assert!(ALL.contains(&sync_panel::BUTTON_SYNC));
        assert!(ALL.contains(&onboarding_welcome::SAVED_VAULTS));
        assert!(ALL.contains(&onboarding_working::CANCEL));
        assert!(ALL.contains(&editor_image::LOADING));
        assert!(ALL.contains(&editor_mermaid::FAILED));
        assert!(ALL.contains(&editor_table::DELETE_ROW));
        assert!(ALL.contains(&editor_attachment::SAVED));
        assert!(ALL.contains(&editor_link::HEADING_NOT_FOUND));
        assert!(ALL.contains(&editor_insert::STALE));
        assert!(ALL.contains(&editor_empty::NO_NOTE));
    }
}
