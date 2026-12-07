#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    P360,
    P480,
    P720,
    P1080,
    P1440,
}

impl Resolution {
    pub fn size(self) -> (u32, u32) {
        match self {
            Resolution::P360 => (640, 360),
            Resolution::P480 => (854, 480),
            Resolution::P720 => (1280, 720),
            Resolution::P1080 => (1920, 1080),
            Resolution::P1440 => (2560, 1440),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StreamConfig {
    pub monitor_index: usize,
    pub resolution: Resolution,
    pub fps: u32,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            monitor_index: 1,
            resolution: Resolution::P1080,
            fps: 60,
        }
    }
}
