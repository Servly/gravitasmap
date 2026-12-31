//! Journal library, part 1: reading a Journal file line by line, and the few byte-level helpers the library needs.
//! A file is only READ (opened for reading, never locked, never written). It is read in chunks, so even a huge Journal never sits in memory whole.
//! A line is one non-empty piece between two newlines (a trailing \r is cut). A line longer than MAX_LINE is not a Journal line and is skipped
//! everywhere the same way, so the line numbers of the directory, of a question and of a volume always agree. The directory counts such lines (`read_lines`).
use memchr::{memchr, memchr2, memchr3, memmem};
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
pub fn for_each_line_from(path: &Path, start: u64, f: impl FnMut(u64, &[u8]) -> bool) -> io::Result<u64> { read_lines(path, start, f, |_, _| {}) }

/// The same, and `left` is told of every piece of the file that is no line here: where it begins, and whether it is a line longer than MAX_LINE (true) or a last
/// line without its end (false, the game is writing it or was cut off in it). The directory counts them, so the window can say what its lists do not have.
pub fn read_lines(path: &Path, start: u64, mut f: impl FnMut(u64, &[u8]) -> bool, mut left: impl FnMut(u64, bool)) -> io::Result<u64> {
    let mut file = File::open(path)?;
    if start > 0 { file.seek(SeekFrom::Start(start))?; }
    let mut buf = vec![0u8; CHUNK];
    let (mut filled, mut base, mut skipping, mut skip_at) = (0usize, start, false, 0u64);
    loop {
        let n = file.read(&mut buf[filled..])?;
        if n == 0 {
            if skipping { left(skip_at, true); }
            if !skipping && filled > 0 {
                let mut line = &buf[..filled];
                if line.last() == Some(&b'\r') { line = &line[..line.len() - 1]; }
                if line.last() == Some(&b'}') && line.len() <= MAX_LINE { f(base, line); } else if !line.is_empty() { left(base, line.len() > MAX_LINE); }
            }
            return Ok(base + filled as u64);
        }
        filled += n;
        let mut pos = 0usize;
        while let Some(i) = memchr(b'\n', &buf[pos..filled]) {
            let end = pos + i;
            if skipping {
                skipping = false;
                left(skip_at, true);
            } else {
                let mut line = &buf[pos..end];
                if line.last() == Some(&b'\r') { line = &line[..line.len() - 1]; }
                if line.len() > MAX_LINE { left(base + pos as u64, true); }
                else if !line.is_empty() && !f(base + pos as u64, line) { return Ok(base + end as u64 + 1); }
            }
            pos = end + 1;
        }
        // what is left is the start of the next line
        if !skipping && filled - pos > MAX_LINE { skipping = true; skip_at = base + pos as u64; }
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

/// Seconds since 1970 as the Journal writes a time, without the Z: "2026-08-09T12:00:00" (the way back of `days`).
pub fn stamp(secs: i64) -> [u8; 19] {
    let (z, s) = (secs.div_euclid(86400) + 719468, secs.rem_euclid(86400));
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let mut b = *b"0000-00-00T00:00:00";
    for (at, n) in [(0, y / 100), (2, y % 100), (5, m), (8, doy - (153 * mp + 2) / 5 + 1), (11, s / 3600), (14, s / 60 % 60), (17, s % 60)] {
        b[at] = b'0' + (n / 10 % 10) as u8;
        b[at + 1] = b'0' + (n % 10) as u8;
    }
    b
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

/// The whole number after `pat` (like `"Reward":`), None when no digit follows.
pub fn int_after(line: &[u8], pat: &[u8]) -> Option<i64> {
    let rest = &line[memmem::find(line, pat)? + pat.len()..];
    let rest = &rest[rest.iter().take_while(|b| **b == b' ').count()..];
    let n = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    std::str::from_utf8(&rest[..n]).ok()?.parse().ok()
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

/// a byte a field name is made of (every name the game writes: letters, digits and underscores)
fn name_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }

/// The whole field NAME the piece `at..at+n` sits in (start and end, without the quotes): a plain string that is followed by a colon. None when the piece is
/// in a value, also in a value that holds quotes and colons itself (their quotes are written with a backslash).
pub fn name_at(hay: &[u8], at: usize, n: usize) -> Option<(usize, usize)> {
    let mut e = at + n;
    while e < hay.len() && name_byte(hay[e]) { e += 1; }
    if hay.get(e) != Some(&b'"') { return None; }
    let mut k = e + 1;
    while k < hay.len() && (hay[k] == b' ' || hay[k] == b'\t') { k += 1; }
    if hay.get(k) != Some(&b':') || !hay[at..at + n].iter().all(|b| name_byte(*b)) { return None; }
    let mut s = at;
    while s > 0 && name_byte(hay[s - 1]) { s -= 1; }
    if s == 0 || hay[s - 1] != b'"' || (s > 1 && hay[s - 2] == b'\\') { return None; }
    Some((s, e))
}

/// A word to look for (lower-case, every i of a Turkish text as a plain i: see `fold_i`) and the letter of it that is met least often in a Journal: that one is
/// jumped to, the rest is compared there. An i of the word is any of i, I, İ and ı in the line, so what is found can be longer than the word.
pub struct Word { pub text: Vec<u8>, rare: usize, /// it has a letter, so it can be part of a field name
    pub letters: bool,
    /// it has to stand alone (a single letter or digit: "3" is found in "Sol 3", not in "31" or "1.3")
    alone: bool }

/// The two letters i of a Turkish text that no other text has (İ and ı) as a plain i, the way every i is looked for.
pub fn fold_i(w: &str) -> Cow<'_, str> { if w.contains(['İ', 'ı']) { Cow::Owned(w.replace(['İ', 'ı'], "i")) } else { Cow::Borrowed(w) } }

/// How many bytes of `hay` at `at` are the letter `c` of a word (0: another letter).
#[inline]
fn eat(hay: &[u8], at: usize, c: u8) -> usize {
    match hay.get(at) { Some(b) if b.to_ascii_lowercase() == c => 1, Some(0xC4) if c == b'i' && matches!(hay.get(at + 1), Some(0xB0 | 0xB1)) => 2, _ => 0 }
}
/// The same, for the letter that ends before `end`.
#[inline]
fn eat_back(hay: &[u8], end: usize, c: u8) -> usize {
    if end == 0 { return 0; }
    if hay[end - 1].to_ascii_lowercase() == c { return 1; }
    if c == b'i' && end > 1 && hay[end - 2] == 0xC4 && matches!(hay[end - 1], 0xB0 | 0xB1) { 2 } else { 0 }
}

impl Word {
    pub fn new(text: Vec<u8>) -> Word {
        const COMMON_FIRST: &[u8] = b" \"e:taionsr,l0c1mdu2pg3hy_4f5b6v78k9w.-jxqz";
        // (an i is jumped to only when the word has no other letter: it can be written in three ways)
        let rare = (0..text.len()).max_by_key(|i| if text[*i] == b'i' { 0 } else { 1 + COMMON_FIRST.iter().position(|c| *c == text[*i]).unwrap_or(COMMON_FIRST.len()) }).unwrap_or(0);
        let letters = text.iter().any(|b| b.is_ascii_alphabetic() || *b == b'_');
        // (one letter or digit; one sign of Chinese, Japanese or Korean is a word of its own)
        let alone = std::str::from_utf8(&text).is_ok_and(|t| { let mut c = t.chars(); c.next().is_some_and(|x| x.is_alphanumeric() && (x as u32) < 0x2E80) && c.next().is_none() });
        Word { text, rare, letters, alone }
    }

    /// Where the word next stands in `hay`, looking for its rare letter from byte `from` on: (that letter's place, start, end).
    fn next(&self, hay: &[u8], mut from: usize) -> Option<(usize, usize, usize)> {
        let (w, r) = (self.text.as_slice(), self.rare);
        let c = *w.get(r)?;
        let up = c.to_ascii_uppercase();
        while from < hay.len() {
            let rest = &hay[from..];
            let p = from + if c == b'i' { memchr3(b'i', b'I', 0xC4, rest) } else if c == up { memchr(c, rest) } else { memchr2(c, up, rest) }?;
            from = p + 1;
            let mut e = p + match eat(hay, p, c) { 0 => continue, n => n };
            if !w[r + 1..].iter().all(|x| { let n = eat(hay, e, *x); e += n; n > 0 }) { continue; }
            let mut s = p;
            if !w[..r].iter().rev().all(|x| { let n = eat_back(hay, s, *x); s -= n; n > 0 }) { continue; }
            if self.alone && !stands_alone(hay, s, e) { continue; }
            return Some((p, s, e));
        }
        None
    }
    /// Does the word stand anywhere in this text?
    pub fn is_in(&self, hay: &[u8]) -> bool { self.text.is_empty() || self.next(hay, 0).is_some() }
    /// Where it first stands: (start, length).
    pub fn find(&self, hay: &[u8]) -> Option<(usize, usize)> { self.next(hay, 0).map(|(_, s, e)| (s, e - s)) }
}

/// No letter or digit beside it, and it is no part of a number with a point in it ("3" in "Sol 3", not in "1.3").
fn stands_alone(hay: &[u8], s: usize, e: usize) -> bool {
    let digit = |i: usize| hay.get(i).is_some_and(u8::is_ascii_digit);
    !(s > 0 && word_byte(hay[s - 1]) || s > 1 && hay[s - 1] == b'.' && digit(s - 2) || hay.get(e).is_some_and(|b| word_byte(*b)) || hay.get(e) == Some(&b'.') && digit(e + 1))
}

/// One look through a line for a word, from byte `from` on: where it first stands in a VALUE, and in which field names it stands (start and length). Every field
/// name goes into `names` once (start and end in the line). After the first value the rest of the line is looked at for names only.
#[allow(clippy::type_complexity)]
pub fn word_in(hay: &[u8], word: &Word, mut from: usize, names: &mut Vec<(u32, u32)>) -> (Option<(usize, usize)>, Option<(usize, usize)>) {
    let (mut value, mut name) = (None, None);
    while let Some((p, s, e)) = word.next(hay, from) {
        from = p + 1;
        match name_at(hay, s, e - s) {
            None => { if value.is_none() { value = Some((s, e - s)); } }
            Some((a, b)) => {
                if name.is_none() { name = Some((s, e - s)); }
                let w = &hay[a..b];
                if !names.iter().any(|(x, y)| &hay[*x as usize..*y as usize] == w) { names.push((a as u32, b as u32)); }
                from = b + 1;
            }
        }
    }
    (value, name)
}

/// Where the time of a line ends (the byte after its closing quote), 0 when it does not begin with one.
pub fn after_time(line: &[u8]) -> usize {
    let head = &line[..line.len().min(120)];
    let Some(a) = stamp_finder().find(head).map(|i| i + 13) else { return 0 };
    memchr(b'"', &head[a..]).map_or(0, |i| a + i + 1)
}

/// Where a line has exactly this field (the name as the game writes it, case and all).
pub fn field_in(hay: &[u8], name: &[u8]) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = memmem::find(&hay[from..], name) {
        let at = from + i;
        if name_at(hay, at, name.len()) == Some((at, at + name.len())) { return Some(at); }
        from = at + 1;
    }
    None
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
                Mode::Value => name_at(hay, at, n).is_none(),
            };
            if ok { return Some(at); }
        }
        from = at + 1;
    }
    None
}

/// The word the match at `at..at+n` sits in: the match grown to the left and right over letters and digits (at most 28 bytes each way, whole characters).
pub fn word_around(hay: &[u8], at: usize, n: usize) -> (usize, usize) {
    let (mut s, mut e) = (at, (at + n).min(hay.len()));
    while s > 0 && at - s < 28 && word_byte(hay[s - 1]) { s -= 1; }
    while e < hay.len() && e - (at + n) < 28 && word_byte(hay[e]) { e += 1; }
    while s < at && (hay[s] & 0xC0) == 0x80 { s += 1; }
    while e > at + n && e < hay.len() && (hay[e] & 0xC0) == 0x80 { e -= 1; }
    (s, e)
}

/// Where a readable piece of the line around a match begins and ends: about `before` bytes before it and `after` after it, cut at character boundaries.
pub fn piece(hay: &[u8], at: usize, n: usize, before: usize, after: usize) -> (usize, usize) {
    let mut s = at.saturating_sub(before);
    let mut e = (at + n + after).min(hay.len());
    while s < e && s > 0 && (hay[s] & 0xC0) == 0x80 { s += 1; }
    while e > s && e < hay.len() && (hay[e] & 0xC0) == 0x80 { e -= 1; }
    (s, e)
}

/// Where a line's event name begins, and where its own fields begin after it. (0, 0) when the line does not begin with a time and an event.
pub fn event_at(line: &[u8]) -> (usize, usize) {
    let head = &line[..line.len().min(120)];
    let Some(a) = memchr::memmem::find(head, b"\"event\":\"").map(|i| i + 9) else { return (0, 0) };
    let Some(b) = memchr::memchr(b'"', &head[a..]).map(|i| a + i + 1) else { return (0, 0) };
    (a, b + line[b..].iter().take_while(|c| **c == b',' || **c == b' ').count())
}

/// The part of a line shown for a match at `at`: (from, to, does the line go on before, after). The page has the time and the event in places of their own,
/// so the part begins after them and never half in them: a match in the event name itself shows the line's fields from the first one on (none: nothing).
/// Little is shown before the match, so that it is seen in a narrow window too.
pub fn shown_part(line: &[u8], at: usize, len: usize) -> (usize, usize, bool, bool) {
    let (ev, own) = event_at(line);
    if at >= own {
        let (s, e) = piece(line, at, len, 40, 100);
        return (s.max(own), e, s > own, e < line.len());
    }
    if at < ev { let (_, e) = piece(line, at, len, 0, 100); return (0, e, false, e < line.len()); }
    if line[own..].first() == Some(&b'}') { return (own, own, false, false); }
    let (s, e) = piece(line, own, 0, 0, 140);
    (s, e, false, e < line.len())
}

/// The piece as text, with "…" where the line goes on.
pub fn piece_text(piece: &[u8], cut_before: bool, cut_after: bool) -> String {
    let mut out = String::new();
    if cut_before { out.push('…'); }
    out.push_str(&String::from_utf8_lossy(piece));
    if cut_after { out.push('…'); }
    out
}
