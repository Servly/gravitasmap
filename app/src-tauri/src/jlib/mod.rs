//! The Journal library (Detailed Logbook): every Journal file the game kept, as one archive you can ask questions.
//! The game's files stay the truth. They are only READ (opened for reading, never written, renamed, moved, locked or deleted). The app keeps a small
//! card index in memory and reads a file again only when a question or the reading room needs its lines. Nothing is written to disk and nothing leaves
//! this PC. Nothing runs until the Detailed Logbook page is opened, and nothing runs while it is hidden (the window stops asking).
//! Parts: lines.rs (reading a file by lines), dir.rs (the directory: one record per file), ask.rs (questions), vol.rs (one opened file).
//! Cost design: the directory is built once (background thread, low priority, newest files first, the window can use what is ready), a changed or new
//! file is read again on a later look (size and modified time), a question reads only the files the directory cannot rule out, the volumes opened in
//! the reading room are kept in a 32 MB cache that is dropped when the page has been hidden for a while (`idle`).
mod ask;
mod dir;
mod lines;
mod pick;
mod vol;
#[cfg(test)]
mod tests;

use dir::{scan_file, scan_from, Lib};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// a look at the folder is repeated at most this often while the page is shown
const LOOK_EVERY: Duration = Duration::from_secs(4);
/// while the directory is being built, the whole directory is sent to the window at most this often
const SEND_EVERY: Duration = Duration::from_millis(700);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// True when `at` is the first byte of a line of the file (the start, or the byte before it is an end of line).
fn starts_a_line(path: &Path, at: u64) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    if at == 0 { return true; }
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut b = [0u8; 1];
    f.seek(SeekFrom::Start(at - 1)).is_ok() && f.read_exact(&mut b).is_ok() && b[0] == b'\n'
}

/// The thread reads in the background: low CPU priority and low disk priority, so the game is never in its way.
pub(crate) fn low_priority() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN); }
}

#[derive(Default)]
struct Prog {
    started: bool,
    done: usize,
    total: usize,
    no_folder: bool,
    /// when the last look at the folder started
    looked: Option<Instant>,
    /// when the whole directory was last sent to the window
    sent: Option<Instant>,
    /// time the last look took, milliseconds
    ms: f64,
    /// bytes read by the last look
    read: u64,
    /// how many Journal files the last look found in each folder (by the folder's path as shown)
    counts: HashMap<String, usize>,
    /// Journal files the last look left out because they are older than the chosen time
    older: usize,
}

pub(crate) struct Shared {
    pub lib: Mutex<Lib>,
    scanning: AtomicBool,
    rev: AtomicU64,
    prog: Mutex<Prog>,
    /// a fixed folder (tests); None: the game's own Journal folder, looked up at every look
    fixed: Option<PathBuf>,
    cache: Mutex<vol::Cache>,
    job: Mutex<Option<ask::Job>>,
    /// the folders the player added besides the game's own (only ever read)
    extra: Mutex<Vec<PathBuf>>,
    /// where each file of the directory is (its name is its identity: the same name in two folders is one Journal)
    paths: Mutex<HashMap<String, PathBuf>>,
    /// the player has pressed "Read all my Journal files" (or did it in an earlier session): until then nothing is read
    enabled: AtomicBool,
    /// remember `enabled` and `extra` in settings.json (the app: yes, tests and the dev server: no)
    persist: bool,
    /// how far back the library reads, in days (0: everything, the way it was before the choice existed)
    days: AtomicU32,
    /// a Live look at the newest Journal is running (one at a time)
    mini: AtomicBool,
}

/// the dev server and the tests never touch the player's settings file
static DEV: AtomicBool = AtomicBool::new(false);

impl Shared {
    fn build(fixed: Option<PathBuf>, enabled: bool, extra: Vec<PathBuf>, persist: bool) -> Arc<Shared> {
        Arc::new(Shared {
            lib: Mutex::new(Lib::new()), scanning: AtomicBool::new(false), rev: AtomicU64::new(1), prog: Mutex::new(Prog::default()), fixed,
            cache: Mutex::new(vol::Cache::default()), job: Mutex::new(None),
            extra: Mutex::new(extra), paths: Mutex::new(HashMap::new()), enabled: AtomicBool::new(enabled), persist, days: AtomicU32::new(0), mini: AtomicBool::new(false),
        })
    }

    /// For the tests: a fixed folder, already switched on.
    pub fn new(fixed: Option<PathBuf>) -> Arc<Shared> { Shared::build(fixed, true, Vec::new(), false) }

    /// The app: the game's folder plus the folders the player added, switched on only if the player did it before.
    fn app() -> Arc<Shared> {
        if DEV.load(Ordering::SeqCst) { return Shared::build(None, false, Vec::new(), false); }
        let st = crate::store::read();
        let on = st.get("jlib_auto").and_then(Value::as_bool).unwrap_or(false);
        let extra = st.get("jlib_folders").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(PathBuf::from).collect()).unwrap_or_default();
        let me = Shared::build(None, on, extra, true);
        me.days.store(st.get("jlib_days").and_then(Value::as_u64).map_or(0, |d| d.min(3650) as u32), Ordering::SeqCst);
        me
    }

    fn save(&self) {
        if !self.persist { return; }
        let extra: Vec<Value> = lock(&self.extra).iter().map(|p| json!(p.to_string_lossy())).collect();
        crate::store::set(&[("jlib_auto", json!(self.enabled.load(Ordering::SeqCst))), ("jlib_folders", Value::Array(extra)), ("jlib_days", json!(self.days.load(Ordering::SeqCst)))]);
    }

    /// How far back to read, in days (0: everything). A narrower choice lets the older Journals leave the library at the next look, a wider one reads them.
    /// Only GRAVITAS's own list in memory changes, the files are never touched.
    pub fn set_range(&self, days: u32) -> Value {
        self.days.store(days.min(3650), Ordering::SeqCst);
        self.save();
        lock(&self.prog).looked = None;
        json!({ "ok": true, "days": self.days.load(Ordering::SeqCst) })
    }

    /// Every folder the library reads: the game's own Journal folder, then the player's extra ones that exist. (folder, is the game's own)
    fn roots(&self) -> Vec<(PathBuf, bool)> {
        let mut v: Vec<(PathBuf, bool)> = Vec::new();
        if let Some(g) = self.fixed.clone().or_else(crate::journal::saved_games) { v.push((g, true)); }
        for e in lock(&self.extra).iter() {
            if !e.is_dir() || v.iter().any(|(p, _)| same_dir(p, e)) { continue; }
            v.push((e.clone(), false));
        }
        v
    }

    /// The folders as the window shows them (no file is opened): the game's own first, then the added ones, with how many Journals the last look found.
    fn folders_json(&self) -> Value {
        let counts = lock(&self.prog).counts.clone();
        let game = match &self.fixed { Some(d) => Some(d.clone()), None => crate::journal::saved_games() };
        let one = |p: Option<&Path>, is_game: bool| {
            let path = p.map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            json!({ "path": path, "game": is_game, "ok": p.map_or(false, |x| x.is_dir()), "files": counts.get(&path).copied().unwrap_or(0) })
        };
        let mut v = vec![one(game.as_deref(), true)];
        for e in lock(&self.extra).iter() { v.push(one(Some(e), false)); }
        Value::Array(v)
    }

    /// The folders the player added: only folders that exist are kept, the same one is not listed twice, the game's own is not an extra.
    pub fn set_folders(&self, list: &[String]) -> Value {
        let game = match &self.fixed { Some(d) => Some(d.clone()), None => crate::journal::saved_games() };
        let (mut keep, mut rejected): (Vec<PathBuf>, Vec<String>) = (Vec::new(), Vec::new());
        for raw in list {
            let t = raw.trim().trim_matches('"').trim();
            if t.is_empty() { continue; }
            let p = PathBuf::from(t);
            if !p.is_dir() { rejected.push(t.to_string()); continue; }
            if game.as_ref().map_or(false, |g| same_dir(g, &p)) || keep.iter().any(|k| same_dir(k, &p)) { continue; }
            keep.push(p);
        }
        *lock(&self.extra) = keep;
        self.save();
        if self.enabled.load(Ordering::SeqCst) { lock(&self.prog).looked = None; }   // the next question of the window looks again at once
        json!({ "folders": self.folders_json(), "rejected": rejected })
    }

    /// "Read all my Journal files": from now on the library is built (and again the next time the app starts, until it is closed).
    pub fn start(self: &Arc<Self>) -> Value {
        self.enabled.store(true, Ordering::SeqCst);
        self.save();
        lock(&self.prog).looked = None;
        self.refresh();
        json!({ "ok": true, "folders": self.folders_json() })
    }

    /// Let go of the library: the directory, the opened volumes and the last answer leave memory, and nothing is read until the player starts it again.
    /// Only GRAVITAS's own copy in memory goes, the game's files are never touched.
    pub fn close(&self) -> Value {
        self.enabled.store(false, Ordering::SeqCst);
        if let Some(j) = lock(&self.job).take() { j.stop.store(true, Ordering::SeqCst); }
        *lock(&self.lib) = Lib::new();
        lock(&self.cache).clear();
        lock(&self.paths).clear();
        { let mut p = lock(&self.prog); let counts = std::mem::take(&mut p.counts); *p = Prog::default(); p.counts = counts; }
        self.rev.fetch_add(1, Ordering::SeqCst);
        self.save();
        json!({ "ok": true, "folders": self.folders_json() })
    }

    /// Where a file of the directory is (never opens it).
    pub fn path_of_name(&self, name: &str) -> PathBuf {
        if let Some(p) = lock(&self.paths).get(name) { return p.clone(); }
        match &self.fixed { Some(d) => d.join(name), None => crate::journal::saved_games().unwrap_or_default().join(name) }
    }

    /// A look at the folder on a background thread: new and changed files are read, files the game has removed leave the directory.
    pub fn refresh(self: &Arc<Self>) -> bool {
        if !self.begin_look() { return false; }
        let me = Arc::clone(self);
        let spawned = std::thread::Builder::new().name("GRAVITAS jlib".into()).spawn(move || {
            low_priority();
            me.look();
            me.scanning.store(false, Ordering::SeqCst);
            // no bump here: `rev` already moved for every file read and every file gone. A look that found nothing new changes nothing,
            // so the window is not sent the whole directory again every few seconds (it redrew everything each time: a blink)
        });
        if spawned.is_err() { self.scanning.store(false, Ordering::SeqCst); return false; }
        true
    }

    /// Marks a look as started (false when one is already running). The progress of the look before is cleared here, at once: the walk of the folders comes
    /// first and only then does `look` know how many files it has to read, and until then the window must not be told "425 of 425" (the last look's numbers)
    /// for a look that has not read anything yet (that made a progress bar flash in and out every few seconds).
    pub(crate) fn begin_look(&self) -> bool {
        if self.scanning.swap(true, Ordering::SeqCst) { return false; }
        let mut p = lock(&self.prog);
        p.looked = Some(Instant::now());
        p.done = 0;
        p.total = 0;
        p.read = 0;
        true
    }

    /// The look itself (public for the tests, which run it on their own thread).
    pub fn look(&self) {
        let t = Instant::now();
        let roots = self.roots();
        if roots.is_empty() { lock(&self.prog).no_folder = true; return; }
        // what is on disk, in every folder: name, sort key, size, modified time, where. read_dir hands over the sizes, no file is opened here.
        // The same name in two folders is one Journal (a backup copy): the bigger one counts, the earlier folder wins a tie.
        struct OnDisk { key: String, size: u64, mt: u64, path: PathBuf }
        let mut disk: HashMap<String, OnDisk> = HashMap::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        let days = self.days.load(Ordering::SeqCst);
        let from = first_day(days, std::time::SystemTime::now());
        let mut older: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (root, game) in &roots {
            // the game's folder is flat; a folder the player added may keep its Journals in sub-folders (a backup by year), two levels down at most
            let mut n = 0usize;
            walk(root, if *game { 0 } else { 2 }, &mut |path, name, md| {
                if md.len() > crate::journal::MAX_JOURNAL_BYTES { return; }
                let mt = md.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                n += 1;
                // (older than the chosen time: not read, and dropped from the library if it was in it. The date is the one in the file's name:
                // a copy or an antivirus moves the modified time of old files)
                if from.as_deref().is_some_and(|f| before(name, f)) { older.insert(name.to_string()); return; }
                match disk.get(name) {
                    Some(old) if old.size >= md.len() => {}
                    _ => { disk.insert(name.to_string(), OnDisk { key: crate::journal::name_key(name), size: md.len(), mt, path: path.to_path_buf() }); }
                }
            });
            counts.insert(root.to_string_lossy().into_owned(), n);
        }
        *lock(&self.paths) = disk.iter().map(|(n, d)| (n.clone(), d.path.clone())).collect();
        let (mut todo, gone): (Vec<(String, String, u64, PathBuf)>, Vec<String>) = {
            let lib = lock(&self.lib);
            let todo = disk.iter().filter(|(name, d)| match lib.find(&d.key) {
                Ok(i) => { let f = &lib.files[i]; !(f.name == **name && f.size == d.size && f.mtime == d.mt) }
                Err(_) => true,
            }).map(|(n, d)| (n.clone(), d.key.clone(), d.mt, d.path.clone())).collect();
            let gone = lib.files.iter().filter(|f| !disk.contains_key(f.name.as_str())).map(|f| f.name.clone()).collect();
            (todo, gone)
        };
        todo.sort_by(|a, b| b.1.cmp(&a.1)); // newest first: the page can show the latest months while the rest is still coming
        {
            let mut p = lock(&self.prog);
            p.no_folder = false;
            p.done = 0;
            p.total = todo.len();
            p.read = 0;
            p.counts = counts;
            p.older = older.len();
        }
        if !gone.is_empty() {
            let mut lib = lock(&self.lib);
            for g in &gone { lib.remove(g); }
            drop(lib);
            let mut c = lock(&self.cache);
            for g in &gone { c.drop_name(g); }
            self.rev.fetch_add(1, Ordering::SeqCst);
        }
        for (name, _, mt, path) in todo {
            if !self.enabled.load(Ordering::SeqCst) || self.days.load(Ordering::SeqCst) != days { break; }   // closed, or another time chosen, while reading
            if let Some(bytes) = self.read_one(&name, &path, mt) { lock(&self.prog).read += bytes; }
            lock(&self.prog).done += 1;
            self.rev.fetch_add(1, Ordering::SeqCst);
        }
        lock(&self.prog).ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    /// Brings the directory's record of one file up to date and gives the bytes read. A file that only grew is read from the start of the last line its
    /// record counted (the Live mode of the window asks for this every second, and a Journal can be tens of MB); anything else is read whole.
    fn read_one(&self, name: &str, path: &Path, mt: u64) -> Option<u64> {
        let resume = lock(&self.lib).resume_of(name);
        if let Some((was_size, was_last)) = resume {
            if let Some(read) = self.read_grown(name, path, mt, was_size, was_last) { return Some(read); }
        }
        let s = scan_file(path).ok()?;
        let bytes = s.bytes;
        if self.enabled.load(Ordering::SeqCst) { lock(&self.lib).put(name, bytes, mt, s); }
        lock(&self.cache).drop_name(name);
        Some(bytes)
    }

    /// The read of a file that only grew (None: it did not, or the record does not fit: the caller reads the whole file). The opened volume in the cache
    /// stays: the file's first part is the same, and `volume_since` extends it.
    fn read_grown(&self, name: &str, path: &Path, mt: u64, was_size: u64, was_last: u64) -> Option<u64> {
        let len = std::fs::metadata(path).ok()?.len();
        if len <= was_size || !starts_a_line(path, was_last) { return None; }
        let s = scan_from(path, was_last).ok()?;
        let end = s.bytes;
        if !self.enabled.load(Ordering::SeqCst) { return Some(end.saturating_sub(was_last)); }
        if lock(&self.lib).extend(name, end, mt, s, was_size, was_last) { Some(end.saturating_sub(was_last)) } else { None }
    }

    /// Live: a quick look at the NEWEST Journal alone (the only one the game writes), without walking the folders: when it grew, its record is brought up
    /// to date from the new bytes only and the directory's number moves, so the window's counts follow within a second. True when something changed.
    /// Nothing is done while a whole look runs, or for a file that did not simply grow (the whole look decides about those).
    pub fn look_newest(&self) -> bool {
        if !self.enabled.load(Ordering::SeqCst) || self.scanning.load(Ordering::SeqCst) || self.mini.swap(true, Ordering::SeqCst) { return false; }
        let changed = self.look_newest_once();
        self.mini.store(false, Ordering::SeqCst);
        changed
    }
    fn look_newest_once(&self) -> bool {
        let Some(name) = lock(&self.lib).files.last().map(|f| f.name.clone()) else { return false };
        let Some(path) = lock(&self.paths).get(&name).cloned() else { return false };
        let Ok(md) = std::fs::metadata(&path) else { return false };
        let Some((was_size, was_last)) = lock(&self.lib).resume_of(&name) else { return false };
        if md.len() <= was_size || md.len() > crate::journal::MAX_JOURNAL_BYTES { return false; }
        let mt = md.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        if self.read_grown(&name, &path, mt, was_size, was_last).is_none() { return false; }
        self.rev.fetch_add(1, Ordering::SeqCst);
        true
    }

    /// The window's poll: progress always, the whole directory when it has changed since the number the window has (`rev`).
    pub fn dir_json(self: &Arc<Self>, client_rev: Option<u64>, force: bool) -> Value { self.dir_json_with(client_rev, force, false) }

    /// The same; `live` is the window saying that Live is on: between two whole looks the newest Journal is looked at on its own (`look_newest`).
    pub fn dir_json_with(self: &Arc<Self>, client_rev: Option<u64>, force: bool, live: bool) -> Value {
        if !self.enabled.load(Ordering::SeqCst) {
            // not started: nothing is read, the window shows its start card with the folders
            return json!({ "rev": self.rev.load(Ordering::SeqCst), "enabled": false, "scanning": false, "done": 0, "total": 0, "no_folder": false, "ms": 0, "read": 0, "folders": self.folders_json(), "days": self.days.load(Ordering::SeqCst), "older": 0 });
        }
        {
            let mut p = lock(&self.prog);
            let due = p.looked.map_or(true, |l| l.elapsed() >= LOOK_EVERY);
            let first = !p.started;
            p.started = true;
            drop(p);
            if first || force || due { self.refresh(); } else if live { self.look_newest(); }
        }
        let folders = self.folders_json();
        let rev = self.rev.load(Ordering::SeqCst);
        let scanning = self.scanning.load(Ordering::SeqCst);
        let mut p = lock(&self.prog);
        let mut v = json!({ "rev": rev, "enabled": true, "scanning": scanning, "done": p.done, "total": p.total, "no_folder": p.no_folder, "ms": p.ms, "read": p.read, "folders": folders, "days": self.days.load(Ordering::SeqCst), "older": p.older });
        let changed = client_rev != Some(rev);
        let throttled = scanning && client_rev.is_some() && p.sent.map_or(false, |s| s.elapsed() < SEND_EVERY);
        if changed && !throttled {
            p.sent = Some(Instant::now());
            drop(p);
            let lib = lock(&self.lib);
            v["lib"] = lib.columns();
            v["files"] = json!(lib.files.len());
            v["lines"] = json!(lib.lines());
            v["size"] = json!(lib.size());
            v["bytes"] = json!(lib.bytes());
            v["names"] = json!({ "systems": lib.systems.len(), "stations": lib.stations.len() });
        }
        v
    }

    fn path_of(&self, name: &str) -> Option<PathBuf> {
        lock(&self.lib).index_of(name)?;
        Some(self.path_of_name(name))
    }

    /// The cards of one volume (built or taken from the cache).
    fn vol(&self, name: &str, fresh: bool) -> Result<Arc<vol::Vol>, String> {
        let path = self.path_of(name).ok_or("this Journal is not in the library")?;
        if !fresh {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if let Some(v) = lock(&self.cache).get(name) { if v.size >= size || v.trunc { return Ok(v); } }
        }
        let v = Arc::new(vol::Vol::build(&path, name).map_err(|e| e.to_string())?);
        lock(&self.cache).put(Arc::clone(&v));
        Ok(v)
    }

    pub fn volume(&self, name: &str, fresh: bool) -> Value {
        let t = Instant::now();
        match self.vol(name, fresh) {
            Ok(v) => json!({ "ok": true, "name": v.name, "n": v.n(), "t0": v.t0, "size": v.size, "trunc": v.trunc, "kt": v.kt, "k": v.kind, "t": v.ts, "ms": t.elapsed().as_secs_f64() * 1000.0, "cached": lock(&self.cache).count(), "cache_bytes": lock(&self.cache).bytes }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
    }

    /// What came after the cards a window already has (the Live mode of the reading room). `have` = how many cards the window holds, `known` = the file
    /// size those cards were made at. The answer is `{ok, same}` when nothing changed (one metadata call, nothing else), `{ok, reset}` when the file is
    /// smaller than what the window holds (it was replaced: the window reads it afresh), else the cards from the window's LAST card on (`from`; that one
    /// may have been half written), the new size and the whole kind list. Only the new bytes of the file are read: the cached volume is extended.
    /// Never assumes the cache holds the window's number of cards: `lines_at` may have rebuilt a longer volume in between.
    pub fn volume_since(&self, name: &str, have: usize, known: u64) -> Value {
        let t = Instant::now();
        let Some(path) = self.path_of(name) else { return json!({ "ok": false, "error": "this Journal is not in the library" }) };
        let size = match std::fs::metadata(&path) { Ok(m) => m.len(), Err(e) => return json!({ "ok": false, "error": e.to_string() }) };
        let cached = lock(&self.cache).get(name);
        let v = match cached {
            Some(v) if v.trunc || v.size == size => v,
            Some(v) if v.size > size => return json!({ "ok": true, "reset": true }),
            Some(v) => match v.extended(&path) {
                Ok(nv) => { let nv = Arc::new(nv); lock(&self.cache).put(Arc::clone(&nv)); nv }
                Err(_) => match self.vol(name, true) { Ok(v) => v, Err(e) => return json!({ "ok": false, "error": e }) },   // (not by a cheap extension: a whole new volume)
            },
            None => match self.vol(name, false) { Ok(v) => v, Err(e) => return json!({ "ok": false, "error": e }) },
        };
        let n = v.n();
        if have > n { return json!({ "ok": true, "reset": true }); }
        if have == n && v.size == known { return json!({ "ok": true, "same": true }); }
        let from = have.saturating_sub(1);
        json!({ "ok": true, "from": from, "n": n, "size": v.size, "trunc": v.trunc, "t0": v.t0, "kt": v.kt, "k": &v.kind[from..], "t": &v.ts[from..], "ms": t.elapsed().as_secs_f64() * 1000.0, "cached": lock(&self.cache).count(), "cache_bytes": lock(&self.cache).bytes })
    }

    pub fn lines(&self, name: &str, from: usize, count: usize) -> Value {
        let Some(path) = self.path_of(name) else { return json!({ "ok": false, "error": "this Journal is not in the library" }) };
        let v = match self.vol(name, false) { Ok(v) => v, Err(e) => return json!({ "ok": false, "error": e }) };
        match v.read_lines(&path, from, count.min(400)) {
            Ok(rows) => json!({ "ok": true, "rows": rows.iter().map(|(n, t, l)| json!([n, t, l])).collect::<Vec<_>>() }),
            Err(e) => json!({ "ok": false, "error": e.to_string(), "changed": e.kind() == std::io::ErrorKind::InvalidData }),
        }
    }

    /// Lines by number (the rows a list shows right now). At most 200 at a time.
    pub fn lines_at(&self, name: &str, ns: &[u64]) -> Value {
        let Some(path) = self.path_of(name) else { return json!({ "ok": false, "error": "this Journal is not in the library" }) };
        let v = match self.vol(name, false) { Ok(v) => v, Err(e) => return json!({ "ok": false, "error": e }) };
        let ns: Vec<usize> = ns.iter().take(200).map(|n| *n as usize).collect();
        match v.read_at(&path, &ns) {
            Ok(rows) => json!({ "ok": true, "rows": rows.iter().map(|(n, t, l)| json!([n, t, l])).collect::<Vec<_>>() }),
            Err(e) => json!({ "ok": false, "error": e.to_string(), "changed": e.kind() == std::io::ErrorKind::InvalidData }),
        }
    }

    pub fn line(&self, name: &str, n: usize) -> Value {
        let Some(path) = self.path_of(name) else { return json!({ "ok": false, "error": "this Journal is not in the library" }) };
        let v = match self.vol(name, false) { Ok(v) => v, Err(e) => return json!({ "ok": false, "error": e }) };
        match v.read_line(&path, n) {
            Ok(t) => json!({ "ok": true, "text": t }),
            Err(e) => json!({ "ok": false, "error": e.to_string() }),
        }
    }

    /// The line numbers of one volume that answer a question (what the reading room marks as found).
    pub fn vmatch(&self, name: &str, q: &ask::Query) -> Value {
        let t = Instant::now();
        let Some(path) = self.path_of(name) else { return json!({ "ok": false, "error": "this Journal is not in the library" }) };
        let m = ask::Matcher::new(q);
        let (mut hits, mut i) = (Vec::<u32>::new(), 0usize);
        let r = lines::for_each_line(&path, |_, line| {
            if i >= vol::MAX_LINES { return false; }
            if m.hit(line) { hits.push(i as u32); }
            i += 1;
            true
        });
        match r {
            Ok(_) => json!({ "ok": true, "hits": hits, "ms": t.elapsed().as_secs_f64() * 1000.0 }),
            Err(e) => json!({ "ok": false, "error": e.to_string() }),
        }
    }

    pub fn ask(self: &Arc<Self>, q: ask::Query) -> Value {
        let job = ask::start(self, q);
        let mut first = ask::poll(&job, 0);
        first["order"] = json!(lock(&job.st).order);
        let mut slot = lock(&self.job);
        if let Some(old) = slot.replace(job) { old.stop.store(true, Ordering::SeqCst); }
        first
    }

    /// Live: what one Journal has gained since the last answer, for a question (ask::tail).
    pub fn ask_tail(&self, q: &ask::Query, name: &str, from: u64, ln: u64, tell: u64, snap: u64) -> Value {
        ask::tail(self, q, name, from, ln.min(u32::MAX as u64) as u32, tell as usize, snap as usize)
    }

    pub fn poll(&self, id: u64, from: usize) -> Value {
        match lock(&self.job).as_ref() {
            Some(j) if j.id == id => ask::poll(j, from),
            _ => json!({ "id": id, "gone": true }),
        }
    }

    pub fn stop(&self, id: u64) -> bool {
        match lock(&self.job).as_ref() {
            Some(j) if j.id == id => { j.stop.store(true, Ordering::SeqCst); true }
            _ => false,
        }
    }

    /// The page has been hidden for a while: the opened volumes and the last answer are let go. The directory stays (it is small).
    pub fn idle(&self) {
        lock(&self.cache).clear();
        if let Some(j) = lock(&self.job).take() { j.stop.store(true, Ordering::SeqCst); }
    }
}

/// Journal files of one folder, and (when `depth` > 0) of the folders under it. `f(path, file name, metadata)`. Only reads names and sizes.
fn walk(root: &Path, depth: u32, f: &mut dyn FnMut(&Path, &str, &std::fs::Metadata)) {
    let mut stack = vec![(root.to_path_buf(), depth)];
    let mut visited = 0usize;
    while let Some((dir, d)) = stack.pop() {
        visited += 1;
        if visited > 4000 { return; }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if d > 0 { stack.push((e.path(), d - 1)); }
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("Journal.") && name.ends_with(".log")) { continue; }
            let Ok(md) = e.metadata() else { continue };
            f(&e.path(), &name, &md);
        }
    }
}

/// The first day of the chosen time as "YYYYMMDD" (the start of a Journal's name key), or None for everything.
fn first_day(days: u32, now: std::time::SystemTime) -> Option<String> {
    if days == 0 { return None; }
    let today = (now.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86_400) as i64;
    // days since 1970 to a calendar date (the usual civil-from-days arithmetic)
    let z = today - days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    Some(format!("{y:04}{m:02}{d:02}"))
}

/// A Journal started before that day. A name without a readable date is never left out.
fn before(name: &str, from: &str) -> bool {
    let key = crate::journal::name_key(name);
    let stamp = key.split('.').next().unwrap_or("");
    stamp.len() == 14 && &stamp[..8] < from
}

/// The same folder reached by two paths (a different spelling, a link)?
fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();
fn shared() -> &'static Arc<Shared> { SHARED.get_or_init(Shared::app) }

/// The directory (see Shared::dir_json). The first call starts the look at the Journal folder.
pub fn dir(rev: Option<u64>, force: Option<bool>, live: Option<bool>) -> Value { shared().dir_json_with(rev, force.unwrap_or(false), live.unwrap_or(false)) }
pub fn suggest(text: &str, max: Option<u32>) -> Value { ask::suggest(&lock(&shared().lib), text, max.unwrap_or(10) as usize) }
pub fn ask_start(q: &Value) -> Value { shared().ask(ask::Query::from_json(q)) }
pub fn ask_poll(id: u64, from: Option<u64>) -> Value { shared().poll(id, from.unwrap_or(0) as usize) }
pub fn ask_stop(id: u64) -> bool { shared().stop(id) }
pub fn ask_tail(q: &Value, name: &str, from: u64, ln: u64, tell: u64, snap: u64) -> Value { shared().ask_tail(&ask::Query::from_json(q), name, from, ln, tell, snap) }
pub fn volume(name: &str, fresh: Option<bool>) -> Value { shared().volume(name, fresh.unwrap_or(false)) }
pub fn volume_since(name: &str, have: u64, known: u64) -> Value { shared().volume_since(name, have as usize, known) }
pub fn lines(name: &str, from: u64, count: u64) -> Value { shared().lines(name, from as usize, count as usize) }
pub fn line(name: &str, n: u64) -> Value { shared().line(name, n as usize) }
pub fn lines_at(name: &str, ns: &[u64]) -> Value { shared().lines_at(name, ns) }
pub fn vmatch(name: &str, q: &Value) -> Value { shared().vmatch(name, &ask::Query::from_json(q)) }
pub fn idle() { if let Some(s) = SHARED.get() { s.idle(); } }
pub fn start() -> Value { shared().start() }
pub fn close() -> Value { shared().close() }
pub fn set_range(days: u32) -> Value { shared().set_range(days) }
pub fn folders_set(list: &[String]) -> Value { shared().set_folders(list) }
/// The folder chooser of Windows (a dialog over the app window): the folder's path, or None when the player cancelled.
pub fn pick_folder(hwnd: isize) -> Option<String> { pick::folder(hwnd) }
