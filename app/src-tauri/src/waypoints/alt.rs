//! WAYPOINTS, speed of the HEIGHT: the Altitude the windows use between two readings of the game while Smooth Motion is on. The distance and the
//! descent angle are made from it (geo::sight). Kept apart from est.rs (the position and the heading), so nothing there changes its behaviour.
//!
//! Measured on 17 Dec 2026 in Burak's own flights (371 readings, Status.json read only): the height just before a new reading was off by 78 m (median,
//! 90 %: 769 m) when the last reading was held, and by 28 m (195 m) when it was carried on at the speed of the last two readings (below 500 m: 16 and
//! 8 m). How that speed changes added nothing, so it is not used. It is worse than holding in about 1 reading in 4 (a dive that levels off).
//!
//! The rules are those of the position: carried on a gap and a quarter (1 to 2.5 s) past the last reading, then it stands still. The same height in a
//! later write stops it at once. A change of how the ship moves, or of what the height is measured from, drops the old speed. It never goes below the
//! ground. The picture follows the estimate like a critically damped spring, so neither its value nor its speed jumps when a reading comes.
use super::est::{follow, push, ACTIVE_S, MAX_GAP_S, MIN_GAP_S, POS_LEAD, POS_MAX_S, POS_MIN_S, PROBE};
use std::collections::VecDeque;
use std::time::Instant;

/// Faster up or down than this (m/s) is not a ship moving but the number changing its meaning: it is not carried on.
const MAX_CLIMB: f64 = 20_000.0;

#[derive(Default, Clone, Debug)]
pub struct AltEst {
    q: VecDeque<(Instant, f64)>,
    /// What was shown at the newest reading minus what the estimate says there, and how fast that is changing (metres).
    e: f64,
    v: f64,
    last: Option<Instant>,
}

fn secs(a: Instant, b: Instant) -> f64 { a.saturating_duration_since(b).as_secs_f64() }

impl AltEst {
    pub fn clear(&mut self) { *self = AltEst::default(); }

    /// A new reading (`at`: when it was read). No height clears everything. `reset`: the way the ship moves, or what the height is measured from, has
    /// changed: the old speed is dropped, the picture still carries on from where it was.
    pub fn observe(&mut self, at: Instant, alt: Option<f64>, reset: bool) {
        let Some(h) = alt.filter(|h| h.is_finite()) else { self.clear(); return };
        // what is shown now and how fast it is changing, before the reading changes the estimate
        let before = self.shown(at).map(|b| {
            let back = |n: u32| at.checked_sub(PROBE * n).and_then(|t| self.shown(t));
            (b, back(1).zip(back(2)))
        });
        if reset { self.q.clear(); }
        push(&mut self.q, at, h);
        self.last = Some(at);
        self.e = 0.0;
        self.v = 0.0;
        let (Some((b, prev)), Some(&(t, newest))) = (before, self.q.back()) else { return };
        let (moved, speed) = self.model(secs(at, t));
        self.e = b - (newest + moved);
        // (the speed of the picture: a second order step back, 3 f(t) - 4 f(t-h) + f(t-2h) over 2 h)
        self.v = prev.map(|(q1, q2)| (3.0 * b - 4.0 * q1 + q2) / (2.0 * PROBE.as_secs_f64()) - speed).filter(|v| v.is_finite()).unwrap_or(0.0);
    }

    /// How far the height has gone on (metres) and how fast it is going, `age` seconds after the newest reading.
    fn model(&self, age: f64) -> (f64, f64) {
        let n = self.q.len();
        if n < 2 { return (0.0, 0.0); }
        let ((t2, h2), (t1, h1)) = (self.q[n - 1], self.q[n - 2]);
        let dt = secs(t2, t1);
        if !(MIN_GAP_S..=MAX_GAP_S).contains(&dt) { return (0.0, 0.0); }
        let rate = (h2 - h1) / dt;
        if rate.abs() > MAX_CLIMB { return (0.0, 0.0); }
        let lead = (POS_LEAD * dt).clamp(POS_MIN_S, POS_MAX_S);
        let age = age.max(0.0);
        (rate * age.min(lead), if age < lead { rate } else { 0.0 })
    }

    /// The height to show at `now` (None before any reading).
    pub fn shown(&self, now: Instant) -> Option<f64> {
        let &(t, h) = self.q.back()?;
        let slide = follow(self.e, self.v, self.last.map(|l| secs(now, l)).unwrap_or(0.0)).0;
        Some((h + self.model(secs(now, t)).0 + slide).max(0.0))
    }

    /// Can it still change by itself?
    pub fn active(&self, now: Instant) -> bool { self.last.is_some_and(|t| secs(now, t) < ACTIVE_S) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(t0: Instant, s: f64) -> Instant { t0 + Duration::from_millis((s * 1000.0) as u64) }
    /// Readings one a second, the first at t0.
    fn fed(t0: Instant, heights: &[f64]) -> AltEst {
        let mut e = AltEst::default();
        for (k, h) in heights.iter().enumerate() { e.observe(at(t0, k as f64), Some(*h), false); }
        e
    }

    #[test]
    fn one_reading_is_held_and_no_height_clears() {
        let t0 = Instant::now();
        let mut e = fed(t0, &[3000.0]);
        assert_eq!(e.shown(at(t0, 2.0)), Some(3000.0));
        e.observe(at(t0, 1.0), None, false);
        assert_eq!(e.shown(at(t0, 2.0)), None);
        assert!(!e.active(at(t0, 2.0)));
    }

    #[test]
    fn a_dive_is_carried_on_to_the_next_reading_and_then_stands() {
        let t0 = Instant::now();
        let e = fed(t0, &[2000.0, 1900.0]);
        let h = e.shown(at(t0, 2.0)).unwrap();
        assert!((h - 1800.0).abs() < 1.0, "100 m a second, one second on: {h}");
        // a gap and a quarter past the reading it stops
        let (a, b) = (e.shown(at(t0, 2.25)).unwrap(), e.shown(at(t0, 9.0)).unwrap());
        assert!((a - 1775.0).abs() < 1.0 && (b - 1775.0).abs() < 0.01, "{a} {b}");
        assert!(e.active(at(t0, 2.0)) && !e.active(at(t0, 6.0)));
    }

    #[test]
    fn a_reading_never_makes_the_shown_height_jump() {
        let t0 = Instant::now();
        let mut e = fed(t0, &[2000.0, 1900.0]);
        for (k, h) in [(2.0, 1750.0), (3.0, 1745.0), (4.0, 1900.0)] {
            let before = e.shown(at(t0, k)).unwrap();
            e.observe(at(t0, k), Some(h), false);
            let after = e.shown(at(t0, k)).unwrap();
            assert!((before - after).abs() < 0.01, "{k}: {before} {after}");
            // and it settles on the reading's own estimate within a second
            assert!((e.shown(at(t0, k + 0.999)).unwrap() - (h + e.model(0.999).0)).abs() < 1.0, "{k}");
        }
    }

    #[test]
    fn the_same_height_again_stops_it_at_once() {
        let t0 = Instant::now();
        let e = fed(t0, &[2000.0, 1900.0, 1900.0]);
        for s in [3.0, 4.0, 8.0] { assert!((e.shown(at(t0, s)).unwrap() - 1900.0).abs() < 1.0, "{s}"); }
    }

    #[test]
    fn it_never_goes_below_the_ground() {
        let t0 = Instant::now();
        let e = fed(t0, &[100.0, 10.0]);
        for k in 0..60 { assert!(e.shown(at(t0, 1.0 + k as f64 * 0.05)).unwrap() >= 0.0); }
        assert_eq!(e.shown(at(t0, 4.0)), Some(0.0));
    }

    #[test]
    fn a_change_of_meaning_is_not_a_climb() {
        let t0 = Instant::now();
        let mut e = fed(t0, &[2000.0, 1980.0]);
        e.observe(at(t0, 2.0), Some(2330.0), true);
        let h = e.shown(at(t0, 3.5)).unwrap();
        assert!((h - 2330.0).abs() < 1.0, "not carried on upwards: {h}");
        // nor is a jump no ship can make
        let e = fed(t0, &[100.0, 90_000.0]);
        assert!((e.shown(at(t0, 3.0)).unwrap() - 90_000.0).abs() < 1.0);
    }

    /// The real code against flights captured read only (one JSON object a line: arr (seconds), alt, fl, body): how far the height shown just before
    /// each new reading was from it, against holding the last one. Run: WP_CAP=a.jsonl;b.jsonl cargo test --release replay_the_height -- --ignored
    /// --nocapture (WP_MAX_ALT: only below that altitude). The captures hold Burak's positions: they stay out of the repository.
    #[test]
    #[ignore]
    fn replay_the_height() {
        let Ok(paths) = std::env::var("WP_CAP") else { return };
        let max = std::env::var("WP_MAX_ALT").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(30_000.0);
        let (mut held, mut est): (Vec<f64>, Vec<f64>) = Default::default();
        for p in paths.split(';').filter(|p| !p.is_empty()) {
            let t0 = Instant::now();
            let mut e = AltEst::default();
            let (mut base, mut last): (Option<f64>, Option<(f64, f64, u64, String)>) = (None, None);
            for l in std::fs::read_to_string(p).unwrap().lines() {
                let Ok(r) = serde_json::from_str::<serde_json::Value>(l) else { continue };
                let (Some(arr), Some(alt)) = (r["arr"].as_f64(), r["alt"].as_f64()) else { continue };
                let (fl, body) = (r["fl"].as_u64().unwrap_or(0), r["body"].as_str().unwrap_or("").to_string());
                let t = at(t0, arr - *base.get_or_insert(arr));
                let mut reset = false;
                if let Some((la, h, lfl, lbody)) = &last {
                    let same = *lbody == body && arr - la <= 60.0;
                    if !same { e.clear(); }
                    reset = (lfl ^ fl) & (super::super::MOTION_FLAGS | (1 << 29)) != 0;
                    if same && !reset && arr - la <= 2.5 && alt <= max && alt != *h {
                        if let Some(s) = e.shown(t) { held.push((h - alt).abs()); est.push((s - alt).abs()); }
                    }
                }
                e.observe(t, Some(alt), reset);
                last = Some((arr, alt, fl, body));
            }
        }
        let q = |v: &mut Vec<f64>, p: f64| { v.sort_by(f64::total_cmp); if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * p) as usize] } };
        eprintln!("height below {max} m, {} readings: held median {:.1} m, 90 % {:.1} m; shown median {:.1} m, 90 % {:.1} m", held.len(), q(&mut held, 0.5), q(&mut held, 0.9), q(&mut est, 0.5), q(&mut est, 0.9));
    }
}
