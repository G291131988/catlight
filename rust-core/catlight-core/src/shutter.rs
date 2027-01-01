//! 延时拍摄 + 单拍/三连拍状态机。
//!
//! 观测行为对齐：
//! - 延时档位循环 `0 -> 3 -> 5 -> 8 -> 0` 秒（存储键 TAKE_PIC_DELAY_TIME）。
//! - 连拍档位为单拍(1) / 三连拍(3) 切换（存储键 TAKE_PIC_LIANPAI_TIME）。
//! - 倒计时由 `CountDownTimer(delay*1000, 1000)` 驱动，每 tick 显示 `remaining/1000 + 1` 秒并播放 beep，
//!   到点后触发拍照并播放 beep_hi。
//! - 连拍的下一张由拍照完成回调 `cameraFinishSucess` 异步触发；本状态机用
//!   `burst_interval_ms` 作为确定性近似，便于离线测试与 JNI 驱动。

/// 观测到的延时档位（秒）。
pub const DELAY_STEPS: [u8; 4] = [0, 3, 5, 8];

/// 点击延时按钮后的下一个档位。
pub fn next_delay_step(current: u8) -> u8 {
    match DELAY_STEPS.iter().position(|&v| v == current) {
        Some(i) => DELAY_STEPS[(i + 1) % DELAY_STEPS.len()],
        None => DELAY_STEPS[0],
    }
}

/// 将任意延时值吸附到最近的合法档位。
pub fn nearest_delay_step(value: u8) -> u8 {
    DELAY_STEPS
        .iter()
        .copied()
        .min_by_key(|&step| (value as i16 - step as i16).abs())
        .unwrap_or(0)
}

/// 单拍 / 三连拍档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstMode {
    Single,
    Triple,
}

impl BurstMode {
    pub fn count(self) -> u8 {
        match self {
            BurstMode::Single => 1,
            BurstMode::Triple => 3,
        }
    }

    pub fn from_count(count: u8) -> Self {
        if count >= 3 { BurstMode::Triple } else { BurstMode::Single }
    }
}

/// 倒计时 UI 上显示的秒数，与 `CountDownTimer.onTick` 的 `remaining/1000 + 1` 一致。
pub fn countdown_display_second(remaining_ms: u64) -> u64 {
    remaining_ms / 1000 + 1
}

/// 快门参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShutterConfig {
    /// 延时秒数，限定在 DELAY_STEPS = {0, 3, 5, 8}。
    pub delay_secs: u8,
    /// 连拍张数，观测值为 1（单拍）或 3（三连拍）。
    pub burst_count: u8,
    /// 连拍模拟间隔毫秒（clean-room 确定性近似）。
    pub burst_interval_ms: u64,
}

impl Default for ShutterConfig {
    fn default() -> Self {
        Self {
            delay_secs: 0,
            burst_count: 1,
            burst_interval_ms: 600,
        }
    }
}

impl ShutterConfig {
    pub fn validated(mut self) -> Self {
        self.delay_secs = nearest_delay_step(self.delay_secs);
        self.burst_count = self.burst_count.clamp(1, 3);
        self.burst_interval_ms = self.burst_interval_ms.max(50);
        self
    }

    pub fn burst_mode(&self) -> BurstMode {
        BurstMode::from_count(self.burst_count)
    }
}

/// 快门状态机发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShutterEvent {
    /// 倒计时更新，remaining_ms 为剩余毫秒。
    Countdown { remaining_ms: u64 },
    /// 触发第 `index` 张（从 1 开始）拍摄。
    Capture { index: u8 },
    /// 全部拍摄完成。
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShutterState {
    Idle,
    Counting { remaining_ms: u64 },
    Burst { index: u8, wait_ms: u64 },
    Finished,
}

/// 确定性快门计时器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shutter {
    pub config: ShutterConfig,
    pub state: ShutterState,
}

impl Shutter {
    pub fn new(config: ShutterConfig) -> Self {
        Self {
            config: config.validated(),
            state: ShutterState::Idle,
        }
    }

    pub fn start(&mut self) {
        self.state = ShutterState::Counting {
            remaining_ms: self.config.delay_secs as u64 * 1000,
        };
    }

    pub fn cancel(&mut self) {
        self.state = ShutterState::Idle;
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.state, ShutterState::Idle)
    }

    /// 推进 `elapsed_ms` 毫秒，返回按时间顺序发生的事件。
    pub fn tick(&mut self, elapsed_ms: u64) -> Vec<ShutterEvent> {
        let mut events = Vec::new();
        let mut budget = elapsed_ms;
        loop {
            match self.state {
                ShutterState::Idle | ShutterState::Finished => break,
                ShutterState::Counting { remaining_ms } => {
                    if budget < remaining_ms {
                        let left = remaining_ms - budget;
                        self.state = ShutterState::Counting { remaining_ms: left };
                        events.push(ShutterEvent::Countdown { remaining_ms: left });
                        break;
                    }
                    budget -= remaining_ms;
                    events.push(ShutterEvent::Countdown { remaining_ms: 0 });
                    events.push(ShutterEvent::Capture { index: 1 });
                    if self.config.burst_count <= 1 {
                        self.state = ShutterState::Finished;
                        events.push(ShutterEvent::Finished);
                        break;
                    }
                    self.state = ShutterState::Burst {
                        index: 1,
                        wait_ms: self.config.burst_interval_ms,
                    };
                }
                ShutterState::Burst { index, wait_ms } => {
                    if budget < wait_ms {
                        self.state = ShutterState::Burst {
                            index,
                            wait_ms: wait_ms - budget,
                        };
                        break;
                    }
                    budget -= wait_ms;
                    let next = index + 1;
                    events.push(ShutterEvent::Capture { index: next });
                    if next >= self.config.burst_count {
                        self.state = ShutterState::Finished;
                        events.push(ShutterEvent::Finished);
                        break;
                    }
                    self.state = ShutterState::Burst {
                        index: next,
                        wait_ms: self.config.burst_interval_ms,
                    };
                }
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_steps_cycle() {
        assert_eq!(DELAY_STEPS, [0, 3, 5, 8]);
        assert_eq!(next_delay_step(0), 3);
        assert_eq!(next_delay_step(3), 5);
        assert_eq!(next_delay_step(5), 8);
        assert_eq!(next_delay_step(8), 0);
        assert_eq!(nearest_delay_step(7), 8);
        assert_eq!(nearest_delay_step(99), 8);
    }

    #[test]
    fn zero_delay_single_shot_fires_immediately() {
        let mut s = Shutter::new(ShutterConfig::default());
        s.start();
        assert_eq!(s.tick(0), vec![
            ShutterEvent::Countdown { remaining_ms: 0 },
            ShutterEvent::Capture { index: 1 },
            ShutterEvent::Finished,
        ]);
    }

    #[test]
    fn delay_and_three_burst_timeline() {
        let cfg = ShutterConfig {
            delay_secs: 3,
            burst_count: 3,
            burst_interval_ms: 600,
        };
        let mut s = Shutter::new(cfg);
        assert_eq!(s.config.burst_mode(), BurstMode::Triple);
        s.start();
        assert_eq!(s.tick(1000), vec![ShutterEvent::Countdown { remaining_ms: 2000 }]);
        assert_eq!(countdown_display_second(2000), 3);
        assert_eq!(s.tick(2000), vec![
            ShutterEvent::Countdown { remaining_ms: 0 },
            ShutterEvent::Capture { index: 1 },
        ]);
        assert_eq!(s.tick(599), vec![]);
        assert_eq!(s.tick(1), vec![ShutterEvent::Capture { index: 2 }]);
        assert_eq!(s.tick(600), vec![
            ShutterEvent::Capture { index: 3 },
            ShutterEvent::Finished,
        ]);
        assert_eq!(s.state, ShutterState::Finished);
    }

    #[test]
    fn delay_bounds_and_cancel() {
        let mut s = Shutter::new(ShutterConfig {
            delay_secs: 6,
            burst_count: 99,
            ..Default::default()
        });
        assert_eq!(s.config.delay_secs, 5);
        assert_eq!(s.config.burst_count, 3);
        s.start();
        s.cancel();
        assert!(s.is_idle());
        assert!(s.tick(100_000).is_empty());
    }

    #[test]
    fn large_tick_crosses_entire_sequence() {
        let mut s = Shutter::new(ShutterConfig {
            delay_secs: 3,
            burst_count: 3,
            burst_interval_ms: 600,
        });
        s.start();
        let evs = s.tick(10_000);
        let captures: Vec<u8> = evs.iter().filter_map(|e| match e {
            ShutterEvent::Capture { index } => Some(*index),
            _ => None,
        }).collect();
        assert_eq!(captures, vec![1, 2, 3]);
        assert_eq!(evs.last(), Some(&ShutterEvent::Finished));
    }
}
