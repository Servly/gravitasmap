//! Journal library, part 8: the MERITS of Powerplay. "I did an operation, how many merits did I earn?"
//! The lines `PowerplayMerits` are not added up: the game sometimes writes one twice, or takes merits back without a word. The truth is its own total (`TotalMerits`
//! in every merit line, `Merits` in the `Powerplay` line of every login). A line says it brought the total from `total - gained` to `total`; when that beginning is
//! lower than the total known before, merits written earlier did not count, and exactly that many are taken off the lines before (`back`). So what the lines
//! of a login span are worth together is always the difference of the game's own totals. What cannot be known is said, never guessed: a rise without a line
//! is a gap (`gaps`), a fall that the lines cannot explain, or a fall to nothing, is a new beginning, and `why` says when a line is not sure: the merits taken back
//! could as well be another line's (UNSURE), or no total since has confirmed the newest lines (OPEN: see BURST).
//! Only Journals that have such lines are read, newest first, each once, and the newest from where it had ended. Kept are the few numbers of these lines, never a text.
//! The other Journals count as sessions too: their times and commander come from the directory.
//! Nothing runs by itself, nothing is written, the game's files are only read.
use super::dir::Lib;
use super::lines::{for_each_line_from, kind_of, str_after, ts_secs};
use super::{lock, starts_a_line, Shared};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// the kinds a Journal must have one of to be read
const KINDS: [&str; 6] = ["PowerplayMerits", "PowerplayJoin", "PowerplayLeave", "PowerplayDefect", "Powerplay", "GameModeChange"];
/// The first of them: merits, and what makes them begin again. The page gets these too (mod.rs `figs`): the list under the block shows them, not every login and every change of the mode
pub(super) const TOLD: &[&str] = KINDS.split_at(4).0;
/// Journals that grew by less than this together are read at once, on the asking thread
const SMALL: u64 = 2 << 20;
/// Lines this close together (seconds) are one burst. Measured on 1,245 real lines: of the lines that stand alone 3 of 958 did not count, of those within a second of
/// the line before 89 of 287, and all 8 that a login took back were of that kind. So the newest burst is OPEN until a later total agrees.
const BURST: i64 = 1;
/// a line written twice has the same number beside it, at most this many seconds away
const TWIN: i64 = 10;
/// Two lines in different quarters of an hour can belong to different days or weeks (every time zone is a whole number of quarters away from UTC).
const QUARTER: i64 = 900;
/// more than any total of the game: a line with such a number is not one of its lines
const MOST: i64 = 1_000_000_000_000;

/// `Gain::why`: the merits taken back could as well be another line's
pub(super) const UNSURE: u8 = 1;
/// one of the newest lines, written in a burst: it may be there twice, and no total since says whether it counted
pub(super) const OPEN: u8 = 2;
/// it did not count, and nothing beside it says that it was written twice
pub(super) const TAKEN: u8 = 4;
/// `Ses::who` of a session nobody is known of
const NOBODY: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Gain, Login, Join, Leave, Rank, Op, Main, Who, Place }

/// One line that matters. `a`, `b`: gained and total, rank and total (Who: `a` 1 when it is the `Commander` line, the first of a login). `who`, `sys`: numbers in the names of its Journal (the power, the system; the commander's id and name).
#[derive(Clone, Debug)]
struct Ev { t: i64, line: u32, what: What, a: i64, b: i64, who: u16, sys: u16 }

/// Where the reading of a Journal stood before its last line (which may have been half written: it is read again).
#[derive(Clone, Default, Debug)]
struct Mark { at: u64, n: u32, ev: usize, sys: u16, over: bool }

/// What one Journal says.
#[derive(Clone, Default, Debug)]
pub(super) struct Facts { size: u64, mark: Mark, part: i64, sys: u16, over: bool, ev: Vec<Ev>, names: Vec<String> }

impl Facts {
    fn name(&mut self, s: &str) -> u16 {
        if let Some(i) = self.names.iter().position(|x| x == s) { return i as u16; }
        if self.names.len() >= u16::MAX as usize { return 0; }
        self.names.push(s.to_string());
        (self.names.len() - 1) as u16
    }

    fn take(&mut self, line: &[u8], n: u32) {
        let Some(kind) = kind_of(line) else { return };
        match kind {
            b"FSDJump" | b"Location" | b"CarrierJump" => { if let Some(s) = str_after(line, b"\"StarSystem\":\"") { self.sys = self.name(&s); if let (b"Location", Some(t)) = (kind, str_after(line, b"\"timestamp\":\"").and_then(|t| ts_secs(t.as_bytes()))) { self.ev.push(Ev { t, line: n, what: What::Place, a: 0, b: 0, who: 0, sys: self.sys }); } } return; }
            b"Shutdown" => { self.over = true; return; }
            b"PowerplayMerits" | b"Powerplay" | b"PowerplayRank" | b"PowerplayJoin" | b"PowerplayLeave" | b"PowerplayDefect" | b"GameModeChange" | b"Commander" | b"LoadGame" | b"Fileheader" => {}
            _ => return,
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let i = |k: &str| v.get(k).and_then(Value::as_i64);
        let Some(t) = ts_secs(s("timestamp").as_bytes()) else { return };
        let sys = self.sys;
        let (what, a, b, who, sys) = match kind {
            b"Fileheader" => { self.part = i("part").unwrap_or(1); return; }
            b"PowerplayMerits" => { let (Some(g), Some(t)) = (i("MeritsGained"), i("TotalMerits")) else { return }; if g.unsigned_abs() > MOST as u64 || t.unsigned_abs() > MOST as u64 { return; } (What::Gain, g, t, self.name(&s("Power")), sys) }
            // (the Powerplay of before 2024 counted votes and began again every week: its merits are another thing)
            b"Powerplay" => { if v.get("Votes").is_some() { return; } let Some(m) = i("Merits").filter(|m| m.unsigned_abs() <= MOST as u64) else { return }; (What::Login, i("Rank").unwrap_or(0), m, self.name(&s("Power")), sys) }
            b"PowerplayRank" => (What::Rank, i("Rank").unwrap_or(0), 0, self.name(&s("Power")), sys),
            b"PowerplayJoin" => (What::Join, 0, 0, self.name(&s("Power")), sys),
            b"PowerplayDefect" => (What::Join, 0, 0, self.name(&s("ToPower")), sys),
            b"PowerplayLeave" => (What::Leave, 0, 0, self.name(&s("Power")), sys),
            b"GameModeChange" => (if s("GameMode") == "Operation" { What::Op } else { What::Main }, 0, 0, 0, sys),
            _ => { let n = if kind == b"LoadGame" { s("Commander") } else { s("Name") }; if n.is_empty() { return; } let id = s("FID"); let id = if id.is_empty() { n.clone() } else { id }; (What::Who, (kind == b"Commander") as i64, 0, self.name(&id), self.name(&n)) }
        };
        self.ev.push(Ev { t, line: n, what, a, b, who, sys });
    }

    /// Reads the Journal from its last known line on. False: it could not be read, or the reading was stopped.
    fn read(&mut self, path: &Path, stop: &AtomicBool) -> bool {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if self.size > 0 && (len < self.size || !starts_a_line(path, self.mark.at)) { *self = Facts::default(); }
        if self.names.is_empty() { self.names.push(String::new()); }
        let m = self.mark.clone();
        self.ev.truncate(m.ev);
        (self.sys, self.over) = (m.sys, m.over);
        let (mut n, mut whole) = (m.n, true);
        let r = for_each_line_from(path, m.at, |off, line| {
            if stop.load(Ordering::Relaxed) { whole = false; return false; }
            self.mark = Mark { at: off, n, ev: self.ev.len(), sys: self.sys, over: self.over };
            self.take(line, n);
            n += 1;
            true
        });
        if let (Ok(b), true) = (&r, whole) { self.size = *b; }
        whole && r.is_ok()
    }
}

/// A merit line as the page gets it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Gain { pub f: u32, pub line: u32, pub t: i64, pub gained: i64, pub back: i64, pub total: i64, pub sys: u32, pub op: i32, pub ses: u32, pub who: u32, pub pow: u32, pub why: u8 }
/// An operation. `end`: 0 it runs, 1 back in the main game, 2 the next one began, 3 the game was closed. `seen`: what the total says of it: 0 there is none since (or none
/// before), 1 the total since is known and every change of it has its line, 2 the total rose without a line, 3 he was not pledged to a power, 4 no total before it or no
/// more after it: it will not be known. `later`: the first merit line after it and before the next (its number + 1).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Op { pub f: u32, pub line: u32, pub t0: i64, pub t1: i64, pub end: u8, pub seen: u8, pub later: u32, pub sys: u32, pub ses: u32, pub who: u32 }
/// From a start of the game to its end (a Journal and its later parts). `t1` 0: the newest one, with no end written yet. `who` NOBODY: only the menu was seen.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Ses { pub f: u32, pub t0: i64, pub t1: i64, pub who: u32 }
/// A jump of the total: `n` more without a line, or a new beginning (`n` below 0: what it fell by).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Gap { pub t: i64, pub n: i64, pub who: u32 }
/// Where a commander stands: the newest total and rank, the total the Journals begin with, and how much of the newest total is OPEN.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Who { pub name: String, pub id: String, pub pow: u32, pub rank: i64, pub total: i64, pub t: i64, pub from: i64, pub base: i64, pub logins: u32, pub open: i64 }

#[derive(Clone, Default, Debug)]
pub(super) struct Model { pub files: Vec<String>, pub names: Vec<String>, pub gains: Vec<Gain>, pub ops: Vec<Op>, pub ses: Vec<Ses>, pub gaps: Vec<Gap>, pub who: Vec<Who>, pub last: Option<u32> }

/// What is known of a commander while the lines are gone through.
#[derive(Default)]
struct Acc { pow: u32, total: Option<i64>, led: Vec<usize>, wait: Vec<usize> }

/// What a line still counts.
fn left(g: &[Gain], led: &[usize], i: usize) -> i64 { g[led[i]].gained - g[led[i]].back }
/// The lines a..=b are one burst: each at most BURST seconds after the one before.
fn chained(g: &[Gain], led: &[usize], a: usize, b: usize) -> bool { (a + 1..=b).all(|i| (g[led[i]].t - g[led[i - 1]].t).abs() <= BURST) }

/// Were the lines of this run written twice? Each has the same number beside it, or together they make a line beside them (16 and 7 after 23), or they are at the
/// end and say the same as the lines right before them.
fn twice(g: &[Gain], led: &[usize], (b, e): (usize, usize)) -> bool {
    let near = |i: usize, j: usize| (g[led[i]].t - g[led[j]].t).abs() <= TWIN;
    let (mut lo, mut hi) = (b, e);
    while lo > 0 && near(b, lo - 1) { lo -= 1; }
    while hi + 1 < led.len() && near(e, hi + 1) { hi += 1; }
    let beside = |i: usize, n: i64| (lo..=hi).any(|j| (j < b || j > e) && g[led[j]].back == 0 && g[led[j]].gained == n && near(i, j));
    let run: Vec<usize> = (b..=e).filter(|i| left(g, led, *i) != 0).collect();
    if run.iter().all(|i| beside(*i, g[led[*i]].gained)) || beside(b, run.iter().map(|i| left(g, led, *i)).sum()) { return true; }
    let k = e - b + 1;
    e + 1 == led.len() && b >= k && (b..=e).all(|i| g[led[i]].gained == g[led[i - k]].gained && g[led[i]].back == 0)
}

/// `over` merits written in the lines `led` did not count, and exactly that many are taken off them. A run of whole lines that makes that many is looked for, newest
/// first: one the game wrote twice, or the burst right before the total that shows it, is it. Else it is the newest run, and not sure. Without such a run the newest
/// merits go. False when it is a new beginning: the lines do not have that many, or the total is at nothing (`zero`) and no line at the end is there twice.
fn take_back(gains: &mut [Gain], led: &[usize], over: i64, zero: bool) -> bool {
    let n = led.len();
    if over > (0..n).map(|i| left(gains, led, i)).sum::<i64>() { return false; }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for e in (n.saturating_sub(500)..n).rev() {
        if left(gains, led, e) == 0 { continue; }
        let mut s = 0;
        for b in (0..=e).rev() { let c = left(gains, led, b); if c == 0 { continue; } s += c; if s == over { runs.push((b, e)); } if s >= over { break; } }
        if runs.len() > 7 { break; }
    }
    let last = |g: &[Gain], r: (usize, usize)| (r.1 + 1..n).all(|i| left(g, led, i) == 0);
    let backed: Vec<bool> = runs.iter().map(|r| twice(gains, led, *r) || last(gains, *r) && chained(gains, led, r.0, r.1) && (r.0 < r.1 || r.0 > 0 && chained(gains, led, r.0 - 1, r.0))).collect();
    if zero && !runs.iter().any(|r| last(gains, *r) && twice(gains, led, *r)) { return false; }
    if let Some(k) = backed.iter().position(|x| *x).or(if runs.is_empty() { None } else { Some(0) }) {
        let r = runs[k];
        let far = |a: usize, b: usize| { let (x, y) = (&gains[led[a]], &gains[led[b]]); x.op != y.op || x.ses != y.ses || x.sys != y.sys || x.t.div_euclid(QUARTER) != y.t.div_euclid(QUARTER) };
        // (the lines right before the total that shows it are the ones. Further back another pair could be meant, and a run that nothing speaks for is only the likeliest)
        let others: Vec<(usize, usize)> = if !backed[k] { runs.clone() } else if last(gains, r) { Vec::new() }
            else { runs.iter().zip(&backed).filter(|(o, b)| **b && **o != r && (far(o.0, r.0) || far(o.1, r.1))).map(|x| *x.0).collect() };
        let kind = if twice(gains, led, r) { 0 } else { TAKEN } | if others.is_empty() { 0 } else { UNSURE };
        for i in r.0..=r.1 { if left(gains, led, i) != 0 { let g = &mut gains[led[i]]; g.back = g.gained; g.why |= kind; } }
        for o in others { for i in o.0..=o.1 { gains[led[i]].why |= UNSURE; } }
        return true;
    }
    let (mut rest, mut i) = (over, n);
    while rest > 0 && i > 0 {
        i -= 1;
        let c = left(gains, led, i).min(rest);
        if c <= 0 { continue; }
        rest -= c;
        if c == gains[led[i]].gained && !twice(gains, led, (i, i)) { gains[led[i]].why |= TAKEN; }
        gains[led[i]].back += c;
    }
    // (inside one burst it changes nothing which line it was. Else it could be any since the login)
    if !(chained(gains, led, i, n - 1) && (i < n - 1 || i > 0 && chained(gains, led, i - 1, i))) { for k in 0..n { gains[led[k]].why |= UNSURE; } }
    true
}

/// The lines at the end that no total has confirmed yet: the newest burst, all but its first line. How many merits they are.
fn open_end(gains: &mut [Gain], led: &[usize]) -> i64 {
    let (mut i, mut n) = (led.len(), 0);
    while i > 1 && chained(gains, led, i - 2, i - 1) { i -= 1; let c = left(gains, led, i); if c != 0 { gains[led[i]].why |= OPEN; n += c; } }
    n
}

/// A Journal for the fold. Without `facts` it has no line that matters here: it is only a session (or a part of one).
pub(super) struct Src<'a> { name: &'a str, t0: i64, t1: i64, facts: Option<&'a Facts>, cmdr: &'a str, over: bool }

impl Model {
    /// All Journals together, oldest first. `ended`: the newest one will not be written any more, whether its end stands in it or not (the game was killed).
    pub(super) fn fold(all: &[Src], ended: bool) -> Model {
        let mut m = Model::default();
        let mut ids: HashMap<String, u32> = HashMap::new();
        let (mut accs, mut open, mut last): (HashMap<u32, Acc>, Option<usize>, Option<usize>) = (HashMap::new(), None, None);
        let (mut me, mut sys_before, mut t_before): (Option<u32>, String, i64) = (None, String::new(), 0);
        // [session, commander, does this login say that he is pledged]; and the sessions only the directory knows the commander's name of
        let (mut pledge, mut by_name): (Option<(u32, u32, bool)>, Vec<(usize, &str)>) = (None, Vec::new());
        m.names.push(String::new());
        ids.insert(String::new(), 0);
        fn id(m: &mut Model, ids: &mut HashMap<String, u32>, s: &str) -> u32 { if let Some(i) = ids.get(s) { return *i; } m.names.push(s.to_string()); let i = m.names.len() as u32 - 1; ids.insert(s.to_string(), i); i }
        fn close(m: &mut Model, accs: &mut HashMap<u32, Acc>, open: &mut Option<usize>, last: &mut Option<usize>, t: i64, end: u8) {
            let Some(o) = open.take() else { return };
            (m.ops[o].t1, m.ops[o].end) = (t.max(m.ops[o].t0), end);
            accs.entry(m.ops[o].who).or_default().wait.push(o);
            *last = Some(o);
        }
        /// the game says the total is (or was, before a line) `to`
        fn settle(m: &mut Model, a: &mut Acc, who: u32, to: i64, t: i64, open: Option<usize>) {
            let Some(had) = a.total else { lost(m, a); return };
            let (d, mut told) = (to - had, 1);
            if d < 0 && !take_back(&mut m.gains, &a.led, -d, to == 0) { open_end(&mut m.gains, &a.led); m.gaps.push(Gap { t, n: d, who }); a.led.clear(); told = 4; }
            if d > 0 { m.gaps.push(Gap { t, n: d, who }); told = 2; }
            for o in a.wait.drain(..) { if m.ops[o].seen != 2 { m.ops[o].seen = told; } }
            if let (true, Some(o)) = (d > 0, open) { m.ops[o].seen = 2; }
        }
        /// no total will come for what was before (another power, none any more, or there was none before)
        fn lost(m: &mut Model, a: &mut Acc) {
            open_end(&mut m.gains, &a.led);
            for o in a.wait.drain(..) { if m.ops[o].seen == 0 { m.ops[o].seen = 4; } }
        }
        let new_who = |name: &str, id: &str| Who { name: name.into(), id: id.into(), pow: 0, rank: 0, total: 0, t: 0, from: 0, base: 0, logins: 0, open: 0 };
        let nothing = Facts::default();
        for x in all {
            let (f, t1) = (x.facts.unwrap_or(&nothing), &x.t1);
            let fi = m.files.len() as u32;
            m.files.push(x.name.to_string());
            // (Journal.<time>.02.log is the second part of a session)
            let part = if f.part > 0 { f.part } else { x.name.rsplit('.').nth(1).and_then(|p| p.parse().ok()).unwrap_or(1) };
            let fresh = part <= 1 || m.ses.is_empty();
            if fresh { close(&mut m, &mut accs, &mut open, &mut last, t_before, 3); last = None; sys_before.clear(); if let Some(s) = m.ses.last_mut() { if s.t1 == 0 { s.t1 = t_before.max(s.t0); } } m.ses.push(Ses { f: fi, t0: x.t0, t1: 0, who: NOBODY }); }
            let ses = m.ses.len() as u32 - 1;
            if x.facts.is_none() { if m.ses[ses as usize].who == NOBODY && !x.cmdr.is_empty() { by_name.push((ses as usize, x.cmdr)); } sys_before.clear(); }
            for e in &f.ev {
                let sys = if e.what == What::Who { "" } else if e.sys > 0 { f.names[e.sys as usize].as_str() } else { sys_before.as_str() };
                let sys = { let s = sys.to_string(); id(&mut m, &mut ids, &s) };
                // (the system of an operation is the one its own Location names, a moment after it began)
                if e.what == What::Place { if let Some(o) = open { m.ops[o].sys = sys; } continue; }
                if e.what == What::Who {
                    let (key, name) = (&f.names[e.who as usize], &f.names[e.sys as usize]);
                    let w = match m.who.iter().position(|w| w.id == *key) { Some(w) => w, None => { m.who.push(new_who(name, key)); m.who.len() - 1 } };
                    if m.who[w].name != *name { m.who[w].name = name.clone(); }
                    if me != Some(w as u32) && open.is_some() { close(&mut m, &mut accs, &mut open, &mut last, e.t, 3); }
                    me = Some(w as u32);
                    m.ses[ses as usize].who = w as u32;
                    if e.a == 1 { pledge = Some((ses, w as u32, false)); }   // (the Powerplay line of the same login follows)
                    continue;
                }
                let who = match me { Some(w) => w, None => { m.who.push(new_who("", "")); me = Some(m.who.len() as u32 - 1); m.who.len() as u32 - 1 } };
                let pow = id(&mut m, &mut ids, &f.names[e.who as usize]);
                if m.ses[ses as usize].who == NOBODY { m.ses[ses as usize].who = who; }
                let mut a = accs.remove(&who).unwrap_or_default();
                if matches!(e.what, What::Gain | What::Login | What::Join | What::Leave) { pledge = Some((ses, who, e.what != What::Leave)); }
                match e.what {
                    What::Gain | What::Login => {
                        let before = if e.what == What::Gain { e.b - e.a } else { e.b };
                        if a.pow != pow { lost(&mut m, &mut a); a = Acc { pow, ..Default::default() }; m.who[who as usize].from = 0; }
                        // (the very same line once more, with the same total)
                        if let (What::Gain, Some(l)) = (e.what, a.led.last().map(|l| &mut m.gains[*l])) { if l.gained == e.a && l.total == e.b && l.back == 0 && (e.t - l.t).abs() <= TWIN { l.back = l.gained; a.total = Some(before); } }
                        settle(&mut m, &mut a, who, before, e.t, open);
                        let w = &mut m.who[who as usize];
                        if w.from == 0 { (w.from, w.base) = (e.t, before); }
                        (w.pow, w.total, w.t) = (pow, e.b, e.t);
                        a.total = Some(e.b);
                        if e.what == What::Login { w.rank = e.a; w.logins += 1; a.led.clear(); }
                        else {
                            m.gains.push(Gain { f: fi, line: e.line, t: e.t, gained: e.a, back: 0, total: e.b, sys, op: open.map_or(-1, |o| o as i32), ses, who, pow, why: 0 });
                            a.led.push(m.gains.len() - 1);
                            if let (None, Some(o)) = (open, last) { if m.ops[o].later == 0 && m.ops[o].who == who { m.ops[o].later = m.gains.len() as u32; } }
                        }
                    }
                    What::Join => { lost(&mut m, &mut a); a = Acc { pow, ..Default::default() }; let w = &mut m.who[who as usize]; (w.pow, w.rank, w.total, w.t, w.from) = (pow, 0, 0, e.t, 0); }
                    What::Leave => { lost(&mut m, &mut a); a = Acc::default(); let w = &mut m.who[who as usize]; (w.pow, w.rank, w.total, w.t, w.from) = (0, 0, 0, e.t, 0); }
                    What::Rank => { m.who[who as usize].rank = e.a; }
                    What::Op | What::Main => {
                        accs.insert(who, a);
                        close(&mut m, &mut accs, &mut open, &mut last, e.t, if e.what == What::Op { 2 } else { 1 });
                        a = accs.remove(&who).unwrap_or_default();
                        if e.what == What::Op { last = None;
                            // (no Powerplay line at this login: not pledged, so what was before stays open too)
                            let seen = if pledge == Some((ses, who, false)) { for o in &a.wait { if m.ops[*o].seen == 0 { m.ops[*o].seen = 4; } } 3 } else if a.total.is_none() { 4 } else { 0 };
                            m.ops.push(Op { f: fi, line: e.line, t0: e.t, t1: 0, end: 0, seen, later: 0, sys, ses, who }); open = Some(m.ops.len() - 1); }
                    }
                    What::Who | What::Place => {}
                }
                accs.insert(who, a);
            }
            if f.sys > 0 { sys_before = f.names[f.sys as usize].clone(); }
            t_before = *t1;
            if f.over || x.over { close(&mut m, &mut accs, &mut open, &mut last, *t1, 3); let s = &mut m.ses[ses as usize]; s.t1 = (*t1).max(s.t0); }
        }
        if ended { close(&mut m, &mut accs, &mut open, &mut last, t_before, 3); if let Some(s) = m.ses.last_mut() { if s.t1 == 0 { s.t1 = t_before.max(s.t0); } } }
        for (who, a) in &accs { m.who[*who as usize].open = open_end(&mut m.gains, &a.led); }
        for (s, name) in by_name { if m.ses[s].who == NOBODY { if let Some(w) = m.who.iter().rposition(|w| w.name == name) { m.ses[s].who = w as u32; } } }
        m.last = me;
        m
    }
}

/// The reading. It is shared with the thread that reads.
#[derive(Default)]
struct Reading { facts: Mutex<HashMap<String, Facts>>, stop: AtomicBool, running: AtomicBool, done: AtomicU32, of: AtomicU32, seen: AtomicU64 }

#[derive(Default)]
pub struct Merits {
    read: Arc<Reading>,
    model: Model,
    stamp: u64,
    made_of: (u64, u64, bool),
    /// when Windows was asked whether the game runs, and what it said
    game: Option<(std::time::Instant, bool)>,
    /// how much of the lists before is still the same (lines, operations, sessions, Journals, names): only the rest is sent again
    same: [usize; 5],
}
static NEXT: AtomicU64 = AtomicU64::new(1);

impl Merits {
    pub fn clear(&mut self) { self.read.stop.store(true, Ordering::SeqCst); *self = Merits::default(); }
    #[cfg(test)]
    pub(super) fn model(&self) -> &Model { &self.model }
    #[cfg(test)]
    pub(super) fn settle_again(&mut self, lib: &Lib) { let e = self.made_of.2; self.settle(lib, e); }

    /// Will the newest Journal not be written any more? One without an end, silent for ten minutes, belongs to a game that runs or to one that was killed: Windows
    /// knows (asked at most every ten seconds, and only then).
    fn ended(&mut self, lib: &Lib) -> bool {
        let Some(f) = lib.files.last() else { return true };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        if now - f.t1 < 600 { return false; }
        if self.game.is_none_or(|g| g.0.elapsed().as_secs() >= 10) { self.game = Some((std::time::Instant::now(), !cfg!(test) && crate::gameproc::running())); } // (a test must not depend on the real game being open)
        !self.game.is_some_and(|g| g.1)
    }

    fn settle(&mut self, lib: &Lib, ended: bool) {
        let mut facts = lock(&self.read.facts);
        if facts.len() > lib.files.len() { let have: HashSet<&str> = lib.files.iter().map(|x| x.name.as_str()).collect(); facts.retain(|n, _| have.contains(n.as_str())); }
        let (kinds, over) = (kinds_of(lib), lib.kinds.get("Shutdown").and_then(|i| u16::try_from(i).ok()));
        // (a Journal that has such lines and is not read yet is left out for the moment)
        let all: Vec<Src> = lib.files.iter().filter(|f| f.lines > 0).filter_map(|f| {
            let x = facts.get(&f.name);
            if x.is_none() && kinds.iter().any(|k| f.count_of(*k) > 0) { return None; }
            Some(Src { name: &f.name, t0: f.t0, t1: f.t1, facts: x, cmdr: lib.cmdrs.name(f.cmdr), over: x.is_none() && over.is_some_and(|k| f.count_of(k) > 0) })
        }).collect();
        let new = Model::fold(&all, ended);
        fn same<T: PartialEq>(a: &[T], b: &[T]) -> usize { a.iter().zip(b).take_while(|(x, y)| x == y).count() }
        let old = &self.model;
        let s = [same(&old.gains, &new.gains), same(&old.ops, &new.ops), same(&old.ses, &new.ses), same(&old.files, &new.files), same(&old.names, &new.names)];
        let still = s == [new.gains.len(), new.ops.len(), new.ses.len(), new.files.len(), new.names.len()] && old.gains.len() == new.gains.len() && old.ops.len() == new.ops.len()
            && old.ses.len() == new.ses.len() && old.gaps == new.gaps && old.who == new.who && old.last == new.last;
        if still && self.stamp > 0 { return; }
        self.same = s;
        self.model = new;
        self.stamp = NEXT.fetch_add(1, Ordering::SeqCst);
    }
}

/// The kinds that matter, as this directory numbers them.
fn kinds_of(lib: &Lib) -> Vec<u16> { KINDS.iter().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect() }

impl Shared {
    fn merits_read(self: &Arc<Self>, r: &Arc<Reading>) {
        if r.running.load(Ordering::SeqCst) { return; }
        let todo: Vec<(String, u64)> = {
            let (lib, facts) = (lock(&self.lib), lock(&r.facts));
            let kinds = kinds_of(&lib);
            lib.files.iter().rev().filter(|f| kinds.iter().any(|k| f.count_of(*k) > 0)).filter_map(|f| match facts.get(&f.name).map(|x| x.size) { Some(s) if s == f.size => None, s => Some((f.name.clone(), f.size.saturating_sub(s.unwrap_or(0)))) }).collect()
        };
        if todo.is_empty() { return; }
        let todo: Vec<(String, u64, PathBuf)> = todo.into_iter().map(|(n, b)| { let p = self.path_of_name(&n); (n, b, p) }).collect();
        let one = |r: &Reading, name: &str, path: &Path| {
            let mut f = lock(&r.facts).get(name).cloned().unwrap_or_default();
            if f.read(path, &r.stop) { lock(&r.facts).insert(name.to_string(), f); }
            r.done.fetch_add(1, Ordering::SeqCst);
            r.seen.fetch_add(1, Ordering::SeqCst);
        };
        r.done.store(0, Ordering::SeqCst);
        r.of.store(todo.len() as u32, Ordering::SeqCst);
        if todo.iter().map(|x| x.1).sum::<u64>() < SMALL { for (n, _, p) in &todo { one(r, n, p); } return; }
        r.running.store(true, Ordering::SeqCst);
        let r2 = Arc::clone(r);
        let spawned = std::thread::Builder::new().name("GRAVITAS jlib merits".into()).spawn(move || {
            super::low_priority();
            let _end = crate::guard::AtEnd(|| r2.running.store(false, Ordering::SeqCst));
            for (n, _, p) in &todo { if r2.stop.load(Ordering::Relaxed) { break; } one(&r2, n, p); }
        });
        if spawned.is_err() { r.running.store(false, Ordering::SeqCst); }
    }

    /// The window's question about once a second. `stamp` = the answer it has: when nothing is new, only the progress is sent, else the lists from where they differ
    /// (`from`: lines, operations, sessions, Journals, names).
    /// A line: [Journal, line, time, gained, taken back, total, system, operation or -1, session, commander, power, why it is not sure (UNSURE, OPEN, TAKEN)].
    /// An operation: [Journal, line, start, end, how it ended, what the total says, the first merit line after it + 1, system, session, commander].
    pub fn merits_look(self: &Arc<Self>, a: &Value) -> Value {
        if !self.enabled.load(Ordering::SeqCst) { return json!({ "ok": false, "enabled": false }); }
        self.keep_up(true, false);
        let mut g = lock(&self.merits);
        let r = Arc::clone(&g.read);
        self.merits_read(&r);
        let had = g.stamp;
        {
            let lib = lock(&self.lib);
            let of = (self.rev.load(Ordering::SeqCst), r.seen.load(Ordering::SeqCst), g.ended(&lib));
            if of != g.made_of || g.stamp == 0 { g.settle(&lib, of.2); g.made_of = of; }
        }
        let knows = a.get("stamp").and_then(Value::as_u64).unwrap_or(0);
        let (files, scanning) = (lock(&self.lib).files.len(), self.scanning.load(Ordering::SeqCst));
        let p = lock(&self.prog);
        let mut v = json!({ "ok": true, "enabled": true, "stamp": g.stamp, "run": r.running.load(Ordering::SeqCst), "read": r.done.load(Ordering::SeqCst), "of": r.of.load(Ordering::SeqCst),
            "files": files, "scanning": scanning, "done": p.done, "todo": p.total, "days": self.days.load(Ordering::SeqCst) });
        if knows == g.stamp { return v; }
        let s = if knows > 0 && knows == had { g.same } else { [0; 5] };
        let m = &g.model;
        v["from"] = json!(s);
        v["lines"] = m.gains[s[0]..].iter().map(|x| json!([x.f, x.line, x.t, x.gained, x.back, x.total, x.sys, x.op, x.ses, x.who, x.pow, x.why])).collect();
        v["ops"] = m.ops[s[1]..].iter().map(|x| json!([x.f, x.line, x.t0, x.t1, x.end, x.seen, x.later, x.sys, x.ses, x.who])).collect();
        v["ses"] = m.ses[s[2]..].iter().map(|x| json!([x.f, x.t0, x.t1, x.who])).collect();
        v["names"] = json!({ "files": &m.files[s[3]..], "names": &m.names[s[4]..] });
        v["gaps"] = m.gaps.iter().map(|x| json!([x.t, x.n, x.who])).collect();
        v["who"] = m.who.iter().map(|w| json!({ "id": w.id, "name": w.name, "open": w.open, "pow": w.pow, "rank": w.rank, "total": w.total, "t": w.t, "from": w.from, "base": w.base, "logins": w.logins })).collect();
        v["last"] = json!(m.last);
        v
    }
}

pub fn look(a: &Value) -> Value { super::shared().merits_look(a) }
