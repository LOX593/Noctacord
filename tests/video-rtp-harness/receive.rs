use nocta_rtp::{Depacketizer, RtpPacket};
use std::time::{Duration, Instant};

fn push(d: &mut Depacketizer, seq: u16, ts: u32, marker: bool, payload: &[u8], now: Instant) {
    d.push(RtpPacket { ssrc: 7, seq, timestamp: ts, marker, payload }, now);
}

fn synced(seq: u16, now: Instant) -> Depacketizer {
    let mut d = Depacketizer::default();
    // STAP-A: SPS then IDR, each two bytes.
    push(&mut d, seq, 0, true, &[24, 0, 2, 0x67, 1, 0, 2, 0x65, 1], now);
    assert!(d.next_frame().is_some());
    d
}

#[test]
fn repair_timer_beats_the_feedback_tick_and_cancels_on_reorder() {
    let start = Instant::now();
    let mut d = synced(10, start);
    push(&mut d, 12, 1500, true, &[0x41, 2], start);
    let deadline = d.first_nack_deadline().unwrap();
    assert!(deadline > start && deadline < start + Duration::from_millis(16));
    assert!(d.take_nacks(start).is_empty());
    push(&mut d, 11, 1500, false, &[0x41, 1], start + Duration::from_millis(2));
    assert_eq!(d.first_nack_deadline(), None);
    assert_eq!(d.next_access_unit().unwrap().0, 1500);
    push(&mut d, 14, 3000, true, &[0x41, 3], start);
    assert_eq!(d.take_nacks(deadline), [13]);
    assert_eq!(d.first_nack_deadline(), None);
}

#[test]
fn bandwidth_probe_between_frames_never_becomes_a_loss() {
    for seq in [10u16, u16::MAX - 1] {
        let now = Instant::now();
        let mut d = synced(seq, now);
        push(&mut d, seq.wrapping_add(1), 0, true, &[], now);
        push(&mut d, seq.wrapping_add(2), 1500, true, &[0x41, 2], now);
        assert_eq!(d.next_frame(), Some(vec![0, 0, 0, 1, 0x41, 2]));
        assert!(d.take_nacks(now + Duration::from_millis(40)).is_empty());
        assert!(!d.take_keyframe_request(now));
    }
}

#[test]
fn reordered_padding_fills_the_gap_without_waiting_for_an_idr() {
    let now = Instant::now();
    let mut d = synced(10, now);
    push(&mut d, 12, 1500, true, &[0x41, 2], now);
    assert!(d.next_frame().is_none());
    assert_eq!(d.take_nacks(now + Duration::from_millis(25)), [11]);
    push(&mut d, 11, 0, false, &[], now + Duration::from_millis(30));
    assert!(d.next_frame().is_some());
    assert!(d.take_nacks(now + Duration::from_millis(200)).is_empty());
    assert!(!d.take_keyframe_request(now));
}

#[test]
fn probe_inside_fragmented_frame_ignores_probe_timestamp_and_marker() {
    let now = Instant::now();
    let mut d = synced(10, now);
    push(&mut d, 11, 1500, false, &[0x7c, 0x81, 1], now);
    push(&mut d, 12, 9999, true, &[], now);
    push(&mut d, 13, 1500, true, &[0x7c, 0x41, 2], now);
    assert_eq!(d.next_frame(), Some(vec![0, 0, 0, 1, 0x61, 1, 2]));
    assert!(!d.take_keyframe_request(now));
}

#[test]
fn real_loss_still_requires_a_keyframe() {
    let now = Instant::now();
    let mut d = synced(10, now);
    push(&mut d, 12, 1500, true, &[0x41, 2], now);
    d.take_nacks(now + Duration::from_secs(1));
    assert!(d.next_frame().is_none());
    assert!(d.take_keyframe_request(now + Duration::from_secs(1)));
}

#[test]
fn sixty_fps_with_probes_and_sequence_wrap_keeps_every_frame() {
    let start = Instant::now();
    let mut d = synced(65530, start);
    let mut seq = 65531u16;
    for n in 1..=600u32 {
        let now = start + Duration::from_micros(u64::from(n) * 1_000_000 / 60);
        for _ in 0..3 {
            push(&mut d, seq, 0, false, &[], now);
            seq = seq.wrapping_add(1);
        }
        push(&mut d, seq, n * 1500, true, &[0x41, 2], now);
        seq = seq.wrapping_add(1);
        assert!(d.next_frame().is_some(), "frame {n} froze");
        assert!(d.take_nacks(now).is_empty());
        assert!(!d.take_keyframe_request(now));
    }
}

#[test]
fn padding_only_burst_stays_bounded_and_next_idr_still_works() {
    let now = Instant::now();
    let mut d = synced(0, now);
    for seq in 1..=10_000 { push(&mut d, seq, 0, true, &[], now); }
    assert!(d.next_frame().is_none());
    push(&mut d, 10_001, 1500, true, &[24, 0, 2, 0x67, 1, 0, 2, 0x65, 1], now);
    assert!(d.next_frame().is_some());
}

#[test]
fn complete_idr_bypasses_an_older_unrepaired_frame_immediately() {
    let now = Instant::now();
    let mut d = synced(10, now);
    push(&mut d, 11, 1500, false, &[0x7c, 0x81, 1], now);
    // Packet 12 was lost. A complete newer keyframe must not wait for its timeout.
    push(&mut d, 13, 1500, true, &[0x7c, 0x41, 3], now);
    push(&mut d, 14, 3000, true, &[24, 0, 2, 0x67, 1, 0, 2, 0x65, 4], now);
    let key = d.next_frame().expect("complete recovery keyframe was blocked by old loss");
    assert_eq!(key, [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x65, 4]);
    assert!(d.take_nacks(now + Duration::from_millis(30)).is_empty());
    push(&mut d, 15, 4500, true, &[0x41, 5], now);
    assert!(d.next_frame().is_some());
    assert!(!d.take_keyframe_request(now));
}

#[test]
fn an_incomplete_new_keyframe_cannot_bypass_the_old_gap() {
    let now = Instant::now();
    let mut d = synced(10, now);
    push(&mut d, 12, 1500, true, &[0x41, 1], now);
    push(&mut d, 13, 3000, false, &[24, 0, 2, 0x67, 1, 0, 2, 0x68, 1], now);
    push(&mut d, 14, 3000, false, &[0x7c, 0x85, 1], now);
    // Missing 15 inside the IDR.
    push(&mut d, 16, 3000, true, &[0x7c, 0x45, 3], now);
    assert!(d.next_frame().is_none());
    push(&mut d, 15, 3000, false, &[0x7c, 0x05, 2], now);
    assert!(d.next_frame().is_some(), "repaired IDR must immediately supersede old gap");
}

#[test]
fn a_gap_that_survives_two_nacks_requests_recovery_before_expiration() {
    let now = Instant::now();
    let mut d = synced(10, now);
    push(&mut d, 12, 1500, true, &[0x41, 2], now);
    assert!(!d.take_keyframe_request(now));
    assert_eq!(d.take_nacks(now + Duration::from_millis(25)), [11]);
    assert!(!d.take_keyframe_request(now + Duration::from_millis(25)));
    assert_eq!(d.take_nacks(now + Duration::from_millis(130)), [11]);
    assert!(d.take_keyframe_request(now + Duration::from_millis(130)));
    assert!(!d.take_keyframe_request(now + Duration::from_millis(140)));
    // A late repair is still useful: requesting a keyframe doesn't discard it.
    push(&mut d, 11, 1500, false, &[0x41, 1], now + Duration::from_millis(150));
    assert!(d.next_frame().is_some());
}
