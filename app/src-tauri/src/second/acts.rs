//! What a second screen may CHANGE on the gaming PC (notes/g2g-design-2.md, 5): a fixed list, each value checked here, carried out by the same functions of main.rs that this PC's own
//! window calls. Only while the player's switch on this PC allows it (serve.rs looks before it comes here). Not on the list, on purpose: whatever takes a path or a file, sets a key,
//! fills the clipboard, opens a window or a program, puts something over the game only to be looked at (Preview, a past report, placing a window), or forgets a whole history.
use super::args::{out, Args, Bad, Reply};
use super::table::Kind;
use serde_json::Value;

macro_rules! acts { ($a:ident: $( $name:ident $kind:ident => $e:expr; )*) => {
    pub const ACTS: &[(&str, Kind)] = &[$( (stringify!($name), Kind::$kind) ),*];
    pub fn act(name: &str, $a: &Args) -> Option<Result<Reply, Bad>> {
        match name { $( stringify!($name) => Some((|| Ok($e))()), )* _ => None }
    }
} }

fn told<T: serde::Serialize>(r: Result<T, String>) -> Reply { match r { Ok(v) => out(&v), Err(e) => Err(super::args::text(&e)) } }
fn app() -> Result<tauri::AppHandle, Bad> { crate::menu::APP.get().cloned().ok_or(Bad) }
fn one_of(s: String, l: &[&str]) -> Result<String, Bad> { if l.contains(&s.as_str()) { Ok(s) } else { Err(Bad) } }

const MODES: &[&str] = &["thargoid", "foot", "debrief", "pvp", "lookout", "slingshot", "waypoints", "lookout_always", "pvp_shield", "pvp_build", "debrief_rules"];
/// A list this long takes no more places from there (a player's own list has tens, an import a few hundred).
pub(super) const PLACES: usize = 1000;
fn room(f: impl FnOnce() -> Reply) -> Reply { if crate::waypoints::count() < PLACES { f() } else { Err(super::args::text(&super::gate::say("places"))) } }
/// The keys of the settings that stay on this PC: the mouse button and the shortcuts, windows over other programs, and where a window lies.
const NOT: &[&str] = &["look_btn", "look_hold", "keys", "front"];
const NOT_WIN: &[&str] = &["x", "y", "dx", "dy"];

/// A setting GRAVITAS knows, with a value of the kind it has. (How far a number may go is judged where it is taken, Settings::apply_json.)
pub(super) fn setting(key: String, v: Value) -> Result<(String, Value), Bad> {
    static DEFAULT: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let mut at = DEFAULT.get_or_init(|| crate::host::Settings::default().to_json());
    let parts: Vec<&str> = key.split('.').collect();
    let fits = match parts[..] { [k] => k != "win" && !NOT.contains(&k), ["win", _, f] => !NOT_WIN.contains(&f), _ => false };
    if !fits { return Err(Bad); }
    for p in &parts { at = at.get(*p).ok_or(Bad)?; }
    let small = |v: &Value| match v { Value::String(s) => s.chars().count() <= 60, Value::Bool(_) | Value::Number(_) => true, _ => false };
    let same = match (at, &v) {
        (Value::Bool(_), Value::Bool(_)) => true,
        (Value::Number(_), Value::Number(_)) => true,
        (Value::String(_), Value::String(_)) => small(&v),
        (Value::Array(_), Value::Array(l)) => l.len() <= 60 && l.iter().all(small),
        (Value::Null, _) => small(&v),
        _ => false,
    };
    if same { Ok((key, v)) } else { Err(Bad) }
}

fn op(name: String, v: Value) -> Result<(String, Value), Bad> {
    let known = |k: &Value| k.as_str().is_some_and(|k| crate::host::Settings::default().win.iter().any(|w| w.0 == k));
    let v = match name.as_str() {
        "profile.save" | "profile.load" | "profile.delete" => { if !v.as_str().is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 60) { return Err(Bad); } v }
        "claims.undo" => serde_json::json!({}),
        // (`far`: nothing is shown over the game for it, live.rs)
        "defaults" => serde_json::json!({ "far": true }),
        "reset" if known(&v["key"]) => serde_json::json!({ "far": true, "key": v["key"] }),
        "zorder" if known(&v["key"]) && matches!(v["dir"].as_str(), Some("front" | "back")) => serde_json::json!({ "far": true, "key": v["key"], "dir": v["dir"] }),
        _ => return Err(Bad),
    };
    Ok((name, v))
}

fn size(key: String, v: Value) -> Result<(String, Value), Bad> { if matches!(key.as_str(), "w" | "h") && v.as_f64().is_some_and(|n| (100.0..=2000.0).contains(&n)) { Ok((key, v)) } else { Err(Bad) } }
/// The screenshot folder is set on this PC only.
fn bgs(key: String) -> Result<String, Bad> { if key == "shots_dir" { Err(Bad) } else { Ok(key) } }

acts! { a:
    // modes, looks, settings
    combat_set Light => out(&crate::combat_set(a.flag("on")?, app()?));
    mode_set Light => out(&crate::mode_set(one_of(a.text("name", 30)?, MODES)?, a.flag("on")?, app()?));
    combat_setting Light => { let (k, v) = setting(a.text("key", 60)?, a.value("value")?)?; out(&crate::combat_setting(k, v)) };
    combat_op Light => { let (n, v) = op(a.text("name", 30)?, a.value("value")?)?; out(&crate::combat_op(n, v)) };
    combat_action Light => out(&crate::combat_action(one_of(a.text("name", 30)?, &["reset", "clear", "claims", "claims_restore", "report_clear"])?));
    map_set Light => { let (k, v) = size(a.text("key", 4)?, a.value("value")?)?; out(&crate::map_set(k, v)) };
    li_sound_set Light => out(&crate::li_sound_set(one_of(a.text("key", 10)?, &["on", "pick", "volume"])?, a.value("value")?));
    logbook_set Light => out(&crate::logbook_set(a.flag("on")?));
    jlib_range Light => out(&crate::jlib_range(a.number("days")?.min(100_000) as u32));
    visits_keep_set Light => out(&crate::visits_keep_set(a.flag("on")?));
    // records
    past_fav Light => out(&crate::past_fav(a.value("t0")?, a.flag("on")?));
    past_delete Light => out(&crate::past_delete(a.value("t0")?));
    past_undo Light => out(&crate::past_undo());
    th_fav Light => out(&crate::th_fav(a.value("t0")?, a.flag("on")?));
    th_delete Light => out(&crate::th_delete(a.value("t0")?));
    th_undo Light => out(&crate::th_undo());
    db_fav Light => out(&crate::db_fav(a.value("t0")?, a.flag("on")?));
    db_delete Light => out(&crate::db_delete(a.value("t0")?));
    db_undo Light => out(&crate::db_undo());
    // Waypoints (each value is judged by waypoints/)
    wp_add Light => room(|| out(&crate::wp_add()));
    wp_add_place Light => { let p = a.value("place")?; room(|| told(crate::wp_add_place(p))) };
    wp_shape Light => told(crate::wp_shape(a.number("id")?, a.value("pts")?));
    wp_scan Light => told(crate::wp_scan(a.number("id")?, one_of(a.text("job", 10)?, &["here", "back"])?));
    wp_picture Slow => out(&crate::waypoints::picture(a.number("id")?));
    wp_edge Light => told(crate::wp_edge(a.text("step", 20)?, a.may_number("id")?));
    wp_save_here Light => room(|| told(crate::wp_save_here()));
    wp_update Light => told(crate::wp_update(a.number("id")?, a.text("field", 20)?, a.text("value", 4000)?));
    wp_delete Light => out(&crate::wp_delete(a.number("id")?));
    wp_dup Light => { let id = a.number("id")?; room(|| out(&crate::wp_dup(id))) };
    wp_use_here Light => told(crate::wp_use_here(a.number("id")?));
    wp_set_guide Light => told(crate::wp_set_guide(a.may_number("id")?));
    wp_next Light => out(&crate::wp_next());
    wp_clear Light => out(&crate::wp_clear());
    wp_trail_clear Light => out(&crate::wp_trail_clear());
    wp_setting Light => out(&crate::wp_setting(one_of(a.text("key", 10)?, &["auto", "rows", "orient", "trail", "smooth", "online", "zoom"])?, a.number("value")?));
    // BGS (`handoff` is the way from the menu over the game to this PC's window: never from here)
    bgs_scan Slow => out(&crate::bgs_scan(None));
    bgs_commit Slow => out(&crate::bgs_commit(a.value("snapshot")?, a.may_flag("accept_flagged")?));
    bgs_edit Slow => out(&crate::bgs_edit(a.value("edits")?));
    bgs_names_set Light => out(&crate::bgs_names_set(serde_json::from_value(a.value("list")?).map_err(|_| Bad)?));
    bgs_settings_set Light => out(&crate::bgs_settings_set(bgs(a.text("key", 40)?)?, a.value("value")?));
    bgs_twins_fix Slow => out(&crate::bgs_twins_fix(a.text("at", 60)?, a.text("a", 200)?, a.text("b", 200)?, a.text("to", 200)?, a.number("n")? as usize, a.flag("first")?));
    bgs_twins_undo Slow => out(&crate::bgs_twins_undo(a.text("a", 200)?, a.text("b", 200)?, a.text("stamp", 40)?));
    // Slingshot: the route moves, the clipboard stays as it is
    sling_plan Net => { let (d, r, m) = (a.text("dest", 200)?, a.real("range", 1.0, 1000.0)?, a.real("mult", 1.0, 10.0)?); told(crate::slingshot::from_far(|| crate::sling_plan(d, r, m))) };
    sling_action Light => { let w = one_of(a.text("what", 10)?, &["skip", "back", "clear", "sc_reset"])?; out(&crate::slingshot::from_far(|| crate::sling_action(w))) };
    sling_setting Light => out(&crate::sling_setting(one_of(a.text("key", 12)?, &["fuel_pct", "find_fuel", "card_name"])?, a.number("value")?));
}
