//! 外部 `.base` 文件导入（ADR 0027 M5 互操作）。
//!
//! ## 职责
//!
//! 把磁盘上的 `.base`（YAML 配置笔记）读成 vault 里的 `.base` 笔记：
//!
//! - [`decode_base_import`]：**纯函数**——文件名校验（必须 `.base`，大小写敏感，与
//!   [`menghunote_markdown::doc_kind`] 同一口径）+ UTF-8 校验 + YAML 结构校验
//!   （[`parse_base_config`] 只读复用，不重复实现解析）+ 标题规范化；不碰磁盘/vault；
//! - `AppShell::import_base_file`（`shell.rs`）：读文件 → 建结构节点 → 正文逐字节落库
//!   → 打开笔记；同名**不覆盖**（` 2`/` 3` 后缀加在 `.base` 之前）。
//!
//! ## 为什么标题取文件 stem
//!
//! `.base` 文档的正文就是 YAML 配置，没有单独的标题字段；文件 stem 是唯一可靠的标题
//! 来源。导入后标题 = `<stem>.base`，与导出（[`crate::export`] 的 `.base` 分支）严格
//! 对称，所以「导入 → 导出」可以逐字节往返。
//!
//! ## 字节保真
//!
//! 正文**逐字节**保留：只校验、不改写（不做换行归一、不补尾换行、不重排 YAML）。校验
//! 通过后写进 BodyDoc 的字符串就是解码出的原文，导出再按 `BodyDoc::text()` 原样落盘。
//! 因此本模块的任何「规范化」只作用在**标题**上，绝不触碰正文。
//!
//! ## 依赖方向
//!
//! `shell.rs` → `bases::import` → `menghunote-bases-query` + [`crate::export`] +
//! `menghunote-markdown` + `std`。不含 GPUI 类型，可在无窗口环境单测。
//!
//! ## 错误类型为什么手写 `Display`
//!
//! `app` crate 没有直接依赖 `thiserror`（AGENTS.md §4：库层 thiserror / 应用层 anyhow），
//! 与 `bases::view_manage`、`bases::summaries_ui` 保持一致，这里手写 [`fmt::Display`] +
//! [`std::error::Error`]，宿主可 `?` 到 `anyhow`。

use std::fmt;

use menghunote_bases_query::{parse_base_config, ByteSpan, ConfigWarning};
use menghunote_markdown::doc_kind;

use crate::export::{sanitize_name, BASE_EXTENSION};

/// 一次**解码成功**的导入结果（尚未写入 vault，无副作用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBase {
    /// 规范化后的标题主干（已按 [`sanitize_name`] 清洗，不含 `.base`）。
    pub stem: String,
    /// 目标笔记标题（`<stem>.base`；落库前还要经 `unique_base_title` 去重）。
    pub title: String,
    /// 正文（逐字节原样；已通过 UTF-8 与 YAML 校验）。
    pub source: String,
    /// 解析产生的配置警告（U-07 / U-08 等；不阻断导入）。
    pub warnings: Vec<ConfigWarning>,
}

/// `.base` 文件解码/校验错误。
///
/// 全部在**写 vault 之前**返回：任一错误都不创建笔记（`AppShell::import_base_file`
/// 先解码、后建结构节点）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    /// 文件名不是 `.base` 结尾（大小写敏感，与 [`doc_kind`] 同口径）。
    NotBaseFile {
        /// 原始文件名（仅用于提示）。
        file_name: String,
    },
    /// 去掉 `.base` 后没有可用标题（空串或纯空白）。
    EmptyStem {
        /// 原始文件名（仅用于提示）。
        file_name: String,
    },
    /// 文件不是合法 UTF-8（`.base` 正文必须是 UTF-8 文本）。
    InvalidUtf8 {
        /// 第一个非法字节的下标（`std::str::Utf8Error::valid_up_to`）。
        valid_up_to: usize,
    },
    /// YAML 配置非法（[`parse_base_config`] 拒绝：语法错误 / 顶层不是 mapping /
    /// 字段类型不符 / U-07 顶层裸列表等）。
    InvalidConfig {
        /// 解析器给出的可读说明。
        message: String,
        /// 出错字节区间（YAML 语法错误可能没有）。
        span: Option<ByteSpan>,
    },
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotBaseFile { file_name } => write!(
                formatter,
                "「{file_name}」不是 .base 文件（只支持 .base 扩展名，大小写敏感）"
            ),
            Self::EmptyStem { file_name } => {
                write!(formatter, "「{file_name}」去掉 .base 后没有标题")
            }
            Self::InvalidUtf8 { valid_up_to } => write!(
                formatter,
                "文件不是合法 UTF-8（第 {valid_up_to} 字节处出错）"
            ),
            Self::InvalidConfig {
                message,
                span: Some(span),
            } => write!(
                formatter,
                "YAML 配置非法（字节 {}..{}）：{message}",
                span.start, span.end
            ),
            Self::InvalidConfig {
                message,
                span: None,
            } => write!(formatter, "YAML 配置非法：{message}"),
        }
    }
}

impl std::error::Error for ImportError {}

/// 文件名是否指向 `.base` 文档（大小写敏感；唯一口径是 [`doc_kind`]）。
///
/// 拖放入口用它**静默忽略**其它扩展名（图片附件走编辑器自己的拖放路径）。
#[must_use]
pub fn is_base_file_name(file_name: &str) -> bool {
    doc_kind(file_name).is_base()
}

/// 从**文件名**（含 `.base` 扩展名）与原始字节解码一次导入。
///
/// 校验顺序：扩展名 → stem 非空 → UTF-8 → YAML 结构；任何一步失败都不产生副作用
/// （调用方在成功前不得建笔记）。
///
/// # Errors
/// 见 [`ImportError`]：非 `.base` / 空 stem / 非法 UTF-8 / 非法 YAML。
pub fn decode_base_import(file_name: &str, bytes: &[u8]) -> Result<ImportedBase, ImportError> {
    let Some(stem) = file_name.strip_suffix(BASE_EXTENSION) else {
        return Err(ImportError::NotBaseFile {
            file_name: file_name.to_owned(),
        });
    };
    if stem.trim().is_empty() {
        return Err(ImportError::EmptyStem {
            file_name: file_name.to_owned(),
        });
    }
    // 非法字符 / 尾部空格与点 → 与导出同一套清洗规则（`Board: x.base` 这类文件名在
    // Windows 上本来就落不了盘，但拖进来的 POSIX 路径可能是这种；清洗后才是合法标题）。
    let stem = sanitize_name(stem);
    let source = std::str::from_utf8(bytes).map_err(|error| ImportError::InvalidUtf8 {
        valid_up_to: error.valid_up_to(),
    })?;
    // 只读校验：解析成功才允许建笔记；空文件等价于空配置（Obsidian 允许空 `.base`）。
    let parsed = parse_base_config(source).map_err(|error| ImportError::InvalidConfig {
        message: error.message,
        span: error.span,
    })?;
    Ok(ImportedBase {
        title: format!("{stem}{BASE_EXTENSION}"),
        stem,
        source: source.to_owned(),
        warnings: parsed.warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::{decode_base_import, is_base_file_name, ImportError};

    /// 合法 `.base`：带中文注释、引号、无尾换行（字节保真的关键用例）。
    const VALID: &str = "filters:\n  and:\n    - file.inFolder(\"项目\")\n# 中文注释：原样保留\nviews:\n  - type: table\n    name: 数据库";

    #[test]
    fn decodes_valid_base_file_verbatim() {
        let imported = decode_base_import("Board.base", VALID.as_bytes()).expect("应解码成功");
        assert_eq!(imported.stem, "Board");
        assert_eq!(imported.title, "Board.base");
        assert_eq!(
            imported.source.as_bytes(),
            VALID.as_bytes(),
            "正文必须逐字节等于源文（无尾换行也不能补）"
        );
        assert!(imported.warnings.is_empty());
    }

    #[test]
    fn keeps_crlf_and_unicode_bytes_exactly() {
        let source = "views:\r\n  - type: cards\r\n# emoji 😀\r\n";
        let imported = decode_base_import("卡片.base", source.as_bytes()).expect("应解码成功");
        assert_eq!(imported.title, "卡片.base");
        assert_eq!(imported.source.as_bytes(), source.as_bytes());
    }

    #[test]
    fn rejects_non_base_extension_case_sensitively() {
        for name in ["Board.md", "Board.BASE", "Board.base.md", "Boardbase", ""] {
            assert_eq!(
                decode_base_import(name, VALID.as_bytes()),
                Err(ImportError::NotBaseFile {
                    file_name: name.to_owned()
                }),
                "「{name}」不应被当成 .base"
            );
        }
        assert!(is_base_file_name("Board.base"));
        assert!(
            !is_base_file_name("Board.BASE"),
            "大小写敏感与 doc_kind 一致"
        );
        assert!(!is_base_file_name("Board.base.md"));
    }

    #[test]
    fn rejects_empty_stem_after_stripping_extension() {
        for name in [".base", " .base", "\u{3000}.base"] {
            assert_eq!(
                decode_base_import(name, VALID.as_bytes()),
                Err(ImportError::EmptyStem {
                    file_name: name.to_owned()
                }),
                "「{name}」没有可用标题"
            );
        }
    }

    #[test]
    fn rejects_invalid_utf8_with_byte_offset() {
        assert_eq!(
            decode_base_import("Bad.base", b"\xff\xfe"),
            Err(ImportError::InvalidUtf8 { valid_up_to: 0 })
        );
        assert_eq!(
            decode_base_import("Bad.base", b"views: \xff"),
            Err(ImportError::InvalidUtf8 { valid_up_to: 7 })
        );
    }

    #[test]
    fn rejects_invalid_yaml_before_any_vault_write() {
        let error =
            decode_base_import("Broken.base", b"views: [\n").expect_err("未闭合列表必须被拒");
        match error {
            ImportError::InvalidConfig { message, .. } => {
                assert!(!message.is_empty(), "错误消息不能为空");
            }
            other => panic!("应为 InvalidConfig，实际 {other:?}"),
        }
        // 顶层不是 mapping（`.base` 只能是 object）。
        assert!(matches!(
            decode_base_import("List.base", b"- a\n- b\n"),
            Err(ImportError::InvalidConfig { .. })
        ));
    }

    #[test]
    fn blank_config_is_a_valid_empty_base() {
        let empty = decode_base_import(".base", b"").expect_err("空 stem 仍要拒绝");
        assert!(matches!(empty, ImportError::EmptyStem { .. }));
        let imported = decode_base_import("Empty.base", b"").expect("空配置合法");
        assert_eq!(imported.source, "");
        assert_eq!(imported.title, "Empty.base");
        let whitespace = decode_base_import("Blank.base", b"   \n").expect("纯空白也是空配置");
        assert_eq!(whitespace.source, "   \n", "不改写正文");
    }

    #[test]
    fn sanitizes_illegal_and_trailing_characters_in_stem() {
        let imported = decode_base_import("a<b>:c.base", b"").expect("清洗后合法");
        assert_eq!(imported.stem, "a_b__c");
        assert_eq!(imported.title, "a_b__c.base");
        // 尾部空格 / 点由 sanitize_name 去掉（Windows 会静默丢弃这类文件名）。
        let trailing = decode_base_import("Board. .base", b"").expect("清洗后合法");
        assert_eq!(trailing.stem, "Board");
    }

    #[test]
    fn all_dots_stem_falls_back_to_untitled() {
        // `..base` 去掉 `.base` 只剩 `.`：sanitize_name 的兜底是「未命名」。
        let imported = decode_base_import("..base", b"").expect("兜底标题仍可导入");
        assert_eq!(imported.title, "未命名.base");
    }

    #[test]
    fn reports_config_warnings_without_rejecting() {
        // U-08：`and`/`or`/`not` 并存 → 宽松处理 + 警告（config 层语义）。
        let source =
            "filters:\n  and:\n    - file.name == \"a\"\n  or:\n    - file.name == \"b\"\n";
        let imported = decode_base_import("Warn.base", source.as_bytes()).expect("警告不阻断导入");
        assert!(!imported.warnings.is_empty(), "并存形态应产生配置警告");
        assert_eq!(imported.source, source);
    }
}
