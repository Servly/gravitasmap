//! MINING: a place saves itself while the player mines on a surface (feedback 20, Jan 2027). Each tonne is one Journal line (`MiningRefined`), Status.json says
//! where the SRV stands. Tonnes that come right after each other are one rig's load; loads at spots apart from each other are rigs of their own. The place they
//! belong to gets the material, the tonnes, the time and the rigs; a place that is not there yet is made. What the player wrote is never replaced: a material is
//! only added to an empty field, the rigs only grow. The location's number stands in Status.json while the ship has it as its destination, and is remembered.
use super::{geo, list::Wp, place, State};
use crate::bgs::timeutil::parse_iso;
use serde_json::Value;

/// Tonnes of one load are at most this far apart, seconds.
const RUN: i64 = 8;
/// A place is made, and written, from this many tonnes on: a stray chunk is no mining place.
const FIRST: u32 = 3;
/// This many tonnes in one go are a rig's load (a full one has about 11).
const LOAD: u32 = 6;
/// Two loads nearer to each other than this are the same rig (rigs stand 78 m apart at the least).
const SAME_RIG: f64 = 40.0;
/// A place of the same material this near is this place; one that says nothing of a material must be nearer.
const SAME_PLACE: f64 = 150.0;
const BARE_PLACE: f64 = 60.0;
const SRV: u64 = 1 << 26;

#[derive(Default)]
pub struct Digs {
    /// the number of the location the ship was sent to, and its body's name or ""
    no: Option<u32>,
    /// the load that is running: material, body, the time of its last tonne, tonnes, tonnes written already, sum of the positions, the place it went to
    run: Option<Run>,
    /// the spots of the loads of this session: place, position
    spots: Vec<(u64, (f64, f64))>,
}
struct Run { good: String, last: i64, n: u32, kept: u32, sum: (f64, f64), at: (f64, f64), id: Option<u64> }

/// "$SAA_Unknown_Signal:#type=$PlanetaryMiningLocation_Name;:#index=3;" -> 3
fn location_no(d: &str) -> Option<u32> {
    if !d.contains("PlanetaryMiningLocation") { return None; }
    d.split("#index=").nth(1)?.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok().filter(|n| (1..=99_999).contains(n))
}
fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
/// The material's name as the list of goods has it (English), else the game's own word.
fn good_of(v: &Value) -> Option<String> {
    let t = v.get("Type").and_then(Value::as_str).unwrap_or("");
    let code = plain(t.trim_start_matches('$').trim_end_matches(';').trim_end_matches("_name").trim_end_matches("_Name"));
    place::GOODS.iter().find(|g| plain(g) == code || (code == "lowtemperaturediamond" && **g == "Low Temperature Diamonds")).map(|g| g.to_string())
        .or_else(|| v.get("Type_Localised").and_then(Value::as_str).map(str::to_string)).or((!code.is_empty()).then_some(code))
}

impl State {
    /// A new Status.json: the location the ship goes to, and a load that has ended is written.
    pub fn digs_status(&mut self, v: &Value) {
        if let Some(d) = v.get("Destination") {
            let in_ship = self.raw.flags & SRV == 0;
            if in_ship { self.digs.no = location_no(d.get("Name").and_then(Value::as_str).unwrap_or("")); }
        }
        let now = v.get("timestamp").and_then(Value::as_str).and_then(parse_iso);
        if let (Some(t), Some(r)) = (now, &self.digs.run) { if t - r.last > RUN { self.digs_end(); } }
    }

    /// A Journal line, written just now (never one of an older Journal: those have no position).
    pub fn digs_line(&mut self, v: &Value) {
        match v.get("event").and_then(Value::as_str).unwrap_or("") {
            "FSDJump" | "CarrierJump" | "LeaveBody" | "Shutdown" | "DockSRV" => { self.digs_end(); return; }
            "Touchdown" => { if let Some(n) = v.get("NearestDestination").and_then(Value::as_str).and_then(location_no) { self.digs.no = Some(n); } return; }
            "MiningRefined" => {}
            _ => return,
        }
        // (only in the SRV with a position: ring mining in the ship has none)
        let (Some(at), true, false) = (self.raw.pos, self.raw.flags & SRV != 0, self.raw.body.is_empty()) else { return };
        let (Some(good), Some(t)) = (good_of(v), v.get("timestamp").and_then(Value::as_str).and_then(parse_iso)) else { return };
        if self.digs.run.as_ref().is_some_and(|r| r.good != good || t - r.last > RUN || geo::distance(self.raw.radius, r.at.0, r.at.1, at.0, at.1) > SAME_RIG) { self.digs_end(); }
        let r = self.digs.run.get_or_insert_with(|| Run { good, last: t, n: 0, kept: 0, sum: (0.0, 0.0), at, id: None });
        r.n += 1;
        r.last = t;
        r.sum = (r.sum.0 + at.0 - r.at.0, r.sum.1 + at.1 - r.at.1); // (off the first one: a mean of big numbers loses the small ones)
        if r.n == FIRST { self.digs_write(); }
    }

    fn digs_end(&mut self) {
        // (one or two tonnes of a place that is there already are counted, alone they make none)
        self.digs_write();
        self.digs.run = None;
    }

    /// The place of this load: of this material (or without one) and near enough, the nearest first. A place whose drawn area holds the spot is at no distance.
    fn digs_place(&self, good: &str, at: (f64, f64)) -> Option<u64> {
        let g = plain(good);
        self.list.items.iter().filter(|w| super::same(&w.body, &self.raw.body)).filter_map(|w| {
            let p = w.pos()?;
            let d = if w.x.shape.as_ref().is_some_and(|s| holds(&s.pts, at)) { 0.0 } else { geo::distance(self.raw.radius, p.0, p.1, at.0, at.1) };
            let has = plain(&w.x.mined).contains(&g) || plain(&w.note).contains(&g);
            let most = if has { SAME_PLACE } else if w.x.mined.is_empty() { BARE_PLACE } else { return None };
            (d <= most).then_some((d, w.id))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    fn digs_write(&mut self) {
        let Some(mut r) = self.digs.run.take() else { return };
        let new = r.n - r.kept;
        let at = (r.at.0 + r.sum.0 / r.n as f64, r.at.1 + r.sum.1 / r.n as f64);
        let id = r.id.filter(|i| self.list.find(*i).is_some()).or_else(|| self.digs_place(&r.good, at));
        let id = match id {
            Some(i) => i,
            None if r.n < FIRST || r.id.is_some() => { self.digs.run = Some(r); return; } // (the player deleted it while this load ran: it does not come back)
            None => {
                let mut w = Wp::blank(0);
                let six = |x: f64| (x * 1e6).round() / 1e6;
                (w.system, w.addr, w.body, w.note) = (self.system.clone(), self.system_addr, self.raw.body.clone(), r.good.clone());
                (w.lat, w.lon, w.added) = (Some(six(at.0)), Some(six(at.1)), super::now_secs());
                w.x.body_r_m = place::body_radius(self.raw.radius);
                self.list.add(w)
            }
        };
        r.id = Some(id);
        if r.n >= LOAD && !self.digs.spots.iter().any(|s| s.0 == id && geo::distance(self.raw.radius, s.1.0, s.1.1, at.0, at.1) < SAME_RIG) { self.digs.spots.push((id, at)); }
        let rigs = self.digs.spots.iter().filter(|s| s.0 == id).count() as u32;
        let no = self.digs.no;
        let Some(w) = self.list.find_mut(id) else { return };
        let was = w.x.clone();
        if w.x.mined.is_empty() { w.x.mined = r.good.clone(); }
        if w.x.location_no.is_none() { w.x.location_no = no; }
        if rigs > w.x.rigs.unwrap_or(0) { w.x.rigs = Some(rigs); }
        if new > 0 { w.x.mined_t = Some(w.x.mined_t.unwrap_or(0).saturating_add(new)); w.x.mined_at = Some(r.last); }
        let other = w.x != was;
        r.kept = r.n;
        self.digs.run = Some(r);
        if other { self.changed(); self.follow_scope(); }
    }
}
/// Is the point inside the drawn area? (An area is small: latitude and longitude as they are, but not over the 180 line.)
fn holds(l: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut c = false;
    for i in 0..l.len() { let (a, b) = (l[i], l[(i + 1) % l.len()]); if (a.0 > p.0) != (b.0 > p.0) && p.1 < (b.1 - a.1) * (p.0 - a.0) / (b.0 - a.0) + a.1 { c = !c; } }
    c
}

#[cfg(test)]
mod tests {
    use super::super::list::List;
    use super::*;
    use serde_json::json;
    const R: f64 = 1_200_000.0;
    fn iso(t: i64) -> String { format!("2027-01-01T{:02}:{:02}:{:02}Z", t / 3600, t / 60 % 60, t % 60) }
    fn at(x: f64, y: f64) -> (f64, f64) { (10.0 + (y / R).to_degrees(), 20.0 + (x / R).to_degrees() / 10f64.to_radians().cos()) }
    fn stand(s: &mut State, t: i64, p: (f64, f64), srv: bool, dest: &str) {
        let v = json!({"timestamp": iso(t), "BodyName": "Demo 2 a", "PlanetRadius": R, "Latitude": p.0, "Longitude": p.1, "Heading": 0, "Altitude": 0, "Destination": {"System": 1, "Body": 2, "Name": dest}});
        s.feed(&v, (1 << 21) | if srv { SRV } else { 1 << 24 });
        s.digs_status(&v);
    }
    fn load(s: &mut State, t: i64, n: i64, good: &str) { for i in 0..n { s.digs_line(&json!({"timestamp": iso(t + i), "event": "MiningRefined", "Type": format!("${good}_name;"), "Type_Localised": good})); } }
    const PLACE: &str = "$SAA_Unknown_Signal:#type=$PlanetaryMiningLocation_Name;:#index=3;";

    #[test]
    fn a_circuit_of_four_rigs_makes_one_place_that_knows_them() {
        let mut s = State::new(None, List::new());
        s.system = "Demo".into();
        stand(&mut s, 10, at(500.0, 0.0), false, PLACE);
        let rigs = [(0.0, 0.0), (79.0, 0.0), (79.0, 79.0), (0.0, 79.0)];
        for lap in 0..2 { for (i, r) in rigs.iter().enumerate() {
            let t = 1_000 + lap * 600 + i as i64 * 40;
            stand(&mut s, t, at(r.0 + lap as f64 * 6.0, r.1), true, "");
            load(&mut s, t + 2, 11, "monazite");
        } }
        stand(&mut s, 3_000, at(900.0, 0.0), true, "");
        assert_eq!(s.list.items.len(), 1, "{:?}", s.list.items);
        let w = &s.list.items[0];
        assert_eq!((w.note.as_str(), w.x.mined.as_str(), w.x.rigs, w.x.mined_t, w.x.location_no, w.system.as_str()), ("Monazite", "Monazite", Some(4), Some(88), Some(3), "Demo"));
        // another deposit 1,270 m away is another place, another material beside it too
        stand(&mut s, 4_000, at(1_270.0, 0.0), true, "");
        load(&mut s, 4_001, 11, "monazite");
        stand(&mut s, 4_100, at(90.0, 90.0), true, "");
        load(&mut s, 4_101, 11, "alexandrite");
        stand(&mut s, 4_200, at(90.0, 90.0), true, "");
        assert_eq!(s.list.items.iter().map(|w| (w.x.mined.as_str(), w.x.rigs, w.x.mined_t)).collect::<Vec<_>>(), [("Monazite", Some(4), Some(88)), ("Monazite", Some(1), Some(11)), ("Alexandrite", Some(1), Some(11))]);
    }
    #[test]
    fn what_the_player_wrote_stays_and_a_stray_chunk_or_a_ring_makes_no_place() {
        let mut s = State::new(None, List::new());
        let p = at(0.0, 0.0);
        let id = s.add_place(&json!({"body": "Demo 2 a", "lat": p.0, "lon": p.1, "note": "Alexandrite, MA:H, 5 rigs", "rigs": 5, "location_no": 7})).unwrap().id;
        stand(&mut s, 10, at(70.0, 0.0), true, PLACE);
        load(&mut s, 11, 11, "alexandrite");
        stand(&mut s, 60, at(70.0, 0.0), true, "");
        let w = s.list.find(id).unwrap();
        assert_eq!((s.list.items.len(), w.note.as_str(), w.x.rigs, w.x.location_no, w.x.mined_t, w.x.mined.as_str()), (1, "Alexandrite, MA:H, 5 rigs", Some(5), Some(7), Some(11), "Alexandrite"));
        stand(&mut s, 100, at(5_000.0, 0.0), true, "");
        load(&mut s, 101, 2, "gold");
        stand(&mut s, 200, at(5_000.0, 0.0), true, "");
        stand(&mut s, 300, at(5_000.0, 0.0), false, "");
        load(&mut s, 301, 11, "gold");
        stand(&mut s, 400, at(5_000.0, 0.0), false, "");
        assert_eq!(s.list.items.len(), 1);
        // deleted while the load runs: it does not come back with the next tonne
        stand(&mut s, 500, at(9_000.0, 0.0), true, "");
        load(&mut s, 501, 5, "gold");
        let new = s.list.items[1].id;
        s.delete(new);
        load(&mut s, 506, 5, "gold");
        stand(&mut s, 600, at(9_000.0, 0.0), true, "");
        assert_eq!(s.list.items.len(), 1);
    }
    /// Burak's recorded trip (research/, this computer only): status.jsonl of the recorder and the Journal of that time.
    #[test]
    fn the_recorded_trip_saves_its_two_rigs() {
        let (Some(st), Some(jo)) = (std::env::var_os("GV_TRIP"), std::env::var_os("GV_TRIP_JOURNAL")) else { return };
        let mut all: Vec<(i64, bool, Value)> = Vec::new();
        for l in std::fs::read_to_string(st).unwrap().lines() { let v: Value = serde_json::from_str(l).unwrap(); all.push((v["t"].as_i64().unwrap(), true, v["d"].clone())); }
        for l in std::fs::read_to_string(jo).unwrap().lines() { let Ok(v) = serde_json::from_str::<Value>(l) else { continue }; if let Some(t) = v["timestamp"].as_str().and_then(parse_iso) { all.push((t * 1000 + 500, false, v)); } }
        all.sort_by_key(|x| x.0);
        let mut s = State::new(None, List::new());
        for (_, status, v) in &all { if *status { let f = v["Flags"].as_u64().unwrap_or(0); s.feed(v, f); s.digs_status(v); } else { s.digs_line(v); } }
        for w in &s.list.items { println!("TRIP {} {:?} rigs {:?} t {:?} no {:?}", w.note, w.pos().map(|_| "placed"), w.x.rigs, w.x.mined_t, w.x.location_no); }
        assert!(!s.list.items.is_empty());
    }
}
