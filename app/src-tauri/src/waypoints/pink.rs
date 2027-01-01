//! MINING: a screenshot from above (F10) corrects the edge the player drove (feedback 22, Jan 2027). The game draws the area of a location with a thin pink
//! dashed line. It is looked for in the picture, its inside becomes an outline, and the driven edge says how big a pixel is, which way the picture is turned
//! and where it lies. The picture is opened for reading only, worked on in memory, never kept, copied or sent.
//! Nothing is guessed: no closed line, or an outline that does not lie on the driven edge, is an answer of its own and the drawn edge stays.
use crate::bgs::decode::Rgb;

type P = (f64, f64);

/// The picture's pinkness, (red + blue) / 2 - green, made smaller to at most `most` wide (mean of the pixels that fall together).
fn pinkness(p: &Rgb, most: usize) -> (usize, usize, Vec<f32>) {
    let f = (p.w as f64 / most as f64).max(1.0);
    let (w, h) = ((p.w as f64 / f) as usize, (p.h as f64 / f) as usize);
    let mut v = vec![0f32; w * h];
    for y in 0..h {
        let (y0, y1) = ((y as f64 * f) as usize, (((y + 1) as f64 * f) as usize).min(p.h));
        for x in 0..w {
            let (x0, x1) = ((x as f64 * f) as usize, (((x + 1) as f64 * f) as usize).min(p.w));
            let (mut s, mut n) = (0i64, 0i64);
            for yy in y0..y1.max(y0 + 1) { for xx in x0..x1.max(x0 + 1) { let i = (yy * p.w + xx) * 3; s += p.px[i] as i64 + p.px[i + 2] as i64 - 2 * p.px[i + 1] as i64; n += 2; } }
            v[y * w + x] = s as f32 / n as f32;
        }
    }
    (w, h, v)
}

/// The mean of a square of (2r + 1) pixels round each one.
fn mean(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |src: &[f32], n: usize, lines: usize, step: usize, jump: usize| {
        let mut out = vec![0f32; src.len()];
        for l in 0..lines {
            let at = |i: usize| l * jump + i * step;
            let (mut s, mut c) = (0f64, 0usize);
            for i in 0..r.min(n) { s += src[at(i)] as f64; c += 1; }
            for i in 0..n {
                if i + r < n { s += src[at(i + r)] as f64; c += 1; }
                if i > r { s -= src[at(i - r - 1)] as f64; c -= 1; }
                out[at(i)] = (s / c as f64) as f32;
            }
        }
        out
    };
    let a = pass(v, w, h, 1, w);
    pass(&a, h, w, w, 1)
}

const WAYS: usize = 16;
const HALF: i64 = 8;
/// How much each pixel stands on a thin pink line, in noise widths: the best of 16 directions, so a dashed line stands out of a speckled ground.
fn lines(v: &[f32], w: usize, h: usize) -> Vec<f32> {
    let (fine, wide) = (mean(v, w, h, 1), mean(v, w, h, 10));
    let d: Vec<f32> = fine.iter().zip(&wide).map(|(a, b)| a - b).collect();
    let mut best = vec![f32::MIN; w * h];
    let m = HALF as usize;
    if w <= 2 * m || h <= 2 * m { return vec![0.0; w * h]; }
    let rows: Vec<Vec<isize>> = (0..WAYS).map(|t| {
        let a = t as f64 * std::f64::consts::PI / WAYS as f64;
        (-HALF..=HALF).map(|q| (q as f64 * a.sin()).round() as isize * w as isize + (q as f64 * a.cos()).round() as isize).collect()
    }).collect();
    for y in m..h - m { for x in m..w - m {
        let i = (y * w + x) as isize;
        let mut b = f32::MIN;
        for r in &rows { let s: f32 = r.iter().map(|o| d[(i + o) as usize]).sum(); if s > b { b = s; } }
        best[i as usize] = b / (2 * HALF + 1) as f32;
    } }
    let mut s: Vec<f32> = best.iter().copied().filter(|x| *x > f32::MIN).step_by(7).collect();
    s.sort_by(f32::total_cmp);
    let mid = s[s.len() / 2];
    let mut e: Vec<f32> = s.iter().map(|x| (x - mid).abs()).collect();
    e.sort_by(f32::total_cmp);
    let sd = (e[e.len() / 2] * 1.48).max(0.05);
    best.iter().map(|x| if *x > f32::MIN { (x - mid) / sd } else { 0.0 }).collect()
}

/// The parts of a mask that hang together (8 neighbours, or 4), each as its pixels.
fn parts(m: &[bool], w: usize, h: usize, eight: bool) -> Vec<Vec<usize>> {
    let mut seen = vec![false; m.len()];
    let mut out = Vec::new();
    for s in 0..m.len() {
        if !m[s] || seen[s] { continue; }
        seen[s] = true;
        let mut p = vec![s];
        let mut k = 0;
        while k < p.len() {
            let (x, y) = ((p[k] % w) as i64, (p[k] / w) as i64);
            k += 1;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().take(if eight { 8 } else { 4 }) {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= w as i64 || b >= h as i64 { continue; }
                let i = b as usize * w + a as usize;
                if m[i] && !seen[i] { seen[i] = true; p.push(i); }
            }
        }
        out.push(p);
    }
    out
}

/// A mask grown by `r` pixels (a round brush), by the distance to the nearest set pixel (two passes, steps of 3 and 4).
fn grow(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let mut d: Vec<u32> = m.iter().map(|x| if *x { 0 } else { 1 << 20 }).collect();
    let mut step = |i: usize, x: usize, y: usize, s: i64| {
        let mut b = d[i];
        for (dx, dy, c) in [(-1i64, 0i64, 3u32), (0, -1, 3), (-1, -1, 4), (1, -1, 4)] {
            let (a, e) = (x as i64 + dx * s, y as i64 + dy * s);
            if a >= 0 && e >= 0 && a < w as i64 && e < h as i64 { b = b.min(d[e as usize * w + a as usize] + c); }
        }
        d[i] = b;
    };
    for y in 0..h { for x in 0..w { step(y * w + x, x, y, 1); } }
    for y in (0..h).rev() { for x in (0..w).rev() { step(y * w + x, x, y, -1); } }
    d.iter().map(|x| *x <= 3 * r as u32).collect()
}

/// The biggest thing the lines close in, without the thin bits that hang on it. None: nothing is closed in, or it is a speck or nearly the whole picture.
fn closed_in(line: &[bool], w: usize, h: usize, r: usize) -> Option<Vec<bool>> {
    let d = grow(line, w, h, r);
    let free: Vec<bool> = d.iter().map(|x| !x).collect();
    let mut out = vec![false; w * h];
    for p in parts(&free, w, h, false) { if p.iter().any(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1) { for i in p { out[i] = true; } } }
    // (smaller by the brush and a bit more: a wheel track that hangs on the line falls off, then it gets that bit back)
    let core: Vec<bool> = grow(&out, w, h, r + 4).iter().map(|x| !x).collect();
    let big = parts(&core, w, h, false).into_iter().max_by_key(Vec::len)?;
    let mut m = vec![false; w * h];
    for i in big { m[i] = true; }
    let m = grow(&m, w, h, 3);
    let n = m.iter().filter(|x| **x).count();
    (n * 100 > w * h && n * 100 < 85 * w * h).then_some(m)
}

/// The outer outline of a mask that is one piece: the corners of its pixels, all the way round.
fn outline(m: &[bool], w: usize, h: usize) -> Vec<P> {
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && m[y as usize * w + x as usize];
    let Some(s) = m.iter().position(|x| *x) else { return Vec::new() };
    let (sx, sy) = ((s % w) as i64, (s / w) as i64);
    let (mut x, mut y, mut d) = (sx, sy, 0usize); // (on the corner, the mask on the right hand: 0 right, 1 down, 2 left, 3 up)
    let mut out = Vec::new();
    loop {
        out.push((x as f64, y as f64));
        let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][d];
        x += dx;
        y += dy;
        // the two pixels ahead: left and right of the way
        let (l, r) = match d { 0 => ((x, y - 1), (x, y)), 1 => ((x, y), (x - 1, y)), 2 => ((x - 1, y), (x - 1, y - 1)), _ => ((x - 1, y - 1), (x, y - 1)) };
        if on(l.0, l.1) { d = (d + 3) % 4; } else if !on(r.0, r.1) { d = (d + 1) % 4; }
        if ((x, y) == (sx, sy) && d == 0) || out.len() > 4 * (w + h) * 8 { return out; }
    }
}

/// The outline of the pink area in a picture, in pixels of a picture at most 2000 wide, x to the right and y UP.
pub fn find(p: &Rgb) -> Option<Vec<P>> {
    let (w, h, v) = pinkness(p, 2000);
    if w < 100 || h < 100 { return None; }
    let z = lines(&v, w, h);
    for (hi, lo) in [(9.0f32, 5.0f32), (7.0, 4.0), (6.0, 3.5)] {
        let m: Vec<bool> = z.iter().map(|x| *x > lo).collect();
        let mut line = vec![false; w * h];
        for q in parts(&m, w, h, true) { if q.len() >= 60 && q.iter().any(|i| z[*i] >= hi) { for i in q { line[i] = true; } } }
        for r in [1, 3, 6, 10] {
            if let Some(a) = closed_in(&line, w, h, r) { return Some(outline(&a, w, h).into_iter().map(|q| (q.0, -q.1)).collect()); }
        }
    }
    None
}

// ------------------------------------------------------------------------------------------------ one outline on the other

fn size(p: &[P]) -> (f64, P) {
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    for i in 0..p.len() { let (b, c) = (p[i], p[(i + 1) % p.len()]); let k = b.0 * c.1 - c.0 * b.1; a += k; x += (b.0 + c.0) * k; y += (b.1 + c.1) * k; }
    if a.abs() < 1e-9 { return (0.0, p.first().copied().unwrap_or((0.0, 0.0))); }
    (a.abs() / 2.0, (x / (3.0 * a), y / (3.0 * a)))
}
/// `n` points at even steps along a closed line.
fn even(p: &[P], n: usize) -> Vec<P> {
    let l: Vec<f64> = (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); (a.0 - b.0).hypot(a.1 - b.1) }).collect();
    let step = l.iter().sum::<f64>() / n as f64;
    let (mut i, mut at) = (0, 0.0);
    (0..n).map(|k| {
        let want = k as f64 * step;
        while i + 1 < p.len() && at + l[i] < want { at += l[i]; i += 1; }
        let t = if l[i] > 0.0 { ((want - at) / l[i]).clamp(0.0, 1.0) } else { 0.0 };
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }).collect()
}
/// Mean distance of points to a closed line, each counted to `cap` at most (a lobe the player drove past must not pull the rest away).
fn off(q: &[P], line: &[P], cap: f64) -> f64 {
    let c2 = cap * cap;
    q.iter().map(|p| {
        let mut b = c2;
        for i in 0..line.len() {
            let (a, e) = (line[i], line[(i + 1) % line.len()]);
            let (dx, dy) = (e.0 - a.0, e.1 - a.1);
            let l = dx * dx + dy * dy;
            let t = if l > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
            b = b.min((p.0 - a.0 - dx * t).powi(2) + (p.1 - a.1 - dy * t).powi(2));
        }
        b.sqrt()
    }).sum::<f64>() / q.len() as f64
}
fn inside(p: P, l: &[P]) -> bool {
    let mut c = false;
    for i in 0..l.len() { let (a, b) = (l[i], l[(i + 1) % l.len()]); if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 { c = !c; } }
    c
}
/// How much of two areas is common to both, 0 to 1.
fn common(a: &[P], b: &[P]) -> f64 {
    let all = || a.iter().chain(b);
    let (x0, x1) = all().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0)));
    let (y0, y1) = all().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
    let (mut both, mut any) = (0, 0);
    for i in 0..70 { for j in 0..70 {
        let p = (x0 + (x1 - x0) * (i as f64 + 0.5) / 70.0, y0 + (y1 - y0) * (j as f64 + 0.5) / 70.0);
        let (q, r) = (inside(p, a), inside(p, b));
        both += (q && r) as i32;
        any += (q || r) as i32;
    } }
    both as f64 / any.max(1) as f64
}

/// The picture's outline laid on the driven one (metres, east and north): turned, made bigger or smaller and moved, never mirrored.
/// The second: how well they lie on each other, 0 to 1 (the part they have in common).
pub fn lay(pic: &[P], driven: &[P]) -> Option<(Vec<P>, f64)> {
    if pic.len() < 3 || driven.len() < 3 { return None; }
    let ((ap, cp), (ad, cd)) = (size(pic), size(driven));
    if ap <= 0.0 || ad <= 0.0 { return None; }
    let (s0, cap) = ((ad / ap).sqrt(), ad.sqrt() * 0.16);
    let (p, d) = (even(pic, 120), even(driven, 120));
    let put = |v: &[f64; 4], l: &[P]| -> Vec<P> { let (s, c) = v[1].sin_cos(); l.iter().map(|q| { let (x, y) = ((q.0 - cp.0) * v[0] * s0, (q.1 - cp.1) * v[0] * s0); (x * c - y * s + cd.0 + v[2], x * s + y * c + cd.1 + v[3]) }).collect() };
    let cost = |v: &[f64; 4]| { if !(0.5..=2.0).contains(&v[0]) { return f64::MAX; } let q = put(v, &p); off(&q, &d, cap) + off(&d, &q, cap) };
    let mut first: Vec<(f64, [f64; 4])> = (0..72).flat_map(|k| [0.92, 1.0, 1.1].map(|s| [s, k as f64 * std::f64::consts::PI / 36.0, 0.0, 0.0])).map(|v| (cost(&v), v)).collect();
    first.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = (f64::MAX, [1.0, 0.0, 0.0, 0.0]);
    for (c, v) in first.into_iter().take(8) {
        // smaller and smaller steps in each of the four, as long as it gets better
        let (mut c, mut v) = (c, v);
        let mut step = [0.06, 0.08, ad.sqrt() * 0.05, ad.sqrt() * 0.05];
        for _ in 0..60 {
            let was = c;
            for i in 0..4 { for g in [1.0, -1.0] { let mut u = v; u[i] += step[i] * g; let e = cost(&u); if e < c { c = e; v = u; break; } } }
            if c >= was { for s in &mut step { *s *= 0.5; } if step[1] < 0.001 { break; } }
        }
        if c < best.0 { best = (c, v); }
    }
    let q = put(&best.1, pic);
    let m = common(&put(&best.1, &even(pic, 300)), driven);
    Some((q, m))
}

/// This much of the two areas must be common, else the picture is of another place (or the edge was driven far from the line).
pub const GOOD: f64 = 0.75;

/// The corrected outline of a driven one: latitude and longitude, and how well they agree. Err: "line" (no closed pink line in it), "fit" (not this area).
pub fn correct(pic: &Rgb, driven: &[P], radius: f64) -> Result<(Vec<P>, f64), &'static str> {
    let line = find(pic).ok_or("line")?;
    let o = *driven.first().ok_or("fit")?;
    let (k, c) = (radius.to_radians(), o.0.to_radians().cos().max(1e-9));
    let flat: Vec<P> = driven.iter().map(|p| (((p.1 - o.1 + 540.0).rem_euclid(360.0) - 180.0) * k * c, (p.0 - o.0) * k)).collect();
    let (q, m) = lay(&line, &flat).ok_or("fit")?;
    if m < GOOD { return Err("fit"); }
    let ll: Vec<P> = q.iter().map(|p| (o.0 + p.1 / k, (o.1 + p.0 / (k * c) + 540.0).rem_euclid(360.0) - 180.0)).collect();
    Ok((super::shape::thin(&ll, radius, true, 200), m))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// An area of joined circles on speckled ground, its line dashed (without `line`: bare ground), seen from above and turned; and the edge somebody drove round it, metres.
    fn scene(turn: f64, line: bool) -> (Rgb, Vec<P>) {
        let c = [(0.0, 0.0, 40.0), (45.0, 12.0, 30.0), (-38.0, -25.0, 26.0), (10.0, -45.0, 22.0), (-10.0, 48.0, 14.0)];
        let (w, h, m) = (1600usize, 900usize, 5.0);
        let (s, k) = f64::sin_cos(turn);
        let mut px = vec![0u8; w * h * 3];
        let mut r = 12345u32;
        for y in 0..h { for x in 0..w {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (r >> 27) as f64 - 16.0;
            let (a, b) = ((x as f64 - 800.0) / m, (450.0 - y as f64) / m);
            let (e, o) = (a * k + b * s, b * k - a * s);
            let d = c.iter().map(|q| (e - q.0).hypot(o - q.1) - q.2).fold(f64::MAX, f64::min);
            let dash = (o.atan2(e) * 90.0).sin() > -0.6;
            let on = line && d.abs() < 0.25 && dash;
            let (q, g, u) = if on { (190.0, 110.0, 180.0) } else if line && d < 0.0 { (150.0, 122.0, 88.0) } else { (160.0, 140.0, 85.0) };
            for (i, t) in [q, g, u].into_iter().enumerate() { px[(y * w + x) * 3 + i] = (t + n).clamp(0.0, 255.0) as u8; }
        } }
        // (driven 3 m inside, wobbling, one corner every 8 degrees)
        let edge = (0..45).map(|i| { let a = i as f64 * 8f64.to_radians(); let mut t = 120.0; while c.iter().all(|q| (t * a.cos() - q.0).hypot(t * a.sin() - q.1) > q.2) { t -= 0.5; } let t = t - 3.0 + 1.5 * (i as f64 * 1.7).sin(); (t * a.cos(), t * a.sin()) }).collect();
        (Rgb { w, h, px }, edge)
    }
    #[test]
    fn a_picture_from_above_gives_the_true_area_whatever_way_it_is_turned() {
        let r = 1.2e6;
        let k = f64::to_radians(r);
        for turn in [0.0, 0.8, 2.5, 4.4] {
            let (p, e) = scene(turn, true);
            let ll: Vec<P> = e.iter().map(|q| (30.0 + q.1 / k, 179.9999 + q.0 / (k * 30f64.to_radians().cos()))).collect();
            let (q, m) = correct(&p, &ll, r).unwrap_or_else(|w| panic!("{turn}: {w}"));
            let a = super::super::shape::area_m2(r, &q).unwrap();
            println!("turn {turn}: common {m:.3}, area {a:.0}, points {}", q.len());
            assert!(m > 0.85 && q.iter().all(|p| p.1.abs() > 179.9));
        }
    }
    #[test]
    fn no_line_and_another_area_are_said_and_nothing_is_made_up() {
        let (p, e) = scene(0.3, false);
        let ll = |e: &[P]| -> Vec<P> { e.iter().map(|q| (q.1 / 20000.0, q.0 / 20000.0)).collect() };
        assert_eq!(correct(&p, &ll(&e), 20000f64.to_degrees()).unwrap_err(), "line");
        let (p, _) = scene(0.3, true);
        assert_eq!(correct(&p, &ll(&[(0.0, 0.0), (400.0, 0.0), (400.0, 20.0), (0.0, 20.0)]), 20000f64.to_degrees()).unwrap_err(), "fit");
    }
    /// His own pair of pictures (research/, this computer only).
    #[test]
    fn the_real_picture_lies_on_the_edge_that_was_driven() {
        let Some(f) = std::env::var_os("GV_PINK") else { return };
        let p = crate::bgs::decode::decode_file(std::path::Path::new(&f)).unwrap();
        let v = [(412, 197), (428, 203), (438, 216), (512, 226), (542, 239), (555, 249), (570, 272), (577, 322), (571, 340), (560, 355), (540, 393), (528, 403), (512, 407), (491, 402), (481, 397), (469, 371), (433, 337), (426, 335), (400, 341), (378, 333), (355, 339), (343, 334), (337, 326), (335, 310), (347, 292), (349, 263), (359, 245), (373, 232), (381, 231), (391, 215), (393, 206)];
        let d: Vec<P> = v.iter().map(|q| (q.0 as f64 * 40.0 / 77.0, -q.1 as f64 * 40.0 / 77.0)).collect();
        let t = std::time::Instant::now();
        let l = find(&p).expect("the line");
        let t1 = t.elapsed();
        let (q, m) = lay(&l, &d).unwrap();
        println!("line {t1:?}, all {:?}, common {m:.3}, area {:.0} of driven {:.0}", t.elapsed(), size(&q).0, size(&d).0);
        println!("PTS {:?}", even(&q, 150).iter().map(|p| [(p.0 * 10.0).round() / 10.0, (p.1 * 10.0).round() / 10.0]).collect::<Vec<_>>());
        assert!(m > 0.85);
    }
}
