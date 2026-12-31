//! Journal library, part 7: the LIST of the Detailed Logbook. Every line of every Journal as one long list, newest first, and the answer to every question the page
//! can ask: words, systems, stations, fields, events, game versions, a time. The list is never made as a whole: what is kept is how many of its rows each Journal
//! has, and a row is found by counting. Events and versions alone come from the directory (no file is read for them) and the cards of a Journal (vol.rs) say which of
//! its lines they are. Anything else needs the lines: the Journals are read once, newest first, on low-priority threads; two bits a line are kept (found in what the
//! game wrote or what the row says, found only in the name of a field) and one for a line of the quiet kinds, so the switches of the page need no second reading.
//! A Journal that has grown is read from its last line on, also while older ones are still being read or the player has stopped that (`hist_follow`). The text of a line is read when the page shows it and is not kept.
//! No Journal is left out because its player never visited the system or station asked for (the directory knows the visits only, a line can name any place): those
//! with a visit are read first, so the first answer is as quick as if the others did not exist.
//! What the found lines add up to (per Journal, the words they sat in, the fields, the events) is asked with `files`.
//! The list moves only when the window asks (`look`), so the rows it then asks for (`rows`) are always those of the list it knows (`stamp`).
//! Nothing runs by itself, nothing is written, the game's files are only read.
use super::ask::{has_upper, kill_name, top, variants, Matcher, Query, Shown, Tally, FORMS_CAP, SPARK, TOP_FORMS, TOP_KINDS};
use super::side;
use super::dir::{FileRec, Lib, Names};
use super::lines::{after_time, for_each_line_from, kind_of, piece, piece_text, time_of, word_in, Word};
use super::vol::{Vol, LARGE, MAX_LINES};
use super::{lock, starts_a_line, Shared};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// rows given at once
const ROWS: usize = 200;
/// a Journal with at most this many found lines has the places of these lines kept, so a rare word's rows are shown without reading its Journals again
const FEW: usize = 24;
/// this much of a very long line is sent (its first fields: enough for a sentence)
const HEAD: usize = 1500;
/// the row numbers of this many Journals are kept, for scrolling
const MAPS: usize = 8;
/// a Journal that grew by less than this is read at once, on the asking thread
const SMALL: u64 = 2 << 20;
/// a reading of more than this is shared by up to READERS threads (one is enough for a few hundred Journals, and the game may be running)
const BIG: u64 = 64 << 20;
const READERS: usize = 4;
/// a Journal that could not be read (another program holds it) is tried again after this time
const AGAIN: Duration = Duration::from_secs(2);

static NEXT: AtomicU64 = AtomicU64::new(1);

/// one bit a line
#[derive(Default, Clone)]
struct Bits(Vec<u64>);
impl Bits {
    fn set(&mut self, i: u32) { let w = (i >> 6) as usize; if self.0.len() <= w { self.0.resize(w + 1, 0); } self.0[w] |= 1 << (i & 63); }
    fn take(&mut self, i: u32) -> bool { match self.0.get_mut((i >> 6) as usize) { Some(w) => { let was = *w >> (i & 63) & 1 == 1; *w &= !(1 << (i & 63)); was } None => false } }
    fn word(&self, w: usize) -> u64 { self.0.get(w).copied().unwrap_or(0) }
    /// where along `n` lines the set ones are: SPARK places, the fullest 255 (the little picture of a Journal)
    fn picture(&self, n: u32) -> Vec<u8> {
        let mut b = [0u32; SPARK];
        for (w, x) in self.0.iter().enumerate() { let mut x = *x; while x != 0 { let i = ((w as u64) << 6) + x.trailing_zeros() as u64; b[((i * SPARK as u64 / n.max(1) as u64) as usize).min(SPARK - 1)] += 1; x &= x - 1; } }
        let max = b.iter().copied().max().unwrap_or(0).max(1);
        b.iter().map(|x| (*x as u64 * 255 / max as u64) as u8).collect()
    }
}

/// What the found lines of one Journal add up to, as numbers of the search's own names (`Known`).
#[derive(Default, Clone)]
struct Sums { kinds: Vec<(u32, [u32; 2])>, forms: Vec<(u32, u32)>, fields: Vec<(u32, u32)> }

/// The names of one search: events, the words the text sat in (lower-case, and the way each was first written with a capital), field names.
struct Known { kinds: Names, forms: Names, shown: Vec<Vec<u8>>, fields: Names }

impl Sums {
    /// Adds what a reading found, or (`less`) takes away what a line had given that is read again.
    fn add(&mut self, t: &Tally, k: &mut Known, less: bool) {
        fn one(v: &mut Vec<(u32, u32)>, id: u32, c: u32, less: bool) { match v.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 = if less { x.1.saturating_sub(c) } else { x.1 + c }, None => if !less { v.push((id, c)); } } }
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let empty = self.kinds.is_empty();
        for (name, c) in &t.kinds {
            let id = k.kinds.id(&text(name));
            match self.kinds.iter_mut().find(|x| x.0 == id) { Some(x) => for i in 0..2 { x.1[i] = if less { x.1[i].saturating_sub(c[i]) } else { x.1[i] + c[i] }; }, None => if !less { self.kinds.push((id, *c)); } }
        }
        for (low, (c, disp)) in &t.forms {
            let low = text(low);
            let id = match k.forms.get(&low) { Some(i) => i, None => { if k.forms.len() > FORMS_CAP { continue; } let i = k.forms.id(&low); k.shown.resize(i as usize + 1, Vec::new()); i } };
            let s = &mut k.shown[id as usize];
            if s.is_empty() || !has_upper(s) && has_upper(disp) { *s = disp.clone(); }
            if empty { self.forms.push((id, *c)); } else { one(&mut self.forms, id, *c, less); }
        }
        for (name, c) in &t.fields { let id = k.fields.id(&text(name)); if empty { self.fields.push((id, *c)); } else { one(&mut self.fields, id, *c, less); } }
    }
}

/// What the words of a list found in one Journal.
#[derive(Default, Clone)]
struct Found {
    /// the size the Journal had, the number of its lines looked at and where the last of them begins (it may have been half written: it is looked at again)
    size: u64,
    n: u32,
    last: u64,
    /// the time of the last line, and of the one before it (a line without a time has the time of the line before it)
    now: [i64; 2],
    /// what the page has not been told yet is what has a higher number than the one it knows
    seq: u64,
    value: Bits,
    name: Bits,
    quiet: Bits,
    /// found lines: [in a value, in a field name only] of the usual kinds, and of the quiet ones
    count: [u32; 2],
    quiet_count: [u32; 2],
    /// (line, where it begins, its length) of the found lines, while they are few
    few: Option<Vec<(u32, u32, u32)>>,
    sums: Sums,
}

/// The words of a list, ready for reading: for every kind the matcher of the words its row does not say anyway.
/// `all[0]` is the question as it was asked, `span` its time (UTC seconds, the end is still in it).
pub(super) struct Words { by_kind: HashMap<Vec<u8>, usize>, all: Vec<Matcher>, kinds: HashSet<Vec<u8>>, hide: HashSet<Vec<u8>>, span: Option<(i64, i64)>, typed: Vec<String>,
    /// every word, field and place asked for, in the ways it can be written: what is shown of a line that is too long to be sent (`reasons`)
    why: Vec<Vec<Word>> }

impl Words {
    /// `fixed` = [word (its number), kind, what the line has in it or nothing, the row's words]: what the rows of a kind say themselves, beside the game's values.
    fn new(q: &Query, fixed: &[(usize, String, String, String)], hide: &[String]) -> Words {
        let mut w = Words { by_kind: HashMap::new(), all: vec![Matcher::new(q)], kinds: q.kinds.iter().map(|k| k.as_bytes().to_vec()).collect(), hide: hide.iter().map(|k| k.as_bytes().to_vec()).collect(),
            span: if q.from.is_some() || q.to.is_some() { Some((q.from.unwrap_or(i64::MIN), q.to.unwrap_or(i64::MAX))) } else { None }, typed: q.words.clone(),
            why: q.words.iter().chain(&q.fields).chain(&q.systems).chain(&q.stations).map(|w| variants(w).into_iter().map(Word::new).collect()).collect() };
        let (mut said, mut same): (HashMap<&str, (u16, Vec<Shown>)>, HashMap<u16, usize>) = (HashMap::new(), HashMap::new());
        for (i, kind, has, text) in fixed {
            let Some(word) = q.words.get(*i) else { continue };
            let e = said.entry(kind).or_default();
            if has.is_empty() { e.0 |= 1 << i; } else { e.1.push(Shown { word: word.clone(), kind: kind.clone(), has: has.clone(), text: text.clone() }); }
        }
        for (kind, (mask, shown)) in said {
            let plain = shown.is_empty();
            let at = if let (true, Some(i)) = (plain, same.get(&mask)) { *i } else {
                let rest = Query { words: q.words.iter().enumerate().filter(|(i, _)| mask >> i & 1 == 0).map(|(_, w)| w.clone()).collect(), shown, tz: q.tz.clone(), kinds: q.kinds.clone(),
                    systems: q.systems.clone(), stations: q.stations.clone(), fields: q.fields.clone(), ..Default::default() };   // (what the row says stands for a word, never for a place or a field)
                w.all.push(Matcher::new(&rest));
                if plain { same.insert(mask, w.all.len() - 1); }
                w.all.len() - 1
            };
            w.by_kind.insert(kind.as_bytes().to_vec(), at);
        }
        w
    }

    /// Why a line that is sent only in part is an answer: for every word [the field that has it, what is in the field, cut around the word]. A name the game
    /// writes for itself ($int_fuelscoop...;) is only given when no other text has the word. The window leaves out what its sentence says already.
    fn reasons(&self, line: &[u8]) -> Vec<Value> {
        fn text(v: &Value) -> Option<Cow<'_, str>> { match v { Value::String(s) => Some(Cow::Borrowed(s)), Value::Null | Value::Array(_) | Value::Object(_) => None, x => Some(Cow::Owned(x.to_string())) } }
        // (value: the first field with the word in what it holds; code: the same, of the game's own names; name: the first field with the word in its name)
        #[derive(Default)]
        struct Seen { value: Option<Value>, code: Option<Value>, name: Option<Value> }
        fn walk(v: &Value, key: &str, ways: &[Word], out: &mut Seen) {
            if out.value.is_some() { return; }
            match v {
                Value::Object(m) => for (k, x) in m {
                    if out.name.is_none() && ways.iter().any(|w| w.is_in(k.as_bytes())) { let t = text(x).unwrap_or_default(); let (s, e) = piece(t.as_bytes(), 0, 0, 0, 90); out.name = Some(json!([k, piece_text(&t.as_bytes()[s..e], false, e < t.len())])); }
                    walk(x, k, ways, out);
                },
                Value::Array(a) => for x in a { walk(x, key, ways, out); },
                _ => {
                    let Some(t) = text(v).filter(|_| key != "timestamp" && key != "event") else { return };
                    let Some((at, n)) = ways.iter().find_map(|w| w.find(t.as_bytes())) else { return };
                    let code = t.starts_with('$');
                    if code && out.code.is_some() { return; }
                    let (s, e) = piece(t.as_bytes(), at, n, 30, 60);
                    let r = Some(json!([key, piece_text(&t.as_bytes()[s..e], s > 0, e < t.len())]));
                    if code { out.code = r; } else { out.value = r; }
                }
            }
        }
        let whole = serde_json::from_slice::<Value>(line).ok();
        self.why.iter().filter_map(|ways| match &whole {
            Some(v) => { let mut s = Seen::default(); walk(v, "", ways, &mut s); s.value.or(s.code).or(s.name) }
            // (no JSON, the game wrote a value that none has: the piece as it stands)
            None => { let (at, n) = ways.iter().find_map(|w| { let (a, b) = word_in(line, w, after_time(line), &mut Vec::new()); a.or(b) })?; let (s, e) = piece(line, at, n, 30, 60); Some(json!(["", piece_text(&line[s..e], s > 0, e < line.len())])) }
        }).collect()
    }

    /// Is this line an answer? Some(true): only by the name of a field. The question as it stands is asked first, so the words and fields are counted as they are in
    /// the line; what the row says itself is only asked for a line that has a word nowhere or in a field name alone.
    fn judge(&self, line: &[u8], at: i64, t: &mut Tally) -> Option<bool> {
        let kind = kind_of(line).unwrap_or(b"");
        if !self.kinds.is_empty() && !self.kinds.contains(kind) || self.span.is_some_and(|(a, b)| at < a || at > b) { return None; }
        let first = self.all[0].look(line, &mut t.names);
        if let Some(x) = first.as_ref().filter(|x| !x.name_only) { t.count(kind, line, false); t.word(line, x); return Some(false); }
        let more = self.by_kind.get(kind).and_then(|i| self.all[*i].look(line, &mut t.names));
        let by_name = match (&first, more) { (_, Some(x)) => x.name_only, (Some(_), None) => { self.all[0].look(line, &mut t.names); true } (None, None) => return None };
        t.count(kind, line, by_name);
        Some(by_name)
    }

    /// Reads a Journal from where `f` ended. False: it was stopped, or could not be read.
    fn read(&self, path: &std::path::Path, f: &mut Found, known: &Mutex<Known>, stop: &AtomicBool) -> bool {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if f.n > 0 && (len < f.size || !starts_a_line(path, f.last)) { *f = Found::default(); }
        if f.n == 0 { f.few = Some(Vec::new()); }
        else {
            // (the last line is looked at again)
            f.n -= 1;
            let (i, q) = (f.n, f.quiet.take(f.n) as usize);
            let by = [f.value.take(i), f.name.take(i)];
            for k in 0..2 { if by[k] { if q == 1 { f.quiet_count[k] -= 1; } else { f.count[k] -= 1; } } }
            if let Some(few) = f.few.as_mut() { few.retain(|x| x.0 != i); }
            // (and what it had added to the sums goes: its bytes still stand in the file as they were then)
            if by[0] || by[1] {
                let mut b = vec![0u8; f.size.saturating_sub(f.last).min((super::lines::MAX_LINE + 2) as u64) as usize];
                if std::fs::File::open(path).and_then(|mut x| { x.seek(SeekFrom::Start(f.last))?; x.read_exact(&mut b) }).is_err() { return false; }
                if let Some(e) = b.iter().position(|c| *c == b'\n') { b.truncate(e); }
                if b.last() == Some(&b'\r') { b.pop(); }
                let mut t = Tally::default();
                self.judge(&b, f.now[0], &mut t);
                f.sums.add(&t, &mut lock(known), true);
            }
            f.now[0] = f.now[1];
        }
        let (mut t, mut whole) = (Tally::default(), true);
        let r = for_each_line_from(path, f.last, |off, line| {
            if stop.load(Ordering::Relaxed) { whole = false; return false; }
            if f.n as usize >= MAX_LINES { return false; }
            let i = f.n;
            f.n += 1;
            f.last = off;
            f.now[1] = f.now[0];
            if self.span.is_some() { f.now[0] = time_of(line).unwrap_or(f.now[0]); }
            if let Some(by_name) = self.judge(line, f.now[0], &mut t) {
                let k = by_name as usize;
                if k == 0 { f.value.set(i); } else { f.name.set(i); }
                if self.hide.contains(kind_of(line).unwrap_or(b"")) { f.quiet.set(i); f.quiet_count[k] += 1; } else { f.count[k] += 1; }
                if let Some(few) = f.few.as_mut() { if few.len() < FEW { few.push((i, off as u32, line.len() as u32)); } else { f.few = None; } }
            }
            true
        });
        if !whole || r.is_err() { return false; }   // (what was read is thrown away: the next pass reads it again, nothing is counted twice)
        f.sums.add(&t, &mut lock(known), false);
        f.size = r.unwrap_or(f.size);
        true
    }
}

/// The reading for the words of one list. It is shared with the thread that reads.
pub(super) struct Search {
    words: Words,
    found: Mutex<HashMap<String, Found>>,
    known: Mutex<Known>,
    pub(super) stop: AtomicBool,
    pub(super) running: AtomicBool,
    /// Journals read by the pass that runs (or ran last), and how many it has to read
    done: AtomicU32,
    of: AtomicU32,
    /// moves with every Journal read
    seen: AtomicU64,
    /// Journals the last pass could not read, and when it ended
    bad: AtomicU32,
    ended: Mutex<Option<Instant>>,
    /// bytes and milliseconds of the last pass
    bytes: AtomicU64,
    ms: AtomicU64,
    /// the directory's number when nothing was left to read
    calm: AtomicU64,
    /// the newest Journal there was when a reading last began (its sort key): what came after it is not in that reading
    newest: Mutex<String>,
    /// Journals the running pass has not read yet: they are its own, `hist_follow` leaves them alone
    waits: Mutex<HashSet<String>>,
    /// when `hist_follow` last could not read a Journal
    held: Mutex<Option<Instant>>,
}

impl Search {
    fn new(words: Words) -> Search {
        let z = || AtomicU64::new(0);
        Search { words, found: Mutex::default(), known: Mutex::new(Known { kinds: Names::new(), forms: Names::new(), shown: vec![Vec::new()], fields: Names::new() }), stop: AtomicBool::new(false), running: AtomicBool::new(false),
            done: AtomicU32::new(0), of: AtomicU32::new(0), seen: z(), bad: AtomicU32::new(0), ended: Mutex::default(), bytes: z(), ms: z(), calm: z(), newest: Mutex::default(), waits: Mutex::default(), held: Mutex::default() }
    }
}

/// What a list shows.
#[derive(Default, Clone)]
struct Want { kinds: Vec<String>, hide: Vec<String>, quiet: bool, names: bool, vers: Vec<String>, from: Option<i64>, to: Option<i64>,
    /// something only the lines can answer: a word, a place, a field, a time
    text: bool,
    /// a place is asked for: the Journals that visited it are read first
    systems: Vec<String>, stations: Vec<String> }

impl Want {
    /// Why no line of a Journal can be an answer: 0 its game version, 1 its time (None: it can).
    fn rules_out(&self, vers: &[u32], f: &FileRec) -> Option<usize> {
        if !self.vers.is_empty() && !vers.contains(&f.ver) { return Some(0); }
        if self.from.is_some_and(|a| f.t1 != 0 && f.t1 < a) || self.to.is_some_and(|b| f.t0 > b) { return Some(1); }
        None
    }
    fn ver_ids(&self, lib: &Lib) -> Vec<u32> { self.vers.iter().filter_map(|v| lib.vers.get(v)).collect() }
}

/// The rows of one Journal in the list (a Journal without a row has none of these).
#[derive(Clone, PartialEq, Debug)]
struct Seg { name: String, rows: u32 }

#[derive(Default)]
pub struct Hist {
    id: u64,
    want: Want,
    search: Option<Arc<Search>>,
    /// newest Journal first, and the number of rows before each
    segs: Vec<Seg>,
    before: Vec<u64>,
    total: u64,
    hidden: u64,
    names: u64,
    files: usize,
    /// Journals left out by their version, by their time
    out: [usize; 2],
    /// what the list cannot have: lines past the cards' limit (Journals), lines too long to be read, Journals that end in the middle of a line
    cut: usize,
    long_lines: usize,
    long_in: Vec<String>,
    half: usize,
    stamp: u64,
    /// the directory's number and the reading's number the list was made of
    made_of: (u64, u64),
    maps: VecDeque<(String, Arc<Vec<u32>>)>,
    /// Journals of more lines than the cards go: how many lines of each kind stand in the first MAX_LINES (name -> size, counts)
    long: HashMap<String, (u64, HashMap<String, u32>)>,
}

impl Hist {
    pub fn clear(&mut self) {
        if let Some(s) = &self.search { s.stop.store(true, Ordering::SeqCst); }
        *self = Hist::default();
    }

    /// The numbers of the list, made again. Gives (rows that came on top, whether the rest is the same list as before).
    fn settle(&mut self, lib: &Lib) -> (u64, bool) {
        let ids = |l: &[String]| -> Vec<bool> { let mut v = vec![false; lib.kinds.len()]; for k in l { if let Some(i) = lib.kinds.get(k) { v[i as usize] = true; } } v };
        let (hide, chosen) = (ids(&self.want.hide), ids(&self.want.kinds));
        let any = self.want.kinds.is_empty();
        let old = std::mem::take(&mut self.segs);
        (self.hidden, self.names, self.cut, self.long_lines, self.half, self.out) = (0, 0, 0, 0, 0, [0, 0]);
        self.long_in.clear();
        let vers = self.want.ver_ids(lib);
        let begun = lib.files.last().map_or(0, |f| f.t0 - super::STILL_WRITTEN);   // (a Journal that ended before this is finished: half a line at its end stays half)
        self.files = lib.files.len();
        let mut found = self.search.as_ref().map(|s| lock(&s.found));
        if let Some(f) = found.as_mut() { if f.len() > lib.files.len() { let have: HashSet<&str> = lib.files.iter().map(|x| x.name.as_str()).collect(); f.retain(|n, _| have.contains(n.as_str())); } }
        for f in lib.files.iter().rev() {
            let (mut rows, mut quiet) = (0u32, 0u32);
            if f.lines as usize > MAX_LINES { self.cut += 1; }
            if !f.long.is_empty() { self.long_lines += f.long.len(); if self.long_in.len() < 3 { self.long_in.push(f.name.clone()); } }
            if f.half && f.t1 < begun { self.half += 1; }
            if let Some(why) = self.want.rules_out(&vers, f) { self.out[why] += 1; continue; }
            if let Some(found) = found.as_ref() {
                let Some(x) = found.get(&f.name) else { continue };
                let k = self.want.names as usize;
                rows = x.count[0] + if k == 1 { x.count[1] } else { 0 };
                quiet = x.quiet_count[0] + if k == 1 { x.quiet_count[1] } else { 0 };
                self.names += x.count[1] as u64 + if self.want.quiet { 0 } else { x.quiet_count[1] as u64 };
            } else if let Some((_, counts)) = self.long.get(&f.name).filter(|_| f.lines as usize > MAX_LINES) {
                for (k, n) in counts { if any || self.want.kinds.contains(k) { if self.want.hide.contains(k) { quiet += n; } else { rows += n; } } }
            } else {
                let mut known = 0u32;
                for (k, n) in f.kinds.iter() {
                    known += n;
                    if any || chosen[*k as usize] { if hide[*k as usize] { quiet += n; } else { rows += n; } }
                }
                if any { rows += f.lines.saturating_sub(known); }   // (lines without an event name)
            }
            if self.want.quiet { self.hidden += quiet as u64; } else { rows += quiet; }
            if rows > 0 { self.segs.push(Seg { name: f.name.clone(), rows }); }
        }
        drop(found);
        self.before = Vec::with_capacity(self.segs.len());
        self.total = 0;
        for s in &self.segs { self.before.push(self.total); self.total += s.rows as u64; }
        self.stamp += 1;
        // is it the old list with rows added on top (a Journal that is being written, a new one) and at the end (older ones that were read)?
        let Some(first) = old.first() else { return (0, true) };
        let Some(p) = self.segs.iter().position(|s| s.name == first.name) else { return (0, false) };
        let same = self.segs[p].rows >= first.rows && self.segs.len() - p >= old.len() && self.segs[p + 1..].iter().zip(&old[1..]).all(|(a, b)| a == b);
        if same { self.maps.retain(|m| m.0 != first.name || self.segs[p].rows == first.rows); } else { self.maps.clear(); }
        (self.before[p] + (self.segs[p].rows.saturating_sub(first.rows)) as u64, same)
    }

    /// (place in `segs`, the row's number in its Journal counted from the Journal's first row) of a row of the list.
    fn place(&self, i: u64) -> Option<(usize, u32)> {
        if i >= self.total { return None; }
        let s = self.before.partition_point(|b| *b <= i) - 1;
        Some((s, self.segs[s].rows - 1 - (i - self.before[s]) as u32))
    }

    /// The line numbers of a Journal's rows, oldest first.
    fn map(&mut self, sh: &Shared, s: usize) -> Result<Arc<Vec<u32>>, String> {
        let seg = self.segs[s].clone();
        if let Some(p) = self.maps.iter().position(|m| m.0 == seg.name) {
            let m = self.maps.remove(p).ok_or("gone")?;
            let r = Arc::clone(&m.1);
            self.maps.push_back(m);
            return Ok(r);
        }
        let mut v: Vec<u32> = Vec::with_capacity(seg.rows as usize);
        if let Some(se) = &self.search {
            let found = lock(&se.found);
            let f = found.get(&seg.name).ok_or("gone")?;
            for w in 0..f.value.0.len().max(f.name.0.len()) {
                let mut b = f.value.word(w) | if self.want.names { f.name.word(w) } else { 0 };
                if self.want.quiet { b &= !f.quiet.word(w); }
                while b != 0 { v.push(((w as u32) << 6) + b.trailing_zeros()); b &= b - 1; }
            }
        } else {
            let vol = sh.vol_to(&seg.name, None)?;
            let any = self.want.kinds.is_empty();
            let keep: Vec<bool> = vol.kt.iter().map(|k| (any || self.want.kinds.contains(k)) && !(self.want.quiet && self.want.hide.contains(k))).collect();
            v.extend(vol.kind.iter().enumerate().filter(|(_, k)| keep[**k as usize]).map(|(i, _)| i as u32));
        }
        let v = Arc::new(v);
        self.maps.push_back((seg.name, Arc::clone(&v)));
        while self.maps.len() > MAPS { self.maps.pop_front(); }
        Ok(v)
    }

    /// Where a line stands in the list (or, when it has no row, the row after it).
    fn row_of(&mut self, sh: &Shared, name: &str, line: u32) -> Option<u64> {
        let s = self.segs.iter().position(|x| x.name == name)?;
        let m = self.map(sh, s).ok()?;
        let k = (m.partition_point(|x| *x < line) as u32).min(self.segs[s].rows - 1);
        Some(self.before[s] + (self.segs[s].rows - 1 - k) as u64)
    }
}

impl Shared {
    /// The cards of a Journal, long enough for a line (None: for all its lines): a volume in the cache that is short is extended by the new bytes only.
    pub(super) fn vol_to(&self, name: &str, line: Option<u32>) -> Result<Arc<Vol>, String> {
        let have = lock(&self.cache).get(name);
        let Some(v) = have else { return self.vol(name, false) };
        // (its last line may have been half written when it was read: that one is asked of the file again when the file has grown)
        if v.trunc || line.is_some_and(|l| (l as usize) + 1 < v.n()) { return Ok(v); }
        let path = self.path_of_name(name);
        if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) == v.size { return Ok(v); }
        match v.extended(&path) { Ok(x) => { let x = Arc::new(x); lock(&self.cache).put(Arc::clone(&x)); Ok(x) } Err(_) => self.vol(name, true) }
    }

    /// What the game writes while a pass still reads the older Journals, or after the player has stopped it: the Journals that are read already and have grown, the
    /// newest one, and those that are newer than the pass. They are read here, on the asking thread, and the numbers of the pass stay what they are.
    /// No line can be counted twice: a Journal the pass still has to read is not touched, and the pass never comes back to one it has read.
    fn hist_follow(&self, s: &Search, want: &Want) {
        if lock(&s.held).is_some_and(|t| t.elapsed() < AGAIN) { return; }
        let todo: Vec<(String, u64)> = {
            let (lib, found, waits) = (lock(&self.lib), lock(&s.found), lock(&s.waits));
            let kinds: Vec<u16> = want.kinds.iter().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect();
            let vers = want.ver_ids(&lib);
            let newest = lock(&s.newest).clone();
            lib.files.iter().rev().filter_map(|f| {
                if f.lines == 0 || waits.contains(&f.name) || want.rules_out(&vers, f).is_some() || !want.kinds.is_empty() && !kinds.iter().any(|k| f.count_of(*k) > 0) { return None; }
                match found.get(&f.name) {
                    Some(x) => (x.size != f.size && !(x.n as usize >= MAX_LINES && x.size < f.size)).then(|| (f.name.clone(), f.size.saturating_sub(x.size))),
                    None => (f.key >= newest).then(|| (f.name.clone(), f.size)),
                }
            }).collect()
        };
        let mut bytes = 0;
        for (name, b) in todo {
            if bytes > 0 && bytes + b > 4 * SMALL { return; }   // (the rest with the next question, a quarter of a second later)
            bytes += b;
            let mut f = lock(&s.found).get(&name).cloned().unwrap_or_default();
            if s.words.read(&self.path_of_name(&name), &mut f, &s.known, &AtomicBool::new(false)) {
                let mut found = lock(&s.found);
                f.seq = s.seen.fetch_add(1, Ordering::SeqCst) + 1;
                found.insert(name, f);
                *lock(&s.held) = None;
            } else { *lock(&s.held) = Some(Instant::now()); return; }
        }
    }

    /// Journals of a list that needs the lines which have not been read yet, or have grown. A small piece is read here, more of it on threads.
    /// `hold`: the player stopped the reading. Then only what the game writes is followed, the older Journals stay unread.
    fn hist_read(self: &Arc<Self>, s: &Arc<Search>, want: &Want, hold: bool) {
        if hold || s.running.load(Ordering::SeqCst) { self.hist_follow(s, want); return; }
        let rev = self.rev.load(Ordering::SeqCst);
        if s.calm.load(Ordering::SeqCst) == rev { return; }
        s.stop.store(false, Ordering::SeqCst);   // (it had been stopped when the page was left, and is asked again)
        // (name, bytes to read, was it read before)
        let todo: Vec<(String, u64)> = {
            let (lib, found) = (lock(&self.lib), lock(&s.found));
            let kinds: Vec<u16> = want.kinds.iter().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect();
            let (vers, sys, st): (_, Vec<u32>, Vec<u32>) = (want.ver_ids(&lib), want.systems.iter().filter_map(|x| lib.systems.get(x)).collect(), want.stations.iter().filter_map(|x| lib.stations.get(x)).collect());
            let (mut first, mut then) = (Vec::new(), Vec::new());
            if let Some(f) = lib.files.last() { *lock(&s.newest) = f.key.clone(); }
            for f in lib.files.iter().rev() {
                if f.lines == 0 || want.rules_out(&vers, f).is_some() || !want.kinds.is_empty() && !kinds.iter().any(|k| f.count_of(*k) > 0) { continue; }
                let had = found.get(&f.name).map(|x| (x.size, x.n as usize));
                if had.is_some_and(|(size, n)| size == f.size || n >= MAX_LINES && size < f.size) { continue; }
                let visited = (sys.is_empty() || sys.iter().any(|x| f.systems.binary_search(x).is_ok())) && (st.is_empty() || st.iter().any(|x| f.stations.binary_search(x).is_ok()));
                let work = (f.name.clone(), f.size.saturating_sub(had.map_or(0, |h| h.0)));
                // (the newest one too: it is the one the game writes to, and is followed from the moment it was read)
                if had.is_some() || visited || first.is_empty() && then.is_empty() { first.push(work); } else { then.push(work); }
            }
            first.append(&mut then);
            first
        };
        if todo.is_empty() { s.calm.store(rev, Ordering::SeqCst); return; }
        // (Journals that could not be read are not asked for four times a second)
        if s.bad.load(Ordering::SeqCst) as usize >= todo.len() && lock(&s.ended).is_some_and(|t| t.elapsed() < AGAIN) { return; }
        let todo: Vec<(String, u64, PathBuf)> = todo.into_iter().map(|(n, b)| { let p = self.path_of_name(&n); (n, b, p) }).collect();
        let bytes = todo.iter().map(|x| x.1).sum::<u64>();
        *lock(&s.waits) = todo.iter().map(|x| x.0.clone()).collect();
        s.done.store(0, Ordering::SeqCst);
        s.bad.store(0, Ordering::SeqCst);
        s.of.store(todo.len() as u32, Ordering::SeqCst);
        s.bytes.store(0, Ordering::SeqCst);
        let t0 = Instant::now();
        // the answers go into the list in the order of `todo`, whoever is ready first: a list that grows at its end does not move under the reader
        struct Line { next: usize, ready: BTreeMap<usize, Option<Found>> }
        let line = Mutex::new(Line { next: 0, ready: BTreeMap::new() });
        let at = AtomicUsize::new(0);
        let s2 = Arc::clone(s);
        let work = move |s: &Search| loop {
            let i = at.fetch_add(1, Ordering::SeqCst);
            let Some((name, b, path)) = todo.get(i) else { break };
            if s.stop.load(Ordering::Relaxed) { break; }
            let mut f = lock(&s.found).get(name).cloned().unwrap_or_default();   // (what is known stays in the list meanwhile)
            let ok = s.words.read(path, &mut f, &s.known, &s.stop);
            if !ok && s.stop.load(Ordering::SeqCst) { break; }
            if !ok { s.bad.fetch_add(1, Ordering::SeqCst); }
            s.bytes.fetch_add(*b, Ordering::SeqCst);
            let mut l = lock(&line);
            l.ready.insert(i, ok.then_some(f));
            while let Some(x) = { let n = l.next; l.ready.remove(&n) } {
                if let Some(mut f) = x { let mut found = lock(&s.found); f.seq = s.seen.fetch_add(1, Ordering::SeqCst) + 1; found.insert(todo[l.next].0.clone(), f); lock(&s.waits).remove(&todo[l.next].0); }
                l.next += 1;
                s.done.fetch_add(1, Ordering::SeqCst);
            }
        };
        let end = move |s: &Search| { s.ms.store(t0.elapsed().as_millis() as u64, Ordering::SeqCst); *lock(&s.ended) = Some(Instant::now()); lock(&s.waits).clear(); s.running.store(false, Ordering::SeqCst); };
        if bytes < SMALL { work(s); end(s); return; }
        s.running.store(true, Ordering::SeqCst);
        let spawned = std::thread::Builder::new().name("GRAVITAS jlib hist".into()).spawn(move || {
            super::low_priority();
            let _end = crate::guard::AtEnd(|| end(&s2));
            let n = if bytes < BIG { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, READERS) };
            std::thread::scope(|sc| {
                for _ in 1..n { let _ = std::thread::Builder::new().name("GRAVITAS jlib hist".into()).spawn_scoped(sc, || { super::low_priority(); work(&s2); }); }
                work(&s2);
            });
        });
        if spawned.is_err() { s.running.store(false, Ordering::SeqCst); }
    }

    /// The window's question a few times a second: what is new. With `q` it is a new list (`kinds`, `systems`, `stations`, `fields`, `vers`, `words`, `from`, `to`,
    /// `hide` = the quiet kinds, `quiet` = they are left out, `fixed` = what the rows say themselves, `tz`, `names` = lines that have the words only as a field
    /// name too), else `id` is the list it has. `hold`: see hist_read.
    /// `at` = [Journal, line] of the row at the top of the screen: when the list is not simply the old one with rows on top, `front` says how far that row moved.
    pub fn hist_look(self: &Arc<Self>, a: &Value) -> Value {
        if !self.enabled.load(Ordering::SeqCst) { return json!({ "ok": false, "enabled": false }); }
        // (`stop`: the page is left during a search. What was read stays, the next look goes on from there)
        if a.get("stop").and_then(Value::as_bool) == Some(true) {
            let h = lock(&self.hist[side()]);
            if let Some(s) = h.search.as_ref().filter(|_| a.get("id").and_then(Value::as_u64) == Some(h.id)) { s.stop.store(true, Ordering::SeqCst); }
            return json!({ "ok": true, "enabled": true });
        }
        self.keep_up(true, false);
        let mut h = lock(&self.hist[side()]);
        let fresh = a.get("q").is_some_and(Value::is_object);
        if fresh {
            let q = &a["q"];
            let list = |k: &str| -> Vec<String> { q.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default() };
            let flag = |k: &str| q.get(k).and_then(Value::as_bool).unwrap_or(false);
            let mut ask = Query::from_json(q);
            ask.shown.clear();
            let want = Want { kinds: list("kinds"), hide: list("hide"), quiet: flag("quiet"), names: flag("names"), vers: ask.vers.clone(), from: ask.from, to: ask.to,
                text: ask.needs_text() || ask.from.is_some() || ask.to.is_some(), systems: ask.systems.clone(), stations: ask.stations.clone() };
            // (the switches of a list with words need no new reading: only what is asked decides about that)
            let asked = json!(["words", "kinds", "tz", "fixed", "hide", "systems", "stations", "fields", "vers", "from", "to"].map(|k| q.get(k))).to_string();
            let old = h.search.take();
            let long = std::mem::take(&mut h.long);
            let search = if !want.text { if let Some(s) = old { s.stop.store(true, Ordering::SeqCst); } None } else {
                match old { Some(s) if lock(&self.hist_asked[side()]).as_str() == asked => Some(s), old => {
                    if let Some(s) = old { s.stop.store(true, Ordering::SeqCst); }
                    let fixed: Vec<(usize, String, String, String)> = q.get("fixed").and_then(Value::as_array).map(|a| a.iter().take(6000).filter_map(|x| { let s = |i: usize| x.get(i).and_then(Value::as_str).unwrap_or("").to_string(); Some((x.get(0)?.as_u64()? as usize, s(1), s(2), s(3))) }).filter(|x| x.0 < 16 && !x.1.is_empty()).collect()).unwrap_or_default();
                    Some(Arc::new(Search::new(Words::new(&ask, &fixed, &want.hide))))
                } }
            };
            *lock(&self.hist_asked[side()]) = asked;
            h.clear();
            h.id = NEXT.fetch_add(1, Ordering::SeqCst);
            h.want = want;
            h.search = search;
            h.long = long;
        } else if h.id == 0 || a.get("id").and_then(Value::as_u64) != Some(h.id) { return json!({ "ok": true, "gone": true }); }
        let hold = a.get("hold").and_then(Value::as_bool) == Some(true);
        if let Some(s) = h.search.clone() { let want = h.want.clone(); self.hist_read(&s, &want, hold); }
        else {
            // a Journal longer than its cards: its first MAX_LINES lines are the ones there are rows of
            let long: Vec<(String, u64)> = { let lib = lock(&self.lib); lib.files.iter().filter(|f| f.lines as usize > MAX_LINES).map(|f| (f.name.clone(), f.size)).collect() };
            for (name, size) in long {
                if h.long.contains_key(&name) { continue; }   // (its first lines stay what they are)
                if let Ok(v) = self.vol(&name, false) { let mut c: HashMap<String, u32> = HashMap::new(); for k in &v.kind { *c.entry(v.kt[*k as usize].clone()).or_insert(0) += 1; } h.long.insert(name, (size, c)); }
            }
        }
        let of = (self.rev.load(Ordering::SeqCst), h.search.as_ref().map_or(0, |s| s.seen.load(Ordering::SeqCst)));
        let (mut front, mut keep, mut moved) = (0i64, true, false);
        if fresh || of != h.made_of {
            let at = a.get("at").and_then(|x| Some((x.get(0)?.as_str()?.to_string(), x.get(1)?.as_u64()? as u32))).filter(|_| !fresh);
            let was = at.as_ref().and_then(|(n, l)| h.row_of(self, n, *l));
            let total = h.total;
            let (f, k) = { let lib = lock(&self.lib); h.settle(&lib) };
            (front, keep) = (f as i64, k);
            if !keep { front = match (&at, was) { (Some((n, l)), Some(w)) => h.row_of(self, n, *l).map_or(0, |x| x as i64 - w as i64), _ => 0 }; }
            h.made_of = of;
            moved = fresh || !keep || h.total != total;
        }
        let (done, all, run) = h.search.as_ref().map_or((0, 0, false), |s| (s.done.load(Ordering::SeqCst), s.of.load(Ordering::SeqCst), s.running.load(Ordering::SeqCst)));
        let (bad, bytes, ms) = h.search.as_ref().map_or((0, 0, 0), |s| (s.bad.load(Ordering::SeqCst), s.bytes.load(Ordering::SeqCst), s.ms.load(Ordering::SeqCst)));
        let held = h.search.as_ref().is_some_and(|s| lock(&s.held).is_some());
        let lines = lock(&self.lib).lines();
        // (the ships' names as the game shows them, once: the window writes them into its sentences)
        let ships = if a.get("ships").and_then(Value::as_bool) == Some(true) { json!(crate::live::ship_names()) } else { Value::Null };
        let p = lock(&self.prog);
        json!({ "ok": true, "enabled": true, "ships": ships, "id": h.id, "stamp": h.stamp, "total": h.total, "hidden": h.hidden, "names": h.names, "files": h.files, "cut": h.cut, "front": front, "keep": keep, "moved": moved, "rev": self.rev.load(Ordering::SeqCst), "seen": of.1, "lines": lines, "text": h.want.text, "bytes": bytes, "ms": ms,
            "out": { "ver": h.out[0], "time": h.out[1] }, "miss": { "long": h.long_lines, "in": h.long_in, "half": h.half, "big": p.big, "unread": p.unread.max(bad as usize).max(held as usize) },
            "read": done, "of": all, "run": run, "scanning": self.scanning.load(Ordering::SeqCst), "done": p.done, "todo": p.total, "days": self.days.load(Ordering::SeqCst), "older": p.older })
    }

    /// Rows of the list, from row `from` on. A row: [Journal (its number in `files`), line, time, kind, the line (its beginning, when it is very long), its length,
    /// the name of a Thargoid worked out from the reward or null, 1 when only the beginning was sent, and then why it was found (`reasons`)].
    pub fn hist_rows(&self, id: u64, from: u64, n: usize) -> Value {
        let mut h = lock(&self.hist[side()]);
        if h.id == 0 || id != h.id { return json!({ "ok": true, "gone": true }); }
        let to = h.total.min(from.saturating_add(n.min(ROWS) as u64));
        let (mut files, mut rows, mut i, mut err): (Vec<String>, Vec<Value>, u64, Option<String>) = (Vec::new(), Vec::new(), from, None);
        while i < to {
            let Some((s, _)) = h.place(i) else { break };
            let end = to.min(h.before[s] + h.segs[s].rows as u64);
            let name = h.segs[s].name.clone();
            match self.hist_part(&mut h, s, i, end) {
                Ok(v) => for (line, ts, kind, text, len, why) in v {
                    let made = text.as_ref().and_then(|t| kill_name(t.as_bytes()));
                    rows.push(match why { None => json!([files.len(), line, ts, kind, text, len, made, 0]), Some(w) => json!([files.len(), line, ts, kind, text, len, made, 1, w]) });
                },
                Err(e) => { err = Some(e); for _ in i..end { rows.push(Value::Null); } }   // (a Journal that cannot be read now: its rows stay empty, the others are shown)
            }
            files.push(name);
            i = end;
        }
        json!({ "ok": true, "id": h.id, "stamp": h.stamp, "from": from, "files": files, "rows": rows, "error": err })
    }

    /// The rows i..end of the list, all of the Journal `s`: line, time, kind, text, length, and when it was cut why it was found.
    #[allow(clippy::type_complexity)]
    fn hist_part(&self, h: &mut Hist, s: usize, i: u64, end: u64) -> Result<Vec<(u32, i64, String, Option<String>, u32, Option<Vec<Value>>)>, String> {
        let (map, path, name) = (h.map(self, s)?, self.path_of_name(&h.segs[s].name), h.segs[s].name.clone());
        let lines: Vec<u32> = (i..end).filter_map(|x| h.place(x)).map(|(_, k)| map.get(k as usize).copied()).collect::<Option<_>>().ok_or("the Journal changed")?;
        // where the lines are: the few of a rare word are known, else the cards say it
        let few = h.search.as_ref().and_then(|se| lock(&se.found).get(&name).and_then(|f| f.few.clone()));
        let vol = if few.is_some() { None } else { Some(self.vol_to(&name, lines.iter().copied().max())?) };
        let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(lines.len());
        for l in lines {
            let (off, len) = match (&few, &vol) {
                (Some(few), _) => few.iter().find(|x| x.0 == l).map(|x| (x.1, x.2)),
                (_, Some(v)) => v.off.get(l as usize).map(|o| (*o, v.len[l as usize])),
                _ => None,
            }.ok_or("the Journal changed")?;
            let cut = len as usize > LARGE;
            // (of a very long line only the beginning is sent, but all of it is read here when it is the answer to words: the row says why it was found)
            let search = h.search.as_ref().filter(|s| cut && !s.words.why.is_empty());
            let mut b = vec![0u8; if cut && search.is_none() { HEAD } else { len as usize }];
            f.seek(SeekFrom::Start(off as u64)).and_then(|_| f.read_exact(&mut b)).map_err(|e| e.to_string())?;
            let why = cut.then(|| search.map_or_else(Vec::new, |s| s.words.reasons(&b)));
            if cut { b.truncate(HEAD); }
            let kind = kind_of(&b).map(|k| String::from_utf8_lossy(k).into_owned()).unwrap_or_default();
            let ts = super::lines::time_of(&b).or_else(|| vol.as_ref().map(|v| v.t0 + v.ts[l as usize] as i64)).unwrap_or(0);
            out.push((l, ts, kind, Some(String::from_utf8_lossy(&b).into_owned()), len, why));
        }
        Ok(out)
    }

    /// What the found lines of the list add up to, for the page's numbers beside the list: per Journal read since `since` [name, lines, quiet ones, lines by a field name
    /// only, quiet ones], and over all of them the words the text sat in, the field names, the events. `pics` = Journals whose little picture is wanted.
    /// Only for a list that needed the lines (`text`): the page counts events and versions itself from the directory.
    pub fn hist_files(&self, a: &Value) -> Value {
        let h = lock(&self.hist[side()]);
        if h.id == 0 || a.get("id").and_then(Value::as_u64) != Some(h.id) { return json!({ "ok": true, "gone": true }); }
        let Some(s) = h.search.clone() else { return json!({ "ok": true, "id": h.id, "text": false }) };
        drop(h);
        let since = a.get("since").and_then(Value::as_u64).unwrap_or(0);
        let found = lock(&s.found);
        let (mut files, mut kinds, mut forms, mut fields) = (Vec::new(), HashMap::<u32, [u32; 2]>::new(), HashMap::<u32, u32>::new(), HashMap::<u32, u32>::new());
        let mut upto = since;
        for (n, f) in found.iter() {
            if f.seq > since { files.push(json!([n, f.count[0], f.quiet_count[0], f.count[1], f.quiet_count[1]])); upto = upto.max(f.seq); }
            for (i, c) in &f.sums.kinds { let e = kinds.entry(*i).or_default(); e[0] += c[0]; e[1] += c[1]; }
            for (i, c) in &f.sums.forms { *forms.entry(*i).or_default() += c; }
            for (i, c) in &f.sums.fields { *fields.entry(*i).or_default() += c; }
        }
        let mut pics = serde_json::Map::new();
        for n in a.get("pics").and_then(Value::as_array).into_iter().flatten().take(400).filter_map(Value::as_str) {
            if let Some(f) = found.get(n) { pics.insert(n.to_string(), json!([f.value.picture(f.n), f.name.picture(f.n)])); }
        }
        drop(found);
        let k = lock(&s.known);
        let sort = |i: usize| top(kinds.iter().filter(|(_, c)| c[i] > 0).map(|(n, c)| (k.kinds.name(*n).to_string(), c[i])), TOP_KINDS, |_| false);
        let some = |m: &HashMap<u32, u32>| m.iter().filter(|x| *x.1 > 0).map(|(i, c)| (*i, *c)).collect::<Vec<_>>();
        json!({ "ok": true, "id": a["id"], "text": true, "seen": upto, "files": files, "pics": pics, "kinds": sort(0), "nkinds": sort(1),
            "forms": top(some(&forms).into_iter().map(|(i, c)| (String::from_utf8_lossy(&k.shown[i as usize]).into_owned(), c)), TOP_FORMS, |_| false),
            "fields": top(some(&fields).into_iter().map(|(i, c)| (k.fields.name(i).to_string(), c)), TOP_FORMS, |x| s.words.typed.iter().any(|w| x.eq_ignore_ascii_case(w))) })
    }

    /// The lines of the list by Journal: [found in a value, by a field name only] (the tests). A list from the directory gives its rows as the first.
    #[cfg(test)]
    pub(super) fn hist_lines(&self) -> HashMap<String, [Vec<u32>; 2]> {
        let mut h = lock(&self.hist[side()]);
        let bits = |b: &Bits| (0..b.0.len() as u32 * 64).filter(|i| b.word((i >> 6) as usize) >> (i & 63) & 1 == 1).collect::<Vec<u32>>();
        if let Some(s) = h.search.clone() { return lock(&s.found).iter().map(|(n, f)| (n.clone(), [bits(&f.value), bits(&f.name)])).collect(); }
        (0..h.segs.len()).map(|i| (h.segs[i].name.clone(), [h.map(self, i).unwrap().to_vec(), Vec::new()])).collect()
    }

    #[cfg(test)]
    pub(super) fn hist_search(&self) -> Option<Arc<Search>> { lock(&self.hist[side()]).search.clone() }

    /// Bytes the list holds (measuring).
    #[cfg(test)]
    pub fn hist_bytes(&self) -> usize {
        let h = lock(&self.hist[side()]);
        let bits = |b: &Bits| b.0.capacity() * 8;
        h.segs.iter().map(|s| s.name.capacity() + 40).sum::<usize>() + h.maps.iter().map(|m| m.1.capacity() * 4 + 60).sum::<usize>()
            + h.search.as_ref().map_or(0, |s| lock(&s.found).iter().map(|(n, f)| n.capacity() + std::mem::size_of::<Found>() + bits(&f.value) + bits(&f.name) + bits(&f.quiet) + f.few.as_ref().map_or(0, |x| x.capacity() * 12) + f.sums.kinds.capacity() * 12 + (f.sums.forms.capacity() + f.sums.fields.capacity()) * 8).sum())
    }
}

pub fn look(a: &Value) -> Value { super::shared().hist_look(a) }
pub fn rows(id: u64, from: u64, n: u64) -> Value { super::shared().hist_rows(id, from, n as usize) }
pub fn files(a: &Value) -> Value { super::shared().hist_files(a) }
