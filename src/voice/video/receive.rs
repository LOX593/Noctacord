//! Received video of one connection (voice or Go Live viewer): which videos are wanted, the
//! SSRC → video map (op 12; on a Go Live connection only the stream owner's), RTX mapping, the
//! receive thread (`rtp_h264::Depacketizer` → `Dave::decrypt_video` → `codec::Decoder` →
//! `FrameWriter`), NACK/PLI out, `RemoteVideo`/`RemoteVideoEnded` events.
//!
//! OWNERSHIP: video RTP engineer. Keep the pub signatures (transport/video.rs and stream.rs use
//! them).
//!
//! Threads and cost: `push` runs on the transport's UDP task: a map lookup, then a drop (not
//! wanted) or a `try_send` into a bounded queue (`RTP_QUEUE`, full = drop + NACK later). One
//! "rustcord-video-rx" std thread per connection, started with the first wanted video and ended
//! when none is wanted, does everything else. No wanted video = no thread, no allocation.

use super::codec::Decoder;
use super::rtp_h264::{self, Depacketizer, Feedback, RtpPacket};
use super::stream::parse_stream_key;
use super::{FrameWriter, RemoteVideo, VideoEvent, VideoFrames, VideoKey, lock};
use crate::model::Id;
use crate::voice::dave::Dave;
use crate::voice::{VoiceEvent, VoiceEvents};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self as std_mpsc, RecvTimeoutError};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Received video packets waiting for the receive thread (~1 s of 1080p30).
pub const RTP_QUEUE: usize = 512;
/// NACK / keyframe-request cadence of the receive thread.
const TICK: Duration = Duration::from_millis(20);
/// Recent media distinguishes a stalled decoder from a paused/static sender.
const FLOWING: Duration = Duration::from_secs(1);
/// Packets keep arriving but no picture is being produced: recover instead of freezing.
const DECODE_STALL: Duration = Duration::from_secs(1);

/// Leave room for a retransmission. Keep compressed packets in the existing
/// bounded reorder buffer, with only one assembled picture waiting outside it.
const PLAYOUT_DELAY: Duration = Duration::from_millis(70);

#[derive(Default)]
struct Playout {
    clock: Option<(u32, Instant)>,
    pending: Option<(Instant, Vec<u8>)>,
}

impl Playout {
    fn deadline(&self, timestamp: u32, now: Instant) -> Instant {
        let Some((previous, due)) = self.clock else { return now + PLAYOUT_DELAY };
        let ticks = timestamp.wrapping_sub(previous);
        // A paused source, restarted clock or long outage gets a fresh timeline.
        if ticks > super::VIDEO_CLOCK_HZ / 4 || now.saturating_duration_since(due) > Duration::from_millis(250) {
            return now + PLAYOUT_DELAY;
        }
        let step = Duration::from_secs_f64(f64::from(ticks) / f64::from(super::VIDEO_CLOCK_HZ));
        // A sender running ahead must never build an unbounded live delay.
        (due + step).min(now + Duration::from_millis(95))
    }
}

/// Receive side of one connection. Cheap to clone; every method returns at once.
#[derive(Clone)]
pub struct VideoRx {
    inner: Arc<Mutex<State>>,
}

struct State {
    reception: super::reception::Reception,
    queue_drops: u64,
    extension_ids: u32,
    frames: Arc<VideoFrames>,
    events: VoiceEvents,
    /// Go Live viewer connection: every video on it is this stream.
    stream_key: Option<String>,
    /// What the UI shows (`set_wanted`).
    wanted: HashSet<VideoKey>,
    muted: Vec<u32>,
    /// Active videos announced by op 12, by user.
    remote: HashMap<Id, RemoteVideo>,
    /// Video and RTX SSRCs of the wanted announced videos: all that `wants` lets through.
    routes: HashMap<u32, Route>,
    /// +1 per change of `routes` (the thread re-reads them then).
    version: u64,
    /// From `attach`: DAVE and the RTCP way out.
    media: Option<Media>,
    /// Where RTCP feedback about my own video goes (the transport's send task).
    feedback: Option<mpsc::UnboundedSender<Feedback>>,
    /// The receive thread's queue; None = no thread.
    queue: Option<std_mpsc::SyncSender<Item>>,
    /// `end` was called: nothing is decoded or reported any more.
    ended: bool,
}

/// A connection's DAVE and where plain RTCP goes.
type Media = (Arc<Mutex<Dave>>, mpsc::UnboundedSender<Vec<u8>>);

#[derive(Clone, PartialEq)]
struct Route {
    video_ssrc: u32,
    key: VideoKey,
    /// Whose DAVE key decrypts it.
    user: Id,
}

/// One packet for the receive thread (RTX already unwrapped).
struct Item {
    ssrc: u32,
    seq: u16,
    timestamp: u32,
    marker: bool,
    payload: Vec<u8>,
    rtx: bool,
}

impl State {
    fn key_of(&self, user: Id) -> VideoKey {
        match &self.stream_key {
            Some(k) => VideoKey::Stream(k.clone()),
            None => VideoKey::User(user),
        }
    }

    fn wanted_ssrcs(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.routes.values().map(|r| r.video_ssrc).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    fn report(&self, ev: VideoEvent) {
        if !self.ended {
            self.events.send(VoiceEvent::Video(ev));
        }
    }

    /// Recompute the routes and start/stop the thread; true = the wanted SSRC set changed.
    fn update(&mut self, me: Weak<Mutex<State>>) -> bool {
        let before = (self.wanted_ssrcs(), self.muted.clone());
        let mut muted = Vec::new();
        let mut routes = HashMap::new();
        for v in self.remote.values().filter(|_| !self.ended) {
            let key = self.key_of(v.user_id);
            if self.wanted.contains(&key) {
                let route = Route { video_ssrc: v.ssrc, key, user: v.user_id };
                if v.rtx_ssrc != 0 {
                    routes.insert(v.rtx_ssrc, route.clone());
                }
                routes.insert(v.ssrc, route);
            } else {
                muted.push(v.ssrc);
                if v.rtx_ssrc != 0 { muted.push(v.rtx_ssrc); }
            }
        }
        muted.sort_unstable();
        muted.dedup();
        self.muted = muted;
        if routes != self.routes {
            (self.routes, self.version) = (routes, self.version + 1);
        }
        if self.routes.is_empty() {
            self.queue = None; // the thread ends
        } else if let (None, Some((dave, rtcp))) = (&self.queue, &self.media) {
            self.queue = RxThread::spawn(me, dave.clone(), rtcp.clone(), self.frames.clone());
        }
        before != (self.wanted_ssrcs(), self.muted.clone())
    }
}

impl VideoRx {
    /// `stream_key`: Some on a Go Live connection (its videos are `VideoKey::Stream(key)`),
    /// None on the voice connection (`VideoKey::User(op 12 user_id)`).
    pub fn new(frames: Arc<VideoFrames>, events: VoiceEvents, stream_key: Option<String>) -> VideoRx {
        let state = State {
            reception: super::reception::Reception::default(),
            queue_drops: 0,
            extension_ids: 0,
            frames,
            events,
            stream_key,
            wanted: HashSet::new(),
            muted: Vec::new(),
            remote: HashMap::new(),
            routes: HashMap::new(),
            version: 0,
            media: None,
            feedback: None,
            queue: None,
            ended: false,
        };
        VideoRx { inner: Arc::new(Mutex::new(state)) }
    }

    fn with<R>(&self, f: impl FnOnce(&mut State, Weak<Mutex<State>>) -> R) -> R {
        f(&mut lock(&self.inner), Arc::downgrade(&self.inner))
    }

    /// `SetVideoVisible`: decode `key` only while wanted; unwanting frees its frame slot
    /// (`VideoFrames::remove`). True = the wanted SSRC set changed (send op 15).
    pub fn set_wanted(&self, key: &VideoKey, on: bool) -> bool {
        self.with(|s, me| {
            let changed = if on { s.wanted.insert(key.clone()) } else { s.wanted.remove(key) };
            if !on {
                s.frames.remove(key);
            }
            changed && s.update(me)
        })
    }

    /// Whether `key` is wanted (`set_wanted`, and its video has not ended since).
    pub fn is_wanted(&self, key: &VideoKey) -> bool {
        lock(&self.inner).wanted.contains(key)
    }

    pub fn sink_wants(&self) -> (Vec<u32>, Vec<u32>) {
        let s = lock(&self.inner);
        (s.wanted_ssrcs(), s.muted.clone())
    }

    /// The video SSRCs to ask for in op 15.
    #[cfg(test)]
    pub fn wanted_ssrcs(&self) -> Vec<u32> {
        lock(&self.inner).wanted_ssrcs()
    }

    /// Received op 12: emits `RemoteVideo` (0×0) when a video appears, `RemoteVideoEnded` when
    /// it stops. True = op 15 must be re-sent. On a Go Live connection only the owner's op 12
    /// counts and the stream's events come from `stream::Video`.
    pub fn on_remote(&self, v: RemoteVideo) -> bool {
        self.with(|s, me| {
            let owner = s.stream_key.as_deref().and_then(parse_stream_key).map(|k| k.2);
            if s.ended || owner.is_some_and(|o| o != v.user_id) {
                return false;
            }
            let was = if v.active { s.remote.insert(v.user_id, v) } else { s.remote.remove(&v.user_id) };
            if s.stream_key.is_none() {
                let key = s.key_of(v.user_id);
                match (was.is_some(), v.active) {
                    (false, true) => s.report(VideoEvent::RemoteVideo { key, width: 0, height: 0 }),
                    (true, false) => {
                        // Its tile is gone: a later camera-on is not decoded until shown again.
                        s.wanted.remove(&key);
                        s.frames.remove(&key);
                        s.report(VideoEvent::RemoteVideoEnded { key });
                    }
                    _ => {}
                }
            }
            s.update(me)
        })
    }

    /// Op 13: the user left; their video ended.
    pub fn remove_user(&self, user_id: Id) {
        let off = RemoteVideo { user_id, ssrc: 0, rtx_ssrc: 0, active: false };
        self.on_remote(off);
    }

    /// Session Description: this connection's DAVE (for `decrypt_video`) and where plain RTCP
    /// feedback (NACK/PLI) goes; the transport seals and sends it.
    pub fn attach(&self, dave: Arc<Mutex<Dave>>, rtcp: mpsc::UnboundedSender<Vec<u8>>) {
        self.with(|s, me| {
            s.media = Some((dave, rtcp));
            s.update(me);
        });
    }

    /// Where NACK/PLI received about my own video go (the transport's video send task).
    pub fn route_feedback(&self, to: mpsc::UnboundedSender<Feedback>) {
        lock(&self.inner).feedback = Some(to);
    }

    /// RTCP feedback received on this connection (for my own video, if any).
    pub fn feedback(&self, fb: Feedback) {
        if let Some(to) = &lock(&self.inner).feedback {
            let _ = to.send(fb);
        }
    }

    /// Whether packets of `ssrc` (video or its RTX) should be queued for decoding.
    /// Authenticated transport arrival feedback includes the other layers too.
    pub fn wants(&self, ssrc: u32) -> bool {
        lock(&self.inner).routes.contains_key(&ssrc)
    }

    pub fn transport_received(&self, ssrc: u32, seq: u16, timestamp: u32, transport_seq: Option<u16>, extensions: u32, now: Instant) {
        let mut state = lock(&self.inner);
        state.extension_ids |= extensions;
        state.reception.received(ssrc, seq, timestamp, transport_seq, now);
    }

    pub fn sender_reports(&self, packet: &[u8], now: Instant) {
        lock(&self.inner).reception.sender_reports(packet, now);
    }

    pub fn transport_reports(&self, now: Instant) -> Vec<Vec<u8>> {
        lock(&self.inner).reception.reports(now)
    }

    /// One wanted video packet, transport-decrypted. `rtx`: PT 104 (unwrap and map to the video
    /// SSRC first).
    pub fn push(&self, rtx: bool, p: RtpPacket<'_>) {
        let mut s = lock(&self.inner);
        let (Some(route), Some(queue)) = (s.routes.get(&p.ssrc), &s.queue) else { return };
        if rtx == (p.ssrc == route.video_ssrc) {
            return; // video on the RTX SSRC or RTX on the video SSRC
        }
        let (seq, payload) = if rtx {
            let Some(unwrapped) = rtp_h264::unwrap_rtx(p.payload) else { return };
            unwrapped
        } else {
            (p.seq, p.payload)
        };
        let item = Item { ssrc: route.video_ssrc, seq, timestamp: p.timestamp, marker: p.marker, payload: payload.to_vec(), rtx };
        if matches!(queue.try_send(item), Err(std_mpsc::TrySendError::Full(_))) {
            s.queue_drops += 1; // NACKed later; distinct from loss before the socket
        }
    }

    /// The manager is done with this connection (call ended, Go Live stopped): ends every
    /// video it announced (`RemoteVideoEnded`), stops decoding and ignores whatever the closing
    /// connection still delivers.
    pub fn end(&self) {
        self.with(|s, me| {
            if s.stream_key.is_none() {
                for user in std::mem::take(&mut s.remote).into_keys() {
                    let key = VideoKey::User(user);
                    s.frames.remove(&key);
                    s.report(VideoEvent::RemoteVideoEnded { key });
                }
            }
            s.ended = true;
            s.update(me);
        });
    }
}

/// One wanted video on the receive thread.
struct Decoding {
    key: VideoKey,
    user: Id,
    depack: Depacketizer,
    playout: Playout,
    ready: bool,
    /// None if openh264 could not start (reported once).
    decoder: Option<Decoder>,
    /// None while all frame slots are taken.
    writer: Option<FrameWriter>,
    /// Last size reported to the UI.
    size: (u32, u32),
    last_packet: Option<Instant>,
    /// Most recent decode or resumption after a silent source.
    last_progress: Instant,
    traffic_since: Instant,
    traffic_bytes: u64,
    started: Instant,
    primary_bytes: u64,
    stats: super::ReceiveStats,
}

/// The "rustcord-video-rx" thread of one connection.
struct RxThread {
    /// Weak: the thread never keeps the connection's state alive.
    state: Weak<Mutex<State>>,
    dave: Arc<Mutex<Dave>>,
    rtcp: mpsc::UnboundedSender<Vec<u8>>,
    frames: Arc<VideoFrames>,
    videos: HashMap<u32, Decoding>,
    /// `State::version` the videos match.
    version: Option<u64>,
}

impl RxThread {
    fn spawn(state: Weak<Mutex<State>>, dave: Arc<Mutex<Dave>>, rtcp: mpsc::UnboundedSender<Vec<u8>>, frames: Arc<VideoFrames>) -> Option<std_mpsc::SyncSender<Item>> {
        let (tx, rx) = std_mpsc::sync_channel(RTP_QUEUE);
        let mut t = RxThread { state, dave, rtcp, frames, videos: HashMap::new(), version: None };
        std::thread::Builder::new().name("rustcord-video-rx".into()).spawn(move || t.run(&rx)).ok()?;
        Some(tx)
    }

    /// Until the queue's sender is dropped (nothing wanted, connection gone).
    fn run(&mut self, queue: &std_mpsc::Receiver<Item>) {
        #[cfg(windows)]
        let _timer = super::TimerPeriod::new();
        let mut next_tick = Instant::now();
        loop {
            let mut feedback_at = next_tick;
            let mut wake = next_tick;
            for d in self.videos.values() {
                if let Some((due, _)) = &d.playout.pending { wake = wake.min(*due); }
                if let Some(repair) = d.depack.first_nack_deadline() { feedback_at = feedback_at.min(repair); }
            }
            wake = wake.min(feedback_at);
            match queue.recv_timeout(wake.saturating_duration_since(Instant::now())) {
                Ok(item) => {
                    self.on_item(item);
                    // Drain only packets already waiting. Bound each batch so repair timers still run.
                    for item in queue.try_iter().take(63) { self.on_item(item); }
                },
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = Instant::now();
            if now >= feedback_at {
                if !self.tick(now) {
                    return;
                }
                next_tick = now + TICK;
            } else {
                for d in self.videos.values_mut() {
                    if d.ready || d.playout.pending.as_ref().is_some_and(|(due, _)| *due <= now) {
                        drain(d, &self.dave, &self.state);
                    }
                }
            }
        }
    }

    /// Follow the routes: new wanted videos get a decoder, unwanted ones are dropped. False =
    /// the connection is gone.
    fn sync(&mut self) -> bool {
        let Some(state) = self.state.upgrade() else { return false };
        let routes: HashMap<u32, (VideoKey, Id)> = {
            let s = lock(&state);
            if self.version == Some(s.version) {
                return true;
            }
            self.version = Some(s.version);
            s.routes.values().map(|r| (r.video_ssrc, (r.key.clone(), r.user))).collect()
        };
        self.videos.retain(|ssrc, d| routes.get(ssrc).is_some_and(|(k, u)| (k, *u) == (&d.key, d.user)));
        for (ssrc, (key, user)) in routes {
            let d = self.videos.entry(ssrc).or_insert_with(|| Decoding {
                key: key.clone(),
                user,
                depack: Depacketizer::default(),
                playout: Playout::default(),
                ready: false,
                decoder: Decoder::new().inspect_err(|e| eprintln!("video: {e}")).ok(),
                writer: None,
                size: (0, 0),
                last_packet: None,
                last_progress: Instant::now(),
                traffic_since: Instant::now(),
                traffic_bytes: 0,
                started: Instant::now(),
                primary_bytes: 0,
                stats: super::ReceiveStats::default(),
            });
            // The slot may have been freed and re-created meanwhile (hidden and shown again).
            let writer = self.frames.writer(key);
            if d.writer.is_none() && writer.is_some() {
                d.depack.wait_for_keyframe(); // the decoder missed frames without a slot
            }
            d.writer = writer;
        }
        true
    }

    fn on_item(&mut self, item: Item) {
        if !self.videos.contains_key(&item.ssrc) && !self.sync() {
            return;
        }
        let Some(d) = self.videos.get_mut(&item.ssrc) else { return };
        let now = Instant::now();
        if !item.payload.is_empty() {
            // A paused stream can resume with a fragmented delta. Give the
            // remaining fragments and the playout timer time to produce it.
            if d.last_packet.is_none_or(|last| now.saturating_duration_since(last) >= FLOWING) {
                d.last_progress = now;
            }
            d.last_packet = Some(now);
        }
        d.traffic_bytes += item.payload.len() as u64;
        d.stats.rtx_packets += u64::from(item.rtx);
        d.stats.padding_packets += u64::from(item.payload.is_empty());
        if !item.rtx {
            d.stats.primary_packets += 1;
            d.primary_bytes += item.payload.len() as u64;
        }
        d.ready |= d.depack.push_owned(item.seq, item.timestamp, item.marker, item.payload, now);
    }

    /// NACKs and keyframe requests. False = the connection is gone.
    fn tick(&mut self, now: Instant) -> bool {
        if !self.sync() {
            return false;
        }
        let Some(state) = self.state.upgrade() else { return false };
        let (transport_packets, transport_reports, receiver_reports, queue_drops, extension_ids) = {
            let s = lock(&state);
            (s.reception.transport_packets, s.reception.transport_reports, s.reception.receiver_reports, s.queue_drops, s.extension_ids)
        };
        for (&ssrc, d) in &mut self.videos {
            if d.writer.is_none() {
                // A frame slot came free: the decoder missed frames, restart at a keyframe.
                d.writer = self.frames.writer(d.key.clone());
                if d.writer.is_some() {
                    d.depack.wait_for_keyframe();
                }
            }
            let lost = d.depack.take_nacks(now);
            if !lost.is_empty() {
                let _ = self.rtcp.send(rtp_h264::nack(0, ssrc, &lost));
            }
            // Expired gaps can unblock buffered frames even without a new RTP packet.
            drain(d, &self.dave, &self.state);
            d.stats.nack_packets += lost.len() as u64;
            let interval = now.saturating_duration_since(d.traffic_since).as_secs_f32();
            if interval >= 1.0 {
                d.stats.mbps = d.traffic_bytes as f32 * 8.0 / interval / 1_000_000.0;
                d.stats.seconds = now.saturating_duration_since(d.started).as_secs_f32();
                d.stats.average_mbps = d.primary_bytes as f32 * 8.0 / d.stats.seconds.max(0.001) / 1_000_000.0;
                d.stats.transport_packets = transport_packets;
                d.stats.transport_reports = transport_reports;
                d.stats.receiver_reports = receiver_reports;
                d.stats.queue_drops = queue_drops;
                d.stats.extension_ids = extension_ids;
                d.stats.keyframe_bypasses = d.depack.keyframe_bypasses();
                if let Some(writer) = &d.writer { writer.receive_statistics(d.stats); }
                d.traffic_since = now;
                d.traffic_bytes = 0;
            }
            let flowing = d.last_packet.is_some_and(|t| now.saturating_duration_since(t) < FLOWING);
            if flowing && d.writer.is_some() && now.saturating_duration_since(d.last_progress) >= DECODE_STALL {
                d.depack.wait_for_keyframe();
            }
            // Recovery must also work when the sender is waiting for a PLI and
            // no media packets arrive. Only wanted videos have a writer here.
            if d.writer.is_some() && d.depack.take_keyframe_request(now) {
                d.stats.keyframe_requests += 1;
                let _ = self.rtcp.send(rtp_h264::pli(0, ssrc));
            }
        }
        true
    }
}

fn drain(d: &mut Decoding, dave: &Mutex<Dave>, state: &Weak<Mutex<State>>) {
    d.ready = false;
    let paced = matches!(d.key, VideoKey::Stream(_)) && d.writer.is_some();
    loop {
        let now = Instant::now();
        if d.playout.pending.is_none() {
            let Some((timestamp, frame)) = d.depack.next_access_unit() else { break };
            let due = if paced { d.playout.deadline(timestamp, now) } else { now };
            d.playout.clock = Some((timestamp, due));
            d.playout.pending = Some((due, frame));
        }
        let Some((_, frame)) = d.playout.pending.take_if(|(due, _)| *due <= now) else { break };
        // Preserve every reference for H.264. Skip the colour conversion only
        // when the next complete picture is already due for display as well.
        let present = d.depack.complete_successor_timestamp()
            .is_none_or(|timestamp| paced && d.playout.deadline(timestamp, now) > now);
        if let Some(size) = decode(d, dave, &frame, present) && let Some(state) = state.upgrade() {
            d.size = size;
            lock(&state).report(VideoEvent::RemoteVideo { key: d.key.clone(), width: size.0, height: size.1 });
        }
    }
}

/// One reassembled frame → DAVE → decoder → frame slot. Some(size) = a new picture size to
/// report. A frame that does not decrypt or decode waits for the next keyframe.
fn decode(d: &mut Decoding, dave: &Mutex<Dave>, frame: &[u8], present: bool) -> Option<(u32, u32)> {
    // No frame slot: not even decrypted; `tick` resyncs at a keyframe once one frees.
    d.writer.as_ref()?;
    // The DAVE lock is held for the decryption only, never across decoding.
    let plain = lock(dave).decrypt_video(d.user, frame);
    let Some(plain) = plain else {
        d.stats.decrypt_errors += 1;
        d.depack.wait_for_keyframe();
        return None;
    };
    let (Some(writer), Some(decoder)) = (&d.writer, &mut d.decoder) else { return None };
    match decoder.decode_for_display(&plain, present.then_some(writer)) {
        Ok(Some(size)) => {
            d.stats.decoded_frames += 1;
            d.stats.coalesced_frames += u64::from(!present);
            d.last_progress = Instant::now();
            (present && size != d.size).then_some(size)
        }
        Ok(_) => None,
        Err(_) => {
            d.stats.decode_errors += 1;
            d.depack.wait_for_keyframe();
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{BackendEvent, EventSink};

    fn rx(stream_key: Option<&str>) -> (VideoRx, Arc<VideoFrames>, std_mpsc::Receiver<BackendEvent>) {
        let (tx, events) = std_mpsc::channel();
        let frames = Arc::new(VideoFrames::default());
        let sink = VoiceEvents(EventSink::new(tx, egui::Context::default()));
        (VideoRx::new(frames.clone(), sink, stream_key.map(String::from)), frames, events)
    }

    fn events(rx: &std_mpsc::Receiver<BackendEvent>) -> Vec<VideoEvent> {
        rx.try_iter().filter_map(|e| if let BackendEvent::Voice(VoiceEvent::Video(v)) = e { Some(v) } else { None }).collect()
    }

    /// `user`'s camera on `ssrc` (RTX `ssrc + 1`); ssrc 0 = off.
    fn cam(user: u64, ssrc: u32) -> RemoteVideo {
        RemoteVideo { user_id: Id(user), ssrc, rtx_ssrc: if ssrc == 0 { 0 } else { ssrc + 1 }, active: ssrc != 0 }
    }

    fn thread_running(rx: &VideoRx) -> bool {
        lock(&rx.inner).queue.is_some()
    }

    fn attach(rx: &VideoRx) {
        rx.attach(Arc::new(Mutex::new(Dave::new(Id(9), Id(2)))), mpsc::unbounded_channel().0);
    }

    fn receiving_thread() -> (VideoRx, RxThread, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (rx, frames, _) = rx(None);
        rx.set_wanted(&VideoKey::User(Id(5)), true);
        rx.on_remote(cam(5, 100));
        let (rtcp, feedback) = mpsc::unbounded_channel();
        let mut thread = RxThread { state: Arc::downgrade(&rx.inner), dave: Arc::new(Mutex::new(Dave::new(Id(9), Id(2)))), rtcp, frames, videos: HashMap::new(), version: None };
        assert!(thread.sync());
        (rx, thread, feedback)
    }

    fn sync_depacketizer(d: &mut Depacketizer, now: Instant) {
        d.push(RtpPacket { ssrc: 100, seq: 1, timestamp: 0, marker: true, payload: &[24, 0, 2, 0x67, 1, 0, 2, 0x65, 1] }, now);
        assert!(d.next_frame().is_some());
    }

    #[test]
    fn expired_loss_requests_recovery_without_another_packet() {
        let (_rx, mut thread, mut feedback) = receiving_thread();
        let now = Instant::now();
        let d = thread.videos.get_mut(&100).unwrap();
        sync_depacketizer(&mut d.depack, now);
        d.last_packet = Some(now);
        d.depack.push(RtpPacket { ssrc: 100, seq: 3, timestamp: 1500, marker: true, payload: &[0x41, 1] }, now);
        assert!(d.depack.next_frame().is_none());
        thread.tick(now + Duration::from_millis(400));
        let replies: Vec<_> = std::iter::from_fn(|| feedback.try_recv().ok()).collect();
        assert!(replies.iter().any(|p| matches!(rtp_h264::parse_feedback(p).as_slice(), [Feedback::Pli { media_ssrc: 100 }])));
    }

    #[test]
    fn flowing_but_stalled_decoder_recovers_with_rate_limited_pli() {
        let (_rx, mut thread, mut feedback) = receiving_thread();
        let now = Instant::now();
        let d = thread.videos.get_mut(&100).unwrap();
        sync_depacketizer(&mut d.depack, now);
        d.last_progress = now;
        d.last_packet = Some(now + DECODE_STALL);
        thread.tick(now + DECODE_STALL);
        assert!(matches!(rtp_h264::parse_feedback(&feedback.try_recv().unwrap()).as_slice(), [Feedback::Pli { media_ssrc: 100 }]));
        thread.tick(now + DECODE_STALL + TICK);
        assert!(feedback.try_recv().is_err(), "do not flood the sender with keyframe requests");
    }

    #[test]
    fn resuming_a_paused_stream_does_not_discard_the_first_delta() {
        let (_rx, mut thread, mut feedback) = receiving_thread();
        let d = thread.videos.get_mut(&100).unwrap();
        let paused = Instant::now() - Duration::from_secs(2);
        sync_depacketizer(&mut d.depack, paused);
        d.last_progress = paused;
        d.last_packet = Some(paused);
        thread.on_item(Item { ssrc: 100, seq: 2, timestamp: 180000, marker: false, payload: vec![0x7c, 0x81, 1], rtx: false });
        thread.tick(Instant::now());
        assert!(feedback.try_recv().is_err());
        thread.on_item(Item { ssrc: 100, seq: 3, timestamp: 180000, marker: true, payload: vec![0x7c, 0x41, 2], rtx: false });
        let d = thread.videos.get_mut(&100).unwrap();
        assert_eq!(d.depack.next_frame().unwrap(), [0, 0, 0, 1, 0x61, 1, 2]);
    }

    #[test]
    fn stream_deadlines_survive_repairs_wrap_and_clock_resets() {
        let mut playout = Playout::default();
        let start = Instant::now();
        let first = u32::MAX - 1500;
        for i in 0..600u32 {
            let timestamp = first.wrapping_add(i * 1500);
            let at = start + Duration::from_secs_f64(f64::from(i) / 60.0);
            let jitter = if i % 15 == 5 { Duration::from_millis(50) } else { Duration::ZERO };
            let due = playout.deadline(timestamp, at + jitter);
            assert!((due - start).abs_diff(at - start + PLAYOUT_DELAY) < Duration::from_micros(100));
            playout.clock = Some((timestamp, due));
        }
        let now = start + Duration::from_secs(12);
        assert_eq!(playout.deadline(0, now), now + PLAYOUT_DELAY);
        playout.clock = Some((123, now));
        assert_eq!(playout.deadline(122, now), now + PLAYOUT_DELAY);
        assert_eq!(playout.deadline(123 + 18_000, now), now + Duration::from_millis(95));
    }

    #[test]
    #[ignore = "real-time Go Live playout benchmark"]
    fn stream_motion_with_repeated_repairs() {
        for (width, height) in [(640, 360), (1920, 1080)] {
            measure_playout(width, height);
        }
    }

    fn measure_playout(width: u32, height: u32) {
        use super::super::{SendLimits, codec::{Encoder, I420}};
        let (rx, frames, _ui) = rx(Some("guild:1:2:5"));
        let key = VideoKey::Stream("guild:1:2:5".into());
        rx.set_wanted(&key, true);
        rx.on_remote(cam(5, 100));
        let mut encoder = Encoder::new(width, height, SendLimits::screen(60, height), true).unwrap();
        let mut picture = I420::new(width, height);
        let start = Instant::now();
        let mut packets = Vec::new();
        let mut seq = 65500u16;
        for index in 0..180u32 {
            let offset = Duration::from_secs_f64(f64::from(index) / 60.0);
            let (y, u, v) = picture.planes_mut();
            u.fill(128);
            v.fill(128);
            for row in y.chunks_exact_mut(width as usize) {
                row.fill(32);
                let x = (index as usize * 5) % (width as usize - 40);
                row[x..x + 40].fill(225);
            }
            let frame = encoder.encode(&picture, false, start + offset).unwrap().unwrap();
            let fragments = rtp_h264::packetize(&frame.annexb, 300);
            let count = fragments.len();
            for (i, payload) in fragments.into_iter().enumerate() {
                let repair = index % 15 == 5 && i == 0;
                let at = if repair { offset + Duration::from_millis(50) } else { offset };
                let timestamp = (u32::MAX - 9000).wrapping_add(index * 1500);
                packets.push((at, Item { ssrc: 100, seq, timestamp, marker: i + 1 == count, payload, rtx: repair }));
                seq = seq.wrapping_add(1);
            }
        }
        packets.sort_by_key(|(at, _)| *at);
        attach(&rx);
        let tx = lock(&rx.inner).queue.clone().unwrap();
        let mut packets = packets.into_iter().peekable();
        let start = Instant::now();
        let mut seen = 0;
        let mut times = Vec::new();
        while start.elapsed() < Duration::from_millis(3300) {
            while packets.peek().is_some_and(|(at, _)| *at <= start.elapsed()) {
                tx.send(packets.next().unwrap().1).unwrap();
            }
            if let Some((generation, _)) = frames.latest(&key) && generation != seen {
                times.push(start.elapsed());
                seen = generation;
            }
            std::thread::sleep(Duration::from_micros(500));
        }
        let mut gaps: Vec<_> = times.windows(2).map(|t| t[1] - t[0]).collect();
        gaps.sort();
        assert!(times.len() > 1, "no moving pictures received");
        eprintln!("{width}x{height}, 180 frames, 12 repairs delayed 50 ms: published {seen}, observed {}, p95 {:?}, max {:?}, gaps >40 ms {}",
            times.len(), gaps[gaps.len() * 95 / 100], gaps.last().unwrap(), gaps.iter().filter(|&&g| g > Duration::from_millis(40)).count());
        assert!(seen >= 175);
        assert!(gaps[gaps.len() * 95 / 100] < Duration::from_millis(35));
    }

    #[test]
    fn recovered_burst_decodes_all_references_and_presents_the_newest_picture() {
        use super::super::{SendLimits, codec::{Encoder, I420}};
        let (_rx, mut thread, _) = receiving_thread();
        let start = Instant::now();
        let mut encoder = Encoder::new(320, 180, SendLimits::screen(60, 1080), true).unwrap();
        let mut picture = I420::new(320, 180);
        let mut seq = 10u16;
        let mut delayed = None;
        for frame in 0..4 {
            picture.planes_mut().0.fill(45 + frame as u8 * 35);
            let encoded = encoder.encode(&picture, false, start + Duration::from_millis(frame * 17)).unwrap().unwrap();
            let packets = rtp_h264::packetize(&encoded.annexb, 96);
            let count = packets.len();
            for (i, payload) in packets.into_iter().enumerate() {
                let item = Item { ssrc: 100, seq, timestamp: frame as u32 * 1500, marker: i + 1 == count, payload, rtx: false };
                seq += 1;
                if frame == 0 && i == 1 { delayed = Some(item); } else { thread.on_item(item); }
            }
        }
        let mut repair = delayed.unwrap();
        repair.rtx = true;
        thread.on_item(repair);
        let video = thread.videos.get_mut(&100).unwrap();
        drain(video, &thread.dave, &thread.state);
        assert_eq!(video.stats.decoded_frames, 4);
        assert_eq!(video.stats.coalesced_frames, 3);
        assert_eq!(video.stats.decode_errors, 0);
        assert_eq!(thread.frames.latest(&video.key).unwrap().0, 1);
    }

    #[test]
    fn padding_alone_does_not_trigger_stall_recovery() {
        let (_rx, mut thread, mut feedback) = receiving_thread();
        let now = Instant::now();
        sync_depacketizer(&mut thread.videos.get_mut(&100).unwrap().depack, now);
        thread.on_item(Item { ssrc: 100, seq: 2, timestamp: 0, marker: true, payload: vec![], rtx: false });
        assert!(thread.videos[&100].last_packet.is_none());
        thread.tick(now + DECODE_STALL);
        assert!(feedback.try_recv().is_err());
    }

    #[test]
    fn a_wanted_stream_requests_its_first_keyframe_without_waiting_for_media() {
        let (_rx, mut thread, mut feedback) = receiving_thread();
        let now = Instant::now();
        thread.tick(now);
        assert!(matches!(rtp_h264::parse_feedback(&feedback.try_recv().unwrap()).as_slice(), [Feedback::Pli { media_ssrc: 100 }]));
        thread.tick(now + TICK);
        assert!(feedback.try_recv().is_err());
        thread.tick(now + Duration::from_secs(2));
        assert!(matches!(rtp_h264::parse_feedback(&feedback.try_recv().unwrap()).as_slice(), [Feedback::Pli { media_ssrc: 100 }]));
    }

    #[test]
    fn decoder_queue_overflow_is_counted_without_growing_the_queue() {
        let (rx, _, _) = rx(None);
        rx.set_wanted(&VideoKey::User(Id(5)), true);
        rx.on_remote(cam(5, 100));
        let (tx, queue) = std_mpsc::sync_channel(1);
        lock(&rx.inner).queue = Some(tx);
        let packet = RtpPacket { ssrc: 100, seq: 1, timestamp: 0, marker: true, payload: &[0x61, 1] };
        rx.push(false, packet);
        rx.push(false, packet);
        assert_eq!(lock(&rx.inner).queue_drops, 1);
        assert_eq!(queue.try_iter().count(), 1);
    }

    #[test]
    fn authenticated_primary_padding_reaches_sequence_tracking() {
        let (rx, _, _) = rx(None);
        rx.set_wanted(&VideoKey::User(Id(5)), true);
        rx.on_remote(cam(5, 100));
        let (tx, queue) = std_mpsc::sync_channel(2);
        lock(&rx.inner).queue = Some(tx);
        rx.push(false, RtpPacket { ssrc: 100, seq: 42, timestamp: 0, marker: true, payload: &[] });
        let item = queue.try_recv().unwrap();
        assert_eq!(item.seq, 42);
        assert!(item.payload.is_empty());
        // An RTX probe has its own sequence space and no original sequence number.
        rx.push(true, RtpPacket { ssrc: 101, seq: 99, timestamp: 0, marker: false, payload: &[] });
        assert!(queue.try_recv().is_err());
    }

    #[test]
    fn hidden_video_never_mutes_late_audio_or_visible_rtx() {
        for stream in [None, Some("guild:10:20:5")] {
            let (rx, _, _) = rx(stream);
            let key = stream.map_or(VideoKey::User(Id(5)), |k| VideoKey::Stream(k.into()));
            assert!(rx.on_remote(cam(5, 100)));
            assert_eq!(rx.sink_wants(), (vec![], vec![100, 101]));
            let payload = |rx: &VideoRx| {
                let (wanted, muted) = rx.sink_wants();
                serde_json::from_str::<serde_json::Value>(&super::super::op15_payload(&wanted, &muted)).unwrap()["d"].clone()
            };
            // Audio is announced later via Speaking: no update to video routing is required.
            let hidden = payload(&rx);
            assert_eq!(hidden["any"], 100);
            assert!(hidden.get("77").is_none());
            assert_eq!(hidden["100"], 0);
            assert!(rx.set_wanted(&key, true));
            let shown = payload(&rx);
            assert_eq!(shown["100"], 100);
            assert!(shown.get("101").is_none(), "visible RTX uses any=100");
            assert!(shown.get("77").is_none(), "audio is never disabled");
            assert!(rx.set_wanted(&key, false));
            assert_eq!(payload(&rx)["any"], 100);
            assert!(rx.on_remote(cam(5, 0)));
            assert_eq!(rx.sink_wants(), (vec![], vec![]));
        }
    }

    #[test]
    fn only_wanted_announced_videos_pass() {
        let (rx, frames, ui) = rx(None);
        let (five, six) = (VideoKey::User(Id(5)), VideoKey::User(Id(6)));
        assert!(!rx.set_wanted(&five, true), "wanted before announced: no SSRC to ask for yet");
        assert!(rx.on_remote(cam(5, 100)), "announced while wanted: op 15");
        assert!(rx.on_remote(cam(6, 200)), "hidden video must be disabled with op 15");
        assert!(!rx.on_remote(cam(5, 100)), "repeated op 12 changes nothing");
        let shown = |key: &VideoKey| VideoEvent::RemoteVideo { key: key.clone(), width: 0, height: 0 };
        assert_eq!(events(&ui), [shown(&five), shown(&six)]);
        assert_eq!(rx.wanted_ssrcs(), [100]);
        assert!(rx.wants(100) && rx.wants(101), "the video and its RTX");
        assert!(!rx.wants(200) && !rx.wants(201) && !rx.wants(7), "not wanted or unknown: dropped before decrypting");
        assert!(!thread_running(&rx), "no thread before media is set up");

        attach(&rx);
        assert!(thread_running(&rx), "started with the first wanted video");
        frames.writer(five.clone()).unwrap().write(2, 2, |px| px.fill(255));
        assert!(rx.set_wanted(&five, false));
        assert!(frames.latest(&five).is_none(), "hiding frees the frame");
        assert!(!rx.wants(100) && !thread_running(&rx), "nothing wanted: no thread");
        assert!(rx.set_wanted(&six, true) && thread_running(&rx));

        // A new SSRC for the same camera re-routes it.
        assert!(rx.on_remote(cam(6, 300)));
        assert!(rx.wants(300) && !rx.wants(200));
        assert!(events(&ui).is_empty());

        // Camera off (op 12 with no video), and a user leaving (op 13).
        assert!(rx.on_remote(cam(6, 0)));
        assert!(!rx.wants(300) && !thread_running(&rx));
        rx.remove_user(Id(5));
        rx.remove_user(Id(5));
        let ended = |key: &VideoKey| VideoEvent::RemoteVideoEnded { key: key.clone() };
        assert_eq!(events(&ui), [ended(&six), ended(&five)], "once each");
    }

    #[test]
    fn an_ended_camera_is_not_wanted_when_it_comes_back() {
        let (rx, _, ui) = rx(None);
        attach(&rx);
        let five = VideoKey::User(Id(5));
        rx.set_wanted(&five, true);
        assert!(rx.on_remote(cam(5, 100)) && thread_running(&rx));
        assert!(rx.on_remote(cam(5, 0)), "camera off");
        assert!(!rx.is_wanted(&five));
        assert!(rx.on_remote(cam(5, 100)), "camera on again: explicitly disable until shown again");
        assert!(!rx.wants(100) && !thread_running(&rx));
        // The same when the user leaves (op 13).
        assert!(rx.set_wanted(&five, true) && thread_running(&rx));
        rx.remove_user(Id(5));
        assert!(!rx.is_wanted(&five) && !thread_running(&rx));
        let (on, off) = (VideoEvent::RemoteVideo { key: five.clone(), width: 0, height: 0 }, VideoEvent::RemoteVideoEnded { key: five });
        assert_eq!(events(&ui), [on.clone(), off.clone(), on, off]);
    }

    #[test]
    fn end_reports_every_camera_once_then_stays_silent() {
        let (rx, _, ui) = rx(None);
        attach(&rx);
        rx.set_wanted(&VideoKey::User(Id(5)), true);
        rx.on_remote(cam(5, 100));
        rx.on_remote(cam(6, 200));
        events(&ui);
        rx.end();
        let mut ended = events(&ui);
        ended.sort_by_key(|e| format!("{e:?}"));
        let end = |id| VideoEvent::RemoteVideoEnded { key: VideoKey::User(Id(id)) };
        assert_eq!(ended, [end(5), end(6)]);
        assert!(!rx.wants(100) && !thread_running(&rx));
        assert!(!rx.on_remote(cam(7, 300)) && !rx.wants(300), "a late op 12 of the closing connection");
        rx.end();
        assert!(events(&ui).is_empty());
    }

    #[test]
    fn go_live_takes_the_owners_video_only() {
        let (rx, _, ui) = rx(Some("guild:1:2:5"));
        let key = VideoKey::Stream("guild:1:2:5".into());
        rx.set_wanted(&key, true);
        assert!(!rx.on_remote(cam(7, 300)) && !rx.wants(300), "not the stream owner");
        assert!(rx.on_remote(cam(5, 100)));
        assert!(rx.wants(100) && rx.wants(101));
        rx.end();
        assert!(events(&ui).is_empty(), "the stream's events come from stream::Video");
    }
}
