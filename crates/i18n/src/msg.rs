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
//! | `editor.menu.*` | 编辑器右键菜单固定文案 |
//! | `status.*` | 底栏固定提示 |
//! | `templates.*` | 模板插件（第一方）：侧栏/菜单/选择器/设置页固定文案 |
//! | `daily_notes.*` | 日记插件（第一方）：侧栏/设置页/提示固定文案 |
//! | `local.*` | 「仅本地使用（不同步）」入口：Welcome 文案、主界面提示、错误页 |
//! | `vault.*` | 用户自定义仓库名称：Welcome 表单字段、管理仓库「重命名」 |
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
    }

    // 画布笔记（`.excalidraw`）+ Excalidraw 覆盖层：bar 标题与两个按钮。
    // 标题是**文件名语义**（`.excalidraw` 后缀），动态部分走 `{title}` 插值。
    drawing {
        BAR_TITLE = "drawing.bar_title";
        SAVE = "drawing.save";
        CLOSE = "drawing.close";
        SAVED = "drawing.saved";
        SAVE_FAILED = "drawing.save_failed";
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

    trash {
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
                    "drawing.",
                    "properties.",
                    "bases.",
                    "status.",
                    "templates.",
                    "daily_notes.",
                    "trash.",
                    "local.",
                    "vault.",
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
        assert!(ALL.contains(&editor_menu::TABLE));
        assert!(ALL.contains(&bases::EDIT_SOURCE));
        assert!(ALL.contains(&status::SYNC));
        assert!(ALL.contains(&templates::TITLE));
        assert!(ALL.contains(&daily_notes::TITLE));
        assert!(ALL.contains(&local::MODE_NOTICE));
    }
}
