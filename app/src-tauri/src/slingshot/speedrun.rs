//! SLINGSHOT SPEEDRUN: one flight against the clock on a Slingshot route, from undocking to arriving in the destination system.
//! Only Journal times count. The route, the live look and the fuel stops are Slingshot's own (mod.rs, steer.rs). A finished run is
//! kept in slingshot/runs.json and can be drawn as a card (a PNG) to share. Numbers only here: no window, no network.
use crate::hud::pieces::{Canvas, Piece};
use serde_json::{json, Value};

/// how many finished runs are kept
pub const KEPT: usize = 100;
/// the share card, px
pub const CARD: (f64, f64) = (1200.0, 675.0);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub from: String,
    pub to: String,
    pub to_id: u64,
    pub ship: String,
    /// armed at this Journal time, seconds since 1970: older lines are not this run's
    pub armed: f64,
    /// the clock (0: not started, not stopped)
    pub start: f64,
    pub end: f64,
    /// armed while docked: the clock starts at the undock, else when the first jump charges
    pub from_dock: bool,
    pub jumps: u32,
    pub boosted: u32,
    /// light years flown
    pub flown: f64,
    /// systems where fuel was scooped on the way, and the tonnes
    pub scoops: u32,
    pub scoop_at: u64,
    pub scooped: f64,
    /// x and z of the start and of each arrival (the card's map)
    pub path: Vec<[f64; 2]>,
    /// seconds each jump took, from the one before (the first from the start)
    pub laps: Vec<f64>,
    /// the Journal time of the last jump, and of the newest line taken in (the Journal read again counts nothing twice)
    pub last: f64,
    pub seen: f64,
}

impl Run {
    pub fn running(&self) -> bool {
        self.start > 0.0 && self.end == 0.0
    }

    pub fn done(&self) -> bool {
        self.end > 0.0
    }

    /// Seconds on the clock at `now` (0 before the start).
    pub fn time(&self, now: f64) -> f64 {
        match () {
            _ if self.start <= 0.0 => 0.0,
            _ if self.end > 0.0 => self.end - self.start,
            _ => (now - self.start).max(0.0),
        }
    }
}

/// What a Journal line did to the run.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Step {
    Nothing,
    Changed,
    Finished,
    /// the run is over without a time (the ship was lost, or carried by a fleet carrier)
    Void,
}

/// One Journal line (at `t`, seconds) for the run. `here` is the system the ship is in.
pub fn step(run: &mut Run, v: &Value, t: f64, here: u64) -> Step {
    if run.done() || t < run.armed {
        return Step::Nothing;
    }
    let f = |k: &str| v.get(k).and_then(Value::as_f64);
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    match s("event") {
        "Docked" if run.start == 0.0 => {
            run.from_dock = true;
            Step::Changed
        }
        "Undocked" if run.start == 0.0 && run.from_dock => {
            (run.start, run.last) = (t, t);
            Step::Changed
        }
        "StartJump" if run.start == 0.0 && !run.from_dock && s("JumpType") == "Hyperspace" => {
            (run.start, run.last) = (t, t);
            Step::Changed
        }
        "JetConeBoost" if run.running() => {
            run.boosted += 1;
            Step::Changed
        }
        "FuelScoop" if run.running() => {
            run.scooped += f("Scooped").unwrap_or(0.0).max(0.0);
            if run.scoop_at != here {
                run.scoop_at = here;
                run.scoops += 1;
            }
            Step::Changed
        }
        "FSDJump" if run.running() && t > run.last => {
            run.jumps += 1;
            run.flown += f("JumpDist").unwrap_or(0.0).max(0.0);
            run.laps.push(t - run.last);
            run.last = t;
            if let Some(p) = v.get("StarPos").and_then(super::pos_of) {
                run.path.push([p[0], p[2]]);
            }
            let id = v.get("SystemAddress").and_then(Value::as_u64).unwrap_or(0);
            if (run.to_id != 0 && id == run.to_id) || s("StarSystem").eq_ignore_ascii_case(&run.to) {
                run.end = t;
                Step::Finished
            } else {
                Step::Changed
            }
        }
        "Died" | "CarrierJump" if run.running() => Step::Void,
        _ => Step::Nothing,
    }
}

pub fn to_json(r: &Run) -> Value {
    json!({
        "from": r.from, "to": r.to, "to_id": r.to_id.to_string(), "ship": r.ship, "armed": r.armed, "start": r.start, "end": r.end,
        "from_dock": r.from_dock, "jumps": r.jumps, "boosted": r.boosted, "flown": r.flown, "scoops": r.scoops,
        "scoop_at": r.scoop_at.to_string(), "scooped": r.scooped, "path": r.path, "laps": r.laps, "last": r.last, "seen": r.seen,
    })
}

pub fn from_json(v: &Value) -> Option<Run> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let f = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
    let id = |k: &str| v.get(k).and_then(Value::as_str).and_then(|x| x.parse().ok()).unwrap_or(0);
    let to = s("to");
    if to.is_empty() {
        return None;
    }
    Some(Run {
        from: s("from"), to, to_id: id("to_id"), ship: s("ship"), armed: f("armed"), start: f("start"), end: f("end"),
        from_dock: v.get("from_dock").and_then(Value::as_bool).unwrap_or(false),
        jumps: n("jumps"), boosted: n("boosted"), flown: f("flown"), scoops: n("scoops"), scoop_at: id("scoop_at"), scooped: f("scooped"),
        path: v.get("path").and_then(Value::as_array).into_iter().flatten().filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect(),
        laps: v.get("laps").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect(),
        last: f("last"), seen: f("seen"),
    })
}

/// "1:31:11", "31:11" under an hour.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Year-month-day of a Journal time (UTC).
pub fn day(secs: f64) -> String {
    // days since 1970 to a calendar date (the civil-from-days method)
    let z = (secs / 86_400.0).floor() as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}

/// The card's words, in the player's language.
pub struct Words {
    pub title: String,
    /// labels of the six numbers: distance, jumps, light years an hour, supercharges, fuel stops, fastest jump
    pub stats: [String; 6],
    /// a distance in this language's unit: "{ly} ly"
    pub ly: String,
}

fn thousands(n: f64) -> String {
    super::nice(n)
}

/// The share card as pieces to draw, CARD px. `colour` is the player's HUD colour, `name` the CMDR's when they want it on the card.
pub fn card<'a>(tr: &'a crate::i18n::I18n, run: &Run, words: &Words, colour: &str, ship: &str, name: Option<&str>) -> Canvas<'a> {
    let mut cv = Canvas::new(tr, false);
    let (w, h) = CARD;
    let (white, dim, ground, panel) = ("#f4f6fb", "#8b93a7", "#0b0e15", "#121726");
    cv.rect(0.0, 0.0, w, h, ground, "", false);
    cv.rect(0.0, 0.0, w, 8.0, colour, "", false);
    cv.text(56.0, 62.0, &words.title, 17.0, colour, true, "w", 0.0, true);
    cv.text(w - 56.0, 62.0, &day(run.start), 14.0, dim, false, "e", 0.0, false);
    // from, and under it (after a drawn arrow: the game's fonts have none) where to. Two lines, so nothing has to be measured.
    let fs = cv.fit(&run.from, 17.0, false, w - 112.0, false);
    cv.text(56.0, 108.0, &run.from, fs, dim, false, "w", 0.0, false);
    cv.g_line(56.0, 146.0, 90.0, 146.0, colour, 3.0);
    cv.g_line(80.0, 137.0, 90.0, 146.0, colour, 3.0);
    cv.g_line(80.0, 155.0, 90.0, 146.0, colour, 3.0);
    let ts = cv.fit(&run.to, 28.0, true, 540.0, false);
    cv.text(106.0, 146.0, &run.to, ts, white, true, "w", 0.0, false);
    let time = run.time(run.end);
    cv.text(52.0, 246.0, &clock(time), 84.0, white, true, "w", 0.0, true);
    if !ship.is_empty() {
        cv.text(58.0, 328.0, ship, 16.0, dim, false, "w", 0.0, false);
    }
    // the six numbers, three a row
    let ly_h = if time > 0.0 { run.flown * 3600.0 / time } else { 0.0 };
    let fastest = run.laps.iter().skip(1).cloned().fold(f64::MAX, f64::min);
    let values = [
        words.ly.replace("{ly}", &thousands(run.flown)),
        run.jumps.to_string(),
        thousands((ly_h / 100.0).round() * 100.0),
        run.boosted.to_string(),
        run.scoops.to_string(),
        if fastest.is_finite() && fastest < f64::MAX { clock(fastest) } else { "—".into() },
    ];
    for (i, (label, value)) in words.stats.iter().zip(&values).enumerate() {
        let (x, y) = (56.0 + (i % 3) as f64 * 194.0, 372.0 + (i / 3) as f64 * 118.0);
        cv.rect(x, y, x + 180.0, y + 102.0, panel, "", false);
        let ls = cv.fit(label, 11.0, true, 156.0, false);
        cv.text(x + 14.0, y + 26.0, label, ls, dim, true, "w", 0.0, false);
        let vs = cv.fit(value, 25.0, true, 156.0, false);
        cv.text(x + 14.0, y + 68.0, value, vs, white, true, "w", 0.0, false);
    }
    way(&mut cv, run, (668.0, 170.0, w - 56.0, 590.0), colour, dim);
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        cv.text(56.0, h - 34.0, &format!("CMDR {n}"), 15.0, white, true, "w", 0.0, false);
    }
    cv.text(w - 56.0, h - 34.0, "GRAVITAS · gravitasmap.com", 13.0, dim, false, "e", 0.0, false);
    cv
}

/// The way flown, seen from above the galaxy (north up), in its box.
fn way(cv: &mut Canvas, run: &Run, b: (f64, f64, f64, f64), colour: &str, dim: &str) {
    if run.path.len() < 2 {
        return;
    }
    let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in &run.path {
        (x0, x1, z0, z1) = (x0.min(p[0]), x1.max(p[0]), z0.min(p[1]), z1.max(p[1]));
    }
    let scale = ((b.2 - b.0) / (x1 - x0).max(1.0)).min((b.3 - b.1) / (z1 - z0).max(1.0));
    let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    let at = |p: &[f64; 2]| ((b.0 + b.2) / 2.0 + (p[0] - cx) * scale, (b.1 + b.3) / 2.0 - (p[1] - cz) * scale);
    for pair in run.path.windows(2) {
        let (a, z) = (at(&pair[0]), at(&pair[1]));
        cv.g_line(a.0, a.1, z.0, z.1, colour, 3.0);
    }
    let dot = |cv: &mut Canvas, p: (f64, f64), r: f64, fill: &str| cv.poly(vec![p.0, p.1 - r, p.0 + r, p.1, p.0, p.1 + r, p.0 - r, p.1], fill, "", 1.0, false);
    for p in &run.path[1..run.path.len() - 1] {
        dot(cv, at(p), 3.5, dim);
    }
    dot(cv, at(&run.path[0]), 8.0, "#f4f6fb");
    dot(cv, at(&run.path[run.path.len() - 1]), 10.0, colour);
}

/// The card's pieces drawn into a PNG file.
pub fn save_png(pieces: &[Piece], fallback: bool, out: &std::path::Path) -> Result<(), String> {
    let (w, h) = CARD;
    let b = (0.0, 0.0, w, h);
    let pic = crate::hud::paint::picture(pieces, b, &[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], 1.0, fallback).ok_or("the card could not be drawn")?;
    // the painter leaves a see-through rim around what it draws: the file is the card alone
    let (cw, ch) = (w as u32, h as u32);
    let (left, top) = ((-pic.x).max(0) as u32, (-pic.y).max(0) as u32);
    if left + cw > pic.w || top + ch > pic.h {
        return Err("the card could not be drawn".into());
    }
    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    for row in top..top + ch {
        let at = ((row * pic.w + left) * 4) as usize;
        rgba.extend_from_slice(&pic.rgba[at..at + (cw * 4) as usize]);
    }
    let size = tiny_skia::IntSize::from_wh(cw, ch).ok_or("the card could not be drawn")?;
    let pm = tiny_skia::Pixmap::from_vec(rgba, size).ok_or("the card could not be drawn")?;
    pm.save_png(out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(event: &str, more: Value) -> Value {
        let mut v = json!({ "event": event });
        if let Some(o) = more.as_object() {
            for (k, x) in o {
                v[k] = x.clone();
            }
        }
        v
    }

    fn jump(id: u64, x: f64) -> Value {
        line("FSDJump", json!({"SystemAddress": id, "StarSystem": format!("S{id}"), "StarPos": [x, 0.0, x], "JumpDist": 400.0}))
    }

    #[test]
    fn the_clock_runs_from_the_undock_to_the_arrival() {
        let mut r = Run { to: "S3".into(), to_id: 3, armed: 100.0, from_dock: true, path: vec![[0.0, 0.0]], ..Run::default() };
        // older lines (the Journal read again as the app starts) are not this run's
        assert_eq!(step(&mut r, &line("Undocked", json!({})), 50.0, 1), Step::Nothing);
        // docked when armed: a jump before the undock does not start it
        assert_eq!(step(&mut r, &line("StartJump", json!({"JumpType": "Hyperspace"})), 110.0, 1), Step::Nothing);
        assert_eq!(step(&mut r, &line("Undocked", json!({})), 120.0, 1), Step::Changed);
        assert_eq!(r.time(150.0), 30.0);
        step(&mut r, &jump(2, 400.0), 180.0, 2);
        step(&mut r, &line("JetConeBoost", json!({"BoostValue": 6.0})), 200.0, 2);
        step(&mut r, &line("FuelScoop", json!({"Scooped": 5.0})), 210.0, 2);
        step(&mut r, &line("FuelScoop", json!({"Scooped": 2.5})), 212.0, 2);
        // the same line read twice does not count twice
        assert_eq!(step(&mut r, &jump(2, 400.0), 180.0, 2), Step::Nothing);
        assert_eq!(step(&mut r, &jump(3, 800.0), 260.0, 3), Step::Finished);
        assert_eq!((r.time(999.0), r.jumps, r.boosted, r.scoops, r.scooped, r.flown), (140.0, 2, 1, 1, 7.5, 800.0));
        assert_eq!(r.laps, vec![60.0, 80.0]);
        assert_eq!(step(&mut r, &jump(4, 900.0), 300.0, 4), Step::Nothing, "a finished run stays");
        assert_eq!(from_json(&to_json(&r)).unwrap(), r);
    }

    #[test]
    fn not_docked_the_first_jump_starts_it_and_a_lost_ship_ends_it() {
        let mut r = Run { to: "S9".into(), armed: 100.0, ..Run::default() };
        assert_eq!(step(&mut r, &line("StartJump", json!({"JumpType": "Supercruise"})), 110.0, 1), Step::Nothing);
        assert_eq!(step(&mut r, &line("StartJump", json!({"JumpType": "Hyperspace"})), 111.0, 1), Step::Changed);
        assert_eq!(step(&mut r, &line("Died", json!({})), 130.0, 1), Step::Void);
    }

    /// A card to look at, from a made-up run (PIC_OUT=<folder>, cargo test speedrun_card_picture -- --ignored)
    #[test]
    #[ignore]
    fn speedrun_card_picture() {
        let Ok(dir) = std::env::var("PIC_OUT") else { return };
        let path: Vec<[f64; 2]> = (0..50).map(|i| {
            let x = i as f64 / 49.0;
            [-9_500.0 * x + 260.0 * (i as f64 * 1.7).sin(), 19_500.0 * x + 900.0 * (x * 3.1).sin() + 180.0 * (i as f64 * 2.3).cos()]
        }).collect();
        let run = Run {
            from: "Test Sector VR-E b27-1".into(), to: "Some Faraway System AA-A h12".into(), ship: "Caspian Explorer".into(), start: 1_797_172_618.0, end: 1_797_178_089.0,
            jumps: 49, boosted: 45, flown: 22_579.0, scoops: 1, scooped: 96.0, path, laps: vec![90.0, 81.0, 64.0, 140.0], ..Run::default()
        };
        for lang in ["en", "ru", "de"] {
            let tr = crate::i18n::I18n::new(lang);
            let tx = |k: &str| crate::dbcard::tx(&tr, k, &[]);
            let words = Words { title: "SLINGSHOT".to_string(), stats: [tx("sl.run.dist"), tx("sl.run.jumps"), tx("sl.lyh"), tx("sl.run.boosts"), tx("sl.run.fuel"), tx("sl.run.fastest")], ly: tx("sl.ly") };
            let cv = card(&tr, &run, &words, "#ff7100", &run.ship, Some("Example"));
            save_png(&cv.items, tr.font_fallback(), &std::path::Path::new(&dir).join(format!("run_{lang}.png"))).unwrap();
        }
    }

    #[test]
    fn times_and_days() {
        assert_eq!((clock(71.0).as_str(), clock(5471.0).as_str(), clock(0.0).as_str()), ("1:11", "1:31:11", "0:00"));
        assert_eq!((day(0.0).as_str(), day(1_797_171_418.0).as_str(), day(951_782_400.0).as_str()), ("1970-01-01", "2026-12-13", "2000-02-29"));
    }
}
