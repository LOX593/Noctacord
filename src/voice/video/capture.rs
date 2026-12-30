//! Capture and the send pipeline: camera through Media Foundation (`windows` 0.62,
//! `IMFSourceReader`, NV12 out; `capture/camera.rs`), monitors/windows through `windows-capture`
//! 2.0 (Windows Graphics Capture, BGRA, cursor on, border off where allowed;
//! `capture/screen.rs`), frame pacing to `SendLimits::fps`, and the "rustcord-video-tx" thread:
//! capture → `codec::fit_within` / `codec::to_i420` → `codec::Encoder` → `EncodedFrame`s for the
//! transport (+ my own preview when shown).
//!
//! OWNERSHIP: capture engineer. Keep the pub signatures (stream.rs uses them). Add `windows`
//! features in Cargo.toml as needed (same 0.62.2, no new crate).
//!
//! Rules: a device or capture session is open only between `start` (a user's StartCamera /
//! StartScreenShare) and dropping its `Sending`; nothing is captured otherwise. Frames beyond
//! `fps` are dropped before conversion; at most `ENCODED_QUEUE` encoded frames wait. Non-Windows
//! builds: every function returns an error.
#![cfg_attr(not(windows), allow(dead_code, unused_imports, reason = "the capture sources exist on Windows only"))]

#[cfg(windows)]
mod camera;
#[cfg(windows)]
mod screen;

use super::codec::{self, Encoder, I420};
use super::{CameraInfo, ENCODED_QUEUE, EncodedFrame, FrameWriter, MonitorInfo, RawFrame, ScreenSource, SendLimits, StreamKind, VideoSend, WindowInfo, lock};
use openh264::formats::YUVSource;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;

#[cfg(not(windows))]
const UNSUPPORTED: &str = "Video capture is only available on Windows.";
/// Camera and screen share sending work here (Windows only for now: Linux needs PipeWire /
/// V4L2, macOS ScreenCaptureKit / AVFoundation). The UI disables those controls otherwise;
/// watching others' video works everywhere.
pub const SUPPORTED: bool = cfg!(windows);
/// Tooltips of the disabled controls.
pub const NO_CAMERA: &str = if cfg!(target_os = "macos") { "Camera isn't available on macOS yet." } else { "Camera isn't available on Linux yet." };
pub const NO_SHARE: &str = if cfg!(target_os = "macos") { "Screen sharing isn't available on macOS yet." } else { "Screen sharing isn't available on Linux yet." };
pub const NO_VIDEO_CALL: &str = if cfg!(target_os = "macos") { "Video calls aren't available on macOS yet." } else { "Video calls aren't available on Linux yet." };
/// The transport dropped its end (its connection ended) while I was still capturing.
const CLOSED: &str = "The video connection closed.";
/// A resized window's new size must hold this long before the encoder restarts at it (each
/// restart begins with a keyframe); meanwhile frames are stretched into the running size.
const RESIZE_SETTLE: Duration = Duration::from_millis(500);

/// What to capture.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// `CameraInfo::id`; None = the first camera. Sent as `StreamKind::Camera`.
    Camera { device: Option<String> },
    /// Sent as `StreamKind::Screen`.
    Screen(ScreenSource),
}

/// Cameras. Blocking (COM / MF enumeration): call from `spawn_blocking`.
pub fn list_cameras() -> Result<Vec<CameraInfo>, String> {
    #[cfg(windows)]
    {
        camera::list()
    }
    #[cfg(not(windows))]
    {
        Err(UNSUPPORTED.into())
    }
}

/// Monitors and shareable top-level windows (visible, titled, not ours). Blocking.
pub fn list_screen_sources() -> Result<(Vec<MonitorInfo>, Vec<WindowInfo>), String> {
    #[cfg(windows)]
    {
        screen::list()
    }
    #[cfg(not(windows))]
    {
        Err(UNSUPPORTED.into())
    }
}

/// A running capture + encode thread. Dropping it releases the device / closes the capture
/// session and ends the thread; the transport then sees `VideoSend::frames` close.
pub struct Sending {
    /// Never sent on: dropping it disconnects the thread's `Stop`.
    _stop: std_mpsc::Sender<()>,
    /// Set on drop, before `_stop` disconnects: the pipeline hands out no frame after it.
    stopped: Arc<AtomicBool>,
    preview: Arc<Mutex<Option<FrameWriter>>>,
}

impl Drop for Sending {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
    }
}

impl Sending {
    /// Also write each (scaled) frame to my own preview tile, or stop doing so (`None`).
    pub fn set_preview(&self, preview: Option<FrameWriter>) {
        *lock(&self.preview) = preview;
    }
}

/// Start capturing `source` within `limits`, paced to `limits.fps`. Returns at once with the
/// transport half; opening the device happens on the thread. When capture stops by itself
/// (no such camera, device unplugged, window closed) the thread calls `failed` once with
/// user-facing text and ends; the manager then turns the video off and tells the UI.
pub fn start(source: Source, limits: SendLimits, failed: impl FnOnce(String) + Send + 'static) -> Result<(Sending, VideoSend), String> {
    #[cfg(not(windows))]
    {
        let _ = (source, limits, failed);
        Err(UNSUPPORTED.into())
    }
    #[cfg(windows)]
    {
        let kind = match source {
            Source::Camera { .. } => StreamKind::Camera,
            Source::Screen(_) => StreamKind::Screen,
        };
        let (tx, frames) = mpsc::channel(ENCODED_QUEUE);
        let keyframe = Arc::new(AtomicBool::new(false));
        let preview = Arc::new(Mutex::new(None));
        let (stop_tx, stop_rx) = std_mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let pipe = Pipeline::new(limits, kind, tx, keyframe.clone(), preview.clone(), stopped.clone());
        let stop = Stop(stop_rx, stopped.clone());
        std::thread::Builder::new()
            .name("rustcord-video-tx".into())
            .spawn(move || {
                let result = match source {
                    Source::Camera { device } => camera::run(device.as_deref(), pipe, &stop),
                    Source::Screen(screen) => screen::run(screen, pipe, &stop),
                };
                finish(result, &stop, failed);
            })
            .map_err(|_| "Could not start video.".to_string())?;
        Ok((Sending { _stop: stop_tx, stopped, preview }, VideoSend { kind, limits, frames, keyframe }))
    }
}

/// The capture thread's side of `Sending`: its channel (to wait on) and its `stopped` flag.
struct Stop(std_mpsc::Receiver<()>, Arc<AtomicBool>);

impl Stop {
    /// `Sending` was dropped: the user (or the call's end) stopped this capture.
    fn requested(&self) -> bool {
        self.1.load(Ordering::Acquire) || matches!(self.0.try_recv(), Err(std_mpsc::TryRecvError::Disconnected))
    }
}

/// End of the capture thread: report a failure, unless the capture was stopped on purpose.
fn finish(result: Result<(), String>, stop: &Stop, failed: impl FnOnce(String)) {
    if let Err(reason) = result
        && !stop.requested()
    {
        failed(reason);
    }
}

/// Drops frames beyond `fps`. A frame up to a quarter interval early still counts, so a source
/// running at exactly `fps` keeps its rate despite jitter.
struct Pacer {
    interval: Duration,
    next: Option<Instant>,
}

impl Pacer {
    fn new(fps: u32) -> Pacer {
        Pacer { interval: Duration::from_secs(1) / fps.max(1), next: None }
    }

    fn due(&mut self, now: Instant) -> bool {
        if let Some(next) = self.next
            && now + self.interval / 4 < next
        {
            return false;
        }
        // On schedule: keep the cadence. More than a frame late: restart from now.
        let base = self.next.filter(|&n| now < n + self.interval).unwrap_or(now);
        self.next = Some(base + self.interval);
        true
    }
}

/// Scale, convert, preview, encode and queue captured frames (runs on the capture thread).
struct Pipeline {
    limits: SendLimits,
    screen: bool,
    pacer: Pacer,
    tx: mpsc::Sender<EncodedFrame>,
    keyframe: Arc<AtomicBool>,
    preview: Arc<Mutex<Option<FrameWriter>>>,
    /// The encoder and the last converted picture (send size), from the first frame on.
    enc: Option<(Encoder, Arc<I420>)>,
    /// A different send size than the encoder's and since when frames have it (`RESIZE_SETTLE`).
    pending_size: Option<((u32, u32), Instant)>,
    send_pacer: Pacer,
    last_preview: Option<Instant>,
    preview_tx: Option<std_mpsc::SyncSender<(Arc<I420>, FrameWriter, Instant)>>,
    /// `Sending` was dropped: nothing more goes to the transport.
    stopped: Arc<AtomicBool>,
}

impl Pipeline {
    fn new(
        limits: SendLimits,
        kind: StreamKind,
        tx: mpsc::Sender<EncodedFrame>,
        keyframe: Arc<AtomicBool>,
        preview: Arc<Mutex<Option<FrameWriter>>>,
        stopped: Arc<AtomicBool>,
    ) -> Pipeline {
        let screen = kind == StreamKind::Screen;
        Pipeline { limits, screen, pacer: Pacer::new(limits.fps), tx, keyframe, preview, enc: None, pending_size: None, send_pacer: Pacer::new(limits.fps), last_preview: None, preview_tx: None, stopped }
    }

    /// The transport is gone or the user stopped this capture.
    fn closed(&self) -> bool {
        self.tx.is_closed() || self.stopped.load(Ordering::Acquire)
    }

    /// Whether a frame arriving now is used: paced to `fps` and only while the transport has
    /// room. Otherwise the caller drops it before any copy or conversion.
    fn due(&mut self, now: Instant) -> Result<bool, String> {
        if self.closed() {
            return Err(CLOSED.into());
        }
        Ok(self.tx.capacity() > 0 && self.pacer.due(now))
    }

    /// A frame `due` accepted.
    fn push(&mut self, frame: &RawFrame<'_>, now: Instant) -> Result<(), String> {
        self.stage(frame, now)?;
        self.send_pacer.due(now);
        self.encode(now)
    }

    /// Update the latest picture independently of the screen sender's fixed cadence.
    fn stage(&mut self, frame: &RawFrame<'_>, now: Instant) -> Result<(), String> {
        let (w, h) = codec::fit_within(frame.width, frame.height, self.limits.max_width, self.limits.max_height);
        let restart = self.prepare(w, h, now)?;
        if let Some((_, picture)) = &mut self.enc {
            codec::to_i420(frame, Arc::make_mut(picture));
        }
        self.preview(now, restart);
        Ok(())
    }

    /// WGC converts on its own thread; the sender only swaps completed pictures.
    fn stage_converted(&mut self, mut captured: Arc<I420>, now: Instant) -> Result<Arc<I420>, String> {
        let (w, h) = captured.dimensions();
        let restart = self.prepare(w as u32, h as u32, now)?;
        if let Some((_, picture)) = &mut self.enc {
            // During a drag-resize keep sending the old size until RESIZE_SETTLE.
            if picture.dimensions() != (w, h) { return Ok(captured); }
            std::mem::swap(picture, &mut captured);
        }
        self.preview(now, restart);
        Ok(captured)
    }

    fn prepare(&mut self, w: u32, h: u32, now: Instant) -> Result<bool, String> {
        let restart = match &self.enc {
            None => true,
            Some((_, picture)) if picture.dimensions() == (w as usize, h as usize) => {
                self.pending_size = None;
                false
            }
            // A resized window: only once the new size held (a drag-resize changes it per frame).
            Some(_) => {
                let since = self.pending_size.filter(|p| p.0 == (w, h)).map_or(now, |p| p.1);
                self.pending_size = Some(((w, h), since));
                now >= since + RESIZE_SETTLE
            }
        };
        if restart {
            // A new encoder, whose first frame is a keyframe.
            self.enc = Some((Encoder::new(w, h, self.limits, self.screen)?, Arc::new(I420::new(w, h))));
            self.pending_size = None;
        }
        Ok(restart)
    }

    fn preview(&mut self, now: Instant, restart: bool) {
        let Some((_, picture)) = &self.enc else { return };
        let (w, h) = picture.dimensions();
        let (w, h) = (w as u32, h as u32);
        let preview_interval = self.pacer.interval;
        if (!self.screen || self.limits.fps <= 30 || restart
            || self.last_preview.is_none_or(|last| now + self.pacer.interval / 4 >= last + preview_interval))
            && let Some(preview) = lock(&self.preview).as_ref().cloned()
        {
            if self.screen {
                let sender = self.preview_tx.get_or_insert_with(|| {
                    let (tx, rx) = std_mpsc::sync_channel::<(Arc<I420>, FrameWriter, Instant)>(1);
                    let stopped = self.stopped.clone();
                    let _ = std::thread::Builder::new().name("rustcord-preview".into()).spawn(move || {
                        while let Ok((picture, preview, captured)) = rx.recv() {
                            if stopped.load(Ordering::Acquire) { break; }
                            if captured.elapsed() > Duration::from_millis(200) { continue; }
                            let (w, h) = picture.dimensions();
                            let size = preview.preview_size(w as u32, h as u32);
                            preview.write(size.0, size.1, |rgba| codec::i420_to_rgba(picture.as_ref(), size, rgba));
                        }
                    });
                    tx
                });
                let _ = sender.try_send((picture.clone(), preview, now));
            } else {
                preview.write(w, h, |rgba| codec::i420_to_rgba(picture.as_ref(), (w, h), rgba));
            }
            self.last_preview = Some(now);
        }
    }

    /// Windows only delivers changed pictures. Send the latest one every frame interval,
    /// including a static screen; encoding runs on the supervisor, not the WGC callback.
    fn repeat(&mut self, now: Instant) -> Result<(), String> {
        if self.closed() {
            return Err(CLOSED.into());
        }
        if self.enc.is_some() && self.tx.capacity() > 0 && self.send_pacer.due(now) { self.encode(now) } else { Ok(()) }
    }

    fn next_tick(&self, now: Instant) -> Duration {
        if self.tx.capacity() == 0 { return Duration::from_millis(1); }
        self.send_pacer.next.map_or(Duration::from_millis(1), |next| next.saturating_duration_since(now)).min(Duration::from_millis(100))
    }

    fn encode(&mut self, now: Instant) -> Result<(), String> {
        let Some((encoder, picture)) = &mut self.enc else {
            return Ok(());
        };
        let keyframe = self.keyframe.swap(false, Ordering::AcqRel);
        let encoded = encoder.encode(picture.as_ref(), keyframe, now)?;
        if self.stopped.load(Ordering::Acquire) {
            return Err(CLOSED.into()); // stopped meanwhile: a frame captured after Stop is never sent
        }
        match encoded {
            Some(frame) => match self.tx.try_send(frame) {
                Ok(()) => {
                    if let Some(preview) = lock(&self.preview).as_ref() {
                        let (w, h) = picture.dimensions();
                        preview.encoded(w as u32, h as u32);
                    }
                }
                // A lost frame breaks the reference chain: the next one must be a keyframe.
                Err(TrySendError::Full(_)) => self.keyframe.store(true, Ordering::Release),
                Err(TrySendError::Closed(_)) => return Err(CLOSED.into()),
            },
            // Skipped by the rate control: keep the keyframe request for the next frame.
            None if keyframe => self.keyframe.store(true, Ordering::Release),
            None => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_preview(frames: &super::super::VideoFrames, key: &super::super::VideoKey, size: [usize; 2]) {
        let start = Instant::now();
        while !frames.latest(key).is_some_and(|(_, image)| image.size == size) {
            assert!(start.elapsed() < Duration::from_secs(3), "preview did not arrive: {size:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_busy_interface_cannot_block_screen_encoding() {
        use super::super::{VideoFrames, VideoKey, PixelFormat};
        let ctx = egui::Context::default();
        let frames = VideoFrames::new(ctx.clone());
        let preview = Arc::new(Mutex::new(frames.writer(VideoKey::Stream("busy-ui".into()))));
        let (tx, _rx) = mpsc::channel(ENCODED_QUEUE);
        let mut pipe = Some(Pipeline::new(SendLimits::screen(60, 360), StreamKind::Screen, tx, Arc::default(), preview, Arc::default()));
        let (done, result) = std_mpsc::channel();
        let mut worker = None;
        ctx.data_mut(|_| {
            let Some(mut pipe) = pipe.take() else { return };
            let done = done.clone();
            worker = Some(std::thread::spawn(move || {
                let data = vec![100; 128 * 72 * 4];
                let raw = RawFrame { width: 128, height: 72, stride: 128 * 4, format: PixelFormat::Bgra, data: &data };
                let result = pipe.push(&raw, Instant::now());
                done.send(result).unwrap();
            }));
            assert!(result.recv_timeout(Duration::from_secs(1)).unwrap().is_ok(), "encoding must finish while the UI is busy");
        });
        worker.unwrap().join().unwrap();
    }

    #[test]
    #[ignore = "release-only end-to-end capture pipeline measurement"]
    fn screen_pipeline_throughput() {
        use crate::voice::video::{PixelFormat, VideoFrames, VideoKey};
        for (width, height) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let frames = VideoFrames::default();
            let preview = Arc::new(Mutex::new(frames.writer(VideoKey::Stream("bench".into()))));
            let (tx, mut rx) = mpsc::channel(ENCODED_QUEUE);
            let mut pipe = Pipeline::new(SendLimits::screen(60, 1080), StreamKind::Screen, tx, Arc::default(), preview, Arc::default());
            let mut data: Vec<_> = (0..width * height).flat_map(|n| [(n % 255) as u8, (n / width % 255) as u8, ((n / 64) % 255) as u8, 255]).collect();
            let t = Instant::now();
            let mut elapsed = Duration::ZERO;
            let mut count = 0;
            for n in 0..120 {
                data.rotate_left(32);
                let now = t + Duration::from_nanos(n * 1_000_000_000 / 60);
                let begin = Instant::now();
                pipe.push(&RawFrame { width: width as u32, height: height as u32, stride: width * 4, format: PixelFormat::Bgra, data: &data }, now).unwrap();
                elapsed += begin.elapsed();
                if rx.try_recv().is_ok() { count += 1; }
            }
            eprintln!("{width}×{height} → 1080p60 including preview: {count}/120 frames, {:.2}ms/frame", elapsed.as_secs_f64() * 1000.0 / 120.0);
            assert_eq!(count, 120);
        }
    }

    /// Frames accepted in 10 s from a source at `hz` (alternating ±2 ms jitter) paced to `fps`.
    fn accepted(hz: u32, fps: u32) -> u32 {
        let start = Instant::now();
        let mut pacer = Pacer::new(fps);
        let period = Duration::from_secs(1) / hz;
        let jitter = Duration::from_millis(2);
        (1..hz * 10)
            .filter(|&i| {
                let t = start + period * i;
                pacer.due(if i % 2 == 0 { t + jitter } else { t - jitter })
            })
            .count() as u32
    }

    #[test]
    fn pacing_keeps_the_rate_and_drops_the_rest() {
        assert!((298..=301).contains(&accepted(30, 30)), "jitter must not halve a 30 Hz camera: {}", accepted(30, 30));
        assert!((298..=301).contains(&accepted(60, 30)), "{}", accepted(60, 30));
        assert!((598..=600).contains(&accepted(60, 60)), "a 60 Hz screen must keep its rate");
        assert!((598..=601).contains(&accepted(144, 60)), "a 144 Hz screen must deliver 60 FPS");
        assert!((298..=301).contains(&accepted(144, 30)), "{}", accepted(144, 30));
        assert!((248..=250).contains(&accepted(25, 30)), "slower sources pass unchanged: {}", accepted(25, 30));
        assert!((148..=151).contains(&accepted(60, 15)), "{}", accepted(60, 15));
        assert!((9..=11).contains(&accepted(60, 1)), "{}", accepted(60, 1));
    }

    #[test]
    fn pacing_restarts_after_a_stall() {
        let t0 = Instant::now();
        let mut pacer = Pacer::new(10);
        assert!(pacer.due(t0));
        assert!(!pacer.due(t0 + Duration::from_millis(50)));
        // 1 s without frames: the next one is due, and so is one 100 ms after it, not a burst.
        assert!(pacer.due(t0 + Duration::from_secs(1)));
        assert!(!pacer.due(t0 + Duration::from_millis(1010)));
        assert!(pacer.due(t0 + Duration::from_millis(1100)));
    }

    #[test]
    fn local_preview_is_smaller_without_reducing_the_encoded_stream() {
        use crate::voice::video::{PixelFormat, VideoFrames, VideoKey};
        let frames = VideoFrames::default();
        let key = VideoKey::Stream("memory-test".into());
        let preview = Arc::new(Mutex::new(frames.writer(key.clone())));
        frames.set_preview_size(&key, 1280, 720);
        let (tx, mut rx) = mpsc::channel(ENCODED_QUEUE);
        let mut pipe = Pipeline::new(SendLimits::screen(60, 1080), StreamKind::Screen, tx, Arc::default(), preview, Arc::default());
        let data = vec![100; 1920 * 1080 * 4];
        let raw = RawFrame { width: 1920, height: 1080, stride: 1920 * 4, format: PixelFormat::Bgra, data: &data };
        pipe.push(&raw, Instant::now()).unwrap();
        wait_preview(&frames, &key, [1280, 720]);
        assert_eq!(frames.statistics(&key, true).unwrap().0, [1920, 1080]);
        let frame = rx.try_recv().unwrap();
        let mut decoder = openh264::decoder::Decoder::new().unwrap();
        use openh264::formats::YUVSource;
        assert_eq!(decoder.decode(&frame.annexb).unwrap().unwrap().dimensions(), (1920, 1080));
        frames.set_preview_size(&key, 1920, 1080);
        pipe.push(&raw, Instant::now() + Duration::from_secs(1)).unwrap();
        wait_preview(&frames, &key, [1920, 1080]);
    }

    #[test]
    fn static_screen_sends_sixty_decodable_frames_per_second() {
        let (tx, mut rx) = mpsc::channel(ENCODED_QUEUE);
        let mut pipe = Pipeline::new(SendLimits::screen(60, 360), StreamKind::Screen, tx, Arc::default(), Arc::default(), Arc::default());
        let data = vec![120u8; 128 * 72 * 4];
        let raw = RawFrame { width: 128, height: 72, stride: 128 * 4, format: super::super::PixelFormat::Bgra, data: &data };
        let t0 = Instant::now();
        pipe.stage(&raw, t0).unwrap();
        let mut decoder = openh264::decoder::Decoder::new().unwrap();
        let mut count = 0;
        let mut t = t0;
        while t < t0 + pipe.pacer.interval * 120 {
            pipe.repeat(t).unwrap();
            if let Ok(frame) = rx.try_recv() {
                assert!(decoder.decode(&frame.annexb).unwrap().is_some());
                count += 1;
            }
            t += pipe.next_tick(t).max(Duration::from_micros(1));
        }
        assert_eq!(count, 120, "one captured picture still produces 60 actual H.264 frames per second");
        pipe.repeat(t0 + Duration::from_secs(10)).unwrap();
        assert!(rx.try_recv().is_ok());
        pipe.repeat(t0 + Duration::from_secs(10)).unwrap();
        assert!(rx.try_recv().is_err(), "a stall must not create a catch-up burst");
    }

    #[test]
    fn pipeline_scales_previews_and_answers_keyframe_requests() {
        use crate::model::Id;
        use crate::voice::video::{PixelFormat, VideoFrames, VideoKey};

        let (tx, mut rx) = mpsc::channel(ENCODED_QUEUE);
        let keyframe = Arc::new(AtomicBool::new(false));
        let preview = Arc::new(Mutex::new(None));
        let stopped = Arc::new(AtomicBool::new(false));
        let mut pipe = Pipeline::new(SendLimits::screen(10, 360), StreamKind::Screen, tx, keyframe.clone(), preview.clone(), stopped.clone());
        let frames = VideoFrames::default();
        let me = VideoKey::User(Id(1));
        *lock(&preview) = frames.writer(me.clone());

        let data = vec![200u8; 1280 * 720 * 4];
        let frame = RawFrame { width: 1280, height: 720, stride: 1280 * 4, format: PixelFormat::Bgra, data: &data };
        let t0 = Instant::now();
        assert!(pipe.due(t0).unwrap());
        pipe.push(&frame, t0).unwrap();
        let first = rx.try_recv().unwrap();
        assert!(first.keyframe && first.captured == t0);
        wait_preview(&frames, &me, [640, 360]);
        assert!(!pipe.due(t0 + Duration::from_millis(20)).unwrap(), "beyond fps");

        // A keyframe request on a static screen is answered once a frame interval has passed
        // (openh264's rate control may skip a try; the request then stays).
        keyframe.store(true, Ordering::Release);
        pipe.repeat(t0 + Duration::from_millis(50)).unwrap();
        assert!(rx.try_recv().is_err());
        let mut t = t0;
        let repeated = (1..10).find_map(|n| {
            t = t0 + Duration::from_millis(100 * n);
            pipe.repeat(t).unwrap();
            rx.try_recv().ok()
        });
        assert!(repeated.expect("the last picture again").keyframe);
        assert!(!keyframe.load(Ordering::Acquire));
        pipe.repeat(t + Duration::from_secs(1)).unwrap();
        assert!(rx.try_recv().is_ok(), "a static screen keeps sending at the selected rate");

        // A full queue: frames are dropped before any work.
        while pipe.tx.try_send(EncodedFrame { annexb: Vec::new(), keyframe: false, captured: t0 }).is_ok() {}
        assert!(!pipe.due(t + Duration::from_secs(2)).unwrap());

        // Stopped by the user (`Sending` dropped): nothing more is handed to the transport.
        while rx.try_recv().is_ok() {}
        stopped.store(true, Ordering::Release);
        assert_eq!(pipe.due(t + Duration::from_secs(3)), Err(CLOSED.to_string()));
        assert_eq!(pipe.push(&frame, t + Duration::from_secs(3)), Err(CLOSED.to_string()));
        assert!(rx.try_recv().is_err(), "the frame captured after Stop is not sent");
        stopped.store(false, Ordering::Release);

        drop(rx);
        assert_eq!(pipe.due(t + Duration::from_secs(3)), Err(CLOSED.to_string()));
        assert_eq!(pipe.repeat(t + Duration::from_secs(3)), Err(CLOSED.to_string()));
    }

    #[test]
    fn a_resized_window_restarts_the_encoder_once_its_size_settles() {
        use crate::voice::video::PixelFormat;

        let (tx, mut rx) = mpsc::channel(ENCODED_QUEUE);
        let mut pipe = Pipeline::new(SendLimits::screen(30, 360), StreamKind::Screen, tx, Arc::default(), Arc::default(), Arc::default());
        let data = vec![120u8; 1280 * 720 * 4]; // uniform: stretching changes nothing, no scene cut
        let frame = |w: u32| RawFrame { width: w, height: 720, stride: w as usize * 4, format: PixelFormat::Bgra, data: &data };
        let size = |pipe: &Pipeline| pipe.enc.as_ref().map(|e| e.1.dimensions());
        let t0 = Instant::now();
        pipe.push(&frame(1280), t0).unwrap();
        assert!(rx.try_recv().unwrap().keyframe);
        assert_eq!(size(&pipe), Some((640, 360)));

        // Dragged wider and narrower, each size held less than RESIZE_SETTLE: same encoder.
        for (i, w) in [1000, 1000, 960, 960, 960].into_iter().enumerate() {
            pipe.push(&frame(w), t0 + Duration::from_millis(100 * (i as u64 + 1))).unwrap();
            assert_eq!(size(&pipe), Some((640, 360)), "{w} at step {i}");
            assert!(rx.try_recv().map_or(true, |f| !f.keyframe), "no new keyframe while resizing");
        }
        // 960 wide since +300 ms: settled at +800 ms, one new encoder at 480×360.
        pipe.push(&frame(960), t0 + Duration::from_millis(800)).unwrap();
        assert_eq!(size(&pipe), Some((480, 360)));
        assert!(rx.try_recv().unwrap().keyframe);
        assert!(pipe.pending_size.is_none());
        // Back and forth to the running size: nothing pending.
        pipe.push(&frame(1280), t0 + Duration::from_millis(900)).unwrap();
        pipe.push(&frame(960), t0 + Duration::from_millis(1000)).unwrap();
        assert!(pipe.pending_size.is_none() && size(&pipe) == Some((480, 360)));
    }

    /// By hand: `cargo test capture -- --ignored`. Lists only; nothing is opened or captured.
    #[test]
    #[ignore = "uses this machine's cameras, monitors and windows"]
    fn lists_real_sources() {
        let cameras = list_cameras().unwrap();
        let (monitors, windows) = list_screen_sources().unwrap();
        assert!(!monitors.is_empty() && monitors.iter().filter(|m| m.primary).count() == 1);
        assert!(monitors.iter().all(|m| !m.name.is_empty() && m.width > 0 && m.height > 0));
        assert!(windows.iter().all(|w| !w.title.trim().is_empty()));
        assert!(cameras.iter().all(|c| !c.id.is_empty() && !c.name.is_empty()));
        println!("{} cameras, {} monitors, {} windows", cameras.len(), monitors.len(), windows.len());
    }

    #[test]
    fn failure_is_reported_only_when_not_stopped_on_purpose() {
        let reported = |stopped: bool, result: Result<(), String>| {
            let (tx, rx) = std_mpsc::channel::<()>();
            let _sending = (!stopped).then_some(tx);
            let mut out = None;
            finish(result, &Stop(rx, Arc::default()), |reason| out = Some(reason));
            out
        };
        assert_eq!(reported(false, Err("Camera unplugged.".into())), Some("Camera unplugged.".into()));
        assert_eq!(reported(true, Err(CLOSED.into())), None, "stopping is not a failure");
        assert_eq!(reported(false, Ok(())), None);
    }
}
