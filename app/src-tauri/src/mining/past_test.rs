//! A made-up Journal library with made-up lines.
use super::*;
use std::sync::atomic::AtomicUsize;

#[derive(Default)]
struct Fake { files: Mutex<Vec<(String, Vec<String>)>>, off: AtomicBool, reads: AtomicUsize, /// 1: this Journal cannot be read now, 2: reading it panics
    ill: AtomicUsize }
fn ev(l: &str) -> String { serde_json::from_str::<Value>(l).map(|v| s(&v, "event")).unwrap_or_default() }
impl Library for Fake {
    fn dir(&self, _rev: Option<u64>) -> Value {
        if self.off.load(SeqCst) { return json!({"enabled": false}); }
        let g = lock(&self.files);
        let mut kinds: Vec<String> = Vec::new();
        let mut k = Vec::new();
        for (_, ls) in g.iter() { let mut c: Vec<u64> = Vec::new(); for l in ls { let e = ev(l); let i = kinds.iter().position(|x| *x == e).unwrap_or_else(|| { kinds.push(e); kinds.len() - 1 }); c.push(i as u64); c.push(1); } k.push(c); }
        json!({"enabled": true, "rev": 1, "done": 1, "total": 1, "lib": {"kinds": kinds, "n": g.iter().map(|f| &f.0).collect::<Vec<_>>(), "sz": g.iter().map(|f| f.1.len()).collect::<Vec<_>>(), "k": k}})
    }
    fn since(&self, name: &str, have: u64, known: u64) -> Value {
        self.reads.fetch_add(1, SeqCst);
        match self.ill.load(SeqCst) { 1 => return json!({"ok": false}), 2 => panic!("made up: a reader that panics"), _ => {} }
        let g = lock(&self.files);
        let Some(f) = g.iter().find(|f| f.0 == name) else { return json!({"ok": false}) };
        let n = f.1.len() as u64;
        if have == n && known == n { return json!({"ok": true, "same": true}); }
        let from = have.saturating_sub(1);
        let mut kt: Vec<String> = Vec::new();
        let k: Vec<usize> = f.1[from as usize..].iter().map(|l| { let e = ev(l); kt.iter().position(|x| *x == e).unwrap_or_else(|| { kt.push(e); kt.len() - 1 }) }).collect();
        json!({"ok": true, "from": from, "n": n, "size": n, "kt": kt, "k": k})
    }
    fn lines_at(&self, name: &str, ns: &[u64]) -> Value {
        assert!(ns.len() <= 200);
        let g = lock(&self.files);
        let f = &g.iter().find(|f| f.0 == name).unwrap().1;
        json!({"ok": true, "rows": ns.iter().map(|n| { let l = &f[*n as usize]; json!([n, if l.contains("FSDJump") { Value::Null } else { json!(l) }, l.len()]) }).collect::<Vec<_>>()})
    }
    fn line(&self, name: &str, n: u64) -> Value { json!({"ok": true, "text": lock(&self.files).iter().find(|f| f.0 == name).unwrap().1[n as usize]}) }
}
fn l(t: u32, e: &str, mut v: Value) -> String { v["event"] = json!(e); v["timestamp"] = json!(format!("2026-12-01T10:{t:02}:00Z")); v.to_string() }
fn mined(t: u32, g: &str) -> String { l(t, "MiningRefined", json!({"Type": format!("${g}_name;")})) }
fn wait(p: &Past) -> Value { for _ in 0..400 { let a = p.look(0); if a["run"] == json!(false) && a["enabled"] == json!(true) { let b = p.look(0); if b["run"] == json!(false) { return b; } } std::thread::sleep(Duration::from_millis(10)); } panic!("never done") }

fn story() -> Vec<String> {
    let mut v = vec![l(0, "Commander", json!({"Name": "Tester"})), l(1, "FSDJump", json!({"StarSystem": "Alpha", "Body": "Alpha A", "BodyType": "Star"})), l(2, "ApproachBody", json!({"Body": "Alpha 1"})),
        l(3, "Touchdown", json!({"Body": "Alpha 1", "Latitude": 1.5, "Longitude": -2.5, "NearestDestination": "$SAA_Unknown_Signal:#type=$PlanetaryMiningLocation_Name;:#index=7;"})), l(4, "LaunchSRV", json!({"SRVType": "mev_rhino"}))];
    v.extend((0..250).map(|_| mined(5, "iridium")));
    v.extend([l(6, "LeaveBody", json!({})), l(7, "FSDJump", json!({"StarSystem": "Beta"})), l(8, "SupercruiseExit", json!({"Body": "Beta 2 A Ring", "BodyType": "PlanetaryRing"})), l(9, "SAASignalsFound", json!({"BodyName": "Beta 2 A Ring", "Signals": [{"Type": "Platinum", "Count": 2}]})), l(9, "AsteroidCracked", json!({})), mined(10, "iridium"), mined(10, "platinum"),
        l(11, "Docked", json!({"StationName": "Beta Port", "StarSystem": "Beta", "MarketID": 9})),
        l(12, "MarketSell", json!({"MarketID": 9, "Type": "iridium", "Count": 101, "SellPrice": 10, "AvgPricePaid": 0})), l(13, "MarketSell", json!({"MarketID": 9, "Type": "steel", "Count": 50, "SellPrice": 10, "AvgPricePaid": 9})), l(14, "MarketSell", json!({"MarketID": 9, "Type": "platinum", "Count": 3, "SellPrice": 7, "AvgPricePaid": 0}))]);
    v
}

/// Two rounds of four rigs, ten minutes apart, then a place with one: counted, and the good place comes first though it is older.
#[test]
fn rigs_are_counted_from_the_loads() {
    let t = |s: u32, e: &str, mut v: Value| { v["event"] = json!(e); v["timestamp"] = json!(format!("2026-12-01T{:02}:{:02}:{:02}Z", 10 + s / 3600, s / 60 % 60, s % 60)); v.to_string() };
    let land = |s: u32, b: &str, n: u32| t(s, "Touchdown", json!({"Body": b, "Latitude": 1.5, "Longitude": -2.5, "NearestDestination": format!("$SAA_Unknown_Signal:#type=$PlanetaryMiningLocation_Name;:#index={n};")}));
    let mut v = vec![t(0, "Commander", json!({"Name": "Tester"})), t(1, "FSDJump", json!({"StarSystem": "Alpha"})), t(2, "ApproachBody", json!({"Body": "Alpha 1"})), land(3, "Alpha 1", 7)];
    for round in 0..2 { for rig in 0..4 { for n in 0..11 { v.push(t(60 + round * 600 + rig * 45 + n, "MiningRefined", json!({"Type": "$iridium_name;"}))); } } }
    v.extend([t(2_000, "ApproachBody", json!({"Body": "Alpha 2"})), land(2_001, "Alpha 2", 1)]);
    for n in 0..11 { v.push(t(2_060 + n, "MiningRefined", json!({"Type": "$iridium_name;"}))); }
    let f = Arc::new(Fake::default());
    *lock(&f.files) = vec![("a".into(), v)];
    let a = wait(&Past::new(f));
    let r = a["v"]["rows"].as_array().unwrap();
    assert_eq!(r.iter().map(|r| (r["at"].as_str().unwrap(), r["n"].as_u64().unwrap(), r["rigs"].as_u64().unwrap(), r["spots"][0][3].as_u64().unwrap())).collect::<Vec<_>>(), [("Alpha 1", 88, 4, 4), ("Alpha 2", 11, 1, 1)]);
}

#[test]
fn mined_where_and_sold_where() {
    let f = Arc::new(Fake::default());
    *lock(&f.files) = vec![("a".into(), story()), ("b".into(), vec![l(20, "Music", json!({}))])];
    let p = Past::new(f.clone());
    let a = wait(&p);
    let v = &a["v"];
    assert_eq!(v["total"], 252);
    let row = |at: &str, g: &str| v["rows"].as_array().unwrap().iter().find(|r| r["at"] == at && r["good"] == g).cloned().unwrap();
    let r = row("Alpha 1", "iridium");
    assert_eq!((r["n"].as_u64(), r["left"].as_u64(), r["sys"].as_str(), r["outings"].as_u64(), r["ring"].as_bool()), (Some(250), Some(150), Some("Alpha"), Some(1), Some(false)));
    assert_eq!(r["spots"], json!([[7, 1.5, -2.5, 0]]));
    assert_eq!((r["sold"][0]["n"].as_u64(), r["sold"][0]["cr"].as_u64(), r["sold"][0]["st"].as_str()), (Some(100), Some(1000), Some("Beta Port")));
    let r = row("Beta 2 A Ring", "iridium");
    assert_eq!((r["left"].as_u64(), r["core"].as_bool()), (Some(0), Some(true)), "what was mined last is sold first");
    assert_eq!(v["loose"].as_array().unwrap().len(), 1, "bought goods are not mined goods");
    assert_eq!((v["loose"][0]["good"].as_str(), v["loose"][0]["n"].as_u64()), (Some("platinum"), Some(2)));
    assert_eq!(v["rings"][0]["signals"]["signals"], json!({"Platinum": 2}));
    assert_eq!(f.reads.load(SeqCst), 1, "a Journal without such lines is not read, the other one once");
    assert!(p.look(a["stamp"].as_u64().unwrap()).get("v").is_none(), "nothing new: no answer sent again");
}

#[test]
fn a_growing_journal_counts_each_tonne_once() {
    let f = Arc::new(Fake::default());
    let mut t = story(); t.truncate(155);
    *lock(&f.files) = vec![("a".into(), t.clone())];
    let p = Past::new(f.clone());
    assert_eq!(wait(&p)["v"]["total"], 150);
    t.push(mined(6, "iridium")); t.push(mined(6, "gold"));
    lock(&f.files)[0].1 = t.clone();
    // (the directory's answer changes with the size)
    assert_eq!(wait(&p)["v"]["total"], 152);
    t.push(mined(7, "gold"));
    lock(&f.files)[0].1 = t;
    let v = wait(&p)["v"].clone();
    assert_eq!(v["total"], 153);
    assert_eq!(v["rows"][0]["good"], "gold");
    assert_eq!(v["rows"][0]["n"], 2);
}

#[test]
fn another_commander_and_the_library_off() {
    let f = Arc::new(Fake::default());
    let mut t = story(); t.push(l(30, "Commander", json!({"Name": "Second"}))); t.push(l(31, "ApproachBody", json!({"Body": "Beta 5"}))); t.push(mined(32, "gold"));
    *lock(&f.files) = vec![("a".into(), t)];
    let p = Past::new(f.clone());
    let v = wait(&p)["v"].clone();
    assert_eq!((v["total"].as_u64(), v["others"].as_u64()), (Some(1), Some(1)));
    f.off.store(true, SeqCst);
    let a = p.look(0);
    assert_eq!(a["enabled"], false);
    assert!(a.get("v").is_none());
    assert_eq!(location_no("$SAA_Unknown_Signal:#type=$PlanetaryMiningLocation_Name;:#index=12;"), 12);
    assert_eq!(location_no("Planetary Construction Site: Test"), 0);
}

#[test]
fn a_journal_that_could_not_be_read_is_tried_again_later() {
    let f = Arc::new(Fake::default());
    *lock(&f.files) = vec![("a".into(), story())];
    f.ill.store(1, SeqCst);
    let p = Past::new(f.clone());
    assert_eq!(wait(&p)["v"]["total"], 0);
    for _ in 0..5 { p.look(0); }
    assert_eq!(f.reads.load(SeqCst), 1, "not with every question");
    f.ill.store(0, SeqCst);
    std::thread::sleep(Duration::from_millis(150));
    let a = p.look(0);
    assert!(a["read"].as_u64() >= a["of"].as_u64(), "tried again in silence");
    assert_eq!(wait(&p)["v"]["total"], 252, "the Journal has not changed, but it can be read now");
}

#[test]
fn a_reader_that_panics_is_not_running_for_ever() {
    let f = Arc::new(Fake::default());
    *lock(&f.files) = vec![("a".into(), story())];
    f.ill.store(2, SeqCst);
    let p = Past::new(f.clone());
    for _ in 0..20 { p.look(0); std::thread::sleep(Duration::from_millis(5)); }
    assert!((1..=2).contains(&f.reads.load(SeqCst)), "and not started again at once: {}", f.reads.load(SeqCst));
    f.ill.store(0, SeqCst);
    assert_eq!(wait(&p)["v"]["total"], 252);
}
