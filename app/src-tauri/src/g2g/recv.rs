//! The Screen side: writes what comes into its own folder (folder.rs), byte for byte, and says how far it is.
//!  - The first copy of a Journal is written as `<name>.part` and gets its real name when it is whole. GRAVITAS takes a file that grows for news, and
//!    an evening's Journal that arrives at once is not news.
//!  - How much there is, is the length of the file itself, no second book is kept. After a power cut the end of a file may be rubbish: that is why the
//!    Game sends the SHA-256 of what is there before it goes on, and why all of it is asked for again when that does not fit.
//!  - What cannot be written is tried again for `STUCK`, then the connection ends with the reason: never "connected" with a copy that stands still. A file of ours
//!    that somebody deleted ends it with `Closed`: the two meet again at once and it is sent anew.
//!  - The copy of the old Journal goes a while AFTER the new one came: whoever reads it reads it to its end first.
use super::folder::{journal_name, only_ours, part_name, Own, ROUTE, STATUS};
use super::frame::Msg;
use super::send::{sum_from, MAX_JOURNAL};
use super::Why;
use std::fs::File;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// somebody may have a file open for a moment, a full disk stays full
const STUCK: Duration = Duration::from_secs(5);
/// how often it is looked whether our files are still there
const THERE: Duration = Duration::from_millis(250);

/// The mark while a copy is not whole yet: all of it is the past. When it is whole the mark is its length, and what comes after that byte is news.
/// (After a break the lines that were missed come in one go: nobody shall look things up, count or make a sound for them.)
pub const PAST: u64 = u64::MAX;

enum At {
    Nothing,
    /// we say how much we have (`said`: once, not again with every sign of life), the Game says where it starts
    Asked { name: String, n: u64, said: bool },
    Writing { name: String, file: File, n: u64, part: bool, whole: bool },
}

pub struct Sink {
    own: Own,
    gen: u32,
    at: At,
    status: Option<Vec<u8>>,
    route: Option<Vec<u8>>,
    /// say "I have" at the next chance
    owe: bool,
    old_until: Option<Instant>,
    /// since when something cannot be written
    stuck: Option<Instant>,
    looked: Option<Instant>,
    /// the lengths of Status.json and NavRoute.json as we wrote them
    wrote: [Option<u64>; 2],
    keep_old: Duration,
    fresh: Arc<AtomicU64>,
    pub running: Option<bool>,
    pub size: u64,
}

impl Sink {
    pub fn new(own: Own, keep_old: Duration, fresh: Arc<AtomicU64>) -> Sink {
        fresh.store(PAST, Ordering::SeqCst); // (before the first byte of this connection is written)
        Sink { own, gen: 0, at: At::Nothing, status: None, route: None, owe: false, old_until: None, stuck: None, looked: None, wrote: [None; 2], keep_old, fresh, running: None, size: 0 }
    }

    pub fn file(&self) -> Option<&str> { match &self.at { At::Asked { name, .. } | At::Writing { name, .. } => Some(name), At::Nothing => None } }
    pub fn have(&self) -> u64 { match &self.at { At::Asked { n, .. } | At::Writing { n, .. } => *n, At::Nothing => 0 } }

    pub fn take(&mut self, m: Msg, now: Instant) -> Result<(), Why> {
        match m {
            Msg::Offer { gen, size, name } => {
                if gen <= self.gen || !journal_name(&name) || size > MAX_JOURNAL { return Err(Why::Junk); }
                self.gen = gen;
                self.size = size;
                self.fresh.store(PAST, Ordering::SeqCst);
                // parts of other Journals are of no use any more
                for n in self.own.journals() { if n.ends_with(".part") && n != part_name(&name) { self.own.remove(&n); } }
                let n = self.own.len(&name).or_else(|| self.own.len(&part_name(&name))).unwrap_or(0);
                self.at = At::Asked { name, n, said: false };
                self.owe = true;
            }
            Msg::Start { gen, from, sum } => {
                if gen != self.gen { return Err(Why::Junk); }
                let At::Asked { name, n, .. } = std::mem::replace(&mut self.at, At::Nothing) else { return Err(Why::Junk) };
                let part = self.own.len(&name).is_none();
                if from == 0 {
                    let file = self.own.create(&part_name(&name))?;
                    self.at = At::Writing { name, file, n: 0, part: true, whole: false };
                } else if from == n {
                    let there = if part { part_name(&name) } else { name.clone() };
                    if sum_from(self.own.read(&there)?, n) == Some(sum) && self.own.len(&there) == Some(n) {
                        let file = self.own.append(&there)?;
                        self.at = At::Writing { name, file, n, part, whole: false };
                    } else {
                        self.at = At::Asked { name, n: 0, said: false };
                    }
                } else { return Err(Why::Junk); }
                self.owe = true;
            }
            Msg::Data(d) => match &mut self.at {
                At::Writing { file, n, .. } => {
                    if *n + d.len() as u64 > MAX_JOURNAL { return Err(Why::Junk); }
                    if !only_ours(file) { return Err(self.gone()); }
                    file.write_all(&d).map_err(|_| Why::Disk)?;
                    *n += d.len() as u64;
                    self.size = self.size.max(*n);
                    self.owe = true;
                }
                // (sent before the Game heard that we want all of it again)
                At::Asked { .. } => {}
                At::Nothing => return Err(Why::Junk),
            },
            Msg::UpToDate => {
                match &mut self.at { At::Writing { whole, n, .. } => { *whole = true; self.fresh.store(*n, Ordering::SeqCst); } At::Asked { .. } => {}, At::Nothing => return Err(Why::Junk) }
                self.name_it(now);
            }
            Msg::Status(d) => { self.status = Some(d); self.small()?; }
            Msg::Route(d) => { self.route = Some(d); self.small()?; }
            Msg::Running(b) => { self.running = Some(b); self.owe = true; }
            _ => return Err(Why::Junk),
        }
        Ok(())
    }

    /// The whole first copy gets its real name. When Windows says no for a moment (somebody has the file open), it is tried again at the next tick.
    fn name_it(&mut self, now: Instant) {
        if let At::Writing { name, part: part @ true, whole: true, .. } = &mut self.at {
            if self.own.rename(&part_name(name), name).is_ok() { *part = false; }
        }
        if let At::Writing { name, part: false, .. } = &self.at {
            if self.old_until.is_none() && self.own.journals().iter().any(|n| n != name) { self.old_until = Some(now + self.keep_old); }
        }
    }

    /// Status.json and NavRoute.json: beside it first, then in its place, so a reader never sees half of one.
    fn small(&mut self) -> Result<(), Why> {
        for (i, what, name, tmp) in [(0, &mut self.status, STATUS, "Status.json.tmp"), (1, &mut self.route, ROUTE, "NavRoute.json.tmp")] {
            let Some(d) = what else { continue };
            let done = self.own.create(tmp).and_then(|mut f| f.write_all(d).map_err(|_| Why::Disk)).and_then(|_| self.own.rename(tmp, name));
            match done { Ok(()) => { self.wrote[i] = Some(d.len() as u64); *what = None; } Err(Why::Folder) => return Err(Why::Folder), Err(_) => {} }
        }
        Ok(())
    }

    /// One of our files is not the one we wrote any more: something else lies there (`Folder`), or it was deleted (`Closed`, it is sent again).
    fn gone(&self) -> Why {
        if let At::Writing { name, part, .. } = &self.at {
            if let Err(w) = self.own.has(&if *part { part_name(name) } else { name.clone() }) { return w; }
        }
        Why::Closed
    }
    fn there(&self) -> Result<(), Why> {
        if let At::Writing { name, n, part, file, .. } = &self.at {
            let name = if *part { part_name(name) } else { name.clone() };
            if !only_ours(file) || !self.own.has(&name)? || self.own.len(&name) != Some(*n) { return Err(self.gone()); }
        }
        for (i, name) in [STATUS, ROUTE].into_iter().enumerate() {
            if let Some(n) = self.wrote[i] { if !self.own.has(name)? || self.own.len(name) != Some(n) { return Err(Why::Closed); } }
        }
        Ok(())
    }

    /// Every now and then: what did not work at once, and the old copies.
    pub fn tick(&mut self, now: Instant) -> Result<(), Why> {
        self.small()?;
        if matches!(self.at, At::Writing { part: true, whole: true, .. }) { self.name_it(now); }
        if self.looked.map_or(true, |t| now.duration_since(t) >= THERE) { self.looked = Some(now); self.there()?; }
        let waits = self.status.is_some() || self.route.is_some() || matches!(self.at, At::Writing { part: true, whole: true, .. });
        if !waits { self.stuck = None; } else if now.duration_since(*self.stuck.get_or_insert(now)) >= STUCK { return Err(Why::Disk); }
        if self.old_until.is_some_and(|t| now >= t) {
            self.old_until = None;
            if let At::Writing { name, part: false, .. } = &self.at {
                for n in self.own.journals() { if n != *name { self.own.remove(&n); } }
            }
        }
        Ok(())
    }

    /// "I have up to byte N", once for everything that came in one go.
    pub fn answer(&mut self) -> Option<Msg> {
        if !std::mem::take(&mut self.owe) { return None; }
        if let At::Asked { said, .. } = &mut self.at { if std::mem::replace(said, true) { return None; } }
        Some(Msg::Have { gen: self.gen, n: self.have() })
    }
}
