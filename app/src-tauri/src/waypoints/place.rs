//! WAYPOINTS: what a place can hold besides its position (feedback row 10, Dec 2026): a RING round it, the size of the area, the number of rigs, what is
//! mined there, how dense it is, the location's number, its shape (shape.rs) and the body's size (so that a ring and a shape are true to scale when you are
//! not there). All optional: a place without them is written exactly as before, a file from an older GRAVITAS opens as before, and an older GRAVITAS opens
//! ours and leaves these out. The names of the fields are the same in waypoints.json, in the export, in `wp_update` and in `wp_add_place`.
use super::geo;
use super::shape::Shape;
use serde_json::{json, Value};

/// What can be mined on a surface, as players reported it (notes/mining.md, tables A and B): only suggestions for a free text.
pub const GOODS: [&str; 37] = [
    "Alexandrite", "Bastnasite", "Copper", "Deuterium", "Diamond", "Gold", "Grandidierite", "Haematite", "Helium", "Helium-3", "Iridium", "Jadeite", "Lithium",
    "Low Temperature Diamonds", "Magnesite", "Methanol Crystals", "Monazite", "Olivine", "Osmium", "Palladium", "Periclase Dunite", "Platinum", "Quartz Pyroxenite",
    "Rhodplumsite", "Ruby", "Samarium", "Sapphire", "Serendibite", "Silver", "Tantalum", "Thorium", "Thortveitite", "Titanium", "Tritium", "Uraninite", "Uranium", "Water",
];

/// A ring's radius on the ground, metres.
pub const RING_MIN: f64 = 10.0;
pub const RING_MAX: f64 = 5_000_000.0;
/// A body's radius the game could have written, metres (the smallest moons have about 100 km, a landable body never 100,000).
const BODY_R: std::ops::RangeInclusive<f64> = 1_000.0..=1.0e9;
const AREA_MIN: f64 = 0.001;
const AREA_MAX: f64 = 1_000_000.0;
const RIGS_MAX: u32 = 999;
const NO_MAX: u32 = 99_999;
const MINED_LEN: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Density { Low, Medium, High }
impl Density {
    pub fn word(self) -> &'static str { match self { Density::Low => "low", Density::Medium => "medium", Density::High => "high" } }
    pub fn of(s: &str) -> Option<Density> { match s.trim().to_lowercase().as_str() { "low" => Some(Density::Low), "medium" => Some(Density::Medium), "high" => Some(Density::High), _ => None } }
}

/// Where the rigs go in an area (rigfit.js worked it out, the player chose): metres between two rigs, and the places in the order to drive them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spots { pub d: f64, pub pts: Vec<(f64, f64)> }
const SPOTS_MAX: usize = 60;
impl Spots {
    /// None: damaged or impossible.
    pub fn read(v: &Value) -> Option<Spots> {
        let d = v.get("d")?.as_f64().filter(|d| (1.0..=10_000.0).contains(d))?;
        let pts = super::shape::pts_of(v.get("pts")?);
        (!pts.is_empty() && pts.len() <= SPOTS_MAX && pts.iter().all(|p| p.0.abs() <= 90.0 && p.1.abs() <= 180.0)).then_some(Spots { d, pts })
    }
    fn write(&self) -> Value { json!({"d": self.d, "pts": super::shape::pts_json(&self.pts)}) }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    /// "ring_m": the ring's radius on the ground, metres
    pub ring_m: Option<f64>,
    /// "area_km2": the size of the area as the player typed it (the one worked out from the shape is in the shape)
    pub area_km2: Option<f64>,
    /// "rigs"
    pub rigs: Option<u32>,
    /// "mined": free text
    pub mined: String,
    /// "density": "low", "medium" or "high"
    pub density: Option<Density>,
    /// "location_no": the number the game gives the location
    pub location_no: Option<u32>,
    /// "shape"
    pub shape: Option<Shape>,
    /// "spots": where the rigs go (not in a CSV file: it belongs to the exact line of the shape, which a CSV rounds)
    pub spots: Option<Spots>,
    /// "scans": where the Rhino scanned for a survey (scan.rs; not in a CSV file)
    pub scans: Option<super::scan::Scans>,
    /// "mined_t", "mined_at": the tonnes mined here and the time of the last one (digs.rs counts them; not in a CSV file)
    pub mined_t: Option<u32>,
    pub mined_at: Option<i64>,
    /// "body_r_m": the body's radius the game wrote, metres (kept by the app, not typed)
    pub body_r_m: Option<f64>,
}

/// The columns of a CSV export that has any of these (added after the five old ones, so an older GRAVITAS reads the file too).
pub const CSV_HEADS: [&str; 8] = ["Ring km", "Area km2", "Rigs", "Mined", "Density", "Location No", "Body Radius m", "Shape"];

pub fn body_radius(r: f64) -> Option<f64> { (r.is_finite() && BODY_R.contains(&r)).then_some(r) }
fn count(x: f64, most: u32) -> Option<u32> { (x.is_finite() && x.fract() == 0.0 && x >= 1.0 && x <= most as f64).then_some(x as u32) }
fn clean(s: &str) -> String { s.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(MINED_LEN).collect::<String>().trim_end().to_string() }

impl Extra {
    /// Something the player gave (the body's size alone is nothing to show).
    pub fn any(&self) -> bool { Extra { body_r_m: None, ..self.clone() } != Extra::default() }
    /// It has something that is drawn to scale.
    pub fn drawn(&self) -> bool { self.ring_m.is_some() || self.shape.is_some() || self.scans.is_some() }

    /// Out of a file: a value that is missing, damaged or impossible is left out, the rest is kept.
    pub fn read(v: &Value) -> Extra {
        let f = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        let body_r_m = f("body_r_m").and_then(body_radius);
        Extra {
            ring_m: f("ring_m").filter(|r| (RING_MIN..=RING_MAX).contains(r)),
            area_km2: f("area_km2").filter(|a| (AREA_MIN..=AREA_MAX).contains(a)),
            rigs: f("rigs").and_then(|x| count(x, RIGS_MAX)),
            mined: clean(s("mined")),
            density: Density::of(s("density")),
            location_no: f("location_no").and_then(|x| count(x, NO_MAX)),
            shape: v.get("shape").and_then(|x| Shape::from_json(x, body_r_m)),
            spots: v.get("spots").and_then(Spots::read),
            scans: v.get("scans").and_then(super::scan::Scans::read),
            mined_t: f("mined_t").and_then(|x| count(x, 100_000_000)),
            mined_at: v.get("mined_at").and_then(Value::as_i64).filter(|t| *t > 0),
            body_r_m,
        }
    }
    /// Into a place's JSON: only what is there.
    pub fn write(&self, v: &mut Value) {
        if let Some(x) = self.ring_m { v["ring_m"] = json!(x); }
        if let Some(x) = self.area_km2 { v["area_km2"] = json!(x); }
        if let Some(x) = self.rigs { v["rigs"] = json!(x); }
        if !self.mined.is_empty() { v["mined"] = json!(self.mined); }
        if let Some(x) = self.density { v["density"] = json!(x.word()); }
        if let Some(x) = self.location_no { v["location_no"] = json!(x); }
        if let Some(x) = &self.shape { v["shape"] = x.to_json(); }
        if let Some(x) = self.mined_t { v["mined_t"] = json!(x); }
        if let Some(x) = self.mined_at { v["mined_at"] = json!(x); }
        if let Some(x) = &self.spots { v["spots"] = x.write(); }
        if let Some(x) = &self.scans { v["scans"] = x.write(); }
        if let Some(x) = self.body_r_m { v["body_r_m"] = json!(x); }
    }

    /// One field as text, "" takes it away. None: not a field of this file. Err: refused, nothing changed.
    pub fn set(&mut self, field: &str, value: &str) -> Option<Result<(), String>> {
        let t = value.trim();
        let num = || geo::num(t).ok_or_else(|| "not a number".to_string());
        let within = |x: f64, a: f64, b: f64| if x >= a && x <= b { Ok(x) } else { Err(format!("must be {a} to {b}")) };
        let whole = |most: u32| num().and_then(|x| count(x, most).ok_or_else(|| format!("must be a whole number, 1 to {most}")));
        let r = match field {
            "ring_m" if t.is_empty() => { self.ring_m = None; Ok(()) }
            "ring_m" => num().and_then(|x| within(x.round(), RING_MIN, RING_MAX)).map(|x| self.ring_m = Some(x)),
            "area_km2" if t.is_empty() => { self.area_km2 = None; Ok(()) }
            "area_km2" => num().and_then(|x| within(x, AREA_MIN, AREA_MAX)).map(|x| self.area_km2 = Some(x)),
            "rigs" if t.is_empty() => { self.rigs = None; Ok(()) }
            "rigs" => whole(RIGS_MAX).map(|x| self.rigs = Some(x)),
            "location_no" if t.is_empty() => { self.location_no = None; Ok(()) }
            "location_no" => whole(NO_MAX).map(|x| self.location_no = Some(x)),
            "mined" => { self.mined = clean(value); Ok(()) }
            "density" if t.is_empty() => { self.density = None; Ok(()) }
            "density" => Density::of(t).ok_or_else(|| "must be low, medium or high".to_string()).map(|x| self.density = Some(x)),
            "shape" if t.is_empty() => { self.shape = None; self.spots = None; Ok(()) }
            "mined_t" if t.is_empty() => { self.mined_t = None; self.mined_at = None; Ok(()) }
            "mined_t" => whole(100_000_000).map(|x| self.mined_t = Some(x)),
            "mined_at" => num().map(|x| self.mined_at = (x > 0.0).then_some(x as i64)),
            "spots" if t.is_empty() => { self.spots = None; Ok(()) }
            "spots" => serde_json::from_str::<Value>(t).ok().and_then(|v| Spots::read(&v)).ok_or_else(|| "no such places".to_string()).map(|x| self.spots = Some(x)),
            "shape" => Err("a shape is set by its points".into()),
            "body_r_m" => num().and_then(|x| body_radius(x).ok_or_else(|| "no such body".to_string())).map(|x| { self.know(x); }),
            _ => return super::scan::Scans::set(&mut self.scans, field, t),
        };
        Some(r)
    }

    /// The body's size is known now: the shape's area with it. True: something is new (a shape too big to measure stays without an area and is not new again).
    pub fn know(&mut self, radius: f64) -> bool {
        let Some(r) = body_radius(radius) else { return false };
        let other = self.body_r_m != Some(r);
        self.body_r_m = Some(r);
        let Some(s) = self.shape.as_mut().filter(|s| other || s.km2.is_none()) else { return other };
        s.measure(r);
        other || s.km2.is_some()
    }
    /// The place is on another body now (its name was changed): the size and what was worked out with it do not hold any more.
    pub fn forget_body(&mut self) {
        self.body_r_m = None;
        if let Some(s) = &mut self.shape { s.km2 = None; }
    }

    /// Everything the player gave, as words: two places with the same words hold the same (what the app worked out itself is not in it).
    pub fn held(&self) -> String {
        let mut c = self.cells();
        c[6].clear();
        c.join("\u{1f}")
    }
    /// How many of the fields are filled in.
    pub fn count(&self) -> usize {
        [self.ring_m.is_some(), self.area_km2.is_some(), self.rigs.is_some(), !self.mined.is_empty(), self.density.is_some(), self.location_no.is_some(), self.shape.is_some()].iter().filter(|x| **x).count()
    }
    /// Is `o`, a place of an import with the same system, body, note and position, this place? None: no, else how many fields agree. Another location number is
    /// another place. A field that is empty on one side says nothing. With `changed` a field may differ (the player changed it here after the export), but only when
    /// a position or a note (`spot`) or the location's number says that it is the same place all the same. Two shapes never tell two places apart: a CSV file rounds them.
    pub fn like(&self, o: &Extra, changed: bool, spot: bool) -> Option<usize> {
        fn both<T: PartialEq>(a: &Option<T>, b: &Option<T>) -> Option<bool> { Some(a.as_ref()? == b.as_ref()?) }
        let no = both(&self.location_no, &o.location_no);
        if no == Some(false) { return None; }
        let mined = (!self.mined.is_empty() && !o.mined.is_empty()).then(|| self.mined == o.mined);
        let all = [no, both(&self.ring_m, &o.ring_m), both(&self.area_km2, &o.area_km2), both(&self.rigs, &o.rigs), both(&self.density, &o.density), mined];
        if all.contains(&Some(false)) && !(changed && (spot || no.is_some())) { return None; }
        let shape = matches!((&self.shape, &o.shape), (Some(a), Some(b)) if a.by == b.by && a.pts == b.pts);
        Some(all.iter().filter(|x| **x == Some(true)).count() + shape as usize)
    }

    /// An import found this place in the list: only what is EMPTY here is taken from there. True: something was.
    pub fn fill(&mut self, o: &Extra) -> bool {
        let was = self.clone();
        self.ring_m = self.ring_m.or(o.ring_m);
        self.area_km2 = self.area_km2.or(o.area_km2);
        self.rigs = self.rigs.or(o.rigs);
        if self.mined.is_empty() { self.mined = o.mined.clone(); }
        self.density = self.density.or(o.density);
        if self.mined_t.is_none() { (self.mined_t, self.mined_at) = (o.mined_t, o.mined_at); }
        self.location_no = self.location_no.or(o.location_no);
        if self.shape.is_none() { self.shape = o.shape.clone(); self.spots = o.spots.clone(); }
        if self.scans.is_none() { self.scans = o.scans.clone().map(|s| super::scan::Scans { on: false, ..s }); }
        // (a shape without its area is measured at once when the body's size is known, here or there)
        if let Some(r) = self.body_r_m.or(o.body_r_m) { self.know(r); }
        *self != was
    }

    /// The cells of a CSV row, in the order of CSV_HEADS (the caller quotes them).
    pub fn cells(&self) -> [String; 8] {
        let n = |v: Option<f64>| v.map(|x| format!("{x}")).unwrap_or_default();
        let w = |v: Option<u32>| v.map(|x| x.to_string()).unwrap_or_default();
        [n(self.ring_m.map(|m| m / 1000.0)), n(self.area_km2), w(self.rigs), self.mined.clone(), self.density.map(|d| d.word().to_string()).unwrap_or_default(), w(self.location_no), n(self.body_r_m), self.shape.as_ref().map(Shape::cell).unwrap_or_default()]
    }
    /// ... and back, by the header's words (`g` gives the cell of a column, "" when the file has none).
    pub fn from_cells(g: impl Fn(usize) -> String) -> Extra {
        let n = |i: usize| geo::num(&g(i));
        let body_r_m = n(6).and_then(body_radius);
        Extra {
            ring_m: n(0).map(|k| (k * 1000.0).round()).filter(|r| (RING_MIN..=RING_MAX).contains(r)),
            area_km2: n(1).filter(|a| (AREA_MIN..=AREA_MAX).contains(a)),
            rigs: n(2).and_then(|x| count(x, RIGS_MAX)),
            mined: clean(&g(3)),
            density: Density::of(&g(4)),
            location_no: n(5).and_then(|x| count(x, NO_MAX)),
            shape: Shape::from_cell(&g(7), body_r_m),
            spots: None, scans: None,
            mined_t: None,
            mined_at: None,
            body_r_m,
        }
    }
}

/// What the "what is mined here" box offers: the goods, the ones you wrote before first (`used`). A text with commas is a list: the last part is completed.
pub fn suggest_mined(text: &str, used: Vec<String>) -> Vec<super::names::Cand> {
    let (head, last) = match text.rfind(',') { Some(i) => (text[..i].trim_end().to_string(), text[i + 1..].trim()), None => (String::new(), text.trim()) };
    let mut c: Vec<super::names::Cand> = used.iter().flat_map(|u| u.split(',')).map(|u| (u.trim().to_string(), "saved")).collect();
    c.extend(GOODS.iter().map(|g| (g.to_string(), "")));
    let have: Vec<String> = head.split(',').map(|h| h.trim().to_lowercase()).collect();
    super::names::rank(c, last).into_iter().filter(|x| !have.contains(&x.0.to_lowercase())).map(|(n, w)| (if head.is_empty() { n } else { format!("{head}, {n}") }, w)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::shape::By;
    use super::*;

    pub fn full() -> Extra {
        Extra {
            ring_m: Some(5_000.0), area_km2: Some(3.5), rigs: Some(4), mined: "Iridium, Osmium".into(), density: Some(Density::Medium), location_no: Some(17),
            shape: Shape::make(By::Driven, &[(4.74, 23.82), (4.75, 23.82), (4.75, 23.84), (4.742, 23.845)], Some(1_036_862.4375)), spots: None, scans: None, mined_t: None, mined_at: None, body_r_m: Some(1_036_862.4375),
        }
    }

    #[test]
    fn the_rig_places_are_kept_checked_and_go_with_the_shape() {
        let mut x = Extra::default();
        assert!(x.set("spots", "{\"d\":80,\"pts\":[[1.5,2.5],[1.6,2.5]]}").unwrap().is_ok());
        let mut v = json!({});
        x.write(&mut v);
        assert_eq!(Extra::read(&v).spots, x.spots);
        for bad in ["x", "{}", "{\"d\":0,\"pts\":[[1,2]]}", "{\"d\":80,\"pts\":[]}", "{\"d\":80,\"pts\":[[95,2]]}"] {
            assert!(x.set("spots", bad).unwrap().is_err(), "{bad}");
            assert_eq!(x.spots.as_ref().unwrap().pts.len(), 2, "a refused value changes nothing");
        }
        assert!(x.set("shape", "").unwrap().is_ok() && x.spots.is_none());
    }
    #[test]
    fn nothing_is_written_for_a_place_without_them() {
        let mut v = json!({"id": 1});
        Extra::default().write(&mut v);
        assert_eq!(v.to_string(), "{\"id\":1}");
        assert!(!Extra::default().any() && !Extra { body_r_m: Some(1e6), ..Extra::default() }.any() && full().any());
    }

    #[test]
    fn what_was_written_is_read_and_damage_costs_only_the_damaged_field() {
        let mut v = json!({});
        full().write(&mut v);
        assert_eq!(Extra::read(&v), full());
        assert_eq!(v["density"], "medium");
        for (k, bad) in [("ring_m", json!(-5)), ("ring_m", json!("5000")), ("ring_m", json!(1e300)), ("area_km2", json!(0)), ("rigs", json!(2.5)), ("rigs", json!(-1)), ("rigs", json!(1e12)), ("mined", json!(["x"])), ("density", json!("huge")), ("density", json!(3)), ("location_no", json!(0)), ("shape", json!("square")), ("shape", json!({"pts": [[1]]})), ("body_r_m", json!(0)), ("body_r_m", json!(null))] {
            let mut w = v.clone();
            w[k] = bad.clone();
            let x = Extra::read(&w);
            let mut back = json!({});
            x.write(&mut back);
            assert!(back.get(k).is_none(), "{k} = {bad} is left out: {back}");
            assert_eq!(back.as_object().unwrap().len(), 7, "the others stay ({k} = {bad})");
        }
        for v in [json!(null), json!(5), json!([1]), json!("x")] { assert_eq!(Extra::read(&v), Extra::default()); }
    }

    #[test]
    fn typed_values_are_checked_and_a_refused_one_changes_nothing() {
        let mut x = Extra::default();
        let ok = |x: &mut Extra, k: &str, v: &str| x.set(k, v).unwrap().is_ok();
        assert!(ok(&mut x, "ring_m", "2300") && ok(&mut x, "area_km2", "1,25") && ok(&mut x, "rigs", " 3 ") && ok(&mut x, "density", "High") && ok(&mut x, "location_no", "12") && ok(&mut x, "mined", "  Iridium \n and\tgold  "));
        assert_eq!((x.ring_m, x.area_km2, x.rigs, x.density, x.location_no, x.mined.as_str()), (Some(2300.0), Some(1.25), Some(3), Some(Density::High), Some(12), "Iridium and gold"));
        let was = x.clone();
        for (k, v) in [("ring_m", "5"), ("ring_m", "9e9"), ("ring_m", "abc"), ("ring_m", "-100"), ("area_km2", "0"), ("area_km2", "-2"), ("rigs", "0"), ("rigs", "2.5"), ("rigs", "1000"), ("location_no", "x"), ("density", "very"), ("shape", "x"), ("body_r_m", "3")] {
            assert!(!ok(&mut x, k, v), "{k} {v}");
            assert_eq!(x, was, "{k} {v}");
        }
        assert!(x.set("colour", "red").is_none());
        for k in ["ring_m", "area_km2", "rigs", "density", "location_no", "mined", "shape"] { assert!(ok(&mut x, k, "")); }
        assert_eq!(x, Extra::default());
        x.set("mined", &"ş".repeat(400)).unwrap().unwrap();
        assert_eq!(x.mined.chars().count(), MINED_LEN);
    }

    #[test]
    fn an_import_only_fills_what_is_empty() {
        let mut a = Extra { ring_m: Some(1_000.0), mined: "Gold".into(), ..Extra::default() };
        assert!(a.fill(&full()));
        assert_eq!((a.ring_m, a.mined.as_str(), a.rigs, a.shape.as_ref(), a.body_r_m), (Some(1_000.0), "Gold", Some(4), full().shape.as_ref(), full().body_r_m));
        assert!(!a.fill(&full()), "the second time there is nothing to fill");
    }

    #[test]
    fn another_body_means_the_size_and_the_area_are_not_known() {
        let mut a = full();
        a.forget_body();
        assert_eq!((a.body_r_m, a.shape.as_ref().unwrap().km2, a.shape.as_ref().unwrap().pts.len()), (None, None, 4));
        a.know(1_036_862.4375);
        assert_eq!(a, full(), "and with the size back the area is");
        a.know(2.0 * 1_036_862.4375);
        let (big, small) = (a.shape.unwrap().km2.unwrap(), full().shape.unwrap().km2.unwrap());
        assert!((big / small - 4.0).abs() < 0.001, "twice the ball, four times the area: {big} {small}");
    }

    #[test]
    fn csv_cells_and_back() {
        let c = full().cells();
        assert_eq!((c[0].as_str(), c[2].as_str(), c[4].as_str()), ("5", "4", "medium"));
        assert_eq!(Extra::from_cells(|i| c[i].clone()), full());
        assert_eq!(Extra::from_cells(|_| String::new()), Extra::default());
        assert_eq!(Extra::from_cells(|_| "=1+1".into()), Extra { mined: "=1+1".into(), ..Extra::default() });
    }

    #[test]
    fn goods_are_offered_and_a_list_is_completed_at_its_end() {
        let n = |t: &str| suggest_mined(t, vec!["Gold, Moon Dust".into(), "iridium".into()]).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(n("iri"), ["iridium"], "as you wrote it before, once");
        assert_eq!(n("moo"), ["Moon Dust"]);
        assert_eq!(n("Iridium, os"), ["Iridium, Osmium"]);
        assert!(!n("Iridium, ").iter().any(|x| x.to_lowercase() == "iridium, iridium"), "not the same one twice");
        assert_eq!(n("").len(), GOODS.len() + 1);
        assert_eq!(n("low t"), ["Low Temperature Diamonds"]);
        let mut s = GOODS.to_vec();
        s.sort();
        assert_eq!(s, GOODS, "in the order of the alphabet");
    }
}
