//! WAYPOINTS: the two windows as card models (JSON, drawn by hud/pieces_wp.rs): "Waypoints" (the places of this body, nearest first) and
//! "Waypoint Compass" (the arrow, the distance, the bearing). Numbers in a model are ROUNDED here: a card that did not change is not painted
//! again (live.rs compares the model), so a position that moved 2 m does not repaint the list.
use super::{geo, State, ARRIVE_MIN_M};
use crate::dbcard::tx;
use crate::i18n::I18n;
use serde_json::{json, Value};

/// "86 m", "2.33 km", "14.2 km", "310 km": the distance as the compass shows it.
pub fn dist_text(m: f64) -> String {
    let m = m.max(0.0);
    if m < 1000.0 { format!("{} m", m.round() as i64) }
    else if m < 10_000.0 { format!("{:.2} km", m / 1000.0) }
    else if m < 100_000.0 { format!("{:.1} km", m / 1000.0) }
    else { format!("{} km", (m / 1000.0).round() as i64) }
}

/// The list's distance, coarser so it changes less: 5 m steps under 100 m, 10 m under 1 km, 0.1 km under 10 km, then whole km.
pub fn dist_list(m: f64) -> String {
    let m = m.max(0.0);
    if m < 100.0 { format!("{} m", ((m / 5.0).round() * 5.0) as i64) }
    else if m < 1000.0 { format!("{} m", ((m / 10.0).round() * 10.0) as i64) }
    else if m < 10_000.0 { format!("{:.1} km", m / 1000.0) }
    else { format!("{} km", (m / 1000.0).round() as i64) }
}

/// An arrow's angle for the list: steps of 15 degrees, -180..180.
fn arrow15(turn: f64) -> i64 { let a = ((turn / 15.0).round() * 15.0) as i64; if a <= -180 { 180 } else { a } }

fn pos_text(p: (f64, f64)) -> String { format!("{:.4}, {:.4}", p.0, p.1) }

/// The "Waypoints" card: this body's places. None when there is nothing to show (no body, or no place on it).
pub fn list(tr: &I18n, s: &State) -> Option<Value> {
    let sc = s.scope()?;
    let items = s.here_list();
    if items.is_empty() { return None; }
    let n = s.rows.clamp(1, 12);
    let rows: Vec<Value> = items.iter().take(n).map(|(w, a)| {
        let note = if w.note.trim().is_empty() { tx(tr, "wp.nonote", &[]) } else { w.note.trim().replace('\n', " ") };
        let sub = w.pos().map(pos_text).unwrap_or_default();
        match a {
            Some(a) if sc.here => json!([note, sub, dist_list(s.sight_of(a.dist).dist), arrow15(a.turn), Some(w.id) == s.guide]),
            _ => json!([note, sub, "", Value::Null, false]),
        }
    }).collect();
    let mut m = json!({"kind": "wplist", "title": tx(tr, "wp.title", &[]), "head": sc.body, "rows": rows, "n": items.len()});
    if !sc.here { m["badge"] = json!([tx(tr, "wp.targeted", &[]), "amber"]); }
    if items.len() > n { m["more"] = json!(tx(tr, "wp.more", &[("n", (items.len() - n).to_string())])); }
    Some(m)
}

/// The "Waypoint Compass" card: only with a guided place and a position on its body.
pub fn compass(tr: &I18n, s: &State) -> Option<Value> {
    let sc = s.scope().filter(|c| c.here)?;
    let w = s.list.find(s.guide?)?;
    if !s.in_scope(w, &sc) { return None; }
    let a = s.aim_of(w)?;
    let air = Air { alt: s.fix.alt, radius: s.fix.radius, flying: s.flying() };
    let mut m = compass_model(tr, a, s.fix.heading.unwrap_or(0.0), air, &w.note, s.step_m());
    Some(m)
}

/// One text of the windows by its key (the tests of the painter read the texts the models carry).
#[cfg(test)]
pub fn word(tr: &I18n, key: &str) -> String { tx(tr, key, &[]) }

/// What the compass needs to know about the height: the game's Altitude, the body's radius and whether the ship is flying.
#[derive(Clone, Copy, Debug, Default)]
pub struct Air { pub alt: Option<f64>, pub radius: f64, pub flying: bool }

/// Lower than this the descent angle says nothing (hovering just over the ground).
pub(super) const DIVE_MIN_ALT_M: f64 = 50.0;

/// The model from the numbers (also what the tests and the made-up card use). `a.dist` is along the ground (arrival and the wedge go by it), the
/// distance shown is the straight way from the height (geo::sight).
pub fn compass_model(tr: &I18n, a: geo::Aim, heading: f64, air: Air, note: &str, step: Option<f64>) -> Value {
    let arrive = step.unwrap_or(0.0).max(ARRIVE_MIN_M);
    let arrived = a.dist <= arrive;
    // the wedge: how wide the game's coarse step makes the direction at this distance (none before a step was seen, none on arrival)
    let wedge = match step { Some(u) if !arrived && a.dist > 0.0 => (((u / a.dist).min(1.0)).asin().to_degrees()).ceil() as i64, _ => 0 };
    let turn = a.turn.round() as i64;
    let h = air.alt.filter(|x| x.is_finite()).unwrap_or(0.0).max(0.0);
    let sight = geo::sight(air.radius, a.dist, if air.flying { h } else { 0.0 });
    // over the place but well above it: not there yet
    let high = air.flying && h > arrive.max(DIVE_MIN_ALT_M);
    // (the ring and the arrow turn in tenths of a degree: whole degrees would move them in visible steps, 1.4 px at the ring's edge, while the estimate glides)
    let tenth = |x: f64| (x * 10.0).round() / 10.0;
    let (state, tone) = if arrived && high { ("wp.overhead", "green") }
        else if arrived { ("wp.ontarget", "green") }
        else if (turn.abs() as f64) <= (wedge as f64).max(6.0) { ("wp.onheading", "green") }
        else if turn.abs() > 120 { ("wp.around", "amber") }
        else if turn > 0 { ("wp.right", "amber") } else { ("wp.left", "amber") };
    let mut m = json!({
        "kind": "wpcompass", "title": tx(tr, "wp.compass", &[]), "badge": [tx(tr, state, &[]), tone],
        "turn": tenth(a.turn), "heading": tenth(heading).rem_euclid(360.0), "brg": a.bearing.round() as i64 % 360,
        "dist": dist_text(sight.dist), "arrived": arrived, "wedge": wedge, "note": note.trim().replace('\n', " "),
        "labels": [tx(tr, "wp.brg", &[]), tx(tr, "wp.turn", &[]), tx(tr, "wp.alt", &[]), tx(tr, "wp.dive", &[])],
    });
    if air.alt.is_some() { m["alt"] = json!(dist_text(h)); }
    // the way down, in whole degrees: only in flight and high enough to mean something
    if air.flying && h >= DIVE_MIN_ALT_M {
        if sight.seen { m["down"] = json!(sight.down.round() as i64); }
        else { m["far"] = json!(tx(tr, "wp.horizon", &[])); }
    }
    if let Some(u) = step { m["step"] = json!(tx(tr, "wp.step", &[("m", dist_text(u))])); }
    m
}

/// Made-up data for the window while it is placed or previewed.
pub fn sample_list(tr: &I18n) -> Value {
    let rows = [("Iridium, last mined 12:40", "4.7945, 23.9225", "50 m", 0, true), ("Wreck, cargo still inside", "4.7227, 24.0168", "2.1 km", 120, false),
                ("Brain tree cluster (sold)", "4.8608, 23.7728", "2.9 km", -150, false), ("Gas vent field, sell geo data", "4.6011, 23.8560", "3.7 km", -105, false)];
    json!({"kind": "wplist", "title": tx(tr, "wp.title", &[]), "head": "Luchtaine A 1 c", "n": 4,
           "rows": rows.iter().map(|(a, b, c, d, e)| json!([a, b, c, d, e])).collect::<Vec<_>>()})
}
pub fn sample_compass(tr: &I18n) -> Value {
    let air = Air { alt: Some(1400.0), radius: 1_036_862.4375, flying: true };
    compass_model(tr, geo::Aim { dist: 2330.0, bearing: 54.0, turn: -35.0 }, 89.0, air, "Iridium, last mined 12:40", Some(60.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waypoints::list::{List, Wp};

    fn tr() -> I18n { I18n::new("en") }

    #[test]
    fn distances_read_the_same_way_at_every_size() {
        assert_eq!(dist_text(0.0), "0 m");
        assert_eq!(dist_text(86.4), "86 m");
        assert_eq!(dist_text(999.4), "999 m");
        assert_eq!(dist_text(2334.0), "2.33 km");
        assert_eq!(dist_text(14_230.0), "14.2 km");
        assert_eq!(dist_text(310_400.0), "310 km");
        assert_eq!(dist_text(-5.0), "0 m");
        assert_eq!(dist_list(52.0), "50 m");
        assert_eq!(dist_list(53.0), "55 m");
        assert_eq!(dist_list(612.0), "610 m");
        assert_eq!(dist_list(2334.0), "2.3 km");
        assert_eq!(dist_list(48_000.0), "48 km");
    }

    #[test]
    fn list_arrows_move_in_steps_and_wrap() {
        assert_eq!(arrow15(0.0), 0);
        assert_eq!(arrow15(7.4), 0);
        assert_eq!(arrow15(7.6), 15);
        assert_eq!(arrow15(-179.9), 180);
        assert_eq!(arrow15(180.0), 180);
        assert_eq!(arrow15(-180.0), 180);
    }

    #[test]
    fn the_compass_says_what_to_do() {
        let state = |turn: f64, dist: f64, step: Option<f64>| { let m = compass_model(&tr(), geo::Aim { dist, bearing: 10.0, turn }, 0.0, Air::default(), "n", step); (m["badge"][0].as_str().unwrap().to_string(), m["arrived"].as_bool().unwrap(), m["wedge"].as_i64().unwrap()) };
        assert_eq!(state(-35.0, 500.0, None).0, "TURN LEFT");
        assert_eq!(state(35.0, 500.0, None).0, "TURN RIGHT");
        assert_eq!(state(150.0, 500.0, None).0, "TURN AROUND");
        assert_eq!(state(-3.0, 500.0, None).0, "ON HEADING");
        assert_eq!(state(0.0, 4.0, None), ("ON TARGET".into(), true, 0), "within 10 m with no step seen");
        // with a step of 9 m seen: arrived within 10 m (the larger), the wedge is asin(9/90) = 5.7 -> 6 degrees at 90 m
        assert_eq!(state(0.0, 9.5, Some(9.0)).1, true);
        assert_eq!(state(20.0, 90.0, Some(9.0)).2, 6);
        assert_eq!(state(5.0, 90.0, Some(9.0)).0, "ON HEADING", "inside the wedge or 6 degrees: on heading");
        // a step bigger than the distance: the wedge is the whole half circle (90) but then it is also 'arrived'
        assert_eq!(state(30.0, 40.0, Some(362.0)).1, true);
    }

    #[test]
    fn the_model_is_rounded_so_a_small_move_does_not_repaint() {
        let a = |d: f64, t: f64| compass_model(&tr(), geo::Aim { dist: d, bearing: 100.2, turn: t }, 50.4, Air { alt: Some(1.2), radius: 1_036_862.4375, flying: true }, "n", Some(9.0));
        // (the distance in whole metres, the turn in tenths of a degree)
        assert_eq!(a(86.2, -35.20), a(86.4, -35.24));
        assert_ne!(a(86.2, -35.2), a(87.0, -35.2));
        assert_ne!(a(86.2, -35.2), a(86.2, -35.4), "a turn of 0.2 degrees moves the arrow");
    }

    #[test]
    fn in_flight_the_distance_is_the_straight_way_and_the_compass_shows_the_way_down() {
        let air = |alt: f64, flying: bool| Air { alt: Some(alt), radius: 1_036_862.4375, flying };
        let m = |dist: f64, a: Air| compass_model(&tr(), geo::Aim { dist, bearing: 10.0, turn: 0.0 }, 0.0, a, "n", Some(300.0));
        let v = m(920.0, air(1955.0, true));
        assert_eq!((v["dist"].as_str().unwrap(), v["down"].as_i64().unwrap(), v["alt"].as_str().unwrap()), ("2.16 km", 65, "1.96 km"));
        assert!(v.get("far").is_none());
        // over the place (within the arrival circle) but 2 km up: not ON TARGET yet
        let v = m(100.0, air(2000.0, true));
        assert_eq!((v["badge"][0].as_str().unwrap(), v["arrived"].as_bool().unwrap()), ("ABOVE TARGET", true));
        assert_eq!(m(100.0, air(200.0, true))["badge"][0], "ON TARGET", "lower than the arrival circle");
        // landed or in the SRV, or too low to mean anything: no angle
        for a in [air(1955.0, false), air(40.0, true), Air::default()] {
            let v = m(920.0, a);
            assert!(v.get("down").is_none() && v.get("far").is_none(), "{a:?} {v}");
        }
        // on the ground (SRV, landed, on foot) the height does not count: the ground way, as it was
        assert_eq!(m(920.0, air(1955.0, false))["dist"], "920 m");
        // beyond the horizon: no angle, it says so
        let v = m(200_000.0, air(3000.0, true));
        assert!(v.get("down").is_none());
        assert_eq!(v["far"], "BEYOND HORIZON");
    }

    fn state_with(guide: bool) -> State {
        let mut l = List::new();
        let mut w = Wp::blank(0);
        (w.body, w.lat, w.lon, w.note) = ("Luchtaine A 1 c".into(), Some(4.7945), Some(23.9225), "iridium".into());
        l.add(w);
        let mut s = State::new(None, l);
        s.auto = guide;
        s
    }
    const ST: fn(f64, f64) -> Value = |la, lo| json!({"BodyName": "Luchtaine A 1 c", "PlanetRadius": 1_036_862.4375, "Latitude": la, "Longitude": lo, "Heading": 10, "Altitude": 0});

    #[test]
    fn the_height_counts_only_while_flying_the_ship_or_a_fighter() {
        let st = |flags: u64| { let mut s = state_with(true); s.feed(&json!({"BodyName": "Luchtaine A 1 c", "PlanetRadius": 1_036_862.4375, "Latitude": 4.74, "Longitude": 23.82, "Heading": 10, "Altitude": 3000}), super::super::HAS_LAT_LONG | flags); (s.flying(), s.height(), s.live_json()["fly"].as_bool().unwrap()) };
        assert_eq!(st(1 << 24), (true, 3000.0, true), "main ship");
        assert_eq!(st(1 << 25), (true, 3000.0, true), "fighter");
        for (flags, what) in [(1u64 << 26, "SRV"), ((1 << 24) | (1 << 1), "landed"), ((1 << 24) | 1, "docked"), (0, "on foot")] {
            assert_eq!(st(flags), (false, 0.0, false), "{what}");
        }
    }

    #[test]
    fn no_body_no_card_and_a_targeted_body_shows_notes_only() {
        let mut s = state_with(true);
        assert!(list(&tr(), &s).is_none() && compass(&tr(), &s).is_none());
        s.feed(&json!({"Destination": {"System": 1, "Body": 2, "Name": "Luchtaine A 1 c"}}), 0);
        let m = list(&tr(), &s).expect("the list shows when the body is targeted");
        assert_eq!(m["badge"][0], "TARGETED");
        assert_eq!(m["rows"][0][2], "", "no distance without a position");
        assert!(m["rows"][0][3].is_null());
        assert!(compass(&tr(), &s).is_none(), "no compass without a position");
    }

    #[test]
    fn on_the_body_both_cards_show() {
        let mut s = state_with(true);
        s.feed(&ST(4.744758, 23.822693), super::super::HAS_LAT_LONG | (1 << 26));
        let l = list(&tr(), &s).unwrap();
        assert!(l.get("badge").is_none());
        assert_eq!(l["rows"][0][0], "iridium");
        assert_eq!(l["rows"][0][4], true, "the guided one is marked");
        let c = compass(&tr(), &s).unwrap();
        assert_eq!(c["kind"], "wpcompass");
        assert!(c["turn"].as_f64().unwrap().abs() <= 180.0);
        // with the guide off (Auto off, nothing chosen) there is no compass
        let mut s2 = state_with(false);
        s2.feed(&ST(4.744758, 23.822693), super::super::HAS_LAT_LONG | (1 << 26));
        assert!(list(&tr(), &s2).is_some() && compass(&tr(), &s2).is_none());
    }

    #[test]
    fn the_rows_setting_cuts_the_list_and_says_how_many_more() {
        let mut s = state_with(true);
        for i in 0..9 { let mut w = Wp::blank(0); (w.body, w.lat, w.lon, w.note) = ("Luchtaine A 1 c".into(), Some(4.8 + i as f64 * 0.01), Some(23.9), format!("p{i}")); s.list.add(w); }
        s.rows = 3;
        s.feed(&ST(4.74, 23.82), super::super::HAS_LAT_LONG);
        let m = list(&tr(), &s).unwrap();
        assert_eq!(m["rows"].as_array().unwrap().len(), 3);
        assert_eq!(m["more"], "+ 7 MORE");
        assert_eq!(m["n"], 10);
    }

    #[test]
    fn a_note_is_one_line_and_empty_notes_say_so() {
        let mut s = state_with(true);
        s.list.items[0].note = "two\nlines".into();
        s.feed(&ST(4.74, 23.82), super::super::HAS_LAT_LONG);
        assert_eq!(list(&tr(), &s).unwrap()["rows"][0][0], "two lines");
        s.list.items[0].note = "  ".into();
        assert_eq!(list(&tr(), &s).unwrap()["rows"][0][0], "NO NOTE");
    }

    #[test]
    fn every_language_has_every_word() {
        for code in ["en", "de", "es", "fr", "pt-br", "ru"] {
            let t = I18n::new(code);
            for k in ["wp.title", "wp.compass", "wp.targeted", "wp.nonote", "wp.ontarget", "wp.onheading", "wp.around", "wp.left", "wp.right", "wp.brg", "wp.turn", "wp.alt", "wp.dive", "wp.horizon", "wp.overhead"] {
                assert_ne!(tx(&t, k, &[]), k, "{code} lacks {k}");
            }
            assert_ne!(tx(&t, "wp.more", &[("n", "3".into())]), "wp.more");
            assert!(tx(&t, "wp.step", &[("m", "9 m".into())]).contains("9 m"), "{code} step");
        }
    }
}
