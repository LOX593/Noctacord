//! Authenticated network arrival feedback, measured before the decoder queue.
//! Native UDP uses transport-CC extension 5; reports use WebRTC RTPFB/FMT 15.
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

const WINDOW: i64 = 8192;
const BATCH: i64 = 256;

pub struct Reception {
    epoch: Instant,
    arrivals: BTreeMap<i64, i64>,
    highest: Option<i64>,
    next: Option<i64>,
    feedback_seq: u8,
    sources: HashMap<u32, Source>,
    last_rr: Instant,
    pub transport_packets: u64,
    pub transport_reports: u64,
    pub receiver_reports: u64,
}

impl Default for Reception {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            epoch: now,
            arrivals: BTreeMap::new(),
            highest: None,
            next: None,
            feedback_seq: 0,
            sources: HashMap::new(),
            last_rr: now,
            transport_packets: 0,
            transport_reports: 0,
            receiver_reports: 0,
        }
    }
}

impl Reception {
    pub fn received(&mut self, ssrc: u32, seq: u16, timestamp: u32, transport_seq: Option<u16>, now: Instant) {
        let us = now.saturating_duration_since(self.epoch).as_micros().min(i64::MAX as u128) as i64;
        if self.sources.contains_key(&ssrc) || self.sources.len() < 64 {
            self.sources.entry(ssrc).or_insert_with(|| Source::new(seq)).received(seq, timestamp, us, now);
        }
        let Some(seq) = transport_seq else { return };
        self.transport_packets += 1;
        let extended = self.highest.map_or(i64::from(seq), |h| h + i64::from(seq.wrapping_sub(h as u16) as i16));
        if self.next.is_some_and(|next| extended < next) {
            return;
        }
        let high = self.highest.unwrap_or(extended).max(extended);
        self.highest = Some(high);
        let floor = high - WINDOW + 1;
        while self.arrivals.first_key_value().is_some_and(|(seq, _)| *seq < floor) {
            self.arrivals.pop_first();
        }
        self.arrivals.entry(extended).or_insert(us);
        if let Some(next) = &mut self.next {
            *next = (*next).max(floor);
        }
    }

    pub fn sender_reports(&mut self, mut packet: &[u8], now: Instant) {
        while packet.len() >= 4 && packet[0] >> 6 == 2 {
            let len = (usize::from(u16::from_be_bytes([packet[2], packet[3]])) + 1) * 4;
            let Some(part) = packet.get(..len) else { break };
            if part[1] == 200 && len >= 28 {
                let ssrc = u32::from_be_bytes(part[4..8].try_into().unwrap());
                if let Some(source) = self.sources.get_mut(&ssrc) {
                    source.sr = Some((u32::from_be_bytes(part[10..14].try_into().unwrap()), now));
                }
            }
            packet = &packet[len..];
        }
    }

    /// At most two sub-MTU transport reports per 100 ms; one RR per second.
    pub fn reports(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let mut reports = Vec::new();
        for _ in 0..2 {
            let Some(report) = self.transport_report() else { break };
            self.transport_reports += 1;
            reports.push(report);
        }
        if now.saturating_duration_since(self.last_rr) >= Duration::from_secs(1) {
            self.last_rr = now;
            self.sources.retain(|_, s| now.saturating_duration_since(s.last_seen) < Duration::from_secs(10));
            // Up to 64 sources, 31 blocks per RTCP RR (five-bit report count).
            let active: Vec<u32> = self
                .sources
                .iter()
                .filter(|(_, s)| now.saturating_duration_since(s.last_seen) < Duration::from_secs(10))
                .map(|(ssrc, _)| *ssrc)
                .collect();
            for chunk in active.chunks(31) {
                let mut out = vec![0x80 | chunk.len() as u8, 201, 0, 0, 0, 0, 0, 0];
                for &ssrc in chunk {
                    self.sources.get_mut(&ssrc).unwrap().block(ssrc, now, &mut out);
                }
                let len = (out.len() / 4 - 1) as u16;
                out[2..4].copy_from_slice(&len.to_be_bytes());
                self.receiver_reports += 1;
                reports.push(out);
            }
        }
        reports
    }

    fn transport_report(&mut self) -> Option<Vec<u8>> {
        let (&first, &first_us) = self.arrivals.first_key_value()?;
        let base = self.next.unwrap_or(first);
        let end = self.highest?.min(base + BATCH - 1);
        let reference = first_us / 64_000;
        let mut previous = reference * 64_000;
        let mut symbols = Vec::with_capacity(BATCH as usize);
        let mut deltas = Vec::with_capacity(BATCH as usize * 2);
        for seq in base..=end {
            match self.arrivals.get(&seq) {
                None => symbols.push(0u16),
                Some(&us) => {
                    let delta = (us - previous + 125).div_euclid(250);
                    let Ok(delta) = i16::try_from(delta) else { break };
                    symbols.push(2u16);
                    deltas.extend_from_slice(&delta.to_be_bytes());
                    previous += i64::from(delta) * 250;
                }
            }
        }
        if symbols.is_empty() {
            return None;
        }
        let mut out = vec![0x8f, 205, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        out.extend_from_slice(&(base as u16).to_be_bytes());
        out.extend_from_slice(&(symbols.len() as u16).to_be_bytes());
        out.extend_from_slice(&(reference as u32).to_be_bytes()[1..]);
        out.push(self.feedback_seq);
        self.feedback_seq = self.feedback_seq.wrapping_add(1);
        for chunk in symbols.chunks(7) {
            let mut word = 0xc000u16; // two-bit status vector, seven symbols
            for (i, symbol) in chunk.iter().enumerate() {
                word |= symbol << (12 - i * 2);
            }
            out.extend_from_slice(&word.to_be_bytes());
        }
        out.extend(deltas);
        let padding = (4 - out.len() % 4) % 4;
        out.resize(out.len().div_ceil(4) * 4, 0);
        if padding != 0 {
            out[0] |= 0x20;
            *out.last_mut().unwrap() = padding as u8;
        }
        let len = (out.len() / 4 - 1) as u16;
        out[2..4].copy_from_slice(&len.to_be_bytes());
        let next = base + symbols.len() as i64;
        self.arrivals = self.arrivals.split_off(&next);
        self.next = Some(next);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent reader for the two-bit vectors emitted here; reconstruct arrival times.
    fn arrivals(packet: &[u8]) -> Vec<(u16, Option<i64>)> {
        assert_eq!([packet[0] & !0x20, packet[1]], [0x8f, 205]);
        assert_eq!((usize::from(u16::from_be_bytes([packet[2], packet[3]])) + 1) * 4, packet.len());
        let base = u16::from_be_bytes([packet[12], packet[13]]);
        let count = usize::from(u16::from_be_bytes([packet[14], packet[15]]));
        let mut time = i64::from(u32::from_be_bytes([0, packet[16], packet[17], packet[18]])) * 64_000;
        let mut symbols = Vec::new();
        let mut pos = 20;
        while symbols.len() < count {
            let word = u16::from_be_bytes([packet[pos], packet[pos + 1]]);
            assert_eq!(word >> 14, 3);
            for shift in [12, 10, 8, 6, 4, 2, 0] {
                symbols.push((word >> shift) & 3);
            }
            pos += 2;
        }
        symbols[..count]
            .iter()
            .enumerate()
            .map(|(i, symbol)| {
                let value = match symbol {
                    0 => None,
                    2 => {
                        let delta = i16::from_be_bytes([packet[pos], packet[pos + 1]]);
                        pos += 2;
                        time += i64::from(delta) * 250;
                        Some(time)
                    }
                    _ => panic!("unexpected symbol"),
                };
                (base.wrapping_add(i as u16), value)
            })
            .collect()
    }

    #[test]
    fn transport_wire_fixture_and_no_feedback_without_extension() {
        let mut r = Reception::default();
        r.received(7, 10, 900, None, r.epoch + Duration::from_millis(1));
        assert!(r.reports(r.epoch + Duration::from_millis(100)).is_empty());
        r.received(7, 11, 1800, Some(42), r.epoch + Duration::from_millis(1));
        let reports = r.reports(r.epoch + Duration::from_millis(100));
        assert_eq!(
            reports,
            vec![vec![0x8f, 205, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 0, 1, 0, 0, 0, 0, 0xe0, 0, 0, 4]]
        );
        assert!(r.reports(r.epoch + Duration::from_millis(200)).is_empty());
    }

    #[test]
    fn transport_wrap_reorder_duplicates_loss_and_following_report() {
        let mut r = Reception::default();
        for (seq, ms) in [(65534, 100), (0, 103), (65535, 105), (0, 106), (2, 110)] {
            r.received(7, seq, 0, Some(seq), r.epoch + Duration::from_millis(ms));
        }
        let report = r.reports(r.epoch + Duration::from_millis(150)).remove(0);
        assert_eq!(
            arrivals(&report),
            vec![(65534, Some(100000)), (65535, Some(105000)), (0, Some(103000)), (1, None), (2, Some(110000))]
        );
        // A late packet already reported cannot be counted as a new wrap or move the cursor.
        r.received(7, 1, 0, Some(1), r.epoch + Duration::from_millis(180));
        assert!(r.reports(r.epoch + Duration::from_millis(200)).is_empty());
        r.received(7, 5, 0, Some(5), r.epoch + Duration::from_millis(250));
        let report = r.reports(r.epoch + Duration::from_millis(300)).remove(0);
        assert_eq!(report[19], 1);
        assert_eq!(arrivals(&report), vec![(3, None), (4, None), (5, Some(250000))]);
    }

    #[test]
    fn feedback_is_bounded_and_idle_does_not_invent_loss() {
        let mut r = Reception::default();
        for i in 0..20000 {
            r.received(7, i as u16, i * 90, Some(i as u16), r.epoch + Duration::from_micros(u64::from(i) * 100));
        }
        assert_eq!(r.arrivals.len(), WINDOW as usize);
        let reports = r.reports(r.epoch + Duration::from_millis(2100));
        assert_eq!(reports.iter().filter(|p| p[1] == 205).count(), 2);
        assert!(reports.iter().all(|p| p.len() < 1100));
        for report in reports.iter().filter(|p| p[1] == 205) {
            assert_eq!(arrivals(report).len(), BATCH as usize);
        }
        for _ in 0..32 {
            r.reports(r.epoch + Duration::from_millis(2200));
        }
        assert!(r.arrivals.is_empty());
        assert!(r.reports(r.epoch + Duration::from_millis(2300)).is_empty());
        // A long pause starts a new reference time, without an overflowing signed delta.
        r.received(7, 20000, 0, Some(20000), r.epoch + Duration::from_secs(60));
        let reports = r.reports(r.epoch + Duration::from_secs(60));
        assert_eq!(arrivals(&reports[0]), vec![(20000, Some(60_000_000))]);
    }

    #[test]
    fn receiver_report_loss_wrap_jitter_and_sender_report_delay() {
        let mut r = Reception::default();
        for (seq, ts, ms) in [(65534, 0, 0), (0, 1800, 20), (1, 2700, 30)] {
            r.received(7, seq, ts, None, r.epoch + Duration::from_millis(ms));
        }
        let mut sr = vec![0x80, 200, 0, 6];
        for word in [7u32, 0x12345678, 0x9abcdef0, 0, 3, 1000] {
            sr.extend(word.to_be_bytes());
        }
        r.sender_reports(&sr, r.epoch + Duration::from_millis(500));
        let rr = r.reports(r.epoch + Duration::from_secs(1)).remove(0);
        assert_eq!(&rr[..4], &[0x81, 201, 0, 7]);
        assert_eq!(rr.len(), 32);
        let word = |i| u32::from_be_bytes(rr[i..i + 4].try_into().unwrap());
        assert_eq!(word(8), 7);
        assert_eq!(rr[12], 64); // one of four primary packets missing (25%)
        assert_eq!(&rr[13..16], &[0, 0, 1]);
        assert_eq!(word(16), 65537);
        assert_eq!(word(20), 0); // perfectly paced arrivals
        assert_eq!(word(24), 0x56789abc);
        assert_eq!(word(28), 32768); // 0.5 s since SR, in 1/65536 s units
        // Sender restart is confirmed only by two consecutive packets after a large jump.
        r.received(7, 10000, 0, None, r.epoch + Duration::from_millis(1010));
        r.received(7, 10001, 0, None, r.epoch + Duration::from_millis(1020));
        let rr = r.reports(r.epoch + Duration::from_secs(2)).remove(0);
        assert_eq!(&rr[12..16], &[0, 0, 0, 0]);
    }
}

struct Source {
    base: u16,
    max: u16,
    cycles: u32,
    bad_seq: u32,
    received: u32,
    prior_expected: u32,
    prior_received: u32,
    transit: Option<i32>,
    jitter: f64,
    last_seen: Instant,
    sr: Option<(u32, Instant)>,
}

impl Source {
    fn new(seq: u16) -> Self {
        Self {
            base: seq,
            max: seq,
            cycles: 0,
            bad_seq: 65_537,
            received: 0,
            prior_expected: 0,
            prior_received: 0,
            transit: None,
            jitter: 0.0,
            last_seen: Instant::now(),
            sr: None,
        }
    }

    fn received(&mut self, seq: u16, timestamp: u32, us: i64, now: Instant) {
        // RFC 3550 A.1: wrap, reordering, and a confirmed sender sequence restart.
        let delta = seq.wrapping_sub(self.max);
        if delta < 3000 {
            if seq < self.max {
                self.cycles = self.cycles.wrapping_add(65_536);
            }
            self.max = seq;
        } else if delta <= 65_436 {
            if u32::from(seq) == self.bad_seq {
                *self = Self::new(seq);
            } else {
                self.bad_seq = u32::from(seq.wrapping_add(1));
                return;
            }
        }
        self.received = self.received.wrapping_add(1);
        self.last_seen = now;
        let transit = ((us as u64 * 90 / 1000) as u32).wrapping_sub(timestamp) as i32;
        if let Some(old) = self.transit {
            let d = f64::from(transit.wrapping_sub(old)).abs();
            self.jitter += (d - self.jitter) / 16.0;
        }
        self.transit = Some(transit);
    }

    fn block(&mut self, ssrc: u32, now: Instant, out: &mut Vec<u8>) {
        let high = self.cycles.wrapping_add(u32::from(self.max));
        let expected = high.wrapping_sub(u32::from(self.base)).wrapping_add(1);
        let expected_interval = expected.wrapping_sub(self.prior_expected);
        let received_interval = self.received.wrapping_sub(self.prior_received);
        let lost_interval = i64::from(expected_interval) - i64::from(received_interval);
        let fraction = if expected_interval == 0 || lost_interval <= 0 {
            0
        } else {
            ((lost_interval * 256) / i64::from(expected_interval)).min(255) as u8
        };
        self.prior_expected = expected;
        self.prior_received = self.received;
        let lost = (i64::from(expected) - i64::from(self.received)).clamp(-8_388_608, 8_388_607) as i32;
        let (lsr, delay) = self.sr.map_or((0, 0), |(lsr, at)| {
            (lsr, (now.saturating_duration_since(at).as_secs_f64() * 65536.0).min(f64::from(u32::MAX)) as u32)
        });
        out.extend_from_slice(&ssrc.to_be_bytes());
        out.push(fraction);
        out.extend_from_slice(&lost.to_be_bytes()[1..]);
        for word in [high, self.jitter as u32, lsr, delay] {
            out.extend_from_slice(&word.to_be_bytes());
        }
    }
}
