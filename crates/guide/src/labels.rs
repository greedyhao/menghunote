//! 界面文案：一律从应用自己的 i18n catalog 取，不在手册里抄字符串。
//!
//! 这样改中文文案后重新生成手册即可同步；漏 key 由 `labels::tests` 与渲染测试兜住
//! （`menghunote_i18n::t` 找不到 key 时会**原样返回 key**，渲染测试专门断言输出里
//! 不出现 `sidebar.` / `settings.` 这类裸 key）。

use menghunote_i18n::Locale;

/// 取当前语言的文案（手册固定中文）。
fn t(key: &str) -> String {
    menghunote_i18n::t(key)
}

/// 切换到中文并返回原本的语言（生成结束后可以还原）。
pub fn use_zh() -> Locale {
    let previous = menghunote_i18n::current_locale();
    menghunote_i18n::set_locale(Locale::ZhCn);
    previous
}

/// 还原语言。
pub fn set_locale(locale: Locale) {
    menghunote_i18n::set_locale(locale);
}

/// 侧栏标题。
pub fn sidebar_notes() -> String {
    t("sidebar.notes")
}

/// 「＋ 笔记」。
pub fn sidebar_new_note() -> String {
    t("sidebar.new_note")
}

/// 「＋ 文件夹」。
pub fn sidebar_new_folder() -> String {
    t("sidebar.new_folder")
}

/// 「＋ 数据库」。
pub fn sidebar_new_base() -> String {
    t("sidebar.new_base")
}

/// 「导出」。
pub fn sidebar_export() -> String {
    t("sidebar.export")
}

/// 「⚙ 设置」。
pub fn sidebar_settings() -> String {
    t("sidebar.settings")
}

/// 「排序」。
pub fn sidebar_sort_title() -> String {
    t("sidebar.sort.title")
}

/// 「今日日记」。
pub fn sidebar_ribbon_daily() -> String {
    t("sidebar.ribbon.daily")
}

/// 「从模板新建」。
pub fn sidebar_ribbon_template() -> String {
    t("sidebar.ribbon.template")
}

/// 「图谱」。
pub fn sidebar_ribbon_graph() -> String {
    t("sidebar.ribbon.graph")
}

/// 「搜索（Ctrl+K）」。
pub fn sidebar_ribbon_search() -> String {
    t("sidebar.ribbon.search")
}

/// 「画布」。
pub fn sidebar_new_drawing() -> String {
    t("sidebar.new_drawing")
}

/// 右键菜单：重命名。
pub fn menu_rename() -> String {
    t("sidebar.menu.rename")
}

/// 右键菜单：新建笔记。
pub fn menu_new_note() -> String {
    t("sidebar.menu.new_note")
}

/// 右键菜单：新建文件夹。
pub fn menu_new_folder() -> String {
    t("sidebar.menu.new_folder")
}

/// 右键菜单：删除。
pub fn menu_delete() -> String {
    t("sidebar.menu.delete")
}

/// 底栏：反向链接。
pub fn status_backlinks(count: usize) -> String {
    menghunote_i18n::t_count(
        "status.backlinks.one",
        "status.backlinks.other",
        count as u64,
    )
}

/// 底栏：同步状态。
pub fn status_sync(status: &str) -> String {
    menghunote_i18n::t_with("status.sync", &[("status", status)])
}

/// 回收站面板标题。
pub fn trash_title() -> String {
    t("trash.panel_title")
}

/// 回收站：空态。
pub fn trash_empty() -> String {
    t("trash.empty")
}

/// 回收站：恢复。
pub fn trash_restore() -> String {
    t("trash.restore")
}

/// 回收站：彻底删除。
pub fn trash_purge() -> String {
    t("trash.purge")
}

/// 搜索框占位。
pub fn search_placeholder() -> String {
    t("search.placeholder")
}

/// 搜索：结果数。
pub fn search_count(count: u64) -> String {
    menghunote_i18n::t_count("search.count.one", "search.count.other", count)
}

/// 搜索：命中数。
pub fn search_hits(count: u64) -> String {
    menghunote_i18n::t_count("search.hits.one", "search.hits.other", count)
}

/// 搜索：展开。
pub fn search_expand() -> String {
    t("search.fold.expand")
}

/// 搜索：收起。
pub fn search_collapse() -> String {
    t("search.fold.collapse")
}

/// 图谱标题。
pub fn graph_title() -> String {
    t("graph.title")
}

/// 图谱：全库/局部。
pub fn graph_scope_full() -> String {
    t("graph.scope.full")
}

/// 图谱：局部。
pub fn graph_scope_local() -> String {
    t("graph.scope.local")
}

/// 图谱：过滤「全部」。
pub fn graph_filter_all() -> String {
    t("graph.filter.all")
}

/// 图谱：方向箭头开关。
pub fn graph_filter_arrows() -> String {
    t("graph.filter.arrows")
}

/// 图谱：未解析。
pub fn graph_filter_unresolved() -> String {
    t("graph.filter.unresolved")
}

/// 图谱：关闭。
pub fn graph_close() -> String {
    t("graph.close")
}

/// 图谱：复位。
pub fn graph_reset() -> String {
    t("graph.reset")
}

/// 设置页标题。
pub fn settings_title() -> String {
    t("settings.nav.title")
}

/// 设置：外观。
pub fn settings_appearance() -> String {
    t("settings.nav.appearance")
}

/// 设置：语言。
pub fn settings_language() -> String {
    t("settings.nav.language")
}

/// 设置：快捷键。
pub fn settings_shortcuts() -> String {
    t("settings.nav.shortcuts")
}

/// 设置：同步。
pub fn settings_sync() -> String {
    t("settings.nav.sync")
}

/// 设置：回收站。
pub fn settings_trash() -> String {
    t("settings.nav.trash")
}

/// 设置：关于。
pub fn settings_about() -> String {
    t("settings.nav.about")
}

/// 编辑器空态。
pub fn editor_empty() -> String {
    t("editor.empty.no_note")
}

/// 手册里用到的全部 i18n key（测试逐个校验存在性）。
pub const USED_KEYS: &[&str] = &[
    "sidebar.notes",
    "sidebar.new_note",
    "sidebar.new_folder",
    "sidebar.new_base",
    "sidebar.export",
    "sidebar.settings",
    "sidebar.sort.title",
    "sidebar.ribbon.daily",
    "sidebar.ribbon.template",
    "sidebar.ribbon.graph",
    "sidebar.ribbon.search",
    "sidebar.new_drawing",
    "sidebar.menu.rename",
    "sidebar.menu.new_note",
    "sidebar.menu.new_folder",
    "sidebar.menu.delete",
    "status.backlinks.one",
    "status.backlinks.other",
    "status.sync",
    "status.sync_attention",
    "trash.panel_title",
    "trash.empty",
    "trash.restore",
    "trash.purge",
    "search.placeholder",
    "search.count.one",
    "search.count.other",
    "search.hits.one",
    "search.hits.other",
    "search.fold.expand",
    "search.fold.collapse",
    "graph.title",
    "graph.scope.full",
    "graph.scope.local",
    "graph.filter.all",
    "graph.filter.arrows",
    "graph.filter.unresolved",
    "graph.close",
    "graph.reset",
    "settings.nav.title",
    "settings.nav.appearance",
    "settings.nav.language",
    "settings.nav.shortcuts",
    "settings.nav.sync",
    "settings.nav.trash",
    "settings.nav.about",
    "editor.empty.no_note",
];

#[cfg(test)]
mod tests {
    use super::{use_zh, USED_KEYS};

    #[test]
    fn every_used_key_exists_in_catalog() {
        let previous = use_zh();
        for key in USED_KEYS {
            assert!(
                menghunote_i18n::has_key(menghunote_i18n::Locale::ZhCn, key),
                "i18n catalog 缺少 key：{key}"
            );
        }
        menghunote_i18n::set_locale(previous);
    }

    #[test]
    fn labels_are_chinese_not_raw_keys() {
        let previous = use_zh();
        assert_eq!(super::sidebar_new_note(), "＋ 笔记");
        assert_eq!(super::settings_title(), "设置");
        for key in USED_KEYS {
            let text = menghunote_i18n::t(key);
            assert!(!text.contains('.'), "{key} 渲染成了裸 key：{text}");
        }
        menghunote_i18n::set_locale(previous);
    }
}
