//! SLINGSHOT: the neutron route helper (0.9.83). It plans a route with GRAVITAS's own search (route.rs) over every neutron star Spansh
//! knows (index.rs, one download), follows the ship through the Journal, puts the next stop's name on the clipboard and draws a small
//! card over the game with the stop, the plotted jumps (fuel stars marked) and the speed.
//! While the route is flown it looks again after every arrival (steer.rs): with the fuel aboard the reach is known exactly (model.rs),
//! so a way with fewer jumps opens as the tank empties, and a scoopable star goes into the route before the fuel runs out.
//!
//! Rules (Burak, 13 Dec 2026): no key is ever pressed in the game, only the clipboard is written; the game's files are only read.
//! What goes out: the one-time star list download from downloads.spansh.co.uk; the destination's name to spansh.co.uk when a route is
//! planned (to know where it is); only with "find fuel stars" on and the fuel running low on a route, one point near the route
//! (x, y, z) and a distance to spansh.co.uk, to ask for scoopable stars around it; and at a neutron star whose next stop is beyond one
//! supercharged jump, the same kind of question (a point on the way and a distance), to name a system to target (via.rs).
//! Nothing about the player, the ship or the Journal.
pub mod index;
pub mod model;
pub mod route;
pub mod speedrun;
pub mod steer;
pub mod via;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const DUMP_URL: &str = "https://downloads.spansh.co.uk/systems_neutron.json.gz";
const SEARCH_URL: &str = "https://spansh.co.uk/api/systems/search";
const NAMES_URL: &str = "https://spansh.co.uk/api/systems/field_values/system_names";
const BODIES_URL: &str = "https://spansh.co.uk/api/bodies/search";
/// the arrival stars a fuel scoop can drink from, as Spansh names them
const FUEL_STARS: [&str; 7] = ["K (Yellow-Orange) Star", "G (White-Yellow) Star", "B (Blue-White) Star", "F (White) Star", "O (Blue-White) Star", "A (Blue-White) Star", "M (Red dwarf) Star"];
/// the fuel warning's level, percent of the tank, unless the player sets another
pub const FUEL_PCT: u64 = 10;
/// the biggest star list that is downloaded (today's is about 190 MB)
const MAX_DUMP: u64 = 1_500_000_000;
/// after this many supercharges without a repair the card says to look at the drive
const DRIVE_CHECK: u32 = 15;
/// The speed on the card: measured over the last jumps, shown from the second timed one on. A longer wait between two jumps
/// is a break, not flying, and is left out.
const SPEED_JUMPS: usize = 20;
const SPEED_MIN: usize = 2;
const SPEED_BREAK_S: f64 = 300.0;

/// the card is on (the player's switch); a route alone is not enough to show it
pub static CARD_ON: AtomicBool = AtomicBool::new(true);
static ARMED: AtomicBool = AtomicBool::new(false);
static REV: AtomicU64 = AtomicU64::new(1);
/// the page asked to show the route on the map (the next hand-over opens the view)
static SHOW_MAP: AtomicBool = AtomicBool::new(false);
/// when the last stop was reached (unix seconds, 0: not): the "arrived" card stays for a minute
static DONE_AT: AtomicU64 = AtomicU64::new(0);
const ARRIVED_S: u64 = 60;
static STOP: AtomicBool = AtomicBool::new(false);
static DONE_BYTES: AtomicU64 = AtomicU64::new(0);
static TOTAL_BYTES: AtomicU64 = AtomicU64::new(0);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// warn about fuel below this percent of the tank (and never later than one full jump's worth)
pub static WARN_PCT: AtomicU64 = AtomicU64::new(FUEL_PCT);
/// ask Spansh for a scoopable star when the fuel will not do (the player's switch)
pub static FIND_FUEL: AtomicBool = AtomicBool::new(true);
/// put the CMDR's name on a Speedrun's card (off unless the player says so)
pub static CARD_NAME: AtomicBool = AtomicBool::new(false);
/// where the last finished run's card went (it is saved by itself as the run ends)
static SAVED: Mutex<Option<String>> = Mutex::new(None);
/// one live look at a time; a look asked for meanwhile is made right after
static STEERING: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
/// The route was moved last from a second screen: the clipboard of this PC stays as it is until a press here or the next stop is reached.
pub static QUIET: AtomicBool = AtomicBool::new(false);
thread_local! { static FAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Second Screen: what `f` does is asked from there.
pub fn from_far<T>(f: impl FnOnce() -> T) -> T {
    struct Over;
    impl Drop for Over { fn drop(&mut self) { FAR.with(|x| x.set(false)); } }
    FAR.with(|x| x.set(true));
    let _over = Over;
    f()
}
fn who_asks() { QUIET.store(FAR.with(|x| x.get()), Relaxed); }

#[derive(Clone, Default, Debug)]
pub struct Ship {
    /// the ship's type as the Journal writes it ("explorer_nx")
    pub kind: String,
    /// jump range with a full tank, estimated from the Loadout
    pub range: f64,
    /// what a neutron star's cone gives this drive: 6 (the Mk II overcharge booster) or 4
    pub mult: f64,
    pub fuel_cap: f64,
    pub cargo: f64,
    /// what reach and fuel are worked out from
    pub drive: model::Drive,
    reserve_tank: f64,
    drive_item: String,
    /// the Loadout itself says what one jump burns at most
    engineered_per_jump: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub name: String,
    /// 0 when the route came from a file without ids: matched by name then
    pub id64: u64,
    pub pos: Option<[f64; 3]>,
    pub jumps: u32,
    pub dist: f64,
    pub neutron: bool,
    /// a stop for fuel: what the tank should hold after scooping there, t (0: not one)
    pub fill: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Route {
    /// where the route was planned from
    pub from: String,
    pub from_pos: Option<[f64; 3]>,
    pub stops: Vec<Stop>,
    /// the stop to go to now (stops.len(): arrived)
    pub next: usize,
    /// what it was planned with (0: a route from a file): the jump range and the neutron factor
    pub range: f64,
    pub mult: f64,
}

#[derive(Clone, Debug)]
pub struct Hop {
    pub id64: u64,
    pub class: String,
}

#[derive(Default)]
pub struct State {
    pub ship: Ship,
    pub system: String,
    pub id64: u64,
    pub pos: Option<[f64; 3]>,
    /// the class of the current system's arrival star, when the Journal told
    pub class: String,
    next_class: (u64, String),
    pub fuel: Option<f64>,
    used: Vec<f64>,
    /// the Journal time of the last jump (seconds since 1970)
    jumped_at: Option<f64>,
    /// the last timed jumps: (seconds since the jump before, light years)
    laps: Vec<(f64, f64)>,
    pub supercharges: u32,
    pub route: Option<Route>,
    /// the route the game has plotted now (NavRoute.json), the current system first
    pub plotted: Vec<Hop>,
    pub copied: String,
    /// supercharged now, by this much (0: not): from the cone to the next jump
    boost: f64,
    /// the most fuel per jump, as the last jumps tell it (for a drive whose own number is not known)
    seen_per_jump: Vec<f64>,
    /// scoop up to this many tonnes here
    pub scoop_to: Option<f64>,
    /// the game's targeted system
    target: u64,
    /// the system to target for a supercharged jump that falls short of the next stop (via.rs; never saved)
    pub via: Option<via::Via>,
    /// this system (its id) is known to have a neutron star
    at_star: u64,
    /// the Speedrun armed or running, and the finished ones (newest first)
    pub run: Option<speedrun::Run>,
    pub runs: Vec<speedrun::Run>,
    docked: bool,
    cmdr: String,
    /// the Journal time of the newest line taken in
    last_ts: f64,
}

/// scoopable arrival stars: K, G, B, F, O, A, M (also their giants: "K_OrangeGiant"); not AeBe, MS, TTS, white dwarfs, neutrons
pub fn scoopable(class: &str) -> bool {
    matches!(class.split('_').next().unwrap_or(""), "K" | "G" | "B" | "F" | "O" | "A" | "M")
}

/// The star list and the saved route live here (the app's local data folder; GRAVITAS_DATA_DIR in tests).
pub fn init(dir: PathBuf) {
    let dir = dir.join("slingshot");
    if let Ok(mut d) = DIR.lock() {
        *d = Some(dir.clone());
    }
    let mut st = State::default();
    st.ship.mult = 4.0;
    if let Some(v) = std::fs::read_to_string(dir.join("route.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        st.route = route_from_json(&v["route"]);
        st.supercharges = v["supercharges"].as_u64().unwrap_or(0) as u32;
    }
    if let Some(v) = std::fs::read_to_string(dir.join("runs.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        st.run = speedrun::from_json(&v["run"]);
        st.runs = v["runs"].as_array().into_iter().flatten().filter_map(speedrun::from_json).take(speedrun::KEPT).collect();
    }
    set_armed(&st);
    if let Ok(mut s) = STATE.lock() {
        *s = Some(st);
    }
}

fn save_runs(st: &State) {
    let Some(d) = dir() else { return };
    let _ = std::fs::create_dir_all(&d);
    let v = json!({"run": st.run.as_ref().map(speedrun::to_json), "runs": st.runs.iter().map(speedrun::to_json).collect::<Vec<_>>()});
    crate::store::write_atomic(&d.join("runs.json"), &v.to_string());
}

fn dir() -> Option<PathBuf> {
    DIR.lock().ok()?.clone()
}

pub fn index_path() -> Option<PathBuf> {
    // GRAVITAS_STAR_LIST: a star list built elsewhere (tests)
    if let Some(p) = crate::devenv::var_os("GRAVITAS_STAR_LIST") {
        return Some(PathBuf::from(p));
    }
    Some(dir()?.join("neutron.idx"))
}

/// The HUD loop runs for Slingshot (live.rs): a route is being followed and the card is on.
pub fn armed() -> bool {
    let done = DONE_AT.load(Relaxed);
    CARD_ON.load(Relaxed) && ARMED.load(Relaxed) && (done == 0 || now().saturating_sub(done) < ARRIVED_S)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A route that is still being flown arms the card; one that was just finished keeps it up for a minute.
fn set_armed(st: &State) {
    let flying = st.route.as_ref().is_some_and(|r| r.next < r.stops.len());
    if flying {
        DONE_AT.store(0, Relaxed);
        ARMED.store(true, Relaxed);
    } else if st.route.is_none() {
        DONE_AT.store(0, Relaxed);
        ARMED.store(false, Relaxed);
    }
}

fn route_to_json(r: &Route) -> Value {
    json!({ "from": r.from, "from_pos": r.from_pos, "next": r.next, "range": r.range, "mult": r.mult, "stops": r.stops.iter().map(|s| json!({"name": s.name, "id64": s.id64.to_string(), "pos": s.pos, "jumps": s.jumps, "dist": s.dist, "neutron": s.neutron, "fill": s.fill})).collect::<Vec<_>>() })
}

fn route_from_json(v: &Value) -> Option<Route> {
    let stops: Vec<Stop> = v.get("stops")?.as_array()?.iter().filter_map(|s| {
        Some(Stop {
            name: s.get("name")?.as_str()?.to_string(),
            id64: s.get("id64").and_then(|x| x.as_str()).and_then(|x| x.parse().ok()).unwrap_or(0),
            pos: s.get("pos").and_then(pos_of),
            jumps: s.get("jumps").and_then(Value::as_u64).unwrap_or(0) as u32,
            dist: s.get("dist").and_then(Value::as_f64).unwrap_or(0.0),
            neutron: s.get("neutron").and_then(Value::as_bool).unwrap_or(false),
            fill: s.get("fill").and_then(Value::as_f64).unwrap_or(0.0),
        })
    }).collect();
    if stops.is_empty() {
        return None;
    }
    let next = (v.get("next").and_then(Value::as_u64).unwrap_or(0) as usize).min(stops.len());
    let n = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    Some(Route { from: v.get("from").and_then(Value::as_str).unwrap_or("").to_string(), from_pos: v.get("from_pos").and_then(pos_of), stops, next, range: n("range"), mult: n("mult") })
}

fn pos_of(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

fn save(st: &State) {
    let Some(d) = dir() else { return };
    let _ = std::fs::create_dir_all(&d);
    let v = json!({"route": st.route.as_ref().map(route_to_json), "supercharges": st.supercharges});
    crate::store::write_atomic(&d.join("route.json"), &v.to_string());
}

/// Something the app's window shows changed: it asks for the state again.
fn changed() {
    REV.fetch_add(1, Relaxed);
    if let Some(app) = crate::menu::APP.get() {
        use tauri::Emitter;
        let _ = app.emit("slingshot", ());
    }
}

/// The name that belongs on the clipboard now: the next stop, or the system to target on the way to it.
fn wanted(st: &State) -> Option<String> {
    let next = st.route.as_ref().and_then(|r| r.stops.get(r.next));
    next.map(|s| via::active(st.via.as_ref(), st.id64, Some(s)).map_or_else(|| s.name.clone(), |v| v.name.clone()))
}

/// Puts a stop's name on the clipboard. Called with the state's lock free: the clipboard may be busy for a moment.
fn put(name: Option<String>) {
    let Some(name) = name else { return };
    if QUIET.load(Relaxed) { return; }
    // (a test instance with a data folder of its own never writes over the player's clipboard)
    let done = if crate::devenv::var_os("GRAVITAS_DATA_DIR").is_some() { Ok(()) } else { set_clipboard(&name) };
    if let Err(e) = &done {
        crate::store::log(&format!("slingshot: clipboard: {e}"));
    }
    if let Ok(mut g) = STATE.lock() {
        if let Some(st) = g.as_mut() {
            st.copied = if done.is_ok() { name } else { String::new() };
        }
    }
}

/// Writes text to the Windows clipboard (never reads it).
pub fn set_clipboard(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        // another program may hold the clipboard for a moment: a few tries
        let mut open = OpenClipboard(None);
        for _ in 0..8 {
            if open.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
            open = OpenClipboard(None);
        }
        open.map_err(|e| e.to_string())?;
        let put = || -> Result<(), String> {
            EmptyClipboard().map_err(|e| e.to_string())?;
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).map_err(|e| e.to_string())?;
            let to = GlobalLock(mem) as *mut u16;
            if to.is_null() {
                let _ = GlobalFree(Some(mem));
                return Err("no memory".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
            let _ = GlobalUnlock(mem);
            // (once handed over the memory is the system's: freed only when the hand-over fails)
            if let Err(e) = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))) {
                let _ = GlobalFree(Some(mem));
                return Err(e.to_string());
            }
            Ok(())
        };
        let r = put();
        let _ = CloseClipboard();
        r
    }
}

/// One Journal line, from the app's main reader (`live` false: the past, read as the app started).
pub fn feed(v: &Value, live: bool) {
    let ev = v.get("event").and_then(Value::as_str).unwrap_or("");
    if !matches!(ev, "Loadout" | "LoadGame" | "Location" | "FSDJump" | "CarrierJump" | "StartJump" | "JetConeBoost" | "FuelScoop" | "RefuelAll" | "RefuelPartial" | "ReservoirReplenished" | "AfmuRepairs" | "Repair" | "RepairAll" | "Cargo" | "NavRoute" | "NavRouteClear" | "FSDTarget" | "Docked" | "Undocked" | "Died") {
        return;
    }
    let Ok(mut g) = STATE.lock() else { return };
    let Some(st) = g.as_mut() else { return };
    let watching = st.route.is_some();
    // (look: the route ahead is to be looked at again; look_copy: and then the next stop's name copied)
    let (mut save_it, mut tell, copy, mut look, mut look_copy) = (false, false, None::<String>, false, false);
    let f = |k: &str| v.get(k).and_then(Value::as_f64);
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    match ev {
        "Loadout" => {
            let ship = ship_of(v, st.ship.cargo);
            if ship.kind != st.ship.kind {
                // another ship: what the last one burned and held says nothing about this one
                st.used.clear();
                st.fuel = None;
                st.laps.clear();
                st.jumped_at = None;
                st.seen_per_jump.clear();
                st.scoop_to = None;
            }
            // (a most-per-jump worked out from the jumps flown stays with the same ship and drive)
            let mut ship = ship;
            if ship.drive.per_jump == 0.0 && ship.kind == st.ship.kind && ship.drive_item == st.ship.drive_item {
                ship.drive.per_jump = st.ship.drive.per_jump;
                ship.work_out_range();
            }
            st.ship = ship;
            tell = true;
        }
        "Docked" => st.docked = true,
        "Undocked" => st.docked = false,
        "LoadGame" => {
            if !s("Commander").is_empty() {
                st.cmdr = s("Commander").to_string();
            }
            st.fuel = f("FuelLevel").or(st.fuel);
            // a new session: the speed is measured afresh. GRAVITAS reads the last Journal as it starts, so without this the card
            // would show the speed of the session before.
            st.laps.clear();
            st.jumped_at = None;
        }
        "Cargo" => {
            if s("Vessel") != "SRV" {
                st.ship.cargo = f("Count").unwrap_or(st.ship.cargo);
                st.ship.work_out_range();
            }
        }
        "StartJump" => {
            if s("JumpType") == "Hyperspace" {
                st.next_class = (v.get("SystemAddress").and_then(Value::as_u64).unwrap_or(0), s("StarClass").to_string());
            }
        }
        "Location" | "FSDJump" | "CarrierJump" => {
            let id = v.get("SystemAddress").and_then(Value::as_u64).unwrap_or(0);
            if ev == "FSDJump" {
                learn(st, v);
            }
            let mut left_via = false;
            if id != st.id64 {
                st.boost = 0.0;
                st.scoop_to = None;
                st.at_star = 0;
                left_via = st.via.take().is_some();
            }
            if id != st.id64 {
                st.class = if st.next_class.0 == id { st.next_class.1.clone() } else { st.plotted.iter().find(|h| h.id64 == id).map(|h| h.class.clone()).unwrap_or_default() };
            }
            st.system = s("StarSystem").to_string();
            st.id64 = id;
            st.docked = v.get("Docked").and_then(Value::as_bool).unwrap_or(false);
            st.pos = v.get("StarPos").and_then(pos_of).or(st.pos);
            if ev == "FSDJump" {
                lap(st, v.get("timestamp").and_then(Value::as_str).and_then(crate::host::parse_ts), f("JumpDist"));
            } else {
                // (logged in again, or carried: that wait is not flying)
                st.jumped_at = None;
            }
            if let Some(x) = f("FuelLevel") {
                st.fuel = Some(x);
            }
            if let Some(u) = f("FuelUsed") {
                st.used.push(u);
                if st.used.len() > 40 {
                    st.used.remove(0);
                }
            }
            let moved = arrive(st);
            if moved {
                save_it = true;
            }
            // at a stop for fuel: what to fill up to
            if let Some(fill) = st.route.as_ref().and_then(|r| r.next.checked_sub(1).and_then(|i| r.stops.get(i))).filter(|s| s.fill > 0.0 && s.id64 == st.id64).map(|s| s.fill) {
                st.scoop_to = Some(fill);
            }
            if live && watching {
                if moved && wanted(st).is_none() {
                    DONE_AT.store(now(), Relaxed);
                } else {
                    look = wanted(st).is_some();
                    look_copy = moved || left_via; // (the clipboard may still hold the system that was on the way)
                }
            }
            tell = true;
        }
        "JetConeBoost" => {
            st.boost = f("BoostValue").unwrap_or(st.ship.mult);
            if live {
                st.supercharges = st.supercharges.saturating_add(1);
                save_it = true;
                tell = true;
                // supercharged somewhere that is not one of the route's stops: there may be a way on from here
                look = st.route.as_ref().is_some_and(|r| r.next < r.stops.len() && !r.next.checked_sub(1).and_then(|i| r.stops.get(i)).is_some_and(|s| s.id64 == st.id64)) || short_of(st);
            }
        }
        "FuelScoop" => {
            st.fuel = f("Total").or(st.fuel);
            tell = watching;
            // the tank is heavier now: the way ahead is looked at again
            look = live && watching;
        }
        "FSDTarget" => {
            st.target = v.get("SystemAddress").and_then(Value::as_u64).unwrap_or(0);
            tell = watching && live;
        }
        "RefuelAll" => {
            st.fuel = if st.ship.fuel_cap > 0.0 { Some(st.ship.fuel_cap) } else { st.fuel };
            tell = watching;
        }
        "RefuelPartial" => {
            st.fuel = st.fuel.zip(f("Amount")).map(|(a, b)| (a + b).min(if st.ship.fuel_cap > 0.0 { st.ship.fuel_cap } else { f64::MAX })).or(st.fuel);
        }
        "ReservoirReplenished" => {
            st.fuel = f("FuelMain").or(st.fuel);
        }
        "AfmuRepairs" | "Repair" | "RepairAll" => {
            // the drive was repaired: the count of supercharges starts again
            let what = if ev == "AfmuRepairs" { s("Module") } else { s("Item") };
            let lower = what.to_ascii_lowercase();
            if live && (ev == "RepairAll" || lower.contains("hyperdrive") || lower == "all" || lower == "wear") && st.supercharges > 0 {
                st.supercharges = 0;
                save_it = true;
                tell = true;
            }
        }
        "NavRoute" => {
            if live {
                read_plotted_soon();
            }
        }
        "NavRouteClear" => {
            // (the arrival star's class came with StartJump: nothing is lost when the plotted route goes)
            if live {
                st.plotted.clear();
                tell = watching;
            }
        }
        _ => {}
    }
    if save_it {
        save(st);
    }
    let mut finished = false;
    if let Some(t) = v.get("timestamp").and_then(Value::as_str).and_then(crate::host::parse_ts) {
        st.last_ts = st.last_ts.max(t);
        let step = run_step(st, v, t, live);
        tell |= step != speedrun::Step::Nothing;
        finished = live && step == speedrun::Step::Finished;
    }
    set_armed(st);
    drop(g);
    if finished {
        auto_card();
    }
    if copy.is_some() || look_copy { QUIET.store(false, Relaxed); }
    put(copy);
    if look {
        look_soon(look_copy);
    }
    if tell {
        changed();
    }
}

/// The Speedrun takes a Journal line in. Says what it did to the run.
fn run_step(st: &mut State, v: &Value, at: f64, live: bool) -> speedrun::Step {
    let here = st.id64;
    let Some(run) = st.run.as_mut() else { return speedrun::Step::Nothing };
    // (the Journal read again as the app starts: only what happened after the newest line already counted)
    if !live && at <= run.seen {
        return speedrun::Step::Nothing;
    }
    let step = speedrun::step(run, v, at, here);
    match step {
        speedrun::Step::Nothing => return step,
        speedrun::Step::Changed => run.seen = run.seen.max(at),
        speedrun::Step::Finished => {
            if let Some(done) = st.run.take() {
                st.runs.insert(0, done);
                st.runs.truncate(speedrun::KEPT);
            }
        }
        speedrun::Step::Void => st.run = None,
    }
    save_runs(st);
    step
}

fn now_s() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Every route is flown against the clock. The clock runs on when the run under way ends where this route ends (the same way
/// planned again); otherwise a new one waits for the ship to leave.
fn arm_run(st: &mut State) {
    let last = st.route.as_ref().filter(|r| r.next < r.stops.len()).and_then(|r| r.stops.last()).map(|s| (s.name.clone(), s.id64));
    let Some((to, to_id)) = last else {
        if st.run.take().is_some() {
            save_runs(st);
        }
        return;
    };
    if st.run.as_ref().is_some_and(|run| run.running() && (to_id != 0 && to_id == run.to_id || to.eq_ignore_ascii_case(&run.to))) {
        return;
    }
    let ship = crate::live::ship_names().get(&st.ship.kind).cloned().unwrap_or_else(|| st.ship.kind.clone());
    st.run = Some(speedrun::Run {
        from: st.system.clone(),
        to,
        to_id,
        ship,
        armed: st.last_ts,
        seen: st.last_ts,
        from_dock: st.docked,
        path: st.pos.map(|p| vec![[p[0], p[2]]]).unwrap_or_default(),
        ..speedrun::Run::default()
    });
    save_runs(st);
}

/// Where the cards are saved: Pictures\GRAVITAS\Slingshot.
fn cards_dir() -> Option<PathBuf> {
    // (a test instance with a data folder of its own keeps its cards there, never among the player's pictures)
    if let Some(d) = crate::devenv::var_os("GRAVITAS_DATA_DIR") {
        return Some(PathBuf::from(d).join("Cards"));
    }
    let base = known_folders::get_known_folder_path(known_folders::KnownFolder::Pictures)?;
    Some(base.join("GRAVITAS").join("Slingshot"))
}

/// A file name of safe letters only.
fn file_word(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(40).collect()
}

/// The share card of finished run `index` (0: the newest), saved as a PNG.
fn save_card(tr: &crate::i18n::I18n, index: usize) -> Result<PathBuf, String> {
    let (run, name) = {
        let g = STATE.lock().map_err(|_| "sl.err.busy")?;
        let st = g.as_ref().ok_or("sl.err.busy")?;
        (st.runs.get(index).cloned().ok_or("sl.err.card")?, CARD_NAME.load(Relaxed).then(|| st.cmdr.clone()))
    };
    let tx = |k: &str| crate::dbcard::tx(tr, k, &[]);
    let words = speedrun::Words { title: "SLINGSHOT".to_string(), stats: [tx("sl.run.dist"), tx("sl.run.jumps"), tx("sl.lyh"), tx("sl.run.boosts"), tx("sl.run.fuel"), tx("sl.run.fastest")], ly: tx("sl.ly") };
    let cv = speedrun::card(tr, &run, &words, "#ff7100", &run.ship, name.as_deref());
    let dir = cards_dir().ok_or("sl.err.card")?;
    std::fs::create_dir_all(&dir).map_err(|_| "sl.err.card")?;
    let stem = format!("{}_{}_{}", speedrun::day(run.start), file_word(&run.to), speedrun::clock(run.time(run.end)).replace(':', "-"));
    let out = dir.join(format!("{stem}.png"));
    speedrun::save_png(&cv.items, tr.font_fallback(), &out).map_err(|e| {
        crate::store::log(&format!("slingshot: run card: {e}"));
        "sl.err.card".to_string()
    })?;
    Ok(out)
}

/// The page's "Share Card": saved (again) and shown in Explorer. Returns its path.
pub fn run_picture(tr: &crate::i18n::I18n, index: usize) -> Result<String, String> {
    let out = save_card(tr, index)?;
    crate::appprefs::show_file(&out);
    Ok(out.display().to_string())
}

/// A run has just ended in the game: its card is saved by itself (nothing is opened over the game), on a thread of its own.
fn auto_card() {
    std::thread::spawn(|| {
        let tr = crate::i18n::I18n::new(&crate::live::LANG.lock().map(|l| l.clone()).unwrap_or_else(|_| "en".into()));
        let Ok(out) = save_card(&tr, 0) else { return };
        if let Ok(mut s) = SAVED.lock() {
            *s = Some(out.display().to_string());
        }
        changed();
    });
}

/// The folder of the cards, opened in Explorer. False: no card has been saved yet.
pub fn run_folder() -> bool {
    cards_dir().filter(|d| d.is_dir()).is_some_and(|d| crate::appprefs::show_folder(&d))
}

/// The drive's most fuel per jump from a jump flown, for a drive whose own number is not known: two that agree settle it.
fn learn(st: &mut State, v: &Value) {
    let f = |k: &str| v.get(k).and_then(Value::as_f64);
    // (its own number is known, or a synthesis boost that is not told apart well enough: nothing to learn)
    if model::drive_numbers(&st.ship.drive_item).1 > 0.0 || st.ship.engineered_per_jump || (st.boost == 0.0 && v.get("BoostUsed").is_some()) {
        return;
    }
    let (Some(ly), Some(used), Some(left)) = (f("JumpDist"), f("FuelUsed"), f("FuelLevel")) else { return };
    let Some(m) = st.ship.drive.per_jump_from(ly, used, if st.boost > 0.0 { st.boost } else { 1.0 }, left + used, st.ship.cargo) else { return };
    st.seen_per_jump.push(m);
    if st.seen_per_jump.len() > 8 {
        st.seen_per_jump.remove(0);
    }
    let mut sorted = st.seen_per_jump.clone();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted[sorted.len() / 2];
    if sorted.iter().filter(|m| (*m - mid).abs() <= mid * 0.03).count() >= 2 {
        st.ship.drive.per_jump = mid;
        st.ship.work_out_range();
    }
}

fn next_name() -> Option<String> {
    STATE.lock().ok().and_then(|g| g.as_ref().and_then(wanted))
}

/// The route ahead is looked at again on a thread of its own (the star list is read). When `copy`, or when the route changed, the
/// next stop's name goes on the clipboard.
fn look_soon(copy: bool) {
    if STEERING.swap(true, Relaxed) {
        AGAIN.store(true, Relaxed);
        if copy {
            put(next_name());
        }
        return;
    }
    std::thread::spawn(move || {
        let mut copy = copy;
        loop {
            AGAIN.store(false, Relaxed);
            let moved = look_again();
            if copy || moved {
                put(next_name());
                changed();
            }
            // (the name is out: now, and only when the fuel will not do, a fuel star is asked for)
            if find_fuel() {
                put(next_name());
                changed();
            }
            // (and only when the next stop is beyond a supercharged jump from here, a system on the way)
            if find_via() {
                put(next_name());
                changed();
            }
            if !AGAIN.load(Relaxed) {
                break;
            }
            copy = false;
        }
        STEERING.store(false, Relaxed);
        changed();
    });
}

/// What a live look works from: taken with the lock held, worked on without it.
struct Look {
    route: Route,
    now: steer::Now,
    cap: f64,
    here: u64,
    scoopable_here: bool,
    /// already filling up here to this
    scoop_to: Option<f64>,
    /// the player has the next stop plotted or targeted already: it is not swapped for a shorter way
    committed: bool,
}

fn snapshot() -> Option<(Look, index::Index)> {
    let (route, ship, fuel, pos, id64, class, boost, scoop_to, committed) = {
        let g = STATE.lock().ok()?;
        let st = g.as_ref()?;
        let next = st.route.as_ref().and_then(|r| r.stops.get(r.next)).map(|s| s.id64).filter(|id| *id != 0);
        let on_way = via::active(st.via.as_ref(), st.id64, st.route.as_ref().and_then(|r| r.stops.get(r.next))).map(|v| v.id64);
        let committed = [next, on_way].into_iter().flatten().any(|id| st.target == id || hops_ahead(st).last().is_some_and(|h| h.id64 == id));
        (st.route.clone()?, st.ship.clone(), st.fuel?, st.pos?, st.id64, st.class.clone(), st.boost, st.scoop_to, committed)
    };
    if route.next >= route.stops.len() || !ship.drive.known() || route.stops[route.next..].iter().any(|s| s.pos.is_none()) {
        return None;
    }
    let mut ix = index::Index::open(&index_path()?).ok()?;
    // at a neutron star the next jump can be supercharged, done already or not
    let here_neutron = ix.has(pos, id64).unwrap_or(false);
    let mult = if route.mult > 0.0 { route.mult } else { ship.mult };
    // (a range typed shorter than the ship's when planning is the player's margin: kept)
    let scale = if route.range > 0.0 && ship.range > 0.0 { (route.range / ship.range).min(1.0) } else { 1.0 };
    // (filling up here: the way ahead is worked out with that tank)
    let fuel = scoop_to.map_or(fuel, |f| f.max(fuel));
    let now = steer::Now { pos, boost: boost > 0.0 || here_neutron, fuel, cargo: ship.cargo, drive: ship.drive, mult, scale };
    Some((Look { route, now, cap: ship.fuel_cap, here: id64, scoopable_here: scoopable(&class), scoop_to, committed }, ix))
}

/// The fuel level that should never be gone under: the player's percent, and at least one full jump.
fn reserve(cap: f64, per_jump: f64) -> f64 {
    (WARN_PCT.load(Relaxed) as f64 / 100.0 * cap).max(per_jump)
}

/// The new stops replace the old, if the route and the ship are still where the look started.
fn take_over(was: &Route, here: u64, stops: Vec<Stop>, scoop_to: Option<f64>) -> bool {
    let Ok(mut g) = STATE.lock() else { return false };
    let Some(st) = g.as_mut() else { return false };
    if st.id64 != here || !st.route.as_ref().is_some_and(|r| r.next == was.next && r.stops == was.stops) {
        return false;
    }
    if scoop_to.is_some() {
        st.scoop_to = scoop_to;
    }
    if stops == was.stops {
        return false;
    }
    if let Some(r) = st.route.as_mut() {
        r.stops = stops;
    }
    save(st);
    true
}

/// The quick part, from the star list alone: a detour no longer needed goes, a way with fewer jumps is taken. True: the route changed.
fn look_again() -> bool {
    let Some((look, mut ix)) = snapshot() else { return false };
    let next = look.route.next;
    let mut stops = look.route.stops.clone();
    let floor = reserve(look.cap, look.now.drive.per_jump);
    // a detour for fuel still ahead: kept while the fuel still asks for it and it is in reach, else taken out
    if let Some(i) = (next..stops.len()).find(|&i| stops[i].fill > 0.0 && i + 1 < stops.len()) {
        let clean = steer::without_fuel_stops(&look.now, &stops, next);
        let asked = steer::need(&look.now, &clean, next, look.cap, floor).is_some();
        let in_reach = i > next || stops[i].pos.is_some_and(|p| route::dist(look.now.pos, p) <= look.now.first());
        if !asked || !in_reach {
            stops = clean;
        }
    }
    if !look.committed {
        if let Some(s) = steer::shorten(&mut ix, &look.now, &stops, next) {
            stops = s;
        }
    }
    // somewhere to scoop already: how far to fill
    let mut scoop_to = None;
    if look.scoopable_here && look.scoop_to.is_none() {
        scoop_to = steer::need(&look.now, &stops, next, look.cap, floor).map(|n| n.fill).filter(|f| *f > look.now.fuel + look.now.drive.per_jump);
    }
    take_over(&look.route, look.here, stops, scoop_to)
}

/// The fuel will run below the reserve within two hops and nothing on the way fills the tank: a scoopable star is asked for and
/// put in before the next stop. True: the route changed.
fn find_fuel() -> bool {
    if !FIND_FUEL.load(Relaxed) {
        return false;
    }
    let Some((look, _)) = snapshot() else { return false };
    let next = look.route.next;
    let stops = &look.route.stops;
    if look.scoopable_here || look.scoop_to.is_some() || stops[next..].iter().enumerate().any(|(k, s)| s.fill > 0.0 && next + k + 1 < stops.len()) {
        return false;
    }
    let Some(need) = steer::need(&look.now, stops, next, look.cap, reserve(look.cap, look.now.drive.per_jump)) else { return false };
    let Some(to) = stops[next].pos else { return false };
    if need.at > next + 1 {
        return false;
    }
    let (at, around) = steer::fuel_search(&look.now, to, need.fill);
    let stars = match fuel_stars(at, around) {
        Ok(s) => s,
        Err(e) => {
            crate::store::log(&format!("slingshot: fuel stars: {e}"));
            return false;
        }
    };
    let Some(star) = steer::pick_fuel(&look.now, to, look.here, &stars) else { return false };
    let with = steer::with_fuel_stop(&look.now, stops, next, star, need.fill);
    take_over(&look.route, look.here, with, None)
}

/// The next stop is beyond one supercharged jump from here, and no system on the way is named yet.
fn short_of(st: &State) -> bool {
    let Some(r) = st.route.as_ref() else { return false };
    let Some(stop) = r.stops.get(r.next) else { return false };
    let reach = via::reach(&st.ship, st.fuel, if r.mult > 0.0 { r.mult } else { st.ship.mult });
    let far = st.pos.zip(stop.pos).zip(reach).is_some_and(|((p, to), (_, boost))| route::dist(p, to) > boost * 1.002);
    far && via::active(st.via.as_ref(), st.id64, Some(stop)).is_none()
}

/// At a neutron star with the next stop beyond one supercharged jump: a system to target for that jump is asked for (via.rs). True:
/// one was found. A scoopable one, so the pilot can fill up there too.
fn find_via() -> bool {
    let Some((look, _)) = snapshot() else { return false };
    let Some(stop) = look.route.stops.get(look.route.next) else { return false };
    let Some(to) = stop.pos else { return false };
    if !look.now.boost {
        return false;
    }
    {
        let Ok(mut g) = STATE.lock() else { return false };
        let Some(st) = g.as_mut() else { return false };
        if st.id64 != look.here {
            return false;
        }
        st.at_star = look.here;
        if !short_of(st) {
            return false;
        }
    }
    let at = via::aim_point(&look.now, to);
    let mut found = None;
    for around in via::AROUND {
        match fuel_stars(at, around) {
            Ok(stars) => found = via::pick(&look.now, to, look.here, stop.id64, &stars).cloned(),
            Err(e) => {
                crate::store::log(&format!("slingshot: a system on the way: {e}"));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let Some(s) = found else { return false };
    let Ok(mut g) = STATE.lock() else { return false };
    let Some(st) = g.as_mut() else { return false };
    let next = st.route.as_ref().and_then(|r| r.stops.get(r.next));
    if st.id64 != look.here || next != Some(stop) {
        return false;
    }
    st.via = Some(via::Via { name: s.name, id64: s.id64, pos: s.pos, from: look.here, to: stop.id64, to_name: stop.name.clone() });
    true
}

/// Scoopable arrival stars near a point: Spansh's public search (the point and the distance go out, nothing else).
fn fuel_stars(at: [f64; 3], within: f64) -> Result<Vec<steer::Fuel>, String> {
    let body = json!({
        "filters": {"subtype": {"value": FUEL_STARS}, "is_main_star": {"value": true}, "distance": {"min": "0", "max": format!("{within:.0}")}},
        "sort": [{"distance": {"direction": "asc"}}],
        "reference_coords": {"x": at[0].round(), "y": at[1].round(), "z": at[2].round()},
        "size": 40, "page": 0,
    });
    let quick = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(6)).timeout(std::time::Duration::from_secs(12)).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build();
    let resp = quick.post(BODIES_URL).set("Content-Type", "application/json").send_string(&body.to_string()).map_err(|_| "Spansh could not be reached".to_string())?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(resp.into_reader(), 4_000_000), &mut text).map_err(|_| "the answer broke off".to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "the answer could not be read".to_string())?;
    Ok(pick_fuel_stars(&v))
}

/// The systems of a bodies search's answer.
pub fn pick_fuel_stars(v: &Value) -> Vec<steer::Fuel> {
    v.get("results").and_then(Value::as_array).into_iter().flatten().filter_map(|r| {
        let name = r.get("system_name")?.as_str()?;
        if name.is_empty() || name.len() > 80 || name.chars().any(|c| c.is_control()) {
            return None;
        }
        let f = |k: &str| r.get(k).and_then(Value::as_f64);
        Some(steer::Fuel { name: name.to_string(), id64: r.get("system_id64")?.as_u64()?, pos: [f("system_x")?, f("system_y")?, f("system_z")?] })
    }).collect()
}

/// The game was just found running (GRAVITAS or the game started): the next stop goes on the clipboard, and the plotted route is read.
pub fn game_started() {
    QUIET.store(false, Relaxed);
    let name = STATE.lock().ok().and_then(|g| g.as_ref().and_then(wanted));
    if name.is_some() {
        put(name);
        read_plotted_soon();
        look_soon(false);
        changed();
    }
}

/// Status.json's fuel while in the ship (live.rs).
pub fn fuel_now(main: f64) {
    if let Ok(mut g) = STATE.lock() {
        if let Some(st) = g.as_mut() {
            st.fuel = Some(main);
        }
    }
}

/// The ship from a Loadout: range with a full tank (the Journal's MaxJumpRange is with one jump's fuel and no cargo), the
/// supercharge factor from the drive, the tank.
pub fn ship_of(v: &Value, cargo: f64) -> Ship {
    let f = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let cap = v.pointer("/FuelCapacity/Main").and_then(Value::as_f64).unwrap_or(0.0);
    let reserve = v.pointer("/FuelCapacity/Reserve").and_then(Value::as_f64).unwrap_or(0.0);
    let modules = v.get("Modules").and_then(Value::as_array);
    let item = |slot: &str| modules.and_then(|m| m.iter().find(|m| m.get("Slot").and_then(Value::as_str) == Some(slot))).and_then(|m| m.get("Item")).and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
    let fsd = item("FrameShiftDrive");
    let mult = if fsd.contains("overchargebooster_mkii") { 6.0 } else { 4.0 };
    // the Guardian booster adds its light years on top, whatever the weight
    let booster = modules.and_then(|m| m.iter().filter_map(|m| m.get("Item").and_then(Value::as_str)).map(|i| model::booster_ly(&i.to_ascii_lowercase())).find(|b| *b > 0.0)).unwrap_or(0.0);
    let (power, mut per_jump) = model::drive_numbers(&fsd);
    // engineered to burn more (or less) per jump: the Loadout says so
    let engineered = modules.and_then(|m| m.iter().find(|m| m.get("Slot").and_then(Value::as_str) == Some("FrameShiftDrive")))
        .and_then(|m| m.pointer("/Engineering/Modifiers")).and_then(Value::as_array)
        .and_then(|a| a.iter().find(|x| x.get("Label").and_then(Value::as_str).is_some_and(|l| l.eq_ignore_ascii_case("MaxFuelPerJump"))))
        .and_then(|x| x.get("Value")).and_then(Value::as_f64);
    if let Some(m) = engineered {
        per_jump = m;
    }
    let drive = model::Drive { max_range: f("MaxJumpRange"), unladen: f("UnladenMass"), booster, power, per_jump };
    let mut ship = Ship { kind: v.get("Ship").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase(), range: 0.0, mult, fuel_cap: cap, cargo, drive, reserve_tank: reserve, drive_item: fsd, engineered_per_jump: engineered.is_some() };
    ship.work_out_range();
    ship
}

impl Ship {
    /// The range with a full tank and the cargo aboard, whole light years (rounded down).
    fn work_out_range(&mut self) {
        let d = self.drive;
        self.range = if d.known() && self.fuel_cap > 0.0 {
            d.reach(self.fuel_cap, self.cargo).floor()
        } else if d.max_range > d.booster && d.unladen > 0.0 {
            // the drive's most fuel per jump is not known yet: taken on the careful side
            let jump_fuel = self.fuel_cap.min(10.0);
            ((d.max_range - d.booster) * (d.unladen + jump_fuel) / (d.unladen + self.fuel_cap + self.reserve_tank + self.cargo) + d.booster).floor()
        } else {
            0.0
        };
    }
}

/// The ship is somewhere new: which stop is next now? True when it moved on.
fn arrive(st: &mut State) -> bool {
    let Some(r) = st.route.as_mut() else { return false };
    let (id, name) = (st.id64, st.system.to_lowercase());
    // from the stop it was heading to onwards (skipping ahead counts), else a stop already passed (went back)
    let is_here = |s: &Stop| if s.id64 != 0 { s.id64 == id } else { s.name.to_lowercase() == name };
    let found = r.stops.iter().enumerate().skip(r.next).find(|(_, s)| is_here(s)).map(|(i, _)| i);
    match found {
        Some(i) if i + 1 != r.next => {
            r.next = i + 1;
            true
        }
        _ => false,
    }
}

/// The NavRoute file is written a moment after its Journal line: a short wait, then read, on a thread of its own.
fn read_plotted_soon() {
    std::thread::spawn(|| {
        for wait in [250u64, 750, 2000] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            if read_plotted() {
                return;
            }
        }
    });
}

fn read_plotted() -> bool {
    let Some(folder) = crate::journal::saved_games() else { return true };
    let path = folder.join("NavRoute.json");
    if std::fs::metadata(&path).map(|m| m.len() > 4_000_000).unwrap_or(true) {
        return false;
    }
    let Ok(text) = std::fs::read_to_string(&path) else { return false };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return false };
    let hops: Vec<Hop> = v.get("Route").and_then(Value::as_array).into_iter().flatten().filter_map(|h| {
        Some(Hop {
            id64: h.get("SystemAddress").and_then(Value::as_u64)?,
            class: h.get("StarClass").and_then(Value::as_str).unwrap_or("").to_string(),
        })
    }).collect();
    if hops.is_empty() {
        return false;
    }
    if let Ok(mut g) = STATE.lock() {
        if let Some(st) = g.as_mut() {
            if st.class.is_empty() {
                if let Some(h) = hops.iter().find(|h| h.id64 == st.id64) {
                    st.class = h.class.clone();
                }
            }
            st.plotted = hops;
        }
    }
    changed();
    true
}

/// The hops still ahead in the game's plotted route (nothing when the ship is not on it).
pub fn hops_ahead(st: &State) -> Vec<Hop> {
    match st.plotted.iter().position(|h| h.id64 == st.id64) {
        Some(i) => st.plotted[i + 1..].to_vec(),
        None => Vec::new(),
    }
}

/// One jump of `ly` made at `at` (Journal time, seconds). The time since the jump before counts, unless it was a break.
fn lap(st: &mut State, at: Option<f64>, ly: Option<f64>) {
    if let (Some(before), Some(at), Some(ly)) = (st.jumped_at, at, ly) {
        let secs = at - before;
        if secs > 0.0 && secs <= SPEED_BREAK_S {
            st.laps.push((secs, ly));
            if st.laps.len() > SPEED_JUMPS {
                st.laps.remove(0);
            }
        }
    }
    st.jumped_at = at;
}

/// (jumps an hour, light years an hour) over the last timed jumps, once there are enough of them.
pub fn speed(st: &State) -> Option<(f64, f64)> {
    if st.laps.len() < SPEED_MIN {
        return None;
    }
    let (secs, ly) = st.laps.iter().fold((0.0, 0.0), |a, l| (a.0 + l.0, a.1 + l.1));
    Some((st.laps.len() as f64 * 3600.0 / secs, ly * 3600.0 / secs))
}

/// What the fuel says before the next jump: (percent of the tank, jumps to the next fuel star in the plotted route, warning key).
pub fn fuel_view(st: &State) -> (Option<f64>, Option<usize>, Option<&'static str>) {
    let pct = st.fuel.filter(|_| st.ship.fuel_cap > 0.0).map(|f| (f / st.ship.fuel_cap * 100.0).clamp(0.0, 100.0));
    let ahead = hops_ahead(st);
    let next_scoop = ahead.iter().position(|h| scoopable(&h.class)).map(|i| i + 1);
    let per_jump = st.used.iter().cloned().fold(0.0f64, f64::max);
    let can = st.fuel.filter(|_| per_jump > 0.0).map(|f| (f / per_jump).floor() as usize);
    let here = scoopable(&st.class);
    let mut warn = None;
    if let (Some(can), false) = (can, ahead.is_empty()) {
        // the next fuel star must be within reach of the tank; with none plotted, the whole stretch must be
        let need = next_scoop.unwrap_or(ahead.len() + 1);
        if need > can {
            warn = Some(if here { "sl.warn.here" } else { "sl.warn.stop" });
        }
    }
    // the player's level, and never later than one full jump's worth of fuel
    let low = st.fuel.is_some_and(|f| st.ship.fuel_cap > 0.0 && f < reserve(st.ship.fuel_cap, st.ship.drive.per_jump.max(per_jump)));
    if warn.is_none() && low {
        warn = Some(if here { "sl.warn.lowhere" } else { "sl.warn.low" });
    }
    (pct, next_scoop, warn)
}

fn nice(n: f64) -> String {
    let s = format!("{}", n.round() as i64);
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The card over the game (hud/pieces.rs draws it). `sample`: made-up data while the window is placed or previewed.
pub fn card(tr: &crate::i18n::I18n, sample: bool) -> Option<Value> {
    let tx = |k: &str, v: &[(&str, String)]| crate::dbcard::tx(tr, k, v);
    if sample {
        return Some(json!({
            "title": "SLINGSHOT", "fit": true, "badge": [tx("sl.neutron", &[]), "green"],
            "head": "Blae Drye OD-Z d1-16", "head2": format!("{} · {}", tx("sl.jumps", &[("n", "5".into())]), tx("sl.ly", &[("ly", "739".into())])),
            "line": tx("sl.copied", &[]), "lineTone": "green",
            "strip": [["K", "fuel"], ["M", "fuel"], ["T", "no"], ["F", "fuel"], ["N", "ns"]], "legend": [tx("sl.leg.fuel", &[]), tx("sl.leg.no", &[]), tx("sl.leg.ns", &[])],
            "tiles": [[tx("sl.lyh", &[]), "25,400"], [tx("sl.jph", &[]), "83"]],
            "note": tx("sl.progress", &[("n", "10".into()), ("of", "48".into()), ("ly", "17,988".into())]),
        }));
    }
    let g = STATE.lock().ok()?;
    card_of(tr, g.as_ref()?)
}

/// The card of a flight as it stands.
fn card_of(tr: &crate::i18n::I18n, st: &State) -> Option<Value> {
    let tx = |k: &str, v: &[(&str, String)]| crate::dbcard::tx(tr, k, v);
    let r = st.route.as_ref()?;
    if r.next >= r.stops.len() {
        if !armed() {
            return None;
        }
        let dest = r.stops.last().map(|s| s.name.clone()).unwrap_or_default();
        let mut card = json!({"title": "SLINGSHOT", "badge": [tx("sl.arrived", &[]), "green"], "head": dest, "note": tx("sl.arrived.note", &[])});
        // the run that just ended here: its time
        if let Some(run) = st.runs.first().filter(|x| x.done() && now_s() - x.end < ARRIVED_S as f64 * 2.0) {
            card["head2"] = json!(tx("sl.run.time", &[("t", speedrun::clock(run.time(run.end)))]));
        }
        return Some(card);
    }
    let planned = &r.stops[r.next];
    let reach = via::reach(&st.ship, st.fuel, if r.mult > 0.0 { r.mult } else { st.ship.mult });
    let before = r.next.checked_sub(1).and_then(|i| r.stops.get(i));
    let star = st.boost > 0.0 || st.id64 != 0 && (st.at_star == st.id64 || before.is_some_and(|s| s.neutron && s.id64 == st.id64));
    let on_way = via::active(st.via.as_ref(), st.id64, Some(planned));
    // the stop as it is from here: a system to target on the way takes its place; away from where the leg starts it is measured anew
    let mut shown = planned.clone();
    let mut then = None;
    if let Some(v) = on_way {
        shown = Stop { name: v.name.clone(), id64: v.id64, pos: Some(v.pos), jumps: 1, dist: st.pos.map_or(0.0, |p| route::dist(p, v.pos)), neutron: false, fill: 0.0 };
        then = planned.pos.zip(reach).map(|(to, (plain, _))| (via::plain_jumps(v.pos, to, plain), route::dist(v.pos, to)));
    } else if let (Some(p), Some(to), Some((plain, boost))) = (st.pos, planned.pos, reach) {
        if before.and_then(|s| s.pos).or(r.from_pos).is_some_and(|o| route::dist(o, p) > 1.0) {
            shown.dist = route::dist(p, to);
            shown.jumps = route::jumps_for(shown.dist, if star { boost } else { plain }, plain * route::STRAIGHT);
        }
    }
    // (the count on the card never says something else than the line under it)
    if let (Some(d), Some((plain, boost))) = (st.pos.zip(shown.pos).map(|(a, b)| route::dist(a, b)), reach) {
        match via::aim(Some(d), shown.jumps, reach, st.boost > 0.0, star) {
            via::Aim::Jump | via::Aim::Supercharge => shown.jumps = 1,
            _ if shown.jumps < 2 => shown.jumps = route::jumps_for(d, if star { boost } else { plain }, plain * route::STRAIGHT).max(2),
            _ => {}
        }
    }
    let stop = &shown;
    let left_ly: f64 = stop.dist + then.map_or(0.0, |(_, ly)| ly) + r.stops[r.next + 1..].iter().map(|s| s.dist).sum::<f64>();
    let ahead = hops_ahead(st);
    let plotted_to = ahead.last().map(|h| h.id64);
    let wrong = !ahead.is_empty() && stop.id64 != 0 && plotted_to != Some(stop.id64);
    let (_, next_scoop, warn) = fuel_view(st);
    let (lyh, jph) = match speed(st) {
        Some((jumps, ly)) => (nice((ly / 100.0).round() * 100.0), nice(jumps)),
        None => ("—".to_string(), "—".to_string()),
    };
    let many = |n: usize, one: &str, more: &str| if n == 1 { tx(one, &[]) } else { tx(more, &[("n", n.to_string())]) };
    let mut head2 = many(stop.jumps as usize, "sl.jumps1", "sl.jumps");
    if stop.dist > 0.0 {
        head2 = format!("{head2} · {}", tx("sl.ly", &[("ly", nice(stop.dist))]));
    }
    if !ahead.is_empty() && !wrong {
        head2 = many(ahead.len(), "sl.togo1", "sl.togo");
    }
    // (at full reach the galaxy map may not plot the jump, but it can be targeted)
    let targeted = stop.id64 != 0 && st.target == stop.id64;
    // "jump" only when the ship can; supercharged, a plot of several jumps would throw the supercharge away
    let aim = via::aim(st.pos.zip(stop.pos).map(|(a, b)| route::dist(a, b)), stop.jumps, reach, st.boost > 0.0, star);
    let (line, tone) = if wrong {
        ("sl.wrong", "amber")
    } else if st.boost > 0.0 && ahead.len() > 1 && aim == via::Aim::Jump {
        ("sl.noplot", "amber")
    } else if aim == via::Aim::Aside {
        ("sl.far.boost", "amber")
    } else if !ahead.is_empty() {
        ("sl.plotted", "green")
    } else if targeted {
        match aim {
            via::Aim::Supercharge => ("sl.sc.first", "amber"),
            via::Aim::Plot => ("sl.far", "amber"),
            _ => ("sl.targeted", "green"),
        }
    } else if st.copied == stop.name {
        (if on_way.is_some() { "sl.via.copied" } else { "sl.copied" }, "green")
    } else {
        ("sl.notcopied", "")
    };
    let last = r.next + 1 == r.stops.len();
    let mut card = json!({
        "title": "SLINGSHOT", "fit": true,
        "badge": [tx(if on_way.is_some() { "sl.via" } else if last { "sl.dest" } else if stop.fill > 0.0 { "sl.fuelstop" } else if stop.neutron { "sl.neutron" } else { "sl.stop" }, &[]), if stop.neutron { "green" } else { "amber" }],
        "head": stop.name,
        "head2": head2,
        "line": tx(line, &[]),
        "lineTone": tone,
        "tiles": [[tx("sl.lyh", &[]), lyh], [tx("sl.jph", &[]), jph]],
    });
    if let Some((n, _)) = then {
        card["then"] = json!(tx(if n == 1 { "sl.via.then1" } else { "sl.via.then" }, &[("n", n.to_string()), ("name", planned.name.clone())]));
    }
    if !ahead.is_empty() {
        let kind = |c: &str| if scoopable(c) { "fuel" } else if c.starts_with('N') { "ns" } else { "no" };
        card["strip"] = json!(ahead.iter().map(|h| json!([h.class, kind(&h.class)])).collect::<Vec<_>>());
        card["legend"] = json!([tx("sl.leg.fuel", &[]), tx("sl.leg.no", &[]), tx("sl.leg.ns", &[])]);
    }
    // filling up here: how far. Otherwise that the next stop is for fuel, or what the fuel says.
    let filling = st.scoop_to.filter(|f| st.fuel.is_some_and(|now| now < f - 1.0));
    if let Some(f) = filling {
        let pct = if st.ship.fuel_cap > 0.0 { f / st.ship.fuel_cap * 100.0 } else { 0.0 };
        card["warn"] = json!(tx("sl.fill", &[("t", nice(f)), ("p", nice(pct))]));
    } else if planned.fill > 0.0 && !last {
        card["warn"] = json!(tx("sl.fuelnext", &[]));
    } else if let Some(w) = warn {
        card["warn"] = json!(tx(w, &[("n", next_scoop.map(|n| n.to_string()).unwrap_or_default())]));
    }
    let mut note = tx("sl.progress", &[("n", (r.next + 1).to_string()), ("of", r.stops.len().to_string()), ("ly", nice(left_ly))]);
    if st.supercharges > 0 {
        note = format!("{note} · {}", tx(if st.supercharges >= DRIVE_CHECK { "sl.sc.check" } else { "sl.sc" }, &[("n", st.supercharges.to_string())]));
    }
    card["note"] = json!(note);
    if let Some(run) = st.run.as_ref() {
        // the clock first among the numbers; before the start, what starts it
        let mut tiles = vec![json!([tx("sl.run.clock", &[]), speedrun::clock(run.time(now_s())), run.running()])]; // (true: it ticks, see live.rs)
        tiles.extend(card["tiles"].as_array().cloned().unwrap_or_default());
        card["tiles"] = json!(tiles);
    }
    Some(card)
}

/// The script the app puts into its own map window (the route view), and the galaxy's dots for it.
pub const MAP_JS: &str = include_str!("mapview.js");

pub fn map_dots() -> Option<String> {
    let p = index::dots_path(&index_path()?);
    let bytes = std::fs::read(p).ok().filter(|b| b.len() < 1_000_000)?;
    Some(base64(&bytes))
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// The map window shows the route (the page's button): the next hand-over opens the view.
pub fn show_on_map() {
    SHOW_MAP.store(true, Relaxed);
    REV.fetch_add(1, Relaxed);
}

/// What the route view needs, when it moved since `seen`: (the new number, open it now, the route as JSON; "null" for none).
pub fn map_view(seen: u64, tr: &crate::i18n::I18n) -> Option<(u64, bool, String)> {
    let rev = REV.load(Relaxed);
    if rev == seen {
        return None;
    }
    let open = SHOW_MAP.swap(false, Relaxed);
    let v = STATE.lock().ok().and_then(|g| g.as_ref().map(|st| map_json(st, tr))).unwrap_or(Value::Null);
    Some((rev, open, v.to_string()))
}

/// The same without a `seen`, for the map of a second screen (second/).
pub fn map_now(tr: &crate::i18n::I18n) -> String { STATE.lock().ok().and_then(|g| g.as_ref().map(|st| map_json(st, tr))).unwrap_or(Value::Null).to_string() }
pub fn rev() -> u64 { REV.load(Relaxed) }
/// "Show on the Map" was pressed since the last look.
pub fn map_wanted() -> bool { SHOW_MAP.swap(false, Relaxed) }

fn map_json(st: &State, tr: &crate::i18n::I18n) -> Value {
    let tx = |k: &str, v: &[(&str, String)]| crate::dbcard::tx(tr, k, v);
    let Some(r) = st.route.as_ref() else { return Value::Null };
    // only a route whose stops have a place can be drawn (a CSV file has none)
    if r.stops.iter().any(|s| s.pos.is_none()) {
        return Value::Null;
    }
    let jumps = |n: u32| if n == 1 { tx("sl.jumps1", &[]) } else { tx("sl.jumps", &[("n", n.to_string())]) };
    let at = |p: [f64; 3], n: &str| json!({"x": p[0], "z": p[2], "n": n});
    let stops: Vec<Value> = r.stops.iter().map(|s| {
        let p = s.pos.unwrap_or_default();
        json!({"x": p[0], "z": p[2], "n": s.name, "j": s.jumps, "jt": jumps(s.jumps), "nt": s.neutron})
    }).collect();
    let next = r.stops.get(r.next);
    let left_ly: f64 = r.stops.iter().skip(r.next).map(|s| s.dist).sum();
    let dest = r.stops.last().map(|s| s.name.as_str()).unwrap_or("");
    json!({
        "id": format!("{}>{}:{}", r.from, dest, r.stops.len()),
        "stops": stops, "next": r.next,
        "from": r.from_pos.map(|p| at(p, &r.from)),
        "here": st.pos.map(|p| at(p, &st.system)),
        "title": next.map(|s| s.name.clone()).unwrap_or_else(|| tx("sl.arrived", &[])),
        "sub": next.map(|_| tx("sl.progress", &[("n", (r.next + 1).to_string()), ("of", r.stops.len().to_string()), ("ly", nice(left_ly))])).unwrap_or_else(|| dest.to_string()),
        "sub2": format!("{} → {}", r.from, dest),
        "t": {"open": tx("sl.map.open", &[]), "near": tx("sl.map.near", &[]), "fit": tx("sl.map.fit", &[]), "close": tx("sl.map.close", &[]), "hint": tx("sl.map.hint", &[])},
        "unit": tx("sl.ly", &[("ly", String::new())]).trim(),
        "tip": {"open": tx("sl.map.tip.open", &[]), "near": tx("sl.map.tip.near", &[]), "fit": tx("sl.map.tip.fit", &[]), "close": tx("sl.map.tip.close", &[])},
    })
}

/// Everything the Slingshot page shows.
pub fn view() -> Value {
    let data = data_view();
    let Ok(g) = STATE.lock() else { return json!({"data": data}) };
    let Some(st) = g.as_ref() else { return json!({"data": data}) };
    let route = st.route.as_ref().map(|r| {
        json!({
            "from": r.from, "next": r.next,
            "jumps": r.stops.iter().map(|s| s.jumps as u64).sum::<u64>(),
            "left_jumps": r.stops.iter().skip(r.next).map(|s| s.jumps as u64).sum::<u64>(),
            "left_ly": r.stops.iter().skip(r.next).map(|s| s.dist).sum::<f64>(),
            "stops": r.stops.iter().map(|s| json!({"name": s.name, "jumps": s.jumps, "dist": s.dist, "neutron": s.neutron, "fill": s.fill})).collect::<Vec<_>>(),
        })
    });
    let (pct, next_scoop, warn) = fuel_view(st);
    // a system on the way to the next stop (via.rs): the clipboard holds it, so the page has to say so
    let on_way = st.route.as_ref().and_then(|r| {
        let next = r.stops.get(r.next)?;
        let v = via::active(st.via.as_ref(), st.id64, Some(next))?;
        let reach = via::reach(&st.ship, st.fuel, if r.mult > 0.0 { r.mult } else { st.ship.mult });
        let jumps = next.pos.zip(reach).map(|(to, (plain, _))| via::plain_jumps(v.pos, to, plain));
        Some(json!({"name": v.name, "jumps": jumps, "to": next.name}))
    });
    json!({
        "data": data,
        "via": on_way,
        "ship": {"kind": st.ship.kind, "range": st.ship.range, "mult": st.ship.mult, "live": st.ship.drive.known()},
        "fuel_pct": WARN_PCT.load(Relaxed), "find_fuel": FIND_FUEL.load(Relaxed),
        "here": st.system,
        "route": route,
        "copied": st.copied,
        "fuel": pct, "next_scoop": next_scoop, "warn": warn,
        "supercharges": st.supercharges,
        "card": CARD_ON.load(Relaxed),
        "run": st.run.as_ref().map(|r| json!({"from": r.from, "to": r.to, "start": r.start, "time": r.time(now_s()), "from_dock": r.from_dock, "jumps": r.jumps, "flown": r.flown})),
        "runs": st.runs.iter().take(20).map(|r| json!({"day": speedrun::day(r.start), "from": r.from, "to": r.to, "time": speedrun::clock(r.time(r.end)), "jumps": r.jumps, "flown": r.flown})).collect::<Vec<_>>(),
        "card_name": CARD_NAME.load(Relaxed),
        "saved": SAVED.lock().ok().and_then(|s| s.clone()),
        "on_map": st.route.as_ref().is_some_and(|r| r.stops.iter().all(|s| s.pos.is_some())),
    })
}

fn data_view() -> Value {
    let Some(path) = index_path() else { return json!({"have": false}) };
    let busy = BUSY.lock().ok().and_then(|b| b.clone());
    let meta = std::fs::metadata(&path).ok();
    let date = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
    let stars = index::stars_in(&path);
    json!({
        "have": stars.is_some(), "stars": stars, "bytes": meta.map(|m| m.len()), "date": date,
        "busy": busy, "done": DONE_BYTES.load(Relaxed), "total": TOTAL_BYTES.load(Relaxed),
        "error": LAST_ERROR.lock().ok().map(|e| e.clone()).unwrap_or_default(),
    })
}

/// "download" or "pack" while the star list is being made
static BUSY: Mutex<Option<String>> = Mutex::new(None);
static LAST_ERROR: Mutex<String> = Mutex::new(String::new());

/// Downloads Spansh's neutron star file and packs it (a thread of its own, below normal priority).
pub fn fetch_data() -> bool {
    {
        let Ok(mut b) = BUSY.lock() else { return false };
        if b.is_some() {
            return false;
        }
        *b = Some("download".into());
    }
    STOP.store(false, Relaxed);
    DONE_BYTES.store(0, Relaxed);
    TOTAL_BYTES.store(0, Relaxed);
    if let Ok(mut e) = LAST_ERROR.lock() {
        e.clear();
    }
    std::thread::spawn(|| {
        unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        let r = fetch_now();
        if let Err(e) = r {
            crate::store::log(&format!("slingshot: star list: {e}"));
            if let Ok(mut l) = LAST_ERROR.lock() {
                if !STOP.load(Relaxed) {
                    *l = e;
                }
            }
        }
        if let Ok(mut b) = BUSY.lock() {
            *b = None;
        }
        changed();
    });
    true
}

pub fn stop_fetch() {
    STOP.store(true, Relaxed);
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(15)).timeout_read(std::time::Duration::from_secs(60)).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build()
}

fn fetch_now() -> Result<(), String> {
    use std::io::{Read, Write};
    let idx = index_path().ok_or("no data folder")?;
    let folder = idx.parent().ok_or("no data folder")?.to_path_buf();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let part = folder.join("neutron.json.gz.part");
    // (the file is already packed: asked for as it is, so its length and its bytes are the server's own)
    let resp = agent().get(DUMP_URL).set("Accept-Encoding", "identity").call().map_err(|e| match e {
        ureq::Error::Status(c, _) => format!("Spansh answered with status {c}"),
        _ => "Spansh could not be reached".to_string(),
    })?;
    let total: u64 = resp.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if total > MAX_DUMP {
        return Err("the star file is far bigger than expected".into());
    }
    TOTAL_BYTES.store(total, Relaxed);
    let result = (|| -> Result<(), String> {
        let mut r = resp.into_reader().take(MAX_DUMP);
        let mut w = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        let mut told = std::time::Instant::now();
        loop {
            if STOP.load(Relaxed) {
                return Err("stopped".into());
            }
            let n = r.read(&mut buf).map_err(|_| "the download broke off".to_string())?;
            if n == 0 {
                break;
            }
            w.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            DONE_BYTES.store(done, Relaxed);
            if told.elapsed().as_millis() > 500 {
                told = std::time::Instant::now();
                changed();
            }
        }
        if total > 0 && done != total {
            return Err("the download broke off".into());
        }
        drop(w);
        if let Ok(mut b) = BUSY.lock() {
            *b = Some("pack".into());
        }
        DONE_BYTES.store(0, Relaxed);
        changed();
        let mut told = std::time::Instant::now();
        let built = index::build(&part, &idx, |read| {
            DONE_BYTES.store(read, Relaxed);
            if told.elapsed().as_millis() > 500 {
                told = std::time::Instant::now();
                changed();
            }
            !STOP.load(Relaxed)
        })?;
        crate::store::log(&format!("slingshot: star list ready: {} neutron stars ({} names kept as text), {} bytes", built.stars, built.as_text, built.bytes));
        Ok(())
    })();
    // (our own download, not the player's file: removed whether it worked or not)
    let _ = std::fs::remove_file(&part);
    result
}

/// What was typed, as a name to ask for (None: not one).
fn clean_name(text: &str) -> Option<String> {
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty() && name.len() <= 60 && !name.chars().any(|c| c.is_control())).then_some(name)
}

/// The game's usual capitals for a typed name: "col 285 sector vr-e b27-1" is "Col 285 Sector VR-E b27-1".
pub fn usual_spelling(name: &str) -> String {
    name.split(' ')
        .map(|w| {
            let low = w.to_ascii_lowercase();
            let b = low.as_bytes();
            if b.len() == 4 && b[2] == b'-' && [b[0], b[1], b[3]].iter().all(u8::is_ascii_alphabetic) {
                low.to_ascii_uppercase() // (the letters of a sector's cube: PT-O)
            } else if b.len() >= 2 && (b'a'..=b'h').contains(&b[0]) && b[1..].iter().all(|c| c.is_ascii_digit() || *c == b'-') {
                low // (the mass letter and its numbers: d7-10)
            } else if matches!(low.as_str(), "hip" | "hd" | "hr" | "lhs" | "ltt" | "lp" | "ngc" | "gd" | "nltt" | "tyc" | "wise") {
                low.to_ascii_uppercase() // (a star catalogue)
            } else {
                let mut c = low.chars();
                c.next().map(|first| first.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn answer(r: Result<ureq::Response, ureq::Error>) -> Result<Value, String> {
    let resp = r.map_err(|_| "sl.err.net".to_string())?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(resp.into_reader(), 4_000_000), &mut text).map_err(|_| "sl.err.net".to_string())?;
    serde_json::from_str(&text).map_err(|_| "sl.err.net".to_string())
}

/// Spansh's name list, the one behind its own search boxes: it does not mind capitals and says where each system is.
fn names_like(text: &str) -> Result<Value, String> {
    let quick = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(8)).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build();
    answer(quick.get(NAMES_URL).query("q", text).call())
}

/// Where a system is, by its name: Spansh's public search (only the name goes out). The exact search minds capitals ("SOL" finds
/// nothing), so the usual spelling goes with what was typed, and the name list is asked when neither is found.
fn find_system(name: &str) -> Result<(String, u64, [f64; 3]), String> {
    let name = clean_name(name).ok_or("sl.err.name")?;
    let mut ask = vec![name.clone()];
    let usual = usual_spelling(&name);
    if usual != name {
        ask.push(usual);
    }
    let body = json!({"filters": {"name": {"value": ask}}, "size": 10, "page": 0});
    let found = answer(agent().post(SEARCH_URL).set("Content-Type", "application/json").send_string(&body.to_string()))?;
    if let Some(s) = pick_system(&found, &name) {
        return Ok(s);
    }
    pick_system(&names_like(&name)?, &name).ok_or_else(|| "sl.err.unknown".to_string())
}

/// the result whose name is the asked one, capitals aside (both answers also give names that only look alike)
pub fn pick_system(v: &Value, name: &str) -> Option<(String, u64, [f64; 3])> {
    v.get("results").or_else(|| v.get("min_max"))?.as_array()?.iter().find_map(|r| {
        let n = r.get("name")?.as_str()?;
        if !n.eq_ignore_ascii_case(name) {
            return None;
        }
        Some((n.to_string(), r.get("id64")?.as_u64()?, [r.get("x")?.as_f64()?, r.get("y")?.as_f64()?, r.get("z")?.as_f64()?]))
    })
}

/// Names to offer under the destination box for what is typed there (from 3 letters on), the closest first.
pub fn names(text: &str) -> Vec<String> {
    let Some(text) = clean_name(text).filter(|t| t.chars().count() >= 3) else { return Vec::new() };
    names_like(&text).map(|v| rank_names(&v, &text)).unwrap_or_default()
}

/// The name itself first, then those that begin with it, then those that hold it, then the rest as they came: 8 of them.
pub fn rank_names(v: &Value, text: &str) -> Vec<String> {
    let low = text.to_lowercase();
    let mut out: Vec<String> = v.get("values").and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
    out.sort_by_key(|n| {
        let n = n.to_lowercase();
        if n == low { 0 } else if n.starts_with(&low) { 1 } else if n.contains(&low) { 2 } else { 3 }
    });
    out.truncate(8);
    out
}

static PLANNING: AtomicBool = AtomicBool::new(false);

/// Plans a route from where the ship is to `dest` and copies the first stop.
pub fn plan(dest: &str, range: f64, mult: f64) -> Result<(), String> {
    if PLANNING.swap(true, Relaxed) {
        return Err("sl.err.busy".into());
    }
    let r = plan_now(dest, range, mult);
    PLANNING.store(false, Relaxed);
    r
}

fn plan_now(dest: &str, range: f64, mult: f64) -> Result<(), String> {
    let (from, pos, id64) = {
        let g = STATE.lock().map_err(|_| "sl.err.busy")?;
        let st = g.as_ref().ok_or("sl.err.busy")?;
        (st.system.clone(), st.pos.ok_or("sl.err.where")?, st.id64)
    };
    let path = index_path().ok_or("sl.err.data")?;
    let mut ix = index::Index::open(&path).map_err(|_| "sl.err.data")?;
    let (name, goal_id, goal) = find_system(dest)?;
    if route::dist(pos, goal) < 1.0 {
        return Err("sl.err.here".into());
    }
    // at a neutron star already: the first jump can be supercharged
    let start_boost = ix.has(pos, id64).unwrap_or(false);
    let found = route::plan(&mut ix, &route::Ask { start: pos, start_boost, goal, range, mult, later: Vec::new(), beat: 0 }, || true).map_err(|e| if e == "range" { "sl.err.range".to_string() } else { "sl.err.route".to_string() })?;
    let n = found.legs.len();
    let stops: Vec<Stop> = found.legs.iter().enumerate().map(|(i, l)| match &l.star {
        Some(s) => Stop { name: ix.name(s.name), id64: s.id64, pos: Some(l.pos), jumps: l.jumps, dist: l.dist, neutron: true, fill: 0.0 },
        None => Stop { name: name.clone(), id64: goal_id, pos: Some(l.pos), jumps: l.jumps, dist: l.dist, neutron: ix.has(l.pos, goal_id).unwrap_or(false) && i + 1 == n, fill: 0.0 },
    }).collect();
    install(Route { from, from_pos: Some(pos), stops, next: 0, range, mult })
}

/// A new route takes over: saved, its first stop copied.
fn install(mut r: Route) -> Result<(), String> {
    who_asks();
    let mut g = STATE.lock().map_err(|_| "sl.err.busy")?;
    let st = g.as_mut().ok_or("sl.err.busy")?;
    // a route that begins with where the ship is (a file's first line) starts after it
    while r.next < r.stops.len() && (r.stops[r.next].id64 != 0 && r.stops[r.next].id64 == st.id64 || r.stops[r.next].name.eq_ignore_ascii_case(&st.system)) {
        r.next += 1;
    }
    st.route = Some(r);
    DONE_AT.store(0, Relaxed);
    save(st);
    arm_run(st);
    set_armed(st);
    let copy = wanted(st);
    drop(g);
    put(copy);
    changed();
    // (the tank may be low already, or lighter than planned for)
    look_soon(false);
    Ok(())
}

/// Spansh's neutron route as downloaded from the site (CSV or JSON).
pub fn parse_file(text: &str) -> Option<Route> {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    let mut stops = Vec::new();
    if t.starts_with('{') {
        let v: Value = serde_json::from_str(t).ok()?;
        for s in v.pointer("/result/system_jumps")?.as_array()? {
            let pos = match (s.get("x").and_then(Value::as_f64), s.get("y").and_then(Value::as_f64), s.get("z").and_then(Value::as_f64)) {
                (Some(x), Some(y), Some(z)) => Some([x, y, z]),
                _ => None,
            };
            stops.push(Stop {
                name: s.get("system")?.as_str()?.to_string(),
                id64: s.get("id64").and_then(Value::as_u64).unwrap_or(0),
                pos,
                jumps: s.get("jumps").and_then(Value::as_u64).unwrap_or(0) as u32,
                dist: s.get("distance_jumped").and_then(Value::as_f64).unwrap_or(0.0),
                neutron: s.get("neutron_star").and_then(Value::as_bool).unwrap_or(false),
                fill: 0.0,
            });
        }
    } else {
        let mut lines = t.lines();
        let head: Vec<String> = csv_cells(lines.next()?).iter().map(|c| c.to_ascii_lowercase()).collect();
        let col = |n: &str| head.iter().position(|h| h == n);
        let name = col("system name")?;
        let (dist, neutron, jumps) = (col("distance to arrival"), col("neutron star"), col("jumps"));
        for line in lines {
            let c = csv_cells(line);
            let Some(n) = c.get(name).filter(|n| !n.is_empty()) else { continue };
            let get = |i: Option<usize>| i.and_then(|i| c.get(i)).map(String::as_str).unwrap_or("");
            stops.push(Stop {
                name: n.clone(),
                id64: 0,
                pos: None,
                jumps: get(jumps).parse().unwrap_or(0),
                dist: get(dist).parse().unwrap_or(0.0),
                neutron: get(neutron).eq_ignore_ascii_case("yes"),
                fill: 0.0,
            });
        }
    }
    if stops.len() < 2 || stops.len() > 20_000 || stops.iter().any(|s| s.name.is_empty() || s.name.len() > 80 || s.name.chars().any(|c| c.is_control())) {
        return None;
    }
    let (from, from_pos) = (stops[0].name.clone(), stops[0].pos);
    Some(Route { from, from_pos, stops, next: 1, range: 0.0, mult: 0.0 })
}

fn csv_cells(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    out.push(cell);
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// A route file the player chose on the page (its text).
pub fn import(text: &str) -> Result<(), String> {
    if text.len() > 8_000_000 {
        return Err("sl.err.file".into());
    }
    install(parse_file(text).ok_or("sl.err.file")?)
}

/// The page's settings, as saved.
pub fn setting_loaded(pct: Option<u64>, find: Option<bool>, name: Option<bool>) {
    WARN_PCT.store(pct.unwrap_or(FUEL_PCT).clamp(5, 50), Relaxed);
    FIND_FUEL.store(find.unwrap_or(true), Relaxed);
    CARD_NAME.store(name.unwrap_or(false), Relaxed);
}

/// "fuel_pct", "find_fuel" or "card_name" (1 or 0), from the page: kept in the app's settings.
pub fn setting(key: &str, value: u64) {
    match key {
        "fuel_pct" => {
            let v = value.clamp(5, 50);
            WARN_PCT.store(v, Relaxed);
            crate::store::set(&[("slingshot_fuel_pct", json!(v))]);
        }
        "find_fuel" => {
            FIND_FUEL.store(value != 0, Relaxed);
            crate::store::set(&[("slingshot_find_fuel", json!(value != 0))]);
        }
        "card_name" => {
            CARD_NAME.store(value != 0, Relaxed);
            crate::store::set(&[("slingshot_card_name", json!(value != 0))]);
        }
        _ => return,
    }
    look_soon(false);
    changed();
}

/// "copy", "skip", "back" or "clear" (the page's buttons and the two keys).
pub fn action(what: &str) {
    if what != "sc_reset" { who_asks(); }
    let Ok(mut g) = STATE.lock() else { return };
    let Some(st) = g.as_mut() else { return };
    let len = st.route.as_ref().map(|r| r.stops.len()).unwrap_or(0);
    let mut copy = None;
    match what {
        "copy" => copy = wanted(st),
        "skip" | "back" => {
            if let Some(r) = st.route.as_mut() {
                r.next = if what == "skip" { (r.next + 1).min(len) } else { r.next.saturating_sub(1) };
                copy = wanted(st);
                save(st);
            }
        }
        "clear" => {
            st.route = None;
            st.copied.clear();
            save(st);
            if st.run.take().is_some() {
                save_runs(st); // (no route, nothing to time)
            }
        }
        "sc_reset" => {
            st.supercharges = 0;
            save(st);
        }
        _ => {}
    }
    set_armed(st);
    drop(g);
    put(copy);
    changed();
    // (the stop skipped to may be beyond the jump from here: a system on the way is asked for)
    if matches!(what, "skip" | "back") {
        std::thread::spawn(|| {
            if find_via() {
                put(next_name());
                changed();
            }
        });
    }
}

#[cfg(test)]
mod tests;
