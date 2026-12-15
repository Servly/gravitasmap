//! Where each window starts on its plane (Burak: "panels must stay where they are put"). Windows on one plane follow one another downwards,
//! so a window that was off, hidden or empty used to pull every window below it up. The starts are taken once from the frame with every
//! window up (made-up data, Host::layout_frame) and each window keeps its own.

use super::place;
use serde_json::Value;
use std::collections::HashMap;

/// the room left between a window and the one under it (of the plane's height): slanted edges touched without it
const GAP: f64 = 0.02;

/// window key -> (the plane it is on, its start on that plane)
pub type Slots = HashMap<String, (String, f64)>;

/// The order down a plane: Bounty, then Slingshot (both on from the start: the places they always had), then the others. The Kill Feed
/// stands where Slingshot does (no room of its own above the game's own HUD): it is laid right before it and takes no room. On a plane
/// of its own it comes after all the others.
fn rank(key: &str, feed_shares: bool) -> u8 {
    match key { "bounty" => 0, "feed" => if feed_shares { 1 } else { 4 }, "slingshot" => 2, _ => 3 }
}

/// Do the Kill Feed and Slingshot stand on one plane (the Kill Feed in Slingshot's place)?
fn feed_shares(slots: &Slots) -> bool {
    matches!((slots.get("feed"), slots.get("slingshot")), (Some(f), Some(s)) if f.0 == s.0)
}

/// Does the window after this one start below it? Not after a Kill Feed that stands in Slingshot's place.
pub fn takes_room(slots: &Slots, key: &str) -> bool {
    !(key == "feed" && feed_shares(slots))
}

fn key_of(item: &Value) -> &str {
    item.get(0).and_then(Value::as_str).unwrap_or("")
}

/// The items in the order they are laid down their planes (otherwise as they came).
pub fn ordered<'a>(items: &'a [Value], slots: &Slots) -> Vec<&'a Value> {
    in_order(items, feed_shares(slots))
}

fn in_order(items: &[Value], feed_shares: bool) -> Vec<&Value> {
    let mut v: Vec<&Value> = items.iter().collect();
    v.sort_by_key(|i| rank(key_of(i), feed_shares));
    v
}

/// The starts from a frame with every window up. `vend` paints an item at a start and says where it ends.
pub fn slots(frame: &[Value], w: f64, h: f64, mut vend: impl FnMut(&Value, &[Value], f64) -> Option<f64>) -> Slots {
    let mut out = Slots::new();
    let mut cursor: HashMap<String, f64> = HashMap::new();
    let plane_of = |k: &str| frame.iter().find(|i| key_of(i) == k).and_then(|i| i.get(6)).and_then(Value::as_array).and_then(|p| place::cursor_key(p));
    let feed_shares = plane_of("feed").is_some() && plane_of("feed") == plane_of("slingshot");
    for item in in_order(frame, feed_shares) {
        let Some(p) = item.get(6).and_then(Value::as_array) else { continue };
        let Some(ck) = place::cursor_key(p) else { continue };
        let Some(mut v0) = cursor.get(&ck).copied().or_else(|| place::start_of(p, w, h)) else { continue };
        let key = key_of(item);
        // (the Thargoid card stands where Targets by value does: one place, never both in a fight)
        let shares = key == "thargoid" && out.get("targets").is_some_and(|t| t.0 == ck);
        if shares { v0 = out["targets"].1; }
        out.insert(key.to_string(), (ck.clone(), v0));
        if !shares && !(key == "feed" && feed_shares) {
            if let Some(v) = vend(item, p, v0) { cursor.insert(ck, v + GAP); }
        }
    }
    out
}

/// Where a window starts now: its own start; lower only when the window above it has grown past it (never one on another).
pub fn start(slots: &Slots, key: &str, plane: &str, after_above: f64) -> f64 {
    match slots.get(key) {
        Some((p, v)) if p == plane => after_above.max(*v),
        _ => after_above,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_kill_feed_stands_where_slingshot_does() {
        let item = |k: &str| json!([k, {}, 0, 0, "", null, ["plane", "info"]]);
        let frame = vec![item("target"), item("feed"), item("bounty"), item("slingshot")];
        let s = slots(&frame, 1920.0, 1080.0, |_, _, v0| Some(v0 + 0.3));
        assert_eq!(s["feed"].1, s["slingshot"].1);
        assert!(s["target"].1 > s["slingshot"].1);
        let order: Vec<&str> = ordered(&frame, &s).into_iter().map(key_of).collect();
        assert_eq!(order, vec!["bounty", "feed", "slingshot", "target"]);
        assert!(!takes_room(&s, "feed") && takes_room(&s, "slingshot"));
        // on a plane of its own it takes its room there like any window
        let mut apart = s.clone();
        apart.get_mut("feed").unwrap().0 = "comms".into();
        assert!(takes_room(&apart, "feed"));
        assert_eq!(ordered(&frame, &apart).into_iter().map(key_of).last(), Some("feed"));
    }
}
