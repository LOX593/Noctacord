//! Microphone-only denoising. Inference never runs on the capture/playback thread.

use super::FRAME_SAMPLES;
use df::tract::{DfParams, DfTract, RuntimeParams};
use ndarray::{ArrayView2, ArrayViewMut2};
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

const MAX_AGE: Duration = Duration::from_millis(80);
// Match the freshness limit: a normal 60 ms scheduling hiccup must not delete speech.
const QUEUE_FRAMES: usize = 4;
const FRAME_TIME: Duration = Duration::from_millis(20);

#[derive(Default)]
struct RealtimeBudget(u8);

impl RealtimeBudget {
    fn exceeded(&mut self, elapsed: Duration) -> bool {
        self.0 = if elapsed > FRAME_TIME {
            self.0.saturating_add(1)
        } else {
            0
        };
        self.0 >= 8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoiseFilter {
    #[default]
    DeepFilterNet,
    RnNoise,
}

impl NoiseFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeepFilterNet => "DeepFilterNet3",
            Self::RnNoise => "RNNoise",
        }
    }
    fn code(self) -> u64 {
        match self {
            Self::DeepFilterNet => 1,
            Self::RnNoise => 2,
        }
    }
}

#[derive(Clone)]
pub struct DeepModel(DfTract);

impl DeepModel {
    pub fn new() -> Result<Self, String> {
        let model = DfTract::new(
            DfParams::default(),
            &RuntimeParams::default().with_atten_lim(40.0),
        )
        .map_err(|e| e.to_string())?;
        if model.sr != 48_000 || model.ch != 1 || FRAME_SAMPLES % model.hop_size != 0 {
            return Err("Unsupported DeepFilterNet model audio format".into());
        }
        Ok(Self(model))
    }

    pub fn process(&mut self, frame: &mut [f32; FRAME_SAMPLES]) -> Result<(), String> {
        let mut output = [0.0; FRAME_SAMPLES];
        let hop = self.0.hop_size;
        for (input, out) in frame.chunks_exact(hop).zip(output.chunks_exact_mut(hop)) {
            self.0
                .process(
                    ArrayView2::from_shape((1, hop), input).unwrap(),
                    ArrayViewMut2::from_shape((1, hop), out).unwrap(),
                )
                .map_err(|e| e.to_string())?;
        }
        for v in &mut output {
            if !v.is_finite() {
                return Err("DeepFilterNet returned invalid samples".into());
            }
            *v = v.clamp(-1.0, 1.0);
        }
        *frame = output;
        Ok(())
    }
}

struct Request {
    epoch: u64,
    created: Instant,
    frame: [f32; FRAME_SAMPLES],
}
pub struct Processed {
    pub frame: [f32; FRAME_SAMPLES],
    pub warning: Option<String>,
    epoch: u64,
    created: Instant,
}

fn current(epoch: u64, wanted: u64, created: Instant, now: Instant) -> bool {
    epoch == wanted && now.saturating_duration_since(created) <= MAX_AGE
}

enum Processor {
    Deep(DeepModel),
    Rn(Box<nnnoiseless::DenoiseState<'static>>),
}

pub fn suppress_rnnoise(
    denoiser: &mut nnnoiseless::DenoiseState<'_>,
    samples: &mut [f32; FRAME_SAMPLES],
) {
    const CHUNK: usize = nnnoiseless::DenoiseState::FRAME_SIZE;
    const SCALE: f32 = 32768.0;
    for chunk in samples.chunks_exact_mut(CHUNK) {
        let mut input = [0.0; CHUNK];
        let mut output = [0.0; CHUNK];
        for (scaled, &sample) in input.iter_mut().zip(chunk.iter()) {
            *scaled = (sample * SCALE).clamp(-SCALE, SCALE - 1.0);
        }
        denoiser.process_frame(&mut output, &input);
        for (sample, cleaned) in chunk.iter_mut().zip(output) {
            *sample = (cleaned / SCALE).clamp(-1.0, 1.0);
        }
    }
}

impl Processor {
    fn process(&mut self, frame: &mut [f32; FRAME_SAMPLES]) -> Result<(), String> {
        match self {
            Self::Deep(model) => model.process(frame),
            Self::Rn(model) => {
                suppress_rnnoise(model, frame);
                Ok(())
            }
        }
    }
}

/// Up to 80 ms in each direction; old audio is discarded rather than accumulating delay.
pub struct NoiseWorker {
    requests: mpsc::SyncSender<Request>,
    results: mpsc::Receiver<Processed>,
    wanted: Arc<AtomicU64>,
    mode: Option<NoiseFilter>,
    epoch: u64,
}

impl NoiseWorker {
    pub fn new(preferred: NoiseFilter) -> Result<Self, String> {
        let (tx, rx) = mpsc::sync_channel::<Request>(QUEUE_FRAMES);
        let (output, results) = mpsc::sync_channel(QUEUE_FRAMES);
        let wanted = Arc::new(AtomicU64::new(0));
        let control = wanted.clone();
        std::thread::Builder::new()
            .name("noctacord-denoise".into())
            .spawn(move || {
                super::boost_thread();
                let mut active = 0;
                let mut processor: Option<Processor> = None;
                // Clones share the compiled network; the untouched template resets recurrent state
                // without reloading the model on every mute or push-to-talk press.
                let mut template: Option<DeepModel> = if preferred == NoiseFilter::DeepFilterNet {
                    std::panic::catch_unwind(DeepModel::new)
                        .ok()
                        .and_then(Result::ok)
                } else {
                    None
                };
                let mut warning = None;
                let mut budget = RealtimeBudget::default();
                loop {
                    let received = rx.recv_timeout(Duration::from_millis(20));
                    if matches!(received, Err(mpsc::RecvTimeoutError::Disconnected)) {
                        break;
                    }
                    let desired = control.load(Ordering::Acquire);
                    if desired != active {
                        active = desired;
                        processor = None; // Fresh recurrent state after mute/device/mode changes.
                        warning = None;
                        budget = RealtimeBudget::default();
                        if active & 3 != 0 {
                            let loaded =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    if active & 3 == 1 {
                                        if template.is_none() {
                                            template = Some(DeepModel::new()?);
                                        }
                                        Ok(Processor::Deep(template.as_ref().unwrap().clone()))
                                    } else {
                                        Ok(Processor::Rn(nnnoiseless::DenoiseState::new()))
                                    }
                                }))
                                .unwrap_or_else(|_| {
                                    Err("DeepFilterNet initialization failed".into())
                                });
                            processor = Some(match loaded {
                                Ok(p) => p,
                                Err(e) => {
                                    warning = Some(e);
                                    Processor::Rn(nnnoiseless::DenoiseState::new())
                                }
                            });
                        }
                    }
                    let mut input = match received {
                        Ok(r) => r,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    if !current(
                        input.epoch,
                        control.load(Ordering::Acquire),
                        input.created,
                        Instant::now(),
                    ) || active != input.epoch
                    {
                        continue;
                    }
                    let Some(p) = processor.as_mut() else {
                        continue;
                    };
                    let original = input.frame;
                    let started = Instant::now();
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        p.process(&mut input.frame)
                    }))
                    .unwrap_or_else(|_| Err("DeepFilterNet processing failed".into()));
                    let overloaded =
                        matches!(p, Processor::Deep(_)) && budget.exceeded(started.elapsed());
                    if let Err(e) = result.and_then(|()| {
                        if overloaded {
                            Err("processing is too slow for real-time audio".into())
                        } else {
                            Ok(())
                        }
                    }) {
                        warning = Some(e);
                        // A failed model may already have overwritten part of the frame.
                        input.frame = original;
                        let mut fallback = nnnoiseless::DenoiseState::new();
                        suppress_rnnoise(&mut fallback, &mut input.frame);
                        processor = Some(Processor::Rn(fallback));
                    }
                    if !current(
                        input.epoch,
                        control.load(Ordering::Acquire),
                        input.created,
                        Instant::now(),
                    ) {
                        continue; // Keep a fallback warning for the next fresh frame.
                    }
                    let result = Processed {
                        frame: input.frame,
                        warning: warning.take(),
                        epoch: input.epoch,
                        created: input.created,
                    };
                    // A slow consumer never blocks this thread or makes the queues grow.
                    if let Err(mpsc::TrySendError::Full(result)) = output.try_send(result) {
                        warning = result.warning;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            requests: tx,
            results,
            wanted,
            mode: None,
            epoch: 0,
        })
    }

    pub fn configure(&mut self, mode: Option<NoiseFilter>) {
        if self.mode != mode {
            self.mode = mode;
            self.epoch = ((self.epoch >> 2) + 1) << 2 | mode.map_or(0, NoiseFilter::code);
            self.wanted.store(self.epoch, Ordering::Release);
        }
    }
    pub fn submit(&self, frame: [f32; FRAME_SAMPLES]) {
        let _ = self.requests.try_send(Request {
            frame,
            epoch: self.epoch,
            created: Instant::now(),
        });
    }
    pub fn take(&self) -> Option<Processed> {
        while let Ok(result) = self.results.try_recv() {
            if self.mode.is_some()
                && current(result.epoch, self.epoch, result.created, Instant::now())
            {
                return Some(result);
            }
        }
        None
    }
}

impl Drop for NoiseWorker {
    fn drop(&mut self) {
        self.wanted.store(0, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deepfilter_is_default_and_saved_choice_round_trips() {
        assert_eq!(NoiseFilter::default(), NoiseFilter::DeepFilterNet);
        for mode in [NoiseFilter::DeepFilterNet, NoiseFilter::RnNoise] {
            let saved = serde_json::to_string(&mode).unwrap();
            assert_eq!(serde_json::from_str::<NoiseFilter>(&saved).unwrap(), mode);
        }
    }

    #[test]
    fn stale_audio_and_previous_modes_are_discarded() {
        let now = Instant::now();
        assert!(current(5, 5, now, now));
        assert!(!current(4, 5, now, now));
        assert!(!current(
            5,
            5,
            now - MAX_AGE - Duration::from_millis(1),
            now
        ));
    }

    #[test]
    fn real_model_suppresses_noise_and_has_bounded_finite_output() {
        let mut model = DeepModel::new().unwrap();
        let mut rng = 13u32;
        let mut before = 0.0f64;
        let mut after = 0.0f64;
        for step in 0..150 {
            let mut frame = [0.0; FRAME_SAMPLES];
            for v in &mut frame {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                *v = (rng as f32 / u32::MAX as f32 - 0.5) * 0.08;
            }
            if step > 50 {
                before += frame.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
            }
            model.process(&mut frame).unwrap();
            assert!(frame.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
            if step > 50 {
                after += frame.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
            }
        }
        assert!(after < before * 0.5, "noise energy: {before} -> {after}");
    }

    #[test]
    fn worker_is_bounded_and_old_results_cannot_escape_after_mute() {
        let mut worker = NoiseWorker::new(NoiseFilter::RnNoise).unwrap();
        worker.configure(Some(NoiseFilter::RnNoise));
        for _ in 0..100 {
            worker.submit([0.01; FRAME_SAMPLES]);
        }
        worker.configure(None);
        std::thread::sleep(Duration::from_millis(30));
        assert!(worker.take().is_none());
        worker.configure(Some(NoiseFilter::RnNoise));
        worker.submit([0.0; FRAME_SAMPLES]);
        let start = Instant::now();
        loop {
            if let Some(output) = worker.take() {
                assert!(output.frame.iter().all(|x| x.is_finite()));
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(1));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn worker_keeps_audio_through_a_sixty_ms_consumer_stall() {
        let mut worker = NoiseWorker::new(NoiseFilter::DeepFilterNet).unwrap();
        worker.configure(Some(NoiseFilter::DeepFilterNet));
        let start = Instant::now();
        loop {
            worker.submit([0.01; FRAME_SAMPLES]);
            if worker.take().is_some() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(30));
        while worker.take().is_some() {}
        // WASAPI / the audio tick can deliver a burst after a scheduling delay.
        for _ in 0..3 {
            worker.submit([0.01; FRAME_SAMPLES]);
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut received = 0;
        while worker.take().is_some() {
            received += 1;
        }
        assert_eq!(
            received, 3,
            "a short scheduling stall must not delete speech"
        );
    }

    #[test]
    fn realtime_budget_allows_a_hiccup_but_detects_sustained_overload() {
        let mut budget = RealtimeBudget::default();
        assert!(!budget.exceeded(Duration::from_millis(70)));
        assert!(!budget.exceeded(Duration::from_millis(1)));
        for _ in 0..7 {
            assert!(!budget.exceeded(Duration::from_millis(21)));
        }
        assert!(budget.exceeded(Duration::from_millis(21)));
        assert!(!budget.exceeded(FRAME_TIME));
    }

    #[test]
    fn deepfilter_worker_resumes_with_fresh_state_after_mute() {
        let mut worker = NoiseWorker::new(NoiseFilter::DeepFilterNet).unwrap();
        worker.configure(Some(NoiseFilter::DeepFilterNet));
        let start = Instant::now();
        loop {
            worker.submit([0.01; FRAME_SAMPLES]);
            if let Some(output) = worker.take() {
                assert!(output.warning.is_none(), "{:?}", output.warning);
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "model did not start"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        worker.configure(None);
        std::thread::sleep(Duration::from_millis(30));
        assert!(worker.take().is_none());
        worker.configure(Some(NoiseFilter::DeepFilterNet));
        let start = Instant::now();
        loop {
            worker.submit([0.0; FRAME_SAMPLES]);
            if let Some(output) = worker.take() {
                assert!(output.warning.is_none());
                assert!(output.frame.iter().all(|v| v.abs() < 1e-6));
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(1),
                "cached model did not resume"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
