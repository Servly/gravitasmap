//! Made-up answers only, nothing goes over the network.
use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gravitas_mining_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}
const NOW: i64 = 1_798_675_200; // 31 Dec 2026, 00:00 UTC
fn filters(q: Value) -> Value { ask::request(&q, NOW).unwrap().body.unwrap()["filters"].clone() }

#[test]
fn the_galactic_averages_come_from_the_market_opened_last() {
    let d = std::env::temp_dir().join(format!("gv-market-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut h = super::here::Here::default();
    h.look(&d);
    assert_eq!(h.json(0)["means"], serde_json::json!({}));
    std::fs::write(d.join("Market.json"), r#"{"Items":[{"Name":"$monazite_name;","MeanPrice":195083},{"Name":"$water_name;","MeanPrice":0}]}"#).unwrap();
    h.look(&d);
    assert_eq!(h.json(0)["means"], serde_json::json!({"monazite": 195083}));
    let rev = h.json(0)["rev"].as_u64().unwrap();
    h.look(&d);
    assert_eq!(h.json(rev)["same"], true, "the same file is not read again");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn a_sale_and_its_merits_and_the_hold() {
    let d = std::env::temp_dir().join(format!("gv-sale-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut h = super::here::Here::default();
    let sell = |t: &str, n: u64| serde_json::json!({"timestamp": t, "event": "MarketSell", "MarketID": 7, "Type": "alexandrite", "Count": n, "SellPrice": 268141, "TotalSale": 268141 * n});
    let gain = |t: &str, n: u64| serde_json::json!({"timestamp": t, "event": "PowerplayMerits", "MeritsGained": n, "TotalMerits": 1});
    h.take(&serde_json::json!({"timestamp": "2027-01-01T17:40:00Z", "event": "Docked", "MarketID": 7, "StationName": "Demo Port"}));
    h.take(&sell("2027-01-01T17:49:56Z", 1));
    assert!(h.json(0)["sale"]["merits"].is_null());
    h.take(&gain("2027-01-01T17:49:57Z", 201));
    let v = h.json(0);
    assert_eq!((&v["sale"]["merits"], &v["sale"]["code"], &v["sale"]["ms"], &v["dock"]["name"]), (&json!(201), &json!("alexandrite"), &json!(1798825796000u64), &json!("Demo Port")));
    h.take(&gain("2027-01-01T17:49:58Z", 180)); assert_eq!(h.json(0)["sale"]["merits"], 201, "the first line counts");
    // merits of something else: far too many for one tonne, or much later
    h.take(&sell("2027-01-01T18:00:00Z", 1)); h.take(&gain("2027-01-01T18:00:02Z", 9000)); assert!(h.json(0)["sale"]["merits"].is_null());
    h.take(&gain("2027-01-01T18:00:30Z", 201)); assert!(h.json(0)["sale"]["merits"].is_null());
    h.take(&serde_json::json!({"timestamp": "2027-01-01T18:01:00Z", "event": "Undocked"})); assert!(h.json(0)["dock"].is_null());
    // the hold: limpets are no cargo, the Rhino's own hold does not take its place, a half written file is left for the next look
    let put = |t: &str| std::fs::write(d.join("Cargo.json"), t).unwrap();
    put(r#"{"Vessel":"Ship","Inventory":[{"Name":"drones","Count":16},{"Name":"alexandrite","Count":521},{"Name":"alexandrite","Count":2,"Stolen":1}]}"#);
    h.look(&d); assert_eq!(h.json(0)["hold"], json!({"alexandrite": 523}));
    std::thread::sleep(std::time::Duration::from_millis(30)); put(r#"{"Vessel":"SRV","Inventory":[{"Name":"alexandrite","Count":3}]}"#); h.look(&d); assert_eq!(h.json(0)["hold"], json!({"alexandrite": 523}));
    std::thread::sleep(std::time::Duration::from_millis(30)); put(r#"{"Vessel":"Ship","Inven"#); h.look(&d); assert_eq!(h.json(0)["hold"], json!({"alexandrite": 523}));
    std::thread::sleep(std::time::Duration::from_millis(30)); put(r#"{"Vessel":"Ship","Inventory":[]}"#); h.look(&d); assert_eq!(h.json(0)["hold"], json!({}));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn buyers_question() {
    let r = ask::request(&json!({"kind": "buyers", "from": " Test  One ", "good": "Void Opals", "max": 20, "states": ["Unoccupied"], "power": "Li Yong-Rui"}), NOW).unwrap();
    assert_eq!(r.url, "https://spansh.co.uk/api/stations/search");
    let b = r.body.unwrap();
    assert_eq!(b["reference_system"], "Test One");
    assert_eq!(b["size"], 10);
    assert_eq!(b["sort"][0]["market_sell_price"][0]["name"], "Void Opal");
    let f = &b["filters"];
    assert_eq!(f["distance"], json!({"min": "0", "max": "20"}));
    assert_eq!(f["market"][0]["demand"]["value"][0], "500");
    assert_eq!(f["market_updated_at"]["value"], json!(["2026-12-01T00:00:00Z", "2027-01-02T00:00:00Z"]));
    assert_eq!(f["system_power_state"]["value"], json!(["Unoccupied"]));
    assert!(f.get("system_controlling_power").is_none(), "an unoccupied system has no controlling power");
    let types = f["type"]["value"].as_array().unwrap();
    assert!(types.contains(&json!("Dodec Starport")) && !types.iter().any(|t| t.as_str().unwrap().contains("Carrier")));
    assert!(filters(json!({"kind": "buyers", "from": "A", "good": "Iridium", "carriers": true}))["type"]["value"].as_array().unwrap().contains(&json!("Drake-Class Carrier")));
    // (a selling station shows a demand of 1)
    assert_eq!(filters(json!({"kind": "buyers", "from": "A", "good": "Iridium", "least": 0}))["market"][0]["demand"]["value"][0], "2");
}

#[test]
fn bodies_rings_power_questions() {
    let f = filters(json!({"kind": "bodies", "from": "A", "subs": ["Rocky body", "nonsense"], "volc": "magma", "max": 30, "states": ["Stronghold"], "power": "Aisling Duval"}));
    assert_eq!(f["subtype"]["value"], json!(["Rocky body"]));
    assert_eq!(f["volcanism_type"]["value"].as_array().unwrap().len(), 6);
    assert_eq!(f["is_landable"]["value"], true);
    assert_eq!(f["system_controlling_power"]["value"], json!(["Aisling Duval"]));
    assert!(f.get("signals").is_none(), "a body whose locations nobody counted must not vanish");
    let f = filters(json!({"kind": "rings", "from": "A", "good": "Platinum", "types": ["Metallic"], "spots": true, "reserves": ["Pristine", "x"], "systems": ["X", "Y"]}));
    assert_eq!((&f["rings"], &f["reserve_level"]["value"]), (&json!([{"type": "Metallic"}]), &json!(["Pristine"])), "the type and the hotspot together");
    assert_eq!(f["ring_signals"][0]["name"], "Platinum");
    assert_eq!(f["system_name"]["value"], json!(["X", "Y"]));
    assert!(f.get("distance").is_none());
    let f = filters(json!({"kind": "rings", "from": "A", "good": "Gold", "types": ["Metallic"]}));
    assert!(f["rings"] == json!([{"type": "Metallic"}]) && f.get("ring_signals").is_none());
    for t in [json!([]), json!(["Metallic", "Metal Rich"])] { assert!(ask::request(&json!({"kind": "rings", "from": "A", "good": "Gold", "types": t}), NOW).is_none(), "two types in one filter mean a body with both"); }
    let f = filters(json!({"kind": "rings", "all": true, "from": "A", "states": ["Fortified"], "power": "Aisling Duval"}));
    assert!(f["reserve_level"]["value"].as_array().unwrap().len() == 5 && f.get("rings").is_none(), "every body with rings");
    assert_eq!(filters(json!({"kind": "buyers", "from": "A", "good": "Iridium", "large": true}))["has_large_pad"]["value"], true);
    let f = filters(json!({"kind": "power", "from": "A", "states": ["Fortified"], "power": "Aisling Duval", "others": true}));
    assert_eq!(f["controlling_power"]["value"].as_array().unwrap().len(), 11);
    assert!(f.get("distance").is_none(), "the nearest one may be anywhere");
    for q in [json!({"kind": "buyers", "from": "A"}), json!({"kind": "buyers", "good": "Gold"}), json!({"kind": "bodies", "from": "A", "subs": ["x"]}), json!({"kind": "power", "from": "A", "states": ["Fortified"], "power": "Nobody"}), json!({"kind": "x", "from": "A"}), json!({"kind": "buyers", "from": "a\"}{", "good": "Gold"})] { assert!(ask::request(&q, NOW).is_none(), "{q}"); }
}

fn dump() -> Value {
    json!({"system": {"name": "Test One", "id64": 77, "coords": {"x": 1.5, "y": 2, "z": -3}, "controllingPower": "Aisling Duval", "powerState": "Fortified", "powers": ["Aisling Duval"], "date": "2026-12-30 10:00:00+00",
        "stations": [{"name": "High Dock", "id": 1, "type": "Coriolis Starport", "distanceToArrival": 123.456789, "landingPads": {"large": 4, "medium": 2, "small": 1}, "market": {"updateTime": "2026-12-30", "commodities": [
            {"name": "Void Opal", "symbol": "Opal", "category": "Minerals", "demand": 900, "sellPrice": 5000, "supply": 0}, {"name": "Tea", "symbol": "Tea", "category": "Foods", "demand": 5, "sellPrice": 9, "supply": 0}]}}],
        "bodies": [{"name": "Test One", "type": "Star", "bodyId": 0},
            {"name": "Test One 1", "type": "Planet", "subType": "Rocky body", "bodyId": 3, "isLandable": true, "volcanismType": "Rocky Magma", "distanceToArrival": 50.0, "signals": {"signals": {"$PlanetaryMiningLocation_Name;": 7}, "updateTime": "2026-12-01"},
             "stations": [{"name": "Ground Port", "id": 2, "type": "Planetary Port", "landingPads": {"medium": 1}}]},
            {"name": "Test One 2", "type": "Planet", "subType": "Icy body", "bodyId": 4, "reserveLevel": "Pristine", "rings": [{"name": "Test One 2 A Ring", "type": "Icy"}, {"name": "Test One 2 B Ring", "type": "Icy", "signals": {"signals": {"Opal": 2}, "updateTime": "2026-11-01"}}]}]}})
}

#[test]
fn dump_is_cut() {
    let v = cut::system(&dump()).unwrap();
    assert_eq!((v["id"].as_u64(), v["power"].as_str(), v["state"].as_str()), (Some(77), Some("Aisling Duval"), Some("Fortified")));
    assert_eq!(v["stations"][0]["goods"], json!([["Opal", 5000, 900, 0]]), "food is not mined");
    assert_eq!(v["stations"][0]["pad"], "L");
    assert_eq!((v["stations"][1]["body"].as_str(), v["stations"][1]["pad"].as_str()), (Some("Test One 1"), Some("M")));
    assert_eq!((&v["stations"][0]["surface"], &v["stations"][1]["surface"]), (&json!(false), &json!(true)));
    assert_eq!(v["stations"][1]["goods"], Value::Null, "no market known is not an empty market");
    assert_eq!(v["bodies"].as_array().unwrap().len(), 2);
    assert_eq!(v["bodies"][1]["rings"][0]["signals"], Value::Null, "never probed stays not known");
    assert!(cut::system(&json!({"error": "x"})).is_none());
}

#[test]
fn searches_are_cut() {
    let row = |n: &str, sig: Value| json!({"name": n, "system_name": "S", "system_id64": 5, "distance": 3.0, "system_power_state": "Exploited", "type": "Planet", "subtype": "Icy body", "reserve_level": "Pristine", "rings": [{"name": format!("{n} A Ring"), "type": "Icy", "signals": sig, "signals_updated_at": "2026-12-01"}]});
    let v = json!({"count": 3, "results": [row("a", json!([{"name": "Void Opal", "count": 2}])), row("b", json!([{"name": "Tritium", "count": 9}])), row("c", Value::Null)]});
    let c = cut::bodies(&v, Some(("Icy", Some("Opal")))).unwrap();
    assert_eq!(c["rows"].as_array().unwrap().len(), 1, "a ring without the good is left out, whatever the search said");
    assert_eq!(c["rows"][0]["rings"][0]["signals"], json!({"signals": {"Opal": 2}, "updateTime": "2026-12-01"}));
    assert_eq!((&c["count"], &c["got"]), (&json!(3), &json!(3)), "how many rows there were stays known");
    // (Spansh answers about the body: the type of one ring, the hotspot of another)
    let two = json!({"count": 1, "results": [{"name": "d", "system_name": "S", "rings": [{"name": "d A Ring", "type": "Metallic"}, {"name": "d B Ring", "type": "Metal Rich", "signals": [{"name": "Platinum", "count": 1}]}]}]});
    assert_eq!(cut::bodies(&two, Some(("Metallic", Some("Platinum")))).unwrap()["rows"], json!([]), "the same ring must have both");
    assert_eq!(cut::bodies(&two, Some(("Metallic", None))).unwrap()["rows"].as_array().unwrap().len(), 1);
    let all = cut::bodies(&v, None).unwrap();
    assert_eq!(all["rows"][2]["rings"][0]["signals"], Value::Null);
    assert!(all["rows"][0].get("signals").is_none(), "locations nobody counted are not a zero");
    let s = cut::stations(&json!({"count": 1, "results": [{"name": "P", "system_name": "S", "system_id64": 5, "distance": 1.0, "system_power_state": "Unoccupied", "system_power": ["Li Yong-Rui"], "medium_pads": 1, "is_planetary": true, "market": [{"commodity": "Low Temperature Diamonds", "category": "Minerals", "demand": 10, "sell_price": 7, "supply": 0}]}]})).unwrap();
    assert_eq!((&s["rows"][0]["goods"], &s["rows"][0]["power"]), (&json!([["LowTemperatureDiamond", 7, 10, 0]]), &Value::Null));
    assert_eq!(s["rows"][0]["surface"], true);
    assert!(cut::stations(&json!({"error": "Invalid request"})).is_none());
}

/// `down` switches the made-up Spansh off.
fn net_of(dir: Option<PathBuf>, apart: u64) -> (net::Net, Arc<AtomicUsize>, Arc<AtomicBool>) {
    let (n, down) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (n2, d2) = (n.clone(), down.clone());
    (net::Net::new(Box::new(move |r| { n2.fetch_add(1, SeqCst); if d2.load(SeqCst) { return Err(net::Fail::Down); } if r.url.ends_with("/404") { return Err(net::Fail::Unknown); } Ok(if r.url.contains("system_names") { json!({"min_max": [{"name": "Test Onedin", "id64": 5}, {"name": "Test One", "id64": 77}]}) } else { dump() }) }), dir, Duration::from_millis(apart)), n, down)
}

#[test]
fn one_request_then_the_kept_answer() {
    let d = temp("net");
    let (n, asked, down) = net_of(Some(d.clone()), 0);
    let a = ask::system(&n, "test one", 0, false, 0);
    assert_eq!((a["ok"].as_bool(), a["old"].as_bool(), a["v"]["name"].as_str()), (Some(true), Some(false), Some("Test One")));
    assert_eq!(asked.load(SeqCst), 2, "the number, then the page");
    ask::system(&n, "Test One", 77, false, 0);
    assert_eq!(asked.load(SeqCst), 2, "kept");
    down.store(true, SeqCst);
    let a = ask::system(&n, "Test One", 77, true, 0);
    assert_eq!((asked.load(SeqCst), a["old"].as_bool(), a["v"]["id"].as_u64()), (3, Some(true), Some(77)), "the last answer, said to be old");
    assert_eq!(ask::system(&n, "Other", 9, false, 0)["err"], "down");
    assert_eq!(ask::system(&n, "Other", 9, false, 0)["err"], "down");
    assert_eq!(asked.load(SeqCst), 4, "not asked again at once");
    // the file: read by the next start, names are not in it
    let (n2, asked2, _) = net_of(Some(d.clone()), 0);
    assert_eq!(ask::system(&n2, "Test One", 77, false, 0)["v"]["id"], 77);
    assert_eq!(asked2.load(SeqCst), 0);
    assert!(!fs::read_to_string(d.join(net::FILE)).unwrap().contains("Onedin"));
    assert_eq!(ask::system(&n2, "Gone", 404, false, 0)["err"], "unknown");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn requests_stay_apart_and_few_are_kept() {
    let (n, asked, _) = net_of(None, 60);
    let t = Instant::now();
    for i in 1..=3 { ask::system(&n, "x", i, false, 0); }
    assert!(t.elapsed() >= Duration::from_millis(120), "{:?}", t.elapsed());
    let (n, asked2, _) = net_of(None, 0);
    for i in 1..=(net::KEEP as u64 + 1) { ask::system(&n, "x", 1000 + i, false, 0); }
    ask::system(&n, "x", 1001, false, 0);
    assert_eq!((asked.load(SeqCst), asked2.load(SeqCst)), (3, net::KEEP + 2), "the oldest had gone");
}

#[test]
fn names_best_first() {
    let (n, asked, _) = net_of(None, 0);
    assert_eq!(ask::names(&n, "test one", 0)[0], ("Test One".to_string(), 77));
    assert!(ask::names(&n, "te", 0).is_empty());
    assert_eq!(asked.load(SeqCst), 1);
}

/// The page was left: what waits its turn does not start, the next question does.
#[test]
fn stopped_questions_start_nothing() {
    let (n, asked, _) = net_of(None, 300);
    let n = Arc::new(n);
    ask::system(&n, "x", 1, false, 10);
    let n2 = n.clone();
    let h = std::thread::spawn(move || (ask::system(&n2, "x", 2, false, 10), ask::system(&n2, "Test One", 0, false, 10)));
    std::thread::sleep(Duration::from_millis(80));
    n.stop(10);
    let (a, b) = h.join().unwrap();
    assert_eq!((&a["err"], &b["err"], asked.load(SeqCst)), (&json!("stop"), &json!("stop"), 1));
    assert_eq!((ask::system(&n, "x", 3, false, 11)["ok"].as_bool(), ask::system(&n, "x", 4, false, 0)["ok"].as_bool()), (Some(true), Some(true)));
}

/// Names that hang while the player types do not hold up the button. The two lines share the pace.
#[test]
fn a_button_never_waits_for_names() {
    let n = Arc::new(net::Net::new(Box::new(|r| { if r.quick { std::thread::sleep(Duration::from_millis(900)); } Ok(dump()) }), None, Duration::from_millis(50)));
    let n2 = n.clone();
    let h = std::thread::spawn(move || { ask::names(&n2, "test", 0); });
    std::thread::sleep(Duration::from_millis(100));
    let t = Instant::now();
    assert_eq!(ask::system(&n, "Test One", 77, false, 0)["ok"], true);
    assert!(t.elapsed() < Duration::from_millis(600), "{:?}", t.elapsed());
    h.join().unwrap();
}

/// The page's copy of the players' tables is the site's file.
#[test]
fn one_table_for_both() {
    let n = |s: &str| s.replace("\r\n", "\n");
    assert!(n(include_str!("../../../src/minetable.js")) == n(include_str!("../../../../src/lazy/minetable.js")), "copy src/lazy/minetable.js to app/src/minetable.js");
}

fn line(ev: &str, rest: Value) -> String {
    let r = rest.to_string();
    format!("{{ \"timestamp\":\"2026-12-31T10:00:00Z\", \"event\":\"{ev}\", {}\n", &r[1..])
}

#[test]
fn journal_now() {
    let d = temp("here");
    let p = d.join("Journal.2026-12-31T100000.01.log");
    let ring = |n: u64| line("SAASignalsFound", json!({"BodyName": "Test One 2 A Ring", "SystemAddress": 77, "Signals": [{"Type": "Platinum", "Count": n}, {"Type": "LowTemperatureDiamond", "Count": 1}]}));
    let mut t = line("Commander", json!({"Name": "Tester"})) + &line("Powerplay", json!({"Power": "Aisling Duval"}))
        + &line("FSDJump", json!({"StarSystem": "Test One", "SystemAddress": 77, "StarPos": [1.0, 2.0, 3.0], "ControllingPower": "Aisling Duval", "PowerplayState": "Stronghold"}))
        + &line("Scan", json!({"BodyName": "Test One 2", "BodyID": 4, "SystemAddress": 77, "PlanetClass": "Icy body", "Landable": false, "ReserveLevel": "PristineResources", "Rings": [{"Name": "Test One 2 A Ring", "RingClass": "eRingClass_MetalRich"}, {"Name": "Test One A Belt", "RingClass": "eRingClass_Rocky"}]}));
    fs::write(&p, &t).unwrap();
    let mut h = here::Here::default();
    h.look(&d);
    let a = h.json(0);
    assert_eq!((a["power"].as_str(), a["sys"]["state"].as_str(), a["sys"]["id"].as_u64()), (Some("Aisling Duval"), Some("Stronghold"), Some(77)));
    assert_eq!(a["rings"].as_array().unwrap().len(), 1, "a belt is not a ring");
    assert_eq!((a["rings"][0]["type"].as_str(), a["rings"][0]["reserve"].as_str(), a["rings"][0].get("signals")), (Some("Metal Rich"), Some("Pristine"), None));
    let rev = a["rev"].as_u64().unwrap();
    h.look(&d);
    assert_eq!(h.json(rev)["same"], true);
    // a line still being written waits
    let new = ring(3);
    fs::write(&p, t.clone() + &new[..new.len() - 20]).unwrap();
    h.look(&d);
    assert_eq!(h.json(rev)["same"], true);
    t += &new;
    fs::write(&p, &t).unwrap();
    h.look(&d);
    let a = h.json(rev);
    assert_eq!(a["rings"][0]["signals"]["signals"], json!({"Platinum": 3, "LowTemperatureDiamond": 1}));
    // the game was started again: a new file, the ring stays known
    fs::write(d.join("Journal.2026-12-31T120000.01.log"), line("Commander", json!({"Name": "Tester"})) + &line("Location", json!({"StarSystem": "Test Two", "SystemAddress": 78, "StarPos": [0, 0, 0]}))).unwrap();
    h.look(&d);
    let a = h.json(0);
    assert_eq!((a["sys"]["name"].as_str(), a["bodies"].as_array().unwrap().len(), a["rings"].as_array().unwrap().len()), (Some("Test Two"), 0, 1));
    assert_eq!(a["sys"]["state"], Value::Null);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn only_the_newest_of_the_waiting_names_is_asked() {
    // (Spansh answers when the test says so)
    let (open, asked) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::<String>::new())));
    let (o, a) = (open.clone(), asked.clone());
    let n = Arc::new(net::Net::new(Box::new(move |r| {
        a.lock().unwrap().push(r.url.rsplit('=').next().unwrap_or("").to_string());
        if r.quick { while !o.load(SeqCst) { std::thread::sleep(Duration::from_millis(2)); } }
        Ok(json!({"min_max": [{"name": "Test One", "id64": 7}], "count": 0, "results": []}))
    }), None, Duration::from_millis(1)));
    let ask = |t: &'static str, no: u64| { let n = n.clone(); std::thread::spawn(move || (ask::names(&n, t, no), Instant::now())) };
    let pause = || std::thread::sleep(Duration::from_millis(40));
    let first = ask("test", 11); pause();
    let old: Vec<_> = ["testa", "testb"].map(|t| { let h = ask(t, 12); pause(); h }).into_iter().collect();
    let last = ask("testc", 14); pause();
    // a button is not in their line, and typing after it does not end its question
    let id = ask::system(&n, "Test One", 0, false, 3);
    assert_ne!(id["err"], "stop", "{id}");
    let gone: Vec<bool> = old.iter().map(|h| h.is_finished()).collect();
    open.store(true, SeqCst);
    assert_eq!(first.join().unwrap().0, [("Test One".to_string(), 7)], "the one that runs is not cut off");
    assert_eq!(last.join().unwrap().0.len(), 1);
    for h in old { assert!(h.join().unwrap().0.is_empty()); }
    assert_eq!(gone, [true, true], "an older one that waits gives up at once");
    assert_eq!(asked.lock().unwrap().iter().filter(|u| u.starts_with("test")).collect::<Vec<_>>(), ["test", "testc"]);
}

/// Second Screen: its page asks through the same client and takes nothing from this PC's own page.
#[test]
fn a_second_screen_asks_beside_this_pc_not_instead_of_it() {
    use net::{Req, FAR};
    let (d, open, order) = (temp("far"), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::<String>::new())));
    let (o, a) = (open.clone(), order.clone());
    let n = Arc::new(net::Net::new(Box::new(move |r: &Req| { a.lock().unwrap().push(r.url.clone()); while !o.load(SeqCst) { std::thread::sleep(Duration::from_millis(2)); } Ok(json!({"a": r.url})) }), Some(d.clone()), Duration::from_millis(1)));
    let go = |k: String, quick: bool, no: u64| { let n = n.clone(); let h = std::thread::spawn(move || n.ask(&k, &Req { url: k.clone(), body: None, quick }, false, no, |v| Some(v.clone()))["err"].clone()); std::thread::sleep(Duration::from_millis(40)); h };
    // names: an old one runs, this PC's waits, the screen types: this PC's stays and goes first. A button the same
    let h = [go("n old".into(), true, 1), go("n far".into(), true, FAR + 1), go("n here".into(), true, 2), go("n far2".into(), true, FAR + 2), go("s1".into(), false, FAR + 3), go("s2".into(), false, FAR + 4), go("s here".into(), false, 3)];
    open.store(true, SeqCst);
    let errs: Vec<_> = h.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(errs.iter().map(|e| e == "stop").collect::<Vec<_>>(), [false, true, false, false, false, false, false]);
    let at = |k: &str| order.lock().unwrap().iter().position(|x| x == k).unwrap();
    assert!(at("n here") < at("n far2") && at("s here") < at("s2"), "{:?}", order.lock().unwrap());
    // its answers push nothing out, and are not in the file
    for i in 0..60 { assert!(go_now(&n, &format!("s far {i}"), FAR + 10).is_null()); }
    let calls = order.lock().unwrap().len();
    assert!(go_now(&n, "s here", 4).is_null() && go_now(&n, "s far 59", FAR + 11).is_null());
    assert_eq!(order.lock().unwrap().len(), calls, "both are still kept");
    let f = fs::read_to_string(d.join(net::FILE)).unwrap();
    assert!(f.contains("s here") && !f.contains("s far") && !f.contains("\"s2\""), "{f}");
    let _ = fs::remove_dir_all(&d);
}
fn go_now(n: &net::Net, k: &str, no: u64) -> Value { n.ask(k, &net::Req { url: k.into(), body: None, quick: false }, false, no, |v| Some(v.clone()))["err"].clone() }

#[test]
fn a_waiting_name_ends_when_the_page_is_left() {
    let open = Arc::new(AtomicBool::new(false));
    let o = open.clone();
    let n = Arc::new(net::Net::new(Box::new(move |_| { while !o.load(SeqCst) { std::thread::sleep(Duration::from_millis(2)); } Ok(json!({"min_max": []})) }), None, Duration::from_millis(1)));
    let h: Vec<_> = ["test", "testa"].map(|t| { let n = n.clone(); let h = std::thread::spawn(move || ask::names(&n, t, 5)); std::thread::sleep(Duration::from_millis(40)); h }).into_iter().collect();
    n.stop(5);
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(h.iter().map(|h| h.is_finished()).collect::<Vec<_>>(), [false, true]);
    open.store(true, SeqCst);
    for h in h { h.join().unwrap(); }
}

/// More questions that wait than the pool has threads of its own: a command of another page still runs.
#[test]
fn waiting_for_spansh_holds_up_no_other_page() {
    let open = Arc::new(AtomicBool::new(false));
    let all: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |n| n.get()) + 2).map(|_| {
        let o = open.clone();
        tauri::async_runtime::spawn(off(move || { while !o.load(SeqCst) { std::thread::sleep(Duration::from_millis(2)); } json!(1) }))
    }).collect();
    std::thread::sleep(Duration::from_millis(50));
    let (tx, rx) = std::sync::mpsc::channel();
    tauri::async_runtime::spawn(async move { let _ = tx.send(()); });
    let free = rx.recv_timeout(Duration::from_secs(2)).is_ok();
    open.store(true, SeqCst);
    for h in all { assert_eq!(tauri::async_runtime::block_on(h).unwrap(), json!(1)); }
    assert!(free);
    assert_eq!(tauri::async_runtime::block_on(off(|| panic!("made up"))), Value::Null, "a panic is an empty answer, not one that never comes");
}
