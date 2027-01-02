//! WAYPOINTS: scanning a mining location in order (feedback row 31, Jan 2027). The Rhino's scanner looks `SCAN_M` round the place where it stands. A place keeps
//! where it was scanned (`scans`, place.rs writes them into waypoints.json), its ring is the big circle to be covered, and the route is worked out here again
//! after every scan: also after one that was made somewhere else. Nothing but the places and the ring goes in, so the same survey gives the same route tomorrow.
//! The scanner leaves no trace in the game's files. What counts as a scan: one press of the player's own fire button (read from the game's Bindings) in the
//! Rhino, with the HUD in analysis mode (there only the scanner works, Burak, 2 Jan 2027), no panel open, the game in front, and a survey running. `Clicks`
//! below decides it. Or the key "Scanned Here". Nothing is ever sent to the game.
use super::ball::{dest, Frame, ring_in_view, ring_points};
use super::lines::{row, View, FINE};
use super::list::Wp;
use super::{geo, place, same, State};
use serde_json::{json, Value};
use std::f64::consts::PI;
use std::time::{Duration, Instant};

/// How far the scanner sees every way, metres.
pub const SCAN_M: f64 = 2_000.0;
/// A scan this near to an older one is the same place again.
const SAME_M: f64 = 200.0;
/// Without a ring: how far from the middle a scan still belongs to the place. With one: a little over its edge.
const LOOSE_M: f64 = 20_000.0;
const OVER_M: f64 = 100.0;
/// "Scanned Here" with no survey running takes a place this near, else it saves one.
const NEAR_PLACE_M: f64 = 500.0;
pub const MOST: usize = 300;
/// A route is worked out for a ring up to this size (about 85 scans).
pub const ROUTE_M: f64 = 15_000.0;

const IN_RHINO: u64 = 1 << 26;
const ANALYSIS: u64 = 1 << 27;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scans { pub on: bool, pub route: bool, pub pts: Vec<(f64, f64)> }
impl Scans {
    /// None: nothing in it (or damaged).
    pub fn read(v: &Value) -> Option<Scans> {
        let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        let mut pts = v.get("pts").map(super::shape::pts_of).unwrap_or_default();
        pts.retain(|p| geo::valid(p.0, p.1)); pts.truncate(MOST);
        Some(Scans { on: b("on"), route: b("route"), pts }).filter(|s| *s != Scans::default())
    }
    pub fn write(&self) -> Value { json!({"on": self.on, "route": self.route, "pts": super::shape::pts_json(&self.pts)}) }
    /// One of the fields "scan_on", "scan_route", "scan_move" ("number,lat,lon"), "scans" ("" takes all of it away). None: not one of them.
    pub fn set(cur: &mut Option<Scans>, field: &str, t: &str) -> Option<Result<(), String>> {
        let yes = matches!(t, "1" | "true");
        match field {
            "scans" if t.is_empty() => *cur = None,
            "scans" => return Some(Err("scans come from the place itself".into())),
            "scan_on" => cur.get_or_insert_with(Scans::default).on = yes,
            "scan_route" => cur.get_or_insert_with(Scans::default).route = yes,
            "scan_move" => {
                let p: Vec<&str> = t.split(',').collect();
                let (Some(s), &[i, la, lo]) = (cur.as_mut(), &p[..]) else { return Some(Err("no such scan".into())) };
                let (Some(q), Some(la), Some(lo)) = (i.trim().parse::<usize>().ok().and_then(|i| s.pts.get_mut(i)), geo::num(la), geo::num(lo)) else { return Some(Err("no such scan".into())) };
                if !geo::valid(la, lo) { return Some(Err("beyond the map".into())); }
                *q = (la, lo);
            }
            _ => return None,
        }
        if cur.as_ref().is_some_and(|s| *s == Scans::default()) { *cur = None; }
        Some(Ok(()))
    }
}

/// How much of the ring is scanned (whole percent, 100 only when nothing is left) and where to scan next, in this order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan { pub pct: Option<u32>, pub next: Vec<(f64, f64)> }

/// Even layouts that cover a circle of radius `big` with the first scan in the middle: one or two rings of scans round it, as few as there can be (and one
/// more). Each is (scans, distance from the middle, turn of the first one) per ring. Looked for once per size (a few ms), a bigger circle has none.
type Rings = Vec<(usize, f64, f64)>;
fn layouts(big: f64, r: f64) -> Vec<Rings> {
    static KEPT: std::sync::Mutex<Vec<(i64, i64, Vec<Rings>)>> = std::sync::Mutex::new(Vec::new());
    if big <= r || big > r * 4.0 { return Vec::new(); }
    let key = (big.round() as i64, r.round() as i64);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.iter().find(|k| (k.0, k.1) == key) { return k.2.clone(); }
    // (what has to be seen, the edge first: a layout that fails fails there)
    let mut see = Vec::new();
    let mut d = big;
    while d > r * 0.9 { let n = (2.0 * PI * d / (r / 9.0)).ceil(); see.extend((0..n as i64).map(|i| { let a = i as f64 / n * 2.0 * PI; (d * a.cos(), d * a.sin()) })); d -= r / 9.0; }
    let whole = |l: &Rings| { let p = points(l, 0.0); see.iter().all(|s| s.0.hypot(s.1) <= r || p.iter().any(|q| (q.0 - s.0).powi(2) + (q.1 - s.1).powi(2) <= r * r)) };
    let far = |lo: f64, hi: f64| (0..).map(move |i| lo + i as f64 * r * 0.05).take_while(move |x| *x <= hi);
    let mut out: Vec<(usize, Rings)> = Vec::new();
    let mut least = usize::MAX - 1;
    for n in 3..=14 { for d in far(r * 1.2, big) { let l = vec![(n, d, 0.0)]; if n <= least + 1 && whole(&l) { least = least.min(n); out.push((n, l)); break; } } }
    for n in 8..=30usize { if n > least + 1 { break; } for a in 3..=(n / 2).min(9) { let b = n - a; 'one: for d in far(big - r * 0.75, big - r * 0.2) { for e in far(r * 0.9, d - r * 0.6) { for t in [0.0, PI / b as f64] {
        let l = vec![(a, e, 0.0), (b, d, t)]; if whole(&l) { least = least.min(n); out.push((n, l)); break 'one; }
    } } } } }
    let mut out: Vec<Rings> = { out.retain(|x| x.0 <= least + 1); out.sort_by_key(|x| x.0); out.into_iter().map(|x| x.1).collect() };
    out.truncate(10);
    if kept.len() > 20 { kept.clear(); }
    kept.push((key.0, key.1, out.clone()));
    out
}
fn points(l: &Rings, turn: f64) -> Vec<(f64, f64)> { l.iter().flat_map(|(n, d, t)| (0..*n).map(move |i| { let a = turn + t + i as f64 / *n as f64 * 2.0 * PI; (d * a.cos(), d * a.sin()) })).collect() }

/// The same gaps (`open`) closed with one scan fewer, or None.
fn squeeze(now: &[(f64, f64)], open: &[(f64, f64)], big: f64, q: f64, few: f64) -> Option<Vec<(f64, f64)>> {
    let sees = |c: (f64, f64), o: &(f64, f64)| (c.0 - o.0).powi(2) + (c.1 - o.1).powi(2) <= q * q;
    let mut by: Vec<u32> = open.iter().map(|o| now.iter().filter(|c| sees(**c, o)).count() as u32).collect();
    let mut p = now.to_vec();
    let alone = |c: (f64, f64), by: &[u32]| open.iter().zip(by).filter(|(o, n)| **n == 1 && sees(c, o)).count();
    let i = (0..p.len()).min_by_key(|i| alone(p[*i], &by))?;
    // (a big gap is not closed by moving the others: not tried)
    if alone(p[i], &by) * 3 > open.len() { return None; }
    let gone = p.swap_remove(i);
    for (o, n) in open.iter().zip(by.iter_mut()) { if sees(gone, o) { *n -= 1; } }
    let mut left = by.iter().filter(|n| **n == 0).count();
    for step in [q * 0.3, q * 0.15, q * 0.07, q * 0.035] { for _ in 0..8 {
        if left as f64 <= few { return Some(p); }
        let mut moved = false;
        for c in p.iter_mut() {
            for (o, n) in open.iter().zip(by.iter_mut()) { if sees(*c, o) { *n -= 1; } }
            let gain = |at: (f64, f64)| open.iter().zip(&by).filter(|(o, n)| **n == 0 && sees(at, o)).count();
            let (mut g, mut to) = (gain(*c), *c);
            for k in 0..8 { let a = k as f64 * PI / 4.0; let t = (c.0 + step * a.cos(), c.1 + step * a.sin()); if t.0.hypot(t.1) > big { continue; } let x = gain(t); if x > g { (g, to) = (x, t); } }
            if to != *c { *c = to; moved = true; }
            for (o, n) in open.iter().zip(by.iter_mut()) { if sees(*c, o) { *n += 1; } }
        }
        left = by.iter().filter(|n| **n == 0).count();
        if !moved { break; }
    } }
    (left as f64 <= few).then_some(p)
}

/// As far from the other scans as each can go while it still closes what only it closes: nobody is sent to scan beside a scan.
fn spread(next: &mut [(f64, f64)], open: &[(f64, f64)], done: &[(f64, f64)], big: f64, q: f64) {
    let d = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    for _ in 0..2 { for i in 0..next.len() {
        let others: Vec<(f64, f64)> = next.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, p)| *p).collect();
        let room = |p: (f64, f64)| others.iter().chain(done).map(|o| d(*o, p)).fold(q * 1.2, f64::min);
        if room(next[i]) >= q * 1.2 { continue; }
        let mine: Vec<(f64, f64)> = open.iter().filter(|o| d(**o, next[i]) <= q && !others.iter().any(|p| d(**o, *p) <= q)).copied().collect();
        for step in [q * 0.5, q * 0.25, q * 0.1, q * 0.05] { for _ in 0..6 {
            let c = next[i];
            let to = (0..12).map(|k| { let a = k as f64 * PI / 6.0; (c.0 + step * a.cos(), c.1 + step * a.sin()) }).filter(|t| t.0.hypot(t.1) <= big && mine.iter().all(|o| d(*o, *t) <= q)).max_by(|a, b| room(*a).total_cmp(&room(*b)));
            match to { Some(t) if room(t) > room(c) + 1.0 => next[i] = t, _ => break }
        } }
    } }
}

/// Where to scan on a flat circle of radius `big`, scans of radius `r` (metres, the middle is 0, 0): the one in the middle first, then always the place
/// that closes the gap that is farthest out and nearest to where we are, covering the most new ground (5 km takes 10
/// scans with the first, 7 km 19, 10 km 42). `done`: the scans that are there, `at`: where the last one was. (covered 0 to 1, the next ones)
pub fn route(big: f64, r: f64, done: &[(f64, f64)], at: (f64, f64)) -> (f64, Vec<(f64, f64)>) {
    let d2 = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    let grid = |s: f64| {
        let (mut l, rows, cols) = (Vec::new(), (big / (s * 0.866)).ceil() as i64, (big / s).ceil() as i64 + 1);
        for y in -rows..=rows { for x in -cols..=cols { let p = ((x as f64 + if y & 1 != 0 { 0.5 } else { 0.0 }) * s, y as f64 * s * 0.866); if p.0.hypot(p.1) <= big { l.push(p); } } }
        l
    };
    let step = (big / 45.0).max(r / 12.0);
    let mut pts = grid(step);
    let inner = pts.len();
    let n = (2.0 * PI * big / step).ceil() as i64;
    pts.extend((0..n).map(|i| { let a = i as f64 / n as f64 * 2.0 * PI; (big * a.cos(), big * a.sin()) }));
    let see = (if big <= r { r * 1.05 } else { r }).powi(2); // (a circle no bigger than one scan: done with one, also when it was a few metres off)
    let mut cov: Vec<bool> = pts.iter().map(|p| done.iter().any(|d| d2(*p, *d) <= see)).collect();
    let covered = cov[..inner].iter().filter(|c| **c).count() as f64 / inner.max(1) as f64;
    // (planned a little closer than they reach, so nobody has to stand on the metre)
    let q = if big <= r { r * 1.01 } else { r * 0.98 };
    let close = |c: (f64, f64), cov: &mut Vec<bool>| { let mut k = 0; for (i, p) in pts.iter().enumerate() { if !cov[i] && d2(*p, c) <= q * q { cov[i] = true; k += 1; } } k };
    let (mut first, mut from) = (Vec::new(), at);
    if done.is_empty() { from = (0.0, 0.0); first.push(from); close(from, &mut cov); }
    let cand = grid((big / 40.0).max(r / 7.0));
    // (a few ways of choosing are tried, the one with the fewest scans is taken, of those the shortest)
    let mut best: Option<(usize, f64, Vec<(f64, f64)>)> = None;
    let few = pts.len() as f64 * 0.0015;
    // the even layouts, turned so that they use what is scanned already; what is not needed any more is left out
    for l in layouts(big, q) {
        let mut turns = vec![0.0];
        for d in done.iter().rev().filter(|d| d.0.hypot(d.1) > r * 0.5).take(6) { let a = d.1.atan2(d.0); turns.extend(l.iter().map(|g| a - g.2)); }
        for t in turns {
            let mut p = points(&l, t);
            let open: Vec<(f64, f64)> = pts.iter().zip(&cov).filter(|(_, c)| !**c).map(|(p, _)| *p).collect();
            let mut by: Vec<u32> = open.iter().map(|o| p.iter().filter(|c| d2(*o, **c) <= q * q).count() as u32).collect();
            if by.iter().filter(|n| **n == 0).count() as f64 > few { continue; }
            p.sort_by_key(|c| open.iter().filter(|o| d2(**o, *c) <= q * q).count());
            let mut need = Vec::new();
            for c in p {
                let mine: Vec<usize> = (0..open.len()).filter(|i| d2(open[*i], c) <= q * q).collect();
                if mine.iter().filter(|i| by[**i] == 1).count() as f64 <= few * 0.3 { for i in mine { by[i] -= 1; } } else { need.push(c); }
            }
            let (mut out, mut here, mut way) = (first.clone(), from, 0.0);
            while let Some(i) = (0..need.len()).min_by(|a, b| d2(need[*a], here).total_cmp(&d2(need[*b], here))) { let c = need.swap_remove(i); way += d2(here, c).sqrt(); here = c; out.push(c); }
            if best.as_ref().map_or(true, |b| out.len() < b.0 || (out.len() == b.0 && way < b.1)) { best = Some((out.len(), way, out)); }
        }
    }
    let mixes = [(1.5, 1.0), (1.5, 4.0), (1.0, 4.0), (3.0, 2.0), (1.2, 3.0), (0.8, 6.0)];
    for (out_w, edge_w) in mixes.into_iter().take(if big > r * 4.0 { 2 } else { 6 }) {
        let (mut cov, mut out, mut here, mut way) = (cov.clone(), first.clone(), from, 0.0);
        let mut left = cov.iter().filter(|c| !**c).count();
        while left as f64 > few && out.len() < 150 && best.as_ref().map_or(true, |b| out.len() < b.0) {
            let Some((_, u)) = pts.iter().zip(&cov).filter(|(_, c)| !**c).map(|(p, _)| (d2(*p, here).sqrt() - out_w * p.0.hypot(p.1), *p)).min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
            let worth = |c: &(f64, f64)| pts.iter().zip(&cov).filter(|(p, k)| !**k && d2(**p, *c) <= q * q).map(|(p, _)| 1.0 + edge_w * ((p.0 * p.0 + p.1 * p.1) / (big * big)).powi(2)).sum::<f64>();
            let Some((_, c)) = cand.iter().filter(|c| d2(**c, u) <= q * q).map(|c| (worth(c), *c)).max_by(|a, b| a.0.total_cmp(&b.0)) else { break };
            out.push(c); way += d2(here, c).sqrt(); here = c; left -= close(c, &mut cov);
        }
        let whole = left as f64 <= few || out.len() >= 150;
        if whole && best.as_ref().map_or(true, |b| (out.len(), way) < (b.0, b.1)) { best = Some((out.len(), way, out)); }
    }
    let out = best.map(|b| b.2).unwrap_or(first);
    // one scan fewer? The one that adds the least goes, the others move a little to close its gap. Again, until that fails
    // (without it a scan beside the last one can be asked for, only for a sliver that is left between two circles)
    let keep = if done.is_empty() { 1 } else { 0 };
    let open: Vec<(f64, f64)> = pts.iter().zip(&cov).filter(|(_, c)| !**c).map(|(p, _)| *p).collect();
    let mut next = out[keep.min(out.len())..].to_vec();
    let mut less = false;
    while next.len() > 1 && next.len() <= 40 {
        let Some(t) = squeeze(&next, &open, big, q, few) else { break };
        next = t; less = true;
    }
    let was = next.clone();
    if next.len() <= 40 { spread(&mut next, &open, done, big, q); }
    let out = if !less && next == was { out } else {
        let (mut o, mut here) = (out[..keep].to_vec(), from);
        while let Some(i) = (0..next.len()).min_by(|a, b| d2(next[*a], here).total_cmp(&d2(next[*b], here))) { here = next.swap_remove(i); o.push(here); }
        o
    };
    (if out.is_empty() { 1.0 } else { covered.min(0.99) }, out)
}

/// The same for a place on a body of this size.
pub fn plan(mid: (f64, f64), ring: Option<f64>, scans: &Scans, radius: f64) -> Plan {
    let Some(big) = ring.filter(|r| *r <= ROUTE_M) else { return Plan::default() };
    let f = Frame::at(mid.0, mid.1);
    let flat = |p: &(f64, f64)| f.flat(super::ball::sane(radius), super::ball::unit(p.0, p.1));
    let done: Vec<(f64, f64)> = scans.pts.iter().map(flat).collect();
    let (c, next) = route(big, SCAN_M, &done, done.last().copied().unwrap_or((0.0, 0.0)));
    let six = |x: f64| (x * 1e6).round() / 1e6;
    Plan { pct: Some((c * 100.0).floor() as u32), next: next.iter().map(|p| { let q = dest(radius, mid.0, mid.1, p.0.atan2(p.1).to_degrees(), p.0.hypot(p.1)); (six(q.0), six(q.1)) }).collect() }
}

/// What came of a scan. (the words of the map: lang_db wp.scan.*)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said { Added(usize), Again, Outside, Back(usize), Nothing }

/// What the live part keeps: the route of the last look (worked out again only when something of it changed) and the last answer, shown for a moment.
#[derive(Default)]
pub struct Live { cache: std::cell::RefCell<Option<(Key, Plan)>>, said: Option<(Said, Instant)>, pub clicks: Clicks }
type Key = ((f64, f64), Option<f64>, Vec<(f64, f64)>, f64);
/// The words of an answer stay this long on the map.
const SAY: Duration = Duration::from_secs(5);

impl State {
    /// The place whose survey is running on the body the player is at.
    pub fn scan_place(&self) -> Option<&Wp> {
        if self.raw.pos.is_none() { return None; }
        self.list.items.iter().find(|w| w.x.scans.as_ref().is_some_and(|s| s.on) && w.pos().is_some() && same(&w.body, &self.raw.body))
    }
    /// The route and the percentage of a place.
    pub fn scan_plan(&self, w: &Wp) -> Plan {
        let (Some(mid), Some(s), Some(r)) = (w.pos(), w.x.scans.as_ref(), w.x.body_r_m.or_else(|| place::body_radius(self.raw.radius).filter(|_| same(&w.body, &self.raw.body)))) else { return Plan::default() };
        let key = (mid, w.x.ring_m, s.pts.clone(), r);
        let mut c = self.scan.cache.borrow_mut();
        if let Some((k, p)) = c.as_ref() { if *k == key { return p.clone(); } }
        let p = plan(mid, w.x.ring_m, s, r);
        *c = Some((key, p.clone()));
        p
    }
    /// One survey at a time: this one.
    pub fn scan_only(&mut self, id: u64) { for w in self.list.items.iter_mut().filter(|w| w.id != id) { if let Some(s) = &mut w.x.scans { s.on = false; } } }
    /// A scan where the game says we are. Nothing outside the big circle, nothing twice.
    fn scan_add(&mut self, id: u64, now: Instant) -> Said {
        let (Some(pos), radius) = (self.raw.pos, self.raw.radius) else { return Said::Nothing };
        let Some(w) = self.list.find_mut(id) else { return Said::Nothing };
        let (Some(mid), true) = (w.pos(), same(&w.body, &self.raw.body)) else { return Said::Nothing };
        let far = |p: (f64, f64)| geo::distance(radius, pos.0, pos.1, p.0, p.1);
        let s = w.x.scans.get_or_insert_with(Scans::default);
        let said = if far(mid) > w.x.ring_m.map_or(LOOSE_M, |r| r + OVER_M) { Said::Outside }
            else if s.pts.iter().any(|p| far(*p) < SAME_M) || s.pts.len() >= MOST { Said::Again }
            else { s.pts.push(pos); Said::Added(s.pts.len()) };
        if let Said::Added(_) = said { if let Some(r) = place::body_radius(radius) { w.x.know(r); } self.changed(); }
        self.scan.said = Some((said, now));
        super::bump();
        said
    }
    /// The key and the button "Scanned Here". No survey runs: the nearest place starts one, and with none near the place is saved first.
    pub fn scan_here(&mut self, id: Option<u64>, now: Instant) -> Result<Said, String> {
        let pos = self.raw.pos.ok_or("no position")?;
        let id = match id.or_else(|| self.scan_place().map(|w| w.id)) {
            Some(i) => i,
            None => {
                let (body, r) = (self.raw.body.clone(), self.raw.radius);
                let near = self.list.items.iter().filter(|w| same(&w.body, &body)).filter_map(|w| w.pos().map(|p| (geo::distance(r, pos.0, pos.1, p.0, p.1), w.id))).filter(|x| x.0 <= NEAR_PLACE_M).min_by(|a, b| a.0.total_cmp(&b.0));
                match near { Some((_, i)) => i, None => self.save_here()?.id }
            }
        };
        let s = self.list.find_mut(id).ok_or("no such place")?.x.scans.get_or_insert_with(Scans::default);
        if !s.on { s.on = true; self.scan_only(id); self.changed(); }
        Ok(self.scan_add(id, now))
    }
    /// "Take Back Last Scan": of this place, or of the survey that is running.
    pub fn scan_back(&mut self, id: Option<u64>, now: Instant) -> Said {
        let Some(id) = id.or_else(|| self.scan_place().map(|w| w.id)) else { return Said::Nothing };
        let said = match self.list.find_mut(id).and_then(|w| w.x.scans.as_mut()) { Some(s) if !s.pts.is_empty() => { s.pts.pop(); Said::Back(s.pts.len() + 1) } _ => Said::Nothing };
        if said != Said::Nothing { self.changed(); self.scan.said = Some((said, now)); }
        said
    }
    /// The fire button as it is now (live.rs, only while `scan_watched`). True: a scan was added.
    pub fn scan_button(&mut self, down: bool, ready: bool, now: Instant) -> bool {
        let mode = self.raw.flags & (IN_RHINO | ANALYSIS) == IN_RHINO | ANALYSIS;
        if !self.scan.clicks.look(down, ready && mode, mode, now) { return false; }
        let Some(id) = self.scan_place().map(|w| w.id) else { return false };
        matches!(self.scan_add(id, now), Said::Added(_))
    }
    /// Is there any reason to look at the button: a survey runs here and we sit in the Rhino.
    pub fn scan_watched(&self) -> bool { self.raw.flags & IN_RHINO != 0 && self.scan_place().is_some() }
    pub fn scan_said(&self, now: Instant) -> Option<Said> { self.scan.said.filter(|(_, t)| now.saturating_duration_since(*t) < SAY).map(|x| x.0) }
}

/// One press is a scan. A button that is held, or three presses one after the other, is somebody shooting: nothing of it counts.
#[derive(Default)]
pub struct Clicks { down: Option<Instant>, off: bool, n: u32, held: bool, last: Option<Instant> }
const HELD: Duration = Duration::from_millis(1500);
const QUIET: Duration = Duration::from_millis(900);
impl Clicks {
    /// `ok`: a press counts now, `mode`: still in the Rhino and in analysis mode. True once, a moment after a press that was a scan.
    pub fn look(&mut self, down: bool, ok: bool, mode: bool, now: Instant) -> bool {
        let gone = |t: Instant| now.saturating_duration_since(t);
        match (down, self.down) {
            (true, None) if self.off => {}
            (true, None) => if ok { self.down = Some(now); self.n += 1; } else { self.off = true; }, // (pressed in a menu, or in combat mode: until it is let go)
            (true, Some(t)) => if gone(t) >= HELD { self.held = true; },
            (false, Some(_)) => { self.down = None; self.last = Some(now); }
            (false, None) => self.off = false,
        }
        if self.down.is_some() || !self.last.is_some_and(|t| gone(t) >= QUIET) { return false; }
        // (the mode is looked at once more: Status.json may have said a moment late that the weapons are out)
        let scan = self.n <= 2 && !self.held && mode;
        *self = Clicks { off: self.off, ..Clicks::default() };
        scan
    }
}

/// What the in-game map draws of a survey: "sg" the scanned circles, "sr" the ones still to do (only with a route), "sn" the next one, all as lines.rs writes
/// them, "st" the numbered places of the route [x, y, number, 1 = the next one], and the words under the map. And how far the next place is.
pub fn layer(s: &State, tr: &crate::i18n::I18n, from: (f64, f64), rot: f64, range: f64, now: Instant) -> Option<(Vec<(&'static str, Value)>, Vec<String>)> {
    let w = s.scan_place()?;
    let sc = w.x.scans.as_ref()?;
    let radius = place::body_radius(s.fix.radius)?;
    let view = View::new(from, s.fix.radius, rot, range);
    let p = s.scan_plan(w);
    let far = |p: (f64, f64)| geo::distance(radius, from.0, from.1, p.0, p.1);
    let ring = |at: (f64, f64), g: bool| -> Option<Value> {
        let half = ring_in_view(view.big, far(at), SCAN_M, view.reach)?;
        let q: Vec<(f64, f64)> = ring_points(view.big, at, SCAN_M, view.me, half, view.range * FINE).into_iter().map(|p| view.at(p)).collect();
        row(&q, half >= PI, g)
    };
    let some = |l: &[(f64, f64)]| -> Vec<Value> { let mut l = l.to_vec(); l.sort_by(|a, b| far(*a).total_cmp(&far(*b))); l.into_iter().take(40).filter_map(|p| ring(p, false)).collect() };
    let mut out = vec![("sg", some(&sc.pts))];
    let mut words = Vec::new();
    let t = |k: &str, v: &[(&str, String)]| crate::dbcard::tx(tr, k, v);
    if let Some(x) = s.scan_said(now) {
        match x {
            Said::Added(n) => words.push(t("wp.scan.added", &[("n", n.to_string())])),
            Said::Back(n) => words.push(t("wp.scan.back", &[("n", n.to_string())])),
            Said::Again => words.push(t("wp.scan.again", &[])),
            Said::Outside => words.push(t("wp.scan.out", &[])),
            Said::Nothing => {}
        }
    }
    if let Some(c) = p.pct { words.push(if p.next.is_empty() { t("wp.scan.all", &[]) } else { t("wp.scan.pct", &[("p", c.to_string())]) }); }
    if sc.route && !p.next.is_empty() {
        out.push(("sr", some(&p.next[1..])));
        out.push(("sn", ring(p.next[0], true).into_iter().collect()));
        let done = sc.pts.len();
        let st = p.next.iter().enumerate().filter_map(|(i, q)| {
            let (x, y) = view.at(super::ball::unit(q.0, q.1));
            let u = (x.round() as i64, y.round() as i64);
            let h = if far(*q) <= range { u } else if i == 0 { super::map::held(u) } else { return None };
            Some(json!([h.0, h.1, done + i + 1, (i == 0) as i64]))
        }).collect();
        out.push(("st", Value::Array(st).as_array().cloned().unwrap_or_default()));
        words.push(t("wp.scan.next", &[("n", format!("{}/{}", done + 1, done + p.next.len())), ("d", super::card::dist_text(far(p.next[0])))]));
    }
    out.retain(|x| !x.1.is_empty());
    Some((out.into_iter().map(|(k, v)| (k, Value::Array(v))).collect(), words))
}
/// How far the next place of the route is (the map's own zoom takes it in).
pub fn next_dist(s: &State, from: (f64, f64)) -> Option<f64> {
    let w = s.scan_place().filter(|w| w.x.scans.as_ref().is_some_and(|x| x.route))?;
    s.scan_plan(w).next.first().map(|p| geo::distance(s.fix.radius, from.0, from.1, p.0, p.1))
}

#[cfg(test)]
mod tests {
    use super::super::{list::List, HAS_LAT_LONG};
    use super::*;
    const BODY: &str = "Demo A 1";
    const BIG: f64 = 1_200_000.0;
    const MID: (f64, f64) = (4.7, 23.8);
    fn at(brg: f64, m: f64) -> (f64, f64) { dest(BIG, MID.0, MID.1, brg, m) }
    fn go(s: &mut State, p: (f64, f64), flags: u64) { s.feed(&json!({"BodyName": BODY, "PlanetRadius": BIG, "Latitude": p.0, "Longitude": p.1, "Heading": 0, "Altitude": 0}), HAS_LAT_LONG | flags); }
    fn state(ring: Option<f64>) -> State {
        let mut l = List::new();
        let mut w = Wp::blank(0); (w.body, w.lat, w.lon) = (BODY.into(), Some(MID.0), Some(MID.1)); w.x.ring_m = ring; l.add(w);
        let mut s = State::new(None, l); s.smooth = false; go(&mut s, MID, IN_RHINO | ANALYSIS); s
    }
    fn gap(big: f64, pts: &[(f64, f64)]) -> f64 {
        // the part of the circle that no scan sees, counted on another grid than the planner's
        let (mut all, mut no) = (0, 0);
        for i in -60i32..=60 { for j in -60i32..=60 { let p = (i as f64 / 60.0 * big, j as f64 / 60.0 * big); if p.0.hypot(p.1) > big { continue; } all += 1; if !pts.iter().any(|q| (q.0 - p.0).hypot(q.1 - p.1) <= SCAN_M) { no += 1; } } }
        no as f64 / all as f64
    }

    #[test]
    fn a_route_leaves_nothing_out_and_is_short_and_quick() {
        for (big, most) in [(500.0, 1), (2_000.0, 1), (3_000.0, 7), (5_000.0, 11), (7_000.0, 20), (10_000.0, 48), (15_000.0, 105)] {
            let t = Instant::now();
            let (c, next) = route(big, SCAN_M, &[], (0.0, 0.0));
            println!("{big} m: {} scans, {:?}", next.len(), t.elapsed());
            assert!(next[0] == (0.0, 0.0) && c == 0.0 && next.len() <= most, "{big}: {}", next.len());
            assert!(next.iter().all(|p| p.0.hypot(p.1) <= big), "nobody is sent outside");
            assert!(gap(big, &next) < 0.005, "{big}: {}", gap(big, &next));
            assert!(t.elapsed() < Duration::from_millis(1500));
        }
    }

    #[test]
    fn nobody_is_sent_beside_a_scan_that_is_there() {
        for (big, n, far) in [(5_000.0, 24, 3_500.0), (7_000.0, 8, 5_500.0)] { let mut worst = 0; for i in 1..n {
            let a = (i as f64 * 360.0 / n as f64).to_radians();
            let done = [(0.0, 0.0), (far, 0.0), (far * a.cos(), far * a.sin())];
            let (_, next) = route(big, SCAN_M, &done, done[2]);
            let d = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).hypot(p.1 - q.1);
            let near = next.iter().map(|p| done.iter().map(|q| d(*p, *q)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min);
            worst = worst.max(next.len() + 3);
            println!("{big} turned {:.0}: {} more, nearest to a scan {near:.0} m", a.to_degrees(), next.len());
            let all: Vec<(f64, f64)> = done.iter().chain(&next).copied().collect(); assert!(gap(big, &all) < 0.006, "{}", gap(big, &all));
            assert!(near > 700.0, "{near}");
        } assert!(worst <= if big < 6_000.0 { 13 } else { 23 }, "{worst}"); }
    }

    #[test]
    fn a_stray_scan_changes_the_route_and_the_end_is_the_end() {
        // (not a single one where it was asked for: 700 m beside it every time)
        let (mut done, mut n) = (vec![(0.0, 0.0)], 0);
        loop {
            let (c, next) = route(5_000.0, SCAN_M, &done, *done.last().unwrap());
            if next.is_empty() { assert_eq!(c, 1.0); break; }
            assert!(c < 1.0);
            n += 1; assert!(n < 40, "it comes to an end");
            let (p, a) = (next[0], n as f64 * 2.4);
            let q = (p.0 + 700.0 * a.cos(), p.1 + 700.0 * a.sin());
            done.push(if q.0.hypot(q.1) > 5_000.0 { p } else { q });
        }
        assert!(gap(5_000.0, &done) < 0.01);
        println!("strayed: {} scans", done.len());
    }

    #[test]
    fn the_survey_goes_from_the_key_to_the_last_circle() {
        let t = Instant::now();
        let mut s = state(Some(5_000.0));
        assert!(s.scan_place().is_none() && !s.scan_watched());
        assert_eq!(s.scan_here(None, t).unwrap(), Said::Added(1), "the place we stand at starts it");
        assert_eq!((s.list.items.len(), s.scan_watched()), (1, true));
        assert_eq!(s.scan_here(None, t).unwrap(), Said::Again);
        let w = s.scan_place().unwrap(); let p = s.scan_plan(w);
        assert!(matches!(p.pct, Some(12..=17)) && (8..=12).contains(&p.next.len()), "{p:?}");
        go(&mut s, at(90.0, 5_300.0), IN_RHINO | ANALYSIS);
        assert_eq!(s.scan_here(None, t).unwrap(), Said::Outside); assert_eq!(s.scan_place().unwrap().x.scans.as_ref().unwrap().pts.len(), 1);
        for i in 0..60 {
            let Some(q) = s.scan_plan(s.scan_place().unwrap()).next.first().copied() else { assert!(i > 7); break };
            go(&mut s, q, IN_RHINO | ANALYSIS); assert!(matches!(s.scan_here(None, t).unwrap(), Said::Added(_)));
        }
        assert_eq!(s.scan_plan(s.scan_place().unwrap()).pct, Some(100));
        let n = s.scan_place().unwrap().x.scans.as_ref().unwrap().pts.len();
        assert_eq!(s.scan_back(None, t), Said::Back(n)); assert!(s.scan_plan(s.scan_place().unwrap()).pct.unwrap() < 100);
        // it is written with the place and comes back
        let l = List::from_json(&s.list.to_json()); assert_eq!(l.items[0].x.scans, s.list.items[0].x.scans); assert_eq!(l.items[0].x.scans.as_ref().unwrap().pts.len(), n - 1);
        // far from every place: a new one, and only that survey runs
        go(&mut s, at(10.0, 50_000.0), IN_RHINO | ANALYSIS);
        s.list.set_field(1, "scan_on", "").unwrap();
        assert_eq!(s.scan_here(None, t).unwrap(), Said::Added(1)); assert_eq!((s.list.items.len(), s.scan_place().unwrap().id != 1), (2, true));
        assert_eq!(s.scan_here(Some(1), t).unwrap(), Said::Outside); assert_eq!(s.scan_place().unwrap().id, 1, "one survey at a time");
    }

    #[test]
    fn a_click_is_a_scan_and_shooting_is_not() {
        let t0 = Instant::now();
        // (times of down and up in milliseconds, and what flags are on: every 15 ms, as live.rs looks)
        let run = |s: &mut State, press: &[(u64, u64)], ready: bool, until: u64| { let mut n = 0; for ms in (0..until).step_by(15) { let d = press.iter().any(|p| ms >= p.0 && ms < p.1); n += s.scan_button(d, ready, t0 + Duration::from_millis(ms)) as u32; } n };
        let new = |flags: u64| { let mut s = state(Some(5_000.0)); s.list.set_field(1, "scan_on", "1").unwrap(); go(&mut s, MID, flags); s };
        assert_eq!(run(&mut new(IN_RHINO | ANALYSIS), &[(300, 400)], true, 3000), 1);
        assert_eq!(run(&mut new(IN_RHINO | ANALYSIS), &[(300, 400), (600, 680)], true, 3000), 1, "a double click is one");
        assert_eq!(run(&mut new(IN_RHINO | ANALYSIS), &[(300, 400), (600, 680), (900, 980)], true, 4000), 0, "shooting");
        assert_eq!(run(&mut new(IN_RHINO | ANALYSIS), &[(300, 2600)], true, 5000), 0, "held");
        assert_eq!(run(&mut new(IN_RHINO), &[(300, 400)], true, 3000), 0, "combat mode");
        assert_eq!(run(&mut new(ANALYSIS), &[(300, 400)], true, 3000), 0, "not in the Rhino");
        assert_eq!(run(&mut new(IN_RHINO | ANALYSIS), &[(300, 400)], false, 3000), 0, "a panel is open or the game is not in front");
        let mut s = new(IN_RHINO | ANALYSIS); assert_eq!(run(&mut s, &[(300, 400), (2000, 2100)], true, 5000), 1, "the same spot again adds nothing");
        // the weapons were out already, the file said it a moment later
        let mut s = new(IN_RHINO | ANALYSIS); let mut n = 0;
        for ms in (0..3000u64).step_by(15) { if ms == 600 { go(&mut s, MID, IN_RHINO); } n += s.scan_button((300..400).contains(&ms), true, t0 + Duration::from_millis(ms)) as u32; }
        assert_eq!(n, 0);
        // no survey: nothing, whatever is pressed
        let mut s = state(Some(5_000.0)); assert!(!s.scan_watched()); assert_eq!(run(&mut s, &[(300, 400)], true, 3000), 0); assert!(s.list.items[0].x.scans.is_none());
    }

    #[test]
    fn a_scan_and_a_circle_are_moved_and_damage_is_left_out() {
        let mut s = state(Some(5_000.0)); let t = Instant::now(); s.scan_here(None, t).unwrap();
        let mut set = |f: &str, v: &str| s.list.set_field(1, f, v);
        set("scan_move", "0,4.71,23.81").unwrap(); set("pos", "4.72,23.82").unwrap();
        for bad in [("scan_move", "1,4.7,23.8"), ("scan_move", "0,x,1"), ("scan_move", "0,99,1"), ("pos", "4.7"), ("pos", "91,0"), ("pos", ",")] { assert!(set(bad.0, bad.1).is_err(), "{bad:?}"); }
        assert_eq!(s.list.items[0].pos(), Some((4.72, 23.82))); assert_eq!(s.list.items[0].x.scans.as_ref().unwrap().pts, [(4.71, 23.81)]);
        s.list.set_field(1, "scans", "").unwrap(); assert!(s.list.items[0].x.scans.is_none());
        assert_eq!(Scans::read(&json!({"on": true, "pts": [[1, 2], ["x"], [999, 0], null]})).unwrap().pts, [(1.0, 2.0)]);
        for v in [json!(null), json!([]), json!({"pts": 5})] { assert!(Scans::read(&v).is_none(), "{v}"); }
    }

    #[test]
    fn the_map_shows_green_red_and_the_next_one() {
        let mut s = state(Some(5_000.0)); let t = Instant::now(); let tr = crate::i18n::I18n::new("en");
        assert!(layer(&s, &tr, MID, 0.0, 10_000.0, t).is_none());
        s.scan_here(None, t).unwrap();
        let (r, w) = layer(&s, &tr, MID, 0.0, 10_000.0, t).unwrap();
        assert_eq!((r.len(), r[0].0), (1, "sg")); assert!(w[0] == "SCAN 1 SAVED" && w[1].ends_with("% SCANNED"), "{w:?}");
        s.list.set_field(1, "scan_route", "1").unwrap();
        let (r, w) = layer(&s, &tr, MID, 0.0, 10_000.0, t + Duration::from_secs(6)).unwrap();
        assert_eq!(r.iter().map(|x| x.0).collect::<Vec<_>>(), ["sg", "sr", "sn", "st"]); assert!(w.len() == 2 && w[1].starts_with("NEXT SCAN 2/"), "{w:?}");
        let st = r[3].1.as_array().unwrap(); assert_eq!((st[0][2].as_i64(), st[0][3].as_i64(), st[1][3].as_i64()), (Some(2), Some(1), Some(0)));
        // zoomed in: only the next one is left, waiting at the ring
        let (r, _) = layer(&s, &tr, MID, 0.0, 500.0, t + Duration::from_secs(6)).unwrap();
        let st = r.iter().find(|x| x.0 == "st").unwrap().1.as_array().unwrap(); assert_eq!(st.len(), 1); assert!(st[0][0].as_f64().unwrap().hypot(st[0][1].as_f64().unwrap()) <= super::super::map::UNITS);
        // everybody's words fit the window
        for code in ["en", "de", "fr", "es", "ru", "pt-br"] { let tr = crate::i18n::I18n::new(code); let (_, w) = layer(&s, &tr, MID, 0.0, 10_000.0, t).unwrap(); for x in w { let l = crate::hud::font::measure(&x, 12.0, true, false); assert!(l < 320.0 && !x.contains("wp.scan"), "{code} {x} {l}"); } }
    }
}
