//! 滤镜档位与拍照比例元数据（干净室：仅记录功能枚举与尺寸计算，不含任何着色器/资源）。
//!
//! 观测来源：`FilterTypeManager.types`、`FilterManager`、`RatioManager`。

/// `FilterTypeManager.types` 中的 10 个滤镜档位顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterId {
    Normal,
    Hudson,
    Beauty3,
    SkinWhiten,
    Cool,
    Healthy,
    OldPostcard,
    Spark,
    Crayon,
    Sketch,
}

impl FilterId {
    pub const ALL: [FilterId; 10] = [
        FilterId::Normal,
        FilterId::Hudson,
        FilterId::Beauty3,
        FilterId::SkinWhiten,
        FilterId::Cool,
        FilterId::Healthy,
        FilterId::OldPostcard,
        FilterId::Spark,
        FilterId::Crayon,
        FilterId::Sketch,
    ];

    /// 与 `SPUtil.FILTER_NAME` 持久化的枚举名一致。
    pub const fn name(self) -> &'static str {
        match self {
            FilterId::Normal => "NORMAL",
            FilterId::Hudson => "HUDSON",
            FilterId::Beauty3 => "BEAUTY3",
            FilterId::SkinWhiten => "SKINWHITEN",
            FilterId::Cool => "COOL",
            FilterId::Healthy => "HEALTHY",
            FilterId::OldPostcard => "OLDPOSTCARD",
            FilterId::Spark => "SPARK",
            FilterId::Crayon => "CRAYON",
            FilterId::Sketch => "SKETCH",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|f| f.name() == name)
    }

    pub const fn index(self) -> usize {
        match self {
            FilterId::Normal => 0,
            FilterId::Hudson => 1,
            FilterId::Beauty3 => 2,
            FilterId::SkinWhiten => 3,
            FilterId::Cool => 4,
            FilterId::Healthy => 5,
            FilterId::OldPostcard => 6,
            FilterId::Spark => 7,
            FilterId::Crayon => 8,
            FilterId::Sketch => 9,
        }
    }
}

/// 拍照画幅比例：对应 `TAKE_PIC_RATIO` 的 1..=4 循环档位，默认 2 (4:3)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AspectRatio {
    Square,
    Ratio4By3,
    Ratio16By9,
    FullScreen,
}

impl AspectRatio {
    pub const ALL: [AspectRatio; 4] = [
        AspectRatio::Square,
        AspectRatio::Ratio4By3,
        AspectRatio::Ratio16By9,
        AspectRatio::FullScreen,
    ];

    pub fn from_code(code: u8) -> Self {
        match code {
            1 => AspectRatio::Square,
            3 => AspectRatio::Ratio16By9,
            4 => AspectRatio::FullScreen,
            _ => AspectRatio::Ratio4By3,
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            AspectRatio::Square => 1,
            AspectRatio::Ratio4By3 => 2,
            AspectRatio::Ratio16By9 => 3,
            AspectRatio::FullScreen => 4,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            AspectRatio::Square => AspectRatio::Ratio4By3,
            AspectRatio::Ratio4By3 => AspectRatio::Ratio16By9,
            AspectRatio::Ratio16By9 => AspectRatio::FullScreen,
            AspectRatio::FullScreen => AspectRatio::Square,
        }
    }

    /// 与 `RatioManager.setCameraRatio` 一致的预览高度计算（整数除法）。
    pub fn height_for_width(self, width: u32, screen_width: u32, screen_height: u32) -> u32 {
        match self {
            AspectRatio::Square => width,
            AspectRatio::Ratio4By3 => width * 4 / 3,
            AspectRatio::Ratio16By9 => width * 16 / 9,
            AspectRatio::FullScreen => {
                let sw = screen_width.max(1);
                let sh = screen_height.max(1);
                width * (sh / 4) / (sw / 4).max(1)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_names_roundtrip() {
        assert_eq!(FilterId::ALL.len(), 10);
        for f in FilterId::ALL {
            assert_eq!(FilterId::from_name(f.name()), Some(f));
            assert_eq!(FilterId::ALL[f.index()], f);
        }
        assert_eq!(FilterId::from_name("UNKNOWN"), None);
    }

    #[test]
    fn aspect_ratio_cycle_and_height() {
        assert_eq!(AspectRatio::Ratio4By3.next(), AspectRatio::Ratio16By9);
        assert_eq!(AspectRatio::FullScreen.next(), AspectRatio::Square);
        assert_eq!(AspectRatio::Square.height_for_width(300, 1080, 2400), 300);
        assert_eq!(AspectRatio::Ratio4By3.height_for_width(300, 1080, 2400), 400);
        assert_eq!(AspectRatio::Ratio16By9.height_for_width(300, 1080, 2400), 533);
        assert_eq!(AspectRatio::FullScreen.height_for_width(270, 1080, 2400), 600);
    }
}
