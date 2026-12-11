//! Journal library, part 2: the DIRECTORY. One small record per Journal file ("volume"), always in memory, built by reading each file once.
//! A record keeps: name, size and modified time (to know when a file changed), the first and last time, the game version, the commander, the number
//! of lines, how many lines of each event kind, and the exact sets of systems and stations the file visited. Nothing else of the file is kept:
//! the lines stay in the game's files and are read again, only when a question or the reading room needs them.
//! The directory is only a card index. It is never written to disk (phase 1) and never sent anywhere. The files are only read.
use super::lines::{for_each_line, kind_of, str_after, time_of};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

/// Names that get a number: event kinds, game versions, commanders, systems, stations. Number 0 is always the empty name.
#[derive(Default)]
pub struct Names {
    list: Vec<String>,
    map: HashMap<String, u32>,
}

impl Names {
    pub fn new() -> Self {
        let mut n = Names::default();
        n.id("");
        n
    }
    pub fn id(&mut self, s: &str) -> u32 {
        if let Some(i) = self.map.get(s) { return *i; }
        let i = self.list.len() as u32;
        self.list.push(s.to_string());
        self.map.insert(s.to_string(), i);
        i
    }
    pub fn get(&self, s: &str) -> Option<u32> { self.map.get(s).copied() }
    pub fn name(&self, i: u32) -> &str { self.list.get(i as usize).map(String::as_str).unwrap_or("") }
    pub fn len(&self) -> usize { self.list.len() }
    pub fn all(&self) -> &[String] { &self.list }
    /// bytes held (the text twice, once in the list and once as the map's key, the list and an estimate for the map)
    pub fn bytes(&self) -> usize {
        let text: usize = self.list.iter().map(|s| s.capacity()).sum();
        text * 2 + self.list.capacity() * 24 + self.map.capacity() * (24 + 4 + 1)
    }
}

/// One Journal file, as the directory knows it.
pub struct FileRec {
    pub name: String,
    /// sort key (journal::name_key): the files in time order, the old and the ISO name forms together
    pub key: String,
    pub size: u64,
    /// modified time, milliseconds since 1970 (only to see that a file changed)
    pub mtime: u64,
    pub t0: i64,
    pub t1: i64,
    pub lines: u32,
    pub ver: u32,
    pub cmdr: u32,
    /// 0 unknown, 1 Horizons, 2 Odyssey (the Fileheader's flag)
    pub ody: u8,
    /// (kind, lines), sorted by kind
    pub kinds: Box<[(u16, u32)]>,
    pub systems: Box<[u32]>,
    pub stations: Box<[u32]>,
}

impl FileRec {
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<FileRec>() + self.name.capacity() + self.key.capacity() + self.kinds.len() * 8 + (self.systems.len() + self.stations.len()) * 4
    }
    pub fn count_of(&self, kind: u16) -> u32 {
        self.kinds.binary_search_by_key(&kind, |k| k.0).map(|i| self.kinds[i].1).unwrap_or(0)
    }
}

/// What reading one file gave (names still as text: the directory turns them into numbers).
#[derive(Default)]
pub struct Scanned {
    pub lines: u32,
    pub t0: i64,
    pub t1: i64,
    pub ver: String,
    pub cmdr: String,
    pub ody: u8,
    pub kinds: HashMap<Vec<u8>, u32>,
    pub systems: HashSet<String>,
    pub stations: HashSet<String>,
    /// lines whose time could not be read
    pub no_time: u32,
    /// bytes read
    pub bytes: u64,
}

/// Reads one file once. Only the event name and the time of every line are looked at; the few lines that carry the game version, the commander,
/// a system or a station are looked at a little more. No line is parsed whole.
pub fn scan_file(path: &Path) -> io::Result<Scanned> {
    let mut s = Scanned::default();
    let read = for_each_line(path, |_, line| {
        s.lines += 1;
        match time_of(line) {
            Some(t) => { if s.t0 == 0 { s.t0 = t; } s.t1 = t; }
            None => s.no_time += 1,
        }
        let Some(kind) = kind_of(line) else { return true };
        match s.kinds.get_mut(kind) {
            Some(n) => *n += 1,
            None => { s.kinds.insert(kind.to_vec(), 1); }
        }
        match kind {
            b"FSDJump" | b"CarrierJump" | b"Location" | b"Docked" => {
                if let Some(sys) = str_after(line, b"\"StarSystem\":\"") {
                    if !sys.is_empty() && !s.systems.contains(sys.as_ref()) { s.systems.insert(sys.into_owned()); }
                }
                if kind != b"FSDJump" {
                    let st = str_after(line, b"\"StationName_Localised\":\"").filter(|x| !x.is_empty()).or_else(|| str_after(line, b"\"StationName\":\""));
                    if let Some(st) = st {
                        if !st.is_empty() && !s.stations.contains(st.as_ref()) { s.stations.insert(st.into_owned()); }
                    }
                }
            }
            b"Fileheader" | b"LoadGame" | b"Commander" => {
                if let Ok(v) = serde_json::from_slice::<Value>(line) {
                    let t = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
                    if s.ver.is_empty() { s.ver = t("gameversion").to_string(); }
                    if s.cmdr.is_empty() { s.cmdr = if kind == b"Commander" { t("Name") } else { t("Commander") }.to_string(); }
                    if s.ody == 0 {
                        if let Some(o) = v.get("Odyssey").and_then(Value::as_bool) { s.ody = if o { 2 } else { 1 }; }
                    }
                }
            }
            _ => {}
        }
        true
    })?;
    s.bytes = read;
    Ok(s)
}

/// The directory: every file's record (oldest first) and the names they use.
pub struct Lib {
    pub files: Vec<FileRec>,
    pub kinds: Names,
    pub vers: Names,
    pub cmdrs: Names,
    pub systems: Names,
    pub stations: Names,
}

impl Lib {
    pub fn new() -> Self {
        Lib { files: Vec::new(), kinds: Names::new(), vers: Names::new(), cmdrs: Names::new(), systems: Names::new(), stations: Names::new() }
    }

    pub fn find(&self, key: &str) -> Result<usize, usize> { self.files.binary_search_by(|f| f.key.as_str().cmp(key)) }
    pub fn index_of(&self, name: &str) -> Option<usize> {
        let k = crate::journal::name_key(name);
        self.find(&k).ok().filter(|i| self.files[*i].name == name)
    }

    /// Put one read file into the directory (a changed file replaces its old record).
    pub fn put(&mut self, name: &str, size: u64, mtime: u64, s: Scanned) {
        let key = crate::journal::name_key(name);
        let mut kinds: Vec<(u16, u32)> = s.kinds.iter().filter_map(|(k, n)| {
            let id = self.kinds.id(&String::from_utf8_lossy(k));
            u16::try_from(id).ok().map(|id| (id, *n))
        }).collect();
        kinds.sort_unstable();
        let mut systems: Vec<u32> = s.systems.iter().map(|x| self.systems.id(x)).collect();
        systems.sort_unstable();
        let mut stations: Vec<u32> = s.stations.iter().map(|x| self.stations.id(x)).collect();
        stations.sort_unstable();
        let rec = FileRec {
            name: name.to_string(), key: key.clone(), size, mtime, t0: s.t0, t1: s.t1, lines: s.lines,
            ver: self.vers.id(&s.ver), cmdr: self.cmdrs.id(&s.cmdr), ody: s.ody,
            kinds: kinds.into_boxed_slice(), systems: systems.into_boxed_slice(), stations: stations.into_boxed_slice(),
        };
        match self.find(&key) {
            Ok(i) => self.files[i] = rec,
            Err(i) => self.files.insert(i, rec),
        }
    }

    pub fn remove(&mut self, name: &str) {
        if let Some(i) = self.index_of(name) { self.files.remove(i); }
    }

    /// bytes the directory holds (an estimate from what is allocated)
    pub fn bytes(&self) -> usize {
        self.files.iter().map(FileRec::bytes).sum::<usize>() + self.files.capacity() * std::mem::size_of::<FileRec>() - self.files.len() * std::mem::size_of::<FileRec>()
            + self.kinds.bytes() + self.vers.bytes() + self.cmdrs.bytes() + self.systems.bytes() + self.stations.bytes()
    }

    pub fn lines(&self) -> u64 { self.files.iter().map(|f| f.lines as u64).sum() }
    pub fn size(&self) -> u64 { self.files.iter().map(|f| f.size).sum() }

    /// The directory for the window, in columns (small to send, quick to parse). Kinds are written as pairs: kind number, lines.
    pub fn columns(&self) -> Value {
        let f = &self.files;
        json!({
            "kinds": self.kinds.all(),
            "vers": self.vers.all(),
            "cmdrs": self.cmdrs.all(),
            "n": f.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
            "sz": f.iter().map(|x| x.size).collect::<Vec<_>>(),
            "t0": f.iter().map(|x| x.t0).collect::<Vec<_>>(),
            "t1": f.iter().map(|x| x.t1).collect::<Vec<_>>(),
            "ln": f.iter().map(|x| x.lines).collect::<Vec<_>>(),
            "v": f.iter().map(|x| x.ver).collect::<Vec<_>>(),
            "cm": f.iter().map(|x| x.cmdr).collect::<Vec<_>>(),
            "od": f.iter().map(|x| x.ody).collect::<Vec<_>>(),
            "k": f.iter().map(|x| x.kinds.iter().flat_map(|(k, n)| [*k as u64, *n as u64]).collect::<Vec<u64>>()).collect::<Vec<_>>(),
        })
    }
}
