//! Journal library, part 2: the DIRECTORY. One small record per Journal file ("volume"), always in memory, built by reading each file once.
//! A record keeps: name, size and modified time (to know when a file changed), the first and last time, the game version, the commander, the number
//! of lines, how many lines of each event kind, how many Thargoids of each kind were killed (their names stand in no line), and the exact sets of systems and stations the file visited. Nothing else of the file is kept:
//! the lines stay in the game's files and are read again, only when a question or the reading room needs them.
//! The directory is only a card index. It is never written to disk (phase 1) and never sent anywhere. The files are only read.
use super::ask::kill_name;
use super::lines::{read_lines, kind_of, str_after, time_of};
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
    /// where the LAST line the record counted begins, and its event kind (None: it had none). A file that only grew is read again from there
    /// (`Lib::extend`): the last line may have been half written when it was counted, so it is taken out of the counts and read again with the new ones.
    pub last_off: u64,
    pub last_kind: Option<u16>,
    /// the Thargoids killed in it, by the name that stands in no line (ask.rs `kill_name`), and that of the last line
    pub kills: Vec<(&'static str, u32)>,
    pub last_kill: Option<&'static str>,
    /// where the lines begin that are too long to be read (lines.rs MAX_LINE): they are in no list, the window says so
    pub long: Vec<u64>,
    /// the file ends in the middle of a line
    pub half: bool,
}

impl FileRec {
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<FileRec>() + self.name.capacity() + self.key.capacity() + self.kinds.len() * 8 + self.kills.capacity() * 24 + (self.systems.len() + self.stations.len()) * 4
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
    /// the position in the whole file where the reading ended (the size the file had)
    pub bytes: u64,
    /// where the last counted line begins and its event kind (empty: none). With a read that starts after the first byte these are positions in the whole file.
    pub last_off: u64,
    pub last_kind: Vec<u8>,
    pub kills: Vec<(&'static str, u32)>,
    pub last_kill: Option<&'static str>,
    /// lines too long to be read (where they begin), and whether the file ends in the middle of a line
    pub long: Vec<u64>,
    pub half: bool,
}

fn count_kill(v: &mut Vec<(&'static str, u32)>, name: &'static str, n: u32) { match v.iter_mut().find(|x| x.0 == name) { Some(x) => x.1 += n, None => v.push((name, n)) } }

/// Reads one file once. Only the event name and the time of every line are looked at; the few lines that carry the game version, the commander,
/// a system or a station are looked at a little more. No line is parsed whole.
pub fn scan_file(path: &Path) -> io::Result<Scanned> { scan_from(path, 0) }

/// The same from byte `start`, which must be the first byte of a line (a file that only grew is read from the start of the last line the record counted).
/// What comes back is what the lines from `start` on hold: `Lib::extend` adds it to the record.
pub fn scan_from(path: &Path, start: u64) -> io::Result<Scanned> {
    let mut s = Scanned::default();
    let (mut long, mut half) = (Vec::new(), false);
    let read = read_lines(path, start, |off, line| {
        s.lines += 1;
        s.last_off = off;
        s.last_kind.clear();
        s.last_kill = None;
        match time_of(line) {
            Some(t) => { if s.t0 == 0 { s.t0 = t; } s.t1 = t; }
            None => s.no_time += 1,
        }
        let Some(kind) = kind_of(line) else { return true };
        s.last_kind.extend_from_slice(kind);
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
            b"FactionKillBond" => { s.last_kill = kill_name(line); if let Some(k) = s.last_kill { count_kill(&mut s.kills, k, 1); } }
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
    }, |off, too_long| if too_long { long.push(off); } else { half = true; })?;
    (s.long, s.half) = (long, half);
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
            last_off: s.last_off, last_kind: if s.last_kind.is_empty() { None } else { u16::try_from(self.kinds.id(&String::from_utf8_lossy(&s.last_kind))).ok() },
            kills: s.kills, last_kill: s.last_kill, long: s.long, half: s.half,
        };
        match self.find(&key) {
            Ok(i) => self.files[i] = rec,
            Err(i) => self.files.insert(i, rec),
        }
    }

    /// Where a file that only grew can be read from: the size the record was made at and where its last counted line begins. None for a file the record
    /// holds no line of (it is read whole).
    pub fn resume_of(&self, name: &str) -> Option<(u64, u64)> {
        let f = &self.files[self.index_of(name)?];
        if f.lines == 0 { None } else { Some((f.size, f.last_off)) }
    }

    /// Brings the record of a file that only grew up to date from what `scan_from` read at `was_last` (the record's `last_off`): the last line the record
    /// counted is taken out and counted again with the new ones (it may have been half written then), the other numbers are added or joined exactly as one
    /// read of the whole file would have made them (t0, the game version, the commander and the Odyssey flag stay as they were when they were found).
    /// False, with the record untouched, when it is not the record the read was made for (it was replaced in between) or the read does not fit it: the
    /// caller reads the whole file.
    pub fn extend(&mut self, name: &str, size: u64, mtime: u64, s: Scanned, was_size: u64, was_last: u64) -> bool {
        let Some(i) = self.index_of(name) else { return false };
        {
            let r = &self.files[i];
            if r.size != was_size || r.last_off != was_last || r.lines == 0 || s.lines == 0 || s.last_off < was_last { return false; }
            if let Some(k) = r.last_kind { if r.count_of(k) == 0 { return false; } }
        }
        let mut delta: Vec<(u16, u32)> = s.kinds.iter().filter_map(|(k, n)| u16::try_from(self.kinds.id(&String::from_utf8_lossy(k))).ok().map(|id| (id, *n))).collect();
        delta.sort_unstable();
        let systems: Vec<u32> = s.systems.iter().map(|x| self.systems.id(x)).collect();
        let stations: Vec<u32> = s.stations.iter().map(|x| self.stations.id(x)).collect();
        let (ver, cmdr) = (self.vers.id(&s.ver), self.cmdrs.id(&s.cmdr));
        let last_kind = if s.last_kind.is_empty() { None } else { u16::try_from(self.kinds.id(&String::from_utf8_lossy(&s.last_kind))).ok() };
        let r = &mut self.files[i];
        r.lines -= 1;
        let mut kinds: std::collections::BTreeMap<u16, u32> = r.kinds.iter().copied().collect();
        if let Some(k) = r.last_kind { if let Some(n) = kinds.get_mut(&k) { *n -= 1; if *n == 0 { kinds.remove(&k); } } }
        for (k, n) in delta { *kinds.entry(k).or_insert(0) += n; }
        r.kinds = kinds.into_iter().collect::<Vec<_>>().into_boxed_slice();
        let join = |old: &[u32], new: Vec<u32>| -> Box<[u32]> { let mut v = old.to_vec(); v.extend(new); v.sort_unstable(); v.dedup(); v.into_boxed_slice() };
        r.systems = join(&r.systems, systems);
        r.stations = join(&r.stations, stations);
        r.lines += s.lines;
        if r.t0 == 0 { r.t0 = s.t0; }
        if s.t1 != 0 { r.t1 = s.t1; }
        if r.ver == 0 { r.ver = ver; }
        if r.cmdr == 0 { r.cmdr = cmdr; }
        if r.ody == 0 { r.ody = s.ody; }
        r.size = size;
        r.mtime = mtime;
        r.last_off = s.last_off;
        r.last_kind = last_kind;
        if let Some(k) = r.last_kill { r.kills.iter_mut().filter(|x| x.0 == k).for_each(|x| x.1 -= 1); r.kills.retain(|x| x.1 > 0); }
        for (k, n) in s.kills { count_kill(&mut r.kills, k, n); }
        r.last_kill = s.last_kill;
        r.long.retain(|o| *o < was_last);   // (the ones after it were read again)
        r.long.extend(s.long);
        r.half = s.half;
        true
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
