//! The questions of the Mining page as Spansh's searches take them. The page says what it wants in its own words (kind, material, body types, distance, whose systems),
//! here it is checked against fixed lists and becomes one request. No question is asked twice in half an hour (net.rs).
use super::cut;
use super::net::{Net, Req};
use serde_json::{json, Value};

const API: &str = "https://spansh.co.uk/api";
pub const POWERS: [&str; 12] = ["A. Lavigny-Duval", "Aisling Duval", "Archon Delaine", "Denton Patreus", "Edmund Mahon", "Felicia Winters", "Jerome Archer", "Li Yong-Rui", "Nakato Kaine", "Pranav Antal", "Yuri Grom", "Zemina Torval"];
const STATES: [&str; 4] = ["Exploited", "Fortified", "Stronghold", "Unoccupied"];
/// every kind of station but carriers (they move and set their own prices) and building sites
const TYPES: [&str; 12] = ["Asteroid base", "Coriolis Starport", "Dockable Planet Station", "Dodec Starport", "Mega ship", "Ocellus Starport", "Orbis Starport", "Outpost", "Planetary Outpost", "Planetary Port", "Settlement", "Surface Settlement"];
const CARRIER: &str = "Drake-Class Carrier";
const SUBTYPES: [&str; 5] = ["Metal-rich body", "High metal content world", "Rocky body", "Rocky Ice world", "Icy body"];
const RING_TYPES: [&str; 4] = ["Icy", "Metallic", "Metal Rich", "Rocky"];
/// the volcanism of the two groups of rocky bodies the players' table tells apart
fn volcanism(group: &str) -> Option<Vec<String>> {
    let of: &[&str] = match group { "magma" => &["Metallic Magma", "Rocky Magma"], "silicate" => &["Silicate Vapour Geysers"], _ => return None };
    Some(of.iter().flat_map(|v| ["", "Major ", "Minor "].map(|p| format!("{p}{v}"))).collect())
}
const RESERVES: [&str; 5] = ["Pristine", "Major", "Common", "Low", "Depleted"];
/// only rings with a known hotspot of the material
fn spots(q: &Value) -> bool { q.get("spots") == Some(&json!(true)) }
const FAR: f64 = 100.0;

/// A name as it may go out: letters, digits and the few signs names have, at most 80.
pub fn clean(name: &str) -> Option<String> {
    let t = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty() && t.chars().count() <= 80 && !t.chars().any(|c| c.is_control() || "<>{}\"\\".contains(c))).then_some(t)
}
fn text(q: &Value, k: &str) -> String { q.get(k).and_then(Value::as_str).unwrap_or("").to_string() }
fn list(q: &Value, k: &str) -> Vec<String> { q.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter_map(clean).take(40).collect() }
fn known(q: &Value, k: &str, of: &[&str]) -> Vec<String> { list(q, k).into_iter().filter(|x| of.contains(&x.as_str())).collect() }

/// The day `days` before now, as Spansh writes times.
fn day_before(now: i64, days: i64) -> String {
    let z = (now / 86_400 - days) + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}T00:00:00Z", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1)
}

/// The request of a question. None: it cannot be asked.
pub fn request(q: &Value, now: i64) -> Option<Req> {
    let from = clean(&text(q, "from"))?;
    let kind = text(q, "kind");
    let mut f = json!({});
    let systems = list(q, "systems");
    // (a distance from 0 to 0 would search the whole galaxy: 15 seconds, 10,000 rows)
    if kind != "power" { if systems.is_empty() { f["distance"] = json!({"min": "0", "max": format!("{:.0}", q.get("max").and_then(Value::as_f64).unwrap_or(30.0).clamp(1.0, FAR))}); } else { f["system_name"] = json!({"value": systems}); } }
    let power = text(q, "power");
    let whose: Vec<&str> = if !POWERS.contains(&power.as_str()) { Vec::new() } else if q.get("others") == Some(&json!(true)) { POWERS.iter().filter(|p| **p != power).copied().collect() } else { vec![power.as_str()] };
    let states = known(q, "states", &STATES);
    let good = clean(&text(q, "good")).unwrap_or_default();
    let nearest = json!([{"distance": {"direction": "asc"}}]);
    let page = q.get("page").and_then(Value::as_u64).unwrap_or(0).min(20);
    let (part, size, sort) = match kind.as_str() {
        "buyers" => {
            if good.is_empty() { return None; }
            let name = cut::search_name(&good);
            let least = q.get("least").and_then(Value::as_u64).unwrap_or(500).max(2);      // (a station that sells it itself has a demand of 1)
            f["market"] = json!([{"name": name, "demand": {"value": [least.to_string(), "999999999"], "comparison": "<=>"}}]);
            let mut t: Vec<&str> = TYPES.to_vec(); if q.get("carriers") == Some(&json!(true)) { t.push(CARRIER); }
            f["type"] = json!({"value": t});
            if q.get("large") == Some(&json!(true)) { f["has_large_pad"] = json!({"value": true}); }
            let days = q.get("days").and_then(Value::as_i64).unwrap_or(30);
            if days > 0 { f["market_updated_at"] = json!({"value": [day_before(now, days), day_before(now, -2)], "comparison": "<=>"}); }
            ("stations", 10, json!([{"market_sell_price": [{"name": name, "direction": "desc"}]}]))
        }
        "bodies" => {
            let subs = known(q, "subs", &SUBTYPES);
            if subs.is_empty() { return None; }
            f["subtype"] = json!({"value": subs});
            f["is_landable"] = json!({"value": true});
            if let Some(v) = volcanism(&text(q, "volc")) { f["volcanism_type"] = json!({"value": v}); }
            ("bodies", 20, nearest)
        }
        "rings" => {
            // (`all`: every body with rings at once, for every material. Rings have reserves, other bodies have none: measured 31 Dec, 59 of 62 bodies round HIP 5700)
            if q.get("all") == Some(&json!(true)) { f["reserve_level"] = json!({"value": RESERVES}); ("bodies", 100, nearest) } else {
            // (one type in a question: Spansh takes two as "a body that has both")
            let t = known(q, "types", &RING_TYPES);
            if t.len() != 1 { return None; }
            f["rings"] = json!([{"type": t[0]}]);
            let r = known(q, "reserves", &RESERVES);
            if !r.is_empty() { f["reserve_level"] = json!({"value": r}); }
            if spots(q) { if good.is_empty() { return None; } f["ring_signals"] = json!([{"name": cut::search_name(&good), "value": ["1", "99"], "comparison": "<=>"}]); }
            ("bodies", 20, nearest) }
        }
        "power" => {
            if whose.is_empty() || states.is_empty() { return None; }
            f["power_state"] = json!({"value": states});
            f["controlling_power"] = json!({"value": whose});
            return Some(Req { url: format!("{API}/systems/search"), body: Some(json!({"filters": f, "sort": nearest, "size": 3, "page": 0, "reference_system": from})), quick: false });
        }
        _ => return None,
    };
    if !states.is_empty() { f["system_power_state"] = json!({"value": states}); }
    // (an Unoccupied system belongs to nobody: the power's name would find nothing)
    if !whose.is_empty() && !states.iter().any(|s| s == "Unoccupied") { f["system_controlling_power"] = json!({"value": whose}); }
    Some(Req { url: format!("{API}/{part}/search"), body: Some(json!({"filters": f, "sort": sort, "size": size, "page": page, "reference_system": from})), quick: false })
}

/// One search. The answer: net.rs `ask`, `v` = {count, rows}.
pub fn search(net: &Net, q: &Value, force: bool, no: u64) -> Value {
    let Some(r) = request(q, super::net::now()) else { return json!({"ok": false, "err": "question"}) };
    let kind = text(q, "kind");
    // (the key without the days of the filter, else a kept answer would be lost at midnight)
    let mut k = q.clone();
    if let Some(o) = k.as_object_mut() { o.remove("force"); }
    let ring = (kind == "rings" && q.get("all") != Some(&json!(true))).then(|| (text(&json!({"t": known(q, "types", &RING_TYPES).first()}), "t"), spots(q).then(|| cut::code_of(&text(q, "good")))));
    net.ask(&format!("q {k}"), &r, force, no, |v| match kind.as_str() { "buyers" => cut::stations(v), "power" => cut::systems(v), _ => cut::bodies(v, ring.as_ref().map(|r| (r.0.as_str(), r.1.as_deref()))) })
}

/// Names like the typed text with their numbers: [[name, id]], the best fit first.
pub fn names(net: &Net, typed: &str, no: u64) -> Vec<(String, u64)> {
    let Some(t) = clean(typed).filter(|t| t.chars().count() >= 3) else { return Vec::new() };
    let r = Req { url: format!("{API}/systems/field_values/system_names?q={}", crate::waypoints::names::pct(&t)), body: None, quick: true };
    let low = t.to_lowercase();
    let a = net.ask(&format!("n {low}"), &r, false, no, |v| Some(json!(v.get("min_max")?.as_array()?.iter().filter_map(|x| Some(json!([x.get("name")?.as_str()?, x.get("id64")?.as_u64()?]))).collect::<Vec<_>>())));
    let mut out: Vec<(String, u64)> = a.get("v").and_then(Value::as_array).into_iter().flatten().filter_map(|x| Some((x.get(0)?.as_str()?.to_string(), x.get(1)?.as_u64()?))).collect();
    out.sort_by_key(|n| { let n = n.0.to_lowercase(); if n == low { 0 } else if n.starts_with(&low) { 1 } else if n.contains(&low) { 2 } else { 3 } });
    out.truncate(10);
    out
}

/// Everything about one system. `id` (Spansh's and the game's number) is looked up by the name when the page does not have it.
pub fn system(net: &Net, name: &str, id: u64, force: bool, no: u64) -> Value {
    let Some(name) = clean(name) else { return json!({"ok": false, "err": "unknown"}) };
    let id = if id > 0 { id } else {
        let r = Req { url: format!("{API}/systems/field_values/system_names?q={}", crate::waypoints::names::pct(&name)), body: None, quick: false };
        let low = name.to_lowercase();
        let a = net.ask(&format!("i {low}"), &r, false, no, |v| Some(json!(v.get("min_max")?.as_array()?.iter().find(|x| x.get("name").and_then(Value::as_str).is_some_and(|n| n.to_lowercase() == low)).and_then(|x| x.get("id64")).and_then(Value::as_u64).unwrap_or(0))));
        if a["ok"] != json!(true) { return a; }
        match a["v"].as_u64() { Some(i) if i > 0 => i, _ => return json!({"ok": false, "err": "unknown"}) }
    };
    net.ask(&format!("s {id}"), &Req { url: format!("{API}/dump/{id}"), body: None, quick: false }, force, no, cut::system)
}

