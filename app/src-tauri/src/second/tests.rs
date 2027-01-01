//! Two of the app's own Second Screen objects against each other, only on 127.0.0.1, with folders of their own under the system temp folder.
use super::core::*;
use super::*;
use crate::g2g::ask::{Asker, News, Question};
use crate::g2g::addr::Rules;
use crate::g2g::engine::Times;
use crate::g2g::{folder, keys, Why};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};

static N: AtomicU32 = AtomicU32::new(0);
pub(super) fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gv-second-{}-{}-{tag}", std::process::id(), N.fetch_add(1, SeqCst)));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}
pub(super) fn free_port() -> u16 { TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() }

pub(super) struct Dev { pub c: Core, dir: PathBuf, pub games: PathBuf, pub run: Arc<AtomicBool>, saved: Arc<Mutex<Value>>, log: Arc<Mutex<Vec<String>>>, pub net: Net }
/// The questions, the news, what was heard, who answers, and the version this device says it is.
#[derive(Clone)]
pub(super) struct Net { pub asker: Arc<Asker>, pub news: Arc<News>, pub heard: Arc<Mutex<Vec<(u8, Vec<u8>)>>>, pub answer: Arc<Mutex<Arc<dyn Fn(Question) + Send + Sync>>>, pub version: &'static str }
impl Default for Net { fn default() -> Net { Net { asker: Default::default(), news: Default::default(), heard: Default::default(), answer: Arc::new(Mutex::new(Arc::new(serve::put))), version: "9.9.9" } } }
impl Drop for Dev { fn drop(&mut self) { self.c.set_on(false); self.c.cancel(); let _ = fs::remove_dir_all(&self.dir); } }

/// `games`: does this device have a Journal folder.
pub(super) fn dev(tag: &str, port: u16, games: bool) -> Dev { dev_with(tag, port, games, Net::default()) }
pub(super) fn dev_with(tag: &str, port: u16, games: bool, net: Net) -> Dev {
    let dir = tmp(tag);
    let g = dir.join("saved-games");
    if games { fs::create_dir_all(&g).unwrap(); }
    let (run, saved, log) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Value::Null)), Arc::new(Mutex::new(Vec::new())));
    Dev { c: core(&dir, &g, port, &run, &saved, &log, &Value::Null, &net), games: g, dir, run, saved, log, net }
}
fn core(dir: &PathBuf, g: &PathBuf, port: u16, run: &Arc<AtomicBool>, saved: &Arc<Mutex<Value>>, log: &Arc<Mutex<Vec<String>>>, set: &Value, net: &Net) -> Core {
    let (heard, answer) = (net.heard.clone(), net.answer.clone());
    let (g1, g2, r, s, l) = (g.clone(), g.clone(), run.clone(), saved.clone(), log.clone());
    let ms = Duration::from_millis;
    Core::new(Places {
        local: dir.clone(), real: Arc::new(move || Some(g1.clone()).filter(|d| d.is_dir())), place: Arc::new(move || Some(g2.clone())),
        running: Arc::new(move || r.load(SeqCst)), save: Box::new(move |v| *s.lock().unwrap() = v), log: Arc::new(move |t| l.lock().unwrap().push(t.to_string())),
        version: net.version, port, asker: net.asker.clone(), news: net.news.clone(), heard: Arc::new(move |k, b| heard.lock().unwrap().push((k, b))), answer: Arc::new(move |q| { let f = answer.lock().unwrap().clone(); f(q) }), fresh: Default::default(), rules: Rules::loopback_only(),
        times: Times { tick: ms(20), idle: ms(20), again: ms(50), again_max: ms(200), running: ms(50), alive: ms(200), silence: ms(2000), ..Times::default() },
    }, set)
}
impl Dev {
    /// The app is started again with what was saved.
    fn again(&mut self, port: u16) {
        self.c.cancel();
        let set = self.saved.lock().unwrap().clone();
        self.c = core(&self.dir, &self.games, port, &self.run, &self.saved, &self.log, &set, &self.net);
    }
    fn copy_dir(&self) -> PathBuf { self.dir.join(folder::NAME) }
    pub fn phase(&mut self) -> String { self.c.tick(); self.c.json(true)["phase"].as_str().unwrap().to_string() }
}
pub(super) fn until(what: &str, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() { assert!(t.elapsed() < Duration::from_secs(15), "waited too long: {what}"); std::thread::sleep(Duration::from_millis(20)); }
}
/// Both players press Yes. `turned`: the gaming PC waits.
pub(super) fn pair_up(game: &mut Dev, screen: &mut Dev, turned: bool) {
    let (first, second) = if turned { (&mut *game, &mut *screen) } else { (&mut *screen, &mut *game) };
    let role = |t: bool| if t { "game" } else { "screen" };
    first.c.pair(role(turned), turned, "", "");
    assert_eq!(first.c.json(true)["here"], "127.0.0.1");
    second.c.pair(role(!turned), turned, "127.0.0.1", "");
    let mut same = (String::new(), String::new());
    until("the digits", || { let (a, b) = (game.c.json(true), screen.c.json(true)); same = (a["digits"].as_str().unwrap().into(), b["digits"].as_str().unwrap().into()); !same.0.is_empty() && !same.1.is_empty() });
    assert_eq!(same.0, same.1);
    game.c.press(&same.0, true);
    screen.c.press(&same.0, true);
    until("connected", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
}
pub(super) const J1: &str = "Journal.2026-12-30T200000.01.log";
pub(super) fn write(dir: &PathBuf, name: &str, lines: &[Value]) {
    let mut f = fs::OpenOptions::new().create(true).append(true).open(dir.join(name)).unwrap();
    for l in lines { f.write_all(format!("{l}\r\n").as_bytes()).unwrap(); }
}
pub(super) fn start_lines() -> Vec<Value> {
    vec![json!({"timestamp":"2026-12-30T20:00:00Z","event":"Fileheader","part":1,"language":"English/UK","Odyssey":true,"gameversion":"4.1","build":"r1"}),
         json!({"timestamp":"2026-12-30T20:00:01Z","event":"Commander","FID":"F0","Name":"Test Pilot"}),
         json!({"timestamp":"2026-12-30T20:00:02Z","event":"Location","StarSystem":"Sol","SystemAddress":10477373803u64,"StarPos":[0.0,0.0,0.0],"Docked":false})]
}

#[test]
fn nothing_of_it_is_on_in_this_program() {
    assert!(map_folder(|| Some(PathBuf::from("own"))) == Some(PathBuf::from("own")) && !is_screen() && line() == (0, 0) && same() && past_to() == 0);
}

#[test]
fn the_likely_home_address_comes_first() {
    let a = |s: &str| SocketAddr::new(s.parse().unwrap(), 1);
    let v = likely_first(["fd00::5", "169.254.7.7", "172.28.96.1", "10.0.0.4", "192.168.56.1", "192.168.1.23"].map(a).to_vec());
    assert_eq!(v.iter().map(shown).collect::<Vec<_>>(), ["192.168.1.23", "10.0.0.4", "192.168.56.1", "172.28.96.1", "169.254.7.7", "fd00::5"]);
}

#[test]
fn off_means_nothing_is_started_and_no_file_is_made() {
    let mut d = dev("off", free_port(), true);
    for _ in 0..5 { d.c.tick(); }
    assert!(!d.c.busy() && !d.c.screen() && d.c.link() == 0 && d.c.copy().is_none());
    let v = d.c.json(true);
    assert!(v["phase"] == "off" && v["paired"] == false && v["on"] == false);
    d.c.set_on(true); // (nothing is paired: it stays off)
    assert!(!d.c.busy() && d.saved.lock().unwrap()["on"] != true);
    assert_eq!(fs::read_dir(&d.dir).unwrap().count(), 1, "only the test's own folder is there");
}

#[test]
fn a_whole_evening_with_a_reader_on_the_copy() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    write(&game.games, J1, &start_lines());
    fs::write(game.games.join("Status.json"), r#"{"timestamp":"2026-12-30T20:00:03Z","event":"Status","Flags":16777216,"Fuel":{"FuelMain":16.0}}"#).unwrap();
    game.run.store(true, SeqCst);
    pair_up(&mut game, &mut screen, false);
    let dir = screen.c.copy().expect("a paired screen has a copy");
    assert_eq!(dir, screen.copy_dir());
    assert!(game.c.copy().is_none() && game.c.link() == 0 && !game.c.screen(), "nothing of a screen on the gaming PC");
    until("the copy", || dir.join(J1).is_file() && dir.join("Status.json").is_file());
    until("the game's state", || { screen.c.tick(); screen.c.json(true)["running"] == true });
    assert_eq!(screen.c.link(), 1);

    // the app's own readers on the copy
    let mut tail = crate::journal::Tail::with_folder(dir.clone());
    tail.poll();
    assert_eq!((tail.state.commander.as_str(), tail.state.system.as_str()), ("Test Pilot", "Sol"));
    let mut here = crate::mining::here::Here::default();
    here.look(&dir);
    assert_eq!(here.json(0)["sys"]["n"].as_str().or(here.json(0)["sys"]["name"].as_str()).or(here.json(0)["sys"].as_str()).unwrap_or("?"), "Sol");
    write(&game.games, J1, &[json!({"timestamp":"2026-12-30T20:05:00Z","event":"FSDJump","StarSystem":"Lave","SystemAddress":1u64,"StarPos":[75.7,48.7,70.7],"JumpDist":9.0,"FuelUsed":1.0,"FuelLevel":15.0})]);
    until("the jump", || { tail.poll(); tail.state.system == "Lave" });
    assert_eq!(fs::read(game.games.join(J1)).unwrap(), fs::read(dir.join(J1)).unwrap());

    // the line is cut: said at once, the time stays, the game is not "running" any more
    game.c.set_on(false);
    until("the cut", || { screen.c.tick(); screen.c.link() == 2 });
    let seen = screen.c.seen();
    assert!((seen - newest_write(&dir)).abs() < 20 && screen.c.json(true)["running"].is_null());
    let v = screen.c.json(true);
    assert!(v["phase"] == "waiting" && v["why"].is_string() && v["seen"] == seen, "{v}");
    // and after a start of the app without a connection the time of the copy is what counts
    screen.again(port);
    assert!(screen.c.link() == 2 && screen.c.seen() == newest_write(&dir) && screen.c.copy() == Some(dir.clone()));
    // back again, without digits
    write(&game.games, J1, &[json!({"timestamp":"2026-12-30T20:09:00Z","event":"FSDJump","StarSystem":"Diso","SystemAddress":2u64,"StarPos":[72.1,48.7,70.7],"JumpDist":4.0,"FuelUsed":1.0,"FuelLevel":14.0})]);
    game.again(port); // (its switch was off and stays off over a start)
    assert!(!game.c.busy());
    game.c.set_on(true);
    until("the way back", || { game.c.tick(); screen.c.tick(); tail.poll(); screen.c.link() == 1 && tail.state.system == "Diso" });

    // Remove Device: the copy is gone, the other side is told and stops calling
    screen.c.unpair();
    assert!(screen.c.copy().is_none() && screen.c.forget() && !dir.exists());
    let v = screen.c.json(true);
    assert!(v["paired"] == false && v["on"] == false && screen.saved.lock().unwrap()["on"] == false);
    assert!(game.games.join(J1).is_file(), "the game's own file is where it was");
    until("the PC is told", || { game.c.tick(); game.c.json(true)["why"] == "removed" });
    // and that stays so, also after a start of the app, until it is removed here too
    for again in [false, true] {
        if again { game.again(port); }
        for _ in 0..3 { game.c.tick(); std::thread::sleep(Duration::from_millis(60)); }
        let v = game.c.json(true);
        assert!(v["phase"] == "ended" && v["why"] == "removed" && v["paired"] == true, "{v}");
    }
    game.c.set_on(false);
    game.c.set_on(true);
    assert_eq!(game.c.json(true)["why"], "removed");
    game.c.unpair();
    let v = game.c.json(true);
    assert!(v["paired"] == false && v["why"].is_null() && game.saved.lock().unwrap()["gone"] == false, "{v}");
    // no key, no address and no line of the game in the log
    let all = [&game, &screen].iter().map(|d| d.log.lock().unwrap().join("\n")).collect::<String>();
    assert!(!all.contains("127.0.0.1") && !all.contains("Test Pilot") && !all.contains("Sol"), "{all}");
}

#[test]
fn removed_on_the_gaming_pc_the_screen_says_so_and_shows_nothing_old() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    write(&game.games, J1, &start_lines());
    pair_up(&mut game, &mut screen, false);
    until("the copy", || screen.copy_dir().join(J1).is_file());
    game.c.unpair();
    until("the screen is told", || { screen.c.tick(); screen.c.json(true)["why"] == "removed" });
    assert!(screen.c.copy().is_none() && screen.c.link() == 2);
    screen.again(port);
    until("still, after a start", || { screen.c.tick(); screen.c.json(true)["why"] == "removed" });
    assert!(screen.c.copy().is_none());
    screen.c.unpair();
    assert!(screen.c.forget() && !screen.copy_dir().exists());
    // and both can be paired again
    pair_up(&mut game, &mut screen, false);
    until("connected", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
}

#[test]
fn turned_round_it_works_too_and_can_be_turned_later() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    write(&game.games, J1, &start_lines());
    pair_up(&mut game, &mut screen, true);
    assert_eq!(game.saved.lock().unwrap()["turned"], true);
    let dir = screen.copy_dir();
    until("the copy", || dir.join(J1).is_file());
    // the other way, no new digits
    game.c.set_way(false, "127.0.0.1", "");
    screen.c.set_way(false, "", "");
    until("connected", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
    assert_eq!(screen.saved.lock().unwrap()["turned"], false);
}

/// Feedback 16: nobody types an address and nobody thinks about who waits. It does not matter who presses first.
#[test]
fn two_presses_and_they_find_each_other() {
    for game_first in [true, false] {
        let port = free_port();
        let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
        write(&game.games, J1, &start_lines());
        if game_first { game.c.pair("game", true, "", ""); }
        screen.c.pair("screen", true, "", "");
        std::thread::sleep(Duration::from_millis(1200));
        screen.c.tick();
        if !game_first { assert_eq!(screen.phase(), "calling", "it goes on looking"); game.c.pair("game", true, "", ""); }
        let mut d = String::new();
        until("the digits", || { d = screen.c.json(true)["digits"].as_str().unwrap().into(); !d.is_empty() && game.c.json(true)["digits"] == d.as_str() });
        game.c.press(&d, true);
        screen.c.press(&d, true);
        until("connected", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
        let s = screen.saved.lock().unwrap().clone();
        assert!(s["turned"] == true && s["at"] == "127.0.0.1" && game.saved.lock().unwrap()["own"] == "", "{s}");
        // both are started again: they find each other without a press
        game.again(port);
        screen.again(port);
        until("connected again", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
    }
}

fn all_of(d: &PathBuf) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut v: Vec<_> = fs::read_dir(d).unwrap().flatten().map(|e| (e.path(), fs::read(e.path()).unwrap(), e.metadata().unwrap().modified().unwrap())).collect();
    v.sort();
    v
}

#[test]
fn a_device_with_its_own_journals_can_be_a_second_screen_and_they_stay_as_they_are() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, true));
    write(&game.games, J1, &start_lines());
    write(&screen.games, "Journal.2027-01-01T000000.01.log", &[json!({"timestamp":"2027-01-01T00:00:00Z","event":"Commander","Name":"Somebody Else"})]);
    fs::write(screen.games.join("Status.json"), "{}").unwrap();
    let before = all_of(&screen.games);
    pair_up(&mut game, &mut screen, false);
    let dir = screen.c.copy().unwrap();
    until("the copy", || dir.join(J1).is_file());
    assert_eq!(fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".log")).count(), 1, "only the gaming PC's");
    screen.c.unpair();
    assert!(screen.c.forget() && before == all_of(&screen.games));
}

#[test]
fn it_waits_only_at_the_address_the_player_chose() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    pair_up(&mut game, &mut screen, false);
    assert_eq!(screen.saved.lock().unwrap()["own"], "127.0.0.1", "the address he was shown is the one he chose");
    // the router gave this device another address, or it is in another network now
    screen.c.set_way(false, "", "192.168.77.77");
    let v = screen.c.json(true);
    assert!(v["no"] == "gone" && v["here"].is_null() && v["own"] == "192.168.77.77" && v["list"] == json!(["127.0.0.1"]), "{v}");
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok(), "nothing listens anywhere else");
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(2500) { screen.c.tick(); assert_eq!(screen.c.json(true)["no"], "gone"); std::thread::sleep(Duration::from_millis(50)); }
    // he presses the new one
    screen.c.set_way(false, "", "127.0.0.1");
    until("connected", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
}

#[test]
fn the_watch_never_waits_and_a_copy_that_cannot_be_written_is_no_copy() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    write(&game.games, J1, &start_lines());
    pair_up(&mut game, &mut screen, true); // (turned round: the screen calls)
    let dir = screen.copy_dir();
    until("the copy", || dir.join(J1).is_file());
    game.c.set_on(false);
    until("it is calling", || screen.phase() == "calling");
    let mut worst = Duration::ZERO;
    let mut look = |c: &mut Core| { let t = Instant::now(); c.tick(); worst = worst.max(t.elapsed()); };
    // the game is installed here while it dials: nothing changes for the second screen, and the watch never waits
    let t = Instant::now();
    fs::create_dir_all(&screen.games).unwrap();
    while t.elapsed() < Duration::from_secs(4) { look(&mut screen.c); std::thread::sleep(Duration::from_millis(5)); }
    assert!(screen.c.screen() && screen.c.copy() == Some(dir.clone()));
    assert!(worst < Duration::from_millis(150), "the Journal thread waited {worst:?}");
    // something that is not ours lies there under one of our names: no copy to read, and the reason
    game.c.set_on(true);
    until("connected", || { let (a, b) = (game.phase(), screen.phase()); a == "connected" && b == "connected" });
    fs::hard_link(dir.join(J1), screen.dir.join("elsewhere.log")).unwrap();
    until("the refusal", || { screen.c.tick(); screen.c.json(true)["why"] == "folder" });
    assert!(screen.c.copy().is_none() && screen.c.link() == 2 && screen.c.seen() == 0 && screen.c.screen());
}

#[test]
fn a_gaming_pc_without_journals_is_told() {
    let mut d = dev("none", free_port(), false);
    d.c.pair("game", false, "127.0.0.1", "");
    assert_eq!(d.c.json(true)["no"], "none");
}

#[test]
fn wrong_digits_and_a_wrong_address_save_nothing() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    game.c.pair("game", false, "8.8.8.8", "");
    assert_eq!(game.c.json(true)["why"], "address");
    game.c.pair("game", false, "not an address", "");
    assert_eq!(game.c.json(true)["why"], "address");
    game.c.pair("game", false, "127.0.0.1", "");
    until("nobody there", || { game.c.tick(); game.c.json(true)["why"] == "notfound" });
    screen.c.pair("screen", false, "", "");
    game.c.pair("game", false, "127.0.0.1", "");
    let mut d = String::new();
    until("the digits", || { d = game.c.json(true)["digits"].as_str().unwrap().into(); !d.is_empty() });
    game.c.press(&d, false);
    until("the end", || { game.c.tick(); game.c.json(true)["why"] == "digits" });
    assert!(game.c.json(true)["paired"] == false && *game.saved.lock().unwrap() == Value::Null && !game.dir.join(keys::FILE).exists());
    screen.c.cancel();
    assert!(!screen.c.busy() && screen.c.json(true)["phase"] == "off");
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok(), "nothing listens after Cancel");
}

#[test]
fn a_taken_port_is_tried_again() {
    let port = free_port();
    let (mut game, mut screen) = (dev("game", port, true), dev("screen", port, false));
    pair_up(&mut game, &mut screen, false);
    screen.c.set_on(false);
    let other = TcpListener::bind(("127.0.0.1", port)).expect("the port is free when it is off");
    screen.c.set_on(true);
    let v = screen.c.json(true);
    assert!(v["why"] == "listen" && v["phase"] == "ended", "{v}");
    drop(other);
    until("listening after all", || matches!(screen.phase().as_str(), "waiting" | "connected"));
}

#[test]
fn the_pairing_never_leaves_in_an_export_or_a_backup() {
    let all = json!({"lang": "en", KEY: {"on": true, "role": "game", "turned": true, "at": "192.168.1.20", "own": ""}});
    let text = crate::appprefs::export_text(&all);
    assert!(text.contains("lang") && !text.contains(KEY) && !text.contains("192.168.1.20"));
    let back = crate::appprefs::import_pairs(&json!({"gravitas_settings": 1, "lang": "de", KEY: {"on": true}}).to_string()).unwrap();
    assert_eq!(back.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["lang"]);
    // the key file: only g2g/keys.rs names it and only second/ uses that name, so nothing that copies files (store::mirror) can know it
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut todo = vec![src.clone()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { todo.push(p); continue; }
            let rel = p.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            if rel.starts_with("g2g/") || rel.starts_with("second/tests") { continue; }
            let t = fs::read_to_string(&p).unwrap_or_default();
            assert!(!t.contains("second-screen-keys"), "{rel} names the key file");
            if rel.starts_with("second/") { assert!(!t.contains("mirror(") && !t.contains("GRAVITAS-backup"), "{rel}"); }
        }
    }
}

#[test]
fn the_newest_journal_is_the_same_for_both() {
    let d = tmp("newest");
    for n in ["Journal.261124120000.01.log", "Journal.2026-11-25T123456.01.log", "Journal.2026-11-25T123456.02.log", "Journal.2026-11-25T123456.10.log", "Journal.270101000000.01.log",
              "Journal.2026-12-31T235959.01.log", "JournalAlpha.2027-05-05T000000.01.log", "Status.json"] {
        fs::write(d.join(n), "x").unwrap();
        assert_eq!(crate::g2g::send::newest(&d).map(|p| p.file_name().unwrap().to_owned()), crate::journal::newest(&d).map(|p| p.file_name().unwrap().to_owned()), "after {n}");
    }
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn every_reason_has_its_sentence_in_six_languages() {
    let all = [Why::Address, Why::Listen, Why::NotFound, Why::Closed, Why::WrongKey, Why::Junk, Why::Protocol, Why::SameRole, Why::NotPairing, Why::NotPaired, Why::Silent, Why::Digits, Why::Window,
        Why::Folder, Why::Disk, Why::Keys, Why::Broken];
    for l in ["en", "de", "fr", "es", "pt-br", "ru"] {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../src/lang/{l}.json"));
        let v: Value = serde_json::from_str(fs::read_to_string(p).unwrap().trim_start_matches('\u{feff}')).unwrap();
        for w in all { assert!(v[format!("ss.why.{}", name(w))].as_str().is_some_and(|s| s.len() > 10), "{l}: {}", name(w)); }
    }
}
