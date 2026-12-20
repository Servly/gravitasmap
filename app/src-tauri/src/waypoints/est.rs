//! WAYPOINTS, speed: what the windows show BETWEEN two readings of the game.
//!
//! Measured on 15 Dec 2026 in Burak's own flights (Status.json read only, the file's modified time checked every 3 ms): the game writes the file about
//! once a second (169 of 201 gaps in one flight were exactly 1 s, the median 1.00 s, 90 % within 2 s, now and then 12 to 23 s), a write reaches GRAVITAS
//! a few milliseconds after it is made, the position has 6 decimals (1.8 cm on a body of 1000 km radius, far finer than anything shown) and the heading
//! is a whole degree. At 300 m a second the ship is 300 m on from one reading to the next. Nothing here can make the game write more often.
//!
//! So between two readings the picture moves on by an ESTIMATE and slides to each new reading instead of jumping to it:
//!   1. POSITION: the speed of the last two readings and, from the last three, how the speed is changing (capped, and never turning a stopping ship
//!      round), a gap and a quarter (1 to 2.5 s) past the last reading, then it stands still;
//!   2. HEADING: held, unless the last two turns were the same way and at least 3 degrees a second (a real turn): then it goes on at that rate for 1 s.
//!      A single whole-degree step is noise, not a turn;
//!   3. the picture follows that estimate like a critically damped spring (GLIDE_W): when a reading comes, its place AND its speed carry on from what
//!      was shown, so nothing jumps and nothing kinks. (The first version let the offset die away: at every reading the picture's speed jumped by
//!      about 170 m/s, which looks like "going straight, suddenly turn left". Now it jumps by about 2 m/s.)
//! Nothing of it is kept: no file, no trail point, Save Here and the observed step use the real readings only. A switch (Smooth Motion) turns it off.
//!
//! How close it comes (15 Dec, 592 readings of three flights, from the ground to the supercruise approach, the picture against a curve through ALL
//! the readings, `research` script eval5.py; a proxy, because the curve is made of the same readings): position error median 35 m before, 23 m now
//! (90 %: 311 and 204 m), below 3 km altitude 33 and 23 m; the heading 3.5 and 2.5 degrees (a held heading: 1.8). A turn cannot be known before it is
//! written, so the heading gains little in accuracy: its gain is that it slides. Chosen on a small sample, all ship flights: to be measured again on more
//! (the SRV is not measured).
use super::geo;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Two writes closer than this are one write (the game rewrites the file in two steps now and then).
const SAME_WRITE: Duration = Duration::from_millis(300);
/// A gap longer than this says nothing about how fast the ship goes, a shorter one is a rewrite.
pub(super) const MAX_GAP_S: f64 = 12.0;
pub(super) const MIN_GAP_S: f64 = 0.2;
/// How far past the last reading the position goes, in gaps (the next reading is about one gap away), and the least and most in seconds.
pub(super) const POS_LEAD: f64 = 1.25;
pub(super) const POS_MIN_S: f64 = 1.0;
pub(super) const POS_MAX_S: f64 = 2.5;
/// The fastest a ship goes where the game still gives a position (m/s; low over a body in supercruise it is 10 to 90 km/s in the flights measured):
/// a bigger "speed" is a jump (a new place), not movement.
const MAX_SPEED: f64 = 300_000.0;
/// The speed may change by at most this part of itself every second (a ship does not double its speed in a second more than once).
const ACC_CAP: f64 = 1.0;
/// A ship that is turning goes on turning at this part of the rate, for at most this many seconds, never faster than a ship turns (degrees a second);
/// below HD_GATE_DPS (twice in a row, the same way) a change of heading is a single step of the whole degrees, not a turn.
const HD_K: f64 = 1.0;
const HD_MAX_S: f64 = 1.0;
const MAX_TURN_DPS: f64 = 90.0;
const HD_GATE_DPS: f64 = 3.0;
/// How quickly the picture settles on the estimate (1/s, critically damped: about half a second to settle). A bigger number follows the readings
/// closer and kinks more (10: 23 m median, kink 2 m/s; 12: 22 m, 3 m/s; 8: 25 m, 1.2 m/s).
const GLIDE_W: f64 = 10.0;
/// The heading is a whole degree: a step of a degree or two is the game's rounding (a ship turning slowly gives a step every few seconds), not a jerk of
/// the ship. A step that small is slid over about a second (HD_W_SLOW), a real turn (more than HD_BIG_DEG off) at GLIDE_W, in between by degrees.
/// (Burak, 16 Dec: in a straight flight the compass and the map still jumped now and then. The picture followed every whole-degree step in a third of a second.)
const HD_W_SLOW: f64 = 2.0;
const HD_SMALL_DEG: f64 = 1.5;
const HD_BIG_DEG: f64 = 8.0;
/// The jump (metres) the picture does not slide over but shows at once.
const MAX_GLIDE_M: f64 = 100_000.0;
/// How fast the picture is going is looked at over two steps of this many milliseconds (for the speed to carry on from the reading).
pub(super) const PROBE: Duration = Duration::from_millis(5);
/// After this many seconds without a new reading the picture stands still and needs no more drawing.
pub(super) const ACTIVE_S: f64 = 4.0;

/// What is shown: the position and the heading (either can be missing).
pub type Shown = (Option<(f64, f64)>, Option<f64>);
/// East and north, metres (or metres a second).
type V2 = (f64, f64);

#[derive(Default, Clone, Debug)]
pub struct Est {
    pos: VecDeque<(Instant, (f64, f64))>,
    hd: VecDeque<(Instant, f64)>,
    radius: f64,
    /// What was shown at the newest reading minus what the estimate says there, and how fast that is changing (metres east and north, degrees):
    /// the picture's own place and speed carry on from here and settle on the estimate (GLIDE_W).
    pe: V2,
    pv: V2,
    he: f64,
    hv: f64,
    /// the stiffness the heading follows at since the newest reading (`hd_glide_w`)
    hw: f64,
    last: Option<Instant>,
}

fn ball(radius: f64) -> f64 { if radius.is_finite() && radius > 0.0 { radius } else { geo::FALLBACK_RADIUS } }

/// Where a ship comes to going `dist` metres from `from` along `bearing` (degrees) on a ball of this radius.
pub fn dest(radius: f64, from: (f64, f64), bearing: f64, dist: f64) -> (f64, f64) {
    let r = ball(radius);
    let (la1, lo1, b, d) = (from.0.to_radians(), from.1.to_radians(), bearing.to_radians(), dist / r);
    let la2 = (la1.sin() * d.cos() + la1.cos() * d.sin() * b.cos()).clamp(-1.0, 1.0).asin();
    let lo2 = lo1 + (b.sin() * d.sin() * la1.cos()).atan2(d.cos() - la1.sin() * la2.sin());
    (la2.to_degrees(), geo::wrap180(lo2.to_degrees()))
}

/// `p` as metres east and north of `o`: the flat picture round `o` that keeps every distance and direction FROM `o` exact (a straight flight through
/// `o` is a straight line in it), so what is worked out in it needs no longitude scaling and no wrap at 180 degrees.
fn flat(radius: f64, o: (f64, f64), p: (f64, f64)) -> V2 {
    let d = geo::distance(ball(radius), o.0, o.1, p.0, p.1);
    if !(d > 1e-9) { return (0.0, 0.0); }
    let b = geo::bearing(o.0, o.1, p.0, p.1).to_radians();
    (d * b.sin(), d * b.cos())
}

/// The way back: metres east and north of `o` as a place.
fn unflat(radius: f64, o: (f64, f64), v: V2) -> (f64, f64) {
    let d = v.0.hypot(v.1);
    if !(d > 1e-9) || !d.is_finite() { return o; }
    dest(radius, o, v.0.atan2(v.1).to_degrees(), d)
}

fn secs(a: Instant, b: Instant) -> f64 { a.saturating_duration_since(b).as_secs_f64() }

/// A reading goes into a queue of three. A second write within SAME_WRITE is the same write (the game rewrites the file in two steps): the same value
/// is nothing new, another value replaces the first. The same value in a LATER write is news: the ship has not moved (or turned) since, so the speed
/// (or the turn rate) is nil and the estimate stops at once instead of running on past a ship that has stopped.
pub(super) fn push<T: Copy + PartialEq>(q: &mut VecDeque<(Instant, T)>, at: Instant, v: T) {
    if let Some(&(t, last)) = q.back() {
        if at.saturating_duration_since(t) < SAME_WRITE {
            if last == v { return; }
            q.pop_back();
        }
    }
    q.push_back((at, v));
    while q.len() > 3 { q.pop_front(); }
}

/// How the ship goes on from its newest reading, in the flat picture round that reading.
struct Motion { v: V2, a: V2, lead: f64, stop: f64 }

impl Motion {
    /// The place (metres east and north of the newest reading) and the speed `age` seconds after it.
    fn at(&self, age: f64) -> (V2, V2) {
        let age = age.max(0.0);
        let d = age.min(self.lead).min(self.stop);
        let disp = (self.v.0 * d + 0.5 * self.a.0 * d * d, self.v.1 * d + 0.5 * self.a.1 * d * d);
        let vel = if age < self.lead && age < self.stop { (self.v.0 + self.a.0 * age, self.v.1 + self.a.1 * age) } else { (0.0, 0.0) };
        (disp, vel)
    }
}

/// The critically damped follower: how far from the estimate the picture is `d` seconds after the reading, and how fast that is changing.
pub(super) fn follow(e0: f64, v0: f64, d: f64) -> (f64, f64) { follow_w(e0, v0, d, GLIDE_W) }

/// The same with another stiffness (the heading's, see `hd_glide_w`).
fn follow_w(e0: f64, v0: f64, d: f64, w: f64) -> (f64, f64) {
    let (a, b) = (e0, v0 + w * e0);
    let k = (-w * d).exp();
    ((a + b * d) * k, (b - w * (a + b * d)) * k)
}

/// How stiffly the heading's picture follows its estimate after a reading that is `off` degrees from where the picture was.
fn hd_glide_w(off: f64) -> f64 {
    let f = ((off.abs() - HD_SMALL_DEG) / (HD_BIG_DEG - HD_SMALL_DEG)).clamp(0.0, 1.0);
    HD_W_SLOW + (GLIDE_W - HD_W_SLOW) * f
}

impl Est {
    pub fn clear(&mut self) { *self = Est::default(); }

    /// A new reading (`at`: when it was read). No position clears everything: the ship is off the surface or on another body. `reset`: the way the
    /// ship moves has changed (landed, docked, supercruise, SRV, fighter): the old readings say nothing about the new motion and are dropped, the
    /// picture still carries on from where it was and how fast it went.
    pub fn observe(&mut self, at: Instant, radius: f64, pos: Option<(f64, f64)>, heading: Option<f64>, reset: bool) {
        let Some(p) = pos else { self.clear(); return };
        // what is shown now and how fast it is going (a position a moment ago gives the speed), before the reading changes the estimate
        let before = if self.pos.is_empty() { None } else {
            let (bp, bh) = self.shown(at);
            let back = |n: u32| at.checked_sub(PROBE * n).and_then(|t| self.shown_pos(t));
            Some((bp, bh, back(1).zip(back(2)), self.hd_speed(at)))
        };
        if reset { self.pos.clear(); self.hd.clear(); }
        self.radius = radius;
        push(&mut self.pos, at, p);
        if let Some(h) = heading { push(&mut self.hd, at, h); }
        self.last = Some(at);
        self.pe = (0.0, 0.0); self.pv = (0.0, 0.0); self.he = 0.0; self.hv = 0.0; self.hw = GLIDE_W;
        let Some((bp, bh, prev, bhv)) = before else { return };
        if let (Some(b), Some(&(t2, o))) = (bp, self.pos.back()) {
            let (mp, mv) = self.motion().map(|m| m.at(secs(at, t2))).unwrap_or(((0.0, 0.0), (0.0, 0.0)));
            let fb = flat(radius, o, b);
            let e = (fb.0 - mp.0, fb.1 - mp.1);
            // (the speed of the picture: a second order step back, 3 f(t) - 4 f(t-h) + f(t-2h) over 2 h)
            let v = prev.map(|(q1, q2)| {
                let (f1, f2, h) = (flat(radius, o, q1), flat(radius, o, q2), PROBE.as_secs_f64());
                ((3.0 * fb.0 - 4.0 * f1.0 + f2.0) / (2.0 * h) - mv.0, (3.0 * fb.1 - 4.0 * f1.1 + f2.1) / (2.0 * h) - mv.1)
            }).unwrap_or((0.0, 0.0));
            if e.0.hypot(e.1) <= MAX_GLIDE_M && v.0.is_finite() && v.1.is_finite() { self.pe = e; self.pv = v; }
        }
        if let (Some(b), Some(&(t2, h2))) = (bh, self.hd.back()) {
            let (mh, mv) = self.hd_model(secs(at, t2));
            self.he = geo::wrap180(b - (h2 + mh).rem_euclid(360.0));
            self.hv = if bhv.is_finite() { bhv - mv } else { 0.0 };
            self.hw = hd_glide_w(self.he);
        }
    }

    /// The way the ship goes on from the newest position (None: it stands where it is).
    fn motion(&self) -> Option<Motion> {
        let n = self.pos.len();
        if n < 2 { return None; }
        let (t2, p2) = self.pos[n - 1];
        let (t1, p1) = self.pos[n - 2];
        let dt1 = secs(t2, t1);
        if !(MIN_GAP_S..=MAX_GAP_S).contains(&dt1) { return None; }
        let q1 = flat(self.radius, p2, p1);
        let d1 = q1.0.hypot(q1.1);
        let speed = d1 / dt1;
        if d1 < 0.5 || speed > MAX_SPEED { return None; }
        let mut v = (-q1.0 / dt1, -q1.1 / dt1);
        let (mut a, mut stop) = ((0.0, 0.0), f64::INFINITY);
        if n >= 3 {
            let (t0, p0) = self.pos[n - 3];
            let dt0 = secs(t1, t0);
            if (MIN_GAP_S..=MAX_GAP_S).contains(&dt0) {
                let q0 = flat(self.radius, p2, p0);
                let v0 = ((q1.0 - q0.0) / dt0, (q1.1 - q0.1) / dt0);
                let s = (dt1 + dt0) / 2.0;
                a = ((v.0 - v0.0) / s, (v.1 - v0.1) / s);
                let (cap, an) = (ACC_CAP * speed.max(1.0), a.0.hypot(a.1));
                if an > cap { a = (a.0 * cap / an, a.1 * cap / an); }
                // slowing down: it comes to a stop and stays there, it never turns round
                let av = a.0 * v.0 + a.1 * v.1;
                if av < 0.0 {
                    // (19 Dec 2026) `v` is the mean speed of the last gap, the speed AT the reading is lower by half a gap of the slowing. At the end of a planetary
                    // glide a ship goes from 3 km/s to 0.4 km/s in 3 s and the picture ran on at the old speed. So the picture starts from the speed at the reading: the
                    // SAME way, only shorter (the sideways part of the change is not touched: adding the whole change turned the way and made new slides).
                    // Measured on three flights (609 readings): median error 22.4 to 18.3 m, p90 263 to 236 m, the worst glide end 919 to 769 m ahead and 549 to 377 m,
                    // but the picture is also a little more BEHIND after a glide end (250 to 376 m and 82 to 110 m), and 3 slides of over 40 m got bigger (77 s, 252 s, 253 s).
                    // The drive in the Guardian site (57 min, SRV) is the same as before. Only while slowing: a ship that speeds up keeps the old numbers.
                    let dec = -av / speed;                                      // the slowing along the way it goes, m/s/s
                    let sp = (speed - dec * dt1 / 2.0).max(0.0);
                    v = (v.0 * sp / speed, v.1 * sp / speed);
                    stop = sp / dec;                                           // seconds to a stop from the speed at the reading
                }
            }
        }
        Some(Motion { v, a, lead: (POS_LEAD * dt1).clamp(POS_MIN_S, POS_MAX_S), stop })
    }

    /// The turn the heading goes on at (degrees a second), 0 when there is no turn to go on at.
    fn hd_rate(&self) -> f64 {
        let n = self.hd.len();
        if n < 3 { return 0.0; }
        let (t2, h2) = self.hd[n - 1];
        let (t1, h1) = self.hd[n - 2];
        let (t0, h0) = self.hd[n - 3];
        let (dt1, dt0) = (secs(t2, t1), secs(t1, t0));
        if !(MIN_GAP_S..=MAX_GAP_S).contains(&dt1) || !(MIN_GAP_S..=MAX_GAP_S).contains(&dt0) { return 0.0; }
        let r2 = (geo::wrap180(h2 - h1) / dt1).clamp(-MAX_TURN_DPS, MAX_TURN_DPS);
        let r1 = (geo::wrap180(h1 - h0) / dt0).clamp(-MAX_TURN_DPS, MAX_TURN_DPS);
        if r2.abs() < HD_GATE_DPS || r1.abs() < HD_GATE_DPS || r1 * r2 <= 0.0 { return 0.0; }
        r2 * HD_K
    }

    /// How far the estimate has turned the heading (degrees, not wrapped) and how fast it is turning, `age` seconds after the newest heading.
    fn hd_model(&self, age: f64) -> (f64, f64) {
        let r = self.hd_rate();
        let age = age.max(0.0);
        (r * age.min(HD_MAX_S), if age < HD_MAX_S { r } else { 0.0 })
    }

    /// How fast the heading shown is turning at `now` (degrees a second).
    fn hd_speed(&self, now: Instant) -> f64 {
        let Some(&(t2, _)) = self.hd.back() else { return 0.0 };
        let Some(l) = self.last else { return 0.0 };
        self.hd_model(secs(now, t2)).1 + follow_w(self.he, self.hv, secs(now, l), self.hw).1
    }

    #[cfg(test)]
    fn raw_pos(&self, now: Instant) -> Option<(f64, f64)> {
        let &(t2, p2) = self.pos.back()?;
        let disp = self.motion().map(|m| m.at(secs(now, t2)).0).unwrap_or((0.0, 0.0));
        Some(unflat(self.radius, p2, disp))
    }

    #[cfg(test)]
    fn raw_hd(&self, now: Instant) -> Option<f64> {
        let &(t2, h2) = self.hd.back()?;
        Some((h2 + self.hd_model(secs(now, t2)).0).rem_euclid(360.0))
    }

    /// The estimate at `now`, without the slide.
    #[cfg(test)]
    fn raw(&self, now: Instant) -> Shown { (self.raw_pos(now), self.raw_hd(now)) }

    fn shown_pos(&self, now: Instant) -> Option<(f64, f64)> {
        let &(t2, p2) = self.pos.back()?;
        let disp = self.motion().map(|m| m.at(secs(now, t2)).0).unwrap_or((0.0, 0.0));
        let d = self.last.map(|l| secs(now, l)).unwrap_or(0.0);
        let (ex, ey) = (follow(self.pe.0, self.pv.0, d).0, follow(self.pe.1, self.pv.1, d).0);
        Some(unflat(self.radius, p2, (disp.0 + ex, disp.1 + ey)))
    }

    fn shown_hd(&self, now: Instant) -> Option<f64> {
        let &(t2, h2) = self.hd.back()?;
        let d = self.last.map(|l| secs(now, l)).unwrap_or(0.0);
        Some((h2 + self.hd_model(secs(now, t2)).0 + follow_w(self.he, self.hv, d, self.hw).0).rem_euclid(360.0))
    }

    /// What the windows show at `now`: the estimate and what is left of the slide to it.
    pub fn shown(&self, now: Instant) -> Shown { (self.shown_pos(now), self.shown_hd(now)) }

    /// Can what is shown still change by itself (an estimate on its way, a slide not done)?
    pub fn active(&self, now: Instant) -> bool { self.last.is_some_and(|t| now.saturating_duration_since(t).as_secs_f64() < ACTIVE_S) }

    /// Seconds since the newest reading.
    pub fn age(&self, now: Instant) -> Option<f64> { self.last.map(|t| now.saturating_duration_since(t).as_secs_f64()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 1_000_000.0;
    fn s(secs: f64, t0: Instant) -> Instant { t0 + Duration::from_millis((secs * 1000.0) as u64) }
    /// 100 m north is this many degrees of latitude on a ball of radius R.
    fn north(m: f64) -> f64 { (m / R).to_degrees() }

    #[test]
    fn it_goes_on_at_the_speed_of_the_last_two_readings() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((10.0, 20.0)), Some(90.0), false);
        e.observe(s(1.0, t0), R, Some((10.0 + north(100.0), 20.0)), Some(90.0), false);
        // half a second later: 50 m further north (100 m a second), the glide is over for the first reading's offset
        let (p, h) = e.raw(s(1.5, t0));
        let d = geo::distance(R, 10.0 + north(100.0), 20.0, p.unwrap().0, p.unwrap().1);
        assert!((d - 50.0).abs() < 0.5, "{d}");
        assert_eq!(h, Some(90.0));
    }

    #[test]
    fn it_stands_still_a_little_past_the_last_reading() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(0.0), false);
        e.observe(s(2.0, t0), R, Some((north(400.0), 0.0)), Some(0.0), false); // 200 m a second, a gap of 2 s: reaches 2.5 s
        let a = e.raw(s(2.0 + 2.5, t0)).0.unwrap();
        let b = e.raw(s(2.0 + 30.0, t0)).0.unwrap();
        assert_eq!(a, b, "after the reach it stands still");
        let d = geo::distance(R, north(400.0), 0.0, a.0, a.1);
        assert!((d - 500.0).abs() < 1.0, "{d}");
    }

    #[test]
    fn a_ship_that_is_slowing_starts_from_the_speed_at_the_reading_not_the_mean_of_the_last_gap() {
        let t0 = Instant::now();
        let mut e = Est::default();
        // 300 m, then 200 m in a second each: the mean speed of the last gap is 200 m/s and it is slowing by 100 m/s every second, so AT the third reading
        // it goes 150 m/s (the second of the glide's end: the picture ran ahead by 940 m before this)
        for (k, n) in [0.0, 300.0, 500.0].iter().enumerate() { e.observe(s(k as f64, t0), R, Some((north(*n), 0.0)), Some(0.0), false); }
        let p = e.raw(s(2.5, t0)).0.unwrap();
        let d = geo::distance(R, north(500.0), 0.0, p.0, p.1);
        assert!((d - 62.5).abs() < 0.5, "150 m/s slowing by 100: 62.5 m in half a second, not 87.5: {d}");
        // and a ship speeding up keeps the old numbers (the mean of the last gap)
        let mut u = Est::default();
        for (k, n) in [0.0, 100.0, 300.0].iter().enumerate() { u.observe(s(k as f64, t0), R, Some((north(*n), 0.0)), Some(0.0), false); }
        let q = u.raw(s(2.5, t0)).0.unwrap();
        let dq = geo::distance(R, north(300.0), 0.0, q.0, q.1);
        assert!((dq - (200.0 * 0.5 + 0.5 * 100.0 * 0.25)).abs() < 0.5, "{dq}");
    }

    #[test]
    fn a_new_reading_is_glided_to_never_jumped_to() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(0.0), false);
        e.observe(s(1.0, t0), R, Some((north(100.0), 0.0)), Some(0.0), false);
        let at = s(2.0, t0);
        let shown_before = e.shown(at).0.unwrap();
        // the real reading (130 m) says the ship is 70 m behind what was shown (200 m)
        e.observe(at, R, Some((north(130.0), 0.0)), Some(0.0), false);
        let right_after = e.shown(at).0.unwrap();
        assert!(geo::distance(R, shown_before.0, shown_before.1, right_after.0, right_after.1) < 0.01, "no jump at the moment of the reading");
        let later = e.shown(s(2.0 + 3.0, t0)).0.unwrap();
        let raw = e.raw(s(2.0 + 3.0, t0)).0.unwrap();
        assert!(geo::distance(R, later.0, later.1, raw.0, raw.1) < 0.1, "the glide is over after a few seconds");
    }

    #[test]
    fn a_big_jump_is_shown_at_once() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(0.0), false);
        e.observe(s(1.0, t0), R, Some((north(100.0), 0.0)), Some(0.0), false);
        e.observe(s(2.0, t0), R, Some((5.0, 5.0)), Some(0.0), false); // a teleport
        let p = e.shown(s(2.0, t0)).0.unwrap();
        assert_eq!(p, (5.0, 5.0), "no glide over thousands of metres");
    }

    #[test]
    fn no_position_clears_it_all() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(10.0), false);
        e.observe(s(1.0, t0), R, None, None, false);
        assert_eq!(e.shown(s(1.5, t0)), (None, None));
        assert!(!e.active(s(1.5, t0)));
    }

    #[test]
    fn two_writes_in_one_moment_are_one_write() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(0.0), false);
        e.observe(s(1.0, t0), R, Some((north(100.0), 0.0)), Some(0.0), false);
        e.observe(s(1.003, t0), R, Some((north(101.0), 0.0)), Some(0.0), false); // rewritten 3 ms later
        let (p, _) = e.raw(s(1.003 + 0.5, t0));
        let d = geo::distance(R, north(101.0), 0.0, p.unwrap().0, p.unwrap().1);
        assert!((d - 50.5).abs() < 1.0, "the speed is the one between the first and the rewritten reading: {d}");
    }

    #[test]
    fn the_heading_goes_on_only_in_a_real_turn_the_short_way_round_and_never_too_fast() {
        let t0 = Instant::now();
        let hd3 = |a: f64, b: f64, c: f64, gap: f64| {
            let mut e = Est::default();
            e.observe(t0, R, Some((0.0, 0.0)), Some(a), false);
            e.observe(s(gap, t0), R, Some((0.0, north(10.0))), Some(b), false);
            e.observe(s(2.0 * gap, t0), R, Some((0.0, north(20.0))), Some(c), false);
            (e, s(2.0 * gap, t0))
        };
        // two turns in a row, the same way (10, then 20 degrees in a second, across north): it goes on at the last rate, half a second on = 10 degrees
        let (e, t) = hd3(340.0, 350.0, 10.0, 1.0);
        let h = e.raw(t + Duration::from_millis(500)).1.unwrap();
        assert!((h - (10.0 + 20.0 * HD_K * 0.5)).abs() < 0.01, "{h}");
        // and for no longer than HD_MAX_S
        let far = e.raw(t + Duration::from_secs(30)).1.unwrap();
        assert!((far - (10.0 + 20.0 * HD_K * HD_MAX_S)).abs() < 0.01, "{far}");
        // a "turn" of 180 degrees in 0.5 s is no ship's turn: capped at 90 a second
        let (e, t) = hd3(0.0, 90.0, 180.0, 0.5);
        let h = e.raw(t + Duration::from_millis(500)).1.unwrap();
        assert!((h - (180.0 + 90.0 * HD_K * 0.5)).abs() < 0.01, "{h}");
        // one whole degree is a step of the game's whole degrees, not a turn: held (also 2 degrees a second the same way twice, and a turn back and forth)
        for (a, b, c) in [(268.0, 268.0, 269.0), (268.0, 270.0, 272.0), (270.0, 275.0, 272.0), (10.0, 20.0, 20.0)] {
            let (e, t) = hd3(a, b, c, 1.0);
            assert_eq!(e.raw(t + Duration::from_millis(500)).1, Some(c), "{a} {b} {c}");
        }
        // two readings alone cannot tell a turn from a step
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(0.0), false);
        e.observe(s(1.0, t0), R, Some((0.0, north(10.0))), Some(30.0), false);
        assert_eq!(e.raw(s(1.5, t0)).1, Some(30.0));
    }

    /// How fast the picture goes (metres a second) over two ten-thousandths of a second ending at `t` (`after`: starting at `t`), and the heading's
    /// (degrees a second). (The picture knows nothing before a reading, so the speed AFTER it can only be looked at forwards.)
    fn speeds(e: &Est, t: Instant, from: (f64, f64), after: bool) -> ((f64, f64), f64) {
        let h = Duration::from_micros(200);
        let at = |x: Instant| { let (p, hd) = e.shown(x); (flat(R, from, p.unwrap()), hd.unwrap()) };
        let (a, b) = if after { (at(t), at(t + h)) } else { (at(t - h), at(t)) };
        (((b.0 .0 - a.0 .0) / 0.0002, (b.0 .1 - a.0 .1) / 0.0002), geo::wrap180(b.1 - a.1) / 0.0002)
    }

    #[test]
    fn the_picture_never_changes_speed_when_a_reading_comes() {
        // the complaint of the first test flight: "going straight, then suddenly turn left". At a reading the place AND the speed of the picture carry on.
        let t0 = Instant::now();
        // a straight flight at 100 m/s north with the 4th reading 6 m off, then a 90 degree turn (east) at 100 m/s, the last readings 9 m off
        for (name, pts, hds) in [
            ("straight", [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (306.0, 0.0)], [90.0, 90.0, 90.0, 90.0]),
            ("turn", [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (209.0, 100.0)], [0.0, 0.0, 0.0, 90.0]),
            ("slowing", [(0.0, 0.0), (100.0, 0.0), (180.0, 0.0), (230.0, 0.0)], [0.0, 0.0, 0.0, 0.0]),
        ] {
            let mut e = Est::default();
            let ll = |n: f64, ea: f64| dest(R, dest(R, (0.0, 0.0), 0.0, n), 90.0, ea);
            for (k, (n, ea)) in pts.iter().enumerate().take(3) { e.observe(s(k as f64, t0), R, Some(ll(*n, *ea)), Some(hds[k]), false); }
            let t = s(3.0, t0);
            let o = ll(pts[3].0, pts[3].1);
            let (v_before, h_before) = speeds(&e, t, o, false);
            e.observe(t, R, Some(o), Some(hds[3]), false);
            let (v_after, h_after) = speeds(&e, t, o, true);
            let dv = (v_after.0 - v_before.0).hypot(v_after.1 - v_before.1);
            assert!(dv < 3.0, "{name}: the picture's speed jumped by {dv} m/s ({v_before:?} to {v_after:?})");
            assert!((h_after - h_before).abs() < 3.0, "{name}: the heading's speed jumped from {h_before} to {h_after} degrees a second");
        }
    }

    #[test]
    fn a_ship_that_slows_down_comes_to_a_stop_and_never_turns_round() {
        let t0 = Instant::now();
        let mut e = Est::default();
        // 100 m, then 20 m, then 2 m in a second each: it is stopping
        for (k, n) in [0.0, 100.0, 120.0, 122.0].iter().enumerate() { e.observe(s(k as f64, t0), R, Some((north(*n), 0.0)), Some(0.0), false); }
        let end = e.raw(s(3.0 + 2.5, t0)).0.unwrap();
        let d = geo::distance(R, north(122.0), 0.0, end.0, end.1);
        assert!(d < 3.0, "a stopping ship ends within a few metres of its last reading: {d}");
        assert!(end.0 >= north(122.0) - 1e-9, "never behind the last reading, going back");
    }

    /// Replays Status.json readings captured read only in a flight (one JSON object a line: arr (seconds), lat, lon, hd, body, r) through the real
    /// estimator and says how far the picture was from each new reading just before it came, against holding the last reading. WP_CAP: the files,
    /// separated by `;` (WP_MAX_ALT: only below that altitude). Run: WP_CAP=a.jsonl;b.jsonl cargo test --release replay_a_capture -- --ignored --nocapture. The captures hold Burak's positions: they stay out of the repository.
    #[test]
    fn a_step_of_a_degree_is_slid_over_about_a_second_and_a_real_turn_is_quick() {
        let t0 = Instant::now();
        let mut e = Est::default();
        // a ship that flies straight and slowly turns: the game writes 100, 100, 101 (the whole degree it rounds to)
        for (k, h) in [100.0, 100.0, 101.0].iter().enumerate() { e.observe(s(k as f64, t0), R, Some((10.0, 20.0 + 0.001 * k as f64)), Some(*h), false); }
        let at2 = s(2.0, t0);
        let (mut peak, mut prev) = (0.0f64, e.shown(at2).1.unwrap());
        assert!((geo::wrap180(prev - 100.0)).abs() < 0.001, "the picture starts where it was: {prev}");
        for k in 1..=100 {
            let h = e.shown(at2 + Duration::from_millis(10 * k)).1.unwrap();
            peak = peak.max(geo::wrap180(h - prev).abs() / 0.01);
            prev = h;
        }
        assert!(peak < 1.0, "one whole degree is not a jerk: at most 1 degree a second, was {peak}");
        let after_half = e.shown(at2 + Duration::from_millis(500)).1.unwrap();
        assert!(after_half > 100.0 && after_half < 101.0, "half a second on it is on its way: {after_half}");
        let after_three = e.shown(at2 + Duration::from_millis(2900)).1.unwrap();
        assert!((after_three - 101.0).abs() < 0.1, "and it gets there: {after_three}");
        // a real turn (20 degrees at once) is nearly done in half a second
        let mut e = Est::default();
        for (k, h) in [100.0, 100.0, 120.0].iter().enumerate() { e.observe(s(k as f64, t0), R, Some((10.0, 20.0 + 0.001 * k as f64)), Some(*h), false); }
        let h = e.shown(at2 + Duration::from_millis(500)).1.unwrap();
        assert!(h > 119.0, "a turn is not slowed: {h}");
        // across north too
        let mut e = Est::default();
        for (k, h) in [359.0, 359.0, 0.0].iter().enumerate() { e.observe(s(k as f64, t0), R, Some((10.0, 20.0 + 0.001 * k as f64)), Some(*h), false); }
        let h = e.shown(at2 + Duration::from_millis(500)).1.unwrap();
        assert!(h > 359.0 || h < 0.5, "the short way round: {h}");
    }

    /// Writes what the picture would have shown every 20 ms between the readings of a capture (WP_CAP, WP_OUT): t, shown lat, lon, heading, and the
    /// reading in force (lat, lon, heading, is-new). A study tool for jumps, never part of the program.
    #[test]
    #[ignore]
    fn replay_trace() {
        let (Ok(paths), Ok(out)) = (std::env::var("WP_CAP"), std::env::var("WP_OUT")) else { return };
        let mut rows: Vec<serde_json::Value> = Vec::new();
        for p in paths.split(';').filter(|p| !p.is_empty()) {
            for l in std::fs::read_to_string(p).unwrap().lines() { if let Ok(v) = serde_json::from_str::<serde_json::Value>(l) { if v["lat"].is_number() { rows.push(v); } } }
        }
        let t0 = Instant::now();
        let base = rows[0]["arr"].as_f64().unwrap();
        let mut text = String::new();
        let mut e = Est::default();
        let mut last_body = String::new();
        let mut last_t = 0.0f64;
        for (i, r) in rows.iter().enumerate() {
            let (arr, p, h, body, rad) = (r["arr"].as_f64().unwrap(), (r["lat"].as_f64().unwrap(), r["lon"].as_f64().unwrap()), r["hd"].as_f64(), r["body"].as_str().unwrap_or("").to_string(), r["r"].as_f64().unwrap_or(1.0e6));
            if body != last_body || arr - last_t > 60.0 { e.clear(); }
            e.observe(t0 + Duration::from_secs_f64(arr - base), rad, Some(p), h, false);
            last_body = body; last_t = arr;
            let next = rows.get(i + 1).map(|n| n["arr"].as_f64().unwrap()).unwrap_or(arr + 1.0).min(arr + 3.0);
            let mut t = arr;
            while t < next {
                let (sp, sh) = e.shown(t0 + Duration::from_secs_f64(t - base));
                if let (Some(sp), Some(sh)) = (sp, sh) { text.push_str(&format!("{:.3},{:.7},{:.7},{:.3},{},{:.6},{:.6},{},{}\n", t - base, sp.0, sp.1, sh, i, p.0, p.1, h.unwrap_or(-1.0), if t == arr { 1 } else { 0 })); }
                t += 0.02;
            }
        }
        std::fs::write(out, text).unwrap();
    }

    #[test]
    #[ignore]
    fn replay_a_capture() {
        let Ok(paths) = std::env::var("WP_CAP") else { return };
        let mut rows: Vec<serde_json::Value> = Vec::new();
        for p in paths.split(';').filter(|p| !p.is_empty()) {
            for l in std::fs::read_to_string(p).unwrap().lines() { if let Ok(v) = serde_json::from_str::<serde_json::Value>(l) { if v["lat"].is_number() { rows.push(v); } } }
        }
        // WP_MAX_ALT: only the readings below this altitude (metres), the low flying and driving that Waypoints is for
        if let Some(max) = std::env::var("WP_MAX_ALT").ok().and_then(|v| v.parse::<f64>().ok()) { rows.retain(|r| r["alt"].as_f64().unwrap_or(0.0) <= max); }
        let t0 = Instant::now();
        let at = |a: f64| t0 + Duration::from_secs_f64((a - rows[0]["arr"].as_f64().unwrap()).max(0.0));
        let (mut held, mut est, mut hheld, mut hest, mut kink): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) = Default::default();
        let mut seen = 0usize;
        let mut e = Est::default();
        let (mut last_pos, mut last_hd, mut last_t, mut last_body) = (None::<(f64, f64)>, None::<f64>, 0.0f64, String::new());
        for r in &rows {
            let (arr, p, h, body, rad) = (r["arr"].as_f64().unwrap(), (r["lat"].as_f64().unwrap(), r["lon"].as_f64().unwrap()), r["hd"].as_f64(), r["body"].as_str().unwrap_or("").to_string(), r["r"].as_f64().unwrap_or(1_036_862.4375));
            if body != last_body || arr - last_t > 60.0 { e.clear(); last_pos = None; last_hd = None; seen = 0; }
            let now = at(arr);
            if let Some(lp) = last_pos {
                if lp != p {
                    let d_held = geo::distance(rad, lp.0, lp.1, p.0, p.1);
                    if d_held < 20_000.0 && arr - last_t < 12.0 {
                        let (sp, _) = e.shown(now);
                        if let Some(sp) = sp {
                            held.push(d_held); est.push(geo::distance(rad, sp.0, sp.1, p.0, p.1));
                            // WP_LIST: the readings the picture had to slide more than 150 m to, with the speed, and the glide flag of the game
                            if std::env::var("WP_LIST").is_ok() && geo::distance(rad, sp.0, sp.1, p.0, p.1) > 150.0 { println!("  slide {:.0} m (the last reading was {:.0} m back) at {:.0}s alt {:.0} m glide {}", geo::distance(rad, sp.0, sp.1, p.0, p.1), d_held, arr - rows[0]["arr"].as_f64().unwrap(), r["alt"].as_f64().unwrap_or(0.0), r["fl2"].as_u64().unwrap_or(0) & 4096 != 0); }
                        }
                    }
                }
            }
            if let (Some(lh), Some(h)) = (last_hd, h) {
                if lh != h && arr - last_t < 12.0 { let (_, sh) = e.shown(now); if let Some(sh) = sh { hheld.push(geo::wrap180(h - lh).abs()); hest.push(geo::wrap180(h - sh).abs()); } }
            }
            // how much the picture's speed jumps at this reading (m/s): its speed a thousandth of a second before and after, round the reading
            let speed_of = |e: &Est, after: bool| { let ms = Duration::from_micros(200); let (a, b) = if after { (now, now + ms) } else { (now - ms, now) }; match (e.shown(a).0, e.shown(b).0) { (Some(a), Some(b)) => { let (fa, fb) = (flat(rad, p, a), flat(rad, p, b)); Some(((fb.0 - fa.0) / 0.0002, (fb.1 - fa.1) / 0.0002)) } _ => None } };
            let v_before = if seen >= 3 && arr - last_t < 12.0 { speed_of(&e, false) } else { None };
            e.observe(now, rad, Some(p), h, false);
            if let (Some(vb), Some(va)) = (v_before, speed_of(&e, true)) { kink.push((va.0 - vb.0).hypot(va.1 - vb.1)); }
            seen += 1;
            last_pos = Some(p); last_hd = h; last_t = arr; last_body = body;
        }
        let q = |v: &mut Vec<f64>| { v.sort_by(|a, b| a.total_cmp(b)); if v.is_empty() { "none".to_string() } else { format!("n {} median {:.1} p90 {:.1}", v.len(), v[v.len() / 2], v[(v.len() as f64 * 0.9) as usize]) } };
        println!("position held   (m)   {}", q(&mut held));
        println!("position estim. (m)   {}", q(&mut est));
        println!("heading held    (deg) {}", q(&mut hheld));
        println!("heading estim.  (deg) {}", q(&mut hest));
        println!("picture's speed jump at a reading (m/s) {}", q(&mut kink));
    }

    #[test]
    fn a_later_write_with_the_same_position_stops_the_estimate_at_once() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(10.0), false);
        e.observe(s(1.0, t0), R, Some((north(30.0), 0.0)), Some(100.0), false); // 30 m a second, turning 90 degrees a second
        // a second later the game writes again: the ship has not moved and has not turned
        e.observe(s(2.0, t0), R, Some((north(30.0), 0.0)), Some(100.0), false);
        let (p, h) = e.shown(s(5.0, t0)); // (long after the glide)
        let d = geo::distance(R, north(30.0), 0.0, p.unwrap().0, p.unwrap().1);
        assert!(d < 0.1, "the position stands at the reading, not 37 m past it: {d}");
        assert!((h.unwrap() - 100.0).abs() < 0.05, "the arrow stands at the heading, not turning on: {h:?}");
        // (and the rewrite of the same moment, 5 ms later, is not such news)
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), None, false);
        e.observe(s(1.0, t0), R, Some((north(30.0), 0.0)), None, false);
        e.observe(s(1.005, t0), R, Some((north(30.0), 0.0)), None, false);
        let p = e.raw(s(1.5, t0)).0.unwrap();
        assert!(geo::distance(R, north(30.0), 0.0, p.0, p.1) > 10.0, "still moving on");
    }

    #[test]
    fn a_change_of_motion_forgets_the_old_speed_but_glides() {
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, R, Some((0.0, 0.0)), Some(0.0), false);
        e.observe(s(1.0, t0), R, Some((north(300.0), 0.0)), Some(0.0), false); // 300 m a second in the ship
        let before = e.shown(s(2.0, t0)).0.unwrap();
        // landed: the next reading is 100 m on, and the speed of the flight is dropped
        e.observe(s(2.0, t0), R, Some((north(400.0), 0.0)), Some(0.0), true);
        let at_once = e.shown(s(2.0, t0)).0.unwrap();
        assert!(geo::distance(R, before.0, before.1, at_once.0, at_once.1) < 0.01, "no jump");
        let later = e.shown(s(5.0, t0)).0.unwrap();
        let d = geo::distance(R, north(400.0), 0.0, later.0, later.1);
        assert!(d < 0.1, "it stands at the reading, no 300 m a second carried on: {d}");
    }

    #[test]
    fn it_is_off_the_ball_safe() {
        // the same place twice: nothing moves; a radius of 0 (no PlanetRadius): the fallback, no NaN
        let t0 = Instant::now();
        let mut e = Est::default();
        e.observe(t0, 0.0, Some((89.9999, 10.0)), Some(5.0), false);
        e.observe(s(1.0, t0), 0.0, Some((89.9999, 10.0)), Some(5.0), false);
        let (p, h) = e.shown(s(1.5, t0));
        assert_eq!(p, Some((89.9999, 10.0)));
        assert_eq!(h, Some(5.0));
        let q = dest(0.0, (89.9999, 10.0), 0.0, 50.0);
        assert!(q.0.is_finite() && q.1.is_finite() && q.0 <= 90.0);
    }
}
