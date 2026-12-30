//! Monitor / window capture through Windows Graphics Capture (`windows-capture` 2.0). The
//! capture converts the latest picture in its WGC callback. The "rustcord-video-tx" thread
//! encodes it on a fixed cadence, even while Windows delivers no changes.

use super::{Pipeline, Stop, Pacer, I420, CLOSED};
use crate::voice::video::{MonitorInfo, PixelFormat, RawFrame, ScreenSource, WindowInfo, SendLimits, TimerPeriod, codec, lock};
use openh264::formats::YUVSource;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::{D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_capture::capture::{CaptureControl, CaptureControlError, Context, GraphicsCaptureApiError, GraphicsCaptureApiHandler};
use windows_capture::d3d11::StagingTexture;
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl};
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings, GraphicsCaptureItemType, MinimumUpdateIntervalSettings,
    SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

const GONE: &str = "That screen or window is no longer available.";

pub(super) fn list() -> Result<(Vec<MonitorInfo>, Vec<WindowInfo>), String> {
    let fail = |e: &dyn std::fmt::Display| {
        eprintln!("video: listing screens failed: {e}");
        "Could not list screens and windows.".to_string()
    };
    let primary = Monitor::primary().ok();
    let monitors = Monitor::enumerate()
        .map_err(|e| fail(&e))?
        .into_iter()
        .enumerate()
        .map(|(i, m)| MonitorInfo {
            source: ScreenSource::Monitor(m.as_raw_hmonitor() as u64),
            // The friendly name can be empty (generic / virtual displays).
            name: [m.name(), m.device_string()].into_iter().flatten().find(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Screen {}", i + 1)),
            width: m.width().unwrap_or(0),
            height: m.height().unwrap_or(0),
            primary: Some(m) == primary,
        })
        .collect();
    let own = std::process::id();
    // `enumerate` already skips invisible, tool and child windows (in Z order, front first).
    let windows = Window::enumerate()
        .map_err(|e| fail(&e))?
        .into_iter()
        .filter_map(|w| {
            let title = w.title().ok().filter(|t| !t.trim().is_empty())?;
            let shareable = w.process_id().is_ok_and(|pid| pid != own) && !cloaked(w.as_raw_hwnd());
            shareable.then(|| WindowInfo {
                source: ScreenSource::Window(w.as_raw_hwnd() as u64),
                title,
                process: w.process_name().unwrap_or_default(),
            })
        })
        .collect();
    Ok((monitors, windows))
}

/// Hidden by the shell although "visible" (suspended store apps, other virtual desktops).
fn cloaked(hwnd: *mut c_void) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: DWMWA_CLOAKED writes one u32 into `cloaked`; a stale HWND only makes it fail.
    let read = unsafe { DwmGetWindowAttribute(HWND(hwnd), DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32) };
    read.is_ok() && cloaked != 0
}

/// Capture until `stop` (Ok) or the capture ends by itself (Err with user-facing text).
pub(super) fn run(source: ScreenSource, mut pipe: Pipeline, stop: &Stop) -> Result<(), String> {
    let _timer = TimerPeriod::new();
    // Default also throttles WGC (~16.7 ms on Windows 11 24H2). Explicitly clear
    // that interval; otherwise a 144 Hz screen can deliver only every third frame.
    let interval = capture_interval(pipe.limits.fps);
    let pictures = Arc::new(Mutex::new(Pictures::default()));
    let flags = CaptureFlags { limits: pipe.limits, stopped: pipe.stopped.clone(), pictures: pictures.clone() };
    let control = match source {
        ScreenSource::Monitor(h) => start(Monitor::from_raw_hmonitor(h as usize as *mut c_void), flags, interval)?,
        ScreenSource::Window(h) => {
            let window = Window::from_raw_hwnd(h as usize as *mut c_void);
            if !window.is_valid() {
                return Err(GONE.into());
            }
            start(window, flags, interval)?
        }
    };
    loop {
        let wait = pipe.next_tick(Instant::now());
        // Windows channel timeouts round fractional milliseconds; sleep directly to the encode deadline.
        std::thread::sleep(wait);
        if stop.requested() {
            let _ = control.stop();
            return Ok(());
        }
        if control.is_finished() {
            return Err(match control.wait() {
                Ok(()) if matches!(source, ScreenSource::Window(_)) => "The shared window was closed.".into(),
                Ok(()) => "The shared screen is no longer available.".into(),
                Err(e) => reason(e),
            });
        }
        let repeated = consume(&pictures, &mut pipe, Instant::now()).and_then(|()| pipe.repeat(Instant::now()));
        if let Err(e) = repeated {
            let _ = control.stop();
            return Err(e);
        }
    }
}

/// Start Windows Graphics Capture of `item` on its own thread: BGRA, cursor on, no yellow
/// border, at most `interval` between updates where the OS supports each setting.
fn start<T>(item: T, flags: CaptureFlags, interval: Duration) -> Result<CaptureControl<Capture, String>, String>
where
    T: TryInto<GraphicsCaptureItemType> + Send + 'static,
{
    let supported = |check: fn() -> Result<bool, windows_capture::graphics_capture_api::Error>| check().unwrap_or(false);
    let settings = Settings::new(
        item,
        if supported(GraphicsCaptureApi::is_cursor_settings_supported) { CursorCaptureSettings::WithCursor } else { CursorCaptureSettings::Default },
        if supported(GraphicsCaptureApi::is_border_settings_supported) { DrawBorderSettings::WithoutBorder } else { DrawBorderSettings::Default },
        SecondaryWindowSettings::Default,
        update_interval(interval, supported(GraphicsCaptureApi::is_minimum_update_interval_supported)),
        DirtyRegionSettings::Default,
        ColorFormat::Bgra8,
        flags,
    );
    Capture::start_free_threaded(settings).map_err(|e| {
        eprintln!("video: screen capture did not start: {e}");
        match e {
            GraphicsCaptureApiError::ItemConvertFailed => GONE.into(),
            _ => "Could not start the screen share.".into(),
        }
    })
}

fn capture_interval(fps: u32) -> Duration {
    if fps > 30 { Duration::ZERO } else { Duration::from_secs(1) / fps.max(1) }
}

fn update_interval(interval: Duration, supported: bool) -> MinimumUpdateIntervalSettings {
    if supported { MinimumUpdateIntervalSettings::Custom(interval) } else { MinimumUpdateIntervalSettings::Default }
}

/// User-facing text for a capture thread that ended with an error.
fn reason(e: CaptureControlError<String>) -> String {
    match e {
        CaptureControlError::GraphicsCaptureApiError(GraphicsCaptureApiError::FrameHandlerError(reason)) => reason,
        e => {
            eprintln!("video: screen capture ended: {e}");
            "The screen share stopped unexpectedly.".into()
        }
    }
}

/// windows-capture's frame handler: the pipeline, fed on its capture thread.
#[derive(Default)]
struct Pictures {
    latest: Option<(Arc<I420>, Instant)>,
    spare: Option<Arc<I420>>,
}

struct CaptureFlags {
    limits: SendLimits,
    stopped: Arc<AtomicBool>,
    pictures: Arc<Mutex<Pictures>>,
}

fn consume(pictures: &Mutex<Pictures>, pipe: &mut Pipeline, now: Instant) -> Result<(), String> {
    let latest = lock(pictures).latest.take();
    if let Some((picture, captured)) = latest {
        let spare = pipe.stage_converted(picture, now)?;
        let resizing = pipe.enc.as_ref().is_some_and(|(_, p)| p.dimensions() != spare.dimensions());
        let mut pictures = lock(pictures);
        if resizing && pictures.latest.is_none() {
            // A static resized window may deliver only one frame; retry after settling.
            pictures.latest = Some((spare, captured));
        } else {
            pictures.spare = Some(spare);
        }
    }
    Ok(())
}

struct Capture {
    flags: CaptureFlags,
    pacer: Pacer,
    scratch: Option<Arc<I420>>,
    /// The CPU-readable copy of a frame, reused while size and format stay (`Frame::buffer`
    /// would create one per frame).
    staging: Option<StagingTexture>,
    #[cfg(test)]
    updates: usize,
}

fn read_failed(e: &dyn std::fmt::Display) -> String {
    eprintln!("video: reading a screen frame failed: {e}");
    "The screen share stopped unexpectedly.".into()
}

impl GraphicsCaptureApiHandler for Capture {
    type Flags = CaptureFlags;
    type Error = String;

    fn new(ctx: Context<CaptureFlags>) -> Result<Capture, String> {
        let pacer = Pacer::new(ctx.flags.limits.fps);
        Ok(Capture { flags: ctx.flags, pacer, scratch: None, staging: None, #[cfg(test)] updates: 0 })
    }

    fn on_frame_arrived(&mut self, frame: &mut Frame, _: InternalCaptureControl) -> Result<(), String> {
        let now = Instant::now();
        // Before the copy: the GPU → CPU copy is the expensive part.
        if self.flags.stopped.load(Ordering::Acquire) { return Err(CLOSED.into()); }
        if !self.pacer.due(now) {
            return Ok(());
        }
        let (width, height, format) = (frame.desc().Width, frame.desc().Height, frame.desc().Format);
        let staging = match &mut self.staging {
            Some(s) if (s.desc().Width, s.desc().Height, s.desc().Format) == (width, height, format) => s,
            slot => slot.insert(StagingTexture::new(frame.device(), width, height, format).map_err(|e| read_failed(&e))?),
        };
        let context = frame.device_context();
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: the staging texture matches the frame's size and format; it stays mapped only
        // while `data` is used (D3D11 maps `RowPitch × height` bytes of a 2D texture).
        unsafe {
            context.CopyResource(staging.texture(), frame.as_raw_texture());
            context.Map(staging.texture(), 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(|e| read_failed(&e))?;
            let stride = mapped.RowPitch as usize;
            let data = std::slice::from_raw_parts(mapped.pData.cast::<u8>(), stride * height as usize);
            let limits = self.flags.limits;
            let size = codec::fit_within(width, height, limits.max_width, limits.max_height);
            let mut picture = self.scratch.take().or_else(|| lock(&self.flags.pictures).spare.take())
                .filter(|p| Arc::strong_count(p) == 1 && p.dimensions() == (size.0 as usize, size.1 as usize))
                .unwrap_or_else(|| Arc::new(I420::new(size.0, size.1)));
            codec::to_i420(&RawFrame { width, height, stride, format: PixelFormat::Bgra, data }, Arc::get_mut(&mut picture).expect("exclusive capture buffer"));
            context.Unmap(staging.texture(), 0);
            self.scratch = lock(&self.flags.pictures).latest.replace((picture, now)).map(|(picture, _)| picture);
            #[cfg(test)]
            { self.updates += 1; }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_picture_is_swapped_and_static_resize_settles() {
        use crate::voice::video::{ENCODED_QUEUE, StreamKind};
        let (tx, _rx) = tokio::sync::mpsc::channel(ENCODED_QUEUE);
        let mut pipe = Pipeline::new(SendLimits::screen(60, 360), StreamKind::Screen, tx, Arc::default(), Arc::default(), Arc::default());
        let t = Instant::now();
        let picture = Arc::new(I420::new(640, 360));
        let pixels = picture.y().as_ptr();
        let pictures = Mutex::new(Pictures { latest: Some((picture, t)), spare: None });
        consume(&pictures, &mut pipe, t).unwrap();
        assert_eq!(pipe.enc.as_ref().unwrap().1.y().as_ptr(), pixels, "swap without copying pixels");
        assert!(lock(&pictures).latest.is_none());
        lock(&pictures).latest = Some((Arc::new(I420::new(480, 360)), t));
        consume(&pictures, &mut pipe, t).unwrap();
        assert!(lock(&pictures).latest.is_some(), "retain a pending resize even without another WGC update");
        consume(&pictures, &mut pipe, t + super::super::RESIZE_SETTLE).unwrap();
        assert_eq!(pipe.enc.as_ref().unwrap().1.dimensions(), (480, 360));
        assert!(lock(&pictures).latest.is_none());
    }

    #[test]
    fn high_fps_explicitly_disables_the_windows_default_throttle() {
        assert_eq!(update_interval(capture_interval(60), true), MinimumUpdateIntervalSettings::Custom(Duration::ZERO));
        assert_eq!(capture_interval(30), Duration::from_secs(1) / 30);
        assert_eq!(capture_interval(15), Duration::from_secs(1) / 15);
        assert_eq!(update_interval(capture_interval(60), false), MinimumUpdateIntervalSettings::Default);
    }

    /// Requires an animated test window on a high-refresh-rate display. Captures only
    /// that window; counts encoded frames without saving images or contacting Discord.
    #[test]
    #[ignore = "requires RUSTCORD_CAPTURE_TEST_WINDOW and a visible animated window"]
    fn real_window_capture_rate() {
        use crate::voice::video::{ENCODED_QUEUE, SendLimits, StreamKind, VideoFrames, VideoKey};
        use std::sync::Arc;
        use tokio::sync::mpsc;

        let _timer = TimerPeriod::new();
        let title = std::env::var("RUSTCORD_CAPTURE_TEST_WINDOW").expect("set the test window title");
        assert!(GraphicsCaptureApi::is_minimum_update_interval_supported().unwrap());
        for (label, interval) in [("constant cadence", capture_interval(60))] {
            let window = Window::from_name(&title).unwrap();
            let (tx, mut rx) = mpsc::channel(ENCODED_QUEUE);
            let ctx = egui::Context::default();
            let frames = VideoFrames::new(ctx.clone());
            let key = VideoKey::Stream("wgc-busy-ui-test".into());
            let preview = Arc::new(std::sync::Mutex::new(frames.writer(key.clone())));
            frames.set_preview_size(&key, 640, 360);
            let ui_stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let ui_flag = ui_stopped.clone();
            let ui = std::thread::spawn(move || {
                while !ui_flag.load(std::sync::atomic::Ordering::Acquire) {
                    ctx.data_mut(|_| std::thread::sleep(Duration::from_millis(100)));
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
            let mut pipe = Pipeline::new(SendLimits::screen(60, 1080), StreamKind::Screen, tx, Arc::default(), preview, Arc::default());
            let pictures = Arc::new(Mutex::new(Pictures::default()));
            let flags = CaptureFlags { limits: pipe.limits, stopped: pipe.stopped.clone(), pictures: pictures.clone() };
            let control = start(window, flags, interval).unwrap();
            let start = Instant::now();
            let mut count = 0;
            let mut first = None;
            let mut last = None;
            let mut gaps = Vec::new();
            while start.elapsed() < Duration::from_secs(8) {
                consume(&pictures, &mut pipe, Instant::now()).unwrap();
                pipe.repeat(Instant::now()).unwrap();
                while let Ok(frame) = rx.try_recv() {
                    first.get_or_insert(frame.captured);
                    if let Some(previous) = last { gaps.push(frame.captured.duration_since(previous).as_secs_f64() * 1000.0); }
                    last = Some(frame.captured);
                    count += 1;
                }
                assert!(!control.is_finished(), "capture ended unexpectedly");
                let wait = pipe.next_tick(Instant::now());
                std::thread::sleep(wait);
            }
            let updates = control.callback().lock().updates;
            control.stop().unwrap();
            ui_stopped.store(true, std::sync::atomic::Ordering::Release);
            ui.join().unwrap();
            let seconds = last.unwrap().duration_since(first.unwrap()).as_secs_f64();
            let fps = (count - 1) as f64 / seconds;
            let deadline = Instant::now() + Duration::from_secs(1);
            let size = loop {
                if let Some((size, _)) = frames.statistics(&key, true) { break size; }
                assert!(Instant::now() < deadline, "encoder size unavailable");
                std::thread::sleep(Duration::from_millis(1));
            };
            if std::env::var_os("RUSTCORD_CAPTURE_TEST_FULL_HD").is_some() { assert_eq!(size, [1920, 1080]); }
            gaps.sort_by(f64::total_cmp);
            let p95 = gaps[gaps.len() * 95 / 100];
            let max = gaps.last().unwrap();
            eprintln!("WGC {label}, {size:?}, live preview + 100 ms UI lock stalls: {updates} source updates, {count} encoded frames, {fps:.2} FPS; gap p95={p95:.2} ms, max={max:.2} ms");
            if interval.is_zero() {
                assert!(fps >= 55.0, "animated source did not reach 55 FPS: {fps:.2}");
            }
        }
    }
}
