//! Journal library, part 3: a QUESTION. The window asks for event kinds, systems, stations, words, a game version or a time range.
//! The directory rules out every volume that cannot hold an answer without opening it (the version, the time, the event counts, the places it
//! visited). A question about event kinds alone is then answered from the counts, with no file read at all. Anything with a name or a word is looked
//! for in the remaining files, newest first, on one low-priority thread, with the numbers coming in while it runs and a Stop. Only the number of
//! hits per file (and where in the file they are) is kept, never a line. A new question stops the old one.
//! Kinds of one question are alternatives (any of them), so are its systems and its stations; the different groups and every word must all hold.
use super::dir::{FileRec, Lib};
use super::lines::{ci_contains, find_ci, for_each_line, for_each_line_from, kind_of, snippet, time_of, word_around, Mode};
use super::vol::MAX_LINES;
use super::Shared;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// places in a file that a hit can be, for the little picture of a result row
pub const SPARK: usize = 24;

#[derive(Default, Clone, Debug)]
pub struct Query {
    pub kinds: Vec<String>,
    pub systems: Vec<String>,
    pub stations: Vec<String>,
    pub vers: Vec<String>,
    pub words: Vec<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// volumes this question does not read (Live: the newest Journal is followed on its own, see `tail`)
    pub skip: Vec<String>,
}

impl Query {
    pub fn from_json(v: &Value) -> Query {
        let list = |k: &str| -> Vec<String> {
            v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default()
        };
        Query { kinds: list("kinds"), systems: list("systems"), stations: list("stations"), vers: list("vers"), words: list("words"),
            from: v.get("from").and_then(Value::as_i64), to: v.get("to").and_then(Value::as_i64), skip: list("skip") }
    }
    /// something only a line's text can answer (a name or a word)
    pub fn needs_text(&self) -> bool { !self.systems.is_empty() || !self.stations.is_empty() || !self.words.is_empty() }
    pub fn is_empty(&self) -> bool { self.kinds.is_empty() && !self.needs_text() && self.vers.is_empty() && self.from.is_none() && self.to.is_none() }
}

/// The ways a typed word can stand in a line. The case of the ASCII letters is ignored by the search itself, so a plain word is one needle. A word with letters
/// outside A-Z (ş, ö, é, Cyrillic ...) is also tried in lower case, in capitals and with a capital first letter, which are the ways a game text is written.
pub fn variants(w: &str) -> Vec<Vec<u8>> {
    let mut v = vec![w.to_ascii_lowercase().into_bytes()];
    if !w.is_ascii() {
        let mut title = String::new();
        for (i, c) in w.chars().enumerate() { if i == 0 { title.extend(c.to_uppercase()); } else { title.extend(c.to_lowercase()); } }
        for x in [w.to_lowercase(), w.to_uppercase(), title] {
            let b = x.to_ascii_lowercase().into_bytes();
            if !v.contains(&b) { v.push(b); }
        }
    }
    v
}

/// What decides whether one line is a hit.
pub struct Matcher {
    kinds: Vec<Vec<u8>>,
    /// every group must hold: one of its needles is in the line (lower-case, the case of ASCII letters is ignored).
    /// The mode: a system or a station name must stand alone (Whole), a word must be inside a value, not a field name (Value).
    groups: Vec<(Mode, Vec<Vec<u8>>)>,
}

impl Matcher {
    pub fn new(q: &Query) -> Matcher {
        let lower = |l: &[String]| -> Vec<Vec<u8>> { l.iter().map(|s| s.to_ascii_lowercase().into_bytes()).collect() };
        let mut groups = Vec::new();
        if !q.systems.is_empty() { groups.push((Mode::Whole, lower(&q.systems))); }
        if !q.stations.is_empty() { groups.push((Mode::Whole, lower(&q.stations))); }
        for w in &q.words { groups.push((Mode::Value, variants(w))); }
        Matcher { kinds: q.kinds.iter().map(|k| k.as_bytes().to_vec()).collect(), groups }
    }
    pub fn hit(&self, line: &[u8]) -> bool {
        if !self.kinds.is_empty() {
            let Some(k) = kind_of(line) else { return false };
            if !self.kinds.iter().any(|x| x.as_slice() == k) { return false; }
        }
        self.groups.iter().all(|(mode, g)| g.iter().any(|n| find_ci(line, n, *mode).is_some()))
    }
    /// Where the answer sits in a line that is a hit: the first word asked for, else the first system or station. (start, length)
    pub fn anchor(&self, line: &[u8]) -> Option<(usize, usize)> {
        for pass in 0..2 {
            for (mode, g) in &self.groups {
                if (pass == 0) != (*mode == Mode::Value) { continue; }
                for n in g { if let Some(at) = find_ci(line, n, *mode) { return Some((at, n.len())); } }
            }
        }
        None
    }
}

/// How many volumes each rule ruled out.
#[derive(Default, Clone, Copy, Debug)]
pub struct Ruled {
    pub time: usize,
    pub ver: usize,
    pub kinds: usize,
    pub places: usize,
}

pub struct Plan {
    /// the volumes that may hold an answer, newest first (index into the directory)
    pub cand: Vec<usize>,
    pub ruled: Ruled,
    pub total: usize,
}

pub fn plan(lib: &Lib, q: &Query) -> Plan {
    let ver_ids: Vec<u32> = q.vers.iter().filter_map(|v| lib.vers.get(v)).collect();
    let kind_ids: Vec<u16> = q.kinds.iter().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect();
    let sys_ids: Vec<u32> = q.systems.iter().filter_map(|s| lib.systems.get(s)).collect();
    let st_ids: Vec<u32> = q.stations.iter().filter_map(|s| lib.stations.get(s)).collect();
    let mut p = Plan { cand: Vec::new(), ruled: Ruled::default(), total: lib.files.len() };
    for (i, f) in lib.files.iter().enumerate().rev() {
        if q.skip.iter().any(|s| *s == f.name) { continue; }   // (not a candidate and not ruled out: someone else answers for it)
        if q.from.map_or(false, |a| f.t1 != 0 && f.t1 < a) || q.to.map_or(false, |b| f.t0 > b) { p.ruled.time += 1; continue; }
        if !q.vers.is_empty() && !ver_ids.contains(&f.ver) { p.ruled.ver += 1; continue; }
        if !q.kinds.is_empty() && !kind_ids.iter().any(|k| f.count_of(*k) > 0) { p.ruled.kinds += 1; continue; }
        // (a system or a station the directory has never seen cannot be in any file; one it knows is looked up in the file's own sets)
        if !q.systems.is_empty() && !sys_ids.iter().any(|s| f.systems.binary_search(s).is_ok()) { p.ruled.places += 1; continue; }
        if !q.stations.is_empty() && !st_ids.iter().any(|s| f.stations.binary_search(s).is_ok()) { p.ruled.places += 1; continue; }
        p.cand.push(i);
    }
    p
}

/// Lines of a file that carry any of the kinds, straight from the directory's counts.
fn counted(f: &FileRec, kind_ids: &[u16]) -> u32 { kind_ids.iter().map(|k| f.count_of(*k)).sum() }

/// One of the first lines that answered, to show beside its volume: the line number in the file (the same number the reading room uses), the event,
/// the time and a piece of the line around the match.
pub struct Snip {
    pub n: u32,
    pub kind: String,
    pub t: i64,
    pub text: String,
}

pub struct Hit {
    pub name: String,
    pub n: u32,
    /// where in the file the hits are, 0..=255 each (empty when the answer came from the counts)
    pub sp: Vec<u8>,
    /// the first few answering lines (text questions only)
    pub sn: Vec<Snip>,
}

/// at most this many answering lines are shown beside a volume
const SNIPS: usize = 3;
/// Events the game writes as a whole snapshot (everything the player owns, at the top of a file or at a load): they hold nearly every word, so they are
/// shown beside a volume only when the volume has nothing more telling to show.
const SNAPSHOT: &[&[u8]] = &[b"Materials", b"Statistics", b"Loadout", b"ShipLocker", b"Backpack", b"Cargo", b"FCMaterials", b"StoredShips", b"StoredModules", b"Missions",
    b"Rank", b"Progress", b"Reputation", b"EngineerProgress", b"Commander", b"LoadGame", b"Fileheader", b"Powerplay", b"SquadronStartup", b"NavRoute", b"Music"];
/// the words the match sat in, over the whole library, are counted up to this many different ones
const FORMS_CAP: usize = 3000;
/// how many of the words and kinds an answer lists (the window shows about ten: the rest are there so that Live can add the newest Journal's own counts to them exactly enough)
const TOP_FORMS: usize = 40;
const TOP_KINDS: usize = 40;
/// Live: where the hits of the newest Journal are is told in blocks of 64 bytes (a Journal line is longer), so the window can make the little picture of the volume
/// (24 places along the file) from them as exactly as a read of the whole file does. jl-qlive.js uses the same size.
const TAIL_BLOCK: u32 = 6;

#[derive(Default)]
pub struct JobState {
    pub running: bool,
    pub stopped: bool,
    pub cand: usize,
    pub scanned: usize,
    pub total: usize,
    pub ruled: Ruled,
    pub lines: u64,
    pub bytes: u64,
    pub ms: f64,
    pub from_counts: bool,
    pub hits: Vec<Hit>,
    /// the whole words a text question sat in ("van" in "vanadium"), lower-case: (lines, the way it was first written)
    pub forms: HashMap<String, (u32, String)>,
    /// the answering lines per event kind
    pub kind_counts: HashMap<String, u32>,
    /// the volumes a text question looks through, newest first (the window marks the ones not looked at yet)
    pub order: Vec<String>,
}

pub struct Job {
    pub id: u64,
    pub stop: Arc<AtomicBool>,
    pub st: Arc<Mutex<JobState>>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// Starts a question. A question about kinds alone is finished before this returns.
pub fn start(sh: &Arc<Shared>, q: Query) -> Job {
    let t0 = Instant::now();
    let id = NEXT.fetch_add(1, Ordering::SeqCst);
    let stop = Arc::new(AtomicBool::new(false));
    let st = Arc::new(Mutex::new(JobState::default()));
    // the plan, and a list of what to read (name, size, path)
    let (p, work, counts): (Plan, Vec<(String, u64, std::path::PathBuf)>, Vec<Hit>) = {
        let lib = lock(&sh.lib);
        let p = plan(&lib, &q);
        let kind_ids: Vec<u16> = q.kinds.iter().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect();
        if !q.needs_text() && !q.kinds.is_empty() {
            // kinds only: the counts are the answer
            let hits = p.cand.iter().map(|i| &lib.files[*i]).map(|f| Hit { name: f.name.clone(), n: counted(f, &kind_ids), sp: Vec::new(), sn: Vec::new() }).filter(|h| h.n > 0).collect();
            (p, Vec::new(), hits)
        } else if !q.needs_text() {
            // only a version or a time range: every line of the remaining volumes is an answer
            let hits = p.cand.iter().map(|i| &lib.files[*i]).map(|f| Hit { name: f.name.clone(), n: f.lines, sp: Vec::new(), sn: Vec::new() }).collect();
            (p, Vec::new(), hits)
        } else {
            let work = p.cand.iter().map(|i| (lib.files[*i].name.clone(), lib.files[*i].size, sh.path_of_name(&lib.files[*i].name))).collect();
            (p, work, Vec::new())
        }
    };
    let finished = work.is_empty();
    let order: Vec<String> = work.iter().map(|w| w.0.clone()).collect();
    {
        let mut s = lock(&st);
        s.cand = p.cand.len();
        s.total = p.total;
        s.ruled = p.ruled;
        if finished {
            s.from_counts = true;
            s.scanned = s.cand;
            s.lines = counts.iter().map(|h| h.n as u64).sum();
            s.hits = counts;
            s.ms = t0.elapsed().as_secs_f64() * 1000.0;
        } else {
            s.running = true;
            s.order = order;
        }
    }
    if finished { return Job { id, stop, st }; }
    let (st2, stop2) = (Arc::clone(&st), Arc::clone(&stop));
    let spawned = std::thread::Builder::new().name("GRAVITAS jlib ask".into()).spawn(move || {
        super::low_priority();
        let m = Matcher::new(&q);
        for (name, size, path) in work {
            if stop2.load(Ordering::Relaxed) { break; }
            let size = size.max(1);
            let (mut n, mut b, mut ln) = (0u32, vec![0u32; SPARK], 0u32);
            let (mut sn, mut sn_snap): (Vec<Snip>, Vec<Snip>) = (Vec::new(), Vec::new());
            let mut forms: HashMap<String, (u32, String)> = HashMap::new();
            let mut kinds: HashMap<Vec<u8>, u32> = HashMap::new();
            let read = for_each_line(&path, |off, line| {
                if stop2.load(Ordering::Relaxed) { return false; }
                if m.hit(line) {
                    n += 1;
                    b[((off * SPARK as u64 / size) as usize).min(SPARK - 1)] += 1;
                    let kind = kind_of(line).unwrap_or(b"");
                    match kinds.get_mut(kind) { Some(c) => *c += 1, None => { kinds.insert(kind.to_vec(), 1); } }
                    if let Some((at, len)) = m.anchor(line) {
                        let (ws, we) = word_around(line, at, len);
                        if we - ws <= 40 && (forms.len() < 400 || forms.contains_key(&String::from_utf8_lossy(&line[ws..we]).to_lowercase())) {
                            let w = String::from_utf8_lossy(&line[ws..we]);
                            let e = forms.entry(w.to_lowercase()).or_insert_with(|| (0, w.to_string()));
                            e.0 += 1;
                            if !e.1.chars().any(char::is_uppercase) && w.chars().any(char::is_uppercase) { e.1 = w.to_string(); }
                        }
                        let snap = SNAPSHOT.contains(&kind);
                        let slot = if snap { &mut sn_snap } else { &mut sn };
                        if slot.len() < SNIPS {
                            slot.push(Snip { n: ln, kind: String::from_utf8_lossy(kind).into_owned(), t: time_of(line).unwrap_or(0), text: snippet(line, at, len, 56, 84) });
                        }
                    }
                }
                ln += 1;
                true
            });
            if sn.len() < SNIPS { for x in sn_snap { if sn.len() < SNIPS { sn.push(x); } } }   // (telling lines first, a snapshot only fills a free place)
            let mut s = lock(&st2);
            s.scanned += 1;
            s.bytes += read.unwrap_or(0);
            s.ms = t0.elapsed().as_secs_f64() * 1000.0;
            if n > 0 {
                let top = b.iter().copied().max().unwrap_or(1).max(1);
                s.lines += n as u64;
                for (k, (c, disp)) in forms {
                    if let Some(e) = s.forms.get_mut(&k) {
                        e.0 += c;
                        if !e.1.chars().any(char::is_uppercase) && disp.chars().any(char::is_uppercase) { e.1 = disp; }
                    } else if s.forms.len() < FORMS_CAP { s.forms.insert(k, (c, disp)); }
                }
                for (k, c) in kinds { *s.kind_counts.entry(String::from_utf8_lossy(&k).into_owned()).or_insert(0) += c; }
                s.hits.push(Hit { name, n, sp: b.iter().map(|x| (*x * 255 / top) as u8).collect(), sn });
            }
        }
        let mut s = lock(&st2);
        s.stopped = stop2.load(Ordering::Relaxed);
        s.running = false;
        s.ms = t0.elapsed().as_secs_f64() * 1000.0;
    });
    if spawned.is_err() { lock(&st).running = false; }
    Job { id, stop, st }
}

/// What the window gets: the numbers so far and the hits after `from` (it keeps the cursor `next` and asks again).
pub fn poll(job: &Job, from: usize) -> Value {
    let s = lock(&job.st);
    let hits: Vec<Value> = s.hits.iter().skip(from).map(|h| {
        let sn: Vec<Value> = h.sn.iter().map(|x| json!([x.n, x.kind, x.t, x.text])).collect();
        json!([h.name, h.n, h.sp, sn])
    }).collect();
    let top = |it: Vec<(String, u32)>, k: usize| -> Vec<Value> {
        let mut v = it; v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v.truncate(k);
        v.into_iter().map(|(a, b)| json!([a, b])).collect()
    };
    json!({
        "id": job.id, "running": s.running, "stopped": s.stopped, "cand": s.cand, "scanned": s.scanned, "total": s.total,
        "ruled": { "time": s.ruled.time, "ver": s.ruled.ver, "kinds": s.ruled.kinds, "places": s.ruled.places },
        "lines": s.lines, "bytes": s.bytes, "ms": s.ms, "counts": s.from_counts, "next": s.hits.len(), "hits": hits,
        "forms": top(s.forms.values().map(|(c, d)| (d.clone(), *c)).collect(), TOP_FORMS),
        "kinds": top(s.kind_counts.iter().map(|(k, c)| (k.clone(), *c)).collect(), TOP_KINDS),
    })
}

/// The end of the last whole line of a file in [from, size): the byte after its last "\n" (`from` when there is none).
fn complete_end(path: &std::path::Path, from: u64, size: u64) -> std::io::Result<u64> {
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 65536];
    let mut end = size;
    while end > from {
        let start = end.saturating_sub(buf.len() as u64).max(from);
        let n = (end - start) as usize;
        f.seek(SeekFrom::Start(start))?;
        f.read_exact(&mut buf[..n])?;
        if let Some(i) = buf[..n].iter().rposition(|b| *b == b'\n') { return Ok(start + i as u64 + 1); }
        end = start;
    }
    Ok(from)
}

/// Live: what the game has written to ONE Journal since the last answer, for the question on the window's screen. Only the newest Journal grows, so the
/// window keeps the finished answer for every other volume (the question is asked with `skip` for the newest) and asks this about the newest one, about
/// once a second. Nothing is kept here between two answers: the window hands back where the last one ended (`from`, the first byte of a line, and `ln`, the
/// number of lines before it, the numbers the reading room uses) and gets the hits after it. A last line that has no end of line yet may be half written:
/// it is not counted, the answer ends before it and the next one starts there. The places and counts the directory keeps for this file are NOT used to
/// rule it out (they are a few seconds behind a file that is being written), the version and the time are.
pub fn tail(sh: &Shared, q: &Query, name: &str, from: u64, ln: u32, have_tell: usize, have_snap: usize) -> Value {
    let t0 = Instant::now();
    let path = {
        let lib = lock(&sh.lib);
        let Some(i) = lib.index_of(name) else { return json!({ "ok": false, "error": "this Journal is not in the library" }) };
        let f = &lib.files[i];
        let ver_ids: Vec<u32> = q.vers.iter().filter_map(|v| lib.vers.get(v)).collect();
        if (!q.vers.is_empty() && !ver_ids.contains(&f.ver)) || q.to.map_or(false, |b| f.t0 > b) || q.from.map_or(false, |a| f.t1 != 0 && f.t1 < a) {
            return json!({ "ok": true, "ruled": true });
        }
        sh.path_of_name(name)
    };
    let size = match std::fs::metadata(&path) { Ok(m) => m.len(), Err(e) => return json!({ "ok": false, "error": e.to_string() }) };
    // a file shorter than what was read, or one whose byte before `from` is not an end of line, is not the file that was read: start again
    if from > size { return json!({ "ok": true, "reset": true, "size": size }); }
    if from > 0 {
        let mut b = [0u8; 1];
        let before = std::fs::File::open(&path).and_then(|mut f| { f.seek(SeekFrom::Start(from - 1))?; f.read_exact(&mut b) });
        match before { Ok(()) if b[0] == b'\n' => {} Ok(()) => return json!({ "ok": true, "reset": true, "size": size }), Err(e) => return json!({ "ok": false, "error": e.to_string() }) }
    }
    let cut = match complete_end(&path, from, size) { Ok(c) => c, Err(e) => return json!({ "ok": false, "error": e.to_string() }) };
    let m = Matcher::new(q);
    let (mut n, mut ln_now, mut next, mut capped) = (0u32, ln, cut, false);
    let mut blk: BTreeMap<u64, u32> = BTreeMap::new();
    let mut kinds: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut forms: HashMap<String, (u32, String)> = HashMap::new();
    let (mut sn, mut sn_snap): (Vec<Snip>, Vec<Snip>) = (Vec::new(), Vec::new());
    if cut > from {
        let r = for_each_line_from(&path, from, |off, line| {
            if off >= cut { return false; }
            if ln_now as usize >= MAX_LINES { next = off; capped = true; return false; }   // (like the reading room: lines past the limit are not in the volume)
            if m.hit(line) {
                n += 1;
                *blk.entry(off >> TAIL_BLOCK).or_insert(0) += 1;
                let kind = kind_of(line).unwrap_or(b"");
                match kinds.get_mut(kind) { Some(c) => *c += 1, None => { kinds.insert(kind.to_vec(), 1); } }
                if let Some((at, len)) = m.anchor(line) {
                    let (ws, we) = word_around(line, at, len);
                    if we - ws <= 40 && (forms.len() < 400 || forms.contains_key(&String::from_utf8_lossy(&line[ws..we]).to_lowercase())) {
                        let w = String::from_utf8_lossy(&line[ws..we]);
                        let e = forms.entry(w.to_lowercase()).or_insert_with(|| (0, w.to_string()));
                        e.0 += 1;
                        if !e.1.chars().any(char::is_uppercase) && w.chars().any(char::is_uppercase) { e.1 = w.to_string(); }
                    }
                    let (slot, have) = if SNAPSHOT.contains(&kind) { (&mut sn_snap, have_snap) } else { (&mut sn, have_tell) };
                    if have + slot.len() < SNIPS {
                        slot.push(Snip { n: ln_now, kind: String::from_utf8_lossy(kind).into_owned(), t: time_of(line).unwrap_or(0), text: snippet(line, at, len, 56, 84) });
                    }
                }
            }
            ln_now += 1;
            true
        });
        if let Err(e) = r { return json!({ "ok": false, "error": e.to_string() }); }
    }
    let sn_json = |v: &Vec<Snip>| -> Vec<Value> { v.iter().map(|x| json!([x.n, x.kind, x.t, x.text])).collect() };
    json!({
        "ok": true, "size": size, "from": next, "ln": ln_now, "n": n, "capped": capped,
        "kinds": kinds.iter().map(|(k, c)| json!([String::from_utf8_lossy(k), c])).collect::<Vec<_>>(),
        "forms": forms.iter().map(|(k, (c, d))| json!([k, d, c])).collect::<Vec<_>>(),
        "tell": sn_json(&sn), "snap": sn_json(&sn_snap),
        "blk": blk.iter().map(|(k, c)| json!([k, c])).collect::<Vec<_>>(),
        "ms": t0.elapsed().as_secs_f64() * 1000.0,
    })
}

fn score(name: &str, needle: &[u8]) -> Option<u8> {
    let b = name.as_bytes();
    if !ci_contains(b, needle) { return None; }
    if b.len() >= needle.len() && b[..needle.len()].eq_ignore_ascii_case(needle) { return Some(0); }
    // the start of a later word
    let low = name.to_ascii_lowercase();
    if low.split(|c: char| !c.is_alphanumeric()).any(|w| w.as_bytes().starts_with(needle)) { return Some(1); }
    Some(2)
}

/// Names to offer while the person types: event kinds, game versions, systems and stations the directory knows. [{t, v, n}] with n = volumes.
pub fn suggest(lib: &Lib, text: &str, max: usize) -> Value {
    let needle = text.trim().to_ascii_lowercase().into_bytes();
    if needle.is_empty() { return json!([]); }
    let best = |names: &[String], take: usize| -> Vec<(u8, usize)> {
        let mut v: Vec<(u8, usize)> = names.iter().enumerate().skip(1).filter_map(|(i, n)| score(n, &needle).map(|s| (s, i))).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0).then(names[a.1].len().cmp(&names[b.1].len())).then(names[a.1].cmp(&names[b.1])));
        v.truncate(take);
        v
    };
    let mut out: Vec<Value> = Vec::new();
    let files_with = |f: &dyn Fn(&FileRec) -> bool| lib.files.iter().filter(|x| f(x)).count();
    for (_, i) in best(lib.kinds.all(), max.min(4)) {
        let k = i as u16;
        out.push(json!({ "t": "kind", "v": lib.kinds.name(i as u32), "n": files_with(&|f| f.count_of(k) > 0) }));
    }
    for (_, i) in best(lib.vers.all(), 2) {
        let v = i as u32;
        out.push(json!({ "t": "version", "v": lib.vers.name(v), "n": files_with(&|f| f.ver == v) }));
    }
    for (_, i) in best(lib.systems.all(), max.min(5)) {
        let s = i as u32;
        out.push(json!({ "t": "system", "v": lib.systems.name(s), "n": files_with(&|f| f.systems.binary_search(&s).is_ok()) }));
    }
    for (_, i) in best(lib.stations.all(), max.min(4)) {
        let s = i as u32;
        out.push(json!({ "t": "station", "v": lib.stations.name(s), "n": files_with(&|f| f.stations.binary_search(&s).is_ok()) }));
    }
    out.truncate(max);
    Value::Array(out)
}
