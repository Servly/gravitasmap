//! LOCAL INSTANCE (was LOOKOUT): who is in your instance right now, one line per commander: `CMDR Name   (NN ms) In local`.
//! v0.9.78: no country any more (Burak, 7 Dec 2026: players could insult each other over where someone connects from). The address lines of the
//! netLog are not used (an address is never taken from any line) and the app has no country table.
//!
//! Sources (all READ ONLY, never written, renamed, moved, locked or deleted):
//! - the game's netLog (Logs folder of the game), followed by byte offset, newest file only: who joins and leaves your Island (the game's word for an
//!   instance) and their machine id. Many lines hold an address behind the machine number: it is never taken, kept or sent.
//! - the Journal: names (WingAdd, WingJoin). A group I join: link.rs ties each name to its machine. One who comes later: by the time, only when it is
//!   unambiguous. What is left of people who came together goes by the order and is shown with a question mark (`? CMDR Name`).
//! Without a sure name a commander shows as `Player N`.
//! It is a normal HUD window ("lookout", off by default), drawn like the others.

mod link;

use crate::i18n::I18n;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Clone)]
pub enum Ev {
    /// I joined an Island (id, my machine id)
    IJoin(String, u64),
    /// someone joined a session: (type, session id, machine id)
    Join(String, String, u64),
    /// someone left a session (session id, machine id)
    Left(String, u64),
    /// I left a session
    ILeft(String),
    /// a packet from this machine
    Seen(u64),
    /// the game starts loading an operation (`[Operation <id>] Preparing to load into operation`)
    OpStart(u64),
    /// an operation is cleared (`[Operation <id>]ClearCurrentOperation`): not always the running one
    OpEnd(u64),
    /// I joined a wing session (a lobby, a wing): its session id
    IWing(String),
    /// v0.9.79: an invite is open (`[Wing] inviting User`, sent, or `[Wing] Wing - Received friend invite`): the game puts the other machine into the
    /// wing session at once, BEFORE the invite is accepted (Burak, 8 Dec 2026: Cyanidex showed 'In wing' while the invite was still open)
    WingInvite,
    /// the wing really took someone in: `Adding wing member`, `New joiner (`, `Accepting invite to wing session`, `Wing Member (`
    WingOk,
    /// the open invite is over without a joiner: `member removed from invite list`, `Left Wing`
    WingInviteGone,
}

fn digits(s: &str) -> Option<(u64, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 { return None; }
    Some((s[..n].parse().ok()?, &s[n..]))
}

/// The line's time of day in seconds (GMT), from `{HH:MM:SSGMT 123.456s}`.
pub fn line_time(line: &str) -> Option<u32> {
    let b = line.as_bytes();
    if b.len() < 9 || b[0] != b'{' || b[3] != b':' || b[6] != b':' { return None; }
    let p = |i: usize| -> Option<u32> { Some(((b[i] as char).to_digit(10)? * 10) + (b[i + 1] as char).to_digit(10)?) };
    Some(p(1)? * 3600 + p(4)? * 60 + p(7)?)
}

/// The operation's number in `[Operation <id>]` (0: none written).
fn op_no(line: &str) -> u64 {
    line.find("[Operation ").and_then(|i| digits(&line[i + 11..])).map_or(0, |d| d.0)
}

/// What one netLog line says, if it says anything this panel needs.
pub fn parse(line: &str) -> Option<Ev> {
    if line.contains("[Operation") {
        if line.contains("Preparing to load into operation") { return Some(Ev::OpStart(op_no(line))); }
        if line.contains("]ClearCurrentOperation") && !line.contains("ClearCurrentOperationData") { return Some(Ev::OpEnd(op_no(line))); }
        return None;
    }
    if line.contains("[Wing]") {
        if line.contains("] inviting User") || line.contains("Wing - Received friend invite") { return Some(Ev::WingInvite); }
        if line.contains("Wing - Adding wing member") || line.contains("Wing - New joiner (") || line.contains("Wing - Accepting invite to wing session") || line.contains("Wing - Wing Member (") { return Some(Ev::WingOk); }
        if line.contains("member removed from invite list") || line.contains("= Left Wing =") { return Some(Ev::WingInviteGone); }
        return None;
    }
    if let Some(i) = line.find("JoinSession:") {
        let mine = i > 0 && line.as_bytes()[i - 1] == b'I';
        let rest = &line[i + 12..];
        let (ty, rest) = rest.split_once(": ")?;
        let (sess, rest) = rest.split_once(": ")?;
        let (id, _) = digits(rest)?;
        return Some(if mine {
            if ty == "Island" { Ev::IJoin(sess.to_string(), id) } else if ty == "WingSession" { Ev::IWing(sess.to_string()) } else { return None }
        } else {
            Ev::Join(ty.to_string(), sess.to_string(), id)
        });
    }
    if let Some(i) = line.find("LeftSession(") {
        let mine = i > 0 && line.as_bytes()[i - 1] == b'I';
        let rest = &line[i + 12..];
        let rest = &rest[rest.find("): ")? + 3..];
        let (sess, rest) = rest.split_once(": ")?;
        if mine { return Some(Ev::ILeft(sess.to_string())); }
        let (id, _) = digits(rest)?;
        return Some(Ev::Left(sess.to_string(), id));
    }
    if let Some(i) = line.find("} From ") {
        let (id, rest) = digits(&line[i + 7..])?;
        if rest.starts_with(" IP4:") { return Some(Ev::Seen(id)); }
    }
    None
}

/// The <Sessions> part of a bookmark: for the Island I am in, each peer's `srtt=NNms`, `Comp:XXX` and `loss=N%`. Only that part is looked at.
pub fn parse_pings(text: &str, island: &str) -> Vec<(u64, Ping)> {
    let Some(a) = text.find("<Sessions>") else { return Vec::new() };
    let part = &text[a..];
    let part = &part[..part.find("</Sessions>").unwrap_or(part.len())];
    let mut out: Vec<(u64, Ping)> = Vec::new();
    let mut in_island = false;
    let mut peer: Option<u64> = None;
    let mut cur = Ping { ms: 0, comp: String::new(), loss: 0.0, var: 0 };
    let mut have_ms = false;
    let mut flush = |peer: &mut Option<u64>, cur: &mut Ping, have: &mut bool, out: &mut Vec<(u64, Ping)>| {
        if let (Some(id), true) = (*peer, *have) { out.push((id, cur.clone())); }
        *peer = None;
        *have = false;
        *cur = Ping { ms: 0, comp: String::new(), loss: 0.0, var: 0 };
    };
    for line in part.lines() {
        if let Some(rest) = line.strip_prefix("Session ") {
            flush(&mut peer, &mut cur, &mut have_ms, &mut out);
            let id = rest.split_whitespace().next().unwrap_or("");
            in_island = (rest.contains("'Island'") && id.eq_ignore_ascii_case(island)) || rest.contains("'WingSession'"); // (the wing's own session too: the lobby and the wing in another instance)
            continue;
        }
        if !in_island { continue; }
        if let Some((id, rest)) = digits(line) {
            if rest.starts_with(" x ") {
                flush(&mut peer, &mut cur, &mut have_ms, &mut out);
                if !rest.contains("ThisMachine") { peer = Some(id); }
                continue;
            }
        }
        if peer.is_some() {
            // (" srtt=" with its space: the next line has "acksrtt=0.15", a different number)
            if let Some(i) = line.find(" srtt=") {
                if let Some((ms, _)) = digits(&line[i + 6..]) { cur.ms = ms as u32; have_ms = true; }
                if let Some(v) = line.find(" rttvar=") { if let Some((n, _)) = digits(&line[v + 8..]) { cur.var = n as u32; } }
                if let Some(c) = line.find("Comp:") {
                    cur.comp = line[c + 5..].chars().take_while(|ch| ch.is_ascii_alphabetic()).collect();
                }
            }
            if let Some(i) = line.find("loss=") {
                let t: String = line[i + 5..].chars().take_while(|ch| ch.is_ascii_digit() || *ch == '.').collect();
                cur.loss = t.parse().unwrap_or(0.0);
            }
        }
    }
    flush(&mut peer, &mut cur, &mut have_ms, &mut out);
    out
}

/// The time of day in seconds, GMT, from the machine's clock (not in the tests: they bring their own times).
fn wall_secs() -> Option<u32> {
    if cfg!(test) { return None; }
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some((s % 86400) as u32)
}

/// How many dots after "Scanning": 0, 1, 2, 3, then round again.
pub fn dots(ms: u128) -> usize { ((ms / DOT_MS) % 4) as usize }

/// Milliseconds since the first card was made (one clock for every card, so the dots go together).
fn scan_ms(now: Instant) -> u128 {
    static T0: OnceLock<Instant> = OnceLock::new();
    now.saturating_duration_since(*T0.get_or_init(|| now)).as_millis()
}

const POLL: Duration = Duration::from_millis(1500);
const FIND_EVERY: Duration = Duration::from_secs(15);
/// a gap in the reading longer than this is a pause (the windows were off), not a busy moment: its warnings make no sound (a Preview is 60 s at most)
const LATE: Duration = Duration::from_secs(70);
const START_TAIL: u64 = 8 << 20;
const READ_MAX: u64 = 4 << 20;
/// after the operation starts, a join into an empty instance is no warning for this long (the wing list is still filling)
const OP_QUIET: Duration = Duration::from_secs(25);
/// wing machines that came in within this of each other came "together"
const SAME_MOMENT: Duration = Duration::from_secs(3);
/// a wing machine is looked at only this long after it came in: whoever came together with it has been read by then
const SETTLE: Duration = Duration::from_secs(4);
/// v0.9.78: a name and a wing machine belong together only when each is the other's nearest in time, and no more than this apart (the Journal
/// can say WingJoin about 35 s after the netLog's wing join: 6 Dec 2026, 08:27:09 netLog, 08:27:44 Journal)
const NAME_NEAR: Duration = Duration::from_secs(60);
/// ... and the next name (or machine) must be at least this much further away (the Journal and the netLog count whole seconds)
const NAME_LEAD: Duration = Duration::from_secs(2);
/// at the start of an operation the Journal says the names again, in an order that is not the order the machines come back in: no binding then
const OP_BIND_WAIT: Duration = Duration::from_secs(40);
const NAME_LIFE: Duration = Duration::from_secs(300);
const ROWS_MAX: usize = 8;
/// a commander who left stays in the list this long, with the seconds since
const LEFT_SHOWN: Duration = Duration::from_secs(60);
/// a packet newer than this = "still here"
const HERE_S: u32 = 15;
/// How long the warning stays when its window has no duration of its own.
pub const WARN_S: u64 = 5;
/// the <Sessions> part is near the top of a bookmark: only this much of the file is read
/// one more dot every this many milliseconds
const DOT_MS: u128 = 700;
/// the card's width in pixels (a card is 330 by default: one line per commander needs less)
const CARD_W: f64 = 280.0;
const BM_HEAD: u64 = 160 * 1024;

/// What a bookmark (Ctrl+L) said about one peer: the round trip in ms, the way it is connected, the loss, how much the round trip still moves (rttvar).
#[derive(Clone, Debug, PartialEq)]
pub struct Ping { pub ms: u32, pub comp: String, pub loss: f32, pub var: u32 }

/// v0.9.79: the colour of a ping, kind on purpose (Burak: it must not keep people from playing together, a doubt counts for the better).
/// Frontier's support page 'Network Options & Configuration' (read 7 Dec 2026): ping above 500 ms 'somewhat high', above 1000 ms 'too high';
/// packet loss above 1 % 'very high', above 2 % 'too high'. Burak's 112 Ctrl+L readings (notes/netlog-analysis.md): a player's round trip is
/// steady within +-5 ms for tens of minutes, but in the first minute after a join rttvar is 40-250 and the round trip is too high: not settled.
/// grey = not settled yet, press Ctrl+L again (rttvar 50 or more, or the game's 1000 ms / 0 placeholder of a link with no measurement).
/// red = round trip 500 ms or more, or loss above 2 %. yellow = 250 ms or more, or loss above 1 %. green = the rest.
pub fn grade(p: &Ping) -> &'static str {
    if p.var >= 50 || (p.ms >= 1000 && p.var == 0) { return "grey"; }
    if p.ms >= 500 || p.loss > 2.0 { return "red"; }
    if p.ms >= 250 || p.loss > 1.0 { return "yellow"; }
    "green"
}

/// The colour of each grade on the HUD (green and red as the HUD's own tones; no orange, that is the HUD's colour).
pub fn grade_colour(g: &str) -> &'static str {
    match g { "green" => "#3ddc84", "yellow" => "#ffe14d", "red" => "#ff4d5e", _ => "#9aa0a6" }
}

/// The ms part of a row and its colour: "(169 ms)", or "(169 ms, 2.6% loss)" when the loss is above 1 %.
fn ms_cell(p: &Ping, tr: &I18n) -> Value {
    let t = if p.loss > 1.0 { format!("({} ms, {:.1}% {})", p.ms, p.loss, tx(tr, "lk.loss", &[])) } else { format!("({} ms)", p.ms) };
    json!([t, grade_colour(grade(p))])
}

#[derive(Default)]
pub struct Lookout {
    pub on: bool,
    /// set by the live app only (the parity tests, which turn every window on, never see this window)
    pub armed: bool,
    dir: Option<PathBuf>,
    file: Option<PathBuf>,
    pos: u64,
    last_find: Option<Instant>,
    last_poll: Option<Instant>,
    me: Option<u64>,
    island: Option<String>,
    islands: HashSet<String>,
    /// who is in my Island, in the order they came
    members: Vec<u64>,
    /// the log time (seconds of the day) of the last packet from a machine (only a verbose log has packets)
    seen: HashMap<u64, u32>,
    names: HashMap<u64, String>,
    /// 28 Dec 2026: the sure way for a group that is there at once (link.rs), and the names it gives right now (they come before all others)
    link: link::Link,
    linked: HashMap<u64, String>,
    pending: Vec<(String, Instant)>,
    /// the log's clock laid on the steady clock once: (a log time of day, the instant it was read). Names and joins are dated by their own log times, so a late read of either does not move them apart
    epoch: Option<(u32, Instant)>,
    last_diag: (usize, usize),
    added: HashSet<String>,
    /// my own commander name (never a name to bind)
    cmdr: Option<String>,
    /// an operation is running (from the load screen to the clear): when it started
    op: Option<Instant>,
    /// the running operation's number: only its own clear ends it
    op_no: u64,
    /// the wing session's machines during an operation: they stay in it through every jump and drop
    wing: Vec<u64>,
    wing_sess: Option<String>,
    /// v0.9.79: an invite is open, and the machines that came into the wing session meanwhile (with the time they came): not in the wing yet
    invite: bool,
    wing_wait: Vec<(u64, Instant)>,
    /// the game is in a menu (the Journal said MainMenu and nothing since has put me back in the world): set by the host
    pub menu: bool,
    wing_t: HashMap<u64, Instant>,
    /// names and machines that came together and cannot be told apart: left alone, so the ones after them still bind
    unsure: HashSet<String>,
    unsure_m: HashSet<u64>,
    /// v0.9.85: names for machines that came together with their names (a lobby, a wing that was there when I joined): the i-th name to the i-th machine,
    /// the old way. Measured on 476 netLogs it was right 23 times of 30 (77 %, 84 % outside an operation). It never takes the place of a sure name
    /// (`names`), is dropped with the wing, and is shown with a question mark (Burak, 15 Dec: a name if there is one, Player N if not; 28 Dec: told apart from a sure one).
    guessed: HashMap<u64, String>,
    /// recent joins: (machine, when, a Talk session)
    joins: Vec<(u64, Instant, bool)>,
    /// the newest log time read, and when it was read
    log_ref: Option<(u32, Instant)>,
    changed: Option<Instant>,
    /// who left (machine, when): shown for LEFT_SHOWN, gone for good after; a machine that comes back is taken out
    left: Vec<(u64, Instant)>,
    /// a steady number for each machine without a name (Player N), by the order they were first seen
    ord: HashMap<u64, u32>,
    /// the warning chip ("You are not alone") shows until this
    warn_until: Option<Instant>,
    /// a warning was just raised and its sound is not asked for yet (take_ring)
    ring: bool,
    /// a warning was raised while the chip could not be shown (a menu, a map, on foot): it shows when the HUD is back, if they are still there
    unseen: bool,
    /// how long it shows, seconds (0 = WARN_S)
    pub warn_s: u64,
    /// the Island I just left (a jump, a drop, a relog): the leave lines of the others that follow it are mine, not theirs
    parted: Option<String>,
    /// the first read of a file (the past): it never raises the warning
    replay: bool,
    /// the time of the newest line of the text being read (to date the older ones in it)
    read_ref: Option<u32>,
    /// per machine: the ping from the newest bookmark (kept until I join another instance)
    ping: HashMap<u64, Ping>,
    /// the bookmark files that were there before (never read) or are read already, and the new one waiting for its size to stop growing
    bm_seen: Option<HashSet<String>>,
    bm_wait: Option<(String, u64)>,
    /// the newest bookmark that was already there when the window came on: read once, as soon as my Island is known, for the pings of this instance
    bm_old: Option<PathBuf>,
    /// the Logs folder came from the running game (not only the usual Steam place)
    dir_sure: bool,
    /// (tests only, use_dir: the folder stays, also while the game runs)
    pinned: bool,
    /// the last line written to GRAVITAS's log by note() (each one once)
    last_note: Option<String>,
}

impl Lookout {
    pub fn new() -> Self { Self::default() }

    /// (the host's sound test: read the netLog of a temporary folder)
    #[cfg(test)]
    pub fn use_dir(&mut self, dir: PathBuf) { self.dir = Some(dir); self.dir_sure = true; self.pinned = true; }

    fn clear_state(&mut self) {
        self.me = None;
        self.island = None;
        self.islands.clear();
        self.members.clear();
        self.seen.clear();
        self.left.clear();
        self.ord.clear();
        self.warn_until = None;
        self.ring = false;
        self.unseen = false;
        self.ping.clear();
        self.names.clear();
        self.link = Default::default();
        self.linked.clear();
        self.guessed.clear();
        self.joins.clear();
        self.changed = None;
        self.op = None;
        self.wing.clear();
        self.wing_sess = None;
        self.wing_wait.clear();
        self.invite = false;
        self.epoch = None;
    }

    fn warn_len(&self) -> Duration { Duration::from_secs(if self.warn_s > 0 { self.warn_s } else { WARN_S }) }

    /// in a lobby (a menu, a wing, no operation yet) I am not in the station's instance: the ones there are not shown, only my wing
    fn in_lobby(&self) -> bool { self.menu && self.wing_sess.is_some() && self.op.is_none() }

    /// Was a warning raised since the last look? Its sound plays once, never in a lobby.
    pub fn take_ring(&mut self) -> bool { std::mem::take(&mut self.ring) && !self.in_lobby() }

    /// The HUD is about to draw the warning chip. One raised while it could not be shown starts now, if somebody is still there.
    pub fn chip_drawn(&mut self, now: Instant) {
        if !std::mem::take(&mut self.unseen) || self.members.is_empty() || self.warn_until.is_some_and(|t| now < t) { return; }
        self.warn_until = Some(now + self.warn_len());
    }

    /// One netLog event. (`t` is the line's time, the instant stands for when it was read.)
    pub fn apply(&mut self, ev: Ev, t: Option<u32>, now: Instant) {
        match ev {
            Ev::IJoin(isl, me) => {
                self.me = Some(me);
                if self.island.as_deref() != Some(isl.as_str()) {
                    if self.island.is_some() { self.changed = Some(now); }
                    self.island = Some(isl.clone());
                }
                // every join of mine (a jump, a drop, a relog) is a reset: the ones who were in the old instance did not leave, I did, so the list
                // starts empty and nobody counts down. A commander who joins again is back at once with the same name (a machine id is
                // steady while the game runs, so those stay)
                self.members.clear();
                self.left.clear();
                self.unseen = false;
                self.parted = None;
                self.seen.clear(); // (the packets before it say nothing about now)
                self.ping.clear();
                self.islands.insert(isl);
            }
            Ev::Join(ty, sess, id) => {
                if Some(id) == self.me { return; }
                let at = t.map(|t| self.at(t, now)).unwrap_or(now);
                self.joins.push((id, at, ty.contains("Talk")));
                if self.joins.len() > 200 { self.joins.drain(..100); }
                // v0.9.79: while an invite is open (and not in an operation) a machine that comes into the wing session waits for the line that says it joined
                if ty == "WingSession" && !self.wing.contains(&id) && self.invite && self.op.is_none() {
                    self.wing_sess = Some(sess.clone());
                    if !self.wing_wait.iter().any(|(w, _)| *w == id) { self.wing_wait.push((id, at)); }
                } else if ty == "WingSession" && !self.wing.contains(&id) {
                    self.wing_sess = Some(sess.clone());
                    self.wing.push(id);
                    // v0.9.78: in an operation the wing comes back after the load screen in another order: keep the time it first came (the lobby)
                    if self.op.is_none() || !self.wing_t.contains_key(&id) { self.wing_t.insert(id, at); }
                    let n = self.ord.len() as u32 + 1;
                    self.ord.entry(id).or_insert(n);
                }
                if ty == "Island" {
                    self.islands.insert(sess.clone());
                    if self.island.as_deref() == Some(sess.as_str()) && !self.members.contains(&id) {
                        // somebody comes into an instance that was empty: the warning (never from the past of a file, never for my own wing in an operation)
                        let own = self.wing.contains(&id) || self.op.is_some_and(|o| now < o + OP_QUIET);
                        if self.members.is_empty() && !self.replay && !own { self.warn_until = Some(now + self.warn_len()); self.ring = true; self.unseen = true; }
                        self.members.push(id);
                        self.left.retain(|(l, _)| *l != id);
                        let n = self.ord.len() as u32 + 1;
                        self.ord.entry(id).or_insert(n);
                    }
                }
            }
            Ev::Left(sess, id) => {
                if self.parted.as_deref() == Some(sess.as_str()) { return; }
                // somebody leaves the wing session itself: gone from the wing (at the end, or when they quit)
                if self.wing_sess.as_deref() == Some(sess.as_str()) && self.parted.as_deref() != Some(sess.as_str()) { self.wing.retain(|w| *w != id); }
                self.wing_wait.retain(|(w, _)| *w != id);
                if self.island.as_deref() == Some(sess.as_str()) && self.members.contains(&id) {
                    self.members.retain(|m| *m != id);
                    if !self.wing.contains(&id) {
                        let at = self.when(t, now);
                        self.mark_left(id, at);
                    }
                }
            }
            Ev::ILeft(sess) => {
                if self.wing_sess.as_deref() == Some(sess.as_str()) { self.wing.clear(); self.wing_sess = None; self.wing_wait.clear(); self.invite = false; self.guessed.clear(); } // (I left the wing session: the lobby is closed, or the operation starts)
                if self.island.as_deref() == Some(sess.as_str()) {
                    // I left it: a reset, not a leave of the others
                    self.members.clear();
                    self.left.clear();
                    self.parted = Some(sess);
                }
            }
            Ev::IWing(sess) => { self.wing_sess = Some(sess); }
            Ev::WingInvite => { self.invite = true; }
            Ev::WingOk => {
                // the ones who waited are in the wing now, with the time of this line (the Journal's WingAdd / WingJoin comes at the same moment)
                let at = t.map(|t| self.at(t, now)).unwrap_or(now);
                for (id, _) in std::mem::take(&mut self.wing_wait) {
                    if self.wing.contains(&id) { continue; }
                    self.wing.push(id);
                    self.wing_t.insert(id, at);
                    let n = self.ord.len() as u32 + 1;
                    self.ord.entry(id).or_insert(n);
                }
                self.invite = false;
            }
            Ev::WingInviteGone => { self.invite = false; self.wing_wait.clear(); }
            Ev::OpStart(no) => { self.op = Some(now); self.op_no = no; self.wing.clear(); self.wing_sess = None; self.guessed.clear(); }
            // The next operation is often started from inside the last one, and the game clears the OLD one a second or two after the new one began
            // loading (30 of 78 operations in Burak's netLogs, 17 Dec 2026). That clear ends nothing: it warned about the player's own wing.
            Ev::OpEnd(no) if self.op.is_some() && no != 0 && self.op_no != 0 && no != self.op_no => {}
            Ev::OpEnd(_) => { self.op = None; self.wing.clear(); self.wing_sess = None; self.unsure.clear(); self.unsure_m.clear(); self.guessed.clear(); }
            Ev::Seen(id) => { if let Some(t) = t { self.seen.insert(id, t); } }
        }
        if let Some(t) = t { self.log_ref = Some((t, now)); }
    }

    /// When a line's event happened, as an Instant: a line from the past of a file (read at start) is as old as its time says, not as old as the read.
    fn when(&self, t: Option<u32>, now: Instant) -> Instant {
        match (t, self.read_ref) {
            (Some(t), Some(r)) => now.checked_sub(Duration::from_secs(((r + 86400 - t) % 86400) as u64)).unwrap_or(now),
            _ => now,
        }
    }

    /// A log time of day as an Instant, on the clock laid down by the first read.
    fn at(&self, secs: u32, now: Instant) -> Instant {
        let Some((t0, i0)) = self.epoch else { return now };
        let d = ((secs + 86400 - t0 + 43200) % 86400) as i64 - 43200;
        if d >= 0 { i0 + Duration::from_secs(d as u64) } else { i0.checked_sub(Duration::from_secs((-d) as u64)).unwrap_or(i0) }
    }

    fn mark_left(&mut self, id: u64, now: Instant) {
        self.left.retain(|(l, t)| *l != id && t.elapsed() < LEFT_SHOWN * 2);
        self.left.push((id, now));
    }

    /// The Journal's names: WingAdd (Name) and WingJoin (Others). Live lines only.
    pub fn feed_journal(&mut self, e: &Value, now: Instant) {
        // the Journal line's own time (it can be read late: the game writes the Journal in batches)
        let now_line = now;
        let stamp = e.get("timestamp").and_then(Value::as_str).and_then(|ts| ts.get(11..19)).and_then(|h| line_time(&format!("{{{}GMT", h)));
        let now = stamp.map(|t| self.at(t, now_line)).unwrap_or(now_line);
        // v0.9.78: I left the wing, or I am in a new one: the names that still wait belong to the old wing, never to a newcomer
        // (the cause of a wrong name: an old name waited up to 5 minutes and went to the next machine that came in)
        match e.get("event").and_then(Value::as_str) {
            Some("WingLeave") => { self.pending.clear(); self.added.clear(); self.guessed.clear(); return; }
            Some("WingJoin") => { self.pending.clear(); self.added.clear(); self.guessed.clear(); }
            _ => {}
        }
        if let (Some("WingJoin"), Some(t)) = (e.get("event").and_then(Value::as_str), stamp) {
            let names = e.get("Others").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
            self.link.joined(t, names.map(|s| s.trim().trim_start_matches("CMDR ").trim().to_string()).collect());
        }
        let mut add = |s: &str| {
            let s = s.trim().trim_start_matches("CMDR ").trim();
            if !s.is_empty() && self.cmdr.as_deref() != Some(s) && !self.pending.iter().any(|(n, _)| n == s) { self.pending.push((s.to_string(), now)); }
        };
        match e.get("event").and_then(Value::as_str) {
            Some("Commander") | Some("LoadGame") => {
                if let Some(n) = e.get("Name").or_else(|| e.get("Commander")).and_then(Value::as_str) { self.cmdr = Some(n.trim().to_string()); }
                return;
            }
            Some("WingAdd") => { if let Some(n) = e.get("Name").and_then(Value::as_str) { add(n); self.added.insert(n.trim().trim_start_matches("CMDR ").trim().to_string()); } }
            Some("WingJoin") => { for n in e.get("Others").and_then(Value::as_array).into_iter().flatten() { if let Some(n) = n.as_str() { add(n); } } }
            _ => return,
        }
        self.bind(now_line);
    }

    /// A name goes to a wing machine, never to anybody else (a wing member is always in the wing session, a stranger in my instance never is).
    /// The wing machines come in one by one in the order of the Journal's WingAdd lines, so the first name goes to the first machine without a name.
    /// Machines that came into the wing at the same moment (the ones who were already in a wing I joined) cannot be told apart: they wait, no guess.
    fn bind(&mut self, now: Instant) {
        self.pending.retain(|(_, t)| now.duration_since(*t) < NAME_LIFE);
        self.follow_link(now);
        if self.op.is_some_and(|o| now < o + OP_BIND_WAIT) { return; }
        // v0.9.78: by time, not by order. A name goes to a wing machine only when each is the other's nearest in time (within NAME_NEAR), with
        // a clear lead (the next name, or the next machine, at least NAME_LEAD further), and the machine has settled. Anything less sure
        // stays Player N (machines that came together with names said together, as in a WingJoin, are never told apart).
        let gap = |a: Instant, b: Instant| if a > b { a - b } else { b - a };
        loop {
            let taken = self.in_use();
            let free: Vec<(String, Instant)> = self.pending.iter().filter(|(n, _)| !taken.contains(n)).cloned().collect();
            let me = self.me;
            let unnamed: Vec<(u64, Instant)> = self.wing.iter().copied()
                .filter(|m| Some(*m) != me && !self.names.contains_key(m) && !self.linked.contains_key(m))
                .filter_map(|m| self.wing_t.get(&m).map(|t| (m, *t))).collect();
            if free.is_empty() || unnamed.is_empty() { return; }
            let mut hit: Option<(u64, String)> = None;
            for (m, tm) in &unnamed {
                if now < *tm + SETTLE { continue; }
                let mut by_name: Vec<(Duration, &String, Instant)> = free.iter().filter(|(n, _)| self.link.may_be(*m, n)).map(|(n, t)| (gap(*t, *tm), n, *t)).collect();
                by_name.sort();
                let Some(&(d, n, tn)) = by_name.first() else { continue };
                if d > NAME_NEAR { continue; }
                if by_name.get(1).is_some_and(|x| x.0 < d + NAME_LEAD) { continue; } // (another name almost as near: no guess)
                let mut by_m: Vec<(Duration, u64)> = unnamed.iter().filter(|(o, _)| self.link.may_be(*o, n)).map(|(o, t)| (gap(*t, tn), *o)).collect();
                by_m.sort();
                if by_m[0].1 != *m || by_m.get(1).is_some_and(|x| x.0 < by_m[0].0 + NAME_LEAD) { continue; } // (the name is as near to another machine)
                hit = Some((*m, n.clone()));
                break;
            }
            let Some((m, name)) = hit else { self.diag(free.len(), unnamed.len()); self.guess_group(now); return };
            self.names.insert(m, name.clone());
            self.link.learn(m, &name);
            self.pending.retain(|(n, _)| *n != name);
        }
    }

    /// The names link.rs is sure of come first: a name that another rule gave to the wrong machine goes, and nobody else can get it.
    fn follow_link(&mut self, now: Instant) {
        let mut got: Vec<(Instant, u64, String)> = self.link.machines().into_iter().filter_map(|m| self.link.name(m, now).map(|(n, t)| (t, m, n.clone()))).collect();
        got.sort();
        self.linked.clear();
        for (_, m, n) in got {
            // (one player with two machines in my wing at once: the older one, until it is gone. A player who restarted the game has a new machine)
            if self.wing.contains(&m) && self.linked.iter().any(|(o, x)| *x == n && self.wing.contains(o)) { continue; }
            let here = self.wing.contains(&m);
            self.names.retain(|o, x| *o != m && (*x != n || !here));
            self.linked.insert(m, n);
        }
        let (l, w) = (&self.linked, &self.wing);
        self.pending.retain(|(n, _)| !l.iter().any(|(m, x)| x == n && w.contains(m)));
    }

    /// Names nobody else can get: the ones bound by time, and the ones link.rs gives to a machine that is in my wing now. One whose machine is gone is free:
    /// the player may be back with another machine (the game was restarted), and even if not, the name counts as a rival of the others.
    fn in_use(&self) -> HashSet<String> {
        self.names.values().chain(self.linked.iter().filter(|(m, _)| self.wing.contains(m)).map(|x| x.1)).cloned().collect()
    }

    /// v0.9.85: what is left after the sure rule are machines and names that came together, in equal numbers: the i-th name (the Journal's order) goes to the
    /// i-th machine (the order they came in), as it did before 0.9.78. Not kept as a sure name: a later sure name or a new wing replaces it.
    fn guess_group(&mut self, now: Instant) {
        let taken = self.in_use();
        let free: Vec<String> = self.pending.iter().filter(|(n, _)| !taken.contains(n)).map(|(n, _)| n.clone()).collect();
        let me = self.me;
        let unnamed: Vec<u64> = self.wing.iter().copied()
            .filter(|m| Some(*m) != me && !self.names.contains_key(m) && !self.linked.contains_key(m) && self.wing_t.get(m).is_some_and(|t| now >= *t + SETTLE)).collect();
        self.guessed.retain(|m, _| self.wing.contains(m) && !self.names.contains_key(m) && !self.linked.contains_key(m));
        // (link.rs knows better: a machine it is in doubt about, or a name that is somebody else's, and nobody is guessed)
        let doubt = unnamed.iter().zip(free.iter()).any(|(m, n)| self.link.is_torn(*m) || !self.link.may_be(*m, n));
        if doubt { self.guessed.clear(); }
        else if unnamed.len() >= 2 && unnamed.len() == free.len() {
            for (m, n) in unnamed.iter().zip(free.iter()) { self.guessed.insert(*m, n.clone()); }
        }
    }

    /// One line in GRAVITAS's own log when a name could not be bound (counts only, no names): to see later why a name stayed a Player number.
    fn diag(&mut self, names: usize, cands: usize) {
        if self.last_diag == (names, cands) { return; }
        self.last_diag = (names, cands);
        #[cfg(not(test))]
        crate::store::log(&format!("lookout: {names} name(s) wait, {cands} machine(s) came together, {} in the wing, {} here", self.wing.len(), self.members.len()));
    }

    // ------------------------------------------------------------------------------------ the file

    /// The game's Logs folder, and whether it came from the running game itself (true) or is only the usual Steam place (false).
    fn find_dir() -> Option<(PathBuf, bool)> {
        #[cfg(test)]
        return None; // (tests give their own folder, never the PC's game)
        #[allow(unreachable_code)]
        if let Ok(d) = std::env::var("GRAVITAS_NETLOG_DIR") {
            let p = PathBuf::from(d);
            if p.is_dir() { return Some((p, true)); }
        }
        // the running game's own folder (any library, any store), its Logs folder beside it
        for exe in crate::gameproc::exe_paths() {
            if let Some(d) = exe.parent().map(|d| d.join("Logs")) {
                if d.is_dir() { return Some((d, true)); }
            }
        }
        let d = PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\Logs");
        if d.is_dir() { Some((d, false)) } else { None }
    }

    /// One line in GRAVITAS's own log when the panel's source changes or cannot be read (a folder and a file name, never a line of the file):
    /// to see why a PC shows "Waiting" (7 Dec 2026, a friend's PC in supercruise).
    fn note(&mut self, what: String) {
        if self.last_note.as_deref() == Some(what.as_str()) { return; }
        #[cfg(not(test))]
        crate::store::log(&format!("lookout: {what}"));
        self.last_note = Some(what);
    }

    fn newest(dir: &Path) -> Option<PathBuf> {
        let mut best: Option<(String, PathBuf)> = None;
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("netLog.") && n.ends_with(".log") && best.as_ref().is_none_or(|(b, _)| n > *b) {
                best = Some((n, e.path()));
            }
        }
        best.map(|(_, p)| p)
    }

    /// A new bookmark (the game writes bookmark.*.txt in the Logs folder when the player presses Ctrl+L): read ONLY its <Sessions> part for the ping of
    /// each peer. The file is never stored, copied, moved or deleted. Files that were there before the window came on are never read.
    fn bookmarks(&mut self) {
        let Some(dir) = self.dir.clone() else { return };
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        let mut now_files: Vec<(String, u64)> = Vec::new();
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("bookmark.") && n.ends_with(".txt") {
                now_files.push((n, e.metadata().map(|m| m.len()).unwrap_or(0)));
            }
        }
        let Some(seen) = self.bm_seen.as_mut() else {
            self.bm_old = now_files.iter().filter(|(_, sz)| *sz > 0).map(|(n, _)| n).max().map(|n| dir.join(n));
            self.bm_seen = Some(now_files.into_iter().map(|(n, _)| n).collect());
            return;
        };
        let Some((name, size)) = now_files.into_iter().filter(|(n, _)| !seen.contains(n)).max_by(|a, b| a.0.cmp(&b.0)) else { self.bm_wait = None; return };
        // the game is still writing it while its size changes: wait for a poll with the same size
        if self.bm_wait.as_ref() != Some(&(name.clone(), size)) || size == 0 {
            self.bm_wait = Some((name, size));
            return;
        }
        self.bm_wait = None;
        if let Some(s) = self.bm_seen.as_mut() { s.insert(name.clone()); }
        self.read_bookmark(&dir.join(&name));
    }

    /// The pings of the Island I am in from one bookmark: only its first part is read, only the <Sessions> block is looked at.
    fn read_bookmark(&mut self, path: &Path) {
        let Some(isl) = self.island.clone() else { return };
        let Ok(mut fh) = std::fs::File::open(path) else { return };
        let mut buf = Vec::new();
        if fh.by_ref().take(BM_HEAD).read_to_end(&mut buf).is_err() { return; }
        let text = String::from_utf8_lossy(&buf);
        for (id, p) in parse_pings(&text, &isl) { self.ping.insert(id, p); }
    }

    /// The bookmark that was there before: its ping counts when it is about the Island I am in now (an Island's id is its own).
    fn old_bookmark(&mut self) {
        if self.island.is_none() { return; }
        if let Some(p) = self.bm_old.take() { self.read_bookmark(&p); }
    }

    /// Time went by: a machine that has settled in the wing, a name that waited for it.
    fn tick(&mut self, now: Instant) {
        if self.link.due(now) || !self.pending.is_empty() { self.bind(now); }
    }

    /// The name shown for a machine: a sure one, else the one given by the order (never one that is sure for somebody else).
    fn shown(&self, id: &u64) -> Option<&String> {
        self.linked.get(id).or_else(|| self.names.get(id)).or_else(|| self.guessed.get(id).filter(|g| !self.names.values().chain(self.linked.iter().filter(|(m, _)| self.wing.contains(m)).map(|x| x.1)).any(|v| v == *g)))
    }

    /// Follow the newest netLog: new bytes only. Throttled, cheap when nothing came. Call it often.
    pub fn poll(&mut self) {
        let now = Instant::now();
        if self.last_poll.is_some_and(|t| now.duration_since(t) < POLL) { return; }
        // (switched off for a while and on again: what happened meanwhile is old news, it must not ring now)
        let late = self.last_poll.is_some_and(|t| now.duration_since(t) > LATE);
        self.last_poll = Some(now);
        self.tick(now);
        if self.dir.is_none() || self.file.is_none() || self.last_find.is_none_or(|t| now.duration_since(t) > FIND_EVERY) {
            self.last_find = Some(now);
            // v0.9.78: the folder is looked for again while it is only the usual Steam place or no instance is known yet (the app may have started
            // before the game, and the game may be somewhere else): the running game's own folder wins
            if !self.pinned && (self.dir.is_none() || !self.dir_sure || self.island.is_none()) {
                match Self::find_dir() {
                    Some((d, sure)) => {
                        // (only the running game's folder replaces one already chosen: never the usual Steam place over the game's own)
                        if self.dir.is_none() || (sure && self.dir.as_ref() != Some(&d)) {
                            self.dir_sure = sure;
                            self.note(format!("logs folder {} ({})", d.display(), if sure { "from the running game" } else { "the usual Steam place, the game is not running" }));
                            self.dir = Some(d);
                            self.file = None;
                            self.bm_seen = None;
                            self.bm_wait = None;
                            self.bm_old = None;
                        } else if sure { self.dir_sure = true; }
                    }
                    None => { self.note("no logs folder found".into()); }
                }
            }
            let Some(dir) = self.dir.clone() else { return };
            match Self::newest(&dir) {
                Some(f) if self.file.as_ref() != Some(&f) => {
                    self.note(format!("reading {}", f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
                    self.clear_state();
                    self.file = Some(f);
                    self.pos = u64::MAX; // (first read of a file: the end of it, backwards to my last join)
                }
                Some(_) => {}
                None => { self.dir = None; self.file = None; return; }
            }
        }
        self.bookmarks();
        self.old_bookmark();
        let Some(f) = self.file.clone() else { return };
        let mut fh = match std::fs::File::open(&f) { Ok(h) => h, Err(e) => { self.note(format!("cannot open the netLog: {e}")); return; } };
        let Ok(len) = fh.metadata().map(|m| m.len()) else { return };
        let first = self.pos == u64::MAX;
        let start = if first { len.saturating_sub(START_TAIL) } else if len < self.pos { 0 } else { self.pos };
        if !first && len == self.pos { return; }
        let start = if !first && len - start > READ_MAX { len - READ_MAX } else { start };
        if fh.seek(SeekFrom::Start(start)).is_err() { return; }
        let mut buf = Vec::with_capacity((len - start).min(READ_MAX.max(START_TAIL)) as usize);
        if fh.take(len - start).read_to_end(&mut buf).is_err() { return; }
        // only whole lines: the last, unfinished line waits for the next poll
        let end = buf.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
        let mut text = String::from_utf8_lossy(&buf[..end]).to_string();
        self.pos = start + end as u64;
        let mut whole = String::new();
        if first {
            if start > 0 { if let Some(i) = text.find('\n') { text = text[i + 1..].to_string(); } }
            // the state at the start: from my last join of an Island on
            if let Some(mut i) = text.rfind("IJoinSession:Island:") {
                // an operation is running (its start is after its clear, or there is no clear): start from its load screen so the wing is known
                if let Some(o) = text.rfind("Preparing to load into operation") {
                    // (cleared = a clear of THIS operation after its start: an older one's clear can stand there too)
                    let no = op_no(&text[text[..o].rfind('\n').map(|j| j + 1).unwrap_or(0)..o]);
                    let has = |mark: &str| text[o..].contains(mark);
                    let cleared = if no == 0 { has("]ClearCurrentOperation") } else { has(&format!("[Operation {no}]ClearCurrentOperation")) || has("[Operation]ClearCurrentOperation") };
                    if !cleared { i = i.min(o); }
                }
                // my wing was set when I joined its session, which stays through every jump: start there, so its members are known (if I have left
                // it since, reading on says so). Opened in a wing without this, 9 of 72 tried starts warned about the player's own wing (17 Dec 2026).
                if let Some(w) = text.rfind("IJoinSession:WingSession:") { i = i.min(w); }
                let b = text[..i].rfind('\n').map(|j| j + 1).unwrap_or(0);
                let from = text[b..].to_string();
                whole = std::mem::replace(&mut text, from);
            } else { whole = text.clone(); }
        }
        self.replay = first;
        self.read(&text, now);
        self.replay = false;
        // (my own voice session and the group I joined stand far above my last join: link.rs reads all of it, once)
        if first { self.link_lines(&whole, now); self.bind(now); }
        if late { self.ring = false; }
        if first && self.island.is_none() { self.note(format!("no instance line yet in {} ({} bytes)", f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), len)); }
        self.old_bookmark();
    }

    fn read(&mut self, text: &str, now: Instant) {
        self.read_ref = text.lines().rev().find_map(line_time);
        // the log's clock is GMT: lay it on the steady clock by the wall clock (the last line of an old file can be minutes old: that would push every time later)
        if self.epoch.is_none() { if let Some(r) = wall_secs().or(self.read_ref) { self.epoch = Some((r, now)); } }
        if !self.replay { self.link_lines(text, now); }
        for line in text.lines() {
            if !(line.contains("Session") || line.contains("} From ") || line.contains("[Operation") || line.contains("[Wing]")) { continue; }
            if let Some(ev) = parse(line) { self.apply(ev, line_time(line), now); }
        }
        self.bind(now);
    }

    fn link_lines(&mut self, text: &str, now: Instant) {
        for line in text.lines() {
            if !(line.contains("Session") || line.contains("[Wing]") || line.contains("[Operation")) { continue; }
            // (never later than now: a line more than 12 hours old would count as one of the hours to come)
            if let Some(t) = line_time(line) { let at = self.at(t, now).min(now); self.link.line(line, t, at); }
        }
    }

    // ------------------------------------------------------------------------------------ the card

    fn age(&self, id: u64, now: Instant) -> Option<u32> {
        let t = *self.seen.get(&id)?;
        let (rt, rw) = self.log_ref?;
        let cur = (rt + now.duration_since(rw).as_secs() as u32) % 86400;
        Some((cur + 86400 - t) % 86400)
    }

    /// The window's card. `sample`: made-up data (Edit HUD, Preview).
    pub fn model(&self, tr: &I18n, sample: bool, now: Instant) -> Value {
        let title = tx(tr, "lk.title", &[]);
        if sample {
            let here = tx(tr, "lk.here", &[]);
            let rows = vec![json!([here.clone(), "CMDR Alpha", null, false, json!(["(38 ms)", grade_colour("green")])]), json!([here, "CMDR Bravo", null, false, json!(["(312 ms)", grade_colour("yellow")])]), json!(["31s", format!("{} 3", tx(tr, "lk.player", &[]))])];
            return json!({"kind": "card", "mapw": CARD_W, "title": title, "footr": tx(tr, "lk.hint", &[]), "rows": rows, "note": ""});
        }
        if self.island.is_none() {
            return json!({"kind": "card", "mapw": CARD_W, "title": title, "footr": tx(tr, "lk.hint", &[]), "note": tx(tr, "lk.wait", &[])});
        }
        let label = |id: &u64| -> String {
            match self.shown(id) {
                // (given by the order only: a question mark, so it is not taken for a sure one. In front: a long name is cut at its end)
                Some(n) if !self.linked.contains_key(id) && !self.names.contains_key(id) => format!("? CMDR {n}"),
                Some(n) => format!("CMDR {n}"),
                None => format!("{} {}", tx(tr, "lk.player", &[]), self.ord.get(id).copied().unwrap_or(0)),
            }
        };
        let lobby = self.in_lobby();
        let mut rows: Vec<Value> = Vec::new();
        let mut grey = false; // (a ping that has not settled: the foot says Check again)
        for id in self.members.iter().filter(|_| !lobby).take(ROWS_MAX) {
            let age = match self.age(*id, now) {
                Some(a) if a > HERE_S => format!("{a}s"),
                _ => tx(tr, "lk.here", &[]), // (a packet just now, or no packets in this log at all: in the list = here)
            };
            // the right side, in one style: the ping from the last Ctrl+L bookmark (if there was one) and then Here: "(116 ms) Here"
            // v0.9.79: the ms part is a 5th cell [text, colour], drawn left of the word in its own colour
            match self.ping.get(id) {
                Some(p) => { if grade(p) == "grey" { grey = true; } rows.push(json!([age, label(id), null, false, ms_cell(p, tr)])); }
                None => rows.push(json!([age, label(id)])),
            }
        }
        // my wing (the lobby, a wing in the game, an operation): whoever is not in this instance right now is in the wing, no countdown.
        // In an operation that is a jump or a drop in between: in transit
        let mut transit = 0;
        // v0.9.78: the people of an Operations lobby are "In lobby" (the game builds the lobby as a wing, but to the player it is no wing)
        let word = tx(tr, if self.op.is_some() { "lk.transit" } else if lobby { "lk.inlobby" } else { "lk.wing" }, &[]);
        for id in self.wing.iter().filter(|w| (lobby || !self.members.contains(w)) && Some(**w) != self.me) {
            transit += 1;
            if rows.len() < ROWS_MAX {
                match self.ping.get(id) {
                    // (a wing member in another instance: the game hardly talks to them, the numbers stand still, so their grey never asks to check again)
                    Some(p) => rows.push(json!([word.clone(), label(id), null, true, ms_cell(p, tr)])),
                    None => rows.push(json!([word.clone(), label(id), null, true])),
                }
            }
        }
        // the ones who left in the last minute, with the seconds since
        for (id, t) in self.left.iter().rev() {
            let gone = now.duration_since(*t);
            if lobby || gone >= LEFT_SHOWN || rows.len() >= ROWS_MAX || self.wing.contains(id) { continue; }
            rows.push(json!([tx(tr, "lk.left", &[("n", gone.as_secs().to_string())]), label(id), null, true])); // (the 4th cell: dimmed)
        }
        let more = if lobby { 0 } else { self.members.len().saturating_sub(ROWS_MAX) };
        let mut note: Vec<String> = Vec::new();
        if more > 0 { note.push(tx(tr, "lk.more", &[("n", more.to_string())])); }
        // nobody here: the lookout is scanning (Scanning, Scanning., Scanning.., Scanning... and round again, slowly)
        if lobby && transit == 0 { note.push(tx(tr, "lk.lobby", &[])); }
        else if !lobby && self.members.is_empty() && transit == 0 { note.push(format!("{}{}", tx(tr, "lk.scan", &[]), ".".repeat(dots(scan_ms(now))))); }
        let mut m = json!({"kind": "card", "mapw": CARD_W, "title": title, "footr": tx(tr, if grey { "lk.again" } else { "lk.hint" }, &[]), "note": note.join(" · ")});
        if !rows.is_empty() { m["rows"] = json!(rows); }
        m
    }

    /// The chip at the top ("Watch out! You are not alone.") for 5 seconds after somebody came into an empty instance.
    pub fn warn_model(&self, tr: &I18n, sample: bool, now: Instant) -> Option<Value> {
        if !sample && (!self.warn_until.is_some_and(|t| now < t) || self.in_lobby()) { return None; }
        Some(json!({"kind": "chip", "tone": "red", "text": tx(tr, "lk.warn", &[]), "sub": tx(tr, "lk.warn.sub", &[])}))
    }
}

// ---------------------------------------------------------------------------------------- the words (six languages, lang_lk/*.json)

const FILES: [(&str, &str); 6] = [
    ("en", include_str!("../lang_lk/en.json")),
    ("de", include_str!("../lang_lk/de.json")),
    ("es", include_str!("../lang_lk/es.json")),
    ("fr", include_str!("../lang_lk/fr.json")),
    ("pt-br", include_str!("../lang_lk/pt-br.json")),
    ("ru", include_str!("../lang_lk/ru.json")),
];

fn table() -> &'static HashMap<&'static str, Value> {
    static T: OnceLock<HashMap<&'static str, Value>> = OnceLock::new();
    T.get_or_init(|| FILES.iter().map(|(c, t)| (*c, serde_json::from_str(t).unwrap_or(Value::Null))).collect())
}

pub fn tx(tr: &I18n, key: &str, vars: &[(&str, String)]) -> String {
    let t = table();
    let mut s = t.get(tr.language()).and_then(|v| v.get(key)).and_then(Value::as_str).or_else(|| t.get("en").and_then(|v| v.get(key)).and_then(Value::as_str)).unwrap_or(key).to_string();
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

#[cfg(test)]
mod replay;

#[cfg(test)]
mod tests {
    use super::*;

    const IJ: &str = "{22:56:50GMT 9205.390s} IJoinSession:Island: 0x00000acca5050333: 41956924446364 x 46 ThisMachine Name Unknown";
    const J1: &str = "{22:56:53GMT 9208.331s}  JoinSession:Island: 0x00000acca5050333: 149186226814955 x 98 [0/2]((10.0.0.1:56111))Name Unknown";
    const J2: &str = "{22:56:54GMT 9209.478s}  JoinSession:Island: 0x00000acca5050333: 121399445422666 x 130 [0/2]((10.0.0.2:54779))Name Unknown";
    const T1: &str = "{22:56:52GMT 9206.656s}  JoinSession:MyTalk: 0x24bebf67f: 149186226814955 x 10 [0/2]((10.0.0.1:56111))Name Unknown";
    const L1: &str = "{22:57:10GMT 9230.000s}  LeftSession(6): 0x00000acca5050333: 121399445422666 x 177 [0/2]((10.0.0.2:54779))Name Unknown";
    const P1: &str = "{22:57:11GMT 9231.253s} From 149186226814955 IP4:10.0.0.1:56111,0|%<16147||REPACK|UREP";

    fn run(lines: &[&str]) -> Lookout {
        let mut l = Lookout::new();
        l.read(&lines.join("\n"), Instant::now());
        l
    }

    #[test]
    fn parses_the_lines() {
        assert_eq!(parse(IJ), Some(Ev::IJoin("0x00000acca5050333".into(), 41956924446364)));
        assert_eq!(parse(J1), Some(Ev::Join("Island".into(), "0x00000acca5050333".into(), 149186226814955)));
        assert_eq!(parse(T1), Some(Ev::Join("MyTalk".into(), "0x24bebf67f".into(), 149186226814955)));
        assert_eq!(parse(L1), Some(Ev::Left("0x00000acca5050333".into(), 121399445422666)));
        assert_eq!(parse(P1), Some(Ev::Seen(149186226814955)));
        assert_eq!(line_time(J1), Some(22 * 3600 + 56 * 60 + 53));
        assert_eq!(parse("{22:57:10GMT 1.0s} ILeftSession(3): 0x00000acca4f94556: 41956924446364 x 115 ThisMachine"), Some(Ev::ILeft("0x00000acca4f94556".into())));
        assert_eq!(parse("{22:57:10GMT 1.0s} something else"), None);
    }

    #[test]
    fn who_is_here() {
        let l = run(&[IJ, J1, J2]);
        assert_eq!(l.members, vec![149186226814955, 121399445422666]);
        let l = run(&[IJ, J1, J2, L1]);
        assert_eq!(l.members, vec![149186226814955]);
        // a left line for another session id changes nothing
        let l = run(&[IJ, J1, "{22:57:10GMT 9230.000s}  LeftSession(6): 0x000000000000dead: 149186226814955 x 1"]);
        assert_eq!(l.members.len(), 1);
    }

    #[test]
    fn a_new_island_is_not_leaving() {
        let mut l = run(&[IJ, J1, J2]);
        l.read("{23:00:00GMT 1.0s} IJoinSession:Island: 0x00000acca5050aff: 41956924446364 x 61 ThisMachine", Instant::now());
        assert!(l.members.is_empty());
        assert!(l.changed.is_some());
        l.read("{23:00:01GMT 1.0s}  JoinSession:Island: 0x00000acca5050aff: 121399445422666 x 9 [0/2]((10.0.0.2:1))", Instant::now());
        assert_eq!(l.members, vec![121399445422666]);
    }

    #[test]
    fn an_operation_keeps_the_wing_in_transit_without_a_countdown() {
        let ops = "{22:56:40GMT 1.000s} [Operation 1] Preparing to load into operation";
        let w1 = "{22:56:51GMT 9206.000s}  JoinSession:WingSession: 0x00000acca5050999: 149186226814955 x 10 [0/2]((10.0.0.1:56111))Name Unknown";
        let w2 = "{22:56:52GMT 9206.500s}  JoinSession:WingSession: 0x00000acca5050999: 121399445422666 x 10 [0/2]((10.0.0.2:54779))Name Unknown";
        let ij2 = "{22:58:00GMT 9300.000s} IJoinSession:Island: 0x00000acca5050444: 41956924446364 x 46 ThisMachine Name Unknown";
        let tr = I18n::new("en");
        let now = Instant::now();
        let mut l = run(&[ops, IJ, w1, w2, J1, J2]);
        assert!(l.warn_until.is_none(), "no warning for my own wing");
        // I jump: nobody is here yet, my wing is in transit, nobody counts down
        l.read(ij2, now);
        let m = l.model(&tr, false, now);
        let rows = m["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r[0] == "In transit"));
        assert!(!m["note"].as_str().unwrap().contains("Scanning"));
        // the operation is cleared: the wing is gone
        l.read("{22:59:00GMT 9360.000s} [Operation 1]ClearCurrentOperation", now);
        assert!(l.op.is_none() && l.wing.is_empty());
    }

    const JOIN_AFTER_J: &str = "{22:56:55GMT 9210.000s}  LeftSession(6): 0x00000acca5050333: 149186226814955 x 1";

    #[test]
    fn the_sound_is_asked_for_once_and_only_for_a_new_warning() {
        let mut l = run(&[IJ, J1]);
        assert!(l.take_ring(), "a commander comes into my empty instance");
        assert!(!l.take_ring(), "once");
        l.read(J2, Instant::now());
        assert!(!l.take_ring(), "a second one in the same instance is no new warning");
        // the past of a file never rings
        let mut l = Lookout::new();
        l.replay = true;
        l.read(&[IJ, J1].join("\n"), Instant::now());
        assert!(!l.take_ring() && !l.unseen);
        // my own wing never rings
        let mut l = run(&[IJ, MATE, J1]);
        assert!(!l.take_ring() && l.warn_until.is_none());
        // in a lobby nothing rings (the ones in the station's instance are not with me)
        let mut l = Lookout::new();
        l.menu = true;
        l.wing_sess = Some("0x1".into());
        l.read(&[IJ, J1].join("\n"), Instant::now());
        assert!(!l.take_ring());
    }

    #[test]
    fn a_warning_raised_while_hidden_shows_when_the_hud_is_back() {
        let now = Instant::now();
        let tr = I18n::new("en");
        // raised, never drawn, its time is over: it starts again at the first drawing, once
        let mut l = run(&[IJ, J1]);
        let later = now + Duration::from_secs(60);
        assert!(l.warn_model(&tr, false, later).is_none());
        l.chip_drawn(later);
        assert!(l.warn_model(&tr, false, later).is_some());
        let much_later = later + Duration::from_secs(60);
        l.chip_drawn(much_later);
        assert!(l.warn_model(&tr, false, much_later).is_none(), "only once");
        // drawn while it was fresh: nothing comes back
        let mut l = run(&[IJ, J1]);
        l.chip_drawn(Instant::now());
        l.chip_drawn(later);
        assert!(l.warn_model(&tr, false, later).is_none());
        // they left again before I was back: nothing
        let mut l = run(&[IJ, J1, JOIN_AFTER_J]);
        l.chip_drawn(later);
        assert!(l.warn_model(&tr, false, later).is_none());
        // I jumped away before I was back: nothing
        let mut l = run(&[IJ, J1]);
        l.read("{23:00:00GMT 1.0s} IJoinSession:Island: 0x00000acca5050aff: 41956924446364 x 61 ThisMachine", now);
        l.chip_drawn(later);
        assert!(l.warn_model(&tr, false, later).is_none());
    }

    fn op_start(t: &str, no: u64) -> String { format!("{{{t}GMT 1.000s}} [Operation {no}] Preparing to load into operation") }
    fn op_clear(t: &str, no: u64) -> String { format!("{{{t}GMT 1.000s}} [Operation {no}]ClearCurrentOperation") }
    const MATE: &str = "{22:56:52GMT 9206.000s}  JoinSession:WingSession: 0x00000acca5050999: 149186226814955 x 10 [0/2]((10.0.0.1:56111))Name Unknown";

    #[test]
    fn the_old_operations_late_clear_does_not_end_the_new_one() {
        // the next operation started from inside the last one; my wing mate is in my instance before the wing list is back
        let mut l = run(&[&op_start("22:40:00", 7), &op_start("22:56:40", 8), &op_clear("22:56:42", 7), IJ, J1]);
        assert!(l.warn_until.is_none(), "no warning for my own wing");
        assert!(l.op.is_some(), "the new operation runs on");
        l.read(MATE, Instant::now());
        assert_eq!(l.wing, vec![149186226814955]);
        l.read(&op_clear("23:10:00", 8), Instant::now()); // (its own clear ends it)
        assert!(l.op.is_none() && l.wing.is_empty());
        // a stranger a minute into a chained operation is still a warning
        let mut l = run(&[&op_start("22:40:00", 7), &op_start("22:56:40", 8), &op_clear("22:56:42", 7), IJ]);
        l.apply(parse(J2).unwrap(), line_time(J2), Instant::now() + Duration::from_secs(60));
        assert!(l.warn_until.is_some(), "a stranger still warns");
    }

    #[test]
    fn opened_inside_a_chained_operation_it_still_knows_the_wing() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_chain_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // the wing was set before my last jump: only reading from the load screen on finds it
        let text = [&op_start("22:56:40", 8), &op_clear("22:56:42", 7), MATE, IJ, ""].join("\n");
        std::fs::write(dir.join("netLog.2026-12-06T000000.01.log"), text).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.poll();
        assert!(l.op.is_some());
        assert_eq!(l.wing, vec![149186226814955]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opened_while_in_a_wing_it_knows_the_wing_of_before_my_last_jump() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_wing_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let iw = "{22:56:51GMT 9205.900s} IJoinSession:WingSession: 0x00000acca5050999: 41956924446364 x 47 ThisMachine Name Unknown";
        // I joined the wing, the mate came into it, then I jumped (the last Island join) and only then was GRAVITAS opened
        std::fs::write(dir.join("netLog.2026-12-06T000000.01.log"), format!("{iw}\n{MATE}\n{IJ}\n")).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.poll();
        assert_eq!(l.wing, vec![149186226814955]);
        l.apply(parse(J1).unwrap(), line_time(J1), Instant::now());
        assert!(l.warn_until.is_none(), "my mate dropping in is no warning");
        // I left that wing before the last jump: the mate is a commander like any other again
        let left = "{22:56:53GMT 9208.000s} ILeftSession(3): 0x00000acca5050999: 41956924446364 x 2 ThisMachine Name Unknown";
        std::fs::write(dir.join("netLog.2026-12-06T000000.01.log"), format!("{iw}\n{MATE}\n{left}\n{IJ}\n")).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.poll();
        assert!(l.wing.is_empty());
        l.apply(parse(J1).unwrap(), line_time(J1), Instant::now());
        assert!(l.warn_until.is_some(), "a real warning");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // a wing: machine 1 comes at 22:56:52, machine 2 at 22:57:20 (one by one); machines 3 and 4 come together at 22:58:00
    const W1: &str = "{22:56:52GMT 9206.000s}  JoinSession:WingSession: 0x00000acca5050999: 149186226814955 x 10 [0/2]((10.0.0.1:56111))Name Unknown";
    const W2: &str = "{22:57:20GMT 9234.000s}  JoinSession:WingSession: 0x00000acca5050999: 121399445422666 x 10 [0/2]((10.0.0.2:54779))Name Unknown";
    const W3: &str = "{22:58:00GMT 9274.000s}  JoinSession:WingSession: 0x00000acca5050999: 300000000000003 x 10 [0/2]((10.0.0.3:54779))Name Unknown";
    const W4: &str = "{22:58:01GMT 9275.000s}  JoinSession:WingSession: 0x00000acca5050999: 400000000000004 x 10 [0/2]((10.0.0.4:54779))Name Unknown";

    #[test]
    fn names_go_to_wing_machines_in_the_order_they_came() {
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W1, J1, J2].join("
"), now);
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:56:53Z", "event": "WingAdd", "Name": "First"}), now);
        l.bind(now + Duration::from_secs(10));
        assert_eq!(l.names.get(&149186226814955).map(String::as_str), Some("First"));
        // the second one: the Journal comes a minute late, the machine was there first
        l.read(W2, now + Duration::from_secs(1));
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:57:21Z", "event": "WingAdd", "Name": "Second"}), now + Duration::from_secs(60));
        l.bind(now + Duration::from_secs(70));
        assert_eq!(l.names.get(&121399445422666).map(String::as_str), Some("Second"));
        // a stranger in my instance (J1/J2 are not the wing here) never gets a name
        assert!(l.names.len() == 2);
    }

    #[test]
    fn a_name_that_comes_before_its_machine_waits_for_it() {
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, J1, J2].join("
"), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "Early"}), now);
        assert!(l.names.is_empty(), "the ones in my instance are no wing");
        l.read(W1, now);
        l.bind(now + Duration::from_secs(10));
        assert_eq!(l.names.get(&149186226814955).map(String::as_str), Some("Early"));
    }

    #[test]
    fn machines_that_came_together_get_no_guess() {
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3, W4].join("
"), now);
        l.feed_journal(&json!({"event": "WingJoin", "Others": ["A", "B"]}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "A"}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "B"}), now);
        l.bind(now + Duration::from_secs(10));
        assert!(l.names.is_empty());
        // my own name never waits for a machine
        let mut l = Lookout::new();
        l.feed_journal(&json!({"event": "Commander", "Name": "Me"}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "Me"}), now);
        assert!(l.pending.is_empty());
    }

    #[test]
    fn a_later_joiner_still_binds_behind_a_pair_that_came_together() {
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3, W4].join("
"), now);
        l.feed_journal(&json!({"event": "WingJoin", "Others": ["A", "B"]}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "A"}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "B"}), now);
        let w5 = "{22:58:40GMT 9314.000s}  JoinSession:WingSession: 0x00000acca5050999: 500000000000005 x 10 [0/2]((10.0.0.5:54779))Name Unknown";
        l.read(w5, now);
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:58:41Z", "event": "WingAdd", "Name": "C"}), now);
        l.bind(now + Duration::from_secs(60));
        assert_eq!(l.names.len(), 1);
        assert_eq!(l.names.get(&500000000000005).map(String::as_str), Some("C"));
    }

    #[test]
    fn a_pair_read_in_two_pieces_is_still_a_pair() {
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3].join("
"), now); // (only the first of the two read so far)
        l.feed_journal(&json!({"event": "WingAdd", "Name": "A"}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "B"}), now);
        l.bind(now + Duration::from_secs(1)); // (not settled yet: nothing)
        assert!(l.names.is_empty());
        l.read(W4, now + Duration::from_secs(2));
        l.bind(now + Duration::from_secs(10));
        assert!(l.names.is_empty(), "two machines came together: no guess");
    }

    #[test]
    fn a_group_that_came_together_is_named_by_order_but_never_surely() {
        // v0.9.85 (Burak, 15 Dec): a name if there is one, Player N if not. Two names and two machines that came together: the old way, by order.
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3, W4].join("\n"), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "A"}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "B"}), now);
        l.bind(now + Duration::from_secs(1));
        assert!(l.guessed.is_empty(), "not settled yet");
        l.bind(now + Duration::from_secs(10));
        assert!(l.names.is_empty(), "it is no sure name");
        assert_eq!(l.guessed.get(&300000000000003).map(String::as_str), Some("A"));
        assert_eq!(l.guessed.get(&400000000000004).map(String::as_str), Some("B"));
        let tr = I18n::new("en");
        let card = l.model(&tr, false, now + Duration::from_secs(10)).to_string();
        assert!(card.contains("? CMDR A") && card.contains("? CMDR B"), "{card}");
        // leaving the wing forgets them
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:59:00Z", "event": "WingLeave"}), now + Duration::from_secs(20));
        assert!(l.guessed.is_empty());
        let card = l.model(&tr, false, now + Duration::from_secs(21)).to_string();
        assert!(card.contains("Player") && !card.contains("CMDR A"), "{card}");
    }

    #[test]
    fn no_name_is_given_when_the_numbers_differ() {
        // three names for two machines (or the other way round): nobody knows which is which, Player N
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3, W4].join("\n"), now);
        for n in ["A", "B", "C"] { l.feed_journal(&json!({"event": "WingAdd", "Name": n}), now); }
        l.bind(now + Duration::from_secs(10));
        assert!(l.guessed.is_empty() && l.names.is_empty());
    }

    #[test]
    fn a_sure_name_wins_over_a_guess() {
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3, W4].join("\n"), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "A"}), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "B"}), now);
        l.bind(now + Duration::from_secs(10));
        assert_eq!(l.guessed.len(), 2);
        // a third machine comes in 80 s later with its own WingAdd: it gets its sure name, the pair keeps its guess
        let w5 = "{22:59:20GMT 9374.000s}  JoinSession:WingSession: 0x00000acca5050999: 500000000000005 x 10 [0/2]((10.0.0.5:54779))Name Unknown";
        l.read(w5, now + Duration::from_secs(80));
        l.feed_journal(&json!({"event": "WingAdd", "Name": "C"}), now + Duration::from_secs(80));
        l.bind(now + Duration::from_secs(90));
        assert_eq!(l.names.get(&500000000000005).map(String::as_str), Some("C"));
        assert_eq!(l.guessed.get(&300000000000003).map(String::as_str), Some("A"));
        assert!(!l.guessed.contains_key(&500000000000005));
    }

    #[test]
    fn nothing_binds_in_the_first_seconds_of_an_operation() {
        let now = Instant::now();
        let ops = "{22:56:40GMT 1.000s} [Operation 1] Preparing to load into operation";
        let mut l = Lookout::new();
        l.read(&[IJ, ops, W1].join("
"), now);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "Again"}), now);
        l.bind(now + Duration::from_secs(10));
        assert!(l.names.is_empty());
    }

    #[test]
    fn an_old_name_never_goes_to_a_newcomer() {
        // v0.9.78 (a wrong name seen on 7 Dec): a name from my last wing waited, and the next machine took it
        let now = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, W3, W4].join("
"), now); // (two machines that came together: their names wait)
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:58:00Z", "event": "WingJoin", "Others": ["Old", "Other"]}), now);
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:58:30Z", "event": "WingLeave"}), now);
        assert!(l.pending.is_empty(), "leaving the wing forgets the names that wait");
        // a newcomer without a WingAdd of its own stays Player N, even with a name far away in time
        let mut l = Lookout::new();
        l.read(&[IJ, W1].join("
"), now);
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:50:00Z", "event": "WingAdd", "Name": "LongAgo"}), now);
        l.bind(now + Duration::from_secs(30));
        assert!(l.names.is_empty(), "a name 6 minutes before the machine is not its name");
        // two lone machines and two names: each name goes to the machine nearest to it in time, not by order
        let mut l = Lookout::new();
        l.read(&[IJ, W1, W2].join("
"), now);
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:57:21Z", "event": "WingAdd", "Name": "Second"}), now);
        l.feed_journal(&json!({"timestamp": "2026-12-06T22:56:53Z", "event": "WingAdd", "Name": "First"}), now);
        l.bind(now + Duration::from_secs(60));
        assert_eq!(l.names.get(&149186226814955).map(String::as_str), Some("First"));
        assert_eq!(l.names.get(&121399445422666).map(String::as_str), Some("Second"));
    }

    #[test]
    fn a_lobby_says_in_lobby_not_in_wing() {
        let tr = I18n::new("en");
        let now = Instant::now();
        let iw = "{22:56:51GMT 9205.900s} IJoinSession:WingSession: 0x00000acca5050999: 41956924446364 x 47 ThisMachine Name Unknown";
        let mut l = run(&[IJ, iw, W1]);
        l.menu = true;
        assert_eq!(l.model(&tr, false, now)["rows"][0][0], "In lobby");
        l.menu = false; // (back in the game with a wing: a real wing)
        assert_eq!(l.model(&tr, false, now)["rows"][0][0], "In wing");
    }

    #[test]
    fn in_a_lobby_the_station_is_not_shown() {
        let tr = I18n::new("en");
        let now = Instant::now();
        let iw = "{22:56:51GMT 9205.900s} IJoinSession:WingSession: 0x00000acca5050999: 41956924446364 x 47 ThisMachine Name Unknown";
        let mut l = run(&[IJ, J1, J2, iw]);
        l.menu = true;
        let m = l.model(&tr, false, now);
        assert!(m.get("rows").is_none(), "the people of the station are not shown in a lobby");
        assert_eq!(m["note"], "In the lobby");
        // out of the menu they are
        l.menu = false;
        assert_eq!(l.model(&tr, false, now)["rows"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_lobby_bookmark_gives_the_wing_pings() {
        let bm = "<Sessions>
Session 0x00000accb5779058 { x14 } 'WingSession' 0:0:4 members
28692299998128 x 20 [0/2]((IP))Name Unknown
      Y Connected ** Comp:UDP LastRx=1.11s srtt=73ms rttvar=80 acksrtt=0.20 runid=1 loss=0.00%
281209963918427 x 45 ThisMachine Name Unknown
</Sessions>";
        let p = parse_pings(bm, "0x00000accb02edfa2");
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].0, p[0].1.ms), (28692299998128, 73));
    }

    #[test]
    fn card_rows() {
        let tr = I18n::new("en");
        let now = Instant::now();
        let mut l = run(&[IJ, J1, J2, P1]);
        l.feed_journal(&json!({"event": "WingAdd", "Name": "Cyanidex"}), now); // (nobody of them is in a wing: no name)
        let m = l.model(&tr, false, now);
        let rows = m["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][1], "Player 1");
        assert_eq!(rows[0][0], "In local");
        assert_eq!(rows[1][0], "In local"); // (no packet seen from this one: in the list = here)
        assert!(l.model(&tr, true, now)["rows"].as_array().unwrap().len() == 3);
        assert!(Lookout::new().model(&tr, false, now).get("rows").is_none());
    }

    #[test]
    fn someone_who_left_stays_a_minute_and_comes_back() {
        let tr = I18n::new("en");
        let t0 = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, J1, J2].join("
"), t0);
        l.apply(parse(L1).unwrap(), None, t0);
        let m = l.model(&tr, false, t0 + Duration::from_secs(12));
        let rows = m["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2); // (one here, one that left 12 s ago)
        assert_eq!(rows[1][0], "left 12s");
        assert_eq!(rows[1][1], "Player 2"); // (the number stays with the machine)
        assert!(m.get("head2").is_none());
        // after a minute the row is gone
        let m = l.model(&tr, false, t0 + Duration::from_secs(61));
        assert_eq!(m["rows"].as_array().unwrap().len(), 1);
        // the same machine joins again: back among the ones here, not in the left list
        l.apply(parse(J2).unwrap(), None, t0 + Duration::from_secs(30));
        assert_eq!(l.members.len(), 2);
        assert!(l.left.is_empty());
        let m = l.model(&tr, false, t0 + Duration::from_secs(31));
        assert_eq!(m["rows"].as_array().unwrap()[1][1], "Player 2");
    }

    #[test]
    fn a_relog_starts_the_list_and_forgets_old_packets() {
        let tr = I18n::new("en");
        let t0 = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, J1, J2, P1].join("
"), t0);
        assert!(!l.seen.is_empty());
        // I join the SAME island again (a relog): the list starts empty, the old packet time is gone, nobody counts down
        l.apply(parse(IJ).unwrap(), None, t0);
        assert!(l.members.is_empty() && l.seen.is_empty() && l.left.is_empty());
        l.apply(parse(J2).unwrap(), None, t0);
        let m = l.model(&tr, false, t0);
        let rows = m["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], "In local");
        assert!(l.changed.is_none()); // (the same instance: no "instance changed")
    }

    #[test]
    fn the_warning_comes_once_when_somebody_arrives() {
        let tr = I18n::new("en");
        let t0 = Instant::now();
        let mut l = Lookout::new();
        l.read(&IJ, t0);
        assert!(l.warn_model(&tr, false, t0).is_none());
        l.apply(parse(J1).unwrap(), None, t0);
        assert!(l.warn_model(&tr, false, t0 + Duration::from_secs(4)).is_some());
        assert!(l.warn_model(&tr, false, t0 + Duration::from_secs(6)).is_none());
        // a second one joining does not raise it again
        l.apply(parse(J2).unwrap(), None, t0 + Duration::from_secs(20));
        assert!(l.warn_model(&tr, false, t0 + Duration::from_secs(21)).is_none());
        // the past of a file never raises it
        let mut l = Lookout::new();
        l.replay = true;
        l.read(&[IJ, J1].join("
"), t0);
        assert!(l.warn_model(&tr, false, t0).is_none());
        assert!(l.warn_model(&tr, true, t0).is_some()); // (made-up data while placing)
    }

    #[test]
    fn pings_come_from_the_sessions_part_of_a_bookmark() {
        let bm = "<GameVersion>\nx\n</GameVersion>\n<Sessions>\n\n\nSession 0x00000acc90e5caf3 { x822 } 'Island' 0:0:3 members\n188391539361837 x 51 ThisMachine Name Unknown\n  Y  Local Machine\n215703961753851 x 146 [0/2]((#10.0.0.1:1))Name Unknown\n  n Connected ** Comp:TURN LastRx=0.04s srtt=110ms rttvar=5\n  runid=215703961753851 queue= 0 acksrtt=0.15 loss=0.50% flowValue=32\n167103237900111 x 9 [0/2]((10.0.0.2:2))Name Unknown\n  n Connected ** Comp:UDP LastRx=0.04s srtt=76ms rttvar=5\n  runid=167103237900111 loss=0.00%\n\nSession 0x00000acc90e5caf4 { x8 } 'Wake' 0:0:2 members\n215703961753851 x 146 [0/2]((#10.0.0.1:1))Name Unknown\n  n Connected ** Comp:TURN srtt=999ms\n</Sessions>\n<Journal>\n215703961753851 x 1 srtt=5ms\n</Journal>";
        let p = parse_pings(bm, "0x00000acc90e5caf3");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0], (215703961753851, Ping { ms: 110, comp: "TURN".into(), loss: 0.5, var: 5 }));
        assert_eq!(p[1].1.ms, 76);
        assert!(parse_pings(bm, "0x00000acc90e5beef").is_empty()); // (another island)
        assert!(parse_pings("no sessions here", "0x1").is_empty());
        // and it shows on the card
        let tr = I18n::new("en");
        let now = Instant::now();
        let mut l = run(&[IJ, J1]);
        l.ping.insert(149186226814955, p[0].1.clone());
        assert_eq!(l.model(&tr, false, now)["rows"][0][1], "Player 1");
        let m = l.model(&tr, false, now);
        assert_eq!(m["rows"][0][0], "In local");
        assert_eq!(m["rows"][0][4][0], "(110 ms)"); // (loss 0.5 %: not shown)
        assert_eq!(m["rows"][0][4][1], grade_colour("green"));
        assert_eq!(m["footr"], "Show ms: Ctrl+L");
    }

    #[test]
    fn a_new_bookmark_is_read_once_and_old_ones_never() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_bm_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sess = |ms: u32| format!("<Sessions>\nSession 0x00000acca5050333 {{ x1 }} 'Island' 0:0:2 members\n149186226814955 x 98 [0/2]((1.2.3.4:5))Name Unknown\n  n Connected ** Comp:UDP srtt={ms}ms\n  runid=1 loss=0.00%\n</Sessions>\n");
        std::fs::write(dir.join("bookmark.2026-12-06T000000-1.txt"), sess(50)).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.island = Some("0x00000acca5050333".into());
        l.bookmarks(); // (the first look: what is there is the past)
        l.bookmarks();
        assert!(l.ping.is_empty());
        std::fs::write(dir.join("bookmark.2026-12-06T000100-2.txt"), sess(77)).unwrap();
        l.bookmarks(); // (seen, waits for its size to stop)
        assert!(l.ping.is_empty());
        l.bookmarks(); // (same size: read)
        assert_eq!(l.ping.get(&149186226814955).map(|p| p.ms), Some(77));
        l.ping.clear();
        l.bookmarks();
        assert!(l.ping.is_empty()); // (read once)
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn address_lines_are_never_read() {
        // v0.9.78: no country. An address line says nothing to the panel, and the card shows no country code
        assert_eq!(parse("{22:50:00GMT 1.0s} ReceiveRoutingData(149186226814955): rs=1 tm=1 fl=F wan=8.8.8.8:56111 lan=10.0.0.1:1"), None);
        let tr = I18n::new("en");
        let l = run(&[IJ, J1]);
        let m = l.model(&tr, false, Instant::now());
        assert_eq!(m["rows"][0][1], "Player 1");
        let no_cc = |m: &Value| m["rows"].as_array().unwrap().iter().all(|r| !r[1].as_str().unwrap().contains('['));
        assert!(no_cc(&m), "{m}");
        assert!(no_cc(&l.model(&tr, true, Instant::now())));
    }

    #[test]
    fn the_newest_old_bookmark_counts_when_it_is_about_my_island() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_old_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sess = |isl: &str, ms: u32| format!("<Sessions>
Session {isl} {{ x1 }} 'Island' 0:0:2 members
149186226814955 x 98 [0/2]((1.2.3.4:5))Name Unknown
  n Connected ** Comp:UDP srtt={ms}ms
  runid=1 acksrtt=0.1 loss=0.00%
</Sessions>
");
        std::fs::write(dir.join("netLog.2026-12-06T000000.01.log"), format!("{IJ}
{J1}
")).unwrap();
        std::fs::write(dir.join("bookmark.2026-12-06T000000-1.txt"), sess("0x00000acca5050333", 61)).unwrap();
        std::fs::write(dir.join("bookmark.2026-12-06T000100-2.txt"), sess("0x00000acca5050333", 62)).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.poll();
        assert_eq!(l.ping.get(&149186226814955).map(|p| p.ms), Some(62)); // (the newest of the old ones)
        // an old bookmark about another Island says nothing about this one
        let _ = std::fs::remove_file(dir.join("bookmark.2026-12-06T000100-2.txt"));
        std::fs::write(dir.join("bookmark.2026-12-06T000100-2.txt"), sess("0x00000acca5059999", 99)).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.poll();
        assert!(l.ping.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_leave_in_the_past_of_a_file_is_as_old_as_its_time_says() {
        let tr = I18n::new("en");
        let now = Instant::now();
        // left at 22:57:10, the file's newest line is 23:00:00: that is nearly 3 minutes ago, not now
        let mut l = Lookout::new();
        l.read(&[IJ, J1, J2, L1, "{23:00:00GMT 9400.000s} From 149186226814955 IP4:10.0.0.1:56111,0|x"].join("
"), now);
        let m = l.model(&tr, false, now);
        assert_eq!(m["rows"].as_array().unwrap().len(), 1, "{m}");
        // left 20 s before the newest line: shown as about 20 s
        let mut l = Lookout::new();
        l.read(&[IJ, J1, J2, L1, "{22:57:30GMT 9230.000s} From 149186226814955 IP4:10.0.0.1:56111,0|x"].join("
"), now);
        let m = l.model(&tr, false, now);
        assert_eq!(m["rows"].as_array().unwrap()[1][0], "left 20s");
    }

    #[test]
    fn scanning_dots_go_round_slowly() {
        assert_eq!((0..8).map(|i| dots(i * DOT_MS)).collect::<Vec<_>>(), vec![0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(dots(DOT_MS - 1), 0);
        let tr = I18n::new("en");
        let m = Lookout::new().model(&tr, false, Instant::now());
        assert!(m.get("rows").is_none());
        let l = run(&[IJ]);
        let note = l.model(&tr, false, Instant::now())["note"].as_str().unwrap().to_string();
        assert!(note.starts_with("Scanning") && note.trim_start_matches("Scanning").chars().all(|c| c == '.'), "{note}");
        assert!(!note.to_lowercase().contains("instance changed"));
    }

    #[test]
    fn a_jump_is_a_reset_nobody_counts_down() {
        let tr = I18n::new("en");
        let t0 = Instant::now();
        let mut l = Lookout::new();
        l.read(&[IJ, J1, J2].join("
"), t0);
        // I leave the island (the others' leave lines follow mine, in either order) and join a new one
        l.apply(parse("{23:00:00GMT 1.0s} ILeftSession(3): 0x00000acca5050333: 41956924446364 x 115 ThisMachine").unwrap(), None, t0);
        l.apply(parse("{23:00:00GMT 1.0s}  LeftSession(6): 0x00000acca5050333: 149186226814955 x 1 [0/2]((10.0.0.1:1))").unwrap(), None, t0);
        assert!(l.left.is_empty());
        l.apply(parse("{23:00:05GMT 1.0s} IJoinSession:Island: 0x00000acca5050aff: 41956924446364 x 61 ThisMachine").unwrap(), None, t0);
        let m = l.model(&tr, false, t0 + Duration::from_secs(1));
        assert!(m.get("rows").is_none(), "{m}");
        // one of them is in the new instance too: the same number, right away
        l.apply(parse("{23:00:06GMT 1.0s}  JoinSession:Island: 0x00000acca5050aff: 149186226814955 x 9 [0/2]((10.0.0.1:1))").unwrap(), None, t0);
        assert_eq!(l.model(&tr, false, t0)["rows"][0][1], "Player 1");
        // and one who leaves while I stay still counts down
        l.apply(parse("{23:00:30GMT 1.0s}  LeftSession(6): 0x00000acca5050aff: 149186226814955 x 9 [0/2]((10.0.0.1:1))").unwrap(), None, t0);
        assert_eq!(l.model(&tr, false, t0)["rows"].as_array().unwrap().len(), 1);
    }

    fn pg(ms: u32, var: u32, loss: f32) -> Ping { Ping { ms, comp: "UDP".into(), loss, var } }

    /// v0.9.79: kind on purpose, Frontier's limits for the red end (500 ms, loss above 2 %), a doubt counts for the better
    #[test]
    fn a_ping_is_graded_kindly() {
        assert_eq!(grade(&pg(53, 3, 0.0)), "green");
        assert_eq!(grade(&pg(249, 49, 1.0)), "green"); // (1 % exactly, rttvar just under: still green)
        assert_eq!(grade(&pg(250, 4, 0.0)), "yellow");
        assert_eq!(grade(&pg(170, 2, 1.41)), "yellow"); // (Burak's data: a steady 170 ms player with 1.4 % loss)
        assert_eq!(grade(&pg(440, 5, 0.0)), "yellow");
        assert_eq!(grade(&pg(169, 2, 2.63)), "red"); // (loss above Frontier's 'too high')
        assert_eq!(grade(&pg(500, 5, 0.0)), "red");
        // not settled: grey, whatever the numbers (Burak's data: 278 ms / rttvar 218 right after a join, 170 ms / 2 a minute later)
        assert_eq!(grade(&pg(278, 218, 0.0)), "grey");
        assert_eq!(grade(&pg(53, 52, 13.64)), "grey");
        assert_eq!(grade(&pg(1000, 0, 0.0)), "grey"); // (the game's placeholder of a link without a measurement)
    }

    #[test]
    fn rttvar_is_read_and_a_grey_ping_asks_to_check_again() {
        let bm = "<Sessions>
Session 0x00000acc90e5caf3 { x822 } 'Island' 0:0:3 members
188391539361837 x 51 ThisMachine Name Unknown
  Y  Local Machine
215703961753851 x 146 [0/2]((#10.0.0.1:1))Name Unknown
  n Connected ** Comp:UDP LastRx=0.04s srtt=278ms rttvar=218
  runid=215703961753851 queue= 0 acksrtt=0.15 loss=2.63% flowValue=32
167103237900111 x 9 [0/2]((10.0.0.2:2))Name Unknown
  n Connected ** Comp:UDP LastRx=0.04s srtt=169ms rttvar=2
  runid=167103237900111 acksrtt=0.24 loss=2.63%
</Sessions>";
        let p = parse_pings(bm, "0x00000acc90e5caf3");
        assert_eq!((p[0].1.var, p[1].1.var), (218, 2));
        let tr = I18n::new("en");
        let mut l = Lookout::new();
        let now = Instant::now();
        l.apply(parse("{22:55:50GMT 1.0s} IJoinSession:Island: 0x00000acc90e5caf3: 41956924446364 x 46 ThisMachine Name Unknown").unwrap(), None, now);
        l.apply(parse("{22:56:00GMT 1.0s}  JoinSession:Island: 0x00000acc90e5caf3: 215703961753851 x 146 [0/2]((10.0.0.1:1))").unwrap(), None, now);
        l.apply(parse("{22:56:01GMT 1.0s}  JoinSession:Island: 0x00000acc90e5caf3: 167103237900111 x 9 [0/2]((10.0.0.2:2))").unwrap(), None, now);
        for (id, pp) in p { l.ping.insert(id, pp); }
        let m = l.model(&tr, false, now);
        let rows = m["rows"].as_array().unwrap();
        let cell = |id_word: &str| rows.iter().find(|r| r[4][0].as_str().unwrap_or("").starts_with(id_word)).cloned().unwrap();
        assert_eq!(cell("(278 ms")[4][1], grade_colour("grey"));
        assert_eq!(cell("(169 ms")[4][0], "(169 ms, 2.6% loss)");
        assert_eq!(cell("(169 ms")[4][1], grade_colour("red"));
        assert_eq!(m["footr"], "Check again: Ctrl+L");
    }

    /// v0.9.79, Burak's netLog of 7 Dec 21:20 (he invited Cyanidex, who never accepted): the machine is in the wing session at once, but not in the wing
    #[test]
    fn an_open_invite_is_not_in_the_wing() {
        let tr = I18n::new("en");
        let now = Instant::now();
        let run = |l: &mut Lookout, lines: &[&str]| { for s in lines { if let Some(e) = parse(s) { l.apply(e, line_time(s), now); } } };
        let sent = [
            "{21:20:31GMT 15719.186s} [Wing] inviting User 4679401 to wing",
            "{21:20:31GMT 15719.186s} IJoinSession:WingSession: 0x00000acd26925d72: 41522927680992 x 68 ThisMachine Name Unknown",
            "{21:20:31GMT 15719.401s}  JoinSession:WingSession: 0x00000acd26925d72: 40832689643754 x 20 [0/2]((10.0.0.1:1))Name Unknown",
            "{21:20:31GMT 15719.491s} [Wing] Wing - Invite from 1832575 to 4679401 ack'd",
        ];
        let mut l = Lookout::new();
        run(&mut l, &[IJ]);
        run(&mut l, &sent);
        assert!(l.wing.is_empty());
        assert!(l.model(&tr, false, now).get("rows").is_none());
        // not accepted: the game drops it
        run(&mut l, &["{21:21:12GMT 15760.900s}  LeftSession(3): 0x00000acd26925d72: 40832689643754 x 7 [0/2]((10.0.0.1:1))Name Unknown",
                      "{21:21:12GMT 15760.900s} [Wing] Wing - member removed from invite list"]);
        assert!(l.wing.is_empty() && l.wing_wait.is_empty() && !l.invite);
        // accepted: the line that says so puts the machine in the wing
        let mut l = Lookout::new();
        run(&mut l, &[IJ]);
        run(&mut l, &sent);
        run(&mut l, &["{21:20:50GMT 15738.000s} [Wing] WingManager::PropagateJoinWing", "{21:20:50GMT 15738.000s} [Wing] Wing - Adding wing member 4679401 to slot 1"]);
        assert_eq!(l.wing, vec![40832689643754]);
        assert_eq!(l.model(&tr, false, now)["rows"][0][0], "In wing");
        // an invite I got (6 Dec 08:27): the inviter is in the wing only when I accept
        let mut l = Lookout::new();
        run(&mut l, &[IJ, "{08:27:09GMT 219.001s} [Wing] Wing - Received friend invite",
                      "{08:27:09GMT 219.084s}  JoinSession:WingSession: 0x00000accbbc6c5ea: 2873497371839 x 27 [0/2]((10.0.0.2:2))Name Unknown"]);
        assert!(l.wing.is_empty());
        run(&mut l, &["{08:27:45GMT 254.830s} [Wing] Wing - Accepting invite to wing session 0xaccbbc6c5ea"]);
        assert_eq!(l.wing, vec![2873497371839]);
        // no invite open (a lobby, a wing already there): as before, in the wing at once
        let mut l = Lookout::new();
        run(&mut l, &[IJ, "{04:40:41GMT 267.815s}  JoinSession:WingSession: 0x00000accb5779058: 28692299998128 x 13 [0/2]((10.0.0.3:3))Name Unknown"]);
        assert_eq!(l.wing, vec![28692299998128]);
    }

    #[test]
    fn follows_a_file_by_offset() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("netLog.2026-12-06T000000.01.log");
        std::fs::write(&f, format!("{IJ}\n{J1}\n")).unwrap();
        let mut l = Lookout::new();
        l.dir = Some(dir.clone()); l.dir_sure = true;
        l.poll();
        assert_eq!(l.members.len(), 1);
        use std::io::Write;
        let mut h = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        write!(h, "{J2}\n{{22:57:00GMT 1s}}  JoinSession:Isl").unwrap(); // (an unfinished line waits)
        l.last_poll = None;
        l.poll();
        assert_eq!(l.members.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Burak's own PC only: the newest real netLog (prints no address).
    #[test]
    #[ignore]
    fn real_log() {
        let mut l = Lookout::new();
        l.poll();
        let tr = I18n::new("en");
        println!("island {:?} members {}", l.island, l.members.len());
        println!("{}", l.model(&tr, false, Instant::now()));
        // the newest real bookmark: pings for the island written in its own <Sessions> part
        let dir = l.dir.clone().unwrap();
        let mut bms: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("bookmark.")).collect();
        bms.sort_by_key(|e| e.file_name());
        if let Some(b) = bms.last() {
            let text = String::from_utf8_lossy(&std::fs::read(b.path()).unwrap()).to_string();
            let a = text.find("<Sessions>").unwrap();
            let isl = text[a..].lines().find(|l| l.contains("'Island'")).and_then(|l| l.strip_prefix("Session ")).and_then(|l| l.split_whitespace().next()).unwrap().to_string();
            println!("bookmark pings: {:?}", parse_pings(&text, &isl));
        }
    }

    /// The live path with the window on: it must neither hang nor panic, with the game's real Logs folder.
    #[test]
    #[ignore]
    fn host_draw_with_lookout_on() {
        let mut h = crate::host::Host::new(true).unwrap();
        h.lk.armed = true;
        for (k, w) in h.set.win.iter_mut() { if *k == "lookout" { w.on = true; } }
        let t0 = Instant::now();
        for i in 0..3 {
            let tick = h.draw(1_000_000.0 + i as f64);
            let n = tick.items.as_ref().map(|v| v.len()).unwrap_or(0);
            println!("draw {i}: {n} items, {:?}", t0.elapsed());
            if let Some(items) = tick.items { for it in items { if it[0] == "lookout" { println!("{}", it[1]); } } }
        }
    }

    /// Replay of one session (set LK_NET, LK_JRN and optionally LK_FROM, LK_TO): the netLog and the Journal merged by time, as they came.
    #[test]
    #[ignore]
    fn replay_operation() {
        let log = String::from_utf8_lossy(&std::fs::read(std::env::var("LK_NET").expect("set LK_NET to a netLog file")).unwrap()).to_string();
        let jr = String::from_utf8_lossy(&std::fs::read(std::env::var("LK_JRN").expect("set LK_JRN to a Journal file")).unwrap()).to_string();
        let mut ev: Vec<(u32, u8, String)> = Vec::new();
        for l in log.lines() { if let Some(t) = line_time(l) { ev.push((t, 0, l.to_string())); } }
        for l in jr.lines() {
            if !(l.contains("\"WingAdd\"") || l.contains("\"WingJoin\"") || l.contains("\"event\":\"Commander\"")) { continue; }
            let ts = l.split("\"timestamp\":\"").nth(1).unwrap_or("");
            let hms = &ts[11..19];
            let t = hms[0..2].parse::<u32>().unwrap() * 3600 + hms[3..5].parse::<u32>().unwrap() * 60 + hms[6..8].parse::<u32>().unwrap();
            ev.push((t, 1, l.to_string()));
        }
        let (from, to) = match (std::env::var("LK_FROM"), std::env::var("LK_TO")) { (Ok(f), Ok(t)) => (f.parse::<u32>().unwrap(), t.parse::<u32>().unwrap()), _ => (2 * 3600 + 30 * 60, 2 * 3600 + 56 * 60) };
        ev.retain(|e| e.0 >= from && e.0 <= to);
        ev.sort_by_key(|e| (e.0, e.1));
        let base = Instant::now();
        let mut l = Lookout::new();
        for (t, kind, line) in &ev {
            let now = base + Duration::from_secs((*t - from) as u64);
            if *kind == 0 {
                if let Some(e) = parse(line) { let show = matches!(e, Ev::IJoin(..) | Ev::OpStart(..) | Ev::OpEnd(..) | Ev::ILeft(..) | Ev::WingOk | Ev::WingInvite) || matches!(&e, Ev::Join(ty, ..) if ty == "WingSession"); l.apply(e, Some(*t), now); l.bind(now); if show { let tr = I18n::new("en"); let m = l.model(&tr, false, now); println!("{:02}:{:02}:{:02} op {} wing {} rows {} warn {}", t / 3600, t / 60 % 60, t % 60, l.op.is_some(), l.wing.len(), m["rows"], l.warn_until.is_some_and(|w| now < w)); } continue; }
            } else {
                l.feed_journal(&serde_json::from_str::<Value>(line).unwrap(), now);
                println!("{:02}:{:02}:{:02} journal {} -> names {:?} pending {:?}", t / 3600, t / 60 % 60, t % 60, line.split("\"event\":\"").nth(1).unwrap().split('"').next().unwrap(), l.names.values().collect::<Vec<_>>(), l.pending.iter().map(|p| p.0.clone()).collect::<Vec<_>>());
            }
        }
        println!("members {:?}", l.members.iter().map(|m| (m % 10000, l.names.get(m).cloned())).collect::<Vec<_>>());
        println!("names {:?}", l.names.iter().map(|(k, v)| (k % 10000, v.clone())).collect::<Vec<_>>());
    }

    /// 17 Dec 2026: every warning a netLog would have raised, with what the panel knew at that moment. LK_NETS: netLog files, ';' between (only read).
    #[test]
    #[ignore]
    fn replay_warnings() {
        for p in std::env::var("LK_NETS").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let log = String::from_utf8_lossy(&std::fs::read(p).unwrap()).to_string();
            let base = Instant::now();
            let (mut l, mut t0, mut shown) = (Lookout::new(), None, None);
            let (mut op_t, mut ever_wing, mut ij) = (None::<u32>, HashSet::<u64>::new(), 0u32);
            println!("== {}", p.rsplit(['/', '\\']).next().unwrap_or(p));
            for line in log.lines() {
                let (Some(ev), Some(t)) = (parse(line), line_time(line)) else { continue };
                let start = *t0.get_or_insert(t);
                let now = base + Duration::from_secs(((t + 86400 - start) % 86400) as u64);
                let hms = |t: u32| format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60);
                match &ev {
                    Ev::OpStart(..) => { op_t = Some(t); println!("{} operation starts", hms(t)); }
                    Ev::OpEnd(no) => { if *no == l.op_no { op_t = None; println!("{} operation cleared", hms(t)); } }
                    Ev::IJoin(..) => ij = t,
                    Ev::Join(ty, _, id) if ty == "WingSession" => { ever_wing.insert(*id); }
                    _ => {}
                }
                let who = match &ev { Ev::Join(ty, _, id) if ty == "Island" => Some(*id), _ => None };
                l.apply(ev, Some(t), now);
                if l.warn_until != shown {
                    shown = l.warn_until;
                    let id = who.unwrap_or(0);
                    println!("{} WARNING for {:04}: {} s after my own join, operation {}, wing now {:?}, in a wing earlier in this log: {}",
                        hms(t), id % 10000, (t + 86400 - ij) % 86400, op_t.map(|o| format!("{} s old", (t + 86400 - o) % 86400)).unwrap_or("no".into()),
                        l.wing.iter().map(|w| w % 10000).collect::<Vec<_>>(), ever_wing.contains(&id));
                }
            }
        }
    }

    /// 17 Dec 2026: opened while I am already in a wing, is my wing known? The netLog is cut after an Island join of mine made in a wing, the first
    /// part is read as at a start (a copy in the temp folder), the rest comes line by line; compared with reading it all. LK_NETS as above.
    #[test]
    #[ignore]
    fn replay_opened_midway() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_mid_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let (mut cuts, mut missed, mut extra, mut lost) = (0, 0, 0, 0);
        for p in std::env::var("LK_NETS").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let log = String::from_utf8_lossy(&std::fs::read(p).unwrap()).to_string();
            let lines: Vec<&str> = log.lines().collect();
            let ev: Vec<(usize, u32, Ev)> = lines.iter().enumerate().filter_map(|(i, l)| Some((i, line_time(l)?, parse(l)?))).collect();
            let mut all = Lookout::new();
            let mut at: Vec<(usize, u32)> = Vec::new(); // (my Island joins made while a wing is known)
            for (i, t, e) in &ev {
                all.apply(e.clone(), Some(*t), Instant::now());
                if matches!(e, Ev::IJoin(..)) && !all.wing.is_empty() { at.push((*i, *t)); }
            }
            if at.is_empty() { continue; }
            let pick: Vec<(usize, u32)> = (0..4).map(|k| at[k * at.len() / 4]).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            for (cut, tc) in pick {
                std::fs::write(dir.join("netLog.2026-12-06T000000.01.log"), format!("{}\n", lines[..=cut].join("\n"))).unwrap();
                let mut started = Lookout::new();
                started.dir = Some(dir.clone()); started.dir_sure = true;
                let now = Instant::now() + Duration::from_secs(100_000);
                started.poll();
                let poll_at = Instant::now();
                let mut truth = Lookout::new();
                let when = |t: u32, from: Instant| { let d = ((t + 86400 - tc + 43200) % 86400) as i64 - 43200; if d >= 0 { from + Duration::from_secs(d as u64) } else { from.checked_sub(Duration::from_secs((-d) as u64)).unwrap_or(from) } };
                let _ = now;
                for (i, t, e) in &ev { if *i <= cut { truth.apply(e.clone(), Some(*t), when(*t, poll_at)); } }
                cuts += 1;
                if truth.wing.iter().any(|w| !started.wing.contains(w)) { missed += 1; }
                for (i, t, e) in &ev {
                    if *i <= cut { continue; }
                    let (a, b) = (truth.warn_until, started.warn_until);
                    truth.apply(e.clone(), Some(*t), when(*t, poll_at));
                    started.apply(e.clone(), Some(*t), when(*t, poll_at));
                    let (ta, sb) = (truth.warn_until != a, started.warn_until != b);
                    if sb && !ta { extra += 1; }
                    if ta && !sb { lost += 1; }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        println!("starts tried {cuts}: wing not fully known in {missed}, warnings only the started one raises {extra}, warnings only the whole read raises {lost}");
    }

    // ---- 15 Dec 2026: how often would "the i-th name to the i-th machine" be right inside a burst? (research only, set LK_NETS and LK_JRNS)
    fn civil_days(y: i64, m: i64, d: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }
    /// "2026-12-15T14:31:50" or "2026-12-15T143150" -> seconds since 1970 (as written)
    fn stamp_secs(s: &str) -> Option<i64> {
        let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(|x| x.parse().unwrap_or(0)).collect();
        if n.len() >= 4 && n[3] >= 10000 { return Some(civil_days(n[0], n[1], n[2]) * 86400 + n[3] / 10000 * 3600 + n[3] / 100 % 100 * 60 + n[3] % 100); }
        if n.len() >= 6 { return Some(civil_days(n[0], n[1], n[2]) * 86400 + n[3] * 3600 + n[4] * 60 + n[5]); }
        None
    }

    #[test]
    #[ignore]
    fn order_experiment() {
        let nets: Vec<PathBuf> = std::env::var("LK_NETS").expect("LK_NETS").split(';').map(PathBuf::from).collect();
        let jrn = PathBuf::from(std::env::var("LK_JRNS").expect("LK_JRNS"));
        let mut files: Vec<PathBuf> = Vec::new();
        for d in &nets { if let Ok(rd) = std::fs::read_dir(d) { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("netLog.") && n.ends_with(".log") { files.push(e.path()); } } } }
        files.sort();
        let mut jfiles: Vec<(i64, PathBuf)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&jrn) { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("Journal.") && n.ends_with(".log") { if let Some(t) = stamp_secs(&n["Journal.".len()..]) { jfiles.push((t, e.path())); } } } }
        jfiles.sort();
        // (guessed right, guessed wrong, guessed and never told) by group size, and by operation
        let mut tot = [[0usize; 3]; 2]; // [op][right, wrong, unknown]
        let mut by_k: std::collections::BTreeMap<usize, [usize; 3]> = Default::default();
        let mut wrong_ex: Vec<String> = Vec::new();
        let (mut nfiles, mut nbursts) = (0usize, 0usize);
        for f in &files {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            let Some(start_local) = stamp_secs(&name["netLog.".len()..]) else { continue };
            let start = start_local - 3 * 3600;
            let text = String::from_utf8_lossy(&std::fs::read(f).unwrap()).to_string();
            let mut ev: Vec<(i64, u8, String)> = Vec::new();
            let (mut day, mut last) = (start.div_euclid(86400), 0u32);
            for l in text.lines() {
                if let Some(t) = line_time(l) { if t + 3600 < last { day += 1; } last = t; ev.push((day * 86400 + t as i64, 0, l.to_string())); }
            }
            let Some(&(first, ..)) = ev.first() else { continue };
            let end = ev.last().unwrap().0;
            for (js, p) in &jfiles {
                if *js - 3 * 3600 > end + 86400 || *js - 3 * 3600 < start - 2 * 86400 { continue; }
                let jt = String::from_utf8_lossy(&std::fs::read(p).unwrap()).to_string();
                for l in jt.lines() {
                    if !(l.contains("\"WingAdd\"") || l.contains("\"WingJoin\"") || l.contains("\"WingLeave\"") || l.contains("\"event\":\"Commander\"") || l.contains("\"event\":\"LoadGame\"")) { continue; }
                    let Some(ts) = l.split("\"timestamp\":\"").nth(1).and_then(|x| x.split('"').next()) else { continue };
                    let Some(a) = stamp_secs(ts) else { continue };
                    if a >= first - 3600 && a <= end { ev.push((a, 1, l.to_string())); }
                }
            }
            ev.sort_by_key(|e| (e.0, e.1));
            let base = Instant::now();
            let mut l = Lookout::new();
            let mut truth: HashMap<u64, String> = HashMap::new();
            let mut guess: HashMap<u64, (String, usize, bool)> = HashMap::new();
            let mut any = false;
            for (a, kind, line) in &ev {
                let now = base + Duration::from_secs((*a - ev[0].0).max(0) as u64);
                if *kind == 0 { if let Some(e) = parse(line) { l.apply(e, Some((*a).rem_euclid(86400) as u32), now); l.bind(now); } }
                else if let Ok(v) = serde_json::from_str::<Value>(line) { l.feed_journal(&v, now); }
                // newly told names are the truth for their machine; what was guessed for them before is judged now
                for (m, n) in l.names.clone() {
                    if truth.contains_key(&m) { continue; }
                    truth.insert(m, n.clone());
                    if let Some((g, k, op)) = guess.remove(&m) {
                        let slot = if g == n { 0 } else { 1 };
                        tot[op as usize][slot] += 1; by_k.entry(k).or_default()[slot] += 1;
                        if slot == 1 && wrong_ex.len() < 6 { wrong_ex.push(format!("{} k={} machine {} guessed {} was {}", name, k, m % 10000, g.len(), n.len())); }
                    }
                }
                // what "the i-th name to the i-th machine" would say for the machines that wait (only when the numbers are equal: a group that came together)
                let taken: HashSet<String> = l.names.values().cloned().collect();
                let free: Vec<String> = l.pending.iter().filter(|(n, _)| !taken.contains(n)).map(|(n, _)| n.clone()).collect();
                let me = l.me;
                let unn: Vec<u64> = l.wing.iter().copied().filter(|m| Some(*m) != me && !l.names.contains_key(m) && l.wing_t.get(m).is_some_and(|t| now >= *t + SETTLE)).collect();
                if unn.len() >= 2 && unn.len() == free.len() {
                    any = true;
                    for (m, n) in unn.iter().zip(free.iter()) { guess.insert(*m, (n.clone(), unn.len(), l.op.is_some())); }
                }
            }
            for (_, (_, k, op)) in guess { tot[op as usize][2] += 1; by_k.entry(k).or_default()[2] += 1; }
            nfiles += 1; if any { nbursts += 1; }
        }
        println!("netLogs {} with a group {}", nfiles, nbursts);
        println!("outside an operation: right {} wrong {} never told {}", tot[0][0], tot[0][1], tot[0][2]);
        println!("in an operation:      right {} wrong {} never told {}", tot[1][0], tot[1][1], tot[1][2]);
        for (k, v) in by_k { println!("group of {k}: right {} wrong {} never told {}", v[0], v[1], v[2]); }
        for w in wrong_ex { println!("{w}"); }
    }
}
