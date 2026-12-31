//! The QUICK painter for the Waypoints windows (compass, list, map). The shared painter in paint.rs draws a window 4 times as fine, warps it
//! with 16 samples a pixel and blurs the glow with a plain Gaussian: about 150 ms for the compass at size 1.5 on a 2560 x 1440 screen
//! (measured: drawing 6 ms, warp 41, blur 91). A position that is only a second old is not worth that, so these windows take this way:
//!  - a window that stands flat (the middle of the screen, the default) is drawn straight at its final size: no warp at all
//!  - a window on a side plane (perspective) is drawn twice as fine and warped with 4 samples a pixel
//!  - the glow is three box blurs, which together are a Gaussian of the same width, in a time that does not grow with the width
//! The picture has the very same box, place and look as the shared painter's (it is its replacement for these windows, not another style):
//! `where_the_numbers_are` and `the_quick_picture_matches_the_old_one` below say how close and how fast. paint.rs is not changed by this
//! (its output stays byte for byte what the parity tests know). GRAVITAS_WP_SLOW=1 in the environment (not in a Store build) paints these
//! windows the old way again, to compare by eye.
use super::paint::{face, over_glow, paint_of, rgb, scale_for, width_of, Picture};
use super::pieces::{Piece, Shape};
use super::planes::P2;
use ab_glyph::{Font, ScaleFont};
use tiny_skia::{FillRule, PathBuilder, Pixmap, Stroke, Transform};

/// (tests only) where the time of one quick painting goes: pieces drawn, bent, glow, over
#[cfg(test)]
thread_local! { static PH: std::cell::RefCell<(std::time::Instant, [f64; 4])> = std::cell::RefCell::new((std::time::Instant::now(), [0.0; 4])); }
#[cfg(test)]
fn lap(i: usize) { PH.with(|p| { let mut p = p.borrow_mut(); let n = std::time::Instant::now(); if i < 4 { p.1[i] += n.duration_since(p.0).as_secs_f64() * 1000.0; } p.0 = n; }) }
#[cfg(not(test))]
#[inline(always)]
fn lap(_i: usize) {}

/// The windows that take the quick way (the model's "kind").
pub fn wanted(kind: &str) -> bool { matches!(kind, "wpcompass" | "wplist" | "wpmap") && !slow() }

fn slow() -> bool {
    #[cfg(test)]
    { if let Some(v) = TEST_SLOW.with(|t| t.get()) { return v; } }
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| crate::devenv::var_os("GRAVITAS_WP_SLOW").is_some_and(|v| v != "0"))
}

#[cfg(test)]
thread_local! { static TEST_SLOW: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) }; }

/// How a canvas point goes into the pixmap: ((v - origin) * k + t) * ss.
#[derive(Clone, Copy)]
struct Map { x0: f64, y0: f64, kx: f64, ky: f64, tx: f64, ty: f64, ss: f64 }
impl Map {
    fn x(&self, v: f64) -> f64 { ((v - self.x0) * self.kx + self.tx) * self.ss }
    fn y(&self, v: f64) -> f64 { ((v - self.y0) * self.ky + self.ty) * self.ss }
}

/// The text of paint.rs's `draw_text`, through a `Map` (kept in step with it: the same lines, the same wrapping, the same kerning).
fn draw_text(pm: &mut Pixmap, m: &Map, p: &Shape, fallback: bool) {
    let Shape::Text { x, y, s, size, bold, wide, fill, anchor, wrap } = p else { return };
    let Some(col) = rgb(fill) else { return };
    if s.is_empty() { return; }
    let font = face(*bold, *wide, fallback);
    let px = super::font::tk_px(*size) * m.kx * m.ss;
    let mut lines: Vec<String> = Vec::new();
    for para in s.split('\n') {
        if *wrap <= 0.0 { lines.push(para.to_string()); continue; }
        let room = wrap * m.kx * m.ss;
        let mut cur = String::new();
        for word in para.split(' ') {
            let t = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && width_of(font, px, &t) > room { lines.push(std::mem::take(&mut cur)); cur = word.to_string(); } else { cur = t; }
        }
        lines.push(cur);
    }
    let sc = font.as_scaled(scale_for(font, px));
    let mut lh = (sc.ascent() - sc.descent()).ceil() as f64;
    if fallback {
        let own = face(*bold, false, false);
        let osc = own.as_scaled(scale_for(own, px));
        lh = lh.max((osc.ascent() - osc.descent()).ceil() as f64);
    }
    let (x, y) = (m.x(*x), m.y(*y));
    let total = lh * lines.len() as f64;
    let top = if anchor.starts_with('n') { y } else if anchor.starts_with('s') { y - total } else { y - total / 2.0 };
    for (n, line) in lines.iter().enumerate() {
        let w = width_of(font, px, line);
        let left = if *anchor == "center" || *anchor == "n" || *anchor == "s" { x - w / 2.0 } else if anchor.contains('e') { x - w } else { x };
        let base = top + n as f64 * lh + sc.ascent() as f64;
        let mut cx = left;
        let mut prev: Option<ab_glyph::GlyphId> = None;
        for ch in line.chars() {
            let id = sc.glyph_id(ch);
            if let Some(p) = prev { cx += sc.kern(p, id) as f64; }
            prev = Some(id);
            let g = id.with_scale_and_position(scale_for(font, px), ab_glyph::point(cx as f32, base as f32));
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, c| {
                    let (ix, iy) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if ix < 0 || iy < 0 || ix >= pm.width() as i32 || iy >= pm.height() as i32 || c <= 0.0 { return; }
                    let i = (iy as u32 * pm.width() + ix as u32) as usize * 4;
                    let d = pm.data_mut();
                    let a = (c.min(1.0) * 255.0) as u32;
                    for (k, v) in [col.0, col.1, col.2].iter().enumerate() {
                        d[i + k] = ((*v as u32 * a + d[i + k] as u32 * (255 - a)) / 255) as u8;
                    }
                    d[i + 3] = (a + d[i + 3] as u32 * (255 - a) / 255) as u8;
                });
            }
            cx += sc.h_advance(id) as f64;
        }
    }
}

/// The pieces (lines, polygons, texts) into `pm`. A hairline is never thinner than a quarter of an output pixel (as in the shared painter, where
/// the minimum was one pixel of the 4 times as fine picture).
fn draw_pieces(pm: &mut Pixmap, pieces: &[Piece], m: &Map, fallback: bool, ground_a: u8) {
    let t = Transform::identity();
    let thin = 0.25 * m.ss;
    for p in pieces.iter().filter(|p| !p.glow) {
        match &p.shape {
            Shape::Poly { pts, fill, outline, width, stipple } if pts.len() >= 6 => {
                let mut pb = PathBuilder::new();
                for (i, c) in pts.chunks(2).enumerate() {
                    let (px, py) = (m.x(c[0]) as f32, m.y(c[1]) as f32);
                    if i == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) }
                }
                pb.close();
                let Some(path) = pb.finish() else { continue };
                if let Some(c) = rgb(fill) { pm.fill_path(&path, &paint_of(c, if *stipple { ground_a } else { 255 }), FillRule::Winding, t, None); }
                if let Some(c) = rgb(outline) {
                    let st = Stroke { width: (width * m.kx * m.ss).max(thin) as f32, ..Stroke::default() };
                    pm.stroke_path(&path, &paint_of(c, 255), &st, t, None);
                }
            }
            Shape::Line { pts, fill, width } if pts.len() >= 4 => {
                let Some(c) = rgb(fill) else { continue };
                let mut pb = PathBuilder::new();
                pb.move_to(m.x(pts[0]) as f32, m.y(pts[1]) as f32);
                pb.line_to(m.x(pts[2]) as f32, m.y(pts[3]) as f32);
                let Some(path) = pb.finish() else { continue };
                let st = Stroke { width: (width * m.kx * m.ss).max(thin) as f32, ..Stroke::default() };
                pm.stroke_path(&path, &paint_of(c, 255), &st, t, None);
            }
            Shape::Text { .. } => draw_text(pm, m, &p.shape, fallback),
            _ => {} // (no picture inside these windows)
        }
    }
}

/// Box sizes (odd) whose three passes together are a Gaussian of `sigma` (the usual "boxes for Gauss" sums of variances).
fn box_sizes(sigma: f64) -> [usize; 3] {
    let n = 3.0;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = ideal.floor() as i64;
    if wl % 2 == 0 { wl -= 1; }
    let wl = wl.max(1);
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f64 - 4.0 * n * wl as f64 - 3.0 * n) / (-4.0 * wl as f64 - 4.0)).round().max(0.0) as i64;
    [0, 1, 2].map(|i| if i < m { wl as usize } else { wu as usize })
}

/// One box pass along the rows (zero outside the picture, as the Gaussian of the shared painter reads it).
fn box_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let inv = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &src[y * w * 4..(y + 1) * w * 4];
        let out = &mut dst[y * w * 4..(y + 1) * w * 4];
        if row.iter().all(|v| *v == 0) { out.fill(0); continue; }
        let mut sum = [0i32; 4];
        for x in 0..=r.min(w - 1) { for c in 0..4 { sum[c] += row[x * 4 + c] as i32; } }
        for x in 0..w {
            for c in 0..4 { out[x * 4 + c] = (sum[c] as f32 * inv + 0.5) as u8; }
            let a = x + r + 1;
            if a < w { for c in 0..4 { sum[c] += row[a * 4 + c] as i32; } }
            if x >= r { let d = x - r; for c in 0..4 { sum[c] -= row[d * 4 + c] as i32; } }
        }
    }
}

/// One box pass down the columns, a whole row at a time (the sums of every column are kept side by side).
fn box_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let inv = 1.0 / (2 * r + 1) as f32;
    let n = w * 4;
    let mut sum = vec![0i32; n];
    for y in 0..=r.min(h - 1) { for (s, v) in sum.iter_mut().zip(&src[y * n..(y + 1) * n]) { *s += *v as i32; } }
    for y in 0..h {
        for (o, s) in dst[y * n..(y + 1) * n].iter_mut().zip(&sum) { *o = (*s as f32 * inv + 0.5) as u8; }
        let a = y + r + 1;
        if a < h { for (s, v) in sum.iter_mut().zip(&src[a * n..(a + 1) * n]) { *s += *v as i32; } }
        if y >= r { let d = y - r; for (s, v) in sum.iter_mut().zip(&src[d * n..(d + 1) * n]) { *s -= *v as i32; } }
    }
}

/// `rgba` blurred (a Gaussian of `sigma` as three box blurs).
fn soft(rgba: &mut Vec<u8>, w: usize, h: usize, sigma: f64) {
    if w == 0 || h == 0 { return; }
    let mut tmp = vec![0u8; rgba.len()];
    for sz in box_sizes(sigma) {
        let r = (sz - 1) / 2;
        box_h(rgba, &mut tmp, w, h, r);
        box_v(&tmp, rgba, w, h, r);
    }
}

/// The picture over its soft glow (a blurred copy at 80 %). The blur is smooth, so it is worked out at a coarser size (the picture brought down by
/// `f` a side, blurred with a sigma that much smaller, and brought back up while it is laid under the picture): the same glow, in a fraction of the time.
fn glow_under(small: &[u8], ow: usize, oh: usize, sigma: f64) -> Vec<u8> {
    let mut f = 1usize;
    while f < 8 && sigma / (f * 2) as f64 >= 1.0 { f *= 2; }
    if f == 1 {
        let mut glow = small.to_vec();
        soft(&mut glow, ow, oh, sigma);
        for v in glow.iter_mut() { *v = (*v as f32 * 0.8) as u8; }
        lap(2);
        over_glow(small, &mut glow);
        lap(3);
        return glow;
    }
    let (dw, dh) = ((ow + f - 1) / f, (oh + f - 1) / f);
    let mut d = vec![0u8; dw * dh * 4];
    let k = 1.0 / (f * f) as f32;
    for y in 0..dh {
        for x in 0..dw {
            let mut acc = [0u32; 4];
            for yy in y * f..((y + 1) * f).min(oh) {
                let row = &small[(yy * ow + x * f) * 4..(yy * ow + ((x + 1) * f).min(ow)) * 4];
                for px in row.chunks_exact(4) { for c in 0..4 { acc[c] += px[c] as u32; } }
            }
            for c in 0..4 { d[(y * dw + x) * 4 + c] = (acc[c] as f32 * k + 0.5) as u8; }
        }
    }
    soft(&mut d, dw, dh, sigma / f as f64);
    lap(2);
    // back up, bilinear, laid under the picture on the way
    let mut out = vec![0u8; ow * oh * 4];
    let mut tmp = vec![0f32; dw * 4];
    let at = |i: usize, n: usize, f: usize| -> (usize, usize, f32) { let p = (i as f32 + 0.5) / f as f32 - 0.5; let i0 = p.floor().max(0.0) as usize; let i1 = (i0 + 1).min(n - 1); (i0.min(n - 1), i1, (p - i0 as f32).clamp(0.0, 1.0)) };
    let cols: Vec<(usize, usize, f32)> = (0..ow).map(|x| at(x, dw, f)).collect();
    for y in 0..oh {
        let (y0, y1, wy) = at(y, dh, f);
        for (i, t) in tmp.iter_mut().enumerate() { *t = d[y0 * dw * 4 + i] as f32 * (1.0 - wy) + d[y1 * dw * 4 + i] as f32 * wy; }
        for (x, (x0, x1, wx)) in cols.iter().enumerate() {
            let o = (y * ow + x) * 4;
            let a = small[o + 3] as u32;
            for c in 0..4 {
                let g = ((tmp[x0 * 4 + c] * (1.0 - wx) + tmp[x1 * 4 + c] * wx) * 0.8) as u8;
                out[o + c] = (small[o + c] as u32 + g as u32 * (255 - a) / 255).min(255) as u8;
            }
        }
    }
    lap(3);
    out
}

fn is_flat(d: &[P2; 4]) -> bool {
    let e = 1e-6;
    (d[0].1 - d[1].1).abs() < e && (d[2].1 - d[3].1).abs() < e && (d[0].0 - d[3].0).abs() < e && (d[1].0 - d[2].0).abs() < e && d[1].0 > d[0].0 && d[3].1 > d[0].1
}

/// One window as a picture, the quick way (see the top of this file). Arguments as paint.rs's `picture_with`.
pub fn picture(pieces: &[Piece], b: (f64, f64, f64, f64), dst: &[P2; 4], s: f64, fallback: bool, ground_a: u8) -> Option<Picture> {
    if super::paint::too_big(b, 2.0, dst, s) { return None; }
    let (x0, y0) = (b.0 - 2.0, b.1 - 2.0);
    let (w, h) = ((b.2 - x0 + 3.0) as u32, (b.3 - y0 + 3.0) as u32);
    let pad = (4.0 * s).round().max(2.0) as i64;
    let minx = dst.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    let miny = dst.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let maxx = dst.iter().map(|p| p.0).fold(f64::MIN, f64::max);
    let maxy = dst.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let (ox, oy) = (minx.trunc() as i64 - pad, miny.trunc() as i64 - pad);
    let (ow, oh) = ((maxx.trunc() as i64 - ox + pad + 2).max(1) as usize, (maxy.trunc() as i64 - oy + pad + 2).max(1) as usize);
    if (ow * oh) > 40_000_000 || w == 0 || h == 0 { return None; }
    lap(9);
    let small: Vec<u8> = if is_flat(dst) {
        // straight at its final size: the canvas's box (and its 2 + 3 px round it) shrinks onto dst, as the old picture came down onto it
        let m = Map { x0, y0, kx: (dst[1].0 - dst[0].0) / w as f64, ky: (dst[3].1 - dst[0].1) / h as f64, tx: dst[0].0 - ox as f64, ty: dst[0].1 - oy as f64, ss: 1.0 };
        let mut pm = Pixmap::new(ow as u32, oh as u32)?;
        draw_pieces(&mut pm, pieces, &m, fallback, ground_a);
        lap(0);
        pm.take()
    } else {
        // on a side plane: drawn twice as fine, then bent onto dst with 4 samples a pixel
        const SW: usize = 2;
        let m = Map { x0, y0, kx: 1.0, ky: 1.0, tx: 0.0, ty: 0.0, ss: SW as f64 };
        let mut pm = Pixmap::new(w * SW as u32, h * SW as u32)?;
        draw_pieces(&mut pm, pieces, &m, fallback, ground_a);
        lap(0);
        let (sw, sh) = (pm.width() as f64, pm.height() as f64);
        let d4: Vec<P2> = dst.iter().map(|p| ((p.0 - ox as f64) * SW as f64, (p.1 - oy as f64) * SW as f64)).collect();
        let inv = super::planes::homography(&d4, &[(0.0, 0.0), (sw, 0.0), (sw, sh), (0.0, sh)])?;
        let src = pm.data();
        let (swi, shi) = (pm.width() as i64, pm.height() as i64);
        let px = |x: i64, y: i64, c: usize| -> f32 { if x < 0 || y < 0 || x >= swi || y >= shi { 0.0 } else { src[((y * swi + x) as usize) * 4 + c] as f32 } };
        // which 8 x 8 blocks hold anything (a pixel whose neighbourhood is empty is empty)
        const BLK: i64 = 8;
        let (bw, bh) = ((swi + BLK - 1) / BLK, (shi + BLK - 1) / BLK);
        let mut busy = vec![false; (bw * bh) as usize];
        for y in 0..shi {
            let row = &src[(y * swi * 4) as usize..((y + 1) * swi * 4) as usize];
            for bx in 0..bw {
                if busy[(y / BLK * bw + bx) as usize] { continue; }
                let (a, z) = ((bx * BLK * 4) as usize, (((bx + 1) * BLK).min(swi) * 4) as usize);
                if row[a..z].iter().skip(3).step_by(4).any(|v| *v != 0) { busy[(y / BLK * bw + bx) as usize] = true; }
            }
        }
        // (a block is "near" when it or one of its 8 neighbours is busy: worked out once, not for every pixel)
        let mut near = vec![false; busy.len()];
        for by in 0..bh { for bx in 0..bw {
            if !busy[(by * bw + bx) as usize] { continue; }
            for yy in by - 1..=by + 1 { for xx in bx - 1..=bx + 1 { if xx >= 0 && yy >= 0 && xx < bw && yy < bh { near[(yy * bw + xx) as usize] = true; } } }
        } }
        let near_busy = |u: f64, v: f64| -> bool {
            let (bx, by) = ((u / BLK as f64).floor() as i64, (v / BLK as f64).floor() as i64);
            bx >= 0 && by >= 0 && bx < bw && by < bh && near[(by * bw + bx) as usize]
        };
        // one bilinear sample at the middle of each output pixel: on a picture twice as fine it takes in the 2 x 2 texels the pixel covers
        let mut small = vec![0u8; ow * oh * 4];
        for y in 0..oh {
            let sy = (y * SW) as f64 + SW as f64 / 2.0;
            let (nu, nv, nd) = (inv[1] * sy + inv[2], inv[4] * sy + inv[5], inv[7] * sy + inv[8]); // (the row's part of the bend)
            for x in 0..ow {
                let sx = (x * SW) as f64 + SW as f64 / 2.0;
                let d = inv[6] * sx + nd;
                let (u, v) = ((inv[0] * sx + nu) / d, (inv[3] * sx + nv) / d);
                if !near_busy(u, v) { continue; }
                let (u, v) = (u - 0.5, v - 0.5);
                let (iu, iv) = (u.floor() as i64, v.floor() as i64);
                let (fu, fv) = ((u - iu as f64) as f32, (v - iv as f64) as f32);
                let (w00, w10, w01, w11) = ((1.0 - fu) * (1.0 - fv), fu * (1.0 - fv), (1.0 - fu) * fv, fu * fv);
                let o = (y * ow + x) * 4;
                if iu >= 0 && iv >= 0 && iu + 1 < swi && iv + 1 < shi {
                    let a = ((iv * swi + iu) * 4) as usize;
                    let b = a + (swi * 4) as usize;
                    for c in 0..4 { small[o + c] = (src[a + c] as f32 * w00 + src[a + 4 + c] as f32 * w10 + src[b + c] as f32 * w01 + src[b + 4 + c] as f32 * w11 + 0.5) as u8; }
                } else {
                    for c in 0..4 { small[o + c] = (px(iu, iv, c) * w00 + px(iu + 1, iv, c) * w10 + px(iu, iv + 1, c) * w01 + px(iu + 1, iv + 1, c) * w11 + 0.5) as u8; }
                }
            }
        }
        lap(1);
        small
    };
    // the soft glow round the lines and letters: a blurred copy at 80 %, the picture over it
    let rgba = glow_under(&small, ow, oh, (2.6 * s).max(1.2));
    Some(Picture { w: ow as u32, h: oh as u32, x: ox as i32, y: oy as i32, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::I18n;
    use serde_json::{json, Value};

    #[test]
    fn three_boxes_make_a_gaussian_of_the_same_width() {
        // a tall 3 px wide stripe blurred: along a middle row the spread (standard deviation) of the result is the sigma asked for
        for sigma in [1.2, 2.6, 3.9, 5.2, 7.8] {
            let (w, h) = (121usize, 401usize);
            let mut img = vec![0u8; w * h * 4];
            for y in 0..h { for x in 59..=61 { img[(y * w + x) * 4 + 3] = 255; } }
            soft(&mut img, w, h, sigma);
            let row: Vec<f64> = (0..w).map(|x| img[(200 * w + x) * 4 + 3] as f64).collect();
            let tot: f64 = row.iter().sum();
            let var: f64 = row.iter().enumerate().map(|(x, v)| v * (x as f64 - 60.0).powi(2)).sum::<f64>() / tot;
            let got = (var - 2.0 / 3.0).max(0.0).sqrt(); // (the stripe's own spread is 2/3)
            assert!((got - sigma).abs() < 0.1 * sigma + 0.1, "sigma {sigma}: got {got}");
        }
    }

    fn timed(f: &mut dyn FnMut()) -> f64 { f(); let t = std::time::Instant::now(); for _ in 0..5 { f(); } t.elapsed().as_secs_f64() * 1000.0 / 5.0 }

    /// The old painting and the quick one of the same windows: how close they are (largest and mean difference per channel over the picture)
    /// and how long each takes, at three sizes, flat and on a side plane. Also writes research/app-golden/out/waypoints_quick.png: the old
    /// picture, the quick one and their difference (x 4) side by side on a dark screen, to look at.
    #[test]
    fn the_quick_picture_matches_the_old_one() {
        let out = crate::host::parity::golden_dir().join("../out");
        let _ = std::fs::create_dir_all(&out);
        let (w, h) = (2560.0, 1440.0);
        let tr = I18n::new("en");
        let mut sheet = tiny_skia::Pixmap::new(1700, 3300).unwrap();
        sheet.fill(tiny_skia::Color::from_rgba8(30, 40, 60, 255));
        let mut row = 0i32;
        for (where_, place) in [("flat", json!(["top", 0.30])), ("left plane", json!(["plane", "comms", 0, 0])), ("right plane", json!(["plane", "info", 0, 0]))] {
            for scale in [1.0, 1.5, 2.0] {
                let s = crate::hud::pieces::scale(h, scale);
                for (name, m) in [("compass", crate::waypoints::card::sample_compass(&tr)), ("list", crate::waypoints::card::sample_list(&tr))] {
                    let pv: Vec<Value> = place.as_array().unwrap().clone();
                    let v0 = crate::hud::place::cursor_key(&pv).and_then(|_| crate::hud::place::start_of(&pv, w, h));
                    let mut go = |slow: bool| { TEST_SLOW.with(|t| t.set(Some(slow))); crate::hud::place::paint(&tr, &m, 0.0, 0.0, "#ff7100", (0.0, 0, 100, 100), Some(&pv), v0, s, w, h, false, 1.0, 190) };
                    let old = go(true).expect("old");
                    let new = go(false).expect("new");
                    let t_old = timed(&mut || { let _ = go(true); });
                    let t_new = timed(&mut || { let _ = go(false); });
                    TEST_SLOW.with(|t| t.set(None));
                    assert_eq!((old.pic.w, old.pic.h, old.pic.x, old.pic.y), (new.pic.w, new.pic.h, new.pic.x, new.pic.y), "same box");
                    let (mut mx, mut sum, mut n) = (0i32, 0u64, 0u64);
                    for (a, b) in old.pic.rgba.iter().zip(&new.pic.rgba) { let d = (*a as i32 - *b as i32).abs(); mx = mx.max(d); sum += d as u64; n += 1; }
                    eprintln!("quick {where_} {name} size {scale}: old {t_old:.1} ms, quick {t_new:.1} ms ({:.1}x), picture {}x{}, difference: largest {mx}, mean {:.2} of 255", t_old / t_new.max(0.01), new.pic.w, new.pic.h, sum as f64 / n as f64);
                    assert!(mean_ok(sum as f64 / n as f64), "{where_} {name} {scale}: mean difference {}", sum as f64 / n as f64);
                    if scale == 1.5 {
                        let pw = old.pic.w as i32;
                        let diff: Vec<u8> = old.pic.rgba.chunks(4).zip(new.pic.rgba.chunks(4)).flat_map(|(a, b)| { let d = |i: usize| ((a[i] as i32 - b[i] as i32).abs() * 4).min(255) as u8; let al = d(3).max(d(0)).max(d(1)).max(d(2)); [al, al, al, 255] }).collect();
                        for (n, px) in [&old.pic.rgba, &new.pic.rgba, &diff].iter().enumerate() {
                            let src = tiny_skia::PixmapRef::from_bytes(px, old.pic.w, old.pic.h).unwrap();
                            sheet.draw_pixmap(n as i32 * (pw + 8), row, src, &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                        }
                        row += old.pic.h as i32 + 8;
                    }
                }
            }
        }
        sheet.save_png(out.join("waypoints_quick.png")).unwrap();
    }

    /// Where the quick painting's time goes (drawing, bending, glow, laying over), flat and bent, at the default size and 1.5 times.
    #[test]
    fn where_the_numbers_are() {
        let (w, h) = (2560.0, 1440.0);
        let tr = I18n::new("en");
        TEST_SLOW.with(|t| t.set(Some(false)));
        for (where_, place) in [("flat", json!(["top", 0.30])), ("left plane", json!(["plane", "comms", 0, 0]))] {
            for scale in [1.0, 1.5] {
                let s = crate::hud::pieces::scale(h, scale);
                for (name, m) in [("compass", crate::waypoints::card::sample_compass(&tr)), ("list", crate::waypoints::card::sample_list(&tr))] {
                    let pv: Vec<Value> = place.as_array().unwrap().clone();
                    let v0 = crate::hud::place::cursor_key(&pv).and_then(|_| crate::hud::place::start_of(&pv, w, h));
                    let go = || { let _ = crate::hud::place::paint(&tr, &m, 0.0, 0.0, "#ff7100", (0.0, 0, 100, 100), Some(&pv), v0, s, w, h, false, 1.0, 190); };
                    go();
                    PH.with(|p| p.borrow_mut().1 = [0.0; 4]);
                    let t = std::time::Instant::now();
                    for _ in 0..10 { go(); }
                    let all = t.elapsed().as_secs_f64() * 100.0;
                    let p = PH.with(|p| p.borrow().1);
                    eprintln!("numbers {where_} {name} size {scale}: {all:.1} ms in all (the model, the pieces and the layout included): drawn {:.1}, bent {:.1}, glow {:.1}, over {:.1}", p[0] / 10.0, p[1] / 10.0, p[2] / 10.0, p[3] / 10.0);
                }
            }
        }
        TEST_SLOW.with(|t| t.set(None));
    }

    fn mean_ok(mean: f64) -> bool { mean < 3.0 }
}
