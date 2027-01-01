//! From the player's own Journals: where he mined what, how much, and where he sold it. The Journal library (jlib) is asked through its public functions only: its
//! directory says which Journals have such lines, and only their lines are read, each once, by a thread of low priority. It runs only while that part of the page is
//! open (the page asks about once a second, and the thread stops by itself when nobody has asked for a while). Kept in memory: a few numbers of each line. Nothing is written.
//!
//! What was mined: `MiningRefined`, one line for each tonne. Where: the body or ring the ship came to last. What was sold: `MarketSell` with `AvgPricePaid` 0, because goods
//! that were bought have a price paid (checked with real Journals: 23 sales of mined goods had 0, all 45 others had not). Which tonnes were sold is not written: a
//! sale is taken from what was mined last before it.
use super::here::{code, is_ring, signals};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A Journal is read when it has one of these...
const WANTED: [&str; 3] = ["MiningRefined", "MarketSell", "SAASignalsFound"];
/// ...and then these lines of it.
const LINES: [&str; 16] = ["MiningRefined", "MarketSell", "SAASignalsFound", "Commander", "Location", "FSDJump", "CarrierJump", "SupercruiseExit", "SupercruiseEntry", "ApproachBody", "LeaveBody", "Touchdown", "Docked", "LaunchSRV", "AsteroidCracked", "MarketBuy"];
/// A Journal that could not be read is tried again when it has changed, or after so long.
const RETRY: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 10_000 });
/// Nobody asked for this long: the thread stops, the next look goes on where it stopped.
const NOBODY: Duration = Duration::from_secs(12);
const ROWS: usize = 400;

/// What is asked of the Journal library.
pub trait Library: Send + Sync {
    fn dir(&self, rev: Option<u64>) -> Value;
    fn since(&self, name: &str, have: u64, known: u64) -> Value;
    fn lines_at(&self, name: &str, ns: &[u64]) -> Value;
    fn line(&self, name: &str, n: u64) -> Value;
}
pub struct Real;
impl Library for Real {
    fn dir(&self, rev: Option<u64>) -> Value { crate::jlib::dir(rev, None, None) }
    fn since(&self, name: &str, have: u64, known: u64) -> Value { crate::jlib::volume_since(name, have, known) }
    fn lines_at(&self, name: &str, ns: &[u64]) -> Value { crate::jlib::lines_at(name, ns) }
    fn line(&self, name: &str, n: u64) -> Value { crate::jlib::line(name, n) }
}

#[derive(Clone, Debug, PartialEq)]
enum What {
    Who(String), System(String), /// a body or a ring; None: into open space
    At(Option<String>), Land(String, f64, f64, u64), Dock(String, String), Rhino, Crack, Mined(String, u32), Sold { good: String, n: u64, price: u64, market: u64 }, DockId(u64), Ring(String, Map<String, Value>),
}
#[derive(Clone, Debug)]
struct Ev { line: u64, t: String, what: What }
#[derive(Clone, Default)]
struct File { have: u64, size: u64, /// the size the directory gave when it was read
    seen: u64, ev: Vec<Ev> }

fn s(v: &Value, k: &str) -> String { v.get(k).and_then(Value::as_str).unwrap_or("").to_string() }
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// "$SAA_Unknown_Signal:#type=$PlanetaryMiningLocation_Name;:#index=7;" -> 7
fn location_no(d: &str) -> u64 { if !d.contains("PlanetaryMiningLocation") { return 0; } d.split("#index=").nth(1).map(|r| r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).and_then(|n| n.parse().ok()).unwrap_or(0) }

fn events(v: &Value, out: &mut Vec<What>) {
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let some = |k: &str| Some(s(v, k)).filter(|x| !x.is_empty());
    match s(v, "event").as_str() {
        "Commander" => out.push(What::Who(s(v, "Name"))),
        e @ ("Location" | "FSDJump" | "CarrierJump") => {
            out.push(What::System(s(v, "StarSystem")));
            // (a jump ends at a star)
            if e == "Location" && matches!(v.get("BodyType").and_then(Value::as_str), Some("Planet" | "PlanetaryRing")) { out.push(What::At(some("Body"))); }
            if v.get("Docked").and_then(Value::as_bool) == Some(true) { out.push(What::Dock(s(v, "StationName"), s(v, "StarSystem"))); out.push(What::DockId(n("MarketID"))); }
        }
        "SupercruiseExit" => out.push(What::At(if matches!(v.get("BodyType").and_then(Value::as_str), Some("Planet" | "PlanetaryRing")) { some("Body") } else { None })),
        "SupercruiseEntry" | "LeaveBody" => out.push(What::At(None)),
        "ApproachBody" => out.push(What::At(some("Body"))),
        "Touchdown" => { if let Some(b) = some("Body") { out.push(What::At(Some(b.clone())));
            if let (Some(a), Some(o), i @ 1..) = (v.get("Latitude").and_then(Value::as_f64), v.get("Longitude").and_then(Value::as_f64), location_no(&s(v, "NearestDestination"))) { out.push(What::Land(b, a, o, i)); } } }
        "Docked" => { out.push(What::Dock(s(v, "StationName"), s(v, "StarSystem"))); out.push(What::DockId(n("MarketID"))); }
        "LaunchSRV" => if s(v, "SRVType") == "mev_rhino" { out.push(What::Rhino) },
        "AsteroidCracked" => out.push(What::Crack),
        "MiningRefined" => out.push(What::Mined(code(&s(v, "Type")).to_lowercase(), 1)),
        "MarketSell" => if v.get("AvgPricePaid").and_then(Value::as_u64) == Some(0) && v.get("StolenGoods").and_then(Value::as_bool) != Some(true) { out.push(What::Sold { good: code(&s(v, "Type")).to_lowercase(), n: n("Count"), price: n("SellPrice"), market: n("MarketID") }) },
        "SAASignalsFound" => { let b = s(v, "BodyName"); if is_ring(&b) { out.push(What::Ring(b, signals(v))) } }
        _ => {}
    }
}

impl File {
    /// Forgets the lines from this one on: the last line that was read may have been half written, it comes again.
    fn back_to(&mut self, from: u64) {
        while let Some(e) = self.ev.last_mut() {
            if e.line < from { return; }
            // (a run of one good stands under its last line: only that line is taken off)
            if let What::Mined(_, c) = &mut e.what { if *c > 1 && e.line == from { *c -= 1; e.line = from.saturating_sub(1); return; } }
            self.ev.pop();
        }
    }

    /// Reads what is new in this Journal. False: it could not be read now.
    fn read(&mut self, lib: &dyn Library, name: &str) -> bool {
        let mut v = lib.since(name, self.have, self.size);
        if v["reset"] == json!(true) { *self = File::default(); v = lib.since(name, 0, 0); }
        if v["ok"] != json!(true) { return false; }
        if v["same"] == json!(true) { return true; }
        let from = v["from"].as_u64().unwrap_or(0);
        self.back_to(from);
        let kt: Vec<bool> = v["kt"].as_array().into_iter().flatten().map(|k| k.as_str().is_some_and(|k| LINES.contains(&k))).collect();
        let want: Vec<u64> = v["k"].as_array().into_iter().flatten().enumerate().filter(|(_, k)| k.as_u64().is_some_and(|k| kt.get(k as usize) == Some(&true))).map(|(i, _)| from + i as u64).collect();
        for part in want.chunks(200) {
            let a = lib.lines_at(name, part);
            if a["ok"] != json!(true) { *self = File::default(); return false; }
            for r in a["rows"].as_array().into_iter().flatten() {
                let Some(n) = r[0].as_u64() else { continue };
                // (a very long line, a jump with many factions, comes without its text)
                let text = match r[1].as_str() { Some(t) => t.to_string(), None => { let l = lib.line(name, n); l["text"].as_str().or_else(|| l["line"].as_str()).unwrap_or("").to_string() } };
                let Ok(j) = serde_json::from_str::<Value>(&text) else { continue };
                let (t, mut w) = (s(&j, "timestamp"), Vec::new());
                events(&j, &mut w);
                for what in w {
                    // (thousands of lines, one for each tonne: a run of the same good is one entry)
                    if let (What::Mined(g, _), Some(Ev { what: What::Mined(h, c), line, t: lt })) = (&what, self.ev.last_mut()) { if g == h && apart(lt, &t) <= RUN { *c += 1; *line = n; *lt = t.clone(); continue; } }
                    self.ev.push(Ev { line: n, t: t.clone(), what });
                }
            }
        }
        self.have = v["n"].as_u64().unwrap_or(0);
        self.size = v["size"].as_u64().unwrap_or(0);
        true
    }
}

/// Seconds between two Journal times (a time that cannot be read is no gap).
fn apart(a: &str, b: &str) -> i64 { match (crate::bgs::timeutil::parse_iso(a), crate::bgs::timeutil::parse_iso(b)) { (Some(a), Some(b)) => (b - a).abs(), _ => 0 } }
/// Tonnes of one rig's load come at most this far apart, seconds; a load has about 11 of them; loads of rigs that stand together end at most ROUND apart (notes/mining.md,
/// tried on real Journals). More than MOST rigs cannot be told from a second round.
const RUN: i64 = 8;
const LOAD: std::ops::RangeInclusive<u32> = 6..=15;
const ROUND: i64 = 87;
const MOST: u32 = 6;

/// One place and one good. `rigs`: how many were emptied in one round, at least. `row`: the round that runs, its loads and the end of its last one.
#[derive(Clone, Default, Debug)]
struct Batch { who: String, sys: String, at: String, good: String, n: u64, left: u64, t0: String, t1: String, core: bool, outings: u32, rigs: u32, row: (u32, String), spots: Vec<(u64, f64, f64, u32)>, sold: Vec<Sale> }
#[derive(Clone, Default, Debug)]
struct Sale { station: String, sys: String, n: u64, cr: u64, best: u64, t: String }

fn sale_into(v: &mut Vec<Sale>, x: Sale) {
    match v.iter_mut().find(|y| y.station == x.station && y.sys == x.sys) { Some(y) => { y.n += x.n; y.cr += x.cr; y.best = y.best.max(x.best); y.t = x.t; } None => v.push(x) }
}

/// Everything in the order it happened. `files`: oldest first.
fn fold<'a>(files: impl Iterator<Item = &'a File>) -> (Vec<Batch>, Vec<(String, String, Sale)>, Map<String, Value>, String) {
    let (mut all, mut loose, mut rings): (Vec<Batch>, Vec<(String, String, Sale)>, Map<String, Value>) = (Vec::new(), Vec::new(), Map::new());
    let mut by: HashMap<(String, String, String), usize> = HashMap::new();
    let (mut who, mut sys, mut at, mut dock, mut dock_id, mut land, mut rhino, mut crack) = (String::new(), String::new(), None::<String>, (String::new(), String::new()), 0u64, None::<(String, u64, f64, f64)>, 0u32, false);
    let mut out_for: HashSet<usize> = HashSet::new();      // which batches the outing that runs has been counted for
    for e in files.flat_map(|f| f.ev.iter()) {
        match &e.what {
            What::Who(n) => { if *n != who { who = n.clone(); at = None; } }
            What::System(n) => { if *n != sys { sys = n.clone(); at = None; land = None; } }
            What::At(b) => { if *b != at { at = b.clone(); crack = false; if land.as_ref().map(|l| &l.0) != at.as_ref() { land = None; } } }
            What::Land(b, a, o, i) => land = Some((b.clone(), *i, *a, *o)),
            What::Dock(st, sy) => dock = (st.clone(), sy.clone()),
            What::DockId(i) => dock_id = *i,
            What::Rhino => { rhino += 1; out_for.clear(); }
            What::Crack => crack = true,
            What::Ring(b, sg) => { rings.insert(b.clone(), json!({"name": b, "signals": {"signals": sg, "updateTime": e.t}})); }
            What::Mined(g, n) => {
                let place = at.clone().unwrap_or_default();
                let i = *by.entry((who.clone(), if place.is_empty() { format!("?{sys}") } else { place.clone() }, g.clone())).or_insert_with(|| { all.push(Batch { who: who.clone(), sys: sys.clone(), at: place.clone(), good: g.clone(), t0: e.t.clone(), ..Batch::default() }); all.len() - 1 });
                let b = &mut all[i];
                b.n += *n as u64; b.left += *n as u64; b.t1 = e.t.clone(); b.core |= crack;
                if rhino > 0 && !is_ring(&place) && out_for.insert(i) { b.outings += 1; }
                if let Some((_, i, a, o)) = land.as_ref().filter(|l| l.0 == place) { if !b.spots.iter().any(|s| s.0 == *i) { b.spots.push((*i, *a, *o, 0)); } }
                if !is_ring(&place) && !place.is_empty() && LOAD.contains(n) {
                    b.row = (if b.row.0 > 0 && apart(&b.row.1, &e.t) <= ROUND { b.row.0 + 1 } else { 1 }, e.t.clone());
                    let r = b.row.0.min(MOST);
                    b.rigs = b.rigs.max(r);
                    if let Some(l) = land.as_ref().filter(|l| l.0 == place) { if let Some(s) = b.spots.iter_mut().find(|s| s.0 == l.1) { s.3 = s.3.max(r); } }
                }
            }
            What::Sold { good, n, price, market } => {
                let (station, sy) = if *market == dock_id { dock.clone() } else { (String::new(), sys.clone()) };
                let sale = |n: u64| Sale { station: station.clone(), sys: sy.clone(), n, cr: n * price, best: *price, t: e.t.clone() };
                let mut rest = *n;
                let mut mine: Vec<usize> = (0..all.len()).filter(|i| all[*i].who == who && all[*i].good == *good && all[*i].left > 0).collect();
                mine.sort_by(|a, b| all[*b].t1.cmp(&all[*a].t1));
                for i in mine { if rest == 0 { break; } let k = rest.min(all[i].left); all[i].left -= k; rest -= k; sale_into(&mut all[i].sold, sale(k)); }
                if rest > 0 { match loose.iter_mut().find(|l| l.0 == who && l.1 == *good && l.2.station == station && l.2.sys == sy) { Some(l) => { l.2.n += rest; l.2.cr += rest * price; l.2.best = l.2.best.max(*price); l.2.t = e.t.clone(); } None => loose.push((who.clone(), good.clone(), sale(rest))) } }
            }
        }
    }
    (all, loose, rings, who)
}

#[derive(Default)]
struct Work { files: Mutex<HashMap<String, File>>, running: AtomicBool, done: AtomicU32, of: AtomicU32, seen: AtomicU64, asked: Mutex<Option<Instant>>, /// Journals that could not be read: the size they had and when that was tried
    bad: Mutex<HashMap<String, (u64, Instant)>> }
pub struct Past { lib: Arc<dyn Library>, dir: Mutex<(Option<u64>, Vec<(String, u64, bool)>)>, work: Arc<Work>, out: Mutex<(u64, Value)> }

impl Past {
    pub fn new(lib: Arc<dyn Library>) -> Past { Past { lib, dir: Mutex::default(), work: Arc::default(), out: Mutex::new((0, Value::Null)) } }

    /// The page's question. `stamp`: the answer it has.
    pub fn look(&self, stamp: u64) -> Value {
        *lock(&self.work.asked) = Some(Instant::now());
        let mut d = lock(&self.dir);
        let v = self.lib.dir(d.0);
        if v["enabled"] != json!(true) { *d = Default::default(); return json!({"ok": true, "enabled": false}); }
        if let Some(l) = v.get("lib") {
            let kinds: HashSet<u64> = l["kinds"].as_array().into_iter().flatten().enumerate().filter(|(_, k)| k.as_str().is_some_and(|k| WANTED.contains(&k))).map(|(i, _)| i as u64).collect();
            let row = |i: usize| -> Option<(String, u64, bool)> { let k: Vec<u64> = l["k"][i].as_array()?.iter().filter_map(Value::as_u64).collect(); Some((l["n"][i].as_str()?.to_string(), l["sz"][i].as_u64()?, k.chunks(2).any(|p| p.len() == 2 && p[1] > 0 && kinds.contains(&p[0])))) };
            d.1 = (0..l["n"].as_array().map(Vec::len).unwrap_or(0)).filter_map(row).collect();
            d.0 = v["rev"].as_u64();
        }
        let files = d.1.clone();
        drop(d);
        self.start(&files);
        let run = self.work.running.load(SeqCst);
        let mut a = json!({"ok": true, "enabled": true, "run": run, "read": self.work.done.load(SeqCst), "of": self.work.of.load(SeqCst), "files": files.len(), "scanning": v["scanning"], "done": v["done"], "todo": v["total"], "days": v["days"]});
        let seen = self.work.seen.load(SeqCst);
        let mut out = lock(&self.out);
        if out.0 != seen || out.1.is_null() { *out = (seen, self.answer(&files)); }
        a["stamp"] = json!(seen + 1);
        if stamp != seen + 1 { a["v"] = out.1.clone(); }
        a
    }

    fn start(&self, files: &[(String, u64, bool)]) {
        if self.work.running.load(SeqCst) { return; }
        let todo: Vec<(String, u64)> = { let (g, bad) = (lock(&self.work.files), lock(&self.work.bad)); files.iter().rev().filter(|f| f.2 && g.get(&f.0).map(|x| x.seen) != Some(f.1) && bad.get(&f.0).is_none_or(|b| b.0 != f.1 || b.1.elapsed() > RETRY)).map(|f| (f.0.clone(), f.1)).collect() };
        if todo.is_empty() || self.work.running.swap(true, SeqCst) { return; }
        // (only Journals that could not be read before: tried in silence, the page does not say "reading" every ten seconds)
        if !{ let bad = lock(&self.work.bad); todo.iter().all(|t| bad.contains_key(&t.0)) } {
            self.work.done.store(0, SeqCst);
            self.work.of.store(todo.len() as u32, SeqCst);
        }
        let (w, lib) = (Arc::clone(&self.work), Arc::clone(&self.lib));
        // (a thread of its own: the low priority stays with a thread for good)
        let r = std::thread::Builder::new().name("GRAVITAS mining past".into()).spawn(move || {
            crate::jlib::low_priority();
            let _end = crate::guard::AtEnd(|| w.running.store(false, SeqCst));
            for (n, size) in todo {
                if lock(&w.asked).is_none_or(|t| t.elapsed() > NOBODY) { break; }
                let mut f = lock(&w.files).get(&n).cloned().unwrap_or_default();
                if f.read(&*lib, &n) { f.seen = size; lock(&w.bad).remove(&n); lock(&w.files).insert(n, f); w.seen.fetch_add(1, SeqCst); } else { lock(&w.bad).insert(n, (size, Instant::now())); }
                w.done.fetch_add(1, SeqCst);
            }
        });
        if r.is_err() { self.work.running.store(false, SeqCst); }
    }

    /// The commander of the newest Journal only: another one's mining is another story.
    fn answer(&self, files: &[(String, u64, bool)]) -> Value {
        let g = lock(&self.work.files);
        let (all, loose, rings, who) = fold(files.iter().filter_map(|f| g.get(&f.0)));
        let others = all.iter().filter(|b| b.who != who).map(|b| b.who.as_str()).collect::<HashSet<_>>().len();
        let sale = |x: &Sale| json!({"st": x.station, "sys": x.sys, "n": x.n, "cr": x.cr, "best": x.best, "t": x.t});
        let mut rows: Vec<&Batch> = all.iter().filter(|b| b.who == who).collect();
        // (the places that took three rigs or more first: those are the good ones)
        rows.sort_by(|a, b| (b.rigs >= 3).cmp(&(a.rigs >= 3)).then_with(|| b.t1.cmp(&a.t1)));
        json!({"others": others, "places": rows.len(), "total": rows.iter().map(|b| b.n).sum::<u64>(), "rows": rows.iter().take(ROWS).map(|b| json!({"sys": b.sys, "at": b.at, "ring": is_ring(&b.at), "core": b.core, "good": b.good, "n": b.n, "left": b.left, "t0": b.t0, "t1": b.t1, "outings": b.outings, "rigs": b.rigs,
            "spots": b.spots.iter().map(|s| json!([s.0, s.1, s.2, s.3])).collect::<Vec<_>>(), "sold": b.sold.iter().map(sale).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "loose": loose.iter().filter(|l| l.0 == who).map(|l| { let mut v = sale(&l.2); v["good"] = json!(l.1); v }).collect::<Vec<_>>(), "rings": rings.values().collect::<Vec<_>>()})
    }
}

#[cfg(test)]
#[path = "past_test.rs"]
mod tests;
