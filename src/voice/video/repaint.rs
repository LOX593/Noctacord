//! Wake the video UI without coupling the receiver to the UI context lock.
use std::time::{Duration, Instant};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}};

#[derive(Default)]
struct WakeStats {
    max_us: AtomicU64,
    slow: AtomicU64,
}

#[derive(Clone)]
pub struct Repaint {
    ctx: egui::Context,
    pending: Option<SyncSender<()>>,
    stats: Arc<WakeStats>,
}

impl Repaint {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let wake = ctx.clone();
        let stats = Arc::new(WakeStats::default());
        let measured = stats.clone();
        let started = std::thread::Builder::new().name("noctacord-video-repaint".into()).spawn(move || {
            while rx.recv().is_ok() {
                // One pending notification covers all frames already published.
                while rx.try_recv().is_ok() {}
                let start = Instant::now();
                wake.request_repaint_after_for(Duration::from_millis(1), egui::ViewportId::ROOT);
                let us = start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
                measured.max_us.fetch_max(us, Relaxed);
                if us >= 16_000 { measured.slow.fetch_add(1, Relaxed); }
            }
        });
        let pending = match started {
            Ok(_) => Some(tx),
            Err(error) => {
                eprintln!("video: could not start the UI wake thread: {error}");
                None
            }
        };
        Self { ctx, pending, stats }
    }
    pub fn request(&self) {
        if let Some(pending) = &self.pending {
            if matches!(pending.try_send(()), Err(mpsc::TrySendError::Disconnected(_))) {
                self.ctx.request_repaint_after_for(Duration::from_millis(1), egui::ViewportId::ROOT);
            } // Full = a wake is already pending; never wait or grow a queue per frame.
        } else {
            self.ctx.request_repaint_after_for(Duration::from_millis(1), egui::ViewportId::ROOT);
        }
    }

    pub fn statistics(&self) -> (f32, u64) {
        (self.stats.max_us.load(Relaxed) as f32 / 1000.0, self.stats.slow.load(Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_busy_ui_cannot_block_video_wakes() {
        let ctx = egui::Context::default();
        let repaint = Repaint::new(ctx.clone());
        let (done, finished) = mpsc::channel();
        let mut worker = None;
        ctx.data_mut(|_| {
            worker = Some(std::thread::spawn(move || {
                for _ in 0..20_000 { repaint.request(); }
                let _ = done.send(());
            }));
            assert!(finished.recv_timeout(Duration::from_millis(200)).is_ok(), "receiver waited for the UI context lock");
        });
        worker.unwrap().join().unwrap();
    }

    #[test]
    fn an_unlocked_ui_eventually_receives_the_wake() {
        let ctx = egui::Context::default();
        for _ in 0..3 { ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear(); }
        assert!(!ctx.has_requested_repaint());
        let repaint = Repaint::new(ctx.clone());
        repaint.request();
        let start = std::time::Instant::now();
        while !ctx.has_requested_repaint() {
            assert!(start.elapsed() < Duration::from_secs(1));
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
