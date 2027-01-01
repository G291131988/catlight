//! 本地命令行演示：打印色板、模拟上下双色补光、滤镜/延时连拍，验证核心库零外部依赖。

use catlight_core::{
    is_dark_for_icons, next_delay_step, preset, preset_count, AspectRatio, FilterId, LightConfig,
    LightMode, Shutter, ShutterConfig, ShutterEvent, DELAY_STEPS,
};

fn main() {
    println!("catlight_core v{} — 本地核心逻辑演示", env!("CARGO_PKG_VERSION"));
    println!("\n[内置色卡 {}]", preset_count());
    for i in 0..preset_count() {
        if let Some(c) = preset(i) {
            println!(
                "  {:2}. {:<8} #{:02X}{:02X}{:02X} 图标={}",
                i + 1,
                c.name,
                c.rgb.r,
                c.rgb.g,
                c.rgb.b,
                if is_dark_for_icons(c.rgb) { "白" } else { "黑" }
            );
        }
    }

    let cfg = LightConfig {
        mode: LightMode::VerticalGradient,
        top: preset(2).unwrap().rgb,
        bottom: preset(1).unwrap().rgb,
        brightness_slider: 80,
        follow_system_brightness: false,
    };
    println!(
        "\n[上下双色补光 8 点采样，亮度 {} -> window_brightness={:.2}]",
        cfg.brightness_slider,
        cfg.window_brightness().unwrap_or(-1.0)
    );
    for (i, c) in cfg.render_column(8).iter().enumerate() {
        println!("  y={:.2} -> #{:02X}{:02X}{:02X}", i as f32 / 7.0, c.r, c.g, c.b);
    }

    println!("\n[滤镜 {} 档 / 延时档位 {:?}]", FilterId::ALL.len(), DELAY_STEPS);
    println!("  当前延时 0s -> 下一档 {}s", next_delay_step(0));
    println!("  4:3 画幅 width=300 -> height={}", AspectRatio::Ratio4By3.height_for_width(300, 1080, 2400));

    let mut shutter = Shutter::new(ShutterConfig {
        delay_secs: 3,
        burst_count: 3,
        burst_interval_ms: 600,
    });
    shutter.start();
    println!("\n[延时 3s + 3 连拍事件流]");
    for (ms, label) in [
        (1000u64, "t+1.0s"),
        (2000, "t+3.0s"),
        (600, "t+3.6s"),
        (600, "t+4.2s"),
    ] {
        for ev in shutter.tick(ms) {
            let desc = match ev {
                ShutterEvent::Countdown { remaining_ms } => {
                    format!("倒计时 {:.1}s", remaining_ms as f32 / 1000.0)
                }
                ShutterEvent::Capture { index } => format!("触发第 {} 张拍摄", index),
                ShutterEvent::Finished => "完成".to_string(),
            };
            println!("  {} : {}", label, desc);
        }
    }
}
