#[allow(dead_code)]
#[path = "../../src/voice/transport/packet.rs"]
mod packet;
#[allow(dead_code)]
#[path = "../../src/voice/video/reception.rs"]
mod reception;

fn header() -> packet::RtpHeader {
    let mut h = packet::parse_rtp(&[0x80, 103, 0, 1, 0, 0, 0, 0, 0, 0, 0, 7]).unwrap();
    h.ext_words = 2;
    h
}

#[test]
fn transport_cc_accepts_native_and_webrtc_mappings_but_not_timing_bytes() {
    let h = header();
    assert_eq!(h.transport_sequence(0xbede, &[0x31, 0x12, 0x34, 0x52, 1, 2, 3, 0]), Some(0x1234));
    assert_eq!(h.transport_sequence(0x1000, &[3, 2, 0x12, 0x34, 5, 2, 0x56, 0x78]), Some(0x5678));
    assert_eq!(h.transport_sequence(0xbede, &[0x32, 1, 2, 3, 0x52, 4, 5, 6]), None);
}

#[test]
fn webrtc_mapping_reaches_the_real_congestion_feedback_builder() {
    let h = header();
    let mut rx = reception::Reception::default();
    let now = std::time::Instant::now();
    let seq = h.transport_sequence(0xbede, &[0x31, 0, 42, 0, 0, 0, 0, 0]);
    rx.received(7, 10, 0, seq, now);
    let reports = rx.reports(now + std::time::Duration::from_millis(100));
    assert_eq!(rx.transport_packets, 1);
    assert_eq!(rx.transport_reports, 1);
    assert_eq!((reports[0][0] & 31, reports[0][1]), (15, 205));
    assert_eq!(&reports[0][12..16], &[0, 42, 0, 1]);
}
