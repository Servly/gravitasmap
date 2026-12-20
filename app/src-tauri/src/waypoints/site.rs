//! GUARDIAN SITES on the Waypoint Map (app 0.9.87): the buildings and the things lying about at a Guardian ruin, drawn by GRAVITAS from its own
//! measurements (data/guardian_bear.json: one site so far, Bear on Synuefe EU-Q c21-10 A 3). A site is a flat picture in METRES east and north of a
//! fixed point of the body (its origin), made once; where YOU stand in that picture comes from the latitude and longitude the game wrote (the same
//! formulas the picture was made with, so a point stands where it was measured). Nothing here reads a file of the game or the network, and nothing is
//! kept about the player: the layer is the same for everybody.
//! The window asks `layer` for what to draw at the range it shows now; far away only a line of words (`Site::far_m`), closer the buildings fade in,
//! then the things, then the small ones (obelisks, puddles), so nothing pops up and the picture never gets crowded.
use serde_json::{json, Value};
use std::sync::OnceLock;

const DATA: &str = include_str!("../../data/guardian_bear.json");

/// The kinds of a thing at a site, in the order the model and the painter know them by (the data's names).
pub const KINDS: [&str; 12] = ["relic_tower", "energy_pylon", "casket", "tablet", "totem", "urn", "orb", "component_tower", "empty_puddle", "relic_placement", "data_scan", "material"];
/// The kind an empty puddle has (not worth being "the nearest thing").
const EMPTY_PUDDLE: u8 = 8;
/// The site is on the map when you are this near its middle (metres). Beyond it the map shows nothing of it.
pub const SHOW_M: f64 = 3000.0;

pub struct Item { pub kind: u8, pub e: f64, pub n: f64 }
/// One outline: kind 0 a building, 1 the floor of a round or oval yard, 2 a plain yard. `c` and `r` are its middle and its reach (for leaving it out when far).
pub struct Part { pub kind: u8, pub pts: Vec<(f64, f64)>, pub c: (f64, f64), pub r: f64 }
pub struct Site {
    pub id: String,
    pub name: String,
    pub system: String,
    pub body: String,
    pub lat0: f64,
    pub lon0: f64,
    pub radius: f64,
    pub items: Vec<Item>,
    pub obelisks: Vec<(f64, f64)>,
    pub puddles: Vec<(f64, f64)>,
    pub parts: Vec<Part>,
    /// the middle of the site (metres east and north of the origin) and how far its farthest corner is from it
    pub centre: (f64, f64),
    pub reach: f64,
}

/// What the map shows at a range: how much of each group (0 to 100) and where the things are. See `Site::layer`.
pub struct View { pub e: f64, pub n: f64, pub rot: f64, pub range: f64, pub units: f64 }

impl View {
    /// A point of the site as units right and up on the map: the map is turned so that `rot` degrees (the heading, or 0) are up.
    #[cfg(test)]
    pub fn u_pub(&self, e: f64, n: f64) -> (i64, i64) { self.u(e, n) }
    fn u(&self, e: f64, n: f64) -> (i64, i64) {
        let (dx, dy) = (e - self.e, n - self.n);
        let (s, c) = self.rot.to_radians().sin_cos();
        let k = self.units / self.range;
        (((dx * c - dy * s) * k).round() as i64, ((dx * s + dy * c) * k).round() as i64)
    }
}

/// 0 at `hi` metres of range or more, 1 at `lo` or less, smooth between (a group fades in as the map zooms in).
pub fn fade(range: f64, hi: f64, lo: f64) -> f64 {
    let t = ((hi - range) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn pct(a: f64) -> i64 { (a * 100.0).round() as i64 }

fn same(a: &str, b: &str) -> bool { let (a, b) = (a.trim(), b.trim()); !a.is_empty() && a.eq_ignore_ascii_case(b) }

fn pair(v: &Value) -> Option<(f64, f64)> { let a = v.as_array()?; Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?)) }

fn parse(v: &Value) -> Option<Site> {
    let o = v.get("origin")?.as_array()?;
    let (lat0, lon0) = (o.first()?.as_f64()?, o.get(1)?.as_f64()?);
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let items: Vec<Item> = v.get("items")?.as_array()?.iter().filter_map(|i| {
        let a = i.as_array()?;
        let name = a.first()?.as_str()?;
        let kind = KINDS.iter().position(|k| *k == name)? as u8;
        Some(Item { kind, e: a.get(1)?.as_f64()?, n: a.get(2)?.as_f64()? })
    }).collect();
    let list = |k: &str| -> Vec<(f64, f64)> { v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(pair).collect()).unwrap_or_default() };
    let parts: Vec<Part> = v.get("parts")?.as_array()?.iter().filter_map(|p| {
        let pts: Vec<(f64, f64)> = p.get("p")?.as_array()?.iter().filter_map(pair).collect();
        if pts.len() < 3 { return None; }
        let c = (pts.iter().map(|q| q.0).sum::<f64>() / pts.len() as f64, pts.iter().map(|q| q.1).sum::<f64>() / pts.len() as f64);
        let r = pts.iter().map(|q| (q.0 - c.0).hypot(q.1 - c.1)).fold(0.0, f64::max);
        Some(Part { kind: p.get("k").and_then(Value::as_u64).unwrap_or(0) as u8, pts, c, r })
    }).collect();
    let (obelisks, puddles) = (list("obelisks"), list("puddles"));
    // the middle: the middle of the box round everything, and the reach from there
    let all: Vec<(f64, f64)> = items.iter().map(|i| (i.e, i.n)).chain(obelisks.iter().copied()).chain(puddles.iter().copied()).chain(parts.iter().flat_map(|p| p.pts.iter().copied())).collect();
    if all.is_empty() { return None; }
    let (x0, x1) = (all.iter().map(|p| p.0).fold(f64::MAX, f64::min), all.iter().map(|p| p.0).fold(f64::MIN, f64::max));
    let (y0, y1) = (all.iter().map(|p| p.1).fold(f64::MAX, f64::min), all.iter().map(|p| p.1).fold(f64::MIN, f64::max));
    let centre = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let reach = all.iter().map(|p| (p.0 - centre.0).hypot(p.1 - centre.1)).fold(0.0, f64::max);
    Some(Site { id: text("id"), name: text("name"), system: text("system"), body: text("body"), lat0, lon0, radius: v.get("radius")?.as_f64()?, items, obelisks, puddles, parts, centre, reach })
}

/// Every site this version knows.
pub fn all() -> &'static [Site] {
    static SITES: OnceLock<Vec<Site>> = OnceLock::new();
    SITES.get_or_init(|| {
        let v: Value = serde_json::from_str(DATA).unwrap_or(Value::Null);
        v.get("sites").and_then(Value::as_array).map(|a| a.iter().filter_map(parse).collect()).unwrap_or_default()
    })
}

/// The site on this body (the name the game's Status.json gives), if there is one.
pub fn for_body(body: &str) -> Option<&'static Site> { all().iter().find(|s| same(&s.body, body)) }

impl Site {
    fn metres_per_degree(&self) -> f64 { self.radius * std::f64::consts::PI / 180.0 }
    /// A latitude and longitude as metres east and north of the origin (the formulas the picture was made with).
    pub fn en(&self, lat: f64, lon: f64) -> (f64, f64) {
        let m = self.metres_per_degree();
        ((lon - self.lon0) * self.lat0.to_radians().cos() * m, (lat - self.lat0) * m)
    }
    /// The other way.
    pub fn latlon(&self, e: f64, n: f64) -> (f64, f64) {
        let m = self.metres_per_degree();
        (self.lat0 + n / m, self.lon0 + e / (m * self.lat0.to_radians().cos()))
    }
    /// The middle of the site as a latitude and longitude.
    pub fn centre_latlon(&self) -> (f64, f64) { self.latlon(self.centre.0, self.centre.1) }
    /// The whole site as latitudes and longitudes for the page's map (wpsite.js draws it on its own ground): the same formulas as `latlon`, so there is one
    /// place where the frame is worked out. `centre` and `reach` (metres) say where it is and how far it goes, `kinds` the names of the things' kinds.
    pub fn page_json(&self) -> Value {
        let r = |x: f64| (x * 1e7).round() / 1e7;
        let ll = |e: f64, n: f64| { let p = self.latlon(e, n); json!([r(p.0), r(p.1)]) };
        let c = self.centre_latlon();
        json!({
            "name": self.name, "centre": [r(c.0), r(c.1)], "reach": self.reach.round(), "kinds": KINDS,
            "items": self.items.iter().map(|i| { let p = self.latlon(i.e, i.n); json!([i.kind, r(p.0), r(p.1)]) }).collect::<Vec<_>>(),
            "obelisks": self.obelisks.iter().map(|o| ll(o.0, o.1)).collect::<Vec<_>>(),
            "puddles": self.puddles.iter().map(|o| ll(o.0, o.1)).collect::<Vec<_>>(),
            "parts": self.parts.iter().map(|p| json!([p.kind, p.pts.iter().map(|q| ll(q.0, q.1)).collect::<Vec<_>>()])).collect::<Vec<_>>(),
        })
    }
    /// How far the middle of the site is from here (`e`, `n` in the site's metres), the straight distance on the flat picture.
    pub fn centre_m(&self, e: f64, n: f64) -> f64 { (self.centre.0 - e).hypot(self.centre.1 - n) }
    /// Is the site on the map for somebody here?
    pub fn near(&self, e: f64, n: f64) -> bool { self.centre_m(e, n) <= SHOW_M }
    /// Are we inside the site's ground (so what matters is what lies about, not how far the site is)?
    pub fn inside(&self, e: f64, n: f64) -> bool { self.centre_m(e, n) <= self.reach + 40.0 }
    /// The nearest thing (not an empty puddle, not an obelisk or a puddle: those are everywhere): its kind and how far it is.
    pub fn nearest(&self, e: f64, n: f64) -> Option<(u8, f64)> {
        self.items.iter().filter(|i| i.kind != EMPTY_PUDDLE).map(|i| (i.kind, (i.e - e).hypot(i.n - n))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// What the map draws at this range, as the model carries it: `ab`, `ai`, `ao` how much of the buildings, the things and the small ones to show
    /// (0 to 100, they fade in as the range shrinks), `b` the outlines [kind, x1, y1, x2, y2, ...], `i` the things [kind, x, y], `o` the obelisks and `p`
    /// the puddles [x, y], all as units right and up on the map. Only what is near the edge of the map or inside it is given. None: nothing to draw yet.
    pub fn layer(&self, v: &View) -> Option<Value> {
        let (ab, ai, ao) = (fade(v.range, 1800.0, 1200.0), fade(v.range, 900.0, 500.0), fade(v.range, 450.0, 300.0));
        if ab <= 0.01 { return None; }
        let lim = v.range * 1.08;
        let near = |e: f64, n: f64, pad: f64| (e - v.e).hypot(n - v.n) <= lim + pad;
        let b: Vec<Value> = self.parts.iter().filter(|p| near(p.c.0, p.c.1, p.r)).map(|p| {
            let mut row = vec![json!(p.kind)];
            for q in &p.pts { let u = v.u(q.0, q.1); row.push(json!(u.0)); row.push(json!(u.1)); }
            Value::Array(row)
        }).collect();
        let i: Vec<Value> = if ai > 0.01 { self.items.iter().filter(|t| near(t.e, t.n, 0.0)).map(|t| { let u = v.u(t.e, t.n); json!([t.kind, u.0, u.1]) }).collect() } else { Vec::new() };
        let dots = |l: &[(f64, f64)], a: f64| -> Vec<Value> { if a > 0.01 { l.iter().filter(|p| near(p.0, p.1, 0.0)).map(|p| { let u = v.u(p.0, p.1); json!([u.0, u.1]) }).collect() } else { Vec::new() } };
        Some(json!({"ab": pct(ab), "ai": pct(ai), "ao": pct(ao), "b": b, "i": i, "o": dots(&self.obelisks, ao), "p": dots(&self.puddles, ao)}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bear() -> &'static Site { for_body("Synuefe EU-Q c21-10 A 3").expect("the data holds Bear") }

    #[test]
    fn the_data_holds_bear_with_what_was_measured() {
        let s = bear();
        assert_eq!(s.system, "Synuefe EU-Q c21-10");
        assert_eq!(s.items.len(), 36);
        assert_eq!((s.obelisks.len(), s.puddles.len(), s.parts.len()), (46, 17, 45));
        // (the six pylons Burak measured, five relic towers, and no kind the painter does not know)
        assert_eq!(s.items.iter().filter(|i| KINDS[i.kind as usize] == "energy_pylon").count(), 6);
        assert_eq!(s.items.iter().filter(|i| KINDS[i.kind as usize] == "relic_tower").count(), 5);
        assert!(s.reach > 250.0 && s.reach < 450.0, "reach {}", s.reach);
    }

    #[test]
    fn the_body_is_found_by_its_name_whatever_the_case_or_spaces() {
        assert!(for_body("synuefe eu-q c21-10 a 3 ").is_some());
        assert!(for_body("Synuefe EU-Q c21-10 A 4").is_none());
        assert!(for_body("").is_none());
    }

    #[test]
    fn a_latitude_and_longitude_make_the_round_trip() {
        let s = bear();
        for (e, n) in [(0.0, 0.0), (-282.2, -58.3), (274.8, 61.0), (500.0, -400.0)] {
            let (la, lo) = s.latlon(e, n);
            let (e2, n2) = s.en(la, lo);
            assert!((e - e2).abs() < 1e-6 && (n - n2).abs() < 1e-6, "{e} {n} -> {e2} {n2}");
        }
        // the origin is where the data says (the middle of the picture was measured from it)
        let (la, lo) = s.latlon(0.0, 0.0);
        assert!((la - 19.823608).abs() < 1e-9 && (lo + 82.460922).abs() < 1e-9);
    }

    #[test]
    fn a_pylon_stands_where_burak_measured_it() {
        // (his own reading of a pylon: E 13.6 N 20.3 from the origin, see notes/guardian-sites.md)
        let s = bear();
        let p = s.items.iter().find(|i| KINDS[i.kind as usize] == "energy_pylon" && (i.e - 13.6).abs() < 0.2).expect("the pylon near the origin");
        assert!((p.n - 20.3).abs() < 0.2);
    }

    #[test]
    fn the_fade_is_smooth_and_the_groups_come_one_after_the_other() {
        assert_eq!(fade(2000.0, 1800.0, 1200.0), 0.0);
        assert_eq!(fade(1000.0, 1800.0, 1200.0), 1.0);
        let mid = fade(1500.0, 1800.0, 1200.0);
        assert!((mid - 0.5).abs() < 1e-9);
        // no jump: a small change of range is a small change of fade
        let mut last = fade(1800.0, 1800.0, 1200.0);
        let mut r = 1800.0;
        while r > 1200.0 { r -= 1.0; let f = fade(r, 1800.0, 1200.0); assert!(f - last < 0.003, "{r}"); last = f; }
    }

    #[test]
    fn the_map_far_from_the_site_draws_nothing_and_near_it_draws_by_range() {
        let s = bear();
        let v = |range: f64| View { e: s.centre.0, n: s.centre.1, rot: 0.0, range, units: 1200.0 };
        assert!(s.layer(&v(5000.0)).is_none());
        let l = s.layer(&v(1500.0)).expect("buildings at 1.5 km");
        assert!(l["ab"].as_i64().unwrap() > 0 && l["ai"].as_i64().unwrap() == 0 && l["i"].as_array().unwrap().is_empty());
        let l = s.layer(&v(250.0)).expect("everything at 250 m");
        assert_eq!((l["ab"].as_i64(), l["ai"].as_i64(), l["ao"].as_i64()), (Some(100), Some(100), Some(100)));
        assert!(!l["o"].as_array().unwrap().is_empty() && !l["p"].as_array().unwrap().is_empty());
        // what is far out of the ring is left out
        let l = s.layer(&View { e: s.centre.0 + 3000.0, n: s.centre.1, rot: 0.0, range: 300.0, units: 1200.0 }).expect("layer");
        assert!(l["b"].as_array().unwrap().is_empty() && l["i"].as_array().unwrap().is_empty());
    }

    #[test]
    fn the_map_turns_with_the_heading_like_the_places_do() {
        let s = bear();
        // standing at the origin, a thing 100 m east: north up it is to the right, heading east (90) it is straight up, heading south (180) to the left
        let mk = |rot: f64| View { e: 0.0, n: 0.0, rot, range: 200.0, units: 1200.0 }.u(100.0, 0.0);
        assert_eq!(mk(0.0), (600, 0));
        let u = mk(90.0);
        assert!(u.0.abs() <= 1 && u.1 == 600, "{u:?}");
        let u = mk(180.0);
        assert!(u.0 == -600 && u.1.abs() <= 1, "{u:?}");
        let _ = s;
    }

    /// (ignored) writes what `wp_site` answers to the file SITE_DUMP: the browser stage's /__site (research/ui-mock/serve.py) must give the same
    #[test]
    #[ignore]
    fn dump_what_the_page_gets() {
        let p = std::env::var("SITE_DUMP").expect("SITE_DUMP");
        let s = for_body("Synuefe EU-Q c21-10 A 3").expect("the site");
        std::fs::write(p, s.page_json().to_string()).unwrap();
    }

    #[test]
    fn the_page_gets_the_whole_site_as_latitudes_and_longitudes() {
        let t = for_body("Synuefe EU-Q c21-10 A 3").unwrap();
        let j = t.page_json();
        assert_eq!(j["items"].as_array().unwrap().len(), t.items.len());
        assert_eq!((j["obelisks"].as_array().unwrap().len(), j["puddles"].as_array().unwrap().len(), j["parts"].as_array().unwrap().len()), (46, 17, 45));
        assert_eq!(j["kinds"].as_array().unwrap().len(), KINDS.len());
        assert!(j["items"].as_array().unwrap().iter().all(|i| i[0].as_u64().is_some_and(|k| (k as usize) < KINDS.len())), "a kind is its number, as wpsite.js reads it");
        // every point comes back to the metres it was made from (seven decimals are a centimetre)
        let (la, lo) = (j["items"][0][1].as_f64().unwrap(), j["items"][0][2].as_f64().unwrap());
        let (e, n) = t.en(la, lo);
        assert!((e - t.items[0].e).abs() < 0.05 && (n - t.items[0].n).abs() < 0.05, "{e} {n}");
        let c = j["centre"].as_array().unwrap();
        assert!((c[0].as_f64().unwrap() - 19.825569).abs() < 1e-5 && (c[1].as_f64().unwrap() + 82.460160).abs() < 1e-5, "{c:?}");
        assert!(j.to_string().len() < 40_000, "{}", j.to_string().len());
    }

    #[test]
    fn the_nearest_thing_is_a_thing_and_the_site_is_near_only_close_by() {
        let s = bear();
        let (k, d) = s.nearest(13.6, 20.3).expect("something");
        assert_eq!(KINDS[k as usize], "energy_pylon");
        assert!(d < 1.0, "{d}");
        assert!(s.near(0.0, 0.0) && !s.near(5000.0, 0.0));
        assert!(s.inside(s.centre.0, s.centre.1) && !s.inside(s.centre.0 + 1000.0, s.centre.1));
    }
}
