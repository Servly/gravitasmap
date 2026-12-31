//! Tests of the Journal library, on temp files only (the game's files are never touched). The `#[ignore]` ones read Burak's real Journal folder (read only)
//! and print what they measure: cargo test jlib_real -- --ignored --nocapture --test-threads=1
use super::ask::{plan, Matcher, Query};
use super::lines::{ci_contains, ci_contains_name, ci_contains_value, field_in, find_ci, name_at, piece, piece_text, stamp, word_around, word_in, Mode, Word, for_each_line, kind_of, str_after, time_of, ts_secs, CHUNK, MAX_LINE};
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
    for _ in 0..WAIT { if p["running"] == false { break; } std::thread::sleep(Duration::from_millis(10)); p = sh.poll(id, 0); }
    assert_eq!(p["running"], false);
    assert_eq!(p["counts"], false);
    assert_eq!(p["lines"], 2); // FSDJump and Docked
    assert!(p["bytes"].as_u64().unwrap() > 100);
    // the same question over the one volume agrees
    let vm = sh.vmatch("Journal.2026-08-09T100000.01.log", &q, 0);
    assert_eq!(vm["hits"].as_array().unwrap().len(), 2);
    // a word, a kind and a word together; the case does not matter
    let r = sh.ask(Query { kinds: vec!["Docked".into()], words: vec!["JAMESON".into()], ..Default::default() });
    let id = r["id"].as_u64().unwrap();
    let mut p = r;
    for _ in 0..WAIT { if p["running"] == false { break; } std::thread::sleep(Duration::from_millis(10)); p = sh.poll(id, 0); }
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

/// the questions are read on a thread of low priority: on a busy PC it may not get its turn for seconds, which is no fault (10 ms each, a minute in all)
const WAIT: usize = 6000;

fn wait_done(sh: &Shared, id: u64) -> Value {
    let mut p = sh.poll(id, 0);
    for _ in 0..WAIT { if p["running"] == false { return p; } std::thread::sleep(Duration::from_millis(10)); p = sh.poll(id, 0); }
    panic!("the question does not end: {p}");
}
fn done(sh: &Shared, q: Query) -> Value {
    let me = Shared::new(sh.fixed.clone());
    *lock(&me.lib) = Lib::new();
    me.look();
    let r = me.ask(q);
    wait_done(&me, r["id"].as_u64().unwrap())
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
    // one look through the line tells both: where a word first stands in a value, and every field name it stands in
    let both = br#"{ "CrimeTier":3, "Note":"Tier \"tier\": x", "MaxTierPaidOff":2, "CrimeTier":4 }"#;
    let mut names = Vec::new();
    let (v, k) = word_in(both, &Word::new(b"tier".to_vec()), 0, &mut names);
    assert_eq!(&both[v.unwrap().0..v.unwrap().0 + 4], b"Tier");
    assert_eq!(k, Some((8, 4)), "the name it stands in first");
    let got: Vec<&[u8]> = names.iter().map(|(a, b)| &both[*a as usize..*b as usize]).collect();
    assert_eq!(got, [&b"CrimeTier"[..], b"MaxTierPaidOff"], "every name once, whole; the quoted word with a colon inside a value is no name");
    assert_eq!(word_in(both, &Word::new(b"zzz".to_vec()), 0, &mut names), (None, None));
    for w in ["x", "tier\\\": x", "crime", "4", "}", "{ \"crimetier\":3, "] {   // (the first and the last place of the line, and a word longer than the line)
        let at = both.to_ascii_lowercase().windows(w.len()).position(|p| p == w.as_bytes());
        let (v, k) = word_in(both, &Word::new(w.as_bytes().to_vec()), 0, &mut names);
        assert_eq!([v, k].into_iter().flatten().map(|x| x.0).min(), at, "{w}");
    }
    assert_eq!(word_in(b"ab", &Word::new(b"abc".to_vec()), 0, &mut names), (None, None));
    assert_eq!(name_at(br#"{ "Faction Name":"x" }"#, 3, 7), None, "a name of the game has no space in it");
    assert_eq!(name_at(br#"{ "a" : 1 }"#, 3, 1), Some((3, 4)), "a space before the colon");
    assert!(field_in(both, b"CrimeTier").is_some() && field_in(both, b"crimetier").is_none() && field_in(both, b"Tier").is_none() && field_in(both, b"Note").is_some());
    // the word a match sits in, and a readable piece around it
    let w = br#"{ "Name_Localised":"Vanadium", "Count":1 }"#;
    let at = find_ci(w, b"nad", Mode::Value).unwrap();
    let (s, e) = word_around(w, at, 3);
    assert_eq!(&w[s..e], b"Vanadium");
    let snippet = |b: &[u8], at: usize, n: usize, before: usize, after: usize| { let (s, e) = piece(b, at, n, before, after); piece_text(&b[s..e], s > 0, e < b.len()) };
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
    // a word that is only a field name is no answer by value: it is told apart ("count" is in the two lines of materials)
    let r = sh.ask(Query { words: vec!["count".into()], ..Default::default() });
    let p = wait_done(&sh, r["id"].as_u64().unwrap());
    assert_eq!((p["lines"].as_u64(), p["nlines"].as_u64()), (Some(0), Some(2)));
    assert_eq!(p["fields"], json!([["Count", 2]]));
    assert_eq!((p["hits"][0][1].as_u64(), p["hits"][0][4].as_u64()), (Some(0), Some(2)));
    assert_eq!(p["hits"][0][6][0][1], "MaterialCollected", "the newest first here too");
    let r = sh.ask(Query { words: vec!["vanad".into()], ..Default::default() });
    let p = wait_done(&sh, r["id"].as_u64().unwrap());
    assert_eq!(p["lines"], 3);
    let hit = &p["hits"][0];
    assert_eq!(hit[0], "Journal.2026-08-09T100000.01.log");
    assert_eq!(hit[1], 3);
    let sn = hit[3].as_array().unwrap();
    assert_eq!(sn.len(), 3, "up to three lines are shown beside the volume");
    let order: Vec<(u64, &str)> = sn.iter().map(|x| (x[0].as_u64().unwrap(), x[1].as_str().unwrap())).collect();
    assert_eq!(order, [(9, "Market"), (8, "MaterialCollected"), (7, "Materials")], "the newest line first (numbers from 0, like the reading room)");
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

// ---- Live mode: a volume that grows (the reading room follows the Journal the game is writing) ----

fn same_vol(a: &vol::Vol, b: &vol::Vol, at: &str) {
    assert_eq!(a.name, b.name, "name {at}");
    assert_eq!(a.t0, b.t0, "t0 {at}");
    assert_eq!(a.size, b.size, "size {at}");
    assert_eq!(a.off, b.off, "off {at}");
    assert_eq!(a.len, b.len, "len {at}");
    assert_eq!(a.kind, b.kind, "kind {at}");
    assert_eq!(a.ts, b.ts, "ts {at}");
    assert_eq!(a.kt, b.kt, "kt {at}");
    assert_eq!(a.trunc, b.trunc, "trunc {at}");
}

/// a small Journal with every awkward thing: a line without a time (first and in the middle), mixed CRLF and LF, an empty line, a nested `}` inside
/// a line (a cut right after it looks like a whole line), a kind that appears late, and a last line without a newline
fn grown_bytes() -> Vec<u8> {
    let rows: Vec<(String, &str)> = vec![
        ("{ \"event\":\"NoTime\", \"x\":1 }".into(), "\r\n"),
        (ln("2026-08-09T10:00:00Z", "Fileheader", "\"part\":1"), "\n"),
        (String::new(), "\r\n"),
        (ln("2026-08-09T10:00:05Z", "Commander", "\"Name\":\"Hongark\""), "\r\n"),
        (ln("2026-08-09T10:00:09Z", "Scan", "\"Rings\":[{ \"Name\":\"A\" }], \"Z\":1"), "\n"),
        ("{ \"event\":\"Music\" }".into(), "\r\n"),
        (ln("2026-08-09T10:01:00Z", "FSDJump", "\"StarSystem\":\"Sol\""), "\n"),
        (ln("2026-08-09T10:01:30Z", "NewKind", "\"a\":{\"b\":{\"c\":1}}"), "\r\n"),
        (ln("2026-08-09T10:01:31Z", "Scan", "\"Rings\":[{ \"Name\":\"B\" }]"), "\n"),
        (ln("2026-08-09T10:02:00Z", "Docked", "\"StationName\":\"G\""), ""),
    ];
    let mut b = Vec::new();
    for (l, nl) in rows { b.extend_from_slice(l.as_bytes()); b.extend_from_slice(nl.as_bytes()); }
    b
}

#[test]
fn a_grown_volume_equals_a_fresh_one_at_every_byte() {
    let d = temp("grow_bytes");
    let path = d.join("Journal.2026-08-09T100000.01.log");
    let bytes = grown_bytes();
    fs::write(&path, b"").unwrap();
    let mut v = vol::Vol::build(&path, "j").unwrap();
    assert_eq!(v.n(), 0);
    // the file grows one byte at a time: every cut (in the middle of a line, of a CRLF, right after a nested `}`) must give what a fresh read gives
    for p in 1..=bytes.len() {
        fs::write(&path, &bytes[..p]).unwrap();
        v = v.extended(&path).unwrap();
        same_vol(&v, &vol::Vol::build(&path, "j").unwrap(), &format!("cut at byte {p}"));
    }
    assert_eq!(v.n(), 9, "all nine lines are cards at the end (the empty line is not)");
    // the same file grown in uneven jumps, and a volume that did not grow at all
    let mut seed = 12345u64; let mut p = 0usize;
    fs::write(&path, b"").unwrap();
    let mut v = vol::Vol::build(&path, "j").unwrap();
    while p < bytes.len() {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        p = (p + 1 + (seed >> 40) as usize % 70).min(bytes.len());
        fs::write(&path, &bytes[..p]).unwrap();
        v = v.extended(&path).unwrap();
        same_vol(&v, &vol::Vol::build(&path, "j").unwrap(), &format!("jump to byte {p}"));
        let again = v.extended(&path).unwrap();
        same_vol(&again, &v, &format!("no growth at byte {p}"));
    }
}

#[test]
fn a_volume_with_a_line_over_the_limit_grows_like_a_fresh_one() {
    let d = temp("grow_long");
    let path = d.join("Journal.2026-08-09T100000.01.log");
    fn add(b: &mut Vec<u8>, s: &str, nl: &str) { b.extend_from_slice(s.as_bytes()); b.extend_from_slice(nl.as_bytes()); }
    let mut bytes = Vec::new();
    add(&mut bytes, &ln("2026-08-09T10:00:00Z", "Fileheader", "\"part\":1"), "\r\n");
    add(&mut bytes, &ln("2026-08-09T10:00:01Z", "Commander", "\"Name\":\"Hongark\""), "\n");
    let before_long = bytes.len();
    add(&mut bytes, &ln("2026-08-09T10:00:02Z", "Big", &format!("\"Data\":\"{}\"", "x".repeat(MAX_LINE + 50))), "\r\n");
    let after_long = bytes.len();
    add(&mut bytes, &ln("2026-08-09T10:00:03Z", "Docked", "\"StationName\":\"G\""), "\n");
    add(&mut bytes, &ln("2026-08-09T10:00:04Z", "Undocked", "\"StationName\":\"G\""), "\r\n");
    let cuts = [0, 10, before_long - 3, before_long, before_long + 40, before_long + 400_000, before_long + MAX_LINE + 10, after_long - 3, after_long - 2, after_long - 1, after_long, after_long + 20, bytes.len() - 1, bytes.len()];
    fs::write(&path, b"").unwrap();
    let mut v = vol::Vol::build(&path, "j").unwrap();
    for &p in &cuts {
        fs::write(&path, &bytes[..p]).unwrap();
        v = v.extended(&path).unwrap();
        same_vol(&v, &vol::Vol::build(&path, "j").unwrap(), &format!("cut at byte {p}"));
    }
    assert_eq!(v.n(), 4, "the line over the limit is no card");
}

#[test]
fn a_cut_volume_and_a_smaller_file_are_not_extended() {
    let d = temp("grow_refuse");
    let path = d.join("Journal.2026-08-09T100000.01.log");
    let one = ln("2026-08-09T10:00:00Z", "A", "");
    let mut f = fs::File::create(&path).unwrap();
    for _ in 0..(vol::MAX_LINES + 20) { writeln!(f, "{one}").unwrap(); }
    drop(f);
    let v = vol::Vol::build(&path, "j").unwrap();
    assert!(v.trunc && v.n() == vol::MAX_LINES);
    assert_eq!(v.extended(&path).err().map(|e| e.kind()), Some(std::io::ErrorKind::Unsupported), "a volume cut at MAX_LINES stays as it is");
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Sol", "G", 3));
    let p2 = d.join("Journal.2026-08-10T100000.01.log");
    let v2 = vol::Vol::build(&p2, "k").unwrap();
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Sol", "G", 0)); // replaced by a smaller file
    assert_eq!(v2.extended(&p2).err().map(|e| e.kind()), Some(std::io::ErrorKind::InvalidData), "a file smaller than the volume is a change, not growth");
}

/// what the window does with an answer of `volume_since`: keep its cards before `from`, take the new ones
fn merge(k: &mut Vec<u64>, t: &mut Vec<u64>, r: &Value) {
    let from = r["from"].as_u64().unwrap() as usize;
    k.truncate(from); t.truncate(from);
    k.extend(r["k"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()));
    t.extend(r["t"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()));
    assert_eq!(k.len() as u64, r["n"].as_u64().unwrap());
    assert_eq!(t.len(), k.len());
}

#[test]
fn volume_since_gives_only_what_is_new_and_says_when_nothing_is() {
    let d = temp("since");
    let name = "Journal.2026-08-09T100000.01.log";
    let lines = small("2026-08-09", "Sol", "Galileo", 3);
    write(&d, name, &lines);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let r0 = sh.volume(name, false);
    assert_eq!(r0["ok"], true);
    let (mut k, mut t): (Vec<u64>, Vec<u64>) = (r0["k"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect(), r0["t"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect());
    let (mut have, mut known) = (r0["n"].as_u64().unwrap(), r0["size"].as_u64().unwrap());
    // nothing written: the cheap answer, no cards
    let r = sh.volume_since(name, have as usize, known);
    assert_eq!((r["ok"].clone(), r["same"].clone()), (json!(true), json!(true)));
    assert!(r.get("k").is_none(), "an answer that says nothing is new carries no cards");
    // the game writes: two lines, one of a kind the volume never had
    let mut f = fs::OpenOptions::new().append(true).open(d.join(name)).unwrap();
    writeln!(f, "{}", ln("2026-08-09T12:00:00Z", "Bounty", "\"Target\":\"viper\"")).unwrap();
    writeln!(f, "{}", ln("2026-08-09T12:00:05Z", "BrandNewEvent", "\"a\":1")).unwrap();
    drop(f);
    let r = sh.volume_since(name, have as usize, known);
    assert_eq!(r["ok"], true);
    assert_eq!(r["from"].as_u64().unwrap(), have - 1, "the window's last card is sent again: it may have been half written");
    merge(&mut k, &mut t, &r);
    have = r["n"].as_u64().unwrap(); known = r["size"].as_u64().unwrap();
    let fresh = sh.volume(name, true);
    assert_eq!((json!(k.clone()), json!(t.clone())), (fresh["k"].clone(), fresh["t"].clone()), "the window's cards equal a fresh read");
    assert_eq!(r["kt"], fresh["kt"]);
    assert_eq!(r["size"], fresh["size"]);
    assert_eq!(sh.volume_since(name, have as usize, known)["same"], true, "after the answer nothing is new");
    // a half written line: no card for it, and a window that asks again gets the whole line once the game has finished it
    let mut f = fs::OpenOptions::new().append(true).open(d.join(name)).unwrap();
    write!(f, "{{ \"timestamp\":\"2026-08-09T12:01:00Z\", \"event\":\"Docked\", \"Sta").unwrap();
    drop(f);
    let r = sh.volume_since(name, have as usize, known);
    merge(&mut k, &mut t, &r); have = r["n"].as_u64().unwrap(); known = r["size"].as_u64().unwrap();
    assert_eq!(have, 10, "eight lines and the two the game wrote: a half written line is no card yet");
    let mut f = fs::OpenOptions::new().append(true).open(d.join(name)).unwrap();
    writeln!(f, "tionName\":\"Galileo\" }}").unwrap();
    drop(f);
    // lines_at in between rebuilds a longer volume (vol() does that whenever the file grew): the answer still fits the window's cards
    let _ = sh.lines_at(name, &[0]);
    let r = sh.volume_since(name, have as usize, known);
    merge(&mut k, &mut t, &r);
    let fresh = sh.volume(name, true);
    assert_eq!((json!(k.clone()), json!(t.clone())), (fresh["k"].clone(), fresh["t"].clone()));
    assert_eq!(k.len(), 11, "the finished line is a card now");
    // a window that holds more cards than the file has, and a file smaller than the volume: reset
    assert_eq!(sh.volume_since(name, 12, 0)["reset"], true);
    write(&d, name, &lines[..2]);
    assert_eq!(sh.volume_since(name, 11, known)["reset"], true);
    assert_eq!(sh.volume_since("Journal.nothing.log", 0, 0)["ok"], false);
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

/// the window's side of `ask::tail`: the cursor it hands back and what the answers add up to
#[derive(Default)]
struct TailSum { from: u64, ln: u64, n: u64, kinds: std::collections::HashMap<String, u64>, forms: std::collections::HashMap<String, (String, u64)>, sn: Vec<Value>, blk: u64, nn: u64, fields: std::collections::HashMap<String, u64> }

fn tail_step(sh: &Shared, q: &Query, name: &str, t: &mut TailSum) -> Value {
    let r = sh.ask_tail(q, name, t.from, t.ln);
    assert_eq!(r["ok"], true, "{r}");
    if r["reset"] == true { *t = TailSum::default(); return r; }
    t.from = r["from"].as_u64().unwrap(); t.ln = r["ln"].as_u64().unwrap(); t.n += r["n"].as_u64().unwrap();
    for k in r["kinds"].as_array().unwrap() { *t.kinds.entry(k[0].as_str().unwrap().to_string()).or_insert(0) += k[1].as_u64().unwrap(); }
    for f in r["forms"].as_array().unwrap() { let e = t.forms.entry(f[0].as_str().unwrap().to_string()).or_insert((f[1].as_str().unwrap().to_string(), 0)); e.1 += f[2].as_u64().unwrap(); }
    for f in r["fields"].as_array().unwrap() { *t.fields.entry(f[0].as_str().unwrap().to_string()).or_insert(0) += f[1].as_u64().unwrap(); }
    t.nn += r["nn"].as_u64().unwrap();
    let mut sn = r["sn"].as_array().unwrap().clone(); sn.append(&mut t.sn); sn.truncate(3); t.sn = sn;   // (what the window does: the new ones on top, three of them)
    t.blk += r["blk"].as_array().unwrap().iter().map(|b| b[1].as_u64().unwrap()).sum::<u64>();
    r
}

#[test]
fn the_tail_of_a_growing_journal_adds_up_to_the_whole_question() {
    let d = temp("tail");
    let name = "Journal.2026-08-09T100000.01.log";
    let mut lines = small("2026-08-09", "Sol", "Galileo", 0);
    lines.push(ln("2026-08-09T10:30:00Z", "Materials", "\"Raw\":[{\"Name\":\"vanadium\",\"Name_Localised\":\"Vanadium\",\"Count\":5}]"));
    for i in 0..260u32 {
        let ts = format!("2026-08-09T11:{:02}:{:02}Z", (i / 60) % 60, i % 60);
        lines.push(match i % 11 {
            3 => ln(&ts, "MaterialCollected", "\"Category\":\"Raw\",\"Name\":\"vanadium\",\"Count\":3"),
            7 => ln(&ts, "Market", "\"Note\":\"Vanadiums are cheap, Şahin says\""),
            5 => ln(&ts, "Bounty", "\"Target\":\"viper\",\"TotalReward\":1000"),
            _ => ln(&ts, "Scan", &format!("\"BodyName\":\"Body {i}\"")),
        });
    }
    let bytes: Vec<u8> = lines.iter().flat_map(|l| format!("{l}\r\n").into_bytes()).collect();   // (the game's end of line)
    let mut ends = Vec::new(); let mut at = 0usize;
    for l in &lines { at += l.len() + 2; ends.push(at); }
    let q = Query { words: vec!["vanadi".into()], ..Default::default() };
    let m = Matcher::new(&q);
    let (mut f, mut t) = (fs::File::create(d.join(name)).unwrap(), TailSum::default());
    let (mut wrote, sh) = (0usize, Shared::new(Some(d.clone())));
    sh.look();   // (an empty file is in the library: the window knows the newest Journal as soon as the game has started it)
    // the cuts: inside a line, inside another, at the end of a line, a line that is all there but for its end of line (it ends in a brace, so it only looks finished), the end of the file
    for cut in [ends[100] + 40, ends[200] + 10, ends[240], ends[250] - 2, ends[250] - 1, bytes.len()] {
        f.write_all(&bytes[wrote..cut]).unwrap(); wrote = cut;
        sh.look();
        let r = tail_step(&sh, &q, name, &mut t);
        let whole = ends.iter().take_while(|e| **e <= cut).count();
        assert_eq!(t.from as usize, if whole == 0 { 0 } else { ends[whole - 1] }, "a half written last line is not counted: the answer ends before it");
        assert_eq!(t.ln as usize, whole, "the line number is the count of whole lines (the reading room's numbers)");
        assert_eq!(t.n as usize, lines[..whole].iter().filter(|l| m.hit(l.as_bytes())).count(), "after {cut} bytes: {r}");
        assert_eq!(r["size"].as_u64().unwrap() as usize, cut);
    }
    // a question with the file as the game left it gives the same totals, words, kinds and lines beside the volume
    sh.look();
    let r = sh.ask(q.clone());
    let p = wait_done(&sh, r["id"].as_u64().unwrap());
    assert_eq!(p["lines"].as_u64().unwrap(), t.n);
    assert_eq!(t.blk, t.n, "every hit is in one block of the little picture");
    let kinds: Vec<(String, u64)> = p["kinds"].as_array().unwrap().iter().map(|k| (k[0].as_str().unwrap().to_string(), k[1].as_u64().unwrap())).collect();
    assert_eq!(kinds.len(), t.kinds.len());
    for (k, c) in &kinds { assert_eq!(t.kinds.get(k), Some(c), "kind {k}"); }
    for f in p["forms"].as_array().unwrap() { assert_eq!(t.forms.get(&f[0].as_str().unwrap().to_lowercase()).map(|x| x.1), f[1].as_u64(), "word {f}"); }
    let sn = p["hits"][0][3].as_array().unwrap();
    assert_eq!(sn.len(), 3);
    assert_eq!(json!(t.sn), json!(sn), "the lines shown beside the volume: the newest three, newest first");
    assert!(sn[0][0].as_u64() > sn[1][0].as_u64() && sn[1][0].as_u64() > sn[2][0].as_u64());
    // the line numbers are the reading room's
    for x in sn { assert!(sh.line(name, x[0].as_u64().unwrap() as usize)["text"].as_str().unwrap().to_lowercase().contains("vanadi")); }
    // nothing new: an empty answer from the same place
    let r = tail_step(&sh, &q, name, &mut t);
    assert_eq!((r["n"].as_u64(), r["from"].as_u64()), (Some(0), Some(bytes.len() as u64)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_tail_starts_again_when_the_file_is_not_the_one_it_read_and_obeys_the_version() {
    let d = temp("tail2");
    let name = "Journal.2026-08-09T100000.01.log";
    let lines = small("2026-08-09", "Sol", "Galileo", 3);
    write(&d, name, &lines);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let q = Query { words: vec!["galileo".into()], ..Default::default() };
    let size = fs::metadata(d.join(name)).unwrap().len();
    let r = sh.ask_tail(&q, name, 0, 0);
    assert_eq!((r["ok"].clone(), r["from"].as_u64(), r["n"].as_u64().map(|x| x > 0)), (json!(true), Some(size), Some(true)));
    assert_eq!(sh.ask_tail(&q, name, size + 10, 8)["reset"], true, "a file shorter than what was read was replaced");
    assert_eq!(sh.ask_tail(&q, name, 7, 1)["reset"], true, "a place that is not the start of a line is not where a read ended");
    assert_eq!(sh.ask_tail(&q, "Journal.nothing.log", 0, 0)["ok"], false);
    assert_eq!(sh.ask_tail(&Query { vers: vec!["9.9.9.9".into()], ..q.clone() }, name, 0, 0)["ruled"], true, "a version the file is not of");
    assert_eq!(sh.ask_tail(&Query { vers: vec!["4.4.2.1".into()], ..q.clone() }, name, 0, 0)["n"].as_u64().map(|x| x > 0), Some(true));
    // a question that asks for the volume to be left out does not read it, and says nothing about it being ruled out
    let r = sh.ask(Query { skip: vec![name.into()], ..q.clone() });
    let p = wait_done(&sh, r["id"].as_u64().unwrap());
    assert_eq!((p["lines"].as_u64(), p["cand"].as_u64(), p["scanned"].as_u64(), p["next"].as_u64()), (Some(0), Some(0), Some(0), Some(0)));
    assert_eq!(p["ruled"]["places"], 0);
    let c = sh.ask(Query { kinds: vec!["Bounty".into()], skip: vec![name.into()], ..Default::default() });
    assert_eq!((c["lines"].as_u64(), c["counts"].clone()), (Some(0), json!(true)));
    // the same question from the JSON the window sends
    assert_eq!(Query::from_json(&json!({ "words": ["a"], "skip": [name] })).skip, vec![name.to_string()]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_tail_counts_a_kind_or_a_version_like_the_directory_does() {
    let d = temp("tail3");
    let name = "Journal.2026-08-09T100000.01.log";
    write(&d, name, &small("2026-08-09", "Sol", "Galileo", 3));
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let counted = sh.ask(Query { kinds: vec!["Bounty".into()], ..Default::default() })["lines"].as_u64().unwrap();
    let t = sh.ask_tail(&Query { kinds: vec!["Bounty".into()], ..Default::default() }, name, 0, 0);
    assert_eq!((t["n"].as_u64(), counted), (Some(3), 3));
    let whole = sh.ask(Query { vers: vec!["4.4.2.1".into()], ..Default::default() })["lines"].as_u64().unwrap();
    let t = sh.ask_tail(&Query { vers: vec!["4.4.2.1".into()], ..Default::default() }, name, 0, 0);
    assert_eq!(t["n"].as_u64(), Some(whole), "a version alone: every line of the volume");
    let _ = fs::remove_dir_all(&d);
}

const BIG: &str = "Journal.2026-08-09T100000.01.log";
fn words(w: &[&str]) -> Query { Query { words: w.iter().map(|x| x.to_string()).collect(), ..Default::default() } }

#[test]
fn a_journal_the_game_holds_open_is_known_up_to_its_last_whole_line() {
    let d = temp("open");
    write(&d, "Journal.2026-08-08T100000.01.log", &small("2026-08-08", "Sol", "Galileo", 0));
    // (the game: one handle, open all the time, the bytes flushed to the file)
    let mut f = fs::File::create(d.join(BIG)).unwrap();
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let lines_of = |sh: &Shared| { let l = lock(&sh.lib); l.files[l.index_of(BIG).unwrap()].lines };
    assert_eq!(lines_of(&sh), 0, "a Journal the game has only just made is in the library without a line");
    // Live, no walk of the folders: the empty Journal gets its first lines
    for l in small("2026-08-09", "Sol", "Galileo", 0) { f.write_all(format!("{l}\r\n").as_bytes()).unwrap(); }
    f.flush().unwrap();
    let listed = |n: &str| fs::read_dir(&d).unwrap().flatten().find(|e| e.file_name().to_string_lossy() == n).unwrap().metadata().unwrap().len();
    let list = listed(BIG);   // (first: asking the file itself brings the list up to date)
    println!("the folder's list says {list} bytes, the file has {}", fs::metadata(d.join(BIG)).unwrap().len());
    assert!(sh.look_newest(), "the first lines of an empty Journal are seen by the quick look");
    let first = lines_of(&sh);
    assert!(first > 3);
    assert!(!sh.look_newest(), "nothing new: nothing done");
    // Live off, only the normal look: the size comes from the file, not from the folder's list
    let kill = ln("2026-08-09T11:00:00Z", "FactionKillBond", "\"Reward\":24000000, \"AwardingFaction\":\"$faction_PilotsFederation;\", \"VictimFaction\":\"$faction_Thargoid;\"");
    f.write_all(format!("{kill}\r\n").as_bytes()).unwrap();
    f.write_all(br#"{ "timestamp":"2026-08-09T11:00:01Z", "event":"Fact"#).unwrap();   // (and one the game has not finished)
    f.flush().unwrap();
    sh.look();
    assert_eq!(lines_of(&sh), first + 1, "the kill, and not the unfinished line behind it");
    let q = words(&["thargoid"]);
    let r = sh.ask_tail(&q, BIG, 0, 0);
    assert_eq!((r["n"].as_u64(), r["ln"].as_u64()), (Some(1), Some(first as u64 + 1)), "an answer ends before a half written line");
    assert_eq!(r["sn"][0][4], "Basilisk");
    // a look at a Journal that has not changed reads nothing, whatever the folder's list says
    let rev = sh.rev.load(Ordering::SeqCst);
    for _ in 0..3 { sh.look(); }
    assert_eq!(sh.rev.load(Ordering::SeqCst), rev, "no file is read again and again");
    assert_eq!(lock(&sh.prog).total, 0);
    // a question asked with the page's normal poll (Live off) has the line at once, without waiting for a second look
    f.write_all(format!("tionKillBond\", \"Reward\":80000, \"VictimFaction\":\"$faction_Thargoid;\" }}\r\n{kill}\r\n").as_bytes()).unwrap();
    f.flush().unwrap();
    lock(&sh.prog).looked = None;
    lock(&sh.prog).started = true;
    let v = sh.dir_json(Some(rev), false);
    assert_eq!(lines_of(&sh), first + 3);
    assert!(v["rev"].as_u64().unwrap() > rev, "the answer to the very poll already has it");
    drop(f);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_thargoid_kill_is_named_by_its_reward_and_found_by_that_name() {
    let d = temp("kills");
    let bond = |ts: &str, reward: u64, victim: &str| ln(ts, "FactionKillBond", &format!("\"Reward\":{reward}, \"AwardingFaction\":\"Pilots Federation\", \"VictimFaction\":\"{victim}\""));
    let mut a = small("2026-08-09", "Sol", "Galileo", 0);
    let first = a.len() as u64;
    a.push(bond("2026-08-09T11:00:00Z", 80_000, "$faction_Thargoid;"));
    a.push(bond("2026-08-09T11:01:00Z", 8_000_000, "$faction_Thargoid;"));
    a.push(bond("2026-08-09T11:02:00Z", 24_000_000, "$faction_Thargoid;"));
    a.push(bond("2026-08-09T11:03:00Z", 8_000_000, "Sol Workers' Party"));     // a person, not a Thargoid
    a.push(bond("2026-08-09T11:04:00Z", 5_000_000, "$faction_Thargoid;"));      // no Thargoid pays this: no name
    a.push(bond("2024-07-01T11:05:00Z", 40_000_000, "$faction_Thargoid;"));     // an Orthrus paid this then, a Medusa now: no name
    a.push(ln("2026-08-09T11:06:00Z", "ReceiveText", "\"Message\":\"a basilisk is near\""));
    a.push(bond("2026-08-09T11:07:00Z", 80_000, "Thargoid Research League"));   // factions of people with the word in their name: no Thargoids
    a.push(bond("2026-08-09T11:08:00Z", 24_000_000, "Anti Thargoid Pact"));
    write(&d, BIG, &a);
    let sh = Shared::new(Some(d.clone()));
    let p = done(&sh, words(&["basilisk"]));
    assert_eq!(p["lines"], 2, "the kill by its reward, and the message that has the word in it");
    let sn = p["hits"][0][3].as_array().unwrap();
    assert_eq!((sn[0][1].as_str(), sn[0].as_array().unwrap().len()), (Some("ReceiveText"), 4), "only a kill has a name of its own");
    assert_eq!((sn[1][0].as_u64(), sn[1][4].as_str()), (Some(first + 2), Some("Basilisk")));
    assert!(sn[1][3].as_str().unwrap().contains("24000000"), "the reward it was worked out from is in what is shown: {}", sn[1][3]);
    assert!(p["forms"].as_array().unwrap().iter().any(|f| f[0] == "Basilisk" || f[0] == "basilisk"));
    assert_eq!(done(&sh, words(&["cyclops"]))["lines"], 1, "the same reward for a person is no Cyclops");
    assert_eq!(done(&sh, words(&["cyclops", "thargoid"]))["lines"], 1, "a worked out name beside a word of the line");
    assert_eq!(done(&sh, words(&["scout"]))["lines"], 1);
    for w in ["medusa", "orthrus", "hydra"] { assert_eq!(done(&sh, words(&[w]))["lines"], 0, "{w}"); }
    // the reading room gets the name with the line
    sh.look();
    let r = sh.lines_at(BIG, &[first + 1, first + 3, first + 4]);
    assert_eq!(r["rows"][0][3], "Cyclops");
    assert!(r["rows"][1].as_array().unwrap().len() == 3 && r["rows"][2].as_array().unwrap().len() == 3);
    assert_eq!(sh.vmatch(BIG, &words(&["basilisk"]), 0)["hits"], json!([first + 2, first + 6]));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_number_is_found_however_it_is_written() {
    let hit = |w: &str, l: &str| Matcher::new(&words(&[w])).hit(l.as_bytes());
    let raw = r#"{ "timestamp":"2026-08-09T11:00:00Z", "event":"Bounty", "TotalReward":24000000, "Health":1.000000 }"#;
    let text = r#"{ "timestamp":"2026-08-09T11:00:00Z", "event":"MissionAccepted", "LocalisedName":"Donate 24,000,000 Cr" }"#;
    let other = r#"{ "timestamp":"2026-08-09T11:00:00Z", "event":"MissionAccepted", "LocalisedName":"Spende 24.000.000 Cr" }"#;
    for w in ["24000000", "24,000,000", "24.000.000", "24 000 000", "24'000'000", "24\u{a0}000\u{a0}000", "24\u{202f}000\u{202f}000"] {
        assert!(hit(w, raw), "{w} in the raw number");
        assert!(hit(w, text) && hit(w, other), "{w} in a text of the game");
    }
    assert!(!hit("24,000,001", raw) && !hit("2400", text) && !hit("24,00,000", raw));
    assert!(!hit("1000", raw), "a fraction is no thousand");
    assert!(hit("1.000", raw), "but it is found as it is written");
    assert!(hit("-12.5", r#"{ "event":"X", "Lat":-12.5 }"#));
}

/// what `q` answers three ways: the whole read, the newest Journal's part and the reading room. The numbers must be the same; the lines it found.
fn three_ways(sh: &std::sync::Arc<Shared>, q: &Query) -> Vec<u64> {
    let p = done(sh, q.clone());
    let v = sh.vmatch(BIG, q, 0);
    let t = sh.ask_tail(q, BIG, 0, 0);
    let hits: Vec<u64> = v["hits"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    assert_eq!((p["lines"].as_u64(), t["n"].as_u64()), (Some(hits.len() as u64), Some(hits.len() as u64)), "{q:?}");
    assert_eq!((p["nlines"].as_u64(), t["nn"].as_u64()), (Some(v["names"].as_array().unwrap().len() as u64), p["nlines"].as_u64()));
    if !hits.is_empty() { assert_eq!(p["hits"][0][3], t["sn"], "the same lines are shown"); }
    hits
}

#[test]
fn a_time_and_a_day_are_found_as_they_are_shown_here_and_as_the_game_wrote_them() {
    for x in [0, 86_399, 951_782_399, 951_782_400, 1_709_164_800, 1_767_225_599, 1_767_225_600, 1_798_761_599, 4_102_444_799] { assert_eq!(ts_secs(&stamp(x)), Some(x)); }
    assert_eq!(&stamp(1_709_164_800), b"2024-02-29T00:00:00");
    let d = temp("clock");
    let at = |s: &str| ts_secs(s.as_bytes()).unwrap();
    let text = |ts: &str| ln(ts, "FSDJump", "\"StarSystem\":\"Sol\"");
    write(&d, BIG, &[
        text("2026-01-15T13:46:53Z"),   // 0, winter
        text("2026-03-29T00:59:59Z"),   // 1, the last second of the winter time
        text("2026-03-29T01:00:00Z"),   // 2, the first of the summer time
        text("2026-07-15T13:46:53Z"),   // 3, summer
        text("2026-12-27T22:30:00Z"),   // 4, already the next day at UTC+3
        text("2026-12-31T21:15:10Z"),   // 5, already the next year at UTC+3
        ln("2026-12-31T21:16:00Z", "MissionAccepted", "\"Expiry\":\"2027-02-03T04:05:06Z\""),   // 6
        ln("no time", "Odd", "\"A\":1"),   // 7
    ]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let zone = |tz: &[(i64, i64)], w: &[&str]| three_ways(&sh, &Query { tz: tz.to_vec(), ..words(w) });
    let nothing: [u64; 0] = [];
    let three = [(0, 10_800)];
    assert_eq!(zone(&three, &["16:46:53"]), [0, 3], "as it is shown");
    assert_eq!(zone(&three, &["16:46"]), [0, 3]);
    assert_eq!(zone(&three, &["13:46:53"]), nothing, "the game's clock is not the one of the rows");
    assert_eq!(zone(&three, &["13:46:53Z"]), [0, 3], "with a Z it is asked for");
    assert_eq!(zone(&three, &["2026-12-27Z", "22:30z"]), [4]);
    assert_eq!(zone(&[], &["16:46:53"]), nothing, "without the window's clock only the line itself");
    assert_eq!(zone(&three, &["2026-12-28"]), [4]);
    assert_eq!(zone(&three, &["2026-12-27"]), nothing, "the row says the 28th");
    assert_eq!(zone(&three, &["2027-01-01"]), [5, 6]);
    assert_eq!(zone(&three, &["2026-12-28T01:30"]), [4]);
    assert_eq!(zone(&three, &["2026-12-28", "01:30"]), [4]);
    assert_eq!(zone(&three, &["2026-12-27", "22:30"]), nothing);
    assert_eq!(zone(&three, &["2026-12-27", "01:30"]), nothing, "the day of one clock and the hour of the other are no moment");
    assert_eq!(zone(&three, &["01:30", "sol"]), [4], "with another word");
    assert_eq!(zone(&three, &["01:30", "deneb"]), nothing);
    assert_eq!(zone(&three, &["04:05:06"]), [6], "a time in a field of the line stays as it is");
    // a part of a time that ends or begins with its sign: the hour with the colon alone, the T before it, a year with its line
    assert_eq!(zone(&three, &["16:"]), [0, 3, 6], "the hours 0 and 3, and the minutes of 6");
    assert_eq!(zone(&three, &["t16"]), [0, 3]);
    assert_eq!(zone(&three, &["T16:"]), [0, 3]);
    assert_eq!(zone(&three, &["T13"]), nothing, "the game's clock is not the one of the rows");
    assert_eq!(zone(&three, &["13:"]), nothing);
    assert_eq!(zone(&three, &["13:Z"]), [0, 3], "with a Z it is");
    assert_eq!(zone(&three, &["T13z"]), [0, 3]);
    assert_eq!(zone(&three, &["2026-01-15", "16:"]), [0]);
    assert_eq!(zone(&three, &["2026-01-15", "13:"]), nothing);
    assert_eq!(zone(&three, &["2027-"]), [5, 6], "the year of the row, and the one in a field of line 6");
    assert_eq!(zone(&three, &["04:05:"]), [6], "a time in a field of the line stays as it is");
    // the change to summer time and back: each line by the clock of its own day
    let berlin = [(at("2025-10-26T01:00:00"), 3600), (at("2026-03-29T01:00:00"), 7200), (at("2026-10-25T01:00:00"), 3600)];
    assert_eq!(zone(&berlin, &["14:46:53"]), [0]);
    assert_eq!(zone(&berlin, &["15:46:53"]), [3]);
    assert_eq!(zone(&berlin, &["01:59:59"]), [1]);
    assert_eq!(zone(&berlin, &["03:00:00"]), [2]);
    assert_eq!(zone(&berlin, &["02:00"]), nothing, "an hour that was not there");
    // half and quarter hours, and a clock behind UTC
    assert_eq!(zone(&[(0, 19_800)], &["19:16:53"]), [0, 3]);
    assert_eq!(zone(&[(0, 20_700)], &["19:31:53"]), [0, 3]);
    assert_eq!(zone(&[(0, -12_600)], &["10:16:53"]), [0, 3]);
    assert_eq!(zone(&[(0, -12_600)], &["2026-03-28"]), [1, 2]);
    // no word of a time: the clock is not asked for (a number with a sign, a version, a name)
    for w in ["-12", "1246", "16t", "T7", "4.5", "sol", "merits:", "a16:", "12-a", "t-t", "::"] { assert!(Matcher::new(&Query { tz: three.to_vec(), ..words(&[w]) }).tz_is_empty(), "{w}"); }
    // what is shown of such a line are its fields, and the event's name is no word that was found
    let q = Query::from_json(&json!({ "words": ["01:30:00"], "tz": [[0, 10800]] }));
    let p = done(&sh, q);
    assert_eq!(p["hits"][0][3][0][3], "\"StarSystem\":\"Sol\" }");
    assert_eq!((p["forms"].clone(), p["lines"].as_u64()), (json!([]), Some(1)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_text_with_quotes_or_a_backslash_is_found_as_it_is_shown() {
    let d = temp("quotes");
    write(&d, BIG, &[
        ln("2026-08-09T11:00:00Z", "ReceiveText", r#""From":"\"Tribunal\" ABC-123", "Message":"he said \"hello there\"""#),
        ln("2026-08-09T11:01:00Z", "Screenshot", r#""Filename":"\\ED_Pictures\\Shot_0001.bmp""#),
        ln("2026-08-09T11:02:00Z", "ReceiveText", r#""From":"Tribunal", "Message":"hello there""#),
    ]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let found = |w: &[&str]| three_ways(&sh, &words(w));
    assert_eq!(found(&["\"tribunal\"", "abc-123"]), [0]);
    assert_eq!(found(&["there\""]), [0, 2], "the second as the raw line has it");
    assert_eq!(found(&["\"hello"]), [0, 2]);
    assert_eq!(found(&["said \"hello there\""]), [0], "the find box asks a text with spaces as one");
    assert_eq!(found(&["\\ED_Pictures\\Shot"]), [1]);
    assert_eq!(found(&["\\\\ED_Pictures\\\\Shot"]), [1], "copied from the raw line");
    assert_eq!(found(&["tribunal"]), [0, 2]);
    let p = done(&sh, words(&["\"tribunal\""]));
    assert!(p["forms"].as_array().unwrap().iter().all(|f| !f[0].as_str().unwrap().contains('\\')), "the words are told as they are shown: {}", p["forms"]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_word_that_was_found_is_never_cut_inside_a_character() {
    let d = temp("chars");
    let said = "欢迎来到太阳系的伽利略空间站指挥官祝您飞行愉快";
    write(&d, BIG, &[ln("2026-08-09T11:00:00Z", "ReceiveText", &format!("\"Message\":\"{said}\"")), ln("2026-08-09T11:01:00Z", "ReceiveText", "\"Message\":\"ééééééééééééééééééééx\"")]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let mut told = 0;
    let all: Vec<char> = said.chars().collect();
    for two in all.windows(2).map(|w| w.iter().collect::<String>()).chain(["éé".to_string(), "éx".to_string()]) {
        for f in done(&sh, words(&[&two]))["forms"].as_array().unwrap() {
            let w = f[0].as_str().unwrap();
            assert!(!w.contains('\u{fffd}') && w.contains(&two), "{two}: {w}");
            assert_eq!(done(&sh, words(&[w]))["lines"], 1, "a click on {w} finds its line");
            told += 1;
        }
    }
    assert!(told > 1, "{told}");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn words_of_the_row_itself_are_found_and_marked() {
    let d = temp("shown");
    let mut a = small("2026-08-09", "Sol", "Galileo", 0);
    let first = a.len() as u64;
    a.push(ln("2026-08-09T11:00:00Z", "ShieldState", "\"ShieldsUp\":false"));
    a.push(ln("2026-08-09T11:01:00Z", "ShieldState", "\"ShieldsUp\":true"));
    a.push(ln("2026-08-09T11:02:00Z", "ReceiveText", "\"Message\":\"shields down\""));
    write(&d, BIG, &a);
    let sh = Shared::new(Some(d.clone()));
    let q = Query::from_json(&json!({ "words": ["shields", "down"], "shown": [["down", "ShieldState", "\"ShieldsUp\":false", "Shields down"], ["shields", "ShieldState", "\"ShieldsUp\":false", "Shields down"], ["shields", "ShieldState", "\"ShieldsUp\":true", "Shields up"]] }));
    let p = done(&sh, q);
    assert_eq!((p["lines"].as_u64(), p["nlines"].as_u64()), (Some(2), Some(0)));
    let sn = p["hits"][0][3].as_array().unwrap();
    assert_eq!((sn[0][1].as_str(), sn[0].as_array().unwrap().len()), (Some("ReceiveText"), 4));
    assert_eq!((sn[1][0].as_u64(), sn[1][4].as_str()), (Some(first), Some("Shields down")), "the row's own words, marked as such");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn an_empty_answer_offers_near_names() {
    use super::near::{distance, near};
    assert_eq!((distance(b"basilik", b"basilisk", 2), distance(b"abcd", b"abdc", 2), distance(b"abcd", b"abcd", 1), distance(b"abcd", b"wxyz", 2)), (Some(1), Some(1), Some(0), None));
    let d = temp("near");
    let mut a = small("2026-08-09", "Shinrarta Dezhra", "Jameson Memorial", 1);
    a.push(ln("2026-08-09T11:00:00Z", "CommitCrime", "\"CrimeTier\":2, \"Note\":\"vanadium\""));
    write(&d, BIG, &a);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let first = |t: &str| { let r = near(&sh, t, 6); (r[0]["t"].as_str().unwrap_or("").to_string(), r[0]["v"].as_str().unwrap_or("").to_string()) };
    assert_eq!(first("vanadum"), ("word".into(), "vanadium".into()));
    assert_eq!(first("crimteir"), ("field".into(), "CrimeTier".into()));
    assert_eq!(first("bouny"), ("kind".into(), "Bounty".into()));
    assert_eq!(first("shinrata dezra"), ("system".into(), "Shinrarta Dezhra".into()));
    assert_eq!(near(&sh, "vanadium viperr", 6)[0]["w"], "viperr", "the word that is right is left alone");
    assert_eq!(near(&sh, "bouny", 6).as_array().unwrap().len(), 1, "only the nearest names, not those two letters away");
    for t in ["", "abc", "qqqqqqqq"] { assert_eq!(near(&sh, t, 6), json!([]), "{t}"); }
    // the name of a kill stands in no line: it is offered when there is such a kill, also in an old Journal, and only then
    assert_eq!(near(&sh, "basilik", 6), json!([]));
    let kill = |r: u64| ln("2025-05-01T11:00:00Z", "FactionKillBond", &format!("\"Reward\":{r}, \"VictimFaction\":\"$faction_Thargoid;\""));
    let mut old = small("2025-05-01", "Sol", "Galileo", 0);
    old.push(kill(24_000_000));
    old.push(ln("2025-05-01T11:01:00Z", "ReceiveText", "\"Message\":\"zirconium\""));
    write(&d, "Journal.2025-05-01T100000.01.log", &old);
    sh.look();
    assert_eq!(near(&sh, "basilik", 6), json!([{ "t": "word", "v": "Basilisk", "w": "basilik" }]));
    assert_eq!(near(&sh, "orthrsu", 6), json!([]));
    // asked again nothing is read again: what is gone from the disk is still known until the library has looked
    let (old, new) = (d.join("Journal.2025-05-01T100000.01.log"), d.join(BIG));
    let kept = fs::read(&old).unwrap();
    for p in [&old, &new] { fs::rename(p, p.with_extension("away")).unwrap(); }
    assert_eq!(near(&sh, "basilik", 6)[0]["v"], "Basilisk");
    assert_eq!(first("vanadum"), ("word".into(), "vanadium".into()));
    for p in [&old, &new] { fs::rename(p.with_extension("away"), p).unwrap(); }
    // a second kill, and a last line that was half written when it was counted first
    let k2 = kill(15_000_000);
    fs::write(&old, [&kept[..], k2[..k2.len() - 9].as_bytes()].concat()).unwrap();
    sh.look();
    fs::write(&old, [&kept[..], k2.as_bytes(), b"\n", kill(24_000_000).as_bytes(), b"\n"].concat()).unwrap();
    sh.look();
    assert_eq!(near(&sh, "orthrsu", 6)[0]["v"], "Orthrus");
    assert_eq!(lock(&sh.lib).files[0].kills, [("Basilisk", 2), ("Orthrus", 1)], "the half written line is counted once");
    let far = Shared::new(Some(d.clone()));
    far.look();
    assert_eq!(super::near::near_within(&far, "basilik", 6, 0)[0]["v"], "Basilisk", "past the part of the library that is read for words the kills are still known");
    assert_eq!(super::near::near_within(&far, "zirconum", 6, 0), json!([]));
    assert_eq!(near(&far, "zirconum", 6)[0]["v"], "zirconium");
    // the newest Journal grows: its new words are there, a Journal that left the library takes its own with it
    a.push(ln("2026-08-09T12:00:00Z", "ReceiveText", "\"Message\":\"strontium\""));
    write(&d, BIG, &a);
    assert_eq!(near(&far, "strontum", 6), json!([]));
    far.look();
    assert_eq!(near(&far, "strontum", 6)[0]["v"], "strontium");
    assert_eq!(near(&far, "vanadum", 6)[0]["v"], "vanadium");
    fs::remove_file(&old).unwrap();
    far.look();
    for t in ["zirconum", "basilik"] { assert_eq!(near(&far, t, 6), json!([]), "{t}"); }
    // a question that waits while a newer one comes says nothing, and the words are let go with the rest
    let busy = lock(&far.near);
    let no = far.near_no[HERE].load(Ordering::SeqCst);
    let older = { let far = far.clone(); std::thread::spawn(move || near(&far, "vanadum", 6)) };
    while far.near_no[HERE].load(Ordering::SeqCst) == no { std::thread::yield_now(); }
    let newer = { let far = far.clone(); std::thread::spawn(move || near(&far, "vanadum", 6)) };
    while far.near_no[HERE].load(Ordering::SeqCst) == no + 1 { std::thread::yield_now(); }
    drop(busy);
    assert_eq!((older.join().unwrap(), newer.join().unwrap()[0]["v"].clone()), (json!([]), json!("vanadium")));
    let words = |sh: &Shared| lock(&sh.near).len();
    assert!(words(&far) > 10);
    far.idle();
    assert_eq!(words(&far), 0);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_field_name_is_found_but_never_buries_what_was_written() {
    let d = temp("fields");
    let mut a = small("2026-08-09", "Sol", "Galileo", 0);
    let first = a.len() as u64;
    a.push(ln("2026-08-09T11:00:00Z", "CommitCrime", "\"CrimeType\":\"assault\", \"CrimeTier\":2, \"Fine\":400"));
    a.push(ln("2026-08-09T11:01:00Z", "ReceiveText", "\"Message\":\"which crimetier is it\""));
    a.push(ln("2026-08-09T11:02:00Z", "PayFines", "\"MaxTierPaidOff\":3, \"Amount\":400"));
    for i in 0..50 { a.push(ln(&format!("2026-08-09T11:03:{i:02}Z"), "Fine", &format!("\"CrimeTier\":{i}"))); }
    write(&d, BIG, &a);
    let sh = Shared::new(Some(d.clone()));
    let p = done(&sh, words(&["crimetier"]));
    assert_eq!((p["lines"].as_u64(), p["nlines"].as_u64()), (Some(1), Some(51)), "what was written stands apart from the fifty field names");
    let h = p["hits"][0].as_array().unwrap();
    assert_eq!((h[1].as_u64(), h[3][0][0].as_u64(), h[3].as_array().unwrap().len()), (Some(1), Some(first + 1), 1));
    assert_eq!((h[4].as_u64(), h[6].as_array().unwrap().len(), h[6][0][0].as_u64()), (Some(51), 3, Some(first + 52)));
    assert!(h[6][0][3].as_str().unwrap().contains("\"CrimeTier\":49"));
    assert_eq!(p["fields"], json!([["CrimeTier", 51]]));
    assert_eq!((p["kinds"].clone(), p["nkinds"].clone()), (json!([["ReceiveText", 1]]), json!([["Fine", 50], ["CommitCrime", 1]])));
    // two words, one a value and one a field name of the same line
    let p = done(&sh, words(&["assault", "crimetier"]));
    assert_eq!((p["lines"].as_u64(), p["nlines"].as_u64()), (Some(0), Some(1)));
    // a part of a name: every name it stands in is told, the one that IS the word leads
    let p = done(&sh, words(&["tier"]));
    assert_eq!(p["fields"], json!([["CrimeTier", 51], ["MaxTierPaidOff", 1]]));
    let p = done(&sh, words(&["fine"]));
    assert_eq!(p["fields"], json!([["Fine", 1]]));
    // the field itself, as the game writes it
    let p = done(&sh, Query { fields: vec!["CrimeTier".into()], ..Default::default() });
    assert_eq!((p["lines"].as_u64(), p["nlines"].as_u64(), p["counts"].as_bool()), (Some(51), Some(0), Some(false)));
    let p = done(&sh, Query { fields: vec!["CrimeTier".into()], words: vec!["assault".into()], ..Default::default() });
    assert_eq!(p["lines"], 1);
    assert_eq!(Query::from_json(&json!({ "fields": ["CrimeTier"] })).fields, ["CrimeTier"]);
    // the reading room: the two sorts apart, and only the lines from a number on
    sh.look();
    let v = sh.vmatch(BIG, &words(&["crimetier"]), 0);
    assert_eq!((v["hits"].clone(), v["names"].as_array().unwrap().len(), v["n"].as_u64()), (json!([first + 1]), 51, Some(a.len() as u64)));
    let _ = sh.volume(BIG, false);
    let v = sh.vmatch(BIG, &words(&["crimetier"]), first as usize + 51);
    assert_eq!((v["hits"].clone(), v["names"].clone(), v["n"].as_u64()), (json!([]), json!([first + 51, first + 52]), Some(a.len() as u64)));
    sh.idle();   // (without the opened volume the file is read from its start: the same answer)
    assert_eq!(sh.vmatch(BIG, &words(&["crimetier"]), first as usize + 51)["names"], json!([first + 51, first + 52]));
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
    let m = sh.vmatch(&big.0, &Query { words: vec!["sol".into()], ..Default::default() }, 0);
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
    // (GV_JL_PORT: another port, so that two of these can run side by side)
    let port = std::env::var("GV_JL_PORT").ok().and_then(|p| p.parse::<u16>().ok()).unwrap_or(8777);
    let l = TcpListener::bind(("127.0.0.1", port)).unwrap();
    println!("jlib dev server on 127.0.0.1:{port}");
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
        // (the rest of the request is read too: closing with it unread makes Windows reset the connection and the answer is lost)
        let mut h = String::new();
        while r.read_line(&mut h).unwrap_or(0) > 2 { h.clear(); }
        let target = first.split_whitespace().nth(1).unwrap_or("/").to_string();
        let (path, q) = target.split_once('?').unwrap_or((&target, ""));
        let a: Value = q.strip_prefix("a=").map(|x| serde_json::from_str(&unq(x)).unwrap_or(Value::Null)).unwrap_or(Value::Null);
        let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let u = |k: &str| a.get(k).and_then(Value::as_u64);
        let out = match path.trim_start_matches('/') {
            "jlib_dir" => dir(u("rev"), a.get("force").and_then(Value::as_bool), a.get("live").and_then(Value::as_bool)),
            "jlib_suggest" => suggest(&s("text"), u("max").map(|x| x as u32)),
            "jlib_near" => near_names(&s("text")),
            "jlib_ask" => ask_start(a.get("q").unwrap_or(&Value::Null), HERE),
            "jlib_poll" => ask_poll(u("id").unwrap_or(0), u("from")),
            "jlib_ask_tail" => ask_tail(a.get("q").unwrap_or(&Value::Null), &s("name"), u("from").unwrap_or(0), u("ln").unwrap_or(0)),
            "jlib_stop" => json!(ask_stop(u("id").unwrap_or(0))),
            "jlib_volume" => volume(&s("name"), a.get("fresh").and_then(Value::as_bool)),
            "jlib_volume_since" => volume_since(&s("name"), u("have").unwrap_or(0), u("known").unwrap_or(0)),
            "jlib_lines" => lines(&s("name"), u("from").unwrap_or(0), u("count").unwrap_or(0)),
            "jlib_lines_at" => lines_at(&s("name"), &a.get("ns").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_u64).collect::<Vec<_>>()).unwrap_or_default()),
            "jlib_line" => line(&s("name"), u("n").unwrap_or(0)),
            "jlib_vmatch" => vmatch(&s("name"), a.get("q").unwrap_or(&Value::Null), u("from")),
            "jlib_figlog_look" => fig_log::look(a.get("a").unwrap_or(&Value::Null)),
            "jlib_hist_look" => hist::look(a.get("a").unwrap_or(&Value::Null)),
            "jlib_hist_rows" => hist::rows(u("id").unwrap_or(0), u("from").unwrap_or(0), u("n").unwrap_or(0)),
            "jlib_hist_files" => hist::files(a.get("a").unwrap_or(&Value::Null)),
            "jlib_merits_look" => merits::look(a.get("a").unwrap_or(&Value::Null)),
            "jlib_stats_look" => fig_stats::look(a.get("a").unwrap_or(&Value::Null)),
            "jlib_money_look" => fig_money::look(a.get("a").unwrap_or(&Value::Null)),
            "jlib_money_rows" => fig_money::rows(a.get("a").unwrap_or(&Value::Null)),
            "jlib_idle" => { idle(HERE); json!(null) }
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

// ---------- the directory follows a Journal that grows (Live: the counts of the window move within a second) ----------

/// a record as plain values (the names, not the numbers the directory gives them), to compare two records
#[derive(Debug, PartialEq)]
struct RecView { lines: u32, t0: i64, t1: i64, ver: String, cmdr: String, ody: u8, kinds: Vec<(String, u32)>, systems: Vec<String>, stations: Vec<String>, size: u64, last_off: u64, last_kind: Option<String>, kills: Vec<(&'static str, u32)>, last_kill: Option<&'static str> }

fn rec_view(lib: &Lib, name: &str) -> RecView {
    let f = &lib.files[lib.index_of(name).expect("the file is in the directory")];
    let mut kinds: Vec<(String, u32)> = f.kinds.iter().map(|(k, n)| (lib.kinds.name(*k as u32).to_string(), *n)).collect();
    kinds.sort();
    let mut systems: Vec<String> = f.systems.iter().map(|i| lib.systems.name(*i).to_string()).collect();
    systems.sort();
    let mut stations: Vec<String> = f.stations.iter().map(|i| lib.stations.name(*i).to_string()).collect();
    stations.sort();
    let mut kills = f.kills.clone();
    kills.sort();
    RecView { kills, last_kill: f.last_kill, lines: f.lines, t0: f.t0, t1: f.t1, ver: lib.vers.name(f.ver).to_string(), cmdr: lib.cmdrs.name(f.cmdr).to_string(), ody: f.ody, kinds, systems, stations,
        size: f.size, last_off: f.last_off, last_kind: f.last_kind.map(|k| lib.kinds.name(k as u32).to_string()) }
}

/// what one read of the whole file makes of the record
fn whole_view(path: &Path, name: &str) -> RecView {
    let mut lib = Lib::new();
    let s = dir::scan_file(path).unwrap();
    let bytes = s.bytes;
    lib.put(name, bytes, 0, s);
    rec_view(&lib, name)
}

/// a Journal that has all that the directory keeps: the game version, the commander and the Odyssey flag (late), systems and stations (one of them twice),
/// a line without a time, an empty line, a line without an event, nested braces, CRLF and LF, and a last line that has no end of line
fn dir_bytes() -> Vec<u8> {
    let rows: Vec<(String, &str)> = vec![
        ("{ \"event\":\"NoTime\", \"x\":1 }".into(), "\r\n"),
        (ln("2026-08-09T10:00:00Z", "Fileheader", "\"part\":1,\"gameversion\":\"4.4.2.1\",\"Odyssey\":true"), "\n"),
        (String::new(), "\r\n"),
        (ln("2026-08-09T10:00:05Z", "Commander", "\"Name\":\"Hongark\""), "\r\n"),
        (ln("2026-08-09T10:00:09Z", "Scan", "\"Rings\":[{ \"Name\":\"A\" }], \"Z\":1"), "\n"),
        ("{ \"timestamp\":\"2026-08-09T10:00:30Z\", \"nothing\":{\"a\":1} }".into(), "\r\n"),
        (ln("2026-08-09T10:01:00Z", "FSDJump", "\"StarSystem\":\"Sol\""), "\n"),
        (ln("2026-08-09T10:01:30Z", "Docked", "\"StationName\":\"Galileo\",\"StarSystem\":\"Sol\""), "\r\n"),
        (ln("2026-08-09T10:01:31Z", "Scan", "\"Rings\":[{ \"Name\":\"B\" }]"), "\n"),
        (ln("2026-08-09T10:02:00Z", "FSDJump", "\"StarSystem\":\"Alpha Centauri\""), "\r\n"),
        (ln("2026-08-09T10:02:30Z", "Docked", "\"StationName\":\"Galileo\",\"StarSystem\":\"Sol\""), "\n"),
        (ln("2026-08-09T10:03:00Z", "LoadGame", "\"Commander\":\"Other\",\"gameversion\":\"9.9\""), "\n"),
        (ln("2026-08-09T10:03:10Z", "FactionKillBond", "\"Reward\":24000000, \"VictimFaction\":\"$faction_Thargoid;\""), "\n"),
        (ln("2026-08-09T10:03:20Z", "FactionKillBond", "\"Reward\":24000000, \"VictimFaction\":\"$faction_Thargoid;\""), "\r\n"),
        (ln("2026-08-09T10:03:30Z", "FactionKillBond", "\"Reward\":40000000, \"VictimFaction\":\"$faction_Thargoid;\""), "\n"),
        (ln("2026-08-09T10:04:00Z", "Location", "\"StarSystem\":\"Sol\",\"StationName\":\"Abraham Lincoln\""), ""),
    ];
    let mut b = Vec::new();
    for (l, nl) in rows { b.extend_from_slice(l.as_bytes()); b.extend_from_slice(nl.as_bytes()); }
    b
}

#[test]
fn a_directory_record_that_grows_equals_a_whole_read_at_every_byte() {
    let d = temp("dir_grow_bytes");
    let name = "Journal.2026-08-09T100000.01.log";
    let path = d.join(name);
    let bytes = dir_bytes();
    fs::write(&path, b"").unwrap();
    let sh = Shared::new(Some(d.clone()));
    // the file grows one byte at a time: every cut (inside a line, a CRLF, after a nested `}`, a last line that ends in `}` and is not finished) must give
    // the record one read of the whole file gives, and the look must take the short way (only the new bytes) whenever the file simply grew
    let mut short = 0;
    for p in 1..=bytes.len() {
        fs::write(&path, &bytes[..p]).unwrap();
        let before = sh.prog.lock().unwrap().read;
        sh.look();
        let read = sh.prog.lock().unwrap().read;
        let lib = sh.lib.lock().unwrap();
        if lib.files.is_empty() { assert!(read == 0 || p < 3, "nothing to hold at byte {p}"); continue; }
        assert_eq!(rec_view(&lib, name), whole_view(&path, name), "cut at byte {p}");
        if read < p as u64 && p > 200 { short += 1; }
        let _ = before;
    }
    assert!(short > bytes.len() / 2, "most cuts were read from the last line on, not from the start: {short} of {}", bytes.len());
    // a look at a file that did not change reads nothing and changes nothing
    let lib = sh.lib.lock().unwrap(); let was = rec_view(&lib, name); drop(lib);
    assert_eq!(was.kills, [("Basilisk", 2), ("Medusa", 1)]);
    let rev = sh.rev.load(Ordering::SeqCst);
    sh.look();
    assert_eq!(sh.rev.load(Ordering::SeqCst), rev, "no change, no new number");
    assert_eq!(rec_view(&sh.lib.lock().unwrap(), name), was);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_found_line_shows_its_fields_and_never_its_time_and_event_again() {
    let d = temp("part");
    let name = "Journal.2026-08-09T100000.01.log";
    let long = "x".repeat(150);
    write(&d, name, &[
        ln("2026-08-09T10:00:00Z", "PowerplayMerits", "\"Power\":\"Aisling Duval\", \"MeritsGained\":7014"),
        r#"{ "timestamp":"2026-08-09T10:00:01Z", "event":"Shutdown" }"#.to_string(),
        ln("2026-08-09T10:00:02Z", "ReceiveText", &format!("\"From\":\"{long}\", \"Message\":\"needle é\"")),
    ]);
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    let part = |w: &str| { let r = sh.ask(words(&[w])); let p = wait_done(&sh, r["id"].as_u64().unwrap()); let h = &p["hits"][0]; let s = if h[3][0].is_null() { &h[6][0] } else { &h[3][0] }; s[3].as_str().unwrap().to_string() };
    assert!(part("merits").starts_with("\"Power\":\"Aisling Duval\", \"MeritsGained\":7014"), "found in the event name: {}", part("merits"));
    assert!(part("aisling").starts_with("\"Power\":\"Aisling"), "{}", part("aisling"));
    assert_eq!(part("shutdown"), "", "an event without a field");
    assert!(part("10:00:01").starts_with("{ \"timestamp\":\"2026-08-09T10:00:01Z\""), "found in the time: {}", part("10:00:01"));
    let far = part("needle");
    assert!(far.starts_with('…') && far.contains("needle é") && !far.contains("ReceiveText"), "{far}");
    let ev = part("receivetext");
    assert!(ev.starts_with("\"From\":\"xxx") && ev.ends_with('…'), "{ev}");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_journal_the_window_has_not_heard_of_is_left_out_of_the_whole_read() {
    let d = temp("newest");
    let name = |day: u32| format!("Journal.2026-08-{day:02}T100000.01.log");
    for day in 5..=9 { write(&d, &name(day), &[ln(&format!("2026-08-{day:02}T10:00:00Z"), "PowerplayMerits", "\"MeritsGained\":7")]); }
    let sh = Shared::new(Some(d.clone()));
    let read = |newest: &str, skip: &[String], kinds: bool| {
        let q = Query::from_json(&json!({ "words": if kinds { vec![] } else { vec!["merits"] }, "kinds": if kinds { vec!["PowerplayMerits"] } else { vec![] }, "newest": newest, "skip": skip }));
        done(&sh, q)["hits"].as_array().unwrap().iter().map(|h| h[0].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    for kinds in [false, true] {   // (a question that is answered from the counts is the same)
        assert_eq!(read(&name(7), &[name(7)], kinds), [name(6), name(5)], "two Journals begun since the window heard of the library: both left out");
        assert_eq!(read(&name(9), &[name(9)], kinds), [name(8), name(7), name(6), name(5)]);
        assert_eq!(read("", &[], kinds).len(), 5);
        assert_eq!(read("Journal.200807100000.01.log", &[], kinds).len(), 0, "the old way of naming is older than all of them");
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn live_finds_a_journal_the_game_has_just_begun_before_the_next_look() {
    let (d, extra) = (temp("begun"), temp("begun_extra"));
    write(&d, "Journal.2026-08-09T100000.01.log", &small("2026-08-09", "Sol", "Galileo", 0));
    let sh = Shared::build(Some(d.clone()), true, vec![extra.clone()], false);
    let settle = |sh: &std::sync::Arc<Shared>| { for _ in 0..WAIT { if !sh.scanning.load(Ordering::SeqCst) { return; } std::thread::sleep(Duration::from_millis(10)); } panic!("the look does not end") };
    let looked = |sh: &Shared| lock(&sh.prog).looked;
    let just = |sh: &Shared| { let t = Some(Instant::now()); lock(&sh.prog).looked = t; t };   // (the last look was this moment, however slow this PC is: the next one is not due)
    let n = |sh: &Shared| lock(&sh.lib).files.len();
    sh.dir_json_with(None, false, true); settle(&sh);
    assert_eq!(n(&sh), 1);
    let at = just(&sh);
    // nothing new: no look before its time, with Live on or off
    sh.dir_json_with(None, false, true); sh.dir_json_with(None, false, false); settle(&sh);
    assert_eq!(looked(&sh), at);
    // a new Journal in an added folder waits for the next look (that folder is not asked in between), one in the game's folder does not
    write(&extra, "Journal.2026-08-11T100000.01.log", &small("2026-08-11", "Sol", "Galileo", 0));
    sh.dir_json_with(None, false, true); settle(&sh);
    assert_eq!((looked(&sh), n(&sh)), (at, 1));
    write(&d, "Journal.2026-08-10T100000.01.log", &small("2026-08-10", "Sol", "Galileo", 0));
    sh.dir_json_with(None, false, false); settle(&sh);
    assert_eq!((looked(&sh), n(&sh)), (at, 1), "Live off: the next look, as always");
    // (the names in the folder are asked for once a second at most, however often the window asks)
    sh.dir_json_with(None, false, true); settle(&sh);
    assert_eq!((looked(&sh), n(&sh)), (at, 1));
    lock(&sh.prog).listed = None;
    sh.dir_json_with(None, false, true); settle(&sh);
    assert_eq!(n(&sh), 3);
    assert_ne!(looked(&sh), at);
    // the same name starts one look only
    let at = just(&sh);
    let gone = lock(&sh.lib).files.last().unwrap().name.clone();
    lock(&sh.lib).remove(&gone); lock(&sh.prog).begun = "Journal.2026-08-12T100000.01.log".into(); lock(&sh.prog).listed = None;
    write(&d, "Journal.2026-08-12T100000.01.log", &small("2026-08-12", "Sol", "Galileo", 0));
    sh.dir_json_with(None, false, true); settle(&sh);
    assert_eq!(looked(&sh), at);
    let _ = fs::remove_dir_all(&d); let _ = fs::remove_dir_all(&extra);
}

#[test]
fn a_grown_file_costs_only_its_new_bytes_and_keeps_the_opened_volume() {
    let d = temp("dir_grow_cost");
    let name = "Journal.2026-08-09T100000.01.log";
    let path = d.join(name);
    let mut lines = small("2026-08-09", "Sol", "Galileo", 4000);
    write(&d, name, &lines);
    let whole = fs::metadata(&path).unwrap().len();
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    assert!(sh.prog.lock().unwrap().read >= whole, "the first look reads the whole file");
    let v = sh.volume(name, false);
    assert_eq!(v["ok"], true);
    assert_eq!(sh.cache.lock().unwrap().count(), 1);
    // three lines more: the next look reads about three lines, and the volume stays in the cache
    for i in 0..3 { lines.push(ln("2026-08-09T23:00:00Z", "Bounty", &format!("\"Target\":\"viper\",\"TotalReward\":{}", 5000 + i))); }
    write(&d, name, &lines);
    sh.look();
    let read = sh.prog.lock().unwrap().read;
    assert!(read > 0 && read < 2000, "the look read {read} bytes of a file of {whole}");
    assert_eq!(sh.cache.lock().unwrap().count(), 1, "the opened volume was not thrown away");
    assert_eq!(rec_view(&sh.lib.lock().unwrap(), name), whole_view(&path, name));
    assert_eq!(sh.lib.lock().unwrap().lines(), lines.len() as u64);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_file_that_is_not_the_one_the_record_was_made_for_is_read_whole() {
    let d = temp("dir_not_same");
    let name = "Journal.2026-08-09T100000.01.log";
    let path = d.join(name);
    write(&d, name, &small("2026-08-09", "Sol", "Galileo", 20));
    let sh = Shared::new(Some(d.clone()));
    sh.look();
    // a smaller file with the same name (replaced): read whole
    write(&d, name, &small("2026-08-09", "Sol", "Galileo", 3));
    sh.look();
    assert_eq!(rec_view(&sh.lib.lock().unwrap(), name), whole_view(&path, name));
    // a bigger file whose bytes before the record's last line are not an end of line (another file): read whole
    let mut other = small("2026-08-09", "Achenar", "Dawes", 50).join("\n").into_bytes();
    other[0] = b'x'; // not a Journal line at all at the start, the place the record resumes at is not the start of a line of this file
    fs::write(&path, &other).unwrap();
    sh.look();
    assert_eq!(rec_view(&sh.lib.lock().unwrap(), name), whole_view(&path, name));
    // the record's `extend` refuses a read made for another record (the file was replaced between the read and the merge)
    let mut lib = Lib::new();
    let s = dir::scan_file(&path).unwrap(); let end = s.bytes; lib.put(name, end, 1, s);
    let (size, last) = lib.resume_of(name).unwrap();
    let again = dir::scan_from(&path, last).unwrap();
    assert!(!lib.extend(name, end, 2, again, size + 1, last), "another size: refused");
    let again = dir::scan_from(&path, last).unwrap();
    assert!(!lib.extend(name, end, 2, again, size, last + 1), "another last line: refused");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_quick_look_at_the_newest_journal_moves_the_counts_and_leaves_the_rest() {
    let d = temp("dir_quick");
    let old = "Journal.2026-08-08T100000.01.log";
    let new = "Journal.2026-08-09T100000.01.log";
    write(&d, old, &small("2026-08-08", "Sol", "Galileo", 5));
    let mut lines = small("2026-08-09", "Sol", "Galileo", 5);
    write(&d, new, &lines);
    let sh = Shared::new(Some(d.clone()));
    assert!(!sh.look_newest(), "nothing is known before the first look");
    sh.look();
    assert!(!sh.look_newest(), "the file did not change");
    let rev = sh.rev.load(Ordering::SeqCst);
    let old_view = rec_view(&sh.lib.lock().unwrap(), old);
    // the game writes: the quick look moves the numbers at once, without a whole look
    lines.push(ln("2026-08-09T12:00:00Z", "Bounty", "\"Target\":\"viper\",\"TotalReward\":7"));
    lines.push(ln("2026-08-09T12:00:09Z", "FSDJump", "\"StarSystem\":\"Achenar\""));
    write(&d, new, &lines);
    let total = sh.lib.lock().unwrap().lines();
    assert!(sh.look_newest());
    assert_eq!(sh.lib.lock().unwrap().lines(), total + 2);
    assert!(sh.rev.load(Ordering::SeqCst) > rev, "the window is told");
    assert_eq!(rec_view(&sh.lib.lock().unwrap(), new), whole_view(&d.join(new), new));
    assert_eq!(rec_view(&sh.lib.lock().unwrap(), old), old_view, "the older Journal was not touched");
    assert!(!sh.look_newest(), "and a second quick look finds nothing more");
    // it waits for a whole look that is running, and does nothing when the library is closed
    lines.push(ln("2026-08-09T12:00:10Z", "Bounty", "\"Target\":\"viper\",\"TotalReward\":8"));
    write(&d, new, &lines);
    sh.scanning.store(true, Ordering::SeqCst);
    assert!(!sh.look_newest());
    sh.scanning.store(false, Ordering::SeqCst);
    assert!(sh.look_newest());
    sh.enabled.store(false, Ordering::SeqCst);
    lines.push(ln("2026-08-09T12:00:11Z", "Bounty", "\"Target\":\"viper\",\"TotalReward\":9"));
    write(&d, new, &lines);
    assert!(!sh.look_newest());
    let _ = fs::remove_dir_all(&d);
}
