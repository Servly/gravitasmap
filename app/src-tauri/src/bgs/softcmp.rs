//! BGS Watch: which of a few characters is this picture? Made for names that differ by one character (twins.rs), where the reader's own measure was not enough:
//! it lays a soft picture (small text, an upscaled or blurred screen) over SHARP shapes, and a soft 9 is then as near to an 8 as to a 9 (feedback 21).
//! Here the shapes are made as soft as the picture, may move by two points and may be brighter or darker. The softness that fits best is taken for all characters.
//! Only for the few rows in question: every character starts with its nearest shapes by the plain measure, so a whole list costs some milliseconds.
use super::glyphs::{CH, CW};
use super::tpl::{Templates, NPIX};

/// softness tried, in points of the 36 x 40 picture (a pixel of a 1080p name is about 2.5 points)
const SOFT: [f32; 7] = [0.0, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5];
/// the nearest shapes of a character that are tried
const NEAREST: usize = 24;
/// the height of the picture is off by up to a pixel of the screen: tried a little taller and a little shorter
const TALL: [f32; 3] = [1.0, 0.92, 1.08];
const MOVE: i64 = 2;

fn soften(m: &[f32], sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 { return m.to_vec(); }
    let r = (3.0 * sigma).ceil() as i64;
    let k: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = k.iter().sum();
    let pass = |a: &[f32], across: bool| -> Vec<f32> {
        let mut o = vec![0f32; NPIX];
        for y in 0..CH as i64 { for x in 0..CW as i64 {
            let mut v = 0.0;
            for i in -r..=r {
                let (yy, xx) = if across { (y, x + i) } else { (y + i, x) };
                if yy >= 0 && xx >= 0 && yy < CH as i64 && xx < CW as i64 { v += a[yy as usize * CW + xx as usize] * k[(i + r) as usize]; }
            }
            o[y as usize * CW + x as usize] = v / sum;
        } }
        o
    };
    pass(&pass(m, true), false)
}

/// the picture made taller or shorter around its middle
fn stretch(g: &[f32], k: f32) -> Vec<f32> {
    if k == 1.0 { return g.to_vec(); }
    let mid = (CH as f32 - 1.0) / 2.0;
    let mut o = vec![0f32; NPIX];
    for y in 0..CH {
        let sy = mid + (y as f32 - mid) / k;
        if sy < 0.0 || sy > (CH - 1) as f32 { continue; }
        let (a, t) = (sy as usize, sy.fract());
        let b = (a + 1).min(CH - 1);
        for x in 0..CW { o[y * CW + x] = g[a * CW + x] * (1.0 - t) + g[b * CW + x] * t; }
    }
    o
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut l = [0f32; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(p, q)| p * q).sum();
    for (p, q) in ca.zip(cb) { for i in 0..8 { l[i] += p[i] * q[i]; } }
    l.iter().sum::<f32>() + rest
}

/// 0 = the same shape, 1 = nothing in common, whatever the brightness; the best of all small moves
fn apart(g: &[f32], gg: f32, m: &[f32]) -> f32 {
    let (w, h) = (CW as i64, CH as i64);
    let mut most = 0f32;
    for dy in -MOVE..=MOVE { for dx in -MOVE..=MOVE {
        // one long row: what leaves at one side comes in at the other, the border of these pictures is empty
        let (x0, n) = ((dy * w + dx), w * h);
        let (a0, b0) = (x0.max(0), (-x0).max(0));
        let len = (n - x0.abs()) as usize;
        most = most.max(dot(&g[a0 as usize..a0 as usize + len], &m[b0 as usize..b0 as usize + len]));
    } }
    1.0 - most / (gg * dot(m, m)).sqrt().max(1.0)
}

/// For every character of `chars`: 0 = the one that fits best, near 1 = far from it. The distance between two of them says how sure the picture is, on sharp and on soft
/// pages alike. None when a character has no shape.
pub fn rank(base: &Templates, g: &(Vec<u8>, f32), chars: &[char]) -> Option<Vec<f32>> {
    let f = &base.name;
    let pic: Vec<f32> = g.0.iter().map(|&x| x as f32).collect();
    let mut near: Vec<Vec<Vec<f32>>> = Vec::new();
    for &c in chars {
        let mut v: Vec<(u32, usize)> = f.ch.iter().enumerate().filter(|(_, &x)| x as char == c).map(|(i, _)| {
            (f.canv[i * NPIX..(i + 1) * NPIX].iter().zip(&g.0).map(|(&a, &b)| { let d = a as i32 - b as i32; (d * d) as u32 }).sum::<u32>(), i)
        }).collect();
        if v.is_empty() { return None; }
        v.sort_unstable();
        near.push(v.iter().take(NEAREST).map(|&(_, i)| f.canv[i * NPIX..(i + 1) * NPIX].iter().map(|&x| x as f32).collect()).collect());
    }
    let pics: Vec<(Vec<f32>, f32)> = TALL.iter().map(|&k| { let p = stretch(&pic, k); let n = dot(&p, &p); (p, n) }).collect();
    let best = SOFT.iter().map(|&s| near.iter().map(|ms| ms.iter().map(|m| { let m = soften(m, s); pics.iter().map(|(p, n)| apart(p, *n, &m)).fold(1.0f32, f32::min) }).fold(1.0f32, f32::min)).collect::<Vec<f32>>())
        .min_by(|a, b| low(a).total_cmp(&low(b)))?;
    let l = low(&best);
    Some(best.iter().map(|&x| (x - l) / (x + l).max(0.001)).collect())
}

fn low(v: &[f32]) -> f32 { v.iter().copied().fold(1.0f32, f32::min) }

