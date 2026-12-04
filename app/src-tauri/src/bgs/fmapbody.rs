//! BGS Watch, the faction map: on which body each station and settlement of a system is.
//! The big Spansh search the map uses does not say it. Spansh's page for one system does (the "dump"): a settlement or outpost on a planet is listed under that
//! planet, an orbital station or a fleet carrier is not listed under any body. So the answer has two kinds:
//!   exact: the station is listed under its body (settlements, outposts, ports on a planet)
//!   near:  an orbital station or carrier, matched to the body whose distance from the arrival star is the closest (within `NEAR_LS`)
//! Asked only when you open a system's panel (one search by that system's name for its id, then one page), kept in memory for the session.
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;

const SEARCH: &str = "https://spansh.co.uk/api/systems/search";
const DUMP: &str = "https://spansh.co.uk/api/dump/";
const MAX_BYTES: u64 = 6_000_000;
/// an orbital station counts as "near" a body when their distances from the arrival star differ by less than this (light seconds)
const NEAR_LS: f64 = 5.0;

static CACHE: Mutex<Option<HashMap<String, (Value, u64)>>> = Mutex::new(None);

fn s(v: &Value, k: &str) -> Option<String> { v.get(k).and_then(|x| x.as_str()).map(str::to_string) }

/// station name (lower case) -> {"b": body name, "x": true when the body is listed for it by Spansh, false when it is the closest body, "n": a carrier's own name}
pub fn place(dump: &Value) -> Value {
    let sys = dump.get("system").unwrap_or(dump);
    let bodies: Vec<&Value> = sys.get("bodies").and_then(|b| b.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    let mut out = Map::new();
    for b in &bodies {
        let Some(bn) = s(b, "name") else { continue };
        for t in b.get("stations").and_then(|x| x.as_array()).into_iter().flatten() {
            if let Some(n) = s(t, "name") { out.insert(n.to_lowercase(), json!({"b": bn, "x": true})); }
        }
    }
    // a fleet carrier's own name (Spansh keeps it as "carrierName" when it has been reported): the station list only has its call sign
    let named: Vec<(String, String)> = sys.get("stations").and_then(|x| x.as_array()).into_iter().flatten()
        .filter_map(|t| Some((s(t, "name")?.to_lowercase(), s(t, "carrierName")?.trim().chars().take(60).collect::<String>()))).filter(|(_, c)| !c.is_empty()).collect();
    for t in sys.get("stations").and_then(|x| x.as_array()).into_iter().flatten() {
        let Some(n) = s(t, "name") else { continue };
        if out.contains_key(&n.to_lowercase()) { continue; }
        let Some(d) = t.get("distanceToArrival").and_then(|x| x.as_f64()).filter(|d| *d > 0.0) else { continue };   // (0 = not known: a carrier that is not placed)
        let mut best: Option<(f64, &str)> = None;
        for b in &bodies {
            let (Some(bd), Some(bn)) = (b.get("distanceToArrival").and_then(|x| x.as_f64()), b.get("name").and_then(|x| x.as_str())) else { continue };
            let gap = (bd - d).abs();
            if gap <= NEAR_LS && best.map(|(g, _)| gap < g).unwrap_or(true) { best = Some((gap, bn)); }
        }
        if let Some((_, bn)) = best { out.insert(n.to_lowercase(), json!({"b": bn, "x": false})); }
    }
    for (k, c) in named {
        match out.get_mut(&k).and_then(|v| v.as_object_mut()) { Some(o) => { o.insert("n".into(), json!(c)); } None => { out.insert(k, json!({"n": c})); } }
    }
    Value::Object(out)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build()
}

fn read_json(resp: ureq::Response) -> Result<Value, String> {
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(resp.into_reader(), MAX_BYTES), &mut text).map_err(|_| "Spansh's answer could not be read".to_string())?;
    serde_json::from_str(&text).map_err(|_| "Spansh's answer was not understood".to_string())
}

fn fetch(system: &str) -> Result<(Value, u64), String> {
    let a = agent();
    let body = json!({"filters": {"name": {"value": [system]}}, "size": 1, "page": 0});
    let r = a.post(SEARCH).set("Content-Type", "application/json").send_string(&body.to_string()).map_err(|_| "Spansh could not be reached".to_string())?;
    let v = read_json(r)?;
    let id = v.get("results").and_then(|x| x.as_array()).and_then(|x| x.first()).and_then(|x| x.get("id64")).and_then(|x| x.as_u64()).ok_or("Spansh does not know this system")?;
    let d = a.get(&format!("{DUMP}{id}")).call().map_err(|_| "Spansh could not be reached".to_string())?;
    Ok((place(&read_json(d)?), id))
}

/// The answer for one system (cached for the session). Only a system name goes out.
pub fn bodies_of(system: &str) -> Value {
    let key = system.trim().to_lowercase();
    if key.is_empty() || key.len() > 80 { return json!({"ok": false, "err": "no system"}); }
    if let Ok(c) = CACHE.lock() { if let Some((v, id)) = c.as_ref().and_then(|m| m.get(&key)) { return json!({"ok": true, "map": v, "id": id.to_string()}); } }
    match fetch(system.trim()) {
        Ok((m, id)) => {
            if let Ok(mut c) = CACHE.lock() { c.get_or_insert_with(HashMap::new).insert(key, (m.clone(), id)); }
            json!({"ok": true, "map": m, "id": id.to_string()})
        }
        Err(e) => json!({"ok": false, "err": e}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({"system": {
            "bodies": [
                {"name": "Sys A", "distanceToArrival": 0.0},
                {"name": "Sys A 1", "distanceToArrival": 267.927, "stations": []},
                {"name": "Sys A 1 a", "distanceToArrival": 267.940, "stations": [{"name": "Napier Keep", "type": "Planetary Outpost"}, {"name": "Hydro Site", "type": "Settlement"}]},
                {"name": "Sys A 2", "distanceToArrival": 405.529},
                {"name": "Sys B 7", "distanceToArrival": 145104.6}
            ],
            "stations": [
                {"name": "Marcy Dock", "type": "Outpost", "distanceToArrival": 405.482},
                {"name": "Brashear Station", "type": "Outpost", "distanceToArrival": 145102.36},
                {"name": "FAR-123", "type": "Drake-Class Carrier", "distanceToArrival": 90000.0},
                {"name": "ZZZ-000", "type": "Drake-Class Carrier", "distanceToArrival": 0.0}
            ]}})
    }

    #[test]
    fn landed_stations_are_exact_and_orbital_ones_are_near() {
        let m = place(&sample());
        assert_eq!(m["napier keep"], json!({"b": "Sys A 1 a", "x": true}));
        assert_eq!(m["hydro site"]["b"], "Sys A 1 a");
        assert_eq!(m["marcy dock"], json!({"b": "Sys A 2", "x": false}));
        assert_eq!(m["brashear station"], json!({"b": "Sys B 7", "x": false}));
    }

    #[test]
    fn a_carrier_keeps_its_own_name_when_spansh_has_it() {
        let d = json!({"system": {"bodies": [], "stations": [
            {"name": "ABC-123", "type": "Drake-Class Carrier", "distanceToArrival": 0.0, "carrierName": "[TRGE] TEST"},
            {"name": "DEF-456", "type": "Drake-Class Carrier", "distanceToArrival": 0.0}]}});
        let m = place(&d);
        assert_eq!(m["abc-123"], json!({"n": "[TRGE] TEST"}));
        assert!(m.get("def-456").is_none());
    }

    #[test]
    fn nothing_is_made_up_for_a_far_or_unknown_distance() {
        let m = place(&sample());
        assert!(m.get("far-123").is_none(), "no body within 5 ls");
        assert!(m.get("zzz-000").is_none(), "distance 0 is not a place");
    }

    #[test]
    fn a_plain_answer_without_the_system_wrapper_works() {
        let v = sample()["system"].clone();
        assert_eq!(place(&v)["napier keep"]["b"], "Sys A 1 a");
    }
}
