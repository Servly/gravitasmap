//! The Logbook (0.9.81): the latest lines of the game's Journal, kept in this app's memory only, for a quick look.
//! Only the main Journal reader feeds it (main.rs sets `Tail.book`). It is never written to a file and never sent anywhere:
//! when the app closes, it is gone. The window asks for the lines after the last number it has (`logbook_get`).
//! Separate from Visits (visits.rs), which keeps a travel archive on disk.
//! The player can turn it off on its page (`logbook_set`, kept in settings.json as logbook_on): off, no new line is kept, the ones
//! already kept stay until the app closes.
//! Rows (0.9.81): the same event in a row shares one row (a run). The run keeps its newest RUN_KEEP lines, the older ones are only
//! counted. Every line still has its own number `n`, with its run `r` (the number of the run's first line) and its place in the run
//! `c`: the window asks for the lines after the last number it has and adds them to its top row when `r` is the same, so a long run is
//! never sent twice.
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// rows kept (the oldest row goes when a new one comes)
pub const CAP: usize = 300;
/// lines kept in all rows together (the oldest rows go first)
pub const LINES: usize = 600;
/// lines kept in one row: older lines of the same run are only counted
pub const RUN_KEEP: usize = 50;

/// events not kept: the game writes Music all the time, and it would push the real lines out
pub const SKIP: &[&str] = &["Music"];

struct Entry {
    n: u64,
    live: bool,
    /// the run: the number of its first line
    r: u64,
    /// the place in the run (1 for the first line)
    c: u64,
    data: Value,
}

/// The list itself (a plain struct, so the tests do not share the app's one).
pub struct Book {
    q: VecDeque<Entry>,
    seq: u64,
    /// rows (runs) in `q`
    rows: usize,
    /// the newest number of a line that left with its whole row (a window that has not seen it must start again)
    gone: u64,
    /// the next line starts a new row (the switch was used)
    cut: bool,
    /// lines kept of the newest row (so a long run never counts them again)
    tail: usize,
}

impl Book {
    pub const fn new() -> Self {
        Book { q: VecDeque::new(), seq: 0, rows: 0, gone: 0, cut: false, tail: 0 }
    }

    /// The next line starts a new row, even when it is the same event.
    pub fn cut(&mut self) {
        self.cut = true;
    }

    /// One Journal line. `live`: written while the app was running (false: read from the file as the app started).
    pub fn push(&mut self, v: &Value, live: bool) {
        let ev = v.get("event").and_then(Value::as_str).unwrap_or("");
        if ev.is_empty() || SKIP.contains(&ev) {
            return;
        }
        self.seq += 1;
        let same = !self.cut && self.q.back().map_or(false, |b| b.live == live && b.data.get("event").and_then(Value::as_str) == Some(ev));
        self.cut = false;
        let (r, c) = match self.q.back() {
            Some(b) if same => (b.r, b.c + 1),
            _ => {
                self.rows += 1;
                (self.seq, 1)
            }
        };
        self.q.push_back(Entry { n: self.seq, live, r, c, data: v.clone() });
        self.tail = if same { self.tail + 1 } else { 1 };
        if self.tail > RUN_KEEP {
            // the run keeps its newest RUN_KEEP lines: the oldest kept one goes (it is still counted in `c`)
            let at = self.q.len() - self.tail;
            self.q.remove(at);
            self.tail -= 1;
        }
        while (self.rows > CAP || self.q.len() > LINES) && self.rows > 1 {
            let r = match self.q.front() { Some(e) => e.r, None => break };
            while self.q.front().map_or(false, |e| e.r == r) {
                if let Some(e) = self.q.pop_front() {
                    self.gone = self.gone.max(e.n);
                }
            }
            self.rows -= 1;
        }
    }

    /// The lines after number `after`, oldest first. `reset`: the window must throw away what it has and take this list
    /// (a whole row it had not seen all of has gone, or its number is newer than any: the app started again).
    /// `oldest`: the run of the oldest row kept (the window drops its rows older than that). `keep`: lines kept in one row.
    pub fn since(&self, after: u64) -> Value {
        let reset = after > self.seq || (after > 0 && self.gone > after);
        let oldest = self.q.front().map(|e| e.r).unwrap_or(self.seq + 1);
        let list: Vec<Value> = self
            .q
            .iter()
            .filter(|e| reset || e.n > after)
            .map(|e| json!({ "n": e.n, "live": e.live, "r": e.r, "c": e.c, "d": e.data }))
            .collect();
        json!({ "last": self.seq, "reset": reset, "cap": CAP, "keep": RUN_KEEP, "oldest": oldest, "entries": list })
    }
}

static BOOK: Mutex<Book> = Mutex::new(Book::new());
/// the player's switch (on until they turn it off)
static ON: AtomicBool = AtomicBool::new(true);

/// The saved switch, read once as the app starts (main.rs, BEFORE the Journal reader's first read).
pub fn load() {
    ON.store(crate::store::read().get("logbook_on").and_then(Value::as_bool).unwrap_or(true), Ordering::Relaxed);
}

/// The switch on the Logbook page: kept for the next start too.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
    BOOK.lock().unwrap_or_else(|e| e.into_inner()).cut(); // the lines before and after the switch never share a row
    crate::store::set(&[("logbook_on", json!(on))]);
}

pub fn push(v: &Value, live: bool) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let mut b = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    b.push(v, live);
}

pub fn since(after: u64) -> Value {
    let b = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = b.since(after);
    r["on"] = json!(ON.load(Ordering::Relaxed));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(ev: &str, i: u64) -> Value {
        json!({ "timestamp": "2026-12-08T10:00:00Z", "event": ev, "i": i })
    }

    fn ns(v: &Value) -> Vec<u64> {
        v["entries"].as_array().unwrap().iter().map(|e| e["n"].as_u64().unwrap()).collect()
    }
    fn col(v: &Value, k: &str) -> Vec<u64> {
        v["entries"].as_array().unwrap().iter().map(|e| e[k].as_u64().unwrap()).collect()
    }
    /// two events taking turns: every line is its own row
    fn two(i: u64) -> &'static str {
        if i % 2 == 0 { "Scan" } else { "FSDJump" }
    }

    #[test]
    fn keeps_the_latest_lines_and_numbers_them() {
        let mut b = Book::new();
        for i in 0..(CAP as u64 + 50) {
            b.push(&line(two(i), i), i > 10);
        }
        let all = b.since(0);
        assert_eq!(all["last"], CAP as u64 + 50);
        let n = ns(&all);
        assert_eq!(n.len(), CAP);
        assert_eq!(*n.first().unwrap(), 51);
        assert_eq!(*n.last().unwrap(), CAP as u64 + 50);
        // the full line is kept, with whether it came live
        let e = &all["entries"][0];
        assert_eq!(e["d"]["event"], "Scan");
        assert_eq!(e["d"]["i"], 50);
        assert_eq!(e["live"], true);
        // every line its own row
        assert_eq!(col(&all, "r"), n);
        assert!(col(&all, "c").iter().all(|c| *c == 1));
    }

    #[test]
    fn only_newer_lines_after_a_number() {
        let mut b = Book::new();
        for i in 0..5 {
            b.push(&line("FSDJump", i), true);
        }
        let r = b.since(3);
        assert_eq!(r["reset"], false);
        assert_eq!(ns(&r), vec![4, 5]);
        // the same event in a row: one run (number 1), lines 4 and 5 of it
        assert_eq!(col(&r, "r"), vec![1, 1]);
        assert_eq!(col(&r, "c"), vec![4, 5]);
        let none = b.since(5);
        assert_eq!(none["reset"], false);
        assert!(ns(&none).is_empty());
    }

    #[test]
    fn a_number_out_of_range_sends_everything_again() {
        let mut b = Book::new();
        for i in 0..(CAP as u64 + 10) {
            b.push(&line(two(i), i), true);
        }
        // older than the oldest kept line
        let r = b.since(2);
        assert_eq!(r["reset"], true);
        assert_eq!(ns(&r).len(), CAP);
        // newer than any (the app started again while the window kept its number)
        let r = b.since(CAP as u64 + 500);
        assert_eq!(r["reset"], true);
        assert_eq!(ns(&r).len(), CAP);
        // the first ask of a window is never a reset
        assert_eq!(b.since(0)["reset"], false);
    }

    #[test]
    fn music_and_nameless_lines_are_not_kept() {
        let mut b = Book::new();
        b.push(&line("Music", 1), true);
        b.push(&json!({ "timestamp": "2026-12-08T10:00:00Z" }), true);
        b.push(&json!({ "event": "" }), true);
        b.push(&line("Touchdown", 2), true);
        let r = b.since(0);
        assert_eq!(r["last"], 1);
        assert_eq!(r["entries"][0]["d"]["event"], "Touchdown");
    }

    #[test]
    fn the_same_event_in_a_row_shares_one_row_and_keeps_its_newest_lines() {
        let mut b = Book::new();
        for i in 0..120 {
            b.push(&line("FSSSignalDiscovered", i), true);
        }
        let all = b.since(0);
        assert_eq!(all["last"], 120);
        assert_eq!(all["keep"], RUN_KEEP as u64);
        assert_eq!(ns(&all).len(), RUN_KEEP);
        assert!(col(&all, "r").iter().all(|r| *r == 1));
        assert_eq!(*col(&all, "c").first().unwrap(), 120 - RUN_KEEP as u64 + 1);
        assert_eq!(*col(&all, "c").last().unwrap(), 120);
        assert_eq!(all["oldest"], 1);
        // another event: a new row
        b.push(&line("Scan", 0), true);
        let r = b.since(120);
        assert_eq!(col(&r, "r"), vec![121]);
        assert_eq!(col(&r, "c"), vec![1]);
    }

    #[test]
    fn a_run_that_grows_past_its_limit_between_two_asks_is_no_reset() {
        let mut b = Book::new();
        for i in 0..10 {
            b.push(&line("FSSSignalDiscovered", i), true);
        }
        assert_eq!(b.since(0)["last"], 10);
        for i in 10..90 {
            b.push(&line("FSSSignalDiscovered", i), true);
        }
        let r = b.since(10);
        assert_eq!(r["reset"], false);
        assert_eq!(ns(&r), (41..=90).collect::<Vec<u64>>());
        assert_eq!(*col(&r, "c").last().unwrap(), 90);
    }

    #[test]
    fn a_whole_row_not_yet_seen_going_away_is_a_reset() {
        let mut b = Book::new();
        for i in 0..5 {
            b.push(&line(two(i), i), true);
        }
        // the window has lines 1 to 5
        for i in 5..(CAP as u64 + 5) {
            b.push(&line(two(i), i), true);
        }
        // rows 1 to 5 went: all seen, no reset
        let r = b.since(5);
        assert_eq!(r["reset"], false);
        assert_eq!(r["oldest"], 6);
        b.push(&line(two(CAP as u64 + 5), 0), true);
        // row 6 went, never seen: start again
        let r = b.since(5);
        assert_eq!(r["reset"], true);
        assert_eq!(ns(&r).len(), CAP);
    }

    #[test]
    fn the_line_budget_drops_the_oldest_rows() {
        let mut b = Book::new();
        // 13 runs of 50 lines: 650 lines, more than LINES
        for k in 0..13u64 {
            for i in 0..RUN_KEEP as u64 {
                b.push(&line(two(k), i), true);
            }
        }
        let all = b.since(0);
        let n = ns(&all);
        assert!(n.len() <= LINES);
        assert_eq!(n.len(), 12 * RUN_KEEP);
        assert_eq!(all["oldest"], RUN_KEEP as u64 + 1);
    }

    #[test]
    fn the_past_and_the_switch_start_a_new_row() {
        let mut b = Book::new();
        for i in 0..3 {
            b.push(&line("FSSSignalDiscovered", i), false);
        }
        for i in 3..5 {
            b.push(&line("FSSSignalDiscovered", i), true);
        }
        b.cut();
        for i in 5..7 {
            b.push(&line("FSSSignalDiscovered", i), true);
        }
        let all = b.since(0);
        assert_eq!(col(&all, "r"), vec![1, 1, 1, 4, 4, 6, 6]);
        assert_eq!(col(&all, "c"), vec![1, 2, 3, 1, 2, 1, 2]);
    }

    /// Run by hand: how much the Logbook adds to the first read as the app starts, on the biggest real Journal (a copy, in a temp folder).
    /// cargo test logbook_start_cost -- --ignored --nocapture
    #[test]
    #[ignore]
    fn logbook_start_cost() {
        let home = std::env::var("USERPROFILE").unwrap();
        let src = std::path::Path::new(&home).join("Saved Games/Frontier Developments/Elite Dangerous");
        let big = std::fs::read_dir(&src).unwrap().flatten().map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.starts_with("Journal.") && n.ends_with(".log")))
            .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).unwrap();
        let dir = std::env::temp_dir().join(format!("gravitas_logbook_cost_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&big, dir.join(big.file_name().unwrap())).unwrap();
        let mb = std::fs::metadata(&big).unwrap().len() as f64 / 1e6;
        for book in [false, true, false, true] {
            let mut t = crate::journal::Tail::with_folder(dir.clone());
            t.book = book;
            let at = std::time::Instant::now();
            t.poll();
            println!("{mb:.1} MB, Logbook {}: {:?}", if book { "on " } else { "off" }, at.elapsed());
        }
        println!("kept: {}", since(0)["entries"].as_array().unwrap().len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Run by hand: what the rows cost and cover, on the newest 40 real Journals read as one long session (read only, nothing written).
    /// Compared with the old list (the latest 300 lines). cargo test logbook_budget -- --ignored --nocapture
    #[test]
    #[ignore]
    fn logbook_budget() {
        let home = std::env::var("USERPROFILE").unwrap();
        let src = std::path::Path::new(&home).join("Saved Games/Frontier Developments/Elite Dangerous");
        let mut files: Vec<_> = std::fs::read_dir(&src).unwrap().flatten().map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.starts_with("Journal.") && n.ends_with(".log"))).collect();
        files.sort();
        let files = &files[files.len().saturating_sub(40)..];
        let mut b = Book::new();
        let mut old: VecDeque<usize> = VecDeque::new();
        let (mut old_bytes, mut peak_new, mut peak_old, mut lines, mut at_ms) = (0usize, 0usize, 0usize, 0u64, 0f64);
        let (mut cover_new, mut cover_old): (Vec<u64>, Vec<u64>) = (vec![], vec![]);
        for f in files {
            for l in std::fs::read_to_string(f).unwrap_or_default().lines() {
                let v: Value = match serde_json::from_str(l) { Ok(v) => v, Err(_) => continue };
                if v.get("event").and_then(Value::as_str).map_or(true, |e| e.is_empty() || SKIP.contains(&e)) { continue; }
                lines += 1;
                let t = std::time::Instant::now();
                b.push(&v, true);
                at_ms += t.elapsed().as_secs_f64() * 1000.0;
                old.push_back(l.len()); old_bytes += l.len();
                while old.len() > 300 { old_bytes -= old.pop_front().unwrap(); }
                if lines % 50 == 0 {
                    let kept: usize = b.q.iter().map(|e| e.data.to_string().len()).sum();
                    peak_new = peak_new.max(kept); peak_old = peak_old.max(old_bytes);
                    cover_new.push(b.seq - b.q.front().map(|e| e.r).unwrap_or(b.seq) + 1); cover_old.push(old.len() as u64);
                }
            }
        }
        cover_new.sort(); cover_old.sort();
        let med = |v: &Vec<u64>| v[v.len() / 2];
        println!("{lines} lines from {} Journals, push total {at_ms:.1} ms ({:.2} us a line)", files.len(), at_ms * 1000.0 / lines as f64);
        println!("old (300 lines): peak {:.0} KB JSON, covers {} lines", peak_old as f64 / 1024.0, med(&cover_old));
        println!("rows ({CAP} rows, {LINES} lines, {RUN_KEEP} a row): peak {:.0} KB JSON, covers median {} lines, min {}, max {}; now {} rows, {} lines",
            peak_new as f64 / 1024.0, med(&cover_new), cover_new[0], cover_new[cover_new.len() - 1], b.rows, b.q.len());
    }

    /// Every event the app knows (drift.rs's list) has an icon in the window's Logbook: its own, or its family's.
    #[test]
    fn every_known_event_has_an_icon() {
        let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../src/logbook.js")).unwrap();
        let a = js.find("/*EVENTS*/").expect("logbook.js has no /*EVENTS*/ mark");
        let z = js[a..].find("/*END*/").expect("logbook.js has no /*END*/ mark") + a;
        let part = &js[a..z];
        let mut missing: Vec<&str> = crate::drift::known_events().iter().copied().filter(|e| !part.contains(&format!("\"{e}\""))).collect();
        missing.sort();
        assert!(missing.is_empty(), "events without an icon in app/src/logbook.js: {missing:?}");
        for e in SKIP {
            assert!(part.contains(&format!("\"{e}\"")), "{e} is skipped but still needs an icon");
        }
    }
}
