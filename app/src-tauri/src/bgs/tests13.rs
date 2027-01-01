//! Feedback 21 (1 Jan 2027): BGS Watch asked about look-alike names though the pictures were clear. Measured on the owner's own pages (GV_DATA_ROOT, GV_NAMES).
use super::{gates::*, imgops::Img, reader::read_screen, snap::norm, tpl::*};
const SETS: [&str; 7] = ["inbox/2k-0101", "inbox/1080-0101", "inbox/1080b", "inbox/NewSSs", "inbox/cyanidex", "inbox/cyanidex_new-bmp", "inbox/bgs/1080"];
/// made worse: 1 = as it is, else scaled down by this and up again
const SOFT: [f64; 4] = [1.0, 0.85, 0.75, 0.65];
/// the 1080p copies of the 2K pages: the 2K pages say what is right
fn truth_of(d: &'static str) -> &'static str { if d == "inbox/1080-0101" { "inbox/2k-0101" } else { d } }
fn known() -> Vec<String> {
    let mut k = super::tests9::local_names().unwrap();
    for p in pages("inbox/2k-0101", 1.0, bundled().unwrap()).into_iter().flatten() { for r in p.read.rows {
        if r.name_margin > 0.05 && !k.iter().any(|n| super::snap::lev(&norm(n), &norm(&r.name)) <= 1) { println!("NEW {}", r.name); k.push(r.name.clone()); }
    } }
    k
}
fn pages(d: &str, soft: f64, t: &Templates) -> Vec<Vec<PageIn>> {
    let mut fs: Vec<_> = std::fs::read_dir(super::train::root().join(d)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().map_or(false, |x| x == "bmp" || x == "png")).collect();
    fs.sort();
    fs.chunks(8).map(|c| std::thread::scope(|s| {
        let h: Vec<_> = c.iter().enumerate().map(|(i, f)| s.spawn(move || {
            let mut rgb = super::decode::decode_file(f).unwrap();
            if soft < 1.0 { let (w, h) = (rgb.w as f64, rgb.h as f64); let b = super::train::rescale(&rgb, soft); rgb = super::train::rescale(&b, (w / b.w as f64).max(h / b.h as f64)); }
            read_screen(&Img::new(rgb), t).map(|mut p| { p.page = Some(i as u32 + 1); PageIn { file: format!("{i}"), taken: 1000 + i as i64, read: p } })
        })).collect();
        h.into_iter().filter_map(|x| x.join().unwrap()).collect()
    })).collect()
}
/// one line a set: rows, questions, wrong names, wrong names shown as sure. With and without a last snapshot.
#[test]
#[ignore]
fn questions() {
    let t = bundled().unwrap();
    let kn = known();
    for d in SETS {
        let truth: Vec<_> = pages(truth_of(d), 1.0, t).into_iter().map(|p| build(p, &Ctx { known: &kn, prev: None, jump_x10: 30 })).collect();
        for soft in SOFT { for (i, p) in pages(d, soft, t).into_iter().enumerate() {
            let prev = snapshot_of(&truth[i]);
            for (w, pv) in [("new", None), ("same", Some(&prev))] {
                let copy: Vec<PageIn> = p.iter().map(|x| PageIn { file: x.file.clone(), taken: x.taken, read: x.read.clone() }).collect();
                let r = build(copy, &Ctx { known: &kn, prev: pv, jump_x10: 30 });
                if r.rows.len() != truth[i].rows.len() { println!("Q {d}#{i} {soft} {w} ROWS {} of {}", r.rows.len(), truth[i].rows.len()); continue; }
                let bad: Vec<_> = r.rows.iter().zip(&truth[i].rows).filter(|(a, b)| norm(&a.system) != norm(&b.system)).collect();
                let asked: Vec<String> = r.rows.iter().filter(|c| !c.twins.is_empty()).map(|c| c.system.replace("Col 285 Sector ", "")).collect();
                println!("Q {d}#{i} {soft} {w} rows {} doubts {} asked {:?} wrong {} silent {}", r.rows.len(), r.uncertain_rows, asked, bad.len(), bad.iter().filter(|(a, _)| !a.uncertain).count());
            }
        } }
    }
}
/// Every real digit at the end of a name: how far is it from being taken for a look-alike, measured by softcmp.rs (GV_DUMP)
#[test]
#[ignore]
fn compare_ways() {
    let t = bundled().unwrap();
    let kn = known();
    let alike = ['6', '8', '9', '0', '3', '5'];
    let out: Vec<String> = std::thread::scope(|s| { let kn = &kn; let hs: Vec<_> = SETS.iter().flat_map(|d| SOFT.iter().map(move |q| (*d, *q))).map(|(d, q)| s.spawn(move || {
        let mut o = Vec::new();
        for (p, tr) in pages(d, q, t).into_iter().zip(pages(truth_of(d), 1.0, t)) {
            let tr = build(tr, &Ctx { known: kn, prev: None, jump_x10: 30 });
            let rows: Vec<_> = p.iter().flat_map(|x| &x.read.rows).collect();
            if rows.len() != tr.rows.len() { continue; }
            for (r, c) in rows.iter().zip(&tr.rows) {
                let want = norm(&c.system).chars().last().unwrap();
                if !alike.contains(&want) || !norm(&c.system).contains('-') { continue; }
                let Some(g) = r.name_glyphs.last() else { continue };
                let v = super::softcmp::rank(t, g, &alike).unwrap(); let wi = alike.iter().position(|x| *x == want).unwrap();
                for (k, x) in alike.iter().enumerate().filter(|x| *x.1 != want) { o.push(format!("W rel {q} {d} {want}{x} {:.4} {}", v[k] - v[wi], norm(&c.system).replace(' ', "_"))); }
            }
        }
        o
    })).collect(); hs.into_iter().flat_map(|h| h.join().unwrap()).collect() });
    std::fs::write(std::env::var("GV_DUMP").unwrap(), out.join("\n")).unwrap();
}
/// the rows that are still in doubt, and why
#[test]
#[ignore]
fn doubts() {
    let t = bundled().unwrap(); let kn = known();
    for (d, s) in [("inbox/2k-0101", 1.0), ("inbox/1080-0101", 1.0), ("inbox/1080-0101", 0.85), ("inbox/1080-0101", 0.75), ("inbox/NewSSs", 0.85), ("inbox/cyanidex", 0.75)] {
        let t0 = std::time::Instant::now();
        for p in pages(d, s, t) { let t1 = t0.elapsed(); let r = build(p, &Ctx { known: &kn, prev: None, jump_x10: 30 }); println!("== {d} {s} read {t1:?} decided {:?} issues {:?}", t0.elapsed() - t1, r.issues.iter().map(|i| &i.code).collect::<Vec<_>>());
            for c in r.rows.iter().filter(|c| c.uncertain) { println!("   {} read {:?} as {:?} {} {:?} {:?}", c.pos, c.read_name, c.system, c.name_state, c.inf_x10, c.reasons); } }
    }
}
