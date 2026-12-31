//! BGS Watch, twins: known systems whose names differ by one character (C12-6 and C12-8). Feedback row 14.
use super::imgops::Img;
use super::reader::read_screen;
use super::snap::norm;

pub(super) const FOLDERS: [&str; 8] = ["inbox/1080b", "inbox/2k", "inbox/4k", "inbox/NewSSs", "inbox/cyanidex", "inbox/cyanidex_new-bmp", "inbox/bgs/1080", "inbox/bgs/1440"];

#[test]
#[ignore]
fn measure_twin_margins() {
    let t = super::tpl::bundled().unwrap();
    let known: Vec<String> = serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(std::env::var("GV_NAMES").unwrap()).unwrap()).unwrap()["names"].as_array().unwrap().iter().map(|x| norm(x.as_str().unwrap())).collect();
    for dir in FOLDERS {
        let mut files: Vec<_> = std::fs::read_dir(super::train::root().join(dir)).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.sort();
        for f in files {
            let img = Img::new(super::decode::decode_file(&f).unwrap());
            let sc = super::reader::segment_screen(&img).unwrap();
            let p = read_screen(&img, t).unwrap();
            for (r, s) in p.rows.iter().zip(&sc.rows) {
                let hits = super::snap::snap_all(&[r.name.clone()], &known);
                let k = match hits[0] { super::snap::Hit::Exact(k) | super::snap::Hit::Near(k, _) => k, _ => { println!("NOHIT {dir} {:?}", r.name); continue } };
                let a: Vec<char> = known[k].chars().filter(|c| *c != ' ').collect();
                let g = &s.name.as_ref().unwrap().glyphs;
                for o in &known {
                    let b: Vec<char> = o.chars().filter(|c| *c != ' ').collect();
                    if a.len() != b.len() { continue; }
                    let d: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
                    if d.len() != 1 { continue; }
                    if g.len() != a.len() { println!("LEN {dir} {:?} {} glyphs", r.name, g.len()); continue; }
                    let c = t.name.costs(&g[d[0]], super::tpl::WIDTH_W_NAME);
                    let c2 = t.name.costs_shift(&g[d[0]], super::tpl::WIDTH_W_NAME);
                    let q = |c: &Vec<(char, f32)>, x: char| c.iter().find(|z| z.0 == x).map_or(9.0, |z| z.1);
                    println!("M {dir} {} {} | {}{} {:.3} own {:.3} shift {:.3} own {:.3} rowmargin {:.3} exact {}", known[k], o, a[d[0]], b[d[0]], q(&c, b[d[0]]) - q(&c, a[d[0]]), q(&c, a[d[0]]), q(&c2, b[d[0]]) - q(&c2, a[d[0]]), q(&c2, a[d[0]]), r.name_margin, norm(&r.name) == known[k]);
                }
            }
        }
    }
}

/// GV_NAMES = a copy of bgs_names.json (never the live file)
pub(super) fn local_names() -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var_os("GV_NAMES")?).ok()?).ok()?;
    Some(v["names"].as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect())
}

/// the pages of one folder, NewSSs (two scans) as two sets
pub(super) fn sets_of(dir: &str, t: &super::tpl::Templates) -> Vec<(String, Vec<super::gates::PageIn>)> {
    let Ok(rd) = std::fs::read_dir(super::train::root().join(dir)) else { eprintln!("SKIPPED: {dir}"); return vec![] };
    let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "bmp" || x == "png")).collect();
    files.sort();
    let mut out: Vec<(String, Vec<super::gates::PageIn>)> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if i % 8 == 0 { out.push((format!("{dir}#{}", i / 8), Vec::new())); }
        let Ok(rgb) = super::decode::decode_file(f) else { continue };
        let Some(mut p) = read_screen(&Img::new(rgb), t) else { println!("no list: {}", f.display()); continue };
        if p.page.is_none() { p.page = Some(i as u32 % 8 + 1); }
        out.last_mut().unwrap().1.push(super::gates::PageIn { file: f.file_name().unwrap().to_string_lossy().into_owned(), taken: 1000 + i as i64 * 10, read: p });
    }
    out
}

/// Every row AFTER the gates of all page sets to GV_DUMP, so that two builds can be compared line by line: with the known list, without it, and with the last snapshot GV_PREV.
#[test]
#[ignore]
fn dump_all_proposals() {
    let t = super::tpl::bundled().unwrap();
    let known = local_names().expect("GV_NAMES");
    let prev: Option<super::model::Snapshot> = std::env::var_os("GV_PREV").and_then(|p| serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok());
    let res: Vec<_> = std::thread::scope(|s| { let h: Vec<_> = FOLDERS.iter().map(|d| s.spawn(move || sets_of(d, t))).collect(); h.into_iter().flat_map(|x| x.join().unwrap()).collect() });
    let mut s = String::new();
    for (name, pages) in &res {
        for (mode, k, pv) in [("list", &known[..], None), ("nolist", &[][..], None), ("prev", &known[..], prev.as_ref())] {
            let ins = pages.iter().map(|x| super::gates::PageIn { file: x.file.clone(), taken: x.taken, read: x.read.clone() }).collect();
            let p = super::gates::build(ins, &super::gates::Ctx { known: k, prev: pv, jump_x10: 30 });
            s.push_str(&format!("{name} {mode} rows {} doubts {} issues {:?}\n", p.rows.len(), p.uncertain_rows, p.issues.iter().map(|i| i.code).collect::<Vec<_>>()));
            for c in &p.rows { s.push_str(&format!("{name} {mode} {} | {} | {} | {:?} | {} {} {} | {:?}\n", c.pos, c.read_name, c.system, c.inf_x10, c.name_state, c.state, c.uncertain, c.reasons)); }
        }
    }
    std::fs::write(std::env::var("GV_DUMP").expect("GV_DUMP"), s).unwrap();
}

// ---------------------------------------------------------------- the rules (made-up values, no pictures needed)

use super::gates::{build, Ctx, PageIn};
use super::model::{Proposal, Snapshot, StoredRow};
use super::reader::{PageRead, RowRead};
use super::tpl::Templates;

const COL: &str = "Col 285 Sector AG-E ";

fn snap_of(rows: &[(&str, i32)]) -> Snapshot {
    Snapshot { rows: rows.iter().map(|(n, v)| StoredRow { system: n.to_string(), inf_x10: Some(*v), confirmed: true, conf: 1.0, ..Default::default() }).collect(), ..Default::default() }
}

/// the canvas between two characters: 0 = the first, 1 = the second
fn blend(t: &Templates, a: char, b: char, k: f32) -> (Vec<u8>, f32) {
    let ex = |c: char| { let i = t.name.ch.iter().position(|&x| x == c as u8).unwrap(); (t.name.canv[i * super::tpl::NPIX..(i + 1) * super::tpl::NPIX].to_vec(), t.name.w[i]) };
    let ((ca, wa), (cb, wb)) = (ex(a), ex(b));
    (ca.iter().zip(&cb).map(|(&x, &y)| (x as f32 * (1.0 - k) + y as f32 * k).round() as u8).collect(), wa * (1.0 - k) + wb * k)
}

/// A row as the reader gives it. `misread` = (place in the name counted from the end, 0 = last, the character it is taken for): the picture there is 55 % the other one.
fn read_row(t: &Templates, name: &str, x10: i32, misread: Option<(usize, char)>) -> RowRead {
    let up: Vec<char> = norm(name).chars().collect();
    let (mut text, mut gl) = (String::new(), Vec::new());
    for (i, &c) in up.iter().enumerate() {
        if c == ' ' { text.push(' '); continue; }
        match misread { Some((e, o)) if up.len() - 1 - i == e => { text.push(o); gl.push(blend(t, c, o, 0.55)); } _ => { text.push(c); gl.push(blend(t, c, c, 0.0)); } }
    }
    RowRead { name: text, name_cost: 0.1, name_margin: if misread.is_some() { 0.03 } else { 0.15 }, name_glyphs: gl, inf: format!("{}.{}%", x10 / 10, x10 % 10), inf_cost: 0.1, inf_margin: 0.5, inf_x10: Some(x10), inf_agree: true, ..Default::default() }
}

fn run(rows: Vec<RowRead>, known: &[String], prev: Option<&Snapshot>) -> Proposal {
    let n = rows.len() as u32;
    let p = PageIn { file: "p".into(), taken: 1000, read: PageRead { page: Some(1), pages: Some(1), systems: Some(n), rows, width: 1920, height: 1080 } };
    build(vec![p], &Ctx { known, prev, jump_x10: 30 })
}

/// every row has its true name, or both rows of a wrong pair are marked for the player. Gives back "right" or "asked".
fn right_or_asked(p: &Proposal, truth: &[String], what: &str) -> &'static str {
    let mut asked = false;
    for (c, t) in p.rows.iter().zip(truth) {
        if norm(&c.system) != norm(t) { assert!(c.uncertain, "SILENT SWAP {what}: row {} is {t}, it became {} ({:?})", c.pos, c.system, c.reasons); asked = true; }
        asked |= c.uncertain;
    }
    if asked { "asked" } else { "right" }
}

/// THE player's case: C12-6 is 61.5, C12-8 is 60.2, one digit misread or both.
#[test]
fn twins_with_a_misread_digit_never_change_places_in_silence() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["c12-6", "c12-8", "c12-4"].iter().map(|x| format!("{COL}{x}")).collect();
    let v = [615, 602, 595];
    let prev = snap_of(&[(&names[0], 615), (&names[1], 602), (&names[2], 595)]);
    for (what, m) in [("none", [None, None]), ("6 as 8", [Some((0, '8')), None]), ("8 as 6", [None, Some((0, '6'))]), ("both", [Some((0, '8')), Some((0, '6'))])] {
        for glyphs in [true, false] {
            for pv in [None, Some(&prev)] {
                let mut rows = vec![read_row(t, &names[0], v[0], m[0]), read_row(t, &names[1], v[1], m[1]), read_row(t, &names[2], v[2], None)];
                if !glyphs { for r in rows.iter_mut() { r.name_glyphs.clear(); } }
                if !glyphs && pv.is_none() && what == "both" { continue; }   // two clear texts and nothing to compare with: nobody can see it
                let p = run(rows, &names, pv);
                let r = right_or_asked(&p, &names, &format!("{what}, pictures {glyphs}, last snapshot {}", pv.is_some()));
                assert!(p.rows.iter().zip(v).all(|(c, x)| c.inf_x10 == Some(x)), "a value is never moved or changed");
                assert!(!p.rows[2].uncertain, "the third system is not touched");
                if what == "none" { assert_eq!(r, "right", "a clear reading of both is no doubt"); }
            }
        }
    }
}

/// The joint margin of every pair of twins on all page sets (truth: the names the gates give, they agree in all nine sets), also on worse copies of the pages.
/// GV_BLUR = "0.7" shrinks every page to 70 % and back, GV_NOISE = grey levels of noise.
#[test]
#[ignore]
fn measure_pair_margins() {
    let t = super::tpl::bundled().unwrap();
    let known = local_names().unwrap();
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let (blur, noise) = (env("GV_BLUR"), env("GV_NOISE"));
    // GV_POISON: the shapes hold one real 6 (C12-6 of the friend's pages) kept as an 8, as an older version learned it from a swapped name
    let mut wrong_shape = Templates::default();
    if std::env::var_os("GV_POISON").is_some() {
        for (_, pages) in sets_of("inbox/cyanidex_new-bmp", t) { for r in pages.iter().flat_map(|p| &p.read.rows).filter(|r| r.name.ends_with("AG-E C12-6")) { let g = r.name_glyphs.last().unwrap(); super::learn::add(&mut wrong_shape, super::tpl::FontKind::Name, '8', g.1, &g.0); } }
        assert_eq!(wrong_shape.count(), 1);
        assert_eq!(super::learn::without_swapped_digits(t, wrong_shape.clone()).count(), 0, "the repair at the start of a scan leaves it out");
    }
    let bad_t = &super::learn::merged(t, &wrong_shape);
    let one = |d: &'static str| -> String {
        let mut o = String::new();
        let mut files: Vec<_> = std::fs::read_dir(super::train::root().join(d)).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.sort();
        for (si, fs) in files.chunks(8).enumerate() {
            let (mut good, mut bad) = (Vec::new(), Vec::new());
            for (i, f) in fs.iter().enumerate() {
                let rgb = super::decode::decode_file(f).unwrap();
                let mut w = super::decode::Rgb { w: rgb.w, h: rgb.h, px: rgb.px.clone() };
                if blur > 0.0 {
                    let (sw, sh) = ((w.w as f64 * blur) as usize, (w.h as f64 * blur) as usize);
                    for c in 0..3 {
                        let pl: Vec<f32> = w.px.iter().skip(c).step_by(3).map(|&x| x as f32).collect();
                        let small = super::imgops::resize(&pl, w.w, w.h, sw, sh, true);
                        let back = super::imgops::resize(&small, sw, sh, w.w, w.h, false);
                        for (k, v) in back.iter().enumerate() { w.px[k * 3 + c] = v.round().clamp(0.0, 255.0) as u8; }
                    }
                }
                if noise > 0.0 { let mut s = 12345u32 + i as u32; for v in w.px.iter_mut() { s ^= s << 13; s ^= s >> 17; s ^= s << 5; *v = (*v as f64 + ((s % 2001) as f64 / 1000.0 - 1.0) * noise).clamp(0.0, 255.0) as u8; } }
                for (img, tp, out) in [(rgb, t, &mut good), (w, bad_t, &mut bad)] {
                    let Some(mut p) = read_screen(&Img::new(img), tp) else { continue };
                    p.page = Some(i as u32 + 1);
                    out.push(PageIn { file: format!("{i}"), taken: 1000 + i as i64, read: p });
                }
            }
            let a = build(good, &Ctx { known: &known, prev: None, jump_x10: 30 });
            let b = build(bad, &Ctx { known: &known, prev: None, jump_x10: 30 });
            if a.rows.len() != b.rows.len() { o.push_str(&format!("ROWS {d} {} {}\n", a.rows.len(), b.rows.len())); continue; }
            let (mut wrong, mut silent, mut asked) = (0, 0, 0);
            for (x, y) in a.rows.iter().zip(&b.rows) { let w = x.system != y.system; wrong += w as i32; silent += (w && !y.uncertain) as i32; asked += y.reasons.contains(&"name_twin") as i32;
                if w { o.push_str(&format!("WRONG {d} {} -> {} read {} unc {}\n", x.system, y.system, y.read_name, y.uncertain)); } }
            o.push_str(&format!("SET {d}#{si} wrong names {wrong}, silent {silent}, asked as twins {asked}, doubts {}\n", b.uncertain_rows));
            for i in 0..a.rows.len() { for j in i + 1..a.rows.len() {
                let (n, m): (Vec<char>, Vec<char>) = (norm(&a.rows[i].system).chars().collect(), norm(&a.rows[j].system).chars().collect());
                let Some(p) = super::twins::twin_place(&n, &m) else { continue };
                let at = n[..p].iter().filter(|c| **c != ' ').count();
                let ci = super::twins::costs_at(&b.rows[i], &norm(&a.rows[i].system), at, &[n[p], m[p]], t);
                let cj = super::twins::costs_at(&b.rows[j], &norm(&a.rows[j].system), at, &[n[p], m[p]], t);
                let mis = (norm(&b.rows[i].read_name) != norm(&a.rows[i].system)) as u8 + (norm(&b.rows[j].read_name) != norm(&a.rows[j].system)) as u8;
                o.push_str(&format!("P {d} {} {}{} joint {:.3} ratio {:.3} = {:.3} + {:.3} misread {mis}\n", a.rows[i].system, n[p], m[p], ci[1] + cj[0] - ci[0] - cj[1], (ci[1] + cj[0] - ci[0] - cj[1]) / (ci[0] + cj[1]).max(0.001), ci[1] - ci[0], cj[0] - cj[1]));
            } }
        }
        o
    };
    let out: String = std::thread::scope(|s| { let one = &one; let h: Vec<_> = FOLDERS.iter().map(|d| s.spawn(move || one(d))).collect(); h.into_iter().map(|x| x.join().unwrap()).collect() });
    std::fs::write(std::env::var("GV_DUMP").unwrap(), out).unwrap();
}

/// system names of the same kinds as a real list (public galaxy names), with groups of two, three and four twins
fn a_list() -> Vec<String> {
    match local_names() { Some(n) => n, None => ["AG-E c12-4", "AG-E c12-6", "AG-E c12-8", "CR-J b23-5", "CR-J b23-6", "CR-J b23-8", "WN-M b22-1", "WN-M b22-6", "WN-M b22-8", "WN-M b22-9", "UE-N b21-0", "UE-N b21-6",
        "KJ-G c11-3", "KJ-G c11-6", "BB-E c12-9", "BR-E c12-9", "DR-J b23-5"].iter().map(|x| format!("Col 285 Sector {x}")).chain(["Serra".to_string(), "HIP 95718".to_string()]).collect() }
}

/// Every pair of twins of the whole list: the character misread in the first, in the second, in both, with the pictures (55 % the other character), in both orders of the list.
#[test]
fn every_pair_of_twins_of_a_list_comes_out_right_or_asked() {
    let t = super::tpl::bundled().unwrap();
    let names = a_list();
    let (mut pairs, mut right, mut asked) = (0, 0, 0);
    for i in 0..names.len() { for j in 0..names.len() {
        if i == j { continue; }
        let (a, b): (Vec<char>, Vec<char>) = (norm(&names[i]).chars().collect(), norm(&names[j]).chars().collect());
        let Some(p) = super::twins::twin_place(&a, &b) else { continue };
        pairs += 1;
        // the pair and the rest of its neighbourhood, row i first
        let mut list = vec![names[i].clone(), names[j].clone()];
        list.extend(names.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, n)| n.clone()));
        let val = |k: usize| 700 - 7 * k as i32;
        let prev = snap_of(&list.iter().enumerate().map(|(k, n)| (n.as_str(), val(k))).collect::<Vec<_>>());
        let e = a.len() - 1 - p;
        for m in [[Some((e, b[p])), None], [None, Some((e, a[p]))], [Some((e, b[p])), Some((e, a[p]))]] {
            for pv in [None, Some(&prev)] {
                let rows = list.iter().enumerate().map(|(k, n)| read_row(t, n, val(k), if k < 2 { m[k] } else { None })).collect();
                match right_or_asked(&run(rows, &list, pv), &list, &format!("{} / {} {m:?} last snapshot {}", names[i], names[j], pv.is_some())) { "right" => right += 1, _ => asked += 1 }
            }
        }
    } }
    println!("{pairs} ordered pairs, {right} right, {asked} asked");
    assert!(pairs >= 20);
}

/// a hyphen lost in the picture moves every place in the name: the right character is still compared
#[test]
fn a_lost_hyphen_does_not_hide_the_twin() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["c12-6", "c12-8"].iter().map(|x| format!("{COL}{x}")).collect();
    for both in [false, true] {
        let mut a = read_row(t, &names[0], 615, Some((0, '8')));
        let mut b = read_row(t, &names[1], 602, None);
        for r in if both { vec![&mut a, &mut b] } else { vec![&mut a] } {
            let i = r.name.chars().filter(|c| *c != ' ').position(|c| c == '-').unwrap();
            r.name_glyphs.remove(i);
            r.name = r.name.replacen('-', " ", 1);
        }
        let p = run(vec![a, b], &names, None);
        right_or_asked(&p, &names, "lost hyphen");
    }
}

/// the last snapshot holds the swap itself (saved by an older version): it must not decide anything
#[test]
fn a_swapped_last_snapshot_never_renames_a_clear_reading() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["c12-6", "c12-8"].iter().map(|x| format!("{COL}{x}")).collect();
    let bad = snap_of(&[(&names[0], 602), (&names[1], 615)]);
    let p = run(vec![read_row(t, &names[0], 615, None), read_row(t, &names[1], 602, None)], &names, Some(&bad));
    assert_eq!((p.rows[0].system.as_str(), p.rows[1].system.as_str()), (names[0].as_str(), names[1].as_str()), "the names stay as the pictures say");
    assert!(p.rows.iter().all(|c| c.uncertain && c.twins.len() == 1), "the values changed places: the player is asked");
    assert_eq!((p.rows[0].twins[0], p.rows[1].twins[0]), (2, 1), "each row names the other one");
    // both digits misread the same way as in the last snapshot: the last value agrees, and still the doubt is not cleared
    let p = run(vec![read_row(t, &names[0], 615, Some((0, '8'))), read_row(t, &names[1], 602, Some((0, '6')))], &names, Some(&bad));
    right_or_asked(&p, &names, "the same swap again");
}

/// a real crossing: two systems pass each other by their own changes. Clear readings stay sure, nothing is asked and nothing is changed
#[test]
fn a_real_crossing_is_left_alone() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["c12-8", "c12-6"].iter().map(|x| format!("{COL}{x}")).collect();
    let prev = snap_of(&[(&names[0], 604), (&names[1], 609)]);
    let p = run(vec![read_row(t, &names[0], 612, None), read_row(t, &names[1], 607, None)], &names, Some(&prev));
    assert!(p.rows.iter().all(|c| !c.uncertain), "{:?}", p.rows.iter().map(|c| &c.reasons).collect::<Vec<_>>());
    // the same value in both: nobody can mix them up
    let p = run(vec![read_row(t, &names[0], 604, Some((0, '6'))), read_row(t, &names[1], 604, None)], &names, Some(&prev));
    assert!(p.rows.iter().all(|c| !c.reasons.contains(&"name_twin")));
}

/// one of the two moved as well while they changed places (a tick between the two snapshots)
#[test]
fn a_swap_with_a_tick_in_between_is_asked() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["c12-6", "c12-8"].iter().map(|x| format!("{COL}{x}")).collect();
    let prev = snap_of(&[(&names[0], 615), (&names[1], 602)]);
    let mut rows = vec![read_row(t, &names[1], 618, None), read_row(t, &names[0], 602, None)];   // truth: the first row is C12-6 (it moved 0.3), both digits misread clearly
    for r in rows.iter_mut() { r.name_margin = 0.3; }
    let p = run(rows, &names, Some(&prev));
    assert!(p.rows.iter().all(|c| c.uncertain && !c.twins.is_empty()));
}

/// "Accept all confident rows" confirms the VALUE of a row that GRAVITAS named: when it had its twin's name, a true 8 was learned as a 6 and the swap came again and again
#[test]
fn a_name_the_player_did_not_decide_teaches_no_digit() {
    use super::learn::{learn_cell, name_lesson, without_swapped_digits, merged};
    use super::tpl::FontKind;
    let t = super::tpl::bundled().unwrap();
    let ch = |s: &str| -> Vec<char> { norm(s).chars().filter(|c| *c != ' ').collect() };
    let row = read_row(t, "Col 285 Sector AG-E c12-8", 602, None);
    let (read, wrong) = (ch(&row.name), ch("Col 285 Sector AG-E c12-6"));
    let none = Default::default();
    // what the older version did
    let mut old = Templates::default();
    assert_eq!(learn_cell(&mut old, FontKind::Name, &read, &wrong, &row.name_glyphs), 1);
    let eight = row.name_glyphs.last().unwrap();
    let sees = |tp: &Templates| -> char { let c = tp.name.costs(&super::glyphs::Glyph { canvas: eight.0.clone(), wrel: eight.1, bx: [0; 4] }, super::tpl::WIDTH_W_NAME); super::grammar::pick(&c, Some("0123456789")).2.total_cmp(&0.0); super::grammar::pick(&c, Some("0123456789")).0 };
    assert_eq!(sees(&merged(t, &old)), '6', "the trouble: a clean 8 is a 6 from then on");
    // now: nothing is learned, and the old file's shape is not used
    let mut new = Templates::default();
    assert_eq!(learn_cell(&mut new, FontKind::Name, &read, &name_lesson(&read, &wrong, false, &none), &row.name_glyphs), 0);
    assert_eq!(sees(&merged(t, &without_swapped_digits(t, old))), '8', "a player who has it already is well again");
    // a name the player decided still teaches: a 6 whose picture looks a little more like an 8
    let six = read_row(t, "Col 285 Sector AG-E c12-6", 615, Some((0, '8')));
    let mut l = Templates::default();
    assert_eq!(learn_cell(&mut l, FontKind::Name, &ch(&six.name), &name_lesson(&ch(&six.name), &wrong, true, &none), &six.name_glyphs), 1);
    assert_eq!(without_swapped_digits(t, l).count(), 1, "and it is kept");
    // letters are learned as before
    assert_eq!(name_lesson(&ch("BX"), &ch("8X"), false, &none), ch("8X"));
    // but not where the name would be another known system: CR-J read as DR-J
    let two = super::learn::plain_names(["Col 285 Sector CR-J b23-5".to_string(), "Col 285 Sector DR-J b23-5".to_string()].iter());
    let (dr, cr) = (ch("Col 285 Sector DR-J b23-5"), ch("Col 285 Sector CR-J b23-5"));
    assert_eq!(name_lesson(&dr, &cr, false, &two), dr, "left as read: nothing is learned");
    assert_eq!(name_lesson(&dr, &cr, false, &none), cr);
    assert_eq!(name_lesson(&dr, &cr, true, &two), cr);
}

/// the whole way: scan proposal, "accept all", save
#[test]
fn accept_all_after_a_swap_teaches_nothing() {
    let t = super::tpl::bundled().unwrap();
    let base = std::env::temp_dir().join(format!("gv-bgs-twins-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let st = super::snapstore::Store::at(base.join("bgs")).unwrap();
    let mut c = super::model::Cell { pos: 1, read_name: "COL 285 SECTOR AG-E C12-8".into(), system: "Col 285 Sector AG-E c12-6".into(), inf: "60.2%".into(), ..Default::default() };
    c.name_glyphs = read_row(t, "Col 285 Sector AG-E c12-8", 602, None).name_glyphs;
    super::props_put("T-twin", vec![c.clone()]);
    let snap = |name_ok: bool| serde_json::json!({"taken_utc": "2026-12-30T09:22:00Z", "data_utc": "2026-12-30T09:22:00Z", "resolution": "1920x1080", "sources": [], "proposal_id": "T-twin",
        "rows": [{"system": "Col 285 Sector AG-E c12-6", "inf_x10": 602, "pos": 1, "confirmed": true, "name_ok": name_ok}]});
    assert_eq!(super::commit_to(&st, &snap(false), &Some(base.clone()), false)["learned_shapes"], 0);
    assert_eq!(super::commit_to(&st, &snap(true), &Some(base.clone()), false)["learned_shapes"], 0, "the row was not asked about its name: a confirmed value says nothing about it");
    c.reasons.push("name_twin");
    super::props_put("T-twin", vec![c]);
    assert_eq!(super::commit_to(&st, &snap(true), &Some(base.clone()), false)["learned_shapes"], 1, "the player said it himself");
    let _ = std::fs::remove_dir_all(&base);
}

/// two garbled rows with the same ending: the first one takes the name because it comes first, so it is asked as well (its twin has no row)
#[test]
fn two_garbled_rows_with_one_ending_are_both_asked() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["Col 285 Sector AG-E c12-6", "Col 285 Sector AG-E c12-8", "Serra", "Gunwin"].iter().map(|s| s.to_string()).collect();
    let mut rows = vec![read_row(t, &names[0], 615, Some((0, '8'))), read_row(t, &names[1], 602, None), read_row(t, "Serra", 595, None), read_row(t, "Gunwin", 590, None)];
    rows[0].name = "WL ZB SEWDR AG-E C12-8".into();
    rows[1].name = "CQL 2B SEWOR AG-E C12-8".into();
    let p = run(rows.clone(), &names, None);
    assert_eq!(right_or_asked(&p, &names, "two garbled rows"), "asked");
    // Gunwin is not in this list: no elimination either
    let p = run(rows[..3].to_vec(), &names, None);
    right_or_asked(&p, &names[..3], "two garbled rows, one system missing");
}

/// A blurred page: the last word is one digit wrong and is another system's ending. The name is a guess (snap.rs step 4), so it is asked, also when that system's last
/// value is the same. A name that was read right stays sure.
#[test]
fn a_name_guessed_from_its_ending_is_asked() {
    let t = super::tpl::bundled().unwrap();
    let known: Vec<String> = ["Col 285 Sector BR-J b23-4", "Col 285 Sector UE-N b21-4", "Serra", "Gunwin"].iter().map(|s| s.to_string()).collect();
    let mut rows = vec![read_row(t, &known[0], 615, None), read_row(t, "Serra", 595, None)];
    rows[0].name = "CDL 285 SECTDR BR-J B21-4".into();
    let prev = snap_of(&[("Col 285 Sector UE-N b21-4", 615), ("Serra", 595)]);
    for pv in [None, Some(&prev)] {
        let p = run(rows.clone(), &known, pv);
        assert_eq!(p.rows[0].system, known[1], "the guess itself is as before");
        assert!(p.rows[0].uncertain && p.rows[0].reasons.contains(&"name_ending"), "{:?}", p.rows[0].reasons);
        assert!(!p.rows[1].uncertain);
    }
}

/// The page reads the fields of a row by the names Rust sends (once it read name_crop and inf_crop: the pictures of doubted cells never showed).
#[test]
fn the_confirm_table_reads_fields_that_exist() {
    let js = include_str!("../../../src/bgs-confirm.js");
    let from = js.find("function rowsOf(").unwrap();
    let body = &js[from..from + js[from..].find("function parseVal").unwrap()];
    let sent = serde_json::to_value(super::model::Cell::default()).unwrap();
    let id = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let read: std::collections::BTreeSet<&str> = body.match_indices("c.").filter(|(i, _)| !body[..*i].ends_with(id)).map(|(i, _)| body[i + 2..].split(|c| !id(c)).next().unwrap()).collect();
    assert!(read.contains("crop_name") && read.contains("crop_inf") && read.contains("crop_twin"), "{read:?}");
    for f in read { assert!(sent.get(f).is_some(), "bgs-confirm.js reads c.{f}, Rust does not send it"); }
}

/// F7: the twin is known but has no row in this list. The picture decides whether the player is asked, `text` = what the reader says, `pic` = whose pictures these are.
#[test]
fn f7_a_name_whose_twin_left_the_list_is_asked_only_when_the_picture_speaks_against_it() {
    let t = super::tpl::bundled().unwrap();
    let row = |text: &str, pic: &str, x10: i32| { let mut r = read_row(t, pic, x10, None); r.name = norm(text); r.name_margin = 0.4; r };
    let c = |e: &str| format!("Col 285 Sector AG-E {e}");
    let (a6, a8, a9) = (c("c12-6"), c("c12-8"), c("c12-9"));
    let (cr, dr) = ("Col 285 Sector CR-J b23-5".to_string(), "Col 285 Sector DR-J b23-5".to_string());
    let s = "Serra".to_string();
    let first = |rows: Vec<RowRead>, known: &[&String]| { let known: Vec<String> = known.iter().map(|x| x.to_string()).collect(); run(rows, &known, None).rows.remove(0) };
    // a) the reader is sure of the wrong twin (a wrongly learned shape), the built-in shapes see the right one. Digits and letters.
    for (text, pic) in [(&a8, &a6), (&dr, &cr)] {
        let r = first(vec![row(text, pic, 615), row(&s, &s, 500)], &[text, pic, &s]);
        assert!(r.uncertain && r.system == **text, "{text} with the picture of {pic}: asked, not renamed {:?}", r.reasons);
        assert_eq!(r.name_alts[0], **pic, "the other name is offered");
        // the picture says the same as the reader: no question, although the twin is known (its system left the list)
        let r = first(vec![row(pic, pic, 615), row(&s, &s, 500)], &[text, pic, &s]);
        assert!(!r.uncertain && r.name_state == "exact", "{pic}: {:?}", r.reasons);
    }
    // b) c12-8 is new in the list, c12-9 is known and gone: not silently c12-9
    let r = first(vec![row(&a8, &a8, 602), row(&a6, &a6, 615)], &[&a6, &a9]);
    assert!(r.uncertain && r.reasons.contains(&"name_twin"), "{} {:?}", r.system, r.reasons);
    // a picture that cannot tell (halfway between 6 and 8) is asked
    let mut h = read_row(t, &a6, 615, Some((0, '8')));
    h.name = norm(&a6); h.name_margin = 0.4;
    assert!(first(vec![h, row(&s, &s, 500)], &[&a6, &a8, &s]).uncertain);
}

/// G3: a new system whose known twin is gone, and its hyphen was read as a space, was lost, or a space was read as a hyphen
#[test]
fn g3_a_misread_hyphen_does_not_hide_that_the_name_is_another_one() {
    let t = super::tpl::bundled().unwrap();
    let (a6, a8) = ("Col 285 Sector CR-J b23-6".to_string(), "Col 285 Sector CR-J b23-8".to_string());
    let known = vec![a8.clone(), "Serra".to_string()];
    for text in ["COL 285 SECTOR CR J B23-6", "COL 285 SECTOR CR-J B23 6", "COL 285 SECTOR CR J B23 6", "COL 285 SECTOR CR-J-B23-6"] {
        let mut r = read_row(t, &a6, 615, None);
        let dash: Vec<usize> = norm(&a6).chars().filter(|c| *c != ' ').enumerate().filter(|(_, c)| *c == '-').map(|(i, _)| i).collect();
        // a hyphen that was not read has no picture either
        if text.contains("B23 6") { r.name_glyphs.remove(dash[1]); }
        if text.contains("CR J") { r.name_glyphs.remove(dash[0]); }
        if text.contains("J-B") { let g = r.name_glyphs[dash[0]].clone(); r.name_glyphs.insert(dash[1] - 3, g); }
        r.name = text.into();
        let q = run(vec![r, read_row(t, "Serra", 500, None)], &known, None).rows.remove(0);
        assert!(q.uncertain, "{text} -> {} {:?}", q.system, q.reasons);
        // the same misreading of the known name itself is no question
        let mut r = read_row(t, &a8, 615, None);
        if text.contains("B23 6") { r.name_glyphs.remove(dash[1]); }
        if text.contains("CR J") { r.name_glyphs.remove(dash[0]); }
        if text.contains("J-B") { let g = r.name_glyphs[dash[0]].clone(); r.name_glyphs.insert(dash[1] - 3, g); }
        r.name = text.replace("6", "8").replace("285", "285");
        let q = run(vec![r, read_row(t, "Serra", 500, None)], &known, None).rows.remove(0);
        assert!(!q.uncertain && q.system == a8, "{text}: {} {:?}", q.system, q.reasons);
    }
}

/// G3, a letter: BB-E without its hyphens, only CB-E is known. The missing hyphen must not move the picture that is looked at
#[test]
fn g3_a_lost_hyphen_does_not_move_the_picture() {
    let t = super::tpl::bundled().unwrap();
    let (bb, cb) = ("Col 285 Sector BB-E c12-9".to_string(), "Col 285 Sector CB-E c12-9".to_string());
    let mut r = read_row(t, &bb, 615, None);
    let dash: Vec<usize> = norm(&bb).chars().filter(|c| *c != ' ').enumerate().filter(|(_, c)| *c == '-').map(|(i, _)| i).collect();
    for d in dash.into_iter().rev() { r.name_glyphs.remove(d); }
    r.name = "COL 285 SECTOR BB E C12 9".into();
    let q = run(vec![r, read_row(t, "Serra", 500, None)], &[cb, "Serra".to_string()], None).rows.remove(0);
    assert!(q.uncertain, "{} {:?}", q.system, q.reasons);
}

/// F8: no known list yet and the same text twice: no question with two equal answers, each row is an ordinary unsure name
#[test]
fn f8_the_same_name_twice_is_no_question_about_two_names() {
    let t = super::tpl::bundled().unwrap();
    let n = "Col 285 Sector AG-E c12-8".to_string();
    let p = run(vec![read_row(t, &n, 615, None), read_row(t, &n, 602, None), read_row(t, "Serra", 500, None)], &[], None);
    for c in &p.rows[..2] { assert!(c.twins.is_empty() && c.uncertain && c.state == "unsure", "{:?}", c.reasons); }
    assert!(!p.rows[2].uncertain);
}

/// P1 and P2: what the page sends is not enough. A pair whose question is open is never stored as confirmed (a value was typed, the names were not answered), and
/// "Looks Correct" on a row whose only doubt was its value teaches nothing about the name.
#[test]
fn p1_p2_a_typed_value_is_no_answer_about_the_name() {
    let t = super::tpl::bundled().unwrap();
    let names: Vec<String> = ["Col 285 Sector AG-E c12-6", "Col 285 Sector AG-E c12-8", "Col 285 Sector CR-J b23-5", "Col 285 Sector DR-J b23-5"].iter().map(|s| s.to_string()).collect();
    let mut cr = read_row(t, &names[2], 590, None);
    cr.name = norm(&names[3]);                                        // CR-J read as DR-J, then settled as CR-J by the pictures
    let mut dr = read_row(t, &names[3], 580, None);
    dr.name = norm(&names[2]);
    let prev = snap_of(&[(&names[0], 602), (&names[1], 615), (&names[2], 690), (&names[3], 580)]);
    let mut p = run(vec![read_row(t, &names[0], 615, None), read_row(t, &names[1], 602, None), cr, dr], &names, Some(&prev));
    p.id = "P1P2".into();
    assert_eq!(p.rows.iter().map(|c| (c.system == names[c.pos as usize - 1], c.twins.len(), c.state)).collect::<Vec<_>>(), vec![(true, 1, "snapped"), (true, 1, "snapped"), (true, 0, "jump"), (true, 0, "snapped")]);
    super::props_put(&p.id, p.rows.clone());
    let base = std::env::temp_dir().join(format!("gv-bgs-p1p2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let st = super::snapstore::Store::at(base.join("bgs")).unwrap();
    super::names::save(&base, &super::names::NamesFile { names: names.clone(), ..Default::default() });
    let send = |answered: bool, keep: bool| {
        let rows: Vec<_> = p.rows.iter().map(|c| serde_json::json!({"system": c.system, "inf_x10": if c.pos == 1 { 616 } else { c.inf_x10.unwrap() }, "confirmed": true, "flagged": c.uncertain, "name_ok": (c.pos < 3 && answered) || c.pos == 3, "pos": c.pos})).collect();
        super::commit_to(&st, &serde_json::json!({"taken_utc": "2026-12-30T10:00:00Z", "data_utc": "2026-12-30T10:00:00Z", "proposal_id": "P1P2", "rows": rows}), &Some(base.clone()), keep)
    };
    let r = send(false, false);
    assert_eq!((r["ok"].as_bool(), r["code"].as_str(), r["open"].clone()), (Some(false), Some("flagged_rows"), serde_json::json!([1, 2])), "{r}");
    let r = send(false, true);
    assert_eq!((r["ok"].as_bool(), r["accepted_unchecked"].as_i64()), (Some(true), Some(2)), "kept as not looked at: {r}");
    assert_eq!(super::learn::load(&base).name.ch.iter().filter(|c| **c == b'C').count(), 0, "a C read as D is not learned from a confirmed value");
    assert_eq!(send(true, false)["accepted_unchecked"], 0);
    let _ = std::fs::remove_dir_all(&base);
}

/// The answer of a scan of real pages whose last snapshot holds two swapped pairs, with the real pictures, to GV_DUMP (for looking at the page in the browser, private).
/// Also how long the gates take with and without twins to settle.
#[test]
#[ignore]
fn dump_a_question() {
    let t = super::tpl::bundled().unwrap();
    let known = local_names().unwrap();
    let (_, pages) = sets_of("inbox/1080b", t).remove(0);
    let imgs: std::collections::HashMap<String, Img> = pages.iter().map(|p| (p.file.clone(), Img::new(super::decode::decode_file(&super::train::root().join("inbox/1080b").join(&p.file)).unwrap()))).collect();
    let copy = |pages: &[PageIn]| pages.iter().map(|x| PageIn { file: x.file.clone(), taken: x.taken, read: x.read.clone() }).collect::<Vec<_>>();
    let clean = build(copy(&pages), &Ctx { known: &known, prev: None, jump_x10: 30 });
    let mut prev = super::gates::snapshot_of(&clean);
    for (a, b) in [("AG-E c12-6", "AG-E c12-8"), ("CR-J b23-5", "CR-J b23-6")] {
        let at = |e: &str| prev.rows.iter().position(|r| r.system.starts_with("Col") && r.system.ends_with(e)).unwrap();
        let (i, j) = (at(a), at(b));
        let v = prev.rows[i].inf_x10; prev.rows[i].inf_x10 = prev.rows[j].inf_x10; prev.rows[j].inf_x10 = v;
    }
    let mut p = vec![build(copy(&pages), &Ctx { known: &known, prev: Some(&prev), jump_x10: 30 })];
    super::twin_crops(&mut p, &imgs);
    // the pictures of ordinary doubted cells, as scan() makes them: a name, a value and both
    for (i, (n, v)) in [(3, (true, false)), (5, (false, true)), (8, (true, true))] {
        let c = &mut p[0].rows[i];
        let img = &imgs[&c.file];
        c.uncertain = true; c.state = "unsure";
        if n { c.name_state = "unsure"; c.crop_name = super::crops::crop_png(img, c.name_box, c.cap_h); }
        if v { c.inf_unsure = true; c.crop_inf = super::crops::crop_png(img, c.inf_box, c.cap_h); }
    }
    println!("asked: {:?}", p[0].rows.iter().filter(|c| !c.twins.is_empty()).map(|c| (c.pos, c.twins.clone(), c.crop_twin.as_ref().map(|x| x.len()))).collect::<Vec<_>>());
    let n = std::time::Instant::now();
    for _ in 0..100 { build(copy(&pages), &Ctx { known: &known, prev: Some(&prev), jump_x10: 30 }); }
    println!("gates: {:?} per scan", n.elapsed() / 100);
    let mut cells = p[0].rows.clone();
    let n = std::time::Instant::now();
    for _ in 0..100 { super::twins::settle(&mut cells, &known, Some(&prev), t); }
    println!("settle alone: {:?} per scan", n.elapsed() / 100);
    std::fs::write(std::env::var("GV_DUMP").unwrap(), serde_json::json!({"ok": true, "ms": 1, "files": [{"name": "Screenshot_0000.bmp"}], "skipped": [], "proposals": p, "pictures_dir": "x", "snapshot_window_min": 5}).to_string()).unwrap();
}

/// How sure is the repair of an older learned file: every look-alike digit of the real pages, once under its own character and once under its twin's.
/// GV_LEARNED = a COPY of a bgs_learned.bin: what the built-in shapes say about each of its shapes.
#[test]
#[ignore]
fn measure_the_swapped_digit_filter() {
    let t = super::tpl::bundled().unwrap();
    let known = local_names().unwrap();
    let res: Vec<_> = std::thread::scope(|s| { let h: Vec<_> = FOLDERS.iter().map(|d| s.spawn(move || sets_of(d, t))).collect(); h.into_iter().flat_map(|x| x.join().unwrap()).collect() });
    let (mut right, mut right_dropped, mut wrong, mut wrong_dropped) = (0, 0, 0, 0);
    for (_, pages) in res {
        let p = build(pages, &Ctx { known: &known, prev: None, jump_x10: 30 });
        for c in &p.rows {
            let truth: Vec<char> = norm(&c.system).chars().filter(|x| *x != ' ').collect();
            if truth.len() != c.name_glyphs.len() { continue; }
            for (g, &ch) in c.name_glyphs.iter().zip(&truth).filter(|(_, ch)| "689035".contains(**ch)) {
                for o in "689035".chars() {
                    let mut l = Templates::default();
                    super::learn::add(&mut l, super::tpl::FontKind::Name, o, g.1, &g.0);
                    let gone = super::learn::without_swapped_digits(t, l).count() == 0;
                    if o == ch { right += 1; right_dropped += gone as i32; } else { wrong += 1; wrong_dropped += gone as i32; }
                }
            }
        }
    }
    println!("right label: {right_dropped} of {right} dropped | wrong label: {wrong_dropped} of {wrong} dropped");
    if let Some(l) = std::env::var_os("GV_LEARNED").and_then(|f| super::tpl::decode(&std::fs::read(f).ok()?).ok()) {
        for i in 0..l.name.ch.len() {
            let g = (l.name.canv[i * super::tpl::NPIX..(i + 1) * super::tpl::NPIX].to_vec(), l.name.w[i]);
            let mut c: Vec<(f32, char)> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars().map(|x| (super::twins::cost(t, &g, x), x)).collect();
            c.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("learned as {}: built-in {:?}", l.name.ch[i] as char, &c[..3]);
        }
    }
}
