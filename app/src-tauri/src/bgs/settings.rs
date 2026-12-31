//! BGS Watch, its settings (the key `bgs` in settings.json). OFF by default.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub on: bool,
    /// "use the last N screenshots"
    pub n: u32,
    /// pages taken within this many minutes of each other are one snapshot
    pub window_min: u32,
    /// the band the charts draw, influence in percent, editable by the player (default 50 and 65, always 0..100 and low below high).
    /// Below the low edge there is a risk of losing control of the systems, above the high edge unwanted states can happen: both are risks.
    pub low: f32,
    pub high: f32,
    /// a value that moves more than this many points since the last snapshot is marked
    pub jump: f32,
    /// use the glyph shapes learned from the player's corrections (bgs_learned.bin) when reading
    pub use_learned: bool,
    /// a screenshot folder other than the game's default (empty = default)
    pub shots_dir: String,
    /// the faction number the player typed to build the link to the Inara page (digits only, never used by the app itself, only to open the page in the browser)
    pub inara_id: String,
    /// a change smaller than this (points) is drawn pale in the charts
    pub minor: f32,
    /// a tick is assumed when at least this share (percent) of the systems changed between two snapshots
    pub tick_pct: f32,
    /// show (Pop: N) next to the systems. The numbers come from Spansh (https://spansh.co.uk): the names of the systems go out, nothing else.
    pub population: bool,
    /// what the player left in the BGS bar (compare with, view, show, sorting...) and on the Report tab (sections, Faction Name): kept so the page opens as it
    /// was left. Names are fixed (UI_KEYS), values short. A broken value here never costs the player the other settings (ui_map).
    #[serde(deserialize_with = "ui_map")]
    pub ui: std::collections::BTreeMap<String, Value>,
}

/// the options of the BGS pages that are remembered (the same list as UI_KEYS in bgs-ui.js)
pub const UI_KEYS: &[&str] = &["res", "tmode", "base", "days", "msort", "rfilter", "tsort", "hsort", "hmode", "tmore", "rep", "faction"];
/// the sections of the Report tab (ui.rep in bgs-ui.js): `rep` holds true or false for each, a section that is not in it is ticked
pub const REP_SECTIONS: &[&str] = &["att", "drops", "gains", "cross", "tick"];
/// the Faction Name of the report is kept as it was typed, up to this many characters (maxlength in bgs-tick.js)
pub const FACTION_MAX: usize = 60;

/// may this value be kept under this option? `faction` is the player's own text: any letters, but one line and no backtick (it would end the report's block in Discord)
fn ui_ok(name: &str, v: &Value) -> bool {
    match (name, v) {
        ("rep", Value::Object(o)) => o.iter().all(|(k, x)| REP_SECTIONS.contains(&k.as_str()) && x.is_boolean()),
        ("faction", Value::String(t)) => t.chars().count() <= FACTION_MAX && !t.chars().any(|c| c.is_control() || c == '`'),
        ("rep" | "faction", _) => false,
        (_, Value::String(t)) => t.len() <= 20 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
        (_, Value::Number(n)) => n.as_f64().map_or(false, |x| x.is_finite() && x.abs() <= 1000.0),
        _ => false,
    }
}

/// The page options of a saved or imported file. A Report tab value that is not allowed (wrong type, too long, an unknown section) is left out, so the page opens
/// with its default for it. The other options are read as they always were.
fn ui_map<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeMap<String, Value>, D::Error> {
    let Value::Object(o) = Value::deserialize(d)? else { return Ok(Default::default()) };
    Ok(o.into_iter().filter_map(|(k, mut v)| {
        if let ("rep", Value::Object(r)) = (k.as_str(), &mut v) { r.retain(|s, x| REP_SECTIONS.contains(&s.as_str()) && x.is_boolean()); }
        (!matches!(k.as_str(), "rep" | "faction") || ui_ok(&k, &v)).then_some((k, v))
    }).collect())
}

impl Default for Settings {
    fn default() -> Self { Settings { on: false, n: 8, window_min: 5, low: 50.0, high: 65.0, jump: 3.0, use_learned: true, shots_dir: String::new(), inara_id: String::new(), minor: 0.1, tick_pct: 20.0, population: true, ui: Default::default() } }
}

pub fn get() -> Settings { from_value(crate::store::read().get("bgs")) }

pub fn from_value(v: Option<&Value>) -> Settings {
    let mut s: Settings = v.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    s.n = s.n.clamp(1, 600);
    s.window_min = s.window_min.clamp(1, 60);
    s
}

/// checks one value and returns the settings with it applied
pub fn apply(mut s: Settings, key: &str, v: &Value) -> Result<Settings, String> {
    let num = |lo: f64, hi: f64| v.as_f64().filter(|x| x.is_finite() && *x >= lo && *x <= hi).ok_or_else(|| format!("{key} must be a number from {lo} to {hi}"));
    match key {
        "use_learned" => s.use_learned = v.as_bool().ok_or("use_learned must be true or false")?,
        "on" => s.on = v.as_bool().ok_or("on must be true or false")?,
        "n" => s.n = num(1.0, 600.0)?.round() as u32,
        "window_min" => s.window_min = num(1.0, 60.0)?.round() as u32,
        "low" => s.low = num(0.0, 100.0)? as f32,
        "high" => s.high = num(0.0, 100.0)? as f32,
        "jump" => s.jump = num(0.1, 50.0)? as f32,
        "inara_id" => {
            let t = v.as_str().ok_or("inara_id must be text")?.trim();
            if t.len() > 12 || !t.chars().all(|c| c.is_ascii_digit()) { return Err("the faction number is digits only".into()); }
            s.inara_id = t.to_string();
        }
        "band" => {
            // both edges together, so a new band like 70 to 80 is never refused because the old high edge is still 65
            let a = v.as_array().filter(|a| a.len() == 2).ok_or("band must be two numbers")?;
            let f = |x: &Value| x.as_f64().filter(|n| n.is_finite() && (0.0..=100.0).contains(n)).ok_or("the band edges are numbers from 0 to 100");
            s.low = f(&a[0])? as f32; s.high = f(&a[1])? as f32;
            if s.low >= s.high { return Err("low must be below high".into()); }
        }
        "population" => s.population = v.as_bool().ok_or("population must be true or false")?,
        k if k.starts_with("ui.") => {
            let name = &k[3..];
            if !UI_KEYS.contains(&name) { return Err(format!("unknown option {name}")); }
            if !ui_ok(name, v) { return Err(format!("{name} has a value that is not allowed")); }
            s.ui.insert(name.to_string(), v.clone());
        }
        "minor" => s.minor = num(0.1, 5.0)? as f32,
        "tick_pct" => s.tick_pct = num(2.0, 90.0)? as f32,
        "shots_dir" => {
            let t = v.as_str().ok_or("shots_dir must be text")?.trim();
            if t.len() > 260 || t.chars().any(|c| c.is_control()) { return Err("that folder name is not valid".into()); }
            s.shots_dir = t.to_string();
        }
        _ => return Err(format!("unknown setting {key}")),
    }
    if s.low >= s.high && (key == "low" || key == "high") { return Err("low must be below high".into()); }
    Ok(s)
}

pub fn set(key: &str, v: &Value) -> Result<Settings, String> {
    let s = apply(get(), key, v)?;
    if !crate::store::set(&[("bgs", json!(s))]) { return Err("the settings could not be saved".into()); }
    Ok(s)
}

#[cfg(test)]
mod t0952 {
    use super::*;
    use serde_json::json;

    /// 0.9.52: a new band like 70 to 80 is saved as one pair, never refused because the old high edge is 65
    #[test]
    fn the_band_is_set_as_a_pair() {
        let s = Settings::default();
        assert!(apply(s.clone(), "low", &json!(70)).is_err(), "one edge alone cannot jump over the other (that was the old bug)");
        let t = apply(s.clone(), "band", &json!([70, 80])).unwrap();
        assert_eq!((t.low, t.high), (70.0, 80.0));
        assert!(apply(s.clone(), "band", &json!([80, 70])).is_err());
        assert!(apply(s.clone(), "band", &json!([50, 50])).is_err());
        assert!(apply(s.clone(), "band", &json!([-1, 50])).is_err());
        assert!(apply(s, "band", &json!([50])).is_err());
    }

    /// the options of the pages are remembered, only the known ones and only short values
    #[test]
    fn page_options_are_remembered_and_checked() {
        let s = Settings::default();
        let t = apply(s.clone(), "ui.base", &json!("6h")).unwrap();
        assert_eq!(t.ui.get("base"), Some(&json!("6h")));
        let t = apply(t, "ui.days", &json!(7)).unwrap();
        assert_eq!(t.ui.get("days"), Some(&json!(7)));
        assert!(apply(s.clone(), "ui.nonsense", &json!("x")).is_err());
        assert!(apply(s.clone(), "ui.base", &json!("a very long text that is not an option at all")).is_err());
        assert!(apply(s.clone(), "ui.base", &json!("<script>")).is_err());
        assert!(apply(s.clone(), "ui.base", &json!({"a": 1})).is_err());
        assert!(apply(s, "ui.days", &json!(1e9)).is_err());
    }

    #[test]
    fn population_is_on_by_default_and_can_be_switched_off() {
        let s = Settings::default();
        assert!(s.population);
        assert!(!apply(s.clone(), "population", &json!(false)).unwrap().population);
        assert!(apply(s, "population", &json!("no")).is_err());
        // a saved file from 0.9.51 (no new fields) still opens
        let old = json!({"on": true, "low": 55.0, "high": 70.0});
        let o = from_value(Some(&old));
        assert!(o.population && o.ui.is_empty() && o.low == 55.0);
    }
}

/// The Report tab: the ticked sections and the Faction Name come back after a restart
#[cfg(test)]
mod report_tab {
    use super::*;

    /// what the page gets after a restart: the settings are written as text, read again and handed over
    fn restart(s: &Settings) -> Settings { from_value(Some(&serde_json::from_str(&json!(s).to_string()).unwrap())) }
    fn name(t: &str) -> Result<Settings, String> { apply(Settings::default(), "ui.faction", &json!(t)) }
    fn all(on: bool) -> Value { json!({"att": on, "drops": on, "gains": on, "cross": on, "tick": on}) }

    #[test]
    fn the_faction_name_comes_back_exactly_as_typed() {
        for t in ["Test Faction", "  two  spaces and one after ", "Yıldız Çığ Öğüt İŞ", "Звёздный Союз", "Größe & Söhne", "\"Quotes\" 'and' <b>brackets</b> \\ / ${x}", "🚀 Fly 👨\u{200d}👩\u{200d}👧 Safe", "<script>alert(1)</script>", "银河", "-", "0"] {
            let s = restart(&name(t).unwrap());
            assert_eq!(s.ui.get("faction"), Some(&json!(t)));
        }
    }

    #[test]
    fn sixty_letters_are_kept_whatever_the_alphabet_and_one_more_is_not() {
        for c in ["a", "Я", "ş", "银", "🚀"] {
            assert_eq!(restart(&name(&c.repeat(60)).unwrap()).ui["faction"], json!(c.repeat(60)));
            assert!(name(&c.repeat(61)).is_err());
        }
        for bad in ["two\nlines", "a\rb", "```", "a`b", "tab\t", "nul\0"] { assert!(name(bad).is_err(), "{bad:?}"); }
        for bad in [json!(5), json!(true), Value::Null, json!(["x"]), json!({"a": "x"})] { assert!(apply(Settings::default(), "ui.faction", &bad).is_err(), "{bad}"); }
    }

    #[test]
    fn a_cleared_name_stays_cleared() {
        let s = apply(name("Test Faction").unwrap(), "ui.faction", &json!("")).unwrap();
        assert_eq!(restart(&s).ui.get("faction"), Some(&json!("")));
    }

    #[test]
    fn the_sections_come_back_also_when_all_are_off() {
        let some = json!({"att": true, "drops": false, "gains": true, "cross": false, "tick": true});
        for r in [all(false), all(true), some] {
            assert_eq!(restart(&apply(Settings::default(), "ui.rep", &r).unwrap()).ui.get("rep"), Some(&r));
        }
        for bad in [json!({"att": 1}), json!({"att": "true"}), json!({"other": true}), json!("att"), json!(1), json!([true]), json!(true), Value::Null] {
            assert!(apply(Settings::default(), "ui.rep", &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_first_start_and_an_old_file_have_neither() {
        assert!(Settings::default().ui.is_empty());
        let s = from_value(Some(&json!({"on": true, "low": 55.0, "ui": {"base": "6h", "days": 7}})));
        assert!(s.on && s.low == 55.0 && s.ui.len() == 2 && s.ui["base"] == json!("6h"), "nothing is made up, the page has its own default");
    }

    /// a file somebody edited or imported: the broken value is left out, everything else of BGS Watch stays as it was
    #[test]
    fn broken_values_in_the_file_cost_nothing_else() {
        let read = |ui: Value| {
            let s = from_value(Some(&json!({"on": true, "low": 55.0, "high": 70.0, "shots_dir": "D:\\Shots", "ui": ui})));
            assert!(s.on && s.low == 55.0 && s.high == 70.0 && s.shots_dir == "D:\\Shots");
            s.ui
        };
        for bad in [json!(5), json!(null), json!(["x"]), json!({}), json!("a".repeat(61)), json!("two\nlines"), json!("```")] {
            let u = read(json!({"base": "6h", "faction": bad, "rep": all(false)}));
            assert!(u.get("faction").is_none() && u["rep"] == all(false) && u["base"] == json!("6h"));
        }
        for bad in [json!("att"), json!(0), json!(null), json!([1, 2])] {
            let u = read(json!({"base": "6h", "faction": "Test Faction", "rep": bad}));
            assert!(u.get("rep").is_none() && u["faction"] == json!("Test Faction") && u["base"] == json!("6h"));
        }
        // one broken or unknown section: only that one is left out
        assert_eq!(read(json!({"rep": {"att": false, "drops": "no", "later": true, "tick": 0}}))["rep"], json!({"att": false}));
        // the whole block of page options is broken: it is empty, BGS Watch itself stays on
        for bad in [json!(5), json!(null), json!([1]), json!("x")] { assert!(read(bad).is_empty()); }
        // and a broken file can be written again at once
        let s = from_value(Some(&json!({"on": true, "ui": {"faction": 5, "rep": "x"}})));
        assert_eq!(restart(&apply(s, "ui.faction", &json!("Test Faction")).unwrap()).ui["faction"], json!("Test Faction"));
    }

    /// the settings file of Export and Import carries both (the whole `bgs` key goes)
    #[test]
    fn export_and_import_carry_them() {
        let s = apply(name("Звёздный \"Союз\" 🚀").unwrap(), "ui.rep", &all(false)).unwrap();
        let text = crate::appprefs::export_text(&json!({"bgs": s}));
        let got = crate::appprefs::import_pairs(&text).unwrap();
        assert_eq!(from_value(got.iter().find(|(k, _)| k == "bgs").map(|(_, v)| v)), s);
    }

    /// the page and this file name the same options and the same sections, and the box takes as many letters as are kept
    #[test]
    fn the_page_uses_the_same_lists() {
        let js = include_str!("../../../src/bgs-ui.js");
        let list = UI_KEYS.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ");
        assert!(js.contains(&format!("UI_KEYS = [{list}]")));
        let rep = REP_SECTIONS.iter().map(|k| format!("{k}: true")).collect::<Vec<_>>().join(", ");
        assert!(js.contains(&format!("rep: {{ {rep} }}")));
        assert!(include_str!("../../../src/bgs-tick.js").contains(&format!("id=\"rfac\" maxlength=\"{FACTION_MAX}\"")));
    }
}
