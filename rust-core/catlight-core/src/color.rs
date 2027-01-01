//! 颜色模型与亮度换算（纯 Rust，零依赖）。
//!
//! 所有颜色以 8-bit sRGB 表示。UI 层用 `window_brightness()` 把亮度交给
//! Android `WindowManager.LayoutParams.screenBrightness`，不在 RGB 通道上做亮度衰减；
//! `Rgb8::scaled()` 仅用于离线预览/导出位图时的等效亮度模拟。

/// 8-bit sRGB 颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// 解析 `#RRGGBB` 或 `0xRRGGBB`，失败返回 None。
    pub fn parse_hex(s: &str) -> Option<Self> {
        let hex = s
            .strip_prefix('#')
            .or_else(|| s.strip_prefix("0x"))
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        Some(Self::from_rgb_u32(v))
    }

    pub const fn from_rgb_u32(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 0xff) as u8,
            g: ((v >> 8) & 0xff) as u8,
            b: (v & 0xff) as u8,
        }
    }

    pub const fn to_rgb_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Android `Color.argb(A, R, G, B)` 使用的 0xAARRGGBB 打包格式。
    pub const fn to_argb_u32(self, alpha: u8) -> u32 {
        ((alpha as u32) << 24) | self.to_rgb_u32()
    }

    /// 按亮度系数缩放（0.0 = 全黑，1.0 = 原色）。
    pub fn scaled(self, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        Self {
            r: (self.r as f32 * f).round().clamp(0.0, 255.0) as u8,
            g: (self.g as f32 * f).round().clamp(0.0, 255.0) as u8,
            b: (self.b as f32 * f).round().clamp(0.0, 255.0) as u8,
        }
    }

    /// 线性插值混合两种颜色，`t=0` 返回 self，`t=1` 返回 other。
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let u = 1.0 - t;
        Self {
            r: (self.r as f32 * u + other.r as f32 * t).round() as u8,
            g: (self.g as f32 * u + other.g as f32 * t).round() as u8,
            b: (self.b as f32 * u + other.b as f32 * t).round() as u8,
        }
    }

    /// 叠加一层白色补光（用于浅色预设的近似表达）。
    pub fn whiten(self, amount: f32) -> Self {
        self.lerp(Self::new(255, 255, 255), amount)
    }
}

/// HSV 颜色，h 单位为度 [0, 360)，s / v 为 [0, 1]。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(360.0);
        Self {
            h,
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
        }
    }

    pub fn to_rgb(self) -> Rgb8 {
        let c = self.v * self.s;
        let hp = self.h / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r1, g1, b1) = match hp as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = self.v - c;
        Rgb8::new(
            ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }

    pub fn from_rgb(rgb: Rgb8) -> Self {
        let r = rgb.r as f32 / 255.0;
        let g = rgb.g as f32 / 255.0;
        let b = rgb.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let h = if delta <= f32::EPSILON {
            0.0
        } else if (max - r).abs() <= f32::EPSILON {
            60.0 * (((g - b) / delta) % 6.0)
        } else if (max - g).abs() <= f32::EPSILON {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        let s = if max <= f32::EPSILON { 0.0 } else { delta / max };
        Self::new(h, s, max)
    }
}

/// sRGB 线性化后按 ITU-R BT.709 权重计算相对亮度；
/// 与 Android `ColorUtils.calculateLuminance(int)` 的数学定义一致。
pub fn luminance(color: Rgb8) -> f32 {
    fn linearize(c: u8) -> f32 {
        let s = c as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linearize(color.r) + 0.7152 * linearize(color.g) + 0.0722 * linearize(color.b)
}

/// 判断补光色是否属于深色，供 UI 决定工具图标用白色还是黑色。
/// 与观测行为 `1.0 - ColorUtils.calculateLuminance(color) > 0.5` 一致。
pub fn is_dark_for_icons(color: Rgb8) -> bool {
    1.0 - luminance(color) > 0.5
}

/// 亮度滑块 [0, 100] -> `WindowManager.LayoutParams.screenBrightness` [0, 1]。
///
/// 观测行为：原应用直接做 `i / 100.0f` 线性映射，不在补光色 RGB 上乘系数。
pub fn slider_to_brightness(value: u8) -> f32 {
    (value as f32 / 100.0).clamp(0.0, 1.0)
}

/// 可选的感知均匀 gamma 曲线（clean-room 扩展，给需要更细腻暗部调节的场景使用）。
pub fn slider_to_brightness_perceptual(value: u8) -> f32 {
    slider_to_brightness(value).powf(1.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = Rgb8::parse_hex("#FF80A0").unwrap();
        assert_eq!(c, Rgb8::new(255, 128, 160));
        assert_eq!(c.to_rgb_u32(), 0xff80a0);
        assert_eq!(c.to_argb_u32(0xee), 0xeeff80a0);
        assert_eq!(Rgb8::parse_hex("not-a-color"), None);
    }

    #[test]
    fn hsv_roundtrip_primary_and_mid() {
        for rgb in [
            Rgb8::new(255, 0, 0),
            Rgb8::new(0, 255, 0),
            Rgb8::new(0, 0, 255),
            Rgb8::new(255, 128, 160),
            Rgb8::new(30, 60, 90),
        ] {
            let back = Hsv::from_rgb(rgb).to_rgb();
            assert!((back.r as i32 - rgb.r as i32).abs() <= 1);
            assert!((back.g as i32 - rgb.g as i32).abs() <= 1);
            assert!((back.b as i32 - rgb.b as i32).abs() <= 1);
        }
    }

    #[test]
    fn brightness_and_lerp() {
        let white = Rgb8::new(255, 255, 255);
        let black = Rgb8::new(0, 0, 0);
        assert_eq!(white.scaled(0.5), Rgb8::new(128, 128, 128));
        assert_eq!(black.lerp(white, 0.5), Rgb8::new(128, 128, 128));
        assert_eq!(white.scaled(2.0), white);
        assert_eq!(slider_to_brightness(0), 0.0);
        assert_eq!(slider_to_brightness(50), 0.5);
        assert_eq!(slider_to_brightness(100), 1.0);
        assert!(slider_to_brightness_perceptual(50) < 0.5);
    }

    #[test]
    fn dark_color_icon_switch() {
        assert!(!is_dark_for_icons(Rgb8::new(255, 255, 255)));
        assert!(is_dark_for_icons(Rgb8::new(0, 0, 0)));
        assert!((luminance(Rgb8::new(255, 255, 255)) - 1.0).abs() < 1e-5);
        // 亮度约 0.5 附近翻转：中灰 128 的相对亮度约 0.216，属于深色
        assert!(is_dark_for_icons(Rgb8::new(128, 128, 128)));
        assert!(!is_dark_for_icons(Rgb8::new(200, 200, 200)));
    }
}
