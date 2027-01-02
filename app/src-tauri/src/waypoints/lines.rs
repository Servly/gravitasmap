//! WAYPOINTS: the rings, the shapes and the edge being driven on the in-game Waypoint Map (feedback row 10, Dec 2026), as lines in the card's units.
//! Everything is worked out on the ball (ball.rs) and put on the same flat picture round YOU as the places, so a ring of 5 km is 5 km on the ground at
//! every range. Only what the picture shows leaves here: a line is cut where the map ends (the window never grows for it), a ring that is not in view costs
//! a few sums. map.rs asks once for every drawing, hud/pieces_wp.rs draws it under the trail, the places and YOU.
use super::ball::{angle, ring_in_view, ring_points, sane, unit, Frame, V3};
use super::map::UNITS;
use super::shape::pieces;
use super::State;
use serde_json::{json, Value};
use std::f64::consts::PI;

/// The most rings and shapes of one drawing (the guided place's first, then the nearest places').
const RINGS: usize = 40;
const SHAPES: usize = 12;
/// Lines end at this part of the map's half width (just inside its frame).
const REACH: f64 = 0.985;
/// How far a ring's straight pieces may be from the true ring, as a part of the range (a sixth of a pixel at the window's normal size).
pub(super) const FINE: f64 = 1.0 / 800.0;
/// Two points nearer than this (units) are one.
const NEAR: f64 = 6.0;

pub(super) struct View { pub(super) me: V3, f: Frame, pub(super) big: f64, sin: f64, cos: f64, k: f64, pub(super) reach: f64, pub(super) range: f64 }

impl View {
    pub(super) fn new(from: (f64, f64), radius: f64, rot: f64, range: f64) -> View {
        let f = Frame::at(from.0, from.1);
        let (sin, cos) = rot.to_radians().sin_cos();
        View { me: f.u, f, big: sane(radius), sin, cos, k: UNITS / range, reach: range * REACH, range }
    }
    /// Units right and up on the picture (turned by `rot`, like map.rs's `units`).
    pub(super) fn at(&self, v: V3) -> (f64, f64) {
        let (x, y) = self.f.flat(self.big, v);
        ((x * self.cos - y * self.sin) * self.k, (x * self.sin + y * self.cos) * self.k)
    }
}

/// The part of a straight piece inside a circle of radius `r` round the middle.
fn inside(p: (f64, f64), q: (f64, f64), r: f64) -> Option<((f64, f64), (f64, f64))> {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let a = dx * dx + dy * dy;
    let c = p.0 * p.0 + p.1 * p.1 - r * r;
    if a < 1e-9 { return (c <= 0.0).then_some((p, q)); }
    let b = p.0 * dx + p.1 * dy;
    let disc = b * b - a * c;
    if !(disc > 0.0) { return None; }
    let sq = disc.sqrt();
    let (lo, hi) = (((-b - sq) / a).max(0.0), ((-b + sq) / a).min(1.0));
    if lo >= hi { return None; }
    let on = |t: f64| (p.0 + dx * t, p.1 + dy * t);
    Some((if lo == 0.0 { p } else { on(lo) }, if hi == 1.0 { q } else { on(hi) }))
}

/// A line cut at the map's end: the pieces that are inside. (true: nothing was cut off.)
fn cut(q: &[(f64, f64)], closed: bool) -> (Vec<Vec<(f64, f64)>>, bool) {
    let r = UNITS * REACH;
    let (mut out, mut whole): (Vec<Vec<(f64, f64)>>, bool) = (Vec::new(), true);
    let n = if closed { q.len() } else { q.len().saturating_sub(1) };
    let mut open = false;
    for i in 0..n {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        let Some((p, e)) = inside(a, b, r) else { whole = false; open = false; continue };
        if p != a || e != b { whole = false; }
        if !(open && p == a) { out.push(vec![p]); }
        if let Some(l) = out.last_mut() { l.push(e); }
        open = e == b;
    }
    (out, whole)
}

/// A line as the card has it: [flags, x, y, x, y ...] in whole units (flags: 1 = closed, 2 = the guided place's), points too close to tell apart left out.
pub(super) fn row(p: &[(f64, f64)], closed: bool, guided: bool) -> Option<Value> {
    let mut v: Vec<i64> = vec![closed as i64 + 2 * guided as i64];
    let mut last: Option<(f64, f64)> = None;
    for (i, q) in p.iter().enumerate() {
        if last.is_some_and(|l| (q.0 - l.0).abs() + (q.1 - l.1).abs() < NEAR) && (closed || i + 1 < p.len()) { continue; }
        last = Some(*q);
        v.push(q.0.round() as i64);
        v.push(q.1.round() as i64);
    }
    (v.len() >= if closed { 7 } else { 5 }).then(|| json!(v))
}

/// The lines of a shape or of the edge in the picture.
fn line(view: &View, pts: &[V3], closed: bool, guided: bool, out: &mut Vec<Value>) {
    let n = pts.len();
    let mut q: Vec<(f64, f64)> = Vec::with_capacity(n);
    for i in 0..n {
        // (a side longer than 2 degrees is not straight on this picture)
        if i + 1 < n || closed { for p in pieces(pts[i], pts[(i + 1) % n], 0.035) { q.push(view.at(p)); } } else { q.push(view.at(pts[i])); }
    }
    let (parts, whole) = cut(&q, closed);
    if whole && closed { out.extend(row(&q, true, guided)); } else { out.extend(parts.iter().filter_map(|p| row(p, false, guided))); }
}

/// What the map draws of the places' rings and shapes and of the edge being driven: "rg", "sh" and "eg" of the card (each only when there is something), and
/// the metres to the edge of the ring you are in when no ring at all is in the picture.
/// `here`: the places of this body as `State::here_list` gives them, the nearest first (the map has them already).
pub fn layer(s: &State, here: &[(&super::list::Wp, Option<super::geo::Aim>)], from: (f64, f64), rot: f64, range: f64) -> (Vec<(&'static str, Value)>, Option<f64>) {
    // (the game gives the body's size with every position; without it nothing can be true to scale, so nothing is drawn)
    if super::place::body_radius(s.fix.radius).is_none() { return (Vec::new(), None); }
    let view = View::new(from, s.fix.radius, rot, range);
    // (the guided place first: when there are more than fit, it is there)
    let g = s.guide.and_then(|g| here.iter().position(|(w, _)| w.id == g));
    let places = g.iter().map(|i| &here[*i]).chain(here.iter().enumerate().filter(|(i, _)| Some(*i) != g).map(|(_, p)| p));
    let (mut rg, mut sh, mut eg, mut away) = (Vec::new(), Vec::new(), Vec::new(), None);
    let (mut rings, mut shapes) = (0, 0);
    for (i, (w, a)) in places.enumerate().filter(|(_, p)| p.0.x.drawn()) {
        let guided = Some(w.id) == s.guide;
        if let (Some(r), Some(a), Some(at)) = (w.x.ring_m, a, w.pos()) {
            if rings < RINGS {
                if let Some(half) = ring_in_view(view.big, a.dist, r, view.reach) {
                    let p: Vec<(f64, f64)> = ring_points(view.big, at, r, view.me, half, view.range * FINE).into_iter().map(|p| view.at(p)).collect();
                    if let Some(l) = row(&p, half >= PI, guided) { rg.push(l); rings += 1; }
                } else if i == 0 && a.dist < r && r < view.big * PI { away = Some(r - a.dist); }
            }
        }
        if let Some(x) = w.x.shape.as_ref().filter(|x| shapes < SHAPES && (angle(x.mid, view.me) - x.reach) * view.big <= view.range) {
            let n = sh.len();
            line(&view, &x.v, true, guided, &mut sh);
            if sh.len() > n { shapes += 1; }
        }
    }
    if let Some(e) = s.edge.as_ref().filter(|e| super::same(&e.body, &s.fix.body)) {
        let mut l: Vec<V3> = e.line().iter().map(|p| unit(p.0, p.1)).collect();
        if e.paused.is_none() && e.away.is_none() && !l.is_empty() { l.push(view.me); }
        line(&view, &l, false, false, &mut eg);
    }
    let away = away.filter(|_| rg.is_empty());
    ([("rg", rg), ("sh", sh), ("eg", eg)].into_iter().filter(|x| !x.1.is_empty()).map(|(k, v)| (k, Value::Array(v))).collect(), away)
}

/// Where the rigs go: [[x, y, number, 1 = the nearest one] ...] in the card's units, those that are in the picture, and the nearest one (its index, how many
/// there are, metres to it, metres from it to the next one). Of one place only: the guided one, else the one with the nearest rig.
pub fn rigs(s: &State, here: &[(&super::list::Wp, Option<super::geo::Aim>)], from: (f64, f64), rot: f64, range: f64) -> Option<(Value, usize, usize, f64, Option<f64>)> {
    let r = super::place::body_radius(s.fix.radius)?;
    let far = |p: &(f64, f64)| super::geo::distance(r, from.0, from.1, p.0, p.1);
    let all = || here.iter().filter_map(|(w, _)| w.x.spots.as_ref().map(|x| (w.id, x)));
    let near = |x: &super::place::Spots| x.pts.iter().map(far).fold(f64::INFINITY, f64::min);
    let (_, x) = all().find(|(id, _)| Some(*id) == s.guide).or_else(|| all().min_by(|a, b| near(a.1).total_cmp(&near(b.1))))?;
    let (i, d) = x.pts.iter().map(far).enumerate().min_by(|a, b| a.1.total_cmp(&b.1))?;
    let view = View::new(from, r, rot, range);
    let pts: Vec<Value> = x.pts.iter().enumerate().filter_map(|(k, p)| {
        let q = view.at(unit(p.0, p.1));
        (far(p) <= range).then(|| json!([q.0.round() as i64, q.1.round() as i64, k + 1, (k == i) as i64]))
    }).collect();
    let next = x.pts.get(i + 1).map(|p| super::geo::distance(r, x.pts[i].0, x.pts[i].1, p.0, p.1));
    (d <= range * 20.0).then(|| (Value::Array(pts), i, x.pts.len(), d, next))
}

#[cfg(test)]
mod tests {
    use super::super::list::{List, Wp};
    use super::super::shape::{By, Edge, Shape};
    use super::super::{ball::dest, geo, map, place::Extra, Fix, HAS_LAT_LONG};
    use super::*;
    use crate::i18n::I18n;

    fn layer(s: &State, from: (f64, f64), rot: f64, range: f64) -> (Vec<(&'static str, Value)>, Option<f64>) { super::layer(s, &s.here_list(), from, rot, range) }
    const BODY: &str = "Demo A 1";
    fn place(at: (f64, f64), ring: Option<f64>) -> Wp { let mut w = Wp::blank(0); (w.body, w.lat, w.lon) = (BODY.into(), Some(at.0), Some(at.1)); w.x = Extra { ring_m: ring, ..Extra::default() }; w }
    /// YOU at a place, facing `hd`, no estimate, the first place guided.
    fn at(places: Vec<Wp>, big: f64, me: (f64, f64), hd: f64) -> State {
        let mut l = List::new();
        for p in places { l.add(p); }
        let mut s = State::new(None, l);
        s.smooth = false;
        s.feed(&json!({"BodyName": BODY, "PlanetRadius": big, "Latitude": me.0, "Longitude": me.1, "Heading": hd, "Altitude": 0}), HAS_LAT_LONG);
        s
    }
    fn points(row: &Value) -> Vec<(f64, f64)> { row.as_array().unwrap()[1..].chunks(2).map(|c| (c[0].as_f64().unwrap(), c[1].as_f64().unwrap())).collect() }
    fn get(l: &[(&'static str, Value)], k: &str) -> Vec<Value> { l.iter().find(|x| x.0 == k).and_then(|x| x.1.as_array().cloned()).unwrap_or_default() }

    #[test]
    fn every_drawn_point_of_a_ring_is_the_ring_s_radius_from_its_place_on_the_ground() {
        // back from the picture to the ball by the other formulas (geo.rs): distance from the ring's middle, at each zoom, latitude and body
        let mut seen = 0;
        for big in [150_000.0, 1_036_862.4375, 9_000_000.0] {
            for mid in [(0.0, 0.0), (4.744758, 23.822693), (89.98, 10.0), (-90.0, 0.0), (-33.0, 179.999)] {
                for ring in [1_000.0, 5_000.0, 10_000.0, 60_000.0] {
                    for d in [0.0, 0.4 * ring, 0.97 * ring, 1.02 * ring, 1.8 * ring] {
                        let me = dest(big, mid.0, mid.1, 130.0, d);
                        for (hd, range) in [(0.0, ring * 0.05), (77.0, ring * 0.5), (77.0, ring * 2.0), (300.0, ring * 20.0)] {
                            let s = at(vec![place(mid, Some(ring))], big, me, hd);
                            let (l, _) = layer(&s, me, hd, range);
                            for row in get(&l, "rg") {
                                for (x, y) in points(&row) {
                                    let (e, n) = (x * range / UNITS, y * range / UNITS);
                                    let p = dest(big, me.0, me.1, e.atan2(n).to_degrees() + hd, e.hypot(n));
                                    let got = geo::distance(big, mid.0, mid.1, p.0, p.1);
                                    assert!((got - ring).abs() < range / UNITS * 1.0 + 0.01, "body {big} at {mid:?} ring {ring} d {d} range {range}: {got}");
                                    assert!(x.hypot(y) <= UNITS * REACH + 1.0, "inside the map");
                                    seen += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(seen > 10_000, "{seen}");
    }

    #[test]
    fn the_rigs_stand_where_they_go_and_the_next_one_is_named() {
        let big = 1_200_000.0;
        let m = |x: f64, y: f64| (4.7 + (y / big).to_degrees(), 23.8 + (x / big).to_degrees() / 4.7f64.to_radians().cos());
        let mut w = place(m(0.0, 0.0), None);
        w.x.spots = Some(super::super::place::Spots { d: 80.0, pts: vec![m(0.0, 0.0), m(80.0, 0.0), m(80.0, 80.0)] });
        let s = at(vec![w], big, m(78.0, 0.0), 0.0);
        let (v, i, n, d, next) = rigs(&s, &s.here_list(), m(78.0, 0.0), 0.0, 100.0).unwrap();
        assert!(i == 1 && n == 3 && (d - 2.0).abs() < 0.1 && (next.unwrap() - 80.0).abs() < 0.1, "{i} {d} {next:?}");
        let u = super::super::map::UNITS;
        let p: Vec<(f64, f64, i64, i64)> = v.as_array().unwrap().iter().map(|r| (r[0].as_f64().unwrap() / u * 100.0, r[1].as_f64().unwrap() / u * 100.0, r[2].as_i64().unwrap(), r[3].as_i64().unwrap())).collect();
        assert!(p.len() == 3 && p[0].2 == 1 && (p[0].0 + 78.0).abs() < 0.3 && p[1].3 == 1 && (p[2].1 - 80.0).abs() < 0.3, "{p:?}");
        // a long way off nothing is said
        assert!(rigs(&s, &s.here_list(), m(50_000.0, 0.0), 0.0, 100.0).is_none());
    }
    #[test]
    fn the_ring_is_whole_when_it_fits_and_cut_when_it_does_not() {
        let mid = (4.7, 23.8);
        let s = at(vec![place(mid, Some(1_000.0))], 1e6, mid, 0.0);
        let one = |range: f64| { let (l, a) = layer(&s, mid, 0.0, range); (get(&l, "rg"), a) };
        let (r, a) = one(2_000.0);
        assert_eq!((r.len(), r[0][0].as_i64(), a), (1, Some(3), None), "closed, and the guided place's");
        assert!(r[0].as_array().unwrap().len() > 60);
        let (r, a) = one(500.0);
        assert_eq!((r.len(), a.map(f64::round)), (0, Some(1_000.0)), "inside it with its edge off the map: only the number");
        let far = dest(1e6, mid.0, mid.1, 45.0, 5_000.0);
        let s = at(vec![place(mid, Some(1_000.0))], 1e6, far, 0.0);
        assert_eq!(layer(&s, far, 0.0, 500.0), (vec![], None), "outside it: nothing to say");
        let (l, _) = layer(&s, far, 0.0, 4_500.0);
        assert_eq!(get(&l, "rg")[0][0], 2, "a part of it: open");
    }

    #[test]
    fn standing_inside_a_ring_does_not_change_the_zoom_and_its_edge_is_seen_from_half_way_out() {
        let tr = I18n::new("en");
        let mid = (4.744758, 23.822693);
        let big = 1_036_862.4375;
        for ring in [1_000.0, 2_000.0, 5_000.0, 10_000.0, 100_000.0] {
            for part in [0.0, 0.01, 0.1, 0.3, 0.5, 0.6, 0.8, 0.99, 1.01, 1.5, 3.0] {
                let me = dest(big, mid.0, mid.1, 200.0, ring * part);
                let (with, without) = (at(vec![place(mid, Some(ring))], big, me, 10.0), at(vec![place(mid, None)], big, me, 10.0));
                let (a, b) = (map::model(&tr, &with).unwrap(), map::model(&tr, &without).unwrap());
                assert_eq!(a["range"], b["range"], "ring {ring} at {part}: the map zooms as it did");
                let shown = a.get("rg").is_some();
                if part >= 0.5 { assert!(shown, "ring {ring} at {part}: range {} and no ring", a["range"]); }
                assert_eq!(!shown && part < 1.0, a["info"].as_array().is_some_and(|i| i.iter().any(|t| t.as_str().unwrap().starts_with("CIRCLE EDGE"))), "ring {ring} at {part}: {}", a["info"]);
                for k in ["pl", "tr", "gd", "labels", "you", "north", "arrive", "arrived"] { assert_eq!(a[k], b[k], "{k} is as before"); }
                assert!(b.get("rg").is_none() && b.get("sh").is_none() && b.get("eg").is_none());
            }
        }
    }

    #[test]
    fn a_shape_and_the_edge_are_cut_at_the_map_and_far_ones_are_left_out() {
        let (mid, big) = ((4.7, 23.8), 1e6);
        let sq: Vec<(f64, f64)> = [45.0, 135.0, 225.0, 315.0].iter().map(|b| dest(big, mid.0, mid.1, *b, 1_000.0)).collect();
        let mut w = place(mid, None);
        w.x.shape = Shape::make(By::Clicked, &sq, Some(big));
        let s = at(vec![w.clone()], big, mid, 0.0);
        let rows = |range: f64, me: (f64, f64)| get(&layer(&s, me, 0.0, range).0, "sh");
        let whole = rows(2_000.0, mid);
        assert_eq!((whole.len(), whole[0][0].as_i64(), points(&whole[0]).len()), (1, Some(3), 4));
        for p in points(&whole[0]) { assert!((p.0.abs() - 424.26).abs() < 1.5 && (p.1.abs() - 424.26).abs() < 1.5, "{p:?}"); }
        let cutted = rows(800.0, mid);
        assert_eq!(cutted.len(), 4, "the four sides cross the map, the corners are off it: {cutted:?}");
        assert!(cutted.iter().flat_map(points).all(|p| p.0.hypot(p.1) <= UNITS * REACH + 1.0));
        assert!(rows(600.0, mid).is_empty(), "all of it off the map");
        assert!(rows(5_000.0, dest(big, mid.0, mid.1, 10.0, 7_000.0)).is_empty(), "far away");
        // a switched-off place shows nothing
        let mut off = w;
        off.on = false;
        off.x.ring_m = Some(500.0);
        let s = at(vec![off], big, mid, 0.0);
        assert_eq!(layer(&s, mid, 0.0, 2_000.0), (vec![], None));
        // the edge: only on its own body
        let mut s = at(vec![place(mid, None)], big, mid, 0.0);
        let mut e = Edge::start(1, BODY, big, None);
        for i in 0..30 { e.follow(&Fix { body: BODY.into(), radius: big, pos: Some(dest(big, mid.0, mid.1, 90.0, 900.0 - i as f64 * 30.0)), ..Fix::default() }, false); }
        s.edge = Some(e);
        let l = get(&layer(&s, mid, 0.0, 1_000.0).0, "eg");
        assert_eq!((l.len(), l[0][0].as_i64()), (1, Some(0)));
        assert_eq!(points(&l[0]).last(), Some(&(0.0, 0.0)), "it ends at YOU");
        s.edge.as_mut().unwrap().body = "Demo B 2".into();
        assert!(get(&layer(&s, mid, 0.0, 1_000.0).0, "eg").is_empty());
    }

    #[test]
    fn a_ring_that_cannot_be_and_a_body_without_a_size_draw_nothing_wrong() {
        let mid = (4.7, 23.8);
        // longer than half way round a small moon
        let s = at(vec![place(mid, Some(1_000_000.0))], 200_000.0, mid, 0.0);
        assert_eq!(layer(&s, mid, 0.0, 1e7), (vec![], None));
        let s = at(vec![place(mid, Some(1_000.0))], 0.0, mid, 0.0);
        assert_eq!(layer(&s, mid, 0.0, 1e4), (vec![], None));
        // many places: the number of rings of one drawing has an end, and the guided one is among them
        let many: Vec<Wp> = (0..500).map(|i| place(dest(1e6, mid.0, mid.1, i as f64, 100.0 + i as f64), Some(1_000.0))).collect();
        let mut s = at(many, 1e6, mid, 0.0);
        s.guide = Some(500);
        let l = get(&layer(&s, mid, 0.0, 3_000.0).0, "rg");
        assert_eq!((l.len(), l[0][0].as_i64()), (RINGS, Some(3)));
    }
}
