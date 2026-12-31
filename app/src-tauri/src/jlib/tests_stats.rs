//! Tests of the Statistics block (fig_stats.rs). Every Journal here is made up in a temp folder. The one ignored test reads a copy of real Journals (GRAVITAS_JOURNAL_DIR).
use super::*;
use std::fs;
use std::io::Write;

fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("gv-jlib-stats-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
fn ln(ts: &str, ev: &str, rest: &str) -> String { format!("{{ \"timestamp\":\"2026-08-{ts}Z\", \"event\":\"{ev}\"{}{rest} }}\n", if rest.is_empty() { "" } else { ", " }) }
fn stat(ts: &str, wealth: i64) -> String { ln(ts, "Statistics", &format!("\"Bank_Account\":{{ \"Current_Wealth\":{wealth} }}, \"New_Group\":{{ \"New_Field\":1.5 }}")) }
fn put(d: &Path, name: &str, lines: &[String]) { fs::write(d.join(name), lines.concat()).unwrap(); }
fn add(d: &Path, name: &str, text: &str) { fs::OpenOptions::new().append(true).open(d.join(name)).unwrap().write_all(text.as_bytes()).unwrap(); }
fn who(ts: &str, n: &str) -> String { ln(ts, "Commander", &format!("\"FID\":\"F1\", \"Name\":\"{n}\"")) }
/// (a look at the folders that is under way comes first: while it runs the newest Journal is not asked for its new lines, they are in the answer after it)
fn calm(sh: &Arc<Shared>) { while sh.scanning.load(Ordering::SeqCst) { std::thread::sleep(std::time::Duration::from_millis(2)); } }
fn ask(sh: &Arc<Shared>, stamp: u64) -> Value { calm(sh); sh.stats_look(&json!({ "stamp": stamp })) }
fn open(d: &Path) -> Arc<Shared> { let sh = Shared::new(Some(d.to_path_buf())); sh.look(); sh }
fn wealth(r: &Value) -> i64 { serde_json::from_str::<Value>(r["line"]["text"].as_str().expect("a line")).unwrap()["Bank_Account"]["Current_Wealth"].as_i64().unwrap() }
const A: &str = "Journal.2026-08-01T100000.01.log";
const B: &str = "Journal.2026-08-02T100000.01.log";
const C: &str = "Journal.2026-08-03T100000.01.log";

#[test]
fn stats_the_newest_line_whole_and_followed() {
    let d = tmp("newest");
    put(&d, A, &[ln("01T10:00:00", "Fileheader", ""), who("01T10:00:01", "Tester"), stat("01T10:00:02", 100), stat("01T11:00:00", 200)]);
    put(&d, B, &[ln("02T10:00:00", "Fileheader", ""), who("02T10:00:01", "Tester"), stat("02T10:00:02", 300), ln("02T10:05:00", "Music", "")]);
    put(&d, C, &[ln("03T10:00:00", "Fileheader", ""), who("03T10:00:01", "Tester")]);   // (only the menu was seen)
    let sh = open(&d);
    let r = ask(&sh, 0);
    assert_eq!((wealth(&r), r["line"]["file"].as_str(), r["line"]["n"].as_u64(), r["line"]["cmdr"].as_str()), (300, Some(B), Some(2), Some("Tester")));
    let text = r["line"]["text"].as_str().unwrap();
    assert!(text.contains("\"New_Field\":1.5") && text.find("Bank_Account") < text.find("New_Group"), "as the game wrote it, a field nobody knows too");
    // nothing new: the line is not sent again
    let s = r["stamp"].as_u64().unwrap();
    let r = ask(&sh, s);
    assert_eq!((r["stamp"].as_u64(), r["line"].is_null()), (Some(s), true));
    // half a line: the one before stays. Its other half: it is there
    let l = stat("03T10:00:05", 400);
    add(&d, C, &l[..60]);
    assert_eq!(wealth(&ask(&sh, 0)), 300);
    add(&d, C, &l[60..]);
    let r = ask(&sh, s);
    assert_eq!((wealth(&r), r["line"]["n"].as_u64()), (400, Some(2)));
    add(&d, C, &(ln("03T10:05:00", "Music", "") + &stat("03T12:00:00", 500)));
    let r = ask(&sh, 0);
    assert_eq!((wealth(&r), r["line"]["n"].as_u64()), (500, Some(4)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn stats_of_two_games_at_once_and_of_none() {
    let d = tmp("two");
    put(&d, A, &[ln("01T10:00:00", "Fileheader", ""), who("01T10:00:01", "One"), stat("01T10:00:02", 1)]);
    let sh = open(&d);
    assert_eq!(wealth(&ask(&sh, 0)), 1);
    // the second game began later, the first one wrote last
    put(&d, B, &[ln("02T10:00:00", "Fileheader", ""), who("02T10:00:01", "Two"), stat("02T10:00:02", 2)]);
    add(&d, A, &stat("02T11:00:00", 3));
    let sh = open(&d);
    let r = ask(&sh, 0);
    assert_eq!((wealth(&r), r["line"]["cmdr"].as_str()), (3, Some("One")));
    // closed and opened again, without such a line, without a library
    sh.close();
    assert_eq!(ask(&sh, 0)["enabled"], false);
    let _ = fs::remove_dir_all(&d);
    let d = tmp("none");
    put(&d, A, &[ln("01T10:00:00", "Fileheader", "")]);
    let r = ask(&open(&d), 0);
    assert_eq!((r["ok"].as_bool(), r["line"].is_null(), r["stamp"].as_u64() > Some(0)), (Some(true), true, true));
    let _ = fs::remove_dir_all(&d);
}

/// The commander who entered the game last, or the one asked for, and in which galaxy.
#[test]
fn stats_whose_they_are() {
    let d = tmp("whose");
    let load = |ts: &str, fid: &str, n: &str| ln(ts, "LoadGame", &format!("{}\"Commander\":\"{n}\", \"Credits\":1", if fid.is_empty() { String::new() } else { format!("\"FID\":\"{fid}\", ") }));
    let head = |ts: &str, v: &str| ln(ts, "Fileheader", &format!("\"gameversion\":\"{v}\""));
    put(&d, A, &[head("01T10:00:00", "4.1"), load("01T10:00:01", "", "One"), stat("01T10:00:02", 1)]);   // (as before the ids)
    put(&d, B, &[head("02T10:00:00", "3.8.0.1"), load("02T10:00:01", "F1", "One"), stat("02T10:00:02", 2)]);
    put(&d, C, &[head("03T10:00:00", "4.1"), load("03T10:00:01", "F2", "Two"), stat("03T10:00:02", 3), load("03T11:00:00", "F1", "One")]);
    let sh = open(&d);
    let of = |w: Value| { calm(&sh); let r = sh.stats_look(&json!({ "who": w })); (r["line"]["realm"].as_u64(), r["line"]["cmdr"].as_str().map(String::from), if r["line"].is_null() { 0 } else { wealth(&r) }) };
    assert_eq!(of(Value::Null), (Some(0), Some("One".into()), 1), "One came last, his newest line is the old one, not that of Two and not Legacy's");
    assert_eq!(of(json!(["F2", 0, "Two"])), (Some(0), Some("Two".into()), 3));
    assert_eq!(of(json!(["F1", 1, "One"])), (Some(1), Some("One".into()), 2));
    assert_eq!(of(json!(["F9", 0, "Nobody"])).2, 0);
    add(&d, C, &stat("03T11:00:05", 4));
    assert_eq!(of(Value::Null).2, 4);
    assert_eq!(of(json!(["F2", 0, "Two"])).2, 3, "his own line in the same Journal");
    let _ = fs::remove_dir_all(&d);
}

/// GRAVITAS_JOURNAL_DIR=<copy> cargo test stats_real_numbers -- --ignored --nocapture
#[test]
#[ignore]
fn stats_real_numbers() {
    let d = PathBuf::from(std::env::var("GRAVITAS_JOURNAL_DIR").expect("GRAVITAS_JOURNAL_DIR = a copy of the Journals"));
    let t = Instant::now();
    let sh = open(&d);
    println!("library: {:?}", t.elapsed());
    let t = Instant::now();
    let r = ask(&sh, 0);
    println!("first answer: {:?}", t.elapsed());
    let v: Value = serde_json::from_str(r["line"]["text"].as_str().unwrap()).unwrap();
    let g: Vec<&serde_json::Map<String, Value>> = v.as_object().unwrap().values().filter_map(Value::as_object).collect();
    println!("line of {}: {} groups, {} figures", v["timestamp"], g.len(), g.iter().map(|x| x.len()).sum::<usize>());
    let (s, t) = (r["stamp"].as_u64().unwrap(), Instant::now());
    for _ in 0..100 { ask(&sh, s); }
    println!("nothing new: {:?} each", t.elapsed() / 100);
}
