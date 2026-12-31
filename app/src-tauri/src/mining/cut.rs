//! What is kept of a Spansh answer. The system's page (a "dump") and the two searches name the same things differently: here they become one shape, the dump's, which
//! src/lazy/minetable.js reads. A field Spansh does not have is null, never 0.
use serde_json::{json, Map, Value};

/// Market categories that hold what can be mined.
const CATS: [&str; 3] = ["Metals", "Minerals", "Chemicals"];

fn f(v: &Value, k: &str) -> Value { v.get(k).cloned().unwrap_or(Value::Null) }
fn arr<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> { v.get(k).and_then(Value::as_array).into_iter().flatten() }
/// Six numbers after the point are more than any screen shows.
fn short(v: Value) -> Value { match v.as_f64() { Some(x) if v.is_f64() => json!((x * 1e4).round() / 1e4), _ => v } }

/// Spansh's code of a good from its name: the name without spaces, except these (the same as codeOf in minetable.js).
pub fn code_of(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "low temperature diamonds" => "LowTemperatureDiamond".into(), "void opal" | "void opals" => "Opal".into(), "helium-3" => "Helium3".into(), "liquid oxygen" => "LiquidOxygen".into(),
        _ => name.chars().filter(|c| *c != ' ').collect(),
    }
}
/// The name Spansh's searches know a good by.
pub fn search_name(name: &str) -> &str { match name { "Void Opals" => "Void Opal", "Liquid Oxygen" => "Liquid oxygen", n => n } }

fn pad(l: &Value, m: &Value, s: &Value) -> &'static str { let n = |v: &Value| v.as_u64().unwrap_or(0) > 0; if n(l) { "L" } else if n(m) { "M" } else if n(s) { "S" } else { "" } }

/// [code, price, demand, supply] of everything mineable a market deals in
fn goods(v: &Value, price: &str) -> Vec<Value> {
    v.as_array().into_iter().flatten().filter(|c| c.get("category").and_then(Value::as_str).is_some_and(|c| CATS.contains(&c)))
        .filter_map(|c| { let code = c.get("symbol").and_then(Value::as_str).map(str::to_string).or_else(|| c.get("commodity").or_else(|| c.get("name")).and_then(Value::as_str).map(code_of))?; Some(json!([code, f(c, price), f(c, "demand"), f(c, "supply")])) }).collect()
}

/// The kinds of station that stand on a body (a dump has no field for it, a search has is_planetary)
const ON_GROUND: [&str; 4] = ["Planetary Outpost", "Planetary Port", "Settlement", "Surface Settlement"];
fn dump_station(s: &Value, body: Option<&str>) -> Value {
    let p = |k: &str| s.pointer(&format!("/landingPads/{k}")).cloned().unwrap_or(Value::Null);
    json!({"name": f(s, "name"), "id": f(s, "id"), "type": f(s, "type"), "ls": short(f(s, "distanceToArrival")), "pad": pad(&p("large"), &p("medium"), &p("small")), "body": body, "surface": s.get("type").and_then(Value::as_str).is_some_and(|t| ON_GROUND.contains(&t)),
        "t": s.pointer("/market/updateTime").cloned().unwrap_or(Value::Null), "goods": s.pointer("/market/commodities").map(|c| goods(c, "sellPrice"))})
}

/// The page of one system.
pub fn system(v: &Value) -> Option<Value> {
    let s = v.get("system").unwrap_or(v);
    s.get("name").and_then(Value::as_str)?;
    let mut st: Vec<Value> = arr(s, "stations").map(|x| dump_station(x, None)).collect();
    let mut bodies = Vec::new();
    for b in arr(s, "bodies") {
        let name = b.get("name").and_then(Value::as_str);
        for x in arr(b, "stations") { if !st.iter().any(|y| y["id"] == f(x, "id")) { st.push(dump_station(x, name)); } }
        let rings: Vec<Value> = arr(b, "rings").map(|r| json!({"name": f(r, "name"), "type": f(r, "type"), "signals": f(r, "signals")})).collect();
        if rings.is_empty() && b.get("type").and_then(Value::as_str) != Some("Planet") { continue; }
        let mut o = json!({"name": f(b, "name"), "bodyId": f(b, "bodyId"), "type": f(b, "type"), "subType": f(b, "subType"), "distanceToArrival": short(f(b, "distanceToArrival"))});
        for (k, x) in [("volcanismType", f(b, "volcanismType")), ("isLandable", f(b, "isLandable")), ("gravity", short(f(b, "gravity"))), ("signals", f(b, "signals")), ("reserveLevel", f(b, "reserveLevel"))] { if !x.is_null() { o[k] = x; } }
        if !rings.is_empty() { o["rings"] = json!(rings); }
        bodies.push(o);
    }
    let c = s.get("coords");
    let xyz = |k: &str| c.and_then(|c| c.get(k)).cloned().unwrap_or(Value::Null);
    let power = f(s, "controllingPower");
    Some(json!({"name": f(s, "name"), "id": f(s, "id64"), "x": xyz("x"), "y": xyz("y"), "z": xyz("z"), "power": power, "state": f(s, "powerState"), "powers": f(s, "powers"), "population": f(s, "population"),
        "t": f(s, "date"), "bodies": bodies, "stations": st}))
}

/// Where a row of a search lies, and whose system it is.
fn place(r: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    let power = Some(f(r, "system_controlling_power")).filter(|p| !p.is_null()).unwrap_or_else(|| if r.get("system_power_state").and_then(Value::as_str) == Some("Unoccupied") { Value::Null } else { r.pointer("/system_power/0").cloned().unwrap_or(Value::Null) });
    for (k, v) in [("sys", f(r, "system_name")), ("sysId", f(r, "system_id64")), ("x", f(r, "system_x")), ("y", f(r, "system_y")), ("z", f(r, "system_z")), ("state", f(r, "system_power_state")), ("power", power), ("ly", short(f(r, "distance")))] { m.insert(k.into(), v); }
    m
}

/// The rows of a stations search. `results` missing: no answer.
pub fn stations(v: &Value) -> Option<Value> {
    let rows: Vec<Value> = v.get("results")?.as_array()?.iter().map(|r| {
        let mut m = place(r);
        for (k, x) in [("name", f(r, "name")), ("id", f(r, "market_id")), ("type", f(r, "type")), ("ls", short(f(r, "distance_to_arrival"))), ("pad", json!(pad(&f(r, "large_pads"), &f(r, "medium_pads"), &f(r, "small_pads")))),
            ("surface", f(r, "is_planetary")), ("t", f(r, "market_updated_at")), ("goods", json!(goods(&f(r, "market"), "sell_price")))] { m.insert(k.into(), x); }
        Value::Object(m)
    }).collect();
    Some(json!({"count": f(v, "count"), "got": arr(v, "results").count(), "rows": rows}))
}

/// {code: number} of a list of signals. None: there is no list at all, so nothing is known.
fn signals(v: &Value, k: &str) -> Option<Map<String, Value>> { Some(v.get(k)?.as_array()?.iter().filter_map(|s| Some((s.get("name")?.as_str()?.to_string(), s.get("count")?.clone()))).collect()) }

/// The rows of a bodies search. Spansh's filters are about the body, not about one ring: `ring` (type, code of a material) is looked for again here, a body with no ring of this
/// type, or none of this type that has the material, is left out. `got`: how many rows Spansh gave.
pub fn bodies(v: &Value, ring: Option<(&str, Option<&str>)>) -> Option<Value> {
    let rows: Vec<Value> = v.get("results")?.as_array()?.iter().filter_map(|r| {
        let mut m = place(r);
        for (k, x) in [("name", f(r, "name")), ("bodyId", f(r, "body_id")), ("type", f(r, "type")), ("subType", f(r, "subtype")), ("volcanismType", f(r, "volcanism_type")), ("isLandable", f(r, "is_landable")), ("gravity", short(f(r, "gravity"))),
            ("distanceToArrival", short(f(r, "distance_to_arrival"))), ("reserveLevel", f(r, "reserve_level"))] { if !x.is_null() { m.insert(k.into(), x); } }
        if let Some(s) = signals(r, "signals") {
            let s: Map<String, Value> = s.into_iter().filter(|(k, _)| k.contains("Mining Location")).map(|(_, n)| ("$PlanetaryMiningLocation_Name;".to_string(), n)).collect();
            m.insert("signals".into(), json!({"signals": s, "updateTime": f(r, "signals_updated_at")}));
        }
        let rings: Vec<Value> = arr(r, "rings").map(|g| json!({"name": f(g, "name"), "type": f(g, "type"),
            "signals": signals(g, "signals").map(|s| json!({"signals": s.into_iter().map(|(k, n)| (code_of(&k), n)).collect::<Map<_, _>>(), "updateTime": f(g, "signals_updated_at")}))})).collect();
        if let Some((t, good)) = ring { if !rings.iter().any(|g| g["type"] == json!(t) && good.is_none_or(|c| g.pointer("/signals/signals").and_then(|s| s.get(c)).and_then(Value::as_u64).unwrap_or(0) > 0)) { return None; } }
        if !rings.is_empty() { m.insert("rings".into(), json!(rings)); }
        Some(Value::Object(m))
    }).collect();
    Some(json!({"count": f(v, "count"), "got": arr(v, "results").count(), "rows": rows}))
}

/// The rows of a systems search.
pub fn systems(v: &Value) -> Option<Value> {
    let rows: Vec<Value> = v.get("results")?.as_array()?.iter().map(|r| json!({"sys": f(r, "name"), "sysId": f(r, "id64"), "x": f(r, "x"), "y": f(r, "y"), "z": f(r, "z"), "state": f(r, "power_state"), "power": f(r, "controlling_power"), "ly": short(f(r, "distance"))})).collect();
    Some(json!({"count": f(v, "count"), "got": arr(v, "results").count(), "rows": rows}))
}
