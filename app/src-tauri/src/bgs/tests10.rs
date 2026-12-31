//! BGS Watch, the snapshots already saved: two look-alike systems that changed values exactly and came back (twinfix.rs).
use super::model::{Snapshot, StoredRow};
use super::snapstore::Store;
use super::twinfix::{find, fix, report, undo, Which};
use serde_json::json;

const A: &str = "Col 285 Sector AG-E c12-6";
const B: &str = "Col 285 Sector AG-E c12-8";
const C: &str = "Col 285 Sector AG-E c12-4";

fn snap(t: &str, a: i32, b: i32) -> Snapshot {
    let r = |n: &str, v| StoredRow { system: n.into(), inf_x10: Some(v), confirmed: true, conf: 0.9, ..Default::default() };
    Snapshot { v: 1, id: t.replace(['-', ':', 'Z'], ""), taken_utc: t.into(), data_utc: t.into(), rows: vec![r(A, a), r(B, b), r(C, 595), r("Serra", 680)], ..Default::default() }
}

/// the player's own eight readings of C12-6 (feedback row 14, UTC), C12-8 as its mirror
fn players() -> Vec<Snapshot> {
    [("2026-12-29T00:28:00Z", 615), ("2026-12-29T10:01:00Z", 602), ("2026-12-29T18:35:00Z", 602), ("2026-12-29T20:30:00Z", 602), ("2026-12-29T21:13:00Z", 602), ("2026-12-29T22:27:00Z", 615), ("2026-12-30T00:04:00Z", 615), ("2026-12-30T09:22:00Z", 602)]
        .iter().map(|&(t, a)| snap(t, a, 1217 - a)).collect()
}

fn store(name: &str, s: &[Snapshot]) -> (std::path::PathBuf, Store) {
    let base = std::env::temp_dir().join(format!("gv-bgs-twinfix-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let st = Store::at(base.join("bgs")).unwrap();
    for x in s { st.save(x.clone()).unwrap(); }
    (base, st)
}

fn values(st: &Store, n: &str) -> Vec<i32> { st.all().iter().map(|s| s.rows.iter().find(|r| r.system == n).unwrap().inf_x10.unwrap()).collect() }

/// the player clicks the first (true) or the second button of the first finding
fn fixed(st: &Store, first: bool, now: i64) -> serde_json::Value { click(st, 0, first, now) }

fn click(st: &Store, k: usize, first: bool, now: i64) -> serde_json::Value {
    let r = report(st, now);
    let f = &r["found"][k];
    let s = |x: &str| f[x].as_str().unwrap_or("").to_string();
    let n = f[if first { "first" } else { "second" }]["n"].as_i64().unwrap_or(0) as usize;
    fix(st, &Which { at: s("at"), a: s("a"), b: s("b"), to: s("to"), n }, first, now)
}

fn windows(st: &Store) -> usize { super::windows_of(&st.all())["sys"].as_array().unwrap().iter().map(|s| s["w"].as_array().unwrap().len()).sum() }

#[test]
fn the_players_history_is_found_and_put_right_with_a_copy() {
    let (base, st) = store("player", &players());
    let f = report(&st, 1_800_000_000);
    let f = &f["found"][0];
    assert_eq!((f["a"].as_str(), f["b"].as_str()), (Some(A), Some(B)));
    assert_eq!(f["runs"].as_array().unwrap().len(), 2, "four readings, and the last one that has not come back yet: {f}");
    assert_eq!((f["runs"][0]["closed"].as_bool(), f["runs"][1]["closed"].as_bool()), (Some(true), Some(false)));
    assert_eq!((f["first"]["n"].as_i64(), f["first"]["a_x10"].as_i64(), f["first"]["b_x10"].as_i64()), (Some(5), Some(615), Some(602)));
    assert_eq!((f["second"]["n"].as_i64(), f["second"]["a_x10"].as_i64()), (Some(3), Some(602)));
    assert!(windows(&st) > 0, "the false tick times");
    let before = st.all();
    let r = fixed(&st, true, 1_800_000_000);
    assert_eq!((r["ok"].as_bool(), r["snapshots"].as_i64()), (Some(true), Some(5)), "{r}");
    assert_eq!(values(&st, A), vec![615; 8]);
    assert_eq!(values(&st, B), vec![602; 8]);
    assert_eq!(windows(&st), 0, "the usual tick time follows the repaired numbers");
    assert_eq!(values(&st, C), vec![595; 8]);
    assert_eq!(st.all().len(), 8, "the copies are not read as snapshots");
    assert!(st.all()[1].rows[0].edited, "shown as corrected in the Edit table");
    assert!(report(&st, 1_800_000_000)["found"].as_array().unwrap().is_empty());
    assert_eq!(fixed(&st, true, 1_800_000_001)["ok"], false, "a second click does nothing");
    // taken back: exactly as before, and another correction made meanwhile stays
    super::edit_in(&st, &json!({"edits": [{"id": before[1].id, "cells": [{"system": C, "inf_x10": 590}]}]}));
    assert_eq!(undo(&st, A, B, r["stamp"].as_str().unwrap())["ok"], true);
    for (x, y) in st.all().iter().zip(&before) { assert_eq!(x.rows[0], y.rows[0]); assert_eq!(x.rows[1], y.rows[1]); }
    assert_eq!(st.all()[1].rows[2].inf_x10, Some(590));
    // a time edited after the repair: the copy follows, Undo is still whole
    let r = fixed(&st, true, 1_800_000_100);
    assert_eq!(super::edit_in(&st, &json!({"edits": [{"id": before[2].id, "data_utc": "2026-12-29T18:36:00Z"}]}))["ok"], true);
    assert_eq!(undo(&st, A, B, r["stamp"].as_str().unwrap())["snapshots"], 5);
    assert_eq!((values(&st, A), values(&st, B)), (vec![615, 602, 602, 602, 602, 615, 615, 602], vec![602, 615, 615, 615, 615, 602, 602, 615]));
    // every snapshot of the stretch has a copy (all eight are marked as told apart). A copy goes when it was used (Undo), or with its snapshot
    let copies = || std::fs::read_dir(&st.dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".twins-")).count();
    assert_eq!(copies(), 0, "both repairs were taken back");
    assert_eq!(fixed(&st, true, 1_800_000_200)["snapshots"], 5);
    assert_eq!(copies(), 8);
    st.delete(&before[1].id).unwrap();
    assert_eq!(copies(), 7);
    let old = st.all()[1].id.clone();
    assert_eq!(st.all()[1].data_utc, "2026-12-29T18:36:00Z");
    assert_eq!(super::edit_in(&st, &json!({"edits": [{"id": old, "data_utc": "2026-12-29T18:37:00Z"}]}))["ok"], true);
    assert_eq!(copies(), 7, "it moved with its snapshot");
    st.delete(&st.all()[1].id).unwrap();
    assert_eq!(copies(), 6);
    st.forget();
    assert_eq!(copies(), 0);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_player_may_say_that_the_other_one_is_right() {
    let (base, st) = store("other", &players());
    assert_eq!(fixed(&st, false, 1_800_000_000)["snapshots"], 3);
    assert_eq!((values(&st, A), values(&st, B)), (vec![602; 8], vec![615; 8]));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn changes_while_swapped_and_a_real_crossing() {
    let h = |v: &[(i32, i32)]| -> Vec<Snapshot> { v.iter().enumerate().map(|(i, &(a, b))| snap(&format!("2026-12-{:02}T10:00:00Z", i + 1), a, b)).collect() };
    // C12-8 (shown as C12-6) moves while the two are swapped, then they come back
    let f = find(&h(&[(615, 602), (602, 615), (607, 615), (615, 607)]));
    assert_eq!((f.len(), f[0].runs[0].ids.len(), f[0].now), (1, 2, (615, 607)));
    // a real crossing in steps, one that comes back in steps, one exact change that never came back, equal values in between: nothing
    for v in [&[(604, 609), (607, 608), (612, 607), (612, 605)][..], &[(604, 609), (611, 606), (605, 608)], &[(615, 602), (602, 615), (602, 615), (600, 615)], &[(605, 604), (604, 604), (604, 605), (604, 604), (605, 604)]] {
        assert!(find(&h(v)).is_empty(), "{v:?}");
    }
    // the way back is not exact (a tick in between): what follows is not taken for swapped, and nothing is offered from that change alone
    assert!(find(&h(&[(615, 602), (602, 615), (615, 605), (615, 605)])).is_empty());
    // systems that are no twins are never looked at
    let mut s = h(&[(1, 2), (1, 2), (1, 2)]);
    for (i, x) in s.iter_mut().enumerate() { x.rows[2].inf_x10 = Some(if i == 1 { 680 } else { 595 }); x.rows[3].inf_x10 = Some(if i == 1 { 595 } else { 680 }); }
    assert!(find(&s).is_empty());
}

/// a real history (GV_BGS = a COPY of a bgs folder): what is found, and how long looking and repairing takes
#[test]
#[ignore]
fn a_real_history() {
    let src = std::env::var("GV_BGS").expect("GV_BGS");
    let st = Store { dir: src.into() };
    let all = st.all();
    let t = std::time::Instant::now();
    let f = find(&all);
    println!("{} snapshots, {} found in {:?}", all.len(), f.len(), t.elapsed());
    for x in &f { println!("{} / {}: {:?}", x.a, x.b, x.runs.iter().map(|r| (r.ids.len(), r.closed)).collect::<Vec<_>>()); }
    // the same history with a made swap of every second block of ten snapshots
    let mut s = all.clone();
    let (a, b) = (s[0].rows.iter().position(|r| r.system.ends_with("AG-E c12-6")).unwrap(), s[0].rows.iter().position(|r| r.system.ends_with("AG-E c12-8")).unwrap());
    let (a, b) = (s[0].rows[a].system.clone(), s[0].rows[b].system.clone());
    for (i, x) in s.iter_mut().enumerate() { if i / 10 % 2 == 1 { for r in x.rows.iter_mut() { if r.system == a { r.system = b.clone(); } else if r.system == b { r.system = a.clone(); } } } }
    let (base, st) = store("real", &s);
    let t = std::time::Instant::now();
    let r = fixed(&st, true, 1_800_000_000);
    println!("repair {r} in {:?}", t.elapsed());
    let same = st.all().iter().zip(&all).all(|(x, y)| [&a, &b].iter().all(|n| x.rows.iter().find(|r| r.system == **n).map(|r| r.inf_x10) == y.rows.iter().find(|r| r.system == **n).map(|r| r.inf_x10)));
    println!("the same as the true history: {same}");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- findings of the second look (F1 to F6, P4), values = (C12-6, C12-8)

fn hist(v: &[(i32, i32)]) -> Vec<Snapshot> { v.iter().enumerate().map(|(i, &(a, b))| snap(&format!("2026-12-{:02}T10:00:00Z", i + 1), a, b)).collect() }
const NOW: i64 = 1_800_000_000;

#[test]
fn f1_a_tick_hidden_in_the_way_back_ends_the_stretch() {
    // C12-6 is 615 615 617 617 617 all along: when the two came back both had moved as well. That turn is no exact exchange, so what is before it is not touched.
    let (base, st) = store("f1", &hist(&[(615, 602), (602, 615), (617, 604), (604, 617), (617, 604)]));
    let f = find(&st.all());
    assert_eq!(f.len(), 1);
    assert_eq!(fixed(&st, true, NOW)["snapshots"], 1);
    assert_eq!(values(&st, A), vec![615, 602, 617, 617, 617], "only the stretch that was shown");
    assert!(report(&st, NOW)["found"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&base);
    // the same with a wide tick at the end: what comes after it is not touched
    let (base, st) = store("f1b", &hist(&[(615, 602), (602, 615), (615, 602), (602, 655), (655, 602)]));
    fixed(&st, true, NOW);
    assert_eq!(values(&st, A), vec![615, 615, 615, 602, 655]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn f2_every_stretch_has_its_own_answer() {
    let v = [(615, 602), (602, 615), (615, 602), (602, 617), (617, 602), (602, 617)];
    let (base, st) = store("f2", &hist(&v));
    let r = report(&st, NOW);
    let f = r["found"].as_array().unwrap();
    assert_eq!(f.iter().map(|x| (x["newest"].as_bool().unwrap(), x["from"].as_str().unwrap()[8..10].to_string(), x["to"].as_str().unwrap()[8..10].to_string())).collect::<Vec<_>>(), vec![(false, "01".into(), "03".into()), (true, "04".into(), "06".into())]);
    // the truth: 615 in the first stretch, 617 in the second. The second stretch starts swapped, so it needs the other button
    assert_eq!(click(&st, 1, false, NOW)["snapshots"], 2);
    assert_eq!(values(&st, A), vec![615, 602, 615, 617, 617, 617], "the first stretch is as it was");
    // the answered snapshots are never turned by another answer, whichever button it is
    assert_eq!(click(&st, 0, true, NOW)["snapshots"], 1);
    assert_eq!((values(&st, A), values(&st, B)), (vec![615, 615, 615, 617, 617, 617], vec![602; 6]));
    assert!(report(&st, NOW)["found"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&base);
    let (base, st) = store("f2b", &hist(&v));
    click(&st, 1, false, NOW);
    click(&st, 0, false, NOW);
    assert_eq!(values(&st, A), vec![602, 602, 602, 617, 617, 617]);
    let _ = std::fs::remove_dir_all(&base);
}

/// a folder with the name of the temporary file: this snapshot cannot be written
fn lock(st: &Store, id: &str) -> std::path::PathBuf { let p = st.dir.join(format!("snap-{id}.json.tmp")); std::fs::create_dir_all(&p).unwrap(); p }

#[test]
fn f3_repair_and_undo_are_all_or_nothing() {
    let v = [(615, 602), (602, 615), (602, 615), (602, 615), (615, 602)];
    for k in 0..5 {
        let s = hist(&v);
        let (base, st) = store("f3", &s);
        let before = json!(st.all());
        let p = lock(&st, &s[k].id);
        let r = fixed(&st, true, NOW);
        assert_eq!((r["ok"].as_bool(), r["code"].as_str()), (Some(false), Some("write")));
        assert_eq!(json!(st.all()), before, "repair, file {k}");
        assert!(st.stamps().is_empty(), "the copies of a failed repair go");
        std::fs::remove_dir(&p).unwrap();
        let r = fixed(&st, true, NOW);
        let repaired = json!(st.all());
        let p = lock(&st, &s[k].id);
        assert_eq!(undo(&st, A, B, r["stamp"].as_str().unwrap())["ok"], false);
        assert_eq!(json!(st.all()), repaired, "undo, file {k}");
        assert_eq!(st.stamps().len(), 1, "the copies stay for the next try");
        std::fs::remove_dir(&p).unwrap();
        assert_eq!(undo(&st, A, B, r["stamp"].as_str().unwrap())["snapshots"], 3);
        assert_eq!(json!(st.all()), before);
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn f4_a_value_keeps_its_own_marks() {
    let mut s = hist(&[(615, 602), (602, 615), (615, 602)]);
    { let r = &mut s[1].rows[0]; r.confirmed = false; r.accepted_unchecked = true; r.conf = 0.3; r.star = true; }
    let (base, st) = store("f4", &s);
    fixed(&st, true, NOW);
    let x = &st.all()[1];
    let (a, b) = (&x.rows[0], &x.rows[1]);
    assert_eq!((a.system.as_str(), a.inf_x10, a.confirmed, a.accepted_unchecked, a.conf, a.star, a.edited), (A, Some(615), true, false, 0.9, false, true));
    assert_eq!((b.system.as_str(), b.inf_x10, b.confirmed, b.accepted_unchecked, b.conf, b.star, b.edited), (B, Some(602), false, true, 0.3, true, true), "still a reading nobody looked at");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn f5_undo_keeps_a_value_typed_after_the_repair() {
    let s = hist(&[(615, 602), (602, 615), (602, 615), (615, 602)]);
    let (base, st) = store("f5", &s);
    let r = fixed(&st, true, NOW);
    super::edit_in(&st, &json!({"edits": [{"id": s[1].id, "cells": [{"system": A, "inf_x10": 620}]}]}));
    let u = undo(&st, A, B, r["stamp"].as_str().unwrap());
    assert_eq!((u["snapshots"].as_i64(), u["kept"].as_i64()), (Some(1), Some(1)), "{u}");
    assert_eq!(values(&st, A), vec![615, 620, 602, 615]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn f6_two_values_close_together_are_marked_as_such() {
    let gap = |v: &[(i32, i32)]| find(&hist(v))[0].gap;
    assert_eq!((gap(&[(605, 604), (604, 605), (605, 604)]), gap(&[(615, 602), (602, 615), (615, 602)])), (1, 13));
    // the page has a sentence of its own for it
    assert!(include_str!("../../../src/bgs-twins.js").contains("f.gap_x10 <= 2 ? \"bgs.tw.hist.near\""));
}

#[test]
fn p4_undo_is_found_from_the_copies_and_they_do_not_pile_up() {
    let v = [(615, 602), (602, 615), (615, 602)];
    let (base, st) = store("p4", &hist(&v));
    assert!(report(&st, NOW)["last"].is_null());
    let r = fixed(&st, true, NOW);
    // a new start of the app: only the folder is there
    let st = Store::at(st.dir.clone()).unwrap();
    let l = report(&st, NOW + 60)["last"].clone();
    assert_eq!((l["a"].as_str(), l["b"].as_str(), l["stamp"].as_str(), l["at"].as_str()), (Some(A), Some(B), r["stamp"].as_str(), Some("2027-01-15T08:00:00Z")));
    assert_eq!(undo(&st, A, B, l["stamp"].as_str().unwrap())["snapshots"], 1);
    assert_eq!(values(&st, A), vec![615, 602, 615]);
    assert!(st.stamps().is_empty() && report(&st, NOW)["last"].is_null());
    // two repairs in one second have two names, a file that is not ours stays, after 30 days the copies go, but never those of the newest repair
    let two = [(615, 602), (602, 615), (615, 602), (602, 617), (617, 602), (602, 617)];
    let (base2, st) = store("p4b", &hist(&two));
    std::fs::write(st.dir.join("notes.json.twins-x"), "mine").unwrap();
    click(&st, 1, false, NOW);
    let r = click(&st, 0, true, NOW);
    assert_eq!(st.stamps().len(), 2);
    // a look only reads: the old copies go with the next repair
    report(&st, NOW + 31 * 86400);
    assert_eq!(st.stamps().len(), 2);
    undo(&st, A, B, r["stamp"].as_str().unwrap());
    let r = click(&st, 0, true, NOW + 31 * 86400);
    assert!(st.stamps() == vec![r["stamp"].as_str().unwrap()] && st.dir.join("notes.json.twins-x").exists());
    // never more than the last five repairs
    let (base3, st) = store("p4c", &hist(&v));
    let old = |n: std::ops::Range<i64>| n.map(|i| super::timeutil::fmt_id(NOW + i)).collect::<Vec<_>>();
    for s in old(0..7) { std::fs::write(st.dir.join(format!("snap-x.json.twins-{s}")), "{}").unwrap(); }
    report(&st, NOW + 60);
    assert_eq!(st.stamps(), old(0..7));
    let r = fixed(&st, true, NOW + 60);
    assert_eq!(st.stamps(), [old(3..7), vec![r["stamp"].as_str().unwrap().to_string()]].concat());
    for b in [base, base2, base3] { let _ = std::fs::remove_dir_all(&b); }
}

#[test]
fn a_repair_does_only_what_the_button_showed() {
    let (base, st) = store("shown", &hist(&[(615, 602), (602, 615), (615, 602)]));
    let f = &find(&st.all())[0];
    let w = |n| Which { at: f.at.clone(), a: f.a.clone(), b: f.b.clone(), to: f.to.clone(), n };
    st.save(snap("2026-12-09T10:00:00Z", 602, 615)).unwrap();       // a scan saved after the box was drawn
    let before = json!(st.all());
    assert_eq!(fix(&st, &w(1), true, NOW)["code"], "gone");
    assert_eq!(json!(st.all()), before);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn g2_the_copies_of_the_newest_repair_stay_whatever_the_clock_says() {
    let v = [(615, 602), (602, 615), (615, 602)];
    // the clock was set back: five repairs "from the future" are there already
    let (base, st) = store("g2", &hist(&v));
    let first = st.all()[0].id.clone();
    for d in 1..=5 { assert!(st.keep_copy(&first, &format!("2028010{d}T000000"))); }
    std::fs::write(st.dir.join(format!("snap-{first}.json.twins-mine")), "mine").unwrap();
    let r = fixed(&st, true, NOW);
    let stamp = r["stamp"].as_str().unwrap().to_string();
    for now in [NOW, NOW + 60, NOW + 3 * 366 * 86400] {
        assert_eq!(report(&st, now)["last"]["stamp"], stamp.as_str(), "Undo is for the repair just made");
        assert_eq!(st.copies(&stamp).len(), 3);
    }
    assert!(st.dir.join(format!("snap-{first}.json.twins-mine")).exists(), "not one of ours");
    assert_eq!(undo(&st, A, B, &stamp)["snapshots"], 1);
    assert_eq!(values(&st, A), vec![615, 602, 615]);
    let _ = std::fs::remove_dir_all(&base);
    // the clock was 31 days ahead for one look
    let (base, st) = store("g2b", &hist(&v));
    let r = fixed(&st, true, NOW);
    report(&st, NOW + 31 * 86400);
    let l = report(&st, NOW)["last"].clone();
    assert_eq!((&l["stamp"], l["at"].as_str()), (&r["stamp"], Some("2027-01-15T08:00:00Z")));
    assert!(report(&st, NOW - 86400)["last"]["at"].is_null(), "a time still to come is not shown");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn g4_a_snapshot_that_holds_only_one_of_the_two_is_named_and_left() {
    let mut s = hist(&[(615, 602), (602, 615), (602, 615), (602, 615), (615, 602), (615, 602)]);
    s[2].rows.remove(1);
    s[3].rows[0].inf_x10 = None;
    s[5].rows.remove(0);         // after the stretch: not part of it
    let (base, st) = store("g4", &s);
    let times = json!(["2026-12-03T10:00:00Z", "2026-12-04T10:00:00Z"]);
    assert_eq!(report(&st, NOW)["found"][0]["left"], times, "said before the click");
    let r = fixed(&st, true, NOW);
    assert_eq!((r["snapshots"].as_i64(), &r["left"]), (Some(1), &times), "and after it");
    let v: Vec<_> = st.all().iter().map(|x| [A, B].map(|n| x.rows.iter().find(|r| r.system == n).and_then(|r| r.inf_x10))).collect();
    assert_eq!(v, vec![[Some(615), Some(602)], [Some(615), Some(602)], [Some(602), None], [None, Some(615)], [Some(615), Some(602)], [None, Some(602)]], "not guessed");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn g5_undo_changes_nothing_when_a_snapshot_of_the_repair_is_gone_or_moved() {
    for moved in [true, false] {
        let (base, st) = store("g5", &hist(&[(615, 602), (602, 615), (602, 615), (615, 602)]));
        let r = fixed(&st, true, NOW);
        // an older version gave the second snapshot another time, or deleted it, and left the copy where it was
        let mut x = st.all()[1].clone();
        std::fs::remove_file(st.dir.join(format!("snap-{}.json", x.id))).unwrap();
        crate::store::unmirror(&st.dir.join(format!("snap-{}.json", x.id)));
        if moved { x.id = "20261202T100500".into(); x.data_utc = "2026-12-02T10:05:00Z".into(); st.save(x).unwrap(); }
        std::fs::remove_file(st.dir.join("index.json")).unwrap();
        let before = json!(st.all());
        let u = undo(&st, A, B, r["stamp"].as_str().unwrap());
        assert_eq!((u["ok"].as_bool(), u["code"].as_str()), (Some(false), Some("moved")), "{u}");
        assert_eq!(json!(st.all()), before);
        let _ = std::fs::remove_dir_all(&base);
    }
}
