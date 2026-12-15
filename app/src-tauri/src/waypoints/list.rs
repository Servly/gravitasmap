//! WAYPOINTS: the list of places (no limit), its file, and import and export (JSON whole, CSV the simple way).
//! The file is GRAVITAS's own, in its data folder: waypoints.json, written whole in one step (store::write_atomic), a second copy in the backup
//! folder (store::mirror), a damaged file set aside and the copy used (store::load_json). The game's files are never touched.
use super::geo;
use serde_json::{json, Value};
use std::collections::HashSet;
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
}

impl Wp {
    pub fn blank(id: u64) -> Wp { Wp { id, on: true, system: String::new(), body: String::new(), note: String::new(), lat: None, lon: None, added: 0, addr: 0, body_id: -1 } }
    pub fn pos(&self) -> Option<(f64, f64)> { match (self.lat, self.lon) { (Some(a), Some(o)) if geo::valid(a, o) => Some((a, o)), _ => None } }
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "on": self.on, "system": self.system, "body": self.body, "note": self.note, "lat": self.lat, "lon": self.lon, "added": self.added, "addr": self.addr, "bid": self.body_id})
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
pub struct Imported { pub added: usize, pub already: usize, pub bad: usize }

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
    pub fn set_field(&mut self, id: u64, field: &str, value: &str) -> Result<(), String> {
        let w = self.find_mut(id).ok_or("no such place")?;
        let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        match field {
            "system" => w.system = cut(value.trim(), 120),
            "body" => w.body = cut(value.trim(), 120),
            "note" => w.note = cut(value, 2000),
            "on" => w.on = matches!(value, "true" | "1" | "on"),
            "lat" | "lon" => {
                let v = if value.trim().is_empty() { None } else { Some(geo::num(value).ok_or("not a number")?) };
                if let Some(x) = v { let lim = if field == "lat" { 90.0 } else { 180.0 }; if x.abs() > lim { return Err(format!("beyond {lim}")); } }
                if field == "lat" { w.lat = v } else { w.lon = v }
                // (one without the other is no place: the pair is kept as typed so a half-filled row is not lost, pos() says no)
            }
            _ => return Err("no such field".into()),
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------- CSV

    /// System, Body, Notes, Latitude, Longitude (one row each, a header first). A text that starts with = + - @ gets a quote mark in front so a
    /// spreadsheet does not read it as a formula; numbers are written plain (a negative latitude starts with a minus and is a number).
    pub fn csv(&self) -> String {
        let mut out = String::from("System,Body,Notes,Latitude,Longitude\r\n");
        for w in &self.items {
            let f = |s: &str| csv_field(s, true);
            let n = |v: Option<f64>| v.map(|x| format!("{x}")).unwrap_or_default();
            out.push_str(&format!("{},{},{},{},{}\r\n", f(&w.system), f(&w.body), f(&w.note), n(w.lat), n(w.lon)));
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

    fn merge(&mut self, news: Vec<Wp>, r: &mut Imported) {
        let mut keys: HashSet<_> = self.items.iter().map(key_of).collect();
        for mut w in news {
            if !keys.insert(key_of(&w)) { r.already += 1; continue; }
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
        assert_eq!(r, Imported { added: 4, already: 0, bad: 0 });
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
        assert_eq!(r, Imported { added: 2, already: 0, bad: 1 });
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
