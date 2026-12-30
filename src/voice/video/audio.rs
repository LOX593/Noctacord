//! Independent stream playback controls and Windows process-loopback capture.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Capture;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub volume: u16,
    pub muted: bool,
    pub duck: bool,
    pub attenuation: u16,
}

pub struct StreamAudio {
    settings: AtomicU32,
    active: AtomicBool,
}

impl Default for StreamAudio {
    fn default() -> Self {
        Self { settings: AtomicU32::new(100 | (1 << 10) | (50 << 16)), active: AtomicBool::new(true) }
    }
}

impl StreamAudio {
    pub fn settings(&self) -> Settings {
        let s = self.settings.load(Relaxed);
        Settings { volume: (s & 255) as u16, muted: s & (1 << 9) != 0, duck: s & (1 << 10) != 0, attenuation: (s >> 16) as u16 }
    }

    pub fn set(&self, s: Settings) {
        self.settings.store(u32::from(s.volume.min(200)) | (u32::from(s.muted) << 9) | (u32::from(s.duck) << 10) | (u32::from(s.attenuation.min(100)) << 16), Relaxed);
    }

    pub fn gain(&self, talking: bool) -> f32 {
        let s = self.settings();
        if s.muted || !self.active.load(Relaxed) { return 0.0; }
        let volume = f32::from(s.volume) / 100.0;
        volume * if s.duck && talking { 1.0 - f32::from(s.attenuation) / 100.0 } else { 1.0 }
    }

    pub fn end(&self) { self.active.store(false, Relaxed); }
    pub fn active(&self) -> bool { self.active.load(Relaxed) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stream_volume_mute_and_duck_are_independent() {
        let a = StreamAudio::default();
        let b = StreamAudio::default();
        assert_eq!((a.gain(false), a.gain(true)), (1.0, 0.5));
        a.set(Settings { volume: 200, muted: false, duck: true, attenuation: 75 });
        assert_eq!((a.gain(false), a.gain(true), b.gain(false)), (2.0, 0.5, 1.0));
        a.set(Settings { muted: true, ..a.settings() });
        assert_eq!(a.gain(false), 0.0);
        b.end();
        assert_eq!(b.gain(false), 0.0);
    }
}
