//! Tests of the Journal library, on temp files only (the game's files are never touched). The `#[ignore]` ones read Burak's real Journal folder (read only)
//! and print what they measure: cargo test jlib_real -- --ignored --nocapture --test-threads=1
use super::ask::{plan, Matcher, Query};
use super::lines::{ci_contains, ci_contains_name, ci_contains_value, find_ci, snippet, word_around, Mode, for_each_line, kind_of, str_after, time_of, ts_secs, CHUNK, MAX_LINE};
use super::*;
use std::fs;
use std::io::Write;
use std::path::Path;

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gravitas_jlib_{}_{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn ln(ts: &str, ev: &str, rest: &str) -> String {
    format!("{{ \"timestamp\":\"{ts}\", \"event\":\"{ev}\"{}{rest} }}", if rest.is_empty() { "" } else { ", " })
}

fn write(dir: &Path, name: &str, lines: &[String]) {
    let mut f = fs::File::create(dir.join(name)).unwrap();
    for l in lines { writeln!(f, "{l}").unwrap(); }
}

/// a small Journal: a header, jumps, a dock, some bounties
fn small(day: &str, sys: &str, st: &str, bounties: u32) -> Vec<String> {
    let mut v = vec![
        ln(&format!("{day}T10:00:00Z"), "Fileheader", "\"part\":1,\"language\":\"English/UK\",\"Odyssey\":true,\"gameversion\":\"4.4.2.1\",\"build\":\"r1\""),
        ln(&format!("{day}T10:00:05Z"), "Commander", "\"Name\":\"Hongark\",\"FID\":\"F1\""),
        ln(&format!("{day}T10:01:00Z"), "FSDJump", &format!("\"StarSystem\":\"{sys}\",\"JumpDist\":9.5")),
        ln(&format!("{day}T10:02:00Z"), "Docked", &format!("\"StationName\":\"{st}\",\"StarSystem\":\"{sys}\"")),
        ln(&format!("{day}T10:03:00Z"), "Music", "\"MusicTrack\":\"Station\""),
    ];
    for i in 0..bounties { v.push(ln(&format!("{day}T11:{:02}:00Z", i % 60), "Bounty", &format!("\"Target\":\"viper\",\"TotalReward\":{}", 1000 + i))); }
    v
}

#[test]
fn reads_lines_across_chunks_crlf_and_long_lines() {
    let d = temp("lines");
    let p = d.join("a.log");
    let line = |i: usize| format!("{{\"i\":{i},\"pad\":\"{}\"}}", "x".repeat(997));
    let mut data = Vec::new();
    let mut want = Vec::new();
    // more than two chunks, with a CRLF every 7th line, an empty line, and one over-long line
    let mut i = 0;
    while data.len() < CHUNK * 2 + 5000 {
        let l = line(i);
        want.push((data.len() as u64, l.clone()));
        data.extend_from_slice(l.as_bytes());
        data.extend_from_slice(if i % 7 == 0 { b"\r\n" } else { b"\n" });
        if i == 1000 { data.extend_from_slice(b"\n"); }
        if i == 2500 { data.extend(std::iter::repeat(b'y').take(MAX_LINE + 10)); data.push(b'\n'); }
        i += 1;
    }
    data.extend_from_slice(b"{\"last\":1}"); // no newline, complete
    want.push((data.len() as u64 - 10, "{\"last\":1}".to_string()));
    fs::write(&p, &data).unwrap();
    let mut got = Vec::new();
    let read = for_each_line(&p, |o, l| { got.push((o, String::from_utf8(l.to_vec()).unwrap())); true }).unwrap();
    assert_eq!(read, data.len() as u64);
    assert_eq!(got.len(), want.len());
    assert!(got == want, "lines or offsets differ");
    // the game in the middle of a line: an unfinished last line is not a line
    fs::write(&p, b"{\"a\":1}\n{\"b\":").unwrap();
    let mut n = 0;
    for_each_line(&p, |_, _| { n += 1; true }).unwrap();
    assert_eq!(n, 1);
    // stop
    fs::write(&p, b"{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n").unwrap();
    let mut n = 0;
    for_each_line(&p, |_, _| { n += 1; n < 2 }).unwrap();
    assert_eq!(n, 2);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn byte_helpers() {
    let l = br#"{ "timestamp":"2026-08-09T12:00:00Z", "event":"FSDJump", "StarSystem":"Sol", "Name":"a\"b" }"#;
    assert_eq!(kind_of(l), Some(&b"FSDJump"[..]));
    assert_eq!(time_of(l), crate::host::parse_ts("2026-08-09T12:00:00Z").map(|f| f as i64));
    assert_eq!(str_after(l, b"\"StarSystem\":\"").unwrap(), "Sol");
    assert_eq!(str_after(l, b"\"Name\":\"").unwrap(), "a\"b");
    assert!(str_after(l, b"\"Nope\":\"").is_none());
    assert!(ci_contains(l, b"sol") && ci_contains(l, b"fsdjump") && !ci_contains(l, b"solx"));
    assert!(ci_contains(b"Shinrarta Dezhra", b"dezhra") && ci_contains(b"abc", b"") && !ci_contains(b"ab", b"abc"));
    // a name must stand alone: "sol" is in "Sol" and "Sol A 1", not in "Resolve" or "Solitude"
    assert!(ci_contains_name(l, b"sol") && ci_contains_name(b"\"Sol A 1\"", b"sol") && !ci_contains_name(b"\"Afolayan Resolve\"", b"sol") && !ci_contains_name(b"Solitude", b"sol") && ci_contains_name(b"Resolve Sol", b"sol"));
    // old-style and odd stamps
    assert_eq!(ts_secs(b"1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(ts_secs(b"2016-10-26T21:57:31Z"), crate::host::parse_ts("2016-10-26T21:57:31Z").map(|f| f as i64));
    assert!(ts_secs(b"2026-13-09T12:00:00Z").is_none() && ts_secs(b"nonsense").is_none());
    // a line with the event key far from the start is still found
    let far = format!("{{ \"timestamp\":\"2026-08-09T12:00:00Z\", \"x\":\"{}\", \"event\":\"Late\" }}", "a".repeat(300));
    assert_eq!(kind_of(far.as_bytes()), Some(&b"Late"[..]));
}

#[test]
fn directory_asks_and_volumes_on_a_small_library() {
    let d = temp("small");
    write(&d, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 3));
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Shinrarta Dezhra", "Jameson Memorial", 0));
    write(&d, "Journal.161026215731.01.log", &small("2016-10-26", "LHS 3447", "Old Port", 1)); // the old name form
    write(&d, "notes.txt", &["not a journal".to_string()]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    {
        let lib = lock(&sh.lib);
        assert_eq!(lib.files.len(), 3);
        assert_eq!(lib.files[0].name, "Journal.161026215731.01.log", "the old name sorts first");
        assert_eq!(lib.vers.name(lib.files[1].ver), "4.4.2.1");
        assert_eq!(lib.cmdrs.name(lib.files[1].cmdr), "Hongark");
        assert_eq!(lib.files[1].ody, 2);
        assert_eq!(lib.files[1].lines, 8); // 5 lines + 3 bounties
        assert_eq!(lib.files[1].t0, crate::host::parse_ts("2026-08-09T10:00:00Z").unwrap() as i64);
        assert_eq!(lib.files[1].t1, crate::host::parse_ts("2026-08-09T11:02:00Z").unwrap() as i64);
        assert_eq!(lib.files.iter().map(|f| f.lines).sum::<u32>(), 8 + 5 + 6);
    }
    // a kind alone: answered from the counts, no file read
    let r = sh.ask(Query { kinds: vec!["Bounty".into()], ..Default::default() });
    assert_eq!(r["counts"], true);
    assert_eq!(r["running"], false);
    assert_eq!(r["lines"], 4);
    assert_eq!(r["ruled"]["kinds"], 1); // the 10 Aug file has none
    assert_eq!(r["bytes"], 0);
    assert_eq!(r["hits"].as_array().unwrap().len(), 2);
    // a system: only the files that visited it are looked through
    let q = Query { systems: vec!["Sol".into()], ..Default::default() };
    {
        let lib = lock(&sh.lib);
        let p = plan(&lib, &q);
        assert_eq!(p.cand.len(), 1);
        assert_eq!(p.ruled.places, 2);
    }
    let r = sh.ask(q.clone());
    let id = r["id"].as_u64().unwrap();
    let mut p = r;
    for _ in 0..200 { if p["running"] == false { break; } std::thread::sleep(Duration::from_millis(10)); p = sh.poll(id, 0); }
    assert_eq!(p["running"], false);
    assert_eq!(p["counts"], false);
    assert_eq!(p["lines"], 2); // FSDJump and Docked
    assert!(p["bytes"].as_u64().unwrap() > 100);
    // the same question over the one volume agrees
    let vm = sh.vmatch("Journal.2026-08-09T100000.01.log", &q);
    assert_eq!(vm["hits"].as_array().unwrap().len(), 2);
    // a word, a kind and a word together; the case does not matter
    let r = sh.ask(Query { kinds: vec!["Docked".into()], words: vec!["JAMESON".into()], ..Default::default() });
    let id = r["id"].as_u64().unwrap();
    let mut p = r;
    for _ in 0..200 { if p["running"] == false { break; } std::thread::sleep(Duration::from_millis(10)); p = sh.poll(id, 0); }
    assert_eq!(p["lines"], 1);
    assert_eq!(p["hits"][0][0], "Journal.2026-08-10T100000.01.log");
    // a version and a time range
    let r = sh.ask(Query { vers: vec!["4.4.2.1".into()], from: Some(crate::host::parse_ts("2026-08-10T00:00:00Z").unwrap() as i64), ..Default::default() });
    assert_eq!(r["ruled"]["time"], 2);
    assert_eq!(r["hits"].as_array().unwrap().len(), 1);
    // a new question stops the old one
    assert_eq!(sh.poll(id, 0)["gone"], true);
    // a volume: the cards, and the rows read from the file
    let v = sh.volume("Journal.2026-08-09T100000.01.log", false);
    assert_eq!(v["ok"], true);
    assert_eq!(v["n"], 8);
    let kt: Vec<&str> = v["kt"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    assert_eq!(kt, vec!["Fileheader", "Commander", "FSDJump", "Docked", "Music", "Bounty"]);
    assert_eq!(v["t"][2], 60);
    let rows = sh.lines("Journal.2026-08-09T100000.01.log", 2, 2);
    assert_eq!(rows["rows"][0][0], 2);
    assert!(rows["rows"][0][1].as_str().unwrap().contains("\"FSDJump\""));
    assert!(rows["rows"][1][1].as_str().unwrap().contains("Galileo"));
    assert!(sh.line("Journal.2026-08-09T100000.01.log", 7)["text"].as_str().unwrap().contains("Bounty"));
    // only a name that is in the directory can be opened
    assert_eq!(sh.volume("../notes.txt", false)["ok"], false);
    assert_eq!(sh.volume("notes.txt", false)["ok"], false);
    // a name the directory has not seen: nothing to look through
    assert_eq!(sh.ask(Query { systems: vec!["Nowhere".into()], ..Default::default() })["cand"], 0);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_look_again_reads_only_what_changed_and_forgets_removed_files() {
    let d = temp("again");
    write(&d, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 1));
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Sol", "Galileo", 1));
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    assert_eq!(lock(&sh.prog).total, 2);
    sh.look();
    assert_eq!(lock(&sh.prog).total, 0, "nothing changed: nothing is read");
    assert_eq!(lock(&sh.prog).read, 0);
    // a look on its own thread that finds nothing new must not move `rev`: the window is sent the whole directory only when it changed
    let r0 = sh.rev.load(std::sync::atomic::Ordering::SeqCst);
    assert!(sh.refresh());
    while sh.scanning.load(std::sync::atomic::Ordering::SeqCst) { std::thread::sleep(std::time::Duration::from_millis(5)); }
    assert_eq!(sh.rev.load(std::sync::atomic::Ordering::SeqCst), r0, "nothing new: rev stays");
    // the game appends to the newest file
    let mut f = fs::OpenOptions::new().append(true).open(d.join("Journal.2026-08-10T100000.01.log")).unwrap();
    writeln!(f, "{}", ln("2026-08-10T12:00:00Z", "Bounty", "\"TotalReward\":5")).unwrap();
    drop(f);
    // (the modified time can be the same second on a fast disk: the size tells)
    sh.look();
    assert_eq!(lock(&sh.prog).total, 1);
    assert_eq!(lock(&sh.lib).files[1].lines, 7);
    // a Journal the game has removed leaves the directory
    fs::remove_file(d.join("Journal.2026-08-09T100000.01.log")).unwrap();
    sh.look();
    assert_eq!(lock(&sh.lib).files.len(), 1);
    // the volume of a file that grew is built again
    let a = sh.volume("Journal.2026-08-10T100000.01.log", false)["n"].as_u64().unwrap();
    let mut f = fs::OpenOptions::new().append(true).open(d.join("Journal.2026-08-10T100000.01.log")).unwrap();
    writeln!(f, "{}", ln("2026-08-10T12:01:00Z", "Bounty", "\"TotalReward\":6")).unwrap();
    drop(f);
    let b = sh.volume("Journal.2026-08-10T100000.01.log", false)["n"].as_u64().unwrap();
    assert_eq!(b, a + 1);
    let _ = fs::remove_dir_all(&d);
}

fn wait_done(sh: &Shared, id: u64) -> Value {
    let mut p = sh.poll(id, 0);
    for _ in 0..300 { if p["running"] == false { break; } std::thread::sleep(Duration::from_millis(10)); p = sh.poll(id, 0); }
    p
}

#[test]
fn a_word_is_found_in_values_never_in_field_names() {
    let l = br#"{ "timestamp":"2026-08-09T12:00:00Z", "event":"Materials", "Raw":[ { "Name":"vanadium", "Name_Localised":"Vanadium", "Count":5 } ] }"#;
    // "count" and "name" are only field names here: not a match. "vanadium" is a value.
    assert!(!ci_contains_value(l, b"count") && !ci_contains_value(l, b"name") && !ci_contains_value(l, b"raw") && !ci_contains_value(l, b"event"));
    assert!(ci_contains_value(l, b"vanadium") && ci_contains_value(l, b"vana") && ci_contains_value(l, b"materials"));
    // the plain mode still sees the keys (the reading room's own find uses it)
    assert!(ci_contains(l, b"count"));
    // a value that holds a colon and quotes: a field name is only a string followed by a colon
    let q = br#"{ "Message":"he said \"count: 3\" ok", "Count":1 }"#;
    assert!(ci_contains_value(q, b"count"), "inside a value, even if it has a colon in it");
    // the first hit that is a value is the one returned, a later key does not hide it
    let two = br#"{ "Name":"x", "Count":2, "Note":"a count here" }"#;
    let at = find_ci(two, b"count", Mode::Value).unwrap();
    assert_eq!(&two[at - 2..at + 5], b"a count");
    // a hit at the very start or end of the line
    assert!(ci_contains_value(b"count", b"count") && !ci_contains_value(b"", b"count"));
    // the word a match sits in, and a readable piece around it
    let w = br#"{ "Name_Localised":"Vanadium", "Count":1 }"#;
    let at = find_ci(w, b"nad", Mode::Value).unwrap();
    let (s, e) = word_around(w, at, 3);
    assert_eq!(&w[s..e], b"Vanadium");
    let sn = snippet("aaaa Çok güzel bir şey bbbb".as_bytes(), 8, 2, 4, 4);
    assert!(sn.is_char_boundary(0) && !sn.is_empty(), "a cut inside a letter is moved to its edge: {sn}");
    assert_eq!(snippet(b"short", 1, 2, 56, 84), "short");
    assert!(snippet(&vec![b'a'; 300], 150, 2, 10, 10).starts_with('…'));
}

#[test]
fn a_text_question_returns_snippets_word_forms_and_kinds() {
    let d = temp("live");
    let mut a = small("2026-08-09", "Sol", "Galileo", 2);
    a.push(ln("2026-08-09T12:00:00Z", "Materials", "\"Raw\":[{\"Name\":\"vanadium\",\"Name_Localised\":\"Vanadium\",\"Count\":5},{\"Name\":\"carbon\",\"Count\":9}]"));
    a.push(ln("2026-08-09T12:01:00Z", "MaterialCollected", "\"Category\":\"Raw\",\"Name\":\"vanadium\",\"Count\":3"));
    a.push(ln("2026-08-09T12:02:00Z", "Market", "\"Note\":\"vanadiums are cheap\""));
    write(&d, "Journal.2026-08-09T100000.01.log", &a);
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Shinrarta Dezhra", "Jameson Memorial", 0));
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    // typing the start of a word finds it in values only: "count" is on two lines as a field name but on none as a value
    let r = sh.ask(Query { words: vec!["count".into()], ..Default::default() });
    assert_eq!(wait_done(&sh, r["id"].as_u64().unwrap())["lines"], 0, "field names do not count as answers");
    let r = sh.ask(Query { words: vec!["vanad".into()], ..Default::default() });
    let p = wait_done(&sh, r["id"].as_u64().unwrap());
    assert_eq!(p["lines"], 3);
    let hit = &p["hits"][0];
    assert_eq!(hit[0], "Journal.2026-08-09T100000.01.log");
    assert_eq!(hit[1], 3);
    let sn = hit[3].as_array().unwrap();
    assert_eq!(sn.len(), 3, "up to three lines are shown beside the volume");
    assert_eq!(sn[0][0], 8, "a snapshot (Materials, line 7) is shown after the telling lines: MaterialCollected is line 8 (0-based, like the reading room)");
    assert_eq!(sn[0][1], "MaterialCollected");
    assert_eq!(sn[1][1], "Market");
    assert_eq!(sn[2][1], "Materials", "the snapshot only fills the free place, after the telling lines");
    assert_eq!(sn[2][0], 7);
    assert!(sn[0][3].as_str().unwrap().to_lowercase().contains("vanad"));
    // the reading room's own card of that volume agrees on the line number
    let row = sh.line("Journal.2026-08-09T100000.01.log", 8)["text"].as_str().unwrap().to_string();
    assert!(row.contains("\"MaterialCollected\""));
    // the forms the word came in, most used first, and the kinds
    let forms = p["forms"].as_array().unwrap();
    assert_eq!(forms[0][0], "vanadium", "{forms:?}");   // (the first spelling on a line is the game's own name for it)
    assert_eq!(forms[0][1], 2);
    assert!(forms.iter().any(|f| f[0] == "vanadiums" && f[1] == 1));
    let kinds: Vec<(String, u64)> = p["kinds"].as_array().unwrap().iter().map(|k| (k[0].as_str().unwrap().to_string(), k[1].as_u64().unwrap())).collect();
    assert!(kinds.contains(&("Materials".into(), 1)) && kinds.contains(&("MaterialCollected".into(), 1)) && kinds.contains(&("Market".into(), 1)));
    // an answer from the counts (a kind alone) carries no snippets and no forms
    let c = sh.ask(Query { kinds: vec!["Bounty".into()], ..Default::default() });
    assert_eq!(c["counts"], true);
    assert!(c["hits"][0][3].as_array().unwrap().is_empty());
    // letters outside A-Z: found as typed in lower case, in capitals and with a capital first letter
    let m = Matcher::new(&Query { words: vec!["şahin".into()], ..Default::default() });
    assert!(m.hit("{ \"event\":\"Music\", \"ShipName\":\"Şahin\" }".as_bytes()) && m.hit("{ \"event\":\"Music\", \"ShipName\":\"ŞAHİN şahin\" }".as_bytes()) && m.hit("{ \"event\":\"Music\", \"ShipName\":\"şahin\" }".as_bytes()));
    assert!(!m.hit("{ \"event\":\"Music\", \"ShipName\":\"sahin\" }".as_bytes()));
    assert_eq!(super::ask::variants("Sol").len(), 1);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn extra_folders_the_start_switch_and_closing_the_library() {
    let game = temp("game");
    let extra = temp("extra");
    let nested = extra.join("2025").join("backup");
    fs::create_dir_all(&nested).unwrap();
    write(&game, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 1));
    write(&extra, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 0));        // the same Journal, an older copy: smaller, counts once
    write(&nested, "Journal.2025-01-02T100000.01.log", &small("2025-01-02", "LHS 3447", "Old Port", 2));  // only in the extra folder, two levels down
    write(&extra, "notes.txt", &["x".to_string()]);
    let sh = Shared::build(Some(game.clone()), false, vec![extra.clone()], false);
    // not started: the directory call reads nothing and says so
    let r = sh.dir_json(None, false);
    assert_eq!(r["enabled"], false);
    assert_eq!(r["folders"].as_array().unwrap().len(), 2);
    assert_eq!(r["folders"][0]["game"], true);
    assert_eq!(r["folders"][1]["path"], extra.to_string_lossy().to_string());
    assert!(lock(&sh.lib).files.is_empty() && !sh.scanning.load(Ordering::SeqCst), "nothing was read before the start");
    // started: both folders are read, the same name is one Journal and the bigger copy (the game's) is the one opened
    sh.enabled.store(true, Ordering::SeqCst);
    sh.look();
    {
        let lib = lock(&sh.lib);
        assert_eq!(lib.files.len(), 2);
        assert_eq!(lib.files[0].name, "Journal.2025-01-02T100000.01.log");
        assert_eq!(lib.files[1].lines, 6, "the game's copy: 5 lines + 1 bounty");
    }
    assert_eq!(sh.path_of_name("Journal.2026-08-09T100000.01.log"), game.join("Journal.2026-08-09T100000.01.log"));
    assert_eq!(sh.path_of_name("Journal.2025-01-02T100000.01.log"), nested.join("Journal.2025-01-02T100000.01.log"));
    let f = sh.folders_json();
    assert_eq!(f[0]["files"], 1);
    assert_eq!(f[1]["files"], 2);
    // a question and a volume reach the file in the extra folder
    let r = sh.ask(Query { systems: vec!["LHS 3447".into()], ..Default::default() });
    assert_eq!(wait_done(&sh, r["id"].as_u64().unwrap())["lines"], 2);
    assert_eq!(sh.volume("Journal.2025-01-02T100000.01.log", false)["ok"], true);
    // the folder list: a folder that is not there is refused, the game's own and a duplicate are not added twice
    let out = sh.set_folders(&[extra.to_string_lossy().to_string(), extra.to_string_lossy().to_string(), game.to_string_lossy().to_string(), "C:\\no\\such\\folder".into(), "".into()]);
    assert_eq!(out["folders"].as_array().unwrap().len(), 2);
    assert_eq!(out["rejected"].as_array().unwrap().len(), 1);
    // taking the extra folder away: its Journal is no longer in the directory after the next look
    sh.set_folders(&[]);
    sh.look();
    assert_eq!(lock(&sh.lib).files.len(), 1);
    assert!(sh.volume("Journal.2025-01-02T100000.01.log", false)["ok"] == false);
    // closing: the directory and the cache leave memory, the files on disk are untouched, and nothing is read again until the start
    let before = sh.rev.load(Ordering::SeqCst);
    let c = sh.close();
    assert_eq!(c["ok"], true);
    assert!(lock(&sh.lib).files.is_empty() && sh.rev.load(Ordering::SeqCst) > before);
    assert_eq!(sh.dir_json(None, false)["enabled"], false);
    assert!(game.join("Journal.2026-08-09T100000.01.log").is_file() && nested.join("Journal.2025-01-02T100000.01.log").is_file(), "the game's and the player's files are only ever read");
    let _ = fs::remove_dir_all(&game);
    let _ = fs::remove_dir_all(&extra);
}

#[test]
fn the_chosen_time_leaves_older_journals_out_and_brings_them_back() {
    let dir = temp("range");
    let now = std::time::SystemTime::now();
    let named = |days: u32| { let d = first_day(days, now).unwrap(); format!("Journal.{}-{}-{}T100000.01.log", &d[..4], &d[4..6], &d[6..]) };
    let (old, mid, new) = ("Journal.200102100000.01.log".to_string(), named(40), named(1));   // (the old name form, six weeks ago, yesterday)
    for n in [&old, &mid, &new] { write(&dir, n, &small("2026-08-09", "Sol", "Galileo", 0)); }
    let sh = Shared::new(Some(dir.clone()));
    sh.look();
    assert_eq!(lock(&sh.lib).files.len(), 3);
    let names = |sh: &Shared| lock(&sh.lib).files.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
    sh.set_range(30);
    sh.look();
    assert_eq!(names(&sh), vec![new.clone()]);
    assert_eq!(lock(&sh.prog).older, 2);
    assert_eq!(sh.folders_json()[0]["files"], 3, "the folder row still says what is in the folder");
    sh.set_range(90);
    sh.look();
    assert_eq!(names(&sh), vec![mid.clone(), new.clone()]);
    sh.set_range(0);
    sh.look();
    assert_eq!(lock(&sh.lib).files.len(), 3);
    assert_eq!(lock(&sh.prog).older, 0);
    for n in [&old, &mid, &new] { assert!(dir.join(n).is_file(), "the files are only ever read"); }
    // the calendar arithmetic (a leap day), and a name without a date is never left out
    let t = UNIX_EPOCH + Duration::from_secs(1_709_251_200);   // 2024-03-01
    assert_eq!(first_day(1, t).as_deref(), Some("20240229"));
    assert_eq!(first_day(366, t).as_deref(), Some("20230301"));
    assert_eq!(first_day(0, t), None);
    assert!(!before("Journal.beta.log", "20260101") && before("Journal.200102100000.01.log", "20260101"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_new_look_starts_with_empty_progress() {
    // The look before read two files. The next look first walks the folders, and until it knows what it must read the window has to be told
    // "nothing yet", not "2 of 2" (that made a progress bar flash up and vanish again every few seconds, and the page jumped with it).
    let d = temp("progress");
    write(&d, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 0));
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Sol", "Galileo", 0));
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    {
        let p = lock(&sh.prog);
        assert_eq!((p.done, p.total), (2, 2), "the first look read both files");
    }
    assert!(sh.begin_look(), "a new look starts");
    assert!(!sh.begin_look(), "and only one runs at a time");
    let r = sh.dir_json(Some(sh.rev.load(Ordering::SeqCst)), false);
    assert_eq!(r["scanning"], true);
    assert_eq!((r["done"].as_u64(), r["total"].as_u64(), r["read"].as_u64()), (Some(0), Some(0), Some(0)), "the numbers of the look before are gone at once");
    sh.look();   // (the thread of a look does exactly this)
    sh.scanning.store(false, Ordering::SeqCst);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_volume_cache_has_a_cap_and_lets_the_oldest_go() {
    let mut c = vol::Cache::default();
    let mk = |n: &str, lines: usize| Arc::new(vol::Vol { name: n.into(), t0: 0, size: 0, off: vec![0; lines], len: vec![0; lines], kind: vec![0; lines], ts: vec![0; lines], kt: vec![], trunc: false });
    let per = mk("x", 1_000_000).bytes(); // about 14 MB
    c.put(mk("a", 1_000_000));
    c.put(mk("b", 1_000_000));
    assert_eq!(c.count(), 2);
    assert!(c.bytes <= vol::CACHE_CAP && c.bytes >= 2 * per - 1024);
    c.get("a"); // a is now the newest
    c.put(mk("c", 1_000_000));
    assert!(c.get("a").is_some() && c.get("c").is_some() && c.get("b").is_none(), "b was the oldest");
    c.clear();
    assert_eq!((c.count(), c.bytes), (0, 0));
}

#[test]
fn suggestions_rank_the_start_of_a_name_first() {
    let d = temp("sugg");
    write(&d, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 1));
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Shinrarta Dezhra", "Jameson Memorial", 0));
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let lib = lock(&sh.lib);
    let s = ask::suggest(&lib, "sh", 10);
    assert_eq!(s[0]["v"], "Shinrarta Dezhra");
    assert_eq!(s[0]["t"], "system");
    let s = ask::suggest(&lib, "bount", 10);
    assert_eq!(s[0]["t"], "kind");
    assert_eq!(s[0]["v"], "Bounty");
    assert_eq!(ask::suggest(&lib, "", 10).as_array().unwrap().len(), 0);
    let m = Matcher::new(&Query { words: vec!["Zzz".into()], ..Default::default() });
    assert!(!m.hit(b"{ \"timestamp\":\"2026-08-09T10:00:00Z\", \"event\":\"A\" }"));
    drop(lib);
    let _ = fs::remove_dir_all(&d);
}

fn real_folder() -> Option<PathBuf> { crate::journal::saved_games() }

/// Run by hand on Burak's real Journals (read only): the fast reading must agree with a full JSON parse on every line, and what it costs.
#[test]
#[ignore]
fn jlib_real_agrees_with_a_full_parse() {
    let Some(dir) = real_folder() else { println!("no Journal folder"); return };
    let mut files: Vec<PathBuf> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.starts_with("Journal.") && n.ends_with(".log"))).collect();
    files.sort();
    let (mut lines, mut bad_json, mut bad_kind, mut bad_time, mut bad_sys, mut bytes) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for p in &files {
        let s = dir::scan_file(p).unwrap();
        // the same file through serde, line by line
        let mut sys = std::collections::HashSet::<String>::new();
        let (mut n, mut kinds) = (0u32, std::collections::HashMap::<String, u32>::new());
        for l in fs::read(p).unwrap().split(|b| *b == b'\n') {
            let l = if l.last() == Some(&b'\r') { &l[..l.len() - 1] } else { l };
            if l.is_empty() { continue; }
            n += 1;
            let Ok(v) = serde_json::from_slice::<Value>(l) else {
                // (the game itself writes a line that is not JSON now and then, e.g. "Progress":-nan(ind): the library still counts it by its event name)
                bad_json += 1;
                if let Some(k) = kind_of(l) { *kinds.entry(String::from_utf8_lossy(k).into_owned()).or_default() += 1; } else { bad_kind += 1; }
                continue;
            };
            let ev = v.get("event").and_then(Value::as_str).unwrap_or("");
            if kind_of(l) != Some(ev.as_bytes()) { bad_kind += 1; }
            let ts = v.get("timestamp").and_then(Value::as_str).and_then(|t| crate::host::parse_ts(t)).map(|f| f as i64);
            if time_of(l) != ts { bad_time += 1; }
            *kinds.entry(ev.to_string()).or_default() += 1;
            if matches!(ev, "FSDJump" | "CarrierJump" | "Location" | "Docked") {
                if let Some(x) = v.get("StarSystem").and_then(Value::as_str) { if !x.is_empty() { sys.insert(x.to_string()); } }
            }
        }
        lines += n as u64;
        bytes += fs::metadata(p).unwrap().len();
        assert_eq!(s.lines, n, "{}: line count", p.display());
        let mine: std::collections::HashMap<String, u32> = s.kinds.iter().map(|(k, c)| (String::from_utf8_lossy(k).into_owned(), *c)).collect();
        if mine != kinds { println!("kinds differ in {}", p.display()); bad_kind += 1; }
        if s.systems != sys { bad_sys += 1; println!("systems differ in {}: {:?}", p.display(), s.systems.symmetric_difference(&sys).collect::<Vec<_>>()); }
    }
    println!("{} files, {lines} lines, {:.1} MB: not JSON {bad_json}, kind mismatches {bad_kind}, time mismatches {bad_time}, system-set mismatches {bad_sys}", files.len(), bytes as f64 / 1e6);
    assert_eq!((bad_kind, bad_time, bad_sys), (0, 0, 0));
}

/// Run by hand: what the directory costs on the real folder, and how fast the questions and a volume are.
#[test]
#[ignore]
fn jlib_real_costs() {
    let Some(_) = real_folder() else { println!("no Journal folder"); return };
    let sh = Shared::new(None);
    let t = Instant::now();
    sh.look();
    let first = t.elapsed();
    let (files, lines, size, bytes) = { let l = lock(&sh.lib); (l.files.len(), l.lines(), l.size(), l.bytes()) };
    println!("directory: {files} files, {lines} lines, {:.1} MB of Journals, built in {first:?}, directory in memory {:.0} KB ({:.0} bytes a file)", size as f64 / 1e6, bytes as f64 / 1024.0, bytes as f64 / files.max(1) as f64);
    {
        let l = lock(&sh.lib);
        println!("names: {} kinds, {} systems, {} stations, {} versions", l.kinds.len(), l.systems.len(), l.stations.len(), l.vers.len());
    }
    let t = Instant::now();
    sh.look();
    println!("a look again with nothing changed: {:?}", t.elapsed());
    let t = Instant::now();
    let cols = lock(&sh.lib).columns().to_string();
    println!("directory as JSON: {:.0} KB, made in {:?}", cols.len() as f64 / 1024.0, t.elapsed());
    let t = Instant::now();
    let _: Value = serde_json::from_str(&cols).unwrap();
    println!("... parsed (Rust side, a rough stand-in for the window's JSON.parse): {:?}", t.elapsed());
    // questions
    let run = |label: &str, q: Query| {
        let t = Instant::now();
        let r = sh.ask(q);
        let id = r["id"].as_u64().unwrap();
        let mut p = r;
        while p["running"] == true { std::thread::sleep(Duration::from_millis(2)); p = sh.poll(id, 0); }
        println!("{label}: {} lines in {} volumes ({} candidates of {}, ruled out: kinds {}, places {}), read {:.1} MB, {:.1} ms ({:?} with polling){}", p["lines"], p["next"], p["cand"], p["total"], p["ruled"]["kinds"], p["ruled"]["places"], p["bytes"].as_f64().unwrap_or(0.0) / 1e6, p["ms"].as_f64().unwrap_or(0.0), t.elapsed(), if p["counts"] == true { " (from the counts)" } else { "" });
    };
    run("Bounty (counts)", Query { kinds: vec!["Bounty".into()], ..Default::default() });
    run("Sol (a system)", Query { systems: vec!["Sol".into()], ..Default::default() });
    run("Docked + Shinrarta Dezhra", Query { kinds: vec!["Docked".into()], systems: vec!["Shinrarta Dezhra".into()], ..Default::default() });
    run("word 'viper' (every file)", Query { words: vec!["viper".into()], ..Default::default() });
    run("word 'zzzzqq' (every file, no hit)", Query { words: vec!["zzzzqq".into()], ..Default::default() });
    // the biggest volume
    let big = { let l = lock(&sh.lib); l.files.iter().max_by_key(|f| f.size).map(|f| (f.name.clone(), f.size, f.lines)).unwrap() };
    let t = Instant::now();
    let v = sh.volume(&big.0, false);
    println!("biggest volume {} ({:.1} MB, {} lines): cards built in {:?}, sent as {:.0} KB of JSON", big.0, big.1 as f64 / 1e6, big.2, t.elapsed(), v.to_string().len() as f64 / 1024.0);
    let t = Instant::now();
    let _ = sh.volume(&big.0, false);
    println!("... again from the cache: {:?}", t.elapsed());
    let t = Instant::now();
    let r = sh.lines(&big.0, 100, 80);
    println!("80 rows: {:?}, {:.0} KB", t.elapsed(), r.to_string().len() as f64 / 1024.0);
    let t = Instant::now();
    let m = sh.vmatch(&big.0, &Query { words: vec!["sol".into()], ..Default::default() });
    println!("find 'sol' in the biggest volume: {} lines, {:?}", m["hits"].as_array().map_or(0, Vec::len), t.elapsed());
}

/// DEV ONLY (research/ui-mock): answers the jlib_* commands over HTTP on 127.0.0.1:8777 with the real library code on Burak's real Journals (read only),
/// so the page can be tried in the browser pane without a Tauri build. Run by hand, stop it with its task id: cargo test --release jlib_dev_server -- --ignored --nocapture
#[test]
#[ignore]
fn jlib_dev_server() {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    super::DEV.store(true, std::sync::atomic::Ordering::SeqCst);   // (the dev server never writes the real settings.json)
    let l = TcpListener::bind("127.0.0.1:8777").unwrap();
    println!("jlib dev server on 127.0.0.1:8777");
    fn unq(s: &str) -> String {
        let b = s.as_bytes();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() { out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?')); i += 3; } else if b[i] == b'+' { out.push(b' '); i += 1; } else { out.push(b[i]); i += 1; }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    for c in l.incoming().flatten() {
        let mut c = c;
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut first = String::new();
        if r.read_line(&mut first).is_err() { continue; }
        let target = first.split_whitespace().nth(1).unwrap_or("/").to_string();
        let (path, q) = target.split_once('?').unwrap_or((&target, ""));
        let a: Value = q.strip_prefix("a=").map(|x| serde_json::from_str(&unq(x)).unwrap_or(Value::Null)).unwrap_or(Value::Null);
        let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let u = |k: &str| a.get(k).and_then(Value::as_u64);
        let out = match path.trim_start_matches('/') {
            "jlib_dir" => dir(u("rev"), a.get("force").and_then(Value::as_bool)),
            "jlib_suggest" => suggest(&s("text"), u("max").map(|x| x as u32)),
            "jlib_ask" => ask_start(a.get("q").unwrap_or(&Value::Null)),
            "jlib_poll" => ask_poll(u("id").unwrap_or(0), u("from")),
            "jlib_stop" => json!(ask_stop(u("id").unwrap_or(0))),
            "jlib_volume" => volume(&s("name"), a.get("fresh").and_then(Value::as_bool)),
            "jlib_lines" => lines(&s("name"), u("from").unwrap_or(0), u("count").unwrap_or(0)),
            "jlib_lines_at" => lines_at(&s("name"), &a.get("ns").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_u64).collect::<Vec<_>>()).unwrap_or_default()),
            "jlib_line" => line(&s("name"), u("n").unwrap_or(0)),
            "jlib_vmatch" => vmatch(&s("name"), a.get("q").unwrap_or(&Value::Null)),
            "jlib_idle" => { idle(); json!(null) }
            "jlib_start" => start(),
            "jlib_close" => close(),
            "jlib_range" => set_range(u("days").unwrap_or(0) as u32),
            "jlib_folders_set" => folders_set(&a.get("list").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default()),
            "jlib_pick_folder" => json!(null),
            _ => json!({ "ok": false, "error": "unknown" }),
        };
        let body = out.to_string();
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
    }
}
