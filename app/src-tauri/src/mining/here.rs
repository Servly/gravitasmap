//! What the newest Journals say about now, for the Mining page: the system, the power of the commander, the bodies scanned and the rings probed. A ring probed a moment ago
//! is here before Spansh has it. Asked by the page while it shows (every 3 s): the files are read on from where the last look ended, nothing is read before the page was opened.
//! The game's files are only opened for reading.
use serde_json::{json, Map, Value};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The newest Journals read at the first look: a restart of the game begins a new one, and what was probed an hour ago is in the one before.
const FILES: usize = 3;
/// A Journal bigger than this is read from here before its end.
const MOST: u64 = 64 << 20;
const RINGS: usize = 400;
const EVENTS: [&str; 16] = ["Docked", "Undocked", "MarketSell", "PowerplayMerits", "Commander", "Powerplay", "PowerplayJoin", "PowerplayDefect", "PowerplayLeave", "Location", "FSDJump", "CarrierJump", "Scan", "SAASignalsFound", "FSSBodySignals", "ApproachBody"];

#[derive(Default)]
pub struct Here { path: Option<PathBuf>, at: u64, who: String, power: String, sys: Value, body: String, bodies: Map<String, Value>, rings: Map<String, Value>, /// the galactic averages of the game's Market.json {code: credits}, and when that file was written
    means: Map<String, Value>, market: Option<std::time::SystemTime>,
    /// the station the ship stands at {id, name}, the last sale {code, id, n, price, t, ms, merits} and the ship's hold {code: tonnes} of the game's Cargo.json
    dock: Value, sale: Value, hold: Map<String, Value>, cargo: Option<std::time::SystemTime>, rev: u64 }

/// The merits of a sale stand in the Journal 1 to 9 seconds after it. A later line belongs to something else.
const MERITS_MS: i64 = 12_000;
fn ms(t: &str) -> i64 { crate::bgs::timeutil::parse_iso(t).unwrap_or(0) * 1000 }
/// Can a sale of this much money have given these merits? About one for 1,330 cr at the most known, with a wide margin: what is far off was for something else.
fn of_sale(merits: f64, money: f64) -> bool { money > 0.0 && (0.00005..0.005).contains(&(merits / money)) }

fn s(v: &Value, k: &str) -> String { v.get(k).and_then(Value::as_str).unwrap_or("").to_string() }
/// "eRingClass_MetalRich", "eRingClass_Metalic" (the game's spelling) as Spansh writes them
fn ring_type(c: &str) -> &'static str { match c.trim_start_matches("eRingClass_").to_ascii_lowercase().as_str() { "icy" => "Icy", "metalrich" => "Metal Rich", "metalic" | "metallic" => "Metallic", "rocky" => "Rocky", _ => "" } }
/// "$LowTemperatureDiamond_Name;" or "LowTemperatureDiamond": the code
pub fn code(t: &str) -> String { let t = t.trim_start_matches('$').trim_end_matches(';'); let n = t.len(); if n > 5 && t.is_char_boundary(n - 5) && t[n - 5..].eq_ignore_ascii_case("_name") { t[..n - 5].to_string() } else { t.to_string() } }
/// {code: number} of a Journal line's Signals
pub fn signals(v: &Value) -> Map<String, Value> { v.get("Signals").and_then(Value::as_array).into_iter().flatten().filter_map(|x| Some((code(x.get("Type")?.as_str()?), x.get("Count")?.clone()))).collect() }
pub fn is_ring(name: &str) -> bool { name.ends_with(" Ring") }

impl Here {
    fn ring(&mut self, name: &str) -> &mut Value {
        if self.rings.len() >= RINGS && !self.rings.contains_key(name) { self.rings.clear(); }
        self.rings.entry(name.to_string()).or_insert_with(|| json!({"name": name}))
    }
    fn body(&mut self, name: &str) -> &mut Value { self.bodies.entry(name.to_string()).or_insert_with(|| json!({"name": name, "type": "Planet"})) }

    pub fn take(&mut self, v: &Value) {
        let (e, t) = (s(v, "event"), s(v, "timestamp"));
        match e.as_str() {
            "Commander" => { let n = s(v, "Name"); if n != self.who { let (p, a) = (self.path.take(), self.at); *self = Here { path: p, at: a, who: n, rev: self.rev, means: std::mem::take(&mut self.means), market: self.market, hold: std::mem::take(&mut self.hold), cargo: self.cargo, ..Here::default() }; } }
            "Powerplay" | "PowerplayJoin" => self.power = s(v, "Power"),
            "PowerplayDefect" => self.power = s(v, "ToPower"),
            "PowerplayLeave" => self.power.clear(),
            "Location" | "FSDJump" | "CarrierJump" => {
                let id = v.get("SystemAddress").and_then(Value::as_u64).unwrap_or(0);
                if e != "Location" || v["Docked"] != json!(true) { self.dock = Value::Null; } else { self.dock = json!({"id": v["MarketID"], "name": s(v, "StationName")}); }
                if self.sys["id"] != json!(id) { self.bodies.clear(); self.body.clear(); }
                let p = v.get("StarPos").and_then(Value::as_array).cloned().unwrap_or_default();
                let at = |i: usize| p.get(i).cloned().unwrap_or(Value::Null);
                self.sys = json!({"name": s(v, "StarSystem"), "id": id, "x": at(0), "y": at(1), "z": at(2), "t": t, "power": v.get("ControllingPower"), "state": v.get("PowerplayState"), "powers": v.get("Powers"), "population": v.get("Population")});
            }
            "Docked" => self.dock = json!({"id": v["MarketID"], "name": s(v, "StationName")}),
            "Undocked" => self.dock = Value::Null,
            "MarketSell" => self.sale = json!({"code": code(&s(v, "Type")).to_lowercase(), "id": v["MarketID"], "n": v["Count"], "price": v["SellPrice"], "ms": ms(&t), "merits": null}),
            "PowerplayMerits" => {
                let (n, p, at) = (self.sale["n"].as_f64().unwrap_or(0.0), self.sale["price"].as_f64().unwrap_or(0.0), self.sale["ms"].as_i64().unwrap_or(0));
                let g = v["MeritsGained"].as_f64().unwrap_or(0.0);
                if !self.sale["merits"].is_null() || !(0..=MERITS_MS).contains(&(ms(&t) - at)) || !of_sale(g, n * p) { return; }
                self.sale["merits"] = v["MeritsGained"].clone();
            }
            "ApproachBody" => self.body = s(v, "Body"),
            "Scan" => {
                let name = s(v, "BodyName");
                let of = v.get("SystemAddress").and_then(Value::as_u64);
                let reserve = Some(s(v, "ReserveLevel").trim_end_matches("Resources").to_string()).filter(|r| !r.is_empty());
                for r in v.get("Rings").and_then(Value::as_array).into_iter().flatten() {
                    let n = s(r, "Name"); if !is_ring(&n) { continue; }   // (a belt is not a ring)
                    let o = self.ring(&n); o["type"] = json!(ring_type(&s(r, "RingClass"))); o["body"] = json!(name); o["sysId"] = json!(of); if let Some(x) = &reserve { o["reserve"] = json!(x); }
                }
                if of != self.sys["id"].as_u64() || is_ring(&name) { return; }
                if v.get("PlanetClass").is_none() && v.get("Rings").is_none() { return; }
                let o = self.body(&name);
                for (k, j) in [("PlanetClass", "PlanetClass"), ("Volcanism", "Volcanism"), ("Landable", "Landable"), ("bodyId", "BodyID"), ("distanceToArrival", "DistanceFromArrivalLS")] { if let Some(x) = v.get(j) { o[k] = x.clone(); } }
                if let Some(g) = v.get("SurfaceGravity").and_then(Value::as_f64) { o["gravity"] = json!((g / 9.80665 * 1e4).round() / 1e4); }
                if v.get("StarType").is_some() { o["type"] = json!("Star"); }
                if let Some(x) = reserve { o["reserveLevel"] = json!(x); }
            }
            "SAASignalsFound" | "FSSBodySignals" => {
                let (name, sg) = (s(v, "BodyName"), signals(v));
                let of = v.get("SystemAddress").cloned().unwrap_or(Value::Null);
                if is_ring(&name) { if e == "SAASignalsFound" { let o = self.ring(&name); o["sysId"] = of; o["signals"] = json!({"signals": sg, "updateTime": t}); } }
                else if of == self.sys["id"] && !sg.is_empty() {
                    let sg: Map<String, Value> = v["Signals"].as_array().into_iter().flatten().filter_map(|x| Some((x.get("Type")?.as_str()?.to_string(), x.get("Count")?.clone()))).filter(|x| x.0.contains("MiningLocation")).collect();
                    self.body(&name)["signals"] = json!({"signals": sg, "updateTime": t});
                }
            }
            _ => return,
        }
        self.rev += 1;
    }

    /// Reads on from where the last look ended. A last line without its end waits.
    fn read(&mut self, p: &Path) {
        let Ok(mut f) = std::fs::File::open(p) else { return };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.at { self.at = 0; }
        if len == self.at { return; }
        if len - self.at > MOST { self.at = len - MOST; }
        if f.seek(SeekFrom::Start(self.at)).is_err() { return; }
        let mut buf = Vec::new();
        if f.take(len - self.at).read_to_end(&mut buf).is_err() { return; }
        let Some(end) = buf.iter().rposition(|b| *b == b'\n') else { return };
        self.at += end as u64 + 1;
        for l in buf[..end].split(|b| *b == b'\n') {
            // (only the lines that matter are read as JSON: the event's name stands near the start)
            let head = &l[..l.len().min(90)];
            let Some(i) = head.windows(9).position(|w| w == b"\"event\":\"") else { continue };
            let Some(n) = head[i + 9..].iter().position(|b| *b == b'"') else { continue };
            if !EVENTS.iter().any(|e| e.as_bytes() == &head[i + 9..i + 9 + n]) { continue; }
            if let Ok(v) = serde_json::from_slice::<Value>(l) { self.take(&v); }
        }
    }

    /// The prices of the market the player opened last (the game writes them for itself): only the galactic averages are taken. Read only.
    fn prices(&mut self, folder: &Path) {
        let p = folder.join("Market.json");
        let Ok(m) = std::fs::metadata(&p) else { return };
        let t = m.modified().ok();
        if t == self.market || m.len() > 4 << 20 { return; }
        let Some(v) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return }; // (half written: the next look has it)
        self.market = t;
        for i in v["Items"].as_array().into_iter().flatten() {
            if let (Some(n), Some(c)) = (i["Name"].as_str(), i["MeanPrice"].as_u64().filter(|c| *c > 0)) { self.means.insert(code(n).to_lowercase(), json!(c)); }
        }
        self.rev += 1;
    }

    /// What the ship has on board, from the game's Cargo.json (written by the game at every change). The Rhino writes the same file for its own hold: that one is passed over. Read only.
    fn cargo(&mut self, folder: &Path) {
        let p = folder.join("Cargo.json");
        let Ok(m) = std::fs::metadata(&p) else { return };
        let t = m.modified().ok();
        if t == self.cargo || m.len() > 1 << 20 { return; }
        let Some(v) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return }; // (half written: the next look has it)
        self.cargo = t;
        if v["Vessel"] != json!("Ship") { return; }
        let mut h: Map<String, Value> = Map::new();
        for i in v["Inventory"].as_array().into_iter().flatten() {
            if let (Some(n), Some(c)) = (i["Name"].as_str(), i["Count"].as_u64()) { let k = code(n).to_lowercase(); if k != "drones" { let was = h.get(&k).and_then(Value::as_u64).unwrap_or(0); h.insert(k, json!(was + c)); } }
        }
        if h != self.hold { self.hold = h; self.rev += 1; }
    }

    /// A look at the folder: the newest Journals at first, then only what was added.
    pub fn look(&mut self, folder: &Path) {
        self.prices(folder);
        self.cargo(folder);
        let all = crate::journal::journal_files(folder);
        let from = match &self.path { Some(p) => all.iter().position(|x| x == p), None => None }.unwrap_or(all.len().saturating_sub(FILES));
        for p in &all[from..] { if self.path.as_ref() != Some(p) { self.path = Some(p.clone()); self.at = 0; } self.read(p); }
    }

    /// `rev`: the answer the page has. Nothing new: only that is said.
    pub fn json(&self, rev: u64) -> Value {
        if rev == self.rev && rev > 0 { return json!({"rev": rev, "same": true}); }
        json!({"rev": self.rev, "means": self.means, "cmdr": !self.who.is_empty(), "power": self.power, "sys": self.sys, "dock": self.dock, "sale": self.sale, "hold": self.hold, "body": self.body, "bodies": self.bodies.values().collect::<Vec<_>>(), "rings": self.rings.values().collect::<Vec<_>>()})
    }
}
