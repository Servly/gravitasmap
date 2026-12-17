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
    // north
    let north = num_of(m, "north");
    let (n1, n2) = (on_circle(cx, cc, pr, north), on_circle(cx, cc, pr - 13.0 * s, north));
    cv.g_line(n1.0, n1.1, n2.0, n2.1, &c.hi, 2.0 * s);
    let nl = on_circle(cx, cc, pr - 24.0 * s, north);
    cv.g_text(nl.0, nl.1, "N", 11.0 * s, &c.hi, &c.glow, true, "center", 0.0, false);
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
    // the places (the guided one is drawn over the line)
    const DIA: [(f64, f64); 4] = [(0.0, -5.0), (5.0, 0.0), (0.0, 5.0), (-5.0, 0.0)];
    let mut guide: Option<(f64, f64)> = None;
    for u in m.get("pl").and_then(Value::as_array).into_iter().flatten() {
        let Some(p) = at(u) else { continue };
        if u.get(2).and_then(Value::as_i64) == Some(1) { guide = Some(p); continue; }
        cv.poly(turned(&DIA, 0.0, p.0, p.1, 0.85 * s), "", &c.dim, 1.2 * s, false);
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
        cv.poly(ring_at(g, ar, 28), "", ink, 1.5 * s, false);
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
    cv.g_line(x, by + 2.0 * s, x + w * 0.35, by + 2.0 * s, &c.faint, 1.0);
    cv.g_ground(first, s, &c.line, &c.faint);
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
}
