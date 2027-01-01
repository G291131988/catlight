//! 预设色板与自定义配色收藏。
//!
//! 两组色卡：
//! - `PRESET_CARDS`：干净室重新设计的补光色卡（“少女感 / 磨皮 / 冷白皮”等场景）。
//! - `ORIGINAL_PRESETS`：原版 App 观测到的 11 个纯色值（功能性色值事实，用户要求收录）。
//!
//! 不复制原 App 的图片、图标、商标或代码；色值本身作为观测数据收录。
//! 收藏夹行为对齐观测值：最多 12 项、重复颜色不重复添加、逗号分隔持久化。

use crate::color::Rgb8;

/// 一张预设补光色卡。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorCard {
    pub id: &'static str,
    pub name: &'static str,
    pub rgb: Rgb8,
}

/// 11 张内置补光色卡（与观测到的 11 个预设色 + 1 个自定义取色入口数量对齐）。
pub const PRESET_CARDS: [ColorCard; 11] = [
    ColorCard { id: "natural",   name: "原图直出", rgb: Rgb8::new(255, 248, 240) },
    ColorCard { id: "cool_white",name: "冷白皮",   rgb: Rgb8::new(232, 242, 255) },
    ColorCard { id: "soft_pink", name: "少女感",   rgb: Rgb8::new(255, 226, 235) },
    ColorCard { id: "peach",     name: "蜜桃光",   rgb: Rgb8::new(255, 218, 196) },
    ColorCard { id: "warm",      name: "暖光",     rgb: Rgb8::new(255, 232, 198) },
    ColorCard { id: "soft_white",name: "磨皮柔光", rgb: Rgb8::new(250, 246, 252) },
    ColorCard { id: "lavender",  name: "淡紫氛围", rgb: Rgb8::new(232, 224, 255) },
    ColorCard { id: "mint",      name: "清透薄荷", rgb: Rgb8::new(220, 255, 240) },
    ColorCard { id: "sky",       name: "晴空蓝",   rgb: Rgb8::new(214, 238, 255) },
    ColorCard { id: "amber",     name: "落日琥珀", rgb: Rgb8::new(255, 208, 168) },
    ColorCard { id: "rose",      name: "玫瑰暖调", rgb: Rgb8::new(255, 212, 220) },
];

/// 原版 App 观测到的 11 个预设色值（来源：反编译 ColorAdapter.java 的
/// `colors` 数组；色值为功能性数据，按用户要求原样收录作为「原版色卡」组）。
/// 收录的是纯色值事实，不涉及原 App 的图片、图标或代码。
pub const ORIGINAL_PRESETS: [ColorCard; 11] = [
    ColorCard { id: "orig_01", name: "原版·紫",   rgb: Rgb8::new(0x8c, 0x1a, 0xf4) },
    ColorCard { id: "orig_02", name: "原版·青",   rgb: Rgb8::new(0x74, 0xfa, 0xfd) },
    ColorCard { id: "orig_03", name: "原版·黄",   rgb: Rgb8::new(0xff, 0xff, 0x55) },
    ColorCard { id: "orig_04", name: "原版·粉",   rgb: Rgb8::new(0xf5, 0xce, 0xe3) },
    ColorCard { id: "orig_05", name: "原版·白",   rgb: Rgb8::new(0xff, 0xff, 0xff) },
    ColorCard { id: "orig_06", name: "原版·红",   rgb: Rgb8::new(0xeb, 0x48, 0x27) },
    ColorCard { id: "orig_07", name: "原版·亮紫", rgb: Rgb8::new(0xe9, 0x33, 0xf7) },
    ColorCard { id: "orig_08", name: "原版·蓝",   rgb: Rgb8::new(0x40, 0x65, 0xf4) },
    ColorCard { id: "orig_09", name: "原版·浅青", rgb: Rgb8::new(0xc4, 0xe6, 0xd3) },
    ColorCard { id: "orig_10", name: "原版·浅灰", rgb: Rgb8::new(0xe4, 0xe4, 0xe4) },
    ColorCard { id: "orig_11", name: "原版·橙",   rgb: Rgb8::new(0xfa, 0x72, 0x05) },
];

/// 观测值：收藏色最多 12 项。
pub const FAVORITES_CAPACITY: usize = 12;

pub fn preset_count() -> usize {
    PRESET_CARDS.len()
}

pub fn preset(index: usize) -> Option<ColorCard> {
    PRESET_CARDS.get(index).copied()
}

pub fn original_preset_count() -> usize {
    ORIGINAL_PRESETS.len()
}

pub fn original_preset(index: usize) -> Option<ColorCard> {
    ORIGINAL_PRESETS.get(index).copied()
}

/// 有界收藏夹：去重、保持最近使用顺序，超出容量丢弃最旧项。
#[derive(Clone, Debug)]
pub struct Favorites {
    items: Vec<Rgb8>,
    capacity: usize,
}

impl Default for Favorites {
    fn default() -> Self {
        Self::with_capacity(FAVORITES_CAPACITY)
    }
}

impl Favorites {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Vec::new(),
            capacity: capacity.max(1),
        }
    }

    /// 新增收藏色；返回 false 表示该色已存在（对应 tip_color_fav_exist）。
    pub fn add(&mut self, color: Rgb8) -> bool {
        if self.items.contains(&color) {
            return false;
        }
        self.items.insert(0, color);
        while self.items.len() > self.capacity {
            self.items.pop();
        }
        true
    }

    pub fn remove(&mut self, color: Rgb8) -> bool {
        if let Some(pos) = self.items.iter().position(|c| *c == color) {
            self.items.remove(pos);
            true
        } else {
            false
        }
    }

    /// 与 SPUtil 的逗号分隔字符串格式互转（例如 `#FFF8F0,#E8F2FF`）。
    pub fn to_csv(&self) -> String {
        self.items
            .iter()
            .map(|c| format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn from_csv(s: &str) -> Self {
        let mut fav = Self::default();
        // CSV 按最近在前存储，逆序 add 可保持原有顺序
        let parsed: Vec<Rgb8> = s
            .split(',')
            .filter_map(|token| Rgb8::parse_hex(token.trim()))
            .collect();
        for c in parsed.into_iter().rev() {
            fav.add(c);
        }
        fav
    }

    pub fn items(&self) -> &[Rgb8] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eleven_presets_with_unique_ids() {
        assert_eq!(preset_count(), 11);
        let mut ids: Vec<&str> = PRESET_CARDS.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 11);
        assert_eq!(preset(0).unwrap().id, "natural");
        assert!(preset(11).is_none());
    }

    #[test]
    fn eleven_original_presets_match_observed_values() {
        assert_eq!(original_preset_count(), 11);
        // 抽查首尾与中间两个观测色值
        assert_eq!(original_preset(0).unwrap().rgb, Rgb8::new(0x8c, 0x1a, 0xf4));
        assert_eq!(original_preset(4).unwrap().rgb, Rgb8::new(0xff, 0xff, 0xff));
        assert_eq!(original_preset(7).unwrap().rgb, Rgb8::new(0x40, 0x65, 0xf4));
        assert_eq!(original_preset(10).unwrap().rgb, Rgb8::new(0xfa, 0x72, 0x05));
        assert!(original_preset(11).is_none());
        // id 唯一且不与自研色卡冲突
        let mut ids: Vec<&str> = ORIGINAL_PRESETS.iter().chain(PRESET_CARDS.iter()).map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 22);
    }

    #[test]
    fn favorites_dedup_and_bound() {
        let mut fav = Favorites::with_capacity(2);
        let a = Rgb8::new(255, 0, 0);
        let b = Rgb8::new(0, 255, 0);
        let c = Rgb8::new(0, 0, 255);
        assert!(fav.add(a));
        assert!(fav.add(b));
        assert!(!fav.add(a)); // 重复色拒绝，顺序不变
        assert_eq!(fav.items(), &[b, a]);
        assert!(fav.add(c)); // 淘汰 a
        assert_eq!(fav.items(), &[c, b]);
        assert!(fav.remove(c));
        assert_eq!(fav.len(), 1);
    }

    #[test]
    fn favorites_default_capacity_and_csv() {
        let mut fav = Favorites::default();
        for i in 0..20u8 {
            fav.add(Rgb8::new(i, i, i));
        }
        assert_eq!(fav.len(), FAVORITES_CAPACITY);
        let csv = fav.to_csv();
        assert_eq!(Favorites::from_csv(&csv).items(), fav.items());
    }
}
