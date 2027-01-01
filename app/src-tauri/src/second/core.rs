//! Second Screen: starts, watches and stops the connection (g2g/engine.rs). No static in here and no thread of its own: `tick` is called twice a second.
//!
//! One saved line of settings: { on, role "game" or "screen", turned, at, own }. It is written when a pairing is done, never before.
//! `turned`: the gaming PC waits (listens, at all its home addresses) and the second screen finds and calls it. That is how every new pairing is made (feedback 16).
//! Not turned is the older way, and the way out for a gaming PC that may not listen: the second screen waits at one address, the gaming PC calls it.
use crate::g2g::addr::{self, Rules};
use crate::g2g::engine::{self, Config, Handle, Mode, Phase, Side, Times};
use crate::g2g::ask::{Asker, News, Question};
use crate::g2g::folder::{self, Own};
use crate::g2g::keys::{self, Keys};
use crate::g2g::{tls, Role, Why};
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A listening device looks this often whether its address is still its own, and tries again this often when it could not start.
const LOOK: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 20 });
const RETRY: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// The list of own addresses for the page is not asked anew more often than this
const LIST: Duration = Duration::from_secs(5);

pub type Ask<T> = Arc<dyn Fn() -> T + Send + Sync>;

/// Everything from outside.
pub struct Places {
    pub local: PathBuf,
    /// the game's Journal folder of this device, when it is there
    pub real: Ask<Option<PathBuf>>,
    /// where it would be
    pub place: Ask<Option<PathBuf>>,
    pub running: Ask<bool>,
    pub save: Box<dyn Fn(Value) + Send>,
    pub log: Arc<dyn Fn(&str) + Send + Sync>,
    pub version: &'static str,
    pub port: u16,
    pub rules: Rules,
    pub times: Times,
    pub fresh: Arc<std::sync::atomic::AtomicU64>,
    /// second screen: the pages' questions, and what to do with the news. Gaming PC: the news, and who answers
    pub asker: Arc<Asker>,
    pub heard: Arc<dyn Fn(u8, Vec<u8>) + Send + Sync>,
    pub news: Arc<News>,
    pub answer: Arc<dyn Fn(Question) + Send + Sync>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Set {
    pub on: bool,
    pub screen: bool,
    pub turned: bool,
    /// the address the calling side calls
    pub at: String,
    /// the own address the listening side uses (empty: the likely one)
    pub own: String,
    /// the player removed this device on the other one
    pub gone: bool,
    /// gaming PC: the second screen may not change anything (allowed when nothing was ever set)
    pub only_look: bool,
}

impl Set {
    fn of(v: &Value) -> Set {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").chars().take(80).collect::<String>();
        let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        Set { on: b("on"), screen: s("role") == "screen", turned: b("turned"), at: s("at"), own: s("own"), gone: b("gone"), only_look: v.get("acts") == Some(&json!(false)) }
    }
    fn json(&self) -> Value { json!({ "on": self.on, "role": if self.screen { "screen" } else { "game" }, "turned": self.turned, "at": self.at, "own": self.own, "gone": self.gone, "acts": !self.only_look }) }
    fn role(&self) -> Role { if self.screen { Role::Screen } else { Role::Game } }
    fn listens(&self) -> bool { self.screen != self.turned }
}

/// Why it does not run, when the reason is on this device and not on the way: `none` the gaming PC has no Journal folder,
/// `net` no address of a home network, `gone` the address the player chose is not this device's any more.
type No = &'static str;

pub struct Core {
    p: Places,
    set: Set,
    paired: bool,
    /// the key file was read (while it is off: only when the page first asks)
    known: bool,
    /// a pairing that is asked for (its settings become the saved ones when it is done)
    asked: Option<Set>,
    /// how the last pairing ended without success
    ended: Option<Why>,
    run: Option<Handle>,
    /// why the connection could not be started
    why: Option<Why>,
    no: No,
    seen: i64,
    looked: Instant,
    /// all the addresses it waits at
    doors: Vec<SocketAddr>,
    list: Option<(Instant, Vec<SocketAddr>)>,
}

impl Core {
    pub fn new(p: Places, saved: &Value) -> Core {
        let set = Set::of(saved);
        let mut c = Core { p, set, paired: false, known: false, asked: None, ended: None, run: None, why: None, no: "", seen: 0, looked: Instant::now(), doors: vec![], list: None };
        if c.set.on {
            c.look_paired();
            if c.paired {
                if c.set.screen { c.seen = super::newest_write(&c.dir()); }
                // (the first tick starts it, not the start of the app)
                c.looked = Instant::now() - RETRY;
            }
        }
        c
    }

    fn key_file(&self) -> PathBuf { self.p.local.join(keys::FILE) }
    fn dir(&self) -> PathBuf { self.p.local.join(folder::NAME) }
    fn look_paired(&mut self) {
        self.known = true;
        let k = Keys::load(&self.key_file());
        self.paired = matches!(&k, Ok(Some(k)) if k.peer.is_some_and(|p| p.role == self.set.role().other()));
        self.why = if k.is_err() { Some(Why::Keys) } else { None };
    }

    pub fn busy(&self) -> bool { self.active() || self.asked.is_some() }
    fn active(&self) -> bool { self.set.on && self.paired }
    pub fn screen(&self) -> bool { self.active() && self.set.screen }
    /// It cannot go on by itself on this device (the copy cannot be written, the key file is broken, a fault): then there is no copy to read, instead of an old one.
    fn dead(&self) -> bool {
        match &self.run { Some(h) => matches!(h.status().phase, Phase::Ended(_)), None => matches!(self.why, Some(Why::Folder | Why::Disk | Why::Keys | Why::NotPaired | Why::Removed | Why::Broken)) }
    }
    pub fn copy(&self) -> Option<PathBuf> { (self.screen() && (self.asked.is_some() || !self.dead())).then(|| self.dir()) }
    pub fn seen(&self) -> i64 { if self.copy().is_some() { self.seen } else { 0 } }
    fn up(&self) -> bool { self.asked.is_none() && self.run.as_ref().is_some_and(|h| h.status().phase == Phase::Connected) }
    pub fn link(&self) -> u8 { if !self.screen() { 0 } else if self.up() { 1 } else { 2 } }
    /// a gaming PC whose second screen may ask
    pub fn serves(&self) -> bool { self.active() && !self.set.screen }
    pub fn serving(&self) -> bool { self.serves() && self.up() }
    /// The other device's version, when it is connected and not ours: then its pages cannot be answered here, page and answer belong together.
    pub fn other(&self) -> Option<String> { if !self.up() { return None; } self.run.as_ref().and_then(|h| h.status().other_version).filter(|v| v != self.p.version) }

    /// The own addresses, the likely home one first.
    fn own(&mut self) -> Vec<SocketAddr> {
        if let Some((t, v)) = &self.list { if t.elapsed() < LIST { return v.clone(); } }
        let v = likely_first(addr::own(&self.p.rules, self.p.port));
        self.list = Some((Instant::now(), v.clone()));
        v
    }

    fn side(&mut self, s: &Set, mode: Mode) -> Result<Side, No> {
        self.doors.clear();
        if s.screen && s.turned {
            // (pairing with a typed address: this one and no other, so a wrong one is told at once)
            let a = addr::typed(&s.at, self.p.port);
            if s.at.is_empty() || mode == Mode::Run { return if self.own().is_empty() { Err("net") } else { Ok(Side::Find(a.filter(|a| self.p.rules.ok(a)), self.p.port)) }; }
        }
        if s.turned && !s.screen {
            self.doors = self.own();
            return self.doors.first().map(|a| Side::Listen(*a)).ok_or("net");
        }
        if !s.listens() {
            // (a wrong address is refused by the engine with its own reason)
            return Ok(Side::Call(addr::typed(&s.at, self.p.port).unwrap_or(SocketAddr::from(([0, 0, 0, 0], 0)))));
        }
        let v = self.own();
        // only where the player said: another address may lie in another network (a hotel, a VPN). The page offers it, he presses
        v.iter().find(|a| s.own.is_empty() || shown(a) == s.own).map(|a| Side::Listen(*a)).ok_or(if v.is_empty() { "net" } else { "gone" })
    }
    /// The address the page shows is the one that is meant: from then on it is his choice, not whatever comes first another day.
    fn settle(&mut self, s: &mut Set) { if s.listens() && !s.turned && s.own.is_empty() { s.own = self.own().first().map(shown).unwrap_or_default(); } }

    fn begin(&mut self, s: &Set, mode: Mode) {
        self.stop();
        self.looked = Instant::now();
        self.why = None;
        self.no = "";
        // (nobody comes any more: the page says so until the player removes the device here too)
        if s.gone && mode == Mode::Run { self.why = Some(Why::Removed); return; }
        if !s.screen && mode == Mode::Pair && (self.p.real)().is_none() { self.no = "none"; return; }
        let side = match self.side(s, mode) { Ok(x) => x, Err(n) => { self.no = n; return; } };
        let place = (self.p.place)();
        let folder = if s.screen { self.dir() } else { match &place { Some(d) => d.clone(), None => { self.no = "none"; return; } } };
        let (running, log) = (self.p.running.clone(), self.p.log.clone());
        match engine::start(Config {
            role: s.role(), side, mode, more: self.doors.iter().skip(1).copied().collect(), keys: self.key_file(), folder, game_folders: place.into_iter().collect(), running: Box::new(move || running()),
            asker: self.p.asker.clone(), heard: { let f = self.p.heard.clone(); Box::new(move |k, b| f(k, b)) }, news: self.p.news.clone(), answer: { let f = self.p.answer.clone(); Box::new(move |q| f(q)) },
            version: self.p.version.to_string(), rules: self.p.rules, times: self.p.times, fresh: self.p.fresh.clone(), log: Box::new(move |s| log(s)),
        }) {
            Ok(h) => self.run = Some(h),
            Err(w) => self.why = Some(w),
        }
    }

    fn stop(&mut self) { if let Some(mut h) = self.run.take() { h.stop(); } }

    /// Twice a second: a finished pairing goes on as a connection, a changed address is noticed, a start that failed is tried again.
    pub fn tick(&mut self) {
        let st = self.run.as_ref().map(|h| h.status());
        let met = st.as_ref().and_then(|s| s.met);
        if let Some(a) = self.asked.clone() {
            match st.map(|s| s.phase) {
                Some(Phase::Paired) => {
                    self.asked = None;
                    self.set = Set { on: true, only_look: self.set.only_look, ..a };
                    if let Some(m) = met { self.set.at = shown(&m); }
                    self.stop();
                    self.look_paired();
                    (self.p.save)(self.set.json());
                    self.seen = 0;
                    let s = self.set.clone();
                    self.begin(&s, Mode::Run);
                }
                Some(Phase::Ended(w)) => self.pair_over(Some(w)),
                None => { let w = self.why; self.pair_over(w); }
                _ => {}
            }
            return;
        }
        if !self.active() { return; }
        if let Some(s) = &st { if s.heard > 0 { self.seen = s.heard; } }
        if st.as_ref().is_some_and(|s| s.phase == Phase::Ended(Why::Removed)) {
            self.set.gone = true;
            (self.p.save)(self.set.json());
            let s = self.set.clone();
            self.begin(&s, Mode::Run);
            return;
        }
        // (the router gave the gaming PC another address and it was found there: it is looked for there first the next time)
        if let Some(m) = met.filter(|_| self.set.screen && self.set.turned && st.as_ref().is_some_and(|s| s.phase == Phase::Connected)).map(|m| shown(&m)) {
            if m != self.set.at { self.set.at = m; (self.p.save)(self.set.json()); }
        }
        let due = self.looked.elapsed();
        let again = match st.map(|s| s.phase) {
            None | Some(Phase::Off) | Some(Phase::Ended(_)) => due >= RETRY,
            Some(p) => {
                if due < LOOK { return; }
                self.looked = Instant::now();
                let s = self.set.clone();
                self.list = None;
                // (waiting at all its addresses: a new one counts, but never while the second screen is connected)
                if s.turned { if s.listens() && p != Phase::Connected && self.own() != self.doors { self.begin(&s, Mode::Run); } return; }
                let at = self.run.as_ref().and_then(|h| h.at);
                s.listens() && match (self.side(&s, Mode::Run), at) { (Ok(Side::Listen(a)), Some(b)) => a.ip() != b.ip(), _ => true }
            }
        };
        if again { let s = self.set.clone(); self.begin(&s, Mode::Run); }
    }

    /// The pairing ended without success, or was taken back. Nothing was saved. A pairing that was there before goes on.
    fn pair_over(&mut self, w: Option<Why>) {
        self.stop();
        self.asked = None;
        self.ended = w;
        if self.active() { self.looked = Instant::now() - RETRY; }
    }

    pub fn pair(&mut self, role: &str, turned: bool, at: &str, own: &str) {
        if self.paired && self.set.on { return; } // (Remove Device comes first)
        self.ended = None;
        let mut s = Set { only_look: self.set.only_look, on: false, screen: role == "screen", turned, at: at.trim().chars().take(80).collect(), own: own.chars().take(80).collect(), gone: false };
        self.settle(&mut s);
        self.begin(&s, Mode::Pair);
        if self.run.is_some() { self.asked = Some(s); } else { self.ended = self.why.take(); }
    }

    pub fn press(&mut self, digits: &str, yes: bool) { if let (Some(_), Some(h)) = (&self.asked, &self.run) { h.press(digits, yes); } }
    pub fn cancel(&mut self) { if self.asked.is_some() { self.pair_over(None); } self.ended = None; self.no = ""; }

    pub fn set_on(&mut self, on: bool) {
        if self.asked.is_some() { return; }
        self.look_paired();
        if on && !self.paired { return; }
        self.set.on = on;
        (self.p.save)(self.set.json());
        if on {
            if self.set.screen { self.seen = super::newest_write(&self.dir()); }
            let s = self.set.clone();
            self.begin(&s, Mode::Run);
        } else { self.stop(); self.why = None; self.no = ""; }
    }

    pub fn acts(&self) -> bool { !self.set.only_look }
    pub fn set_acts(&mut self, on: bool) { self.set.only_look = !on; (self.p.save)(self.set.json()); }

    /// Another address, or the other way round. No new digits: the keys stay.
    pub fn set_way(&mut self, turned: bool, at: &str, own: &str) {
        if self.asked.is_some() || !self.paired { return; }
        self.set.turned = turned;
        self.set.at = at.trim().chars().take(80).collect();
        self.set.own = own.chars().take(80).collect();
        let mut s = self.set.clone();
        self.settle(&mut s);
        self.set = s;
        (self.p.save)(self.set.json());
        if self.set.on { let s = self.set.clone(); self.begin(&s, Mode::Run); }
    }

    /// The other device is forgotten, this one gets a new key.
    pub fn unpair(&mut self) {
        if self.asked.is_none() { if let Some(mut h) = self.run.take() { h.bye(); } }
        self.stop();
        self.asked = None;
        self.ended = None;
        self.no = "";
        self.why = Keys::remove_peer(&self.key_file(), &tls::provider()).err();
        self.paired = false;
        self.set.on = false;
        self.set.gone = false;
        self.seen = 0;
        (self.p.save)(self.set.json());
    }
    /// GRAVITAS's own copy is deleted. A reader may hold a file for a moment: a few tries. True: nothing of it is left.
    pub fn forget(&mut self) -> bool {
        let d = self.dir();
        for wait in [0u64, 200, 500] {
            std::thread::sleep(Duration::from_millis(wait));
            if !d.exists() { return true; }
            let games: Vec<PathBuf> = (self.p.place)().into_iter().collect();
            if let Ok(o) = Own::open(&d, &games) { o.forget(); }
        }
        !d.exists()
    }

    /// `full`: the page itself asks. The cards on the home screen need no list of addresses (it is asked from Windows).
    pub fn json(&mut self, full: bool) -> Value {
        let st = self.run.as_ref().map(|h| h.status());
        if !self.known { self.look_paired(); }
        let pairing = self.asked.is_some();
        let (mut phase, mut digits) = ("off", String::new());
        if let Some(s) = &st {
            phase = match &s.phase {
                Phase::Waiting => "waiting", Phase::Calling => "calling", Phase::Paired => "paired", Phase::Connected => "connected", Phase::Ended(_) => "ended", Phase::Off => "off",
                Phase::Digits(d) => { digits = d.clone(); "digits" }
                Phase::Pressed(d) => { digits = d.clone(); "pressed" }
            };
        } else if self.active() { phase = "ended"; }
        let why = if let Some(w) = self.ended.filter(|_| !pairing) { Some(w) } else { self.why.or(st.as_ref().and_then(|s| s.last)) };
        let list: Vec<String> = if !full || phase == "connected" { vec![] } else { self.own().iter().map(shown).collect() };
        let cur = self.asked.as_ref().unwrap_or(&self.set);
        json!({
            "on": self.set.on, "acts": self.acts(), "paired": self.paired, "pairing": pairing, "role": if cur.screen { "screen" } else { "game" }, "turned": cur.turned, "at": cur.at, "own": cur.own,
            "listens": cur.listens(), "phase": phase, "digits": digits, "why": why.map(name), "failed": self.ended.is_some(), "no": self.no,
            "here": self.run.as_ref().and_then(|h| h.at).map(|a| shown(&a)), "list": list, "other": self.other(),
            "running": st.as_ref().and_then(|s| s.running), "version": st.as_ref().and_then(|s| s.other_version.clone()), "seen": self.seen(),
        })
    }
}

/// An address as the player reads and types it: without the port.
pub fn shown(a: &SocketAddr) -> String {
    match a { SocketAddr::V6(v) if v.scope_id() != 0 => format!("{}%{}", v.ip(), v.scope_id()), _ => addr::plain(a.ip()).to_string() }
}

/// The likely home address first: 192.168, then 10, then 172.16, then a cable between two devices, IPv6 last. An address that ends in .1 is mostly a card that
/// only exists inside this PC (Hyper-V, a VPN) or the router itself: it goes behind its kind.
pub fn likely_first(mut v: Vec<SocketAddr>) -> Vec<SocketAddr> {
    v.sort_by_key(|a| match addr::plain(a.ip()) {
        IpAddr::V4(i) => { let o = i.octets(); (match o[0] { 192 => 0, 10 => 1, 172 => 2, _ => 6 }) + if o[3] == 1 { 3 } else { 0 } }
        IpAddr::V6(_) => 9,
    });
    v
}

/// The name of a reason in the language files: "ss.why.<name>".
pub fn name(w: Why) -> &'static str {
    match w {
        Why::Address => "address", Why::Listen => "listen", Why::NotFound => "notfound", Why::Closed => "closed", Why::WrongKey => "wrongkey", Why::Junk => "junk",
        Why::Protocol => "protocol", Why::SameRole => "samerole", Why::NotPairing => "notpairing", Why::NotPaired => "notpaired", Why::Silent => "silent", Why::Removed => "removed", Why::Digits => "digits",
        Why::Window => "window", Why::Folder => "folder", Why::Disk => "disk", Why::Keys => "keys", Why::Broken => "broken",
    }
}
