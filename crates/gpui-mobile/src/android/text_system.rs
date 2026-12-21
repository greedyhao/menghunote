//! Android 字体族回退层（[`AndroidTextSystem`]）。
//!
//! ## 为什么需要这一层
//!
//! 官方 GPUI 0.3.0（`gpui-kit 1.0.0` 的内核）在 `TextSystem::resolve_font` 里
//! 对解析不到的族名**直接 panic**，不会退回主字体。它的固定回退链是
//! `.ZedMono → .ZedSans → Helvetica → Segoe UI → Ubuntu → Adwaita Sans →
//! Cantarell → Noto Sans → DejaVu Sans → Arial`——这些族在 Android 上**一个都不存在**：
//! 本平台只显式装载 `/system/fonts` 下的 `Roboto`、`Droid Sans`、`Droid Sans Mono`
//! 等真实族名（见 `platform.rs` 的字体清单）。
//!
//! `gpui-component 1.0.0` 初始化主题时会探测默认等宽族 `DejaVu Sans Mono`
//! （非 macOS / Windows 的取值），先对候选族调用 `resolve_font` 再与一个不存在的
//! 探测族比较。由于回退链在 Android 全部落空，这一步在 `gpui_kit::init` 里直接 panic，
//! 表现就是**打开应用即闪退**（logcat：`failed to resolve font 'DejaVu Sans Mono'`）。
//!
//! ## 做法
//!
//! 在 `PlatformTextSystem::font_id` 前把桌面/通用族名映射到 Android 实际装载的族：
//! - 等宽类（`DejaVu Sans Mono` / `monospace` / `Consolas` / `Menlo` …）→ `Droid Sans Mono`；
//! - 比例类（`Noto Sans` / `DejaVu Sans` / `Helvetica` / `Arial` / `Segoe UI` …）→ `Roboto`。
//!
//! 比例类映射同时保证 GPUI 固定回退链里至少有一项能被解析：任何未知字体都会经
//! 回退链落到 `Helvetica` → `Roboto`，而不是 panic。
//!
//! **不**映射 `.ZedMono` / `.ZedSans` / `Lilex` / `IBM Plex Sans`：`DejaVu Sans Mono`
//! 经映射能解析成 `Droid Sans Mono`，而「不存在的探测族」经回退链落到 `Roboto`，
//! 两者 FontId 不同 → gpui-component 的字体探针判定 `DejaVu Sans Mono` 可用并保留它
//! （等宽语义得以保留）；若把 `.ZedMono` 也映射到 `Droid Sans Mono`，探测族会得到
//! 与 `DejaVu Sans Mono` 相同的字体，主题就会把等宽族退成 `.SystemUIFont`（Roboto）。

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, Hsla, LineLayout,
    MissingGlyphSink, Pixels, PlatformTextSystem, RenderGlyphParams, Result, Size,
    TextRenderingMode,
};
use gpui_wgpu::CosmicTextSystem;

use super::platform::SYSTEM_FONT_FAMILY;

/// 设备上实际装载的等宽族（`/system/fonts/DroidSansMono.ttf`）。
const MONO_FONT_FAMILY: &str = "Droid Sans Mono";

/// 把桌面/通用族名映射到 Android 已装载的字体族。
///
/// `None` 表示按原名交给 cosmic-text（`Roboto` / `Droid Sans Mono` 等真实族名，
/// 以及 GPUI 自行处理的虚拟族名 `.SystemUIFont`）。
fn android_family_alias(family: &str) -> Option<&'static str> {
    match family {
        // 等宽：gpui-component 的主题默认值，以及常见桌面等宽族。
        "DejaVu Sans Mono" | "Noto Sans Mono" | "Liberation Mono" | "Ubuntu Mono" | "Consolas"
        | "Menlo" | "Monaco" | "Cascadia Mono" | "Cascadia Code" | "Courier New" | "monospace" => {
            Some(MONO_FONT_FAMILY)
        }
        // 比例字体：GPUI 固定回退链的 `Helvetica` / `Noto Sans` / `DejaVu Sans` /
        // `Arial` 等，以及桌面应用字体常量（Android 上本来就不会请求，兜底统一到 Roboto）。
        "Noto Sans" | "DejaVu Sans" | "Helvetica" | "Arial" | "Segoe UI" | "Ubuntu"
        | "Adwaita Sans" | "Cantarell" | "Microsoft YaHei UI" => Some(SYSTEM_FONT_FAMILY),
        _ => None,
    }
}

/// Android 平台的文本系统：在 [`CosmicTextSystem`] 前补一层字体族映射。
pub(crate) struct AndroidTextSystem {
    inner: Arc<CosmicTextSystem>,
}

impl AndroidTextSystem {
    pub(crate) fn new(system_font_fallback: &str) -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(CosmicTextSystem::new(system_font_fallback)),
        })
    }

    /// 加载字体数据（系统字体清单 / 随包字体）。
    pub(crate) fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        PlatformTextSystem::add_fonts(&*self.inner, fonts)
    }
}

impl PlatformTextSystem for AndroidTextSystem {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        PlatformTextSystem::add_fonts(&*self.inner, fonts)
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.inner.set_missing_glyph_sink(sink);
    }

    fn all_font_names(&self) -> Vec<String> {
        self.inner.all_font_names()
    }

    fn font_id(&self, font: &Font) -> Result<FontId> {
        let Some(alias) = android_family_alias(&font.family) else {
            return self.inner.font_id(font);
        };
        let mut aliased = font.clone();
        aliased.family = alias.into();
        match self.inner.font_id(&aliased) {
            Ok(id) => Ok(id),
            Err(primary_err) => {
                // 个别精简系统可能没有等宽字体：至少退回系统主字体，避免 panic。
                if alias != SYSTEM_FONT_FAMILY {
                    aliased.family = SYSTEM_FONT_FAMILY.into();
                    if let Ok(id) = self.inner.font_id(&aliased) {
                        return Ok(id);
                    }
                }
                Err(primary_err)
            }
        }
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.inner.prewarm_fonts(font_ids);
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.inner.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Bounds<f32>> {
        self.inner.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        self.inner.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.inner.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.inner.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.inner.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.inner.layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.inner.glyph_dilation_for_color(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_desktop_mono_families_to_device_mono() {
        for family in [
            "DejaVu Sans Mono",
            "monospace",
            "Consolas",
            "Menlo",
            "Noto Sans Mono",
        ] {
            assert_eq!(
                android_family_alias(family),
                Some(MONO_FONT_FAMILY),
                "{family} 必须映射到设备等宽族"
            );
        }
    }

    #[test]
    fn maps_gpui_fallback_chain_sans_to_system_font() {
        for family in [
            "Helvetica",
            "Noto Sans",
            "DejaVu Sans",
            "Arial",
            "Segoe UI",
            "Ubuntu",
            "Cantarell",
            "Adwaita Sans",
        ] {
            assert_eq!(
                android_family_alias(family),
                Some(SYSTEM_FONT_FAMILY),
                "{family} 必须映射到系统主字体"
            );
        }
    }

    #[test]
    fn leaves_real_android_and_virtual_families_untouched() {
        // 真实族名与 GPUI 虚拟族名交给 cosmic-text / GPUI 自己解析；
        // `.ZedMono` / `.ZedSans` 不参与别名（保证等宽探针判定正确）。
        for family in [
            "Roboto",
            "Droid Sans Mono",
            "Droid Sans",
            "Noto Sans CJK JP",
            ".SystemUIFont",
            ".ZedMono",
            ".ZedSans",
            "Lilex",
            "IBM Plex Sans",
        ] {
            assert_eq!(
                android_family_alias(family),
                None,
                "{family} 不应被别名改写"
            );
        }
    }
}
