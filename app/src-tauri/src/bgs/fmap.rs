//! BGS Watch, the faction map (0.9.66): where the squadron's systems are (x, y, z in light years), who controls them, their state, population and stations.
//! Source: Spansh (https://spansh.co.uk), the same public search the population numbers come from. What goes out: the system names of your newest snapshot, 100 per
//! request, nothing else. The answer is cut down to the few fields the map uses and kept in `bgs_fmap.json` in the app's data folder (asked again after 6 hours at the
//! earliest, and only when you open the Faction map tab or press its refresh button).
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const URL: &str = "https://spansh.co.uk/api/systems/search";
/// the cache is trusted for this long (seconds)
pub const FRESH_S: i64 = 6 * 3600;
const CHUNK: usize = 100;
/// most systems asked in one refresh (a big squadron holds more than a thousand)
pub const MAX_NAMES: usize = 5000;
const MAX_BYTES: u64 = 8_000_000;
/// stations kept per system
const MAX_STATIONS: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fmap {
    /// unix seconds of the last successful refresh (0 = never)
    pub updated: i64,
    /// system name in lower case -> the compact record
    pub systems: BTreeMap<String, Value>,
}

fn file(dir: &Path) -> PathBuf { dir.join("bgs_fmap.json") }

pub fn load(dir: &Path) -> Fmap {
    let Ok(text) = std::fs::read_to_string(file(dir)) else { return Fmap::default() };
    let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else { return Fmap::default() };
    let systems = v.get("systems").and_then(|m| m.as_object()).map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    Fmap { updated: v.get("updated").and_then(|x| x.as_i64()).unwrap_or(0), systems }
}

pub fn save(dir: &Path, f: &Fmap) -> bool {
    let v = json!({"updated": f.updated, "systems": f.systems});
    crate::store::write_atomic(&file(dir), &v.to_string())
}

fn s(v: &Value, k: &str) -> Value { v.get(k).and_then(|x| x.as_str()).map(|x| Value::String(x.chars().take(80).collect())).unwrap_or(Value::Null) }

/// One Spansh result cut down to what the map needs. None when the system has no position.
pub fn compact(r: &Value) -> Option<(String, Value)> {
    let name = r.get("name")?.as_str()?.trim().to_string();
    let (x, y, z) = (r.get("x")?.as_f64()?, r.get("y")?.as_f64()?, r.get("z")?.as_f64()?);
    if name.is_empty() || !(x.is_finite() && y.is_finite() && z.is_finite()) { return None; }
    let mut o = Map::new();
    o.insert("name".into(), json!(name));
    o.insert("x".into(), json!(x)); o.insert("y".into(), json!(y)); o.insert("z".into(), json!(z));
    if let Some(id) = r.get("id64").and_then(|v| v.as_u64()) { o.insert("id".into(), json!(id.to_string())); }
    o.insert("ctrl".into(), s(r, "controlling_minor_faction"));
    o.insert("state".into(), s(r, "controlling_minor_faction_state"));
    o.insert("pop".into(), r.get("population").and_then(|v| v.as_u64()).map(|n| json!(n)).unwrap_or(Value::Null));
    for (to, from) in [("gov", "government"), ("alleg", "allegiance"), ("econ", "primary_economy"), ("sec", "security"), ("seen", "updated_at")] { o.insert(to.into(), s(r, from)); }
    let pres: Vec<Value> = r.get("minor_faction_presences").and_then(|v| v.as_array()).into_iter().flatten().take(12).map(|p| {
        json!({"n": s(p, "name"), "i": p.get("influence").and_then(|v| v.as_f64()), "s": s(p, "state")})
    }).collect();
    o.insert("pres".into(), Value::Array(pres));
    let st: Vec<Value> = r.get("stations").and_then(|v| v.as_array()).into_iter().flatten().take(MAX_STATIONS).map(|t| {
        json!({"n": s(t, "name"), "t": s(t, "type"), "c": s(t, "controlling_minor_faction"), "d": t.get("distance_to_arrival").and_then(|v| v.as_f64())})
    }).collect();
    o.insert("st".into(), Value::Array(st));
    Some((name.to_lowercase(), Value::Object(o)))
}

pub fn parse(v: &Value) -> BTreeMap<String, Value> {
    v.get("results").and_then(|x| x.as_array()).into_iter().flatten().filter_map(compact).collect()
}

fn ask(chunk: &[String]) -> Result<BTreeMap<String, Value>, String> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build();
    let body = json!({"filters": {"name": {"value": chunk}}, "size": CHUNK, "page": 0});
    let resp = agent.post(URL).set("Content-Type", "application/json").send_string(&body.to_string()).map_err(|e| match e {
        ureq::Error::Status(c, _) => format!("Spansh answered with status {c}"),
        _ => "Spansh could not be reached".to_string(),
    })?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(resp.into_reader(), MAX_BYTES), &mut text).map_err(|_| "Spansh's answer could not be read".to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "Spansh's answer was not understood".to_string())?;
    Ok(parse(&v))
}

/// true when the cache is recent and holds every name
pub fn fresh(f: &Fmap, names: &[String], now: i64) -> bool {
    f.updated > 0 && now - f.updated < FRESH_S && names.iter().all(|n| f.systems.contains_key(&n.to_lowercase()))
}

/// Asks Spansh for the systems and keeps the answer. `force` ignores the 6 hour rule. A failed call keeps the old data.
pub fn refresh(dir: &Path, names: &[String], force: bool, now: i64) -> Result<Fmap, String> {
    let names = super::pop::clean_names_max(names, MAX_NAMES);
    let old = load(dir);
    if names.is_empty() { return Ok(old); }
    if !force && fresh(&old, &names, now) { return Ok(old); }
    let mut systems = old.systems.clone();
    for (i, chunk) in names.chunks(CHUNK).enumerate() {
        if i > 0 { std::thread::sleep(std::time::Duration::from_millis(400)); }   // one request about every half second: friendly to Spansh
        for (k, v) in ask(chunk)? { systems.insert(k, v); }
    }
    let f = Fmap { updated: now, systems };
    save(dir, &f);
    Ok(f)
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn a_result_is_cut_down_to_the_fields_the_map_uses() {
        let v = json!({"results": [
            {"name": "Duryampas", "x": 99.78125, "y": -103.1875, "z": 121.90625, "population": 4916761, "controlling_minor_faction": "Turkish Galactic Empire",
             "controlling_minor_faction_state": "Boom", "government": "Patronage", "bodies": [{"name": "big"}], "synthesis_recipes": [1, 2, 3],
             "minor_faction_presences": [{"name": "A", "influence": 0.5, "state": "None", "government": "x"}],
             "stations": [{"name": "Hub", "type": "Orbis Starport", "controlling_minor_faction": "Turkish Galactic Empire", "distance_to_arrival": 267.9, "market": {}}]},
            {"name": "No position"}
        ]});
        let m = parse(&v);
        assert_eq!(m.len(), 1, "a system without a position is left out");
        let d = &m["duryampas"];
        assert_eq!(d["ctrl"], "Turkish Galactic Empire");
        assert_eq!(d["st"][0]["t"], "Orbis Starport");
        assert!(d.get("bodies").is_none() && d.get("synthesis_recipes").is_none(), "nothing else is kept");
        assert_eq!(d["pres"][0]["i"], 0.5);
    }

    #[test]
    fn the_cache_is_fresh_for_six_hours_and_only_with_every_name() {
        let mut f = Fmap { updated: 1000, systems: BTreeMap::new() };
        f.systems.insert("serra".into(), json!({}));
        let n = vec!["Serra".to_string()];
        assert!(fresh(&f, &n, 1000 + FRESH_S - 1));
        assert!(!fresh(&f, &n, 1000 + FRESH_S));
        assert!(!fresh(&f, &["Serra".to_string(), "Corin".to_string()], 1001));
    }

    #[test]
    fn many_names_are_allowed_up_to_the_cap() {
        let many: Vec<String> = (0..6000).map(|i| format!("S{i}")).collect();
        assert_eq!(super::super::pop::clean_names_max(&many, MAX_NAMES).len(), MAX_NAMES);
    }
}
