//! BGS Watch, the saved snapshots: the folder `bgs/` of the app's data folder, one file `snap-<id>.json` per snapshot and an `index.json` of small
//! summaries. NUMBERS ONLY: system names, influence, time, the screenshot file names. The pictures are never copied or kept.
//! Writes are atomic (store.rs), each file gets the backup copy like the settings, a file that cannot be read is kept as .bad-<time> (store::load_json).
//! This module writes and deletes ONLY inside its own folder, never in a game folder.
use super::model::{Snapshot, StoredRow};
use super::snap::norm;
use super::timeutil::parse_iso;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Store {
    pub dir: PathBuf,
}

/// May this folder be written to? Only the app's own `bgs` folder (tests: a folder under the system temp folder), never the game's folders.
pub fn safe_dir(d: &Path) -> bool {
    let named = d.file_name().map_or(false, |n| n == "bgs") || (cfg!(test) && d.starts_with(std::env::temp_dir()));
    if !named { return false; }
    if let Some(g) = crate::journal::saved_games() { if d == g || d.starts_with(&g) || g.starts_with(d) { return false; } }
    let l = d.to_string_lossy().to_lowercase();
    if l.contains("frontier developments") { return false; }
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.filter_map(|e| e.ok()) {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n.starts_with("journal.") || n.starts_with("status") || n.ends_with(".binds") || n == "navroute.json" || n == "market.json" || n == "cargo.json" || n.starts_with("screenshot") { return false; }
        }
    }
    true
}

/// the order of snapshots: by the snapshot time (= the time the screenshots were taken, unless the player edited it), then by the time the screenshots were taken, then the id.
/// (Two snapshots with the same snapshot time used to be ordered by their id = by the order they were saved: a later check could land before an earlier one.)
pub fn order(a: &Snapshot, b: &Snapshot) -> std::cmp::Ordering {
    a.data_utc.cmp(&b.data_utc).then(a.taken_utc.cmp(&b.taken_utc)).then(a.id.cmp(&b.id))
}

fn id_ok(id: &str) -> bool { !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') }

impl Store {
    /// the real store: <app data>/bgs
    pub fn open() -> Option<Store> { Store::at(crate::store::dir()?.join("bgs")) }
    pub fn at(dir: PathBuf) -> Option<Store> {
        if !safe_dir(&dir) { return None; }
        let s = Store { dir };
        s.migrate();
        Some(s)
    }

    /// ONCE (a marker file): snapshots made by old versions have data_utc = taken - the game's LAST UPDATED minutes. That time is wrong, so it goes back to the time
    /// the screenshots were taken (a time the player edited by hand is kept). Only this module's own files in the bgs folder are written.
    fn migrate(&self) {
        let mark = self.dir.join("times-from-screenshots.done");
        if mark.exists() || !self.dir.exists() { return; }
        let (mut changed, mut failed) = (0, false);
        for id in self.ids() {
            let Some(mut s) = self.get(&id) else { failed = true; continue };   // not readable now: no marker, the next start tries again
            let Some(m) = s.legacy_minutes.take() else { continue };
            if let (Some(t), Some(d)) = (parse_iso(&s.taken_utc), parse_iso(&s.data_utc)) {
                if d == t - m as i64 * 60 { s.data_utc = s.taken_utc.clone(); }
            }
            if serde_json::to_value(&s).ok().map_or(false, |v| self.write(&self.snap_path(&id), &v)) { changed += 1; } else { failed = true; }
        }
        if changed > 0 { let all = self.all(); self.write_index(&all); }
        if !failed { let _ = crate::store::write_atomic(&mark, "1"); }
    }

    fn index_path(&self) -> PathBuf { self.dir.join("index.json") }
    fn snap_path(&self, id: &str) -> PathBuf { self.dir.join(format!("snap-{id}.json")) }

    fn write(&self, p: &Path, v: &Value) -> bool {
        let _ = std::fs::create_dir_all(&self.dir);
        let Ok(t) = serde_json::to_string(v) else { return false };
        // another program can hold a new file for a moment, then the rename fails: a few more tries, 0.4 s at most
        let ok = [0, 30, 120, 250].iter().any(|ms| { if *ms > 0 { std::thread::sleep(std::time::Duration::from_millis(*ms)); } crate::store::write_atomic(p, &t) });
        if ok { crate::store::mirror(p); }
        ok
    }

    /// a snapshot file by id
    pub fn get(&self, id: &str) -> Option<Snapshot> {
        if !id_ok(id) { return None; }
        let p = self.snap_path(id);
        crate::store::restore(&p);
        serde_json::from_value(crate::store::load_json(&p)?).ok()
    }

    fn summary(s: &Snapshot) -> Value {
        let known = s.rows.iter().filter(|r| r.inf_x10.is_some()).count();
        json!({"id": s.id, "taken_utc": s.taken_utc, "data_utc": s.data_utc, "rows": s.rows.len(), "with_value": known,
               "confirmed_rows": s.rows.iter().filter(|r| r.confirmed).count(), "complete": s.complete, "resolution": s.resolution, "imported": s.imported})
    }

    /// ids of every snapshot, oldest first (from the index, else the folder)
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = crate::store::load_json(&self.index_path()).and_then(|v| v["snapshots"].as_array().map(|a| a.iter().filter_map(|s| s["id"].as_str().map(String::from)).collect())).unwrap_or_default();
        if ids.is_empty() {
            crate::store::restore(&self.index_path());
            if let Ok(rd) = std::fs::read_dir(&self.dir) {
                for e in rd.filter_map(|e| e.ok()) {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if let Some(id) = n.strip_prefix("snap-").and_then(|x| x.strip_suffix(".json")) { if id_ok(id) { ids.push(id.to_string()); } }
                }
            }
        }
        ids.sort();
        ids.dedup();
        ids
    }

    /// every snapshot, oldest first (a file that cannot be read is skipped)
    pub fn all(&self) -> Vec<Snapshot> {
        let mut v: Vec<Snapshot> = self.ids().iter().filter_map(|id| self.get(id)).collect();
        v.sort_by(|a, b| order(a, b));
        v
    }

    pub fn summaries(&self) -> Vec<Value> { self.all().iter().map(Self::summary).collect() }

    fn write_index(&self, all: &[Snapshot]) {
        self.write(&self.index_path(), &json!({"v": 1, "snapshots": all.iter().map(Self::summary).collect::<Vec<_>>()}));
    }

    /// Saves a snapshot under a new id (never overwrites a stored one). Returns the id.
    pub fn save(&self, mut s: Snapshot) -> Result<String, String> {
        let base = s.id.clone();
        if !id_ok(&base) { return Err("the snapshot has no valid id".into()); }
        let mut id = base.clone();
        let mut k = 2;
        while self.snap_path(&id).exists() {
            id = format!("{base}-{k}");
            k += 1;
            if k > 99 { return Err("too many snapshots with the same time".into()); }
        }
        s.id = id.clone();
        if !self.write(&self.snap_path(&id), &serde_json::to_value(&s).map_err(|e| e.to_string())?) { return Err("the snapshot could not be saved".into()); }
        let mut all = self.all();
        if !all.iter().any(|x| x.id == id) { all.push(s); }
        all.sort_by(|a, b| order(a, b));
        self.write_index(&all);
        Ok(id)
    }

    /// Replaces a stored snapshot by an edited one. When its data time changed it moves to the id of the new time (never onto another snapshot).
    /// Returns the id it has now. Only this module's own files in the bgs folder are written or removed.
    pub fn replace(&self, old_id: &str, mut s: Snapshot) -> Result<String, String> {
        let Some(old) = self.get(old_id).filter(|_| id_ok(old_id)) else { return Err("snapshot not found".into()) };
        let t = super::timeutil::parse_iso(&s.data_utc).ok_or("the snapshot time is not valid")?;
        s.data_utc = super::timeutil::fmt_iso(t);
        // the id follows the time only when the time was changed: a cell-only edit keeps its id (a migrated snapshot's id no longer equals its time)
        let new_id = if super::timeutil::parse_iso(&old.data_utc) == Some(t) { old_id.to_string() } else { super::timeutil::fmt_id(t) };
        if new_id != old_id && (self.snap_path(&new_id).exists() || self.ids().iter().any(|i| *i == new_id)) { return Err("a snapshot already exists at that time".into()); }
        s.id = new_id.clone();
        if !self.write(&self.snap_path(&new_id), &serde_json::to_value(&s).map_err(|e| e.to_string())?) { return Err("the snapshot could not be saved".into()); }
        if new_id != old_id { self.remove_files(old_id); self.move_copies(old_id, &new_id); }
        // the index is rebuilt from what is stored now (the old index still names the old id and not the new one)
        let mut all: Vec<Snapshot> = self.all().into_iter().filter(|x| x.id != old_id && x.id != new_id).collect();
        all.push(s);
        all.sort_by(|a, b| order(a, b));
        self.write_index(&all);
        Ok(new_id)
    }

    /// Deletes one stored snapshot (its own file and its backup copy).
    pub fn delete(&self, id: &str) -> Result<(), String> {
        if !id_ok(id) || self.get(id).is_none() { return Err("snapshot not found".into()); }
        self.remove_files(id);
        self.remove_copies(id);
        let all: Vec<Snapshot> = self.all().into_iter().filter(|x| x.id != id).collect();
        self.write_index(&all);
        Ok(())
    }

    /// Writes changed VALUES of stored snapshots (id and time stay). The index is written once at the end: `replace` for each would read every snapshot each time.
    pub fn rewrite(&self, list: &[Snapshot]) -> Result<(), String> {
        for s in list {
            if self.get(&s.id).is_none() { return Err("snapshot not found".into()); }
            if !self.write(&self.snap_path(&s.id), &serde_json::to_value(s).map_err(|e| e.to_string())?) { return Err("the snapshot could not be saved".into()); }
        }
        let all = self.all();
        self.write_index(&all);
        Ok(())
    }

    fn copy_path(&self, id: &str, stamp: &str) -> Option<PathBuf> { (id_ok(id) && id_ok(stamp)).then(|| self.dir.join(format!("snap-{id}.json.twins-{stamp}"))) }

    /// A copy of a stored snapshot before two of its systems change values (twinfix.rs). It lies beside the snapshot, is never read as one, and goes with it (delete, forget).
    pub fn keep_copy(&self, id: &str, stamp: &str) -> bool {
        self.copy_path(id, stamp).map_or(false, |c| std::fs::copy(self.snap_path(id), c).is_ok())
    }

    pub fn copy_of(&self, id: &str, stamp: &str) -> Option<Snapshot> { serde_json::from_str(&std::fs::read_to_string(self.copy_path(id, stamp)?).ok()?).ok() }

    /// the copies follow a snapshot whose time was edited, so that Undo and Delete still find them
    fn move_copies(&self, old: &str, new: &str) {
        let start = format!("snap-{old}.json.twins-");
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.filter_map(|e| e.ok()) {
                if let Some(to) = e.file_name().to_string_lossy().strip_prefix(&start).and_then(|stamp| self.copy_path(new, stamp)) { let _ = std::fs::rename(e.path(), to); }
            }
        }
    }

    /// the times (stamps) of the repairs that still have copies, oldest first
    pub fn stamps(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.dir).into_iter().flatten().filter_map(|e| e.ok()).filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let (id, stamp) = n.strip_prefix("snap-")?.split_once(".json.twins-")?;
            (id_ok(id) && super::twinfix::time_of(stamp).is_some()).then(|| stamp.to_string())
        }).collect();
        v.sort();
        v.dedup();
        v
    }

    /// the ids of the snapshots that have a copy of this repair (the snapshot itself may be gone)
    pub fn copies(&self, stamp: &str) -> Vec<String> {
        let end = format!(".json.twins-{stamp}");
        std::fs::read_dir(&self.dir).into_iter().flatten().filter_map(|e| e.ok())
            .filter_map(|e| Some(e.file_name().to_string_lossy().strip_prefix("snap-")?.strip_suffix(end.as_str())?.to_string())).filter(|id| id_ok(id)).collect()
    }

    /// removes the copies of one repair (only files this module made)
    pub fn drop_stamp(&self, stamp: &str) {
        if !id_ok(stamp) { return; }
        let end = format!(".json.twins-{stamp}");
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().filter_map(|e| e.ok()) {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("snap-") && n.ends_with(&end) { let _ = std::fs::remove_file(e.path()); }
        }
    }

    /// Brings stored snapshots back to `old`, each on its own (one that cannot be written does not stop the others). True = all of them hold the old content now.
    pub fn put_back(&self, old: &[Snapshot]) -> bool {
        let same = |s: &Snapshot| self.get(&s.id).map_or(false, |x| serde_json::to_value(&x).ok() == serde_json::to_value(s).ok());
        for s in old { if !same(s) { if let Ok(v) = serde_json::to_value(s) { self.write(&self.snap_path(&s.id), &v); } } }
        old.iter().all(same)
    }

    fn remove_copies(&self, id: &str) {
        let start = format!("snap-{id}.json.twins-");
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.filter_map(|e| e.ok()) { if e.file_name().to_string_lossy().starts_with(&start) { let _ = std::fs::remove_file(e.path()); } }
        }
    }

    fn remove_files(&self, id: &str) {
        let p = self.snap_path(id);
        if std::fs::remove_file(&p).is_ok() { crate::store::unmirror(&p); }
    }

    /// the newest stored snapshot taken before `t` (UTC seconds), else None
    pub fn previous(&self, t: i64) -> Option<Snapshot> {
        self.all().into_iter().filter(|s| parse_iso(&s.taken_utc).map_or(false, |x| x < t)).max_by(|a, b| order(a, b))
    }

    /// forgets every snapshot and the index (only files this module made)
    pub fn forget(&self) -> usize {
        let mut n = 0;
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.filter_map(|e| e.ok()) {
                let name = e.file_name().to_string_lossy().into_owned();
                let ours = name == "index.json" || (name.starts_with("snap-") && (name.ends_with(".json") || name.contains(".json.")));
                if ours && std::fs::remove_file(e.path()).is_ok() {
                    crate::store::unmirror(&e.path());
                    n += 1;
                }
            }
        }
        n
    }

    /// CSV text (UTF-8 with a byte-order mark so Excel opens it right): one line per system per snapshot, oldest first
    pub fn csv(&self) -> String {
        let q = |s: &str| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let mut out = String::from("\u{feff}snapshot_utc,system,influence_percent,change_vs_previous,confirmed\n");
        let mut last: std::collections::HashMap<String, i32> = Default::default();
        for s in self.all() {
            for r in &s.rows {
                let key = norm(&r.system);
                let inf = r.inf_x10.map(|v| format!("{}.{}", v / 10, v % 10)).unwrap_or_default();
                let chg = match (r.inf_x10, last.get(&key)) { (Some(v), Some(p)) => { let d = v - p; format!("{}{}.{}", if d < 0 { "-" } else { "+" }, d.abs() / 10, d.abs() % 10) } _ => String::new() };
                out.push_str(&format!("{},{},{},{},{}\n", q(&s.data_utc), q(&r.system), inf, chg, if r.confirmed { "yes" } else { "no" }));
                if let Some(v) = r.inf_x10 { last.insert(key, v); }
            }
        }
        out
    }
}

/// checks rows the player sends before they are stored
pub fn check_rows(rows: &[StoredRow]) -> Result<(), String> {
    if rows.is_empty() || rows.len() > 5000 { return Err("a snapshot has 1 to 5000 systems".into()); }
    let mut seen = std::collections::HashSet::new();
    for r in rows {
        if !super::names::valid(r.system.trim()) { return Err(format!("\"{}\" is not a valid system name", r.system)); }
        if let Some(v) = r.inf_x10 { if !(0..=1000).contains(&v) { return Err(format!("the influence of {} is out of range", r.system)); } }
        if !seen.insert(norm(&r.system)) { return Err(format!("{} appears twice", r.system)); }
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod held {
    use super::*;
    #[test]
    fn a_file_held_for_a_moment_is_still_saved_and_one_held_for_good_is_not() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = std::env::temp_dir().join(format!("gv-bgs-held-{}", std::process::id()));
        let st = Store::at(d.join("bgs")).unwrap();
        let p = st.snap_path("x");
        std::fs::create_dir_all(&st.dir).unwrap(); std::fs::write(&p, "{}").unwrap();
        let hold = || std::fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
        let h = hold();
        let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(90)); drop(h); });
        assert!(st.write(&p, &json!({"a": 1})));
        t.join().unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"a\""));
        let h = hold();
        assert!(!st.write(&p, &json!({"a": 2})));
        drop(h);
        assert!(std::fs::read_to_string(&p).unwrap().contains("1"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
