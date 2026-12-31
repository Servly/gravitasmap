//! Journal library, part 9: the STATISTICS. The game writes every figure it counts for a commander in one line, `Statistics`, each time he enters the game.
//! Asked for is the newest of these lines: the directory knows which Journals have one, so only the newest of them is read, once, and one that has grown from the
//! last line of that kind on. The line goes to the window as the game wrote it (groups and fields in the game's order): a figure the game adds one day is there by
//! itself. Nothing runs by itself, nothing is written, the game's files are only read.
use super::dir::Lib;
use super::fig_money::realm_of;
use super::lines::{for_each_line_from, kind_of, str_after, ts_secs};
use super::{lock, starts_a_line, Shared};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const KIND: &str = "Statistics";

/// Whose line it is: id (the name, in the Journals of before the game wrote ids), name, galaxy (fig_money.rs `realm_of`).
#[derive(Clone, PartialEq, Default, Debug)]
struct Who { id: String, name: String, realm: u8 }

/// The newest whole `Statistics` line of a commander in a Journal. `at`: where it begins, `n`: its number.
#[derive(Clone, PartialEq, Debug)]
struct Line { at: u64, n: u32, t: i64, who: Who, text: String }

/// What is known of a Journal: how many such lines and starts (`LoadGame`) the directory counted when it was read, its size then, the newest whole line of every commander in it, who
/// entered the game last and when, and where the next reading goes on (`from`: the last line of one of these kinds, `n` its number, `realm` and `who` before it).
#[derive(Clone, Default, Debug)]
struct Seen { count: u32, size: u64, half: bool, lines: Vec<Line>, login: Option<(i64, Who)>, from: u64, n: u32, who: Who }

impl Seen {
    /// Reads the Journal, from its last known line on when it only grew. None: it could not be read.
    fn read(&self, path: &Path, count: u32) -> Option<Seen> {
        let size = std::fs::metadata(path).ok()?.len();
        let mut s = if self.size > 0 && size >= self.size && starts_a_line(path, self.from) { self.clone() } else { Seen::default() };
        (s.count, s.size, s.half) = (count, size, false);
        let mut n = s.n;
        for_each_line_from(path, s.from, |off, line| {
            let kind = kind_of(line);
            if matches!(kind, Some(b"Statistics" | b"LoadGame" | b"Commander" | b"Fileheader")) {
                let t = str_after(line, b"\"timestamp\":\"").and_then(|t| ts_secs(t.as_bytes()));
                // (the last line may be half written: the one before it stays, and it is read again when the Journal has grown)
                match (serde_json::from_slice::<Value>(line), t) {
                    (Ok(v), Some(t)) => {
                        s.half = false;
                        let f = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                        match kind {
                            Some(b"Fileheader") => s.who.realm = realm_of(&v, t),
                            Some(b"Statistics") => {
                                s.lines.retain(|l| l.who != s.who);
                                s.lines.push(Line { at: off, n, t, who: s.who.clone(), text: String::from_utf8_lossy(line).trim_end().to_string() });
                            }
                            k => {
                                let name = f(if k == Some(b"LoadGame") { "Commander" } else { "Name" });
                                if !name.is_empty() { s.who.id = if f("FID").is_empty() { name.clone() } else { f("FID") }; s.who.name = name; }
                                if k == Some(b"LoadGame") { s.login = Some((t, s.who.clone())); }
                            }
                        }
                        (s.from, s.n) = (off, n);
                    }
                    _ => s.half = true,
                }
            }
            n += 1;
            true
        }).ok()?;
        Some(s)
    }
}

#[derive(Default)]
pub struct Stats { stamp: u64, seen: HashMap<String, Seen>, now: Option<(String, Line)>, asked: Option<Who> }
static NEXT: AtomicU64 = AtomicU64::new(1);
/// so long one answer may read (a commander who has not played for years stands far back): the rest is in the next ones
const READ_FOR: Duration = Duration::from_millis(150);

impl Stats { pub fn clear(&mut self) { *self = Stats::default(); } }

/// The Journals with a start of the game or such a line, newest first: name, how many of both, how many such lines, size, last time.
fn with_line(lib: &Lib) -> Vec<(String, u32, u32, u64, i64)> {
    let k: Vec<u16> = [KIND, "LoadGame"].iter().map(|k| lib.kinds.get(k).and_then(|k| u16::try_from(k).ok()).unwrap_or(u16::MAX)).collect();
    lib.files.iter().rev().map(|f| (f, f.count_of(k[0]), f.count_of(k[1]))).filter(|(_, a, b)| a + b > 0).map(|(f, a, b)| (f.name.clone(), a + b, a, f.size, f.t1)).collect()
}

/// Is it this commander's? A line of before the ids has only the name.
fn is(l: &Who, w: &Who) -> bool { l.realm == w.realm && (l.id == w.id || l.name == w.name && (l.id == l.name || w.id == w.name)) }

impl Shared {
    /// The window's question while the figures are shown. `stamp` = the answer it has: the line is only sent when it is another one. `who`: [id, galaxy, name] of the commander, null: who
    /// entered the game last (the same one the Credits begin with).
    pub fn stats_look(self: &Arc<Self>, a: &Value) -> Value {
        if !self.enabled.load(Ordering::SeqCst) { return json!({ "ok": false, "enabled": false }); }
        self.keep_up(true, false);
        let (all, many) = { let lib = lock(&self.lib); (with_line(&lib), lib.files.iter().map(|f| lib.cmdrs.name(f.cmdr)).filter(|n| !n.is_empty()).collect::<std::collections::HashSet<_>>().len() > 1) };
        let mut g = lock(&self.stats);
        let asked = a.get("who").and_then(Value::as_array).and_then(|w| Some(Who { id: w.first()?.as_str()?.into(), realm: w.get(1)?.as_u64()? as u8, name: w.get(2)?.as_str()?.into() }));
        let (began, more) = (Instant::now(), std::cell::Cell::new(false));
        let see = |g: &mut Stats, name: &str, count: u32, size: u64| -> Option<Seen> {
            let had = g.seen.get(name).cloned().unwrap_or_default();
            if had.count == count && !(had.half && had.size != size) { return Some(had); }
            if more.get() || began.elapsed() > READ_FOR { more.set(true); return None; }
            let s = had.read(&self.path_of_name(name), count)?;
            g.seen.insert(name.to_string(), s.clone());
            Some(s)
        };
        // who entered the game last (two games at once: the Journal begun last need not have the newest start)
        let mut who = asked.clone();
        if who.is_none() {
            let mut last: Option<(i64, Who)> = None;
            for (name, count, _, size, t1) in &all {
                if last.as_ref().is_some_and(|l| *t1 <= l.0) { break; }
                if let Some(l) = see(&mut g, name, *count, *size).and_then(|s| s.login) { if last.as_ref().is_none_or(|b| l.0 > b.0) { last = Some(l); } }
            }
            who = last.map(|l| l.1);
        }
        let mut best: Option<(String, Line)> = None;
        for (name, count, lines, size, t1) in &all {
            if best.as_ref().is_some_and(|b| *t1 <= b.1.t) { break; }
            if more.get() { break; }
            if *lines == 0 { continue; }
            for l in see(&mut g, name, *count, *size).map(|s| s.lines).unwrap_or_default() {
                if who.as_ref().is_none_or(|w| is(&l.who, w)) && best.as_ref().is_none_or(|b| l.t > b.1.t) { best = Some((name.clone(), l)); }
            }
        }
        // (not all is read yet: what was shown for the same question stays)
        if more.get() { best = g.now.clone().filter(|_| g.asked == asked); }
        if best != g.now || g.asked != asked || g.stamp == 0 { g.now = best; g.asked = asked; g.stamp = NEXT.fetch_add(1, Ordering::SeqCst); }
        let p = lock(&self.prog);
        let mut v = json!({ "ok": true, "enabled": true, "stamp": g.stamp, "many": many, "scanning": more.get() || self.scanning.load(Ordering::SeqCst), "done": p.done, "todo": p.total, "days": self.days.load(Ordering::SeqCst) });
        if a.get("stamp").and_then(Value::as_u64) == Some(g.stamp) { return v; }
        v["line"] = match &g.now { Some((f, l)) => json!({ "file": f, "n": l.n, "t": l.t, "cmdr": l.who.name, "realm": l.who.realm, "text": l.text }), None => Value::Null };
        v
    }
}

pub fn look(a: &Value) -> Value { super::shared().stats_look(a) }
