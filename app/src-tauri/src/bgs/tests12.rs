//! The real pages (Burak's own screenshots, never in git), scaled, blurred, and at the sizes of other screens. One line per row, to compare two builds row by row:
//! put this file in both trees, run it with GV_DATA_ROOT, GV_NAMES and GV_DUMP, then compare the two dumps. SILENT = a name that differs from the full picture's name
//! and is not asked. It writes only the dump. Without GV_DUMP it says SKIP.
use super::gates::{build, Ctx, PageIn};
use super::imgops::Img;
use super::reader::read_screen;
use super::snap::norm;
const F: [&str; 8] = ["inbox/1080b", "inbox/2k", "inbox/4k", "inbox/NewSSs", "inbox/cyanidex", "inbox/cyanidex_new-bmp", "inbox/bgs/1080", "inbox/bgs/1440"];
fn root() -> std::path::PathBuf { std::env::var_os("GV_DATA_ROOT").unwrap().into() }
/// scaled to this height, with black bands at the sides up to this width (an ultrawide screen shows the 16:9 page in the middle)
fn screen(rgb: super::decode::Rgb, w: usize, h: usize) -> super::decode::Rgb {
    let r = super::train::rescale(&rgb, h as f64 / rgb.h as f64);
    if r.w >= w { return r; }
    let mut px = vec![0u8; w * r.h * 3];
    let left = (w - r.w) / 2;
    for y in 0..r.h { px[(y * w + left) * 3..(y * w + left + r.w) * 3].copy_from_slice(&r.px[y * r.w * 3..(y + 1) * r.w * 3]); }
    super::decode::Rgb { w, h: r.h, px }
}
#[test]
#[ignore]
fn screens() {
    run(&[("full", 1.0, 0.0), ("2560x1440", 0.0, 2560.1440), ("3440x1440", 0.0, 3440.1440), ("3840x2160", 0.0, 3840.2160)]);
}
#[test]
#[ignore]
fn variants() {
    run(&[("full", 1.0, 0.0), ("s0.9", 0.9, 0.0), ("s0.75", 0.75, 0.0), ("s0.667", 0.6667, 0.0), ("s0.5", 0.5, 0.0), ("s1.25", 1.25, 0.0), ("b0.7", 1.0, 0.7), ("b0.55", 1.0, 0.55), ("b0.45", 1.0, 0.45)]);
}
/// name, scale (0 = a screen size, given as width.height), blur (scaled down by this and up again)
fn run(vars: &[(&str, f64, f64)]) {
    if std::env::var_os("GV_DUMP").is_none() { println!("SKIP: no GV_DUMP"); return; }
    let t = super::tpl::bundled().unwrap();
    let known: Vec<String> = serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(std::env::var("GV_NAMES").unwrap()).unwrap()).unwrap()["names"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    let one = |d: &'static str| -> String {
        let mut o = String::new();
        let mut files: Vec<_> = std::fs::read_dir(root().join(d)).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "bmp" || x == "png")).collect();
        files.sort();
        for (si, fs) in files.chunks(8).enumerate() {
            let mut truth: std::collections::HashMap<(u32, usize), String> = Default::default(); let mut prev = None;
            for &(vn, sc, bl) in vars {
                let mut pages = Vec::new();
                for (i, f) in fs.iter().enumerate() {
                    let mut rgb = super::decode::decode_file(f).unwrap();
                    if sc == 0.0 { rgb = screen(rgb, bl as usize, (bl.fract() * 10000.0).round() as usize); } else if sc != 1.0 { rgb = super::train::rescale(&rgb, sc); }
                    if bl > 0.0 && sc > 0.0 { let (w, h) = (rgb.w, rgb.h); let s = super::train::rescale(&rgb, bl); let mut b = super::train::rescale(&s, 1.0 / bl); 
                        if b.w != w || b.h != h { let _ = h; } if b.w >= 100 { rgb = std::mem::replace(&mut b, super::decode::Rgb { w: 0, h: 0, px: vec![] }); } }
                    let Some(mut p) = read_screen(&Img::new(rgb), t) else { continue };
                    p.page = Some(i as u32 + 1);
                    pages.push(PageIn { file: format!("{i}"), taken: 1000 + i as i64, read: p });
                }
                if pages.is_empty() { o.push_str(&format!("S {d}#{si} {vn} none\n")); continue; }
                let p = build(pages, &Ctx { known: &known, prev: prev.as_ref(), jump_x10: 30 });
                let mut k: std::collections::HashMap<u32, usize> = Default::default();
                let (mut silent, mut wrong) = (0, 0);
                for c in &p.rows {
                    let n = k.entry(c.page).or_default(); let key = (c.page, *n); *n += 1;
                    if vn == "full" { truth.insert(key, c.system.clone()); }
                    let w = truth.get(&key).map_or(false, |x| norm(x) != norm(&c.system));
                    wrong += w as i32; silent += (w && !c.uncertain) as i32;
                    o.push_str(&format!("R {d}#{si} {vn} {} | {} | {} | {:?} | {} {} | {:?}{}\n", c.pos, c.read_name, c.system, c.inf_x10, c.state, c.uncertain, c.reasons, if w { if c.uncertain { " WRONG" } else { " SILENT" } } else { "" }));
                }
                o.push_str(&format!("S {d}#{si} {vn} rows {} doubts {} wrong {wrong} silent {silent} twinq {}\n", p.rows.len(), p.uncertain_rows, p.rows.iter().filter(|c| c.reasons.contains(&"name_twin")).count()));
                if vn == "full" { prev = Some(super::gates::snapshot_of(&p)); }
            }
        }
        o
    };
    let out: String = F.chunks(4).map(|ch| std::thread::scope(|s| { let one = &one; let h: Vec<_> = ch.iter().map(|d| s.spawn(move || one(d))).collect(); h.into_iter().map(|x| x.join().unwrap()).collect::<String>() })).collect();
    std::fs::write(std::env::var("GV_DUMP").unwrap(), out).unwrap();
}
