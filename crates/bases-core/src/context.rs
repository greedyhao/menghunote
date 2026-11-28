//! 求值上下文类型（ADR 0027 §3.8：Clock / This / Rng / 注入 / 资源预算）。
//!
//! core 只定义类型与 trait，不碰系统时间/系统随机源/文件系统：
//! - [`Clock`] 由调用方实现，测试用 [`FixedClock`]；
//! - [`Rng`] 由 query 层用 seeded xorshift 实现（`fresh_rng` 入口在 query）；
//! - [`NoteLookup`] 由 query 层基于 M1 只读接口实现（core 不依赖 storage）；
//! - [`ThisRef`] 由调用方传 enum（M2 默认 `MainView`）。

use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset, NaiveDate};

use crate::value::{FileRef, LinkRef, Value};

/// `this` 的三种上下文（ADR §3.8 `[线上已核实]`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThisRef {
    /// 主视图：base 文件自身（M2 默认）。
    #[default]
    MainView,
    /// 嵌入：宿主文件。
    Embedded,
    /// 侧栏：活动文件。
    Sidebar,
}

/// 时钟 trait：求值器只用它取 now / today，不读系统时间。
pub trait Clock {
    /// 当前时刻。
    fn now(&self) -> DateTime<FixedOffset>;
    /// 当日（时间部分午夜）。
    fn today(&self) -> NaiveDate;
}

/// 固定时钟（测试与可复现 fixture 用）。
#[derive(Debug, Clone, PartialEq)]
pub struct FixedClock {
    /// 固定的 now。
    pub now: DateTime<FixedOffset>,
    /// 固定的 today。
    pub today: NaiveDate,
}

impl FixedClock {
    /// 用 ISO 时刻字符串与日期字符串构造；解析失败回退 UTC epoch（测试夹具不 panic）。
    #[must_use]
    pub fn new(now_rfc3339: &str, today_ymd: &str) -> Self {
        let now = DateTime::parse_from_rfc3339(now_rfc3339).unwrap_or_else(|_| {
            DateTime::from_timestamp(0, 0)
                .unwrap_or_default()
                .fixed_offset()
        });
        let today = NaiveDate::parse_from_str(today_ymd, "%Y-%m-%d")
            .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default());
        Self { now, today }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<FixedOffset> {
        self.now
    }

    fn today(&self) -> NaiveDate {
        self.today
    }
}

/// 可复现随机源 trait（`random()` 用；query 提供 seeded 实现）。
pub trait Rng {
    /// 下一个 `[0, 1)` 之间的数。
    fn next_f64(&mut self) -> f64;
}

/// 固定随机源（测试用：恒定返回中值）。
#[derive(Debug, Clone, Copy, Default)]
pub struct FixedRng;

impl Rng for FixedRng {
    fn next_f64(&mut self) -> f64 {
        0.5
    }
}

/// 一篇笔记的 typed 视图（core 侧最小形状，query 由 M1 raw 记录转换而来）。
///
/// 求值器需要它实现 `file.*` 字段、`asFile()` / `hasTag()` / `hasProperty()` 与 rollup。
#[derive(Debug, Clone, PartialEq)]
pub struct NoteView {
    /// 笔记 ID。
    pub note_id: String,
    /// 当前标题。
    pub title: String,
    /// 相对库根路径。
    pub path: String,
    /// 全量 frontmatter（typed 后）。
    pub properties: BTreeMap<String, Value>,
    /// 合并后的标签（字符串列表）。
    pub tags: Vec<String>,
    /// 出链目标（Link 值）。
    pub links: Vec<LinkRef>,
    /// 嵌入目标（Link 值）。
    pub embeds: Vec<LinkRef>,
    /// 反向链接来源（Link 值）。
    pub backlinks: Vec<LinkRef>,
    /// 创建时间；M1 未物化文档时间时为 `None`（已知差异：`file.ctime` 返回 Null）。
    pub ctime: Option<DateTime<FixedOffset>>,
    /// 修改时间；同上。
    pub mtime: Option<DateTime<FixedOffset>>,
    /// 正文字节数（`file.size` 的本应用口径，见 ADR §3.10）。
    pub size_bytes: u64,
}

impl NoteView {
    /// 构造空视图。
    #[must_use]
    pub fn new(
        note_id: impl Into<String>,
        title: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            note_id: note_id.into(),
            title: title.into(),
            path: path.into(),
            properties: BTreeMap::new(),
            tags: Vec::new(),
            links: Vec::new(),
            embeds: Vec::new(),
            backlinks: Vec::new(),
            ctime: None,
            mtime: None,
            size_bytes: 0,
        }
    }

    /// 该笔记的 File 值（file.file / asFile 返回）。
    #[must_use]
    pub fn file_ref_value(&self) -> Value {
        Value::File(FileRef::new(
            self.note_id.clone(),
            self.title.clone(),
            self.path.clone(),
        ))
    }
}

/// 跨笔记随机访问 trait（rollup 上下文）。core 只调 trait，不碰 SQL。
pub trait NoteLookup {
    /// 按 note_id 查 typed 笔记视图。
    fn note_by_id(&self, note_id: &str) -> Option<NoteView>;
    /// 按路径或标题查 typed 笔记视图。
    fn note_by_path(&self, path: &str) -> Option<NoteView>;
    /// 链接目标归一化解析（复用 M1 `resolve_link_target` 口径），返回 note_id。
    fn resolve_link(&self, target: &str) -> Option<String>;
}

/// 空 NoteLookup（无 rollup 上下文时；所有跨笔记访问返回 `None`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct NoNotes;

impl NoteLookup for NoNotes {
    fn note_by_id(&self, _note_id: &str) -> Option<NoteView> {
        None
    }

    fn note_by_path(&self, _path: &str) -> Option<NoteView> {
        None
    }

    fn resolve_link(&self, _target: &str) -> Option<String> {
        None
    }
}

/// 求值上下文：由 query 装配并传入 core。
pub struct EvalContext<'a> {
    /// `this` 上下文种类。
    pub this: ThisRef,
    /// 时钟。
    pub clock: &'a dyn Clock,
    /// 随机源（可变，每次 `random()` 推进）。
    pub rng: &'a mut dyn Rng,
    /// 跨笔记查找（可选；`None` 等价 [`NoNotes`]）。
    pub notes: Option<&'a dyn NoteLookup>,
    /// 调用方注入的全局绑定（`note` / `file` / `this` / `formula` / `values` 等）。
    pub bindings: BTreeMap<String, Value>,
}

impl<'a> EvalContext<'a> {
    /// 构造上下文（注入绑定为空）。
    #[must_use]
    pub fn new(this: ThisRef, clock: &'a dyn Clock, rng: &'a mut dyn Rng) -> Self {
        Self {
            this,
            clock,
            rng,
            notes: None,
            bindings: BTreeMap::new(),
        }
    }

    /// 注入一个全局绑定。
    pub fn bind(&mut self, name: impl Into<String>, value: Value) {
        self.bindings.insert(name.into(), value);
    }

    /// 注入跨笔记查找器。
    pub fn with_notes(mut self, notes: &'a dyn NoteLookup) -> Self {
        self.notes = Some(notes);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, FixedClock, FixedRng, NoNotes, NoteLookup, NoteView, Rng, ThisRef};
    use crate::value::Value;

    #[test]
    fn default_this_is_main_view() {
        assert_eq!(ThisRef::default(), ThisRef::MainView);
    }

    #[test]
    fn fixed_clock_is_deterministic() {
        let clock = FixedClock::new("2026-11-23T08:00:00+08:00", "2026-11-23");
        assert_eq!(clock.today().to_string(), "2026-11-23");
        assert_eq!(clock.now().to_rfc3339(), "2026-11-23T08:00:00+08:00");
    }

    #[test]
    fn no_notes_returns_none() {
        let notes = NoNotes;
        assert!(notes.note_by_id("x").is_none());
        assert!(notes.note_by_path("x").is_none());
        assert!(notes.resolve_link("x").is_none());
        let view = NoteView::new("n1", "标题", "标题");
        assert_eq!(
            view.file_ref_value(),
            Value::File(crate::value::FileRef::new("n1", "标题", "标题"))
        );
    }

    #[test]
    fn fixed_rng_is_stable() {
        let mut rng = FixedRng;
        assert_eq!(FixedRng::next_f64(&mut rng), 0.5);
    }
}
