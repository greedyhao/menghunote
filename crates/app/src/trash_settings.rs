//! 回收站保留策略（本机 `trash.json`）+ 设置页「回收站」分区。
//!
//! 默认 7 天；可选 15/30 天或永不删除。策略只影响**已经删除**的笔记：
//! 打开回收站或应用启动时，超过保留时间的行会被彻底清理（结构节点 + 本地投影）。
//! 不写正文、不参与同步；`MENGHUNOTE_TRASH_SETTINGS_PATH` 可覆盖路径（测试/便携）。
//!
//! ## selector
//!
//! | selector | 含义 |
//! | --- | --- |
//! | `settings-trash` | 设置分区根 |
//! | `settings-trash-retention-7/15/30/never` | 四个保留策略按钮 |
//! | `settings-trash-current` | 当前策略文本 |

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use gpui::StatefulInteractiveElement as _;
use gpui::{
    div, px, App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _,
};

use crate::editor::theme;
use crate::templates;
use crate::ui_text;

/// 偏好文件版本。
pub const VERSION: u32 = 1;
/// 文件名（平台配置目录下）。
pub const FILE_NAME: &str = "trash.json";
/// 路径覆盖环境变量。
pub const PATH_ENV: &str = "MENGHUNOTE_TRASH_SETTINGS_PATH";
/// 默认保留天数。
pub const DEFAULT_DAYS: u32 = 7;
/// 一天毫秒数。
const DAY_MS: i64 = 86_400_000;

/// 回收站保留策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetentionChoice {
    /// 保留 7 天。
    Days7,
    /// 保留 15 天。
    Days15,
    /// 保留 30 天。
    Days30,
    /// 永不自动删除。
    Never,
}

impl RetentionChoice {
    /// 全部可选策略（设置页按钮顺序）。
    pub const ALL: [Self; 4] = [Self::Days7, Self::Days15, Self::Days30, Self::Never];

    /// 保留天数；`None` = 永不删除。
    #[must_use]
    pub const fn days(self) -> Option<u32> {
        match self {
            Self::Days7 => Some(7),
            Self::Days15 => Some(15),
            Self::Days30 => Some(30),
            Self::Never => None,
        }
    }

    /// 从保存值解析；未知/非法回退默认 7 天。
    #[must_use]
    pub const fn from_days(days: Option<u32>) -> Self {
        match days {
            Some(15) => Self::Days15,
            Some(30) => Self::Days30,
            Some(7) | None => Self::Days7,
            Some(_) => Self::Days7,
        }
    }

    /// 设置按钮文案。
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Days7 => ui_text::settings_trash_7d(),
            Self::Days15 => ui_text::settings_trash_15d(),
            Self::Days30 => ui_text::settings_trash_30d(),
            Self::Never => ui_text::settings_trash_never(),
        }
    }

    /// 持久化值：`Some(days)` / `None` = never。
    #[must_use]
    pub const fn persisted_days(self) -> Option<u32> {
        match self {
            Self::Never => None,
            other => other.days(),
        }
    }

    /// 是否已经超过保留时间（`updated_at` 毫秒，本地时钟）。
    #[must_use]
    pub fn expired(self, updated_at_ms: i64, now_ms: i64) -> bool {
        let Some(days) = self.days() else {
            return false;
        };
        let age = now_ms.saturating_sub(updated_at_ms);
        age > i64::from(days) * DAY_MS
    }
}

/// 当前设置（只含一个字段，便于以后扩展）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashPreferences {
    /// 保留策略。
    pub retention: RetentionChoice,
}

impl Default for TrashPreferences {
    fn default() -> Self {
        Self {
            retention: RetentionChoice::Days7,
        }
    }
}

impl TrashPreferences {
    /// 从 JSON 解析；损坏/未知版本/未知值回退默认。
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let Some(version) = templates::json_number_field(text, "version") else {
            return Self::default();
        };
        if version != VERSION {
            return Self::default();
        }
        // `retention_days: null` = 永不删除；数字只接受 7/15/30。
        let retention = if text.contains("\"retention_days\"") && text.contains("null") {
            RetentionChoice::Never
        } else {
            match templates::json_number_field(text, "retention_days") {
                Some(7) => RetentionChoice::Days7,
                Some(15) => RetentionChoice::Days15,
                Some(30) => RetentionChoice::Days30,
                _ => RetentionChoice::Days7,
            }
        };
        Self { retention }
    }

    /// 序列化为 JSON。
    #[must_use]
    pub fn to_json(&self) -> String {
        let days = match self.retention.persisted_days() {
            Some(days) => days.to_string(),
            None => "null".to_owned(),
        };
        format!("{{\n  \"version\": {VERSION},\n  \"retention_days\": {days}\n}}\n")
    }
}

/// 平台配置目录下的偏好路径。
#[must_use]
pub fn settings_path() -> Option<PathBuf> {
    templates::config_path(PATH_ENV, FILE_NAME)
}

/// 读取偏好；缺失/损坏回退默认。
#[must_use]
pub fn load_preferences(path: &Path) -> TrashPreferences {
    let Ok(text) = std::fs::read_to_string(path) else {
        return TrashPreferences::default();
    };
    TrashPreferences::parse(&text)
}

/// 原子写盘。
pub fn save_preferences(path: &Path, prefs: &TrashPreferences) -> io::Result<()> {
    templates::atomic_write(path, &prefs.to_json())
}

static STATE: RwLock<Option<TrashPreferences>> = RwLock::new(None);
static STORE_PATH: RwLock<Option<PathBuf>> = RwLock::new(None);

fn read_state() -> RwLockReadGuard<'static, Option<TrashPreferences>> {
    STATE.read().unwrap_or_else(|error| error.into_inner())
}

fn write_state() -> RwLockWriteGuard<'static, Option<TrashPreferences>> {
    STATE.write().unwrap_or_else(|error| error.into_inner())
}

fn read_path() -> RwLockReadGuard<'static, Option<PathBuf>> {
    STORE_PATH.read().unwrap_or_else(|error| error.into_inner())
}

fn write_path() -> RwLockWriteGuard<'static, Option<PathBuf>> {
    STORE_PATH
        .write()
        .unwrap_or_else(|error| error.into_inner())
}

/// 当前偏好（首次调用懒加载）。
#[must_use]
pub fn preferences() -> TrashPreferences {
    if let Some(prefs) = read_state().clone() {
        return prefs;
    }
    let (loaded, path) = match settings_path() {
        Some(path) => (load_preferences(&path), Some(path)),
        None => (TrashPreferences::default(), None),
    };
    *write_state() = Some(loaded.clone());
    *write_path() = path;
    loaded
}

/// 当前保留策略。
#[must_use]
pub fn retention() -> RetentionChoice {
    preferences().retention
}

/// 设置保留策略并写盘；`true` = 真的变了。
pub fn set_retention(choice: RetentionChoice) -> bool {
    let next = TrashPreferences { retention: choice };
    let changed = preferences() != next;
    *write_state() = Some(next.clone());
    if let Some(path) = read_path().clone() {
        if let Err(error) = save_preferences(&path, &next) {
            eprintln!("[menghunote] 保存回收站设置失败：{error}");
        }
    }
    changed
}

/// 回收站设置分区（AppRoot / AppShell 设置页共用）。
#[must_use]
pub fn trash_settings_section() -> impl IntoElement {
    let current = retention();
    let mut buttons = div().flex().flex_row().flex_wrap().gap_2();
    for choice in RetentionChoice::ALL {
        buttons = buttons.child(choice_button(choice, current));
    }
    div()
        .id("settings-trash")
        .debug_selector(|| "settings-trash".to_string())
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(14.0))
                .text_color(theme::text_color())
                .child(SharedString::from(ui_text::settings_trash_title())),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme::text_color())
                .child(SharedString::from(ui_text::settings_trash_retention())),
        )
        .child(buttons)
        .child(
            div()
                .debug_selector(|| "settings-trash-current".to_string())
                .text_size(px(11.0))
                .text_color(theme::status_bar_text())
                .child(SharedString::from(ui_text::settings_trash_current(
                    &current.label(),
                ))),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme::status_bar_text())
                .child(SharedString::from(ui_text::settings_trash_hint())),
        )
}

fn choice_button(choice: RetentionChoice, current: RetentionChoice) -> impl IntoElement {
    let selector = match choice {
        RetentionChoice::Days7 => "settings-trash-retention-7",
        RetentionChoice::Days15 => "settings-trash-retention-15",
        RetentionChoice::Days30 => "settings-trash-retention-30",
        RetentionChoice::Never => "settings-trash-retention-never",
    };
    let active = choice == current;
    let (background, text, border) = if active {
        (
            theme::search_toggle_active(),
            theme::search_toggle_active_text(),
            theme::search_toggle_active(),
        )
    } else {
        (theme::menu_bg(), theme::text_color(), theme::input_border())
    };
    div()
        .id(selector)
        .debug_selector(move || selector.to_string())
        .px_3()
        .py_1()
        .rounded_sm()
        .border_1()
        .border_color(border)
        .bg(background)
        .text_size(px(12.0))
        .text_color(text)
        .cursor_pointer()
        .hover(move |style| {
            if active {
                style.bg(background)
            } else {
                style.bg(theme::sidebar_selected_bg())
            }
        })
        .child(SharedString::from(choice.label()))
        .on_click(move |_event, _window, cx: &mut App| {
            if set_retention(choice) {
                cx.refresh_windows();
            }
        })
}

#[cfg(test)]
mod tests {
    use super::{RetentionChoice, TrashPreferences, DEFAULT_DAYS};

    #[test]
    fn defaults_to_seven_days_and_round_trips() {
        assert_eq!(
            TrashPreferences::default().retention.days(),
            Some(DEFAULT_DAYS)
        );
        for choice in RetentionChoice::ALL {
            let prefs = TrashPreferences { retention: choice };
            assert_eq!(TrashPreferences::parse(&prefs.to_json()), prefs);
        }
        assert_eq!(
            TrashPreferences::parse("{\"version\":1,\"retention_days\":null}").retention,
            RetentionChoice::Never
        );
        assert_eq!(
            TrashPreferences::parse("{\"version\":1,\"retention_days\":99}").retention,
            RetentionChoice::Days7
        );
        assert_eq!(
            TrashPreferences::parse("not json").retention,
            RetentionChoice::Days7
        );
    }

    #[test]
    fn expiration_uses_days_and_never_does_not_expire() {
        let now = 10 * 86_400_000;
        assert!(RetentionChoice::Days7.expired(0, now));
        assert!(!RetentionChoice::Days15.expired(0, now));
        assert!(!RetentionChoice::Days30.expired(0, now));
        assert!(!RetentionChoice::Never.expired(0, now));
        assert!(!RetentionChoice::Days7.expired(now, now));
    }
}
