//! 全屏 / 上下双色补光计算与预览帧合成。
//!
//! 观测行为对齐：
//! - `SCREEN_MODE == 1`：全屏纯色 `SCREEN_COLOR_1`。
//! - `SCREEN_MODE != 1`：`GradientDrawable(Orientation.TOP_BOTTOM, [SCREEN_COLOR_1, SCREEN_COLOR_2])`，
//!   即从上方 `top` 到下方 `bottom` 的线性垂直渐变。
//! - 屏幕亮度由 `WindowManager.LayoutParams.screenBrightness` 控制，RGB 通道不衰减。
//! - 相机补光亮度独立：`setLightCamera(slider - maxLightCamera)`，SeekBar 上限为 `2 * maxLightCamera`。

use crate::color::{slider_to_brightness, Rgb8};

/// 补光布局模式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightMode {
    /// 全屏单一补光色（对应 SCREEN_MODE == 1）。
    FullScreen,
    /// 上下双色线性渐变（对应 GradientDrawable TOP_BOTTOM 双色）。
    VerticalGradient,
    /// 上下硬切分屏（clean-room 扩展，便于两色分区场景）。
    SplitVertical { split_ratio: f32 },
}

impl LightMode {
    pub fn code(self) -> u8 {
        match self {
            LightMode::FullScreen => 0,
            LightMode::VerticalGradient => 1,
            LightMode::SplitVertical { .. } => 2,
        }
    }

    pub fn from_code(code: u8, split_ratio: f32) -> Self {
        match code {
            1 => LightMode::VerticalGradient,
            2 => LightMode::SplitVertical { split_ratio },
            _ => LightMode::FullScreen,
        }
    }
}

/// 补光状态；纯数据，可安全跨 FFI 边界传递。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightConfig {
    pub mode: LightMode,
    /// 上方/全屏补光色（对应 SCREEN_COLOR_1）。
    pub top: Rgb8,
    /// 下方补光色（对应 SCREEN_COLOR_2）。
    pub bottom: Rgb8,
    /// 用户亮度滑块 0..=100。
    pub brightness_slider: u8,
    /// 是否跟随系统屏幕亮度（关闭时由应用控制窗口亮度）。
    pub follow_system_brightness: bool,
}

impl Default for LightConfig {
    fn default() -> Self {
        Self {
            mode: LightMode::FullScreen,
            top: Rgb8::new(255, 248, 240),
            bottom: Rgb8::new(232, 242, 255),
            brightness_slider: 80,
            follow_system_brightness: false,
        }
    }
}

impl LightConfig {
    /// 窗口亮度系数 [0, 1]，线性映射 `slider / 100.0`。
    pub fn brightness_factor(&self) -> f32 {
        slider_to_brightness(self.brightness_slider)
    }

    /// 计算归一化垂直位置 `t` (0.0 顶部 .. 1.0 底部) 的 View 背景色（不含亮度缩放）。
    pub fn color_at(&self, t: f32) -> Rgb8 {
        let t = t.clamp(0.0, 1.0);
        match self.mode {
            LightMode::FullScreen => self.top,
            LightMode::VerticalGradient => self.top.lerp(self.bottom, t),
            LightMode::SplitVertical { split_ratio } => {
                if t <= split_ratio.clamp(0.05, 0.95) {
                    self.top
                } else {
                    self.bottom
                }
            }
        }
    }

    /// 用于离线导出/预览位图的等效亮度色（把窗口亮度近似乘到 RGB 上）。
    pub fn preview_color_at(&self, t: f32) -> Rgb8 {
        self.color_at(t).scaled(self.brightness_factor())
    }

    /// 生成一列 `height` 像素的补光预览色，从上到下。
    pub fn render_column(&self, height: usize) -> Vec<Rgb8> {
        (0..height)
            .map(|i| {
                let t = if height <= 1 {
                    0.0
                } else {
                    i as f32 / (height - 1) as f32
                };
                self.preview_color_at(t)
            })
            .collect()
    }

    /// `render_column` 的别名：一行/一列采样，统一按归一化坐标 0..1 输出。
    pub fn render_row(&self, length: usize) -> Vec<Rgb8> {
        self.render_column(length)
    }

    /// 交给 Android Window 的亮度值 [0.01, 1.0]；`follow_system_brightness` 时返回 None。
    pub fn window_brightness(&self) -> Option<f32> {
        if self.follow_system_brightness {
            None
        } else {
            Some(self.brightness_factor().clamp(0.01, 1.0))
        }
    }

    /// 相机侧补光增量：`magicEngine.setLightCamera(slider - maxLightCamera)`。
    pub fn camera_light_delta(&self, max_camera_light: u8) -> i16 {
        self.brightness_slider as i16 - max_camera_light as i16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_ignores_position() {
        let cfg = LightConfig {
            mode: LightMode::FullScreen,
            top: Rgb8::new(200, 100, 50),
            brightness_slider: 100,
            ..Default::default()
        };
        assert_eq!(cfg.color_at(0.0), cfg.top);
        assert_eq!(cfg.color_at(0.5), cfg.top);
        assert_eq!(cfg.color_at(1.0), cfg.top);
    }

    #[test]
    fn vertical_gradient_matches_top_bottom_drawable() {
        let top = Rgb8::new(255, 255, 255);
        let bottom = Rgb8::new(0, 0, 0);
        let cfg = LightConfig {
            mode: LightMode::VerticalGradient,
            top,
            bottom,
            brightness_slider: 100,
            ..Default::default()
        };
        assert_eq!(cfg.color_at(0.0), top);
        assert_eq!(cfg.color_at(0.5), Rgb8::new(128, 128, 128));
        assert_eq!(cfg.color_at(1.0), bottom);
        assert_eq!(cfg.render_column(3), vec![top, Rgb8::new(128, 128, 128), bottom]);
        assert_eq!(cfg.window_brightness(), Some(1.0));
    }

    #[test]
    fn split_vertical_uses_two_colors_at_ratio() {
        let top = Rgb8::new(255, 0, 0);
        let bottom = Rgb8::new(0, 0, 255);
        let cfg = LightConfig {
            mode: LightMode::SplitVertical { split_ratio: 0.5 },
            top,
            bottom,
            brightness_slider: 100,
            ..Default::default()
        };
        let col = cfg.render_column(4);
        assert_eq!(col[0], top);
        assert_eq!(col[1], top);
        assert_eq!(col[2], bottom);
        assert_eq!(col[3], bottom);
    }

    #[test]
    fn brightness_is_linear_and_applies_to_window_only() {
        let cfg = LightConfig {
            brightness_slider: 50,
            ..Default::default()
        };
        assert_eq!(cfg.color_at(0.0), cfg.top); // View 背景不衰减
        assert_eq!(cfg.preview_color_at(0.0), cfg.top.scaled(0.5));
        assert_eq!(cfg.window_brightness(), Some(0.5));
        assert_eq!(cfg.camera_light_delta(50), 0);
        assert_eq!(cfg.camera_light_delta(30), 20);
    }

    #[test]
    fn mode_code_roundtrip() {
        for (mode, ratio) in [
            (LightMode::FullScreen, 0.5),
            (LightMode::VerticalGradient, 0.5),
            (LightMode::SplitVertical { split_ratio: 0.35 }, 0.35),
        ] {
            assert_eq!(LightMode::from_code(mode.code(), ratio), mode);
        }
    }
}
