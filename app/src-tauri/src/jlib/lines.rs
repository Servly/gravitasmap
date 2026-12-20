//! Journal library, part 1: reading a Journal file line by line, and the few byte-level helpers the library needs.
//! A file is only READ (opened for reading, never locked, never written). It is read in chunks, so even a huge Journal never sits in memory whole.
//! A line is one non-empty piece between two newlines (a trailing \r is cut). A line longer than MAX_LINE is not a Journal line and is skipped
//! everywhere the same way, so the line numbers of the directory, of a question and of a volume always agree.
use memchr::{memchr, memchr2, memmem};
use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

/// bytes read at once
pub const CHUNK: usize = 4 << 20;
/// a longer line is not a Journal line (the longest real ones are some tens of KB)
pub const MAX_LINE: usize = 1 << 20;

/// Calls `f(offset, line)` for every non-empty line of the file, oldest first. `f` returns false to stop. Returns the bytes read.
/// A last line without a newline counts only when it ends with `}` (the game may be in the middle of writing it).
pub fn for_each_line(path: &Path, f: impl FnMut(u64, &[u8]) -> bool) -> io::Result<u64> {
    for_each_line_from(path, 0, f)
}

/// The same, starting at byte `start`, which must be the first byte of a line (the Live mode resumes at the start of the last line it knew).
/// Offsets given to `f` and the number returned are positions in the whole file. With `start` 0 this is exactly `for_each_line`.
pub fn for_each_line_from(path: &Path, start: u64, mut f: impl FnMut(u64, &[u8]) -> bool) -> io::Result<u64> {
    let mut file = File::open(path)?;
    if start > 0 { file.seek(SeekFrom::Start(start))?; }
    let mut buf = vec![0u8; CHUNK];
    let (mut filled, mut base, mut skipping) = (0usize, start, false);
    loop {
        let n = file.read(&mut buf[filled..])?;
        if n == 0 {
            if !skipping && filled > 0 {
                let mut line = &buf[..filled];
                if line.last() == Some(&b'\r') { line = &line[..line.len() - 1]; }
                if line.last() == Some(&b'}') && line.len() <= MAX_LINE { f(base, line); }
            }
            return Ok(base + filled as u64);
        }
        filled += n;
        let mut pos = 0usize;
        while let Some(i) = memchr(b'\n', &buf[pos..filled]) {
            let end = pos + i;
            if skipping {
                skipping = false;
            } else {
                let mut line = &buf[pos..end];
                if line.last() == Some(&b'\r') { line = &line[..line.len() - 1]; }
                if !line.is_empty() && line.len() <= MAX_LINE && !f(base + pos as u64, line) { return Ok(base + end as u64 + 1); }
            }
            pos = end + 1;
        }
        // what is left is the start of the next line
        if !skipping && filled - pos > MAX_LINE { skipping = true; }
        if skipping { base += filled as u64; filled = 0; continue; }
        if pos > 0 {
            buf.copy_within(pos..filled, 0);
            filled -= pos;
            base += pos as u64;
        }
    }
}

/// Days since 1970-01-01 (the civil-from-days algorithm).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = (if y2 >= 0 { y2 } else { y2 - 399 }) / 400;
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn two(b: &[u8]) -> Option<i64> {
    if b[0].is_ascii_digit() && b[1].is_ascii_digit() { Some(((b[0] - b'0') * 10 + (b[1] - b'0')) as i64) } else { None }
}

/// "2026-08-09T12:00:00Z" (the Journal's own form; a fraction or an offset after the seconds is not read, the seconds are enough) as seconds since 1970.
pub fn ts_secs(b: &[u8]) -> Option<i64> {
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' { return None; }
    let y = two(&b[0..2])? * 100 + two(&b[2..4])?;
    let (mo, d, h, mi, s) = (two(&b[5..7])?, two(&b[8..10])?, two(&b[11..13])?, two(&b[14..16])?, two(&b[17..19])?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 { return None; }
    Some(days(y, mo, d) * 86400 + h * 3600 + mi * 60 + s)
}

/// The text between the quotes after `pat` (like `"event":"`), as far as the closing quote. Escapes are decoded.
pub fn str_after<'a>(line: &'a [u8], pat: &[u8]) -> Option<Cow<'a, str>> {
    let at = memmem::find(line, pat)? + pat.len();
    let rest = &line[at..];
    let mut i = 0;
    let mut esc = false;
    while i < rest.len() {
        match rest[i] {
            b'\\' => { esc = true; i += 2; continue; }
            b'"' => break,
            _ => {}
        }
        i += 1;
    }
    if i >= rest.len() { return None; }
    let raw = &rest[..i];
    if !esc { return Some(String::from_utf8_lossy(raw)); }
    let mut quoted = Vec::with_capacity(raw.len() + 2);
    quoted.push(b'"');
    quoted.extend_from_slice(raw);
    quoted.push(b'"');
    serde_json::from_slice::<String>(&quoted).ok().map(Cow::Owned)
}

fn event_finder() -> &'static memmem::Finder<'static> {
    static F: OnceLock<memmem::Finder<'static>> = OnceLock::new();
    F.get_or_init(|| memmem::Finder::new(b"\"event\":\"").into_owned())
}
fn stamp_finder() -> &'static memmem::Finder<'static> {
    static F: OnceLock<memmem::Finder<'static>> = OnceLock::new();
    F.get_or_init(|| memmem::Finder::new(b"\"timestamp\":\"").into_owned())
}

/// The event name of a line, as written (the game puts it right after the timestamp, so only the start of the line is searched first).
pub fn kind_of(line: &[u8]) -> Option<&[u8]> {
    let f = event_finder();
    let head = &line[..line.len().min(160)];
    let at = f.find(head).or_else(|| f.find(line))? + 9;
    let rest = &line[at..];
    let end = memchr(b'"', rest)?;
    Some(&rest[..end])
}

/// The time of a line, in seconds since 1970.
pub fn time_of(line: &[u8]) -> Option<i64> {
    let at = stamp_finder().find(&line[..line.len().min(80)])? + 13;
    ts_secs(&line[at..])
}

/// How a needle must sit in a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// anywhere
    Plain,
    /// standing alone: no letter, digit or non-ASCII byte right before or after it (a system or a station name: "Sol" is not in "Resolve")
    Whole,
    /// inside a VALUE the game wrote, never inside a field name ("count" is not found in every Materials line because of `"Count":5`)
    Value,
}

/// Does `hay` hold `needle` (already lower-case), ignoring the case of ASCII letters? Other bytes must be equal.
pub fn ci_contains(hay: &[u8], needle: &[u8]) -> bool { find_ci(hay, needle, Mode::Plain).is_some() }

/// The same, but the needle must stand alone (see Mode::Whole).
pub fn ci_contains_name(hay: &[u8], needle: &[u8]) -> bool { find_ci(hay, needle, Mode::Whole).is_some() }

/// The same, but only inside a value (see Mode::Value).
pub fn ci_contains_value(hay: &[u8], needle: &[u8]) -> bool { find_ci(hay, needle, Mode::Value).is_some() }

fn word_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b >= 0x80 }

/// Is the byte at `at` inside a field NAME (a string that is followed by a colon)? Field names are short, so only a few bytes are looked at.
fn in_key(hay: &[u8], at: usize) -> bool {
    const REACH: usize = 160;
    // the opening quote: the first quote to the left that no backslash escapes
    let lo = at.saturating_sub(REACH);
    let mut i = at;
    let open = loop {
        if i == lo { return false; }
        i -= 1;
        if hay[i] == b'"' {
            let mut bs = 0usize;
            while i > bs && hay[i - 1 - bs] == b'\\' { bs += 1; }
            if bs % 2 == 0 { break i; }
        }
    };
    // the closing quote
    let hi = (at + REACH).min(hay.len());
    let mut j = at.max(open + 1);
    while j < hi {
        if hay[j] == b'\\' { j += 2; continue; }
        if hay[j] == b'"' {
            let mut k = j + 1;
            while k < hay.len() && (hay[k] == b' ' || hay[k] == b'\t') { k += 1; }
            return k < hay.len() && hay[k] == b':';
        }
        j += 1;
    }
    false
}

/// Where `needle` first stands in `hay` (ignoring the case of ASCII letters), by `mode`.
pub fn find_ci(hay: &[u8], needle: &[u8], mode: Mode) -> Option<usize> {
    let n = needle.len();
    if n == 0 { return Some(0); }
    if hay.len() < n { return None; }
    let (a, b) = (needle[0], needle[0].to_ascii_uppercase());
    let last = hay.len() - n;
    let mut from = 0usize;
    while from <= last {
        let i = if a == b { memchr(a, &hay[from..=last]) } else { memchr2(a, b, &hay[from..=last]) };
        let at = from + i?;
        if hay[at + 1..at + n].iter().zip(&needle[1..]).all(|(x, y)| x.to_ascii_lowercase() == *y) {
            let ok = match mode {
                Mode::Plain => true,
                Mode::Whole => !(at > 0 && word_byte(hay[at - 1])) && !(at + n < hay.len() && word_byte(hay[at + n])),
                Mode::Value => !in_key(hay, at),
            };
            if ok { return Some(at); }
        }
        from = at + 1;
    }
    None
}

/// The word the match at `at..at+n` sits in: the match grown to the left and right over letters and digits (at most 28 bytes each way).
pub fn word_around(hay: &[u8], at: usize, n: usize) -> (usize, usize) {
    let (mut s, mut e) = (at, (at + n).min(hay.len()));
    while s > 0 && at - s < 28 && word_byte(hay[s - 1]) { s -= 1; }
    while e < hay.len() && e - (at + n) < 28 && word_byte(hay[e]) { e += 1; }
    (s, e)
}

/// A readable piece of the line around a match: about `before` bytes before it and `after` after it, cut at character boundaries.
pub fn snippet(hay: &[u8], at: usize, n: usize, before: usize, after: usize) -> String {
    let mut s = at.saturating_sub(before);
    let mut e = (at + n + after).min(hay.len());
    while s < e && s > 0 && (hay[s] & 0xC0) == 0x80 { s += 1; }
    while e > s && e < hay.len() && (hay[e] & 0xC0) == 0x80 { e -= 1; }
    let mut out = String::new();
    if s > 0 { out.push('…'); }
    out.push_str(&String::from_utf8_lossy(&hay[s..e]));
    if e < hay.len() { out.push('…'); }
    out
}
