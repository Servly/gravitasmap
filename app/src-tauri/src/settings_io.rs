//! The settings on disk (settings.json, key "combat_settings"): every value read back with the plugin's own limits (settings.py), a value that
//! is missing or not valid keeps its default.
use crate::combat;
use crate::host::Settings;
use serde_json::{json, Value};

fn clamp(v: Option<&Value>, lo: i64, hi: i64, default: i64) -> i64 {
    v.and_then(Value::as_i64).map(|x| x.clamp(lo, hi)).unwrap_or(default)
}

fn flag(v: Option<&Value>, default: bool) -> bool {
    v.and_then(Value::as_bool).unwrap_or(default)
}

impl Settings {
    /// How long this timed window stays, seconds: its own "secs" when set, else its default (combat::SECS).
    pub fn secs(&self, key: &str) -> f64 {
        match self.win.iter().find(|(k, _)| *k == key) {
            Some((_, w)) if w.secs > 0 => w.secs as f64,
            _ => combat::SECS.iter().find(|(k, _)| *k == key).map(|x| x.1).unwrap_or(0.0),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut win: serde_json::Map<String, Value> = self.win.iter().map(|(k, w)| (k.to_string(), json!({
            "on": w.on, "x": w.x, "y": w.y, "dx": w.dx, "dy": w.dy, "colour": w.colour, "when": w.when,
            "shape": [w.shape.0, w.shape.1, w.shape.2, w.shape.3], "persp": w.persp, "tilt": w.tilt, "ground": w.ground, "size": w.size, "opacity": w.opacity, "z": w.z, "secs": w.secs,
        }))).collect();
        // windows of another build: written back as they were (a known window always wins)
        for (k, v) in &self.kept_win { win.entry(k.clone()).or_insert_with(|| v.clone()); }
        json!({
            "combat_on": self.combat_on, "calm_s": self.calm_s, "sc_ends": self.sc_ends, "report_s": self.report_s, "drop_lost": self.drop_lost,
            "hide_maps": self.hide_maps, "look_hide": self.look_hide, "keep_hidden_in_panel": self.keep_hidden_in_panel, "bonds": self.bonds, "rows": self.rows, "sort": self.sort, "order": self.order,
            "brief": self.brief, "feed_rows": self.feed_rows, "preview_s": self.preview_s, "wing_bonus_on": self.wing_bonus_on, "wing_bonus_op": self.wing_bonus_op, "claim_bonds": self.claim_bonds, "claims_note": self.claims_note, "claims_dedupe": self.claims_dedupe, "claims_fix": self.claims_fix, "always": self.always, "show_gone": self.show_gone, "auto": self.auto,
            "bg": self.bg, "opacity": self.opacity, "size_auto": self.size_auto, "size_pct": self.size_pct, "front": self.front, "boot": self.boot, "keys": self.keys, "look_btn": self.look_btn, "look_hold": self.look_hold, "win": Value::Object(win),
        })
    }

    /// Takes what is saved over the defaults, within the plugin's limits.
    pub fn apply_json(&mut self, v: &Value) {
        let d = Settings::default();
        self.combat_on = flag(v.get("combat_on"), d.combat_on);
        self.calm_s = clamp(v.get("calm_s"), 3, 60, d.calm_s);
        self.sc_ends = flag(v.get("sc_ends"), d.sc_ends);
        self.report_s = v.get("report_s").and_then(Value::as_f64).map(|x| x.clamp(5.0, 600.0)).unwrap_or(d.report_s);
        self.drop_lost = flag(v.get("drop_lost"), d.drop_lost);
        self.hide_maps = flag(v.get("hide_maps"), d.hide_maps);
        self.look_hide = flag(v.get("look_hide"), d.look_hide);
        self.bonds = flag(v.get("bonds"), d.bonds);
        self.rows = clamp(v.get("rows"), 1, 20, d.rows);
        self.sort = if v.get("sort").and_then(Value::as_str) == Some("s") { "s".into() } else { "v".into() };
        self.order = match v.get("order").and_then(Value::as_array) {
            Some(a) => a.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(12).collect(),
            None => d.order.clone(),
        };
        self.wing_bonus_on = flag(v.get("wing_bonus_on"), d.wing_bonus_on);
        self.claim_bonds = flag(v.get("claim_bonds"), d.claim_bonds);
        self.claims_note = flag(v.get("claims_note"), d.claims_note);
        self.claims_dedupe = flag(v.get("claims_dedupe"), d.claims_dedupe);
        self.claims_fix = flag(v.get("claims_fix"), d.claims_fix);
        self.keep_hidden_in_panel = flag(v.get("keep_hidden_in_panel"), d.keep_hidden_in_panel);
        self.feed_rows = clamp(v.get("feed_rows"), 1, 10, d.feed_rows);
        self.preview_s = clamp(v.get("preview_s"), 5, 60, d.preview_s);
        self.brief = flag(v.get("brief"), d.brief);
        self.wing_bonus_op = flag(v.get("wing_bonus_op"), d.wing_bonus_op);
        self.always = flag(v.get("always"), d.always);
        self.show_gone = flag(v.get("show_gone"), d.show_gone);
        self.auto = flag(v.get("auto"), d.auto);
        self.bg = flag(v.get("bg"), d.bg);
        self.opacity = clamp(v.get("opacity"), 40, 100, d.opacity);
        self.size_auto = flag(v.get("size_auto"), d.size_auto);
        self.size_pct = clamp(v.get("size_pct"), 50, 200, d.size_pct);
        self.front = flag(v.get("front"), d.front);
        self.boot = flag(v.get("boot"), d.boot);
        self.keys = flag(v.get("keys"), d.keys);
        self.look_btn = v.get("look_btn").and_then(Value::as_str).filter(|b| ["m3", "m4", "m5"].contains(b)).unwrap_or("m3").to_string();
        self.look_hold = flag(v.get("look_hold"), d.look_hold);
        if let Some(wins) = v.get("win").and_then(Value::as_object) {
            for (key, saved) in wins {
                let Some((_, w)) = self.win.iter_mut().find(|(k, _)| *k == key.as_str()) else { self.kept_win.insert(key.clone(), saved.clone()); continue };
                w.on = flag(saved.get("on"), w.on);
                w.x = saved.get("x").and_then(Value::as_f64).unwrap_or(w.x);
                w.y = saved.get("y").and_then(Value::as_f64).unwrap_or(w.y);
                w.dx = saved.get("dx").and_then(Value::as_f64).map(|x| x.clamp(-150.0, 150.0)).unwrap_or(w.dx);
                w.dy = saved.get("dy").and_then(Value::as_f64).map(|x| x.clamp(-100.0, 100.0)).unwrap_or(w.dy);
                if let Some(c) = saved.get("colour").and_then(Value::as_str).filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit())) { w.colour = c.to_string(); }
                w.persp = flag(saved.get("persp"), w.persp);
                w.tilt = saved.get("tilt").and_then(Value::as_i64).map(|g| g.clamp(0, 200)).unwrap_or(w.tilt);
                w.ground = saved.get("ground").and_then(Value::as_i64).map(|g| g.clamp(-1, 100)).unwrap_or(w.ground);
                w.size = saved.get("size").and_then(Value::as_i64).map(|g| if g < 0 { -1 } else { g.clamp(30, 200) }).unwrap_or(w.size);
                w.opacity = saved.get("opacity").and_then(Value::as_i64).map(|g| if g < 0 { -1 } else { g.clamp(10, 100) }).unwrap_or(w.opacity);
                w.z = saved.get("z").and_then(Value::as_i64).map(|g| g.clamp(-100, 100)).unwrap_or(w.z);
                w.secs = saved.get("secs").and_then(Value::as_i64).map(|g| if g <= 0 { -1 } else { g.min(600) }).unwrap_or(w.secs);
                if let Some(wh) = saved.get("when").and_then(Value::as_str).filter(|wh| combat::WHEN.iter().any(|(k, _)| k == wh)) { w.when = wh.to_string(); }
                if let Some(s) = saved.get("shape").and_then(Value::as_array).filter(|s| s.len() == 4) {
                    w.shape = (s[0].as_f64().unwrap_or(0.0), s[1].as_i64().unwrap_or(0), s[2].as_i64().unwrap_or(100), s[3].as_i64().unwrap_or(100));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A timed window keeps the duration set for it, its own default stays until then, and the pages hold the same defaults.
    #[test]
    fn a_timed_windows_duration_is_its_own_until_set() {
        let mut s = Settings::default();
        assert_eq!((s.secs("alert"), s.secs("banner"), s.secs("shortcuts"), s.secs("modecard"), s.secs("lookwarn"), s.secs("xenoreport")), (120.0, 4.0, 10.0, 4.0, 5.0, 60.0));
        s.apply_json(&json!({"win": {"banner": {"secs": 8}, "shortcuts": {"secs": 9999}}}));
        assert_eq!((s.secs("banner"), s.secs("shortcuts"), s.secs("modecard")), (8.0, 600.0, 4.0));
        let again = { let mut c = Settings::default(); c.apply_json(&s.to_json()); c };
        assert_eq!(again.secs("banner"), 8.0);
        s.apply_json(&json!({"win": {"banner": {"secs": -1}}}));
        assert_eq!(s.secs("banner"), 4.0);
        // the way the menu and Edit HUD really send it (combat_setting, then live.rs): a dotted key set into what to_json gave, then apply_json
        let send = |s: &mut Settings, key: &str, v: serde_json::Value| { let mut cur = s.to_json(); crate::live::set_path(&mut cur, key, v); s.apply_json(&cur); };
        let mut m = Settings::default();
        send(&mut m, "win.banner.secs", json!(9));
        send(&mut m, "win.alert.secs", json!(45));
        assert_eq!((m.secs("banner"), m.secs("alert"), m.to_json()["win"]["banner"]["secs"].as_i64()), (9.0, 45.0, Some(9))); // (the pages read it from here)
        send(&mut m, "win.banner.when", json!("ext"));
        assert_eq!(m.secs("banner"), 9.0); // (another setting of the window leaves it)
        send(&mut m, "win.banner.secs", json!(-1));
        assert_eq!((m.secs("banner"), m.secs("alert")), (4.0, 45.0));
        send(&mut m, "report_s", json!(45));
        assert_eq!(m.to_json()["report_s"].as_f64(), Some(45.0));
        let page = include_str!("../../src/hudgroups.js");
        for (key, secs) in combat::SECS { assert!(page.contains(&format!("{key}: {}", *secs as i64)), "hudgroups.js SECS does not say {key}: {secs}"); }
    }

    /// A window this build does not have (as the Lookout windows were for 0.9.77; made-up keys since 0.9.78 has them again): no ghost window, and its saved settings are written back unchanged.
    #[test]
    fn windows_of_another_build_are_kept_and_not_drawn() {
        let saved = json!({"rows": 7, "win": {
            "oldwin": {"on": true, "x": 1.5, "y": 80.0, "dx": 3.0, "dy": -2.0, "colour": "#3ddc84", "when": "always"},
            "oldwarn": {"on": true, "x": 38.0, "y": 21.5},
            "status": {"on": false, "x": 12.5}
        }});
        let mut s = Settings::default();
        let known = s.win.len();
        s.apply_json(&saved);
        assert_eq!(s.win.len(), known, "no window is added");
        assert!(!s.win.iter().any(|(k, _)| *k == "oldwin" || *k == "oldwarn"));
        assert_eq!(s.rows, 7);
        let st = s.win.iter().find(|(k, _)| *k == "status").unwrap();
        assert!(!st.1.on && st.1.x == 12.5, "a known window is read as before");
        let out = s.to_json();
        assert_eq!(out["win"]["oldwin"], saved["win"]["oldwin"]);
        assert_eq!(out["win"]["oldwarn"], saved["win"]["oldwarn"]);
        assert_eq!(out["win"]["status"]["x"], 12.5);
        // saved again and read again (the app writes the settings back on every change): still the same
        let mut t = Settings::default();
        t.apply_json(&out);
        assert_eq!(t.to_json(), out);
        // defaults without any foreign window write nothing extra
        assert!(Settings::default().to_json()["win"].get("oldwin").is_none());
    }

    /// Each window leans as much as it is set to: kept, limited, and off (as before this setting) still means flat.
    #[test]
    fn a_windows_perspective_amount_is_kept() {
        let mut s = Settings::default();
        let of = |s: &Settings| { let w = &s.win.iter().find(|(k, _)| *k == "fight").unwrap().1; (w.persp, w.tilt, w.lean()) };
        assert_eq!(of(&s), (true, 100, 1.0));
        s.apply_json(&json!({"win": {"fight": {"tilt": 60}}}));
        assert_eq!(of(&s), (true, 60, 0.6));
        s.apply_json(&json!({"win": {"fight": {"tilt": 999}}}));
        assert_eq!(of(&s), (true, 200, 2.0));
        // settings saved by an earlier version: perspective switched off, no amount
        let mut old = Settings::default();
        old.apply_json(&json!({"win": {"fight": {"persp": false}}}));
        assert_eq!(of(&old), (false, 100, 0.0));
        let mut again = Settings::default();
        again.apply_json(&s.to_json());
        assert_eq!(of(&again), (true, 200, 2.0));
    }

    #[test]
    fn settings_round_trip_and_limits() {
        let mut a = Settings::default();
        a.rows = 9; a.preview_s = 25; a.sort = "s".into(); a.bg = true; a.opacity = 70; a.look_hide = false; a.order = vec!["Corsair".into()];
        a.win[0].1.on = false; a.win[1].1.x = 12.5; a.win[2].1.colour = "#3ddc84".into();
        let mut b = Settings::default();
        b.apply_json(&a.to_json());
        assert_eq!(b.to_json(), a.to_json(), "what is saved comes back as it was");
        let mut c = Settings::default();
        c.apply_json(&json!({"rows": 99, "preview_s": 999, "calm_s": 1, "opacity": 5, "size_pct": 999, "report_s": 1, "sort": "x", "order": [" a ", "", "b"], "win": {"status": {"colour": "red", "when": "nonsense", "dx": 999}}}));
        assert_eq!((c.rows, c.calm_s, c.opacity, c.size_pct, c.report_s), (20, 3, 40, 200, 5.0));
        assert_eq!(c.preview_s, 60, "a Preview never lasts more than a minute");
        assert_eq!(c.sort, "v");
        assert_eq!(c.order, vec!["a", "b"]);
        let st = &c.win[0].1;
        assert_eq!((st.colour.as_str(), st.dx), ("#ff7100", 150.0));
        assert_ne!(st.when, "nonsense");
        let mut d = Settings::default();
        d.apply_json(&json!({}));
        assert_eq!(d.to_json(), Settings::default().to_json(), "nothing saved: the defaults");
    }
}
