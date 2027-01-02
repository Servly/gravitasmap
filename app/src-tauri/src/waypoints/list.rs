//! WAYPOINTS: the list of places (no limit), its file, and import and export (JSON whole, CSV the simple way).
//! The file is GRAVITAS's own, in its data folder: waypoints.json, written whole in one step (store::write_atomic), a second copy in the backup
//! folder (store::mirror), a damaged file set aside and the copy used (store::load_json). The game's files are never touched.
use super::geo;
use super::place::{Extra, CSV_HEADS};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const FILE: &str = "waypoints.json";

#[derive(Clone, Debug, PartialEq)]
pub struct Wp {
    pub id: u64,
    /// its own switch: an entry that is off is kept but never shown, never guided to
    pub on: bool,
    pub system: String,
    pub body: String,
    pub note: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// when it was added (seconds since 1970), 0 = unknown
    pub added: i64,
    /// the game's own numbers when it was saved from live data (0 / -1 = none): a target can then match by id
    pub addr: u64,
    pub body_id: i64,
    /// what the place holds besides (its ring, its shape, what is mined there ...), all optional: place.rs
    pub x: Extra,
}

impl Wp {
    pub fn blank(id: u64) -> Wp { Wp { id, on: true, system: String::new(), body: String::new(), note: String::new(), lat: None, lon: None, added: 0, addr: 0, body_id: -1, x: Extra::default() } }
    pub fn pos(&self) -> Option<(f64, f64)> { match (self.lat, self.lon) { (Some(a), Some(o)) if geo::valid(a, o) => Some((a, o)), _ => None } }
    pub fn to_json(&self) -> Value {
        let mut v = json!({"id": self.id, "on": self.on, "system": self.system, "body": self.body, "note": self.note, "lat": self.lat, "lon": self.lon, "added": self.added, "addr": self.addr, "bid": self.body_id});
        self.x.write(&mut v);
        v
    }
    fn from_json(v: &Value, id: u64) -> Option<Wp> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let f = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        let mut w = Wp::blank(id);
        w.on = v.get("on").and_then(Value::as_bool).unwrap_or(true);
        w.system = s("system");
        w.body = s("body");
        w.note = s("note");
        // (each number kept on its own while it is in range: a row the person half filled in keeps what was typed; pos() needs both)
        (w.lat, w.lon) = (f("lat").filter(|x| x.abs() <= 90.0), f("lon").filter(|x| x.abs() <= 180.0));
        w.added = v.get("added").and_then(Value::as_i64).unwrap_or(0);
        w.addr = v.get("addr").and_then(Value::as_u64).unwrap_or(0);
        w.body_id = v.get("bid").and_then(Value::as_i64).unwrap_or(-1);
        w.x = Extra::read(v);
        Some(w)
    }
}

fn key_of(w: &Wp) -> (String, String, String, Option<i64>, Option<i64>) {
    let q = |v: Option<f64>| v.map(|x| (x * 1e6).round() as i64);
    (w.system.trim().to_lowercase(), w.body.trim().to_lowercase(), w.note.trim().to_string(), q(w.lat), q(w.lon))
}

#[derive(Default, Debug, PartialEq)]
pub struct List {
    pub items: Vec<Wp>,
    pub next_id: u64,
}

/// What an import did.
#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub struct Imported { pub added: usize, pub already: usize, pub bad: usize, /** places that were there and got a ring, a shape ... they did not have */ pub filled: usize }

impl List {
    pub fn new() -> List { List { items: Vec::new(), next_id: 1 } }

    pub fn to_json(&self) -> Value { json!({"v": 1, "next_id": self.next_id, "items": self.items.iter().map(Wp::to_json).collect::<Vec<_>>()}) }

    /// Tolerant: a hand-edited or older file never stops the app (a bad item is left out, a missing key takes its default).
    pub fn from_json(v: &Value) -> List {
        let mut l = List::new();
        let mut seen: HashSet<u64> = HashSet::new();
        let mut max = 0u64;
        for it in v.get("items").and_then(Value::as_array).into_iter().flatten() {
            if !it.is_object() { continue; }
            let want = it.get("id").and_then(Value::as_u64).unwrap_or(0);
            let id = if want > 0 && !seen.contains(&want) { want } else { 0 };
            if let Some(mut w) = Wp::from_json(it, id) {
                if id > 0 { seen.insert(id); max = max.max(id); }
                w.id = id;
                l.items.push(w);
            }
        }
        // (an entry with no usable id gets the next free one)
        let mut next = (max + 1).max(v.get("next_id").and_then(Value::as_u64).unwrap_or(0));
        for w in l.items.iter_mut().filter(|w| w.id == 0) { w.id = next; next += 1; }
        l.next_id = next;
        l
    }

    pub fn add(&mut self, mut w: Wp) -> u64 {
        w.id = self.next_id;
        self.next_id += 1;
        let id = w.id;
        self.items.push(w);
        id
    }
    pub fn find(&self, id: u64) -> Option<&Wp> { self.items.iter().find(|w| w.id == id) }
    pub fn find_mut(&mut self, id: u64) -> Option<&mut Wp> { self.items.iter_mut().find(|w| w.id == id) }
    pub fn remove(&mut self, id: u64) -> bool {
        let n = self.items.len();
        self.items.retain(|w| w.id != id);
        self.items.len() != n
    }

    /// One field changed from the page. Text fields are cut to a sane length; a position field takes a number (comma or point) or "" (cleared).
    pub fn set_field(&mut self, id: u64, field: &str, value: &str) -> Result<(), String> { self.find_mut(id).ok_or("no such place")?.set(field, value) }
}

impl Wp {
    pub fn set(&mut self, field: &str, value: &str) -> Result<(), String> {
        let w = self;
        let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        match field {
            "system" => w.system = cut(value.trim(), 120),
            "body" => {
                let b = cut(value.trim(), 120);
                if !b.eq_ignore_ascii_case(w.body.trim()) { w.x.forget_body(); }
                w.body = b;
            }
            "note" => w.note = cut(value, 2000),
            "on" => w.on = matches!(value, "true" | "1" | "on"),
            "lat" | "lon" => {
                let v = if value.trim().is_empty() { None } else { Some(geo::num(value).ok_or("not a number")?) };
                if let Some(x) = v { let lim = if field == "lat" { 90.0 } else { 180.0 }; if x.abs() > lim { return Err(format!("beyond {lim}")); } }
                if field == "lat" { w.lat = v } else { w.lon = v }
                // (one without the other is no place: the pair is kept as typed so a half-filled row is not lost, pos() says no)
            }
            // both at once: a circle that was moved on the map (never half of it)
            "pos" => {
                let (la, lo) = value.split_once(',').and_then(|(a, b)| Some((geo::num(a)?, geo::num(b)?))).ok_or("not a position")?;
                if !geo::valid(la, lo) { return Err("beyond the map".into()); }
                (w.lat, w.lon) = (Some(la), Some(lo));
            }
            _ => return w.x.set(field, value).unwrap_or_else(|| Err("no such field".into())),
        }
        Ok(())
    }
}

impl List {
    // ---------------------------------------------------------------------------------------- CSV

    /// System, Body, Notes, Latitude, Longitude (one row each, a header first). A text that starts with = + - @ gets a quote mark in front so a
    /// spreadsheet does not read it as a formula; numbers are written plain (a negative latitude starts with a minus and is a number).
    /// When any place has a ring, a shape or another of place.rs's fields, their columns follow (without one the file is exactly the old one).
    pub fn csv(&self) -> String {
        let more = self.items.iter().any(|w| w.x.any());
        let mut out = String::from("System,Body,Notes,Latitude,Longitude");
        if more { for h in CSV_HEADS { out.push(','); out.push_str(h); } }
        out.push_str("\r\n");
        for w in &self.items {
            let f = |s: &str| csv_field(s, true);
            let n = |v: Option<f64>| v.map(|x| format!("{x}")).unwrap_or_default();
            out.push_str(&format!("{},{},{},{},{}", f(&w.system), f(&w.body), f(&w.note), n(w.lat), n(w.lon)));
            if more { for c in w.x.cells() { out.push(','); out.push_str(&f(&c)); } }
            out.push_str("\r\n");
        }
        out
    }

    /// Adds the rows of a CSV (comma, semicolon or tab; a header is recognised by its words; quotes and line breaks inside quotes are kept).
    /// Nothing existing is changed. A row whose position is written but cannot be read is left out and counted; an empty position is kept as a note.
    pub fn import_csv(&mut self, text: &str) -> Imported {
        let rows = parse_csv(text);
        let mut r = Imported::default();
        let mut it = rows.into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty())).peekable();
        let Some(first) = it.peek().cloned() else { return r };
        let lower: Vec<String> = first.iter().map(|c| c.trim().to_lowercase()).collect();
        let col = |names: &[&str]| lower.iter().position(|c| names.contains(&c.as_str()));
        let header = col(&["latitude", "lat"]).is_some() || col(&["system", "body", "notes", "note"]).is_some() && col(&["longitude", "lon", "long", "lng"]).is_some();
        let extra: Vec<Option<usize>> = CSV_HEADS.iter().map(|h| if header { col(&[h.to_lowercase().as_str()]) } else { None }).collect();
        let (mut c_sys, mut c_body, mut c_note, mut c_lat, mut c_lon) = (0usize, 1usize, 2usize, 3usize, 4usize);
        if header {
            it.next();
            c_sys = col(&["system", "star system"]).unwrap_or(usize::MAX);
            c_body = col(&["body", "planet", "moon"]).unwrap_or(usize::MAX);
            c_note = col(&["notes", "note", "description", "name"]).unwrap_or(usize::MAX);
            c_lat = col(&["latitude", "lat"]).unwrap_or(usize::MAX);
            c_lon = col(&["longitude", "lon", "long", "lng"]).unwrap_or(usize::MAX);
        }
        let mut have: Vec<Wp> = Vec::new();
        for row in it {
            let g = |i: usize| row.get(i).map(|s| s.trim()).unwrap_or("");
            let (sl, so) = (g(c_lat), g(c_lon));
            let mut w = Wp::blank(0);
            w.system = unquote_formula(g(c_sys));
            w.body = unquote_formula(g(c_body));
            w.note = unquote_formula(row.get(c_note).map(String::as_str).unwrap_or("").trim());
            w.x = Extra::from_cells(|i| extra[i].and_then(|c| row.get(c)).map(|s| unquote_formula(s.trim())).unwrap_or_default());
            match (sl.is_empty(), so.is_empty()) {
                (true, true) => {}
                (false, false) => match (geo::num(sl), geo::num(so)) {
                    (Some(a), Some(o)) if geo::valid(a, o) => { w.lat = Some(a); w.lon = Some(o); }
                    // ("4.74 S" in a cell, or both numbers in the latitude cell)
                    _ => match geo::parse_position(&format!("{sl} {so}")) { Some((a, o)) => { w.lat = Some(a); w.lon = Some(o); } None => { r.bad += 1; continue; } },
                },
                _ => { r.bad += 1; continue; }
            }
            have.push(w);
        }
        self.merge(have, &mut r);
        r
    }

    /// The whole list as a file the page can offer again (JSON): id and the game's numbers included.
    pub fn export_json(&self) -> String {
        serde_json::to_string_pretty(&json!({"gravitas_waypoints": 1, "items": self.items.iter().map(Wp::to_json).collect::<Vec<_>>()})).unwrap_or_default()
    }

    /// Adds the places of a JSON export (ids are new ones). Returns None when the text is not such a file.
    pub fn import_json(&mut self, text: &str) -> Option<Imported> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let arr = v.get("items").and_then(Value::as_array).cloned().or_else(|| v.as_array().cloned())?;
        let mut r = Imported::default();
        let mut have = Vec::new();
        for it in &arr {
            if !it.is_object() { r.bad += 1; continue; }
            if let Some(w) = Wp::from_json(it, 0) { have.push(w); }
        }
        self.merge(have, &mut r);
        Some(r)
    }

    /// Imports either kind of file by what it holds.
    pub fn import_any(&mut self, text: &str) -> Imported {
        let t = text.trim_start_matches('\u{feff}');
        if t.trim_start().starts_with(['{', '[']) { if let Some(r) = self.import_json(t) { return r; } }
        self.import_csv(t)
    }

    /// Nothing existing is changed; a place that is there already only gets what it does not have (a ring, a shape ... that an older GRAVITAS had dropped).
    /// One spot can hold several places (saved twice with two rings, or places without a position that only have their location's number), so a place of the file
    /// and one of the list are the same only one to one: first those that agree in everything, then those where nothing disagrees, then those that were changed
    /// here since. What is left over is new. Two rows of the file that agree in everything are one place, as they always were.
    fn merge(&mut self, news: Vec<Wp>, r: &mut Imported) {
        let (mut spots, mut same) = (HashMap::new(), HashMap::new());
        for (i, w) in self.items.iter().enumerate() {
            let k = key_of(w);
            same.entry((k.clone(), w.x.held())).or_insert(i);
            spots.entry(k).or_insert_with(Vec::new).push(i);
        }
        // the rows, each with the places of its spot and the one it is
        let (mut taken, mut seen, mut rows) = (vec![false; self.items.len()], HashSet::new(), Vec::new());
        for w in news {
            let k = (key_of(&w), w.x.held());
            let at = same.get(&k).copied();
            let spot = spots.get(&k.0);
            if !seen.insert(k) { r.already += 1; continue; }
            if let Some(i) = at { taken[i] = true; }
            rows.push((w, spot, at));
        }
        // (the row that says most chooses first)
        let mut rest: Vec<usize> = (0..rows.len()).filter(|n| rows[*n].2.is_none() && rows[*n].1.is_some()).collect();
        rest.sort_by_key(|n| std::cmp::Reverse(rows[*n].0.x.count()));
        for changed in [false, true] {
            for &n in &rest {
                let (w, spot, at) = &mut rows[n];
                if at.is_some() { continue; }
                let best = spot.iter().flat_map(|v| v.iter()).filter(|i| !taken[**i]).filter_map(|i| self.items[*i].x.like(&w.x, changed, w.pos().is_some() || !w.note.trim().is_empty()).map(|k| (k, std::cmp::Reverse(*i)))).max();
                if let Some((_, i)) = best { taken[i.0] = true; *at = Some(i.0); }
            }
        }
        let rows: Vec<(Wp, Option<usize>)> = rows.into_iter().map(|(w, _, at)| (w, at)).collect();
        for (mut w, at) in rows {
            if let Some(i) = at {
                r.already += 1;
                if w.x.any() && self.items[i].x.fill(&w.x) { r.filled += 1; }
                continue;
            }
            if w.added == 0 { w.added = super::now_secs(); }
            self.add(w);
            r.added += 1;
        }
    }
}

fn csv_field(s: &str, text: bool) -> String {
    let mut v = s.to_string();
    if text && v.starts_with(['=', '+', '-', '@', '\t', '\r']) { v.insert(0, '\''); }
    if v.contains([',', '"', '\n', '\r', ';']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v }
}

/// The quote mark csv_field put in front of a text that starts with = + - @ is taken off again.
fn unquote_formula(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), c.next()) { (Some('\''), Some(n)) if matches!(n, '=' | '+' | '-' | '@') => s[1..].to_string(), _ => s.to_string() }
}

/// RFC 4180 rows, with the delimiter found from the first line (comma, semicolon or tab, whichever it has most of outside quotes).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let t = text.trim_start_matches('\u{feff}');
    let first: String = t.lines().next().unwrap_or("").to_string();
    let count = |c: char| { let mut q = false; first.chars().filter(|&x| { if x == '"' { q = !q; } x == c && !q }).count() };
    let delim = [(',', count(',')), (';', count(';')), ('\t', count('\t'))].into_iter().max_by_key(|(_, n)| *n).filter(|(_, n)| *n > 0).map(|(c, _)| c).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' { if chars.peek() == Some(&'"') { cell.push('"'); chars.next(); } else { quoted = false; } } else { cell.push(c); }
        } else if c == '"' && cell.is_empty() { quoted = true;
        } else if c == delim { row.push(std::mem::take(&mut cell));
        } else if c == '\r' { /* (the \n that follows ends the row; a lone \r is dropped) */
        } else if c == '\n' { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row));
        } else { cell.push(c); }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row); }
    rows
}

// -------------------------------------------------------------------------------------------- the file

pub fn path_in(dir: &Path) -> PathBuf { dir.join(FILE) }

/// The list from the folder: the file, else its backup copy (a file that is cut off is set aside), else an empty list.
pub fn load(dir: &Path) -> List {
    let p = path_in(dir);
    crate::store::restore(&p);
    crate::store::load_json(&p).map(|v| List::from_json(&v)).unwrap_or_else(List::new)
}

/// Writes the list whole, then copies it to the backup folder. False when it could not be written.
pub fn save(dir: &Path, l: &List) -> bool {
    let p = path_in(dir);
    let ok = crate::store::write_atomic(&p, &serde_json::to_string(&l.to_json()).unwrap_or_default());
    if ok { crate::store::mirror(&p); } else { crate::store::log("waypoints.json could not be written"); }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> List {
        let mut l = List::new();
        for (s, b, n, la, lo) in [("Luchtaine", "Luchtaine A 1 c", "Iridium, last mined 12:40", Some(4.7945), Some(23.9225)), ("Serra", "Serra 3 c", "Landing spot \"flat\"", Some(-40.691704), Some(82.196411)), ("Col 285", "B 4", "=SUM(A1)", None, None), ("Sol", "Earth", "-dash start", Some(0.0), Some(-0.5))] {
            let mut w = Wp::blank(0);
            (w.system, w.body, w.note, w.lat, w.lon) = (s.into(), b.into(), n.into(), la, lo);
            l.add(w);
        }
        l
    }

    #[test]
    fn json_round_trip_keeps_everything() {
        let l = sample();
        let back = List::from_json(&l.to_json());
        assert_eq!(l, back);
    }

    #[test]
    fn a_damaged_or_hand_edited_json_never_panics() {
        let weird = json!({"items": [1, "x", null, {"id": 5, "lat": 99.0, "lon": 5.0, "note": "kept"}, {"id": 5, "note": "same id"}, {"id": 0}, {"lat": "4"}, {"id": 2, "lat": 1.0}], "next_id": 1});
        let l = List::from_json(&weird);
        assert_eq!(l.items.len(), 5); // (the five objects)
        let ids: HashSet<u64> = l.items.iter().map(|w| w.id).collect();
        assert_eq!(ids.len(), 5, "ids stay unique");
        assert!(l.items.iter().all(|w| w.id > 0));
        assert!(l.items[0].pos().is_none(), "lat 99 is no position");
        assert_eq!((l.items[0].lat, l.items[0].lon), (None, Some(5.0)), "the number in range is kept, the other is not");
        assert!(l.items.iter().filter(|w| w.lat.is_some() != w.lon.is_some()).all(|w| w.pos().is_none()), "half a position is no position");
        assert!(l.next_id > l.items.iter().map(|w| w.id).max().unwrap());
        // (not an object at all, empty, wrong shapes)
        for v in [json!(null), json!([]), json!("x"), json!({"items": "no"}), json!({})] { assert!(List::from_json(&v).items.is_empty()); }
    }

    #[test]
    fn add_remove_and_ids_never_repeat() {
        let mut l = List::new();
        let a = l.add(Wp::blank(0));
        let b = l.add(Wp::blank(0));
        assert_ne!(a, b);
        assert!(l.remove(a));
        assert!(!l.remove(a));
        let c = l.add(Wp::blank(0));
        assert!(c > b, "an id of a removed place is not given again");
    }

    #[test]
    fn fields_are_checked() {
        let mut l = sample();
        let id = l.items[0].id;
        assert!(l.set_field(id, "lat", "-12,5").is_ok());
        assert_eq!(l.find(id).unwrap().lat, Some(-12.5));
        assert!(l.set_field(id, "lat", "91").is_err());
        assert!(l.set_field(id, "lon", "-181").is_err());
        assert!(l.set_field(id, "lon", "abc").is_err());
        assert_eq!(l.find(id).unwrap().lat, Some(-12.5), "a refused value changes nothing");
        assert!(l.set_field(id, "lat", "").is_ok());
        assert_eq!(l.find(id).unwrap().lat, None);
        assert!(l.set_field(id, "on", "false").is_ok() && !l.find(id).unwrap().on);
        assert!(l.set_field(9999, "note", "x").is_err());
        assert!(l.set_field(id, "colour", "x").is_err());
        l.set_field(id, "note", &"x".repeat(5000)).unwrap();
        assert_eq!(l.find(id).unwrap().note.chars().count(), 2000);
    }

    #[test]
    fn csv_export_quotes_and_guards_formulas() {
        let c = sample().csv();
        let lines: Vec<&str> = c.split("\r\n").collect();
        assert_eq!(lines[0], "System,Body,Notes,Latitude,Longitude");
        assert_eq!(lines[1], "Luchtaine,Luchtaine A 1 c,\"Iridium, last mined 12:40\",4.7945,23.9225");
        assert_eq!(lines[2], "Serra,Serra 3 c,\"Landing spot \"\"flat\"\"\",-40.691704,82.196411");
        assert_eq!(lines[3], "Col 285,B 4,'=SUM(A1),,", "a text that starts with = gets a quote mark, an empty position stays empty");
        assert_eq!(lines[4], "Sol,Earth,'-dash start,0,-0.5", "the note is guarded, the negative longitude is not");
    }

    #[test]
    fn csv_round_trip_gives_the_same_places() {
        let l = sample();
        let mut m = List::new();
        let r = m.import_csv(&l.csv());
        assert_eq!(r, Imported { added: 4, ..Imported::default() });
        for (a, b) in l.items.iter().zip(&m.items) {
            assert_eq!((&a.system, &a.body, &a.note, a.lat, a.lon), (&b.system, &b.body, &b.note, b.lat, b.lon));
        }
    }

    #[test]
    fn importing_the_same_file_twice_adds_nothing_the_second_time() {
        let mut l = List::new();
        let text = sample().csv();
        assert_eq!(l.import_csv(&text).added, 4);
        let r = l.import_csv(&text);
        assert_eq!((r.added, r.already), (0, 4));
        assert_eq!(l.items.len(), 4);
    }

    #[test]
    fn csv_from_a_spreadsheet_in_another_style() {
        // semicolons, decimal commas, a different header, a BOM, a row with a bad position, Windows line ends
        let text = "\u{feff}Star System;Planet;Description;Lat;Long\r\nLuchtaine;Luchtaine A 1 c;iridium;4,744758;23,822693\r\nX;Y;bad;abc;5\r\nZ;W;no position;;\r\n";
        let mut l = List::new();
        let r = l.import_csv(text);
        assert_eq!(r, Imported { added: 2, bad: 1, ..Imported::default() });
        assert_eq!(l.items[0].lat, Some(4.744758));
        assert_eq!(l.items[0].lon, Some(23.822693));
        assert_eq!(l.items[0].note, "iridium");
        assert!(l.items[1].pos().is_none());
    }

    #[test]
    fn csv_without_a_header_uses_the_five_columns_in_order() {
        let mut l = List::new();
        assert_eq!(l.import_csv("Sol,Earth,home,10,20\nSol,Mars,\"a,b\",-5.5,40").added, 2);
        assert_eq!((l.items[1].note.as_str(), l.items[1].lat), ("a,b", Some(-5.5)));
    }

    #[test]
    fn csv_quotes_and_line_breaks_inside_a_cell() {
        let rows = parse_csv("a,\"b\nc\",\"d\"\"e\"\n1,2,3");
        assert_eq!(rows, vec![vec!["a", "b\nc", "d\"e"], vec!["1", "2", "3"]]);
        assert!(parse_csv("").is_empty());
        assert_eq!(parse_csv("a,b"), vec![vec!["a", "b"]]);
        // (an unclosed quote runs to the end and does not panic)
        let _ = parse_csv("a,\"b\nc");
    }

    #[test]
    fn json_export_and_import() {
        let l = sample();
        let mut m = List::new();
        let r = m.import_any(&l.export_json());
        assert_eq!(r.added, 4);
        assert_eq!(m.items.iter().map(|w| w.note.clone()).collect::<Vec<_>>(), l.items.iter().map(|w| w.note.clone()).collect::<Vec<_>>());
        // a file that is neither: read as CSV, finds nothing useful but does not crash
        let mut z = List::new();
        let _ = z.import_any("{not json");
        let _ = z.import_any("");
        assert!(z.import_json("not json").is_none());
    }

    /// A file as GRAVITAS 0.9.88 wrote it (its own bytes: this text must never be changed).
    const OLD_FILE: &str = r#"{"v":1,"next_id":4,"items":[{"id":1,"on":true,"system":"Luchtaine","body":"Luchtaine A 1 c","note":"Iridium, last mined 12:40","lat":4.7945,"lon":23.9225,"added":1766200000,"addr":123456789,"bid":17},{"id":3,"on":false,"system":"","body":"","note":"","lat":null,"lon":null,"added":0,"addr":0,"bid":-1}]}"#;

    /// Every field a place can hold, in one list.
    fn full_list() -> List {
        use super::super::{place::Density, shape::{By, Shape}};
        let mut l = sample();
        let r = 1_036_862.4375;
        l.items[0].x = Extra { ring_m: Some(5_000.0), area_km2: Some(3.5), rigs: Some(4), mined: "Iridium, Osmium".into(), density: Some(Density::High), location_no: Some(17), shape: Shape::make(By::Driven, &[(4.79, 23.92), (4.8, 23.92), (4.8, 23.93), (4.79, 23.935)], Some(r)), spots: None, scans: None, mined_t: None, mined_at: None, body_r_m: Some(r) };
        l.items[1].x = Extra { ring_m: Some(1_000.0), ..Extra::default() };
        l.items[3].x = Extra { mined: "=1+1, \"x\"; y".into(), shape: Shape::make(By::Clicked, &[(-0.1, -0.5), (-0.1, -0.4), (0.0, -0.4)], None), ..Extra::default() };
        l
    }

    #[test]
    fn an_old_file_opens_and_is_written_again_byte_for_byte() {
        let l = List::from_json(&serde_json::from_str(OLD_FILE).unwrap());
        assert_eq!(l.items.len(), 2);
        assert!(l.items.iter().all(|w| w.x == Extra::default()));
        // (the order of the keys is serde_json's: compared as values, and as the text this program writes for a list without the new fields)
        assert_eq!(serde_json::to_string(&l.to_json()).unwrap(), serde_json::to_string(&serde_json::from_str::<Value>(OLD_FILE).unwrap()).unwrap());
    }

    #[test]
    fn a_new_file_has_every_old_key_with_the_old_meaning_so_an_older_gravitas_opens_it() {
        // (0.9.88 reads id, on, system, body, note, lat, lon, added, addr, bid and does not look at anything else; tried with its own source too)
        let l = full_list();
        let v = l.to_json();
        let was: Value = serde_json::from_str(OLD_FILE).unwrap();
        assert_eq!((v["v"].clone(), v["next_id"].as_u64()), (json!(1), Some(5)));
        for (it, w) in v["items"].as_array().unwrap().iter().zip(&l.items) {
            for (k, old) in was["items"][0].as_object().unwrap() { assert_eq!(std::mem::discriminant(old), std::mem::discriminant(if it[k].is_null() { old } else { &it[k] }), "{k} has the old kind of value"); assert!(it.get(k).is_some(), "{k}"); }
            assert_eq!((it["system"].as_str(), it["lat"].as_f64(), it["note"].as_str()), (Some(w.system.as_str()), w.lat, Some(w.note.as_str())));
        }
        assert_eq!(v["items"][2].as_object().unwrap().len(), 10, "a place without the new fields has only the old keys");
        assert_eq!(List::from_json(&v), l, "and we read all of it back");
        // through the text of a file
        assert_eq!(List::from_json(&serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap()), l);
    }

    #[test]
    fn export_and_import_carry_everything_in_both_kinds_of_file() {
        let l = full_list();
        for text in [l.export_json(), l.csv()] {
            let mut m = List::new();
            assert_eq!(m.import_any(&text), Imported { added: 4, ..Imported::default() });
            for (a, b) in l.items.iter().zip(&m.items) { assert_eq!((&a.system, &a.body, &a.note, a.lat, a.lon, &a.x), (&b.system, &b.body, &b.note, b.lat, b.lon, &b.x)); }
            assert_eq!(m.import_any(&text), Imported { already: 4, ..Imported::default() }, "twice adds nothing and changes nothing");
        }
        // the five old columns are where they were, so an older GRAVITAS (it finds its columns by their names) reads the file
        let c = l.csv();
        assert!(c.starts_with("System,Body,Notes,Latitude,Longitude,Ring km,Area km2,Rigs,Mined,Density,Location No,Body Radius m,Shape\r\nLuchtaine,Luchtaine A 1 c,\"Iridium, last mined 12:40\",4.7945,23.9225,5,3.5,4,"), "{c}");
        assert!(c.contains(",\"'=1+1, \"\"x\"\"; y\","), "a formula in the new text is guarded too: {c}");
        for h in CSV_HEADS { assert!(!["system", "star system", "body", "planet", "moon", "notes", "note", "description", "name", "latitude", "lat", "longitude", "lon", "long", "lng"].contains(&h.to_lowercase().as_str())); }
    }

    #[test]
    fn a_list_an_older_gravitas_had_saved_gets_its_rings_back_from_an_export() {
        let l = full_list();
        let file = l.export_json();
        // (what 0.9.88 leaves of it: the ten old keys)
        let mut old = full_list();
        for w in old.items.iter_mut() { w.x = Extra::default(); }
        old.items[1].x.ring_m = Some(2_000.0); // ... and one ring set again since
        let r = old.import_any(&file);
        assert_eq!((r.added, r.already, r.filled), (0, 4, 2));
        assert_eq!(old.items[0].x, l.items[0].x);
        assert_eq!(old.items[1].x.ring_m, Some(2_000.0), "what is there is not changed");
        assert_eq!(old.items.len(), 4);
    }

    #[test]
    fn damaged_new_fields_cost_only_themselves() {
        let v = json!({"items": [{"id": 9, "body": "X 1", "lat": 1.0, "lon": 2.0, "note": "kept", "ring_m": "wide", "rigs": -3, "shape": {"by": "driven", "pts": "none"}, "mined": 5, "density": [], "location_no": 1e99, "body_r_m": "NaN", "area_km2": null}]});
        let l = List::from_json(&v);
        assert_eq!((l.items[0].note.as_str(), l.items[0].pos(), &l.items[0].x), ("kept", Some((1.0, 2.0)), &Extra::default()));
        let mut m = List::new();
        let r = m.import_csv("Body,Latitude,Longitude,Ring km,Shape,Rigs\r\nX 1,1,2,far,driven 1 2; 3,many\r\nX 2,1,2,2.3,,2\r\n");
        assert_eq!((r.added, m.items[0].x.clone(), m.items[1].x.ring_m, m.items[1].x.rigs), (2, Extra::default(), Some(2_300.0), Some(2)));
    }

    #[test]
    fn a_changed_body_name_forgets_the_old_body_s_size() {
        let mut l = full_list();
        let id = l.items[0].id;
        l.set_field(id, "body", " luchtaine a 1 C ").unwrap();
        assert!(l.items[0].x.body_r_m.is_some(), "the same body in other letters");
        l.set_field(id, "body", "Luchtaine A 2").unwrap();
        assert_eq!((l.items[0].x.body_r_m, l.items[0].x.shape.as_ref().map(|s| s.km2)), (None, Some(None)));
        l.set_field(id, "ring_m", "10000").unwrap();
        assert_eq!(l.items[0].x.ring_m, Some(10_000.0));
        assert!(l.set_field(id, "ring_m", "1").is_err() && l.set_field(id, "size", "1").is_err());
    }

    #[test]
    fn a_big_list_stays_fast_and_whole_through_the_file() {
        let dir = std::env::temp_dir().join(format!("gravitas-wp-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut l = List::new();
        for i in 0..20_000u64 {
            let mut w = Wp::blank(0);
            (w.system, w.body, w.note) = (format!("Sys {}", i % 97), format!("Sys {} A {}", i % 97, i % 9), format!("note {i}"));
            (w.lat, w.lon) = (Some((i % 180) as f64 - 90.0), Some((i % 360) as f64 - 180.0));
            l.add(w);
        }
        let t = std::time::Instant::now();
        assert!(save(&dir, &l));
        let back = List::from_json(&serde_json::from_str(&std::fs::read_to_string(path_in(&dir)).unwrap()).unwrap());
        let ms = t.elapsed().as_millis();
        assert_eq!(back.items.len(), 20_000);
        assert_eq!(back, l);
        eprintln!("20,000 places saved and read back in {ms} ms");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
