//! SECOND SCREEN in the app: another Windows device with GRAVITAS on the same home network shows this gaming PC's GRAVITAS one to one (notes/g2g-design-2.md): its pages
//! ask the gaming PC. Nothing is worked out twice, and nothing of the gaming PC enters the other device's own data.
//! g2g/ is the connection (it knows nothing of the app), this folder is everything of the app around it:
//!  - core.rs: the one object that starts, watches and stops the connection (settings, pairing, a changed address), without any static, so tests can run two of them.
//!  - table.rs: the class of every command, and the ones the gaming PC answers. args.rs: their values, checked.
//!  - gate.rs (second screen): turns a page's command to the gaming PC. serve.rs (gaming PC): the threads that answer.
//!  - this file: the statics the rest of the app asks (`is_screen`, `line`, `map_folder`), all plain loads while the feature is off.
//! OFF by default. While it is off nothing is started, nothing listens, no file of it is read.
//! This device's own readers (Logbook, Visits, Claims, the windows over a game) never know about it. Only the map window reads the copy of the current Journal.
mod args;
pub mod core;
pub mod acts;
pub mod gate;
pub mod hud_send;
pub mod hud_show;
mod serve;
pub mod table;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ask;
#[cfg(test)]
mod tests_live;
#[cfg(test)]
mod tests_quiet;

use self::core::{Core, Places};
use crate::g2g::ask::News;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicU8, Ordering::{Relaxed, SeqCst}};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};

/// The one settings key. It never leaves this PC in an export and is never taken from an import (appprefs.rs PRIVATE_KEYS).
pub const KEY: &str = "second_screen";

static CORE: Mutex<Option<Core>> = Mutex::new(None);
/// something is switched on or pairing: the watch in main.rs has work (else it is this one look)
static BUSY: AtomicBool = AtomicBool::new(false);
static SCREEN: AtomicBool = AtomicBool::new(false);
/// a gaming PC with its second screen switched on, and one that is connected
static SERVES: AtomicBool = AtomicBool::new(false);
static SERVING: AtomicBool = AtomicBool::new(false);
static COPY: RwLock<Option<PathBuf>> = RwLock::new(None);
/// 0 no second screen here, 1 connected, 2 not connected
static LINK: AtomicU8 = AtomicU8::new(0);
/// may the second screen change things here? and: the state is told once more, also when nothing of the game changed
static ACTS: AtomicBool = AtomicBool::new(true);
static TOLD: AtomicBool = AtomicBool::new(false);
static SEEN: AtomicI64 = AtomicI64::new(0);
/// the other device's version while connected, when it is not ours
static OTHER: Mutex<Option<String>> = Mutex::new(None);
/// up to this byte the newest Journal of the copy is the past (g2g/recv.rs writes it before the bytes themselves)
static FRESH: OnceLock<Arc<AtomicU64>> = OnceLock::new();
static NEWS: OnceLock<Arc<News>> = OnceLock::new();

fn lock() -> MutexGuard<'static, Option<Core>> { CORE.lock().unwrap_or_else(|e| e.into_inner()) }

/// Where the game's Journal folder is or would be on this device: nothing of ours is ever written there.
fn real_place() -> Option<PathBuf> {
    crate::journal::saved_games().or_else(|| {
        let base = known_folders::get_known_folder_path(known_folders::KnownFolder::SavedGames).or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Saved Games")))?;
        Some(base.join("Frontier Developments").join("Elite Dangerous"))
    })
}

/// Once at the start. `local`: the app's local (not roaming) data folder, where the key file and the copy live.
pub fn init(local: PathBuf, saved: &Value) {
    let c = Core::new(Places {
        local,
        real: Arc::new(crate::journal::saved_games),
        place: Arc::new(real_place),
        running: Arc::new(|| crate::updater::GAME_RUNNING.load(Relaxed)),
        save: Box::new(|v| { crate::store::set(&[(KEY, v)]); }),
        log: Arc::new(|s| crate::store::log(s)),
        version: env!("CARGO_PKG_VERSION"),
        port: crate::g2g::PORT,
        fresh: FRESH.get_or_init(Default::default).clone(),
        asker: gate::asker(),
        heard: Arc::new(gate::heard),
        news: NEWS.get_or_init(Default::default).clone(),
        answer: Arc::new(serve::put),
        rules: rules(),
        times: crate::g2g::engine::Times::default(),
    }, saved);
    let mut g = lock();
    publish(&c);
    *g = Some(c);
}

/// The mark of a build that can only listen on 127.0.0.1: the test scripts look for it in the program and start nothing without it.
#[cfg(feature = "g2g-probe")]
static MARK: &str = "GRAVITAS-PROBE-LOOPBACK-ONLY-1";

/// Only home network addresses. The switch for tests by hand (cargo feature g2g-probe) means 127.0.0.1 and nothing else.
fn rules() -> crate::g2g::addr::Rules {
    #[cfg(feature = "g2g-probe")]
    { std::hint::black_box(MARK); crate::g2g::addr::Rules::loopback_only() }
    #[cfg(not(feature = "g2g-probe"))]
    { crate::g2g::addr::Rules::home() }
}

/// What the rest of the app may know, after every change.
fn publish(c: &Core) {
    let copy = c.copy();
    let mut now = COPY.write().unwrap_or_else(|e| e.into_inner());
    if *now != copy { *now = copy; }
    drop(now);
    let other = c.other();
    let mut o = OTHER.lock().unwrap_or_else(|e| e.into_inner());
    let new_other = *o != other;
    *o = other;
    drop(o);
    SEEN.store(c.seen(), Relaxed);
    let was = (LINK.swap(c.link(), Relaxed), SCREEN.swap(c.screen(), Relaxed));
    BUSY.store(c.busy(), Relaxed);
    SERVES.store(c.serves(), Relaxed);
    if ACTS.swap(c.acts(), Relaxed) != c.acts() { TOLD.store(false, Relaxed); }
    // (the second screen is gone: what its Logbook page had open in this program is let go)
    if SERVING.swap(c.serving(), Relaxed) && !c.serving() { crate::jlib::idle(crate::jlib::FAR); hud_send::over(); }
    if was.1 && !c.screen() { gate::forget(); hud_show::forget(); }
    if c.screen() && (was.0 != c.link() || new_other) { gate::tell_page(); }
}

/// The watch: called from the Journal reader's loop (main.rs) twice a second. One load while the feature is off. It never waits for a page's command.
pub fn tick() {
    if !BUSY.load(Relaxed) { return; }
    let Ok(mut g) = CORE.try_lock() else { return };
    if let Some(c) = g.as_mut() { c.tick(); publish(c); }
    drop(g);
    if SERVES.load(Relaxed) { tell_route(); }
}

// ---------------------------------------------------------------- the gaming PC tells
/// The Journal state as the window of this PC gets it, but for the place of the folder, which names a Windows user. Called with every look of the reader (main.rs).
pub fn tell_state(s: &crate::journal::State, changed: bool) {
    if !SERVES.load(Relaxed) { TOLD.store(false, Relaxed); return; }
    if TOLD.swap(true, Relaxed) && !changed { return; }
    let mut s = s.clone();
    if let Some(f) = &mut s.folder { *f = Path::new(f.as_str()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); }
    let mut v = serde_json::to_value(&s).unwrap_or_default();
    v["acts"] = json!(acts_on());
    if let Some(n) = NEWS.get() { n.tell(gate::STATE, serde_json::to_vec(&v).unwrap_or_default()); }
}
/// The Slingshot route for the map of the second screen, when it is another one.
fn tell_route() {
    static AT: AtomicU64 = AtomicU64::new(0);
    let rev = crate::slingshot::rev();
    if AT.swap(rev, Relaxed) == rev { return; }
    let lang = crate::live::LANG.lock().map(|l| l.clone()).unwrap_or_default();
    if let Some(n) = NEWS.get() { n.tell(gate::ROUTE, crate::slingshot::map_now(&crate::i18n::I18n::new(&lang)).into_bytes()); }
}

// ---------------------------------------------------------------- what the rest of the app asks
/// Is this device a second screen now? Then its pages show the gaming PC.
pub fn is_screen() -> bool { SCREEN.load(Relaxed) }
/// (0 no second screen, 1 connected, 2 not connected; the last sign of the gaming PC in Unix seconds, 0 while connected)
pub fn line() -> (u8, i64) {
    match LINK.load(Relaxed) { 2 => (2, SEEN.load(Relaxed)), n => (n, 0) }
}
pub fn other() -> Option<String> { OTHER.lock().unwrap_or_else(|e| e.into_inner()).clone() }
/// Do both devices run the same version? (Nobody there: that is another matter.)
pub fn same() -> bool { other().is_none() }
/// The folder the map window reads: `own`, or on a second screen the copy of the gaming PC's current Journal.
pub fn map_folder(own: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> { if is_screen() { COPY.read().unwrap_or_else(|e| e.into_inner()).clone() } else { own() } }
/// A Journal line that ends at or before this byte is the past, not news: the lines a second screen missed come in one go. 0 without a second screen: every new line is news.
pub fn past_to() -> u64 { if is_screen() { FRESH.get().map_or(0, |f| f.load(SeqCst)) } else { 0 } }

// ---------------------------------------------------------------- what the page asks (main.rs: all of them off the window's thread, stop can take 2 s)
fn with(f: impl FnOnce(&mut Core)) -> Value {
    let mut g = lock();
    let Some(c) = g.as_mut() else { return Value::Null };
    f(c);
    publish(c);
    c.json(true)
}
/// `full`: with the own addresses (the page). Without: the cards on the home screen.
pub fn state(full: bool) -> Value { lock().as_mut().map(|c| c.json(full)).unwrap_or(Value::Null) }
pub fn pair(role: &str, turned: bool, at: &str, own: &str) -> Value { with(|c| c.pair(role, turned, at, own)) }
pub fn press(digits: &str, yes: bool) -> Value { with(|c| c.press(digits, yes)) }
pub fn cancel() -> Value { with(|c| c.cancel()) }
pub fn set_on(on: bool) -> Value { with(|c| c.set_on(on)) }
/// The switch on the gaming PC: may the second screen change things here?
pub fn set_acts(on: bool) -> Value { with(|c| c.set_acts(on)) }
/// Is this a gaming PC with Second Screen on? (the menu over the game says so where it speaks of what stays here)
pub fn shares() -> bool { SERVES.load(Relaxed) }
pub fn acts_on() -> bool { ACTS.load(Relaxed) }
pub fn set_way(turned: bool, at: &str, own: &str) -> Value { with(|c| c.set_way(turned, at, own)) }
/// Remove Device: the readers let go of the copy first, then it is deleted (GRAVITAS's own copy, never a game file).
pub fn remove() -> Value {
    let mut g = lock();
    let Some(c) = g.as_mut() else { return Value::Null };
    c.unpair();
    publish(c);
    let gone = c.forget();
    let mut v = c.json(true);
    v["left"] = json!(!gone);
    v
}

/// The newest time something was written into the copy (after a start without a connection: "what you see is from ...").
pub(crate) fn newest_write(dir: &Path) -> i64 {
    std::fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().ends_with(".log") || e.file_name() == "Status.json")
        .filter_map(|e| e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).max().unwrap_or(0)).unwrap_or(0)
}
