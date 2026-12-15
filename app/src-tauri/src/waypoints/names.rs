//! WAYPOINTS: the names offered while the System or Body box of a place is typed in (app 0.9.85, Burak 15 Dec: every box that takes a system name has them).
//! Two sources, the nearest first:
//!   1. on this computer, no network: where you are now, the systems and bodies of the places you saved, the systems your Logbook knows;
//!   2. gravitasmap.com (its own /api/autocomplete and /api/system, which ask Spansh), only while "Online Name Suggestions" is on: the letters you typed
//!      in the System box, and, for the Body box, the name of the system. Nothing else leaves the computer (PRIVACY.md says so). Answers are
//!      kept in memory for a while, a failure is not tried again for 20 seconds, and nothing waits on it: the local names are shown first.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Online Name Suggestions (the setting `waypoints_online`, on by default like BGS Watch's population switch).
pub static ONLINE_ON: AtomicBool = AtomicBool::new(true);

const BASE: &str = "https://gravitasmap.com";
const MAX_ITEMS: usize = 12;
const MAX_TEXT: usize = 60;
const TIMEOUT: Duration = Duration::from_secs(8);
const KEEP: Duration = Duration::from_secs(1800);
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(20);
const MAX_ANSWER: u64 = 12_000_000;

/// A name and where it came from: "here", "saved", "visited", "landable" or "" (the page says it in words).
pub type Cand = (String, &'static str);

struct Cache {
    systems: HashMap<String, (Instant, Vec<String>)>,
    bodies: HashMap<String, (Instant, Vec<(String, bool)>)>,
    failed: Option<Instant>,
}
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn with_cache<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Cache { systems: HashMap::new(), bodies: HashMap::new(), failed: None }))
}

/// How well `name` fits what was typed: 0 starts with it, 1 a word starts with it, 2 has it inside; None does not fit. Both lower case.
fn score(name: &str, needle: &str) -> Option<u8> {
    if needle.is_empty() { return Some(0); }
    if name.starts_with(needle) { return Some(0); }
    if name.split(|c: char| !c.is_alphanumeric()).any(|w| !w.is_empty() && w.starts_with(needle)) { return Some(1); }
    name.contains(needle).then_some(2)
}

/// The candidates that fit the text, the best fit first (the order they came in is kept inside a fit), each name once.
pub fn rank(cands: Vec<Cand>, text: &str) -> Vec<Cand> {
    let needle = text.trim().to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut v: Vec<(u8, usize, Cand)> = Vec::new();
    for (i, c) in cands.into_iter().enumerate() {
        let name = c.0.trim().to_string();
        if name.is_empty() { continue; }
        let low = name.to_lowercase();
        let Some(s) = score(&low, &needle) else { continue };
        if !seen.insert(low) { continue; }
        v.push((s, i, (name, c.1)));
    }
    v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.2).collect()
}

/// Percent-encoding of a text for a query (everything but letters, digits and - _ . ~).
pub fn pct(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() { if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { o.push(b as char); } else { o.push_str(&format!("%{b:02X}")); } }
    o
}

/// The landable bodies of a system's answer (`/api/system`): their names, nearest the star first as Spansh lists them. When the answer does not say
/// which are landable, every planet.
pub fn bodies_of(v: &Value) -> Vec<(String, bool)> {
    let Some(list) = v.pointer("/system/bodies").and_then(Value::as_array) else { return Vec::new() };
    let planets: Vec<(&str, Option<bool>)> = list.iter()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("Planet"))
        .filter_map(|b| Some((b.get("name")?.as_str()?, b.get("isLandable").and_then(Value::as_bool)))).collect();
    let known = planets.iter().any(|p| p.1 == Some(true));
    planets.into_iter().filter(|p| !known || p.1 == Some(true)).map(|p| (p.0.to_string(), p.1 == Some(true))).collect()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(TIMEOUT).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build()
}

fn get_json(url: &str) -> Result<Value, String> {
    let r = agent().get(url).call().map_err(|e| e.to_string())?;
    let mut s = String::new();
    r.into_reader().take(MAX_ANSWER).read_to_string(&mut s).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn recently_failed() -> bool { with_cache(|c| c.failed.is_some_and(|t| t.elapsed() < RETRY_AFTER_FAILURE)) }
fn note_failure() { with_cache(|c| c.failed = Some(Instant::now())); }

/// System names that start like the text (Spansh's list through gravitasmap.com), kept for a while.
fn online_systems(text: &str) -> Vec<String> {
    let key = text.trim().to_lowercase();
    if key.chars().count() < 2 || recently_failed() { return Vec::new(); }
    if let Some(v) = with_cache(|c| c.systems.get(&key).filter(|x| x.0.elapsed() < KEEP).map(|x| x.1.clone())) { return v; }
    match get_json(&format!("{BASE}/api/autocomplete?q={}", pct(text.trim()))) {
        Ok(v) => {
            let names: Vec<String> = v.get("values").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).take(MAX_ITEMS).collect()).unwrap_or_default();
            with_cache(|c| { if c.systems.len() > 300 { c.systems.clear(); } c.systems.insert(key, (Instant::now(), names.clone())); });
            names
        }
        Err(_) => { note_failure(); Vec::new() }
    }
}

/// The landable bodies of a system (Spansh's list through gravitasmap.com), kept for a while.
fn online_bodies(system: &str) -> Vec<(String, bool)> {
    let key = system.trim().to_lowercase();
    if key.chars().count() < 2 || recently_failed() { return Vec::new(); }
    if let Some(v) = with_cache(|c| c.bodies.get(&key).filter(|x| x.0.elapsed() < KEEP).map(|x| x.1.clone())) { return v; }
    match get_json(&format!("{BASE}/api/system?name={}&lite=1", pct(system.trim()))) {
        Ok(v) => {
            let b = bodies_of(&v);
            with_cache(|c| { if c.bodies.len() > 40 { c.bodies.clear(); } c.bodies.insert(key, (Instant::now(), b.clone())); });
            b
        }
        // (a system Spansh does not know answers 404: that is no failure of the service, only no names)
        Err(e) => { if !e.contains("404") { note_failure(); } Vec::new() }
    }
}

/// What the box offers: {"items": [{"v": name, "n": "here"|"saved"|"visited"|"landable"|""}], "online": whether the online names were asked for}.
/// `kind` is "system" or "body", `system` the system of the same row (for bodies), `local` the names the app itself knows (State::suggest_local).
pub fn suggest(kind: &str, text: &str, system: &str, local: Vec<Cand>, online: bool) -> Value {
    let text: String = text.trim().chars().take(MAX_TEXT).collect();
    let mut cands = local;
    let asked = online && ONLINE_ON.load(Ordering::Relaxed);
    if kind == "system" {
        if text.chars().count() >= 2 {
            if let Some(a) = crate::jlib::suggest(&text, Some(8)).as_array() {
                cands.extend(a.iter().filter(|x| x["t"] == "system").filter_map(|x| x["v"].as_str().map(|s| (s.to_string(), "visited"))));
            }
        }
        if asked { cands.extend(online_systems(&text).into_iter().map(|n| (n, ""))); }
    } else if asked && !system.trim().is_empty() {
        cands.extend(online_bodies(system).into_iter().map(|(n, l)| (n, if l { "landable" } else { "" })));
    }
    let items: Vec<Value> = rank(cands, &text).into_iter().take(MAX_ITEMS).map(|(n, s)| json!({"v": n, "n": s})).collect();
    json!({"items": items, "online": asked})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(n: &str, s: &'static str) -> Cand { (n.to_string(), s) }

    #[test]
    fn names_that_start_like_the_text_come_first_then_words_then_the_rest() {
        let r = rank(vec![c("Luchtaine A 1 c", ""), c("Old Luchtaine", ""), c("Hluchtaine", ""), c("Sol", ""), c("luchtaine A 1 a", "saved")], "luch");
        let n: Vec<&str> = r.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(n, ["Luchtaine A 1 c", "luchtaine A 1 a", "Old Luchtaine", "Hluchtaine"]);
        // nothing typed: everything, in the order given (where you are comes first)
        assert_eq!(rank(vec![c("B", "here"), c("A", "saved")], "  ").len(), 2);
        assert_eq!(rank(vec![c("B", "here"), c("A", "saved")], "")[0].0, "B");
    }

    #[test]
    fn a_name_is_offered_once_with_the_first_note() {
        let r = rank(vec![c("Luchtaine", "here"), c("LUCHTAINE", "saved"), c("  ", "saved"), c("", "")], "");
        assert_eq!(r, vec![c("Luchtaine", "here")]);
    }

    #[test]
    fn a_query_is_encoded() {
        assert_eq!(pct("Luchtaine"), "Luchtaine");
        assert_eq!(pct("HIP 12 & x/y"), "HIP%2012%20%26%20x%2Fy");
        assert_eq!(pct("Pléiades"), "Pl%C3%A9iades");
    }

    #[test]
    fn the_bodies_of_an_answer_are_its_landable_planets() {
        let v = json!({"system": {"bodies": [
            {"name": "A", "type": "Star"}, {"name": "A barycentre 8", "type": "Barycentre"},
            {"name": "A 1", "type": "Planet", "isLandable": false}, {"name": "A 1 a", "type": "Planet", "isLandable": true},
            {"name": "A 2 c", "type": "Planet", "isLandable": true}]}});
        assert_eq!(bodies_of(&v), vec![("A 1 a".to_string(), true), ("A 2 c".to_string(), true)]);
        // an answer that does not say what is landable: every planet
        let v = json!({"system": {"bodies": [{"name": "A 1", "type": "Planet"}, {"name": "A 2", "type": "Planet"}]}});
        assert_eq!(bodies_of(&v).len(), 2);
        assert!(bodies_of(&json!({})).is_empty());
        assert!(bodies_of(&json!({"system": {"bodies": 3}})).is_empty());
    }

    #[test]
    fn with_the_switch_off_nothing_is_asked_online() {
        // (the local names alone, and the answer says the online ones were not asked for)
        ONLINE_ON.store(false, Ordering::Relaxed);
        let r = suggest("body", "a", "Luchtaine", vec![c("Luchtaine A 1 c", "here")], true);
        ONLINE_ON.store(true, Ordering::Relaxed);
        assert_eq!(r["online"], false);
        assert_eq!(r["items"][0]["v"], "Luchtaine A 1 c");
        assert_eq!(r["items"][0]["n"], "here");
    }

    /// Needs the network (gravitasmap.com): cargo test --release live_names -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_names() {
        let s = suggest("system", "Luch", "", vec![], true);
        println!("{s}");
        assert!(s["items"].as_array().unwrap().iter().any(|x| x["v"] == "Luchtaine"));
        let b = suggest("body", "A 1", "Luchtaine", vec![], true);
        println!("{b}");
        assert!(b["items"].as_array().unwrap().iter().any(|x| x["v"] == "Luchtaine A 1 c"));
    }
}
