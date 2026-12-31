//! LOCAL INSTANCE: which name belongs to which machine when a whole group is there at once (28 Dec 2026, Burak: joining a group as the 4th).
//! The order they come in says nothing sure. Three things the game writes itself do:
//! 1. When I join a group, the Journal's WingJoin lists the names (`Others`) and the netLog lists the same people, in the same order, by user number
//!    (`[Wing] Wing - other slot 0 commander C user U`). The i-th name is the i-th user (59 of 59 joins, no name ever at two users).
//! 2. The game opens one voice session (`Talk`) for each of them. Its id is a fixed number plus the owner's user number. That fixed number is not in
//!    this code: my own session (`MyTalk`) less my own user number gives it.
//! 3. The first machine that comes into that voice session after me is its owner.
//! So name -> user -> voice session -> machine. The user stays the same person in every wing and operation, so a name once known is kept.
//! The one trap: when an operation starts the owner can be late, and then somebody else is the first one in. A machine that belongs to somebody already
//! is never the owner of a second session. If both came in the same meeting nobody can say which one is wrong: then it has no name from here.
//! All numbers live in memory only while the app runs. They are never shown, written or sent.

use super::{digits, SETTLE};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// the owner is in the session within a second or two; one who comes this much later is not taken for it
const OWNER_S: i64 = 8;
/// two claims of one machine clash only while the first is this fresh. One that has stood longer is the older evidence, also inside the same meeting
const FRESH: Duration = Duration::from_secs(15);

/// `n`: how often it was the first one in there. `rival`: another session it was first in later, and how often (the owner late, or this binding is the wrong one)
struct Own { voice: u64, meet: u32, at: Instant, n: u32, rival: (u64, u32) }

#[derive(Default)]
pub struct Link {
    my_voice: Option<u64>,
    my_user: Option<u64>,
    /// the group list being read (users in the order of their slots)
    slots: Vec<u64>,
    slots_t: u32,
    /// the numbers of all slots of that list (the others', mine, the empty ones), and mine was there: a list that lost a line is not used
    slot_nos: Vec<u64>,
    slot_mine: bool,
    /// group lists and WingJoin names that have not found each other yet: (time of day, ..). Either file can be read first
    lists: Vec<(u32, Vec<u64>)>,
    told: Vec<(u32, Vec<String>)>,
    /// user -> commander name
    users: HashMap<u64, String>,
    /// voice sessions I am in: (when I came in, somebody came in after me)
    voices: HashMap<u64, (u32, bool)>,
    /// machine -> the voice session it owns
    own: HashMap<u64, Own>,
    /// machines that seemed to own two sessions in this meeting
    torn: HashSet<u64>,
    /// counts up whenever a wing ends or an operation starts or ends
    meet: u32,
    /// a new owner is settled at this moment
    due: Option<Instant>,
}

/// seconds from `b` to `a`, across midnight too
fn apart(a: u32, b: u32) -> i64 { (a as i64 - b as i64 + 43200).rem_euclid(86400) - 43200 }

fn num_after(l: &str, mark: &str) -> Option<u64> { l.find(mark).and_then(|i| digits(&l[i + mark.len()..])).map(|d| d.0) }

/// the session's id right after the mark, and the rest of the line behind it
fn session<'a>(l: &'a str, mark: &str) -> Option<(u64, &'a str)> {
    let (id, rest) = l[l.find(mark)? + mark.len()..].split_once(": ")?;
    Some((u64::from_str_radix(id.trim().strip_prefix("0x")?, 16).ok()?, rest))
}

impl Link {
    /// One line of the netLog: `t` its time of day, `at` the same moment on the steady clock.
    pub fn line(&mut self, l: &str, t: u32, at: Instant) {
        if l.contains("[Wing]") {
            let user = num_after(l, " user ");
            let other = num_after(l, "- other slot ").zip(user);
            let mine = num_after(l, "- My slot ").zip(user);
            let empty = num_after(l, "- slot ").filter(|_| l.contains(" empty"));
            if let Some(no) = other.or(mine).map(|x| x.0).or(empty) {
                if self.slot_nos.is_empty() { self.slots_t = t; }
                self.slot_nos.push(no);
                if let Some((_, u)) = other { self.slots.push(u); }
                if let Some((_, u)) = mine { self.my_user = Some(u); self.slot_mine = true; }
                return;
            }
            self.end_list();
            if l.contains("= Left Wing =") { self.new_meeting(); }
        } else if l.contains("[Operation") {
            if l.contains("Preparing to load into operation") || l.contains("]ClearCurrentOperation") { self.new_meeting(); }
        } else if let Some((v, _)) = session(l, " IJoinSession:MyTalk: ") {
            self.my_voice = Some(v);
        } else if let Some((v, _)) = session(l, " IJoinSession:Talk: ") {
            self.voices.insert(v, (t, false));
        } else if let Some((v, rest)) = session(l, " JoinSession:Talk: ") {
            let Some((m, _)) = digits(rest) else { return };
            if let Some(x) = self.voices.get_mut(&v) {
                let first = !std::mem::replace(&mut x.1, true);
                let since = x.0;
                // (its known owner is here after all: whoever was taken for it since then was only the first one in)
                if let Some(at) = self.own.get(&m).filter(|o| o.voice == v).map(|o| o.at) { self.own.retain(|k, o| *k == m || o.voice != v || o.at < at); }
                if first {
                    if apart(t, since) <= OWNER_S { self.claim(m, v, at); }
                }
            }
        } else if l.contains(" ILeftSession(") {
            if let Some((v, _)) = session(l, "): ") { self.voices.remove(&v); }
        }
    }

    /// The list is over. It counts only when it is whole (slot 0, 1, 2 .. each once, mine among them) and nobody is in it twice.
    fn end_list(&mut self) {
        let (mut nos, users) = (std::mem::take(&mut self.slot_nos), std::mem::take(&mut self.slots));
        let mine = std::mem::take(&mut self.slot_mine);
        nos.sort_unstable();
        let whole = mine && nos.iter().enumerate().all(|(i, n)| i as u64 == *n);
        if users.is_empty() || !whole || users.iter().collect::<HashSet<_>>().len() != users.len() { return; }
        self.lists.push((self.slots_t, users));
        if self.lists.len() > 4 { self.lists.remove(0); }
        self.pair();
    }

    fn new_meeting(&mut self) { self.meet += 1; self.torn.clear(); }

    fn claim(&mut self, m: u64, voice: u64, at: Instant) {
        if self.torn.contains(&m) { return; }
        let meet = self.meet;
        let owned = self.own.iter().any(|(k, o)| *k != m && o.voice == voice);
        match self.own.get_mut(&m) {
            Some(o) if o.voice == voice => o.n += 1,
            // it is somebody else since an earlier meeting: the owner of this session is late. Only when that comes more often than its own was the first one wrong
            Some(o) if o.meet != meet || at >= o.at + FRESH => {
                if owned { return; } // (that session has its owner)
                o.rival = (voice, if o.rival.0 == voice { o.rival.1 + 1 } else { 1 });
                if o.rival.1 > o.n { *o = Own { voice, meet, at, n: o.rival.1, rival: (0, 0) }; self.due = Some(at + SETTLE); }
            }
            Some(_) => { self.own.remove(&m); self.torn.insert(m); }
            None => { self.own.insert(m, Own { voice, meet, at, n: 1, rival: (0, 0) }); self.due = Some(at + SETTLE); }
        }
    }

    /// The Journal's WingJoin: the names in its own order.
    pub fn joined(&mut self, t: u32, names: Vec<String>) {
        if names.is_empty() { return; }
        self.told.push((t, names));
        if self.told.len() > 4 { self.told.remove(0); }
        self.pair();
    }

    /// A group list belongs to the WingJoin written 0 to 2 seconds before it, with as many names. Two that would fit: neither.
    fn pair(&mut self) {
        let fits = |l: &(u32, Vec<u64>), n: &(u32, Vec<String>)| l.1.len() == n.1.len() && (-1..=4).contains(&apart(l.0, n.0));
        let mut i = 0;
        while i < self.lists.len() {
            let of: Vec<usize> = (0..self.told.len()).filter(|k| fits(&self.lists[i], &self.told[*k])).collect();
            if of.len() == 1 && self.lists.iter().filter(|l| fits(l, &self.told[of[0]])).count() == 1 {
                let (users, names) = (self.lists.remove(i).1, self.told.remove(of[0]).1);
                for (u, n) in users.into_iter().zip(names) {
                    self.users.retain(|k, v| *k == u || *v != n);
                    self.users.insert(u, n);
                }
            } else { i += 1; }
        }
    }

    fn user(&self, m: u64) -> Option<u64> {
        let base = self.my_voice?.checked_sub(self.my_user?)?;
        self.own.get(&m)?.voice.checked_sub(base)
    }

    /// The name of a machine and since when it is known to be that player's. Nothing before it has settled: a clash comes within a second or two.
    pub fn name(&self, m: u64, now: Instant) -> Option<(&String, Instant)> {
        let o = self.own.get(&m)?;
        if now < o.at + SETTLE { return None; }
        Some((self.users.get(&self.user(m)?)?, o.at))
    }

    pub fn is_torn(&self, m: u64) -> bool { self.torn.contains(&m) }

    pub fn machines(&self) -> Vec<u64> { self.own.keys().copied().collect() }

    /// Can this name be this machine's? No when either is known to be somebody else's.
    pub fn may_be(&self, m: u64, name: &str) -> bool {
        let Some(u) = self.user(m) else { return true };
        match self.users.get(&u) { Some(n) => n == name, None => !self.users.values().any(|n| n == name) }
    }

    /// A name that was bound by its time alone: the player keeps it in the next wing, also with another machine.
    pub fn learn(&mut self, m: u64, name: &str) {
        if let Some(u) = self.user(m) { if self.may_be(m, name) { self.users.insert(u, name.to_string()); } }
    }

    /// Has a new owner settled since the last look? (once)
    pub fn due(&mut self, now: Instant) -> bool {
        if self.due.is_some_and(|d| now >= d) { self.due = None; return true; }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use serde_json::json;

    // (made up: the voice sessions are BASE + the user's number, as the game does it)
    const BASE: u64 = 0x2_0000_0000;
    const ME: u64 = 500;
    const ISLAND: &str = "{10:00:01GMT 1.0s} IJoinSession:Island: 0x0000000000000a01: 9000 x 46 ThisMachine Name Unknown";

    fn login() -> String { format!("{{10:00:00GMT 1.0s}} IJoinSession:MyTalk: {:#x}: 9000 x 1 ThisMachine Name Unknown\n{ISLAND}\n", BASE + ME) }
    fn slots(t: &str, users: &[u64]) -> String {
        let mut s = format!("{{{t}GMT 1.0s}} IJoinSession:WingSession: 0x0b: 9000 x 55 ThisMachine Name Unknown\n");
        for (i, u) in users.iter().enumerate() { s += &format!("{{{t}GMT 1.0s}} [Wing] Wing - other slot {i} commander {} user {u}\n", 70_000 + u); }
        s + &format!("{{{t}GMT 1.0s}} [Wing] Wing - My slot {} commander 70500 user {ME}\n{{{t}GMT 1.0s}} [Wing] Wing - Declined all invites\n", users.len())
    }
    fn wing(t: &str, m: u64) -> String { format!("{{{t}GMT 1.0s}}  JoinSession:WingSession: 0x0b: {m} x 18 [0/2]((10.0.0.1:1))Name Unknown\n") }
    fn open(t: &str, user: u64) -> String { format!("{{{t}GMT 1.0s}} IJoinSession:Talk: {:#x}: 9000 x 18 ThisMachine Name Unknown\n", BASE + user) }
    fn talk(t: &str, user: u64, m: u64) -> String { format!("{{{t}GMT 1.0s}}  JoinSession:Talk: {:#x}: {m} x 18 [0/2]((10.0.0.1:1))Name Unknown\n", BASE + user) }
    fn left(t: &str) -> String { format!("{{{t}GMT 1.0s}} ILeftSession(3): 0x0b: 9000 x 28 ThisMachine\n{{{t}GMT 1.0s}} [Wing] ================ Left Wing ================\n") }
    fn close(t: &str, user: u64) -> String { format!("{{{t}GMT 1.0s}} ILeftSession(3): {:#x}: 9000 x 28 ThisMachine\n", BASE + user) }
    fn joined(t: &str, names: &[&str]) -> Value { json!({"timestamp": format!("2026-12-28T{t}Z"), "event": "WingJoin", "Others": names}) }
    fn ev(t: &str, event: &str, name: &str) -> Value { json!({"timestamp": format!("2026-12-28T{t}Z"), "event": event, "Name": name}) }
    fn sec(n: u64) -> Duration { Duration::from_secs(n) }

    /// three people, their machines come in another order than their names
    fn group(l: &mut Lookout, now: Instant, journal_first: bool) {
        l.read(&login(), now);
        let j = joined("10:01:08", &["Alder", "Birch", "Cedar"]);
        if journal_first { l.feed_journal(&j, now + sec(68)); }
        l.read(&(slots("10:01:10", &[11, 12, 13]) + &wing("10:01:10", 3003) + &wing("10:01:10", 1001) + &wing("10:01:11", 2002)
            + &open("10:01:11", 13) + &talk("10:01:11", 13, 3003) + &talk("10:01:11", 13, 1001) + &open("10:01:11", 11) + &talk("10:01:11", 11, 1001) + &talk("10:01:11", 11, 3003)
            + &open("10:01:12", 12) + &talk("10:01:12", 12, 2002) + &talk("10:01:12", 12, 3003)), now + sec(71));
        if !journal_first { l.feed_journal(&j, now + sec(75)); }
    }
    fn names(l: &Lookout) -> Vec<Option<&str>> { [1001, 2002, 3003].iter().map(|m| l.shown(m).map(String::as_str)).collect() }
    const ALL: [Option<&str>; 3] = [Some("Alder"), Some("Birch"), Some("Cedar")];

    #[test]
    fn a_group_is_named_by_the_games_own_list_not_by_the_order() {
        for journal_first in [true, false] {
            let (mut l, now) = (Lookout::new(), Instant::now());
            group(&mut l, now, journal_first);
            l.tick(now + sec(80));
            assert_eq!(names(&l), ALL, "journal first: {journal_first}");
            assert!(l.pending.is_empty() && l.guessed.is_empty());
            let card = l.model(&I18n::new("en"), false, now + sec(80)).to_string();
            assert!(card.contains("CMDR Alder\"") && !card.contains("? CMDR"), "a sure name has no mark: {card}");
        }
    }

    /// The case of 28 Dec: the operation starts, the game names only one of the three again, and a machine of the group comes back first in every voice session.
    #[test]
    fn the_names_stay_when_the_operation_starts() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        group(&mut l, now, true);
        l.read(&("{10:01:47GMT 1.0s} [Operation 77] Preparing to load into operation\n".to_string() + &left("10:01:49") + &close("10:01:49", 11) + &close("10:01:49", 12) + &close("10:01:49", 13)), now + sec(109));
        l.feed_journal(&json!({"timestamp": "2026-12-28T10:01:49Z", "event": "WingLeave"}), now + sec(110));
        l.feed_journal(&ev("10:01:54", "WingAdd", "Alder"), now + sec(114));
        // (the owner of 11 is late: 3003 is in 11's session before it)
        l.read(&(open("10:01:54", 13) + &talk("10:01:54", 13, 3003) + &open("10:01:54", 11) + &talk("10:01:54", 11, 3003) + &wing("10:01:55", 3003) + &wing("10:01:56", 1001) + &talk("10:01:56", 11, 1001)
            + &open("10:01:56", 12) + &talk("10:01:56", 12, 2002) + &wing("10:01:56", 2002)), now + sec(116));
        assert_eq!(names(&l), ALL, "at once, not after a wait");
        l.tick(now + sec(200));
        assert_eq!(names(&l), ALL);
    }

    /// Nobody was known before and one machine is the first in two sessions: one of the two is wrong, so it gets no name from here.
    #[test]
    fn a_machine_first_in_two_new_sessions_gets_no_name() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        l.read(&login(), now);
        l.feed_journal(&joined("10:01:08", &["Alder", "Birch"]), now + sec(68));
        l.read(&(slots("10:01:10", &[11, 12]) + &wing("10:01:10", 2002) + &open("10:01:11", 11) + &talk("10:01:11", 11, 2002) + &open("10:01:12", 12) + &talk("10:01:12", 12, 2002) + &wing("10:01:13", 1001) + &talk("10:01:13", 11, 1001)), now + sec(73));
        for s in [73, 80] {
            l.tick(now + sec(s));
            assert!(l.linked.is_empty(), "{:?}", l.linked);
            assert_eq!((l.shown(&1001), l.shown(&2002)), (None, None), "not by the order either");
        }
    }

    /// A newcomer was the first one in a late player's session and got that name: put right as soon as its own session says so more often.
    #[test]
    fn a_wrong_first_owner_is_put_right() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        l.read(&login(), now);
        l.feed_journal(&joined("10:01:08", &["Alder", "Birch"]), now + sec(68));
        l.read(&(slots("10:01:10", &[11, 12]) + &wing("10:01:10", 2002) + &open("10:01:11", 11) + &talk("10:01:11", 11, 2002)), now + sec(71));
        for (i, t) in ["10:10:00", "10:20:00"].iter().enumerate() {
            let at = now + sec(600 * (i as u64 + 1));
            l.read(&(left(t) + &close(t, 12) + &wing(t, 2002) + &open(t, 12) + &talk(t, 12, 2002)), at);
            l.tick(at + sec(10));
        }
        assert_eq!(l.shown(&2002).map(String::as_str), Some("Birch"));
    }

    #[test]
    fn an_owner_who_comes_much_later_is_not_the_first_one_in() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        l.read(&login(), now);
        l.feed_journal(&joined("10:01:08", &["Alder", "Birch"]), now + sec(68));
        l.read(&(slots("10:01:10", &[11, 12]) + &open("10:01:11", 11) + &wing("10:01:30", 2002) + &talk("10:01:30", 11, 2002)), now + sec(90));
        l.tick(now + sec(100));
        assert!(l.linked.is_empty());
    }

    /// A list and a WingJoin that do not fit (another number of people, too far apart, or two that fit) give no name.
    #[test]
    fn lists_that_do_not_fit_give_nothing() {
        let run = |js: &[Value]| {
            let (mut l, now) = (Lookout::new(), Instant::now());
            l.read(&login(), now);
            for j in js { l.feed_journal(j, now + sec(70)); }
            l.read(&(slots("10:01:10", &[11, 12]) + &wing("10:01:10", 2002) + &open("10:01:11", 11) + &talk("10:01:11", 11, 2002)), now + sec(71));
            l.tick(now + sec(80));
            l.linked.len()
        };
        assert_eq!(run(&[joined("10:01:09", &["Alder", "Birch"])]), 1);
        assert_eq!(run(&[joined("10:01:09", &["Alder"])]), 0);
        assert_eq!(run(&[joined("10:00:50", &["Alder", "Birch"])]), 0);
        assert_eq!(run(&[joined("10:01:08", &["Alder", "Birch"]), joined("10:01:09", &["Birch", "Dogwood"])]), 0);
    }

    #[test]
    fn a_player_who_restarts_the_game_keeps_the_name_with_the_new_machine() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        group(&mut l, now, true);
        l.read(&("{10:05:00GMT 1.0s}  LeftSession(3): 0x0b: 1001 x 1 [0/2]\n".to_string() + &left("10:06:00") + &close("10:06:00", 11)), now + sec(360));
        l.read(&(wing("10:07:00", 1009) + &open("10:07:00", 11) + &talk("10:07:01", 11, 1009)), now + sec(421));
        l.tick(now + sec(430));
        assert_eq!(l.shown(&1009).map(String::as_str), Some("Alder"));
    }

    /// GRAVITAS starts when the game has been running for a while: my own voice session is far above my last join.
    #[test]
    fn the_first_read_of_a_running_game_knows_my_own_session() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_link_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("netLog.2026-12-28T130000.01.log"), login() + &ISLAND.replace("0a01", "0a02").replace("10:00:01", "10:00:59") + "\n").unwrap();
        let mut l = Lookout::new();
        l.use_dir(dir.clone());
        l.poll();
        let now = Instant::now();
        l.feed_journal(&joined("10:01:08", &["Alder", "Birch"]), now);
        l.read(&(slots("10:01:10", &[11, 12]) + &wing("10:01:10", 2002) + &open("10:01:11", 12) + &talk("10:01:11", 12, 2002)), now);
        l.tick(now + sec(60));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(l.shown(&2002).map(String::as_str), Some("Birch"));
    }

    /// ... and has been running for more than 12 hours: the clock of the log is only a time of day.
    #[test]
    fn a_very_long_session_is_no_wait() {
        let dir = std::env::temp_dir().join(format!("gv_lookout_long_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = login() + &slots("10:01:10", &[11, 12]) + &wing("10:01:10", 2002) + &open("10:01:11", 12) + &talk("10:01:11", 12, 2002) + &ISLAND.replace("0a01", "0a02").replace("10:00:01", "23:30:00") + "\n";
        std::fs::write(dir.join("netLog.2026-12-28T130000.01.log"), text).unwrap();
        let mut l = Lookout::new();
        l.use_dir(dir.clone());
        l.poll();
        let now = Instant::now();
        l.feed_journal(&joined("10:01:08", &["Alder", "Birch"]), now);
        l.tick(now + sec(10));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(l.shown(&2002).map(String::as_str), Some("Birch"));
    }

    /// the group is Alder (1001) and Birch (2002), then the wing is over
    fn two(l: &mut Lookout, now: Instant, over: bool) {
        l.read(&login(), now);
        l.feed_journal(&joined("10:01:08", &["Alder", "Birch"]), now + sec(68));
        l.read(&(slots("10:01:09", &[11, 12]) + &wing("10:01:09", 1001) + &wing("10:01:09", 2002) + &open("10:01:10", 11) + &talk("10:01:10", 11, 1001) + &open("10:01:10", 12) + &talk("10:01:10", 12, 2002)), now + sec(70));
        l.tick(now + sec(80));
        assert_eq!(names(l)[..2], ALL[..2]);
        if over {
            l.read(&(left("10:05:00") + &close("10:05:00", 11) + &close("10:05:00", 12)), now + sec(300));
            l.feed_journal(&json!({"timestamp": "2026-12-28T10:05:00Z", "event": "WingLeave"}), now + sec(300));
        }
    }
    fn is(l: &Lookout, m: u64) -> Option<&str> { l.shown(&m).map(String::as_str) }

    /// Alder restarted the game and his own voice session comes too late to tell: the time rule still may, and it needs his name as a rival.
    #[test]
    fn a_name_of_a_machine_that_is_gone_is_free_again() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        two(&mut l, now, true);
        l.feed_journal(&ev("10:10:00", "WingAdd", "Alder"), now + sec(600));
        l.read(&(wing("10:10:00", 1009) + &open("10:10:00", 11) + &talk("10:10:12", 11, 1009)), now + sec(612));
        for s in [613, 620, 700] { l.tick(now + sec(s)); }
        assert_eq!(is(&l, 1009), Some("Alder"));

        let mut l = Lookout::new();
        two(&mut l, now, true);
        l.feed_journal(&ev("10:10:00", "WingAdd", "Alder"), now + sec(600));
        l.feed_journal(&ev("10:10:01", "WingAdd", "Cedar"), now + sec(601));
        l.read(&(wing("10:10:00", 1009) + &open("10:10:00", 11)), now + sec(601));
        l.tick(now + sec(610));
        assert_eq!(is(&l, 1009), None, "two names a second apart: neither");
    }

    #[test]
    fn a_name_that_has_stood_for_minutes_is_not_lost_to_a_newcomers_session() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        two(&mut l, now, false);
        l.feed_journal(&ev("10:40:00", "WingAdd", "Cedar"), now + sec(2400));
        l.read(&(wing("10:40:00", 3003) + &open("10:40:00", 13) + &talk("10:40:01", 13, 1001) + &talk("10:40:03", 13, 3003)), now + sec(2403));
        for s in [2404, 2410, 2460] { l.tick(now + sec(s)); assert_eq!((is(&l, 1001), is(&l, 2002)), (Some("Alder"), Some("Birch"))); }
        assert_eq!(is(&l, 3003), Some("Cedar"));
    }

    #[test]
    fn a_name_does_not_pass_on_when_its_owner_leaves() {
        let (mut l, now) = (Lookout::new(), Instant::now());
        two(&mut l, now, true);
        l.feed_journal(&joined("10:10:00", &["Alder", "Cedar"]), now + sec(600));
        l.read(&(slots("10:10:01", &[11, 13]) + &wing("10:10:01", 1001) + &wing("10:10:01", 3003) + &open("10:10:01", 11) + &talk("10:10:01", 11, 3003) + &talk("10:10:03", 11, 1001) + &open("10:10:02", 13)), now + sec(603));
        l.tick(now + sec(620));
        assert_eq!((is(&l, 1001), l.linked.get(&3003)), (Some("Alder"), None));
        l.read("{10:12:00GMT 1.0s}  LeftSession(3): 0x0b: 1001 x 18 [0/2]", now + sec(720));
        for s in [721, 730] { l.tick(now + sec(s)); assert_ne!(is(&l, 3003), Some("Alder")); }
    }

    #[test]
    fn a_broken_group_list_gives_nothing() {
        let run = |list: String, names: &[&str]| {
            let (mut l, now) = (Lookout::new(), Instant::now());
            l.read(&login(), now);
            l.feed_journal(&joined("10:01:08", names), now + sec(68));
            l.read(&(list + &wing("10:01:09", 2002) + &open("10:01:10", 12) + &talk("10:01:10", 12, 2002)), now + sec(70));
            l.tick(now + sec(80));
            is(&l, 2002).map(String::from)
        };
        let whole = slots("10:01:09", &[11, 12]);
        assert_eq!(run(whole.clone(), &["Alder", "Birch"]).as_deref(), Some("Birch"));
        // (I am between the two, one slot is empty: as the game writes it)
        let gap = whole.replace("other slot 1", "other slot 2").replace("My slot 2", "My slot 1") + "{10:01:09GMT 1.0s} [Wing] Wing - slot 3 empty\n";
        assert_eq!(run(gap, &["Alder", "Birch"]).as_deref(), Some("Birch"));
        assert_eq!(run(slots("10:01:09", &[12, 12]), &["Alder", "Birch"]), None, "somebody twice");
        let half: String = slots("10:01:09", &[11, 12, 13]).lines().filter(|x| !x.contains("slot 0")).map(|x| format!("{x}\n")).collect();
        assert_eq!(run(half, &["Alder", "Birch"]), None, "the first line is missing");
    }

    /// The row is cut at its end when the name is long and a ping stands beside it: the question mark must be left.
    #[test]
    fn the_question_mark_is_never_cut_off() {
        let (tr, now) = (I18n::new("en"), Instant::now());
        for in_op in [false, true] {
            let mut l = Lookout::new();
            l.read(&login(), now);
            l.wing.push(7);
            if in_op { l.op = Some(now); } else { l.members.push(7); }
            l.guessed.insert(7, "Somebody With A Very Long Commander Name".into());
            l.ping.insert(7, Ping { ms: 312, comp: String::new(), loss: 1.6, var: 0 });
            let cv = crate::hud::pieces::draw_canvas(&tr, &l.model(&tr, false, now), 20.0, 20.0, 1.0, "#ff7100", true);
            let drawn: Vec<String> = cv.items.iter().map(|i| format!("{:?}", i.shape)).filter(|d| d.contains("CMDR")).collect();
            assert!(!drawn.is_empty() && drawn.iter().all(|d| d.contains("? CMDR SOMEBODY") && d.contains('\u{2026}')), "{drawn:?}");
        }
    }

    #[test]
    fn midnight_is_no_gap() {
        assert_eq!((super::apart(1, 86399), super::apart(86399, 1), super::apart(10, 8)), (2, -2, 2));
    }
}
