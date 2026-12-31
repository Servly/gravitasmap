//! The one place where a page's command is turned to the gaming PC (main.rs puts it in front of Tauri's own handler). While this device is no second screen it is one
//! look at a flag. A page of a second screen never waits here: the promise is kept when the answer comes, or broken at once when the line is cut.
//! What the gaming PC tells without being asked (the Journal state, the Slingshot route of the map) is kept here too, in memory only.
use super::table::{changes, class, line, Class, Kind};
use crate::g2g::ask::{Asker, No};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use tauri::ipc::{Invoke, InvokeBody, InvokeResponseBody};
use tauri::{Emitter, Runtime};

static ASKER: OnceLock<Arc<Asker>> = OnceLock::new();
pub fn asker() -> Arc<Asker> { ASKER.get_or_init(Default::default).clone() }

/// What a page gets instead of an answer: a sentence of the player's language, because some pages show the error they get.
pub(super) fn say(what: &str) -> String {
    static WORDS: Mutex<Option<(String, crate::i18n::I18n)>> = Mutex::new(None);
    let lang = crate::live::LANG.lock().map(|l| l.clone()).unwrap_or_default();
    let mut w = lock(&WORDS);
    if w.as_ref().map(|w| &w.0) != Some(&lang) { let i = crate::i18n::I18n::new(&lang); *w = Some((lang, i)); }
    w.as_ref().map(|w| w.1.t(&format!("ss.err.{what}"), &[])).unwrap_or_default()
}
fn word(n: No) -> &'static str { match n { No::Cut => "cut", No::Full | No::Big => "much", No::Refused => "there", No::Fault => "fault" } }
/// A choice of how a page looks that the gaming PC would keep: the page shows it all the same, so nothing is said.
fn only_a_look(name: &str, args: &Value) -> bool {
    let k = args.get("key").and_then(Value::as_str).unwrap_or("");
    (name == "bgs_settings_set" && k.starts_with("ui.")) || (name == "wp_setting" && matches!(k, "orient" | "trail"))
}

/// None: it was turned (or refused), Some: this device carries it out itself.
pub fn turn<R: Runtime>(inv: Invoke<R>) -> Option<Invoke<R>> {
    if !super::is_screen() { return Some(inv); }
    turn_to(inv, &asker(), super::same())
}

pub(super) fn turn_to<R: Runtime>(inv: Invoke<R>, asker: &Asker, same: bool) -> Option<Invoke<R>> {
    let name = inv.message.command().to_string();
    let args = match inv.message.payload() { InvokeBody::Json(v) => v.clone(), _ => Value::Null };
    let win = inv.message.webview();
    match class(&name) {
        Some(Class::Here) if name == "get_state" => { inv.resolver.respond(Ok(state_now())); return None; }
        Some(Class::Here) => return Some(inv),
        Some(Class::Ask(_) | Class::Does(_)) if !changes(&name, args.get("force") == Some(&json!(true))) => {}
        // (an action: the player's switch on the gaming PC. That PC looks at it again)
        Some(Class::Ask(_) | Class::Does(_)) if lock(&TOLD)["acts"] != false => {}
        Some(Class::Ask(_) | Class::Does(_)) => {
            if !only_a_look(&name, &args) { let _ = win.emit("second-no", json!({ "cmd": name, "known": true, "why": "off" })); }
            inv.resolver.reject(say("off"));
            return None;
        }
        c => {
            // (a press of the player: the page says where it works)
            if !only_a_look(&name, &args) { let _ = win.emit("second-no", json!({ "cmd": name, "known": c.is_some() })); }
            inv.resolver.reject(say("there"));
            return None;
        }
    }
    if !same { inv.resolver.reject(say("version")); return None; }
    let args = serde_json::to_vec(&args).unwrap_or_default();
    // (an action that does not fit was not carried out: said as that. The page keeps what the player typed)
    if name.len() + args.len() + 16 > crate::g2g::ask::MAX_ASK && matches!(class(&name), Some(Class::Does(_))) { inv.resolver.reject(say("big")); return None; }
    let slow = line(&name, &args) != Some(Kind::Light);
    let (to, what) = (inv.resolver, name.clone());
    asker.ask(&name, args, slow, Box::new(move |r| {
        let utf8 = |b: Vec<u8>| String::from_utf8(b).ok().filter(|t| super::args::one_value(t)).ok_or(No::Fault);
        match r.and_then(|r| Ok(match r { Ok(b) => Ok(utf8(b)?), Err(b) => Err(utf8(b)?) })) {
            Ok(Ok(t)) => to.respond(Ok(InvokeResponseBody::Json(t))),
            Ok(Err(e)) => to.reject(serde_json::from_str::<Value>(&e).unwrap_or(Value::Null)),
            Err(n) => {
                if n == No::Refused { let _ = win.emit("second-no", json!({ "cmd": what, "known": true })); }
                to.reject(say(word(n)))
            }
        }
    }));
    None
}

// ---------------------------------------------------------------- what the gaming PC tells
pub const STATE: usize = 0;
pub const ROUTE: usize = 1;
static TOLD: Mutex<Value> = Mutex::new(Value::Null);
/// (goes up with each new one, the route view of the map as JSON)
static MAP: Mutex<(u64, String)> = Mutex::new((0, String::new()));
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// On the connection's thread.
pub fn heard(kind: u8, b: Vec<u8>) {
    let Ok(v) = serde_json::from_slice::<Value>(&b) else { return };
    match kind as usize {
        STATE if v.is_object() => { *lock(&TOLD) = v; tell_page(); }
        ROUTE if v.is_object() || v.is_null() => {
            let mut g = lock(&MAP);
            *g = (g.0 + 1, v.to_string());
            drop(g);
            if let Some(app) = crate::menu::APP.get() { let _ = app.emit("slingshot", ()); }
        }
        _ => {}
    }
}
/// The page's picture of the game and of the line: what the gaming PC said last. While the line is cut the game does not count as running, whatever was said.
pub fn state_now() -> Value { state_of(lock(&TOLD).clone(), super::line(), super::other()) }
pub(super) fn state_of(told: Value, line: (u8, i64), other: Option<String>) -> Value {
    let mut v = if told.is_object() { told } else { serde_json::to_value(crate::journal::State::default()).unwrap_or_default() };
    if let Some(m) = v.as_object_mut() { m.shift_remove("acts"); }   // (for `turn_to`, no page needs it)
    (v["link"], v["link_t"], v["link_other"]) = (json!(line.0), json!(line.1), json!(other));
    if line.0 != 1 { v["game_running"] = json!(false); }
    v
}
pub fn tell_page() { if let Some(app) = crate::menu::APP.get() { let _ = app.emit("journal-state", state_now()); } }
/// It is over: nothing of the gaming PC stays in memory.
pub fn forget() { *lock(&TOLD) = Value::Null; let mut g = lock(&MAP); *g = (g.0 + 1, "null".into()); }
/// The gaming PC's Slingshot route for the map window, when it is another one than `seen`.
pub fn map_view(seen: u64) -> Option<(u64, String)> { let g = lock(&MAP); (g.0 != seen).then(|| g.clone()) }
