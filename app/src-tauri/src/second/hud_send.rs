//! Live, the gaming PC's side: the windows of the in-game HUD as they are at this moment, for the second screen to draw. What goes over is what the HUD is drawn FROM (each window's
//! card, place and look), not a picture: the second screen paints them with the same code (hud_show.rs), so they are the same pictures and the gaming PC paints nothing twice.
//! Only while somebody looks: the HUD's loop (live.rs) asks `watched` once for each of its drawings, and that is one look at a number while nobody does.
use crate::hud::slots::Slots;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

/// The look of a window: (lean, ground, size, opacity, stacking), as live.rs has it.
pub type Look = HashMap<String, (f64, i64, i64, i64, i64)>;

/// the last question (milliseconds)
static ASKED: AtomicI64 = AtomicI64::new(0);
const WATCHED: i64 = 2500;

#[derive(Default)]
struct Kept {
    /// goes up with every change, and begins at the clock: after a start of the app it is never a number the second screen has seen
    rev: u64,
    at: i64,
    /// nothing shows, and why ("" while something does)
    why: &'static str,
    base: Value,
    /// (window, the change it came with, its card and place, its look)
    items: Vec<(String, u64, Value, Value)>,
}
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
fn lock() -> MutexGuard<'static, Option<Kept>> { KEPT.lock().unwrap_or_else(|e| e.into_inner()) }
pub(super) fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }

/// Does a second screen look at Live now?
pub fn watched() -> bool { let a = ASKED.load(Relaxed); a != 0 && (0..WATCHED).contains(&(now() - a)) }

/// What stands for all the windows together.
pub struct Base<'a> { pub size: (f64, f64), pub scale: f64, pub ground: bool, pub lang: &'a str, pub opacity: i64, pub gui: i64 }

/// The HUD has something to show (also while the game is not in front: the PC's own windows hide then, this screen is not over the game).
pub fn keep(items: &[Value], b: Base, columns: &Slots, look: &Look) {
    let cols: Map<String, Value> = columns.iter().map(|(k, c)| (k.clone(), json!([c.0, c.1]))).collect();
    let base = json!({ "w": b.size.0, "h": b.size.1, "scale": b.scale, "ground": b.ground, "lang": b.lang, "op": b.opacity, "gui": b.gui, "cols": cols });
    let new = items.iter().filter(|a| !a[1].is_null()).filter_map(|a| {
        let k = a[0].as_str()?;
        let l = look.get(k).copied().unwrap_or((1.0, -1, -1, -1, if k == "editchip" { 1000 } else { 0 }));
        Some((k.to_string(), 0, a.clone(), json!([l.0, l.1, l.2, l.3, l.4])))
    }).collect();
    put("", base, new);
}
/// Nothing shows.
pub fn none(why: &'static str) { put(why, Value::Null, vec![]); }

fn put(why: &'static str, base: Value, mut items: Vec<(String, u64, Value, Value)>) {
    let mut g = lock();
    let t = now();
    let k = g.get_or_insert_with(|| Kept { rev: t as u64, ..Default::default() });
    let next = k.rev + 1;
    let mut new = k.why != why || k.base != base || k.items.len() != items.len();
    for (i, a) in items.iter_mut().enumerate() {
        a.1 = k.items.iter().find(|o| o.0 == a.0 && o.2 == a.2 && o.3 == a.3).map_or(next, |o| o.1);
        new |= a.1 == next || k.items.get(i).is_none_or(|o| o.0 != a.0);
    }
    k.at = t;
    if new { (k.rev, k.why, k.base, k.items) = (next, why, base, items); }
}

/// The answer for the second screen: everything, or for a window that has not changed since `rev` only its name.
pub fn frame(rev: u64) -> Value {
    ASKED.store(now(), Relaxed);
    let g = lock();
    // (the HUD's loop has not come by yet, or it rests because every mode is off)
    let Some(k) = g.as_ref().filter(|k| now() - k.at < WATCHED) else { return json!({ "rev": 0, "why": "off" }) };
    if rev == k.rev { return json!({ "rev": rev, "same": true }); }
    let all = rev > k.rev;
    let items: Vec<Value> = k.items.iter().map(|(n, r, a, l)| if all || *r > rev { json!([n, r, a, l]) } else { json!([n, r]) }).collect();
    json!({ "rev": k.rev, "why": k.why, "base": k.base, "items": items })
}
/// The second screen went: nothing of it is kept.
pub fn over() { ASKED.store(0, Relaxed); *lock() = None; }

/// The picture of the System Map window, which is no text: its points packed, as text.
pub fn map(id: u64) -> Value {
    let Some(s) = crate::mapcap::current().filter(|s| s.id == id && s.rgba.len() == s.w as usize * s.h as usize * 4) else { return Value::Null };
    use std::io::Write;
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    if z.write_all(&s.rgba).is_err() { return Value::Null; }
    let Ok(b) = z.finish() else { return Value::Null };
    json!({ "id": id, "w": s.w, "h": s.h, "z": b.iter().map(|x| format!("{x:02x}")).collect::<String>() })
}
