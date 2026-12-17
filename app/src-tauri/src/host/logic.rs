//! The Bounty counter and Claims against the Python plugin: 2,500 random event sequences (research/app-golden/make_logic_fuzz.py) and the
//! plugin's own hand-written cases (test44.py, test45.py), as they were when they found real bugs. Run: cargo test logic -- --nocapture
use super::parity::{first_diff, golden_dir};
use crate::claims::{events_of, Claims, Owed};
use crate::counter::Counter;
use crate::pyval::{round, round_div};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[test]
fn counter_and_owed_match_the_plugin_on_random_sequences() {
    let path = golden_dir().join("logic_fuzz.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("SKIP: {} is not made yet (python research/app-golden/make_logic_fuzz.py)", path.display());
        return;
    };
    let seqs: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut states, mut events) = (0usize, 0usize);
    for (n, q) in seqs.iter().enumerate() {
        let evs = q["events"].as_array().unwrap();
        let (mut owed, mut counter) = (Owed::new(), Counter::new());
        let mut st = q["states"].as_array().unwrap().iter().peekable();
        for (i, e) in evs.iter().enumerate() {
            owed.feed(e);
            counter.feed(e);
            events += 1;
            if let Some(s) = st.peek() {
                if s["at"].as_u64() == Some(i as u64) {
                    let s = st.next().unwrap();
                    if let Some(d) = first_diff("owed", &s["owed"], &owed.dump()) {
                        panic!("sequence {n}, after event {i} ({}): {d}", evs[i]);
                    }
                    let mine = json!([counter.view(false), counter.view(true)]);
                    if let Some(d) = first_diff("counter", &s["counter"], &mine) {
                        panic!("sequence {n}, after event {i} ({}): {d}", evs[i]);
                    }
                    states += 1;
                }
            }
        }
    }
    println!("random sequences: {} sequences, {events} events, {states} states compared, all equal", seqs.len());
    assert!(states > 20_000);
}

#[test]
fn local_time_matches_the_plugin() {
    let path = golden_dir().join("local_time.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("SKIP: {} is not made yet (python research/app-golden/make_local_time.py)", path.display());
        return;
    };
    let d: Value = serde_json::from_str(&text).unwrap();
    let mut bad = Vec::new();
    let cases = d["cases"].as_array().unwrap();
    for c in cases {
        let (ts, want) = (c[0].as_str().unwrap(), c[1].as_str().unwrap());
        let got = crate::claims::local_hhmm(ts);
        if got != want {
            bad.push(format!("{ts}: plugin {want:?}, app {got:?}"));
        }
    }
    println!("local time: {} cases in {}, {} differences", cases.len(), d["tz"], bad.len());
    assert!(bad.is_empty(), "{}", bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}

/// 1,500 random fights and settings (make_model_fuzz.py) through every card model in every language: the plugin's card and the app's must be equal.
#[test]
fn card_models_match_the_plugin_on_random_input() {
    use crate::combat::{self, Opts};
    let path = golden_dir().join("model_fuzz.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("SKIP: {} is not made yet (python research/app-golden/make_model_fuzz.py)", path.display());
        return;
    };
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut bad, mut cards) = (Vec::new(), 0usize);
    for (i, c) in cases.iter().enumerate() {
        let tr = crate::i18n::I18n::golden(c["lang"].as_str().unwrap()); // (the plugin's wording, as recorded)
        let now = c["now"].as_f64().unwrap();
        let o = &c["opts"];
        let s = |k: &str| o[k].as_str().unwrap_or("").to_string();
        let b = |k: &str| o[k].as_bool().unwrap_or(false);
        let n = |k: &str| o[k].as_f64().unwrap_or(0.0);
        let opt = |k: &str| if o[k].is_null() { None } else { Some(o[k].clone()) };
        let opts = Opts {
            sort: s("sort"), order: o["order"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect(),
            report_s: n("report_s"), banner: b("banner"), scan: opt("scan"), tg: opt("tg"), always: b("always"), standby: true,
            gone: if o["gone"].is_null() { json!({}) } else { o["gone"].clone() }, show_gone: b("show_gone"), bounty: opt("bounty"),
            wing_bonus_on: b("wing_bonus_on"), wing_bonus_op: b("wing_bonus_op"), rows: n("rows") as i64, feed_rows: 6, keys_on: b("keys_on"),
            keys_left: n("keys_left") as i64, report_on: b("report_on"), report_left: n("report_left") as i64, ..Default::default()
        };
        for (key, want) in c["out"].as_object().unwrap() {
            let mut m = combat::model(&tr, key, &c["v"], now, &opts);
            if m.is_none() && opts.always {
                m = combat::placeholder(&tr, key);
            }
            let got = m.unwrap_or(Value::Null);
            cards += 1;
            if let Some(d) = first_diff(key, want, &got) {
                bad.push(format!("case {i} ({}) {d}", c["lang"]));
            }
        }
    }
    println!("model fuzz: {} cases, {cards} cards, {} differences", cases.len(), bad.len());
    assert!(bad.is_empty(), "{}", bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn python_rounding_rules() {
    // round() goes half to even; a division of whole numbers is rounded the same way
    assert_eq!([round(0.5), round(1.5), round(2.5), round(3.5), round(-0.5), round(-1.5), round(-2.5)], [0, 2, 2, 4, 0, -2, -2]);
    assert_eq!([round_div(1, 2), round_div(3, 2), round_div(5, 2), round_div(7, 2), round_div(-5, 2), round_div(1, 3), round_div(2, 3)], [0, 2, 2, 4, -2, 0, 1]);
}

// ---------------------------------------------------------------------------------------------------- test44.py (Claims, Owed)

fn b(f: &str, a: i64) -> Value {
    json!({"event": "Bounty", "Rewards": [{"Faction": f, "Reward": a}]})
}
fn r(fs: &[(&str, i64)], cut: Option<f64>) -> Value {
    let mut e = json!({"event": "RedeemVoucher", "Type": "bounty", "Factions": fs.iter().map(|(f, a)| json!({"Faction": f, "Amount": a})).collect::<Vec<Value>>()});
    if let Some(c) = cut {
        e["BrokerPercentage"] = json!(c);
    }
    e
}
fn run(evs: &[Value]) -> (i64, Vec<(String, i64)>) {
    let mut o = Owed::new();
    for e in evs {
        o.feed(e);
    }
    (o.total(), o.factions())
}
fn fx(v: &[(&str, i64)]) -> Vec<(String, i64)> {
    v.iter().map(|(f, a)| (f.to_string(), *a)).collect()
}

#[test]
fn the_plugins_claims_cases() {
    // a tester's empty faction name: the 98,388 cr is matched to Emergence, not shared out
    assert_eq!(run(&[b("TGE", 7_700_950), b("Emergence", 98_388), r(&[("", 99_277)], None)]), (7_700_950, fx(&[("TGE", 7_700_950)])));
    // Burak's 14 Nov line: Operation Ida named, 2,656,109 unnamed = the Guild's 2,470,800 in a wing, x 1.075
    let wing = json!({"event": "WingJoin"});
    let left = json!({"event": "WingLeave"});
    assert_eq!(run(&[wing, b("Operation Ida", 20_712_598), b("IPG", 2_470_800), left, r(&[("Operation Ida", 20_712_598), ("", 2_656_109)], None)]), (0, fx(&[])));
    // six unnamed amounts, one to one
    let f = [("A", 667_700), ("B", 65_600), ("C", 361_500), ("D", 2_640_700), ("E", 358_400), ("F", 11_517_944)];
    let mut evs: Vec<Value> = f.iter().map(|(n, a)| b(n, *a)).collect();
    evs.push(r(&f.iter().map(|(_, a)| ("", *a)).collect::<Vec<_>>(), None));
    assert_eq!(run(&evs), (0, fx(&[])));
    // an amount that matches nothing falls back to the proportional share
    assert_eq!(run(&[b("X", 1_000_000), r(&[("", 400_000)], None)]), (600_000, fx(&[("X", 600_000)])));
    // the 1 cr: broker cut worked back, 5 cr or less left is dust
    assert_eq!(run(&[b("J", 5), r(&[("J", 3)], Some(25.0))]), (0, fx(&[])));
    // a cash-in never goes below 0, a later unrelated bounty is whole (the v0.43 bug)
    assert_eq!(run(&[b("TGE", 12_774_627), r(&[("TGE", 13_732_725)], None), b("TGE", 1_085_922), b("SO", 576_816)]), (1_662_738, fx(&[("TGE", 1_085_922), ("SO", 576_816)])));
    assert_eq!(run(&[b("A", 500_000), b("B", 900_000), r(&[("A", 500_000)], None)]), (900_000, fx(&[("B", 900_000)])));
}

// ---------------------------------------------------------------------------------------------------- test45.py (the reset line)

fn bt(ts: &str, f: &str, a: i64) -> Value {
    let mut e = b(f, a);
    e["timestamp"] = json!(ts);
    e
}
fn rt(ts: &str, fs: &[(&str, i64)]) -> Value {
    let mut e = r(fs, None);
    e["timestamp"] = json!(ts);
    e
}
fn view(c: &mut Claims) -> Option<(i64, Vec<(String, i64)>)> {
    let v = c.view();
    let a = v.as_array()?;
    Some((a[0].as_i64()?, a[1].as_array()?.iter().map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_i64().unwrap())).collect()))
}

#[test]
fn the_plugins_reset_line_cases() {
    let mut c = Claims::new();
    c.start(None, None);
    c.feed(&bt("2026-11-16T10:00:00Z", "A", 1000));
    c.feed(&bt("2026-11-16T10:01:00Z", "B", 500));
    assert_eq!(view(&mut c), Some((1500, fx(&[("A", 1000), ("B", 500)]))));
    c.set_base("2026-11-16T10:02:00Z");
    assert_eq!(view(&mut c), Some((0, fx(&[]))));
    c.feed(&bt("2026-11-16T10:03:00Z", "A", 700));
    assert_eq!(view(&mut c), Some((700, fx(&[("A", 700)]))));
    c.feed(&rt("2026-11-16T10:04:00Z", &[("B", 500)]));
    assert_eq!(view(&mut c), Some((700, fx(&[("A", 700)]))), "a cash-in of money from before the line takes nothing and goes nowhere");
    c.feed(&rt("2026-11-16T10:05:00Z", &[("A", 700)]));
    assert_eq!(view(&mut c), Some((0, fx(&[]))));
    c.set_base("");
    assert_eq!(view(&mut c), Some((1000, fx(&[("A", 1000)]))), "the line taken away: the Journals' own figure");

    // survives a restart: real files
    let dir: PathBuf = std::env::temp_dir().join(format!("gravitas_logic_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, evs: &[Value]| {
        let mut s = String::from("{\"timestamp\":\"2026-01-01T00:00:00Z\",\"event\":\"Fileheader\",\"gameversion\":\"4.0.0.1\"}\n{\"timestamp\":\"2026-01-01T00:00:00Z\",\"event\":\"Commander\",\"Name\":\"Hongark\"}\n");
        for e in evs {
            s.push_str(&format!("{e}\n"));
        }
        std::fs::write(dir.join(name), s).unwrap();
    };
    write("Journal.2026-11-15T100000.01.log", &[bt("2026-11-15T10:00:00Z", "A", 4000), bt("2026-11-15T10:05:00Z", "B", 900)]);
    std::thread::sleep(std::time::Duration::from_millis(1100)); // (the newest by modification time)
    let newest = dir.join("Journal.2026-11-16T100000.01.log");
    write("Journal.2026-11-16T100000.01.log", &[bt("2026-11-16T10:00:10Z", "A", 300)]);
    let restart = |base: &str, dir: &Path, newest: &Path| {
        let mut c = Claims::new();
        c.set_base(base);
        c.start(Some(dir), Some(newest));
        c.wait_for_old();
        for e in events_of(newest).0 {
            c.feed(&e);
        }
        c
    };
    assert_eq!(view(&mut restart("", &dir, &newest)), Some((5200, fx(&[("A", 4300), ("B", 900)]))));
    assert_eq!(view(&mut restart("2026-11-16T10:00:05Z", &dir, &newest)), Some((300, fx(&[("A", 300)]))), "the reset survives a restart");
    assert_eq!(view(&mut restart("2026-11-16T11:00:00Z", &dir, &newest)), Some((0, fx(&[]))));
    // a death in an older Journal ends the search there, and the older money before it stays out
    write("Journal.2026-11-15T100000.01.log", &[bt("2026-11-15T10:00:00Z", "A", 4000), json!({"timestamp": "2026-11-15T10:30:00Z", "event": "Died"}), bt("2026-11-15T10:40:00Z", "C", 50)]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    write("Journal.2026-11-16T100000.01.log", &[bt("2026-11-16T10:00:10Z", "A", 300)]);
    assert_eq!(view(&mut restart("2026-11-15T10:10:00Z", &dir, &newest)), Some((350, fx(&[("A", 300), ("C", 50)]))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Burak's own Journal folder, all of it: the plugin's Python and the app's Rust must reach the same Claims. Run by hand (it starts Python):
/// cargo test real_folder_claims -- --ignored --nocapture
#[test]
#[ignore]
fn real_folder_claims() {
    let Some(folder) = crate::journal::saved_games() else {
        println!("SKIP: no game folder on this PC");
        return;
    };
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../research/app-golden/real_folder_claims.py");
    let out = std::process::Command::new("python").arg(&script).arg(&folder).output().expect("python runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let theirs: Value = serde_json::from_slice(&out.stdout).expect("the plugin's answer is JSON");
    let (events, found, died_ts) = crate::claims::events_since_death(&folder, None);
    let mut o = Owed::new();
    for e in &events {
        o.feed(e);
    }
    let mine = json!({"found": found, "died_ts": died_ts, "events": events.len(), "owed": o.dump()});
    println!("{} Journals folder: {} events since the last death ({}), total owed {}", folder.display(), events.len(), if found { "a death was found" } else { "no death found" }, o.total());
    if let Some(d) = first_diff("real folder", &theirs, &mine) {
        panic!("{d}");
    }
    println!("the plugin and the app agree on the whole folder");
}

/// draw() on 900 random states of what decides what shows with no fight on: Preview, a past report shown, free look, maps, the hide key, the Keys card,
/// the report countdown, the cockpit flags (make_preview_golden.py runs the plugin's real draw()).
#[test]
fn preview_and_shown_match_the_plugin() {
    let Ok(t) = std::fs::read_to_string(golden_dir().join("preview_golden.json")) else { println!("SKIP"); return };
    let recs: Vec<Value> = serde_json::from_str(&t).unwrap();
    let (mut bad, mut shown_n) = (Vec::new(), 0);
    for (i, r) in recs.iter().enumerate() {
        let mut h = crate::host::Host::new(true).unwrap();
        h.tr = crate::i18n::I18n::golden("en"); // (the plugin's wording, as recorded)
        h.claims.start(None, None); // (no game folder: nothing older to read, the plugin's thread was waited for too)
        let (st, se) = (&r["state"], &r["settings"]);
        for (k, w) in h.set.win.iter_mut() { w.on = se["on"][*k].as_bool().unwrap_or(false); }
        h.set.always = se["always"].as_bool().unwrap();
        h.set.claims_note = false; // (the plugin has no Claims note)
        h.set.standby_chip = true; // (the plugin has the STANDBY chip)
        h.set.claims_dedupe = false; // (the plugin counted a repeated Bounty line twice)
        h.set.claims_fix = false;
        h.set.keep_hidden_in_panel = false; // (the plugin showed the windows again at the end of a free look over a panel)
        h.set.live_key_hints = false; // (the plugin's footers name its fixed Ctrl+Shift+F7..F12)
        h.set.show_gone = se["show_gone"].as_bool().unwrap();
        h.set.hide_maps = se["hide_maps"].as_bool().unwrap();
        h.set.look_hide = se["look"] == "hide";
        h.set.wing_bonus_on = se["wing_bonus_on"].as_bool().unwrap();
        h.set.rows = se["rows"].as_i64().unwrap();
        h.set.auto = se["auto"].as_bool().unwrap();
        h.preview = st["preview"].as_bool().unwrap();
        h.preview_t0 = st["preview_t0"].as_f64().unwrap();
        h.shown = st["shown"].as_array().map(|a| (a[0].clone(), a[1].as_f64().unwrap()));
        h.gui = st["gui"].as_i64().unwrap();
        h.guess_gui = st["guess"].as_array().map(|g| g[0].as_i64().unwrap());
        h.looking = st["looking"].as_bool().unwrap();
        h.key_hidden = st["key_hidden"].as_bool().unwrap();
        h.map_music = st["map_music"].as_bool().unwrap();
        h.flags = st["flags"].as_u64().unwrap();
        h.flags2 = st["flags2"].as_u64().unwrap();
        h.in_game = st["in_game"].as_bool();
        h.keys_shown = st["keys_shown"].as_bool().unwrap();
        h.keys_until = st["keys_until"].as_f64().unwrap();
        h.report_until = st["report_until"].as_f64().unwrap();
        h.report_auto = st["report_auto"].as_bool().unwrap();
        h.banner_until = st["banner_until"].as_f64().unwrap();
        h.last_view = if st["last_view"].is_null() { None } else { Some(st["last_view"].clone()) };
        let t = h.draw(r["now"].as_f64().unwrap());
        let got = t.items.map(Value::Array).unwrap_or(Value::Null);
        if r["items"].is_array() { shown_n += 1; }
        if let Some(d) = first_diff("items", &r["items"], &got) { bad.push(format!("state {i}: {d}")); }
    }
    println!("preview/shown: {} states ({shown_n} with windows), {} differences", recs.len(), bad.len());
    assert!(bad.is_empty(), "{}", bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

/// A window being placed shows with made-up data, tied to a panel or not, in a fight or not; the others are not shown by it.
#[test]
fn a_window_being_placed_shows_alone_with_made_up_data() {
    let mut h = crate::host::Host::new(true).unwrap();
    h.set.always = false;
    h.claims.start(None, None);
    let names = |t: crate::host::Tick| -> Vec<String> { t.items.unwrap_or_default().iter().map(|i| i[0].as_str().unwrap().to_string()).collect() };
    assert!(!names(h.draw(1_800_000_000.0)).contains(&"fight".to_string()), "no fight on: no fight window");
    h.edit = Some("fight".into()); // tied to the left panel (group 2)
    let t = h.draw(1_800_000_000.0);
    let items = t.items.expect("the edited window shows");
    let f = items.iter().find(|i| i[0] == "fight").expect("the edited window is there");
    assert_eq!(f[7], "all", "shown whatever panel is open");
    assert!(!f[1].is_null());
    h.edit = Some("*".into());
    let all = h.draw(1_800_000_000.0).items.unwrap();
    assert!(all.len() >= 5, "all windows when defaults are put back: {}", all.len());
    h.edit = None;
    assert!(!names(h.draw(1_800_000_000.0)).contains(&"fight".to_string()));
}

/// Edit HUD's mode tabs: a window the editor hides is left out of Edit HUD only. A window placed from the menu, and normal play, do not look at the list.
#[test]
fn a_window_hidden_in_edit_hud_is_left_out_there_only() {
    let mut h = crate::host::Host::new(true).unwrap();
    h.claims.start(None, None);
    h.edit_chip = true;
    for (k, w) in h.set.win.iter_mut() { if *k == "fight" || *k == "bounty" { w.on = true; } }
    let names = |t: crate::host::Tick| -> Vec<String> { t.items.unwrap_or_default().iter().map(|i| i[0].as_str().unwrap().to_string()).collect() };
    let has = |v: &Vec<String>, k: &str| v.iter().any(|x| x == k);
    h.edit = Some("+".into());
    let all = names(h.draw(1_800_000_000.0));
    assert!(has(&all, "fight") && has(&all, "bounty"), "{all:?}");
    h.edit_hidden = vec!["fight".into()];
    let some = names(h.draw(1_800_000_000.0));
    assert!(!has(&some, "fight") && has(&some, "bounty"), "{some:?}");
    h.edit = Some("fight".into());
    assert!(has(&names(h.draw(1_800_000_000.0)), "fight"), "placing one window from the menu still shows it");
}

/// After the Last fight report was cleared, that fight is left out of the windows that show the last fight between fights; a new fight, or a fight still on, is not.
#[test]
fn a_cleared_fight_is_left_out_between_fights() {
    let mut h = crate::host::Host::new(true).unwrap();
    let over = json!({"on": false, "ep": {"t0": 1000, "t1": 2000}});
    assert!(!h.is_cleared(&over), "nothing cleared yet");
    h.cleared = Some("1000".into());
    assert!(h.is_cleared(&over));
    assert!(!h.is_cleared(&json!({"on": true, "ep": {"t0": 1000}})), "a fight that is on is never hidden");
    assert!(!h.is_cleared(&json!({"on": false, "ep": {"t0": 5000, "t1": 6000}})), "the next fight shows");
}

/// The hide key (Hide or show the windows) is not tied to LOCAL INSTANCE (0.9.81): in the cockpit, the lobby and the maps, with Always show on or off and
/// with the Claims chip or not, Local Instance shows the same with the key as without it; every other window stays hidden by the key (only the chip shows).
/// (draw() may read the real netLog folder: read only. LOOKOUT_ALWAYS is a global: only this test changes it, and puts it back.)
#[test]
fn the_hide_key_leaves_local_instance_alone() {
    use std::sync::atomic::Ordering::Relaxed;
    let names = |t: crate::host::Tick| -> Vec<String> { t.items.unwrap_or_default().iter().map(|i| i[0].as_str().unwrap().to_string()).collect() };
    let lk = |v: &Vec<String>| -> Vec<String> { v.iter().filter(|k| *k == "lookout" || *k == "lookwarn").cloned().collect() };
    let mut seen_lk = 0;
    for always in [false, true] {
        crate::live::LOOKOUT_ALWAYS.store(always, Relaxed);
        for place in ["cockpit", "lobby", "map"] {
            for chip in [false, true] {
                let now = 1_800_000_000.0;
                let mut h = crate::host::Host::new(true).unwrap();
                h.claims.start(None, None);
                h.lk.armed = true;
                for (k, w) in h.set.win.iter_mut() { if *k == "lookout" || *k == "lookwarn" { w.on = true; } }
                h.set.hide_maps = true;
                h.flags = 0x0100_0000;
                h.in_game = Some(place != "lobby");
                if place == "map" { h.gui = 6; }
                if chip { h.show_claims(now, false); }
                h.key_hidden = false;
                let off = names(h.draw(now));
                h.key_hidden = true;
                let on = names(h.draw(now));
                let ctx = format!("always {always}, {place}, chip {chip}: without the key {off:?}, with it {on:?}");
                assert_eq!(lk(&off), lk(&on), "Local Instance changed with the hide key ({ctx})");
                let rest: Vec<String> = on.iter().filter(|k| !(*k == "lookout" || *k == "lookwarn")).cloned().collect();
                if chip { assert!(rest.iter().all(|k| k == "modecard"), "only the chip with the key ({ctx})"); } else { assert!(rest.is_empty(), "nothing else with the key ({ctx})"); }
                if !lk(&on).is_empty() { seen_lk += 1; }
                if place == "cockpit" { assert!(lk(&on).contains(&"lookout".to_string()), "Local Instance shows in the cockpit with the key ({ctx})"); }
            }
        }
    }
    crate::live::LOOKOUT_ALWAYS.store(false, Relaxed);
    assert!(seen_lk >= 4, "Local Instance was drawn in too few states: {seen_lk}");
}

/// The warning sound is asked for in the places where the HUD shows nothing (the lobby of a station, a map, on foot), without Always Show: that
/// is when the player is not looking. The netLog is a temporary one.
#[test]
fn the_warning_sound_is_asked_for_while_the_hud_is_hidden() {
    use std::sync::atomic::Ordering::Relaxed;
    for (place, windows_on, sound_on) in [("cockpit", true, true), ("station menu", true, true), ("map", true, true), ("on foot", true, true), ("map", false, true), ("map", true, false)] {
        let dir = std::env::temp_dir().join(format!("gravitas-ring-{}-{}-{windows_on}-{sound_on}", std::process::id(), place.replace(' ', "-")));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("netLog.2026-01-01T000000.01.log");
        let mine = "{22:56:50GMT 9205.390s} IJoinSession:Island: 0x00000acca5050333: 41956924446364 x 46 ThisMachine Name Unknown\n";
        std::fs::write(&log, mine).unwrap();
        let now = 1_800_000_000.0;
        let mut h = crate::host::Host::new(true).unwrap();
        h.claims.start(None, None);
        h.lk.armed = true;
        h.lk.use_dir(dir.clone());
        for (k, w) in h.set.win.iter_mut() { if *k == "lookout" || *k == "lookwarn" { w.on = windows_on; } }
        h.set.hide_maps = true;
        h.flags = if place == "on foot" { 0 } else { 0x0100_0000 };
        h.flags2 = if place == "on foot" { 0x1 } else { 0 };
        if place == "station menu" { h.gui = 5; }
        if place == "map" { h.gui = 6; }
        crate::warnsound::ON.store(sound_on, Relaxed);
        let before = crate::warnsound::RUNG.load(Relaxed);
        h.draw(now); // (the first read: the past, never a warning)
        assert_eq!(crate::warnsound::RUNG.load(Relaxed), before, "{place}: the past rang");
        std::thread::sleep(std::time::Duration::from_millis(1600)); // (the netLog is looked at every 1.5 s)
        let join = "{22:56:53GMT 9208.331s}  JoinSession:Island: 0x00000acca5050333: 149186226814955 x 98 [0/2]((10.0.0.1:56111))Name Unknown\n";
        std::fs::write(&log, format!("{mine}{join}")).unwrap();
        h.draw(now + 2.0);
        h.draw(now + 2.3);
        let rang = crate::warnsound::RUNG.load(Relaxed) - before;
        assert_eq!(rang, u32::from(windows_on && sound_on), "{place}, windows {windows_on}, sound {sound_on}");
        crate::warnsound::ON.store(true, Relaxed);
        let _ = std::fs::remove_file(&log);
        let _ = std::fs::remove_dir(&dir);
    }
}

/// 0.9.81 (Burak: "each mode its own preview"): a mode's Preview shows only that mode's windows, with every mode off (no mode is turned on
/// for it); the every-window Preview (the GRAVITAS menu's Tests card) still shows the Combat windows and the others together.
/// Burak: "only the panels he turned on": a window that is off never shows in a Preview (Local Instance's need its switch on too).
#[test]
fn each_mode_previews_only_its_own_windows() {
    use crate::host::preview_kind;
    use crate::live::{PV_ALL, PV_COMBAT, PV_DB, PV_LK, PV_PVP, PV_TH};
    assert_eq!((preview_kind("lookout"), preview_kind("lookwarn"), preview_kind("pvp")), (PV_LK, PV_LK, PV_PVP));
    assert_eq!((preview_kind("inputs"), preview_kind("debrief")), (PV_DB, PV_DB));
    assert_eq!((preview_kind("sysmap"), preview_kind("report"), preview_kind("modecard")), (PV_ALL, PV_COMBAT, PV_COMBAT));
    let names = |t: crate::host::Tick| -> Vec<String> { t.items.unwrap_or_default().iter().map(|i| i[0].as_str().unwrap().to_string()).collect() };
    let now = 1_800_000_000.0;
    for of in [PV_COMBAT, PV_TH, PV_DB, PV_PVP, PV_LK, PV_ALL] {
        let mut h = crate::host::Host::new(true).unwrap();
        h.claims.start(None, None);
        for (_, w) in h.set.win.iter_mut() { w.on = true; }
        h.combat_enabled = false;
        h.th_on = false;
        h.db.on = false;
        h.pvp.on = false;
        h.lk.armed = of == PV_LK; // (Local Instance's On is its mode: its preview needs it, as its page's switch shows)
        h.flags = 0x0100_0000;
        h.in_game = Some(true);
        h.preview = true;
        h.preview_of = of;
        h.preview_t0 = now - 6.0; // (past the COMBAT banner: the report shows)
        let got = names(h.draw(now));
        assert!(!got.is_empty(), "preview {of} shows its windows with every mode off");
        if of == PV_ALL {
            assert!(got.iter().any(|k| preview_kind(k) == PV_COMBAT) && got.iter().any(|k| preview_kind(k) == PV_TH), "the every-window preview shows Combat and Thargoid: {got:?}");
        } else {
            for k in &got { assert_eq!(preview_kind(k), of, "preview {of} drew {k}: {got:?}"); }
        }
        // a window turned off is not in the preview
        if of != PV_ALL {
            let off = got[0].clone();
            for (k, w) in h.set.win.iter_mut() { if *k == off.as_str() { w.on = false; } }
            let got2 = names(h.draw(now));
            assert!(!got2.contains(&off), "preview {of}: {off} is off but shows: {got2:?}");
        }
        // no preview: nothing, every mode is off
        h.preview = false;
        h.lk.armed = false;
        assert!(names(h.draw(now)).is_empty(), "nothing without a preview ({of})");
    }
}

/// The GRAVITAS menu's Tests card shows what one Edit HUD tab shows: every window with made-up data but the ones it lists as hidden,
/// and no mode is turned on.
#[test]
fn a_hud_tab_preview_draws_all_but_the_hidden_windows() {
    use crate::live::{preview_code, preview_name, PV_HUD};
    assert_eq!((preview_code("hud"), preview_name(PV_HUD)), (Some(PV_HUD), "hud"));
    let mut h = crate::host::Host::new(true).unwrap();
    h.claims.start(None, None);
    for (_, w) in h.set.win.iter_mut() { w.on = true; }
    h.combat_enabled = false;
    h.th_on = false;
    h.lk.armed = true;
    h.flags = 0x0100_0000;
    h.in_game = Some(true);
    h.preview = true;
    h.preview_of = PV_HUD;
    // (the Xeno Hunt tab with the ticks as they start)
    let hidden = ["targets", "report", "banner", "shortcuts", "modecard", "lookwarn", "xenoreport"];
    h.preview_hidden = hidden.iter().map(|k| k.to_string()).collect();
    let now = 1_800_000_000.0;
    h.preview_t0 = now - 6.0;
    let got: Vec<String> = h.draw(now).items.unwrap_or_default().iter().map(|i| i[0].as_str().unwrap().to_string()).collect();
    for k in ["status", "bounty", "thargoid", "inputs", "lookout", "slingshot"] { assert!(got.iter().any(|g| g == k), "{k} is in the preview: {got:?}"); }
    for k in hidden { assert!(!got.iter().any(|g| g == k), "{k} is hidden: {got:?}"); }
}

/// Burak: "panels must stay where they are put". Turning Bounty off, unticking it, or turning the Kill Feed on never moves Slingshot
/// (nor any other window), at any screen size and window size.
#[test]
fn a_window_keeps_its_place_whatever_else_shows() {
    use crate::hud::{pieces, place, slots};
    use std::collections::HashMap;
    // one painted frame, the way live.rs lays it: window key -> the top left of its picture
    fn lay(h: &mut crate::host::Host, columns: &slots::Slots, w: f64, hh: f64, s: f64, now: f64) -> HashMap<String, (i32, i32)> {
        let items = h.draw(now).items.unwrap_or_default();
        let mut cursor: HashMap<String, f64> = HashMap::new();
        let mut out = HashMap::new();
        for a in slots::ordered(&items, columns) {
            let k = a[0].as_str().unwrap();
            let p = a[6].as_array().cloned();
            let v0 = p.as_ref().and_then(|p| { let ck = place::cursor_key(p)?; let after = cursor.get(&ck).copied().or_else(|| place::start_of(p, w, hh))?; Some(slots::start(columns, k, &ck, after)) });
            let Some(pic) = place::paint(&h.tr, &a[1], a[2].as_f64().unwrap(), a[3].as_f64().unwrap(), a[4].as_str().unwrap(), (0.0, 0, 100, 100), p.as_deref(), v0, s, w, hh, false, 1.0, 190) else { continue };
            if let (Some(pl), Some(v)) = (&p, pic.vend) { if let Some(ck) = place::cursor_key(pl).filter(|_| slots::takes_room(columns, k)) { cursor.insert(ck, v); } }
            out.insert(k.to_string(), (pic.pic.x, pic.pic.y));
        }
        out
    }
    let now = 1_800_000_000.0;
    for (w, hh) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0), (3840.0, 2160.0)] {
        for size in [0.5, 1.0, 2.0] {
            let mut h = crate::host::Host::new(true).unwrap();
            h.claims.start(None, None);
            h.set.removed = vec!["target"];
            h.stable_places = true;
            h.flags = 0x0100_0000;
            h.in_game = Some(true);
            h.preview = true;
            h.preview_of = crate::live::PV_HUD;
            h.preview_t0 = now - 6.0;
            h.preview_hidden = vec!["report".into(), "banner".into(), "shortcuts".into(), "modecard".into(), "thargoid".into(), "xenoreport".into()];
            for (k, wn) in h.set.win.iter_mut() { wn.on = *k != "feed"; }
            let s = pieces::scale(hh, size);
            let frame = h.layout_frame(now);
            let columns = slots::slots(&frame, w, hh, |a, p, v0| place::paint(&h.tr, &a[1], a[2].as_f64().unwrap(), a[3].as_f64().unwrap(), a[4].as_str().unwrap(), (0.0, 0, 100, 100), Some(p), Some(v0), s, w, hh, false, 1.0, 190)?.vend);
            let base = lay(&mut h, &columns, w, hh, s, now);
            assert!(base.contains_key("bounty") && base.contains_key("slingshot"), "{base:?}");
            // Bounty off, Bounty unticked, the Kill Feed on: everything else where it was
            let same = |got: &HashMap<String, (i32, i32)>, what: &str| for (k, at) in &base { if let Some(g) = got.get(k) { assert_eq!(g, at, "{what} moved {k} on {w}x{hh} at {size}"); } };
            for (k, wn) in h.set.win.iter_mut() { if *k == "bounty" { wn.on = false; } }
            let off = lay(&mut h, &columns, w, hh, s, now);
            assert!(!off.contains_key("bounty"));
            same(&off, "Bounty off");
            for (k, wn) in h.set.win.iter_mut() { if *k == "bounty" { wn.on = true; } }
            h.preview_hidden.push("bounty".into());
            same(&lay(&mut h, &columns, w, hh, s, now), "Bounty hidden");
            h.preview_hidden.pop();
            for (k, wn) in h.set.win.iter_mut() { if *k == "feed" { wn.on = true; } }
            let fed = lay(&mut h, &columns, w, hh, s, now);
            assert!(fed.contains_key("feed"));
            same(&fed, "the Kill Feed on");
            // the frame for the starts leaves nothing changed behind
            assert!(h.preview && h.edit.is_none() && h.preview_hidden.len() == 6);
        }
    }
}

/// Back from the game's pause or a station menu (the Journal says Music MainMenu there) the HUD comes back with the game's next music.
/// Without it every window stayed hidden until a jump, a landing or a target, and only Edit HUD showed them (Burak, 15 Dec: "every panel
/// disappears when Edit HUD closes"). Both ways a line arrives: live, and read when the app starts.
#[test]
fn the_hud_comes_back_after_the_game_menu() {
    let line = |e: &str, track: &str| json!({"timestamp": "2026-12-15T04:00:00Z", "event": e, "MusicTrack": track});
    let fresh = || {
        let mut h = crate::host::Host::new(true).unwrap();
        h.claims.start(None, None);
        for (k, w) in h.set.win.iter_mut() { w.on = *k == "targets" || *k == "bounty"; }
        h.flags = 0x0100_0000 | 1; // in the ship, docked
        h
    };
    let names = |h: &mut crate::host::Host| -> Vec<String> { h.draw(1_800_000_000.0).items.unwrap_or_default().iter().map(|i| i[0].as_str().unwrap().to_string()).collect() };
    let both = |n: Vec<String>| n.contains(&"targets".to_string()) && n.contains(&"bounty".to_string());
    // live
    let mut h = fresh();
    for e in [line("LoadGame", ""), line("Location", ""), line("Music", "Exploration")] { h.handle(&e, 1_800_000_000.0); }
    assert!(both(names(&mut h)), "in the ship: both windows");
    h.handle(&line("Music", "MainMenu"), 1_800_000_000.0);
    assert!(names(&mut h).is_empty(), "the game's menu: nothing over it");
    h.handle(&line("Music", "Exploration"), 1_800_000_000.0);
    assert!(both(names(&mut h)), "back in the ship: both windows again");
    // NoTrack says nothing: the main menu writes it too, while a game loads
    h.handle(&line("Music", "MainMenu"), 1_800_000_000.0);
    h.handle(&line("Music", "NoTrack"), 1_800_000_000.0);
    assert!(names(&mut h).is_empty(), "still hidden until the next music");
    h.handle(&line("Music", "NoInGameMusic"), 1_800_000_000.0);
    assert!(both(names(&mut h)), "the game's music switched off is the world too");
    // read at the app's start
    let mut h = fresh();
    h.catch_up(&[line("LoadGame", ""), line("Location", ""), line("Music", "MainMenu"), line("Music", "Exploration")]);
    assert!(both(names(&mut h)), "started after the menu was left: both windows");
    let mut h = fresh();
    h.catch_up(&[line("LoadGame", ""), line("Location", ""), line("Music", "MainMenu")]);
    assert!(names(&mut h).is_empty(), "started while the game is in its menu: nothing");
    let mut h = fresh();
    h.catch_up(&[line("Location", ""), line("Music", "CQCMenu")]);
    assert!(names(&mut h).is_empty(), "the arena's menu too");
    // a new session's first music is not enough while the game is still loading
    let mut h = fresh();
    h.catch_up(&[line("Fileheader", ""), line("Music", "NoTrack")]);
    assert!(names(&mut h).is_empty(), "a session that only started");
}
