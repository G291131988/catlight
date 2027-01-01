//! catlight_core — 补光相机 App 的干净室 Rust 核心库。
//!
//! 职责边界：
//! - 本库负责颜色/色板、全屏与上下双色补光计算、亮度映射、延时连拍状态机、
//!   滤镜/画幅元数据、配置序列化与 C ABI。
//! - 安卓原生层（Kotlin/Java + JNI）负责相机预览、屏幕亮度窗口、照片/视频保存与 GPU 滤镜渲染。
//!
//! 行为对齐说明见项目根目录《逆向分析与重构规格书》。本库不包含原 App 的代码、
//! 图标、图片、商标、色值表或任何付费/DRM 逻辑。

pub mod color;
pub mod config;
pub mod ffi;
pub mod filter;
pub mod light;
pub mod palette;
pub mod shutter;

pub use color::{is_dark_for_icons, luminance, slider_to_brightness, slider_to_brightness_perceptual, Hsv, Rgb8};
pub use config::AppConfig;
pub use filter::{AspectRatio, FilterId};
pub use light::{LightConfig, LightMode};
pub use palette::{preset, preset_count, ColorCard, Favorites, PRESET_CARDS};
pub use shutter::{
    countdown_display_second, nearest_delay_step, next_delay_step, BurstMode, Shutter,
    ShutterConfig, ShutterEvent, ShutterState, DELAY_STEPS,
};
