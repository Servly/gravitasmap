//! WAYPOINTS' map: the trail of positions the game wrote on this body (kept in memory only, never in a file) and the in-game map window's card model
//! ("Waypoint Map": YOU in the middle, the places round you, the trail behind you, the line to the guided place). The page has its own bigger
//! map (waypoints.js) that asks for the same trail (`wp_trail`).
//! Like the compass this shows only what the game wrote: a dot of the trail is a position the game gave, nothing is drawn in between or ahead.
//! The window is a flat picture round YOU with distances and angles exactly as the compass says them (the same geo.rs numbers): a place the
//! compass says is 86 m away at 54 degrees stands at 86 m and 54 degrees on this map too.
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
/// Heading Up (the map turns so that where the nose points is up) or North Up. The setting.
pub static HEADING_UP: AtomicBool = AtomicBool::new(true);
/// The Trail switch (the setting `waypoints_trail`, on the page's map): off, the window draws no trail either. The positions are still kept (memory only).
pub static TRAIL_ON: AtomicBool = AtomicBool::new(true);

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
    pub fn clear(&mut self) { self.pts.clear(); self.epoch += 1; self.seq = 0; self.zoom.set(0.0); self.zoom_want.set(None); self.body.clear(); }

    /// The positions after the first `since` of this epoch, for a page that already has those (all of them when it is behind what was kept).
    pub fn after(&self, since: u64) -> (Vec<(f64, f64)>, bool) {
        let base = self.seq.saturating_sub(self.pts.len() as u64);
        if since > self.seq { return (self.pts.iter().copied().collect(), true); }
        let from = since.max(base) - base;
        (self.pts.iter().skip(from as usize).copied().collect(), since < base)
    }

    /// The range for a need: the smallest of 1, 2, 5 x 10^n metres that holds it. `fit` is what the place must have to be on the map at all
    /// (zooming out for it is at once), `need` is `fit` or more (the arrival circle must not fill the map). Every other change waits until it has
    /// been wanted for ZOOM_HOLD_S without a break, and then goes to what is wanted at that moment. Zooming in waits until the need is less than
    /// 2.5 times smaller (a place at the edge of two ranges does not make the map jump back and forth).
    fn range_for(&self, fit: f64, need: f64, now: Instant) -> f64 {
        let cur = self.zoom.get();
        let want = nice(need.max(fit));
        let set = |r: f64| { self.zoom.set(r); self.zoom_want.set(None); r };
        if cur <= 0.0 || fit > cur { return set(want); }
        let out = need > cur;
        if !(out || need < cur / 2.5) { self.zoom_want.set(None); return cur; }
        match self.zoom_want.get() {
            Some((since, dir)) if dir == out => if now.saturating_duration_since(since).as_secs_f64() >= ZOOM_HOLD_S { set(want) } else { cur },
            _ => { self.zoom_want.set(Some((now, out))); cur }
        }
    }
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

/// A place at `dist` metres and `bearing` degrees from here, on a map turned by `rot` degrees, as units right and up.
fn units(dist: f64, bearing: f64, rot: f64, range: f64) -> (i64, i64) {
    let a = (bearing - rot).to_radians();
    let k = UNITS / range;
    ((dist * a.sin() * k).round() as i64, (dist * a.cos() * k).round() as i64)
}

/// The "Waypoint Map" card: only with a position on a body. None otherwise.
pub fn model(tr: &I18n, s: &State) -> Option<Value> { model_with(tr, s, HEADING_UP.load(Ordering::Relaxed)) }

fn model_with(tr: &I18n, s: &State, up: bool) -> Option<Value> { model_full(tr, s, up, TRAIL_ON.load(Ordering::Relaxed)) }

fn model_full(tr: &I18n, s: &State, up: bool, show_trail: bool) -> Option<Value> {
    let sc = s.scope().filter(|c| c.here)?;
    let from = s.fix.pos?;
    let radius = s.fix.radius;
    let heading = s.fix.heading.unwrap_or(0.0);
    let rot = if up { heading } else { 0.0 };
    let guided = s.guide.and_then(|id| s.list.find(id)).filter(|w| s.in_scope(w, &sc));
    let places: Vec<(&super::list::Wp, geo::Aim)> = s.here_list().into_iter().filter_map(|(w, a)| a.map(|a| (w, a))).collect();
    let step = s.step_m();
    let arrive = step.unwrap_or(0.0).max(ARRIVE_MIN_M);
    let ga = guided.and_then(|g| s.aim_of(g));
    // what the map has to hold: the guided place (with some room), else the nearest one, and never so small that the arrival circle fills it
    let near = ga.map(|a| a.dist).or_else(|| places.first().map(|p| p.1.dist)).unwrap_or(100.0);
    let range = s.trail.range_for(near * 1.15, (near * 1.15).max(arrive * 4.0), Instant::now());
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
        "labels": [tx(tr, if up { "wp.map.head" } else { "wp.map.north" }, &[]), tx(tr, "wp.map.range", &[("d", super::card::dist_text(range))])],
    });
    if let (Some(g), Some(a)) = (guided, ga) {
        let (x, y) = units(a.dist, a.bearing, rot, range);
        m["gd"] = json!([x, y, g.note.trim().replace('\n', " "), super::card::dist_text(s.sight_of(a.dist).dist)]);
        m["arrived"] = json!(a.dist <= arrive && s.height() <= arrive.max(super::card::DIVE_MIN_ALT_M));
        m["arrive"] = json!((arrive / range * UNITS).round().max(3.0 * UNITS / 300.0) as i64);
    }
    Some(m)
}

/// Made-up data for the window while it is placed or previewed.
pub fn sample(tr: &I18n) -> Value {
    // (in the first version's units of 1/300 of the range: a model without "un" is read that way)
    json!({
        "kind": "wpmap", "title": tx(tr, "wp.map", &[]), "range": 200.0, "north": -89, "you": 0,
        "pl": [[-66, 168, 1], [150, -40, 0], [-120, -90, 0], [60, 90, 0]],
        "tr": [[-160, -230], [-130, -190], [-100, -150], [-70, -100], [-40, -60], [-20, -30]],
        "gd": [-66, 168, "Iridium, last mined 12:40", "86 m"], "arrived": false, "arrive": 8,
        "labels": [tx(tr, "wp.map.head", &[]), tx(tr, "wp.map.range", &[("d", "200 m".to_string())])],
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
}
