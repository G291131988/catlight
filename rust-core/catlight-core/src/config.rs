//! 应用配置序列化（零依赖、确定性文本格式）。
//!
//! 实际安卓壳可把该字符串写入 SharedPreferences；换成 JSON 时只需替换本模块。
//! 默认值对齐 `SPUtil` 观测值：全屏模式、延时 0 秒、单拍、4:3、滤镜 NORMAL。
//! 补光色卡保持 clean-room 自研色值，不复制原 App 默认色。

use crate::color::Rgb8;
use crate::light::{LightConfig, LightMode};
use crate::shutter::ShutterConfig;

#[derive(Clone, Debug, PartialEq)]
pub struct AppConfig {
    pub light: LightConfig,
    pub shutter: ShutterConfig,
    pub mirror: bool,
    pub filter_id: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            light: LightConfig::default(),
            shutter: ShutterConfig::default(),
            mirror: true,
            filter_id: "NORMAL".to_string(),
        }
    }
}

impl AppConfig {
    /// 序列化为 `key=value` 行格式；颜色使用 `#RRGGBB`。
    pub fn to_text(&self) -> String {
        let mode = match self.light.mode {
            LightMode::FullScreen => "full".to_string(),
            LightMode::VerticalGradient => "gradient".to_string(),
            LightMode::SplitVertical { split_ratio } => format!("split:{:.4}", split_ratio),
        };
        format!(
            "v=1\nmode={}\ntop={:02X}{:02X}{:02X}\nbottom={:02X}{:02X}{:02X}\n\
             brightness={}\nfollow_system={}\ndelay_secs={}\nburst_count={}\n\
             burst_interval_ms={}\nmirror={}\nfilter={}\n",
            mode,
            self.light.top.r, self.light.top.g, self.light.top.b,
            self.light.bottom.r, self.light.bottom.g, self.light.bottom.b,
            self.light.brightness_slider,
            u8::from(self.light.follow_system_brightness),
            self.shutter.delay_secs,
            self.shutter.burst_count,
            self.shutter.burst_interval_ms,
            u8::from(self.mirror),
            self.filter_id,
        )
    }

    /// 从文本反序列化；任何无效字段回退到默认值而不是 panic。
    pub fn from_text(s: &str) -> Self {
        let mut cfg = Self::default();
        for line in s.lines() {
            let Some((k, v)) = line.trim().split_once('=') else { continue };
            match k {
                "mode" => {
                    cfg.light.mode = if let Some(rest) = v.strip_prefix("split:") {
                        let ratio = rest.parse::<f32>().unwrap_or(0.5);
                        LightMode::SplitVertical { split_ratio: ratio }
                    } else if v == "gradient" {
                        LightMode::VerticalGradient
                    } else {
                        LightMode::FullScreen
                    };
                }
                "top" => {
                    if let Some(c) = Rgb8::parse_hex(v) { cfg.light.top = c; }
                }
                "bottom" => {
                    if let Some(c) = Rgb8::parse_hex(v) { cfg.light.bottom = c; }
                }
                "brightness" => {
                    if let Ok(n) = v.parse::<u32>() { cfg.light.brightness_slider = n.min(100) as u8; }
                }
                "follow_system" => {
                    cfg.light.follow_system_brightness = v == "1";
                }
                "delay_secs" => {
                    if let Ok(n) = v.parse::<u32>() { cfg.shutter.delay_secs = n.min(u8::MAX as u32) as u8; }
                }
                "burst_count" => {
                    if let Ok(n) = v.parse::<u32>() { cfg.shutter.burst_count = n.min(u8::MAX as u32) as u8; }
                }
                "burst_interval_ms" => {
                    if let Ok(n) = v.parse::<u64>() { cfg.shutter.burst_interval_ms = n; }
                }
                "mirror" => {
                    cfg.mirror = v == "1";
                }
                "filter" => {
                    if !v.is_empty() && v.len() <= 64 {
                        cfg.filter_id = v.to_string();
                    }
                }
                _ => {}
            }
        }
        cfg.shutter = cfg.shutter.validated();
        cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.light.mode = LightMode::VerticalGradient;
        cfg.light.top = Rgb8::new(255, 226, 235);
        cfg.light.bottom = Rgb8::new(232, 242, 255);
        cfg.light.brightness_slider = 65;
        cfg.shutter.delay_secs = 5;
        cfg.shutter.burst_count = 3;
        cfg.filter_id = "COOL".to_string();
        let text = cfg.to_text();
        assert_eq!(AppConfig::from_text(&text), cfg);
    }

    #[test]
    fn malformed_config_falls_back() {
        let cfg = AppConfig::from_text("brightness=999\ndelay_secs=7\nfilter=\n nonsense");
        assert_eq!(cfg.light.brightness_slider, 100);
        assert_eq!(cfg.shutter.delay_secs, 8);
        assert_eq!(cfg.filter_id, "NORMAL");
    }
}
