//! "Did you mean": names that are nearly what was typed, for a question that found nothing. They come from the directory (events, systems, stations) and
//! from the words and field names of the newest Journals (up to NEAR_BYTES, read once, then only what is new; each word is kept once, until the page has been hidden for
//! a while) and from the kills, whose names stand in no line: the directory counts those of every Journal. Asked only when an answer is empty.
//! One question at a time, and a newer one ends those before it.
use super::lines::{for_each_line_from, name_at};
use super::{lock, starts_a_line, Shared};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::Ordering;

/// how much of the newest Journals is looked through for words
const NEAR_BYTES: u64 = 12 * 1024 * 1024;
const NEAR_WORDS: usize = 60_000;

/// How many letters may be wrong, for a word of this length.
fn slack(n: usize) -> usize { match n { 0..=3 => 0, 4 => 1, 5..=8 => 2, _ => 3 } }

/// The number of wrong, missing, extra or swapped letters between two words, None when it is more than `max`.
pub fn distance(a: &[u8], b: &[u8], max: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max { return None; }
    let (mut older, mut old, mut row) = (vec![0usize; b.len() + 1], (0..=b.len()).collect::<Vec<_>>(), vec![0usize; b.len() + 1]);
    for i in 1..=a.len() {
        row[0] = i;
        let mut least = i;
        for j in 1..=b.len() {
            let mut d = (old[j - 1] + usize::from(a[i - 1] != b[j - 1])).min(old[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] { d = d.min(older[j - 2] + 1); }
            row[j] = d;
            least = least.min(d);
        }
        if least > max { return None; }
        std::mem::swap(&mut older, &mut old);
        std::mem::swap(&mut old, &mut row);
    }
    (old[b.len()] <= max).then_some(old[b.len()])
}

/// The words of the newest Journals, lower-case: (as written, is it the name of a field, how often). `of`: the Journals they are from, newest first, with the size each had.
#[derive(Default)]
pub struct Near { of: Vec<(String, u64)>, words: HashMap<Vec<u8>, (Vec<u8>, bool, u32)> }

impl Near {
    pub fn clear(&mut self) { *self = Near::default(); }
    #[cfg(test)]
    pub fn len(&self) -> usize { self.words.len() }

    /// The words of a Journal from the byte `from` on. False: it could not be read.
    fn read(&mut self, path: &Path, from: u64) -> bool {
        let m = &mut self.words;
        for_each_line_from(path, from, |_, line| {
            let mut i = 0;
            while i < line.len() {
                if !line[i].is_ascii_alphabetic() { i += 1; continue; }
                let s = i;
                while i < line.len() && (line[i].is_ascii_alphanumeric() || line[i] == b'_') { i += 1; }
                if i - s < 4 || i - s > 40 { continue; }
                let w = &line[s..i];
                let low = w.to_ascii_lowercase();
                if let Some(e) = m.get_mut(&low) { e.2 += 1; } else if m.len() < NEAR_WORDS { m.insert(low, (w.to_vec(), name_at(line, s, w.len()).is_some(), 1)); }
            }
            true
        }).is_ok()
    }

    /// Brings the words up to date: the newest Journals that fit in `most` bytes. Those that are known are not read again, of the newest one only what the game has added.
    /// False: `old` says that a newer question came. What was read until then stays for that one.
    fn follow(&mut self, sh: &Shared, most: u64, old: impl Fn() -> bool) -> bool {
        let files: Vec<(String, u64)> = {
            let (lib, mut left) = (lock(&sh.lib), most);
            // (a Journal that has left the library takes its words with it)
            if self.of.is_empty() || self.of.iter().any(|x| lib.index_of(&x.0).is_none()) { self.clear(); }
            lib.files.iter().rev().take_while(|f| { let fits = f.size <= left; left = left.saturating_sub(f.size); fits }).map(|f| (f.name.clone(), f.size)).collect()
        };
        if let (Some(a), Some(b)) = (self.of.first().cloned(), files.first()) {
            if a.0 == b.0 && a.1 < b.1 {
                let path = sh.path_of_name(&b.0);
                if starts_a_line(&path, a.1) && self.read(&path, a.1) { self.of[0].1 = b.1; }
            }
        }
        if self.of.iter().zip(&files).any(|(a, b)| a != b) { self.clear(); }
        let mut all = true;
        for f in files.into_iter().skip(self.of.len()) {
            if old() { return false; }
            all &= self.read(&sh.path_of_name(&f.0), 0);
            self.of.push(f);
        }
        // (one that could not be read is asked again with the next question)
        if !all { self.of.clear(); }
        true
    }
}

/// Up to `max` names near the typed text: [{ t: "kind" | "system" | "station" | "field" | "word", v: the name, w: the typed word it stands for }].
pub fn near(sh: &Shared, text: &str, max: usize) -> Value { near_within(sh, text, max, NEAR_BYTES) }
pub fn near_within(sh: &Shared, text: &str, max: usize, most: u64) -> Value {
    let me_side = super::side();
    let me = sh.near_no[me_side].fetch_add(1, Ordering::SeqCst) + 1;
    let old = || sh.near_no[me_side].load(Ordering::SeqCst) != me;
    let text = text.trim().to_lowercase();
    if text.chars().count() < 4 || text.len() > 80 { return json!([]); }
    // (a name of several words that is near the whole text comes before a word that is near one of them; at the same distance a name of the directory leads)
    let part = u8::from(text.contains(' '));
    let mut found: Vec<(u8, usize, bool, std::cmp::Reverse<u32>, &'static str, String, String)> = Vec::new();
    let mut kills: HashMap<Vec<u8>, (Vec<u8>, bool, u32)> = HashMap::new();
    {
        let lib = lock(&sh.lib);
        for (k, n) in lib.files.iter().flat_map(|f| &f.kills) { kills.entry(k.to_ascii_lowercase().into_bytes()).or_insert_with(|| (k.as_bytes().to_vec(), false, 0)).2 += n; }
        for (t, names) in [("kind", lib.kinds.all()), ("system", lib.systems.all()), ("station", lib.stations.all())] {
            for n in names {
                let low = n.to_lowercase();
                if low == text { continue; }
                if let Some(d) = distance(text.as_bytes(), low.as_bytes(), slack(text.len())) { found.push((0, d, false, std::cmp::Reverse(0), t, n.clone(), text.clone())); }
            }
        }
    }
    let mut known = lock(&sh.near);
    if old() || !known.follow(sh, most, old) { return json!([]); }
    let words = || known.words.iter().chain(&kills);
    for w in text.split_whitespace().filter(|w| w.is_ascii() && w.len() >= 4) {
        if words().any(|(k, _)| memchr::memmem::find(k, w.as_bytes()).is_some()) { continue; }   // (this word is there as it is: another one is the wrong one)
        for (low, (disp, field, n)) in words() {
            if let Some(d) = distance(w.as_bytes(), low, slack(w.len())) {
                found.push((part, d, true, std::cmp::Reverse(*n), if *field { "field" } else { "word" }, String::from_utf8_lossy(disp).into_owned(), w.to_string()));
            }
        }
    }
    found.sort();
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut best: HashMap<String, usize> = HashMap::new();   // (only the nearest names of a typed word: with "Bounty" one letter away, names two letters away are noise)
    for (_, d, _, _, t, v, w) in found {
        if *best.entry(w.clone()).or_insert(d) < d { continue; }
        let low = v.to_lowercase();
        if seen.contains(&low) { continue; }
        seen.push(low);
        out.push(json!({ "t": t, "v": v, "w": w }));
        if out.len() >= max { break; }
    }
    Value::Array(out)
}
