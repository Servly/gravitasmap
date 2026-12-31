//! Claims and Bonds against every way the app and the game can start: the real Tail, the real Host and live.rs's own look at the Journal, on scratch folders with
//! made-up Journals. Each case ends with a figure, and the figure is the one of a plain replay of every line on the disk, worked out here and not by claims.rs or bonds.rs.
//! cargo test older
use crate::bonds::Bonds;
use crate::claims::older::*;
use crate::claims::Claims;
use crate::host::{format_ts, Host};
use crate::journal::Tail;
use serde_json::json;
use std::fs::{self, File};
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::sync::atomic::{AtomicU32, Ordering};

/// The game: Journals it holds open while it writes them (others may only read them), as the real one does.
struct Game {
    dir: PathBuf,
    n: i64,
    clock: i64,
    f: Option<File>,
}

impl Game {
    fn new(tag: &str) -> Game {
        let dir = std::env::temp_dir().join(format!("gravitas_older_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Game { dir, n: 0, clock: 1_796_000_000, f: None }
    }
    fn at(&self, n: i64, part: u32) -> PathBuf {
        self.dir.join(format!("Journal.2026-12-01T{:06}.{part:02}.log", 100_000 + n))
    }
    /// The game was started: a new, empty Journal.
    fn journal(&mut self) -> PathBuf {
        self.n += 1;
        self.open(1)
    }
    /// The Journal got too long: the game goes on in its .02.
    fn part(&mut self, part: u32) -> PathBuf {
        self.w(json!({"event": "Continued", "Part": part}));
        let p = self.open(part);
        self.w(json!({"event": "Fileheader", "part": part, "gameversion": "4.0.0.1"}));
        p
    }
    fn open(&mut self, part: u32) -> PathBuf {
        let p = self.at(self.n, part);
        self.f = Some(fs::OpenOptions::new().create_new(true).append(true).share_mode(1).open(&p).unwrap());
        p
    }
    fn w(&mut self, mut e: Value) {
        self.clock += 1;
        e["timestamp"] = json!(format_ts(self.clock));
        let f = self.f.as_mut().unwrap();
        f.write_all(format!("{e}\r\n").as_bytes()).unwrap();
        f.flush().unwrap();
    }
    fn head(&mut self) {
        self.w(json!({"event": "Fileheader", "part": 1, "gameversion": "4.0.0.1"}));
    }
    fn cmdr(&mut self, name: &str) {
        self.w(json!({"event": "Commander", "FID": "F1", "Name": name}));
        self.w(json!({"event": "LoadGame", "FID": "F1", "Commander": name, "Ship": "Python"}));
    }
    fn bounty(&mut self, cr: i64) {
        self.w(json!({"event": "Bounty", "Rewards": [{"Faction": "Blue Ring", "Reward": cr}], "TotalReward": cr}));
    }
    fn bond(&mut self, cr: i64) {
        self.w(json!({"event": "FactionKillBond", "Reward": cr, "AwardingFaction": "$faction_X;", "AwardingFaction_Localised": "Red Ring"}));
    }
    fn ev(&mut self, ev: &str) {
        self.w(json!({"event": ev}));
    }
    fn wing(&mut self) {
        self.w(json!({"event": "WingJoin", "Others": ["x"]}));
    }
    /// The game is started and `name` plays.
    fn plays(&mut self, name: &str) -> PathBuf {
        let p = self.journal();
        self.head();
        self.cmdr(name);
        p
    }
    /// A whole session of CMDR `name`, closed.
    fn session(&mut self, name: &str, bounty: i64, bond: i64) {
        self.journal();
        self.head();
        self.cmdr(name);
        self.bounty(bounty);
        self.bond(bond);
        self.ev("Shutdown");
        self.f = None;
    }
}
impl Drop for Game {
    fn drop(&mut self) {
        self.f = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

type Figure = [i64; 4];

/// (claims, their wing part, bonds, their wing part), or None while the older Journals are being read.
fn figure(c: &mut Claims, b: &mut Bonds) -> Option<Figure> {
    let base = c.base().to_string();
    b.set_base(&base);
    let (c, b) = (c.view(), b.view());
    (!c.is_null() && b["ready"] == json!(true)).then(|| [c[0].as_i64().unwrap(), c[2].as_i64().unwrap(), b["total"].as_i64().unwrap(), b["bonus"].as_i64().unwrap()])
}

/// The app: live.rs's loop, only the lines that read the Journal.
struct App {
    tail: Tail,
    h: Host,
}
impl App {
    fn new(dir: &Path) -> App {
        let mut tail = Tail::with_folder(dir.to_path_buf());
        tail.collect = true;
        App { tail, h: Host::new(false).unwrap() }
    }
    fn tick(&mut self) {
        self.tail.poll();
        self.look();
    }
    fn look(&mut self) {
        let (past, live) = crate::live::journal_look(&mut self.tail, &mut self.h);
        if !past.is_empty() {
            self.h.catch_up(&past.into_iter().map(|(v, _)| v).collect::<Vec<_>>());
        }
        for (v, _) in &live {
            self.h.handle(v, 1_796_000_000.0);
        }
    }
    fn figure(&mut self) -> Option<Figure> {
        figure(&mut self.h.claims, &mut self.h.bonds)
    }
    /// The loop goes on until both have nothing left to read.
    fn settle(&mut self) -> Figure {
        for _ in 0..1000 {
            self.tick();
            let f = self.figure();
            if self.h.claims.past.settled() && self.h.bonds.settled() {
                return f.expect("a figure");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("still reading");
    }
    /// The loop goes on for so many milliseconds. Every figure it showed, one after the other (None: "reading Journal…").
    fn run(&mut self, ms: u64) -> Vec<Option<Figure>> {
        let (t, mut seen) = (Instant::now(), Vec::new());
        while t.elapsed() < Duration::from_millis(ms) {
            self.tick();
            let f = self.figure();
            if seen.last() != Some(&f) {
                seen.push(f);
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        seen
    }
    /// ...and the newest Journal has been looked for again (Tail does that every 2 s).
    fn later(&mut self) -> Figure {
        std::thread::sleep(Duration::from_millis(2050));
        self.settle()
    }
}

/// The CMDR a Journal names, and its lines (whole ones only).
fn lines(p: &Path) -> (Option<String>, Vec<Value>) {
    let t = String::from_utf8_lossy(&fs::read(p).unwrap()).into_owned();
    let es: Vec<Value> = t.split_inclusive('\n').filter(|l| l.ends_with('\n')).filter_map(|l| serde_json::from_str(l.trim_start_matches('\u{feff}')).ok()).collect();
    (es.iter().find(|e| e["event"] == "Commander").map(|e| e["Name"].as_str().unwrap().to_string()), es)
}

/// A plain replay of every whole line on the disk, Journal by Journal, with the rules written out here. Bounties are lost with the ship, bonds are not. Nobody is in a wing
/// as the game starts; a .02 goes on in the wing (Bonds starts every Journal without one, as in 0.9.88).
fn replay(dir: &Path, name: &str, base: &str) -> Figure {
    let (mut bounty, mut bounty_wing, mut bond, mut bond_wing) = (0i64, 0i64, 0i64, 0i64);
    let mut wing = false;
    for p in crate::journal::journal_files(dir) {
        let (who, es) = lines(&p);
        if p.to_string_lossy().ends_with(".01.log") {
            wing = false;
        }
        let mut wing_b = false;
        if who.is_some_and(|w| w != name) {
            continue;
        }
        for e in &es {
            let counts = base.is_empty() || e["timestamp"].as_str().unwrap() > base;
            match e["event"].as_str().unwrap() {
                "WingJoin" => (wing, wing_b) = (true, true),
                "WingLeave" => (wing, wing_b) = (false, false),
                "LoadGame" => wing_b = false,
                "Died" => (bounty, bounty_wing) = (0, 0),
                "Bounty" if counts => {
                    let cr = e["TotalReward"].as_i64().unwrap();
                    bounty += cr;
                    if wing { bounty_wing += cr; }
                }
                "FactionKillBond" if counts => {
                    let cr = e["Reward"].as_i64().unwrap();
                    bond += cr;
                    if wing_b { bond_wing += (cr as f64 * 0.075).round() as i64; }
                }
                "RedeemVoucher" if counts && e["Type"] == "CombatBond" => (bond, bond_wing) = (0, 0),
                "RedeemVoucher" if counts => (bounty, bounty_wing) = (0, 0),
                _ => {}
            }
        }
    }
    [bounty, (bounty_wing as f64 * 0.075).round() as i64, bond, bond_wing]
}

/// Another program holds this Journal: nobody else can open it. (It gets it as soon as a reading of ours has let it go.)
fn hold(p: &Path) -> File {
    for _ in 0..400 {
        if let Ok(f) = fs::OpenOptions::new().read(true).share_mode(0).open(p) {
            return f;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("{} could not be held", p.display());
}

/// The running app's figure is the plain replay's, and the one of an app started now.
fn right(app: &mut App, g: &Game, name: &str) -> Figure {
    let f = app.settle();
    let base = app.h.claims.base().to_string();
    assert_eq!(f, replay(&g.dir, name, &base), "against the plain replay");
    let mut fresh = App::new(&g.dir);
    fresh.h.claims.set_base(&base);
    assert_eq!(f, fresh.settle(), "against an app started now");
    assert_eq!(app.h.claims.view(), fresh.h.claims.view(), "the whole claims view");
    assert_eq!(app.h.bonds.view(), fresh.h.bonds.view(), "the whole bonds view");
    f
}

#[test]
fn app_first_then_the_game() {
    let mut g = Game::new("app_first");
    g.session("Ada", 1000, 20);
    g.session("Ada", 2000, 40);
    let mut a = App::new(&g.dir);
    assert_eq!(right(&mut a, &g, "Ada"), [3000, 0, 60, 0]);
    // the game starts: an empty Journal, its first line, the main menu, then the game itself
    g.journal();
    assert_eq!(a.later(), [3000, 0, 60, 0], "an empty new Journal");
    g.head();
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [3000, 0, 60, 0], "in the main menu");
    g.cmdr("Ada");
    g.bounty(500);
    g.bond(7);
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [3500, 0, 67, 0]);
}

#[test]
fn game_first_then_the_app() {
    let mut g = Game::new("game_first");
    g.session("Ada", 1000, 20);
    g.journal();
    g.head();
    g.cmdr("Ada");
    g.bounty(300);
    g.bond(5);
    let mut a = App::new(&g.dir);
    assert_eq!(right(&mut a, &g, "Ada"), [1300, 0, 25, 0]);
    g.bounty(200);
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [1500, 0, 25, 0]);
}

/// Row 7: the first look finds the Journal the game has just made, with nothing in it.
#[test]
fn both_at_once_the_first_look_finds_an_empty_journal() {
    let mut g = Game::new("both");
    g.session("Ada", 1000, 20);
    g.journal();
    let mut a = App::new(&g.dir);
    assert_eq!(a.settle(), [1000, 0, 20, 0], "the figure does not wait for a line");
    g.head();
    a.tick();
    g.cmdr("Ada");
    a.tick();
    g.bounty(400);
    g.bond(3);
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [1400, 0, 23, 0]);
}

/// The first look finds only the first line: the game stands in its main menu and has not said who plays (44 s in Burak's Journals). The bonds of every older
/// Journal were left out in that case, for the whole run of the app.
#[test]
fn the_app_starts_while_the_game_is_in_its_main_menu() {
    let mut g = Game::new("menu");
    g.session("Ada", 1000, 20);
    g.journal();
    g.head();
    let mut a = App::new(&g.dir);
    assert_eq!(right(&mut a, &g, "Ada"), [1000, 0, 20, 0]);
    // and a Journal that never gets further (the game was closed there) is the newest one for ever after
    g.ev("Shutdown");
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [1000, 0, 20, 0]);
}

#[test]
fn a_journal_that_appears_later() {
    let mut g = Game::new("later");
    let mut a = App::new(&g.dir);
    assert_eq!(a.settle(), [0, 0, 0, 0], "no Journal at all: nothing is owed");
    g.journal();
    assert_eq!(a.later(), [0, 0, 0, 0]);
    g.head();
    g.cmdr("Ada");
    g.bounty(700);
    g.bond(9);
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [700, 0, 9, 0]);
}

#[test]
fn no_folder_still_answers_and_a_folder_that_comes_later_is_read() {
    let mut g = Game::new("nofolder");
    g.session("Ada", 1000, 20);
    g.session("Ada", 10, 1);
    let mut a = App::new(&g.dir);
    a.tail = Tail::new(); // (not asked to look: it knows no folder)
    a.look();
    assert_eq!(a.figure(), Some([0, 0, 0, 0]));
    a.tail = Tail::with_folder(g.dir.clone());
    a.tail.collect = true;
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [1010, 0, 21, 0]);
}

/// A newer Journal appears while the older ones are still being read (a file another program holds keeps that reading going), and then another one.
#[test]
fn new_journals_while_the_older_ones_are_read() {
    let mut g = Game::new("during");
    g.session("Ada", 1000, 20);
    g.session("Ada", 2000, 40);
    let held = hold(&g.at(1, 1));
    let mut a = App::new(&g.dir);
    a.tick();
    // (the reading waits on the file; the newest Journal at the first look is replaced twice before it is over)
    for cr in [300, 50] {
        g.session("Ada", cr, 1);
    }
    a.tick();
    assert_eq!(a.figure(), None, "not a figure without the file that is held");
    drop(held);
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [3350, 0, 62, 0]);
}

/// The last lines of a Journal, written in the moment before the next one is made. The live feed reads them at one look and the new Journal at the next (journal.rs poll);
/// until 28 Dec 2026 it went to the new one at once and never saw them. When the file is held at that moment it still does not: the_journal_just_left_is_held...
#[test]
fn lines_written_just_before_a_newer_journal_are_not_lost() {
    let mut g = Game::new("lastlines");
    g.session("Ada", 1000, 20);
    g.journal();
    g.head();
    g.cmdr("Ada");
    let mut a = App::new(&g.dir);
    a.settle();
    std::thread::sleep(Duration::from_millis(2050));
    g.bounty(77);
    g.bond(7);
    g.journal();
    g.head();
    g.cmdr("Ada");
    g.bounty(5);
    a.tick();
    assert_eq!(a.figure(), Some([1077, 0, 27, 0]), "the old Journal to its end first");
    assert_eq!(right(&mut a, &g, "Ada"), [1082, 0, 27, 0]);
}

/// The Combat overlay (and every other mode) is off: nobody looks at the Journal.
#[test]
fn the_overlay_is_switched_on_later_or_off_and_on_again() {
    let mut g = Game::new("overlay");
    g.session("Ada", 1000, 20);
    g.journal();
    g.head();
    g.cmdr("Ada");
    g.bounty(1);
    let mut a = App::new(&g.dir); // (the first look comes with the switch)
    assert_eq!(right(&mut a, &g, "Ada"), [1001, 0, 20, 0]);
    // off: this Journal goes on, the game is started twice more, once by somebody else
    g.bounty(2);
    g.bond(2);
    g.session("Ada", 4, 4);
    g.session("Bob", 90_000, 90_000);
    g.journal();
    g.head();
    g.cmdr("Ada");
    g.bounty(8);
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [1015, 0, 26, 0]);
}

/// The last player was somebody else. While the new Journal names nobody the last one's figure shows, then the right one's.
#[test]
fn another_commander_plays() {
    let mut g = Game::new("other");
    g.session("Bob", 5, 6);
    g.session("Ada", 1000, 20);
    g.journal();
    let mut a = App::new(&g.dir);
    assert_eq!(a.settle(), [1000, 0, 20, 0]);
    g.head();
    a.tick();
    g.cmdr("Bob");
    g.bounty(1);
    a.tick();
    assert_eq!(right(&mut a, &g, "Bob"), [6, 0, 6, 0]);
    // and with the app running all the time: Ada comes back
    g.journal();
    g.head();
    g.cmdr("Ada");
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [1000, 0, 20, 0]);
}

/// Bounties die with you, bonds do not. The death is in a Journal the app followed live, and the next Journal makes that one an older one.
#[test]
fn a_death_and_a_new_journal() {
    let mut g = Game::new("death");
    g.session("Ada", 1000, 20);
    g.journal();
    g.head();
    g.cmdr("Ada");
    let mut a = App::new(&g.dir);
    a.settle();
    g.w(json!({"event": "WingJoin", "Others": ["x"]}));
    g.bounty(300);
    g.ev("Died");
    g.bounty(4000);
    g.bond(100);
    g.ev("WingLeave");
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [4000, 300, 120, 8]);
    g.journal();
    g.head();
    g.cmdr("Ada");
    g.bounty(6);
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [4006, 300, 120, 8]);
    assert!(!a.h.claims.died_ts.is_empty());
}

/// The Claims reset line holds over all of it.
#[test]
fn the_reset_line_and_a_new_journal() {
    let mut g = Game::new("reset");
    g.session("Ada", 1000, 20);
    g.journal();
    g.head();
    g.cmdr("Ada");
    g.bounty(30);
    let mut a = App::new(&g.dir);
    a.settle();
    a.h.claims.reset_at(g.clock);
    assert_eq!(a.settle(), [0, 0, 0, 0]);
    g.bounty(4);
    g.bond(2);
    g.journal();
    g.head();
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [4, 0, 2, 0]);
}

/// The newest Journal is moved away while the app runs: the live feed reads the one before it from its start.
#[test]
fn the_newest_journal_goes_away() {
    let mut g = Game::new("gone");
    g.session("Ada", 1000, 20);
    g.session("Ada", 2000, 40);
    g.session("Ada", 1, 1);
    let mut a = App::new(&g.dir);
    assert_eq!(a.settle(), [3001, 0, 61, 0]);
    fs::remove_file(g.dir.join("Journal.2026-12-01T100003.01.log")).unwrap();
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [3000, 0, 60, 0]);
}

// ------------------------------------------------------------------------------------------------ a reading that fails

/// A Journal another program holds for a moment is waited for. One that stays held is left out, and gravitas.log says so.
#[test]
fn a_journal_that_is_held_by_another_program() {
    let mut g = Game::new("held");
    g.session("Ada", 1000, 20);
    g.session("Ada", 2000, 40);
    let lock = || hold(&g.at(1, 1));
    let held = lock();
    let mut a = App::new(&g.dir);
    a.tick();
    std::thread::sleep(Duration::from_millis(60));
    a.tick();
    assert_eq!(a.figure(), None);
    drop(held);
    assert_eq!(right(&mut a, &g, "Ada"), [3000, 0, 60, 0]);
    let held = lock();
    let mut a = App::new(&g.dir);
    assert_eq!(a.settle(), [2000, 0, 40, 0], "a figure all the same");
    assert!(SAID.lock().unwrap().iter().any(|l| l.starts_with("claims: 1 Journals could not be read and are left out until they can be (Journal.2026-12-01T100001.01.log")));
    // let go after all: it is read then, without a new Journal and without a restart
    drop(held);
    assert_eq!(right(&mut a, &g, "Ada"), [3000, 0, 60, 0]);
}

/// The Journal just left behind is held by another program: what the app saw of it stays on the tile until it is read from the disk, however long that takes.
#[test]
fn the_journal_just_left_is_held_for_long_or_for_ever() {
    for free in [true, false] {
        let mut g = Game::new(if free { "left_long" } else { "left_ever" });
        g.session("Ada", 1000, 20);
        let left = g.plays("Ada");
        g.bounty(7_000_000);
        g.bond(3_000_000);
        let mut a = App::new(&g.dir);
        assert_eq!(right(&mut a, &g, "Ada"), [7_001_000, 0, 3_000_020, 0]);
        g.f = None;
        let held = hold(&left);
        g.plays("Ada");
        // (the patience is 150 ms here, 3 s in the app)
        assert_eq!(a.run(3000), [Some([7_001_000, 0, 3_000_020, 0])], "nothing else is shown in all that time");
        g.bounty(500);
        a.tick();
        assert_eq!(a.figure(), Some([7_001_500, 0, 3_000_020, 0]));
        // another Journal while it is still held
        g.plays("Ada");
        g.bounty(4);
        assert_eq!(*a.run(2600).last().unwrap(), Some([7_001_504, 0, 3_000_020, 0]));
        if free {
            drop(held);
            assert_eq!(right(&mut a, &g, "Ada"), [7_001_504, 0, 3_000_020, 0]);
        } else {
            assert_eq!(a.settle(), [7_001_504, 0, 3_000_020, 0], "never let go");
        }
    }
}

/// ...and the last lines of it, which the live feed never saw, are there as soon as it can be read. A death in it counts all the time.
#[test]
fn the_journal_just_left_is_held_and_the_end_of_it_was_never_seen() {
    let mut g = Game::new("left_end");
    g.session("Ada", 1000, 20);
    let left = g.plays("Ada");
    g.bounty(5000);
    g.wing();
    g.ev("Died");
    g.bounty(300_000);
    let mut a = App::new(&g.dir);
    assert_eq!(right(&mut a, &g, "Ada"), [300_000, 22_500, 20, 0]);
    std::thread::sleep(Duration::from_millis(2050));
    g.bond(70_000);
    g.f = None;
    let held = hold(&left);
    g.plays("Ada");
    g.bounty(1000);
    assert_eq!(*a.run(700).last().unwrap(), Some([301_000, 22_500, 20, 0]));
    drop(held);
    assert_eq!(right(&mut a, &g, "Ada"), [301_000, 22_500, 70_020, 5250]);
    assert!(!a.h.claims.died_ts.is_empty());
}

/// Who plays is only written in a Journal that is held: for a moment (it is waited for), or for longer than that (then it is put right as soon as it can be read).
/// Claims and Bonds never end up with two CMDRs.
#[test]
fn the_journal_that_says_who_plays_is_held() {
    for ms in [60, 700] {
        let mut g = Game::new(&format!("owner{ms}"));
        g.session("Bob", 5_000_000, 5_000_000);
        g.session("Ada", 1000, 1000);
        let held = hold(&g.at(2, 1));
        g.journal();
        g.head();
        let mut a = App::new(&g.dir);
        a.run(ms);
        drop(held);
        assert_eq!(right(&mut a, &g, "Ada"), [1000, 0, 1000, 0], "held for {ms} ms");
    }
}

/// Only the held Journal names anybody. When somebody else logs in, nothing of it is hers.
#[test]
fn the_only_journal_with_a_name_is_held() {
    for ms in [0, 60, 700] {
        let mut g = Game::new(&format!("only{ms}"));
        g.session("Bob", 5_000_000, 5_000_000);
        let held = hold(&g.at(1, 1));
        g.journal();
        g.head();
        let mut a = App::new(&g.dir);
        a.run(ms);
        if ms > 60 { assert_eq!(a.figure(), Some([0, 0, 0, 0])); }
        g.cmdr("Ada");
        g.bounty(2000);
        a.run(20);
        drop(held);
        assert_eq!(right(&mut a, &g, "Ada"), [2000, 0, 0, 0], "held for {ms} ms");
    }
}

/// The folder is away for a moment while the older Journals are read: that is a failed reading, not a folder full of deleted Journals.
#[test]
fn the_folder_goes_away_during_a_reading() {
    let mut g = Game::new("away");
    for i in 0..4 {
        g.session("Ada", 1000 + i, 10);
    }
    let away = g.dir.with_extension("away");
    let (from, to) = (g.dir.clone(), away.clone());
    let mut disk = Disk::new("case-away", false);
    fs::rename(&from, &to).unwrap();
    assert!(disk.read(&g.at(1, 1), |p| File::open(p)).is_err());
    fs::rename(&to, &from).unwrap();
    assert!(matches!(disk.read(&g.at(1, 1), |p| File::open(p)), Ok(Seen::Read(_))));
    assert!(matches!(disk.read(&g.at(77, 1), |p| File::open(p)), Ok(Seen::Gone)), "one Journal that is deleted is no failure");
    drop(disk);
    // and the whole way: away as the reading starts, back a little later
    let mut a = App::new(&g.dir);
    a.tail.poll();
    fs::rename(&from, &to).unwrap();
    a.look();
    std::thread::sleep(Duration::from_millis(40));
    fs::rename(&to, &from).unwrap();
    assert_eq!(right(&mut a, &g, "Ada"), [4006, 0, 40, 0]);
    let _ = fs::remove_dir_all(&away);
}

// ------------------------------------------------------------------------------------------------ the wing

/// The game crashed in a wing, no WingLeave was written. The next start is played alone, and that stays so when a third one makes it an older Journal.
#[test]
fn a_wing_ends_with_the_game_also_when_nobody_left_it() {
    let mut g = Game::new("wing_crash");
    g.plays("Ada");
    g.wing();
    g.bounty(100_000);
    g.plays("Ada");
    g.bounty(1_000_000);
    g.bond(1_000_000);
    let mut a = App::new(&g.dir);
    assert_eq!(right(&mut a, &g, "Ada"), [1_100_000, 7500, 1_000_000, 0]);
    g.plays("Ada");
    a.later();
    assert_eq!(right(&mut a, &g, "Ada"), [1_100_000, 7500, 1_000_000, 0], "a third Journal");
    g.wing();
    g.bounty(10_000);
    a.tick();
    assert_eq!(right(&mut a, &g, "Ada"), [1_110_000, 8250, 1_000_000, 0]);
}

/// A long evening goes on in the Journal's .02: in the wing, and with the same death behind it.
#[test]
fn a_journal_that_goes_on_in_its_02_goes_on_in_the_wing() {
    for dead in [false, true] {
        let mut g = Game::new(&format!("part{dead}"));
        g.session("Ada", 1000, 0);
        g.plays("Ada");
        g.wing();
        g.bounty(1_000_000);
        let mut a = App::new(&g.dir);
        assert_eq!(right(&mut a, &g, "Ada"), [1_001_000, 75_000, 0, 0]);
        g.part(2);
        if dead { g.ev("Died"); }
        g.bounty(1_000_000);
        a.later();
        let want = if dead { [1_000_000, 75_000, 0, 0] } else { [2_001_000, 150_000, 0, 0] };
        assert_eq!(right(&mut a, &g, "Ada"), want, ".02, died there: {dead}");
        assert_eq!(a.h.claims.view()[4], json!(true), "still in the wing");
        g.ev("WingLeave");
        g.bounty(2000);
        a.tick();
        g.plays("Ada");
        a.later();
        assert_eq!(right(&mut a, &g, "Ada"), [want[0] + 2000, want[1], 0, 0], "the next start");
        assert_eq!(a.h.claims.view()[4], json!(false));
    }
}

// ------------------------------------------------------------------------------------------------ the settings, and Journals that begin oddly

/// The settings of Claims are the reading's from the start, not only from the new Journal's first line on: that one can stay empty for ever.
#[test]
fn a_bounty_written_twice_and_an_empty_new_journal() {
    let mut g = Game::new("twice");
    g.plays("Ada");
    g.wing();
    g.ev("Died");
    g.bounty(1_000_000);
    g.ev("WingLeave");
    let c = g.clock;
    g.bounty(5_000_000);
    g.clock = c;
    g.bounty(5_000_000);
    g.journal();
    let mut a = App::new(&g.dir);
    assert_eq!(a.settle(), [6_000_000, 75_000, 0, 0], "an empty new Journal");
    g.head();
    a.tick();
    assert_eq!(a.settle(), [6_000_000, 75_000, 0, 0]);
    // the other way round: the setting is off
    let mut a = App::new(&g.dir);
    (a.h.set.claims_dedupe, a.h.set.claims_fix) = (false, false);
    assert_eq!(a.settle(), [11_000_000, 0, 0, 0]);
}

/// A new Journal without a first line that can be read (none at all, or three odd bytes before it) names Ada: it is her, in today's game.
#[test]
fn a_journal_without_a_readable_first_line() {
    for bom in [false, true] {
        let mut g = Game::new(&format!("bom{bom}"));
        g.session("Ada", 1000, 20);
        let mut a = App::new(&g.dir);
        a.settle();
        g.journal();
        if bom {
            g.f.as_mut().unwrap().write_all(b"\xEF\xBB\xBF").unwrap();
            g.head();
        }
        g.cmdr("Ada");
        g.bounty(500);
        a.later();
        assert_eq!(right(&mut a, &g, "Ada"), [1500, 0, 20, 0], "bom {bom}");
        g.plays("Ada");
        a.later();
        assert_eq!(right(&mut a, &g, "Ada"), [1500, 0, 20, 0]);
    }
}

/// An evening of new Journals: the tile never goes back to "reading Journal…" and never shows another figure than the one before or after a line.
#[test]
fn the_figure_never_jumps_in_an_evening_of_new_journals() {
    let mut g = Game::new("evening");
    g.session("Ada", 1000, 1000);
    let mut a = App::new(&g.dir);
    let mut now = a.settle();
    for i in 0..4 {
        g.plays("Ada");
        assert_eq!(a.run(2100), [Some(now)], "a new Journal");
        g.bounty(10_000 + i);
        g.bond(2000);
        now = [now[0] + 10_000 + i, 0, now[2] + 2000, 0];
        assert_eq!(*a.run(60).last().unwrap(), Some(now));
        if i % 2 == 0 { g.ev("Shutdown"); }
    }
    assert_eq!(right(&mut a, &g, "Ada"), now);
}

/// What the Claims tile of the Bounty counter says.
fn tile(a: &mut App) -> String {
    let base = a.h.claims.base().to_string();
    a.h.bonds.set_base(&base);
    let b = json!({"claim": a.h.claims.view(), "bond_owed": a.h.bonds.view()});
    crate::combat::bounty(&crate::i18n::I18n::new("en"), Some(&b), false)["tiles"][2][1].as_str().unwrap().to_string()
}

/// Claims is done in no time (he died), Bonds waits for an old Journal that is held: the tile waits too, it never shows the total without the bonds as if that were all.
#[test]
fn the_tile_waits_for_the_bonds() {
    let mut g = Game::new("tile");
    g.session("Ada", 5, 1_000_000);
    let held = hold(&g.at(1, 1));
    g.session("Ada", 5, 9_000_000);
    g.plays("Ada");
    g.ev("Died");
    g.bounty(5000);
    g.plays("Ada");
    let mut a = App::new(&g.dir);
    let mut said: Vec<String> = Vec::new();
    let mut look = |a: &mut App, ms: u64| {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ms) {
            a.tick();
            let s = tile(a);
            if said.last() != Some(&s) { said.push(s); }
            std::thread::sleep(Duration::from_millis(3));
        }
    };
    look(&mut a, 700);
    // a new Journal while one is still held: the number stays
    g.plays("Ada");
    look(&mut a, 2300);
    drop(held);
    look(&mut a, 1500);
    assert_eq!(said, ["reading Journal…", "9,005,000 cr", "10,005,000 cr"]);
    // Show Claims says the same as the tile
    let mut a = App::new(&g.dir);
    a.h.show_claims(0.0, false);
    a.tick();
    a.h.show_claims(0.0, false);
    a.settle();
    a.h.show_claims(0.0, false);
    assert!(a.h.claims_chip.as_ref().unwrap().0.contains("10,005,000"));
}

/// Readings that fail five times: the tile does not wait for the bonds any longer and shows the Claims total without them, as 0.9.88 does. Claims itself makes no number up:
/// it has none, and it goes on trying.
#[test]
fn after_five_failed_readings_nobody_waits_for_the_bonds() {
    let (d, j) = (Path::new("C:/none"), Path::new("C:/none/Journal.2026-12-01T100001.01.log"));
    let (mut b, mut c) = (Bonds::default(), Claims::new());
    b.start(Some(d), Some(j));
    c.start(Some(d), Some(j));
    b.feed(&json!({"event": "FactionKillBond", "Reward": 70, "AwardingFaction": "Red Ring"}));
    assert_eq!(b.view()["ready"], json!(false));
    b.wait_for_old();
    c.wait_for_old();
    let v = b.view();
    assert_eq!((&v["ready"], &v["total"]), (&json!(true), &json!(70)));
    assert_eq!(c.view(), Value::Null);
    // (somebody who died since the app started: nothing older matters, and there is a figure)
    c.feed(&json!({"timestamp": "2026-12-01T10:00:00Z", "event": "Died"}));
    assert_eq!(c.view()[0], json!(0));
    // no folder, no Journal: 0 at once
    let (mut b, mut c) = (Bonds::default(), Claims::new());
    b.start(None, None);
    c.start(Some(d), None);
    assert_eq!((&b.view()["ready"], c.view()[0].as_i64()), (&json!(true), Some(0)));
}

fn wait(p: &mut Past) {
    for _ in 0..2000 {
        p.step();
        if p.settled() {
            return;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    panic!("still reading");
}

#[test]
fn a_reading_that_ends_without_an_answer_is_started_again() {
    static N: AtomicU32 = AtomicU32::new(0);
    fn two_panics(_: &Ask) -> Result<Got, String> {
        match N.fetch_add(1, Ordering::SeqCst) {
            0 | 1 => panic!("a made-up panic of the reading"),
            2 => Err("a made-up error".into()),
            _ => Ok(Got { pages: vec![Page::read(Path::new("Journal.2026-12-01T100000.01.log"), (None, None), vec![json!({"event": "x"})])], ..Default::default() }),
        }
    }
    let mut p = Past::default();
    let (d, j) = (Path::new("C:/none"), Path::new("C:/none/Journal.2026-12-01T100001.01.log"));
    p.start(Some(d), Some(j), "case-panics", two_panics);
    wait(&mut p);
    assert_eq!(N.load(Ordering::SeqCst), 4);
    assert_eq!((p.ready(), p.parts().map(|(_, v)| v.len()).sum::<usize>()), (true, 1));
    let said = SAID.lock().unwrap().iter().filter(|l| l.starts_with("case-panics")).cloned().collect::<Vec<_>>();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].contains("its thread stopped") && said[2].contains("a made-up error"), "{said:?}");
}

/// Five tries, then only now and then. Nobody waits for it any more (Past::reading), and it comes right by itself when the cause goes away, or with the next new Journal.
#[test]
fn a_reading_that_always_fails_is_tried_five_times_and_then_seldom() {
    static N: AtomicU32 = AtomicU32::new(0);
    static BAD: AtomicU32 = AtomicU32::new(1);
    fn bad(_: &Ask) -> Result<Got, String> {
        N.fetch_add(1, Ordering::SeqCst);
        if BAD.load(Ordering::SeqCst) == 1 { Err("no".into()) } else { Ok(Got::default()) }
    }
    let d = Path::new("C:/none");
    let j = |i: u32| d.join(format!("Journal.2026-12-01T10000{i}.01.log"));
    for new_journal in [false, true] {
        N.store(0, Ordering::SeqCst);
        BAD.store(1, Ordering::SeqCst);
        let mut p = Past::default();
        p.start(Some(d), Some(&j(1)), "case-always", bad);
        assert!(p.reading());
        wait(&mut p);
        for _ in 0..20 {
            assert!(!p.start(Some(d), Some(&j(1)), "case-always", bad));
            p.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!((N.load(Ordering::SeqCst), p.ready(), p.reading()), (TRIES, false, false));
        assert!(SAID.lock().unwrap().iter().any(|l| l.starts_with("case-always") && l.contains("try 5")));
        if new_journal {
            // (still failing: five quick tries again, and nobody is sent back to waiting)
            p.start(Some(d), Some(&j(2)), "case-always", bad);
            assert!(!p.reading());
            wait(&mut p);
            assert_eq!(N.load(Ordering::SeqCst), 2 * TRIES);
            BAD.store(0, Ordering::SeqCst);
            p.start(Some(d), Some(&j(3)), "case-always", bad);
        } else {
            BAD.store(0, Ordering::SeqCst);
        }
        let t = Instant::now();
        while !p.ready() {
            p.step();
            assert!(t.elapsed() < Duration::from_secs(20), "never tried again");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// A folder that cannot be listed is a failed reading, never "nothing owed".
#[test]
fn a_folder_that_cannot_be_listed_is_not_an_empty_one() {
    let ask = Ask { kind: "x", folder: PathBuf::from("C:/no/such/folder"), from: None, upto: PathBuf::from("Journal.2026-12-01T100001.01.log"), again: vec![], quiet: false, mine: None };
    assert!(ask.files().is_err());
}

/// What a reading covers does not depend on when its thread gets to list the folder: the newest Journal of the first look and every newer one stay out.
#[test]
fn a_reading_never_takes_the_newest_journal_or_a_newer_one() {
    let mut g = Game::new("range");
    for i in 0..5 {
        g.session("Ada", i, i);
    }
    let at = |i: i64| g.at(i, 1);
    let ask_again = |from: Option<i64>, upto: i64, again: Vec<PathBuf>| Ask { kind: "x", folder: g.dir.clone(), from: from.map(at), upto: at(upto), again, quiet: false, mine: None }.files().unwrap();
    let ask = |from: Option<i64>, upto: i64| ask_again(from, upto, vec![]);
    assert_eq!(ask(None, 3), [at(1), at(2)]);
    assert_eq!(ask(Some(3), 5), [at(3), at(4)]);
    assert!(ask(None, 1).is_empty());
    assert_eq!(ask_again(Some(4), 5, vec![at(2)]), [at(2), at(4)], "and the one that was held");
}

// ------------------------------------------------------------------------------------------------ any order of things

/// Random play: lines, cash-ins, deaths, wings that end with the game or go on in a .02, new Journals, other commanders, Journals another program holds for a moment or for
/// longer than the patience, a live feed that looks when it wants, misses the end of a Journal or whole Journals, and is asked for the figure at any time. Whenever it has
/// read everything the figure is the plain replay's. (OLDER_RUNS makes it longer, OLDER_FROM starts at another seed.)
#[test]
fn any_order_of_things_gives_the_plain_replay() {
    let of = |k: &str, d: u64| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (runs, from) = (of("OLDER_RUNS", 150), of("OLDER_FROM", 1));
    let (mut checks, mut with_wing, mut were_held, mut parts) = (0u32, 0u32, 0u32, 0u32);
    for seed in from..from + runs {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut rnd = move |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
        let mut g = Game::new(&format!("any{seed}"));
        let (mut who, mut wing, mut named, mut part) = ("Ada", false, false, 1);
        // the live feed: the Journal it follows and how far
        let (mut at, mut pos): (Option<PathBuf>, usize) = (None, 0);
        let (mut c, mut b) = (Claims::new(), Bonds::default());
        c.set_dedupe(true);
        c.set_fix(true);
        let mut last: Option<PathBuf> = None;
        let mut holds: Vec<(Instant, File)> = Vec::new();
        let look = |c: &mut Claims, b: &mut Bonds, at: &Option<PathBuf>, pos: &mut usize| {
            c.start(Some(&g_dir(seed)), at.as_deref());
            b.start(Some(&g_dir(seed)), at.as_deref());
            if let Some(p) = at {
                let t = fs::read(p).unwrap();
                for l in t[*pos..].split_inclusive(|b| *b == b'\n') {
                    let e: Value = serde_json::from_slice(l).unwrap();
                    c.feed(&e);
                    b.feed(&e);
                }
                *pos = t.len();
            }
        };
        for step in 0..60 {
            holds.retain(|h| Instant::now() < h.0);
            match rnd(15) {
                0 | 1 => {
                    if wing && g.f.is_some() && rnd(2) == 0 { g.ev("WingLeave"); }
                    let left = last.replace(g.journal());
                    (wing, named, part) = (false, false, 1);
                    if rnd(4) == 0 { who = if who == "Ada" { "Bob" } else { "Ada" }; }
                    // (the live feed cannot be in the middle of it any more: a new Journal is there)
                    if let Some(p) = left.filter(|_| rnd(4) == 0) {
                        at = last.clone();
                        pos = 0;
                        holds.push((Instant::now() + Duration::from_millis([40, 400][rnd(2) as usize]), hold(&p)));
                        were_held += 1;
                    }
                }
                2 | 3 if g.f.is_some() && !named => {
                    g.head();
                    if rnd(3) > 0 { g.cmdr(who); named = true; }
                }
                4..=6 if named => { let cr = (rnd(900) as i64 + 1) * 1000; g.bounty(cr); }
                7 | 8 if named => { let cr = (rnd(900) as i64 + 1) * 1000; g.bond(cr); }
                9 if named => {
                    if rnd(2) == 0 { g.w(json!({"event": "RedeemVoucher", "Type": "CombatBond", "Faction": "Red Ring", "Amount": 1})); }
                    else { g.w(json!({"event": "RedeemVoucher", "Type": "bounty", "Factions": [{"Faction": "Blue Ring", "Amount": 1_000_000_000}]})); }
                }
                10 if named => { if rnd(3) == 0 { g.ev("Died"); } }
                11 if named => { wing = !wing; g.ev(if wing { "WingJoin" } else { "WingLeave" }); }
                12 if named && part < 4 && rnd(2) == 0 => {
                    part += 1;
                    parts += 1;
                    last = Some(g.part(part));
                    g.w(json!({"event": "Commander", "FID": "F1", "Name": who}));
                }
                _ => std::thread::sleep(Duration::from_millis(rnd(12))),
            }
            // one look of the app, at some of the steps only
            if rnd(3) == 0 {
                if last != at && rnd(3) > 0 { at = last.clone(); pos = 0; }
                look(&mut c, &mut b, &at, &mut pos);
                if rnd(2) == 0 { figure(&mut c, &mut b); }
            }
            if step % 20 == 19 || rnd(25) == 0 {
                // everything looked at and read
                holds.clear();
                at = last.clone().inspect(|l| { if at.as_ref() != Some(l) { pos = 0; } });
                look(&mut c, &mut b, &at, &mut pos);
                c.wait_for_old();
                b.wait_for_old();
                // who plays: the newest Journal that names somebody
                let mine = crate::journal::journal_files(&g.dir).iter().rev().find_map(|p| lines(p).0).unwrap_or_default();
                let want = replay(&g.dir, &mine, "");
                assert_eq!(figure(&mut c, &mut b), Some(want), "seed {seed} step {step}");
                checks += 1;
                with_wing += u32::from(want[1] > 0);
            }
        }
    }
    println!("{runs} random plays, {checks} figures compared, {with_wing} of them with a wing part, {parts} Journals went on in another part, {were_held} were held");
}
fn g_dir(seed: u64) -> PathBuf {
    std::env::temp_dir().join(format!("gravitas_older_any{seed}_{}", std::process::id()))
}
