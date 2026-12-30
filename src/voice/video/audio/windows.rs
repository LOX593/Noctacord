//! WASAPI process loopback: chosen window's process tree, or all processes except this client.
use crate::voice::audio::{Captured, FRAME_SAMPLES};
use super::super::ScreenSource;
use std::collections::VecDeque;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
use std::time::Duration;
use windows::core::{implement, Interface, Ref, HRESULT};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED, BLOB};
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Variant::VT_BLOB;

pub struct Capture(Arc<AtomicBool>);
impl Drop for Capture {
    fn drop(&mut self) { self.0.store(true, Ordering::Release); }
}

// Activated and consumed within the COM MTA; no STA interface crosses apartments.
struct MtaClient(IAudioClient);
unsafe impl Send for MtaClient {}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Completion {
    result: mpsc::Sender<Result<MtaClient, String>>,
    _params: Arc<AUDIOCLIENT_ACTIVATION_PARAMS>,
}
impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
    fn ActivateCompleted(&self, operation: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let result = (|| -> windows::core::Result<MtaClient> {
            let op = operation.as_ref().ok_or_else(|| windows::core::Error::from_hresult(HRESULT(0x80004005u32 as i32)))?;
            let mut status = HRESULT(0);
            let mut unknown = None;
            // SAFETY: correctly sized outputs; the operation owns the activated interface.
            unsafe { op.GetActivateResult(&mut status, &mut unknown)?; }
            status.ok()?;
            Ok(MtaClient(unknown.ok_or_else(|| windows::core::Error::from_hresult(HRESULT(0x80004005u32 as i32)))?.cast()?))
        })().map_err(|e| format!("Could not activate stream audio: {e}"));
        let _ = self.result.send(result);
        Ok(())
    }
}

struct Com;
impl Drop for Com { fn drop(&mut self) { unsafe { CoUninitialize(); } } }
struct Running(IAudioClient);
impl Drop for Running { fn drop(&mut self) { let _ = unsafe { self.0.Stop() }; } }

impl Capture {
    pub fn start(source: ScreenSource, tx: tokio::sync::mpsc::Sender<Captured>, failed: impl FnOnce(String) + Send + 'static) -> Result<Self, String> {
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = stopped.clone();
        std::thread::Builder::new().name("rustcord-stream-audio".into()).spawn(move || {
            if let Err(error) = run(source, tx, &flag) {
                if !flag.load(Ordering::Acquire) { failed(error); }
            }
        }).map_err(|e| format!("Could not start stream audio: {e}"))?;
        Ok(Self(stopped))
    }
}

fn activate(source: ScreenSource) -> Result<IAudioClient, String> {
    let (pid, mode) = match source {
        ScreenSource::Window(hwnd) => {
            let mut pid = 0;
            // SAFETY: only queries the selected window; a closed handle leaves pid zero.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd as usize as _, &mut pid); }
            if pid == 0 || pid == std::process::id() { return Err("The shared application's audio is unavailable.".into()); }
            (pid, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE)
        }
        ScreenSource::Monitor(_) => (std::process::id(), PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE),
    };
    let params = Arc::new(AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: mode } },
    });
    // PropVariantClear would free this borrowed Arc allocation with CoTaskMemFree.
    let mut variant = std::mem::ManuallyDrop::new(PROPVARIANT::default());
    // Borrowed blob: completion owns its backing storage even if activation times out.
    variant.Anonymous.Anonymous = std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
        vt: VT_BLOB,
        Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: Arc::as_ptr(&params).cast_mut().cast() } },
        ..Default::default()
    });
    let (tx, rx) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Completion { result: tx, _params: params }.into();
    // SAFETY: stable blob, agile MTA callback and valid IID; PROPVARIANT owns no allocation.
    let _operation = unsafe { ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*variant), &handler) }
        .map_err(|e| format!("Stream audio requires a recent Windows 10/11 version: {e}"))?;
    rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "Stream audio activation timed out.".to_string())?.map(|client| client.0)
}

fn run(source: ScreenSource, tx: tokio::sync::mpsc::Sender<Captured>, stop: &AtomicBool) -> Result<(), String> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.map_err(|e| e.to_string())?;
    let _com = Com;
    crate::voice::audio::boost_thread();
    let client = activate(source)?;
    if stop.load(Ordering::Acquire) || tx.is_closed() { return Ok(()); }
    let format = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 384_000, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
    // SAFETY: shared process-loopback client, fixed interleaved float stereo format.
    unsafe { client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, 200_000, 0, &format, None) }.map_err(|e| format!("Could not initialize stream audio: {e}"))?;
    let capture: IAudioCaptureClient = unsafe { client.GetService() }.map_err(|e| e.to_string())?;
    unsafe { client.Start() }.map_err(|e| e.to_string())?;
    let _running = Running(client);
    let mut encoder = opus_rs::OpusEncoder::new(48_000, 2, opus_rs::Application::Audio).map_err(String::from)?;
    encoder.bitrate_bps = 128_000;
    let mut pcm = VecDeque::with_capacity(19_200);
    let mut frame = [0.0; FRAME_SAMPLES * 2];
    let mut packet = [0u8; 1276];
    let mut sending = false;
    let mut silence = 0;
    let mut next_silence = std::time::Instant::now();
    while !stop.load(Ordering::Acquire) && !tx.is_closed() {
        while unsafe { capture.GetNextPacketSize() }.map_err(|e| e.to_string())? > 0 {
            let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
            unsafe { capture.GetBuffer(&mut data, &mut count, &mut flags, None, None) }.map_err(|e| e.to_string())?;
            let samples = count as usize * 2;
            // SAFETY: negotiated float32 stereo; silent buffers may have a null data pointer.
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                pcm.extend(std::iter::repeat_n(0.0, samples.min(19_200)));
            } else {
                let input = unsafe { std::slice::from_raw_parts(data.cast::<f32>(), samples) };
                pcm.extend(input.iter().copied().take(19_200));
            }
            unsafe { capture.ReleaseBuffer(count) }.map_err(|e| e.to_string())?;
            while pcm.len() > 19_200 { pcm.pop_front(); }
        }
        while pcm.len() >= frame.len() {
            for value in &mut frame { *value = pcm.pop_front().unwrap_or(0.0); }
            let n = encoder.encode(&frame, FRAME_SAMPLES, &mut packet).map_err(String::from)?;
            let _ = tx.try_send(Captured::Frame(packet[..n].to_vec()));
            sending = true;
            silence = 0;
            next_silence = std::time::Instant::now() + Duration::from_millis(20);
        }
        if sending && std::time::Instant::now() >= next_silence {
            if silence < 5 {
                let _ = tx.try_send(Captured::Frame(crate::voice::audio::SILENCE_FRAME.to_vec()));
                silence += 1;
                next_silence = std::time::Instant::now() + Duration::from_millis(20);
            } else {
                let _ = tx.try_send(Captured::End);
                sending = false;
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let _ = tx.try_send(Captured::End);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a generated tone playing in RUSTCORD_CAPTURE_TEST_WINDOW"]
    fn real_process_loopback_captures_stereo_opus_and_stops() {
        let title = std::env::var("RUSTCORD_CAPTURE_TEST_WINDOW").unwrap();
        let window = windows_capture::window::Window::from_name(&title).unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::channel(3);
        let (failed, errors) = mpsc::channel();
        let capture = Capture::start(ScreenSource::Window(window.as_raw_hwnd() as u64), tx, move |e| { let _ = failed.send(e); }).unwrap();
        let mut decoder = opus_rs::OpusDecoder::new(48_000, 2).unwrap();
        let mut pcm = vec![0.0; 5760 * 2];
        let mut peak = 0.0f32;
        let mut frames = 0;
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            if let Ok(error) = errors.try_recv() { panic!("{error}"); }
            if let Ok(Captured::Frame(opus)) = rx.try_recv() {
                let n = decoder.decode(&opus, 5760, &mut pcm).unwrap();
                assert_eq!(n, FRAME_SAMPLES);
                peak = pcm[..n * 2].iter().map(|s| s.abs()).fold(peak, f32::max);
                frames += 1;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(capture);
        std::thread::sleep(Duration::from_millis(100));
        while rx.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(100));
        assert!(rx.try_recv().is_err(), "capture kept sending after stop");
        assert!(frames >= 50 && peak > 0.02, "frames={frames}, peak={peak}");
        eprintln!("process loopback: {frames} stereo Opus frames, peak={peak:.3}; stopped cleanly");
    }
}
