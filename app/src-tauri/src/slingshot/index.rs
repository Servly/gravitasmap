//! Slingshot's star list: every neutron star of Spansh's public dump (systems_neutron.json.gz), packed for the route search.
//! Built once, then read cell by cell, so a route only touches the part of the galaxy it crosses.
//!
//! File: header, the cell table (sorted), the sector names, the names that are not of the game's usual shape, then the stars
//! (28 bytes each: x, y, z in 1/32 ly, id64, name), grouped by cell.
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::rc::Rc;

const MAGIC: &[u8; 8] = b"GVSLING1";
/// the game's positions are multiples of 1/32 ly: whole numbers keep them exactly
pub const UNITS: f64 = 32.0;
/// a cell is this many light years on a side
pub const CELL_LY: f64 = 256.0;
const CELL: i32 = (CELL_LY as i32) * 32;
const REC: usize = 28;
const BLOB: u64 = 1 << 63;

#[derive(Clone, Copy, Debug)]
pub struct Star {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub id64: u64,
    pub name: u64,
}

impl Star {
    pub fn pos(&self) -> [f64; 3] {
        [self.x as f64 / UNITS, self.y as f64 / UNITS, self.z as f64 / UNITS]
    }
}

pub fn cell_of(ly: f64) -> i32 {
    ((ly * UNITS).floor() as i32).div_euclid(CELL)
}

fn key(cx: i32, cy: i32, cz: i32) -> u64 {
    const O: i32 = 1 << 20;
    (((cx + O) as u64) << 42) | (((cy + O) as u64) << 21) | ((cz + O) as u64)
}

/// "Sector Name AA-A d12-56" -> (sector, packed rest). None when the name is not of that shape (then it is kept as text).
fn split(name: &str) -> Option<(&str, u64)> {
    let (head, last) = name.rsplit_once(' ')?;
    let (sector, letters) = head.rsplit_once(' ')?;
    let l = letters.as_bytes();
    if l.len() != 4 || !l[0].is_ascii_uppercase() || !l[1].is_ascii_uppercase() || l[2] != b'-' || !l[3].is_ascii_uppercase() {
        return None;
    }
    let mass = *last.as_bytes().first()?;
    if !(b'a'..=b'h').contains(&mass) {
        return None;
    }
    let rest = &last[1..];
    let (has_n1, n1, n2) = match rest.split_once('-') {
        Some((a, b)) => (1u64, a.parse::<u64>().ok()?, b.parse::<u64>().ok()?),
        None => (0u64, 0, rest.parse::<u64>().ok()?),
    };
    if n1 > 255 || n2 > 65535 {
        return None;
    }
    let c = |b: u8| (b - b'A') as u64;
    Some((sector, (c(l[0]) << 38) | (c(l[1]) << 33) | (c(l[3]) << 28) | (((mass - b'a') as u64) << 25) | (has_n1 << 24) | (n1 << 16) | n2))
}

fn join(sector: &str, code: u64) -> String {
    let ch = |v: u64| (b'A' + (v & 31) as u8) as char;
    let mass = (b'a' + ((code >> 25) & 7) as u8) as char;
    let n = if (code >> 24) & 1 == 1 { format!("{}-{}", (code >> 16) & 255, code & 65535) } else { format!("{}", code & 65535) };
    format!("{sector} {}{}-{} {mass}{n}", ch(code >> 38), ch(code >> 33), ch(code >> 28))
}

#[derive(Deserialize)]
struct Line {
    id64: u64,
    name: String,
    #[serde(rename = "mainStar")]
    main_star: Option<String>,
    coords: Coords,
}
#[derive(Deserialize)]
struct Coords {
    x: f64,
    y: f64,
    z: f64,
}

struct Counting<R> {
    inner: R,
    n: std::sync::Arc<std::sync::atomic::AtomicU64>,
}
impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let k = self.inner.read(buf)?;
        self.n.fetch_add(k as u64, std::sync::atomic::Ordering::Relaxed);
        Ok(k)
    }
}

const DOTS: usize = 40_000;

/// The galaxy's dots beside a list.
pub fn dots_path(list: &Path) -> std::path::PathBuf {
    list.with_extension("dots")
}

/// How many stars a list holds, from its first bytes alone (None: no list, or not one of ours).
pub fn stars_in(path: &Path) -> Option<u64> {
    let mut head = [0u8; 16];
    File::open(path).ok()?.read_exact(&mut head).ok()?;
    (&head[..8] == MAGIC).then(|| u64::from_le_bytes(head[8..16].try_into().unwrap()))
}

pub struct Built {
    pub stars: u64,
    pub as_text: u64,
    pub bytes: u64,
}

/// Reads the dump and writes the index (to `out`, through a .tmp beside it). `progress` gets the compressed bytes read so far; false stops.
pub fn build(dump: &Path, out: &Path, progress: impl FnMut(u64) -> bool) -> Result<Built, String> {
    build_at_least(dump, out, 1_000_000, progress)
}

/// `build`, refusing a dump with fewer than `least` neutron stars (the tests build small ones).
pub fn build_at_least(dump: &Path, out: &Path, least: usize, mut progress: impl FnMut(u64) -> bool) -> Result<Built, String> {
    let file = File::open(dump).map_err(|e| e.to_string())?;
    let read = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let gz = flate2::read::MultiGzDecoder::new(Counting { inner: file, n: read.clone() });
    let mut lines = BufReader::with_capacity(1 << 20, gz);
    let mut stars: Vec<Star> = Vec::with_capacity(6_000_000);
    let mut sectors: Vec<String> = Vec::new();
    let mut sector_of: HashMap<String, u64> = HashMap::new();
    let mut blob: Vec<u8> = Vec::new();
    let mut as_text = 0u64;
    let mut line = Vec::with_capacity(512);
    let mut n = 0u64;
    loop {
        line.clear();
        if lines.read_until(b'\n', &mut line).map_err(|e| e.to_string())? == 0 {
            break;
        }
        let mut s: &[u8] = &line;
        while let Some((&c, rest)) = s.split_last() {
            if matches!(c, b'\n' | b'\r' | b',' | b' ' | b'\t') { s = rest; } else { break; }
        }
        while let Some((&c, rest)) = s.split_first() {
            if matches!(c, b' ' | b'\t') { s = rest; } else { break; }
        }
        if s.first() != Some(&b'{') {
            continue;
        }
        let Ok(o) = serde_json::from_slice::<Line>(s) else { continue };
        n += 1;
        if n % 100_000 == 0 && !progress(read.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err("stopped".into());
        }
        if o.main_star.as_deref() != Some("Neutron Star") {
            continue; // (black holes and others in the dump do not supercharge; a neutron star that is not the arrival star is far from the drop)
        }
        let code = split(&o.name).and_then(|(sector, rest)| {
            let id = match sector_of.get(sector) {
                Some(&i) => i,
                None => {
                    let i = sectors.len() as u64;
                    if i >= (1 << 20) { return None; }
                    sectors.push(sector.to_string());
                    sector_of.insert(sector.to_string(), i);
                    i
                }
            };
            let code = (id << 43) | rest;
            (join(sector, code) == o.name).then_some(code)
        });
        let name = code.unwrap_or_else(|| {
            as_text += 1;
            let at = blob.len() as u64;
            let b = o.name.as_bytes();
            blob.extend_from_slice(&(b.len().min(255) as u8).to_le_bytes());
            blob.extend_from_slice(&b[..b.len().min(255)]);
            BLOB | at
        });
        let u = |v: f64| (v * UNITS).round() as i32;
        stars.push(Star { x: u(o.coords.x), y: u(o.coords.y), z: u(o.coords.z), id64: o.id64, name });
    }
    if stars.len() < least {
        return Err(format!("the dump holds only {} neutron stars: it looks cut", stars.len()));
    }
    let cell = |s: &Star| key(s.x.div_euclid(CELL), s.y.div_euclid(CELL), s.z.div_euclid(CELL));
    stars.sort_unstable_by_key(cell);
    let mut cells: Vec<(u64, u32, u32)> = Vec::new();
    for (i, s) in stars.iter().enumerate() {
        let k = cell(s);
        match cells.last_mut() {
            Some(c) if c.0 == k => c.2 += 1,
            _ => cells.push((k, i as u32, 1)),
        }
    }
    // the galaxy as dots (every so-many-th star, x and z in units of 4 ly): what the route view draws behind a route
    let every = (stars.len() / DOTS).max(1);
    let mut dots = Vec::with_capacity(DOTS * 4 + 4);
    for s in stars.iter().step_by(every) {
        for v in [s.x, s.z] {
            dots.extend_from_slice(&((v as f64 / UNITS / 4.0).round() as i16).to_le_bytes());
        }
    }
    std::fs::write(dots_path(out), &dots).map_err(|e| e.to_string())?;
    let tmp = out.with_extension("tmp");
    let mut w = BufWriter::with_capacity(1 << 20, File::create(&tmp).map_err(|e| e.to_string())?);
    let mut put = |b: &[u8]| w.write_all(b).map_err(|e| e.to_string());
    let mut sec = Vec::new();
    for s in &sectors {
        sec.push(s.len().min(255) as u8);
        sec.extend_from_slice(&s.as_bytes()[..s.len().min(255)]);
    }
    put(MAGIC)?;
    for v in [stars.len() as u64, cells.len() as u64, sectors.len() as u64, sec.len() as u64, blob.len() as u64] {
        put(&v.to_le_bytes())?;
    }
    for c in &cells {
        put(&c.0.to_le_bytes())?;
        put(&c.1.to_le_bytes())?;
        put(&c.2.to_le_bytes())?;
    }
    put(&sec)?;
    put(&blob)?;
    for s in &stars {
        let mut r = [0u8; REC];
        r[0..4].copy_from_slice(&s.x.to_le_bytes());
        r[4..8].copy_from_slice(&s.y.to_le_bytes());
        r[8..12].copy_from_slice(&s.z.to_le_bytes());
        r[12..20].copy_from_slice(&s.id64.to_le_bytes());
        r[20..28].copy_from_slice(&s.name.to_le_bytes());
        put(&r)?;
    }
    w.flush().map_err(|e| e.to_string())?;
    drop(w);
    let bytes = std::fs::metadata(&tmp).map_err(|e| e.to_string())?.len();
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())?;
    Ok(Built { stars: stars.len() as u64, as_text, bytes })
}

pub struct Index {
    file: File,
    pub stars: u64,
    cells: Vec<(u64, u32, u32)>,
    sectors: Vec<String>,
    blob: Vec<u8>,
    records_at: u64,
    cache: HashMap<u64, Rc<Vec<Star>>>,
    /// stars read from disk since the cache was last dropped
    pub loaded: u64,
}

impl Index {
    pub fn open(path: &Path) -> Result<Index, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        let mut head = [0u8; 48];
        file.read_exact(&mut head).map_err(|_| "the star list is damaged".to_string())?;
        if &head[..8] != MAGIC {
            return Err("the star list is damaged".into());
        }
        let at = |i: usize| u64::from_le_bytes(head[8 + i * 8..16 + i * 8].try_into().unwrap());
        let (stars, n_cells, n_sectors, sec_len, blob_len) = (at(0), at(1), at(2), at(3), at(4));
        // (every size is checked against the file before anything is allocated: a damaged header must not ask for the memory it names)
        let need = n_cells.checked_mul(16).and_then(|a| a.checked_add(sec_len)).and_then(|a| a.checked_add(blob_len)).and_then(|a| a.checked_add(stars.checked_mul(REC as u64)?)).and_then(|a| a.checked_add(48));
        if need != Some(len) {
            return Err("the star list is damaged".into());
        }
        let mut buf = vec![0u8; (n_cells * 16) as usize];
        file.read_exact(&mut buf).map_err(|e| e.to_string())?;
        let cells = buf.chunks_exact(16).map(|c| (u64::from_le_bytes(c[0..8].try_into().unwrap()), u32::from_le_bytes(c[8..12].try_into().unwrap()), u32::from_le_bytes(c[12..16].try_into().unwrap()))).collect();
        let mut sec = vec![0u8; sec_len as usize];
        file.read_exact(&mut sec).map_err(|e| e.to_string())?;
        let mut sectors = Vec::with_capacity(n_sectors as usize);
        let mut i = 0usize;
        while i < sec.len() {
            let l = sec[i] as usize;
            sectors.push(String::from_utf8_lossy(sec.get(i + 1..i + 1 + l).ok_or("the star list is damaged")?).into_owned());
            i += 1 + l;
        }
        let mut blob = vec![0u8; blob_len as usize];
        file.read_exact(&mut blob).map_err(|e| e.to_string())?;
        let records_at = 48 + n_cells * 16 + sec_len + blob_len;
        Ok(Index { file, stars, cells, sectors, blob, records_at, cache: HashMap::new(), loaded: 0 })
    }

    pub fn drop_cache(&mut self) {
        self.cache.clear();
        self.loaded = 0;
    }

    /// The stars of one cell (empty when there are none).
    pub fn cell(&mut self, cx: i32, cy: i32, cz: i32) -> Result<Rc<Vec<Star>>, String> {
        let k = key(cx, cy, cz);
        if let Some(v) = self.cache.get(&k) {
            return Ok(v.clone());
        }
        let mut out = Vec::new();
        if let Ok(i) = self.cells.binary_search_by_key(&k, |c| c.0) {
            let (_, start, count) = self.cells[i];
            if start as u64 + count as u64 > self.stars {
                return Err("the star list is damaged".into());
            }
            let mut buf = vec![0u8; count as usize * REC];
            self.file.seek(SeekFrom::Start(self.records_at + start as u64 * REC as u64)).map_err(|e| e.to_string())?;
            self.file.read_exact(&mut buf).map_err(|e| e.to_string())?;
            out.reserve_exact(count as usize);
            for r in buf.chunks_exact(REC) {
                let i32at = |a: usize| i32::from_le_bytes(r[a..a + 4].try_into().unwrap());
                let u64at = |a: usize| u64::from_le_bytes(r[a..a + 8].try_into().unwrap());
                out.push(Star { x: i32at(0), y: i32at(4), z: i32at(8), id64: u64at(12), name: u64at(20) });
            }
        }
        self.loaded += out.len() as u64;
        let v = Rc::new(out);
        self.cache.insert(k, v.clone());
        Ok(v)
    }

    /// Is this system (its position and id) in the list, that is: does it have a neutron star to supercharge at?
    pub fn has(&mut self, pos: [f64; 3], id64: u64) -> Result<bool, String> {
        Ok(self.cell(cell_of(pos[0]), cell_of(pos[1]), cell_of(pos[2]))?.iter().any(|s| s.id64 == id64))
    }

    pub fn name(&self, code: u64) -> String {
        if code & BLOB != 0 {
            let at = (code & !BLOB) as usize;
            let l = self.blob.get(at).copied().unwrap_or(0) as usize;
            return String::from_utf8_lossy(self.blob.get(at + 1..at + 1 + l).unwrap_or_default()).into_owned();
        }
        let s = (code >> 43) as usize;
        join(self.sectors.get(s).map(String::as_str).unwrap_or("?"), code)
    }
}
