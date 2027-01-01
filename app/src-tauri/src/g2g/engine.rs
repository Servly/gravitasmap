//! The one thread of G2G. It never waits for the other side: every socket is non-blocking, and between two looks the thread sleeps.
//! How long: 10 ms right after something happened, then twice as long each time, up to `Times::tick` with a device connected and `Times::idle` without.
//! `stop` wakes it, waits for its end, and with it every socket is closed: a matter of milliseconds. While it is dialling nobody waits for it: the thread ends by
//! itself when Windows gives the call up (`Times::connect`, 2 s at most), without a word sent and without having touched a file. Nothing listens unless `start` was called.
//!
//! On the listening side a stranger on the network can knock as often as he likes. What he gets: a few places in front of the door (`MAX_WAITING`,
//! at most `MAX_EACH` for one address), a fixed total time to show a key, messages of at most 256 bytes, and no word about why he was sent away.
//! The connected device is not disturbed by it. The paired device that knocks again takes the place of its own old connection (a PC that slept or fell over
//! does not have to wait until the old one is given up).
use super::addr::{self, Rules};
use super::ask::{Asker, Desk, News, Question, MAX_ASK, NEWS};
use super::find::{self, Ear};
use super::folder::Own;
use super::frame::{Msg, BIG};
use super::keys::{self, Keys, Peer};
use super::link::Link;
use super::pair::Pair;
use super::recv::Sink;
use super::send::Source;
use super::tls::{Allow, Tls};
use super::{Role, Why, PROTO};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Measured (31 Dec 2026): with 12 and 3 places somebody who knocks 250 times a second from the same address kept the real device out for good. A place must last
/// longer than an honest handshake (about 0.1 s) while TAKE_AT_ONCE new ones come in each look. One place costs some 20 KB, at most about 80.
pub(super) const MAX_WAITING: usize = 64;
pub(super) const MAX_EACH: usize = 32;
/// This many may be on their way to the digits at once: somebody who says Hello and nothing more does not keep the real device out. Digits are shown for one only.
const MAX_PAIRING: usize = 8;
/// new connections taken in one look
const TAKE_AT_ONCE: usize = 4;
/// messages handled in one look, so that one busy connection does not keep the door shut
const AT_ONCE: usize = 64;
const SHORT: Duration = Duration::from_millis(10);
/// with a page open on the second screen: this often at least, so that a question does not wait a quarter of a second at each end
const QUICK: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Listen(SocketAddr),
    Call(SocketAddr),
    /// calls the one it finds by itself at this port (find.rs). First the address where it was the last time, when there is one
    Find(Option<SocketAddr>, u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Pair, Run }

/// All waiting times in one place. The tests use shorter ones.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    /// connected, nothing happening: a look at the files and the socket
    pub tick: Duration,
    /// listening, nobody there
    pub idle: Duration,
    /// from the first contact to a checked key and a Hello, all together
    pub hello: Duration,
    /// pairing: from the Hello to the digits, only the two programs talk
    pub numbers: Duration,
    pub connect: Duration,
    /// a sign of life at least this often, and given up after this much silence
    pub alive: Duration,
    pub silence: Duration,
    /// what we said is not taken at all for this long: the connection is ended, so nothing piles up for somebody who does not read
    pub stuck: Duration,
    /// the player has this long to compare the digits
    pub press: Duration,
    /// the pairing window closes by itself
    pub window: Duration,
    pub tries: u32,
    /// calling again: first after this, then twice as long, never longer than `again_max`
    pub again: Duration,
    pub again_max: Duration,
    /// how long the copy of the old Journal stays after the new one came
    pub keep_old: Duration,
    /// "is the game running" is asked this often
    pub running: Duration,
}

impl Default for Times {
    fn default() -> Times {
        let s = Duration::from_secs;
        Times {
            tick: Duration::from_millis(250), idle: Duration::from_millis(500), hello: s(5), numbers: s(3), connect: s(2), alive: s(10), silence: s(25), stuck: s(8), press: s(60), window: s(180),
            tries: 3, again: s(1), again_max: s(30), keep_old: s(60), running: s(5),
        }
    }
}

pub struct Config {
    pub role: Role,
    pub side: Side,
    pub mode: Mode,
    /// Listen: more addresses of this device to wait at. One that cannot be used is left out
    pub more: Vec<SocketAddr>,
    /// the key file (keys.rs)
    pub keys: PathBuf,
    /// Game: the game's Journal folder, only read. Screen: the folder for the copy (folder.rs)
    pub folder: PathBuf,
    /// Screen: the game's real folders on this device, never written to
    pub game_folders: Vec<PathBuf>,
    /// Game: is the game running
    pub running: Box<dyn Fn() -> bool + Send>,
    /// the version of GRAVITAS that the other side is told
    pub version: String,
    pub rules: Rules,
    pub times: Times,
    /// Screen: up to this byte the copied Journal is the past (recv.rs, `PAST`)
    pub fresh: Arc<AtomicU64>,
    /// Screen: the questions of its pages
    pub asker: Arc<Asker>,
    /// Screen: what the Game tells without being asked (kind, the newest)
    pub heard: Box<dyn Fn(u8, Vec<u8>) + Send>,
    /// Game: answers a question. It is called on the connection's thread and must not wait: it hands the question to a thread of its own
    pub answer: Box<dyn Fn(Question) + Send>,
    /// Game: the news
    pub news: Arc<News>,
    /// one short line for the log. No key, no address, no game text is ever in it
    pub log: Box<dyn Fn(&str) + Send>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// listening, nobody there yet
    Waiting,
    /// calling, or waiting to call again (`Status::last` says what happened)
    Calling,
    /// these six digits are to be compared
    Digits(String),
    /// this player pressed, the other one has not yet
    Pressed(String),
    /// paired and saved, this pairing is over
    Paired,
    Connected,
    /// over, for this reason
    Ended(Why),
    /// stopped by us
    Off,
}

#[derive(Clone, Debug)]
pub struct Status {
    pub phase: Phase,
    /// why the last connection ended or was not made (kept while the next one is tried)
    pub last: Option<Why>,
    pub other_version: Option<String>,
    /// is the game running (Screen: what the Game said, None while not connected)
    pub running: Option<bool>,
    pub file: Option<String>,
    /// the copy has this many bytes
    pub have: u64,
    /// Game: read from the file and handed over so far. Screen: the size the Game told
    pub all: u64,
    /// connections since the start
    pub times: u32,
    /// the last true sign of the other side, Unix seconds (0: none yet). Written down when it came, not when its absence was noticed
    pub heard: i64,
    /// Find: where the other device was met
    pub met: Option<SocketAddr>,
}

struct Shared {
    st: Mutex<Status>,
    stop: AtomicBool,
    /// the player removed the other device: it is told before the end
    bye: AtomicBool,
    /// in the one call that cannot be interrupted
    dialling: AtomicBool,
    /// the digits the player answered for, and his answer
    press: Mutex<Option<(String, bool)>>,
}

impl Shared {
    fn st(&self) -> MutexGuard<'_, Status> { self.st.lock().unwrap_or_else(|e| e.into_inner()) }
}

pub struct Handle {
    sh: Arc<Shared>,
    join: Option<JoinHandle<()>>,
    /// where it really listens (the port, when 0 was asked for in a test)
    pub at: Option<SocketAddr>,
}

impl Handle {
    pub fn status(&self) -> Status { self.sh.st().clone() }
    /// The player's answer, together with the digits he was looking at: an answer to digits that are gone counts for nothing.
    pub fn press(&self, digits: &str, same: bool) {
        *self.sh.press.lock().unwrap_or_else(|e| e.into_inner()) = Some((digits.to_string(), same));
        self.wake();
    }
    /// Ends it, and the other device hears that it was removed here (when it is connected).
    pub fn bye(&mut self) { self.sh.bye.store(true, Ordering::SeqCst); self.stop(); }
    /// Ends it. After this no socket of ours is open, but for a call nobody has answered yet (see above).
    pub fn stop(&mut self) {
        self.sh.stop.store(true, Ordering::SeqCst);
        self.wake();
        // (the thread says "dialling" first and then looks at `stop`, here it is the other way round: one of the two always sees the other)
        if let Some(j) = self.join.take() { if !self.sh.dialling.load(Ordering::SeqCst) { let _ = j.join(); } }
    }
    fn wake(&self) { if let Some(j) = &self.join { j.thread().unpark(); } }
}
impl Drop for Handle { fn drop(&mut self) { self.stop(); } }

/// Starts it. Everything that can be refused at once is refused here, before a socket is opened.
pub fn start(cfg: Config) -> Result<Handle, Why> {
    let a = match cfg.side { Side::Listen(a) | Side::Call(a) => Some(a), Side::Find(a, _) => a };
    if a.is_some_and(|a| !cfg.rules.ok(&a)) { return Err(Why::Address); }
    let own = match cfg.role { Role::Screen => { let o = Own::open(&cfg.folder, &cfg.game_folders)?; o.trial()?; Some(o) } Role::Game => None };
    let prov = super::tls::provider();
    let keys = match cfg.mode {
        // (a new key is written only when the pairing is done)
        Mode::Pair => Keys::load_or_new(&cfg.keys, &prov)?,
        Mode::Run => Keys::load(&cfg.keys)?.ok_or(Why::NotPaired)?,
    };
    let allow = match (cfg.mode, keys.peer) {
        (Mode::Pair, _) => Allow::Anybody,
        (Mode::Run, Some(p)) if p.role == cfg.role.other() => Allow::Only(p.key),
        (Mode::Run, Some(_)) => return Err(Why::SameRole),
        (Mode::Run, None) => return Err(Why::NotPaired),
    };
    let tls = Tls::new(&keys.me, allow)?;
    let (door, at) = match cfg.side {
        Side::Listen(a) => {
            let all: Vec<_> = std::iter::once(a).chain(cfg.more.iter().copied()).map(|a| addr::listen(&cfg.rules, a)).collect();
            let first = all.iter().find_map(|l| l.as_ref().err().copied());
            let all: Vec<TcpListener> = all.into_iter().flatten().collect();
            let Some(l) = all.first() else { return Err(first.unwrap_or(Why::Listen)) };
            let at = l.local_addr().ok();
            (all, at)
        }
        _ => (vec![], None),
    };
    let phase = if !door.is_empty() { Phase::Waiting } else { Phase::Calling };
    let sh = Arc::new(Shared {
        st: Mutex::new(Status { phase, last: None, other_version: None, running: None, file: None, have: 0, all: 0, times: 0, heard: 0, met: None }),
        stop: AtomicBool::new(false), bye: AtomicBool::new(false), dialling: AtomicBool::new(false), press: Mutex::new(None),
    });
    let sh2 = sh.clone();
    let join = std::thread::Builder::new().name("GRAVITAS second screen".into()).spawn(move || {
        let sh = sh2.clone();
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut e = Engine { cfg, tls, keys, own, sh, tries: 0, asked: None, running: false, quick: false };
            let end = if door.is_empty() { e.call() } else { e.listen(door) };
            (e.cfg.log)(&format!("second screen: ended ({end:?})"));
            end
        })).unwrap_or(Phase::Ended(Why::Broken));
        let mut st = sh2.st();
        if let Phase::Ended(w) = end { st.last = Some(w); }
        st.phase = end;
        st.running = None;
    }).map_err(|_| Why::Broken)?;
    Ok(Handle { sh, join: Some(join), at })
}

fn unix() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

/// A connection that has not shown yet who it is.
struct Knock { link: Link, from: IpAddr, since: Instant, greeted: bool }

/// Connected and let in.
enum Work { Send(Source, Desk, [u64; NEWS]), Take(Sink) }
struct Live { link: Link, work: Work, heard: Option<Instant>, asker: Option<Arc<Asker>> }

impl Drop for Live { fn drop(&mut self) { if let Some(a) = &self.asker { a.up(None); } } }

/// Pairing with one device.
struct Pairing { from: IpAddr, link: Link, pair: Pair, peer: [u8; 32], since: Instant, counted: bool }

struct Engine {
    cfg: Config,
    tls: Tls,
    keys: Keys,
    own: Option<Own>,
    sh: Arc<Shared>,
    tries: u32,
    asked: Option<Instant>,
    running: bool,
    /// questions are on their way: look often
    quick: bool,
}

/// the sleep between two looks: short after something happened, longer and longer when nothing does
struct Nap(Duration);
impl Nap {
    fn rest(&mut self, busy: bool, max: Duration) {
        self.0 = if busy { SHORT } else { (self.0 * 2).min(max) };
        std::thread::park_timeout(self.0);
    }
}

impl Engine {
    fn tick(&self) -> Duration { if self.quick { QUICK.min(self.cfg.times.tick) } else { self.cfg.times.tick } }
    fn stopping(&self) -> bool { self.sh.stop.load(Ordering::SeqCst) }
    fn say(&self, s: &str) { (self.cfg.log)(s) }

    /// One look at a connection in front of the door. Some(version) = the key is checked and the Hello fits.
    fn greet(&self, k: &mut Knock) -> Result<Option<String>, Why> {
        k.link.pump()?;
        if !k.link.ready() {
            k.link.next()?;
            return if k.since.elapsed() > self.cfg.times.hello { Err(Why::Silent) } else { Ok(None) };
        }
        if !k.greeted {
            k.greeted = true;
            k.link.peer().ok_or(Why::WrongKey)?;
            k.link.send(&Msg::Hello { proto: PROTO, role: self.cfg.role, pairing: self.cfg.mode == Mode::Pair, version: self.cfg.version.clone() })?;
        }
        match k.link.next()? {
            Some(Msg::Hello { proto, role, pairing, version }) => {
                if proto != PROTO { let _ = k.link.send(&Msg::OtherProtocol); k.link.close(); return Err(Why::Protocol); }
                if role != self.cfg.role.other() { return Err(Why::SameRole); }
                if pairing != (self.cfg.mode == Mode::Pair) { return Err(Why::NotPairing); }
                Ok(Some(version))
            }
            Some(Msg::OtherProtocol) => Err(Why::Protocol),
            Some(_) => Err(Why::Junk),
            None if k.since.elapsed() > self.cfg.times.hello => Err(Why::Silent),
            None => Ok(None),
        }
    }

    fn live(&mut self, mut link: Link, version: String) -> Live {
        let work = match (&self.own, self.cfg.role) {
            (Some(own), Role::Screen) => { link.limit(BIG); Work::Take(Sink::new(own.clone(), self.cfg.times.keep_old, self.cfg.fresh.clone())) }
            _ => { link.limit(MAX_ASK + 1); Work::Send(Source::new(&self.cfg.folder, self.cfg.times.tick, self.cfg.times.alive), Desk::new(std::thread::current()), [0; NEWS]) }
        };
        self.cfg.news.wake(Some(std::thread::current()));
        let mut st = self.sh.st();
        st.phase = Phase::Connected;
        st.last = None;
        st.other_version = Some(version);
        st.times += 1;
        drop(st);
        self.say("second screen: connected");
        // (after "connected" is there for everybody to see: a question may come from now on)
        let asker = (self.cfg.role == Role::Screen).then(|| self.cfg.asker.clone());
        if let Some(a) = &asker { a.up(Some(std::thread::current())); }
        Live { link, work, heard: None, asker }
    }

    /// We end it.
    fn part(&self, l: &mut Live) {
        if self.sh.bye.load(Ordering::SeqCst) && l.link.send(&Msg::Bye).is_ok() {
            let until = Instant::now() + Duration::from_millis(500);
            // (what he says meanwhile is taken and not used: a socket that is closed with something unread in it takes our last word away. He goes when he has heard it)
            while Instant::now() < until && l.link.pump().is_ok() && l.link.next().is_ok() { std::thread::park_timeout(SHORT); }
        }
        l.link.close();
    }

    /// One look at the connected device. True when something happened.
    fn drive(&mut self, l: &mut Live) -> Result<bool, Why> {
        let now = Instant::now();
        let mut busy = l.link.pump()?;
        if l.heard != Some(l.link.heard) { l.heard = Some(l.link.heard); self.sh.st().heard = unix(); }
        match &mut l.work {
            Work::Take(sink) => {
                let r = (|| {
                    for _ in 0..AT_ONCE {
                        match l.link.next()? {
                            Some(Msg::Answer { id, how, bytes }) => { busy = true; self.cfg.asker.take(id, how, bytes)? }
                            Some(Msg::News { kind, bytes }) => { busy = true; (self.cfg.heard)(kind, bytes) }
                            Some(Msg::Bye) => return Err(Why::Removed),
                            Some(m) => { busy = true; sink.take(m, now)? }
                            None => break,
                        }
                    }
                    Ok(())
                })();
                let r = r.and(sink.tick(now));
                // (a Game that takes nothing gets no pile of answers: one is owed, not one for each message)
                if l.link.idle_out() { if let Some(m) = sink.answer() { l.link.send(&m)?; } }
                while l.link.idle_out() { let Some(m) = self.cfg.asker.next() else { break }; busy = true; l.link.send(&m)?; }
                self.quick = self.cfg.asker.waits();
                let mut st = self.sh.st();
                st.running = sink.running;
                if st.file.as_deref() != sink.file() { st.file = sink.file().map(String::from); }
                st.have = sink.have();
                st.all = sink.size;
                drop(st);
                r?;
            }
            Work::Send(src, desk, told) => {
                while let Some(m) = l.link.next()? {
                    busy = true;
                    match m {
                        Msg::Have { gen, n } => if let Some(m) = src.have(gen, n)? { l.link.send(&m)?; },
                        Msg::Ask { id, name, args } => (self.cfg.answer)(desk.take(id, name, args)?),
                        Msg::Bye => return Err(Why::Removed),
                        _ => return Err(Why::Junk),
                    }
                }
                if self.asked.map_or(true, |t| t.elapsed() >= self.cfg.times.running) {
                    self.asked = Some(now);
                    self.running = (self.cfg.running)();
                }
                let mut data = false;
                for _ in 0..AT_ONCE {
                    if !l.link.idle_out() { break; }
                    // first what the game writes and the signs of life, then the news, then one piece of an answer. A long Journal takes turns with the other two
                    let mut m = if data { self.cfg.news.next(told).or_else(|| desk.piece()) } else { None };
                    if m.is_none() { m = src.next(now, self.running); data = matches!(m, Some(Msg::Data(_))); } else { data = false; }
                    let Some(m) = m.or_else(|| self.cfg.news.next(told)).or_else(|| desk.piece()) else { break };
                    busy = true;
                    l.link.send(&m)?;
                }
                // (a page is open over there: a look every few hundredths of a second instead of four times a second)
                self.quick = desk.lively(now);
                let mut st = self.sh.st();
                st.running = Some(self.running);
                if st.file.as_deref() != src.file() { st.file = src.file().map(String::from); }
                st.have = src.have;
                st.all = src.pos();
            }
        }
        if l.link.heard.elapsed() > self.cfg.times.silence { return Err(Why::Silent); }
        if l.link.stuck() > self.cfg.times.stuck { return Err(Why::Silent); }
        Ok(busy)
    }

    /// Removed on the other device, or the copy cannot be written: calling or waiting again would only show "connected" for a moment. It ends here, core.rs looks again after a while.
    fn over(&self, w: Why) -> bool { w == Why::Removed || (self.cfg.role == Role::Screen && matches!(w, Why::Folder | Why::Disk)) }

    /// The connection is over: what the page shows, and the file handles are closed with it.
    fn lost(&mut self, w: Why) {
        self.say(&format!("second screen: connection ended ({w:?})"));
        let mut st = self.sh.st();
        st.phase = if matches!(self.cfg.side, Side::Listen(_)) { Phase::Waiting } else { Phase::Calling };
        st.last = Some(w);
        st.running = None;
    }

    // ----- pairing -----
    fn pairing(&mut self, mut k: Knock) -> Result<Pairing, Why> {
        let peer = k.link.peer().ok_or(Why::WrongKey)?;
        let pair = Pair::new(self.cfg.role, self.tls.me, peer, k.link.channel()?, keys::random(&super::tls::provider())?);
        if let Some(m) = pair.first() { k.link.send(&m)?; }
        Ok(Pairing { from: k.from, link: k.link, pair, peer, since: Instant::now(), counted: false })
    }

    /// One look at a pairing. Ok(true): both pressed and the device is saved.
    fn compare(&mut self, p: &mut Pairing) -> Result<bool, Why> {
        p.link.pump()?;
        loop {
            let m = match p.link.next() {
                Ok(Some(m)) => m,
                Ok(None) => break,
                // (the other side was done first and has gone: its last word was "Same", and that is all we need)
                Err(_) if p.pair.done() => break,
                Err(w) => return Err(w),
            };
            // (his first word makes it a try. Every try of this window counts, one after the other or all at once: at the limit nobody gets a number any more)
            if !p.counted && self.tries >= self.cfg.times.tries { return Err(Why::Window); }
            let back = p.pair.take(&m)?;
            if p.pair.counts() && !p.counted { p.counted = true; self.tries += 1; }
            if let Some(m) = back { p.link.send(&m)?; }
        }
        // before the digits are there only the programs talk, after that the player has his time
        let time = if p.pair.digits().is_some() { self.cfg.times.press } else { self.cfg.times.numbers };
        if p.since.elapsed() > time { return Err(Why::Digits); }
        if let Some(d) = p.pair.digits().map(String::from) {
            let pressed = self.sh.press.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some((for_these, same)) = pressed {
                if for_these == d {
                    if !same { return Err(Why::Digits); }
                    if let Some(m) = p.pair.yes() { p.link.send(&m)?; }
                }
            }
            let ph = if p.pair.said_yes() { Phase::Pressed(d) } else { Phase::Digits(d) };
            let mut st = self.sh.st();
            if st.phase != ph { st.phase = ph; st.last = None; }
        }
        if !p.pair.done() { return Ok(false); }
        let k = Keys { me: self.keys.me.clone(), peer: Some(Peer { key: p.peer, role: self.cfg.role.other() }) };
        k.save(&self.cfg.keys)?;
        self.say("second screen: paired");
        // our own "Same" must still arrive: the last bytes leave, then the other side ends it, or two seconds are over
        let until = Instant::now() + Duration::from_secs(2);
        p.link.close();
        while Instant::now() < until && !self.stopping() && p.link.pump().is_ok() && !matches!(p.link.next(), Err(_)) { std::thread::park_timeout(SHORT); }
        Ok(true)
    }

    // ----- the two sides -----
    /// Who is meant when this device is asked for, or asks: the paired one, or anybody while pairing.
    fn meant(&self, me: bool) -> Option<[u8; 32]> { if self.cfg.mode == Mode::Pair { None } else if me { Some(self.tls.me) } else { self.keys.peer.as_ref().map(|p| p.key) } }

    fn listen(&mut self, door: Vec<TcpListener>) -> Phase {
        let ears: Vec<Ear> = door.iter().filter_map(|d| Ear::open(&self.cfg.rules, d.local_addr().ok()?, self.cfg.role, self.meant(true))).collect();
        let opened = Instant::now();
        let mut knocks: Vec<Knock> = Vec::new();
        let mut live: Option<Live> = None;
        let mut pairing: Vec<Pairing> = Vec::new();
        let mut nap = Nap(SHORT);
        loop {
            if self.stopping() { if let Some(l) = &mut live { self.part(l); } return Phase::Off; }
            let mut busy = false;
            for e in &ears { e.look(); }
            for (sock, from) in door.iter().flat_map(|d| (0..TAKE_AT_ONCE).map_while(|_| d.accept().ok())) {
                busy = true;
                if let Some(k) = self.knock(sock, from) {
                    let there: Vec<IpAddr> = knocks.iter().map(|x| x.from).collect();
                    if let Some(i) = who_goes(&there, k.from) { knocks.remove(i); }
                    knocks.push(k);
                }
            }
            let mut i = 0;
            while i < knocks.len() {
                match self.greet(&mut knocks[i]) {
                    Ok(None) => i += 1,
                    // (both players chose the same: the caller knows it already, here it is said too. It is a word on the page, nothing else happens)
                    Err(w) => { knocks.remove(i); if self.cfg.mode == Mode::Pair && w == Why::SameRole { self.sh.st().last = Some(w); } }
                    Ok(Some(version)) => {
                        let k = knocks.remove(i);
                        busy = true;
                        if self.cfg.mode == Mode::Run {
                            if live.take().is_some() { self.say("second screen: the device came back, its old connection is dropped"); }
                            live = Some(self.live(k.link, version));
                        } else if self.tries < self.cfg.times.tries && !pairing.iter().any(|p| p.pair.digits().is_some()) {
                            // (while digits are shown, everybody else is sent away. Before that the oldest one makes room, his own address first)
                            if pairing.len() >= MAX_PAIRING { let old = pairing.iter().position(|p| p.from == k.from).unwrap_or(0); pairing.remove(old); }
                            pairing.extend(self.pairing(k).ok());
                        }
                    }
                }
            }
            let mut i = 0;
            while i < pairing.len() {
                let r = self.compare(&mut pairing[i]);
                let shown = pairing[i].pair.digits().is_some();
                match r {
                    Ok(true) => return Phase::Paired,
                    // (the first one with digits is the one the player sees)
                    Ok(false) if shown => { pairing.swap(0, i); pairing.truncate(1); break; }
                    Ok(false) => i += 1,
                    Err(Why::Keys) => return Phase::Ended(Why::Keys),
                    // (one who never came to the digits was never on the page, so his end is not either)
                    Err(w) => { pairing.remove(i); if shown { self.lost(w); } }
                }
            }
            // (the time is over also while digits are shown. After the last try the window closes as soon as that try is over)
            if self.cfg.mode == Mode::Pair && (opened.elapsed() > self.cfg.times.window || (self.tries >= self.cfg.times.tries && !pairing.iter().any(|p| p.counted))) { return Phase::Ended(Why::Window); }
            if let Some(l) = &mut live {
                match self.drive(l) { Ok(b) => busy |= b, Err(w) => { live = None; self.lost(w); if self.over(w) { return Phase::Ended(w); } } }
            }
            let max = if !knocks.is_empty() || !pairing.is_empty() { SHORT * 5 } else if live.is_some() { self.tick() } else { self.cfg.times.idle };
            nap.rest(busy, max);
        }
    }

    /// Somebody is at the door. Not from a home network: gone, without an answer.
    fn knock(&self, sock: TcpStream, from: SocketAddr) -> Option<Knock> {
        if !self.cfg.rules.ok(&from) || addr::fence(&sock).is_err() { return None; }
        let link = Link::new(sock, self.tls.answer().ok()?).ok()?;
        Some(Knock { link, from: addr::plain(from.ip()), since: Instant::now(), greeted: false })
    }

    fn call(&mut self) -> Phase {
        let (mut to, port) = match self.cfg.side { Side::Call(a) => (Some(a), None), Side::Find(a, p) => (a, Some(p)), Side::Listen(_) => return Phase::Ended(Why::Broken) };
        let mut again = self.cfg.times.again;
        let (opened, mut lost) = (Instant::now(), false);
        loop {
            if let (Some(port), true) = (port, lost || to.is_none()) {
                let Ok(n) = keys::random(&super::tls::provider()) else { return Phase::Ended(Why::Broken) };
                let sh = self.sh.clone();
                if let Some(a) = find::seek(&self.cfg.rules, port, self.cfg.role, self.meant(false), n[..16].try_into().unwrap(), || sh.stop.load(Ordering::SeqCst)) { to = Some(a); }
            }
            let began = Instant::now();
            let ups = self.sh.st().times;
            let end = match to { Some(a) => self.one_call(a), None => Err(Why::NotFound) };
            if self.stopping() { return Phase::Off; }
            let w = match end { Ok(()) => return Phase::Paired, Err(w) => w };
            // pairing is one call for one press of the button, it does not try again by itself. Only a search goes on until the other player pressed his button too
            if self.cfg.mode == Mode::Pair {
                if port.is_none() || !matches!(w, Why::NotFound | Why::NotPairing) { return Phase::Ended(w); }
                if opened.elapsed() > self.cfg.times.window { return Phase::Ended(w); }
                (to, self.sh.st().last) = (None, None);
                std::thread::park_timeout(self.cfg.times.again / 4);
                continue;
            }
            lost = self.sh.st().times == ups;
            let was_up = self.sh.st().phase == Phase::Connected;
            self.lost(w);
            if self.over(w) { return Phase::Ended(w); }
            // (a connection that held for a while: the next one is tried soon)
            if was_up && began.elapsed() > Duration::from_secs(10) { again = self.cfg.times.again; }
            let until = Instant::now() + again;
            while Instant::now() < until && !self.stopping() { std::thread::park_timeout(until.saturating_duration_since(Instant::now())); }
            if self.stopping() { return Phase::Off; }
            again = (again * 2).min(self.cfg.times.again_max);
        }
    }

    /// One connection from its beginning to its end. Ok only for a finished pairing.
    fn one_call(&mut self, to: SocketAddr) -> Result<(), Why> {
        self.sh.dialling.store(true, Ordering::SeqCst);
        if self.stopping() { return Err(Why::Closed); }
        let sock = TcpStream::connect_timeout(&to, self.cfg.times.connect);
        self.sh.dialling.store(false, Ordering::SeqCst);
        // (stopped meanwhile: whoever stopped it may have gone on already, so nothing is said and nothing is touched)
        if self.stopping() { return Err(Why::Closed); }
        let sock = sock.map_err(|_| Why::NotFound)?;
        addr::fence(&sock).map_err(|_| Why::Broken)?;
        let mut k = Knock { link: Link::new(sock, self.tls.call(&to)?)?, from: to.ip(), since: Instant::now(), greeted: false };
        let mut nap = Nap(SHORT);
        let version = loop {
            if self.stopping() { return Err(Why::Closed); }
            if let Some(v) = self.greet(&mut k)? { break v; }
            nap.rest(true, SHORT);
        };
        self.sh.st().met = Some(to);
        if self.cfg.mode == Mode::Pair {
            let mut p = self.pairing(k)?;
            loop {
                if self.stopping() { return Err(Why::Closed); }
                if self.compare(&mut p)? { return Ok(()); }
                nap.rest(false, SHORT * 5);
            }
        }
        let mut l = self.live(k.link, version);
        loop {
            if self.stopping() { self.part(&mut l); return Err(Why::Closed); }
            let busy = self.drive(&mut l)?;
            nap.rest(busy, self.tick());
        }
    }
}

/// Room for one more in front of the door: first the oldest of the same address, when that address has its share, else the oldest of all.
pub(super) fn who_goes(there: &[IpAddr], from: IpAddr) -> Option<usize> {
    if there.iter().filter(|x| **x == from).count() >= MAX_EACH { return there.iter().position(|x| *x == from); }
    (there.len() >= MAX_WAITING).then_some(0)
}
