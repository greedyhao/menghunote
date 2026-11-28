//! Markdown 单向导出（S3-1）。
//!
//! ## 产品取舍
//!
//! SQLite 是**持久化真源**，Markdown 只是**单向导出**（ADR 0001）：不做导入、不监听
//! 外部编辑、不把文件当成第二份真源。因此这里只负责"把树 + 正文写成文件"，写完就
//! 不管了。
//!
//! ## 为什么导出正文而不加标题行
//!
//! 导出文件名叫 `<标题>.md`，正文按 `BodyDoc::text()` **原样**写出。**不**自动在正文
//! 前面补一行 `# 标题`：很多笔记正文自己就有 `#` 标题，自动补会造成重复标题；用文件名
//! 表达标题已经足够（Obsidian/Typora 的惯例也是这样）。
//!
//! ## 数据来源必须是源文
//!
//! 正文一律取 `BodyDoc::text()`（CRDT 源文）。**不要**用 UI 的 display 文本——那是投影
//! 之后的结果（隐藏标记已消失），导出出去就成了"改过的"内容。
//!
//! ## `.base` 配置文档（ADR 0027 §3.2）
//!
//! Bases 的 `.base` 文件是**原始 YAML 配置**，不是 Markdown。导出时：
//! - 文件名 = 标题本身（`Board.base`），**不再**追加 `.md`（否则会变成 `Board.base.md`，
//!   其它工具就认不出来了）；
//! - 正文 = `BodyDoc::text()` **逐字节原样**，不套 Markdown 包装、也不补尾换行
//!   （[`ensure_trailing_newline`] 是 Markdown 文件的惯例，YAML 配置按原样往返）；
//! - 判定走 [`menghunote_markdown::doc_kind`]（唯一口径），**不**在这里另写
//!   `ends_with(".base")`，也不按扩展名猜内容。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use menghunote_markdown::{doc_kind, DocKind};
use menghunote_storage::{list_tree, load_body_doc, NodeKind, TreeEntry, Vault};

/// Windows 文件名里非法的字符（ANSI + 控制字符）。
const ILLEGAL_CHARS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// 标题为空时的兜底文件名（不含扩展名）。
pub const UNTITLED: &str = "未命名";

/// 普通笔记的扩展名。
pub const MARKDOWN_EXTENSION: &str = ".md";

/// Base 配置文档的扩展名（ADR 0027 §3.2；大小写敏感）。
pub const BASE_EXTENSION: &str = ".base";

/// 把标题清洗成**安全的文件/目录名**（不含扩展名）。
///
/// 规则：
/// - Windows 非法字符与控制字符 → `_`；
/// - 去掉尾部空格与点（Windows 会静默丢弃，导致"文件找不到"）；
/// - 清洗后为空 / 全是空白 → [`UNTITLED`]。
#[must_use]
pub fn sanitize_name(title: &str) -> String {
    let mut cleaned: String = title
        .chars()
        .map(|ch| {
            if ILLEGAL_CHARS.contains(&ch) || ch.is_control() {
                '_'
            } else {
                ch
            }
        })
        .collect();
    cleaned = cleaned.trim_end_matches([' ', '.']).to_owned();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return UNTITLED.to_owned();
    }
    // 只保留"去掉首尾空白"的主体（内部空格保留）。
    trimmed.to_owned()
}

/// 大小写不敏感的重名登记表（Windows 上 `A.md` 与 `a.md` 是同一个文件）。
#[derive(Default)]
pub struct NameRegistry {
    used: HashMap<String, u32>,
}

impl NameRegistry {
    /// 登记一个 `.md` 文件的主名（不含扩展名），重名时把 ` (2)` 加在**扩展名之前**。
    pub fn insert_markdown(&mut self, stem: &str) -> String {
        self.insert_inner(stem, MARKDOWN_EXTENSION)
    }

    /// 登记一个 `.base` 文件的主名（**不含** `.base`），重名规则同 [`Self::insert_markdown`]：
    /// `Board` + `Board` → `Board.base` + `Board (2).base`。
    pub fn insert_base(&mut self, stem: &str) -> String {
        self.insert_inner(stem, BASE_EXTENSION)
    }

    /// 通用版：`extension` 为空表示目录名。
    fn insert_inner(&mut self, stem: &str, extension: &str) -> String {
        let desired = format!("{stem}{extension}");
        let key = desired.to_lowercase();
        let count = self.used.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            return stem.to_owned();
        }
        let mut index = *count;
        loop {
            let candidate = format!("{stem} ({index}){extension}");
            let candidate_key = candidate.to_lowercase();
            if let std::collections::hash_map::Entry::Vacant(slot) = self.used.entry(candidate_key)
            {
                slot.insert(1);
                return format!("{stem} ({index})");
            }
            index += 1;
        }
    }

    /// 登记一个期望名字，返回**可直接使用**的名字（必要时加 ` (2)`、` (3)`…）。
    pub fn insert(&mut self, desired: &str) -> String {
        let key = desired.to_lowercase();
        let count = self.used.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            return desired.to_owned();
        }
        // 冲突：从 2 开始试，直到大小写不敏感地唯一。
        let mut index = *count;
        loop {
            let candidate = format!("{desired} ({index})");
            let candidate_key = candidate.to_lowercase();
            if let std::collections::hash_map::Entry::Vacant(slot) = self.used.entry(candidate_key)
            {
                slot.insert(1);
                return candidate;
            }
            index += 1;
        }
    }
}

/// 一篇待写出的笔记（相对导出根的路径 + 正文）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportItem {
    /// 相对导出根的路径（`目录/子目录/标题.md`，`.base` 文档为 `目录/标题.base`）。
    pub relative: PathBuf,
    /// 正文（源文；`.md` 补尾部换行，`.base` 逐字节原样）。
    pub text: String,
}

/// 导出目录名用的时间戳：`YYYYMMDD-HHMMSS`（**本地时间**）。
///
/// 2026-11-25 从 UTC 改为本地时间：用户看到的目录名应与身边时钟一致。
/// 重名（同一秒重复导出，或夏令时回拨导致同一墙钟秒出现两次）由
/// [`unique_timestamp_label`] 加 `-2`/`-3` 后缀处理，不覆盖既有导出。
#[must_use]
pub fn timestamp_label(unix_millis: u128) -> String {
    let Some(utc) = unix_millis_to_utc(unix_millis) else {
        return "19700101-000000".to_owned();
    };
    timestamp_in(utc, &chrono::Local)
}

/// 在 `exists` 判定下选一个不冲突的导出目录名（基础名，必要时 `-2`/`-3`…）。
#[must_use]
pub fn unique_timestamp_label(unix_millis: u128, mut exists: impl FnMut(&str) -> bool) -> String {
    let base = timestamp_label(unix_millis);
    if !exists(&base) {
        return base;
    }
    for suffix in 2_u32..=1000 {
        let candidate = format!("{base}-{suffix}");
        if !exists(&candidate) {
            return candidate;
        }
    }
    // 极端兜底：同一秒已经存在 1000 个目录（磁盘异常/测试闭包恒真）时加毫秒戳，
    // 至少不会在这里无限循环。
    format!("{base}-{unix_millis}")
}

/// 纯换算：给定 UTC 时刻与时区，输出 `YYYYMMDD-HHMMSS`（生产用 `Local`，测试用固定偏移）。
fn timestamp_in<Tz: chrono::TimeZone>(utc: chrono::DateTime<chrono::Utc>, tz: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    utc.with_timezone(tz).format("%Y%m%d-%H%M%S").to_string()
}

/// 毫秒时间戳 → UTC 时刻（超出 `chrono` 可表示范围时返回 `None`）。
fn unix_millis_to_utc(unix_millis: u128) -> Option<chrono::DateTime<chrono::Utc>> {
    let secs = i64::try_from(unix_millis / 1000).ok()?;
    chrono::DateTime::from_timestamp(secs, 0)
}

/// 正文尾换行补全：Markdown 文件按惯例以 `\n` 结尾。
#[must_use]
pub fn ensure_trailing_newline(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    }
}

/// 规划一篇笔记在导出树里的**文件名**（含扩展名）。
///
/// 扩展名由 [`doc_kind`] 决定（唯一口径，ADR 0027 §3.2）：`.base` 文档用标题本身
/// （标题已含 `.base`，**不再**追加 `.md`），普通笔记追加 `.md`。重名 ` (2)` 由
/// [`NameRegistry`] 加在扩展名之前（`重名 (2).md` / `Board (2).base`）。
fn note_file_name(registry: &mut NameRegistry, title: &str, kind: DocKind) -> String {
    let sanitized = sanitize_name(title);
    match kind {
        DocKind::Base => {
            // `doc_kind` 已保证标题以 `.base` 结尾，`sanitize_name` 只动非法字符与尾部
            // 空白、不会破坏该后缀；去掉后缀再登记，` (2)` 才落在扩展名之前。
            // `insert_base` 返回的是主名（不含扩展名），扩展名由这里补回。
            let stem = sanitized.strip_suffix(BASE_EXTENSION).unwrap_or(&sanitized);
            format!("{}{}", registry.insert_base(stem), BASE_EXTENSION)
        }
        DocKind::Note => format!(
            "{}{}",
            registry.insert_markdown(&sanitized),
            MARKDOWN_EXTENSION
        ),
    }
}

/// 把结构树规划成导出清单（**纯函数**：不碰磁盘，便于单测）。
///
/// `bodies` 是 `node_id → 正文`；缺正文的笔记会产出一个 `Err`，由调用方计入失败。
/// 目录与文件共享"同一父目录下的命名空间"，重名按大小写不敏感去重。
pub fn plan_export(
    tree: &[TreeEntry],
    bodies: &HashMap<String, String>,
) -> Vec<Result<ExportItem, String>> {
    // node_id → 该节点在导出树里的目录路径
    let mut dirs: HashMap<String, PathBuf> = HashMap::new();
    // 每个父目录（根用空串）一个命名登记表
    let mut registries: HashMap<String, NameRegistry> = HashMap::new();
    let mut items = Vec::new();

    for entry in tree {
        let parent_key = entry.parent_id.clone().unwrap_or_default();
        let parent_path = entry
            .parent_id
            .as_ref()
            .and_then(|parent| dirs.get(parent).cloned())
            .unwrap_or_default();
        let registry = registries.entry(parent_key).or_default();

        match entry.kind {
            NodeKind::Folder => {
                let name = registry.insert(&sanitize_name(&entry.title));
                dirs.insert(entry.node_id.clone(), parent_path.join(name));
            }
            NodeKind::Note => {
                let Some(body) = bodies.get(&entry.node_id) else {
                    items.push(Err(format!("笔记「{}」没有正文", entry.title)));
                    continue;
                };
                // 带扩展名登记：目录「A」与文件「A.md」/「A.base」不会互相挤占，且 ` (2)`
                // 加在扩展名之前（`重名 (2).md` / `Board (2).base`），与常见工具一致。
                let kind = doc_kind(&entry.title);
                let file_name = note_file_name(registry, &entry.title, kind);
                items.push(Ok(ExportItem {
                    relative: parent_path.join(file_name),
                    // `.base` 是 YAML 配置：正文逐字节原样，不套 Markdown 的尾换行惯例。
                    text: match kind {
                        DocKind::Base => body.clone(),
                        DocKind::Note => ensure_trailing_newline(body),
                    },
                }));
            }
        }
    }
    items
}

/// 执行导出：建目录 → 逐篇写文件 → 汇总结果。
pub fn export_vault(vault: &Vault, root: &Path) -> anyhow::Result<ExportReport> {
    let tree = list_tree(vault).context("读取结构树失败")?;

    // 先把正文全部读出来（失败的单篇记账，不中断整体）。
    let mut bodies: HashMap<String, String> = HashMap::new();
    let mut failures: Vec<String> = Vec::new();
    for entry in &tree {
        if entry.kind != NodeKind::Note {
            continue;
        }
        let Some(doc_id) = &entry.body_doc_id else {
            failures.push(format!("「{}」没有正文文档 ID", entry.title));
            continue;
        };
        match load_body_doc(vault, doc_id, 0, None) {
            Ok((doc, _head)) => {
                bodies.insert(entry.node_id.clone(), doc.text());
            }
            Err(error) => failures.push(format!("「{}」加载失败：{error}", entry.title)),
        }
    }

    let mut succeeded = 0usize;
    for planned in plan_export(&tree, &bodies) {
        match planned {
            Ok(item) => {
                let target = root.join(&item.relative);
                if let Some(parent) = target.parent() {
                    if let Err(error) = std::fs::create_dir_all(parent) {
                        failures.push(format!("建目录失败 {}：{error}", parent.display()));
                        continue;
                    }
                }
                match std::fs::write(&target, item.text.as_bytes()) {
                    Ok(()) => succeeded += 1,
                    Err(error) => {
                        failures.push(format!("写文件失败 {}：{error}", target.display()))
                    }
                }
            }
            Err(message) => failures.push(message),
        }
    }

    Ok(ExportReport {
        root: root.to_path_buf(),
        succeeded,
        failures,
    })
}

/// 一次导出的结果。
#[derive(Debug, Clone)]
pub struct ExportReport {
    /// 导出根目录。
    pub root: PathBuf,
    /// 成功写出的笔记数。
    pub succeeded: usize,
    /// 失败条目（最多保留前若干条，供界面提示）。
    pub failures: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::{ensure_trailing_newline, sanitize_name, NameRegistry, UNTITLED};

    /// 测试用笔记节点：`TreeEntry` 字段多，用例只关心标题/父子时少写样板。
    fn note_entry(
        node_id: &str,
        title: &str,
        parent: Option<&str>,
    ) -> menghunote_storage::TreeEntry {
        menghunote_storage::TreeEntry {
            node_id: node_id.to_owned(),
            note_id: None,
            body_doc_id: None,
            title: title.to_owned(),
            parent_id: parent.map(str::to_owned),
            kind: menghunote_storage::NodeKind::Note,
            sibling_rank: 0,
            depth: 0,
            created_at: None,
            updated_at: None,
        }
    }

    /// 测试用目录节点。
    fn folder_entry(
        node_id: &str,
        title: &str,
        parent: Option<&str>,
    ) -> menghunote_storage::TreeEntry {
        menghunote_storage::TreeEntry {
            kind: menghunote_storage::NodeKind::Folder,
            ..note_entry(node_id, title, parent)
        }
    }

    /// 把规划结果的相对路径转成 `/` 分隔的字符串（跨平台断言用）。
    fn relative(item: &super::ExportItem) -> String {
        item.relative.to_string_lossy().replace('\\', "/")
    }

    /// 测试临时目录：`target/tmp`（AGENTS §6：不要用 `%TEMP%`）。
    ///
    /// lib 单元测试编译期拿不到 `CARGO_TARGET_TMPDIR`（Cargo 只为集成测试/build script
    /// 设置它），所以运行时优先读它、否则按 `CARGO_TARGET_DIR` / 仓库根回退。
    fn target_tmp() -> std::path::PathBuf {
        if let Some(dir) = std::env::var_os("CARGO_TARGET_TMPDIR") {
            return std::path::PathBuf::from(dir);
        }
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(
            || {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("..")
                    .join("..")
                    .join("target")
                    .join("tmp")
            },
            |dir| std::path::PathBuf::from(dir).join("tmp"),
        )
    }

    #[test]
    fn illegal_windows_chars_become_underscore() {
        assert_eq!(
            sanitize_name("a<b>c:d\"e/f\\g|h?i*j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_name("制表\t符"), "制表_符");
    }

    #[test]
    fn trailing_spaces_and_dots_are_trimmed() {
        assert_eq!(sanitize_name("标题..."), "标题");
        assert_eq!(sanitize_name("标题   "), "标题");
        assert_eq!(sanitize_name(" 标题 "), "标题");
    }

    #[test]
    fn blank_titles_fall_back_to_untitled() {
        assert_eq!(sanitize_name(""), UNTITLED);
        assert_eq!(sanitize_name("   "), UNTITLED);
        assert_eq!(sanitize_name("..."), UNTITLED);
    }

    #[test]
    fn duplicates_get_numeric_suffix_case_insensitively() {
        let mut registry = NameRegistry::default();
        assert_eq!(registry.insert("笔记"), "笔记");
        assert_eq!(registry.insert("笔记"), "笔记 (2)");
        assert_eq!(registry.insert("笔记"), "笔记 (3)");
        // 大小写不同也算同一个名字（Windows 上 A.md / a.md 会互相覆盖）
        assert_eq!(registry.insert("Note"), "Note");
        assert_eq!(registry.insert("note"), "note (2)");
        // 文件主名：后缀加在扩展名之前
        let mut files = NameRegistry::default();
        assert_eq!(files.insert_markdown("重名"), "重名");
        assert_eq!(files.insert_markdown("重名"), "重名 (2)");
        assert_eq!(files.insert_markdown("重名"), "重名 (3)");
    }

    #[test]
    fn tree_maps_to_nested_relative_paths() {
        use super::{plan_export, ExportItem};
        use menghunote_storage::{NodeKind, TreeEntry};
        use std::collections::HashMap;

        let entry = |node_id: &str, title: &str, kind: NodeKind, parent: Option<&str>| TreeEntry {
            node_id: node_id.to_owned(),
            note_id: None,
            body_doc_id: None,
            title: title.to_owned(),
            parent_id: parent.map(str::to_owned),
            kind,
            sibling_rank: 0,
            depth: 0,
            created_at: None,
            updated_at: None,
        };
        let tree = vec![
            entry("f1", "示例目录", NodeKind::Folder, None),
            entry("n1", "根级笔记", NodeKind::Note, None),
            entry("n2", "目录里的笔记", NodeKind::Note, Some("f1")),
            entry("f2", "子目录", NodeKind::Folder, Some("f1")),
            entry("n3", "更深一层", NodeKind::Note, Some("f2")),
            entry("n4", "重名", NodeKind::Note, None),
            entry("n5", "重名", NodeKind::Note, None),
        ];
        let mut bodies = HashMap::new();
        for id in ["n1", "n2", "n3", "n4", "n5"] {
            bodies.insert(id.to_owned(), format!("{id} 的正文"));
        }

        let items: Vec<ExportItem> = plan_export(&tree, &bodies)
            .into_iter()
            .map(|item| item.expect("规划不应失败"))
            .collect();
        let paths: Vec<String> = items
            .iter()
            .map(|item| item.relative.to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(
            paths,
            vec![
                "根级笔记.md",
                "示例目录/目录里的笔记.md",
                "示例目录/子目录/更深一层.md",
                "重名.md",
                "重名 (2).md",
            ]
        );
        assert_eq!(items[0].text, "n1 的正文\n", "缺尾换行要补上");
    }

    #[test]
    fn missing_body_becomes_a_failure_not_a_panic() {
        use super::plan_export;
        use menghunote_storage::{NodeKind, TreeEntry};
        use std::collections::HashMap;

        let tree = vec![TreeEntry {
            node_id: "n1".to_owned(),
            note_id: None,
            body_doc_id: None,
            title: "没有正文".to_owned(),
            parent_id: None,
            kind: NodeKind::Note,
            sibling_rank: 0,
            depth: 0,
            created_at: None,
            updated_at: None,
        }];
        let results = plan_export(&tree, &HashMap::new());
        assert_eq!(results.len(), 1);
        assert!(results[0].is_err());
    }

    #[test]
    fn timestamp_is_fixed_width_and_uses_local_time() {
        use chrono::FixedOffset;

        // 纯换算（固定偏移）：同一时刻在 UTC / UTC+8 的墙钟时间。
        let epoch = chrono::DateTime::from_timestamp(0, 0).expect("1970-01-01");
        assert_eq!(
            super::timestamp_in(epoch, &FixedOffset::east_opt(0).unwrap()),
            "19700101-000000"
        );
        assert_eq!(
            super::timestamp_in(epoch, &FixedOffset::east_opt(8 * 3600).unwrap()),
            "19700101-080000"
        );
        let at = chrono::DateTime::from_timestamp(1_794_314_096, 0).expect("2026-11-10");
        assert_eq!(
            super::timestamp_in(at, &FixedOffset::east_opt(8 * 3600).unwrap()),
            "20261110-203456"
        );
        // 本地路径：固定宽度、`YYYYMMDD-HHMMSS` 形态（具体值随机器时区）。
        let label = super::timestamp_label(1_794_314_096_000);
        assert_eq!(label.len(), 15, "{label}");
        assert_eq!(&label[8..9], "-", "{label}");
    }

    #[test]
    fn unique_timestamp_label_avoids_existing_export_directories() {
        use std::collections::HashSet;

        let base = super::timestamp_label(0);
        let mut taken: HashSet<String> = HashSet::new();
        assert_eq!(
            super::unique_timestamp_label(0, |candidate| taken.contains(candidate)),
            base,
            "没有冲突时保持基础名"
        );
        taken.insert(base.clone());
        assert_eq!(
            super::unique_timestamp_label(0, |candidate| taken.contains(candidate)),
            format!("{base}-2")
        );
        taken.insert(format!("{base}-2"));
        assert_eq!(
            super::unique_timestamp_label(0, |candidate| taken.contains(candidate)),
            format!("{base}-3")
        );
    }

    #[test]
    fn trailing_newline_is_added_only_when_missing() {
        assert_eq!(ensure_trailing_newline("abc"), "abc\n");
        assert_eq!(ensure_trailing_newline("abc\n"), "abc\n");
        assert_eq!(ensure_trailing_newline(""), "");
    }

    // ---- `.base` 配置文档导出（ADR 0027 §3.2 / M5 互操作）----

    #[test]
    fn base_document_exports_raw_yaml_with_base_extension() {
        use super::plan_export;
        use std::collections::HashMap;

        // 故意**不带**尾换行：`.base` 按逐字节原样导出，不补 Markdown 的尾换行。
        let yaml = "filters:\n  and:\n    - file.inFolder(\"项目\")\n# 中文注释：原样保留\nviews:\n  - type: table";
        let tree = vec![note_entry("n1", "Board.base", None)];
        let mut bodies = HashMap::new();
        bodies.insert("n1".to_owned(), yaml.to_owned());

        let planned = plan_export(&tree, &bodies);
        let item = planned[0].as_ref().expect("规划不应失败");
        assert_eq!(relative(item), "Board.base", "不能导出成 Board.base.md");
        assert_eq!(
            item.text.as_bytes(),
            yaml.as_bytes(),
            "正文必须逐字节等于源文"
        );
    }

    #[test]
    fn base_and_markdown_with_same_stem_do_not_overwrite() {
        use super::plan_export;
        use std::collections::HashMap;

        let tree = vec![
            note_entry("n1", "Board.base", None),
            note_entry("n2", "Board", None),
            // 标题叫 `X.base.md` 的是**普通笔记**（`doc_kind` 只认结尾 `.base`）；
            // 普通笔记一律追加 `.md`（标题自带 `.md` 时就是 `.md.md`，与既有行为一致）。
            note_entry("n3", "Board.base.md", None),
        ];
        let mut bodies = HashMap::new();
        bodies.insert("n1".to_owned(), "views: []".to_owned());
        bodies.insert("n2".to_owned(), "普通正文".to_owned());
        bodies.insert("n3".to_owned(), "带 .base.md 标题的普通笔记".to_owned());

        let planned = plan_export(&tree, &bodies);
        let items: Vec<&super::ExportItem> = planned
            .iter()
            .map(|planned| planned.as_ref().expect("规划不应失败"))
            .collect();
        let paths: Vec<String> = items.iter().map(|item| relative(item)).collect();
        assert_eq!(paths, vec!["Board.base", "Board.md", "Board.base.md.md"]);
        assert_eq!(items[0].text, "views: []", "`.base` 不加尾换行");
        assert_eq!(items[1].text, "普通正文\n", "普通笔记仍补尾换行");
        assert_eq!(items[2].text, "带 .base.md 标题的普通笔记\n");
    }

    #[test]
    fn duplicate_base_titles_get_suffix_before_extension() {
        use super::plan_export;
        use std::collections::HashMap;

        let tree = vec![
            folder_entry("f1", "子目录", None),
            note_entry("n1", "Board.base", None),
            note_entry("n2", "Board.base", None),
            // 大小写不同也算重名（Windows 上 `Board.base` 与 `board.base` 是同一个文件）。
            note_entry("n3", "board.base", None),
            // 不同目录是独立命名空间，不加后缀。
            note_entry("n4", "Board.base", Some("f1")),
        ];
        let mut bodies = HashMap::new();
        for (node_id, text) in [("n1", "a"), ("n2", "b"), ("n3", "c"), ("n4", "d")] {
            bodies.insert(node_id.to_owned(), text.to_owned());
        }

        let paths: Vec<String> = plan_export(&tree, &bodies)
            .iter()
            .map(|planned| relative(planned.as_ref().expect("规划不应失败")))
            .collect();
        assert_eq!(
            paths,
            vec![
                "Board.base",
                "Board (2).base",
                "board (3).base",
                "子目录/Board.base",
            ],
            "` (2)` 必须加在扩展名之前，且大小写不敏感"
        );
    }

    #[test]
    fn plain_notes_still_export_as_md_case_sensitively() {
        use super::plan_export;
        use std::collections::HashMap;

        let tree = vec![
            note_entry("n1", "普通笔记", None),
            note_entry("n2", "Books.base", None),
            // `doc_kind` 大小写敏感：`.BASE` 不算 Base 文档。
            note_entry("n3", "Books.BASE", None),
        ];
        let mut bodies = HashMap::new();
        bodies.insert("n1".to_owned(), "普通笔记的正文".to_owned());
        bodies.insert("n2".to_owned(), "views: []".to_owned());
        bodies.insert("n3".to_owned(), "大写 BASE 的普通笔记".to_owned());

        let planned = plan_export(&tree, &bodies);
        let items: Vec<&super::ExportItem> = planned
            .iter()
            .map(|planned| planned.as_ref().expect("规划不应失败"))
            .collect();
        let paths: Vec<String> = items.iter().map(|item| relative(item)).collect();
        assert_eq!(paths, vec!["普通笔记.md", "Books.base", "Books.BASE.md"]);
        assert_eq!(items[0].text, "普通笔记的正文\n");
        assert_eq!(items[2].text, "大写 BASE 的普通笔记\n");
    }

    #[test]
    fn markdown_and_base_registrations_are_separate_namespaces() {
        // 同一主名可以各有一个：`Board.md` 与 `Board.base` 是不同文件，不能互相挤占。
        let mut registry = NameRegistry::default();
        assert_eq!(registry.insert_markdown("Board"), "Board");
        assert_eq!(registry.insert_base("Board"), "Board");
        // 顺序反过来也一样。
        let mut reversed = NameRegistry::default();
        assert_eq!(reversed.insert_base("Board"), "Board");
        assert_eq!(reversed.insert_markdown("Board"), "Board");
        // 同扩展名仍然去重，且后缀在扩展名之前。
        assert_eq!(registry.insert_base("Board"), "Board (2)");
        // 目录与文件共享命名空间：目录 `Board.base` 会占住这个名字。
        let mut mixed = NameRegistry::default();
        assert_eq!(mixed.insert("Board.base"), "Board.base");
        assert_eq!(mixed.insert_base("Board"), "Board (2)");
    }

    /// 真实 vault 端到端：`.base` 按 `<标题>.base` 落盘、正文逐字节原样，且与同主名的
    /// `.md` 互不覆盖（走 [`export_vault`] 的真实写盘路径）。
    #[test]
    fn export_vault_writes_base_documents_verbatim() {
        use super::export_vault;
        use std::fs;

        use menghunote_storage::{append_updates, load_body_doc, StructureWriter, UpdateRecord};

        let root = target_tmp().join(format!("export-base-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("建临时目录失败");
        let dev =
            crate::dev_vault::open_vault_at_with_peer_opts(&root.join("vault.sqlite3"), 1, false)
                .expect("打开空 vault 失败");

        // 真实结构 op：两篇同名 `.base` + 一篇同主名普通笔记。
        let yaml_first = "filters:\n  and:\n    - file.inFolder(\"项目\")\n# 中文注释：原样保留\nviews:\n  - type: table";
        let yaml_second = "views:\n  - type: cards";
        let markdown = "# 普通笔记";
        let mut writer = StructureWriter::open(&dev.vault, 1).expect("打开结构写入口失败");
        let first = writer
            .doc()
            .create_note("Board.base", 1)
            .expect("建 .base 失败");
        let second = writer
            .doc()
            .create_note("Board.base", 2)
            .expect("建 .base 失败");
        let note = writer
            .doc()
            .create_note("Board", 3)
            .expect("建普通笔记失败");
        writer.commit("export-base-test").expect("提交结构失败");

        for (doc_id, text) in [
            (&first.body_doc_id, yaml_first),
            (&second.body_doc_id, yaml_second),
            (&note.body_doc_id, markdown),
        ] {
            let (doc, head) = load_body_doc(&dev.vault, doc_id, 1, None).expect("加载正文失败");
            doc.insert_scalars(0, text).expect("写正文失败");
            let base = head.version_vector().expect("解码 head_vv 失败");
            let update = doc.pending_update(&base).expect("导出正文增量失败");
            append_updates(
                &dev.vault,
                doc_id,
                head.head_seq,
                &[UpdateRecord::new("export-base-test", update)],
            )
            .expect("A 事务写入正文失败");
        }

        let out = root.join("export");
        let report = export_vault(&dev.vault, &out).expect("导出失败");
        assert_eq!(report.succeeded, 3, "失败：{:?}", report.failures);
        assert!(
            report.failures.is_empty(),
            "不应有失败：{:?}",
            report.failures
        );

        // 文件名：`.base` 不再追加 `.md`；重名 ` (2)` 在扩展名之前；正文逐字节原样。
        assert_eq!(
            fs::read(out.join("Board.base"))
                .expect("读 Board.base 失败")
                .as_slice(),
            yaml_first.as_bytes(),
            "`.base` 正文必须逐字节等于源文"
        );
        assert_eq!(
            fs::read(out.join("Board (2).base"))
                .expect("读 Board (2).base 失败")
                .as_slice(),
            yaml_second.as_bytes()
        );
        // 同主名的普通笔记仍是 `.md`，且补尾换行。
        assert_eq!(
            fs::read_to_string(out.join("Board.md")).expect("读 Board.md 失败"),
            format!("{markdown}\n")
        );
        // 导出根下只有这三项（没有 `Board.base.md`）。
        let mut names: Vec<String> = fs::read_dir(&out)
            .expect("读导出目录失败")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec!["Board (2).base", "Board.base", "Board.md"]);
    }
}
