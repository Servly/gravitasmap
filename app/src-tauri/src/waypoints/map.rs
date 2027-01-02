//! WAYPOINTS' map: the trail of positions the game wrote on this body (kept in memory only, never in a file) and the in-game map window's card model
//! ("Waypoint Map": YOU in the middle, the places round you, the trail behind you, the line to the guided place). The page has its own bigger
//! map (waypoints.js) that asks for the same trail (`wp_trail`).
//! Like the compass this shows only what the game wrote: a dot of the trail is a position the game gave, nothing is drawn in between or ahead.
//! The window is a flat picture round YOU with distances and angles exactly as the compass says them (the same geo.rs numbers): a place the
//! compass says is 86 m away at 54 degrees stands at 86 m and 54 degrees on this map too.
use super::site;
use super::{geo, State, ARRIVE_MIN_M};
use crate::dbcard::tx;
use crate::i18n::I18n;
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The newest positions kept (about 10 minutes of a position a second). Memory only.
pub const TRAIL_MAX: usize = 600;
/// The map's half width in the model: places and trail are given in units of 1/1200 of the range (the model says so: "un"), finer than a pixel of the
/// biggest window the player can set, so the picture moves smoothly while the estimate glides. (Before 0.9.85c it was 300: 1.4 px a step at scale 3.)
pub const UNITS: f64 = 1200.0;
/// A step of this many units is as small as the first version's 2 units, a place or trail point nearer than that to the last one adds nothing.
const THIN: i64 = (2.0 * UNITS / 300.0) as i64;
/// How long a change of the range that is not needed to keep the place on the map must be wanted before the map makes it (seconds).
/// (Burak, 16 Dec: the map zoomed in and out for no reason. A burst of speed makes the arrival circle big for a few readings, and the nearest place
/// can change: neither is worth a jump of the whole picture.)
pub const ZOOM_HOLD_S: f64 = 2.5;
/// The smallest range the window zooms in to, metres.
pub const MIN_RANGE_M: f64 = 40.0;
/// How fast the picture follows a new range: a critically damped follower on the range's logarithm, per second. About 0.2 of a change is left after half
/// a second and 0.02 after a second, and it starts and ends softly (Burak, 19 Dec: the sudden jumps of the zoom looked bad; the glide is the same kind
/// the position's Smooth Motion has).
pub const ZOOM_W: f64 = 6.0;
/// The fastest the range's aim moves, octaves (doublings) a second: a long way (500 m to 50 m is 3.3 octaves) is gone in a calm run, the follower
/// above filters the corners of it (Burak, 19 Dec: the zoom must be smooth, never rough).
pub const ZOOM_VMAX: f64 = 2.0;
/// At a Guardian site the map follows the nearest thing of the site: how long a wish to zoom IN has to last before it is made, and a wish to zoom OUT
/// (seconds). (Burak, 19 Dec: driving up to a thing the map did not zoom in: at 25 m a second 2.5 s is 60 m. Out is slower than in: you pass one thing
/// after another and the map must not breathe in and out with them.)
pub const SITE_ZOOM_IN_S: f64 = 1.0;
pub const SITE_ZOOM_OUT_S: f64 = 2.0;
/// ... and how many times smaller the need must be before it zooms in (the others use 2.5).
pub const SITE_ZOOM_IN_RATIO: f64 = 3.0;
/// The map never draws a point of the picture farther out than this part of its half width (a place or the ship that the range has not caught up with
/// yet is held at the ring, not drawn outside the window).
const EDGE: f64 = 0.965;
/// Heading Up (the map turns so that where the nose points is up) or North Up. The setting.
pub static HEADING_UP: AtomicBool = AtomicBool::new(true);
/// The Trail switch (the setting `waypoints_trail`, on the page's map): off, the window draws no trail either. The positions are still kept (memory only).
pub static TRAIL_ON: AtomicBool = AtomicBool::new(true);

/// Auto Zoom (the setting `waypoints_zoom_auto`): off, the range is the one the player chose with the zoom keys.
pub static ZOOM_AUTO: AtomicBool = AtomicBool::new(true);
/// The zoom keys stop here (metres). A range that is larger already, chosen by Auto Zoom for a far place, stays until it is made smaller.
const HAND_MAX_M: f64 = 500_000.0;

/// The positions the game wrote on one body, newest last.
#[derive(Default)]
pub struct Trail {
    pub pts: VecDeque<(f64, f64)>,
    pub body: String,
    /// how many positions were put on this trail since it began (the page asks for "everything after n")
    pub seq: u64,
    /// changes when the trail starts again (another body, no position, Clear Trail): a page that has an older one starts over
    pub epoch: u64,
    zoom: Cell<f64>,
    /// a change of the range that has been wanted since this moment, towards a bigger (true) or a smaller range
    zoom_want: Cell<Option<(Instant, bool)>>,
    /// the range the picture has now, as log2 of metres, how fast it changes, what it is following and since when (see ZOOM_W)
    zoom_x: Cell<f64>,
    zoom_v: Cell<f64>,
    zoom_aim: Cell<f64>,
    /// the aim the follower follows: the aim, but moved at most ZOOM_VMAX octaves a second
    zoom_ra: Cell<f64>,
    zoom_at: Cell<Option<Instant>>,
}

impl Trail {
    /// The game gave this position (None: it has none now, the ship is not near a surface).
    pub fn follow(&mut self, body: &str, pos: Option<(f64, f64)>) {
        let Some(p) = pos else { if !self.pts.is_empty() { self.clear(); } return };
        if self.body != body { self.clear(); self.body = body.to_string(); }
        if self.pts.back() != Some(&p) {
            self.pts.push_back(p);
            self.seq += 1;
            while self.pts.len() > TRAIL_MAX { self.pts.pop_front(); }
        }
    }
    pub fn clear(&mut self) { self.pts.clear(); self.epoch += 1; self.seq = 0; self.zoom.set(0.0); self.zoom_want.set(None); self.zoom_at.set(None); self.body.clear(); }

    /// The positions after the first `since` of this epoch, for a page that already has those (all of them when it is behind what was kept).
    pub fn after(&self, since: u64) -> (Vec<(f64, f64)>, bool) {
        let base = self.seq.saturating_sub(self.pts.len() as u64);
        if since > self.seq { return (self.pts.iter().copied().collect(), true); }
        let from = since.max(base) - base;
        (self.pts.iter().skip(from as usize).copied().collect(), since < base)
    }

    /// Moves the shown range on to `now`.
    fn zoom_step(&self, now: Instant) {
        let Some(t0) = self.zoom_at.get() else { return };
        let dt = now.saturating_duration_since(t0).as_secs_f64();
        if dt <= 0.0 { return; }
        self.zoom_at.set(Some(now));
        let (x, v, goal) = (self.zoom_x.get(), self.zoom_v.get(), self.zoom_aim.get());
        // (the aim that is followed runs to the goal at a speed of its own, so a long way is not one big step)
        let (d, room) = (goal - self.zoom_ra.get(), ZOOM_VMAX * dt);
        let aim = if d.abs() <= room { goal } else { self.zoom_ra.get() + room * d.signum() };
        self.zoom_ra.set(aim);
        let e = x - aim;
        if e == 0.0 && v == 0.0 { return; }
        let c2 = v + ZOOM_W * e;
        let k = (-ZOOM_W * dt).exp();
        let (ne, nv) = ((e + c2 * dt) * k, (c2 - ZOOM_W * (e + c2 * dt)) * k);
        if aim == goal && ne.abs() < 0.003 && nv.abs() < 0.006 { self.zoom_x.set(aim); self.zoom_v.set(0.0); } else { self.zoom_x.set(aim + ne); self.zoom_v.set(nv); }
    }

    /// The range the picture has at `now` while it goes to `target` (the round number `range_for` chose): it glides there instead of jumping. The first
    /// time (or after Clear Trail, or another body) it is the target at once.
    pub fn shown_range(&self, target: f64, now: Instant) -> f64 {
        if self.zoom_at.get().is_none() || !target.is_finite() || target <= 0.0 {
            self.zoom_x.set(target.max(1.0).log2()); self.zoom_v.set(0.0); self.zoom_aim.set(target.max(1.0).log2()); self.zoom_ra.set(target.max(1.0).log2()); self.zoom_at.set(Some(now));
            return target;
        }
        self.zoom_step(now);
        self.zoom_aim.set(target.log2());
        // (settled: exactly the round number, not 2 to the power of its logarithm)
        if self.zoom_x.get() == self.zoom_aim.get() { target } else { self.zoom_x.get().exp2() }
    }

    /// The live loop asks while a position is written: is the zoom still gliding, or is a change waiting for its time? (true: draw again, the picture moves)
    pub fn zoom_moving(&self, now: Instant) -> bool {
        if self.zoom_at.get().is_none() { return false; }
        self.zoom_step(now);
        // (a wish that is older than its hold and a bit is a window nobody draws: do not keep the loop awake for it)
        let waiting = self.zoom_want.get().is_some_and(|(since, _)| now.saturating_duration_since(since).as_secs_f64() < ZOOM_HOLD_S.max(SITE_ZOOM_OUT_S) + 0.5);
        self.zoom_x.get() != self.zoom_aim.get() || self.zoom_v.get() != 0.0 || waiting
    }

    /// A zoom key: the next step out or in, from the range the map is going to.
    pub fn zoom_hand(&self, out: bool) {
        let cur = if self.zoom.get() > 0.0 { self.zoom.get() } else { 200.0 };
        let n = nice(cur);
        let r = if out { if n >= HAND_MAX_M { cur } else { nice(n * 1.01) } } else { below(n) };
        self.zoom.set(r); self.zoom_want.set(None);
    }
    /// Auto Zoom is on again: it goes to its own range at once (the glide is shown_range's), without the wait of a change.
    pub fn zoom_free(&self) { self.zoom.set(0.0); self.zoom_want.set(None); }

    /// The range for a need: the smallest of 1, 2, 5 x 10^n metres that holds it. `fit` is what the place must have to be on the map at all
    /// (zooming out for it is at once), `need` is `fit` or more (the arrival circle must not fill the map). Every other change waits until it has
    /// been wanted for ZOOM_HOLD_S without a break, and then goes to what is wanted at that moment. Zooming in waits until the need is less than
    /// 2.5 times smaller (a place at the edge of two ranges does not make the map jump back and forth).
    fn range_for(&self, fit: f64, need: f64, now: Instant) -> f64 { self.range_for_hold(fit, need, now, ZOOM_HOLD_S, ZOOM_HOLD_S, 2.5) }
    /// The same with its own holds for a zoom IN and a zoom OUT, and how many times smaller the need must be before the map zooms in (`ratio`).
    fn range_for_hold(&self, fit: f64, need: f64, now: Instant, hold_in: f64, hold_out: f64, ratio: f64) -> f64 {
        let cur = self.zoom.get();
        let want = nice(need.max(fit));
        let set = |r: f64| { self.zoom.set(r); self.zoom_want.set(None); r };
        if cur <= 0.0 || fit > cur { return set(want); }
        let out = need > cur;
        if !(out || need < cur / ratio) { self.zoom_want.set(None); return cur; }
        match self.zoom_want.get() {
            Some((since, dir)) if dir == out => if now.saturating_duration_since(since).as_secs_f64() >= if out { hold_out } else { hold_in } { set(want) } else { cur },
            _ => { self.zoom_want.set(Some((now, out))); cur }
        }
    }
}

/// The step under a step of 1, 2, 5 x 10^n (the smallest one stays).
fn below(n: f64) -> f64 {
    let e = 10f64.powf((n * 1.000_001).log10().floor());
    let m = n / e;
    nice(if m > 4.0 { 2.0 * e } else if m > 1.5 { e } else { 0.5 * e })
}

/// The smallest of 1, 2, 5 x 10^n that is at least `x` (and at least the smallest range).
pub fn nice(x: f64) -> f64 {
    let x = x.max(MIN_RANGE_M);
    let e = 10f64.powf(x.log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] { if m * e >= x * 0.999_999 { return m * e; } }
    10.0 * e
}

/// An angle in tenths of a degree (the map's north mark and arrow turn smoothly with the heading; whole degrees would be 2.4 px at the ring's edge).
fn tenth(x: f64) -> f64 { (x * 10.0).round() / 10.0 }

/// A point of the picture held inside the ring (units right and up).
pub(super) fn held(u: (i64, i64)) -> (i64, i64) {
    let (x, y) = (u.0 as f64, u.1 as f64);
    let d = x.hypot(y);
    if d <= UNITS * EDGE { return u; }
    let k = UNITS * EDGE / d;
    ((x * k).round() as i64, (y * k).round() as i64)
}

/// A place at `dist` metres and `bearing` degrees from here, on a map turned by `rot` degrees, as units right and up.
fn units(dist: f64, bearing: f64, rot: f64, range: f64) -> (i64, i64) {
    let a = (bearing - rot).to_radians();
    let k = UNITS / range;
    ((dist * a.sin() * k).round() as i64, (dist * a.cos() * k).round() as i64)
}

/// The "Waypoint Map" card: only with a position on a body. None otherwise.
pub fn model(tr: &I18n, s: &State) -> Option<Value> { model_with(tr, s, HEADING_UP.load(Ordering::Relaxed)) }

fn model_with(tr: &I18n, s: &State, up: bool) -> Option<Value> { model_full(tr, s, up, TRAIL_ON.load(Ordering::Relaxed)) }

fn model_full(tr: &I18n, s: &State, up: bool, show_trail: bool) -> Option<Value> { model_at(tr, s, up, show_trail, Instant::now()) }

/// The model at `now` (the tests and the replay move time by hand).
fn model_at(tr: &I18n, s: &State, up: bool, show_trail: bool, now: Instant) -> Option<Value> {
    let sc = s.scope().filter(|c| c.here)?;
    let from = s.fix.pos?;
    let radius = s.fix.radius;
    let heading = s.fix.heading.unwrap_or(0.0);
    let rot = if up { heading } else { 0.0 };
    let guided = s.guide.and_then(|id| s.list.find(id)).filter(|w| s.in_scope(w, &sc));
    let here = s.here_list();
    let places: Vec<(&super::list::Wp, geo::Aim)> = here.iter().filter_map(|(w, a)| a.map(|a| (*w, a))).collect();
    let step = s.step_m();
    let arrive = step.unwrap_or(0.0).max(ARRIVE_MIN_M);
    let ga = guided.and_then(|g| s.aim_of(g));
    // what the map has to hold: the guided place (with some room), else the nearest one, and never so small that the arrival circle fills it
    let near = ga.map(|a| a.dist).or_else(|| places.first().map(|p| p.1.dist)).unwrap_or(100.0);
    // (a survey with a route: the next place to scan has to be seen too)
    let near = super::scan::next_dist(s, from).map_or(near, |d| d.max(near));
    // at a Guardian site (3 km round its middle) the map follows the nearest THING of the site when it is nearer than the guided place: it zooms in as
    // you come up to the things, so you see where you are among them, and the guided place and the ship wait at the ring (Burak, 19 Dec)
    let site_here = site::for_body(&sc.body).map(|t| (t, t.en(from.0, from.1))).filter(|(t, e)| t.near(e.0, e.1));
    let thing = site_here.as_ref().and_then(|(t, e)| t.nearest(e.0, e.1)).map(|(_, d)| d).filter(|d| ga.map_or(true, |a| *d < a.dist));
    let target = match thing {
        // (by hand: the range stays what the player made it, whatever is near or far. What does not fit waits at the ring)
        _ if !s.zoom_auto && s.trail.zoom.get() > 0.0 => s.trail.zoom.get(),
        Some(d) => s.trail.range_for_hold(0.0, d * 1.6, now, SITE_ZOOM_IN_S, SITE_ZOOM_OUT_S, SITE_ZOOM_IN_RATIO),
        None => s.trail.range_for(near * 1.15, (near * 1.15).max(arrive * 4.0), now),
    };
    let range = s.trail.shown_range(target, now);
    let mut pl: Vec<Value> = Vec::new();
    for (w, a) in places.iter().filter(|(_, a)| a.dist <= range * 1.02).take(40) {
        let (x, y) = units(a.dist, a.bearing, rot, range);
        pl.push(json!([x, y, if Some(w.id) == s.guide { 1 } else { 0 }]));
    }
    // the trail: what the game wrote on this body, as far as the map reaches, thinned to what the picture can tell apart
    let mut trail: Vec<Value> = Vec::new();
    let mut last: Option<(i64, i64)> = None;
    // (the newest point is the game's last reading, YOU is that or the estimate gliding to it: the line goes from the one before it to YOU, so it never has a kink)
    for p in s.trail.pts.iter().rev().skip(1).take(if show_trail { TRAIL_MAX } else { 0 }) {
        let a = geo::aim(radius, from, heading, *p);
        if !(a.dist.is_finite() && a.dist <= range * 1.3) { continue; }
        let u = units(a.dist, a.bearing, rot, range);
        if last.is_some_and(|l| (u.0 - l.0).abs() + (u.1 - l.1).abs() < THIN) { continue; }
        last = Some(u);
        trail.push(json!([u.0, u.1]));
        if trail.len() >= 160 { break; }
    }
    trail.reverse(); // (oldest first, the newest end is next to YOU)
    let mut m = json!({
        "kind": "wpmap", "title": tx(tr, "wp.map", &[]), "range": range, "north": tenth(-rot), "you": tenth(heading - rot), "un": UNITS,
        "pl": pl, "tr": trail,
        // (the words say the range the map is going to, a round number, not the one it has on the way)
        "labels": [tx(tr, if up { "wp.map.head" } else { "wp.map.north" }, &[]), tx(tr, "wp.map.range", &[("d", super::card::dist_text(target))]) + &if s.zoom_auto { String::new() } else { format!(" · {}", tx(tr, "wp.map.hand", &[])) }],
    });
    // the rings and shapes of the places and the edge being driven (lines.rs): the range is not theirs, they are drawn as far as the map reaches
    let (lines, ring_off) = super::lines::layer(s, &here, from, rot, range);
    for (k, l) in lines { m[k] = l; }
    let mut info: Vec<Value> = Vec::new();
    // where the rigs go (feedback 22): numbered, and the way to the nearest one, or from the one you stand at to the next
    if let Some((pts, i, n, d, next)) = super::lines::rigs(s, &here, from, rot, range) {
        m["rigs"] = pts;
        let at = |k: usize, d: f64| json!(tx(tr, "wp.rig", &[("n", format!("{}/{n}", k + 1)), ("d", super::card::dist_text(d))]));
        if d > RIG_HERE { info.push(at(i, d)); } else { info.push(json!(tx(tr, "wp.rig.here", &[("n", format!("{}/{n}", i + 1))]))); if let Some(x) = next { info.push(at(i + 1, x)); } }
    }
    // a survey of the location (scan.rs): scanned, still to do, the next one and its way
    if let Some((rows, words)) = super::scan::layer(s, tr, from, rot, range, now) {
        for (k, l) in rows { m[k] = l; }
        info.extend(words.into_iter().map(Value::String));
    }
    if let Some(e) = &s.edge { info.push(json!(if e.paused.is_some() { tx(tr, "wp.edge.wait", &[]) } else { tx(tr, "wp.edge", &[("d", super::card::dist_text(e.len))]) })); }
    // (inside a big ring, its edge farther than the map reaches: the way to it in a number, the map does not zoom out for it)
    if let Some(d) = ring_off { info.push(json!(tx(tr, "wp.ring.edge", &[("d", super::card::dist_text(d))]))); }
    if let Some((t, e)) = site_here {
        if let Some(l) = t.layer(&site::View { e: e.0, n: e.1, rot, range, units: UNITS }) { m["site"] = l; }
        if t.inside(e.0, e.1) {
            if let Some((k, d)) = t.nearest(e.0, e.1) { info.push(json!(tx(tr, "wp.site.near", &[("t", tx(tr, &format!("wp.site.t.{}", site::KINDS[k as usize]), &[])), ("d", super::card::dist_text(d))]))); }
        } else {
            info.push(json!(tx(tr, "wp.site.far", &[("n", t.name.to_uppercase()), ("d", super::card::dist_text(t.centre_m(e.0, e.1)))])));
        }
    }
    // the parked ship, if it is on this body: where it is, at the ring's edge when it is farther than the map reaches
    if let Some(sh) = s.ship.as_ref().filter(|sh| sh.body.trim().eq_ignore_ascii_case(sc.body.trim())) {
        let a = geo::aim(radius, from, heading, sh.pos);
        if a.dist.is_finite() {
            let u = units(a.dist, a.bearing, rot, range);
            let h = held(u);
            m["ship"] = json!([h.0, h.1, sh.heading.map(|d| tenth(d - rot)), (h != u) as i64]);
            info.push(json!(tx(tr, "wp.site.ship", &[("d", super::card::dist_text(a.dist))])));
        }
    }
    if !info.is_empty() { m["info"] = Value::Array(info); }
    if let (Some(g), Some(a)) = (guided, ga) {
        let u = units(a.dist, a.bearing, rot, range);
        let (x, y) = held(u);
        // (a place the range has not caught up with, or one the map left behind to follow the things of a site: it waits at the ring, with no arrival circle)
        if (x, y) != u { m["gedge"] = json!(true); }
        m["gd"] = json!([x, y, g.note.trim().replace('\n', " "), super::card::dist_text(s.sight_of(a.dist).dist)]);
        m["arrived"] = json!(a.dist <= arrive && s.height() <= arrive.max(super::card::DIVE_MIN_ALT_M));
        m["arrive"] = json!((arrive / range * UNITS).round().max(3.0 * UNITS / 300.0) as i64);
    }
    Some(m)
}

/// This near to a rig's place you stand at it, metres (the game writes the position in steps of about a metre or two).
const RIG_HERE: f64 = 6.0;

/// Made-up data for the window while it is placed or previewed.
pub fn sample(tr: &I18n) -> Value {
    // (in the first version's units of 1/300 of the range: a model without "un" is read that way)
    json!({
        "kind": "wpmap", "title": tx(tr, "wp.map", &[]), "range": 200.0, "north": -89, "you": 0,
        "pl": [[-66, 168, 1], [150, -40, 0], [-120, -90, 0], [60, 90, 0]],
        "tr": [[-160, -230], [-130, -190], [-100, -150], [-70, -100], [-40, -60], [-20, -30]],
        "gd": [-66, 168, "Iridium, last mined 12:40", "86 m"], "arrived": false, "arrive": 8,
        "labels": [tx(tr, "wp.map.head", &[]), tx(tr, "wp.map.range", &[("d", "200 m".to_string())])],
        // (a made-up corner of a Guardian site and a ship, so the window shows what it can draw while it is placed)
        "site": {"ab": 100, "ai": 100, "ao": 100,
            "b": [[0, -230, 30, -140, 30, -140, 95, -230, 95], [0, 60, -150, 150, -150, 150, -80, 60, -80], [0, 170, 60, 190, 60, 190, 150, 170, 150]],
            "i": [[1, -170, -70], [0, 110, 95], [3, 30, 170], [6, -90, 230], [2, 195, -20]],
            "o": [[-100, -10], [-80, 20], [140, -30], [160, 10]], "p": [[130, 190], [-30, 60], [90, -200]]},
        "ship": [-150, -190, 40, 0],
        "info": [tx(tr, "wp.site.near", &[("t", tx(tr, "wp.site.t.energy_pylon", &[])), ("d", "35 m".to_string())]), tx(tr, "wp.site.ship", &[("d", "120 m".to_string())])],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waypoints::list::{List, Wp};
    use crate::waypoints::HAS_LAT_LONG;

    const R: f64 = 1_036_862.4375;
    fn tr() -> I18n { I18n::new("en") }
    fn st(la: f64, lo: f64, hd: f64) -> Value { json!({"BodyName": "Luchtaine A 1 c", "PlanetRadius": R, "Latitude": la, "Longitude": lo, "Heading": hd, "Altitude": 0}) }
    fn state(places: &[(f64, f64, &str)]) -> State {
        let mut l = List::new();
        for (la, lo, n) in places { let mut w = Wp::blank(0); (w.body, w.lat, w.lon, w.note) = ("Luchtaine A 1 c".into(), Some(*la), Some(*lo), n.to_string()); l.add(w); }
        State::new(None, l)
    }
    /// metres to degrees of latitude on this body
    fn dlat(m: f64) -> f64 { m / geo::metres_per_degree(R) }

    #[test]
    fn the_trail_follows_one_body_and_starts_again_with_another() {
        let mut t = Trail::default();
        t.follow("A", Some((1.0, 2.0)));
        t.follow("A", Some((1.0, 2.0)));
        t.follow("A", Some((1.1, 2.0)));
        assert_eq!((t.pts.len(), t.seq), (2, 2), "the same position twice is one point");
        let e = t.epoch;
        t.follow("B", Some((5.0, 5.0)));
        assert_eq!((t.pts.len(), t.seq), (1, 1));
        assert!(t.epoch > e, "another body: the pages start over");
        t.follow("B", None);
        assert!(t.pts.is_empty(), "no position: nothing is kept");
    }

    /// Feedback 30: the zoom by hand. Steps of 1, 2, 5, its two ends, nothing of Auto Zoom while it is off, and the way back.
    #[test]
    fn the_zoom_by_hand() {
        let t = Trail::default();
        let mut seen = Vec::new();
        t.zoom.set(200.0);
        for _ in 0..6 { t.zoom_hand(false); seen.push(t.zoom.get()); }
        assert_eq!(seen, [100.0, 50.0, 50.0, 50.0, 50.0, 50.0]);
        let mut up = Vec::new();
        for _ in 0..14 { t.zoom_hand(true); up.push(t.zoom.get()); }
        assert_eq!(&up[..5], [100.0, 200.0, 500.0, 1000.0, 2000.0]); assert_eq!(up[13], HAND_MAX_M);
        t.zoom.set(2_000_000.0); t.zoom_hand(true); assert_eq!(t.zoom.get(), 2_000_000.0); t.zoom_hand(false); assert_eq!(t.zoom.get(), 1_000_000.0);
        // the map: a guided place 80 m away, later 3 km away
        let mut s = state(&[(dlat(80.0), 0.0, "near"), (dlat(3000.0), 0.0, "far")]);
        s.smooth = false; s.zoom_auto = true;
        let t0 = Instant::now(); let at = |x: f64| t0 + std::time::Duration::from_secs_f64(x);
        s.feed_at(&st(0.0, 0.0, 0.0), HAS_LAT_LONG, t0, true);
        let ids: Vec<u64> = s.list.items.iter().map(|w| w.id).collect();
        s.guide = Some(ids[0]);
        let m = model_at(&tr(), &s, true, false, at(0.0)).unwrap(); assert_eq!(m["range"], 100.0); assert!(!m["labels"][1].as_str().unwrap().contains("MANUAL"));
        s.trail.zoom_hand(true); s.zoom_auto = false;
        model_at(&tr(), &s, true, false, at(0.1)).unwrap();
        let m = model_at(&tr(), &s, true, false, at(6.0)).unwrap();
        assert_eq!((m["range"].as_f64(), m["labels"][1].as_str()), (Some(200.0), Some("RANGE 200 m · MANUAL")), "one step out, and it says so");
        assert!(m.get("gedge").is_none());
        s.guide = Some(ids[1]);
        for k in 0..40 { model_at(&tr(), &s, true, false, at(7.0 + k as f64 * 0.25)).unwrap(); }
        let m = model_at(&tr(), &s, true, false, at(20.0)).unwrap();
        assert_eq!((m["range"].as_f64(), m["gedge"].as_bool()), (Some(200.0), Some(true)), "a far guided place waits at the ring, the map does not follow it");
        assert_eq!(m["gd"][3], "3.00 km", "its real distance is said");
        s.zoom_auto = true; s.trail.zoom_free();
        model_at(&tr(), &s, true, false, at(21.0)).unwrap();
        assert_eq!(model_at(&tr(), &s, true, false, at(28.0)).unwrap()["range"], 5000.0, "on again: its own range, no wait");
        // by hand from the start, before any range was known: the first range is the one Auto Zoom would take, then it stays
        let u = Trail::default(); assert_eq!(u.zoom.get(), 0.0);
    }

    /// The two words under the map never run into each other (the window is 300 wide, the letters 10.5), by hand and with the longest range.
    #[test]
    fn the_words_under_the_map_have_room() {
        for code in ["en", "de", "fr", "es", "ru", "pt-br"] {
            let t = I18n::new(code);
            let r = format!("{} · {}", tx(&t, "wp.map.range", &[("d", "500 km".into())]), tx(&t, "wp.map.hand", &[]));
            for k in ["wp.map.head", "wp.map.north"] {
                let sum: f64 = [tx(&t, k, &[]), r.clone()].iter().map(|s| crate::hud::font::measure(s, 10.5, true, false)).sum();
                assert!(sum < 292.0, "{code} {k}: {sum}");
            }
        }
    }

    #[test]
    fn the_trail_is_bounded_and_a_page_gets_only_what_is_new() {
        let mut t = Trail::default();
        for i in 0..(TRAIL_MAX + 50) { t.follow("A", Some((0.0001 * i as f64, 0.0))); }
        assert_eq!(t.pts.len(), TRAIL_MAX);
        assert_eq!(t.seq, (TRAIL_MAX + 50) as u64);
        let (all, behind) = t.after(0);
        assert_eq!((all.len(), behind), (TRAIL_MAX, true), "a page that is far behind gets all that is kept");
        let (few, behind) = t.after(t.seq - 3);
        assert_eq!((few.len(), behind), (3, false));
        assert_eq!(few.last().copied(), t.pts.back().copied());
        let (none, _) = t.after(t.seq);
        assert!(none.is_empty());
        let (all2, again) = t.after(t.seq + 10);
        assert!(again && all2.len() == TRAIL_MAX, "a page that is ahead (the trail restarted) is given everything");
    }

    #[test]
    fn the_range_is_a_round_number_and_does_not_jump_back_and_forth() {
        assert_eq!(nice(1.0), 50.0, "the smallest range is the first round number over the minimum");
        assert_eq!(nice(95.0), 100.0);
        assert_eq!(nice(101.0), 200.0);
        assert_eq!(nice(2400.0), 5000.0);
        assert_eq!(nice(60_000.0), 100_000.0);
        let t = Trail::default();
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_millis((s * 1000.0) as u64);
        assert_eq!(t.range_for(90.0, 90.0, at(0.0)), 100.0);
        assert_eq!(t.range_for(101.0, 101.0, at(1.0)), 200.0, "a place that does not fit: out at once");
        assert_eq!(t.range_for(99.0, 99.0, at(2.0)), 200.0, "back in only when much smaller");
        assert_eq!(t.range_for(81.0, 81.0, at(3.0)), 200.0);
        assert_eq!(t.range_for(79.0, 79.0, at(4.0)), 200.0, "much smaller: but it has to stay so");
        assert_eq!(t.range_for(79.0, 79.0, at(4.0 + ZOOM_HOLD_S - 0.1)), 200.0);
        assert_eq!(t.range_for(79.0, 79.0, at(4.0 + ZOOM_HOLD_S)), 100.0, "after the hold it goes in");
    }

    #[test]
    fn a_burst_of_speed_or_a_passing_wish_does_not_make_the_map_zoom() {
        let t = Trail::default();
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_millis((s * 1000.0) as u64);
        // a place 150 m away: range 200 m. The arrival circle (the game's step) becomes big for 2 seconds (a boost) and small again
        assert_eq!(t.range_for(150.0, 150.0, at(0.0)), 200.0);
        assert_eq!(t.range_for(150.0, 400.0, at(1.0)), 200.0, "the arrival circle wants more: not yet");
        assert_eq!(t.range_for(150.0, 400.0, at(2.0)), 200.0);
        assert_eq!(t.range_for(150.0, 150.0, at(3.0)), 200.0, "and it is over before the hold: nothing happened");
        assert_eq!(t.range_for(150.0, 400.0, at(3.5 + ZOOM_HOLD_S - 0.2)), 200.0, "a wish that comes again starts from the beginning");
        // a long one (the speed stays): then it does go out, once
        assert_eq!(t.range_for(150.0, 400.0, at(8.2)), 200.0);
        assert_eq!(t.range_for(150.0, 400.0, at(8.3)), 500.0);
        assert_eq!(t.range_for(150.0, 400.0, at(9.0)), 500.0);
        // wanting out and then in restarts the hold
        let u = Trail::default();
        assert_eq!(u.range_for(150.0, 150.0, at(0.0)), 200.0);
        assert_eq!(u.range_for(150.0, 400.0, at(1.0)), 200.0);
        assert_eq!(u.range_for(60.0, 60.0, at(2.0)), 200.0, "now it wants in: the old wish for out is not counted");
        assert_eq!(u.range_for(60.0, 60.0, at(2.0 + ZOOM_HOLD_S - 0.1)), 200.0);
        assert_eq!(u.range_for(60.0, 60.0, at(2.0 + ZOOM_HOLD_S)), 100.0);
    }

    #[test]
    fn a_place_stands_where_the_compass_says_it_is() {
        // 100 m due north of YOU, which faces east: heading up it is to the left (the compass says: turn left 90), north up it is straight up
        let mut s = state(&[(dlat(100.0), 0.0, "n")]);
        s.guide = Some(s.list.items[0].id);
        s.feed(&st(0.0, 0.0, 90.0), HAS_LAT_LONG);
        let m = model_with(&tr(), &s, true).unwrap();
        let r = m["range"].as_f64().unwrap();
        assert_eq!(r, 200.0);
        assert_eq!(m["un"], 1200.0);
        assert_eq!(m["gd"][0], -600, "to the left, 100 m of a 200 m range is 600 of 1200 units");
        assert_eq!(m["gd"][1], 0);
        assert_eq!((m["you"].as_f64().unwrap(), m["north"].as_f64().unwrap()), (0.0, -90.0), "heading up: the nose is up, north is turned to the left");
        assert_eq!(m["gd"][3], "100 m");
        assert!(m.get("gedge").is_none(), "a place on the map is not at the edge");
        let m = model_with(&tr(), &s, false).unwrap();
        assert_eq!((m["gd"][0].as_i64().unwrap(), m["gd"][1].as_i64().unwrap()), (0, 600));
        assert_eq!((m["you"].as_f64().unwrap(), m["north"].as_f64().unwrap()), (90.0, 0.0), "north up: north is up, the nose points right");
    }

    #[test]
    fn the_map_turns_in_tenths_of_a_degree_not_in_whole_degrees() {
        let model = |hd: f64| { let mut s = state(&[(dlat(100.0), 0.0, "n")]); s.guide = Some(s.list.items[0].id); s.feed(&st(0.0, 0.0, hd), HAS_LAT_LONG); model_with(&tr(), &s, true).unwrap() };
        assert_eq!(model(90.0), model(90.04), "a hundredth of a degree is nothing");
        assert_ne!(model(90.0)["north"], model(90.3)["north"], "three tenths of a degree turn the north mark (a whole degree stepping would not)");
        assert_eq!(model(90.3)["north"].as_f64().unwrap(), -90.3);
    }

    #[test]
    fn nothing_without_a_position_and_the_nearest_place_sets_the_range_with_no_guide() {
        let mut s = state(&[(dlat(300.0), 0.0, "a"), (dlat(900.0), 0.0, "b")]);
        assert!(model(&tr(), &s).is_none());
        s.feed(&json!({"Destination": {"System": 1, "Body": 2, "Name": "Luchtaine A 1 c"}}), 0);
        assert!(model(&tr(), &s).is_none(), "targeted only: no position, no map");
        s.feed(&st(0.0, 0.0, 0.0), HAS_LAT_LONG);
        s.guide = None;
        let m = model_with(&tr(), &s, true).unwrap();
        assert_eq!(m["range"], 500.0, "the nearest place is 300 m: 345 m of room rounds to 500");
        assert_eq!(m["pl"].as_array().unwrap().len(), 1, "the one 900 m away is outside this range");
        assert!(m.get("gd").is_none());
    }

    #[test]
    fn the_trail_is_drawn_behind_you_and_the_arrival_circle_is_the_game_step() {
        let mut s = state(&[(dlat(60.0), 0.0, "n")]);
        s.guide = Some(s.list.items[0].id);
        s.smooth = false; // (the readings come in one instant here: Smooth Motion would hold the picture back; it has its own test in mod.rs)
        for m in [-60.0, -40.0, -20.0, 0.0] { s.feed(&st(dlat(m), 0.0, 0.0), HAS_LAT_LONG); }
        let m = model_with(&tr(), &s, false).unwrap();
        let t = m["tr"].as_array().unwrap();
        assert_eq!(t.len(), 3, "three earlier positions, the newest is YOU");
        assert!(t[0][1].as_i64().unwrap() < t[1][1].as_i64().unwrap() && t[2][1].as_i64().unwrap() < 0, "oldest furthest back (down), all behind YOU");
        assert!(t.iter().all(|p| p[0] == 0), "straight line north");
        // steps of 20 m were seen: arrival is within 20 m, the circle is 20 m of the range
        let r = m["range"].as_f64().unwrap();
        assert_eq!(m["arrive"].as_i64().unwrap(), (20.0 / r * UNITS).round() as i64);
    }

    #[test]
    fn with_the_trail_switch_off_the_map_draws_no_trail_but_keeps_everything_else() {
        let mut s = state(&[(dlat(60.0), 0.0, "n")]);
        s.guide = Some(s.list.items[0].id);
        s.smooth = false;
        for m in [-60.0, -40.0, -20.0, 0.0] { s.feed(&st(dlat(m), 0.0, 0.0), HAS_LAT_LONG); }
        let on = model_full(&tr(), &s, false, true).unwrap();
        let off = model_full(&tr(), &s, false, false).unwrap();
        assert_eq!(on["tr"].as_array().unwrap().len(), 3);
        assert!(off["tr"].as_array().unwrap().is_empty(), "no trail");
        for k in ["range", "arrive", "gd", "pl", "you", "north", "un"] { assert_eq!(on[k], off[k], "{k} is the same"); }
        assert_eq!(s.trail.pts.len(), 4, "the positions are still kept: the page's own trail and a switch back on need them");
    }

    #[test]
    fn a_small_move_does_not_change_the_model() {
        let mut s = state(&[(dlat(300.0), 0.0, "n")]);
        s.guide = Some(s.list.items[0].id);
        s.feed(&st(0.0, 0.0, 10.4), HAS_LAT_LONG);
        let a = model_with(&tr(), &s, true).unwrap()["gd"].clone();
        s.fix.pos = Some((dlat(0.1), 0.0)); // 0.1 m: far under a unit
        assert_eq!(model_with(&tr(), &s, true).unwrap()["gd"], a);
    }

    #[test]
    fn the_sample_draws_and_every_language_has_the_words() {
        for code in ["en", "de", "es", "fr", "pt-br", "ru"] {
            let t = I18n::new(code);
            for k in ["wp.map", "wp.map.head", "wp.map.north"] { assert_ne!(tx(&t, k, &[]), k, "{code} lacks {k}"); }
            assert!(tx(&t, "wp.map.range", &[("d", "200 m".into())]).contains("200 m"), "{code} range");
            assert_eq!(sample(&t)["kind"], "wpmap");
        }
    }
    // ---- the Guardian site, the parked ship and the glide of the zoom (0.9.87)
    const SITE_BODY: &str = "Synuefe EU-Q c21-10 A 3";
    const SITE_R: f64 = 1_777_674.5;
    fn at_site(e: f64, n: f64, hd: f64) -> State {
        let t = site::for_body(SITE_BODY).unwrap();
        let (la, lo) = t.latlon(e, n);
        let mut s = State::new(None, List::new());
        s.feed(&json!({"BodyName": SITE_BODY, "PlanetRadius": SITE_R, "Latitude": la, "Longitude": lo, "Heading": hd, "Altitude": 0}), HAS_LAT_LONG | (1 << 26));
        s
    }

    #[test]
    fn the_zoom_glides_to_its_range_without_a_jump_and_then_stands_still() {
        let t = Trail::default();
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert_eq!(t.shown_range(200.0, at(0)), 200.0, "the first range is shown at once");
        assert!(!t.zoom_moving(at(10)));
        // the range wanted becomes 500: the picture goes there over about a second
        assert!((t.shown_range(500.0, at(1000)) - 200.0).abs() < 1e-6, "at the moment of the change nothing has moved yet");
        assert!(t.zoom_moving(at(1001)));
        let mut last = 200.0f64;
        let mut worst = 0.0f64;
        for ms in (1020..=4000).step_by(20) {
            let r = t.shown_range(500.0, at(ms));
            assert!(r >= last - 1e-9 && r <= 500.0 + 1e-9, "only towards it, never past it: {r} after {last}");
            worst = worst.max((r / last).log2());
            last = r;
        }
        assert!(worst < 0.12, "no step bigger than a tenth of an octave in 20 ms: {worst}");
        assert_eq!(t.shown_range(500.0, at(4100)), 500.0, "it arrives exactly");
        assert!(!t.zoom_moving(at(4200)));
        // a change back before it arrived turns round softly (the speed carries on, it does not stop dead)
        t.shown_range(100.0, at(5000));
        let a = t.shown_range(100.0, at(5100));
        let b = t.shown_range(100.0, at(5200));
        assert!(a < 500.0 && b < a, "{a} {b}");
    }

    #[test]
    fn a_wish_that_waits_for_its_time_keeps_the_loop_awake_but_not_for_ever() {
        let t = Trail::default();
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_millis((s * 1000.0) as u64);
        t.range_for(100.0, 100.0, at(0.0));
        t.shown_range(t.range_for(100.0, 100.0, at(0.0)), at(0.0));
        t.range_for(30.0, 30.0, at(1.0)); // a much smaller range is wanted: it waits
        assert!(t.zoom_moving(at(1.5)), "waiting for its time: draw so that the hold can end");
        assert!(!t.zoom_moving(at(1.0 + ZOOM_HOLD_S.max(SITE_ZOOM_OUT_S) + 1.0)), "a wish nobody has drawn for is let go");
    }

    #[test]
    fn at_the_guardian_site_the_map_keeps_a_range_that_shows_it_and_draws_it() {
        let t = site::for_body(SITE_BODY).unwrap();
        // standing among the buildings with no place saved: the map holds the nearest thing, a small range, and the layer is there with everything in it
        let s = at_site(t.centre.0, t.centre.1, 40.0);
        let m = model_with(&tr(), &s, true).expect("a map");
        assert!((50.0..=200.0).contains(&m["range"].as_f64().unwrap()), "{}", m["range"]);
        let l = &m["site"];
        assert_eq!((l["ab"].as_i64(), l["ai"].as_i64(), l["ao"].as_i64()), (Some(100), Some(100), Some(100)));
        assert!(!l["b"].as_array().unwrap().is_empty() && !l["i"].as_array().unwrap().is_empty());
        assert!(m["info"][0].as_str().unwrap().starts_with("NEAREST"), "{}", m["info"]);
        // a kilometre and a half away: the buildings are on the way in, the things and small ones not yet, and the words say how far the site is
        let s = at_site(t.centre.0, t.centre.1 - 1500.0, 0.0);
        let m = model_with(&tr(), &s, false).expect("a map");
        assert!(m["range"].as_f64().unwrap() >= 200.0);
        let line = m["info"][0].as_str().unwrap();
        assert!(line.starts_with("GUARDIAN SITE BEAR 1."), "{line}");
        // 5 km away: no layer, no words, no floor
        let s = at_site(t.centre.0, t.centre.1 - 5000.0, 0.0);
        let m = model_with(&tr(), &s, false).expect("a map");
        assert!(m.get("site").is_none() && m.get("info").is_none());
        assert_eq!(m["range"], 200.0);
        // another body has no site
        let mut s = State::new(None, List::new());
        s.feed(&st(0.0, 0.0, 0.0), HAS_LAT_LONG);
        assert!(model_with(&tr(), &s, false).unwrap().get("site").is_none());
    }

    #[test]
    fn the_parked_ship_is_drawn_where_it_stands_and_held_at_the_ring_when_far() {
        let t = site::for_body(SITE_BODY).unwrap();
        let mut s = at_site(0.0, 0.0, 0.0);
        s.ship = Some(crate::waypoints::Ship { body: SITE_BODY.into(), pos: t.latlon(0.0, 40.0), heading: Some(90.0) });
        let m = model_with(&tr(), &s, false).expect("a map");
        // 40 m north, north up, the nose pointing east: straight up on the map, the nose to the right
        let sh = m["ship"].as_array().unwrap();
        assert!(sh[0].as_i64().unwrap().abs() <= 2 && (sh[1].as_i64().unwrap() as f64 - 40.0 / m["range"].as_f64().unwrap() * UNITS).abs() <= 2.0, "{sh:?}");
        assert_eq!((sh[2].as_f64(), sh[3].as_i64()), (Some(90.0), Some(0)));
        assert!(m["info"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with("SHIP 40 m")), "{}", m["info"]);
        // 580 m away, far outside the range: held at the ring, and it says so
        s.ship = Some(crate::waypoints::Ship { body: SITE_BODY.into(), pos: t.latlon(400.0, 420.0), heading: None });
        let m = model_with(&tr(), &s, false).expect("a map");
        let sh = m["ship"].as_array().unwrap();
        let d = (sh[0].as_f64().unwrap()).hypot(sh[1].as_f64().unwrap());
        assert!(d <= UNITS * EDGE + 1.5 && d > UNITS * EDGE - 3.0, "{d}");
        assert_eq!((sh[2].is_null(), sh[3].as_i64()), (true, Some(1)));
        // a ship on another body is not on this map
        s.ship = Some(crate::waypoints::Ship { body: "Somewhere B 2".into(), pos: (1.0, 1.0), heading: None });
        assert!(model_with(&tr(), &s, false).unwrap().get("ship").is_none());
    }

    #[test]
    fn a_place_the_range_has_not_caught_up_with_is_held_at_the_ring() {
        assert_eq!(held((100, 200)), (100, 200));
        let h = held((3000, 4000));
        assert!(((h.0 as f64).hypot(h.1 as f64) - UNITS * EDGE).abs() < 1.5);
        assert!(h.0 > 0 && h.1 > 0 && (h.1 as f64 / h.0 as f64 - 4.0 / 3.0).abs() < 0.01, "the direction is kept");
    }
    #[test]
    fn coming_up_to_a_thing_the_map_zooms_in_even_with_a_place_guided_far_off() {
        let t = site::for_body(SITE_BODY).unwrap();
        // his own place at the middle of the site, guided
        let mut l = List::new();
        let (la, lo) = t.centre_latlon();
        let mut w = Wp::blank(0);
        (w.body, w.lat, w.lon, w.note) = (SITE_BODY.into(), Some(la), Some(lo), "mid".into());
        l.add(w);
        let mut s = State::new(None, l);
        s.smooth = false;
        s.guide = Some(s.list.items[0].id);
        let tower = t.items.iter().find(|i| i.kind == 7).expect("a component tower");
        assert!((tower.e - t.centre.0).hypot(tower.n - t.centre.1) > 60.0, "the tower is well away from the guided middle");
        let t0 = Instant::now();
        let at = |sec: f64| t0 + Duration::from_millis((sec * 1000.0) as u64);
        let put = |s: &mut State, e: f64, n: f64, sec: f64| {
            let (la, lo) = t.latlon(e, n);
            s.feed_at(&json!({"BodyName": SITE_BODY, "PlanetRadius": SITE_R, "Latitude": la, "Longitude": lo, "Heading": 0.0, "Altitude": 0}), HAS_LAT_LONG | (1 << 26), at(sec), true);
        };
        // 500 m south of the tower: the map holds the way in
        put(&mut s, tower.e, tower.n - 500.0, 0.0);
        let far = model_at(&tr(), &s, true, false, at(0.0)).expect("a map")["range"].as_f64().unwrap();
        assert!(far >= 500.0, "{far}");
        // then 10 m from it: the wish to go in lasts SITE_ZOOM_IN_S, then the range glides to 50 m, whatever the guided place says
        put(&mut s, tower.e, tower.n - 10.0, 2.0);
        let m = model_at(&tr(), &s, true, false, at(2.0)).unwrap();
        assert_eq!(m["range"].as_f64().unwrap(), far, "not at once");
        let m = model_at(&tr(), &s, true, false, at(2.0 + SITE_ZOOM_IN_S + 0.05)).unwrap();
        assert_eq!(m["labels"][1], "RANGE 50 m", "{}", m["labels"]);
        let mut last = m["range"].as_f64().unwrap();
        for k in 1..=300 {
            let r = model_at(&tr(), &s, true, false, at(3.05 + k as f64 * 0.02)).unwrap()["range"].as_f64().unwrap();
            assert!(r <= last + 1e-9, "only inwards");
            last = r;
        }
        assert_eq!(last, 50.0, "it arrives at 50 m");
        // the thing is 10 m away, in the middle of the map's fifth: the guided middle is held at the ring (it is far outside)
        let m = model_at(&tr(), &s, true, false, at(9.5)).unwrap();
        let g = (m["gd"][0].as_f64().unwrap()).hypot(m["gd"][1].as_f64().unwrap());
        assert!(g <= UNITS * EDGE + 1.5, "{g}");
        assert_eq!(m["gedge"], true, "it waits at the ring and has no arrival circle");
        assert!(m["info"][0].as_str().unwrap().starts_with("NEAREST COMPONENT TOWER 10 m"), "{}", m["info"]);
        // driving away from every thing zooms out again (not at once: the hold, then the glide)
        put(&mut s, tower.e + 150.0, tower.n - 400.0, 10.0);
        model_at(&tr(), &s, true, false, at(10.0)).unwrap();
        model_at(&tr(), &s, true, false, at(10.0 + SITE_ZOOM_OUT_S + 0.1)).unwrap();
        let m = model_at(&tr(), &s, true, false, at(10.0 + SITE_ZOOM_OUT_S + 6.0)).unwrap();
        assert!(m["range"].as_f64().unwrap() >= 200.0, "{}", m["range"]);
    }

    #[test]
    fn a_long_zoom_is_never_faster_than_the_speed_limit_and_arrives_exactly() {
        let t = Trail::default();
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert_eq!(t.shown_range(500.0, at(0)), 500.0);
        t.shown_range(50.0, at(100));
        let (mut last, mut worst, mut max_v) = (500.0f64, 0.0f64, 0.0f64);
        let mut ms = 120;
        while ms <= 6000 {
            let r = t.shown_range(50.0, at(ms));
            let step = (r / last).log2().abs();
            worst = worst.max(step / 0.02);
            max_v = max_v.max(step);
            assert!(r <= last + 1e-9 && r >= 50.0 - 1e-9, "inwards only, never past: {r}");
            last = r;
            ms += 20;
        }
        assert!(worst <= ZOOM_VMAX * 1.02, "octaves a second: {worst}");
        assert!(worst > 0.5 * ZOOM_VMAX, "it does use its speed: {worst}");
        assert_eq!(t.shown_range(50.0, at(6100)), 50.0, "exactly");
        assert!(!t.zoom_moving(at(6200)));
    }

    /// The real SRV drive at the Guardian site (read only capture, env WP_CAP = a research/guardian-bear/raw/status_cap5_guardian.jsonl style file): time is
    /// moved by hand at 20 steps a second through the state's own tick and the map's model, and the picture's changes are measured. Run by hand:
    /// `WP_CAP=<file> cargo test --release replay_the_guardian_drive -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn replay_the_guardian_drive() {
        let Ok(path) = std::env::var("WP_CAP") else { return };
        let rows: Vec<Value> = std::fs::read_to_string(path).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let t = site::for_body(SITE_BODY).unwrap();
        let mut l = List::new();
        let (cla, clo) = t.centre_latlon();
        let mut w = Wp::blank(0);
        (w.body, w.lat, w.lon, w.note) = (SITE_BODY.into(), Some(cla), Some(clo), "mid".into());
        l.add(w);
        let mut s = State::new(None, l);
        s.guide = Some(s.list.items[0].id);
        let t0 = Instant::now();
        let a0 = rows[0]["arr"].as_f64().unwrap();
        let mut i = 0;
        let end = rows.last().unwrap()["arr"].as_f64().unwrap() - a0 + 3.0;
        let (mut frames, mut moving, mut worst_zoom, mut worst_px, mut ranges) = (0u32, 0u32, 0.0f64, 0.0f64, std::collections::BTreeSet::new());
        let mut last: Option<(f64, (f64, f64))> = None;
        let mut jumps: Vec<f64> = Vec::new();
        let (mut lastlab, mut changes, mut north_worst, mut lastn) = (String::new(), 0u32, 0.0f64, None::<(f64, f64)>);
        let (mut last_change, mut min_gap, mut zone_changes, mut settle, mut worst_settle) = (None::<f64>, f64::MAX, 0u32, None::<(f64, f64)>, 0.0f64);
        let mut zone_secs = 0.0f64;
        let (mut prev_val, mut prev_dir, mut reversals, mut quick_rev, mut prev_at) = (0.0f64, 0i32, 0u32, 0u32, 0.0f64);
        let mut step = 0.0f64;
        while step <= end {
            let now = t0 + Duration::from_millis((step * 1000.0) as u64);
            while i < rows.len() && rows[i]["arr"].as_f64().unwrap() - a0 <= step {
                let r = &rows[i];
                let v = json!({"BodyName": r["body"], "PlanetRadius": r["r"], "Latitude": r["lat"], "Longitude": r["lon"], "Heading": r["hd"], "Altitude": r["alt"]});
                s.feed_at(&v, r["fl"].as_u64().unwrap_or(0), now, true);
                i += 1;
            }
            if s.tick(now) { moving += 1; }
            if let Some(m) = model_at(&tr(), &s, true, true, now) {
                frames += 1;
                let range = m["range"].as_f64().unwrap();
                ranges.insert(m["labels"][1].as_str().unwrap().to_string());
                let lab = m["labels"][1].as_str().unwrap().to_string();
                let in_zone = m.get("info").is_some();
                if in_zone { zone_secs += 0.05; }
                if lab != lastlab {
                    changes += 1;
                    if std::env::var("WP_LIST").is_ok() { eprintln!("t={:.1} {}", step, lab); }
                    if in_zone { zone_changes += 1; }
                    if let Some(l) = last_change { min_gap = min_gap.min(step - l); }
                    last_change = Some(step);
                    let mut w = lab.split_whitespace().skip(1);
                    let (num, unit) = (w.next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0), w.next().unwrap_or("m"));
                    let val = num * if unit == "km" { 1000.0 } else { 1.0 };
                    settle = Some((step, val));
                    let dir = if val > prev_val { 1 } else { -1 };
                    if prev_dir != 0 && dir != prev_dir { reversals += 1; if last_change.map_or(false, |_| step - prev_at < 8.0) { quick_rev += 1; } }
                    prev_val = val; prev_dir = dir; prev_at = step;
                    lastlab = lab;
                }
                if let Some((t_c, r_t)) = settle { if (range / r_t - 1.0).abs() < 0.05 { worst_settle = worst_settle.max(step - t_c); settle = None; } }
                if let Some((lr, _)) = last { worst_zoom = worst_zoom.max((range / lr).log2().abs()); }
                // a point of the ruins 60 m north of the origin: where it stands in the map (pixels of a 136 px ring) now against the frame before
                if let Some(you) = s.fix.pos {
                    let (e, n) = t.en(you.0, you.1);
                    let rot = s.fix.heading.unwrap_or(0.0);
                    let u = site::View { e, n, rot, range, units: UNITS }.u_pub(0.0, 60.0);
                    let px = (u.0 as f64 * 136.0 / UNITS, u.1 as f64 * 136.0 / UNITS);
                    if let Some((_, lp)) = last { let d = (px.0 - lp.0).hypot(px.1 - lp.1); if px.0.hypot(px.1) < 130.0 && lp.0.hypot(lp.1) < 130.0 { worst_px = worst_px.max(d); jumps.push(d); } }
                    last = Some((range, px));
                    let un = site::View { e, n, rot: 0.0, range, units: UNITS }.u_pub(0.0, 60.0);
                    let pn = (un.0 as f64 * 136.0 / UNITS, un.1 as f64 * 136.0 / UNITS);
                    if let Some(l) = lastn { if pn.0.hypot(pn.1) < 130.0 && l.0.hypot(l.1) < 130.0 { north_worst = north_worst.max((pn.0 - l.0).hypot(pn.1 - l.1)); } }
                    lastn = Some(pn);
                }
            }
            step += 0.05;
        }
        jumps.sort_by(|a, b| a.total_cmp(b));
        let p99 = jumps.get(jumps.len() * 99 / 100).copied().unwrap_or(0.0);
        eprintln!("guardian drive: {} frames, {} ticks that moved, ranges seen {:?}, {} range changes shown, worst zoom step {:.3} octave in 50 ms, a ruin point moved at most {:.2} px a frame (99 %: {:.2}), north up and no turn: at most {:.2} px. In the site zone: {:.1} minutes, {} range changes ({:.1} a minute), shortest gap between two changes {:.1} s, slowest change to settle {:.1} s, peak {:.2} octaves a second, {} turns from in to out or back, {} of them within 8 s of the last change", frames, moving, ranges, changes, worst_zoom, worst_px, p99, north_worst, zone_secs / 60.0, zone_changes, zone_changes as f64 / (zone_secs / 60.0).max(0.01), min_gap, worst_settle, worst_zoom / 0.05, reversals, quick_rev);
    }

    /// (ignored) how far Smooth Motion's picture is from the road the readings make, along the way of travel (+ ahead of the car, - behind), and how often a
    /// thing of the site that is still ahead of the car looks passed on the map. `WP_CAP=<file> cargo test --release replay_the_lead -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn replay_the_lead() {
        let Ok(path) = std::env::var("WP_CAP") else { return };
        let rows: Vec<Value> = std::fs::read_to_string(path).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let t = site::for_body(SITE_BODY).unwrap();
        let mut s = State::new(None, List::new());
        let t0 = Instant::now();
        let a0 = rows[0]["arr"].as_f64().unwrap();
        let end = rows.last().unwrap()["arr"].as_f64().unwrap() - a0;
        let at = |r: &Value| -> (f64, f64, f64) { let (e, n) = t.en(r["lat"].as_f64().unwrap(), r["lon"].as_f64().unwrap()); (r["arr"].as_f64().unwrap() - a0, e, n) };
        let (mut i, mut step) = (0usize, 0.0f64);
        let (mut lead, mut raw_lag): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
        let (mut flip, mut ahead_frames) = (0u32, 0u32);
        while step <= end {
            let now = t0 + Duration::from_millis((step * 1000.0) as u64);
            while i < rows.len() && rows[i]["arr"].as_f64().unwrap() - a0 <= step {
                let r = &rows[i];
                let v = json!({"BodyName": r["body"], "PlanetRadius": r["r"], "Latitude": r["lat"], "Longitude": r["lon"], "Heading": r["hd"], "Altitude": r["alt"]});
                s.feed_at(&v, r["fl"].as_u64().unwrap_or(0), now, true);
                i += 1;
            }
            s.tick(now);
            if i >= 1 && i < rows.len() {
                let (a, b) = (at(&rows[i - 1]), at(&rows[i]));
                let gap = b.0 - a.0;
                let (dx, dy) = (b.1 - a.1, b.2 - a.2);
                let d = dx.hypot(dy);
                // (driving: the readings a second or so apart and the car going 3 m/s or more)
                if gap > 0.2 && gap <= 3.0 && d / gap >= 3.0 {
                    if let Some(you) = s.fix.pos {
                        let f = ((step - a.0) / gap).clamp(0.0, 1.0);
                        let (tx, ty) = (a.1 + dx * f, a.2 + dy * f);
                        let (ex, ey) = t.en(you.0, you.1);
                        let (ux, uy) = (dx / d, dy / d);
                        lead.push((ex - tx) * ux + (ey - ty) * uy);
                        raw_lag.push((a.1 - tx) * ux + (a.2 - ty) * uy);
                        for it in &t.items {
                            let (ahead_t, across) = ((it.e - tx) * ux + (it.n - ty) * uy, (it.e - tx) * uy - (it.n - ty) * ux);
                            if ahead_t > 4.0 && ahead_t < 60.0 && across.abs() < 30.0 {
                                ahead_frames += 1;
                                if (it.e - ex) * ux + (it.n - ey) * uy < -4.0 { flip += 1; }
                            }
                        }
                    }
                }
            }
            step += 0.05;
        }
        let q = |v: &mut Vec<f64>, p: f64| { v.sort_by(|a, b| a.total_cmp(b)); v.get(((v.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0.0) };
        let (mut l2, mut r2) = (lead.clone(), raw_lag.clone());
        eprintln!("driving frames {}: picture against the car along the road: p10 {:.1} median {:.1} p90 {:.1} max {:.1} m; the last reading itself: median {:.1} p10 {:.1} m", lead.len(), q(&mut l2, 0.1), q(&mut l2, 0.5), q(&mut l2, 0.9), q(&mut l2, 1.0), q(&mut r2, 0.5), q(&mut r2, 0.1));
        eprintln!("a thing 4 to 60 m ahead of the car (within 30 m across) looks passed on the map in {} of {} frames", flip, ahead_frames);
    }

    /// (ignored) the end of a planetary glide in a capture: where Smooth Motion's picture is against the road the readings make (along the way, metres) and
    /// how far it moves in one frame. `WP_CAP=<status capture> cargo test --release replay_glide_end -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn replay_glide_end() {
        let Ok(path) = std::env::var("WP_CAP") else { return };
        let rows: Vec<Value> = std::fs::read_to_string(path).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).filter(|r: &Value| r["lat"].is_f64() && r["lon"].is_f64()).collect();
        let (r0, la0) = (rows[0]["r"].as_f64().unwrap(), rows[0]["lat"].as_f64().unwrap());
        let m = r0 * std::f64::consts::PI / 180.0;
        let lo0 = rows[0]["lon"].as_f64().unwrap();
        let en = |r: &Value| ((r["lon"].as_f64().unwrap() - lo0) * la0.to_radians().cos() * m, (r["lat"].as_f64().unwrap() - la0) * m);
        let a0 = rows[0]["arr"].as_f64().unwrap();
        let glide = |r: &Value| r["fl2"].as_u64().unwrap_or(0) & 4096 != 0;
        let end = rows.last().unwrap()["arr"].as_f64().unwrap() - a0;
        let (mut s, t0) = (State::new(None, List::new()), Instant::now());
        let (mut i, mut step) = (0usize, 0.0f64);
        let (mut prev, mut worst_jump, mut worst_at) = (None::<(f64, f64)>, 0.0f64, (0.0f64, 0.0f64));
        let mut over: Vec<(f64, f64, f64)> = Vec::new(); // (time, error along the way, glide)
        while step <= end {
            let now = t0 + Duration::from_millis((step * 1000.0) as u64);
            while i < rows.len() && rows[i]["arr"].as_f64().unwrap() - a0 <= step {
                let r = &rows[i];
                let v = json!({"BodyName": r["body"], "PlanetRadius": r["r"], "Latitude": r["lat"], "Longitude": r["lon"], "Heading": r["hd"], "Altitude": r["alt"]});
                s.feed_at(&v, r["fl"].as_u64().unwrap_or(0), now, true);
                i += 1;
            }
            s.tick(now);
            if let Some(you) = s.fix.pos {
                let e = en(&json!({"lat": you.0, "lon": you.1}));
                if let Some(p) = prev { let d = (e.0 - p.0).hypot(e.1 - p.1); if d > worst_jump && d < 50_000.0 { worst_jump = d; worst_at = (step, d); } }
                prev = Some(e);
                if i >= 1 && i < rows.len() {
                    let (a, b) = (en(&rows[i - 1]), en(&rows[i]));
                    let (ta, tb) = (rows[i - 1]["arr"].as_f64().unwrap() - a0, rows[i]["arr"].as_f64().unwrap() - a0);
                    let gap = tb - ta;
                    let d = (b.0 - a.0).hypot(b.1 - a.1);
                    if gap > 0.2 && gap <= 3.0 && d > 1.0 {
                        let f = ((step - ta) / gap).clamp(0.0, 1.0);
                        let (tx, ty) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
                        over.push((step, ((e.0 - tx) * (b.0 - a.0) + (e.1 - ty) * (b.1 - a.1)) / d, if glide(&rows[i - 1]) { 1.0 } else { 0.0 }));
                    }
                }
            }
            step += 0.05;
        }
        // the glide ends where the flag goes from 1 to 0
        for k in 1..rows.len() {
            if glide(&rows[k - 1]) && !glide(&rows[k]) {
                let te = rows[k]["arr"].as_f64().unwrap() - a0;
                let win: Vec<&(f64, f64, f64)> = over.iter().filter(|o| o.0 >= te - 4.0 && o.0 <= te + 6.0).collect();
                let (mx, mn) = (win.iter().map(|o| o.1).fold(f64::MIN, f64::max), win.iter().map(|o| o.1).fold(f64::MAX, f64::min));
                let line: Vec<String> = win.iter().step_by(10).map(|o| format!("{:+.0}", o.1)).collect();
                eprintln!("glide end at {:.1}s: error along the way (every 0.5 s from -4 s to +6 s) {} | most ahead {:.0} m, most behind {:.0} m", te, line.join(" "), mx, mn);
            }
        }
        eprintln!("the picture's biggest move in one 50 ms frame: {:.0} m at {:.1}s", worst_at.1, worst_at.0);
    }
}
