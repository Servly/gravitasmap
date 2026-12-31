//! The Screen's own folder, and the ONLY place where G2G writes or deletes anything of the game's shape.
//! The game's own files are never touched (the owner's rule, a legal one). So before a folder is used:
//!  - its last part must be `second-screen`,
//!  - it must not be, hold or lie in the game's real folder, also not through a link (the real path is compared), nor any "Frontier Developments" folder,
//!  - it is new or empty, and then gets our note file, or it already has our note file. A folder with files and without that note is refused,
//!  - it must not hold a file only the game writes (Market.json, key bindings...).
//!  - none of our names in it may be a link, or a second name of a file that lies somewhere else (a hard link).
//! Every name that is written or deleted comes from a short list or passes `journal_name`.
//! While it is in use the folder and its note file are held open, so Windows lets nobody rename, delete or replace the folder (or one above it), and it is never
//! empty, so it cannot be turned into a link either. What was checked at the start stays true to the end. Each file is checked once more on its open handle.
use super::Why;
use std::fs;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const NAME: &str = "second-screen";
pub const NOTE: &str = "GRAVITAS second screen.txt";
const NOTE_TEXT: &str = "GRAVITAS made this folder. It holds GRAVITAS's own copy of the current Journal of your gaming PC (Second Screen).\r\nThe game's own files are somewhere else and are not touched. To delete this copy, press Remove Device on the Second Screen page of GRAVITAS.\r\n";
pub const STATUS: &str = "Status.json";
pub const ROUTE: &str = "NavRoute.json";
const FIXED: [&str; 4] = [STATUS, ROUTE, "Status.json.tmp", "NavRoute.json.tmp"];
const GAME_ONLY: [&str; 8] = ["market.json", "cargo.json", "backpack.json", "shiplocker.json", "outfitting.json", "shipyard.json", "modulesinfo.json", "fcmaterials.json"];

/// A Journal name as the game makes them: Journal.2026-11-25T123456.01.log or Journal.261125123456.01.log. Nothing else comes in from the network.
pub fn journal_name(n: &str) -> bool {
    let Some(mid) = n.strip_prefix("Journal.").and_then(|r| r.strip_suffix(".log")) else { return false };
    let Some((stamp, part)) = mid.split_once('.') else { return false };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let old = stamp.len() == 12 && digits(stamp);
    let new = stamp.len() == 17 && stamp.bytes().enumerate().all(|(i, b)| match i { 4 | 7 => b == b'-', 10 => b == b'T', _ => b.is_ascii_digit() });
    (old || new) && part.len() <= 4 && digits(part)
}

/// The first copy lies under this name until it is whole. It does not end in .log, so no reader takes it for a Journal.
pub fn part_name(journal: &str) -> String { format!("{journal}.part") }

const SHARE_READ_WRITE: u32 = 3;
const ONLY_LOOK: u32 = 0x80; // FILE_READ_ATTRIBUTES: never in anybody's way
const NO_FOLLOW: u32 = 0x0220_0000; // FILE_FLAG_BACKUP_SEMANTICS (a folder may be opened) and FILE_FLAG_OPEN_REPARSE_POINT (a link itself, not what is behind it)
const LINK: u32 = 0x400; // FILE_ATTRIBUTE_REPARSE_POINT

/// BY_HANDLE_FILE_INFORMATION. Rust's own library uses the same call but keeps the number of names to itself.
#[repr(C)]
#[derive(Default)]
struct Info { attributes: u32, times: [u32; 6], volume: u32, size: [u32; 2], names: u32, index: [u32; 2] }
#[link(name = "kernel32")]
extern "system" { fn GetFileInformationByHandle(file: *mut std::ffi::c_void, out: *mut Info) -> i32; }

/// Is this open file a plain file with one name only? Then it is the one that lies in our folder and nothing else can change with it.
pub fn only_ours(f: &fs::File) -> bool {
    let mut i = Info::default();
    unsafe { GetFileInformationByHandle(f.as_raw_handle().cast(), &mut i) != 0 && i.names == 1 && i.attributes & (LINK | 0x10) == 0 }
}

#[derive(Clone, Debug)]
pub struct Own {
    dir: PathBuf,
    /// the folder and its note, open without the right for others to delete or rename them
    _hold: Arc<(fs::File, fs::File)>,
}

fn hold(p: &Path) -> Result<fs::File, Why> { fs::OpenOptions::new().read(true).share_mode(SHARE_READ_WRITE).custom_flags(NO_FOLLOW).open(p).map_err(|_| Why::Folder) }

impl Own {
    /// `game`: the game's real folder(s) on this PC, there or not.
    pub fn open(dir: &Path, game: &[PathBuf]) -> Result<Own, Why> {
        Own::check_path(dir, game)?;
        // once more with the real path, a link may lead anywhere: first where it WOULD be made, before anything is made, then what was opened
        let there = dir.ancestors().find(|a| fs::symlink_metadata(a).is_ok()).ok_or(Why::Folder)?;
        let rest = dir.strip_prefix(there).map_err(|_| Why::Folder)?;
        let would = fs::canonicalize(there).map_err(|_| Why::Folder)?;
        Own::check_path(&if rest.as_os_str().is_empty() { would } else { would.join(rest) }, game)?;
        fs::create_dir_all(dir).map_err(|_| Why::Folder)?;
        if fs::symlink_metadata(dir).map_or(true, |m| m.file_attributes() & LINK != 0) { return Err(Why::Folder); }
        let real = fs::canonicalize(dir).map_err(|_| Why::Folder)?;
        // from here on it is held: checked after that, so nothing can come in between
        let me = hold(&real)?;
        if me.metadata().map_or(true, |m| m.file_attributes() & LINK != 0 || !m.is_dir()) || fs::canonicalize(&real).ok().as_ref() != Some(&real) { return Err(Why::Folder); }
        Own::check_path(&real, game)?;
        let mut empty = true;
        let mut note = false;
        for e in fs::read_dir(&real).map_err(|_| Why::Folder)? {
            let e = e.map_err(|_| Why::Folder)?;
            let n = e.file_name().to_string_lossy().to_lowercase();
            if GAME_ONLY.contains(&n.as_str()) || n.ends_with(".binds") || n.starts_with("netlog.") { return Err(Why::Folder); }
            note |= n == NOTE.to_lowercase();
            if (n == NOTE.to_lowercase() || ours(&e.file_name().to_string_lossy())) && !plain(&e.path())? { return Err(Why::Folder); }
            empty = false;
        }
        if !note {
            if !empty { return Err(Why::Folder); }
            use std::io::Write;
            fs::OpenOptions::new().write(true).create_new(true).open(real.join(NOTE)).and_then(|mut f| f.write_all(NOTE_TEXT.as_bytes())).map_err(|_| Why::Disk)?;
        }
        let note = hold(&real.join(NOTE))?;
        if !only_ours(&note) { return Err(Why::Folder); }
        Ok(Own { dir: real, _hold: Arc::new((me, note)) })
    }

    fn check_path(dir: &Path, game: &[PathBuf]) -> Result<(), Why> {
        if !dir.is_absolute() || dir.file_name().map_or(true, |n| !n.eq_ignore_ascii_case(NAME)) { return Err(Why::Folder); }
        let me = parts(dir);
        if me.iter().any(|p| p == "frontier developments" || p == "..") { return Err(Why::Folder); }
        for g in game {
            for g in [Some(g.clone()), fs::canonicalize(g).ok()].into_iter().flatten() {
                let g = parts(&g);
                if !g.is_empty() && (me.starts_with(&g) || g.starts_with(&me)) { return Err(Why::Folder); }
            }
        }
        Ok(())
    }

    fn at(&self, name: &str) -> Result<PathBuf, Why> {
        if ours(name) { Ok(self.dir.join(name)) } else { Err(Why::Folder) }
    }
    /// Is there a file of ours with this name? Something else under our name (a link, a folder, a second name of another file) is an error.
    pub fn has(&self, name: &str) -> Result<bool, Why> { plain(&self.at(name)?) }
    fn open_ours(&self, name: &str, how: &mut fs::OpenOptions) -> Result<fs::File, Why> {
        if !self.has(name)? { return Err(Why::Folder); }
        let f = how.custom_flags(NO_FOLLOW).open(self.at(name)?).map_err(|_| Why::Disk)?;
        if only_ours(&f) { Ok(f) } else { Err(Why::Folder) }
    }
    /// Is there room to write? Asked before a connection is made: a full disk is said then, not after "connected".
    pub fn trial(&self) -> Result<(), Why> {
        use std::io::Write;
        self.create("Status.json.tmp")?.write_all(&[b' '; 64 * 1024]).map_err(|_| Why::Disk)?;
        self.remove("Status.json.tmp");
        Ok(())
    }

    pub fn path(&self) -> &Path { &self.dir }

    /// The length of one of our files. A link that lies there instead of a file is not followed, it counts as nothing.
    pub fn len(&self, name: &str) -> Option<u64> {
        let m = fs::symlink_metadata(self.at(name).ok()?).ok()?;
        m.file_type().is_file().then_some(m.len())
    }
    pub fn read(&self, name: &str) -> Result<fs::File, Why> { self.open_ours(name, fs::OpenOptions::new().read(true)) }
    /// A new, empty file. An older one of ours is gone first.
    pub fn create(&self, name: &str) -> Result<fs::File, Why> {
        let p = self.at(name)?;
        if self.has(name)? { fs::remove_file(&p).map_err(|_| Why::Disk)?; }
        fs::OpenOptions::new().append(true).create_new(true).open(&p).map_err(|_| Why::Disk)
    }
    pub fn append(&self, name: &str) -> Result<fs::File, Why> { self.open_ours(name, fs::OpenOptions::new().append(true)) }
    pub fn rename(&self, from: &str, to: &str) -> Result<(), Why> {
        if !self.has(from)? { return Err(Why::Folder); }
        self.has(to)?;
        fs::rename(self.at(from)?, self.at(to)?).map_err(|_| Why::Disk)
    }
    pub fn remove(&self, name: &str) -> bool {
        self.has(name).unwrap_or(false) && self.at(name).map(|p| fs::remove_file(p).is_ok()).unwrap_or(false)
    }
    /// Our Journal copies and the parts of them.
    pub fn journals(&self) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(&self.dir).map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| journal_name(n.strip_suffix(".part").unwrap_or(n))).collect()).unwrap_or_default();
        v.sort();
        v
    }
    /// "Forget": GRAVITAS's own copy goes, name by name, never a game file. A folder that has something else in it stays.
    pub fn forget(self) -> bool {
        let mut ok = true;
        for n in self.journals() { ok &= self.remove(&n); }
        for n in FIXED { if self.len(n).is_some() { ok &= self.remove(n); } }
        // (the note goes last, and only while it is ours: after `drop` nothing is held any more. A folder that is not empty stays, that is Windows's own rule)
        let dir = self.dir.clone();
        drop(self);
        if ok && plain(&dir.join(NOTE)) == Ok(true) { let _ = fs::remove_file(dir.join(NOTE)); let _ = fs::remove_dir(&dir); }
        ok
    }
}

/// Is this one of the names we write?
fn ours(name: &str) -> bool { FIXED.contains(&name) || journal_name(name.strip_suffix(".part").unwrap_or(name)) }

/// Ok(false): nothing there. Ok(true): a plain file with this one name. Anything else is not ours.
fn plain(p: &Path) -> Result<bool, Why> {
    match fs::OpenOptions::new().access_mode(ONLY_LOOK).custom_flags(NO_FOLLOW).open(p) {
        Ok(f) => if only_ours(&f) { Ok(true) } else { Err(Why::Folder) },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Why::Disk),
    }
}

/// The parts of a path in small letters, without Windows's long-path mark, so that two spellings of one folder are equal.
fn parts(p: &Path) -> Vec<String> {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix(r"\\?\unc\").map(|r| format!(r"\\{r}")).unwrap_or_else(|| s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
    s.split('\\').filter(|x| !x.is_empty() && *x != ".").map(|x| x.trim_end_matches([' ', '.']).to_string()).map(|x| if x.is_empty() { "..".into() } else { x }).collect()
}
