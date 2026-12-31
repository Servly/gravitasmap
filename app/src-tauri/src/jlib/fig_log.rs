//! Journal library, part 9: the FIGURES OF THE LOG. Fights, missions, flights and achievements of every Journal, one row for each thing that happened, for the four
//! blocks of the Detailed Logbook page (jl-combat.js, jl-missions.js, jl-flight.js, jl-achieve.js).
//! All four come from one reading: each Journal once, newest first, on low-priority threads, the newest from where it had ended (fig_log_read.rs). Kept are small rows of
//! numbers and names, never a text of the game. What stands in more than one Journal (missions, engineers) is put together when it changed (fig_log_fold.rs).
//! The page keeps the rows by Journal and asks for what is newer than what it has. Nothing runs by itself, nothing is written, the game's files are only read.
#[path = "fig_log_fold.rs"]
mod fold;
#[path = "fig_log_read.rs"]
mod read;
#[path = "fig_log_row.rs"]
mod row;
#[cfg(test)]
#[path = "tests_fig_log.rs"]
mod tests;

use super::dir::Lib;
use super::{lock, Shared};
use read::Facts;
use row::Row;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Journals that grew by less than this together are read at once, on the asking thread
const SMALL: u64 = 2 << 20;
/// from this much on more than one thread reads (low priority, at most READERS)
const BIG: u64 = 64 << 20;
const READERS: usize = 3;
/// rows of one answer. The page asks again at once for the rest
const CAP: usize = 6000;
/// a Journal that could not be read is tried again when it grew, or after so long
const RETRY: Duration = Duration::from_secs(10);

const COMBAT: usize = 0;
const MISSIONS: usize = 1;
const FLIGHT: usize = 2;
const REACHED: usize = 3;
const BLOCKS: [&str; 4] = ["combat", "missions", "flight", "reached"];

/// The rows of one Journal for one block that need more than this Journal, and since when they are so.
#[derive(Default)]
struct Slot<T> { seq: u64, rows: Vec<T> }

/// The reading. It is shared with the threads that read.
#[derive(Default)]
struct Reading { facts: Mutex<HashMap<String, Facts>>, /// Journal -> since when its fights and its flights are as they are
    seq: Mutex<HashMap<String, [u64; 2]>>, stop: AtomicBool, running: AtomicBool, done: AtomicU32, of: AtomicU32, /// moves with every change of missions, of what counts for the achievements, and of fights and commanders
    moved: [AtomicU64; 3], /// the Journals that could not be read: how large they were and when that was tried
    bad: Mutex<HashMap<String, (u64, Instant)>> }

#[derive(Default)]
pub struct FigLog {
    read: Arc<Reading>,
    /// moves when a Journal left the library: the page begins again
    gen: u64,
    /// the state of the directory it was last compared with
    rev: u64,
    missions: HashMap<String, Slot<String>>,
    reached: HashMap<String, Slot<Row>>,
    /// the deaths whose rebuy is in a later Journal
    links: HashMap<String, fold::Link>,
    whos: fold::Whos,
    made: [u64; 3],
    /// when they were last put together, and how long that took
    at: [Option<(Instant, Duration)>; 3],
}
static NEXT: AtomicU64 = AtomicU64::new(1);
fn next() -> u64 { NEXT.fetch_add(1, Ordering::SeqCst) }

impl FigLog {
    pub fn clear(&mut self) { self.read.stop.store(true, Ordering::SeqCst); *self = FigLog { gen: next(), ..Default::default() }; }

    /// Puts together what stands in more than one Journal, when something of it is new. While the Journals are still being read not more often than it is cheap.
    fn settle(&mut self, lib: &Lib, b: usize, run: bool) {
        let now = self.read.moved[b].load(Ordering::SeqCst);
        if now == self.made[b] { return; }
        if run && self.at[b].is_some_and(|(t, took)| t.elapsed() < (took * 10).max(Duration::from_millis(400))) { return; }
        let t = Instant::now();
        self.made[b] = now;
        let facts = lock(&self.read.facts);
        let kinds = kinds_of(lib);
        let all: Vec<(&str, Option<&Facts>)> = lib.files.iter().map(|f| (f, facts.get(&f.name))).filter(|(f, x)| x.is_some() || kinds.iter().any(|k| f.count_of(*k) > 0)).map(|(f, x)| (f.name.as_str(), x)).collect();
        fn put<T: PartialEq>(slots: &mut HashMap<String, Slot<T>>, mut new: HashMap<String, Vec<T>>) {
            for (name, s) in slots.iter_mut() { let rows = new.remove(name).unwrap_or_default(); if s.rows != rows { *s = Slot { seq: next(), rows }; } }
            for (name, rows) in new { slots.insert(name, Slot { seq: next(), rows }); }
        }
        match b {
            0 => { if run { self.whos = fold::Whos::of(&all); } put(&mut self.missions, fold::missions(&all, &self.whos)) }   // (when nothing is read any more, settle 2 has just made them)
            1 => { if run { self.whos = fold::Whos::of(&all); } put(&mut self.reached, fold::reached(&all, &self.whos)) }
            _ => {
                self.whos = fold::Whos::of(&all);
                let new = fold::rebuys(&all, &self.whos);
                let mut seq = lock(&self.read.seq);
                for name in self.links.keys().chain(new.keys()) { if self.links.get(name) != new.get(name) { if let Some(s) = seq.get_mut(name) { s[0] = next(); } } }
                drop(seq);
                self.links = new;
            }
        }
        self.at[b] = Some((t, t.elapsed()));
    }
}

/// the kinds of line behind the rows of the four blocks, by the name each has on the page
pub(super) const FIGS: [(&str, &[&str]); 4] = [("combat", read::COMBAT), ("missions", read::MISSIONS), ("flight", read::FLIGHT), ("achievements", read::REACHED)];
fn kinds_of(lib: &Lib) -> Vec<u16> { read::kinds().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect() }

/// Can the whole file be read just now? A byte here and there, no more.
fn readable(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let len = f.metadata().map_or(0, |m| m.len());
    let mut at = 0;
    while at < len { if f.seek(SeekFrom::Start(at)).is_err() || f.read(&mut [0u8; 1]).is_err() { return false; } at += 64 << 10; }
    true
}

/// Reads one Journal on from where it was read, and marks what became new. What was known of it stays until the new is there: another program may hold the file.
/// `before`: the earlier parts of its session, the first one first.
fn one(r: &Reading, name: &str, size: u64, path: &Path, before: &[PathBuf]) {
    let old = lock(&r.facts).get(name).cloned();
    let had = old.as_ref().map_or(0, |x| x.size);
    let mut x = old.clone().unwrap_or_default();
    let old = old.unwrap_or_default();
    // (a later part of a session does not say who plays: the parts before it do)
    let mut prev: Option<Facts> = None;
    // (when one of these cannot be read, this one waits too: without it nobody knows whose rows they are)
    let known = had > 0 || before.iter().all(|p| { let mut a = Facts::default(); let ok = a.read(p, &r.stop, prev.as_ref()); prev = Some(a); ok });
    if known && x.read(path, &r.stop, prev.as_ref()) {
        let (was, l) = (old.sure(), x.lens());
        let same = |i: usize| had > 0 && x.size >= had && l[i] >= was[i];
        // (rows can only have changed from the last line read before on: what stands after it is compared)
        let fights = !(same(0) && x.combat[was[0]..] == old.combat[was[0]..]);
        let flights = !(same(1) && x.flight[was[1]..] == old.flight[was[1]..]);
        let got = !(same(2) && same(5) && x.got[was[2]..] == old.got[was[2]..] && x.login[was[5]..] == old.login[was[5]..]);
        let mis = !(same(3) && same(4) && x.mis[was[3]..] == old.mis[was[3]..] && x.lists[was[4]..] == old.lists[was[4]..]);
        let who = had == 0 || x.whos.len() != old.whos.len();
        lock(&r.facts).insert(name.to_string(), x);
        lock(&r.bad).remove(name);
        let mut s = lock(&r.seq);
        let s = s.entry(name.to_string()).or_default();
        if fights { s[0] = next(); }
        if flights { s[1] = next(); }
        for (i, moved) in [mis || who, got || who, fights || who].into_iter().enumerate() { if moved { r.moved[i].store(next(), Ordering::SeqCst); } }
    } else if !r.stop.load(Ordering::Relaxed) { lock(&r.bad).insert(name.to_string(), (size, Instant::now())); }
    r.done.fetch_add(1, Ordering::SeqCst);
}

/// The Journal before `name` in the same session (Journal.<time>.02.log -> .01.log).
fn part_before(name: &str) -> Option<String> {
    let (head, part) = name.strip_suffix(".log")?.rsplit_once('.')?;
    let n: u32 = part.parse().ok()?;
    (n > 1).then(|| format!("{head}.{:0w$}.log", n - 1, w = part.len()))
}

/// A row as the page gets it: [what, in what, line, time, commander, system, place, ship, its name, suit or vehicle, a, b, c, d, n, m, bits].
fn row_json(o: &mut String, r: &Row) {
    let _ = write!(o, "[{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}]", r.k, r.mode, r.line, r.t, r.who, r.sys, r.place, r.ship, r.name, r.veh, r.a, r.b, r.c, r.d, r.n, r.m, r.f);
}

impl Shared {
    fn figlog_read(self: &Arc<Self>, r: &Arc<Reading>) {
        if r.running.load(Ordering::SeqCst) { return; }
        let mut todo: Vec<(String, u64, u64)> = {
            let (lib, facts) = (lock(&self.lib), lock(&r.facts));
            let kinds = kinds_of(&lib);
            lib.files.iter().rev().filter_map(|f| match facts.get(&f.name).map(|x| x.size) { Some(s) if s == f.size => None, s => Some((f, s)) }).filter(|(f, s)| s.is_some() || kinds.iter().any(|k| f.count_of(*k) > 0))
                .map(|(f, s)| (f.name.clone(), f.size.saturating_sub(s.unwrap_or(0)), f.size)).collect()
        };
        // (one that could not be read waits, and is only asked whether it can be read now)
        todo.retain(|(n, _, size)| {
            let mut bad = lock(&r.bad);
            let Some(x) = bad.get_mut(n).filter(|x| x.0 == *size) else { return true };
            if x.1.elapsed() < RETRY { return false; }
            x.1 = Instant::now();
            readable(&self.path_of_name(n))
        });
        if todo.is_empty() { return; }
        r.stop.store(false, Ordering::SeqCst);
        let bytes = todo.iter().map(|x| x.1).sum::<u64>();
        let parts = |n: &str| { let (mut v, mut n) = (Vec::new(), n.to_string()); while let Some(b) = part_before(&n).filter(|b| lock(&self.lib).index_of(b).is_some()) { v.push(self.path_of_name(&b)); n = b; } v.reverse(); v };
        let todo: Vec<(String, u64, PathBuf, Vec<PathBuf>)> = todo.into_iter().map(|(n, _, size)| { let (p, b) = (self.path_of_name(&n), parts(&n)); (n, size, p, b) }).collect();
        r.done.store(0, Ordering::SeqCst);
        r.of.store(todo.len() as u32, Ordering::SeqCst);
        if bytes < SMALL { for (n, size, p, b) in &todo { one(r, n, *size, p, b); } return; }
        r.running.store(true, Ordering::SeqCst);
        let r2 = Arc::clone(r);
        let spawned = std::thread::Builder::new().name("GRAVITAS jlib log".into()).spawn(move || {
            super::low_priority();
            let _end = crate::guard::AtEnd(|| r2.running.store(false, Ordering::SeqCst));
            let at = AtomicUsize::new(0);
            let work = || while let Some((n, size, p, b)) = todo.get(at.fetch_add(1, Ordering::SeqCst)) { if r2.stop.load(Ordering::Relaxed) { break; } one(&r2, n, *size, p, b); };
            let n = if bytes < BIG { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, READERS) };
            std::thread::scope(|sc| {
                for _ in 1..n { let _ = std::thread::Builder::new().name("GRAVITAS jlib log".into()).spawn_scoped(sc, || { super::low_priority(); work(); }); }
                work();
            });
        });
        if spawned.is_err() { r.running.store(false, Ordering::SeqCst); }
    }

    /// What is new for one block since `since` (the number of the answer before) and in the same `gen`. `stop: true`: no block is on the screen, a first reading waits; with `forget` what is known is let go.
    /// `g`: [Journal, its key for the order, its names, its rows] of every Journal whose rows are new, all rows of it. Missions are given as they are, without names.
    /// `who`: every commander, [his key, name, galaxy, how the Journals write him], `me`: the key of who played last, `bad`: so many Journals could not be read.
    /// `more`: there is more than one answer holds, ask again at once.
    pub fn figlog_look(self: &Arc<Self>, a: &Value) -> Value {
        if !self.enabled.load(Ordering::SeqCst) { return json!({ "ok": false, "enabled": false }); }
        let Some(b) = a.get("block").and_then(Value::as_str).and_then(|b| BLOCKS.iter().position(|x| *x == b)) else { return json!({ "ok": false, "error": "no such block" }) };
        if a.get("stop").and_then(Value::as_bool) == Some(true) {
            let mut g = lock(&self.figlog);
            if a.get("forget").and_then(Value::as_bool) == Some(true) { g.clear(); } else { g.read.stop.store(true, Ordering::SeqCst); }
            return json!({ "ok": true });
        }
        self.keep_up(true, false);
        let mut g = lock(&self.figlog);
        let r = Arc::clone(&g.read);
        self.figlog_read(&r);
        let run = r.running.load(Ordering::SeqCst);   // (asked before the rest: when it is over, all it read is in this answer)
        let lib = lock(&self.lib);
        {
            // (Journals that have left the library: another time chosen, a folder taken away)
            let rev = self.rev.load(Ordering::SeqCst);
            let mut facts = lock(&r.facts);
            if g.rev != rev || g.gen == 0 {
                g.rev = rev;
                let have: HashSet<&str> = lib.files.iter().map(|x| x.name.as_str()).collect();
                let n = facts.len();
                facts.retain(|n, _| have.contains(n.as_str()));
                lock(&r.seq).retain(|n, _| have.contains(n.as_str()));
                lock(&r.bad).retain(|n, _| have.contains(n.as_str()));
                if facts.len() < n || g.gen == 0 { g.gen = next(); g.missions.clear(); g.reached.clear(); g.links.clear(); for m in &r.moved { m.store(next(), Ordering::SeqCst); } }
            }
        }
        g.settle(&lib, 2, run);
        if b == MISSIONS { g.settle(&lib, 0, run); }
        if b == REACHED { g.settle(&lib, 1, run); }
        let gen = a.get("gen").and_then(Value::as_u64).unwrap_or(0);
        let since = if gen == g.gen { a.get("since").and_then(Value::as_u64).unwrap_or(0) } else { 0 };
        let facts = lock(&r.facts);
        let seqs = lock(&r.seq);
        // what is new, in the order it became so (the newest Journals first in a first reading): an answer that is cut goes on from there
        let mut new: Vec<(u64, &str)> = match b {
            COMBAT | FLIGHT => seqs.iter().map(|(n, s)| (s[b / 2], n.as_str())).filter(|x| x.0 > since).collect(),
            MISSIONS => g.missions.iter().map(|(n, s)| (s.seq, n.as_str())).filter(|x| x.0 > since).collect(),
            _ => g.reached.iter().map(|(n, s)| (s.seq, n.as_str())).filter(|x| x.0 > since).collect(),
        };
        new.sort_unstable();
        let (mut o, mut n, mut upto, mut more) = (String::from("["), 0usize, since, false);
        for (seq, name) in new {
            if n >= CAP { more = true; break; }
            upto = seq;
            let Some(x) = facts.get(name) else { continue };
            let (made, mut extra): (Vec<Row>, Vec<String>);
            extra = Vec::new();
            let rows: &[Row] = match b { COMBAT => { (made, extra) = fold::fights(x, g.links.get(name)); &made } FLIGHT => { made = fold::flights(x); &made } REACHED => &g.reached[name].rows, _ => &[] };
            if o.len() > 1 { o.push(','); }
            let key = lib.find(&crate::journal::name_key(name)).map_or_else(|_| crate::journal::name_key(name), |i| lib.files[i].key.clone());
            let _ = write!(o, "[{},{},", json!(name), json!(key));
            if b == MISSIONS { let rows = &g.missions[name].rows; n += rows.len(); let _ = write!(o, "[],[{}]]", rows.join(",")); continue; }
            if rows.is_empty() { o.push_str("[],[]]"); n += 1; continue; }
            n += rows.len();
            if extra.is_empty() { let _ = write!(o, "{},[", json!(x.names)); } else { let _ = write!(o, "{},[", json!(x.names.iter().chain(&extra).collect::<Vec<_>>())); }
            for (i, r) in rows.iter().enumerate() { if i > 0 { o.push(','); } row_json(&mut o, r); }
            o.push_str("]]");
        }
        o.push(']');
        let me = lib.files.iter().rev().filter_map(|f| facts.get(&f.name)).map(|x| x.me()).find(|x| !x.is_empty()).and_then(|x| g.whos.get(x)).map(|x| x.key.clone());
        let who: Vec<Value> = g.whos.list.iter().map(|w| json!([w.key, w.name, w.realm, w.raw])).collect();
        let bad = lock(&r.bad).len();
        let (files, gen) = (lib.files.len(), g.gen);
        drop(seqs);
        drop(facts);
        drop(lib);
        let p = lock(&self.prog);
        json!({ "ok": true, "enabled": true, "gen": gen, "seq": upto, "more": more, "run": run, "read": r.done.load(Ordering::SeqCst), "of": r.of.load(Ordering::SeqCst), "me": me, "who": who, "bad": bad,
            "files": files, "scanning": self.scanning.load(Ordering::SeqCst), "done": p.done, "todo": p.total, "days": self.days.load(Ordering::SeqCst), "older": p.older, "g": o })
    }
}

pub fn look(a: &Value) -> Value { super::shared().figlog_look(a) }
