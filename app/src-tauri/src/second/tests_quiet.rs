//! A question reads. Every command a second screen may ask runs here on filled data, and nothing on the disk is another one afterwards: no setting, no record, no list, and no
//! program or folder was opened. (Two questions once did both: the share card was saved and shown, and the library's switch was kept.) A new question without values here fails.
use super::table::{answer, Kind, ASKS};
use super::*;
use super::args::{text, Args};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What a question may write all the same: GRAVITAS's own copies of what stands elsewhere, which this PC's own window would write in the same moment by itself.
const MAY: &[(&str, &str)] = &[
    ("visits_index", "visits"),       // the index of the Journals: made by reading them, not by a choice
    ("bgs_pop_refresh", "bgs"),       // public numbers of Spansh, kept so that they are not asked again
    ("bgs_fmap_refresh", "bgs"),
];
/// Not run: they go out to a server, and tests do not. Read instead: what they get is kept in memory only (Mining's in mining/tests.rs, with the file looked at).
const OUT: &[&str] = &["sling_names", "mine_system", "mine_search", "bgs_fmap_bodies"];

fn values(name: &str, journal: &str) -> Value {
    let q = json!({ "words": ["Gold"], "text": "gold", "kinds": [], "tz": [[0, 7200]] });
    match name {
        "past_list" | "th_list" | "db_list" => json!({ "lang": "en" }),
        "past_report" | "th_report" | "db_get" => json!({ "t0": 1, "lang": "en" }),
        "pvp_get" => json!({ "name": "x.gravitas", "lang": "en" }),
        "pvp_text" => json!({ "name": "x.gravitas" }),
        "visits_month" => json!({ "m": "2026-12" }),
        "visits_find" => json!({ "q": "Sol" }),
        "bgs_snapshot" => json!({ "id": "x" }),
        "bgs_pop_refresh" | "bgs_fmap_refresh" => json!({ "force": false }),
        "jlib_dir" => json!({ "rev": 0, "force": true, "live": true }),
        "jlib_suggest" | "jlib_near" => json!({ "text": "gould" }),
        "jlib_ask" => json!({ "q": q }),
        "jlib_poll" | "jlib_stop" => json!({ "id": 1 }),
        "jlib_ask_tail" => json!({ "q": q, "name": journal, "from": 0, "ln": 0 }),
        "jlib_volume" => json!({ "name": journal, "fresh": true }),
        "jlib_volume_since" => json!({ "name": journal, "have": 0, "known": 0 }),
        "jlib_lines" => json!({ "name": journal, "from": 0, "count": 5 }),
        "jlib_lines_at" => json!({ "name": journal, "ns": [0] }),
        "jlib_line" => json!({ "name": journal, "n": 0 }),
        "jlib_vmatch" => json!({ "name": journal, "q": q }),
        "jlib_hist_rows" => json!({ "id": 1, "from": 0, "n": 5 }),
        "jlib_figlog_look" => json!({ "a": { "block": "combat" } }),
        "jlib_hist_look" => json!({ "a": { "q": q } }),
        "jlib_hist_files" | "jlib_merits_look" | "jlib_stats_look" | "jlib_money_look" | "jlib_money_rows" => json!({ "a": { "stamp": 0, "tz": [[0, 0]] } }),
        "wp_trail" => json!({ "since": 0, "epoch": 0 }),
        "wp_scan_view" => json!({ "id": 1 }),
        "wp_site" => json!({ "body": "Sol 1" }),
        "wp_export" => json!({ "kind": "json" }),
        "wp_suggest" => json!({ "kind": "system", "text": "Sol", "system": "", "online": false }),
        "mine_here" | "live_frame" => json!({ "rev": 0 }),
        "live_map" => json!({ "id": 1 }),
        "mine_past" => json!({ "stamp": 0 }),
        "mine_names" => json!({ "text": "Sol", "online": false, "no": 0 }),
        "mine_stop" => json!({ "no": 1 }),
        "combat_info" | "combat_settings" | "combat_extra" | "ship_names_list" | "hotkeys_get" | "hotkey_conflicts" | "drift_flag" | "db_binds" | "pvp_list" | "map_get" | "pair_status" | "logbook_get" | "visits_list"
        | "visits_index" | "bgs_get" | "bgs_snapshots" | "bgs_tick_windows" | "bgs_names_get" | "bgs_fmap_get" | "bgs_twins" | "bgs_export_csv" | "jlib_start" | "jlib_idle" | "sling_view" | "wp_all" | "wp_live" => json!({}),
        n => panic!("{n} is a new question: give it values here, so that this test sees what it writes"),
    }
}

fn tree(d: &Path, o: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if e.path().is_dir() { o.insert(e.path(), vec![]); tree(&e.path(), o) } else { o.insert(e.path(), std::fs::read(e.path()).unwrap_or_default()); } }
}

/// It has a program of its own (the app keeps its places once for each program), with its folders in the temp folder.
#[test]
fn no_question_writes_or_opens_anything() {
    let d = std::env::temp_dir().join(format!("gravitas-quiet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("journals")).unwrap();
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["second::tests_quiet::inside", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env("GRAVITAS_DATA_DIR", d.join("data")).env("GRAVITAS_JOURNAL_DIR", d.join("journals")).env("GV_QUIET", "1").output().unwrap();
    let all = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    let _ = std::fs::remove_dir_all(&d);
    assert!(o.status.success() && all.contains("QUIET all asked"), "{all}");
    println!("{}", all.lines().filter(|l| l.contains("QUIET")).collect::<Vec<_>>().join("\n"));
}

#[test]
#[ignore = "run by no_question_writes_or_opens_anything"]
fn inside() {
    if std::env::var("GV_QUIET").is_err() { return; }
    let (d, j) = (PathBuf::from(std::env::var("GRAVITAS_DATA_DIR").unwrap()), PathBuf::from(std::env::var("GRAVITAS_JOURNAL_DIR").unwrap()));
    assert_eq!(crate::journal::saved_games().as_deref(), Some(j.as_path()), "never the player's own");
    std::fs::create_dir_all(d.join("slingshot")).unwrap();
    std::fs::create_dir_all(d.join("pvp")).unwrap();
    std::fs::write(d.join("settings.json"), r#"{"lang":"en","combat":true}"#).unwrap();
    std::fs::write(d.join("slingshot/runs.json"), r#"{"run":null,"runs":[{"from":"Sol","to":"Lave","to_id":"1","ship":"Python","armed":1,"start":1766000000,"end":1766000900,"jumps":9,"boosted":2,"flown":100,"scoops":1}]}"#).unwrap();
    std::fs::write(d.join("pvp/x.gravitas"), "{}").unwrap();
    let mut last = String::new();
    for day in 1..4 {
        let mut s = String::new();
        let t = |m: u32| format!("2026-12-{day:02}T20:{m:02}:00Z");
        let mut l = super::tests::start_lines();
        l.extend([json!({"timestamp": t(3), "event": "Statistics", "Bank_Account": {"Current_Wealth": 5}}), json!({"timestamp": t(4), "event": "Bounty", "Target": "python", "TotalReward": 500, "Rewards": [{"Faction": "Test One", "Reward": 500}], "VictimFaction": "Test Two"}),
            json!({"timestamp": t(5), "event": "MarketSell", "MarketID": 1, "Type": "gold", "Count": 2, "SellPrice": 9, "TotalSale": 18, "AvgPricePaid": 1}), json!({"timestamp": t(6), "event": "PowerplayMerits", "Power": "Test", "MeritsGained": 5, "TotalMerits": 50}),
            json!({"timestamp": t(7), "event": "MiningRefined", "Type": "$gold_name;", "Type_Localised": "Gold"}),
            json!({"timestamp": t(8), "event": "FSDJump", "StarSystem": "Lave", "SystemAddress": 1, "StarPos": [75.7, 48.7, 70.7], "JumpDist": 9.0, "FuelUsed": 1.0, "FuelLevel": 9.0, "Population": 100, "Factions": [{"Name": "Test One", "FactionState": "None", "Government": "Democracy", "Influence": 0.6, "Allegiance": "Empire", "Happiness": "", "MyReputation": 0.0}]})]);
        for x in l { s += &format!("{x}\r\n"); }
        last = format!("Journal.2026-12-{day:02}T200000.01.log");
        std::fs::write(j.join(&last), s).unwrap();
    }
    std::fs::write(j.join("Status.json"), r#"{"timestamp":"2026-12-03T20:09:00Z","event":"Status","Flags":16777216}"#).unwrap();
    crate::store::init(d.join("settings.json"));
    crate::slingshot::init(d.clone());
    crate::waypoints::init(d.clone());
    crate::history::init(d.join("combats.json"));
    crate::history::init_hunts(d.join("hunts.json"));
    crate::wp_add_place(json!({ "system": "Sol", "body": "Sol 1", "lat": 1.0, "lon": 2.0, "note": "here" })).unwrap();
    let ask = |n: &str| answer(n, &Args::of(&text(&values(n, &last))).unwrap()).unwrap();
    crate::jlib::work_for(crate::jlib::FAR);
    // (the library is read first, so that what asks it has something to say)
    ask("jlib_start").unwrap().unwrap();
    let t = Instant::now();
    while crate::jlib::dir(Some(0), None, None)["files"].as_u64() != Some(3) || crate::jlib::dir(Some(0), None, None)["scanning"] != false { assert!(t.elapsed().as_secs() < 30); std::thread::sleep(Duration::from_millis(20)); }
    std::thread::sleep(Duration::from_millis(600)); // (what the app writes a moment later by itself, the added place)
    let (mut bad, mut n) = (vec![], 0);
    for (name, kind) in ASKS {
        if OUT.contains(name) { assert_eq!(*kind, Kind::Net); continue; }
        let (mut was, mut now) = (BTreeMap::new(), BTreeMap::new());
        tree(&d, &mut was); tree(&j, &mut was);
        let r = ask(name);
        assert!(r.is_ok() || *name == "pair_status", "{name}: its values here do not fit");
        // (a second time: what began to run in the background has an answer then)
        std::thread::sleep(Duration::from_millis(120));
        let _ = ask(name);
        std::thread::sleep(Duration::from_millis(120));
        tree(&d, &mut now); tree(&j, &mut now);
        let diff: Vec<String> = now.iter().filter(|(p, b)| was.get(*p) != Some(b)).chain(was.iter().filter(|(p, _)| !now.contains_key(*p))).map(|x| x.0.display().to_string()).collect();
        for p in diff {
            let own = Path::new(&p).strip_prefix(&d).ok().map(|x| x.to_string_lossy().replace('\\', "/")).unwrap_or(p.clone());
            if MAY.iter().any(|(n, w)| n == name && own.starts_with(w)) { println!("QUIET {name} keeps {own}"); } else { bad.push(format!("{name} wrote {own}")); }
        }
        let started = std::mem::take(&mut *crate::appprefs::STARTED.lock().unwrap());
        if !started.is_empty() { bad.push(format!("{name} started {started:?}")); }
        n += 1;
    }
    assert!(bad.is_empty(), "{bad:#?}");
    // the test sees it when something does write or open: the action behind the share card
    let r = crate::sling_run_picture(0);
    assert!(r.is_ok() && crate::appprefs::STARTED.lock().unwrap().len() == 1, "{r:?}");
    // actions: the switch on this PC decides, and what is allowed changes GRAVITAS's own data, never a file of the game, and opens nothing
    let who = super::args::User::here();
    let act = |n: &str, v: Value| super::serve::answer(n, &text(&v), &who);
    crate::appprefs::STARTED.lock().unwrap().clear();
    let places = || crate::wp_all().to_string();
    let was = places();
    ACTS.store(false, Relaxed);
    for (n, _) in super::acts::ACTS { assert_eq!(act(n, json!({})), Err(crate::g2g::ask::No::Refused), "{n} with the switch off"); }
    assert_eq!(act("bgs_pop_refresh", json!({"force": true})), Err(crate::g2g::ask::No::Refused));
    assert_eq!(places(), was);
    ACTS.store(true, Relaxed);
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    tree(&j, &mut a);
    act("wp_add_place", json!({"place": {"system": "Sol", "body": "Sol 2", "lat": 3.0, "lon": 4.0, "note": "from there"}})).unwrap().unwrap();
    assert!(places().contains("from there"));
    // (twice: two presses are two places, as here)
    for _ in 0..2 { act("wp_add", json!({})).unwrap().unwrap(); }
    assert!(act("wp_update", json!({"id": 99999, "field": "note", "value": "x"})).unwrap().is_err(), "the command's own answer comes back");
    for (n, v) in [("sling_action", json!({"what": "skip"})), ("sling_setting", json!({"key": "fuel_pct", "value": 30})), ("wp_setting", json!({"key": "rows", "value": 7})), ("logbook_set", json!({"on": true})), ("bgs_settings_set", json!({"key": "n", "value": 5})),
        ("map_set", json!({"key": "w", "value": 600})), ("past_undo", json!({})), ("combat_setting", json!({"key": "rows", "value": 9})), ("combat_op", json!({"name": "defaults", "value": {}})), ("combat_action", json!({"name": "claims_restore"}))] { act(n, v).unwrap().unwrap(); }
    // (the clipboard: `put` stops at this flag, whatever the route does. A press here gives it back)
    act("sling_action", json!({"what": "skip"})).unwrap().unwrap();
    assert!(crate::slingshot::QUIET.load(Relaxed));
    crate::slingshot::action("back");
    assert!(!crate::slingshot::QUIET.load(Relaxed));
    // a setting that moves fast is kept once, its newest value
    for v in 0..500 { act("combat_setting", json!({"key": "opacity", "value": v})).unwrap().unwrap(); act("combat_setting", json!({"key": "rows", "value": v})).unwrap().unwrap(); }
    { let c = crate::live::CHANGES.lock().unwrap(); assert!(c.iter().filter(|c| c.0 == "opacity").count() == 1 && c.last().unwrap() == &("rows".to_string(), json!(499)) && c.len() < 10); }
    // a list that is full takes no more from there, this PC still does
    while crate::waypoints::count() < super::acts::PLACES { crate::wp_add(); }
    let id = crate::wp_all().to_string().split("\"id\":").nth(1).and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u64>().ok()).unwrap();
    for (n, v) in [("wp_add", json!({})), ("wp_add_place", json!({"place": {"system": "Sol"}})), ("wp_dup", json!({"id": id})), ("wp_save_here", json!({}))] { assert_eq!(act(n, v).unwrap(), Err(super::args::text(&super::gate::say("places"))), "{n}"); }
    crate::wp_add();
    assert_eq!(crate::waypoints::count(), super::acts::PLACES + 1);
    let s = crate::store::read();
    assert!(s["waypoints_rows"] == 7 && s["slingshot_fuel_pct"] == 30 && s["bgs"]["n"] == 5 && s["map_overlay"]["w"] == 600, "{s}");
    assert_eq!(crate::live::OPS.lock().unwrap().pop(), Some(("defaults".to_string(), json!({"far": true}))));
    tree(&j, &mut b);
    assert!(a == b && crate::appprefs::STARTED.lock().unwrap().is_empty());
    println!("QUIET all asked: {n}");
}
