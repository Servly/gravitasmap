//! Which Journals Claims (claims.rs) and Bonds (bonds.rs) have read, and which they still have to read.
//!
//! The newest Journal belongs to the live feed (journal::Tail): its lines are `now`. Every Journal before it is a `Page`: its lines, read from the disk on a thread of
//! its own. When the game makes a newer Journal, the one before it becomes a page too. That page starts with the live lines the app has seen of it, and they stay
//! until the Journal has really been read from the disk (with any Journal in between, when nobody was looking): then the page is replaced in one step. So no line is
//! ever counted twice, and none is lost, whatever the live feed missed and whoever holds the file. The figure is the one a fresh start of the app would give.
//!
//! The game's files are only opened for reading.
use serde_json::Value;
use memchr::{memchr_iter, memrchr};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Whose Journals: (CMDR, legacy game). Legacy and Odyssey Journals of one CMDR are different money.
pub type Who = (Option<String>, Option<bool>);

/// A reading that ended without an answer (its thread stopped, the folder could not be listed) is started again so many times in all, after 1, 2, 4 and 8 s.
/// After that only now and then: 5, 10, 20, 40 ... minutes later, and with the game's next new Journal.
const TRIES: u32 = 5;
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 30 } else { 1000 });
const SELDOM: Duration = Duration::from_millis(if cfg!(test) { 1_500 } else { 300_000 });
/// A Journal another program holds for a moment is tried again after this pause, so many times for one whole reading (3 s).
const PATIENCE: u32 = 6;
const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 25 } else { 500 });
/// One that stays held is tried again later, for as long as it is held: after 5, 10, 20, 40, 80, 160 and then every 320 s. Only that Journal is opened for it.
const LATER: Duration = Duration::from_millis(if cfg!(test) { 40 } else { 5000 });

/// The Journals' order: by the time in their name (journal::name_key), never by the time Windows gives them.
type Key = (String, String);
fn key(p: &Path) -> Key {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (crate::journal::name_key(&n), n)
}

pub fn is_legacy(gameversion: &str) -> bool {
    matches!(gameversion.split('.').next().unwrap_or(""), "1" | "2" | "3")
}

fn say(kind: &str, text: &str) {
    #[cfg(test)]
    SAID.lock().unwrap().push(format!("{kind}: {text}"));
    crate::store::log(&format!("{kind}: {text}"));
}
#[cfg(test)]
pub static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The start of the game a Journal belongs to: a long evening goes on in a second Journal, the same name with .02.
pub fn same_start(a: &Path, b: &Path) -> bool {
    start_of(&key(a)) == start_of(&key(b))
}
fn start_of(k: &Key) -> &str {
    k.0.split('.').next().unwrap_or("")
}

/// Another program holds this Journal (or Windows does not let us open it).
fn held(p: &Path) -> bool {
    File::open(p).is_err_and(|e| e.kind() != io::ErrorKind::NotFound)
}

/// The name in a line that says who plays ("" in any other line).
pub fn name_in(e: &Value) -> &str {
    let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    match s("event") {
        "Commander" | "LoadGame" if s("Name").is_empty() => s("Commander"),
        "Commander" | "LoadGame" => s("Name"),
        _ => "",
    }
}

/// A Journal that names a CMDR and has no first line that can be read counts as one of today's game.
pub fn who_is(name: Option<String>, legacy: Option<bool>) -> Who {
    let legacy = if name.is_some() { Some(legacy.unwrap_or(false)) } else { legacy };
    (name, legacy)
}

/// What one reading has to cover: the Journals from `from` (None: from the first one) up to `upto`, `upto` itself left out (the live feed has it), and those in `again`.
pub struct Ask {
    pub kind: &'static str,
    pub folder: PathBuf,
    pub from: Option<PathBuf>,
    pub upto: PathBuf,
    /// Journals before `from` that could not be read the last time
    pub again: Vec<PathBuf>,
    /// nothing but `again` is left to read: no waiting for a Journal that is still held, and nothing in the log
    pub quiet: bool,
    /// who is playing, when it is known (else the reading finds it out)
    pub mine: Option<Who>,
}

impl Ask {
    /// The Journals to read, oldest first. A folder that cannot be listed is a reading that failed, not an empty folder: `upto` is always in the list.
    pub fn files(&self) -> Result<Vec<PathBuf>, String> {
        let (from, upto) = (self.from.as_deref().map(key), key(&self.upto));
        let mut all = crate::journal::journal_files(&self.folder);
        if !all.iter().any(|p| key(p) == upto) {
            return Err("the folder could not be listed".into());
        }
        all.retain(|p| {
            let k = key(p);
            k < upto && (from.as_ref().is_none_or(|f| k >= *f) || self.again.contains(p))
        });
        Ok(all)
    }
}

/// One Journal before the newest one.
pub struct Page {
    pub path: PathBuf,
    /// its place in the order (made once, by the thread that reads: there can be thousands of pages, and the live loop puts them in order)
    key: Key,
    /// whose it is, as far as it says so
    pub who: Who,
    /// the lines that matter (none when it is another CMDR's)
    pub lines: Vec<Value>,
    /// read from the disk, to its end. Else `lines` is what the live feed saw of it, and it is still to be read.
    pub done: bool,
    /// a new start of the game (not the .02 of the one before it): nobody is in a wing there yet
    pub fresh: bool,
}

impl Page {
    /// A Journal that is still to be read, with nothing known of it.
    pub fn new(path: &Path) -> Page {
        Page { path: path.to_path_buf(), key: key(path), who: (None, None), lines: Vec::new(), done: false, fresh: true }
    }
    /// ...and one that was read.
    pub fn read(path: &Path, who: Who, lines: Vec<Value>) -> Page {
        Page { who, lines, done: true, ..Page::new(path) }
    }
}

/// What a reading found.
#[derive(Default)]
pub struct Got {
    /// one for every Journal it looked at, oldest first; not `done`: it could not be read
    pub pages: Vec<Page>,
    /// the Journal of the last death, when that is where the reading stopped: no older one matters any more (but for the same start's own wing lines)
    pub died_in: Option<PathBuf>,
    /// whose lines were taken (None: no Journal named a CMDR)
    pub who: Option<Who>,
    /// who `upto` says is playing
    pub newest: Who,
}

pub type Reader = fn(&Ask) -> Result<Got, String>;

/// What became of one Journal of a reading.
pub enum Seen<T> {
    Read(T),
    /// another program holds it: it is tried again later
    Held,
    /// deleted since the folder was listed
    Gone,
}

/// Opens the Journals of one reading. A file that another program holds is tried again for a while; if it stays so, it is left for later and gravitas.log says it.
pub struct Disk {
    kind: &'static str,
    patience: u32,
    quiet: bool,
    missed: Vec<String>,
}

impl Disk {
    pub fn new(kind: &'static str, quiet: bool) -> Disk {
        Disk { kind, patience: if quiet { 0 } else { PATIENCE }, quiet, missed: Vec::new() }
    }

    /// Err: the folder itself is away, the whole reading is worth nothing.
    pub fn read<T>(&mut self, p: &Path, mut f: impl FnMut(&Path) -> io::Result<T>) -> Result<Seen<T>, String> {
        let mut gone = false;
        loop {
            match f(p) {
                Ok(v) => return Ok(Seen::Read(v)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if gone {
                        return Ok(Seen::Gone);
                    }
                    if let Some(d) = p.parent() {
                        std::fs::read_dir(d).map_err(|e| format!("the folder went away, {e}"))?;
                    }
                    gone = true; // (the folder is there: looked at once more, it may have come back this moment)
                }
                Err(e) if self.patience == 0 => {
                    self.missed.push(format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy()));
                    return Ok(Seen::Held);
                }
                Err(_) => {
                    self.patience -= 1;
                    std::thread::sleep(PAUSE);
                }
            }
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        if let Some(first) = self.missed.first().filter(|_| !self.quiet) {
            say(self.kind, &format!("{} Journals could not be read and are left out until they can be ({first})", self.missed.len()));
        }
    }
}

/// a Journal is read in pieces of this size, never whole into memory
const PIECE: usize = 256 * 1024;
/// a Journal says whose it is in its first lines, or not at all
pub const HEAD_LINES: usize = 40;

/// Reads one Journal once, from its first byte to its last, in pieces. `head` gets its first HEAD_LINES lines and says whether the rest is wanted; `body` gets everything,
/// first lines too, in pieces that end with a line (the last one may lack its newline). `buf` is used again from file to file.
pub fn read_pieces(p: &Path, buf: &mut Vec<u8>, head: impl FnOnce(&[u8]) -> bool, mut body: impl FnMut(&[u8])) -> io::Result<()> {
    let mut f = File::open(p)?;
    if f.metadata()?.len() > crate::journal::MAX_JOURNAL_BYTES {
        return Ok(());
    }
    if buf.len() < PIECE {
        buf.resize(PIECE, 0);
    }
    let mut head = Some(head);
    let mut n = 0; // (how much of `buf` is filled)
    loop {
        if n == buf.len() {
            buf.resize(n * 2, 0); // (a line, or a head, longer than the buffer)
        }
        let got = f.read(&mut buf[n..])?;
        n += got;
        if head.is_some() {
            if got > 0 && memchr_iter(b'\n', &buf[..n]).nth(HEAD_LINES - 1).is_none() {
                continue;
            }
            if !head.take().is_some_and(|h| h(&buf[..n])) {
                return Ok(());
            }
        }
        // whole lines only: the start of the next one waits for its end
        let end = if got == 0 { n } else { memrchr(b'\n', &buf[..n]).map_or(0, |i| i + 1) };
        if end > 0 {
            body(&buf[..end]);
            buf.copy_within(end..n, 0);
            n -= end;
        }
        if got == 0 {
            return Ok(());
        }
    }
}

struct Job {
    folder: PathBuf,
    kind: &'static str,
    read: Reader,
}

/// What the thread sends: None when every Journal it was sent for is still held.
type Answer = Result<Option<(Ask, Got)>, String>;

#[derive(Default)]
pub struct Past {
    /// the Journals before the newest one, oldest first
    pages: Vec<Page>,
    /// the first reading is done: the pages are all there is
    ready: bool,
    /// the lines the live feed brought from the newest Journal
    pub now: Vec<Value>,
    newest: Option<PathBuf>,
    /// every Journal before this one has been looked at
    asked: Option<PathBuf>,
    /// whose lines the pages hold (or are to be read for)
    who: Option<Who>,
    /// what the newest Journal's own live lines said: its game version, and who is playing
    legacy: Option<bool>,
    named: Option<Who>,
    job: Option<Job>,
    rx: Option<Receiver<Answer>>,
    /// the reading that is running answers a question that is no longer asked
    stale: bool,
    /// readings in a row that ended without an answer, and whether TRIES of them were not enough
    tries: u32,
    failing: bool,
    /// how many times in a row a Journal could not be read because it is held (0: none is)
    waits: u32,
    again: Option<Instant>,
}

impl Past {
    /// Told at every look which Journal is the newest one, BEFORE its lines are handed on. True: the lines changed.
    pub fn start(&mut self, folder: Option<&Path>, newest: Option<&Path>, kind: &'static str, read: Reader) -> bool {
        let (Some(folder), Some(newest)) = (folder, newest) else {
            // no game folder, or no Journal in it yet: nothing older to read, only what comes from now on (the reading starts when there is a Journal)
            if self.ready || self.job.is_some() {
                return false;
            }
            self.ready = true;
            return true;
        };
        let same_folder = self.job.as_ref().map(|j| j.folder == folder);
        if same_folder == Some(true) && self.newest.as_deref() == Some(newest) {
            return false;
        }
        let left = self.newest.replace(newest.to_path_buf());
        match (same_folder, left) {
            (Some(true), Some(left)) if key(newest) > key(&left) => {
                // the Journal that was the newest one: the app's own lines of it count until it is read from the disk
                let who = self.named.take().unwrap_or((None, self.legacy));
                self.pages.push(Page { who, lines: std::mem::take(&mut self.now), ..Page::new(&left) });
                self.quick();
            }
            (None, _) => self.ready = false, // (lines handed on before this first call are the newest Journal's own)
            _ => {
                // another folder, or the newest Journal went away: from the beginning
                self.now.clear();
                self.named = None;
                self.forget(None);
            }
        }
        self.legacy = self.legacy.filter(|_| same_folder.is_none()); // (the new Journal says itself who plays, in what game)
        if same_folder != Some(true) {
            self.job = Some(Job { folder: folder.to_path_buf(), kind, read });
        }
        self.order();
        self.step();
        true
    }

    /// The pages' lines and then the newest Journal's: (a new start of the game, the lines).
    pub fn parts(&self) -> impl Iterator<Item = (bool, &[Value])> + '_ {
        let last = (self.now_is_fresh(), self.now.as_slice());
        self.pages.iter().map(|p| (p.fresh, p.lines.as_slice())).chain(std::iter::once(last))
    }

    /// The newest Journal is a new start of the game, not the .02 of the page before it.
    pub fn now_is_fresh(&self) -> bool {
        !matches!((self.pages.last(), &self.newest), (Some(p), Some(n)) if same_start(&p.path, n))
    }

    /// The older Journals have been read once (or there are none).
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// They are being read, or will be in a moment. False too when it did not work TRIES times: then nobody waits for them any more.
    pub fn reading(&self) -> bool {
        self.job.is_some() && !self.ready && !self.failing
    }

    /// Takes what the reading found, once it has found it, and starts the next one when there is one to do. True: the lines changed.
    pub fn step(&mut self) -> bool {
        let mut changed = false;
        let answer = self.rx.as_ref().map(|rx| rx.try_recv());
        if !matches!(answer, None | Some(Err(TryRecvError::Empty))) {
            self.rx = None;
            if !std::mem::take(&mut self.stale) {
                match answer {
                    Some(Ok(Ok(Some((ask, got))))) => {
                        self.apply(ask, got);
                        changed = true;
                    }
                    Some(Ok(Ok(None))) => self.wait_for_held(),
                    Some(Ok(Err(why))) => changed = self.failed(&why),
                    _ => changed = self.failed("its thread stopped"), // (a panic: its own line is in the log too)
                }
            }
        }
        self.launch();
        changed
    }

    fn launch(&mut self) {
        let (Some(job), Some(upto)) = (&self.job, &self.newest) else { return };
        let more = self.asked.as_ref() != Some(upto);
        if self.rx.is_some() || !(more || self.waits > 0) || self.again.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let from = self.asked.as_deref().map(key);
        let again: Vec<PathBuf> = self.pages.iter().filter(|p| !p.done && from.as_ref().is_some_and(|f| p.key < *f)).map(|p| p.path.clone()).collect();
        let mine = self.named.clone().or_else(|| self.who.clone());
        let ask = Ask { kind: job.kind, folder: job.folder.clone(), from: self.asked.clone(), upto: upto.clone(), again, quiet: !more, mine };
        let read = job.read;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        // (a thread that cannot be started drops `tx`: it counts as a reading that ended without an answer)
        std::thread::Builder::new()
            .name(format!("GRAVITAS {}", job.kind))
            .spawn(move || {
                let r = if ask.quiet && ask.again.iter().all(|p| held(p)) { Ok(None) } else { read(&ask).map(|got| Some((ask, got))) };
                let _ = tx.send(r);
            })
            .ok();
    }

    /// Something new has to be read: at once, and with all the tries.
    fn quick(&mut self) {
        (self.tries, self.waits, self.again) = (0, 0, None);
    }

    /// True: this was the last of the quick tries.
    fn failed(&mut self, why: &str) -> bool {
        let kind = self.job.as_ref().map(|j| j.kind).unwrap_or("");
        self.tries += 1;
        let (wait, first) = if self.tries < TRIES {
            (AGAIN * (1 << (self.tries - 1)), false)
        } else {
            (SELDOM * (1 << (self.tries - TRIES).min(10)), !std::mem::replace(&mut self.failing, true))
        };
        self.again = Some(Instant::now() + wait);
        say(kind, &format!("reading the older Journals ended without an answer ({why}), try {}, again in {} s", self.tries, wait.as_secs()));
        first
    }

    fn wait_for_held(&mut self) {
        self.again = Some(Instant::now() + LATER * (1 << self.waits.min(6)));
        self.waits += 1;
    }

    fn apply(&mut self, ask: Ask, got: Got) {
        let upto = key(&ask.upto);
        let was_held = self.waits > 0;
        let mut new: Vec<Page> = Vec::new();
        let mut held: Vec<Key> = Vec::new(); // (in order, as the pages are)
        for p in got.pages {
            if !p.done {
                held.push(p.key.clone());
            }
            match self.pages.binary_search_by(|q| q.key.cmp(&p.key)) {
                Ok(i) if p.done => self.pages[i] = p,
                Ok(_) => {} // (could not be read: what the app saw of it stays)
                Err(_) => new.push(p),
            }
        }
        // the others stay, but one that was still to be read: its Journal was deleted, or a later death made it worth nothing
        let died_in = got.died_in.as_deref().map(key);
        self.pages.extend(new);
        self.pages.retain(|p| (p.done || p.key >= upto || held.binary_search(&p.key).is_ok()) && died_in.as_ref().is_none_or(|d| p.key >= *d || start_of(&p.key) == start_of(d)));
        self.order();
        // who plays: the newest Journal that names somebody
        let name = |w: &Who| w.0.is_some().then(|| w.clone());
        let whose = self.named.clone().or_else(|| name(&got.newest)).or_else(|| self.pages.iter().rev().find_map(|p| name(&p.who)));
        let other = |w: &Who| w.0.is_some() && whose.as_ref().is_some_and(|m| m != w);
        if got.who.as_ref().is_some_and(other) || self.pages.iter().any(|p| !p.lines.is_empty() && other(&p.who)) {
            self.forget(whose); // (somebody else than these lines were taken for: read again, for the one who does)
            return;
        }
        self.who = whose.or(got.who);
        self.ready = true;
        self.failing = false;
        self.asked = Some(ask.upto);
        self.tries = 0;
        self.again = None;
        if held.is_empty() {
            if was_held {
                say(ask.kind, "the Journals that could not be read before are read now");
            }
            self.waits = 0;
        } else if self.asked == self.newest {
            self.wait_for_held();
        }
    }

    /// The pages in order, each with whether it is a new start of the game.
    fn order(&mut self) {
        self.pages.sort_by(|a, b| a.key.cmp(&b.key));
        for i in 0..self.pages.len() {
            self.pages[i].fresh = i == 0 || start_of(&self.pages[i - 1].key) != start_of(&self.pages[i].key);
        }
    }

    /// Everything is read again from the first Journal, for `who`. Only the newest Journal's own live lines stay, and those the app saw of a Journal of `who` that is not
    /// read from the disk yet.
    fn forget(&mut self, who: Option<Who>) {
        self.pages.retain(|p| !p.done && who.as_ref() == Some(&p.who));
        self.who = who;
        self.ready = false;
        self.failing = false;
        self.asked = None;
        self.stale = self.rx.is_some();
        self.order();
        self.quick();
    }

    /// Every live line, before it is kept: who is playing. True: it is somebody else than the older lines were read for, and they are read again.
    pub fn note(&mut self, e: &Value) -> bool {
        if e.get("event").and_then(Value::as_str) == Some("Fileheader") {
            self.legacy = Some(is_legacy(e.get("gameversion").and_then(Value::as_str).unwrap_or("")));
            return false;
        }
        let name = name_in(e);
        if name.is_empty() {
            return false;
        }
        let who = Some(who_is(Some(name.to_string()), self.legacy));
        if self.named == who {
            return false;
        }
        self.named = who.clone();
        if self.who.is_none() || self.who == who {
            self.who = who;
            return false;
        }
        self.forget(who);
        self.launch();
        true
    }

    /// Tests: nothing left to read that can be read.
    #[cfg(test)]
    pub fn settled(&self) -> bool {
        self.job.is_none() || (self.rx.is_none() && (self.tries >= TRIES || (self.asked == self.newest && self.pages.iter().all(|p| p.done || held(&p.path)))))
    }
}

#[cfg(test)]
#[path = "older_tests.rs"]
mod tests;
