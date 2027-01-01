//! C ABI 导出，供安卓 JNI 桥接层调用。
//!
//! 设计约定：所有出参都写入调用方分配的缓冲区并返回状态码
//! （0 = 成功，负数 = 参数错误），避免在 FFI 边界分配/释放 Rust 内存。
//! Kotlin 侧只需 `external fun` 声明并 `System.loadLibrary("catlight_core")`。

use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_uint, c_void};

use crate::color::{is_dark_for_icons, Hsv, Rgb8};
use crate::config::AppConfig;
use crate::filter::{AspectRatio, FilterId};
use crate::light::{LightConfig, LightMode};
use crate::palette;
use crate::shutter::{next_delay_step, Shutter, ShutterConfig, ShutterEvent, ShutterState};

pub const CL_OK: c_int = 0;
pub const CL_ERR_NULL: c_int = -1;
pub const CL_ERR_RANGE: c_int = -2;

/// 版本号字符串（静态空终止指针，调用方不得释放）。
#[no_mangle]
pub extern "C" fn cl_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

/// HSV -> 0xRRGGBB。
#[no_mangle]
pub extern "C" fn cl_hsv_to_rgb(h: f32, s: f32, v: f32) -> c_uint {
    Hsv::new(h, s, v).to_rgb().to_rgb_u32()
}

/// 0xRRGGBB -> HSV，结果写入 out[3] = {h_deg, s, v}。
#[no_mangle]
pub extern "C" fn cl_rgb_to_hsv(rgb: c_uint, out: *mut f32) -> c_int {
    if out.is_null() {
        return CL_ERR_NULL;
    }
    let hsv = Hsv::from_rgb(Rgb8::from_rgb_u32(rgb));
    unsafe {
        *out = hsv.h;
        *out.add(1) = hsv.s;
        *out.add(2) = hsv.v;
    }
    CL_OK
}

/// 判断补光色是否为深色（1=深色用白图标，0=浅色用黑图标）。
#[no_mangle]
pub extern "C" fn cl_is_dark_color(rgb: c_uint) -> c_int {
    is_dark_for_icons(Rgb8::from_rgb_u32(rgb)) as c_int
}

/// 内置色卡数量。
#[no_mangle]
pub extern "C" fn cl_preset_count() -> c_int {
    palette::preset_count() as c_int
}

/// 取第 index 张色卡，写入 out_rgb[3] = {r, g, b}；写入 out_name（可选）。
#[no_mangle]
pub extern "C" fn cl_preset_at(index: c_int, out_rgb: *mut u8, out_name: *mut c_char, name_cap: c_int) -> c_int {
    if out_rgb.is_null() {
        return CL_ERR_NULL;
    }
    let Some(card) = palette::preset(index as usize) else {
        return CL_ERR_RANGE;
    };
    unsafe {
        *out_rgb = card.rgb.r;
        *out_rgb.add(1) = card.rgb.g;
        *out_rgb.add(2) = card.rgb.b;
    }
    if !out_name.is_null() && name_cap > 0 {
        let bytes = card.name.as_bytes();
        let n = bytes.len().min((name_cap - 1) as usize);
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_name as *mut u8, n);
            *out_name.add(n) = 0;
        }
    }
    CL_OK
}

/// 原版 App 观测色卡数量（11）。
#[no_mangle]
pub extern "C" fn cl_original_preset_count() -> c_int {
    palette::original_preset_count() as c_int
}

/// 取第 index 张原版观测色卡，写入 out_rgb[3] = {r, g, b}。
#[no_mangle]
pub extern "C" fn cl_original_preset_at(index: c_int, out_rgb: *mut u8, out_name: *mut c_char, name_cap: c_int) -> c_int {
    if out_rgb.is_null() {
        return CL_ERR_NULL;
    }
    let Some(card) = palette::original_preset(index as usize) else {
        return CL_ERR_RANGE;
    };
    unsafe {
        *out_rgb = card.rgb.r;
        *out_rgb.add(1) = card.rgb.g;
        *out_rgb.add(2) = card.rgb.b;
    }
    if !out_name.is_null() && name_cap > 0 {
        let bytes = card.name.as_bytes();
        let n = bytes.len().min((name_cap - 1) as usize);
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_name as *mut u8, n);
            *out_name.add(n) = 0;
        }
    }
    CL_OK
}

/// 计算垂直方向 `height` 个采样点的补光预览色：out[height * 3] 存放 RGB（自上而下）。
///
/// `mode_code`: 0=全屏, 1=上下线性渐变, 2=上下硬切分屏。
#[no_mangle]
pub extern "C" fn cl_render_column(
    mode_code: c_int,
    split_ratio: f32,
    top_rgb: c_uint,
    bottom_rgb: c_uint,
    brightness_slider: u8,
    height: c_int,
    out: *mut u8,
) -> c_int {
    if out.is_null() || height <= 0 {
        return CL_ERR_NULL;
    }
    let cfg = LightConfig {
        mode: LightMode::from_code(mode_code as u8, split_ratio),
        top: Rgb8::from_rgb_u32(top_rgb),
        bottom: Rgb8::from_rgb_u32(bottom_rgb),
        brightness_slider,
        ..Default::default()
    };
    let col = cfg.render_column(height as usize);
    for (i, c) in col.iter().enumerate() {
        unsafe {
            *out.add(i * 3) = c.r;
            *out.add(i * 3 + 1) = c.g;
            *out.add(i * 3 + 2) = c.b;
        }
    }
    CL_OK
}

/// `cl_render_column` 兼容别名，参数与语义完全相同。
#[no_mangle]
pub extern "C" fn cl_render_row(
    mode_code: c_int,
    split_ratio: f32,
    top_rgb: c_uint,
    bottom_rgb: c_uint,
    brightness_slider: u8,
    length: c_int,
    out: *mut u8,
) -> c_int {
    cl_render_column(mode_code, split_ratio, top_rgb, bottom_rgb, brightness_slider, length, out)
}

/// 交给 WindowManager 的亮度值；`follow_system != 0` 时返回 -1.0。
#[no_mangle]
pub extern "C" fn cl_window_brightness(brightness_slider: u8, follow_system: c_int) -> f32 {
    LightConfig {
        brightness_slider,
        follow_system_brightness: follow_system != 0,
        ..Default::default()
    }
    .window_brightness()
    .unwrap_or(-1.0)
}

/// 滤镜档位数量。
#[no_mangle]
pub extern "C" fn cl_filter_count() -> c_int {
    FilterId::ALL.len() as c_int
}

/// 取第 index 个滤镜枚举名（NORMAL/HUDSON/...），写入调用方缓冲区。
#[no_mangle]
pub extern "C" fn cl_filter_name_at(index: c_int, out_name: *mut c_char, cap: c_int) -> c_int {
    if out_name.is_null() || cap <= 0 {
        return CL_ERR_NULL;
    }
    let Some(filter) = FilterId::ALL.get(index as usize) else {
        return CL_ERR_RANGE;
    };
    let bytes = filter.name().as_bytes();
    let n = bytes.len().min((cap - 1) as usize);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_name as *mut u8, n);
        *out_name.add(n) = 0;
    }
    CL_OK
}

/// 按枚举名查滤镜索引，未命中返回 -1。
#[no_mangle]
pub extern "C" fn cl_filter_index_by_name(name: *const c_char) -> c_int {
    if name.is_null() {
        return CL_ERR_NULL;
    }
    let s = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    FilterId::from_name(&s).map(|f| f.index() as c_int).unwrap_or(-1)
}

/// 按 `TAKE_PIC_RATIO` 档位 (1..=4) 计算预览高度。
#[no_mangle]
pub extern "C" fn cl_ratio_height(code: c_int, width: u32, screen_w: u32, screen_h: u32) -> u32 {
    AspectRatio::from_code(code as u8).height_for_width(width, screen_w, screen_h)
}

/// 延时按钮点击后的下一个档位（0 -> 3 -> 5 -> 8 -> 0）。
#[no_mangle]
pub extern "C" fn cl_next_delay_step(current: u8) -> u8 {
    next_delay_step(current)
}

/// 创建快门状态机句柄（调用方用 `cl_shutter_free` 释放）。
#[no_mangle]
pub extern "C" fn cl_shutter_new(delay_secs: u8, burst_count: u8, burst_interval_ms: u64) -> *mut c_void {
    let cfg = ShutterConfig {
        delay_secs,
        burst_count,
        burst_interval_ms,
    }
    .validated();
    Box::into_raw(Box::new(Shutter::new(cfg))) as *mut c_void
}

#[no_mangle]
pub extern "C" fn cl_shutter_free(ptr: *mut c_void) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr as *mut Shutter)); }
    }
}

#[no_mangle]
pub extern "C" fn cl_shutter_start(ptr: *mut c_void) -> c_int {
    if ptr.is_null() { return CL_ERR_NULL; }
    unsafe { (*(ptr as *mut Shutter)).start(); }
    CL_OK
}

#[no_mangle]
pub extern "C" fn cl_shutter_cancel(ptr: *mut c_void) -> c_int {
    if ptr.is_null() { return CL_ERR_NULL; }
    unsafe { (*(ptr as *mut Shutter)).cancel(); }
    CL_OK
}

/// 推进快门时钟，事件编码写入 out_events：
/// 1 = Countdown(0), 2 = Capture(index), 3 = Finished；返回写入事件数。
#[no_mangle]
pub extern "C" fn cl_shutter_tick(
    ptr: *mut c_void,
    elapsed_ms: u64,
    out_events: *mut u8,
    out_indices: *mut u8,
    capacity: c_int,
) -> c_int {
    if ptr.is_null() || out_events.is_null() || out_indices.is_null() || capacity <= 0 {
        return CL_ERR_NULL;
    }
    let events = unsafe { (*(ptr as *mut Shutter)).tick(elapsed_ms) };
    let n = events.len().min(capacity as usize);
    for (i, ev) in events.iter().take(n).enumerate() {
        let (code, idx) = match ev {
            ShutterEvent::Countdown { .. } => (1u8, 0u8),
            ShutterEvent::Capture { index } => (2u8, *index),
            ShutterEvent::Finished => (3u8, 0u8),
        };
        unsafe {
            *out_events.add(i) = code;
            *out_indices.add(i) = idx;
        }
    }
    n as c_int
}

/// 当前快门状态：0=Idle, 1=Counting, 2=Burst, 3=Finished。
#[no_mangle]
pub extern "C" fn cl_shutter_state(ptr: *mut c_void) -> c_int {
    if ptr.is_null() { return CL_ERR_NULL; }
    match unsafe { (*(ptr as *mut Shutter)).state } {
        ShutterState::Idle => 0,
        ShutterState::Counting { .. } => 1,
        ShutterState::Burst { .. } => 2,
        ShutterState::Finished => 3,
    }
}

/// 配置序列化到调用方缓冲区，返回文本字节数（不含 '\0'）；不足返回 -len。
#[no_mangle]
pub extern "C" fn cl_config_serialize(cfg_text: *const c_char, out: *mut c_char, cap: c_int) -> c_int {
    if cfg_text.is_null() || out.is_null() || cap <= 0 {
        return CL_ERR_NULL;
    }
    let text = unsafe { CStr::from_ptr(cfg_text) }.to_string_lossy();
    let cfg = AppConfig::from_text(&text);
    let encoded = cfg.to_text();
    let bytes = encoded.as_bytes();
    if bytes.len() + 1 > cap as usize {
        return -(bytes.len() as c_int + 1);
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, bytes.len());
        *out.add(bytes.len()) = 0;
    }
    bytes.len() as c_int
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_hsv_and_presets() {
        assert_eq!(cl_hsv_to_rgb(0.0, 1.0, 1.0), 0xff0000);
        let mut rgb = [0u8; 3];
        let mut name = [0i8; 64];
        assert_eq!(cl_preset_at(0, rgb.as_mut_ptr(), name.as_mut_ptr(), 64), CL_OK);
        assert_eq!(rgb, [255, 248, 240]);
        assert_eq!(cl_preset_at(99, rgb.as_mut_ptr(), std::ptr::null_mut(), 0), CL_ERR_RANGE);
        assert_eq!(cl_is_dark_color(0x000000), 1);
        assert_eq!(cl_is_dark_color(0xFFFFFF), 0);
    }

    #[test]
    fn ffi_observed_metadata() {
        assert_eq!(cl_filter_count(), 10);
        let mut buf = [0i8; 32];
        assert_eq!(cl_filter_name_at(0, buf.as_mut_ptr(), 32), CL_OK);
        assert_eq!(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap(), "NORMAL");
        assert_eq!(cl_filter_index_by_name(b"SKETCH\0".as_ptr() as *const c_char), 9);
        assert_eq!(cl_next_delay_step(0), 3);
        assert_eq!(cl_next_delay_step(8), 0);
        assert_eq!(cl_ratio_height(2, 300, 1080, 2400), 400);
        assert_eq!(cl_window_brightness(50, 0), 0.5);
        assert_eq!(cl_window_brightness(50, 1), -1.0);
    }

    #[test]
    fn ffi_original_presets() {
        assert_eq!(cl_original_preset_count(), 11);
        let mut rgb = [0u8; 3];
        let mut name = [0i8; 32];
        assert_eq!(cl_original_preset_at(0, rgb.as_mut_ptr(), name.as_mut_ptr(), 32), CL_OK);
        assert_eq!(rgb, [0x8c, 0x1a, 0xf4]);
        assert_eq!(unsafe { CStr::from_ptr(name.as_ptr()) }.to_str().unwrap(), "原版·紫");
        assert_eq!(cl_original_preset_at(10, rgb.as_mut_ptr(), std::ptr::null_mut(), 0), CL_OK);
        assert_eq!(rgb, [0xfa, 0x72, 0x05]);
        assert_eq!(cl_original_preset_at(11, rgb.as_mut_ptr(), std::ptr::null_mut(), 0), CL_ERR_RANGE);
    }

    #[test]
    fn ffi_render_column_vertical_gradient() {
        let mut out = [0u8; 9];
        assert_eq!(
            cl_render_column(1, 0.5, 0xFFFFFF, 0x000000, 100, 3, out.as_mut_ptr()),
            CL_OK
        );
        assert_eq!(&out[0..3], &[255, 255, 255]);
        assert_eq!(&out[3..6], &[128, 128, 128]);
        assert_eq!(&out[6..9], &[0, 0, 0]);
    }

    #[test]
    fn ffi_shutter_lifecycle() {
        let p = cl_shutter_new(3, 3, 100);
        assert_eq!(cl_shutter_start(p), CL_OK);
        let mut ev = [0u8; 16];
        let mut idx = [0u8; 16];
        let n = cl_shutter_tick(p, 10_000, ev.as_mut_ptr(), idx.as_mut_ptr(), 16);
        assert_eq!(n, 5); // countdown(0), capture1, capture2, capture3, finished
        assert_eq!(cl_shutter_state(p), 3);
        cl_shutter_free(p);
    }
}
