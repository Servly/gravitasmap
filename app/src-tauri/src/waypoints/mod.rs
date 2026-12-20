//! WAYPOINTS (app 0.9.85): saved places on landable bodies (system, body, a note you type, latitude, longitude), the live position from
//! the game's Status.json (read only), and the guide: which place the compass points at.
//! geo.rs the maths and the reading of a typed position, list.rs the list and its file, card.rs the two windows' card models.
//! What the game wrote is what is KEPT (the trail, Save Here, the observed step: `raw`). The game writes Status.json only every 1 to 3 seconds in
//! flight, so what the windows SHOW between two writes is an estimate that glides to the next real one (est.rs, `fix`), unless Smooth Motion is
//! off (Burak, 15 Dec: the compass was far too slow). The compass says how old the reading is and what step the game takes (`step_m`).
pub mod alt;
pub mod card;
pub mod est;
pub mod geo;
pub mod list;
pub mod map;
pub mod names;
pub mod site;
pub mod trace;
use list::{List, Wp};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Waypoints Mode: the master switch (menu, Edit HUD). Off: no window, no key, nothing read.
pub static MODE_ON: AtomicBool = AtomicBool::new(true);
static TRACK: AtomicBool = AtomicBool::new(false);
static FED_AT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// Pick the nearest place by itself when you arrive at a body that has places.
pub static AUTO_ON: AtomicBool = AtomicBool::new(true);
/// Smooth Motion: between two readings of the game the windows move on by an estimate (est.rs). Off: only what the game wrote.
pub static SMOOTH_ON: AtomicBool = AtomicBool::new(true);
static ROWS: AtomicU64 = AtomicU64::new(5);
/// Counts every change of what the windows show (a new position, a changed list, a new guide): live.rs draws again at once when it moved.
static BUMP: AtomicU64 = AtomicU64::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The live loop runs for Waypoints while its mode is on.
pub fn armed() -> bool { MODE_ON.load(Ordering::Relaxed) }
/// How many places the list window shows.
pub fn rows() -> u64 { ROWS.load(Ordering::Relaxed) }
/// What live.rs compares with the value it saw last time.
pub fn bump_seen() -> u64 { BUMP.load(Ordering::Relaxed) }
fn bump() { BUMP.fetch_add(1, Ordering::Relaxed); }

pub fn now_secs() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

/// The last position the game gave (Status.json): only the fields the windows use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fix {
    pub body: String,
    pub radius: f64,
    /// Some only while the game says it has a position (HasLatLong) and gave both numbers
    pub pos: Option<(f64, f64)>,
    pub heading: Option<f64>,
    pub alt: Option<f64>,
    pub flags: u64,
    /// the targeted body (Status.json Destination): the game's numbers and its name
    pub dest_addr: u64,
    pub dest_body: i64,
    pub dest_name: String,
}

/// Status.json Flags bits that change how the ship moves: Docked 0, Landed 1, Supercruise 4, InMainShip 24, InFighter 25, InSRV 26.
const MOTION_FLAGS: u64 = (1 << 0) | (1 << 1) | (1 << 4) | (1 << 24) | (1 << 25) | (1 << 26);
const HAS_LAT_LONG: u64 = 1 << 21;
/// Status.json Flags: Docked 0, Landed 1, InMainShip 24 (the ones that say where the ship stands).
const DOCKED: u64 = 1 << 0;
const LANDED: u64 = 1 << 1;
const IN_MAIN_SHIP: u64 = 1 << 24;
/// A body is "arrived at" within this many metres even when no step was seen yet (and never closer than the game's own step).
pub const ARRIVE_MIN_M: f64 = 10.0;

/// Where the player is as far as places go: the body whose places count now.
#[derive(Clone, Debug, PartialEq)]
pub struct Scope {
    pub body: String,
    /// true: on or near it, with a position. false: only targeted (notes can show, no arrow yet).
    pub here: bool,
}

/// Where the player's ship stands while it is parked on a body (memory only, never written to a file, never sent anywhere). It comes from the Journal's
/// Touchdown (also when the game flew the ship to you: the position is the touchdown's) and, while you sit in the landed ship, from Status.json, which is
/// more exact and gives the nose heading too. A Liftoff, leaving the body, supercruise or a jump takes it away (the Journal), and so does flying it.
#[derive(Clone, Debug, PartialEq)]
pub struct Ship {
    pub body: String,
    pub pos: (f64, f64),
    /// where the nose points: known only from Status.json while you sit in the landed ship
    pub heading: Option<f64>,
}

pub struct State {
    dir: Option<PathBuf>,
    pub list: List,
    /// what the windows show: the game's last reading, its position and heading moved on by the estimate while Smooth Motion is on
    pub fix: Fix,
    /// the game's last reading itself (what Save Here, the trail and the observed step use)
    pub raw: Fix,
    est: est::Est,
    /// the height the windows use, moved on between readings like the position (alt.rs)
    alt_est: alt::AltEst,
    pub smooth: bool,
    pub system: String,
    pub system_addr: u64,
    pub guide: Option<u64>,
    /// Clear was pressed on this body: nothing is picked by itself here again until another body
    cleared_for: Option<String>,
    last_scope: Option<String>,
    /// the lengths of the last steps the game took between two positions on one body, metres (the newest last)
    steps: VecDeque<f64>,
    last_change: Option<Instant>,
    /// the page's copy of the list changed (it polls this)
    pub rev: u64,
    /// pick the nearest place by itself on arrival (the setting)
    pub auto: bool,
    /// how many places the Waypoints window lists (the setting, 1 to 12)
    pub rows: usize,
    /// the positions the game wrote on this body (memory only, map.rs)
    pub trail: map::Trail,
    /// the parked ship (memory only)
    pub ship: Option<Ship>,
}

fn same(a: &str, b: &str) -> bool { let (a, b) = (a.trim(), b.trim()); !a.is_empty() && a.eq_ignore_ascii_case(b) }

impl State {
    pub fn new(dir: Option<PathBuf>, list: List) -> State {
        State { dir, list, fix: Fix::default(), raw: Fix::default(), est: est::Est::default(), alt_est: alt::AltEst::default(), smooth: SMOOTH_ON.load(Ordering::Relaxed), system: String::new(), system_addr: 0, guide: None, cleared_for: None, last_scope: None, steps: VecDeque::new(), last_change: None, trail: map::Trail::default(), ship: None, rev: 1, auto: AUTO_ON.load(Ordering::Relaxed), rows: 5 }
    }

    pub fn scope(&self) -> Option<Scope> {
        let f = &self.fix;
        if f.pos.is_some() && !f.body.is_empty() { return Some(Scope { body: f.body.clone(), here: true }); }
        if f.dest_body >= 0 && !f.dest_name.is_empty() { return Some(Scope { body: f.dest_name.clone(), here: false }); }
        None
    }

    /// Does this place belong to the scope's body, and count (its switch is on)?
    pub fn in_scope(&self, w: &Wp, sc: &Scope) -> bool {
        w.on && (same(&w.body, &sc.body) || (!sc.here && w.body_id >= 0 && w.addr != 0 && w.body_id == self.fix.dest_body && w.addr == self.fix.dest_addr))
    }

    /// The places of the scope's body, each with where it is from here (nearest first; no position yet: newest first).
    pub fn here_list(&self) -> Vec<(&Wp, Option<geo::Aim>)> {
        let Some(sc) = self.scope() else { return Vec::new() };
        let mut v: Vec<(&Wp, Option<geo::Aim>)> = self.list.items.iter().filter(|w| self.in_scope(w, &sc)).map(|w| (w, self.aim_of(w))).collect();
        v.sort_by(|a, b| match (&a.1, &b.1) {
            (Some(x), Some(y)) => x.dist.total_cmp(&y.dist).then(b.0.added.cmp(&a.0.added)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.0.added.cmp(&a.0.added).then(b.0.id.cmp(&a.0.id)),
        });
        v
    }

    pub fn aim_of(&self, w: &Wp) -> Option<geo::Aim> {
        let (from, to) = (self.fix.pos?, w.pos()?);
        Some(geo::aim(self.fix.radius, from, self.fix.heading.unwrap_or(0.0), to))
    }

    /// Flying the ship or a fighter (Status flags: main ship 24 or fighter 25), not docked (0) or landed (1). In the SRV (26) and on foot it is not.
    pub fn flying(&self) -> bool { self.fix.flags & ((1 << 24) | (1 << 25)) != 0 && self.fix.flags & ((1 << 0) | (1 << 1) | (1 << 26)) == 0 }
    /// The height that counts for the way to a place: the game's Altitude while flying, else 0 (on the ground the way is the ground way).
    pub fn height(&self) -> f64 { if self.flying() { self.fix.alt.unwrap_or(0.0) } else { 0.0 } }
    /// The straight way from where you are to a place this far along the ground (geo::sight).
    pub fn sight_of(&self, ground: f64) -> geo::Sight { geo::sight(self.fix.radius, ground, self.height()) }

    /// The step the game takes between positions, as seen (the largest of the last few), metres; None before any was seen.
    pub fn step_m(&self) -> Option<f64> { self.steps.iter().copied().reduce(f64::max).filter(|s| *s > 0.0) }

    /// A new Status.json. Returns true when something the windows show changed.
    pub fn feed(&mut self, v: &Value, flags: u64) -> bool { self.feed_at(v, flags, Instant::now(), true) }

    /// The same, told when the file was read (the tests move time by hand) and whether the game has WRITTEN it anew since the last time (`fresh`: a file
    /// that is only read again says nothing; a new write with the same numbers says the ship has not moved).
    pub fn feed_at(&mut self, v: &Value, flags: u64, now: Instant, fresh: bool) -> bool {
        let num = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        let has = flags & HAS_LAT_LONG != 0;
        let pos = if has { match (num("Latitude"), num("Longitude")) { (Some(a), Some(o)) if geo::valid(a, o) => Some((a, o)), _ => None } } else { None };
        let dest = v.get("Destination");
        let nf = Fix {
            body: v.get("BodyName").and_then(Value::as_str).unwrap_or("").to_string(),
            radius: num("PlanetRadius").unwrap_or(0.0),
            pos,
            heading: if pos.is_some() { num("Heading") } else { None },
            alt: if pos.is_some() { num("Altitude") } else { None },
            flags,
            dest_addr: dest.and_then(|d| d.get("System")).and_then(Value::as_u64).unwrap_or(0),
            dest_body: dest.and_then(|d| d.get("Body")).and_then(Value::as_i64).unwrap_or(-1),
            dest_name: dest.and_then(|d| d.get("Name")).and_then(Value::as_str).unwrap_or("").to_string(),
        };
        if nf == self.raw {
            // the game wrote the same numbers again (a fuel or pip change, say): for the estimate that is a ship that has not moved since the last write
            if fresh && self.smooth && nf.pos.is_some() {
                self.est.observe(now, nf.radius, nf.pos, nf.heading, false);
                self.alt_est.observe(now, nf.alt, false);
                let moved = self.show_estimate(now);
                if moved { bump(); }
                return moved;
            }
            return false;
        }
        // the step the game took (a new position on the same body): from the readings, never from what was shown
        if let (Some(a), Some(b)) = (self.raw.pos, nf.pos) {
            if self.raw.body == nf.body && (a.0 != b.0 || a.1 != b.1) {
                let s = geo::distance(nf.radius, a.0, a.1, b.0, b.1);
                if s.is_finite() && s > 0.0 { self.steps.push_back(s); while self.steps.len() > 6 { self.steps.pop_front(); } }
                self.last_change = Some(now);
            }
        } else if nf.pos.is_none() { self.steps.clear(); }
        if self.raw.body != nf.body { self.est.clear(); self.alt_est.clear(); }
        // (landed, docked, supercruise, SRV, fighter or ship: another way of moving, the old speed says nothing about it)
        let regime = (nf.flags ^ self.raw.flags) & MOTION_FLAGS != 0;
        self.est.observe(now, nf.radius, nf.pos, nf.heading, regime);
        // (higher up the game measures the height from the mean radius, flag 29: the change between the two is not a climb)
        self.alt_est.observe(now, nf.alt, regime || (nf.flags ^ self.raw.flags) & (1 << 29) != 0);
        self.raw = nf.clone();
        self.fix = nf;
        self.show_estimate(now);
        self.trail.follow(&self.raw.body, self.raw.pos);
        self.follow_ship();
        self.follow_scope();
        bump();
        true
    }

    /// Sitting in the ship: landed, it is parked right here (the game's position and nose heading); flying it, docked or in space, it is not parked.
    /// In the SRV or on foot the ship stays where it was.
    fn follow_ship(&mut self) {
        let r = &self.raw;
        if r.flags & IN_MAIN_SHIP == 0 { return; }
        if r.flags & LANDED != 0 && r.flags & DOCKED == 0 {
            if let (Some(p), false) = (r.pos, r.body.is_empty()) {
                let ship = Ship { body: r.body.clone(), pos: p, heading: r.heading };
                if self.ship.as_ref() != Some(&ship) { self.ship = Some(ship); }
            }
        } else if self.ship.is_some() { self.ship = None; }
    }

    /// A Journal line that says where the ship is. Touchdown: it stands at that latitude and longitude (the old nose heading is kept when it is the same
    /// spot, within 60 m). Liftoff, leaving the body, supercruise or a jump: it is not parked any more.
    pub fn ship_event(&mut self, v: &Value) {
        let ev = v.get("event").and_then(Value::as_str).unwrap_or("");
        match ev {
            "Touchdown" => {
                if v.get("OnStation").and_then(Value::as_bool) == Some(true) || v.get("OnPlanet").and_then(Value::as_bool) == Some(false) { return; }
                let num = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
                let (Some(body), Some(la), Some(lo)) = (v.get("Body").and_then(Value::as_str).filter(|b| !b.trim().is_empty()), num("Latitude"), num("Longitude")) else { return };
                if !geo::valid(la, lo) { return; }
                let keep = self.ship.as_ref().filter(|o| same(&o.body, body) && geo::distance(self.raw.radius.max(1.0), o.pos.0, o.pos.1, la, lo) < 60.0).and_then(|o| o.heading);
                self.ship = Some(Ship { body: body.to_string(), pos: (la, lo), heading: keep });
                bump();
            }
            "Liftoff" | "LeaveBody" | "SupercruiseEntry" | "FSDJump" | "CarrierJump" => { if self.ship.take().is_some() { bump(); } }
            _ => {}
        }
    }

    /// `fix` takes the estimate's position, heading and height (Smooth Motion on, a position given): returns true when they changed.
    fn show_estimate(&mut self, now: Instant) -> bool {
        let (mut pos, mut hd, mut alt) = (self.raw.pos, self.raw.heading, self.raw.alt);
        if self.smooth && self.raw.pos.is_some() {
            let (p, h) = self.est.shown(now);
            pos = p.or(pos);
            hd = h.or(hd);
            alt = self.alt_est.shown(now).map(f64::round).or(alt); // (whole metres, as the game writes it)
        }
        let changed = pos != self.fix.pos || hd != self.fix.heading || alt != self.fix.alt;
        self.fix.pos = pos;
        self.fix.heading = hd;
        self.fix.alt = alt;
        changed
    }

    /// The live loop asks, often while a position is being written: has what is shown moved by the estimate? (true: draw again)
    pub fn tick(&mut self, now: Instant) -> bool {
        // (the map's zoom glides to its range over about a second, and a change that waits for its time is watched: both need a drawing at each step
        // even when the ship stands still)
        let zoom = self.trail.zoom_moving(now);
        if zoom { bump(); }
        if !self.smooth || self.raw.pos.is_none() || !self.est.active(now) { return zoom; }
        let changed = self.show_estimate(now);
        if changed { bump(); }
        changed || zoom
    }

    /// Smooth Motion switched: the shown position is the estimate again, or the reading.
    pub fn set_smooth(&mut self, on: bool) {
        self.smooth = on;
        self.show_estimate(Instant::now());
        bump();
    }

    /// The names this computer itself can offer for a System or Body box (names.rs adds the rest): where you are, then the places you saved.
    /// `system` is the system typed in the same row (for bodies; empty: every system).
    pub fn suggest_local(&self, kind: &str, system: &str) -> Vec<names::Cand> {
        let mut v: Vec<names::Cand> = Vec::new();
        let same = |a: &str| system.trim().is_empty() || a.trim().eq_ignore_ascii_case(system.trim());
        if kind == "system" {
            if !self.system.is_empty() { v.push((self.system.clone(), "here")); }
            v.extend(self.list.items.iter().filter(|w| !w.system.trim().is_empty()).map(|w| (w.system.clone(), "saved")));
        } else {
            if !self.fix.body.is_empty() && self.fix.pos.is_some() && (system.trim().is_empty() || same(&self.system)) { v.push((self.fix.body.clone(), "here")); }
            v.extend(self.list.items.iter().filter(|w| !w.body.trim().is_empty() && same(&w.system)).map(|w| (w.body.clone(), "saved")));
        }
        v
    }

    /// Seconds since the game's last reading, while a position is being given.
    pub fn reading_age(&self, now: Instant) -> Option<f64> { if self.raw.pos.is_some() { self.est.age(now) } else { None } }

    /// The scope changed or a place was added, switched or removed: the guide follows (picked by itself when the setting is on).
    pub fn follow_scope(&mut self) {
        let sc = self.scope();
        let key = sc.as_ref().map(|s| s.body.to_lowercase());
        if key != self.last_scope { self.cleared_for = None; self.last_scope = key.clone(); }
        // a guide that is gone, switched off, or not on this body any more is let go
        if let Some(id) = self.guide {
            let ok = sc.as_ref().is_some_and(|s| s.here && self.list.find(id).is_some_and(|w| w.pos().is_some() && self.in_scope(w, s)));
            if !ok { self.guide = None; }
        }
        if self.guide.is_none() && self.auto {
            if let Some(s) = sc.filter(|s| s.here) {
                if self.cleared_for.as_deref() != Some(s.body.to_lowercase().as_str()) {
                    self.guide = self.here_list().into_iter().find(|(w, a)| w.pos().is_some() && a.is_some()).map(|(w, _)| w.id);
                }
            }
        }
    }

    /// Next Waypoint: the next one in the order nearest first (the nearest when nothing is guided).
    pub fn next(&mut self) -> Option<u64> {
        let ids: Vec<u64> = self.here_list().into_iter().filter(|(w, a)| w.pos().is_some() && a.is_some()).map(|(w, _)| w.id).collect();
        if ids.is_empty() { return None; }
        let at = self.guide.and_then(|g| ids.iter().position(|i| *i == g));
        let pick = ids[at.map(|i| (i + 1) % ids.len()).unwrap_or(0)];
        self.cleared_for = None;
        self.guide = Some(pick);
        bump();
        Some(pick)
    }

    /// Clear Target: no guide, and none picked by itself on this body again.
    pub fn clear(&mut self) {
        self.guide = None;
        self.cleared_for = self.scope().map(|s| s.body.to_lowercase());
        bump();
    }

    pub fn set_guide(&mut self, id: Option<u64>) -> Result<(), String> {
        match id {
            None => self.clear(),
            Some(id) => {
                let sc = self.scope().filter(|s| s.here).ok_or("not on a body")?;
                let w = self.list.find(id).ok_or("no such place")?;
                if w.pos().is_none() { return Err("that place has no position".into()); }
                if !self.in_scope(w, &sc) { return Err("that place is not on the body you are on".into()); }
                self.guide = Some(id);
                self.cleared_for = None;
                bump();
            }
        }
        Ok(())
    }

    /// A new place at the position the game last gave (Save Here). The system is the Journal's.
    pub fn save_here(&mut self) -> Result<Wp, String> {
        let (pos, body) = (self.raw.pos.ok_or("no position: not on a body")?, self.raw.body.clone()); // (the game's reading, never the estimate)
        if body.is_empty() { return Err("no body name".into()); }
        let mut w = Wp::blank(0);
        w.system = self.system.clone();
        w.body = body;
        w.lat = Some(pos.0);
        w.lon = Some(pos.1);
        w.added = now_secs();
        w.addr = self.system_addr;
        w.note = local_stamp(w.added);
        let id = self.list.add(w);
        self.changed();
        self.follow_scope();
        Ok(self.list.find(id).cloned().unwrap_or_else(|| Wp::blank(id)))
    }

    pub fn use_here(&mut self, id: u64) -> Result<(), String> {
        let (pos, body) = (self.raw.pos.ok_or("no position: not on a body")?, self.raw.body.clone());
        let (sys, addr) = (self.system.clone(), self.system_addr);
        let w = self.list.find_mut(id).ok_or("no such place")?;
        if !sys.is_empty() { w.system = sys; w.addr = addr; }
        w.body = body;
        w.lat = Some(pos.0);
        w.lon = Some(pos.1);
        self.changed();
        self.follow_scope();
        Ok(())
    }

    /// The list changed: kept in the file, the page and the windows told.
    pub fn changed(&mut self) {
        self.rev += 1;
        if let Some(d) = &self.dir { list::save(d, &self.list); }
        bump();
    }

    pub fn live_json(&self) -> Value {
        let f = &self.fix;
        let sc = self.scope();
        json!({
            "mode": MODE_ON.load(Ordering::Relaxed), "auto": AUTO_ON.load(Ordering::Relaxed), "rev": self.rev, "system": self.system,
            "body": f.body, "lat": f.pos.map(|p| p.0), "lon": f.pos.map(|p| p.1), "heading": f.heading, "alt": f.alt, "fly": self.flying(), "radius": f.radius,
            "here": sc.as_ref().is_some_and(|s| s.here), "scope": sc.as_ref().map(|s| s.body.clone()), "guide": self.guide, "step": self.step_m(),
            "orient": if map::HEADING_UP.load(Ordering::Relaxed) { "heading" } else { "north" }, "trail_on": map::TRAIL_ON.load(Ordering::Relaxed), "trail": [self.trail.epoch, self.trail.seq],
            "smooth": self.smooth, "age": self.reading_age(Instant::now()), "raw": self.raw.pos.map(|p| json!([p.0, p.1, self.raw.heading])),
            // the parked ship (memory only, never written): latitude, longitude, where its nose points (null: not known) and the body it stands on
            "ship": self.ship.as_ref().map(|sh| json!([sh.pos.0, sh.pos.1, sh.heading, sh.body])),
        })
    }
}

// ------------------------------------------------------------------------------------------------ the module's own entry points

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> { STATE.lock().ok().and_then(|mut g| g.as_mut().map(f)) }

/// At start: the list from its file (or its backup copy).
pub fn init(dir: PathBuf) {
    let l = list::load(&dir);
    if let Ok(mut g) = STATE.lock() { let mut s = State::new(Some(dir), l); s.rows = ROWS.load(Ordering::Relaxed) as usize; s.auto = AUTO_ON.load(Ordering::Relaxed); *g = Some(s); }
}

/// The settings that belong to Waypoints, as they were saved (main.rs, at start).
pub fn settings_loaded(mode: Option<bool>, auto: Option<bool>, rows: Option<u64>, heading_up: Option<bool>, smooth: Option<bool>, online: Option<bool>, trail: Option<bool>) {
    if let Some(t) = trail { map::TRAIL_ON.store(t, Ordering::Relaxed); }
    if let Some(m) = mode { MODE_ON.store(m, Ordering::Relaxed); }
    if let Some(u) = heading_up { map::HEADING_UP.store(u, Ordering::Relaxed); }
    if let Some(a) = auto { set_auto(a); }
    if let Some(r) = rows { set_rows(r); }
    if let Some(m) = smooth { set_smooth(m); }
    if let Some(o) = online { set_online(o); }
}
/// The names for a System ("system") or Body ("body") box: this computer's own first, then, if `online` and the switch is on, gravitasmap.com's.
pub fn suggest(kind: &str, text: &str, system: &str, online: bool) -> Value {
    let local = with(|s| s.suggest_local(kind, system)).unwrap_or_default();
    names::suggest(kind, text, system, local, online)
}
/// The Trail switch of the page's map (the setting `waypoints_trail`): the in-game map follows it.
pub fn set_trail(on: bool) { map::TRAIL_ON.store(on, Ordering::Relaxed); bump(); }
/// Online Name Suggestions (the setting `waypoints_online`).
pub fn set_online(on: bool) { names::ONLINE_ON.store(on, Ordering::Relaxed); }
/// Smooth Motion (the setting `waypoints_smooth`).
pub fn set_smooth(on: bool) { SMOOTH_ON.store(on, Ordering::Relaxed); with(|s| s.set_smooth(on)); }
pub fn set_auto(on: bool) { AUTO_ON.store(on, Ordering::Relaxed); with(|s| { s.auto = on; bump(); }); }
/// The map turns with the nose (true) or keeps north up (false).
pub fn set_orient(heading_up: bool) { map::HEADING_UP.store(heading_up, Ordering::Relaxed); bump(); }
pub fn set_rows(n: u64) { let n = n.clamp(1, 12) as usize; ROWS.store(n as u64, Ordering::Relaxed); with(|s| { s.rows = n; bump(); }); }

/// A new Status.json (live.rs; `fresh`: the game wrote it anew since the last look). True when the windows have something new to show.
pub fn feed(v: &Value, flags: u64, fresh: bool) -> bool {
    if !armed() { return false; }
    with(|s| {
        let changed = s.feed_at(v, flags, Instant::now(), fresh);
        TRACK.store(s.fix.pos.is_some(), Ordering::Relaxed);
        FED_AT.store(now_secs(), Ordering::Relaxed);
        changed
    }).unwrap_or(false)
}

/// The live loop, 10 to 25 times a second while a position is being written (live.rs paces it by what a drawing costs): true when what the windows
/// show moved by the estimate.
pub fn tick() -> bool {
    if !armed() { return false; }
    with(|s| s.tick(Instant::now())).unwrap_or(false) // (the state itself knows when Smooth Motion is off: the zoom still glides)
}

/// The game is writing a position now (the last Status.json had one, and one was read in the last 20 s): the live loop looks often then, and
/// only then (a game that is closed, or a ship in space, costs nothing).
pub fn tracking() -> bool { armed() && TRACK.load(Ordering::Relaxed) && now_secs() - FED_AT.load(Ordering::Relaxed) < 20 }

/// A Journal line: the system the player is in (and its address), for Save Here, and where the ship was parked (ship_event).
pub fn journal(v: &Value) {
    let ev = v.get("event").and_then(Value::as_str).unwrap_or("");
    if matches!(ev, "Touchdown" | "Liftoff" | "LeaveBody" | "SupercruiseEntry" | "FSDJump" | "CarrierJump") { with(|s| s.ship_event(v)); }
    if !matches!(ev, "Location" | "FSDJump" | "CarrierJump") { return; }
    let (Some(name), addr) = (v.get("StarSystem").and_then(Value::as_str), v.get("SystemAddress").and_then(Value::as_u64).unwrap_or(0)) else { return };
    with(|s| { s.system = name.to_string(); s.system_addr = addr; });
}

pub fn view_all() -> Value {
    with(|s| json!({"items": s.list.items.iter().map(Wp::to_json).collect::<Vec<_>>(), "rev": s.rev})).unwrap_or_else(|| json!({"items": [], "rev": 0}))
}
pub fn live() -> Value { with(|s| s.live_json()).unwrap_or(Value::Null) }
/// The Guardian site of a body for the page's map (none: null). It is the same for everybody and holds nothing of the player.
pub fn site_for(body: &str) -> Value { site::for_body(body).map(|t| t.page_json()).unwrap_or(Value::Null) }
pub fn rev() -> u64 { with(|s| s.rev).unwrap_or(0) }

pub fn add_blank() -> Value {
    with(|s| { let mut w = Wp::blank(0); w.added = now_secs(); let id = s.list.add(w); s.changed(); s.list.find(id).map(Wp::to_json).unwrap_or(Value::Null) }).unwrap_or(Value::Null)
}
pub fn save_here() -> Result<Value, String> { with(|s| s.save_here().map(|w| w.to_json())).unwrap_or_else(|| Err("not ready".into())) }
pub fn use_here(id: u64) -> Result<Value, String> { with(|s| s.use_here(id).map(|_| s.list.find(id).map(Wp::to_json).unwrap_or(Value::Null))).unwrap_or_else(|| Err("not ready".into())) }
pub fn set_field(id: u64, field: &str, value: &str) -> Result<Value, String> {
    with(|s| {
        s.list.set_field(id, field, value)?;
        s.changed();
        s.follow_scope();
        Ok(s.list.find(id).map(Wp::to_json).unwrap_or(Value::Null))
    }).unwrap_or_else(|| Err("not ready".into()))
}
pub fn delete(id: u64) -> bool { with(|s| { let r = s.list.remove(id); if r { s.changed(); s.follow_scope(); } r }).unwrap_or(false) }
pub fn duplicate(id: u64) -> Option<Value> {
    with(|s| { let mut w = s.list.find(id)?.clone(); w.added = now_secs(); let n = s.list.add(w); s.changed(); s.follow_scope(); s.list.find(n).map(Wp::to_json) }).flatten()
}
pub fn set_guide(id: Option<u64>) -> Result<(), String> { with(|s| s.set_guide(id)).unwrap_or_else(|| Err("not ready".into())) }
pub fn next() { with(|s| s.next()); }
pub fn clear() { with(|s| s.clear()); }
pub fn export_csv() -> String { with(|s| s.list.csv()).unwrap_or_default() }
pub fn export_json() -> String { with(|s| s.list.export_json()).unwrap_or_default() }
/// Adds the places of a file the page read (JSON or CSV). Returns what was added, already there, or left out.
pub fn import_text(text: &str) -> Value {
    with(|s| {
        let r = s.list.import_any(text);
        if r.added > 0 { s.changed(); s.follow_scope(); }
        json!({"added": r.added, "already": r.already, "bad": r.bad})
    }).unwrap_or(Value::Null)
}
/// The two windows' cards (host.rs): None = nothing to show now. `sample`: made-up data (placed in Edit HUD, or Preview).
pub fn list_card(tr: &crate::i18n::I18n, sample: bool) -> Option<Value> {
    if sample { return Some(card::sample_list(tr)); }
    if !armed() { return None; }
    with(|s| card::list(tr, s)).flatten()
}
pub fn map_card(tr: &crate::i18n::I18n, sample: bool) -> Option<Value> {
    if sample { return Some(map::sample(tr)); }
    if !armed() { return None; }
    with(|s| map::model(tr, s)).flatten()
}
/// The positions the game wrote on this body after the first `since` of trail `epoch` (the page's map asks, then keeps what it has).
pub fn trail_json(since: u64, epoch: u64) -> Value {
    with(|s| {
        let t = &s.trail;
        let (since, other) = if epoch == t.epoch { (since, false) } else { (0, true) };
        let (pts, behind) = t.after(since);
        json!({"epoch": t.epoch, "seq": t.seq, "reset": other || behind, "body": t.body, "pts": pts.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>()})
    }).unwrap_or_else(|| json!({"epoch": 0, "seq": 0, "reset": true, "body": "", "pts": []}))
}
/// Clear Trail (the page's button): the map forgets where you have been, the game's files are not touched.
pub fn trail_clear() { with(|s| { s.trail.clear(); bump(); }); }
pub fn compass_card(tr: &crate::i18n::I18n, sample: bool) -> Option<Value> {
    if sample { return Some(card::sample_compass(tr)); }
    if !armed() { return None; }
    with(|s| card::compass(tr, s)).flatten()
}

/// "2026-12-15 16:20" on this computer's clock: the note a saved place starts with (numbers only, so it reads the same in every language).
pub fn local_stamp(secs: i64) -> String {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    let (y, mo, d) = civil(secs.div_euclid(86400));
    let rem = secs.rem_euclid(86400);
    let utc = SYSTEMTIME { wYear: y as u16, wMonth: mo as u16, wDay: d as u16, wDayOfWeek: 0, wHour: (rem / 3600) as u16, wMinute: (rem % 3600 / 60) as u16, wSecond: (rem % 60) as u16, wMilliseconds: 0 };
    let mut local = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.is_err() { local = utc; }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute)
}

/// Days since 1970-01-01 as a calendar date (proleptic Gregorian).
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wp(body: &str, lat: f64, lon: f64, note: &str) -> Wp { let mut w = Wp::blank(0); w.body = body.into(); w.lat = Some(lat); w.lon = Some(lon); w.note = note.into(); w }
    fn status(body: &str, lat: f64, lon: f64, hd: f64) -> Value { json!({"event": "Status", "BodyName": body, "PlanetRadius": 1_036_862.4375, "Latitude": lat, "Longitude": lon, "Heading": hd, "Altitude": 0}) }
    const FLAGS_SRV: u64 = (1 << 26) | HAS_LAT_LONG;
    const BODY: &str = "Luchtaine A 1 c";
    fn state() -> State {
        let mut l = List::new();
        l.add(wp(BODY, 4.7945, 23.9225, "iridium"));
        l.add(wp(BODY, 4.6784, 23.6896, "beacon"));
        l.add(wp("Serra 3 c", 1.0, 2.0, "elsewhere"));
        State::new(None, l)
    }

    #[test]
    fn coming_straight_down_the_height_glides_and_the_reading_is_kept() {
        let mut s = State::new(None, List::new());
        s.smooth = true;
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let down = |h: f64| { let mut v = status(BODY, 4.7, 23.8, 90.0); v["Altitude"] = json!(h); v };
        let flying = (1u64 << 24) | HAS_LAT_LONG;
        s.feed_at(&down(3000.0), flying, at(0), true);
        s.feed_at(&down(2800.0), flying, at(1000), true);
        assert!(s.tick(at(1700)), "the position stands still, the height moves: draw");
        let shown = s.fix.alt.unwrap();
        assert!(shown < 2750.0 && shown > 2550.0, "{shown}");
        assert_eq!((s.height(), s.raw.alt), (shown, Some(2800.0)), "the way and the angle use what is shown, the reading is kept");
        s.set_smooth(false);
        assert_eq!(s.fix.alt, Some(2800.0));
    }

    #[test]
    fn civil_dates_are_right() {
        // (the day numbers were worked out apart, with Python's date)
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_453), (2025, 12, 31));
        assert_eq!(civil(20_802), (2026, 12, 15));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(-1), (1969, 12, 31));
    }

    #[test]
    fn local_stamp_has_the_shape() {
        let s = local_stamp(1_765_800_000);
        assert_eq!(s.len(), 16, "{s}");
        assert_eq!(&s[4..5], "-");
        assert_eq!(&s[10..11], " ");
        assert_eq!(&s[13..14], ":");
    }

    #[test]
    fn a_position_in_status_makes_the_scope_and_the_list() {
        let mut s = state();
        assert!(s.scope().is_none());
        assert!(s.feed(&status(BODY, 4.74, 23.82, 304.0), FLAGS_SRV));
        let sc = s.scope().unwrap();
        assert_eq!((sc.body.as_str(), sc.here), (BODY, true));
        let l = s.here_list();
        assert_eq!(l.len(), 2, "only this body's places");
        assert!(l[0].1.unwrap().dist <= l[1].1.unwrap().dist, "nearest first");
        // the same Status again changes nothing
        assert!(!s.feed(&status(BODY, 4.74, 23.82, 304.0), FLAGS_SRV));
    }

    #[test]
    fn no_position_flag_means_no_position_even_if_numbers_are_there() {
        let mut s = state();
        s.feed(&status(BODY, 4.74, 23.82, 304.0), 1 << 26);
        assert!(s.fix.pos.is_none() && s.scope().is_none());
        // numbers out of range are refused too
        s.feed(&status(BODY, 123.0, 23.82, 304.0), FLAGS_SRV);
        assert!(s.fix.pos.is_none());
    }

    #[test]
    fn targeting_a_body_shows_its_places_before_there_is_a_position() {
        let mut s = state();
        let st = json!({"event": "Status", "Destination": {"System": 5, "Body": 7, "Name": "luchtaine a 1 c"}});
        assert!(s.feed(&st, 1 << 24));
        let sc = s.scope().unwrap();
        assert!(!sc.here, "only targeted");
        let l = s.here_list();
        assert_eq!(l.len(), 2, "names match without case");
        assert!(l.iter().all(|(_, a)| a.is_none()), "no distances yet");
        assert!(s.guide.is_none(), "no compass without a position");
    }

    #[test]
    fn a_target_matches_by_the_games_numbers_when_the_place_has_them() {
        let mut s = state();
        let mut w = wp("Old Name", 1.0, 1.0, "by id");
        w.addr = 5; w.body_id = 7;
        s.list.add(w);
        s.feed(&json!({"Destination": {"System": 5, "Body": 7, "Name": "Renamed Body"}}), 1 << 24);
        let l = s.here_list();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].0.note, "by id");
    }

    #[test]
    fn landing_on_a_body_picks_the_nearest_by_itself() {
        let mut s = state();
        s.feed(&status(BODY, 4.79, 23.92, 0.0), FLAGS_SRV);
        let g = s.guide.expect("a guide");
        assert_eq!(s.list.find(g).unwrap().note, "iridium", "the nearest of the two");
        // the guide stays while you drive past the other one
        s.feed(&status(BODY, 4.68, 23.69, 0.0), FLAGS_SRV);
        assert_eq!(s.guide, Some(g), "sticky until Next, Clear or another body");
    }

    #[test]
    fn auto_off_picks_nothing() {
        let mut s = state();
        s.auto = false;
        s.feed(&status(BODY, 4.79, 23.92, 0.0), FLAGS_SRV);
        assert!(s.guide.is_none());
        s.next();
        assert!(s.guide.is_some(), "Next still works with Auto off");
    }

    #[test]
    fn next_goes_round_and_clear_stops_the_picking_on_that_body() {
        let mut s = state();
        s.feed(&status(BODY, 4.79, 23.92, 0.0), FLAGS_SRV);
        let first = s.guide.unwrap();
        let second = s.next().unwrap();
        assert_ne!(first, second);
        assert_eq!(s.next().unwrap(), first, "round again");
        s.clear();
        assert!(s.guide.is_none());
        s.feed(&status(BODY, 4.791, 23.921, 0.0), FLAGS_SRV);
        assert!(s.guide.is_none(), "cleared: not picked again on this body");
        // another body (and back) lifts that
        s.feed(&status("Serra 3 c", 1.0, 2.0, 0.0), FLAGS_SRV);
        assert!(s.guide.is_some(), "the place on the other body is picked");
        s.feed(&status(BODY, 4.79, 23.92, 0.0), FLAGS_SRV);
        assert!(s.guide.is_some());
    }

    #[test]
    fn a_guide_is_let_go_when_its_place_is_switched_off_or_deleted_or_left() {
        let mut s = state();
        s.feed(&status(BODY, 4.79, 23.92, 0.0), FLAGS_SRV);
        let g = s.guide.unwrap();
        s.list.set_field(g, "on", "false").unwrap();
        s.follow_scope();
        assert_ne!(s.guide, Some(g), "off: not guided (the other one may be picked)");
        let g2 = s.guide.unwrap();
        s.list.remove(g2);
        s.follow_scope();
        assert!(s.guide.is_none() || s.guide != Some(g2));
        // leaving the surface (no position any more)
        s.feed(&json!({"event": "Status"}), 1 << 24);
        assert!(s.guide.is_none());
    }

    #[test]
    fn set_guide_checks_the_place() {
        let mut s = state();
        assert!(s.set_guide(Some(1)).is_err(), "not on a body");
        s.feed(&status(BODY, 4.79, 23.92, 0.0), FLAGS_SRV);
        let far = s.list.items[2].id;
        assert!(s.set_guide(Some(far)).is_err(), "another body");
        assert!(s.set_guide(Some(9999)).is_err());
        let ok = s.list.items[1].id;
        assert!(s.set_guide(Some(ok)).is_ok());
        assert_eq!(s.guide, Some(ok));
        assert!(s.set_guide(None).is_ok() && s.guide.is_none());
    }

    #[test]
    fn save_here_makes_a_place_where_the_game_says_you_are() {
        let mut s = state();
        assert!(s.save_here().is_err(), "no position, nothing saved");
        s.system = "Luchtaine".into();
        s.feed(&status(BODY, 4.744758, 23.822693, 304.0), FLAGS_SRV);
        let n = s.list.items.len();
        let w = s.save_here().unwrap();
        assert_eq!(s.list.items.len(), n + 1);
        assert_eq!((w.system.as_str(), w.body.as_str(), w.lat, w.lon), ("Luchtaine", BODY, Some(4.744758), Some(23.822693)));
        assert_eq!(w.note.len(), 16, "the note starts as the date and time");
    }

    /// 0.0001 degree of latitude on the test body, in metres.
    fn deg_m(d: f64) -> f64 { d * geo::metres_per_degree(1_036_862.4375) }

    #[test]
    fn smooth_motion_moves_what_is_shown_on_but_keeps_what_the_game_wrote() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let mut s = state();
        s.smooth = true;
        s.feed_at(&status(BODY, 4.7000, 23.8000, 90.0), FLAGS_SRV, at(0), true);
        s.feed_at(&status(BODY, 4.7010, 23.8000, 90.0), FLAGS_SRV, at(1000), true); // about 18 m in a second
        let real = s.raw.pos.unwrap();
        assert_eq!(real, (4.7010, 23.8000));
        // at the moment of the reading the picture is where it was (the first reading: it glides to the new one, never jumps)
        let first = (4.7000, 23.8000);
        let d0 = |p: (f64, f64)| geo::distance(1_036_862.4375, first.0, first.1, p.0, p.1);
        assert!(d0(s.fix.pos.unwrap()) < 0.5, "{}", d0(s.fix.pos.unwrap()));
        // 0.5 s later it has moved a part of the way and on by the estimate, the game's reading has not moved
        assert!(s.tick(at(1500)), "the estimate moved");
        assert!(d0(s.fix.pos.unwrap()) > 5.0);
        assert_eq!(s.raw.pos.unwrap(), real);
        // 2 s later the glide is over: it is a gap and a quarter (1.25 s at 18 m a second) past the reading, and no further
        assert!(s.tick(at(3000)));
        let shown = s.fix.pos.unwrap();
        let ahead = geo::distance(1_036_862.4375, real.0, real.1, shown.0, shown.1);
        assert!((ahead - 1.25 * deg_m(0.0010)).abs() < 1.0, "{ahead}");
        // Save Here is where the game said, never the estimate
        let w = s.save_here().unwrap();
        assert_eq!((w.lat, w.lon), (Some(4.7010), Some(23.8000)));
        // the trail holds readings only
        assert_eq!(s.trail.pts.len(), 2);
        // it stands still a little past the reach and then needs no drawing
        let _ = s.tick(at(1000 + 2600));
        assert!(!s.tick(at(1000 + 9000)));
        // off: what is shown is what the game wrote
        s.set_smooth(false);
        assert_eq!(s.fix.pos.unwrap(), real);
        assert!(!s.tick(at(1500)));
    }

    /// How long one Smooth Motion step takes with 500 places on the body (about 30 of them a second while a ship moves): the estimate, the compass and
    /// the map. Prints the time. cargo test --release smooth_step_cost -- --ignored --nocapture
    #[test]
    #[ignore]
    fn smooth_step_cost() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let mut l = List::new();
        for i in 0..500 { l.add(wp(BODY, 4.70 + i as f64 * 0.0002, 23.80 + (i % 7) as f64 * 0.001, "place")); }
        let mut s = State::new(None, l);
        s.smooth = true;
        s.feed_at(&status(BODY, 4.7000, 23.8000, 90.0), FLAGS_SRV, at(0), true);
        s.feed_at(&status(BODY, 4.7020, 23.8010, 95.0), FLAGS_SRV, at(1000), true);
        let tr = crate::i18n::I18n::new("en");
        let n = 3000;
        let t = Instant::now();
        for i in 0..n {
            s.tick(at(1000 + (i % 2000)));
            let _ = card::compass(&tr, &s);
            let _ = map::model(&tr, &s);
            let _ = card::list(&tr, &s);
        }
        println!("one step (estimate, compass, map, list): {:.3} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    }

    #[test]
    fn a_new_write_with_the_same_numbers_stops_the_estimate_but_reading_the_file_again_does_not() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let go = || {
            let mut s = state();
            s.smooth = true;
            s.feed_at(&status(BODY, 4.7000, 23.8000, 90.0), FLAGS_SRV, at(0), true);
            s.feed_at(&status(BODY, 4.7010, 23.8000, 90.0), FLAGS_SRV, at(1000), true);
            s
        };
        let real = (4.7010, 23.8000);
        let off = |s: &State| geo::distance(1_036_862.4375, real.0, real.1, s.fix.pos.unwrap().0, s.fix.pos.unwrap().1);
        // the file is read again 1.2 s later and has not been written: nothing is learnt, the estimate runs on
        let mut s = go();
        s.feed_at(&status(BODY, 4.7010, 23.8000, 90.0), FLAGS_SRV, at(2200), false);
        s.tick(at(5000));
        assert!(off(&s) > 15.0, "{}", off(&s));
        // the game wrote it anew with the same numbers (a fuel change, say) 1.2 s later: the ship is not moving, the picture comes back to the reading
        let mut s = go();
        s.feed_at(&status(BODY, 4.7010, 23.8000, 90.0), FLAGS_SRV, at(2200), true);
        s.tick(at(5000));
        assert!(off(&s) < 0.5, "{}", off(&s));
        // landing (the Landed bit comes on) drops the old speed too
        let mut s = go();
        s.feed_at(&status(BODY, 4.7012, 23.8000, 90.0), FLAGS_SRV | 2, at(2000), true);
        s.tick(at(5000));
        let d = geo::distance(1_036_862.4375, 4.7012, 23.8000, s.fix.pos.unwrap().0, s.fix.pos.unwrap().1);
        assert!(d < 0.5, "{d}");
    }

    #[test]
    fn smooth_motion_off_shows_only_the_readings() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let mut s = state();
        s.smooth = false;
        s.feed_at(&status(BODY, 4.7000, 23.8000, 90.0), FLAGS_SRV, at(0), true);
        s.feed_at(&status(BODY, 4.7010, 23.8000, 100.0), FLAGS_SRV, at(1000), true);
        assert!(!s.tick(at(1500)));
        assert_eq!(s.fix.pos, Some((4.7010, 23.8000)));
        assert_eq!(s.fix.heading, Some(100.0));
    }

    #[test]
    fn the_game_step_is_what_was_seen() {
        let mut s = state();
        assert_eq!(s.step_m(), None);
        s.feed(&status(BODY, 4.7000, 23.8000, 0.0), FLAGS_SRV);
        assert_eq!(s.step_m(), None, "one position is no step");
        s.feed(&status(BODY, 4.7005, 23.8000, 0.0), FLAGS_SRV);
        let one = s.step_m().unwrap();
        assert!((one - 0.0005 * geo::metres_per_degree(1_036_862.4375)).abs() < 0.01, "{one}");
        // a heading change alone is not a step
        s.feed(&status(BODY, 4.7005, 23.8000, 90.0), FLAGS_SRV);
        assert_eq!(s.step_m().unwrap(), one);
        // another body starts again
        s.feed(&status("Serra 3 c", 1.0, 1.0, 0.0), FLAGS_SRV);
        assert_eq!(s.step_m().unwrap(), one, "a step needs the same body: none is added");
        s.feed(&json!({}), 0);
        assert_eq!(s.step_m(), None);
    }

    #[test]
    fn broken_status_never_panics() {
        let mut s = state();
        for v in [json!(null), json!([]), json!("x"), json!({"Latitude": "a", "Longitude": null, "BodyName": 5, "Destination": 3}), json!({"Destination": {"System": "x", "Body": "y", "Name": 4}})] {
            for fl in [0u64, FLAGS_SRV, u64::MAX] { s.feed(&v, fl); }
        }
    }
    // ---- the parked ship (0.9.87)
    const LANDED_IN_SHIP: u64 = IN_MAIN_SHIP | LANDED | HAS_LAT_LONG;
    fn touchdown(body: &str, la: f64, lo: f64) -> Value { json!({"event": "Touchdown", "PlayerControlled": false, "OnStation": false, "OnPlanet": true, "Body": body, "Latitude": la, "Longitude": lo}) }

    #[test]
    fn a_touchdown_parks_the_ship_and_a_liftoff_takes_it_away() {
        let mut s = state();
        s.ship_event(&touchdown(BODY, 4.75, 23.85));
        assert_eq!(s.ship, Some(Ship { body: BODY.into(), pos: (4.75, 23.85), heading: None }));
        // a landing on a station pad says nothing about the ground; a line without a position neither
        let mut pad = touchdown(BODY, 1.0, 1.0); pad["OnStation"] = json!(true);
        s.ship_event(&pad);
        s.ship_event(&json!({"event": "Touchdown", "Body": BODY}));
        assert_eq!(s.ship.as_ref().unwrap().pos, (4.75, 23.85));
        for ev in ["Liftoff", "LeaveBody", "SupercruiseEntry", "FSDJump", "CarrierJump"] {
            s.ship_event(&touchdown(BODY, 4.75, 23.85));
            s.ship_event(&json!({"event": ev}));
            assert!(s.ship.is_none(), "{ev}");
        }
    }

    #[test]
    fn sitting_in_the_landed_ship_gives_its_exact_place_and_nose_and_the_srv_leaves_it_there() {
        let mut s = state();
        s.ship_event(&touchdown(BODY, 4.7500, 23.8500));
        // in the SRV (or on foot) the ship stays where the Journal put it
        s.feed(&status(BODY, 4.7501, 23.8502, 10.0), FLAGS_SRV);
        assert_eq!(s.ship.as_ref().unwrap().pos, (4.7500, 23.8500));
        // sitting in it, landed: Status is more exact, and it has the heading
        s.feed(&status(BODY, 4.7510, 23.8510, 133.0), LANDED_IN_SHIP);
        assert_eq!(s.ship, Some(Ship { body: BODY.into(), pos: (4.7510, 23.8510), heading: Some(133.0) }));
        // out in the SRV again: it stays, with its heading
        s.feed(&status(BODY, 4.7520, 23.8520, 10.0), FLAGS_SRV);
        assert_eq!(s.ship.as_ref().unwrap().heading, Some(133.0));
        // a touchdown on the same spot keeps the heading, one somewhere else does not
        s.ship_event(&touchdown(BODY, 4.75105, 23.85105));
        assert_eq!(s.ship.as_ref().unwrap().heading, Some(133.0));
        s.ship_event(&touchdown(BODY, 4.80, 23.90));
        assert_eq!(s.ship.as_ref().unwrap().heading, None);
        // flying it: it is not parked
        s.feed(&status(BODY, 4.7530, 23.8530, 10.0), IN_MAIN_SHIP | HAS_LAT_LONG);
        assert!(s.ship.is_none());
    }
}
