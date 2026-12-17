use super::*;
use serde_json::json;
use std::io::Write;
use std::path::Path;

/// a made-up galaxy: neutron stars every 150 ly along x, plus one with a name of no usual shape
fn small_list(dir: &Path) -> PathBuf {
    let dump = dir.join("dump.json.gz");
    let mut w = flate2::write::GzEncoder::new(std::fs::File::create(&dump).unwrap(), flate2::Compression::fast());
    writeln!(w, "[").unwrap();
    for i in 1..=40u64 {
        let name = if i == 7 { "Jackson's Lighthouse".to_string() } else { format!("Test Sector AB-C d1-{i}") };
        writeln!(w, "{{\"id64\":{},\"name\":\"{name}\",\"mainStar\":\"Neutron Star\",\"coords\":{{\"x\":{},\"y\":0.03125,\"z\":-12.5}}}},", 1000 + i, i * 150).unwrap();
    }
    writeln!(w, "{{\"id64\":5,\"name\":\"Some Black Hole\",\"mainStar\":\"Black Hole\",\"coords\":{{\"x\":75,\"y\":0,\"z\":0}}}}").unwrap();
    writeln!(w, "]").unwrap();
    w.finish().unwrap();
    let out = dir.join("neutron.idx");
    let built = index::build_at_least(&dump, &out, 10, |_| true).unwrap();
    assert_eq!((built.stars, built.as_text), (40, 1));
    out
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gravitas-sling-{tag}-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    d
}

#[test]
fn a_list_keeps_names_places_and_ids_and_a_route_hops_along_it() {
    let dir = temp("route");
    let path = small_list(&dir);
    assert_eq!(index::stars_in(&path), Some(40));
    let dots = std::fs::read(index::dots_path(&path)).unwrap();
    assert_eq!(dots.len(), 40 * 4);
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!((base64(b"Ma").as_str(), base64(b"M").as_str()), ("TWE=", "TQ=="));
    let mut ix = index::Index::open(&path).unwrap();
    assert!(ix.has([150.0, 0.03125, -12.5], 1001).unwrap());
    assert!(!ix.has([150.0, 0.03125, -12.5], 9).unwrap());
    let c = ix.cell(index::cell_of(1050.0), index::cell_of(0.03125), index::cell_of(-12.5)).unwrap();
    let seven = c.iter().find(|s| s.id64 == 1007).unwrap();
    assert_eq!((ix.name(seven.name).as_str(), seven.pos()), ("Jackson's Lighthouse", [1050.0, 0.03125, -12.5]));
    let one = c.iter().find(|s| s.id64 == 1008).map(|s| ix.name(s.name));
    assert_eq!(one.as_deref(), Some("Test Sector AB-C d1-8"));
    // 40 ly of range, supercharged 160: one jump a star, straight would be 5 times as many
    let found = route::plan(&mut ix, &route::Ask { start: [0.0, 0.0, -12.5], start_boost: false, goal: [6010.0, 0.0, -12.5], range: 40.0, mult: 4.0, later: Vec::new(), beat: 0 }, || true).unwrap();
    assert!(found.jumps < 55, "{} jumps", found.jumps);
    assert!(found.legs.last().unwrap().star.is_none());
    assert!(found.legs.iter().filter(|l| l.star.is_some()).count() > 20);
    let _ = std::fs::remove_dir_all(dir);
}

/// The live look: planned with a short reach, flown with a longer one, the same way takes fewer jumps.
#[test]
fn a_longer_reach_shortens_the_route_on_the_way() {
    let dir = temp("live");
    let path = small_list(&dir);
    let mut ix = index::Index::open(&path).unwrap();
    // 40 ly of range, supercharged 160: a star every 150 ly, one jump each
    let found = route::plan(&mut ix, &route::Ask { start: [0.0, 0.0, -12.5], start_boost: false, goal: [6000.0, 0.03125, -12.5], range: 40.0, mult: 4.0, later: Vec::new(), beat: 0 }, || true).unwrap();
    let stops: Vec<Stop> = found.legs.iter().map(|l| Stop { name: String::new(), id64: l.star.map_or(1040, |s| s.id64), pos: Some(l.pos), jumps: l.jumps, dist: l.dist, neutron: l.star.is_some(), fill: 0.0 }).collect();
    let next = stops.iter().position(|s| s.pos.unwrap()[0] > 1500.0).unwrap();
    // at the stop before, the drive reaches about 90 ly: supercharged that is past two of the stars
    let drive = model::Drive { max_range: 90.0, unladen: 1000.0, booster: 10.5, power: 2.45, per_jump: 5.0 };
    let now = steer::Now { pos: stops[next - 1].pos.unwrap(), boost: true, fuel: 16.0, cargo: 0.0, drive, mult: 4.0, scale: 1.0 };
    let new = steer::shorten(&mut ix, &now, &stops, next).expect("a shorter way");
    let jumps = |s: &[Stop]| s[next..].iter().map(|s| s.jumps).sum::<u32>();
    assert!(jumps(&new) < jumps(&stops), "{} < {}", jumps(&new), jumps(&stops));
    assert_eq!(new[..next], stops[..next], "what is flown stays");
    assert_eq!(new.last().map(|s| s.id64), stops.last().map(|s| s.id64), "the destination stays");
    // no better way: the plan stays (the same short reach as it was planned with)
    let short = steer::Now { drive: model::Drive { max_range: 40.0, booster: 0.0, ..drive }, fuel: 5.0, ..now };
    assert!(steer::shorten(&mut ix, &short, &stops, next).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_list_is_refused_before_anything_is_read() {
    let dir = temp("bad");
    let path = small_list(&dir);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    std::fs::write(&path, &bytes).unwrap();
    assert!(index::Index::open(&path).is_err());
    std::fs::write(&path, b"not a list").unwrap();
    assert!(index::Index::open(&path).is_err());
    assert_eq!(index::stars_in(&path), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stars_that_fill_the_tank() {
    for c in ["K", "G", "B", "F", "O", "A", "M", "M_RedGiant", "K_OrangeGiant", "A_BlueWhiteSuperGiant"] {
        assert!(scoopable(c), "{c}");
    }
    for c in ["N", "DA", "L", "T", "Y", "TTS", "AeBe", "MS", "H", "SupermassiveBlackHole", "W", ""] {
        assert!(!scoopable(c), "{c}");
    }
}

#[test]
fn the_ship_from_a_loadout() {
    let v = json!({"event": "Loadout", "Ship": "Explorer_NX", "MaxJumpRange": 92.9, "UnladenMass": 1184.4, "FuelCapacity": {"Main": 256.0, "Reserve": 1.14},
        "Modules": [{"Slot": "FrameShiftDrive", "Item": "int_hyperdrive_overcharge_size8_class5_overchargebooster_mkii"}, {"Slot": "Slot01_Size8", "Item": "int_guardianfsdbooster_size5"}]});
    let s = ship_of(&v, 28.0);
    assert_eq!((s.kind.as_str(), s.mult, s.fuel_cap), ("explorer_nx", 6.0, 256.0));
    // a full tank and the cargo take light years off the best case
    assert!(s.range > 60.0 && s.range < 80.0, "{}", s.range);
    let v = json!({"Ship": "mandalay", "MaxJumpRange": 80.0, "UnladenMass": 300.0, "FuelCapacity": {"Main": 32.0, "Reserve": 0.5}, "Modules": [{"Slot": "FrameShiftDrive", "Item": "int_hyperdrive_overcharge_size5_class5"}]});
    let s = ship_of(&v, 0.0);
    assert_eq!(s.mult, 4.0);
    assert!(s.range >= 74.0 && s.range <= 78.0, "{}", s.range);
}

#[test]
fn spansh_files_are_read() {
    let csv = "\"System Name\",\"Distance To Arrival\",\"Distance Remaining\",\"Neutron Star\",\"Jumps\"\n\"Col 285 Sector VR-E b27-1\",\"0\",\"900\",\"No\",\"0\"\n\"Alpha, \"\"Beta\"\"\",\"450.5\",\"449.5\",\"Yes\",\"3\"\n\"Los\",\"449.5\",\"0\",\"No\",\"6\"\n";
    let r = parse_file(csv).unwrap();
    assert_eq!((r.from.as_str(), r.next, r.stops.len()), ("Col 285 Sector VR-E b27-1", 1, 3));
    assert_eq!((r.stops[1].name.as_str(), r.stops[1].jumps, r.stops[1].neutron, r.stops[1].dist), ("Alpha, \"Beta\"", 3, true, 450.5));
    let js = json!({"result": {"system_jumps": [{"system": "A", "id64": 1, "x": 0, "y": 0, "z": 0, "jumps": 0, "distance_jumped": 0, "neutron_star": false}, {"system": "B", "id64": 2, "x": 1, "y": 2, "z": 3, "jumps": 2, "distance_jumped": 150.0, "neutron_star": true}]}});
    let r = parse_file(&js.to_string()).unwrap();
    assert_eq!((r.stops[1].id64, r.stops[1].pos, r.stops[1].neutron), (2, Some([1.0, 2.0, 3.0]), true));
    for bad in ["", "hello", "a,b\n1,2", "{\"result\": {}}"] {
        assert!(parse_file(bad).is_none(), "{bad}");
    }
}

#[test]
fn a_saved_route_comes_back_as_it_was() {
    let r = Route { from: "A".into(), from_pos: Some([1.0, 2.0, 3.0]), next: 1, range: 77.0, mult: 6.0, stops: vec![Stop { name: "B".into(), id64: u64::MAX - 3, pos: Some([1.5, -2.0, 3.0]), jumps: 4, dist: 10.0, neutron: true, fill: 130.0 }, Stop { name: "C".into(), id64: 0, pos: None, jumps: 1, dist: 0.0, neutron: false, fill: 0.0 }] };
    let back = route_from_json(&route_to_json(&r)).unwrap();
    assert_eq!((back.from, back.next, back.stops), (r.from, r.next, r.stops));
}

#[test]
fn the_search_answer_must_be_the_asked_system() {
    let v = json!({"results": [{"name": "Sol Sector AB-C d1", "id64": 1, "x": 1, "y": 1, "z": 1}, {"name": "Sol", "id64": 10477373803u64, "x": 0, "y": 0, "z": 0}]});
    assert_eq!(pick_system(&v, "sol"), Some(("Sol".to_string(), 10477373803, [0.0, 0.0, 0.0])));
    assert_eq!(pick_system(&v, "So"), None);
}

fn flying() -> State {
    let mut st = State::default();
    st.ship.fuel_cap = 32.0;
    st.id64 = 1;
    st.fuel = Some(16.0);
    st.used = vec![4.0, 5.0];
    st.plotted = ["K", "T", "Y", "L", "T", "N"].iter().enumerate().map(|(i, c)| Hop { id64: 1 + i as u64, class: c.to_string() }).collect();
    st
}

#[test]
fn fuel_is_warned_about_before_it_runs_out() {
    let mut st = flying();
    // 3 jumps of fuel (16 / 5), no fuel star in the 5 ahead
    assert_eq!(hops_ahead(&st).len(), 5);
    let (pct, scoop, warn) = fuel_view(&st);
    assert_eq!((pct, scoop, warn), (Some(50.0), None, Some("sl.warn.stop")));
    st.class = "G".into();
    assert_eq!(fuel_view(&st).2, Some("sl.warn.here"));
    // a fuel star two jumps on: within reach
    st.plotted[2].class = "F".into();
    assert_eq!((fuel_view(&st).1, fuel_view(&st).2), (Some(2), None));
    st.fuel = Some(8.0);
    assert_eq!(fuel_view(&st).2, Some("sl.warn.here"));
    // nothing plotted: only the level speaks, at the player's percent (10) or one full jump, whichever is higher
    st.plotted.clear();
    st.class.clear();
    assert_eq!(fuel_view(&st).2, None, "8 of 32 t is over 10 percent and over the biggest jump seen");
    st.fuel = Some(4.9);
    assert_eq!(fuel_view(&st).2, Some("sl.warn.low"));
    st.fuel = Some(30.0);
    assert_eq!(fuel_view(&st).2, None);
}

#[test]
fn the_speed_counts_flying_and_leaves_breaks_out() {
    let mut st = State::default();
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    lap(&mut st, Some(1000.0), Some(200.0));
    assert!(speed(&st).is_none(), "one jump has no time yet");
    lap(&mut st, Some(1040.0), Some(200.0));
    assert!(speed(&st).is_none(), "one timed jump is not enough");
    lap(&mut st, Some(1100.0), Some(300.0));
    let (j, l) = speed(&st).unwrap();
    assert!(close(j, 72.0) && close(l, 18_000.0), "2 jumps, 500 ly in 100 s: {j} {l}");
    // an hour's break: that jump is left out, the next one counts again
    lap(&mut st, Some(4700.0), Some(100.0));
    assert_eq!(speed(&st).unwrap(), (j, l));
    lap(&mut st, Some(4750.0), Some(250.0));
    let (j, l) = speed(&st).unwrap();
    assert!(close(j, 72.0) && close(l, 18_000.0), "3 jumps, 750 ly in 150 s: {j} {l}");
    for i in 1..=40 {
        lap(&mut st, Some(4750.0 + 60.0 * i as f64), Some(100.0));
    }
    let (j, l) = speed(&st).unwrap();
    assert_eq!(st.laps.len(), SPEED_JUMPS);
    assert!(close(j, 60.0) && close(l, 6000.0), "only the last jumps: {j} {l}");
}

/// The whole way of a jump: the Journal's line, its time and distance, the speed. (There is no route, so the card is not armed
/// and the shared state this uses does not reach other tests.)
#[test]
fn the_speed_comes_from_the_journal_lines() {
    init(temp("speed"));
    let jump = |at: &str, ly: f64, live: bool| feed(&json!({"timestamp": at, "event": "FSDJump", "StarSystem": "A", "SystemAddress": 1, "StarPos": [0.0, 0.0, 0.0], "JumpDist": ly, "FuelUsed": 1.0, "FuelLevel": 20.0}), live);
    let now = || speed(STATE.lock().unwrap().as_ref().unwrap());
    // the past, read as the app starts
    jump("2026-11-06T19:00:00Z", 200.0, false);
    jump("2026-11-06T19:00:40Z", 200.0, false);
    jump("2026-11-06T19:01:40Z", 300.0, false);
    assert_eq!(now(), Some((72.0, 18000.0)));
    // a new session: what the one before flew is not shown
    feed(&json!({"timestamp": "2026-11-06T19:02:00Z", "event": "LoadGame", "FuelLevel": 32.0}), true);
    assert_eq!(now(), None);
    jump("2026-11-06T19:03:00Z", 100.0, true);
    jump("2026-11-06T19:04:00Z", 100.0, true);
    assert_eq!(now(), None, "one timed jump");
    jump("2026-11-06T19:05:00Z", 100.0, true);
    assert_eq!(now(), Some((60.0, 6000.0)));
}

#[test]
fn reaching_a_stop_moves_on_and_skipping_ahead_counts() {
    let mut st = State::default();
    let stop = |n: &str, id| Stop { name: n.into(), id64: id, pos: None, jumps: 1, dist: 0.0, neutron: false, fill: 0.0 };
    st.route = Some(Route { from: "x".into(), from_pos: None, next: 0, range: 0.0, mult: 0.0, stops: vec![stop("B", 2), stop("C", 0), stop("D", 4), stop("E", 5)] });
    st.id64 = 9;
    st.system = "Elsewhere".into();
    assert!(!arrive(&mut st));
    st.id64 = 2;
    st.system = "B".into();
    assert!(arrive(&mut st));
    assert_eq!(st.route.as_ref().unwrap().next, 1);
    assert!(!arrive(&mut st), "the same place twice");
    st.id64 = 4;
    st.system = "D".into();
    assert!(arrive(&mut st));
    assert_eq!(st.route.as_ref().unwrap().next, 3);
    st.id64 = 3;
    st.system = "c".into();
    assert!(!arrive(&mut st), "a stop behind does not turn the route back");
}

#[test]
fn the_card_draws_the_strip_the_legend_and_the_warning() {
    use crate::hud::pieces::Shape;
    let tr = crate::i18n::I18n::new("en");
    let mut m = card(&tr, true).unwrap();
    m["warn"] = json!("No fuel star in reach");
    let words = |m: &serde_json::Value| -> Vec<String> {
        crate::hud::pieces::draw(&tr, m, 0.0, 0.0, 1.0, "#ff7100", true).iter().filter_map(|p| match &p.shape { Shape::Text { s, .. } => Some(s.clone()), _ => None }).collect()
    };
    let w = words(&m);
    assert!(!w.iter().any(|t| t == "FUEL"), "the game shows the fuel itself: no fuel bar");
    for want in ["SLINGSHOT", "NO FUEL STAR IN REACH", "LY/H", "25,400", "JUMPS/H", "83", "N", "K"] {
        assert!(w.iter().any(|t| t == want), "{want} in {w:?}");
    }
    // a long strip is cut with a count, never drawn past the card
    m["strip"] = json!((0..30).map(|_| json!(["K", "fuel"])).collect::<Vec<_>>());
    assert!(words(&m).iter().any(|t| t.starts_with('+')));
    // every sl.* text the code asks for exists in English
    for t in words(&card(&tr, true).unwrap()) {
        assert!(!t.starts_with("SL."), "untranslated {t}");
    }
}

/// Pictures of the card to look at (PIC_OUT=<folder>, cargo test slingshot_card_picture -- --ignored)
#[test]
#[ignore]
fn slingshot_card_picture() {
    let Ok(dir) = std::env::var("PIC_OUT") else { return };
    for lang in ["en", "ru", "de"] {
        let tr = crate::i18n::I18n::new(lang);
        let mut a = card(&tr, true).unwrap();
        let mut warned = a.clone();
        warned["warn"] = json!(crate::dbcard::tx(&tr, "sl.warn.here", &[]));
        warned["note"] = json!(format!("{} · {}", crate::dbcard::tx(&tr, "sl.progress", &[("n", "12".into()), ("of", "48".into()), ("ly", "16,210".into())]), crate::dbcard::tx(&tr, "sl.sc.check", &[("n", "17".into())])));
        a["strip"] = serde_json::Value::Null;
        a["legend"] = serde_json::Value::Null;
        a["head"] = json!("Byoomao Fusion Sector AA-A b41-123");
        // the card while a run is timed: the clock first among the numbers
        let mut timed = card(&tr, true).unwrap();
        let mut tiles = vec![json!([crate::dbcard::tx(&tr, "sl.run.clock", &[]), "1:31:11", true])];
        tiles.extend(timed["tiles"].as_array().cloned().unwrap_or_default());
        timed["tiles"] = json!(tiles);
        for (i, m) in [card(&tr, true).unwrap(), warned, a, timed].iter().enumerate() {
            let cv = crate::hud::pieces::draw_canvas(&tr, m, 20.0, 20.0, 1.5, "#ff7100", true);
            let b = cv.bbox(0).unwrap();
            let pic = crate::hud::paint::picture(&cv.items, b, &[(b.0, b.1), (b.2, b.1), (b.2, b.3), (b.0, b.3)], 1.5, tr.font_fallback()).unwrap();
            let pm = tiny_skia::Pixmap::from_vec(pic.rgba, tiny_skia::IntSize::from_wh(pic.w, pic.h).unwrap()).unwrap();
            pm.save_png(Path::new(&dir).join(format!("sling_{lang}_{i}.png"))).unwrap();
        }
    }
}

/// A real flight against the engine. The flight is never part of the repo: SLING_EVENTS=<its Journal lines, one a line>,
/// SLING_FROM / SLING_TO=<timestamps>, SLING_LIST=<neutron.idx>, then
/// cargo test --release slingshot_replay -- --ignored --nocapture. Prints numbers only.
#[test]
#[ignore]
fn slingshot_replay() {
    use route::{dist, jumps_for, BOOST_MARGIN, STRAIGHT};
    let var = |k: &str| std::env::var(k).ok();
    let (Some(events), Some(list), Some(from), Some(to)) = (var("SLING_EVENTS"), var("SLING_LIST"), var("SLING_FROM"), var("SLING_TO")) else { return };
    // 1. the model against every jump flown
    let (mut ship, mut cargo, mut boost): (Option<Ship>, f64, f64) = (None, 0.0, 0.0);
    let (mut errs, mut ends, mut start_fuel) = (Vec::new(), Vec::new(), 0.0);
    for line in std::fs::read_to_string(&events).unwrap().lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let f = |k: &str| v.get(k).and_then(serde_json::Value::as_f64);
        let at = v["timestamp"].as_str().unwrap_or("").to_string();
        match v["event"].as_str().unwrap_or("") {
            "Loadout" => {
                let s = ship_of(&v, cargo);
                if s.drive.known() {
                    ship = Some(s);
                }
            }
            "Cargo" if v["Vessel"] != "SRV" => cargo = f("Count").unwrap_or(cargo),
            "JetConeBoost" => boost = f("BoostValue").unwrap_or(0.0),
            "FSDJump" => {
                if at >= from && at <= to {
                    let (Some(s), Some(pos)) = (ship.as_ref(), v.get("StarPos").and_then(pos_of)) else { continue };
                    let before = f("FuelLevel").unwrap() + f("FuelUsed").unwrap();
                    if ends.is_empty() {
                        start_fuel = before;
                    }
                    errs.push((s.drive.burn(f("JumpDist").unwrap(), boost.max(1.0), before, cargo) - f("FuelUsed").unwrap()).abs());
                    ends.push(pos);
                }
                boost = 0.0;
            }
            _ => {}
        }
    }
    let mut ship = ship.expect("a ship with a known drive");
    ship.cargo = cargo;
    ship.work_out_range();
    println!("model: {} jumps, fuel error mean {:.4} t, worst {:.4} t", errs.len(), errs.iter().sum::<f64>() / errs.len() as f64, errs.iter().cloned().fold(0.0, f64::max));
    println!("ship: range {} ly, x{}, drive per jump {} t, cargo {}, tank {} t, at the start {:.0} t", ship.range, ship.mult, ship.drive.per_jump, cargo, ship.fuel_cap, start_fuel);
    // 2. the plan, as the app makes it
    let (start, goal) = (ends[0], *ends.last().unwrap());
    let clock = std::time::Instant::now();
    let mut ix = index::Index::open(Path::new(&list)).unwrap();
    println!("list opened in {} ms", clock.elapsed().as_millis());
    let clock = std::time::Instant::now();
    let found = route::plan(&mut ix, &route::Ask { start, start_boost: false, goal, range: ship.range, mult: ship.mult, later: Vec::new(), beat: 0 }, || true).unwrap();
    println!("plan: {:.0} ly, {} stops, {} jumps, {} ms", dist(start, goal), found.legs.len(), found.jumps, clock.elapsed().as_millis());
    let planned: Vec<Stop> = found.legs.iter().map(|l| Stop { name: String::new(), id64: l.star.map_or(1, |s| s.id64), pos: Some(l.pos), jumps: l.jumps, dist: l.dist, neutron: l.star.is_some(), fill: 0.0 }).collect();
    // 3. flown: the plan as it is, and with the live look after every arrival (a fuel star is taken to sit 12 ly from the next stop)
    for (name, live, tank) in [("plan only, full tank", false, ship.fuel_cap), ("live, full tank", true, ship.fuel_cap), ("live, from 130 t", true, 130.0), ("live, from 60 t", true, 60.0)] {
        let mut stops = planned.clone();
        let (mut pos, mut boosted, mut fuel, mut next) = (start, false, tank, 0);
        let (mut jumps, mut fills, mut dry, mut slowest, mut spent) = (0, 0, 0, 0u128, 0u128);
        let mut looks = 0;
        while next < stops.len() {
            let now = steer::Now { pos, boost: boosted, fuel, cargo, drive: ship.drive, mult: ship.mult, scale: 1.0 };
            let floor = (0.10 * ship.fuel_cap).max(ship.drive.per_jump);
            if live {
                let clock = std::time::Instant::now();
                if let Some(s) = steer::shorten(&mut ix, &now, &stops, next) {
                    stops = s;
                }
                let ms = clock.elapsed().as_micros();
                (slowest, spent, looks) = (slowest.max(ms), spent + ms, looks + 1);
            }
            if !stops[next..].iter().enumerate().any(|(k, s)| s.fill > 0.0 && next + k + 1 < stops.len()) {
                if let Some(n) = steer::need(&now, &stops, next, ship.fuel_cap, floor) {
                    if n.at <= next + 1 {
                        let p = stops[next].pos.unwrap();
                        let star = steer::Fuel { name: String::new(), id64: 2, pos: [p[0] + 12.0, p[1], p[2]] };
                        if dist(pos, star.pos) <= now.first() {
                            stops = steer::with_fuel_stop(&now, &stops, next, &star, n.fill);
                        }
                    }
                }
            }
            let stop = stops[next].clone();
            let to = stop.pos.unwrap();
            let r = ship.drive.reach(fuel.max(ship.drive.per_jump), cargo);
            let first = if boosted { r * ship.mult * BOOST_MARGIN } else { r };
            let n = jumps_for(dist(pos, to), first, r * STRAIGHT);
            let burned = ship.drive.burn(dist(pos, to), if boosted { ship.mult } else { 1.0 }, fuel.max(ship.drive.per_jump), cargo).min(ship.drive.per_jump) + (n - 1) as f64 * ship.drive.per_jump;
            fuel -= burned;
            if fuel < 0.0 {
                dry += 1;
                fuel = 0.1;
            }
            jumps += n;
            if stop.fill > 0.0 {
                fills += 1;
                fuel = stop.fill;
            }
            (pos, boosted, next) = (to, stop.neutron, next + 1);
        }
        println!("{name}: {jumps} jumps, {fills} fuel stops, ran dry {dry}, arrived with {fuel:.0} t; looks {looks}, mean {:.1} ms, worst {:.1} ms", spent as f64 / looks.max(1) as f64 / 1000.0, slowest as f64 / 1000.0);
    }
}

/// The Speedrun clock changes once a second: painting only its part must give the very picture a whole repaint gives.
#[test]
fn the_clock_s_part_is_the_whole_picture_s() {
    let tr = crate::i18n::I18n::new("en");
    let card_at = |clock: &str| {
        let mut m = card(&tr, true).unwrap();
        let mut tiles = vec![json!(["TIME", clock, true])];
        tiles.extend(m["tiles"].as_array().cloned().unwrap_or_default());
        m["tiles"] = json!(tiles);
        m
    };
    // flat, bent, with the dark ground and without
    for (shape, bg, s) in [((0.0, 0, 100, 100), false, 1.0), ((0.0, 14, 100, 100), true, 1.5)] {
        let paint = |m: &serde_json::Value| crate::hud::place::paint(&tr, m, 3.0, 20.0, "#ff7100", shape, None, None, s, 1920.0, 1080.0, bg, 1.0, 190).unwrap().pic;
        let mut old = paint(&card_at("1:28:59"));
        let new = paint(&card_at("1:29:00"));
        assert_eq!((old.w, old.h), (new.w, new.h));
        assert!(old.rgba != new.rgba);
        let part = crate::hud::place::patch(&tr, &card_at("1:29:00"), 3.0, 20.0, "#ff7100", shape, None, None, s, 1920.0, 1080.0, bg, 1.0, 190).unwrap().pic;
        assert!((part.w * part.h) * 3 < new.w * new.h, "a small part: {}x{} of {}x{}", part.w, part.h, new.w, new.h);
        let mut bgra = vec![0u8; old.rgba.len()];
        assert!(crate::live::put_part(&mut old, &mut bgra, &part));
        let off = old.rgba.iter().zip(&new.rgba).filter(|(a, b)| a != b).count();
        assert_eq!(off, 0, "bytes that differ from a whole repaint (scale {s})");
    }
}

/// What a repaint of the clock costs (cargo test --release clock_cost -- --ignored --nocapture)
#[test]
#[ignore]
fn clock_cost() {
    let tr = crate::i18n::I18n::new("en");
    for s in [1.0, 1.5] {
        let (mut whole, mut part) = (Vec::new(), Vec::new());
        for i in 0..30 {
            let mut m = card(&tr, true).unwrap();
            let mut tiles = vec![json!(["TIME", speedrun::clock(3600.0 + i as f64), true])];
            tiles.extend(m["tiles"].as_array().cloned().unwrap_or_default());
            m["tiles"] = json!(tiles);
            let t = std::time::Instant::now();
            crate::hud::place::paint(&tr, &m, 3.0, 20.0, "#ff7100", (0.0, 0, 100, 100), None, None, s, 1920.0, 1080.0, true, 1.0, 190).unwrap();
            whole.push(t.elapsed().as_secs_f64() * 1000.0);
            let t = std::time::Instant::now();
            crate::hud::place::patch(&tr, &m, 3.0, 20.0, "#ff7100", (0.0, 0, 100, 100), None, None, s, 1920.0, 1080.0, true, 1.0, 190).unwrap();
            part.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let mean = |v: &[f64]| v.iter().skip(2).sum::<f64>() / (v.len() - 2) as f64;
        eprintln!("scale {s}: whole {:.1} ms, clock part {:.1} ms", mean(&whole), mean(&part));
    }
}

#[test]
fn a_name_is_found_whatever_its_capitals() {
    for (typed, usual) in [("SOL", "Sol"), ("colonia", "Colonia"), ("col 285 sector vr-e b27-1", "Col 285 Sector VR-E b27-1"), ("EOL PROU PT-O D7-10", "Eol Prou PT-O d7-10"), ("hip 19591", "HIP 19591"), ("sagittarius a*", "Sagittarius A*"), ("barnard's star", "Barnard's Star")] {
        assert_eq!(usual_spelling(typed), usual);
    }
    let star = |n: &str| json!({"name": n, "id64": 7, "x": 1.0, "y": 2.0, "z": 3.0});
    // both shapes Spansh answers in: the search's and the name list's
    for v in [json!({"results": [star("Sollaro"), star("Sol")]}), json!({"min_max": [star("Sol"), star("Sollaro")], "values": ["Sol", "Sollaro"]})] {
        assert_eq!(pick_system(&v, "SOL"), Some(("Sol".to_string(), 7, [1.0, 2.0, 3.0])));
        assert_eq!(pick_system(&v, "So"), None);
    }
    assert_eq!(clean_name("  Beagle   Point "), Some("Beagle Point".to_string()));
    assert_eq!((clean_name("  "), clean_name(&"x".repeat(61))), (None, None));
    let v = json!({"values": ["V1 Sagittarii", "Sagittarius A* B", "Far", "Sagittarius A*"]});
    assert_eq!(rank_names(&v, "sagittarius a*"), ["Sagittarius A*", "Sagittarius A* B", "V1 Sagittarii", "Far"]);
    let many: Vec<String> = (0..20).map(|i| format!("Sol {i}")).collect();
    assert_eq!(rank_names(&json!({"values": many}), "sol").len(), 8);
    assert!(names("so").is_empty(), "nothing is asked for under 3 letters");
}

#[test]
fn every_route_is_flown_against_the_clock() {
    let stop = |n: &str, id| Stop { name: n.into(), id64: id, pos: None, jumps: 1, dist: 0.0, neutron: false, fill: 0.0 };
    let route = |to: &str, id| Some(Route { from: "A".into(), from_pos: None, next: 0, range: 0.0, mult: 0.0, stops: vec![stop("B", 2), stop(to, id)] });
    let mut st = State { docked: true, system: "A".into(), ..State::default() };
    arm_run(&mut st);
    assert!(st.run.is_none(), "no route, no clock");
    st.route = route("Colonia", 9);
    arm_run(&mut st);
    let run = st.run.clone().unwrap();
    assert_eq!((run.from.as_str(), run.to.as_str(), run.to_id, run.from_dock, run.start), ("A", "Colonia", 9, true, 0.0));
    // under way, the same way planned again: the clock goes on
    st.run.as_mut().unwrap().start = 100.0;
    st.docked = false;
    st.route = route("colonia", 0);
    arm_run(&mut st);
    assert_eq!(st.run.as_ref().unwrap().start, 100.0);
    // somewhere else: a new clock that waits
    st.route = route("Sol", 1);
    arm_run(&mut st);
    let run = st.run.clone().unwrap();
    assert_eq!((run.to.as_str(), run.start, run.from_dock), ("Sol", 0.0, false));
    // a route already at its end has nothing to time
    st.route.as_mut().unwrap().next = 2;
    arm_run(&mut st);
    assert!(st.run.is_none());
}

/// Spansh itself: cargo test --release the_real_name_lookup -- --ignored --nocapture
#[test]
#[ignore]
fn the_real_name_lookup() {
    for typed in ["SOL", "sol", "Colonia", "COLONIA", "sagittarius a*", "col 285 sector vr-e b27-1", "barnard's star", "hip 19591", "beagle point"] {
        let found = find_system(typed);
        println!("{typed:32} {found:?}");
        assert!(found.is_ok_and(|s| s.0.eq_ignore_ascii_case(typed)), "{typed}");
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
    assert_eq!(find_system("Nowhere At All 12345"), Err("sl.err.unknown".to_string()));
    for typed in ["SOL", "coloni", "sagittarius a", "col 285 sector vr-e"] {
        let n = names(typed);
        println!("{typed:32} {n:?}");
        assert!(!n.is_empty() && n.len() <= 8, "{typed}");
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
}

/// The flight of 17 Dec 2026 (Burak's two screenshots): at a neutron star, supercharged, the next stop beyond one jump.
fn flight_of_17_dec(far: f64, jumps: u32) -> State {
    let drive = model::Drive { max_range: 92.971107, unladen: 1183.650024, booster: 10.5, power: 2.5025, per_jump: 6.8 };
    let mut st = State::default();
    st.ship = Ship { kind: "explorer_nx".into(), range: 78.0, mult: 6.0, fuel_cap: 256.0, cargo: 0.0, drive, ..Ship::default() };
    let stop = |n: &str, id, x: f64, jumps, dist| Stop { name: n.into(), id64: id, pos: Some([x, 0.0, 0.0]), jumps, dist, neutron: true, fill: 0.0 };
    st.route = Some(Route {
        from: "Here".into(), from_pos: Some([-470.0, 0.0, 0.0]), next: 1, range: 78.0, mult: 6.0,
        stops: vec![stop("Neutron Here", 10, 0.0, 1, 470.0), stop("Eorld Pri DV-Y e503", 11, far, jumps, far), stop("Eorld Pri OS-T d3-308", 12, far + 462.0, 1, 462.0)],
    });
    st.id64 = 10;
    st.system = "Neutron Here".into();
    st.pos = Some([0.0, 0.0, 0.0]);
    st.fuel = Some(218.0);
    st.boost = 6.0;
    st
}

fn via_of() -> via::Via {
    via::Via { name: "Leamuae EC-U d3-8286".into(), id64: 30, pos: [479.6, 0.0, 0.0], from: 10, to: 11, to_name: "Eorld Pri DV-Y e503".into() }
}

fn says(m: &Value, k: &str) -> String {
    m.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

#[test]
fn a_stop_beyond_one_jump_is_never_called_a_jump() {
    let tr = crate::i18n::I18n::new("en");
    let word = |k: &str| crate::dbcard::tx(&tr, k, &[]);
    for (far, jumps) in [(508.8, 2), (843.4, 6)] {
        let mut st = flight_of_17_dec(far, jumps);
        for target in [0, 11] {
            st.target = target;
            st.copied = "Eorld Pri DV-Y e503".into();
            let m = card_of(&tr, &st).unwrap();
            assert_eq!((says(&m, "line"), says(&m, "lineTone")), (word("sl.far.boost"), "amber".into()), "{far} target {target}");
        }
        // not supercharged yet: still a neutron star, still not "jump"
        st.boost = 0.0;
        assert_eq!(says(&card_of(&tr, &st).unwrap(), "line"), word("sl.far.boost"));
        assert!(short_of(&st), "a system on the way is asked for");
    }
    // the usual stop, one jump: as before
    let mut st = flight_of_17_dec(462.0, 1);
    st.target = 11;
    assert!(!short_of(&st));
    assert_eq!(says(&card_of(&tr, &st).unwrap(), "line"), word("sl.targeted"));
    st.boost = 0.0;
    assert_eq!(says(&card_of(&tr, &st).unwrap(), "line"), word("sl.sc.first"));
    // far, away from any neutron star: the game plots it
    let mut st = flight_of_17_dec(508.8, 7);
    (st.boost, st.id64, st.target) = (0.0, 99, 11);
    let m = card_of(&tr, &st).unwrap();
    assert_eq!((says(&m, "line"), says(&m, "head2")), (word("sl.far"), "7 jumps · 509 ly".to_string()));
    // the count agrees with the line: within one jump it says 1, whatever was planned; a planned 1 that is too far does not
    let st1 = { let mut s = flight_of_17_dec(470.0, 2); s.target = 11; s };
    assert_eq!(says(&card_of(&tr, &st1).unwrap(), "head2"), "1 jump · 470 ly");
    let mut st2 = flight_of_17_dec(508.8, 1);
    st2.target = 11;
    assert_eq!(says(&card_of(&tr, &st2).unwrap(), "head2"), "2 jumps · 509 ly");
}

#[test]
fn the_system_on_the_way_takes_the_cards_place() {
    let tr = crate::i18n::I18n::new("en");
    let word = |k: &str| crate::dbcard::tx(&tr, k, &[]);
    let mut st = flight_of_17_dec(843.4, 6);
    st.via = Some(via_of());
    assert_eq!(wanted(&st).as_deref(), Some("Leamuae EC-U d3-8286"));
    assert!(!short_of(&st), "asked once");
    st.copied = "Leamuae EC-U d3-8286".into();
    let m = card_of(&tr, &st).unwrap();
    assert_eq!(says(&m, "head"), "Leamuae EC-U d3-8286");
    assert_eq!(says(&m, "head2"), "1 jump · 480 ly");
    assert_eq!(says(&m, "line"), word("sl.via.copied"));
    assert_eq!(says(&m, "then"), "Then 5 jumps to Eorld Pri DV-Y e503");
    assert_eq!(m["badge"][0], json!(word("sl.via")));
    // targeted: now it can be jumped
    st.target = 30;
    assert_eq!(says(&card_of(&tr, &st).unwrap(), "line"), word("sl.targeted"));
    // plotted instead, the game without the supercharge: many short hops
    st.plotted = std::iter::once(Hop { id64: 10, class: "N".into() }).chain((0..6).map(|i| Hop { id64: if i == 5 { 30 } else { 100 + i }, class: "K".into() })).collect();
    let m = card_of(&tr, &st).unwrap();
    assert_eq!((says(&m, "line"), says(&m, "lineTone")), (word("sl.noplot"), "amber".into()));
    // there: the stop again, measured from here
    (st.plotted, st.via, st.boost, st.id64, st.pos) = (Vec::new(), None, 0.0, 30, Some([479.6, 0.0, 0.0]));
    st.system = "Leamuae EC-U d3-8286".into();
    st.target = 0;
    st.copied = "Eorld Pri DV-Y e503".into();
    let m = card_of(&tr, &st).unwrap();
    assert_eq!((says(&m, "head"), says(&m, "head2"), says(&m, "line")), ("Eorld Pri DV-Y e503".to_string(), "5 jumps · 364 ly".to_string(), word("sl.copied")));
    assert_eq!(m.get("then"), None);
}

/// The two places of 17 Dec against the real star list and Spansh (only a point and a distance go out):
/// GRAVITAS_STAR_LIST=<neutron.idx> cargo test --release slingshot_live_via -- --ignored --nocapture --test-threads=1
#[test]
#[ignore]
fn slingshot_live_via() {
    if std::env::var("GRAVITAS_STAR_LIST").is_err() {
        return;
    }
    let cases: [(&str, [f64; 3], &str, [f64; 3], u32); 2] = [
        ("Leamuae KI-J d9-5459", [420.28125, -857.625, 20239.21875], "Leamuae OS-T d3-5871", [415.09375, -969.53125, 19742.9375], 2),
        ("Leamuae QD-S d4-7090", [415.21875, -885.78125, 19819.0], "Eorld Pri DV-Y e503", [-416.0, -820.0, 19689.0], 6),
    ];
    for (from, pos, to, to_pos, jumps) in cases {
        let drive = model::Drive { max_range: 92.971107, unladen: 1183.650024, booster: 10.5, power: 2.5025, per_jump: 6.8 };
        let mut st = State::default();
        st.ship = Ship { range: 78.0, mult: 6.0, fuel_cap: 256.0, cargo: 0.0, drive, ..Ship::default() };
        // (the system's own id: asked from the list, at its place)
        let mut ix = index::Index::open(&index_path().unwrap()).unwrap();
        let id = ix.cell(index::cell_of(pos[0]), index::cell_of(pos[1]), index::cell_of(pos[2])).unwrap().iter().find(|s| route::dist(s.pos(), pos) < 0.1).map(|s| s.id64).expect("a neutron star there");
        st.route = Some(Route { from: from.into(), from_pos: Some(pos), next: 0, range: 78.0, mult: 6.0, stops: vec![Stop { name: to.into(), id64: 1, pos: Some(to_pos), jumps, dist: route::dist(pos, to_pos), neutron: true, fill: 0.0 }] });
        (st.id64, st.system, st.pos, st.fuel) = (id, from.into(), Some(pos), Some(218.0));
        *STATE.lock().unwrap() = Some(st);
        let found = find_via();
        let g = STATE.lock().unwrap();
        let v = g.as_ref().unwrap().via.clone();
        println!("{from} -> {to}: found {found}: {:?}", v.as_ref().map(|v| (v.name.clone(), route::dist(pos, v.pos).round(), route::dist(v.pos, to_pos).round())));
        assert!(found && v.is_some());
        let tr = crate::i18n::I18n::new("en");
        let m = card_of(&tr, g.as_ref().unwrap()).unwrap();
        println!("  card: {} | {} | {} | {}", says(&m, "head"), says(&m, "head2"), says(&m, "line"), says(&m, "then"));
    }
}

/// Every new state of the card, in the six languages (PIC_OUT=<folder>, cargo test slingshot_via_pictures -- --ignored)
#[test]
#[ignore]
fn slingshot_via_pictures() {
    let Ok(dir) = std::env::var("PIC_OUT") else { return };
    let z: f64 = std::env::var("PIC_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.5);
    for lang in ["en", "de", "es", "fr", "pt-br", "ru"] {
        let tr = crate::i18n::I18n::new(lang);
        let mut cards = Vec::new();
        let mut a = flight_of_17_dec(843.4, 6);
        a.target = 11;
        a.supercharges = 30;
        cards.push(card_of(&tr, &a).unwrap()); // too far, no system on the way
        a.via = Some(via_of());
        a.copied = "Leamuae EC-U d3-8286".into();
        a.target = 0;
        cards.push(card_of(&tr, &a).unwrap()); // the system on the way, copied
        a.plotted = vec![Hop { id64: 10, class: "N".into() }, Hop { id64: 100, class: "K".into() }, Hop { id64: 101, class: "M".into() }, Hop { id64: 30, class: "F".into() }];
        cards.push(card_of(&tr, &a).unwrap()); // plotted while supercharged
        let mut b = flight_of_17_dec(462.0, 1);
        (b.boost, b.target) = (0.0, 11);
        cards.push(card_of(&tr, &b).unwrap()); // supercharge first
        let s = &mut b.route.as_mut().unwrap().stops[1];
        (s.pos, s.dist, s.jumps, b.id64) = (Some([508.8, 0.0, 0.0]), 508.8, 7, 99);
        cards.push(card_of(&tr, &b).unwrap()); // too far, plot it
        for (i, m) in cards.iter().enumerate() {
            let cv = crate::hud::pieces::draw_canvas(&tr, m, 20.0, 20.0, z, "#ff7100", true);
            let bx = cv.bbox(0).unwrap();
            let pic = crate::hud::paint::picture(&cv.items, bx, &[(bx.0, bx.1), (bx.2, bx.1), (bx.2, bx.3), (bx.0, bx.3)], z, tr.font_fallback()).unwrap();
            let pm = tiny_skia::Pixmap::from_vec(pic.rgba, tiny_skia::IntSize::from_wh(pic.w, pic.h).unwrap()).unwrap();
            pm.save_png(Path::new(&dir).join(format!("via_{lang}_{i}.png"))).unwrap();
        }
    }
}

