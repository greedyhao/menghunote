//! 「全部附件」窗口的纯状态（本机 `assets` 表 + 引用计数）。
//!
//! 只做投影/文案，不读库、不 spawn、不碰 GPUI；真正的只读查询在
//! `menghunote_storage::list_asset_usage`。窗口按「已引用 → 未引用 → 仅占位」
//! 排序，方便先看正常附件、再看可清理候选。

use std::sync::Arc;

use menghunote_storage::AssetUsage;

use crate::dev_sync::vault_size::format_bytes;
use crate::editor::object_image::DecodedImage;

/// 全部附件窗口的状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttachmentListState {
    /// 全部资产（已按展示顺序排序）。
    pub entries: Vec<AssetUsage>,
    /// 后台读取中。
    pub loading: bool,
    /// 读取失败原因（错误原文，不翻译）。
    pub error: Option<String>,
}

impl AttachmentListState {
    /// 打开窗口时先显示加载态。
    #[must_use]
    pub fn loading() -> Self {
        Self {
            entries: Vec::new(),
            loading: true,
            error: None,
        }
    }

    /// 读取完成：按「已引用 → 未引用 → 仅占位」稳定排序。
    #[must_use]
    pub fn loaded(entries: Vec<AssetUsage>) -> Self {
        let mut entries = entries;
        entries.sort_by_key(|usage| {
            (
                usage.ref_count == 0,
                !usage.asset.has_data,
                usage.asset.asset_hash,
            )
        });
        Self {
            entries,
            loading: false,
            error: None,
        }
    }

    /// 读取失败。
    #[must_use]
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            entries: Vec::new(),
            loading: false,
            error: Some(error.into()),
        }
    }

    /// 是否为空列表（加载/失败不算空态）。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.loading && self.error.is_none() && self.entries.is_empty()
    }

    /// 已引用且有本地字节的资产数（与未引用/仅占位互斥）。
    #[must_use]
    pub fn referenced_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|usage| usage.asset.has_data && usage.ref_count > 0)
            .count()
    }

    /// 未引用且有本地字节的资产数。
    #[must_use]
    pub fn unreferenced_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|usage| usage.ref_count == 0 && usage.asset.has_data)
            .count()
    }

    /// 仅占位（没有本地字节）的资产数。
    #[must_use]
    pub fn missing_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|usage| !usage.asset.has_data)
            .count()
    }

    /// 有本地字节的资产总字节数。
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.entries
            .iter()
            .filter(|usage| usage.asset.has_data)
            .filter_map(|usage| usage.asset.byte_len)
            .filter_map(|bytes| u64::try_from(bytes).ok())
            .sum()
    }

    /// 摘要行；加载/失败/空态优先。
    #[must_use]
    pub fn summary_line(&self) -> String {
        if self.loading {
            return crate::ui_text::settings_attachment_list_loading();
        }
        if let Some(error) = &self.error {
            return crate::ui_text::settings_attachment_list_error(error);
        }
        if self.entries.is_empty() {
            return crate::ui_text::settings_attachment_list_empty();
        }
        crate::ui_text::settings_attachment_list_summary(
            self.entries.len(),
            &format_bytes(self.total_bytes()),
            self.referenced_count(),
            self.unreferenced_count(),
            self.missing_count(),
        )
    }
}

/// 没有原文件名时的展示名：`附件-<hash8>.<ext>`。
#[must_use]
pub fn display_name(usage: &AssetUsage) -> String {
    if let Some(label) = usage.labels.first() {
        let label = label.strip_prefix("附件：").unwrap_or(label).trim();
        if !label.is_empty() {
            return label.to_owned();
        }
    }
    let hash = short_hash(&usage.asset.asset_hash);
    let name = crate::ui_text::settings_attachment_list_name(&hash);
    match media_extension(usage.asset.media_type.as_deref()) {
        Some(extension) => format!("{name}.{extension}"),
        None => name,
    }
}

/// 媒体类型的人类可读短标签（`image/png` → `PNG`）。
#[must_use]
pub fn media_label(media_type: Option<&str>) -> String {
    let Some(media_type) = media_type else {
        return crate::ui_text::settings_attachment_list_unknown();
    };
    if media_type == "image/svg+xml" {
        return "SVG".to_owned();
    }
    let subtype = media_type.rsplit('/').next().unwrap_or(media_type);
    let subtype = subtype.split(';').next().unwrap_or(subtype);
    if subtype.is_empty() {
        return crate::ui_text::settings_attachment_list_unknown();
    }
    subtype.to_ascii_uppercase()
}

/// 一行状态：仅占位 / 已引用 / 未引用（已标记待清理）。
#[must_use]
pub fn status_line(usage: &AssetUsage) -> String {
    if !usage.asset.has_data {
        return crate::ui_text::settings_attachment_list_missing();
    }
    if usage.ref_count > 0 {
        return crate::ui_text::settings_attachment_list_referenced();
    }
    if usage.asset.orphan_since.is_some() {
        return crate::ui_text::settings_attachment_list_orphan();
    }
    crate::ui_text::settings_attachment_list_unreferenced()
}

/// 引用笔记标题行；没有引用时返回 `None`。
#[must_use]
pub fn notes_line(usage: &AssetUsage) -> Option<String> {
    if usage.note_titles.is_empty() {
        return None;
    }
    const SHOWN: usize = 3;
    let shown = usage
        .note_titles
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join("、");
    let mut line = crate::ui_text::settings_attachment_list_notes(&shown);
    if usage.note_titles.len() > SHOWN {
        line.push_str(&crate::ui_text::settings_attachment_list_more(
            usage.note_titles.len() - SHOWN,
        ));
    }
    Some(line)
}

/// 引用次数文案；未引用返回 `None`。
#[must_use]
pub fn refs_line(usage: &AssetUsage) -> Option<String> {
    (usage.ref_count > 0).then(|| crate::ui_text::settings_attachment_list_refs(usage.ref_count))
}

/// 行上的字节大小；仅占位（无本地字节）返回 `—`。
#[must_use]
pub fn size_label(usage: &AssetUsage) -> String {
    if !usage.asset.has_data {
        return "—".to_owned();
    }
    usage
        .asset
        .byte_len
        .and_then(|bytes| u64::try_from(bytes).ok())
        .map_or_else(|| "—".to_owned(), format_bytes)
}

/// 这一行能不能打开图片预览。
///
/// 只按**媒体类型**做粗筛：图片类型、未知类型（`application/octet-stream` / 无媒体
/// 类型，导入时扩展名缺失会落到这里，字节仍可能是图片）才可点；真正的格式判断由
/// 后台 `decode_image` 按字节完成（不信任扩展名、不执行 SVG）。
#[must_use]
pub fn can_preview(usage: &AssetUsage) -> bool {
    usage.asset.has_data
        && match usage.asset.media_type.as_deref() {
            None => true,
            Some(media) => media.starts_with("image/") || media == "application/octet-stream",
        }
}

/// 图片预览的解码状态。
#[derive(Debug, Clone)]
pub enum AttachmentPreviewStatus {
    /// 后台读取/解码中。
    Loading,
    /// 已解码首帧。
    Ready(Arc<DecodedImage>),
    /// 字节不是可解码的图片（SVG / PDF / 其它格式）。
    Unsupported,
    /// 读取/解码失败（错误原文不翻译）。
    Failed(String),
}

/// 「全部附件」窗口里的图片预览覆盖层状态。
#[derive(Debug, Clone)]
pub struct AttachmentPreviewState {
    /// 被预览资产的内容哈希。
    pub hash: [u8; 32],
    /// 展示名（与列表行一致）。
    pub name: String,
    /// 媒体类型短标签。
    pub media: String,
    /// 字节大小文案。
    pub size: String,
    /// 解码状态。
    pub status: AttachmentPreviewStatus,
}

impl AttachmentPreviewState {
    /// 打开预览时先显示加载态。
    #[must_use]
    pub fn loading(usage: &AssetUsage) -> Self {
        Self {
            hash: usage.asset.asset_hash,
            name: display_name(usage),
            media: media_label(usage.asset.media_type.as_deref()),
            size: size_label(usage),
            status: AttachmentPreviewStatus::Loading,
        }
    }

    /// 预览覆盖层的一行状态文案。
    #[must_use]
    pub fn status_line(&self) -> String {
        match &self.status {
            AttachmentPreviewStatus::Loading => {
                crate::ui_text::settings_attachment_preview_loading()
            }
            AttachmentPreviewStatus::Ready(decoded) => {
                format!("{}×{} · {}", decoded.width, decoded.height, self.size)
            }
            AttachmentPreviewStatus::Unsupported => {
                crate::ui_text::settings_attachment_preview_unsupported()
            }
            AttachmentPreviewStatus::Failed(error) => {
                crate::ui_text::settings_attachment_preview_failed(error)
            }
        }
    }

    /// 已解码的图片（`None` = 加载中/不支持/失败）。
    #[must_use]
    pub fn image(&self) -> Option<&Arc<DecodedImage>> {
        match &self.status {
            AttachmentPreviewStatus::Ready(decoded) => Some(decoded),
            _ => None,
        }
    }
}

fn short_hash(hash: &[u8; 32]) -> String {
    hash.iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn media_extension(media_type: Option<&str>) -> Option<&'static str> {
    match media_type? {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/svg+xml" => Some("svg"),
        "image/bmp" => Some("bmp"),
        "image/tiff" => Some("tiff"),
        "image/ico" => Some("ico"),
        "application/pdf" => Some("pdf"),
        "text/plain" => Some("txt"),
        "text/markdown" => Some("md"),
        "application/json" => Some("json"),
        "text/csv" => Some("csv"),
        "application/zip" => Some("zip"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use menghunote_storage::AssetMeta;

    fn usage(ref_count: u64, has_data: bool, orphan_since: Option<i64>) -> AssetUsage {
        AssetUsage {
            asset: AssetMeta {
                asset_hash: [0xab; 32],
                byte_len: has_data.then_some(2048),
                media_type: Some("image/png".to_owned()),
                has_data,
                orphan_since,
            },
            ref_count,
            note_titles: if ref_count > 0 {
                vec!["目标笔记".to_owned()]
            } else {
                Vec::new()
            },
            labels: Vec::new(),
        }
    }

    #[test]
    fn summary_counts_referenced_unreferenced_and_placeholders() {
        let state = AttachmentListState::loaded(vec![
            usage(2, true, None),
            usage(0, true, Some(0)),
            usage(0, false, None),
        ]);
        assert_eq!(state.referenced_count(), 1);
        assert_eq!(state.unreferenced_count(), 1);
        assert_eq!(state.missing_count(), 1);
        assert_eq!(state.total_bytes(), 4096);
        let summary = state.summary_line();
        assert!(summary.contains('3'), "{summary}");
        assert!(summary.contains("4.0 KiB"), "{summary}");
    }

    #[test]
    fn display_name_uses_short_hash_and_media_extension() {
        let usage = usage(1, true, None);
        assert_eq!(display_name(&usage), "附件-abababab.png");
        let mut labelled = usage.clone();
        labelled.labels = vec!["附件：报告.pdf".to_owned()];
        assert_eq!(display_name(&labelled), "报告.pdf");
        assert_eq!(media_label(Some("application/pdf")), "PDF");
        assert_eq!(media_label(None), "未知");
        assert_eq!(status_line(&usage), "已引用");
        assert_eq!(refs_line(&usage).as_deref(), Some("引用 1 处"));
        assert!(notes_line(&usage).unwrap().contains("目标笔记"));
    }

    #[test]
    fn empty_and_failed_states_are_explicit() {
        let empty = AttachmentListState::loaded(Vec::new());
        assert!(empty.is_empty());
        assert_eq!(empty.summary_line(), "还没有附件");
        let failed = AttachmentListState::failed("库忙");
        assert!(!failed.is_empty());
        assert!(failed.summary_line().contains("库忙"));
    }

    #[test]
    fn previewable_rows_are_images_and_unknown_binary_only() {
        let mut image = usage(0, true, None);
        assert!(can_preview(&image), "图片且有字节必须可预览");
        // 扩展名缺失 → octet-stream：字节仍可能是图片，允许尝试解码。
        image.asset.media_type = Some("application/octet-stream".to_owned());
        assert!(can_preview(&image));
        image.asset.media_type = None;
        assert!(can_preview(&image));
        image.asset.media_type = Some("application/pdf".to_owned());
        assert!(!can_preview(&image), "PDF 不进入图片预览");
        image.asset.media_type = Some("text/plain".to_owned());
        assert!(!can_preview(&image), "文本不进入图片预览");
        // 仅占位（没有本地字节）永远不预览。
        let mut placeholder = usage(0, false, None);
        placeholder.asset.media_type = Some("image/png".to_owned());
        assert!(!can_preview(&placeholder));
    }

    #[test]
    fn preview_state_starts_loading_and_reports_decode_outcomes() {
        let usage = usage(0, true, None);
        let mut preview = AttachmentPreviewState::loading(&usage);
        assert_eq!(preview.name, "附件-abababab.png");
        assert_eq!(preview.media, "PNG");
        assert_eq!(preview.size, "2.0 KiB");
        assert!(preview.image().is_none());
        assert!(preview.status_line().contains("解码"));

        preview.status = AttachmentPreviewStatus::Unsupported;
        assert!(preview.status_line().contains("PNG"));
        preview.status = AttachmentPreviewStatus::Failed("字节损坏".to_owned());
        assert!(preview.status_line().contains("字节损坏"));
    }
}
