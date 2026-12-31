//! The Game side: looks at the game's files and says what is new. READ ONLY: this file opens with `File::open` and nothing else, for one read at a time,
//! and closes at once. Rust's plain open shares read, write and delete with everybody, so the game is never in the way of it or it in the way of the game.
//!
//! It is asked for the next message only when the last one has left (`Link::idle_out`). So a slow tablet costs no memory: what it has not taken yet is
//! simply not read yet, the place in the file is the queue.
use super::frame::{Msg, CHUNK, MAX_JSON};
use super::Why;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// how often a look at the folder for a new Journal is taken (a look at the folder's own time, the list is read only when that changed)
const NEW_JOURNAL: Duration = Duration::from_secs(1);
/// and without any sign of a change (a disk that keeps no folder times)
const NEW_JOURNAL_ANYWAY: Duration = Duration::from_secs(15);
const ROUTE_LOOK: Duration = Duration::from_secs(1);
/// a file that is no whole JSON is looked at again this often before it is left alone (the game was in the middle of writing it)
const TRIES: u32 = 25;
/// the same limit as journal.rs: a bigger file is no Journal
pub const MAX_JOURNAL: u64 = 400 * 1024 * 1024;

type Stamp = (Option<SystemTime>, u64);
fn stamp(p: &Path) -> Option<Stamp> { fs::metadata(p).ok().map(|m| (m.modified().ok(), m.len())) }

/// The newest Journal by its name, not by its time (as journal.rs does it, which this file may not use while it is compiled outside the app).
pub fn newest(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.filter_map(|e| {
        let n = e.ok()?.file_name().into_string().ok()?;
        super::folder::journal_name(&n).then(|| (order(&n), n))
    }).max().map(|(_, n)| dir.join(n))
}
fn order(n: &str) -> String {
    let mid = &n["Journal.".len()..n.len() - ".log".len()];
    let (stamp, part) = mid.split_once('.').unwrap_or((mid, ""));
    let d: String = stamp.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("{}{d}.{part}", if d.len() == 12 { "20" } else { "" })
}

/// Status.json or NavRoute.json: only the newest matters, the ones in between may be skipped.
struct Latest {
    path: PathBuf,
    seen: Option<Stamp>,
    last: Vec<u8>,
    tries: u32,
    every: Duration,
    looked: Option<Instant>,
}

impl Latest {
    fn new(path: PathBuf, every: Duration) -> Latest { Latest { path, seen: None, last: Vec::new(), tries: 0, every, looked: None } }
    fn look(&mut self, now: Instant) -> Option<Vec<u8>> {
        if self.looked.is_some_and(|t| now.duration_since(t) < self.every) { return None; }
        self.looked = Some(now);
        let st = stamp(&self.path)?;
        if self.seen == Some(st) { return None; }
        let mut b = Vec::new();
        if st.1 <= MAX_JSON as u64 {
            fs::File::open(&self.path).ok()?.take(MAX_JSON as u64 + 1).read_to_end(&mut b).ok()?;
        }
        let whole = !b.is_empty() && b.len() <= MAX_JSON && serde_json::from_slice::<serde::de::IgnoredAny>(&b).is_ok();
        if !whole {
            self.tries += 1;
            if self.tries >= TRIES || st.1 > MAX_JSON as u64 { self.seen = Some(st); self.tries = 0; }
            return None;
        }
        self.seen = Some(st);
        self.tries = 0;
        if b == self.last { return None; }
        self.last = b.clone();
        Some(b)
    }
}

struct Cur {
    path: PathBuf,
    name: String,
    /// None: offered, the answer is not here yet
    from: Option<u64>,
    pos: u64,
    told: bool,
}

pub struct Source {
    dir: PathBuf,
    gen: u32,
    cur: Option<Cur>,
    /// a newer Journal was seen: the old one is read to its end once more first
    next: Option<PathBuf>,
    dir_seen: Option<Stamp>,
    looked: Option<Instant>,
    listed: Option<Instant>,
    status: Latest,
    route: Latest,
    running: Option<bool>,
    said: Option<Instant>,
    alive: Duration,
    /// the last "I have up to byte N", and of which file
    pub have: u64,
    buf: Vec<u8>,
}

impl Source {
    /// `alive`: the sign of life is given this often, whatever else is said.
    pub fn new(dir: &Path, tick: Duration, alive: Duration) -> Source {
        Source {
            dir: dir.to_path_buf(), gen: 0, cur: None, next: None, dir_seen: None, looked: None, listed: None,
            // (a tick is a wait of about this long: asked for a little less, so that every tick may look)
            status: Latest::new(dir.join(super::folder::STATUS), tick / 2), route: Latest::new(dir.join(super::folder::ROUTE), ROUTE_LOOK),
            running: None, said: None, alive, have: 0, buf: Vec::new(),
        }
    }

    pub fn file(&self) -> Option<&str> { self.cur.as_ref().map(|c| c.name.as_str()) }
    pub fn pos(&self) -> u64 { self.cur.as_ref().map_or(0, |c| c.pos) }

    fn find(&mut self, now: Instant) {
        if self.looked.is_some_and(|t| now.duration_since(t) < NEW_JOURNAL) { return; }
        self.looked = Some(now);
        let st = stamp(&self.dir);
        if st == self.dir_seen && st.is_some() && self.listed.is_some_and(|t| now.duration_since(t) < NEW_JOURNAL_ANYWAY) { return; }
        self.dir_seen = st;
        self.listed = Some(now);
        let n = newest(&self.dir).filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= MAX_JOURNAL));
        self.next = n.filter(|n| self.cur.as_ref().map_or(true, |c| c.path != *n));
    }

    fn offer(&mut self, path: PathBuf) -> Option<Msg> {
        let name = path.file_name()?.to_str()?.to_string();
        let size = fs::metadata(&path).ok()?.len();
        self.gen += 1;
        self.have = 0;
        self.cur = Some(Cur { path, name: name.clone(), from: None, pos: 0, told: false });
        Some(Msg::Offer { gen: self.gen, size, name })
    }

    /// The next thing to say, or None when there is nothing new.
    pub fn next(&mut self, now: Instant, running: bool) -> Option<Msg> {
        let m = self.pick(now, running);
        // (only this one counts: the Screen answers it, a Status it does not answer, and without an answer the Game would think it is gone)
        if matches!(m, Some(Msg::Running(_))) { self.said = Some(now); }
        m
    }

    fn pick(&mut self, now: Instant, running: bool) -> Option<Msg> {
        if self.running != Some(running) || self.said.map_or(true, |t| now.duration_since(t) >= self.alive) {
            self.running = Some(running);
            return Some(Msg::Running(running));
        }
        if let Some(b) = self.status.look(now) { return Some(Msg::Status(b)); }
        if let Some(b) = self.route.look(now) { return Some(Msg::Route(b)); }
        // what was already known BEFORE this look: the file behind it is read to its end first, see below
        let next = self.next.clone();
        self.find(now);
        let Some(c) = &mut self.cur else {
            let n = self.next.take()?;
            return self.offer(n);
        };
        if c.from.is_none() { return None; }
        let len = fs::metadata(&c.path).map(|m| m.len()).ok();
        match len {
            // shorter than what we read: it is another file now
            Some(l) if l < c.pos => { let p = c.path.clone(); return self.offer(p); }
            Some(l) if l > c.pos && l <= MAX_JOURNAL => {
                self.buf.clear();
                let got = fs::File::open(&c.path).and_then(|mut f| { f.seek(SeekFrom::Start(c.pos))?; f.take(CHUNK as u64).read_to_end(&mut self.buf) });
                if let Ok(n) = got { if n > 0 { c.pos += n as u64; return Some(Msg::Data(self.buf.clone())); } }
                return None;
            }
            _ => {}
        }
        if !c.told { c.told = true; return Some(Msg::UpToDate); }
        // at the end of the old one, and the new one was there before we looked at that end: nothing more is coming in the old one
        if next.is_some() && next == self.next { self.next = None; return self.offer(next?); }
        None
    }

    /// "I have up to byte N". The answer, if it asks for one.
    pub fn have(&mut self, gen: u32, n: u64) -> Result<Option<Msg>, Why> {
        let cur_gen = self.gen;
        let Some(c) = &mut self.cur else { return if gen == 0 { Ok(None) } else { Err(Why::Junk) } };
        if gen > cur_gen { return Err(Why::Junk); }
        if gen < cur_gen { return Ok(None); }
        match c.from {
            Some(from) if n >= from => {
                if n > c.pos { return Err(Why::Junk); }
                self.have = n;
                return Ok(None);
            }
            // less than where we started: the bytes it has are not ours, all of it again
            Some(from) if from > 0 && n == 0 => {}
            Some(_) => return Err(Why::Junk),
            None => {}
        }
        let first = c.from.is_none();
        let sum = if first && n > 0 { sum_of(&c.path, n) } else { None };
        let from = if sum.is_some() { n } else { 0 };
        c.from = Some(from);
        c.pos = from;
        c.told = false;
        self.have = from;
        Ok(Some(Msg::Start { gen, from, sum: sum.unwrap_or_else(|| Sha256::digest(b"").into()) }))
    }
}

/// SHA-256 of the first `n` bytes. None when the file has less.
pub fn sum_of(p: &Path, n: u64) -> Option<[u8; 32]> { sum_from(fs::File::open(p).ok()?, n) }
pub fn sum_from(f: fs::File, n: u64) -> Option<[u8; 32]> {
    let mut f = f.take(n);
    let mut h = Sha256::new();
    let mut b = vec![0u8; CHUNK];
    let mut left = n;
    while left > 0 {
        let k = f.read(&mut b).ok()?;
        if k == 0 { return None; }
        h.update(&b[..k]);
        left -= k as u64;
    }
    Some(h.finalize().into())
}
