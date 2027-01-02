//! WAYPOINTS' own drawing: the list (kind "wplist") and the compass (kind "wpcompass"). Made of the same pieces as every other window (lines,
//! polygons, texts), so placing, perspective, colour, size and opacity work as they do for the others. The models come from waypoints/card.rs.
use super::pieces::{colours, mix, Canvas, Shape};
use crate::pyval::round;
use serde_json::Value;

fn text_of(m: &Value, k: &str) -> String { m.get(k).and_then(Value::as_str).unwrap_or("").to_string() }
fn num_of(m: &Value, k: &str) -> f64 { m.get(k).and_then(Value::as_f64).unwrap_or(0.0) }

/// Points given as (right, down) from a centre, turned `deg` clockwise (0 = up on the screen) and scaled by k, as a flat list for a polygon.
fn turned(pts: &[(f64, f64)], deg: f64, cx: f64, cy: f64, k: f64) -> Vec<f64> {
    let (s, c) = deg.to_radians().sin_cos();
    pts.iter().flat_map(|(px, py)| { let (px, py) = (px * k, py * k); [cx + px * c - py * s, cy + px * s + py * c] }).collect()
}

/// A point on a circle round (cx, cy): `deg` clockwise from up.
fn on_circle(cx: f64, cy: f64, r: f64, deg: f64) -> (f64, f64) { let a = deg.to_radians(); (cx + r * a.sin(), cy - r * a.cos()) }

const ARROW: [(f64, f64); 7] = [(0.0, -80.0), (15.0, -47.0), (5.0, -52.0), (5.0, -27.0), (-5.0, -27.0), (-5.0, -52.0), (-15.0, -47.0)];
const GREEN: &str = "#3ddc84";
/// A place of a survey that is not scanned yet.
const TODO_COL: &str = "#ff5d5d";
const RED: &str = "#ff4d5e";
const AMBER: &str = "#ffb000";

/// The descent angle's colour: flat plain, an easy way down green, steep amber, too steep red.
fn dive_tone<'a>(down: f64, plain: &'a str) -> &'a str {
    if down < 5.0 { plain } else if down <= 45.0 { GREEN } else if down <= 60.0 { AMBER } else { RED }
}

/// The compass: a ring that turns with the heading, the arrow that points at the place (relative to where the nose points), a wedge the width
/// of the game's coarse step, the distance in the middle, the bearing, the turn and the height, the note, and the step the game takes.
pub fn g_wpcompass(cv: &mut Canvas, m: &Value, x: f64, y: f64, s: f64, col: &str) {
    let c = colours(col);
    let first = cv.items.len();
    cv.push(Shape::Line { pts: vec![x, y, x, y], fill: String::new(), width: 1.0 }, false);
    let w = round(300.0 * s) as f64;
    let badge = m.get("badge").and_then(Value::as_array).filter(|b| b.len() == 2 && !b[0].as_str().unwrap_or("").is_empty()).map(|b| (b[0].as_str().unwrap_or("").to_string(), b[1].as_str().unwrap_or("").to_string()));
    let mut cy = cv.g_head(x, y, w, s, &text_of(m, "title"), &c, badge.as_ref().map(|b| (b.0.as_str(), b.1.as_str())));
    cy += 12.0 * s;
    let (turn, heading, wedge) = (num_of(m, "turn"), num_of(m, "heading"), num_of(m, "wedge"));
    let arrived = m.get("arrived").and_then(Value::as_bool).unwrap_or(false);
    let green = badge.as_ref().is_some_and(|b| b.1 == "green");
    let ink: &str = if arrived || green { GREEN } else if turn.abs() > 120.0 { RED } else { &c.txt };
    let r = 82.0 * s;
    let (cx, cc) = (x + w / 2.0, cy + r + 14.0 * s);
    // the ring and its ticks (they turn with the heading: north is where the game's north is)
    let ring: Vec<f64> = (0..72).flat_map(|i| { let p = on_circle(cx, cc, r, i as f64 * 5.0); [p.0, p.1] }).collect();
    cv.poly(ring.clone(), "", &c.dim, 1.2 * s, false);
    for deg in (0..360).step_by(10) {
        let a = deg as f64 - heading;
        let (len, colr) = if deg == 0 { (13.0, c.hi.as_str()) } else if deg % 30 == 0 { (9.0, c.txt.as_str()) } else { (5.0, c.dim.as_str()) };
        let (p1, p2) = (on_circle(cx, cc, r, a), on_circle(cx, cc, r - len * s, a));
        cv.g_line(p1.0, p1.1, p2.0, p2.1, colr, if deg == 0 { 2.0 * s } else { 1.0 });
    }
    for (deg, letter) in [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")] {
        let p = on_circle(cx, cc, r - 24.0 * s, deg - heading);
        cv.g_text(p.0, p.1, letter, 11.0 * s, if deg == 0.0 { &c.hi } else { &c.dim }, &c.glow, true, "center", 0.0, false);
    }
    if arrived {
        cv.poly(ring, "", GREEN, 2.5 * s, false);
    } else {
        // the wedge: where the place can be, given the game's step (none before a step was seen)
        let half = wedge.clamp(0.0, 89.0);
        if half > 0.0 {
            let n = ((half * 2.0 / 4.0).ceil() as usize).max(2);
            let arc = |rad: f64, rev: bool| -> Vec<f64> { (0..=n).map(|i| if rev { n - i } else { i }).flat_map(|i| { let p = on_circle(cx, cc, rad, turn - half + 2.0 * half * i as f64 / n as f64); [p.0, p.1] }).collect() };
            let mut pts = arc(r - 8.0 * s, false);
            pts.extend(arc(30.0 * s, true));
            cv.poly(pts, &c.faint, "", 1.0, false);
        }
        cv.poly(turned(&ARROW, turn, cx, cc, r / 88.0), ink, ink, 1.0, false);
        let top = on_circle(cx, cc, r + 1.0 * s, 0.0);
        cv.poly(vec![top.0, top.1, top.0 - 6.0 * s, top.1 - 10.0 * s, top.0 + 6.0 * s, top.1 - 10.0 * s], if green { GREEN } else { &c.txt }, "", 1.0, false);
    }
    // the distance in the middle (the arrow stands over it only at its tail: the tail ends 27 / 88 of the radius from the middle)
    let dist = text_of(m, "dist");
    let z = cv.fit(&dist, 22.0 * s, true, r * 0.95, false);
    cv.g_text(cx, cc + 8.0 * s, &dist, z, &c.hi, &c.glow, true, "center", 0.0, false);
    // bearing, turn, height
    let ly = cc + r + 14.0 * s;
    let lab = |i: usize| m.get("labels").and_then(Value::as_array).and_then(|a| a.get(i)).and_then(Value::as_str).unwrap_or("").to_string();
    let t = turn.round() as i64;
    let turn_txt = if t == 0 { "0".to_string() } else { format!("{t:+}") };
    cv.g_text(x, ly, &format!("{} {:03}\u{b0}", lab(0), num_of(m, "brg") as i64), 10.5 * s, &c.txt, &c.glow, true, "nw", 0.0, false);
    cv.g_text(x + w / 2.0, ly, &format!("{} {}\u{b0}", lab(1), turn_txt), 10.5 * s, &c.txt, &c.glow, true, "n", 0.0, false);
    let alt = text_of(m, "alt");
    if !alt.is_empty() { cv.g_text(x + w, ly, &format!("{} {}", lab(2), alt), 10.5 * s, &c.txt, &c.glow, true, "ne", 0.0, false); }
    let mut by = ly + 24.0 * s;
    // the way down: a small side view (the horizon and the line to the place) with the angle, or why there is none
    if let Some(down) = m.get("down").and_then(Value::as_f64) {
        let a = down.clamp(0.0, 90.0);
        // (straight over the place a steep way down is how you land: no warning colour then)
        let tone = if arrived { c.txt.as_str() } else { dive_tone(a, &c.txt) };
        let text = format!("{} {}{}\u{b0}", lab(3), if a.round() >= 1.0 { "-" } else { "" }, a.round() as i64);
        let (arm, gap) = (18.0 * s, 9.0 * s);
        let z = cv.fit(&text, 16.0 * s, true, w - arm - gap, false);
        let left = x + (w - arm - gap - cv.measure(&text, z, true, false)) / 2.0;
        let (sin, cos) = a.to_radians().sin_cos();
        let top = by + 10.0 * s - arm * sin / 2.0; // (the little picture stays level with the middle of the words)
        cv.g_line(left, top, left + arm, top, &c.dim, 1.2 * s);
        cv.g_line(left, top, left + arm * cos, top + arm * sin, tone, 2.2 * s);
        cv.g_text(left + arm + gap, by, &text, z, tone, &c.glow, true, "nw", 0.0, false);
        by += 25.0 * s;
    }
    let far = text_of(m, "far");
    if !far.is_empty() {
        let (ft, fz) = cv.clip(&far, 11.0 * s, true, w);
        cv.g_text(x + w / 2.0, by, &ft, fz, &c.dim, &c.glow, true, "n", 0.0, false);
        by += 18.0 * s;
    }
    let note = text_of(m, "note").to_uppercase();
    if !note.is_empty() {
        let (nt, nz) = cv.clip(&note, 14.0 * s, true, w);
        cv.g_text(x + w / 2.0, by, &nt, nz, &c.hi, &c.glow, true, "n", 0.0, false);
        by += 22.0 * s;
    }
    let step = text_of(m, "step");
    if !step.is_empty() { let (st, sz) = cv.clip(&step, 9.5 * s, false, w); cv.g_text(x, by, &st, sz, &c.dim, &c.glow, false, "nw", 0.0, false); by += 15.0 * s; }
    cv.g_line(x, by + 2.0 * s, x + w * 0.35, by + 2.0 * s, &c.faint, 1.0);
    cv.g_ground(first, s, &c.line, &c.faint);
}

/// The map: YOU in the middle, the places round you at the distances and angles the compass gives, the trail of positions the game wrote behind you, and
/// the line to the guided place. A flat picture, not a model of the ground. Places and trail come in units (300 to the edge of the ring), see waypoints/map.rs.
pub fn g_wpmap(cv: &mut Canvas, m: &Value, x: f64, y: f64, s: f64, col: &str) {
    let c = colours(col);
    let first = cv.items.len();
    cv.push(Shape::Line { pts: vec![x, y, x, y], fill: String::new(), width: 1.0 }, false);
    let w = round(300.0 * s) as f64;
    let mut cy = cv.g_head(x, y, w, s, &text_of(m, "title"), &c, None);
    cy += 12.0 * s;
    let pr = 136.0 * s;
    let (cx, cc) = (x + w / 2.0, cy + pr + 8.0 * s);
    // (the model's units: 1/300 of the range in the first version, now 1/1200 and it says so)
    let un = { let u = num_of(m, "un"); if u.is_finite() && u >= 1.0 { u } else { 300.0 } };
    let k = pr / un;
    let at = |u: &Value| -> Option<(f64, f64)> { let a = u.as_array()?; Some((cx + a.first()?.as_f64()? * k, cc - a.get(1)?.as_f64()? * k)) };
    let arrived = m.get("arrived").and_then(Value::as_bool).unwrap_or(false);
    let ink: &str = if arrived { GREEN } else { &c.hi };
    // the frame: the edge of the map, half way, and the two axes
    let ring = |rad: f64, n: usize| -> Vec<f64> { (0..n).flat_map(|i| { let p = on_circle(cx, cc, rad, i as f64 * 360.0 / n as f64); [p.0, p.1] }).collect() };
    cv.poly(ring(pr, 72), "", &c.dim, 1.2 * s, false);
    cv.poly(ring(pr / 2.0, 48), "", &c.faint, 1.0, false);
    cv.g_line(cx - pr, cc, cx + pr, cc, &c.faint, 1.0);
    cv.g_line(cx, cc - pr, cx, cc + pr, &c.faint, 1.0);
    // the places' rings and shapes (waypoints/lines.rs): thin, under the N, a site, the trail, the places and YOU
    g_lines(cv, m.get("sh"), &c, (cx, cc), pr, k, (0.75, 1.3 * s));
    g_lines(cv, m.get("rg"), &c, (cx, cc), pr, k, (0.6, 1.2 * s));
    // a survey (waypoints/scan.rs): still to do red, scanned green, the next one bright
    g_lines_in(cv, m.get("sr"), (&c.faint, TODO_COL), (cx, cc), pr, k, (0.55, 1.0 * s));
    g_lines_in(cv, m.get("sg"), (&c.faint, GREEN), (cx, cc), pr, k, (0.9, 1.6 * s));
    g_lines_in(cv, m.get("sn"), (&c.faint, "#ffffff"), (cx, cc), pr, k, (1.0, 1.8 * s));
    // north
    let north = num_of(m, "north");
    let (n1, n2) = (on_circle(cx, cc, pr, north), on_circle(cx, cc, pr - 13.0 * s, north));
    cv.g_line(n1.0, n1.1, n2.0, n2.1, &c.hi, 2.0 * s);
    let nl = on_circle(cx, cc, pr - 24.0 * s, north);
    cv.g_text(nl.0, nl.1, "N", 11.0 * s, &c.hi, &c.glow, true, "center", 0.0, false);
    // a Guardian site under everything that moves (its buildings, the things lying about, the small ones): see waypoints/site.rs
    if let Some(site) = m.get("site") { g_site(cv, site, &c, (cx, cc), pr, k, s); }
    // the trail: the older, the fainter; only what lies inside the ring
    let tail = m.get("tr").and_then(Value::as_array).cloned().unwrap_or_default();
    let inside = |p: (f64, f64)| (p.0 - cx).hypot(p.1 - cc) <= pr * 1.02;
    let mut prev: Option<(f64, f64)> = None;
    let n = tail.len();
    for (i, u) in tail.iter().enumerate() {
        let Some(p) = at(u) else { continue };
        if let Some(q) = prev { if inside(p) && inside(q) { cv.g_line(q.0, q.1, p.0, p.1, &mix(&c.faint, &c.txt, (i as f64 + 1.0) / (n as f64 + 1.0)), 1.6 * s); } }
        prev = Some(p);
    }
    if let Some(q) = prev { if inside(q) { cv.g_line(q.0, q.1, cx, cc, &c.txt, 1.6 * s); } }
    // the edge that is being driven, over the trail it follows
    g_lines(cv, m.get("eg"), &c, (cx, cc), pr, k, (1.0, 2.0 * s));
    // the places (the guided one is drawn over the line)
    const DIA: [(f64, f64); 4] = [(0.0, -5.0), (5.0, 0.0), (0.0, 5.0), (-5.0, 0.0)];
    let mut guide: Option<(f64, f64)> = None;
    for u in m.get("pl").and_then(Value::as_array).into_iter().flatten() {
        let Some(p) = at(u) else { continue };
        if u.get(2).and_then(Value::as_i64) == Some(1) { guide = Some(p); continue; }
        cv.poly(turned(&DIA, 0.0, p.0, p.1, 0.85 * s), "", &c.dim, 1.2 * s, false);
    }
    // where to scan: a number each, the next one in a circle
    for u in m.get("st").and_then(Value::as_array).into_iter().flatten() {
        let Some(p) = at(u) else { continue };
        let next = u.get(3).and_then(Value::as_i64) == Some(1);
        let tone: &str = if next { "#ffffff" } else { TODO_COL };
        if next { cv.poly(ring_at(p, 9.0 * s, 24), "", tone, 2.0 * s, false); }
        if let Some(n) = u.get(2).and_then(Value::as_i64) { cv.g_text(p.0, p.1, &n.to_string(), 10.0 * s, tone, &c.glow, true, "center", 0.0, false); }
    }
    // where the rigs go: a numbered circle each, the nearest one bright (waypoints/lines.rs, `rigs`)
    for u in m.get("rigs").and_then(Value::as_array).into_iter().flatten() {
        let Some(p) = at(u) else { continue };
        let near = u.get(3).and_then(Value::as_i64) == Some(1);
        let tone: &str = if near { GREEN } else { &c.hi };
        cv.poly(ring_at(p, 8.0 * s, 24), "", tone, if near { 2.0 } else { 1.3 } * s, false);
        if let Some(n) = u.get(2).and_then(Value::as_i64) { cv.g_text(p.0, p.1, &n.to_string(), 10.0 * s, tone, &c.glow, true, "center", 0.0, false); }
    }
    // the parked ship (amber): drawn where it stands, or as an arrow on the ring when it is farther than the map reaches
    if let Some(sh) = m.get("ship").and_then(Value::as_array).filter(|a| a.len() >= 4) {
        if let (Some(x), Some(y)) = (sh[0].as_f64(), sh[1].as_f64()) {
            let p = (cx + x * k, cc - y * k);
            if sh[3].as_i64() == Some(1) {
                cv.poly(turned(&TRI, x.atan2(y).to_degrees(), p.0, p.1, 1.1 * s), SHIP_COL, "", 1.0, false);
            } else {
                let known = sh[2].as_f64();
                let ang = known.unwrap_or_else(|| num_of(m, "north"));
                let range = num_of(m, "range").max(1.0);
                let ks = (pr / range).max(0.9 * s);
                let hull = if known.is_some() { SHIP_COL.to_string() } else { mix(SHIP_COL, "#000000", 0.4) };
                let pts: Vec<(f64, f64)> = SHIP_HULL.iter().map(|q| (q.0, -q.1)).collect();
                cv.poly(turned(&pts, ang, p.0, p.1, ks), &hull, &mix(&hull, "#ffffff", 0.5), 1.0, false);
                let can: Vec<(f64, f64)> = SHIP_CANOPY.iter().map(|q| (q.0, -q.1)).collect();
                cv.poly(turned(&can, ang, p.0, p.1, ks), "#8cc8ff", "", 1.0, false);
            }
        }
    }
    if let Some(g) = m.get("gd").and_then(|g| at(g)).or(guide) {
        // the line to it, dashed
        let (dx, dy) = (g.0 - cx, g.1 - cc);
        let len = dx.hypot(dy);
        let (on, off) = (7.0 * s, 5.0 * s);
        let mut t = 0.0;
        let mut n = 0;
        while t < len && n < 80 {
            let e = (t + on).min(len);
            cv.g_line(cx + dx * t / len, cc + dy * t / len, cx + dx * e / len, cc + dy * e / len, ink, 1.3 * s);
            t += on + off;
            n += 1;
        }
        // the arrival circle round it (the game's step: it cannot say closer than that) and the place itself
        let ar = num_of(m, "arrive").max(3.0 * un / 300.0) * k;
        if m.get("gedge").and_then(Value::as_bool) != Some(true) { cv.poly(ring_at(g, ar, 28), "", ink, 1.5 * s, false); }
        cv.poly(turned(&DIA, 0.0, g.0, g.1, 1.2 * s), ink, ink, 1.0, false);
        let d = m.get("gd").and_then(|g| g.get(3)).and_then(Value::as_str).unwrap_or("");
        if !d.is_empty() {
            let (right, below) = (g.0 <= cx, g.1 < cc);
            let ox = if right { 9.0 * s } else { -9.0 * s };
            let oy = if below { -8.0 * s } else { 8.0 * s };
            let anchor = match (right, below) { (true, true) => "sw", (true, false) => "nw", (false, true) => "se", (false, false) => "ne" };
            cv.g_text(g.0 + ox, g.1 + oy, d, 11.0 * s, ink, &c.glow, true, anchor, 0.0, false);
        }
    }
    // YOU: the arrow, turned by where the nose points on this map
    cv.poly(turned(&ARROW, num_of(m, "you"), cx, cc, 0.3 * s), &c.hi, &c.hi, 1.0, false);
    // the words under it: how the map is turned, how far it reaches, and the guided place's note
    let ly = cc + pr + 10.0 * s;
    let lab = |i: usize| m.get("labels").and_then(Value::as_array).and_then(|a| a.get(i)).and_then(Value::as_str).unwrap_or("").to_string();
    cv.g_text(x, ly, &lab(0), 10.5 * s, &c.txt, &c.glow, true, "nw", 0.0, false);
    cv.g_text(x + w, ly, &lab(1), 10.5 * s, &c.txt, &c.glow, true, "ne", 0.0, false);
    let mut by = ly + 24.0 * s;
    let note = m.get("gd").and_then(|g| g.get(2)).and_then(Value::as_str).unwrap_or("").to_uppercase();
    if !note.is_empty() {
        let (nt, nz) = cv.clip(&note, 14.0 * s, true, w);
        cv.g_text(x + w / 2.0, by, &nt, nz, &c.hi, &c.glow, true, "n", 0.0, false);
        by += 22.0 * s;
    }
    // the site's and the ship's words (nearest thing or how far the site is, how far the ship is)
    for (i, line) in m.get("info").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).enumerate() {
        let (t, z) = cv.clip(line, 12.0 * s, true, w);
        cv.g_text(x + w / 2.0, by, &t, z, if line_is_ship(m, i) { SHIP_COL } else { &c.txt }, &c.glow, true, "n", 0.0, false);
        by += 18.0 * s;
    }
    cv.g_line(x, by + 2.0 * s, x + w * 0.35, by + 2.0 * s, &c.faint, 1.0);
    cv.g_ground(first, s, &c.line, &c.faint);
}

/// Is line `i` of the model's "info" the ship's? (The ship's line is last, and there is a ship.)
fn line_is_ship(m: &Value, i: usize) -> bool { m.get("ship").is_some() && m.get("info").and_then(Value::as_array).is_some_and(|a| i + 1 == a.len()) }

const SHIP_COL: &str = "#ffb84d";
const TRI: [(f64, f64); 3] = [(0.0, -7.0), (5.5, 5.0), (-5.5, 5.0)];
/// The ship from above in metres (right, forward), nose first: a hull about 26 m long and the canopy.
const SHIP_HULL: [(f64, f64); 13] = [(0.0, 13.0), (3.0, 8.0), (4.0, 2.0), (13.0, -6.0), (13.0, -9.0), (5.0, -9.0), (4.0, -12.0), (-4.0, -12.0), (-5.0, -9.0), (-13.0, -9.0), (-13.0, -6.0), (-4.0, 2.0), (-3.0, 8.0)];
const SHIP_CANOPY: [(f64, f64); 5] = [(0.0, 7.5), (1.8, 5.0), (1.8, 2.0), (-1.8, 2.0), (-1.8, 5.0)];
/// How the things of a site look, by kind (site.rs KINDS): colour, and the shape (0 triangle, 1 diamond, 2 square, 3 circle, 4 tall bar, 5 hexagon, 6 ring,
/// 7 triangle outline, 8 star, 9 small circle).
const ITEMS: [(&str, u8); 12] = [("#5ae1eb", 0), ("#3a9bff", 1), ("#3cbe78", 2), ("#bfe1f0", 3), ("#7378f0", 4), ("#be64c8", 5), ("#ff8c32", 3), ("#3ce646", 7), ("#ffd700", 6), ("#ffe27a", 8), ("#6ff0d0", 5), ("#ffb84d", 9)];

/// The part of the segment p-q that lies inside the circle (c, r), if any.
fn clip_seg(p: (f64, f64), q: (f64, f64), c: (f64, f64), r: f64) -> Option<((f64, f64), (f64, f64))> {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let (fx, fy) = (p.0 - c.0, p.1 - c.1);
    let a = dx * dx + dy * dy;
    if a < 1e-9 { return if fx.hypot(fy) <= r { Some((p, q)) } else { None }; }
    let b = 2.0 * (fx * dx + fy * dy);
    let cc = fx * fx + fy * fy - r * r;
    let disc = b * b - 4.0 * a * cc;
    if disc < 0.0 { return None; }
    let sq = disc.sqrt();
    let (lo, hi) = (((-b - sq) / (2.0 * a)).max(0.0), ((-b + sq) / (2.0 * a)).min(1.0));
    if lo >= hi { return None; }
    Some(((p.0 + dx * lo, p.1 + dy * lo), (p.0 + dx * hi, p.1 + dy * hi)))
}

/// A regular polygon of `n` corners and radius `r` round `p`, as a flat list.
fn ngon(p: (f64, f64), r: f64, n: usize) -> Vec<f64> { (0..n).flat_map(|i| { let a = i as f64 * std::f64::consts::TAU / n as f64; [p.0 + r * a.cos(), p.1 + r * a.sin()] }).collect() }

/// One thing of a site at `p`, in its colour faded to `a` (0 to 1) from the window's own faint tone.
fn g_thing(cv: &mut Canvas, kind: usize, p: (f64, f64), s: f64, c: &super::pieces::Colours, a: f64) {
    // (it comes in small and grows to its size as the map zooms in, so a crowd of them is never a blob)
    let s = s * (0.5 + 0.5 * a);
    let (col, shape) = ITEMS.get(kind).copied().unwrap_or(("#ffffff", 3));
    let ink = mix(&c.faint, col, a);
    let q = |pts: &[(f64, f64)]| turned(pts, 0.0, p.0, p.1, s);
    match shape {
        0 => cv.poly(q(&[(0.0, -6.5), (5.5, 4.5), (-5.5, 4.5)]), &ink, "", 1.0, false),
        1 => cv.poly(q(&[(0.0, -6.5), (4.5, 0.0), (0.0, 6.5), (-4.5, 0.0)]), &ink, "", 1.0, false),
        2 => cv.poly(q(&[(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)]), &ink, "", 1.0, false),
        3 => cv.poly(ngon(p, 4.2 * s, 10), &ink, "", 1.0, false),
        4 => cv.poly(q(&[(-3.0, -5.5), (3.0, -5.5), (3.0, 5.5), (-3.0, 5.5)]), &ink, "", 1.0, false),
        5 => cv.poly(ngon(p, 4.8 * s, 6), &ink, "", 1.0, false),
        6 => cv.poly(ngon(p, 3.4 * s, 10), "", &ink, 1.3 * s, false),
        7 => cv.poly(q(&[(0.0, -6.0), (5.5, 4.5), (-5.5, 4.5)]), "", &ink, 1.3 * s, false),
        8 => cv.poly((0..10).flat_map(|i| { let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0; let r = if i % 2 == 1 { 3.0 } else { 7.0 } * s; [p.0 + r * a.cos(), p.1 + r * a.sin()] }).collect(), &ink, "", 1.0, false),
        _ => cv.poly(ngon(p, 2.8 * s, 8), &ink, "", 1.0, false),
    }
}

/// The Guardian site of the model (waypoints/site.rs `layer`): outlines of the buildings, the things, the obelisks and the puddles, each group faded in by how
/// far the map is zoomed in. Everything is kept inside the ring: an edge that leaves it is cut where it crosses, a point outside is left out.
fn g_site(cv: &mut Canvas, site: &Value, c: &super::pieces::Colours, (cx, cc): (f64, f64), pr: f64, k: f64, s: f64) {
    let pct = |key: &str| site.get(key).and_then(Value::as_f64).unwrap_or(0.0) / 100.0;
    let (ab, ai, ao) = (pct("ab"), pct("ai"), pct("ao"));
    let pt = |x: f64, y: f64| (cx + x * k, cc - y * k);
    let inside = |p: (f64, f64)| (p.0 - cx).hypot(p.1 - cc) <= pr * 0.985;
    let list = |key: &str| site.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    // the small ones first, so the rest lies over them
    if ao > 0.0 {
        let ink = mix(&c.faint, "#5a82b8", ao);
        for u in list("o") { if let Some(a) = u.as_array() { if let (Some(x), Some(y)) = (a.first().and_then(Value::as_f64), a.get(1).and_then(Value::as_f64)) { let p = pt(x, y); if inside(p) { cv.poly(turned(&[(0.0, -2.4), (1.9, 1.8), (-1.9, 1.8)], 0.0, p.0, p.1, s), &ink, "", 1.0, false); } } } }
        let ring = mix(&c.faint, "#8a93a3", ao);
        for u in list("p") { if let Some(a) = u.as_array() { if let (Some(x), Some(y)) = (a.first().and_then(Value::as_f64), a.get(1).and_then(Value::as_f64)) { let p = pt(x, y); if inside(p) { cv.poly(ngon(p, 2.4 * s, 8), "", &ring, 1.0, false); } } } }
    }
    // the buildings: a closed outline when it lies inside the ring, else every edge cut at the ring
    for row in list("b") {
        let Some(a) = row.as_array() else { continue };
        let kind = a.first().and_then(Value::as_i64).unwrap_or(0);
        let pts: Vec<(f64, f64)> = a.iter().skip(1).filter_map(Value::as_f64).collect::<Vec<f64>>().chunks(2).filter(|ch| ch.len() == 2).map(|ch| pt(ch[0], ch[1])).collect();
        if pts.len() < 3 { continue; }
        // (the floors of the yards and the plain yards are fainter than a building)
        let ink = mix(&c.faint, if kind == 0 { &c.txt } else { &c.dim }, ab * if kind == 0 { 0.85 } else { 0.7 });
        if pts.iter().all(|p| inside(*p)) {
            cv.poly(pts.iter().flat_map(|p| [p.0, p.1]).collect(), "", &ink, s.max(1.0), false);
        } else {
            for i in 0..pts.len() {
                if let Some((p, q)) = clip_seg(pts[i], pts[(i + 1) % pts.len()], (cx, cc), pr * 0.985) { cv.g_line(p.0, p.1, q.0, q.1, &ink, s.max(1.0)); }
            }
        }
    }
    if ai > 0.0 {
        for row in list("i") {
            let Some(a) = row.as_array() else { continue };
            if let (Some(kind), Some(x), Some(y)) = (a.first().and_then(Value::as_i64), a.get(1).and_then(Value::as_f64), a.get(2).and_then(Value::as_f64)) {
                let p = pt(x, y);
                if inside(p) { g_thing(cv, kind.max(0) as usize, p, s, c, ai); }
            }
        }
    }
}

/// The colour of what the player marked (rings, shapes, the edge): another one than the map's own circles and its trail.
const MARK_COL: &str = "#4fd0e6";
/// Lines of waypoints/lines.rs: [flags, x, y, x, y ...] each (1 = closed, 2 = the guided place's, a little brighter), cut at the map's edge again here so
/// that the window can never grow for one. `ink`: how strong the colour is, and how wide the line.
fn g_lines(cv: &mut Canvas, rows: Option<&Value>, c: &super::pieces::Colours, at: (f64, f64), pr: f64, k: f64, ink: (f64, f64)) { g_lines_in(cv, rows, (&c.faint, MARK_COL), at, pr, k, ink) }
/// ... in a colour of their own.
fn g_lines_in(cv: &mut Canvas, rows: Option<&Value>, tone: (&str, &str), (cx, cc): (f64, f64), pr: f64, k: f64, ink: (f64, f64)) {
    let wide = round(ink.1).max(1) as f64; // (g_line's own rounding, so a whole ring and a cut one are equally thick)
    for row in rows.and_then(Value::as_array).into_iter().flatten() {
        let Some(a) = row.as_array() else { continue };
        let flags = a.first().and_then(Value::as_i64).unwrap_or(0);
        let p: Vec<(f64, f64)> = a.get(1..).unwrap_or(&[]).chunks_exact(2).filter_map(|q| Some((cx + q[0].as_f64()? * k, cc - q[1].as_f64()? * k))).filter(|q| q.0.is_finite() && q.1.is_finite()).collect();
        let col = mix(tone.0, tone.1, if flags & 2 != 0 { 1.0 } else { ink.0 });
        if flags & 1 != 0 && p.len() >= 3 && p.iter().all(|q| (q.0 - cx).hypot(q.1 - cc) <= pr) {
            cv.poly(p.iter().flat_map(|q| [q.0, q.1]).collect(), "", &col, wide, false);
            continue;
        }
        let n = if flags & 1 != 0 { p.len() } else { p.len().saturating_sub(1) };
        for i in 0..n { if let Some((q, e)) = clip_seg(p[i], p[(i + 1) % p.len()], (cx, cc), pr) { cv.g_line(q.0, q.1, e.0, e.1, &col, wide); } }
    }
}

/// A circle of `n` points round `p`.
fn ring_at(p: (f64, f64), r: f64, n: usize) -> Vec<f64> { (0..n).flat_map(|i| { let q = on_circle(p.0, p.1, r, i as f64 * 360.0 / n as f64); [q.0, q.1] }).collect() }

/// The list: this body's places, the nearest first. Each row has a small arrow (where the place is, relative to the nose), the note, the
/// coordinates and the distance; the guided one is marked. With the body only targeted there is no arrow and no distance.
pub fn g_wplist(cv: &mut Canvas, m: &Value, x: f64, y: f64, s: f64, col: &str) {
    let c = colours(col);
    let first = cv.items.len();
    cv.push(Shape::Line { pts: vec![x, y, x, y], fill: String::new(), width: 1.0 }, false);
    let w = round(330.0 * s) as f64;
    let badge = m.get("badge").and_then(Value::as_array).filter(|b| b.len() == 2 && !b[0].as_str().unwrap_or("").is_empty()).map(|b| (b[0].as_str().unwrap_or("").to_string(), b[1].as_str().unwrap_or("").to_string()));
    let mut cy = cv.g_head(x, y, w, s, &text_of(m, "title"), &c, badge.as_ref().map(|b| (b.0.as_str(), b.1.as_str())));
    let head = text_of(m, "head").to_uppercase();
    if !head.is_empty() {
        let (t, z) = cv.clip(&head, 15.0 * s, true, w);
        cv.g_text(x, cy, &t, z, &c.hi, &c.glow, true, "nw", 0.0, false);
        cy += 25.0 * s;
    }
    let rows: Vec<Value> = m.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let rh = 42.0 * s;
    const HEAD: [(f64, f64); 4] = [(0.0, -9.0), (6.5, 7.0), (0.0, 3.5), (-6.5, 7.0)];
    const DIAMOND: [(f64, f64); 4] = [(0.0, -5.0), (5.0, 0.0), (0.0, 5.0), (-5.0, 0.0)];
    for (i, r) in rows.iter().enumerate() {
        let ry = cy + i as f64 * rh;
        let guided = r.get(4).and_then(Value::as_bool).unwrap_or(false);
        if guided {
            cv.rect(x - 4.0 * s, ry - 4.0 * s, x + w + 4.0 * s, ry + rh - 8.0 * s, &mix(&c.txt, "#000000", 0.84), "", false);
            cv.rect(x - 4.0 * s, ry - 4.0 * s, x - 1.0 * s, ry + rh - 8.0 * s, &c.hi, "", false);
        } else if i > 0 {
            cv.g_line(x, ry - 5.0 * s, x + w, ry - 5.0 * s, &c.faint, 1.0);
        }
        let ink: &str = if guided { &c.hi } else { &c.txt };
        let (ix, iy) = (x + 11.0 * s, ry + 11.0 * s);
        match r.get(3).and_then(Value::as_f64) {
            Some(a) => cv.poly(turned(&HEAD, a, ix, iy, 0.95 * s), ink, "", 1.0, false),
            None => cv.poly(turned(&DIAMOND, 0.0, ix, iy, s), "", &c.dim, 1.0, false),
        }
        let dist = r.get(2).and_then(Value::as_str).unwrap_or("").to_uppercase();
        let dw = if dist.is_empty() { 0.0 } else { cv.measure(&dist, 14.0 * s, true, false) };
        if !dist.is_empty() { cv.g_text(x + w, ry + 2.0 * s, &dist, 14.0 * s, ink, &c.glow, true, "ne", 0.0, false); }
        let room = w - 28.0 * s - dw - 12.0 * s;
        let note = r.get(0).and_then(Value::as_str).unwrap_or("").to_uppercase();
        let (nt, nz) = cv.clip(&note, 13.0 * s, true, room);
        cv.g_text(x + 28.0 * s, ry + 2.0 * s, &nt, nz, &c.hi, &c.glow, true, "nw", 0.0, false);
        let sub = r.get(1).and_then(Value::as_str).unwrap_or("");
        if !sub.is_empty() { cv.g_text(x + 28.0 * s, ry + 20.0 * s, sub, 10.0 * s, &c.dim, &c.glow, false, "nw", 0.0, false); }
    }
    cy += rows.len() as f64 * rh;
    let more = text_of(m, "more");
    if !more.is_empty() { cv.g_text(x, cy - 2.0 * s, &more.to_uppercase(), 10.0 * s, &c.dim, &c.glow, false, "nw", 0.0, false); cy += 16.0 * s; }
    let foot = text_of(m, "foot");
    if !foot.is_empty() {
        let t = cv.g_text(x, cy + 2.0 * s, &foot.to_uppercase(), 9.5 * s, &c.dim, &c.glow, false, "nw", w, false);
        let b = cv.text_box(t);
        cy += (b.3 - b.1) + 6.0 * s;
    }
    cv.g_line(x, cy + 2.0 * s, x + w * 0.35, cy + 2.0 * s, &c.faint, 1.0);
    cv.g_ground(first, s, &c.line, &c.faint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::pieces::draw_canvas;
    use crate::i18n::I18n;
    use serde_json::json;

    #[test]
    fn a_turned_arrow_points_where_it_is_told() {
        // up, turned 90 degrees clockwise, points right; turned 180, down
        let p = turned(&[(0.0, -10.0)], 90.0, 100.0, 100.0, 1.0);
        assert!((p[0] - 110.0).abs() < 1e-9 && (p[1] - 100.0).abs() < 1e-9, "{p:?}");
        let p = turned(&[(0.0, -10.0)], 180.0, 100.0, 100.0, 1.0);
        assert!((p[0] - 100.0).abs() < 1e-9 && (p[1] - 110.0).abs() < 1e-9, "{p:?}");
        let c = on_circle(0.0, 0.0, 10.0, 90.0);
        assert!((c.0 - 10.0).abs() < 1e-9 && c.1.abs() < 1e-9);
    }

    #[test]
    fn both_windows_are_drawn_at_every_scale_and_language_without_a_panic() {
        for code in ["en", "de", "es", "fr", "pt-br", "ru"] {
            let tr = I18n::new(code);
            for s in [0.6, 1.0, 1.2, 1.5, 2.0, 3.0] {
                for m in [crate::waypoints::card::sample_list(&tr), crate::waypoints::card::sample_compass(&tr), crate::waypoints::map::sample(&tr)] {
                    let cv = draw_canvas(&tr, &m, 0.0, 0.0, s, "#ff7100", true);
                    let b = cv.bbox_no_ground().expect("a box");
                    assert!(b.2 > b.0 && b.3 > b.1, "{code} {s}: {b:?}");
                    // a window never wider than 5 times its 330 px at scale 1 (a long text must be cut, not stretch the card)
                    assert!(b.2 - b.0 < 330.0 * s * 1.3, "{code} {s}: {} wide", b.2 - b.0);
                }
            }
        }
    }

    #[test]
    fn the_compass_step_line_fits_its_window_in_every_language() {
        // the compass's small line at its longest (a 392 m step) must fit one line of the window without being cut, at every scale
        for code in ["en", "de", "es", "fr", "pt-br", "ru"] {
            let tr = I18n::new(code);
            let line = crate::waypoints::card::word(&tr, "wp.step").replace("{m}", "392 m");
            for s in [0.6, 1.0, 1.5, 2.0, 3.0] {
                let cv = draw_canvas(&tr, &crate::waypoints::card::sample_compass(&tr), 0.0, 0.0, s, "#ff7100", false);
                let (shown, size) = cv.clip(&line, 9.5 * s, false, (300.0 * s).round());
                assert!(!shown.ends_with('\u{2026}'), "{code} {s}: the line is cut: {shown} at {size}");
            }
        }
    }

    #[test]
    fn the_descent_line_and_the_horizon_line_fit_in_every_language() {
        for code in ["en", "de", "es", "fr", "pt-br", "ru"] {
            let tr = I18n::new(code);
            let dive = format!("{} -90\u{b0}", crate::waypoints::card::word(&tr, "wp.dive"));
            let far = crate::waypoints::card::word(&tr, "wp.horizon");
            for s in [0.6, 1.0, 1.5, 2.0, 3.0] {
                let cv = draw_canvas(&tr, &crate::waypoints::card::sample_compass(&tr), 0.0, 0.0, s, "#ff7100", false);
                let w = (300.0 * s).round();
                for (line, size, room) in [(&dive, 16.0, w - 27.0 * s), (&far, 11.0, w)] {
                    let (shown, at) = cv.clip(line, size * s, true, room);
                    assert!(!shown.ends_with('\u{2026}') && at >= size * s * 0.85, "{code} {s}: {shown} at {at}");
                }
                let mut m = crate::waypoints::card::sample_compass(&tr);
                m.as_object_mut().unwrap().remove("down");
                m["far"] = json!(far);
                let b = draw_canvas(&tr, &m, 0.0, 0.0, s, "#ff7100", true).bbox_no_ground().expect("a box");
                assert!(b.2 - b.0 < 330.0 * s * 1.3, "{code} {s}: {} wide", b.2 - b.0);
            }
        }
    }

    #[test]
    fn the_map_in_finer_units_is_drawn_where_the_coarse_one_was() {
        // the sample is in units of 1/300 of the range (no "un"): the same picture in 1/1200 (every number times 4, "un": 1200) must land on the same pixels
        let tr = I18n::new("en");
        let coarse = crate::waypoints::map::sample(&tr);
        let mut fine = coarse.clone();
        let times4 = |v: &Value| -> Value { match v { Value::Number(n) => json!(n.as_f64().unwrap() * 4.0), o => o.clone() } };
        for key in ["pl", "tr"] {
            let rows: Vec<Value> = coarse[key].as_array().unwrap().iter().map(|r| Value::Array(r.as_array().unwrap().iter().enumerate().map(|(i, v)| if i < 2 { times4(v) } else { v.clone() }).collect())).collect();
            fine[key] = Value::Array(rows);
        }
        let g = coarse["gd"].as_array().unwrap();
        fine["gd"] = json!([times4(&g[0]), times4(&g[1]), g[2], g[3]]);
        fine["arrive"] = times4(&coarse["arrive"]);
        fine["un"] = json!(1200);
        for s in [0.6, 1.0, 2.0, 3.0] {
            let (a, b) = (draw_canvas(&tr, &coarse, 0.0, 0.0, s, "#ff7100", false), draw_canvas(&tr, &fine, 0.0, 0.0, s, "#ff7100", false));
            let (ba, bb) = (a.bbox_no_ground().unwrap(), b.bbox_no_ground().unwrap());
            assert!((ba.0 - bb.0).abs() < 1e-6 && (ba.1 - bb.1).abs() < 1e-6 && (ba.2 - bb.2).abs() < 1e-6 && (ba.3 - bb.3).abs() < 1e-6, "{s}: {ba:?} {bb:?}");
            assert_eq!(a.items.len(), b.items.len(), "{s}");
        }
    }

    #[test]
    fn hard_numbers_never_panic_the_drawing() {
        let tr = I18n::new("en");
        for turn in [-180.0, -90.0, 0.0, 179.0, 180.0, 1e9, f64::NAN] {
            for wedge in [0.0, 1.0, 45.0, 89.0, 90.0, 180.0, -5.0] {
                let m = json!({"kind": "wpcompass", "title": "T", "badge": ["X", "green"], "turn": turn, "heading": turn, "brg": 400, "dist": "1 m", "arrived": false, "wedge": wedge, "note": "", "labels": ["A", "B", "C"], "down": turn, "far": "F"});
                let _ = draw_canvas(&tr, &m, 0.0, 0.0, 1.0, "#ff7100", false);
            }
        }
        // the map with strange numbers: nothing in it, points outside the ring, missing cells, a very long note, a NaN
        for m in [json!({"kind": "wpmap"}), json!({"kind": "wpmap", "north": f64::NAN, "you": 1e12, "pl": [[1e9, -1e9, 1], [], [null], [1, 2]], "tr": [[0, 0], [1e12, 1e12], ["x"]], "gd": [0, 0, "n".repeat(900), ""], "arrive": -3}), json!({"kind": "wpmap", "gd": [10, 10], "arrived": true, "arrive": 1e9, "labels": ["a"]})] {
            let _ = draw_canvas(&tr, &m, 0.0, 0.0, 1.0, "#ff7100", true);
        }
        // lines that are no lines, points far outside, a closed line of two points
        for bad in [json!(null), json!("x"), json!([]), json!([[]]), json!([[1]]), json!([[3, 5]]), json!([[1, 0, 0, 5, 5]]), json!([[0, "a", 1, 2, 3, 4, 5]]), json!([[3, 1e300, -1e300, 5, 5, 0, 0]]), json!([[-7, 0, 0, 1e12, 1e12, -1e12, 3]]), json!([5, {"a": 1}])] {
            let m = json!({"kind": "wpmap", "un": 1200, "rg": bad, "sh": bad, "eg": bad});
            let _ = draw_canvas(&tr, &m, 0.0, 0.0, 1.0, "#ff7100", true);
        }
        // no rows, rows with missing cells, a very long note
        for m in [json!({"kind": "wplist", "title": "T", "rows": []}), json!({"kind": "wplist", "rows": [[], [null], ["x"]]}), json!({"kind": "wplist", "head": "h".repeat(500), "rows": [["n".repeat(900), "s", "1 m", 15, true]]})] {
            let _ = draw_canvas(&tr, &m, 0.0, 0.0, 1.0, "#ff7100", true);
        }
    }

    /// The windows drawn on a dark screen: research/app-golden/out/waypoints_windows.png (looked at by eye, not compared). Also what one
    /// painting costs at three sizes (a number for the log, not a promise).
    #[test]
    fn the_windows_are_drawn_and_timed() {
        let out = crate::host::parity::golden_dir().join("../out");
        let _ = std::fs::create_dir_all(&out);
        let (w, h) = (2560.0, 1440.0);
        let tr = I18n::new("en");
        let mut canvas = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
        canvas.fill(tiny_skia::Color::from_rgba8(30, 40, 60, 255));
        let real_map = {
            use crate::waypoints::{list::{List, Wp}, State};
            let mut l = List::new();
            for (la, lo, n) in [(4.7945, 23.9225, "Iridium, last mined 12:40"), (4.7961, 23.9150, "Wreck, cargo still inside"), (4.7899, 23.9301, "Brain tree cluster (sold)"), (4.8010, 23.9290, "Gas vent field")] {
                let mut w = Wp::blank(0); (w.body, w.lat, w.lon, w.note) = ("Luchtaine A 1 c".into(), Some(la), Some(lo), n.to_string()); l.add(w);
            }
            let mut st = State::new(None, l);
            // an SRV drive from the south west, turning north east: ten positions the game wrote, 20 m apart
            for i in 0..10 {
                let (la, lo) = (4.7880 + i as f64 * 0.00012, 23.9040 + i as f64 * 0.00019);
                st.feed(&json!({"BodyName": "Luchtaine A 1 c", "PlanetRadius": 1_036_862.4375, "Latitude": la, "Longitude": lo, "Heading": 52 + i, "Altitude": 0}), 1 << 21);
            }
            st.guide = Some(st.list.items[0].id);
            crate::waypoints::map::model(&tr, &st).expect("a map")
        };
        for scale in [1.0, 1.5, 2.0] {
            let s = crate::hud::pieces::scale(h, scale);
            for (name, m, place) in [("list", crate::waypoints::card::sample_list(&tr), json!(["top", 0.10])), ("compass", crate::waypoints::card::sample_compass(&tr), json!(["top", 0.50])), ("map", real_map.clone(), json!(["top", 0.10])), ("map sample", crate::waypoints::map::sample(&tr), json!(["top", 0.10]))] {
                let pv: Vec<Value> = place.as_array().unwrap().clone();
                let v0 = crate::hud::place::cursor_key(&pv).and_then(|_| crate::hud::place::start_of(&pv, w, h));
                let t = std::time::Instant::now();
                let n = 5;
                let mut last = None;
                for _ in 0..n { last = crate::hud::place::paint(&tr, &m, 0.0, 0.0, "#ff7100", (0.0, 0, 100, 100), Some(&pv), v0, s, w, h, false, 1.0, 190); }
                let ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
                let p = last.expect("no picture");
                eprintln!("waypoints {name} at user scale {scale}: {ms:.1} ms a painting, {}x{} px", p.pic.w, p.pic.h);
                if scale == 1.0 {
                    let src = tiny_skia::PixmapRef::from_bytes(&p.pic.rgba, p.pic.w, p.pic.h).unwrap();
                    let at = match name { "list" => -900.0, "compass" => -300.0, "map" => 300.0, _ => 900.0 };
                    canvas.draw_pixmap(p.pic.x + at as i32, p.pic.y, src, &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                }
            }
        }
        canvas.save_png(out.join("waypoints_windows.png")).unwrap();
    }
    /// Rings, shapes and the edge being driven: the pictures of six moments at three sizes (research/app-golden/out/waypoints_rings_<size>.png, looked at by eye)
    /// and what one painting costs with 0, 1 and 20 rings and with the shape of a drive of 2,000 positions.
    #[test]
    fn rings_and_shapes_are_drawn_and_timed_and_the_window_stays_as_big_as_it_was() {
        use crate::waypoints::{ball::dest, list::{List, Wp}, place::Extra, shape::{By, Edge, Shape}, State};
        const R: f64 = 1_036_862.4375;
        let out = crate::host::parity::golden_dir().join("../out");
        let _ = std::fs::create_dir_all(&out);
        let (w, h) = (2560.0, 1440.0);
        let tr = I18n::new("en");
        let mid = (4.744758, 23.822693);
        let off = |m: (f64, f64), brg: f64, d: f64| dest(R, m.0, m.1, brg, d);
        let place = |at: (f64, f64), note: &str, ring: Option<f64>| { let mut p = Wp::blank(0); (p.body, p.lat, p.lon, p.note) = ("Demo A 1".into(), Some(at.0), Some(at.1), note.into()); p.x = Extra { ring_m: ring, body_r_m: Some(R), ..Extra::default() }; p };
        let drive: Vec<(f64, f64)> = (0..2_000).map(|i| { let a = i as f64 * 0.18; off(off(mid, 60.0, 900.0), a, 700.0 + 160.0 * (a.to_radians() * 5.0).sin() + (i % 7) as f64) }).collect();
        // the drive up to `me`: 60 positions, 25 m apart, a little winding
        let make = |places: Vec<Wp>, me: (f64, f64), hd: f64, guide: bool| {
            let mut l = List::new();
            for p in places { l.add(p); }
            let mut st = State::new(None, l);
            st.smooth = false; // (the readings come at once here: no estimate that still glides)
            for i in (0..60).rev() { let p = off(off(me, hd + 180.0, i as f64 * 25.0), hd + 90.0, 60.0 * (i as f64 * 0.1).sin()); st.feed(&json!({"BodyName": "Demo A 1", "PlanetRadius": R, "Latitude": p.0, "Longitude": p.1, "Heading": hd, "Altitude": 0}), (1 << 21) | (1 << 26)); }
            st.guide = if guide { Some(st.list.items[0].id) } else { None };
            st
        };
        let many: Vec<Wp> = (0..20).map(|i| place(off(mid, i as f64 * 67.0, 300.0 + i as f64 * 190.0), &format!("Location {}", i + 1), Some([500.0, 1_000.0, 2_000.0][i % 3]))).collect();
        let shaped = |ring: Option<f64>| { let mut p = place(mid, "Iridium, 4 rigs", ring); p.x.shape = Shape::make(By::Driven, &drive, Some(R)); p };
        let mut scenes: Vec<(&str, State)> = vec![
            ("no ring", make(vec![place(mid, "Iridium, 4 rigs", None)], off(mid, 200.0, 3_600.0), 25.0, true)),
            ("ring 5 km", make(vec![place(mid, "Iridium, 4 rigs", Some(5_000.0))], off(mid, 200.0, 3_600.0), 25.0, true)),
            ("20 rings", make(many.clone(), off(mid, 200.0, 3_600.0), 25.0, true)),
            ("shape 2,000", make(vec![shaped(None)], off(mid, 200.0, 1_200.0), 40.0, true)),
            ("ring's middle", make(vec![place(mid, "Iridium, 4 rigs", Some(5_000.0))], off(mid, 20.0, 60.0), 300.0, true)),
            ("ring's edge", make(vec![place(mid, "Iridium, 4 rigs", Some(5_000.0)), place(off(mid, 95.0, 4_800.0), "Location 2", Some(1_000.0))], off(mid, 90.0, 4_700.0), 90.0, false)),
        ];
        // the seventh: driving the edge
        let mut st = make(vec![place(mid, "Iridium, 4 rigs", None)], off(mid, 180.0, 300.0), 90.0, true);
        let mut e = Edge::start(1, "Demo A 1", R, None);
        for i in 0..150 { let p = off(mid, 200.0 + i as f64 * 2.0, 480.0 + 60.0 * (i as f64 * 0.12).sin()); e.follow(&crate::waypoints::Fix { body: "Demo A 1".into(), radius: R, pos: Some(p), ..Default::default() }, false); }
        let me = *e.pts.last().unwrap();
        for d in [40.0, 20.0, 0.0] { let p = off(me, 180.0, d); st.feed(&json!({"BodyName": "Demo A 1", "PlanetRadius": R, "Latitude": p.0, "Longitude": p.1, "Heading": 60, "Altitude": 0}), (1 << 21) | (1 << 26)); }
        st.edge = Some(e);
        scenes.push(("driving the edge", st));
        // the eighth: a mining area of 130 m with four places for rigs, the player at the second
        let small: Vec<(f64, f64)> = (0..40).map(|i| off(mid, i as f64 * 9.0, 62.0 + 8.0 * (i as f64 * 0.6).sin())).collect();
        let mut p = place(mid, "Alexandrite", None);
        p.x.shape = Shape::make(By::Driven, &small, Some(R));
        p.x.spots = Some(crate::waypoints::place::Spots { d: 80.0, pts: (0..4).map(|i| off(mid, 20.0 + i as f64 * 90.0, 60.0)).collect() });
        scenes.push(("rigs", make(vec![p], off(off(mid, 110.0, 60.0), 200.0, 9.0), 25.0, true)));
        // a survey: the middle and two more scanned, the route shown, YOU at the last one
        let mut p = place(mid, "Location 4", Some(5_000.0));
        p.x.scans = Some(crate::waypoints::scan::Scans { on: true, route: true, pts: vec![mid, off(mid, 90.0, 3_600.0), off(mid, 130.0, 3_500.0)] });
        scenes.push(("survey", make(vec![p], off(mid, 130.0, 3_500.0), 25.0, true)));
        for scale in [1.0, 1.5, 2.0] {
            let s = crate::hud::pieces::scale(h, scale);
            let mut canvas = tiny_skia::Pixmap::new((510.0 * scale) as u32 * scenes.len() as u32, (690.0 * scale) as u32).unwrap();
            canvas.fill(tiny_skia::Color::from_rgba8(30, 40, 60, 255));
            for (i, (name, st)) in scenes.iter().enumerate() {
                let t = std::time::Instant::now();
                let n = 20;
                let mut m = Value::Null;
                for _ in 0..n { m = crate::waypoints::map::model(&tr, st).expect("a map"); }
                let model_ms = t.elapsed().as_secs_f64() * 1e3 / n as f64;
                let pv: Vec<Value> = vec![json!("top"), json!(0.10)];
                let v0 = crate::hud::place::cursor_key(&pv).and_then(|_| crate::hud::place::start_of(&pv, w, h));
                let draw = |m: &Value| crate::hud::place::paint(&tr, m, 0.0, 0.0, "#ff7100", (0.0, 0, 100, 100), Some(&pv), v0, s, w, h, false, 1.0, 190).expect("no picture");
                let t = std::time::Instant::now();
                let mut p = draw(&m);
                for _ in 1..n { p = draw(&m); }
                let ms = t.elapsed().as_secs_f64() * 1e3 / n as f64;
                // the same card without the new lines: the window has the same size and stands at the same place
                let mut plain = m.clone();
                for k in ["rg", "sh", "eg"] { plain.as_object_mut().unwrap().remove(k); }
                let t = std::time::Instant::now();
                let mut q = draw(&plain);
                for _ in 1..n { q = draw(&plain); }
                let was = t.elapsed().as_secs_f64() * 1e3 / n as f64;
                assert_eq!((p.pic.w, p.pic.h, p.pic.x, p.pic.y), (q.pic.w, q.pic.h, q.pic.x, q.pic.y), "{name}: the window grew");
                let segs: usize = ["rg", "sh", "eg"].iter().flat_map(|k| m[*k].as_array().cloned().unwrap_or_default()).map(|r| r.as_array().unwrap().len() / 2).sum();
                eprintln!("map {name} at user scale {scale}: {ms:.1} ms a painting (without the lines {was:.1}), model {model_ms:.2} ms, {segs} points, range {}, info {}", m["range"], m.get("info").unwrap_or(&Value::Null));
                let src = tiny_skia::PixmapRef::from_bytes(&p.pic.rgba, p.pic.w, p.pic.h).unwrap();
                canvas.draw_pixmap(i as i32 * (510.0 * scale) as i32 + 4, 4, src, &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            canvas.save_png(out.join(format!("waypoints_rings_{}.png", (scale * 10.0) as i32))).unwrap();
        }
    }
    #[test]
    fn a_segment_is_cut_where_it_crosses_the_ring() {
        let c = (0.0, 0.0);
        assert_eq!(clip_seg((-1.0, 0.0), (1.0, 0.0), c, 5.0), Some(((-1.0, 0.0), (1.0, 0.0))), "inside stays whole");
        let (a, b) = clip_seg((0.0, 0.0), (10.0, 0.0), c, 5.0).unwrap();
        assert!((a.0).abs() < 1e-9 && (b.0 - 5.0).abs() < 1e-9, "{a:?} {b:?}");
        let (a, b) = clip_seg((-10.0, 0.0), (10.0, 0.0), c, 5.0).unwrap();
        assert!((a.0 + 5.0).abs() < 1e-9 && (b.0 - 5.0).abs() < 1e-9, "through the ring");
        assert!(clip_seg((6.0, 0.0), (10.0, 0.0), c, 5.0).is_none(), "outside");
        assert!(clip_seg((-10.0, 6.0), (10.0, 6.0), c, 5.0).is_none(), "passes by");
        assert!(clip_seg((9.0, 9.0), (9.0, 9.0), c, 5.0).is_none(), "a dot outside");
    }

    #[test]
    fn the_guardian_site_map_is_drawn_at_every_distance_and_timed() {
        use crate::waypoints::{list::{List, Wp}, site, Ship, State};
        let out = crate::host::parity::golden_dir().join("../out");
        let _ = std::fs::create_dir_all(&out);
        let (w, h) = (2560.0, 1440.0);
        let tr = I18n::new("en");
        let t = site::for_body("Synuefe EU-Q c21-10 A 3").unwrap();
        let (clat, clon) = t.centre_latlon();
        let body = "Synuefe EU-Q c21-10 A 3";
        // (east, north from the origin, heading, ship east and north or none): far, on the way in, nearer, in the middle, at the ship
        let tower = t.items.iter().find(|i| i.kind == 7).expect("a component tower");
        let spots: [(&str, (f64, f64), f64, Option<(f64, f64)>); 6] = [
            ("far 2.4 km", (t.centre.0, t.centre.1 - 2400.0), 0.0, Some((410.0, 430.0))),
            ("800 m", (t.centre.0 + 100.0, t.centre.1 - 790.0), 0.0, Some((410.0, 430.0))),
            ("400 m", (t.centre.0 - 150.0, t.centre.1 - 370.0), 20.0, Some((410.0, 430.0))),
            ("inside", (-60.0, 90.0), 300.0, Some((410.0, 430.0))),
            ("at the ship", (150.0, -120.0), 45.0, Some((110.0, -140.0))),
            ("10 m from a tower", (tower.e + 6.0, tower.n - 8.0), 120.0, Some((tower.e + 60.0, tower.n - 30.0))),
        ];
        let mut canvas = tiny_skia::Pixmap::new(3090, 700).unwrap();
        canvas.fill(tiny_skia::Color::from_rgba8(30, 40, 60, 255));
        for (i, (name, (e, n), hd, ship)) in spots.iter().enumerate() {
            let mut l = List::new();
            let mut wp = Wp::blank(0); (wp.body, wp.lat, wp.lon, wp.note) = (body.into(), Some(clat), Some(clon), "Bear".into()); l.add(wp);
            let mut st = State::new(None, l);
            let (la, lo) = t.latlon(*e, *n);
            // (two readings so that there is a trail behind)
            let (la0, lo0) = t.latlon(*e - 8.0, *n - 12.0);
            for (a, o, d) in [(la0, lo0, *hd), (la, lo, *hd)] {
                st.feed(&json!({"BodyName": body, "PlanetRadius": 1_777_674.5, "Latitude": a, "Longitude": o, "Heading": d, "Altitude": 0}), (1 << 21) | (1 << 26));
            }
            st.guide = Some(st.list.items[0].id);
            st.ship = ship.map(|(se, sn)| Ship { body: body.into(), pos: t.latlon(se, sn), heading: if i == 4 { Some(70.0) } else { None } });
            let m = crate::waypoints::map::model(&tr, &st).expect("a map");
            let s = crate::hud::pieces::scale(h, 1.0);
            let pv: Vec<Value> = vec![json!("top"), json!(0.10)];
            let v0 = crate::hud::place::cursor_key(&pv).and_then(|_| crate::hud::place::start_of(&pv, w, h));
            let t0 = std::time::Instant::now();
            let n_paint = 5;
            let mut last = None;
            for _ in 0..n_paint { last = crate::hud::place::paint(&tr, &m, 0.0, 0.0, "#ff7100", (0.0, 0, 100, 100), Some(&pv), v0, s, w, h, false, 1.0, 190); }
            let ms = t0.elapsed().as_secs_f64() * 1000.0 / n_paint as f64;
            let p = last.expect("no picture");
            let items = m.get("site").map(|l| l["b"].as_array().map(|a| a.len()).unwrap_or(0) + l["i"].as_array().map(|a| a.len()).unwrap_or(0) + l["o"].as_array().map(|a| a.len()).unwrap_or(0) + l["p"].as_array().map(|a| a.len()).unwrap_or(0)).unwrap_or(0);
            eprintln!("waypoints site map {name}: {ms:.1} ms a painting, {} drawn site pieces, {}x{} px, range {}, info {}", items, p.pic.w, p.pic.h, m["range"], m["info"]);
            let src = tiny_skia::PixmapRef::from_bytes(&p.pic.rgba, p.pic.w, p.pic.h).unwrap();
            canvas.draw_pixmap(i as i32 * 508 + 4, 4, src, &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        canvas.save_png(out.join("waypoints_site.png")).unwrap();
    }
}
