//! 颜色模型：8 位 RGBA + 与 SVG 的互转。
//!
//! 手册生成器刻意不用浮点颜色：SVG 属性最终都要写成文本，8 位整数既省掉舍入抖动，
//! 也让「与 app 主题逐色相等」这个契约测试可以用整数精确比较。

/// 8 位 RGBA 颜色（`a == 255` 表示不透明）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// 红。
    pub r: u8,
    /// 绿。
    pub g: u8,
    /// 蓝。
    pub b: u8,
    /// 透明度（0 = 全透明，255 = 不透明）。
    pub a: u8,
}

impl Color {
    /// 全透明。
    pub const TRANSPARENT: Self = Self::rgb(0x00_00_00).with_alpha(0);

    /// 从 `0xRRGGBB` 构造不透明颜色。
    #[must_use]
    pub const fn rgb(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xff) as u8,
            g: ((hex >> 8) & 0xff) as u8,
            b: (hex & 0xff) as u8,
            a: 255,
        }
    }

    /// 从 `0xRRGGBBAA` 构造带透明度的颜色（与 app 里 `rgba(0x...)` 同序）。
    #[must_use]
    pub const fn rgba(hex: u32) -> Self {
        Self {
            r: ((hex >> 24) & 0xff) as u8,
            g: ((hex >> 16) & 0xff) as u8,
            b: ((hex >> 8) & 0xff) as u8,
            a: (hex & 0xff) as u8,
        }
    }

    /// 替换透明度。
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// 透明度换成 0..=1 浮点（契约测试与 app 的 `Rgba` 对齐时用）。
    #[must_use]
    pub fn alpha_unit(self) -> f32 {
        f32::from(self.a) / 255.0
    }

    /// 通道换成 0..=1 浮点，顺序 `(r, g, b, a)`。
    #[must_use]
    pub fn unit(self) -> (f32, f32, f32, f32) {
        (
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            self.alpha_unit(),
        )
    }

    /// 写成 `#rrggbb`（不透明）或 `#rrggbbaa`（带透明度）。
    #[must_use]
    pub fn hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// 只写 `#rrggbb`（不带透明度；SVG 里透明度走单独的 `*-opacity` 属性）。
    #[must_use]
    pub fn hex_rgb(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// 线性混合：`t = 0` 取 `self`，`t = 1` 取 `other`。透明度也一起插值。
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| -> u8 {
            let a = f32::from(a);
            let b = f32::from(b);
            (a + (b - a) * t).round().clamp(0.0, 255.0) as u8
        };
        Self {
            r: lerp(self.r, other.r),
            g: lerp(self.g, other.g),
            b: lerp(self.b, other.b),
            a: lerp(self.a, other.a),
        }
    }

    /// 向黑色靠近 `t`（`t = 0` 不变）。
    #[must_use]
    pub fn darken(self, t: f32) -> Self {
        self.mix(Self::rgb(0x00_00_00).with_alpha(self.a), t)
    }

    /// 向白色靠近 `t`（`t = 0` 不变）。
    #[must_use]
    pub fn lighten(self, t: f32) -> Self {
        self.mix(Self::rgb(0xff_ff_ff).with_alpha(self.a), t)
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn hex_round_trips_rgb_and_rgba() {
        assert_eq!(Color::rgb(0x09_69_da).hex(), "#0969da");
        assert_eq!(Color::rgba(0x09_69_da_1f).hex(), "#0969da1f");
        assert_eq!(Color::rgba(0x09_69_da_1f).a, 0x1f);
    }

    #[test]
    fn mix_endpoints_are_exact() {
        let a = Color::rgb(0x00_00_00);
        let b = Color::rgb(0xff_ff_ff);
        assert_eq!(a.mix(b, 0.0), a);
        assert_eq!(a.mix(b, 1.0), b);
        assert_eq!(a.mix(b, 0.5), Color::rgb(0x80_80_80));
    }

    #[test]
    fn transparent_has_zero_alpha() {
        assert_eq!(Color::TRANSPARENT.a, 0);
        assert_eq!(Color::TRANSPARENT.alpha_unit(), 0.0);
    }
}
