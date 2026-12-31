//! The values of a question from a second screen (table.rs): each is taken out by its name, with its kind and its longest length. Anything else is no question at all.
//! And the answer, written exactly as Tauri writes it for the window of this PC.
use serde::Serialize;
use serde_json::{Map, Value};

/// A value is missing, of another kind or too long.
#[derive(Debug, PartialEq, Eq)]
pub struct Bad;
/// What the page's promise gets: the answer, or the error the command itself gave. JSON text both.
pub type Reply = Result<Vec<u8>, Vec<u8>>;

pub struct Args(Map<String, Value>);

impl Args {
    pub fn of(b: &[u8]) -> Result<Args, Bad> { match serde_json::from_slice(b) { Ok(Value::Object(m)) => Ok(Args(m)), Ok(Value::Null) => Ok(Args(Map::new())), _ => Err(Bad) } }
    fn at(&self, k: &str) -> Option<&Value> { self.0.get(k).filter(|v| !v.is_null()) }
    pub fn may_text(&self, k: &str, most: usize) -> Result<Option<String>, Bad> {
        match self.at(k) { None => Ok(None), Some(Value::String(s)) if s.chars().count() <= most => Ok(Some(s.clone())), _ => Err(Bad) }
    }
    pub fn text(&self, k: &str, most: usize) -> Result<String, Bad> { self.may_text(k, most)?.ok_or(Bad) }
    /// one of the app's six languages (an unknown one is English, as everywhere)
    pub fn lang(&self) -> Result<String, Bad> { self.text("lang", 8) }
    pub fn may_number(&self, k: &str) -> Result<Option<u64>, Bad> { match self.at(k) { None => Ok(None), Some(v) => v.as_u64().map(Some).ok_or(Bad) } }
    pub fn number(&self, k: &str) -> Result<u64, Bad> { self.may_number(k)?.ok_or(Bad) }
    pub fn numbers(&self, k: &str, most: usize) -> Result<Vec<u64>, Bad> {
        let l = self.at(k).and_then(Value::as_array).filter(|l| l.len() <= most).ok_or(Bad)?;
        l.iter().map(|v| v.as_u64().ok_or(Bad)).collect()
    }
    pub fn may_flag(&self, k: &str) -> Result<Option<bool>, Bad> { match self.at(k) { None => Ok(None), Some(v) => v.as_bool().map(Some).ok_or(Bad) } }
    pub fn flag(&self, k: &str) -> Result<bool, Bad> { self.may_flag(k)?.ok_or(Bad) }
    pub fn real(&self, k: &str, lo: f64, hi: f64) -> Result<f64, Bad> { self.at(k).and_then(Value::as_f64).filter(|n| (lo..=hi).contains(n)).ok_or(Bad) }
    /// A value whose inside the command checks itself. (Missing is an error, null is a value.)
    pub fn value(&self, k: &str) -> Result<Value, Bad> { self.0.get(k).cloned().ok_or(Bad) }
}

pub fn text<T: Serialize>(v: &T) -> Vec<u8> { serde_json::to_vec(v).unwrap_or_else(|_| b"null".to_vec()) }
pub fn out<T: Serialize>(v: &T) -> Reply { Ok(text(v)) }

/// Is this text ONE value, whole, and not nested without end? What comes from the other device is looked at before a page gets it, without being written anew.
pub fn one_value(t: &str) -> bool {
    let (mut deep, mut text, mut skip) = (0u32, false, false);
    for b in t.bytes() {
        if skip { skip = false; continue; }
        match (text, b) {
            (true, b'\\') => skip = true,
            (_, b'"') => text = !text,
            (false, b'[' | b'{') => { deep += 1; if deep > 100 { return false; } }
            (false, b']' | b'}') => deep = deep.saturating_sub(1),
            _ => {}
        }
    }
    serde_json::from_str::<serde::de::IgnoredAny>(t).is_ok()
}

/// A path of this PC names its Windows user. In an answer that part becomes "~": the second screen shows where a folder is, not whose PC it is.
pub struct User {
    /// the folders above the user's own ("C:", "Users")
    above: Vec<Vec<u8>>,
    /// the user's folder name, and the short one Windows made of it
    names: Vec<Vec<u8>>,
}
impl User {
    pub fn of(home: &str, short: &str) -> User {
        let parts = |p: &str| -> Vec<String> { p.split(['\\', '/']).filter(|x| !x.is_empty()).map(String::from).collect() };
        let mut above = parts(home);
        let name = above.pop().unwrap_or_default();
        let mut names = vec![];
        // (letters outside A to Z are compared in the three ways they are written)
        for n in [name.clone(), name.to_lowercase(), name.to_uppercase(), parts(short).pop().unwrap_or_default()] {
            let n = n.into_bytes();
            if !n.is_empty() && !names.iter().any(|x: &Vec<u8>| x.eq_ignore_ascii_case(&n)) { names.push(n); }
        }
        User { above: above.into_iter().map(String::into_bytes).collect(), names }
    }
    #[cfg(test)]
    pub fn is_empty(&self) -> bool { self.names.is_empty() }
    /// this PC's
    pub fn here() -> User {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::GetShortPathNameW};
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        let mut b = [0u16; 512];
        let n = unsafe { GetShortPathNameW(&HSTRING::from(home.as_str()), Some(&mut b)) } as usize;
        User::of(&home, &String::from_utf16_lossy(&b[..if n < b.len() { n } else { 0 }]))
    }

    /// Where the part of `b` begins that names the user at `i`: the whole way to his folder, or only his name. None: the name stands there for something else.
    fn from(&self, b: &[u8], i: usize, short: bool) -> Option<usize> {
        // the separator before `i`: in JSON a backslash stands doubled (four times when the text is JSON itself), an odd one belongs to the letter after it
        let sep = |i: usize| -> Option<(usize, bool)> {
            if i > 0 && b[i - 1] == b'/' { return Some((i - 1, true)); }
            let n = b[..i].iter().rev().take_while(|c| **c == b'\\').count();
            (n >= 2 && n % 2 == 0).then(|| (i - n, false))
        };
        let ends = |i: usize, w: &[u8]| i >= w.len() && b[i - w.len()..i].eq_ignore_ascii_case(w);
        let Some((at, slash)) = sep(i) else { return ends(i, b"OneDrive - ").then_some(i) };
        let (mut j, mut whole) = (at, true);
        for (k, w) in self.above.iter().rev().enumerate() {
            if !ends(j, w) { whole = false; break; }
            j -= w.len();
            if k + 1 < self.above.len() { let Some((x, _)) = sep(j) else { whole = false; break }; j = x; }
        }
        if whole && !self.above.is_empty() { return Some(j); }
        // (a word of an address of the net is no folder, and a name of one or two letters is too often something else)
        (ends(at, b"Users") || !(slash || short)).then_some(i)
    }
}

pub fn no_user(b: Vec<u8>, who: &User) -> Vec<u8> {
    let mut cuts: Vec<(usize, usize)> = vec![];
    for n in &who.names {
        for i in memchr::memchr2_iter(n[0].to_ascii_lowercase(), n[0].to_ascii_uppercase(), &b) {
            let end = i + n.len();
            if end > b.len() || !b[i..end].eq_ignore_ascii_case(n) || b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c >= 0x80) { continue; }
            if let Some(from) = who.from(&b, i, n.len() < 3) { cuts.push((from, end)); }
        }
    }
    if cuts.is_empty() { return b; }
    cuts.sort_unstable();
    let mut o = Vec::with_capacity(b.len());
    let mut at = 0;
    for (from, to) in cuts { if from < at { continue; } o.extend_from_slice(&b[at..from]); o.push(b'~'); at = to; }
    o.extend_from_slice(&b[at..]);
    o
}
