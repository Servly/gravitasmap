//! Journal library, part 4: one VOLUME (one Journal file) opened for the reading room.
//! A volume is a small card per line (where the line is, how long, its event kind, its time), built by reading the file once. The lines themselves
//! stay in the game's file: the window asks for the few it shows (`read_lines`) and reads one whole when it is opened (`read_line`).
//! Built volumes are kept in a small cache (CACHE_CAP bytes, the oldest leave first, all of it is dropped by `Cache::clear`). The file is opened for
//! reading each time and closed again: no handle is held on a Journal, so the game is never in its way.
use super::lines::{for_each_line, for_each_line_from, kind_of, time_of};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

/// bytes of cards kept in all (about 14 bytes a line)
pub const CACHE_CAP: usize = 32 << 20;
/// cards are made for the first lines only (the game begins a new Journal after 500,000 lines, so no Journal of the game reaches this)
pub const MAX_LINES: usize = 600_000;
/// a line longer than this is not sent with the rows, only its kind and size (the whole line is fetched when it is opened)
pub const LARGE: usize = 16 << 10;
/// at most this many bytes are read for one page of rows
const PAGE_BYTES: u64 = 8 << 20;

pub struct Vol {
    pub name: String,
    pub t0: i64,
    /// file size when the cards were made
    pub size: u64,
    pub off: Vec<u32>,
    pub len: Vec<u32>,
    /// number into `kt`
    pub kind: Vec<u16>,
    /// seconds after t0
    pub ts: Vec<u32>,
    /// the event kinds this file holds, in the order they first appear
    pub kt: Vec<String>,
    /// the file has more lines than MAX_LINES
    pub trunc: bool,
}

impl Vol {
    pub fn build(path: &Path, name: &str) -> io::Result<Vol> {
        let mut v = Vol { name: name.to_string(), t0: 0, size: 0, off: Vec::new(), len: Vec::new(), kind: Vec::new(), ts: Vec::new(), kt: Vec::new(), trunc: false };
        let mut ids: HashMap<Vec<u8>, u16> = HashMap::new();
        let mut last_t = 0u32;
        let read = for_each_line(path, |off, line| {
            if v.off.len() >= MAX_LINES { v.trunc = true; return false; }
            let k = kind_of(line).unwrap_or(b"");
            let id = match ids.get(k) {
                Some(i) => *i,
                None => {
                    let i = v.kt.len() as u16;
                    v.kt.push(String::from_utf8_lossy(k).into_owned());
                    ids.insert(k.to_vec(), i);
                    i
                }
            };
            if let Some(t) = time_of(line) {
                if v.t0 == 0 { v.t0 = t; }
                last_t = (t - v.t0).max(0) as u32;
            }
            v.off.push(off as u32);
            v.len.push(line.len() as u32);
            v.kind.push(id);
            v.ts.push(last_t);
            true
        })?;
        v.size = read;
        v.off.shrink_to_fit(); v.len.shrink_to_fit(); v.kind.shrink_to_fit(); v.ts.shrink_to_fit();
        Ok(v)
    }

    /// This volume after the file has grown (the Live mode of the reading room). The cards of every line before the LAST card are kept, and the file is
    /// read again from the start of the last card: the game may have been in the middle of writing it, or it was counted without its newline and has
    /// since grown. The result is exactly what `Vol::build` gives for the file as it is now (a test cuts a file at every byte and compares).
    /// Only the new bytes are read. A volume that was cut at MAX_LINES is never extended, and a file smaller than the volume is an error ("the file changed").
    /// (The loop below repeats `build`'s, on purpose: `build` stays as it was, and that test is what keeps the two equal. Event names are ASCII.)
    pub fn extended(&self, path: &Path) -> io::Result<Vol> {
        if self.trunc { return Err(io::Error::new(io::ErrorKind::Unsupported, "a cut volume is not extended")); }
        if std::fs::metadata(path)?.len() < self.size { return Err(io::Error::new(io::ErrorKind::InvalidData, "the file changed")); }
        let keep = self.n().saturating_sub(1);
        let start = if self.n() > 0 { self.off[keep] as u64 } else { 0 };
        let mut v = Vol { name: self.name.clone(), t0: if keep > 0 { self.t0 } else { 0 }, size: 0, off: self.off[..keep].to_vec(), len: self.len[..keep].to_vec(), kind: self.kind[..keep].to_vec(), ts: self.ts[..keep].to_vec(), kt: Vec::new(), trunc: false };
        // the kinds the kept cards use, in the order they first appeared (an entry only the dropped card brought goes too: a fresh build would not have it)
        let used = v.kind.iter().copied().max().map_or(0, |m| m as usize + 1);
        v.kt = self.kt[..used.min(self.kt.len())].to_vec();
        let mut ids: HashMap<Vec<u8>, u16> = v.kt.iter().enumerate().map(|(i, s)| (s.as_bytes().to_vec(), i as u16)).collect();
        let mut last_t = if keep > 0 { self.ts[keep - 1] } else { 0 };
        let read = for_each_line_from(path, start, |off, line| {
            if v.off.len() >= MAX_LINES { v.trunc = true; return false; }
            let k = kind_of(line).unwrap_or(b"");
            let id = match ids.get(k) {
                Some(i) => *i,
                None => {
                    let i = v.kt.len() as u16;
                    v.kt.push(String::from_utf8_lossy(k).into_owned());
                    ids.insert(k.to_vec(), i);
                    i
                }
            };
            if let Some(t) = time_of(line) {
                if v.t0 == 0 { v.t0 = t; }
                last_t = (t - v.t0).max(0) as u32;
            }
            v.off.push(off as u32);
            v.len.push(line.len() as u32);
            v.kind.push(id);
            v.ts.push(last_t);
            true
        })?;
        v.size = read;
        v.off.shrink_to_fit(); v.len.shrink_to_fit(); v.kind.shrink_to_fit(); v.ts.shrink_to_fit();
        Ok(v)
    }

    pub fn n(&self) -> usize { self.off.len() }

    pub fn bytes(&self) -> usize {
        self.off.capacity() * 4 + self.len.capacity() * 4 + self.kind.capacity() * 2 + self.ts.capacity() * 4 + self.kt.iter().map(|s| s.capacity() + 24).sum::<usize>() + 128
    }

    /// The rows `from..from+count`: (line number, the line, its size). A line over LARGE bytes comes without its text.
    pub fn read_lines(&self, path: &Path, from: usize, count: usize) -> io::Result<Vec<(usize, Option<String>, u32)>> {
        let n = self.n();
        if from >= n || count == 0 { return Ok(Vec::new()); }
        let mut end = (from + count).min(n);
        // a page never reads more than PAGE_BYTES
        while end > from + 1 && (self.off[end - 1] as u64 + self.len[end - 1] as u64) - self.off[from] as u64 > PAGE_BYTES { end = from + (end - from) / 2; }
        let a = self.off[from] as u64;
        let b = self.off[end - 1] as u64 + self.len[end - 1] as u64;
        let mut f = File::open(path)?;
        if f.metadata()?.len() < self.size { return Err(io::Error::new(io::ErrorKind::InvalidData, "the file changed")); }
        f.seek(SeekFrom::Start(a))?;
        let mut buf = vec![0u8; (b - a) as usize];
        f.read_exact(&mut buf)?;
        Ok((from..end).map(|i| {
            let (o, l) = ((self.off[i] as u64 - a) as usize, self.len[i] as usize);
            (i, if l > LARGE { None } else { Some(String::from_utf8_lossy(&buf[o..o + l]).into_owned()) }, l as u32)
        }).collect())
    }

    /// The lines with these numbers (the file is opened once). A line over LARGE bytes comes without its text. Numbers past the end are left out.
    pub fn read_at(&self, path: &Path, ns: &[usize]) -> io::Result<Vec<(usize, Option<String>, u32)>> {
        let mut f = File::open(path)?;
        if f.metadata()?.len() < self.size { return Err(io::Error::new(io::ErrorKind::InvalidData, "the file changed")); }
        let mut out = Vec::with_capacity(ns.len());
        let mut buf: Vec<u8> = Vec::new();
        for &i in ns {
            if i >= self.n() { continue; }
            let l = self.len[i] as usize;
            if l > LARGE { out.push((i, None, l as u32)); continue; }
            f.seek(SeekFrom::Start(self.off[i] as u64))?;
            buf.resize(l, 0);
            f.read_exact(&mut buf)?;
            out.push((i, Some(String::from_utf8_lossy(&buf).into_owned()), l as u32));
        }
        Ok(out)
    }

    /// Where a line begins in the file (None: the volume has no such line).
    pub fn start_of(&self, i: usize) -> Option<u64> { self.off.get(i).map(|o| *o as u64) }

    /// One whole line.
    pub fn read_line(&self, path: &Path, i: usize) -> io::Result<String> {
        if i >= self.n() { return Err(io::Error::new(io::ErrorKind::NotFound, "no such line")); }
        let mut f = File::open(path)?;
        if f.metadata()?.len() < self.size { return Err(io::Error::new(io::ErrorKind::InvalidData, "the file changed")); }
        f.seek(SeekFrom::Start(self.off[i] as u64))?;
        let mut buf = vec![0u8; self.len[i] as usize];
        f.read_exact(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}

/// The volumes built lately. The oldest leave first when the cards together pass CACHE_CAP.
#[derive(Default)]
pub struct Cache {
    map: HashMap<String, Arc<Vol>>,
    order: VecDeque<String>,
    pub bytes: usize,
}

impl Cache {
    pub fn get(&mut self, name: &str) -> Option<Arc<Vol>> {
        let v = self.map.get(name)?.clone();
        if let Some(p) = self.order.iter().position(|n| n == name) {
            let n = self.order.remove(p);
            if let Some(n) = n { self.order.push_back(n); }
        }
        Some(v)
    }
    pub fn put(&mut self, v: Arc<Vol>) {
        self.drop_name(&v.name);
        let b = v.bytes();
        if b > CACHE_CAP { return; } // (one volume bigger than the whole cache is used once and not kept)
        while self.bytes + b > CACHE_CAP {
            let Some(old) = self.order.pop_front() else { break };
            if let Some(o) = self.map.remove(&old) { self.bytes = self.bytes.saturating_sub(o.bytes()); }
        }
        self.bytes += b;
        self.order.push_back(v.name.clone());
        self.map.insert(v.name.clone(), v);
    }
    pub fn drop_name(&mut self, name: &str) {
        if let Some(o) = self.map.remove(name) {
            self.bytes = self.bytes.saturating_sub(o.bytes());
            self.order.retain(|n| n != name);
        }
    }
    pub fn clear(&mut self) { self.map.clear(); self.order.clear(); self.bytes = 0; self.map.shrink_to_fit(); }
    pub fn count(&self) -> usize { self.map.len() }
}
