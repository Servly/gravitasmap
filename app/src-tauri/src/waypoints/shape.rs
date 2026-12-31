//! WAYPOINTS: the SHAPE of an area (feedback row 10, Dec 2026). The game writes no drawing of a mining area anywhere (measured, notes/mining.md), so a
//! shape comes from the player: the edge DRIVEN in the Rhino (`Edge`: Start, drive, Stop, from the positions the game wrote in Status.json) or points
//! CLICKED on the page's map. Nothing is invented: between two positions the line is straight, a stretch without positions is counted and told, too few
//! positions are refused with words. The area is worked out here and only here (the page and the window show this number, always with "about").
use super::ball::{angle, sane, unit, Frame, V3};
use super::{geo, Fix};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most points a stored shape has (a drive of 2,000 positions is thinned to this many or fewer).
pub const MAX_PTS: usize = 240;
/// The most points read from a file or a page before thinning.
const MAX_READ: usize = 6_000;
/// A shape with less inside than this (square metres) is a line, not an area.
const MIN_AREA_M2: f64 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By { Driven, Clicked }
impl By {
    pub fn word(self) -> &'static str { match self { By::Driven => "driven", By::Clicked => "clicked" } }
    pub fn of(s: &str) -> Option<By> { match s { "driven" => Some(By::Driven), "clicked" => Some(By::Clicked), _ => None } }
}

/// A closed outline: its last point is joined to its first.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub by: By,
    pub pts: Vec<(f64, f64)>,
    /// the area worked out from the points and the body's radius, square kilometres (None: the body's size is not known, or the shape is too big for it)
    pub km2: Option<f64>,
    /// the points as the map uses them, and the smallest circle round their middle (so a shape that is far away costs nothing to leave out)
    pub v: Vec<V3>,
    pub mid: V3,
    pub reach: f64,
}

fn six(x: f64) -> f64 { (x * 1e6).round() / 1e6 } // (the game's own fineness: 2 cm on a body of 1,000 km)

impl Shape {
    /// From points as they come: impossible ones and repeats are left out, the rest is thinned. None: fewer than three are left.
    pub fn make(by: By, pts: &[(f64, f64)], radius: Option<f64>) -> Option<Shape> {
        let mut p: Vec<(f64, f64)> = Vec::new();
        for &(a, o) in pts.iter().filter(|p| geo::valid(p.0, p.1)) {
            let q = (six(a), six(o));
            if p.last() != Some(&q) { p.push(q); }
        }
        while p.len() > 1 && p.first() == p.last() { p.pop(); }
        if p.len() < 3 { return None; }
        let p = thin(&p, radius.unwrap_or(0.0), true, MAX_PTS);
        if p.len() < 3 { return None; }
        let km2 = radius.and_then(|r| area_m2(r, &p)).map(round_km2);
        Some(Shape::of(by, p, km2))
    }
    fn of(by: By, pts: Vec<(f64, f64)>, km2: Option<f64>) -> Shape {
        let v: Vec<V3> = pts.iter().map(|p| unit(p.0, p.1)).collect();
        let mid = middle(&v).map_or(v[0], |f| f.u);
        let reach = v.iter().map(|p| angle(*p, mid)).fold(0.0, f64::max);
        Shape { by, pts, km2, v, mid, reach }
    }
    /// A new shape, or why there is none: "few" (fewer than three positions), "flat" (the line has nothing inside), "big" (too big to say an area).
    pub fn closed(by: By, pts: &[(f64, f64)], radius: Option<f64>) -> Result<Shape, &'static str> {
        let s = Shape::make(by, pts, radius).ok_or(if pts.len() < 3 { "few" } else { "flat" })?;
        // (a body whose size is not known: the shape is kept, its area is not said)
        match radius.map(|r| area_m2(r, &s.pts)) { Some(None) => Err("big"), Some(Some(a)) if a < MIN_AREA_M2 => Err("flat"), _ => Ok(s) }
    }
    /// The area again, for a body whose size is known now.
    pub fn measure(&mut self, radius: f64) { self.km2 = area_m2(radius, &self.pts).map(round_km2); }

    pub fn to_json(&self) -> Value {
        let mut v = json!({"by": self.by.word(), "pts": self.pts.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>()});
        if let Some(k) = self.km2 { v["km2"] = json!(k); }
        v
    }
    /// Tolerant: points that are no points are left out, a damaged area is worked out again when the radius is known. None: no shape in it.
    pub fn from_json(v: &Value, radius: Option<f64>) -> Option<Shape> {
        let by = By::of(v.get("by").and_then(Value::as_str).unwrap_or("clicked")).unwrap_or(By::Clicked);
        let rows = v.get("pts").and_then(Value::as_array)?;
        let pts = pts_of(v.get("pts")?);
        // (a shape as it was written comes back as it was: only one that is damaged, too long or not measured is made again)
        let whole = pts.len() == rows.len() && (3..=MAX_PTS).contains(&pts.len()) && pts.iter().all(|p| geo::valid(p.0, p.1)) && pts.windows(2).all(|w| w[0] != w[1]);
        let km2 = v.get("km2").and_then(Value::as_f64).filter(|k| k.is_finite() && *k > 0.0 && *k < 1e12);
        if whole { let km2 = km2.or_else(|| radius.and_then(|r| area_m2(r, &pts)).map(round_km2)); return Some(Shape::of(by, pts, km2)); }
        Shape::make(by, &pts, radius)
    }
    /// One cell of a CSV file: "driven 4.7445 23.8221; 4.7446 23.823".
    pub fn cell(&self) -> String { format!("{} {}", self.by.word(), self.pts.iter().map(|p| format!("{} {}", p.0, p.1)).collect::<Vec<_>>().join("; ")) }
    pub fn from_cell(s: &str, radius: Option<f64>) -> Option<Shape> {
        let (w, rest) = s.trim().split_once(' ')?;
        let by = By::of(&w.to_lowercase())?;
        let pts: Vec<(f64, f64)> = rest.split(';').take(MAX_READ).filter_map(|p| { let mut n = p.split_whitespace().map(geo::num); Some((n.next()??, n.next()??)) }).collect();
        Shape::make(by, &pts, radius)
    }
}

/// Four figures are more than the data holds: "about 3.42 km2".
fn round_km2(m2: f64) -> f64 {
    let k = m2 / 1e6;
    if !(k > 0.0) { return 0.0; }
    let e = 10f64.powi(3 - k.log10().floor() as i32);
    (k * e).round() / e
}

// ------------------------------------------------------------------------------------------------ thinning

/// Fewer points for the same line (Douglas and Peucker, no recursion): a point goes when the line without it passes within `tol` metres of it, with the
/// smallest `tol` (1 m and up) that leaves `max` points or fewer. The first point always stays.
pub fn thin(pts: &[(f64, f64)], radius: f64, closed: bool, max: usize) -> Vec<(f64, f64)> {
    if pts.len() < 3 { return pts.to_vec(); }
    let v: Vec<V3> = pts.iter().map(|p| unit(p.0, p.1)).collect();
    let f = middle(&v).unwrap_or_else(|| Frame::of(v[0]));
    let big = sane(radius);
    let mut q: Vec<(f64, f64)> = v.iter().map(|p| f.flat(big, *p)).collect();
    if closed { q.push(q[0]); }
    let last = q.len() - 1;
    let mut tol: f64 = 1.0;
    loop {
        let mut keep = vec![false; q.len()];
        keep[0] = true;
        keep[last] = true;
        // (a closed line begins and ends at one point: it is cut at the point farthest from it first)
        let mut stack = Vec::new();
        if closed {
            let far = (1..last).max_by(|a, b| off2(q[*a], q[0]).total_cmp(&off2(q[*b], q[0]))).unwrap_or(1);
            keep[far] = true;
            stack.push((0, far));
            stack.push((far, last));
        } else { stack.push((0, last)); }
        while let Some((a, b)) = stack.pop() {
            if b <= a + 1 { continue; }
            let (mut at, mut best) = (0, tol * tol);
            for (i, p) in q.iter().enumerate().take(b).skip(a + 1) { let d = to_piece2(*p, q[a], q[b]); if d > best { best = d; at = i; } }
            if at > 0 { keep[at] = true; stack.push((a, at)); stack.push((at, b)); }
        }
        let out: Vec<(f64, f64)> = pts.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
        if out.len() <= max.max(3) { return out; }
        tol *= 2.0;
    }
}
fn off2(a: (f64, f64), b: (f64, f64)) -> f64 { (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) }
/// The square of the distance from a point to the straight piece a-b.
fn to_piece2(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let l = off2(a, b);
    if l <= 0.0 { return off2(p, a); }
    let t = (((p.0 - a.0) * (b.0 - a.0) + (p.1 - a.1) * (b.1 - a.1)) / l).clamp(0.0, 1.0);
    off2(p, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
}

// ------------------------------------------------------------------------------------------------ the area

/// The axes in the middle of some points (None: they lie all round the ball and have no middle).
fn middle(v: &[V3]) -> Option<Frame> {
    let mut m = [0.0; 3];
    for p in v { for i in 0..3 { m[i] += p[i]; } }
    let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
    if l < 1e-6 * v.len() as f64 { return None; }
    Some(Frame::of([m[0] / l, m[1] / l, m[2] / l]))
}

/// How much ground lies inside a closed line, square metres. The points are put on a map that keeps areas (Lambert's, round their middle) and every part
/// the line goes round at least once counts ONCE: two laps are not twice the area, and the halves of an 8 do not cancel. (One lap and then the same lap BACK is a
/// line there and back: nothing is inside, `Shape::closed` says "flat" and the player drives on or throws it away.) None: the body's size is not
/// known, or the line is longer than a quarter of the way round the ball from its middle (which side is inside could not be said).
pub fn area_m2(radius: f64, pts: &[(f64, f64)]) -> Option<f64> {
    if !(radius.is_finite() && radius > 0.0) || pts.len() < 3 { return None; }
    let v: Vec<V3> = pts.iter().map(|p| unit(p.0, p.1)).collect();
    let f = middle(&v)?;
    if v.iter().any(|p| angle(*p, f.u) > std::f64::consts::FRAC_PI_2) { return None; }
    // (a long side is a great circle, which is bent on this map: it goes in pieces of 2 degrees at most)
    let mut q: Vec<(f64, f64)> = Vec::new();
    for i in 0..v.len() { for p in pieces(v[i], v[(i + 1) % v.len()], 0.035) { q.push(f.equal_area(radius, p)); } }
    Some(wound_area(&q))
}

/// The points from `a` towards `b` along the ground, `a` first and `b` left out, no two farther apart than `most` radians.
pub fn pieces(a: V3, b: V3, most: f64) -> Vec<V3> {
    let w = angle(a, b);
    let n = ((w / most).ceil() as usize).clamp(1, 200);
    if n == 1 || w > std::f64::consts::PI - 1e-6 { return vec![a]; }
    let s = w.sin();
    (0..n).map(|i| { let t = i as f64 / n as f64; let (x, y) = (((1.0 - t) * w).sin() / s, (t * w).sin() / s); [a[0] * x + b[0] * y, a[1] * x + b[1] * y, a[2] * x + b[2] * y] }).collect()
}

/// The area a closed line goes round (each part once: to the left or to the right, once or more often, but not once round and then the same way back), on a flat map: level lines are laid through it and what lies inside is
/// added up. 1,024 of them, each in the middle of its strip (a straight-sided shape comes out right to about a hundred thousandth).
fn wound_area(q: &[(f64, f64)]) -> f64 {
    const N: usize = 1024;
    let (lo, hi) = q.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    if !(hi > lo) { return 0.0; }
    let h = (hi - lo) / N as f64;
    let mut cross: Vec<Vec<(f64, i32)>> = vec![Vec::new(); N];
    for i in 0..q.len() {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        if a.1 == b.1 { continue; }
        let (dir, low, high) = if b.1 > a.1 { (1, a, b) } else { (-1, b, a) };
        // (the level lines y = lo + (k + 1/2) h with low.y <= y < high.y)
        let k0 = ((low.1 - lo) / h - 0.5).ceil().max(0.0) as usize;
        for k in k0..N {
            let y = lo + (k as f64 + 0.5) * h;
            if y >= high.1 { break; }
            cross[k].push((low.0 + (high.0 - low.0) * (y - low.1) / (high.1 - low.1), dir));
        }
    }
    let mut sum = 0.0;
    for c in cross.iter_mut() {
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut w = 0;
        for p in c.windows(2) { w += p[0].1; if w != 0 { sum += p[1].0 - p[0].0; } }
    }
    sum * h
}

// ------------------------------------------------------------------------------------------------ the edge that is driven

/// Where the line is kept while it is driven (GRAVITAS's own data folder): closing the app in the middle does not lose the drive. Gone with Stop, Throw Away
/// or its place; what is in it and cannot be gone on with is taken away at the next start.
pub const FILE: &str = "waypoints-edge.txt";
/// A position nearer than this to the last one adds nothing (metres).
const STEP_M: f64 = 2.0;
/// A stretch longer than this without a position is counted as missing and told (the game writes every second, about 25 to 40 m apart in a drive).
const GAP_M: f64 = 200.0;
/// ... and after a while away (in the ship, no position, another body) this much is enough.
const GAP_AWAY_M: f64 = 50.0;
/// Two positions farther apart than this were not driven (a new life, a ship flown elsewhere): the line stops there and the player decides.
const JUMP_M: f64 = 2_000.0;
/// The most positions of one drive (about 12 hours at one a second and 25 m a step).
const MAX_DRIVE: usize = 40_000;
/// So many new positions are put into the file at a time (the first one at once) ...
const SAVE_EVERY: usize = 15;
/// ... and after so many more it is tried again when the file could not be written.
const SAVE_AGAIN: usize = 5;
/// A bigger file is none of ours (the longest drive has about 1 MB).
const FILE_MAX: u64 = 4_000_000;

/// How long a file that another program holds is waited for, once.
const HELD: std::time::Duration = std::time::Duration::from_millis(50);

/// Takes the drive's file away. One that must not be removed just now is emptied instead: a finished line never comes back, the empty file goes at the next start.
fn clear_away(p: &Path) {
    let _ = std::fs::remove_file(p.with_file_name(format!("{FILE}.tmp"))); // (what store::write_atomic can leave behind)
    let go = || match std::fs::remove_file(p) { Ok(()) => true, Err(e) => e.kind() == std::io::ErrorKind::NotFound || std::fs::write(p, "").is_ok() };
    if !go() { std::thread::sleep(HELD); go(); }
}

/// The edge that is being driven.
#[derive(Default)]
pub struct Edge {
    /// the place it is for
    pub id: u64,
    pub body: String,
    pub radius: f64,
    pub pts: Vec<(f64, f64)>,
    pub len: f64,
    pub gaps: u32,
    pub gap_m: f64,
    /// not adding positions until the player says so: "jump" or "restart"
    pub paused: Option<&'static str>,
    /// why nothing is added now: "pos" (the game gives no position), "body" (you are on another one), "fly" (in a ship or fighter that is not landed)
    pub away: Option<&'static str>,
    /// which of `pts` came after a stretch that counts as missing: the file says it too, so a restart tells the same gaps
    after_gap: Vec<usize>,
    /// how many of `pts` are in the file, and with how many it is written next
    saved: usize,
    next: usize,
    file: Option<PathBuf>,
    /// how long the file is when it holds this drive's head and its first `saved` positions and nothing else. None: it does not, or that is not known.
    end: Option<u64>,
    /// the line as the in-game map draws it: the first `near.1` positions thinned, the newer ones as they are
    near: RefCell<(Vec<(f64, f64)>, usize)>,
}

impl Edge {
    /// The file is made with the first position. What an older drive left there goes first: it must not be taken for this one.
    pub fn start(id: u64, body: &str, radius: f64, dir: Option<&Path>) -> Edge {
        let e = Edge { id, body: body.to_string(), radius, file: dir.map(|d| d.join(FILE)), ..Edge::default() };
        if let Some(p) = &e.file { clear_away(p); }
        e
    }
    /// The head stands in the file twice: one hurt byte in it must not cost the drive.
    fn head(&self) -> String { format!("{}\n", json!({"gravitas_edge": 1, "id": self.id, "body": self.body, "body_r_m": self.radius})).repeat(2) }
    fn of_head(l: &str) -> Option<Edge> {
        let h: Value = if l.starts_with('{') { serde_json::from_str(l).ok()? } else { return None };
        h.get("gravitas_edge")?;
        let radius = h.get("body_r_m").and_then(Value::as_f64).filter(|r| r.is_finite() && *r > 0.0)?;
        Some(Edge { id: h.get("id").and_then(Value::as_u64)?, body: h.get("body").and_then(Value::as_str)?.to_string(), radius, ..Edge::default() })
    }
    /// The positions from the `from`th on, a line each: "4.744758 23.822693", with "gap" behind it when it came after a stretch that counts as missing.
    fn lines(&self, from: usize) -> String {
        self.pts.iter().enumerate().skip(from).map(|(i, p)| format!("{} {}{}\n", p.0, p.1, if self.after_gap.binary_search(&i).is_ok() { " gap" } else { "" })).collect()
    }
    fn of_line(l: &str) -> Option<((f64, f64), bool)> {
        let mut n = l.split(' ');
        let p = (n.next()?.parse().ok()?, n.next()?.parse().ok()?);
        let gap = match n.next() { None => false, Some("gap") => true, _ => return None };
        (n.next().is_none() && geo::valid(p.0, p.1)).then_some((p, gap))
    }

    /// The drive the app was closed in (or None), waiting for the player's word. A line that was cut off or is damaged is left out. A file with nothing to go
    /// on with is taken away; one that cannot be read now (another program holds it) is left as it is for the next start.
    pub fn load(dir: &Path) -> Option<Edge> {
        let p = dir.join(FILE);
        let read = || if std::fs::metadata(&p)?.len() > FILE_MAX { Ok(Vec::new()) } else { std::fs::read(&p) };
        let b = read().or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Err(e) } else { std::thread::sleep(HELD); read() }).ok()?;
        let e = Edge::read(&b);
        if e.is_none() { clear_away(&p); }
        e.map(|e| Edge { file: Some(p), ..e })
    }
    fn read(b: &[u8]) -> Option<Edge> {
        // (what follows the last line end was cut off in the middle)
        let end = b.iter().rposition(|c| *c == b'\n')?;
        let lines: Vec<&str> = b[..end].split(|c| *c == b'\n').map(|l| std::str::from_utf8(l).unwrap_or("")).collect();
        let mut e = lines.iter().find_map(|l| Edge::of_head(l))?;
        let mut whole = end + 1 == b.len();
        for l in &lines {
            match Edge::of_line(l) { Some((p, gap)) => e.put(p, gap), None => whole &= Edge::of_head(l).is_some() }
        }
        if e.pts.is_empty() { return None; }
        e.saved = e.pts.len();
        // (only a file without a fault is added to, any other is written again whole with the next position)
        e.end = whole.then_some(b.len() as u64);
        e.paused = Some("restart");
        Some(e)
    }

    /// Adds a position to the line and counts what it means (`gap`: the file says a stretch is missing before it).
    fn put(&mut self, p: (f64, f64), gap: bool) {
        if let Some(l) = self.pts.last() {
            let d = geo::distance(self.radius, l.0, l.1, p.0, p.1);
            self.len += d;
            if gap || d > GAP_M || (self.away.is_some() && d > GAP_AWAY_M) { self.gaps += 1; self.gap_m = self.gap_m.max(d); self.after_gap.push(self.pts.len()); }
        }
        self.away = None;
        self.pts.push(p);
    }

    /// The game wrote a new Status.json: `raw` is its reading, `flying` = in a ship or fighter that is not landed. True: what is shown changed.
    pub fn follow(&mut self, raw: &Fix, flying: bool) -> bool {
        if self.paused.is_some() { return false; }
        let here = raw.body.trim().eq_ignore_ascii_case(self.body.trim());
        let (p, why) = match raw.pos { None => ((0.0, 0.0), Some("pos")), Some(p) => (p, if !here { Some("body") } else if flying { Some("fly") } else { None }) };
        if why.is_some() { let was = self.away; self.away = why; return was != why; }
        if let Some(l) = self.pts.last() {
            let d = geo::distance(self.radius, l.0, l.1, p.0, p.1);
            if !(d >= STEP_M) { return self.away.take().is_some(); }
            if d > JUMP_M { self.paused = Some("jump"); self.save(); return true; }
        }
        if self.pts.len() >= MAX_DRIVE { return false; }
        self.put(p, false);
        if self.pts.len() >= self.next { self.save(); }
        true
    }
    /// Nobody looks at the game's readings any more (Waypoints was switched off): what is driven until the next one counts as missing.
    pub fn leave(&mut self) { self.away = Some("pos"); }

    /// The new positions go to the end of the file (a few hundred bytes). A file that is not as this drive left it (not made yet, held, damaged, half of a line at
    /// its end) is written whole in one step instead: so what stands in it is always this drive's.
    pub fn save(&mut self) {
        let n = self.pts.len();
        let Some(p) = self.file.clone().filter(|_| n > 0) else { return };
        if self.end.is_some() && self.saved == n { return; }
        self.end = self.append(&p).or_else(|| { let t = self.head() + &self.lines(0); crate::store::write_atomic(&p, &t).then_some(t.len() as u64) });
        if self.end.is_some() { self.saved = n; self.next = n + SAVE_EVERY; } else { self.next = n + SAVE_AGAIN; }
    }
    fn append(&self, p: &Path) -> Option<u64> {
        let end = self.end?;
        let mut f = std::fs::OpenOptions::new().append(true).open(p).ok()?;
        if f.metadata().ok()?.len() != end { return None; }
        let t = self.lines(self.saved);
        f.write_all(t.as_bytes()).ok()?;
        Some(end + t.len() as u64)
    }
    /// The player wants to go on after a pause.
    pub fn go_on(&mut self, now_at: Option<(f64, f64)>) {
        if self.paused.take().is_some() {
            self.leave();
            // (after a jump the new place is taken as it is: the straight line to it is counted as missing)
            if let (Some(l), Some(p)) = (self.pts.last().copied(), now_at) { if geo::distance(self.radius, l.0, l.1, p.0, p.1) >= STEP_M { self.put(p, false); self.save(); } }
        }
    }
    /// The line is over: its file goes.
    pub fn forget(&mut self) { if let Some(p) = self.file.take() { clear_away(&p); } }

    /// The closed shape, or why there is none (see `Shape::closed`).
    pub fn close(&self) -> Result<Shape, &'static str> { Shape::closed(By::Driven, &self.pts, Some(self.radius)) }
    /// How far apart its two ends are now, metres (Stop joins them with a straight line).
    pub fn open_m(&self) -> f64 { match (self.pts.first(), self.pts.last()) { (Some(a), Some(b)) => geo::distance(self.radius, a.0, a.1, b.0, b.1), _ => 0.0 } }

    /// The line for a picture: old positions thinned (again after every 100 new ones), the newest as they are. A few hundred points at most.
    pub fn line(&self) -> Vec<(f64, f64)> {
        let mut near = self.near.borrow_mut();
        if self.pts.len() >= near.1 + 100 { *near = (thin(&self.pts, self.radius, false, MAX_PTS), self.pts.len()); }
        let mut v = near.0.clone();
        v.extend_from_slice(self.pts.get(near.1..).unwrap_or(&[]));
        v
    }
    /// What the page is told (wp_live "edge").
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "body": self.body, "n": self.pts.len(), "len_m": self.len.round(), "open_m": self.open_m().round(), "gaps": self.gaps, "gap_m": self.gap_m.round(), "paused": self.paused, "away": self.away})
    }
}

/// The points of a list [[latitude, longitude] ...]; what is no point is left out, a huge list is read in steps.
pub fn pts_of(v: &Value) -> Vec<(f64, f64)> {
    let Some(rows) = v.as_array() else { return Vec::new() };
    rows.iter().step_by(rows.len().div_ceil(MAX_READ).max(1)).filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?))).collect()
}
pub fn pts_json(p: &[(f64, f64)]) -> Value { Value::Array(p.iter().map(|p| json!([p.0, p.1])).collect()) }

#[cfg(test)]
mod tests {
    use super::super::ball::dest;
    use super::*;
    use std::f64::consts::PI;

    const R: f64 = 1_036_862.4375;
    const MID: (f64, f64) = (4.744758, 23.822693);

    fn at(mid: (f64, f64), big: f64, east: f64, north: f64) -> (f64, f64) { dest(big, mid.0, mid.1, east.atan2(north).to_degrees(), east.hypot(north)) }
    fn poly(mid: (f64, f64), big: f64, p: &[(f64, f64)]) -> Vec<(f64, f64)> { p.iter().map(|q| at(mid, big, q.0, q.1)).collect() }
    fn ring(mid: (f64, f64), big: f64, r: f64, n: usize, laps: f64) -> Vec<(f64, f64)> { (0..n).map(|i| dest(big, mid.0, mid.1, i as f64 * 360.0 * laps / n as f64, r)).collect() }
    fn near(a: f64, b: f64, part: f64) -> bool { (a - b).abs() <= b.abs() * part }
    fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("gv_edge_{name}_{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn fix(body: &str, p: (f64, f64)) -> Fix { Fix { body: body.into(), radius: R, pos: Some(p), ..Fix::default() } }

    #[test]
    fn the_area_of_known_shapes_is_right_everywhere_on_the_ball() {
        // a ring on a ball holds 2 PI R^2 (1 - cos(r / R)), whatever the place: the equator, both poles, the 180 degree line
        for big in [120_000.0, R, 20_000_000.0] {
            for mid in [(0.0, 0.0), MID, (90.0, 0.0), (-89.999, 120.0), (10.0, 179.999), (-45.0, -180.0)] {
                for r in [50.0, 1_000.0, 10_000.0, 100_000.0] {
                    let a = area_m2(big, &ring(mid, big, r, 360, 1.0)).unwrap();
                    let want = 2.0 * PI * big * big * (1.0 - (r / big).cos());
                    assert!(near(a, want, 0.0006), "body {big} at {mid:?} ring {r}: {a} not {want}");
                }
            }
        }
        // straight-sided shapes, on ground that is as good as flat
        let sq = poly(MID, R, &[(-500.0, -500.0), (500.0, -500.0), (500.0, 500.0), (-500.0, 500.0)]);
        assert!(near(area_m2(R, &sq).unwrap(), 1e6, 1e-4), "{:?}", area_m2(R, &sq));
        let back: Vec<_> = sq.iter().rev().copied().collect();
        assert!(near(area_m2(R, &back).unwrap(), 1e6, 1e-4), "the other way round is the same area");
        let l = poly(MID, R, &[(0.0, 0.0), (3_000.0, 0.0), (3_000.0, 1_000.0), (1_000.0, 1_000.0), (1_000.0, 2_000.0), (0.0, 2_000.0)]);
        assert!(near(area_m2(R, &l).unwrap(), 4e6, 1e-3), "an L of 4 km2: {:?}", area_m2(R, &l));
        let tri = poly(MID, R, &[(0.0, 0.0), (1_200.0, 300.0), (100.0, 900.0)]);
        assert!(near(area_m2(R, &tri).unwrap(), 525_000.0, 1e-3), "{:?}", area_m2(R, &tri));
        // an eighth of the whole ball: a triangle with three right angles
        let oct = area_m2(1000.0, &[(0.0, 0.0), (0.0, 90.0), (90.0, 0.0)]).unwrap();
        assert!(near(oct, 4.0 * PI * 1e6 / 8.0, 0.002), "{oct}");
    }

    #[test]
    fn going_round_twice_or_in_an_8_counts_every_part_once() {
        let one = PI * 1_000.0f64.powi(2);
        assert!(near(area_m2(R, &ring(MID, R, 1_000.0, 720, 2.0)).unwrap(), one, 0.001), "two laps");
        assert!(near(area_m2(R, &ring(MID, R, 1_000.0, 1500, 7.3)).unwrap(), one, 0.02), "seven laps and a bit");
        // an 8: a lap to the left, a lap to the right, turned the other way
        let mut eight: Vec<_> = (0..180).map(|i| { let a = (i as f64 * 2.0).to_radians(); at(MID, R, -500.0 + 500.0 * a.cos(), 500.0 * a.sin()) }).collect();
        eight.extend((0..180).map(|i| { let a = (180.0 - i as f64 * 2.0).to_radians(); at(MID, R, 500.0 + 500.0 * a.cos(), 500.0 * a.sin()) }));
        assert!(near(area_m2(R, &eight).unwrap(), 2.0 * PI * 500.0f64.powi(2), 0.002), "{:?}", area_m2(R, &eight));
        // a spiral outwards: what the outer turn holds
        let spiral: Vec<_> = (0..2_000).map(|i| dest(R, MID.0, MID.1, i as f64 * 1.8, 100.0 + i as f64 * 0.45)).collect();
        let a = area_m2(R, &spiral).unwrap();
        assert!(a > PI * 880.0f64.powi(2) && a < PI * 1_001.0f64.powi(2), "{a}");
    }

    #[test]
    fn no_area_is_said_when_there_is_none() {
        assert!(area_m2(0.0, &ring(MID, R, 100.0, 12, 1.0)).is_none(), "the body's size is not known");
        assert!(area_m2(f64::NAN, &ring(MID, R, 100.0, 12, 1.0)).is_none());
        assert!(area_m2(R, &[MID, (5.0, 24.0)]).is_none());
        assert!(area_m2(R, &[(0.0, 0.0), (0.0, 120.0), (0.0, -120.0)]).is_none(), "right round the ball: no inside");
        assert_eq!(Shape::closed(By::Clicked, &[MID, (4.75, 23.83)], Some(R)), Err("few"));
        assert_eq!(Shape::closed(By::Clicked, &poly(MID, R, &[(0.0, 0.0), (100.0, 0.0), (250.0, 0.0)]), Some(R)), Err("flat"));
        assert_eq!(Shape::closed(By::Clicked, &[MID, MID, MID, MID], Some(R)), Err("flat"));
        assert_eq!(Shape::closed(By::Clicked, &[(0.0, 0.0), (0.0, 120.0), (0.0, -120.0)], Some(R)), Err("big"));
        assert_eq!(Shape::closed(By::Clicked, &ring(MID, R, 500.0, 8, 1.0), None).unwrap().km2, None, "kept, but its area is not said");
    }

    #[test]
    fn a_drive_of_2000_positions_is_thinned_and_its_area_stays() {
        // an outline with bays, 2,000 positions, each a little off as the game's are
        let wob = |i: usize| ((i * 7919) % 13) as f64 * 0.2 - 1.2;
        let drive: Vec<_> = (0..2_000).map(|i| { let a = i as f64 * 0.18; dest(R, MID.0, MID.1, a, 2_000.0 + 400.0 * (a.to_radians() * 5.0).sin() + wob(i)) }).collect();
        let full = area_m2(R, &drive).unwrap();
        let t = std::time::Instant::now();
        let s = Shape::closed(By::Driven, &drive, Some(R)).unwrap();
        let took = t.elapsed();
        println!("2000 positions thinned to {} in {:.1} ms, area {full:.0} and {:?} km2, {} bytes in the file", s.pts.len(), t.elapsed().as_secs_f64() * 1e3, s.km2, s.to_json().to_string().len());
        assert!(s.pts.len() <= MAX_PTS && s.pts.len() > 40, "{}", s.pts.len());
        assert!(took.as_millis() < 1_000, "a drive's end is felt: {took:?}"); // (measured: 0.7 ms in an optimised build, 4.3 ms in a plain one)
        assert!(near(s.km2.unwrap() * 1e6, full, 0.005), "{:?} {full}", s.km2);
        // every position is within a few metres of the thinned line
        let f = Frame::at(MID.0, MID.1);
        let q: Vec<_> = s.pts.iter().map(|p| f.flat(R, unit(p.0, p.1))).collect();
        let off = drive.iter().map(|p| { let v = f.flat(R, unit(p.0, p.1)); (0..q.len()).map(|i| to_piece2(v, q[i], q[(i + 1) % q.len()])).fold(f64::MAX, f64::min).sqrt() }).fold(0.0, f64::max);
        assert!(off < 6.0, "{off} m from the line");
        // the worst line for thinning (every point matters) ends too (0.35 s in an optimised build, about 15 s in a plain one: only an endless one fails here)
        let t = std::time::Instant::now();
        let zig: Vec<_> = (0..MAX_READ).map(|i| at(MID, R, i as f64, if i % 2 == 0 { 0.0 } else { 900.0 })).collect();
        assert!(thin(&zig, R, true, MAX_PTS).len() <= MAX_PTS);
        println!("the worst line of {MAX_READ} points: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
        assert!(t.elapsed().as_secs() < 120);
    }

    #[test]
    fn a_shape_comes_back_from_the_file_and_from_a_csv_cell_as_it_was() {
        let s = Shape::closed(By::Driven, &ring(MID, R, 750.0, 400, 1.0), Some(R)).unwrap();
        assert_eq!(Shape::from_json(&s.to_json(), Some(R)).unwrap(), s);
        assert_eq!(Shape::from_json(&s.to_json(), None).unwrap(), s);
        assert_eq!(Shape::from_cell(&s.cell(), Some(R)).unwrap(), s);
        // damaged: the points that are points are used, an area that is no area is worked out again
        let v = json!({"by": 7, "pts": [[4.0, 23.0], ["x", 1], [4.0, 23.01], null, [4.01, 23.01], [400.0, 1.0], [4.01]], "km2": -5});
        let d = Shape::from_json(&v, Some(R)).unwrap();
        assert_eq!((d.by, d.pts.len()), (By::Clicked, 3));
        assert!(near(d.km2.unwrap(), 0.01633, 0.002), "{:?}", d.km2);
        for bad in [json!(null), json!([]), json!({}), json!({"pts": 5}), json!({"pts": []}), json!({"pts": [[1, 2], [3, 4]]}), json!({"by": "driven", "pts": [[1, 2], [1, 2], [1, 2]]})] { assert!(Shape::from_json(&bad, Some(R)).is_none(), "{bad}"); }
        for bad in ["", "driven", "driven ;;;", "flown 1 2; 3 4; 5 6", "driven 1 2; 3 4", "driven a b; c d; e f"] { assert!(Shape::from_cell(bad, None).is_none(), "{bad}"); }
        assert_eq!(Shape::from_cell("Driven 1 2; 1 2.1 ; 1.1 2.1 9;", None).map(|s| (s.by, s.pts.len())), Some((By::Driven, 3)));
        // a huge list is read in steps, not refused and not kept whole
        let many: Vec<Value> = ring(MID, R, 5_000.0, 50_000, 1.0).iter().map(|p| json!([p.0, p.1])).collect();
        let b = Shape::from_json(&json!({"by": "clicked", "pts": many}), Some(R)).unwrap();
        assert!(b.pts.len() <= MAX_PTS && near(b.km2.unwrap(), PI * 25.0, 0.002), "{} {:?}", b.pts.len(), b.km2);
    }

    #[test]
    fn an_edge_driven_round_an_area_becomes_its_shape() {
        let mut e = Edge::start(7, "Demo A 1", R, None);
        // once round a square of 1 km a side, a position every 25 m, the last 60 m not driven
        let side = |i: f64| { let s = i.rem_euclid(4_000.0); if s < 1_000.0 { (s, 0.0) } else if s < 2_000.0 { (1_000.0, s - 1_000.0) } else if s < 3_000.0 { (3_000.0 - s, 1_000.0) } else { (0.0, 4_000.0 - s) } };
        for i in 0..158 { let p = side(i as f64 * 25.0); assert!(e.follow(&fix("Demo A 1", at(MID, R, p.0, p.1)), false)); }
        assert_eq!((e.pts.len(), e.gaps, e.paused), (158, 0, None));
        assert!(near(e.len, 3_925.0, 0.001) && near(e.open_m(), 75.0, 0.01), "{} {}", e.len, e.open_m());
        let s = e.close().unwrap();
        assert!(near(s.km2.unwrap(), 1.0, 0.002), "{:?}", s.km2);
        assert!(s.pts.len() < 12, "straight sides need few points: {}", s.pts.len());
        assert_eq!(s.by, By::Driven);
    }

    #[test]
    fn standing_still_and_circles_and_a_line_there_and_back() {
        let mut e = Edge::start(7, "Demo A 1", R, None);
        // standing still with the game's last digit shaking adds nothing
        for i in 0..500 { let p = (MID.0 + (i % 2) as f64 * 0.00001, MID.1); let _ = e.follow(&fix("Demo A 1", p), false); }
        assert_eq!(e.pts.len(), 1);
        assert_eq!(e.close(), Err("few"));
        // circles on one spot: the circle once
        for i in 0..600 { let _ = e.follow(&fix("Demo A 1", dest(R, MID.0, MID.1, i as f64 * 17.0, 60.0)), false); }
        assert!(near(e.close().unwrap().km2.unwrap(), PI * 0.0036, 0.05), "{:?}", e.close());
        // out and back on the same line: nothing inside, and it says so
        let mut e = Edge::start(7, "Demo A 1", R, None);
        for i in (0..40).chain((0..40).rev()) { let _ = e.follow(&fix("Demo A 1", at(MID, R, i as f64 * 30.0, 0.0)), false); }
        assert_eq!(e.close(), Err("flat"));
    }

    #[test]
    fn gaps_are_counted_and_told_and_a_jump_waits_for_the_player() {
        let mut e = Edge::start(7, "Demo A 1", R, None);
        let go = |e: &mut Edge, x: f64, y: f64| e.follow(&fix("demo a 1 ", at(MID, R, x, y)), false);
        for i in 0..10 { go(&mut e, i as f64 * 30.0, 0.0); }
        // no position for a while (the game writes none), then on 300 m further
        assert!(e.follow(&Fix { body: "Demo A 1".into(), radius: R, ..Fix::default() }, false), "waiting is shown once");
        assert!(!e.follow(&Fix { body: "Demo A 1".into(), radius: R, ..Fix::default() }, false), "... and only once");
        assert_eq!(e.away, Some("pos"));
        go(&mut e, 570.0, 0.0);
        assert_eq!((e.gaps, e.gap_m.round(), e.away), (1, 300.0, None));
        // into the ship and up: its positions are not the edge
        for i in 0..20 { e.follow(&fix("Demo A 1", at(MID, R, 570.0 + i as f64 * 90.0, 500.0)), true); }
        assert_eq!(e.pts.len(), 11);
        go(&mut e, 580.0, 10.0);
        assert_eq!((e.gaps, e.pts.len()), (1, 12), "back at the same place: nothing is missing");
        // another body (its latitude and longitude mean another place)
        for i in 0..20 { e.follow(&fix("Demo B 2", at(MID, R, i as f64 * 90.0, 500.0)), false); }
        assert_eq!(e.pts.len(), 12);
        go(&mut e, 600.0, 30.0);
        assert_eq!((e.pts.len(), e.paused), (13, None));
        // 5 km away from one reading to the next (a new life in a station near by, a taxi): it stops there
        assert!(go(&mut e, 5_600.0, 30.0));
        assert_eq!((e.pts.len(), e.paused), (13, Some("jump")));
        assert!(!go(&mut e, 5_630.0, 30.0), "nothing is added until the player says so");
        e.go_on(Some(at(MID, R, 5_630.0, 30.0)));
        assert_eq!((e.pts.len(), e.paused, e.gaps, (e.gap_m / 10.0).round()), (14, None, 2, 503.0));
        assert!(go(&mut e, 5_600.0, 900.0));
        assert_eq!(e.gaps, 3, "870 m from one reading to the next is a gap");
        assert!(e.close().is_ok());
        // broken readings
        for p in [(f64::NAN, 1.0), (91.0, 0.0)] { let n = e.pts.len(); let _ = e.follow(&Fix { pos: Some(p), body: "Demo A 1".into(), radius: R, ..Fix::default() }, false); assert_eq!(e.pts.len(), n, "{p:?}"); }
    }

    #[test]
    fn closing_the_app_in_the_middle_does_not_lose_the_drive() {
        let d = tmp("restart");
        assert!(Edge::load(&d).is_none());
        let mut e = Edge::start(42, "Demo \"A\" 1", R, Some(&d));
        for i in 0..100 { let _ = e.follow(&fix("Demo \"A\" 1", at(MID, R, i as f64 * 30.0, 0.0)), false); }
        drop(e); // (the app ends: nothing is written then)
        let mut b = Edge::load(&d).unwrap();
        assert_eq!((b.id, b.body.as_str(), b.radius, b.paused), (42, "Demo \"A\" 1", R, Some("restart")));
        assert_eq!(b.pts.len(), 91, "at most {SAVE_EVERY} positions are lost");
        assert!(!b.follow(&fix("Demo \"A\" 1", at(MID, R, 3_000.0, 0.0)), false), "it waits for the player");
        b.go_on(Some(at(MID, R, 2_700.0, 200.0)));
        assert_eq!((b.pts.len(), b.gaps), (92, 1), "what is missing is told");
        for i in 0..20 { let _ = b.follow(&fix("Demo \"A\" 1", at(MID, R, 2_700.0 - i as f64 * 30.0, 230.0)), false); }
        let n = Edge::load(&d).unwrap().pts.len();
        assert!((92..=112).contains(&n), "the file goes on where it was: {n}");
        // a line cut off in the middle, and rubbish, are left out
        let p = d.join(FILE);
        let mut t = std::fs::read_to_string(&p).unwrap();
        t.push_str("nonsense\n12 x\n999 999\n4.74");
        std::fs::write(&p, &t).unwrap();
        assert_eq!(Edge::load(&d).unwrap().pts.len(), n);
        b.forget();
        assert!(!p.exists() && Edge::load(&d).is_none());
        for bad in ["", "\n", "{}\n1 2\n", "[1]\n1 2\n", "{\"gravitas_edge\":1,\"id\":1,\"body\":\"X\"}\n1 2\n", "{\"gravitas_edge\":1,\"id\":1,\"body\":\"X\",\"body_r_m\":5000.5}\n", "\u{fffd}\u{0}"] { std::fs::write(&p, bad).unwrap(); assert!(Edge::load(&d).is_none(), "{bad:?}"); }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_line_of_a_long_drive_stays_short_to_draw_and_cheap() {
        let mut e = Edge::start(1, "Demo A 1", R, None);
        let (mut most, mut worst) = (0, 0.0f64);
        for i in 0..12_000 {
            let a = i as f64 * 0.4;
            let _ = e.follow(&fix("Demo A 1", dest(R, MID.0, MID.1, a, 3_000.0 + 300.0 * (a * 0.13).sin())), false);
            let t = std::time::Instant::now();
            let l = e.line();
            worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
            most = most.max(l.len());
            if i % 997 == 0 { assert_eq!(l.first(), e.pts.first()); assert_eq!(l.last(), e.pts.last()); }
        }
        println!("a drive of {} positions: at most {most} points to draw, the slowest update {worst:.1} ms", e.pts.len());
        assert!(e.pts.len() > 11_000 && most <= MAX_PTS + 101, "{} {most}", e.pts.len());
    }
}
