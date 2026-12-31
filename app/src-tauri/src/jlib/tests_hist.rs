//! Tests of the History list (hist.rs). Every Journal here is made up in a temp folder. The one ignored test reads a copy of real Journals (GRAVITAS_JOURNAL_DIR).
use super::*;
use std::collections::HashSet;
use std::fs;
use std::io::Write;

fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("gv-jlib-hist-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
fn ln(ts: &str, ev: &str, rest: &str) -> String { format!("{{ \"timestamp\":\"{ts}\", \"event\":\"{ev}\"{}{rest} }}\n", if rest.is_empty() { "" } else { ", " }) }
fn put(d: &Path, name: &str, lines: &[String]) { fs::write(d.join(name), lines.concat()).unwrap(); }
fn add(d: &Path, name: &str, text: &str) { fs::OpenOptions::new().append(true).open(d.join(name)).unwrap().write_all(text.as_bytes()).unwrap(); }
/// the window's side: ask, wait for the reading, give the last answer
fn ask(sh: &Arc<Shared>, q: Value) -> Value {
    let mut r = sh.hist_look(&json!({ "q": q }));
    let id = r["id"].clone();
    while r["run"] == true || r["scanning"] == true { std::thread::sleep(Duration::from_millis(2)); r = sh.hist_look(&json!({ "id": id })); }   // (the first question starts a look at the folder)
    r
}
fn rows(sh: &Shared, r: &Value, from: u64, n: usize) -> Vec<(String, u64, String)> {
    let v = sh.hist_rows(r["id"].as_u64().unwrap(), from, n);
    assert!(v["error"].is_null(), "{v}");
    v["rows"].as_array().unwrap().iter().map(|x| (v["files"][x[0].as_u64().unwrap() as usize].as_str().unwrap().to_string(), x[1].as_u64().unwrap(), x[3].as_str().unwrap().to_string())).collect()
}
const A: &str = "Journal.2026-08-01T100000.01.log";
const B: &str = "Journal.2026-08-02T100000.01.log";
const C: &str = "Journal.2026-08-03T100000.01.log";
fn three(d: &Path) -> Arc<Shared> {
    put(d, A, &[ln("2026-08-01T10:00:00Z", "Fileheader", "\"part\":1"), ln("2026-08-01T10:00:01Z", "Music", "\"MusicTrack\":\"MainMenu\""), ln("2026-08-01T10:01:00Z", "FSDJump", "\"StarSystem\":\"Sol\""), "{ \"timestamp\":\"2026-08-01T10:01:30Z\", \"nothing\":1 }\n".into()]);
    put(d, B, &[ln("2026-08-02T10:00:00Z", "Music", "\"MusicTrack\":\"Exploration\""), ln("2026-08-02T10:00:01Z", "Music", "\"MusicTrack\":\"Combat\"")]);
    put(d, C, &[ln("2026-08-03T10:00:00Z", "ShieldState", "\"ShieldsUp\":false"), ln("2026-08-03T10:00:05Z", "Music", "\"MusicTrack\":\"Combat\""), ln("2026-08-03T10:00:09Z", "ShieldState", "\"ShieldsUp\":true"), ln("2026-08-03T10:01:00Z", "Docked", "\"StationName\":\"Galileo\", \"StarSystem\":\"Sol\", \"StationServices\":[\"dock\"]")]);
    let sh = Shared::new(Some(d.to_path_buf()));
    sh.look();
    sh
}
fn at(r: &[(String, u64, String)]) -> Vec<(&str, u64)> { r.iter().map(|x| (x.0.as_str(), x.1)).collect() }

#[test]
fn hist_every_line_newest_first_and_the_quiet_ones_counted() {
    let d = tmp("all");
    let sh = three(&d);
    let r = ask(&sh, json!({ "hide": ["Music"], "quiet": false }));
    assert_eq!((r["total"].as_u64(), r["hidden"].as_u64(), r["files"].as_u64()), (Some(10), Some(0), Some(3)));
    assert_eq!(at(&rows(&sh, &r, 0, 100)), vec![(C, 3), (C, 2), (C, 1), (C, 0), (B, 1), (B, 0), (A, 3), (A, 2), (A, 1), (A, 0)]);
    let r = ask(&sh, json!({ "hide": ["Music"], "quiet": true }));
    assert_eq!((r["total"].as_u64(), r["hidden"].as_u64()), (Some(6), Some(4)));
    assert_eq!(at(&rows(&sh, &r, 0, 100)), vec![(C, 3), (C, 2), (C, 0), (A, 3), (A, 2), (A, 0)]);
    assert_eq!(at(&rows(&sh, &r, 2, 2)), vec![(C, 0), (A, 3)]);
    assert_eq!(rows(&sh, &r, 6, 5), vec![]);
    let r = ask(&sh, json!({ "kinds": ["ShieldState", "Music"], "hide": ["Music"], "quiet": true }));
    assert_eq!((r["total"].as_u64(), r["hidden"].as_u64()), (Some(2), Some(4)));
    assert_eq!(at(&rows(&sh, &r, 0, 9)), vec![(C, 2), (C, 0)]);
    let _ = fs::remove_dir_all(&d);
}

/// Second Screen: this window and the other device's page each have their own list and their own question.
#[test]
fn a_clock_that_no_place_on_earth_has_is_no_clock() {
    let q = crate::jlib::ask::Query::from_json(&json!({ "words": ["21:0"], "tz": [[i64::MIN, i64::MAX], [0, 7200], [i64::MAX, i64::MIN], [5, -86_401]] }));
    assert_eq!(q.tz, vec![(0, 7200)]);
}

/// Second Screen: its page may start the library, but this PC's setting is only changed by a press at this PC.
#[test]
fn the_other_page_changes_no_setting() {
    let d = tmp("lent");
    let sh = three(&d);
    sh.enabled.store(false, Ordering::SeqCst);
    let s2 = sh.clone();
    std::thread::spawn(move || { work_for(FAR); s2.start(); }).join().unwrap();
    assert!(sh.enabled.load(Ordering::SeqCst) && sh.lent.load(Ordering::SeqCst));
    sh.start();
    assert!(!sh.lent.load(Ordering::SeqCst), "pressed here: it is this PC's own choice now");
    let s2 = sh.clone();
    std::thread::spawn(move || { work_for(FAR); s2.start(); }).join().unwrap();
    assert!(!sh.lent.load(Ordering::SeqCst));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn hist_two_windows_do_not_take_each_other_s_list() {
    let d = tmp("windows");
    let sh = three(&d);
    sh.open[HERE].store(true, Ordering::SeqCst);
    sh.open[FAR].store(true, Ordering::SeqCst);
    let here = ask(&sh, json!({ "hide": ["Music"], "quiet": false }));
    let s2 = sh.clone();
    let there = std::thread::spawn(move || { work_for(FAR); let r = ask(&s2, json!({ "kinds": ["ShieldState"], "hide": [], "quiet": false })); let n = rows(&s2, &r, 0, 9).len(); (r["total"].as_u64(), n) }).join().unwrap();
    assert_eq!(there, (Some(2), 2));
    assert_eq!(rows(&sh, &here, 0, 100).len(), 10, "this window's list is still there");
    assert_eq!(sh.hist_look(&json!({ "id": here["id"] }))["total"], 10);
    // the same with a question that is still open: its number says nothing to the other side, neither to read it nor to stop it
    let q = sh.ask_of(crate::jlib::ask::Query::from_json(&json!({ "words": ["Music"] })), HERE)["id"].as_u64().unwrap();
    let s2 = sh.clone();
    let theirs = std::thread::spawn(move || { work_for(FAR); let own = s2.ask_of(crate::jlib::ask::Query::from_json(&json!({ "words": ["Shield"] })), FAR)["id"].as_u64().unwrap(); (s2.poll(q, 0)["gone"] == true, s2.stop(q), s2.poll(own, 0)["gone"] == true, own) }).join().unwrap();
    assert_eq!((theirs.0, theirs.1, theirs.2), (true, false, false));
    assert!(sh.poll(q, 0)["gone"] != true && sh.poll(q, 0)["stopped"] != true && sh.poll(theirs.3, 0)["gone"] == true && !sh.stop(theirs.3));
    // the other page is left: only its list goes. This one is left too: all goes
    sh.idle_of(FAR);
    assert_eq!(rows(&sh, &here, 0, 100).len(), 10);
    sh.idle_of(HERE);
    assert_eq!(sh.hist_look(&json!({ "id": here["id"] }))["gone"], true);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn hist_words_values_field_names_and_what_the_row_says() {
    let d = tmp("words");
    let sh = three(&d);
    let f = |w: &[&str], fixed: Value, quiet: bool, names: bool| ask(&sh, json!({ "hide": ["Music"], "quiet": quiet, "words": w, "fixed": fixed, "names": names }));
    let r = f(&["sol"], json!([]), true, false);
    assert_eq!(at(&rows(&sh, &r, 0, 9)), vec![(C, 3), (A, 2)]);
    // a word of a row: one kind always, another only when the line has it
    let r = f(&["comba"], json!([]), true, false);
    assert_eq!((r["total"].as_u64(), r["hidden"].as_u64()), (Some(0), Some(2)));
    let r = f(&["comba"], json!([]), false, false);
    assert_eq!(at(&rows(&sh, &r, 0, 9)), vec![(C, 1), (B, 1)]);
    let r = f(&["down"], json!([[0, "ShieldState", "\"ShieldsUp\":false", "Shields down"]]), true, false);
    assert_eq!(at(&rows(&sh, &r, 0, 9)), vec![(C, 0)]);
    let r = f(&["landed", "sol"], json!([[0, "Docked", "", "Landed at"]]), true, false);
    assert_eq!(at(&rows(&sh, &r, 0, 9)), vec![(C, 3)]);
    // a share and a small number as the page writes them, and as someone wrote them in a text
    let ways = |w: &str| ask::variants(w).into_iter().map(|b| String::from_utf8(b).unwrap()).collect::<Vec<_>>();
    assert_eq!((ways("59%"), ways("5%"), ways("9,5"), ways("9,555"), ways("100%")), (vec!["59%".to_string(), "0.59".into()], vec!["5%".to_string(), "0.05".into()], vec!["9,5".to_string(), "9.5".into()], ways("9,555"), vec!["100%".to_string()]));
    // a word that stands only in a field name is counted apart and shown when it is wanted
    let r = f(&["stationserv"], json!([]), true, false);
    assert_eq!((r["total"].as_u64(), r["names"].as_u64()), (Some(0), Some(1)));
    let r = f(&["stationserv"], json!([]), true, true);
    assert_eq!(at(&rows(&sh, &r, 0, 9)), vec![(C, 3)]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn hist_follows_a_journal_that_grows_and_a_new_one() {
    let d = tmp("live");
    let sh = three(&d);
    for words in [json!([]), json!(["sol"])] {
        let r = ask(&sh, json!({ "hide": ["Music"], "quiet": true, "words": words }));
        let (id, n) = (r["id"].clone(), r["total"].as_u64().unwrap());
        // nothing new: the list does not move
        let r2 = sh.hist_look(&json!({ "id": id }));
        assert_eq!((r2["moved"].as_bool(), r2["stamp"].clone(), r2["front"].as_i64()), (Some(false), r["stamp"].clone(), Some(0)));
        // half a line is no row, then it is
        let whole = ln("2026-08-03T10:02:00Z", "FSDJump", "\"StarSystem\":\"Sol\"");
        add(&d, C, &whole[..40]);
        assert_eq!(sh.hist_look(&json!({ "id": id }))["total"].as_u64(), Some(n));
        add(&d, C, &whole[40..]);
        add(&d, C, &ln("2026-08-03T10:02:01Z", "Music", "\"MusicTrack\":\"Sol\""));
        let r3 = sh.hist_look(&json!({ "id": id, "at": [A, 2] }));
        assert_eq!((r3["total"].as_u64(), r3["front"].as_i64(), r3["keep"].as_bool()), (Some(n + 1), Some(1), Some(true)), "{r3}");
        assert_eq!(rows(&sh, &r3, 0, 1)[0].2, "FSDJump");
        // all of the list as a whole read would give it
        let whole = ask(&sh, json!({ "hide": ["Music"], "quiet": true, "words": words }));
        let long = rows(&sh, &whole, 0, 100);
        assert_eq!(long.len() as u64, whole["total"].as_u64().unwrap());
    }
    // half a line that ends with a brace looks whole and is a row. Its text was read, and is read again when the rest has come
    let r = ask(&sh, json!({}));
    let text = |sh: &Shared, r: &Value| sh.hist_rows(r["id"].as_u64().unwrap(), 0, 1)["rows"][0][4].as_str().unwrap().to_string();
    let whole = ln("2026-08-03T10:03:00Z", "MissionCompleted", "\"FactionEffects\":[ { \"Effect\":\"x\" } ], \"Reward\":777");
    let cut = whole.find(" ], ").unwrap();
    add(&d, C, &whole[..cut]);
    let r2 = sh.hist_look(&json!({ "id": r["id"] }));
    assert_eq!((r2["front"].as_i64(), text(&sh, &r2).as_str()), (Some(1), &whole[..cut]));
    add(&d, C, &whole[cut..]);
    let r3 = sh.hist_look(&json!({ "id": r["id"] }));
    assert_eq!((r3["front"].as_i64(), r3["stamp"] != r2["stamp"], text(&sh, &r3).as_str()), (Some(0), true, whole.trim_end()));
    // the game starts a new Journal: a look at the folder brings it, its rows are on top
    let r = ask(&sh, json!({ "hide": ["Music"], "quiet": true, "words": ["sol"] }));
    let n = r["total"].as_u64().unwrap();
    let e = "Journal.2026-08-04T100000.01.log";
    put(&d, e, &[ln("2026-08-04T10:00:00Z", "Fileheader", "\"part\":1"), ln("2026-08-04T10:00:30Z", "Location", "\"StarSystem\":\"Sol\"")]);
    sh.look();
    let r2 = sh.hist_look(&json!({ "id": r["id"], "at": [C, 3] }));
    assert_eq!((r2["total"].as_u64(), r2["front"].as_i64(), r2["keep"].as_bool()), (Some(n + 1), Some(1), Some(true)));
    assert_eq!(at(&rows(&sh, &r2, 0, 1)), vec![(e, 1)]);
    // a Journal of long ago that was not there before, in the middle: the row at the top of the screen says how far it moved
    let old = "Journal.2026-08-02T200000.01.log";
    put(&d, old, &[ln("2026-08-02T20:00:00Z", "Location", "\"StarSystem\":\"Sol\"")]);
    sh.look();
    let r3 = sh.hist_look(&json!({ "id": r["id"], "at": [A, 2] }));
    assert_eq!((r3["total"].as_u64(), r3["front"].as_i64(), r3["keep"].as_bool()), (Some(n + 2), Some(1), Some(false)), "{r3}");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn hist_lets_go_when_the_page_is_left_and_the_library_closed() {
    let d = tmp("idle");
    let sh = three(&d);
    let r = ask(&sh, json!({ "words": ["sol"] }));
    sh.idle();
    assert_eq!(sh.hist_look(&json!({ "id": r["id"] }))["gone"], true);
    assert_eq!(sh.hist_rows(r["id"].as_u64().unwrap(), 0, 5)["gone"], true);
    let r = ask(&sh, json!({ "words": ["sol"] }));
    assert_eq!(r["total"].as_u64(), Some(2));
    sh.close();
    assert_eq!(sh.hist_look(&json!({ "id": r["id"] }))["enabled"], false);
    let _ = fs::remove_dir_all(&d);
}

/// a very long line comes with its beginning only, a Journal of more lines than the cards go to has rows for the lines it has cards of, an unreadable one leaves gaps
#[test]
fn hist_long_lines_long_journals_and_a_journal_that_is_gone() {
    let d = tmp("long");
    let big = format!("\"Ship\":\"anaconda\", \"X\":\"{}\"", "y".repeat(40_000));
    put(&d, A, &[ln("2026-08-01T10:00:00Z", "Loadout", &big), ln("2026-08-01T10:00:01Z", "Shutdown", "")]);
    let mut many = String::new();
    for i in 0..vol::MAX_LINES as u32 + 50 { many.push_str(&ln("2026-08-02T10:00:00Z", if i % 3 == 0 { "Music" } else { "Scan" }, "")); }
    fs::write(d.join(B), many).unwrap();
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let r = ask(&sh, json!({ "hide": ["Music"], "quiet": true }));
    assert_eq!((r["cut"].as_u64(), r["total"].as_u64(), r["hidden"].as_u64()), (Some(1), Some(400_002), Some(200_000)));
    let v = sh.hist_rows(r["id"].as_u64().unwrap(), 400_000, 5);
    assert_eq!((v["rows"][1][5].as_u64().unwrap() > 40_000, v["rows"][1][7].as_u64(), v["rows"][1][4].as_str().unwrap().len()), (true, Some(1), 1500));
    let w = ask(&sh, json!({ "hide": ["Music"], "quiet": true, "words": ["scan"] }));
    assert_eq!((w["total"].as_u64(), w["hidden"].as_u64()), (Some(400_000), Some(0)));
    assert_eq!(at(&rows(&sh, &w, 0, 1)), vec![(B, 599_999)]);
    fs::remove_file(d.join(A)).unwrap();
    let v = sh.hist_rows(w["id"].as_u64().unwrap(), 0, 2);
    assert!(v["error"].is_null());
    let r = ask(&sh, json!({ "hide": [], "quiet": false }));
    let n = r["total"].as_u64().unwrap();
    lock(&sh.cache).clear();
    let v = sh.hist_rows(r["id"].as_u64().unwrap(), n - 3, 5);
    assert_eq!((v["rows"].as_array().unwrap().len(), v["rows"][0].is_null(), v["rows"][1].is_null(), v["error"].is_null()), (3, false, true, false), "{v}");
    let _ = fs::remove_dir_all(&d);
}

/// all lines of a list as (Journal, line)
fn all(sh: &Shared, r: &Value) -> std::collections::BTreeSet<(String, u64)> {
    let (n, mut out, mut i) = (r["total"].as_u64().unwrap(), std::collections::BTreeSet::new(), 0);
    while i < n { let v = rows(sh, r, i, 200); assert!(!v.is_empty()); i += v.len() as u64; out.extend(v.into_iter().map(|x| (x.0, x.1))); }
    assert_eq!(out.len() as u64, n);
    out
}

#[test]
fn hist_places_fields_versions_and_a_time() {
    let d = tmp("filters");
    put(&d, A, &[ln("2026-08-01T10:00:00Z", "Fileheader", "\"part\":1, \"gameversion\":\"4.0.0.1\""), ln("2026-08-01T10:01:00Z", "FSDJump", "\"StarSystem\":\"Sol\""), ln("2026-08-01T10:02:00Z", "Docked", "\"StationName\":\"Galileo\", \"StarSystem\":\"Sol\"")]);
    put(&d, B, &[ln("2026-08-02T10:00:00Z", "Fileheader", "\"part\":1, \"gameversion\":\"4.5.0.0\""), ln("2026-08-02T10:01:00Z", "ReceiveText", "\"Message\":\"Resolve\", \"From\":\"x\""), ln("2026-08-02T10:02:00Z", "MissionAccepted", "\"DestinationSystem\":\"Sol\", \"Reward\":5")]);
    put(&d, C, &[ln("2026-08-03T10:00:00Z", "Fileheader", "\"part\":1, \"gameversion\":\"4.5.0.0\""), ln("2026-08-03T10:01:00Z", "Docked", "\"StationName\":\"Abraham\", \"StarSystem\":\"Lave\""), "{ \"event\":\"Odd\" }\n".into(), ln("2026-08-03T10:02:00Z", "Music", "\"MusicTrack\":\"Sol\"")]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let f = |q: Value| { let r = ask(&sh, q); let v = rows(&sh, &r, 0, 50).into_iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(); (v.iter().map(|x| (match x.0.as_str() { A => 'a', B => 'b', _ => 'c' }, x.1)).collect::<Vec<_>>(), r) };
    // a system is a whole name, in every line that has it, also in a Journal that never was there
    assert_eq!(f(json!({ "systems": ["sol"] })).0, vec![('c', 3), ('b', 2), ('a', 2), ('a', 1)]);
    assert_eq!(f(json!({ "systems": ["Sol", "Lave"], "kinds": ["Docked"] })).0, vec![('c', 1), ('a', 2)]);
    assert_eq!(f(json!({ "systems": ["Sol"], "stations": ["Galileo"] })).0, vec![('a', 2)]);
    // what the row says stands for a word, never for the place beside it
    let fixed = json!([[0, "Docked", "", "Landed at"], [0, "FSDJump", "", "landed"]]);
    assert_eq!(f(json!({ "words": ["landed"], "fixed": fixed, "systems": ["Lave"] })).0, vec![('c', 1)]);
    assert_eq!(f(json!({ "words": ["landed"], "fixed": fixed, "stations": ["Galileo"] })).0, vec![('a', 2)]);
    assert_eq!(f(json!({ "words": ["landed"], "fixed": fixed, "fields": ["StationName"] })).0, vec![('c', 1), ('a', 2)]);
    assert_eq!(f(json!({ "fields": ["Reward"] })).0, vec![('b', 2)]);
    assert_eq!(f(json!({ "fields": ["reward"] })).0, vec![]);
    // versions: with nothing else (the directory), with an event, with a word
    let (v, r) = f(json!({ "vers": ["4.5.0.0"] }));
    assert_eq!((v.len(), v[0], r["text"].as_bool(), r["out"]["ver"].as_u64()), (7, ('c', 3), Some(false), Some(1)));
    assert_eq!(f(json!({ "vers": ["4.5.0.0"], "kinds": ["Docked"] })).0, vec![('c', 1)]);
    assert_eq!(f(json!({ "vers": ["4.0.0.1"], "words": ["sol"] })).0, vec![('a', 2), ('a', 1)]);
    let (v, r) = f(json!({ "vers": ["4.5.0.0"], "hide": ["Music"], "quiet": true }));
    assert_eq!((v.len(), r["hidden"].as_u64()), (6, Some(1)));
    // a time: by the line, a line without a time has the one before it, the end is in it
    let t = |s: &str| lines::time_of(format!("{{ \"timestamp\":\"{s}\" }}").as_bytes()).unwrap();
    let (v, r) = f(json!({ "from": t("2026-08-02T10:02:00Z"), "to": t("2026-08-03T10:01:00Z") }));
    assert_eq!((v, r["out"]["time"].as_u64()), (vec![('c', 2), ('c', 1), ('c', 0), ('b', 2)], Some(1)));
    assert_eq!(f(json!({ "from": t("2026-08-03T00:00:00Z"), "words": ["sol"] })).0, vec![('c', 3)]);
    // it grows: the last line is looked at again with the time it has
    let r = ask(&sh, json!({ "from": t("2026-08-03T10:02:00Z") }));
    add(&d, C, "{ \"event\":\"Odd2\" }\n");
    let r2 = sh.hist_look(&json!({ "id": r["id"] }));
    assert_eq!((r["total"].as_u64(), r2["total"].as_u64()), (Some(1), Some(2)));
    let _ = fs::remove_dir_all(&d);
}

/// what the found lines add up to is the same whether a Journal was read at once or in pieces cut at every byte
#[test]
fn hist_sums_follow_a_journal_cut_anywhere() {
    let d = tmp("sums");
    let lines_ = [ln("2026-08-03T10:00:00Z", "Bounty", "\"Target\":\"vanguard\", \"VictimFaction\":\"Vanadium Co\""), ln("2026-08-03T10:00:01Z", "Cargo", "\"Vanity\":1, \"Inventory\":[ { \"Name\":\"vanadium\" } ]"), ln("2026-08-03T10:00:02Z", "Cargo", "\"Vanity\":2"), ln("2026-08-03T10:00:03Z", "Landed", "\"X\":[ { \"Van\":1 } ], \"Y\":3")];
    let body = lines_.concat();
    let q = json!({ "words": ["van"], "hide": ["Cargo"], "fixed": [[0, "Landed", "\"Y\":", "van here"]] });
    let look = |sh: &Arc<Shared>, r: &Value| { let v = sh.hist_files(&json!({ "id": r["id"], "since": 0, "pics": [C] })); (v["files"].to_string(), v["forms"].to_string(), v["fields"].to_string(), v["kinds"].to_string(), v["nkinds"].to_string(), v["pics"].to_string(), r["total"].clone(), r["names"].clone()) };
    fs::write(d.join(C), &body).unwrap();
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let whole = look(&sh, &ask(&sh, q.clone()));
    assert_eq!(whole.0, format!("[[\"{C}\",2,1,0,1]]"));
    assert_eq!((whole.1.as_str(), whole.2.as_str()), (r#"[["vanadium",1],["vanguard",1]]"#, r#"[["Van",1],["Vanity",2]]"#));
    for cut in 1..body.len() {
        fs::write(d.join(C), &body[..cut]).unwrap();
        let sh = Shared::new(Some(d.clone()));
        sh.look();
        let r = ask(&sh, q.clone());
        let mid = look(&sh, &r);
        add(&d, C, &body[cut..]);
        let r2 = sh.hist_look(&json!({ "id": r["id"] }));
        assert_eq!(look(&sh, &r2), whole, "cut at {cut}, then: {mid:?}");
    }
    let _ = fs::remove_dir_all(&d);
}

/// what no list can have is counted and told: a line over 1 MB (anywhere in the file, also as its last one), a Journal that ends in the middle of a line, one no program lets us read
#[test]
fn hist_tells_what_it_does_not_have() {
    let d = tmp("miss");
    let big = |e: &str| format!("{{ \"timestamp\":\"2026-08-01T10:00:05Z\", \"event\":\"Big\", \"X\":\"{}\" }}{e}", "y".repeat(lines::MAX_LINE));
    put(&d, A, &[ln("2026-08-01T10:00:00Z", "One", ""), big("\n"), ln("2026-08-01T10:00:09Z", "Two", ""), "{ \"timestamp\":\"2026-08-01T10:0".into()]);
    fs::write(d.join(B), [ln("2026-08-02T10:00:00Z", "One", ""), "z".repeat(9 << 20) + "\r\n", ln("2026-08-02T10:00:01Z", "Two", ""), big("")].concat()).unwrap();
    put(&d, C, &[ln("2026-08-03T10:00:00Z", "One", ""), "{ \"half".into()]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let r = ask(&sh, json!({}));
    assert_eq!((r["total"].as_u64(), r["lines"].as_u64(), r["miss"]["long"].as_u64(), r["miss"]["in"].as_array().map(Vec::len), r["miss"]["half"].as_u64()), (Some(5), Some(5), Some(3), Some(2), Some(1)), "{}", r["miss"]);
    // a grown Journal: nothing is counted twice, a half line that is whole now is none any more
    add(&d, C, "\":1 }\n");
    add(&d, C, &big("\n"));
    for i in 0..3 {
        add(&d, C, &ln("2026-08-03T10:00:09Z", "More", ""));
        let r = sh.hist_look(&json!({ "id": r["id"] }));
        assert_eq!((r["total"].as_u64(), r["miss"]["long"].as_u64(), r["miss"]["half"].as_u64()), (Some(7 + i), Some(4), Some(1)));
    }
    // held by another program without sharing: told, and there again when it is let go
    use std::os::windows::fs::OpenOptionsExt;
    let e = "Journal.2026-08-02T200000.01.log";
    put(&d, e, &[ln("2026-08-02T20:00:00Z", "One", "")]);
    let hold = fs::OpenOptions::new().read(true).share_mode(0).open(d.join(e)).unwrap();
    sh.look();
    assert_eq!(sh.hist_look(&json!({ "id": r["id"] }))["miss"]["unread"].as_u64(), Some(1));
    drop(hold);
    sh.look();
    let r = sh.hist_look(&json!({ "id": r["id"] }));
    assert_eq!((r["miss"]["unread"].as_u64(), r["total"].as_u64()), (Some(0), Some(10)));
    let _ = fs::remove_dir_all(&d);
}

/// two games: the Journal that ended just before the newest one began is followed as quickly as the newest
#[test]
fn hist_follows_two_games() {
    let d = tmp("two");
    let sh = three(&d);
    let e = "Journal.2026-08-03T100030.01.log";
    put(&d, e, &[ln("2026-08-03T10:00:30Z", "Fileheader", "\"part\":1")]);
    sh.look();
    let r = ask(&sh, json!({ "words": ["sol"] }));
    add(&d, C, &ln("2026-08-03T10:05:00Z", "FSDJump", "\"StarSystem\":\"Sol\""));
    let r2 = sh.hist_look(&json!({ "id": r["id"] }));
    assert_eq!(r2["total"].as_u64(), r["total"].as_u64().map(|n| n + 1));
    let _ = fs::remove_dir_all(&d);
}

/// Real Journals (a COPY, GRAVITAS_JOURNAL_DIR): times, memory, and every list compared with a plain reading of the files.
#[test]
fn hist_a_search_nobody_waits_for_stops() {
    let d = tmp("stop");
    // 60 Journals of 130 KB: enough for a thread of its own
    let body: Vec<String> = (0..1000).map(|i| ln("2026-08-01T10:00:00Z", "ReceiveText", &format!("\"Message\":\"{} number {i}\"", "words and words ".repeat(4)))).collect();
    for n in 0..60 { put(&d, &format!("Journal.2026-08-01T10{n:02}00.01.log"), &body); }
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let end = |s: &super::hist::Search| { let t = Instant::now(); while s.running.load(Ordering::SeqCst) { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(1)); } };
    let words = |w: &str| json!({ "q": { "words": [w] } });
    // the words are cleared: the reading for them ends, a list without words needs none
    sh.hist_look(&words("nothing has this"));
    let s = sh.hist_search().unwrap();
    assert_eq!(sh.hist_look(&json!({ "q": {} }))["total"], 60_000);
    assert!(s.stop.load(Ordering::SeqCst) && sh.hist_search().is_none());
    end(&s);
    // another word: the same
    sh.hist_look(&words("nothing"));
    let s = sh.hist_search().unwrap();
    let id = sh.hist_look(&words("number 7"))["id"].clone();
    assert!(s.stop.load(Ordering::SeqCst));
    // the page is left: it stops too, and goes on when the same list is asked for again. Nothing is lost and nothing counted twice
    let s = sh.hist_search().unwrap();
    assert_eq!(sh.hist_look(&json!({ "id": id, "stop": true }))["ok"], true);
    assert!(s.stop.load(Ordering::SeqCst));
    end(&s);
    // (the player stopped it: what the game writes is followed, the older ones stay unread)
    let k = sh.hist_look(&json!({ "id": id, "hold": true }))["total"].as_u64().unwrap();
    let e = "Journal.2026-08-02T100000.01.log";
    put(&d, e, &[ln("2026-08-02T10:00:00Z", "ReceiveText", "\"Message\":\"number 7\"")]);
    sh.look();
    for _ in 0..3 { let r = sh.hist_look(&json!({ "id": id, "hold": true })); assert_eq!((r["run"].as_bool(), r["total"].as_u64()), (Some(false), Some(k + 1))); }
    fs::remove_file(d.join(e)).unwrap();
    sh.look();
    let mut r = sh.hist_look(&json!({ "id": id }));
    while r["run"] == true { std::thread::sleep(Duration::from_millis(1)); r = sh.hist_look(&json!({ "id": id })); }
    assert_eq!((r["id"] == id, r["total"].as_u64()), (true, Some(60 * 111)), "7, 70 to 79, 700 to 799");
    let _ = fs::remove_dir_all(&d);
}

#[test]
#[ignore]
fn hist_real_numbers() {
    let Ok(dir) = std::env::var("GRAVITAS_JOURNAL_DIR") else { println!("SKIP: no GRAVITAS_JOURNAL_DIR"); return };
    let sh = Shared::new(Some(PathBuf::from(&dir)));
    let t = Instant::now(); sh.look();
    let (n, l) = { let l = lock(&sh.lib); (l.files.len(), l.lines()) };
    println!("directory: {n} files, {l} lines in {:?}", t.elapsed());
    let hide = ["Music", "FSSSignalDiscovered", "ShipLocker", "Cargo", "ReservoirReplenished", "Loadout"];
    let plain = |keep: &dyn Fn(&[u8]) -> bool| -> u64 { let names: Vec<String> = lock(&sh.lib).files.iter().map(|f| f.name.clone()).collect(); let mut n = 0; for f in &names { let _ = lines::for_each_line(&sh.path_of_name(f), |_, x| { if keep(x) { n += 1; } true }); } n };
    for (what, q) in [("all", json!({ "hide": hide, "quiet": false })), ("quiet out", json!({ "hide": hide, "quiet": true })), ("one kind", json!({ "hide": hide, "quiet": true, "kinds": ["Docked", "Undocked"] })),
        ("word sol", json!({ "hide": hide, "quiet": false, "words": ["sol"] })), ("word sol, quiet out", json!({ "hide": hide, "quiet": true, "words": ["sol"] })), ("rare word", json!({ "hide": hide, "quiet": false, "words": ["thargoid", "titan"] })), ("letter e", json!({ "hide": hide, "quiet": false, "words": ["e\""] }))] {
        let t = Instant::now();
        let r = sh.hist_look(&json!({ "q": q }));
        let first = t.elapsed();
        let r = if r["run"] == true { let id = r["id"].clone(); let mut x = r; while x["run"] == true { std::thread::sleep(Duration::from_millis(5)); x = sh.hist_look(&json!({ "id": id })); } x } else { r };
        let done = t.elapsed();
        let (id, n) = (r["id"].as_u64().unwrap(), r["total"].as_u64().unwrap());
        let mut worst = Duration::ZERO; let mut kb = 0;
        for k in 0..40u64 { let t = Instant::now(); let v = sh.hist_rows(id, n * k / 40, 60); worst = worst.max(t.elapsed()); kb = kb.max(v.to_string().len() / 1024); assert!(v["error"].is_null(), "{}", v["error"]); }
        let t = Instant::now(); let v = sh.hist_rows(id, 0, 60); let again = t.elapsed(); assert_eq!(v["rows"].as_array().unwrap().len() as u64, n.min(60));
        println!("{what}: {n} rows, {} hidden, {} by name; answer {first:?}, all read {done:?}; 60 rows: worst {worst:?}, top {again:?}, up to {kb} KB; list {} KB", r["hidden"], r["names"], sh.hist_bytes() / 1024);
        let t = Instant::now(); sh.rev.fetch_add(1, Ordering::SeqCst); sh.hist_look(&json!({ "id": id, "at": null })); println!("    made again after a change: {:?}", t.elapsed());
        if what == "all" { assert_eq!(n, plain(&|_| true)); }
        if what == "quiet out" { assert_eq!(n, plain(&|x| !lines::kind_of(x).is_some_and(|k| hide.iter().any(|h| h.as_bytes() == k)))); }
        if what == "word sol" { let m = ask::Matcher::new(&ask::Query { words: vec!["sol".into()], ..Default::default() }); assert_eq!(n, plain(&|x| m.hit(x))); }
    }
}

/// Every question of a file (GRAVITAS_QUESTIONS: {"q": [[name, question], ...]}, as the page asks them) over a COPY of real Journals: the lines the Library's own
/// matcher finds, line by line, against the lines of the list. A line the Library finds and the list does not is a fault. Prints numbers only.
#[test]
#[ignore]
fn hist_finds_all_the_library_finds() {
    let (Ok(dir), Ok(file)) = (std::env::var("GRAVITAS_JOURNAL_DIR"), std::env::var("GRAVITAS_QUESTIONS")) else { println!("SKIP: no GRAVITAS_JOURNAL_DIR or GRAVITAS_QUESTIONS"); return };
    let sh = Shared::new(Some(PathBuf::from(&dir)));
    sh.look();
    let j: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    let mut faults = 0;
    for x in j["q"].as_array().unwrap() {
        let (name, q) = (x[0].as_str().unwrap(), &x[1]);
        let t = Instant::now();
        let r = ask(&sh, q.clone());
        let took = t.elapsed();
        // the Library: its plan, its matcher, every line of every Journal (kinds and versions alone: the same by its rules)
        let ask = ask::Query::from_json(q);
        let (m, cand): (_, Vec<String>) = { let lib = lock(&sh.lib); (ask::Matcher::new(&ask), ask::plan(&lib, &ask).cand.iter().map(|i| lib.files[*i].name.clone()).collect()) };
        let (mut found, mut by_name, mut buf) = (HashMap::<String, [Vec<u32>; 2]>::new(), 0u64, Vec::new());
        for f in &cand { let mut i = 0u32; let mut v = [Vec::new(), Vec::new()]; lines::for_each_line(&sh.path_of_name(f), |_, l| { if let Some(x) = m.look(l, &mut buf) { v[x.name_only as usize].push(i); by_name += x.name_only as u64; } i += 1; true }).unwrap(); found.insert(f.clone(), v); }
        let n: u64 = found.values().map(|v| v[0].len() as u64).sum();
        let (mut lost, mut more) = (0u64, 0u64);
        let has = sh.hist_lines();
        for (f, v) in &found {
            let none = [Vec::new(), Vec::new()];
            let h = has.get(f).unwrap_or(&none);
            let (a, b): (HashSet<u32>, HashSet<u32>) = (h[0].iter().copied().collect(), h[1].iter().copied().collect());
            lost += v[0].iter().filter(|i| !a.contains(i)).count() as u64 + v[1].iter().filter(|i| !a.contains(i) && !b.contains(i)).count() as u64;
        }
        for (f, h) in &has { let v = found.get(f).map(|v| v[0].iter().copied().collect::<HashSet<u32>>()).unwrap_or_default(); more += h[0].iter().filter(|i| !v.contains(i)).count() as u64; }
        let total = r["total"].as_u64().unwrap() + r["hidden"].as_u64().unwrap();
        assert_eq!(has.values().map(|h| h[0].len() as u64).sum::<u64>() + if q["names"] == true { has.values().map(|h| h[1].len() as u64).sum() } else { 0 }, total, "{name}: the rows and the lines behind them");
        faults += lost;
        println!("{name:<18} library {n:>7} +{by_name:<6} list {total:>7} +{:<6} lost {lost} more {more} in {took:?}", r["names"]);
    }
    assert_eq!(faults, 0);
}

/// A search is running, or was stopped by the player, and the game writes on: the new lines are there with the next question, none twice, and the numbers of the
/// search ("684 of 7,502") stay those of the search.
#[test]
fn hist_follows_the_game_while_older_journals_are_still_read() {
    let d = tmp("follow");
    let body: Vec<String> = (0..1000).map(|i| ln("2026-08-01T10:00:00Z", "ReceiveText", &format!("\"Message\":\"{} gold {i}\"", "words and words ".repeat(4)))).collect();
    for n in 0..200 { put(&d, &format!("Journal.2026-08-01T{:02}{:02}00.01.log", 10 + n / 60, n % 60), &body); }
    let newest = "Journal.2026-08-01T131900.01.log";
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let line = |i: usize| ln("2026-08-01T14:00:00Z", "ReceiveText", &format!("\"Message\":\"gold again {i}\""));
    // for real: written while the threads read. What stands on top is always the newest line
    let r = sh.hist_look(&json!({ "q": { "words": ["gold"] } }));
    let (id, mut r, mut i, mut during) = (r["id"].clone(), r, 0, 0);
    while r["run"] == true {
        add(&d, newest, &line(i));
        i += 1;
        r = sh.hist_look(&json!({ "id": id }));
        if r["run"] == true {
            let v = sh.hist_rows(id.as_u64().unwrap(), 0, 1);
            if v["rows"][0][4].as_str().is_some_and(|x| x.contains(&format!("gold again {}\"", i - 1))) { during += 1; }
        }
    }
    println!("{during} of {i} lines were on top while the search ran");
    let mut last = r["total"].as_u64().unwrap();
    for _ in 0..3 { last = sh.hist_look(&json!({ "id": id }))["total"].as_u64().unwrap(); }
    assert_eq!(last, 200_000 + i as u64);
    let got = all(&sh, &r);
    assert_eq!(got.len() as u64, last, "no line twice");
    // as if it still ran, and as if it had been stopped: seen at once, with the search's own numbers
    let s = sh.hist_search().unwrap();
    let of = |r: &Value| (r["read"].as_u64(), r["of"].as_u64());
    for hold in [false, true] {
        s.running.store(!hold, Ordering::SeqCst);
        let was = of(&sh.hist_look(&json!({ "id": id, "hold": hold })));
        add(&d, newest, &line(9000));
        let r = sh.hist_look(&json!({ "id": id, "hold": hold }));
        assert_eq!((r["total"].as_u64(), of(&r)), (Some(last + 1), was));
        let e = format!("Journal.2026-08-02T1{}0000.01.log", hold as u8);
        put(&d, &e, &[line(1), line(2)]);
        sh.look();
        let r = sh.hist_look(&json!({ "id": id, "hold": hold }));
        assert_eq!((r["total"].as_u64(), of(&r)), (Some(last + 3), was), "a new Journal");
        fs::remove_file(d.join(e)).unwrap();
        sh.look();
        last = sh.hist_look(&json!({ "id": id, "hold": hold }))["total"].as_u64().unwrap();
        assert_eq!(last, 200_000 + i as u64 + 1 + hold as u64);
    }
    s.running.store(false, Ordering::SeqCst);
    assert_eq!(sh.hist_look(&json!({ "id": id }))["total"].as_u64(), Some(last));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn hist_a_long_line_says_why_it_was_found() {
    let d = tmp("why");
    let fill = |n: usize| (0..n).map(|i| format!("{{ \"Slot\":\"Slot{i}\", \"Name\":\"$int_hyperdrive_size5_class5_name;\", \"Value\":{i} }}")).collect::<Vec<_>>().join(", ");
    let items = format!("\"MarketID\":7, \"Items\":[ {}, {{ \"Name\":\"$int_fuelscoop_size7_class5_name;\", \"Name_Localised\":\"Fuel Scoop\", \"StarSystem\":\"Colonia\", \"InTransit\":true, \"Mass\":9.5 }}, {} ]", fill(400), fill(50));
    put(&d, A, &[ln("2026-08-01T10:00:00Z", "StoredModules", &items), ln("2026-08-01T10:00:01Z", "Loadout", &format!("\"Bad\":-nan(ind), {items}"))]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let why = |q: Value| { let r = ask(&sh, q); let v = sh.hist_rows(r["id"].as_u64().unwrap(), 0, 5); (r["total"].as_u64().unwrap(), v["rows"][0].clone(), v["rows"][1].clone()) };
    let (n, bad, good) = why(json!({ "words": ["fuel", "scoop", "stored"] }));
    assert_eq!((n, bad.is_array(), good.is_null()), (1, true, true));
    assert_eq!((bad[3].as_str(), bad[8].clone()), (Some("StoredModules"), json!([["Name_Localised", "Fuel Scoop"], ["Name_Localised", "Fuel Scoop"]])), "the event's name is seen in the row");
    let (n, bad, good) = why(json!({ "words": ["COLONIA"] }));
    assert_eq!((n, good[8].clone(), good[7].as_u64()), (2, json!([["StarSystem", "Colonia"]]), Some(1)));
    let t = bad[8][0][1].as_str().unwrap();
    assert!(t.starts_with('…') && t.contains("\"StarSystem\":\"Colonia\""), "{t}");
    assert_eq!(why(json!({ "words": ["intransit"], "names": true })).2[8], json!([["InTransit", "true"]]));
    assert_eq!(why(json!({ "words": ["9,5"] })).2[8], json!([["Mass", "9.5"]]));
    assert_eq!(why(json!({ "systems": ["Colonia"], "fields": ["InTransit"] })).2[8], json!([["InTransit", "true"], ["StarSystem", "Colonia"]]));
    assert_eq!(why(json!({})).2[8], json!([]), "no question, no reason");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn hist_a_single_letter_or_digit_and_the_turkish_i() {
    let d = tmp("letters");
    let t = |x: &str| ln("2026-08-01T10:00:03Z", "ReceiveText", &format!("\"Message\":\"{x}\""));
    put(&d, A, &[t("Sol 3 a"), t("Sol 31"), t("Sol 1.3"), t("Sol, İstanbul"), t("ISTANBUL ILIK"), t("istanbul ılık"), t("RAID"), t("raıd İZMİR"), t("日本 Sol"), t("Sol B-3."), t("KIRMIZI"), t("kırmızı")]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let of = |w: Value| { let r = ask(&sh, json!({ "words": w })); let mut v: Vec<u64> = rows(&sh, &r, 0, 50).into_iter().map(|x| x.1).collect(); v.sort_unstable(); v };
    assert_eq!(of(json!(["sol", "3"])), [0, 9]);
    assert_eq!(of(json!(["3"])), [0, 9]);
    assert_eq!(of(json!(["A"])), [0]);
    assert_eq!(of(json!(["日"])), [8]);
    for w in ["istanbul", "ISTANBUL", "İstanbul", "İSTANBUL", "ıstanbul"] { assert_eq!(of(json!([w])), [3, 4, 5], "{w}"); }
    for w in ["ILIK", "ılık", "ilik", "İLİK"] { assert_eq!(of(json!([w])), [4, 5], "{w}"); }
    for w in ["raid", "raıd", "RAID"] { assert_eq!(of(json!([w])), [6, 7], "{w}"); }
    for w in ["izmir", "İzmir", "IZMIR"] { assert_eq!(of(json!([w])), [7], "{w}"); }
    for w in ["kırmızı", "KIRMIZI", "kirmizi"] { assert_eq!(of(json!([w])), [10, 11], "{w}"); }
    let _ = fs::remove_dir_all(&d);
}
