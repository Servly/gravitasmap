//! Journal library, part 3: a QUESTION. The window asks for event kinds, systems, stations, words, a game version or a time range.
//! The directory rules out every volume that cannot hold an answer without opening it (the version, the time, the event counts, the places it
//! visited). A question about event kinds alone is then answered from the counts, with no file read at all. Anything with a name or a word is looked
//! for in the remaining files, newest first, on one low-priority thread, with the numbers coming in while it runs and a Stop. Only the number of
//! hits per file (and where in the file they are) is kept, never a line. A new question stops the old one.
//! Kinds of one question are alternatives (any of them), so are its systems and its stations; the different groups and every word must all hold.
//! A word is looked for in what the game WROTE (the values) and in the names of its fields. The two are kept apart: a line where every word stands in a value
//! is a hit, a line that holds a word only as a field name ("crimetier" is `"CrimeTier":3`) is a NAME hit. The window shows the first sort first, so a
//! common name (Count, Reward) never buries what was meant. The newest hits of a volume are the ones shown beside it.
use super::dir::{FileRec, Lib};
use super::lines::{after_time, ci_contains, event_at, field_in, fold_i, find_ci, for_each_line, for_each_line_from, int_after, kind_of, piece_text, shown_part, stamp, str_after, time_of, word_around, word_in, Mode, Word};
use super::vol::MAX_LINES;
use super::Shared;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom};
use memchr::memmem::find;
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
    /// field names, exactly as the game writes them: lines that have one of these fields
    pub fields: Vec<String>,
    /// words GRAVITAS writes itself in a row ("Shields down"), so that they are found too: the window sends the ones a typed word is part of
    pub shown: Vec<Shown>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// the clock of the window's PC, sent with a typed time or date: [from this second on (UTC), it is this many seconds ahead of UTC], in the order of time.
    /// It is what the window itself reckons with, so a line is found by the very time that is shown for it, in summer and in winter.
    pub tz: Vec<(i64, i64)>,
    /// volumes this question does not read (Live: the newest Journal is followed on its own, see `tail`)
    pub skip: Vec<String>,
    /// the newest Journal the window knows of: one the game has begun since then is left out as well, the window asks for it on its own once it has heard of it
    pub newest: String,
}

/// A line of the event `kind` that has the text `has` in it is shown with the words `text`, and the typed word `word` is one of them.
#[derive(Clone, Debug, Default)]
pub struct Shown { pub word: String, pub kind: String, pub has: String, pub text: String }

/// One step of a window's clock: [from this second on (UTC), seconds ahead of UTC]. None: no clock on Earth is that far ahead or behind.
pub(super) fn clock_step(x: &Value) -> Option<(i64, i64)> { Some((x.get(0)?.as_i64()?, x.get(1)?.as_i64().filter(|n| (-86_400..=86_400).contains(n))?)) }

impl Query {
    pub fn from_json(v: &Value) -> Query {
        let list = |k: &str| -> Vec<String> {
            v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default()
        };
        Query { kinds: list("kinds"), systems: list("systems"), stations: list("stations"), vers: list("vers"), words: list("words"), fields: list("fields"),
            shown: v.get("shown").and_then(Value::as_array).map(|a| a.iter().take(80).map(|x| {
                let s = |i: usize| x.get(i).and_then(Value::as_str).unwrap_or("").to_string();
                Shown { word: s(0), kind: s(1), has: s(2), text: s(3) }
            }).filter(|x| !x.word.is_empty() && !x.kind.is_empty()).collect()).unwrap_or_default(),
            from: v.get("from").and_then(Value::as_i64), to: v.get("to").and_then(Value::as_i64), skip: list("skip"),
            newest: v.get("newest").and_then(Value::as_str).unwrap_or("").to_string(),
            tz: { let mut t: Vec<(i64, i64)> = v.get("tz").and_then(Value::as_array).map(|a| a.iter().take(400).filter_map(clock_step).collect()).unwrap_or_default(); t.sort_unstable(); t } }
    }
    /// something only a line's text can answer (a name, a word or a field)
    pub fn needs_text(&self) -> bool { !self.systems.is_empty() || !self.stations.is_empty() || !self.words.is_empty() || !self.fields.is_empty() }
    pub fn is_empty(&self) -> bool { self.kinds.is_empty() && !self.needs_text() && self.vers.is_empty() && self.from.is_none() && self.to.is_none() }
}

/// The ways a typed word can stand in a line. The case of the ASCII letters is ignored by the search itself, so a plain word is one needle. A word with letters
/// outside A-Z (ş, ö, é, Cyrillic ...) is also tried in lower case, in capitals and with a capital first letter, which are the ways a game text is written.
/// The four letters i, I, İ and ı are one letter here (`Word`): who types "istanbul" finds "İstanbul", with any keyboard.
pub fn variants(w: &str) -> Vec<Vec<u8>> {
    let w = &*fold_i(w);
    let mut v = vec![w.to_ascii_lowercase().into_bytes()];
    if !w.is_ascii() {
        let mut title = String::new();
        for (i, c) in w.chars().enumerate() { if i == 0 { title.extend(c.to_uppercase()); } else { title.extend(c.to_lowercase()); } }
        for x in [w.to_lowercase(), w.to_uppercase(), title] {
            let b = x.to_ascii_lowercase().into_bytes();
            if !v.contains(&b) { v.push(b); }
        }
    }
    for x in number_ways(w).into_iter().chain(decimal_way(w)).chain(utc_word(w)) { if !v.contains(&x) { v.push(x); } }
    // (a quote and a backslash of a text stand in the line with a backslash before them; the word as it was typed stays, someone may type what the raw line has)
    for i in 0..v.len() {
        if !v[i].iter().any(|b| matches!(b, b'"' | b'\\')) { continue; }
        let x = v[i].iter().flat_map(|b| if matches!(b, b'"' | b'\\') { vec![b'\\', *b] } else { vec![*b] }).collect();
        v.push(x);
    }
    v
}

/// A piece of a line as the text it stands for: `\"` is a quote and `\\` a backslash.
fn plain(w: &[u8]) -> Cow<'_, [u8]> {
    if !w.contains(&b'\\') { return Cow::Borrowed(w); }
    let (mut out, mut i) = (Vec::with_capacity(w.len()), 0);
    while i < w.len() {
        if w[i] == b'\\' && matches!(w.get(i + 1), Some(b'"' | b'\\')) { i += 1; }
        out.push(w[i]);
        i += 1;
    }
    Cow::Owned(out)
}

/// A typed time or date, or a part of one ("16:46", "16:", ":46", "T16", "2026-12-28", "2026-12-", "12-28T00:30"): nothing but digits, ":", "-" and T, with a digit
/// beside a ":" or before a "-", or a T before an hour. Not "1246", "-12" (a number with its sign), "16t" (tonnes) or "T7". The window has the same rule (jl-data.js)
/// and says for each such word that it means this PC's clock.
fn clock_word(w: &str) -> Option<Vec<u8>> {
    let b = w.as_bytes();
    let all = b.iter().all(|c| c.is_ascii_digit() || matches!(c, b':' | b'-' | b'T' | b't'));
    (all && b.windows(2).any(|x| match (x[0], x[1]) {
        (b'0'..=b'9', b':' | b'-') | (b':', b'0'..=b'9') | (b'T' | b't', b'0'..=b'2') => true,
        _ => false,
    })).then(|| b.to_ascii_uppercase())
}

/// A time or a date with a Z after it is the game's own clock (UTC), as the Journal writes it: "23:59Z", "2026-12-23Z". It is looked for as it stands in the line.
fn utc_word(w: &str) -> Option<Vec<u8>> { clock_word(w.strip_suffix(['Z', 'z'])?).map(|b| b.to_ascii_lowercase()) }

/// A number as people write it (24000000, 24,000,000, 24.000.000, 24 000 000) in the ways the game writes it: as digits, and with commas or points inside a
/// text ("Donate 1,000,000 Cr"). Nothing for a word that is no such number.
fn number_ways(w: &str) -> Vec<Vec<u8>> {
    let groups: Vec<&str> = w.split(|c| matches!(c, ',' | '.' | '\'' | ' ' | '\u{a0}' | '\u{202f}')).collect();
    let digits = |g: &&str| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit());
    if !groups.iter().all(digits) || (groups.len() > 1 && (groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3))) { return Vec::new(); }
    let d = groups.concat();
    if d.len() < 4 || d.len() > 15 || d.starts_with('0') { return Vec::new(); }
    let with = |sep: char| { let mut t = String::new(); for (i, c) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { t.push(sep); } t.push(c); } t.into_bytes() };
    let mut v = vec![d.clone().into_bytes(), with(',')];
    if d.len() > 6 { v.push(with('.')); }   // (not for thousands: 1.000 is also how a fraction begins, "Health":1.000000)
    v
}

/// A small number the way the page shows it, as the game writes it: 9,5 is 9.5 and 59% is 0.59.
fn decimal_way(w: &str) -> Option<Vec<u8>> {
    let digits = |t: &str, max: usize| !t.is_empty() && t.len() <= max && t.bytes().all(|b| b.is_ascii_digit());
    if let Some(p) = w.strip_suffix('%') { return digits(p, 2).then(|| format!("0.{p:0>2}").into_bytes()); }
    let (a, b) = w.split_once(',')?;
    (digits(a, 15) && digits(b, 2)).then(|| format!("{a}.{b}").into_bytes())
}

/// The first day whose rewards say which Thargoid it was. `thargoid::kind_of` knows the rewards of today; the game paid others before (an Orthrus paid 40 million
/// until the summer of 2024, the figure of a Medusa now), so an older kill gets no name rather than a wrong one. 1 August 2024, 00:00 UTC.
const REWARDS_SINCE: i64 = 1_722_470_400;

/// The game's own name of the Thargoids in a bond, the only value that means them: a faction of people may have the word in its name.
const THARGOIDS: &str = "$faction_Thargoid;";

/// Which Thargoid a kill was. The game writes only the reward and the victim's faction, so this is GRAVITAS's own reading of the reward (the table is
/// `thargoid::kind_of`, the only one) and the window says so wherever it shows it. None: not a Thargoid kill, or the reward says nothing certain.
pub fn kill_name(line: &[u8]) -> Option<&'static str> {
    if kind_of(line)? != b"FactionKillBond" || str_after(line, b"\"VictimFaction\":\"")? != THARGOIDS || time_of(line)? < REWARDS_SINCE { return None; }
    let reward = int_after(line, b"\"Reward\":")?;
    match crate::thargoid::kind_of(reward) {
        "Thargoid" => None,
        // (that table takes everything up to a million as a Scout, which is right for counting a fight; a name is only given near a Scout's own 80,000)
        "Scout" if !(60_000..=100_000).contains(&reward) => None,
        k => Some(k),
    }
}

/// Where the words of a hit stand.
pub struct Found<'a> {
    /// the place the shown piece of the line is cut around (start, length). None: the question has no word, field or place.
    at: Option<(usize, usize)>,
    /// a word of the question stands in this line only as the name of a field
    pub name_only: bool,
    /// words of GRAVITAS's own (the worked out name of a kill, or what a row says beside the game's values), when a word was found in them and not in the line
    made: Option<&'a str>,
    /// `at` is only where the line's own fields begin: what answered is the time that is shown for the line, which stands nowhere in it
    clock: bool,
}

/// One word of the question: the ways it can be written, and the rows whose own words it is part of (event, what the line has, the row's words).
struct Asked { ways: Vec<Word>, shown: Vec<(Vec<u8>, Vec<u8>, String)>, clock: Option<Vec<u8>> }

/// What decides whether one line is a hit.
pub struct Matcher {
    kinds: Vec<Vec<u8>>,
    /// every group must hold: one of its names is in the line, standing alone (the case of ASCII letters is ignored)
    places: Vec<Vec<Vec<u8>>>,
    /// one of these fields is in the line
    fields: Vec<Vec<u8>>,
    /// every word must hold: one of the ways it can be written is in a value, in a worked out name, in the row's own words or in a field name
    words: Vec<Asked>,
    /// the window's clock, empty when no word is a time or a date
    tz: Vec<(i64, i64)>,
}

impl Matcher {
    pub fn new(q: &Query) -> Matcher {
        let lower = |l: &[String]| -> Vec<Vec<u8>> { l.iter().map(|s| s.to_ascii_lowercase().into_bytes()).collect() };
        Matcher {
            kinds: q.kinds.iter().map(|k| k.as_bytes().to_vec()).collect(),
            places: [&q.systems, &q.stations].into_iter().filter(|l| !l.is_empty()).map(|l| lower(l)).collect(),
            fields: q.fields.iter().map(|k| k.as_bytes().to_vec()).collect(),
            words: q.words.iter().map(|w| Asked {
                ways: variants(w).into_iter().map(Word::new).collect(),
                shown: q.shown.iter().filter(|s| s.word == *w).map(|s| (s.kind.as_bytes().to_vec(), s.has.as_bytes().to_vec(), s.text.clone())).collect(),
                clock: clock_word(w),
            }).collect(),
            tz: if q.words.iter().any(|w| clock_word(w).is_some()) { q.tz.clone() } else { Vec::new() },
        }
    }

    #[cfg(test)]
    pub fn tz_is_empty(&self) -> bool { self.tz.is_empty() }

    /// Do the typed times and dates stand in the date and time the window shows for this line? All of them or none: a day of one clock and an hour of the other
    /// are no moment of this line.
    fn on_this_clock(&self, line: &[u8]) -> bool {
        let Some(t) = time_of(line) else { return false };
        let i = self.tz.partition_point(|x| x.0 <= t).max(1) - 1;
        let here = stamp(t + self.tz[i].1);
        self.words.iter().filter_map(|g| g.clock.as_ref()).all(|c| find(&here, c).is_some())
    }

    /// Is this line an answer, and where? `names` is filled with the field names the words stand in (start and end in the line, each name once).
    pub fn look(&self, line: &[u8], names: &mut Vec<(u32, u32)>) -> Option<Found<'_>> {
        names.clear();
        if !self.kinds.is_empty() {
            let k = kind_of(line)?;
            if !self.kinds.iter().any(|x| x.as_slice() == k) { return None; }
        }
        let (mut value, mut name, mut place, mut field, mut made, mut from) = (None, None, None, None, None::<&str>, None);
        if !self.fields.is_empty() { field = Some(self.fields.iter().find_map(|f| field_in(line, f).map(|at| (at, f.len())))?); }
        for g in &self.places {
            let at = g.iter().find_map(|n| find_ci(line, n, Mode::Whole).map(|at| (at, n.len())))?;
            if place.is_none() { place = Some(at); }
        }
        let (here, mut clock) = (!self.tz.is_empty() && self.on_this_clock(line), false);
        let mut kill: Option<Option<&'static str>> = None;   // (looked up once a line, and only when a word is not in the line's values)
        for g in &self.words {
            if here && g.clock.is_some() { clock = true; continue; }
            let (mut v, mut k) = (None, None);
            // (a typed day or time is the one the window shows for the line, on this PC's clock: the line's own time is the game's clock, and says nothing about it)
            let start = if g.clock.is_some() && !self.tz.is_empty() { after_time(line) } else { 0 };
            for n in &g.ways {
                if v.is_some() && !n.letters { break; }   // (a number is in no field name: found once is enough)
                let (a, b) = word_in(line, n, start, names);
                if v.is_none() { v = a; }
                if k.is_none() { k = b; }
            }
            if v.is_some() { if value.is_none() { value = v; } continue; }
            if let Some(x) = *kill.get_or_insert_with(|| kill_name(line)) {
                if g.ways.iter().any(|n| n.is_in(x.as_bytes())) { made = Some(x); from = find(line, b"\"Reward\":").map(|at| (at, 0)); continue; }
            }
            if !g.shown.is_empty() {
                let kind = kind_of(line).unwrap_or(b"");
                let row = g.shown.iter().filter(|x| x.0 == kind).find_map(|x| find(line, if x.1.is_empty() { b"\"event\":" } else { &x.1 }).map(|at| (at, x)));
                if let Some((at, x)) = row { made = Some(&x.2); from = Some((at, x.1.len())); continue; }
            }
            if name.is_none() { name = Some(k?); } else { k?; }
        }
        // (what is shown: the field name when a word stands only there, else the first word's value, else the field, else the place, else the line's fields)
        let at = name.or(value).or(from).or(field).or(place);
        let clock = clock && at.is_none();
        Some(Found { at: if clock { Some((event_at(line).0, 0)) } else { at }, name_only: name.is_some(), made, clock })
    }
    /// The words stand in the line's values (or it is an answer without words).
    #[cfg(test)]
    pub fn hit(&self, line: &[u8]) -> bool { self.look(line, &mut Vec::new()).is_some_and(|f| !f.name_only) }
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
    let last = if q.newest.is_empty() { None } else { Some(crate::journal::name_key(&q.newest)) };
    for (i, f) in lib.files.iter().enumerate().rev() {
        if q.skip.iter().any(|s| *s == f.name) || last.as_ref().is_some_and(|k| f.key > *k) { continue; }   // (not a candidate and not ruled out: someone else answers for it)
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

/// One of the newest lines that answered, to show beside its volume. The piece of the line is kept in bytes and becomes text only at the end: a word that
/// is on 200,000 lines fills these places 200,000 times.
#[derive(Default)]
struct Snip {
    n: u32,
    t: i64,
    kind: Vec<u8>,
    piece: Vec<u8>,
    cut: (bool, bool),
    made: String,
}

impl Snip {
    /// [line number (the reading room's), event, time, a piece of the line around the match, GRAVITAS's own words for it (a worked out name) if any]
    fn json(&self) -> Value {
        let mut v = json!([self.n, String::from_utf8_lossy(&self.kind), self.t, piece_text(&self.piece, self.cut.0, self.cut.1)]);
        if let (false, Some(a)) = (self.made.is_empty(), v.as_array_mut()) { a.push(json!(self.made)); }
        v
    }
}

/// at most this many answering lines are shown beside a volume (jl-qlive.js keeps the same number)
const SNIPS: usize = 3;

/// The last SNIPS answering lines of a volume, in the places of a ring.
#[derive(Default)]
struct Newest { at: [Snip; SNIPS], n: usize }

impl Newest {
    fn add(&mut self, ln: u32, kind: &[u8], line: &[u8], f: &Found) {
        let Some((at, len)) = f.at else { return };   // (an event or a version alone is answered by numbers, no line is shown)
        let made = f.made.or_else(|| kill_name(line)).unwrap_or("");
        let (s, e, before, after) = shown_part(line, at, len);
        let x = &mut self.at[self.n % SNIPS];
        x.n = ln; x.t = time_of(line).unwrap_or(0); x.cut = (before, after);
        x.made.clear(); x.made.push_str(made);
        x.kind.clear(); x.kind.extend_from_slice(kind);
        x.piece.clear(); x.piece.extend_from_slice(&line[s..e]);
        self.n += 1;
    }
    /// newest first
    fn json(&self) -> Vec<Value> { (1..=self.n.min(SNIPS)).map(|i| self.at[(self.n - i) % SNIPS].json()).collect() }
}

/// What the answering lines of ONE volume add up to. A whole read (`start`) and the read of what a Journal gained (`tail`) use the same one.
#[derive(Default)]
pub(super) struct Tally {
    /// lines with every word in a value, and lines with a word only in a field name
    n: u32,
    names_n: u32,
    top: Newest,
    names_top: Newest,
    /// per event: the lines of the two sorts
    pub(super) kinds: HashMap<Vec<u8>, [u32; 2]>,
    /// the whole words the match sat in ("van" in "vanadium"), lower-case: (lines, the way it was first written)
    pub(super) forms: HashMap<Vec<u8>, (u32, Vec<u8>)>,
    /// the field names the words stand in: lines that have the field (of both sorts)
    pub(super) fields: HashMap<Vec<u8>, u32>,
    pub(super) names: Vec<(u32, u32)>,
    low: Vec<u8>,
}

/// the different words of one volume that are counted
const FORMS_FILE_CAP: usize = 400;

impl Tally {
    /// Looks at one line (its number is `ln`). Some(true): an answer by a field name only, Some(false): an answer, None: none.
    fn line(&mut self, m: &Matcher, ln: u32, line: &[u8]) -> Option<bool> {
        let f = m.look(line, &mut self.names)?;
        let kind = kind_of(line).unwrap_or(b"");
        self.count(kind, line, f.name_only);
        if f.name_only {
            self.names_n += 1;
            self.names_top.add(ln, kind, line, &f);
            return Some(true);
        }
        self.n += 1;
        self.word(line, &f);
        self.top.add(ln, kind, line, &f);
        Some(false)
    }
    /// An answering line of an event, and the field names its words stand in (`names`, as `Matcher::look` left them).
    pub(super) fn count(&mut self, kind: &[u8], line: &[u8], by_name: bool) {
        let sort = by_name as usize;
        match self.kinds.get_mut(kind) { Some(c) => c[sort] += 1, None => { let mut c = [0, 0]; c[sort] = 1; self.kinds.insert(kind.to_vec(), c); } }
        for (s, e) in &self.names {
            let w = &line[*s as usize..*e as usize];
            match self.fields.get_mut(w) { Some(c) => *c += 1, None => { self.fields.insert(w.to_vec(), 1); } }
        }
    }
    /// The whole word the match sat in.
    pub(super) fn word(&mut self, line: &[u8], f: &Found) {
        match (f.made, f.at) {
            (Some(k), _) => self.form(k.as_bytes()),
            (None, Some((at, len))) if !f.clock => { let (s, e) = word_around(line, at, len); if e - s <= 40 { self.form(&plain(&line[s..e])); } }
            _ => {}
        }
    }
    fn form(&mut self, w: &[u8]) {
        self.low.clear();
        if w.is_ascii() { self.low.extend(w.iter().map(u8::to_ascii_lowercase)); } else { self.low.extend_from_slice(String::from_utf8_lossy(w).to_lowercase().as_bytes()); }
        match self.forms.get_mut(self.low.as_slice()) {
            Some(e) => { e.0 += 1; if !has_upper(&e.1) && has_upper(w) { e.1 = w.to_vec(); } }
            None => if self.forms.len() < FORMS_FILE_CAP { self.forms.insert(self.low.clone(), (1, w.to_vec())); }
        }
    }
}

pub(super) fn has_upper(w: &[u8]) -> bool { if w.is_ascii() { w.iter().any(u8::is_ascii_uppercase) } else { String::from_utf8_lossy(w).chars().any(char::is_uppercase) } }

pub struct Hit {
    pub name: String,
    pub n: u32,
    /// where in the file the hits are, 0..=255 each (empty when the answer came from the counts)
    pub sp: Vec<u8>,
    /// the newest few answering lines, newest first (text questions only)
    pub sn: Vec<Value>,
    /// the same for the lines that have a word only as a field name
    pub names_n: u32,
    pub names_sp: Vec<u8>,
    pub names_sn: Vec<Value>,
}

impl Hit {
    fn counted(name: String, n: u32) -> Hit { Hit { name, n, sp: Vec::new(), sn: Vec::new(), names_n: 0, names_sp: Vec::new(), names_sn: Vec::new() } }
    fn json(&self) -> Value {
        if self.names_n == 0 { json!([self.name, self.n, self.sp, self.sn]) } else { json!([self.name, self.n, self.sp, self.sn, self.names_n, self.names_sp, self.names_sn]) }
    }
}

/// the words the match sat in, over the whole library, are counted up to this many different ones
pub(super) const FORMS_CAP: usize = 3000;
/// how many of the words and kinds an answer lists (the window shows about ten: the rest are there so that the newest Journal's own counts can be added to them exactly enough)
pub(super) const TOP_FORMS: usize = 40;
pub(super) const TOP_KINDS: usize = 40;
/// where the hits of the newest Journal are is told in blocks of 64 bytes (a Journal line is longer), so the window can make the little picture of the volume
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
    /// lines that have a word of the question only as a field name (not in `lines`)
    pub name_lines: u64,
    pub bytes: u64,
    pub ms: f64,
    pub from_counts: bool,
    pub hits: Vec<Hit>,
    /// the whole words a text question sat in ("van" in "vanadium"), lower-case: (lines, the way it was first written)
    forms: HashMap<Vec<u8>, (u32, Vec<u8>)>,
    /// the field names the words stand in: lines that have the field
    fields: HashMap<Vec<u8>, u32>,
    /// the answering lines per event kind: by a value, only by a field name
    kind_counts: HashMap<Vec<u8>, [u32; 2]>,
    /// the words asked for (a field name that IS one of them leads the list of names)
    words: Vec<String>,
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
            let hits = p.cand.iter().map(|i| &lib.files[*i]).map(|f| Hit::counted(f.name.clone(), counted(f, &kind_ids))).filter(|h| h.n > 0).collect();
            (p, Vec::new(), hits)
        } else if !q.needs_text() {
            // only a version or a time range: every line of the remaining volumes is an answer
            let hits = p.cand.iter().map(|i| &lib.files[*i]).map(|f| Hit::counted(f.name.clone(), f.lines)).collect();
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
        s.words = q.words.clone();
        if finished {
            s.from_counts = !q.needs_text();   // (a text question with no volume left to read is not one the counts have answered)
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
            let (mut b, mut ln, mut y) = ([[0u32; SPARK]; 2], 0u32, Tally::default());
            let read = for_each_line(&path, |off, line| {
                if stop2.load(Ordering::Relaxed) { return false; }
                if let Some(by_name) = y.line(&m, ln, line) { b[by_name as usize][((off * SPARK as u64 / size) as usize).min(SPARK - 1)] += 1; }
                ln += 1;
                true
            });
            let mut s = lock(&st2);
            s.scanned += 1;
            s.bytes += read.unwrap_or(0);
            s.ms = t0.elapsed().as_secs_f64() * 1000.0;
            if y.n + y.names_n > 0 {
                let pic = |b: &[u32; SPARK]| -> Vec<u8> { let top = b.iter().copied().max().unwrap_or(1).max(1); b.iter().map(|x| (*x * 255 / top) as u8).collect() };
                s.lines += y.n as u64;
                s.name_lines += y.names_n as u64;
                for (k, (c, disp)) in y.forms {
                    if let Some(e) = s.forms.get_mut(&k) {
                        e.0 += c;
                        if !has_upper(&e.1) && has_upper(&disp) { e.1 = disp; }
                    } else if s.forms.len() < FORMS_CAP { s.forms.insert(k, (c, disp)); }
                }
                for (k, c) in y.fields { *s.fields.entry(k).or_insert(0) += c; }
                for (k, c) in y.kinds { let e = s.kind_counts.entry(k).or_insert([0, 0]); e[0] += c[0]; e[1] += c[1]; }
                s.hits.push(Hit { name, n: y.n, sp: if y.n > 0 { pic(&b[0]) } else { Vec::new() }, sn: y.top.json(), names_n: y.names_n, names_sp: if y.names_n > 0 { pic(&b[1]) } else { Vec::new() }, names_sn: y.names_top.json() });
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

/// The most used first, at most `k` (names `lead` accepts come before the rest, whatever their number).
pub(super) fn top(v: impl Iterator<Item = (String, u32)>, k: usize, lead: impl Fn(&str) -> bool) -> Vec<Value> {
    let mut v: Vec<(bool, String, u32)> = v.map(|(a, b)| (!lead(&a), a, b)).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.cmp(&a.2)).then(a.1.cmp(&b.1)));
    v.truncate(k);
    v.into_iter().map(|(_, a, b)| json!([a, b])).collect()
}

/// What the window gets: the numbers so far and the hits after `from` (it keeps the cursor `next` and asks again).
pub fn poll(job: &Job, from: usize) -> Value {
    let s = lock(&job.st);
    let text = |b: &Vec<u8>| String::from_utf8_lossy(b).into_owned();
    let kinds = |sort: usize| top(s.kind_counts.iter().filter(|(_, c)| c[sort] > 0).map(|(k, c)| (text(k), c[sort])), TOP_KINDS, |_| false);
    json!({
        "id": job.id, "running": s.running, "stopped": s.stopped, "cand": s.cand, "scanned": s.scanned, "total": s.total,
        "ruled": { "time": s.ruled.time, "ver": s.ruled.ver, "kinds": s.ruled.kinds, "places": s.ruled.places },
        "lines": s.lines, "nlines": s.name_lines, "bytes": s.bytes, "ms": s.ms, "counts": s.from_counts, "next": s.hits.len(), "hits": s.hits.iter().skip(from).map(Hit::json).collect::<Vec<_>>(),
        "forms": top(s.forms.values().map(|(c, d)| (text(d), *c)), TOP_FORMS, |_| false),
        "fields": top(s.fields.iter().map(|(k, c)| (text(k), *c)), TOP_FORMS, |k| s.words.iter().any(|w| k.eq_ignore_ascii_case(w))),
        "kinds": kinds(0), "nkinds": kinds(1),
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

/// What the game has written to ONE Journal since the last answer, for the question on the window's screen. Only the newest Journal grows, so the
/// window keeps the finished answer for every other volume (the question is asked with `skip` for the newest) and asks this about the newest one: about
/// once a second with Live on, else when the directory says that it grew. Nothing is kept here between two answers: the window hands back where the last one
/// ended (`from`, the first byte of a line, and `ln`, the number of lines before it, the numbers the reading room uses) and gets the hits after it, of the
/// lines the newest SNIPS (of each sort), newest first. A last line that has no end of line yet may be half written: it is not counted, the answer ends
/// before it and the next one starts there. The places and counts the directory keeps for this file are NOT used to rule it out (they are a few seconds
/// behind a file that is being written), the version and the time are.
pub fn tail(sh: &Shared, q: &Query, name: &str, from: u64, ln: u32) -> Value {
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
    let (mut ln_now, mut next, mut capped, mut y) = (ln, cut, false, Tally::default());
    let mut blk: [BTreeMap<u64, u32>; 2] = Default::default();
    if cut > from {
        let r = for_each_line_from(&path, from, |off, line| {
            if off >= cut { return false; }
            if ln_now as usize >= MAX_LINES { next = off; capped = true; return false; }   // (like the reading room: lines past the limit are not in the volume)
            if let Some(by_name) = y.line(&m, ln_now, line) { *blk[by_name as usize].entry(off >> TAIL_BLOCK).or_insert(0) += 1; }
            ln_now += 1;
            true
        });
        if let Err(e) = r { return json!({ "ok": false, "error": e.to_string() }); }
    }
    let text = |b: &Vec<u8>| String::from_utf8_lossy(b).into_owned();
    let blocks = |b: &BTreeMap<u64, u32>| b.iter().map(|(k, c)| json!([k, c])).collect::<Vec<_>>();
    json!({
        "ok": true, "size": size, "from": next, "ln": ln_now, "n": y.n, "nn": y.names_n, "capped": capped,
        "kinds": y.kinds.iter().map(|(k, c)| json!([text(k), c[0], c[1]])).collect::<Vec<_>>(),
        "forms": y.forms.iter().map(|(k, (c, d))| json!([text(k), text(d), c])).collect::<Vec<_>>(),
        "fields": y.fields.iter().map(|(k, c)| json!([text(k), c])).collect::<Vec<_>>(),
        "sn": y.top.json(), "nsn": y.names_top.json(), "blk": blocks(&blk[0]), "nblk": blocks(&blk[1]),
        "ms": t0.elapsed().as_secs_f64() * 1000.0,
    })
}

fn score(name: &str, needle: &[u8]) -> Option<u8> {
    let name = &*fold_i(name);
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
    let needle = fold_i(text.trim()).to_ascii_lowercase().into_bytes();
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
