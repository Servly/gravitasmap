//! Tests of the areas' data (feedback row 10): nothing the player drove, drew or saved gets lost when a file is held, damaged or read again.
//! Every one of them failed on the first version (commit 066fe38). Files only in a temporary folder.
use super::list::Imported;
use super::shape::{self, Edge};
use super::*;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const R: f64 = 1_036_862.4375;
const P0: (f64, f64) = (4.744758, 23.822693);
const SRV: u64 = HAS_LAT_LONG | 1 << 26;
const SHIP: u64 = HAS_LAT_LONG | 1 << 24;
const BODY: &str = "Demo A 1";

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn tmp(n: &str) -> Dir { let d = std::env::temp_dir().join(format!("gv_areas_{n}_{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Dir(d) }
fn status(body: &str, p: (f64, f64)) -> Value { json!({"BodyName": body, "PlanetRadius": R, "Latitude": p.0, "Longitude": p.1, "Heading": 0, "Altitude": 0}) }
fn off(p: (f64, f64), east: f64, north: f64) -> (f64, f64) { let q = ball::dest(R, p.0, p.1, east.atan2(north).to_degrees(), east.hypot(north)); ((q.0 * 1e6).round() / 1e6, (q.1 * 1e6).round() / 1e6) }
/// A list with one place, the player beside it in the SRV.
fn with_place(d: &Dir) -> (State, u64) {
    let mut s = State::new(Some(d.0.clone()), List::new());
    s.feed(&status(BODY, P0), SRV);
    let id = s.add_place(&json!({"body": BODY, "lat": P0.0, "lon": P0.1, "note": "spot"})).unwrap().id;
    (s, id)
}
/// Round the place, 300 m from it, 6 degrees a reading.
fn lap(s: &mut State, from: usize, to: usize) { for i in from..to { let a = i as f64 * 6.0_f64.to_radians(); s.feed(&status(BODY, off(P0, 300.0 * a.sin(), 300.0 * a.cos())), SRV); } }
/// Start pressed at the first position of the lap.
fn start(s: &mut State, id: u64) { lap(s, 0, 1); s.edge_start(id).unwrap(); }
fn held(p: &Path, share: u32) -> std::fs::File { std::fs::OpenOptions::new().read(true).share_mode(share).open(p).unwrap() }
fn longest(e: &Edge) -> f64 { e.pts.windows(2).map(|w| geo::distance(R, w[0].0, w[0].1, w[1].0, w[1].1)).fold(0.0, f64::max) }

#[test]
fn stop_keeps_the_line_when_the_list_cannot_be_written() {
    let d = tmp("stop");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 61);
    let n = s.edge.as_ref().unwrap().pts.len();
    let lock = held(&d.0.join(list::FILE), 0);
    assert!(s.edge_stop().is_err(), "it must not say saved");
    assert!(s.list.find(id).unwrap().x.shape.is_none(), "what is shown is what is kept");
    assert_eq!(s.edge.as_ref().map(|e| e.pts.len()), Some(n), "the line is still there");
    drop(lock);
    // the app is closed now: the whole line is there at the next start
    assert_eq!(Edge::load(&d.0).map(|e| (e.id, e.pts.len())), Some((id, n)));
    // or Stop again
    assert_eq!(s.edge_stop(), Ok(id));
    assert!(s.edge.is_none() && !d.0.join(shape::FILE).exists());
    assert!(list::load(&d.0).find(id).unwrap().x.shape.is_some());
}

#[test]
fn a_drive_never_goes_under_another_drives_head() {
    for old in [true, false] {
        let d = tmp(if old { "head1" } else { "head2" });
        let (mut s, id) = with_place(&d);
        let p = d.0.join(shape::FILE);
        if old {
            std::fs::write(&p, "{\"gravitas_edge\":1,\"id\":77,\"body\":\"Demo Z 9\",\"body_r_m\":500000}\n1 1\n1.001 1\n").unwrap();
            let lock = held(&p, 1); // (reading shared: writing and removing are refused)
            start(&mut s, id);
            lap(&mut s, 0, 5);
            drop(lock);
        } else {
            std::fs::create_dir(&p).unwrap(); // (no file yet, and it cannot be made)
            start(&mut s, id);
            lap(&mut s, 0, 5);
            std::fs::remove_dir(&p).unwrap();
        }
        lap(&mut s, 5, 61);
        let e = Edge::load(&d.0).expect("the drive is in the file");
        assert_eq!((e.id, e.body.as_str()), (id, BODY));
        assert!(e.pts.len() > 45 && longest(&e) < 100.0, "{} positions, the longest step {:.0} m", e.pts.len(), longest(&e));
    }
}

#[test]
fn a_damaged_file_loses_only_its_damaged_lines() {
    let d = tmp("hurt");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 61);
    let p = d.0.join(shape::FILE);
    let good = std::fs::read(&p).unwrap();
    let n = Edge::load(&d.0).unwrap().pts.len();
    let n_of = |b: &[u8]| { std::fs::write(&p, b).unwrap(); Edge::load(&d.0).map(|e| (e.id, e.body.clone(), e.pts.len(), longest(&e) < 100.0)) };
    let want = |n: usize| Some((id, BODY.to_string(), n, true));
    let mut b = good.clone(); let m = b.len() / 2; b[m] = 0xFF;
    assert_eq!(n_of(&b), want(n - 1), "one bad byte in the middle");
    let mut b = good.clone(); b[3] = b'#';
    assert_eq!(n_of(&b), want(n), "one bad byte in the head");
    let mut b = good.clone(); b[20] = 0xFF;
    assert_eq!(n_of(&b), want(n), "one bad byte in the head, no text");
    let mut b = good.clone(); let l = b.len(); for x in &mut b[l - 200..] { *x = 0; }
    let k = n_of(&b).expect("the end is zeros after a power cut");
    assert!(k.2 >= n - 12 && k.3, "{k:?}");
}

#[test]
fn a_file_with_nothing_to_go_on_with_is_taken_away_and_a_held_one_is_left() {
    let d = tmp("junk");
    let p = d.0.join(shape::FILE);
    let head = "{\"gravitas_edge\":1,\"id\":1,\"body\":\"Demo A 1\",\"body_r_m\":1036862.4}\n";
    for (what, text) in [("only the head", head), ("empty", ""), ("no head", "4.7 23.8\n4.8 23.9\n"), ("something else", "\u{0}\u{0}\u{0}")] {
        std::fs::write(&p, text).unwrap();
        assert!(Edge::load(&d.0).is_none(), "{what}");
        assert!(!p.exists(), "{what}: the file is gone");
    }
    std::fs::write(&p, format!("{head}4.7 23.8\n4.701 23.8\n")).unwrap();
    let lock = held(&p, 0);
    assert!(Edge::load(&d.0).is_none());
    drop(lock);
    assert_eq!(Edge::load(&d.0).map(|e| e.pts.len()), Some(2), "a file that could not be read is no damaged file: it waits for the next start");
}

#[test]
fn going_on_after_a_cut_file_never_joins_two_lines() {
    let d = tmp("cut");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 61);
    let p = d.0.join(shape::FILE);
    let good = std::fs::read(&p).unwrap();
    for cut in 0..45 {
        std::fs::write(&p, &good[..good.len() - cut]).unwrap();
        let mut e = Edge::load(&d.0).unwrap();
        e.go_on(None);
        for i in 0..40 { e.follow(&Fix { body: BODY.into(), radius: R, pos: Some(off(P0, i as f64 * 20.0, 300.0)), ..Fix::default() }, false); }
        let b = Edge::load(&d.0).unwrap();
        assert!(b.pts.len() > 80 && b.pts[..] == e.pts[..b.pts.len()], "cut {cut}: {} positions of {}, the longest step {:.0} m", b.pts.len(), e.pts.len(), longest(&b));
    }
}

#[test]
fn an_append_that_went_only_half_way_is_made_good() {
    let d = tmp("half");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 35);
    // (a disk that was full for a moment: a piece of a line is in the file)
    let p = d.0.join(shape::FILE);
    let mut b = std::fs::read(&p).unwrap(); b.extend_from_slice(b"4"); std::fs::write(&p, &b).unwrap();
    lap(&mut s, 35, 61);
    let e = Edge::load(&d.0).unwrap();
    assert!(e.pts.len() > 45 && longest(&e) < 100.0, "{} positions, the longest step {:.0} m", e.pts.len(), longest(&e));
}

#[test]
fn the_gaps_are_the_same_after_a_restart() {
    let d = tmp("gaps");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 20);
    s.feed(&json!({}), 0); // (no position for a while)
    let at = off(P0, 300.0 * 114f64.to_radians().sin() + 120.0, 300.0 * 114f64.to_radians().cos());
    for i in 0..40 { s.feed(&status(BODY, off(at, i as f64 * 20.0, 0.0)), SRV); }
    let e = s.edge.as_ref().unwrap();
    assert_eq!((e.gaps, e.gap_m.round()), (1, 120.0));
    let b = Edge::load(&d.0).unwrap();
    assert_eq!((b.gaps, b.gap_m.round()), (1, 120.0));
}

#[test]
fn a_finished_line_does_not_come_back_when_its_file_cannot_be_removed() {
    let d = tmp("held");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 61);
    let lock = held(&d.0.join(shape::FILE), 1 | 2); // (reading and writing shared, removing not)
    s.edge_stop().unwrap();
    drop(lock);
    assert!(Edge::load(&d.0).is_none());
}

#[test]
fn a_start_in_the_air_says_so_and_the_first_metres_are_kept() {
    let d = tmp("air");
    let (mut s, id) = with_place(&d);
    s.feed(&status(BODY, P0), SHIP);
    s.edge_start(id).unwrap();
    for i in 0..30 { s.feed(&status(BODY, off(P0, i as f64 * 30.0, 0.0)), SHIP); }
    let e = s.live_json()["edge"].clone();
    assert_eq!(e["n"], 0);
    assert!(e["away"] != json!(false) && !e["away"].is_null(), "why nothing is counted: {e}");
    assert!(Edge::load(&d.0).is_none() && !d.0.join(shape::FILE).exists());
    lap(&mut s, 0, 3);
    let e = s.live_json()["edge"].clone();
    assert!(e["n"] == 3 && (e["away"] == json!(false) || e["away"].is_null()), "{e}");
    assert!(Edge::load(&d.0).is_some_and(|e| !e.pts.is_empty()), "closed after three positions: the drive is not gone without a word");
}

/// A place as the tests need it: no position when `at` is false.
fn place(note: &str, at: bool, ring: f64, no: u32, mined: &str) -> Wp {
    let mut w = Wp::blank(0);
    (w.system, w.body, w.note) = ("Demo".into(), BODY.into(), note.into());
    if at { (w.lat, w.lon) = (Some(P0.0), Some(P0.1)); }
    w.x.ring_m = (ring > 0.0).then_some(ring);
    w.x.location_no = (no > 0).then_some(no);
    w.x.mined = mined.into();
    w
}
fn list_of(w: Vec<Wp>) -> List { let mut l = List::new(); for x in w { l.add(x); } l }
fn what(l: &List) -> Vec<String> { let mut v: Vec<String> = l.items.iter().map(|w| format!("{} {:?} {:?} {:?} {}", w.note, w.lat, w.x.ring_m, w.x.location_no, w.x.mined)).collect(); v.sort(); v }

#[test]
fn an_import_gives_back_every_place_that_was_exported() {
    let mut l = list_of(vec![place("Iridium", true, 5000.0, 1, ""), place("Iridium", true, 2000.0, 2, ""), place("", true, 1000.0, 0, ""), place("", true, 0.0, 0, "")]);
    for no in 1..=5 { l.add(place("", false, 0.0, no, &format!("Good {no}"))); }
    for (kind, text) in [("json", l.export_json()), ("csv", l.csv())] {
        let mut n = List::new();
        let r = n.import_any(&text);
        assert_eq!((r.added, r.already), (9, 0), "{kind}");
        assert_eq!(what(&n), what(&l), "{kind}");
        // the same file twice adds nothing, and nothing changes
        let r = n.import_any(&text);
        assert_eq!(r, Imported { already: 9, ..Imported::default() }, "{kind}, again");
        assert_eq!(what(&n), what(&l), "{kind}, again");
        // one of them alone, into a list that has another one
        let mut one = list_of(vec![place("", false, 0.0, 1, "Good 1")]);
        one.import_any(&list_of(vec![place("", false, 0.0, 2, "Good 2")]).export_json());
        assert_eq!(one.items.len(), 2, "{kind}: location 2 is not location 1");
    }
}

#[test]
fn a_shape_that_comes_by_an_import_is_measured_at_once() {
    let mut s = State::new(None, List::new());
    s.feed(&status(BODY, P0), SRV);
    let id = s.add_place(&json!({"body": BODY, "system": "Demo", "lat": P0.0, "lon": P0.1, "note": "spot"})).unwrap().id;
    let file = json!({"gravitas_waypoints": 1, "items": [{"system": "Demo", "body": BODY, "note": "spot", "lat": P0.0, "lon": P0.1, "shape": {"by": "clicked", "pts": [[4.74, 23.82], [4.75, 23.82], [4.75, 23.84]]}}]}).to_string();
    assert_eq!(s.list.import_any(&file).filled, 1);
    let k = s.list.find(id).unwrap().x.shape.as_ref().and_then(|x| x.km2);
    assert!(k.is_some_and(|k| (k - 0.0327).abs() < 0.001), "{k:?}");
}

#[test]
fn an_import_never_doubles_what_is_there() {
    let count = |have: Vec<Wp>, file: Vec<Wp>| { let mut n = list_of(have); let t = list_of(file); let mut r = n.import_any(&t.export_json()); r.bad = n.items.len(); let again = n.import_any(&t.csv()); assert_eq!((again.added, again.filled), (0, 0), "the same file again, as CSV: {:?}", what(&n)); (r.added, r.already, r.filled, r.bad, what(&n)) };
    let (ring, bare) = (|| place("", true, 5000.0, 0, ""), || place("", true, 0.0, 0, ""));
    // an old export (it knows nothing of the new fields) into the list as it is now
    let two = || vec![place("Iridium", true, 5000.0, 1, ""), place("Iridium", true, 2000.0, 2, "")];
    let old = || vec![place("Iridium", true, 0.0, 0, ""), place("Iridium", true, 0.0, 0, "")];
    let r = count(two(), old());
    assert_eq!((r.0, r.1, r.2, r.3), (0, 2, 0, 2));
    // the other way round: a list whose fields an older GRAVITAS dropped gets them back, each place its own
    let r = count(vec![place("Iridium", true, 0.0, 0, "")], two());
    assert_eq!((r.0, r.1, r.2, r.3), (1, 1, 1, 2));
    // a place with a ring and one without on one spot, whichever comes first
    for file in [vec![ring(), bare()], vec![bare(), ring()]] {
        for have in [vec![ring(), bare()], vec![bare(), ring()]] { let r = count(have, file.clone()); assert_eq!((r.0, r.2, r.3), (0, 0, 2)); }
        let r = count(vec![], file.clone()); assert_eq!((r.0, r.3), (2, 2));
        let r = count(vec![place("", true, 5000.0, 0, "Gold")], file); assert_eq!((r.0, r.1, r.3), (1, 1, 2), "the ring is the place with the ring");
    }
    // the ring was changed here after the export: the same place, and what is here stays
    let r = count(vec![place("a", true, 7000.0, 0, "Gold")], vec![place("a", true, 5000.0, 0, "Iridium")]);
    assert_eq!((r.0, r.1, r.2, r.3), (0, 1, 0, 1));
    assert_eq!(r.4, what(&list_of(vec![place("a", true, 7000.0, 0, "Gold")])));
    // ... but another location number is another place, and so is another good where no position says it is the same spot
    let r = count(vec![place("a", true, 7000.0, 3, "")], vec![place("a", true, 7000.0, 4, "")]);
    assert_eq!((r.0, r.3), (1, 2));
    let r = count(vec![place("", false, 0.0, 0, "Gold")], vec![place("", false, 0.0, 0, "Iridium")]);
    assert_eq!((r.0, r.3), (1, 2));
    let r = count(vec![place("", false, 0.0, 3, "Gold")], vec![place("", false, 0.0, 3, "Iridium")]);
    assert_eq!((r.0, r.1, r.3), (0, 1, 1), "location 3 is location 3");
    // (a place with a note and no position, its rigs written here after the export: the note says which one it is)
    let r = count(vec![place("Ice field", false, 2000.0, 0, "Gold")], vec![place("Ice field", false, 1000.0, 0, "Gold")]);
    assert_eq!((r.0, r.1, r.3), (0, 1, 1));
    // many places on one spot are no work
    let many = |ring: f64| (1..=3000).map(|i| place("", false, ring, i, "")).collect::<Vec<_>>();
    let (mut n, t) = (list_of(many(0.0)), list_of(many(1000.0)).export_json());
    let t0 = Instant::now();
    assert_eq!((n.import_any(&t).filled, n.items.len()), (3000, 3000));
    println!("3000 places without a position matched one by one in {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
}

#[test]
fn a_deleted_place_takes_its_line_along_only_when_the_list_is_written() {
    let d = tmp("del");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 40);
    let lock = held(&d.0.join(list::FILE), 0);
    assert!(s.delete(id) && s.edge.is_none());
    drop(lock);
    assert!(list::load(&d.0).find(id).is_some() && Edge::load(&d.0).is_some(), "not written: both are there again at the next start");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 40);
    assert!(s.delete(id) && s.edge.is_none());
    assert!(list::load(&d.0).find(id).is_none() && !d.0.join(shape::FILE).exists());
}

#[test]
fn what_was_driven_while_nobody_looked_counts_as_missing() {
    let d = tmp("off");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 20);
    s.edge.as_mut().unwrap().leave(); // (Waypoints switched off: set_mode)
    assert_eq!(s.live_json()["edge"]["away"], "pos");
    lap(&mut s, 23, 24);
    let e = s.edge.as_mut().unwrap();
    assert_eq!((e.gaps, e.gap_m.round(), e.away), (1, 125.0, None));
    // the app closes: every position is in the file, not only every fifteenth
    e.save();
    let n = e.pts.len();
    assert_eq!(Edge::load(&d.0).map(|e| (e.pts.len(), e.gaps)), Some((n, 1)));
}

#[test]
fn a_shape_too_big_to_measure_does_not_write_the_list_again_and_again() {
    let mut s = State::new(None, List::new());
    s.feed(&status(BODY, P0), SRV);
    let id = s.add_place(&json!({"body": BODY, "lat": P0.0, "lon": P0.1, "note": "spot"})).unwrap().id;
    s.list.find_mut(id).unwrap().x.shape = shape::Shape::make(shape::By::Clicked, &[(0.0, 0.0), (0.0, 120.0), (0.0, -120.0)], Some(R));
    assert!(s.list.find(id).unwrap().x.shape.as_ref().is_some_and(|x| x.km2.is_none()));
    let rev = s.rev;
    for _ in 0..3 { s.feed(&status("Elsewhere 2", P0), SRV); s.feed(&status(BODY, P0), SRV); }
    assert_eq!(s.rev, rev);
}

#[test]
fn a_deleted_places_line_goes_with_the_next_list_that_is_written() {
    let d = tmp("del2");
    let (mut s, id) = with_place(&d);
    let file = d.0.join(shape::FILE);
    let drive_and_delete = |s: &mut State, id: u64| { start(s, id); lap(s, 0, 61); let lock = held(&d.0.join(list::FILE), 0); assert!(s.delete(id) && s.edge.is_none()); drop(lock); assert!(file.exists(), "not written yet: it stays"); };
    drive_and_delete(&mut s, id);
    let other = s.add_place(&json!({"body": BODY, "lat": P0.0, "lon": P0.1, "note": "another"})).unwrap().id;
    assert!(!file.exists(), "the list is written without the place: its line goes");
    // ... but not the line of a drive that was started since
    drive_and_delete(&mut s, other);
    let id = s.list.add(place("third", true, 0.0, 0, ""));
    start(&mut s, id);
    lap(&mut s, 0, 61);
    s.changed();
    assert_eq!(Edge::load(&d.0).map(|e| e.id), Some(id));
}

#[test]
fn a_line_without_its_place_is_thrown_away_at_the_start() {
    let d = tmp("orphan");
    let (mut s, id) = with_place(&d);
    start(&mut s, id);
    lap(&mut s, 0, 61);
    let file = d.0.join(shape::FILE);
    assert!(State::open(d.0.clone()).edge.is_some_and(|e| e.id == id), "its place is there: it waits");
    // the list could not be read at all (it is empty and new): that is no reason to throw a drive away
    let l = d.0.join(list::FILE);
    std::fs::rename(&l, d.0.join("aside")).unwrap();
    assert!(State::open(d.0.clone()).edge.is_some());
    std::fs::rename(d.0.join("aside"), &l).unwrap();
    // the place was deleted, the line's file stayed (the app ended in between)
    let keep = std::fs::read(&file).unwrap();
    assert!(s.delete(id) && !file.exists());
    std::fs::write(&file, keep).unwrap();
    assert!(State::open(d.0.clone()).edge.is_none());
    assert!(!file.exists());
}
