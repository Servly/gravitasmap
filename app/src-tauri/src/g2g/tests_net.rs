//! Tests of the whole thing: two engines (or one and a hand-made attacker) over 127.0.0.1. Nothing here listens on any other address.
use super::addr::Rules;
use super::engine::{start, Config, Handle, Mode, Phase, Side, Status, Times};
use super::folder::Own;
use super::frame::{Msg, BIG};
use super::keys::{Identity, Keys, Peer};
use super::link::Link;
use super::recv::Sink;
use super::send::Source;
use super::tests::Tmp;
use super::tls::{provider, Allow, Tls};
use super::{Role, Why, PROTO};
use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const A: &str = "Journal.2026-08-10T100000.01.log";
pub const B: &str = "Journal.2026-08-10T120000.01.log";
pub const HERE: &str = "127.0.0.1:0";

pub fn ms(n: u64) -> Duration { Duration::from_millis(n) }
pub fn quick() -> Times {
    Times { tick: ms(40), idle: ms(60), hello: ms(1500), numbers: ms(1000), connect: ms(500), alive: ms(400), silence: ms(2000), stuck: ms(1500), press: ms(3000), window: ms(20_000), tries: 3,
        again: ms(30), again_max: ms(120), keep_old: ms(300), running: ms(100) }
}

/// One device: a folder and a key file.
pub struct Dev { pub dir: PathBuf, pub keys: PathBuf }
pub struct Pc { _t: Tmp, pub game: Dev, pub screen: Dev }

pub fn devices(paired: bool) -> Pc {
    let t = Tmp::new();
    let game = Dev { dir: t.dir("game"), keys: t.0.join("game.json") };
    let screen = Dev { dir: t.0.join("s").join("second-screen"), keys: t.0.join("screen.json") };
    if paired {
        let p = provider();
        let (g, s) = (Identity::new(&p).unwrap(), Identity::new(&p).unwrap());
        let key = |i: &Identity| Tls::new(i, Allow::Anybody).unwrap().me;
        Keys { me: g.clone(), peer: Some(Peer { key: key(&s), role: Role::Screen }) }.save(&game.keys).unwrap();
        Keys { me: s, peer: Some(Peer { key: key(&g), role: Role::Game }) }.save(&screen.keys).unwrap();
    }
    Pc { _t: t, game, screen }
}

pub fn cfg(d: &Dev, role: Role, side: Side, mode: Mode) -> Config {
    Config { role, side, mode, more: vec![], keys: d.keys.clone(), folder: d.dir.clone(), game_folders: vec![], running: Box::new(|| true), version: "0.9.99".into(),
        rules: Rules::loopback_only(), times: quick(), fresh: Default::default(), asker: Default::default(), heard: Box::new(|_, _| {}), answer: Box::new(|q| drop(q)), news: Default::default(), log: Box::new(|_| {}) }
}
pub fn at(s: &str) -> SocketAddr { s.parse().unwrap() }
pub fn listen(d: &Dev, role: Role, mode: Mode) -> (Handle, SocketAddr) { let h = start(cfg(d, role, Side::Listen(at(HERE)), mode)).unwrap(); let a = h.at.unwrap(); (h, a) }
pub fn call(d: &Dev, role: Role, to: SocketAddr, mode: Mode) -> Handle { start(cfg(d, role, Side::Call(to), mode)).unwrap() }

pub fn until(what: &str, limit: u64, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() { assert!(t.elapsed() < ms(limit), "not in time: {what}"); std::thread::sleep(ms(5)); }
}
pub fn until_st(h: &Handle, what: &str, f: impl Fn(&Status) -> bool) -> Status {
    let t = Instant::now();
    loop {
        let s = h.status();
        if f(&s) { return s; }
        assert!(t.elapsed() < ms(8000), "not in time: {what}: {s:?}");
        std::thread::sleep(ms(5));
    }
}
pub fn add(p: &Path, b: &[u8]) { fs::OpenOptions::new().append(true).create(true).open(p).unwrap().write_all(b).unwrap(); }
pub fn lines(n: usize, seed: usize) -> Vec<u8> {
    (0..n).flat_map(|i| format!("{{ \"timestamp\":\"2026-08-10T10:00:00Z\", \"event\":\"FSDJump\", \"n\":{}, \"text\":\"{}\" }}\r\n", i + seed, "\u{00e4}bc ".repeat((i * 7 + seed) % 200)).into_bytes()).collect()
}
pub fn same(g: &Path, s: &Path, n: &str) -> bool { match (fs::read(g.join(n)), fs::read(s.join(n))) { (Ok(a), Ok(b)) => a == b, _ => false } }
pub fn names(d: &Path) -> Vec<String> { let mut v: Vec<String> = fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v }

#[test]
fn follows_the_game_both_ways_round() {
    for screen_listens in [true, false] {
        let pc = devices(true);
        let (g, s) = (pc.game.dir.clone(), pc.screen.dir.clone());
        fs::write(g.join(A), lines(300, 0)).unwrap();
        fs::write(g.join("Status.json"), "{\"Flags\":1}\r\n").unwrap();
        fs::write(g.join("NavRoute.json"), "{\"Route\":[]}").unwrap();
        fs::write(g.join("Market.json"), "{\"secret\":1}").unwrap();
        let (hs, hg);
        if screen_listens { let (h, a) = listen(&pc.screen, Role::Screen, Mode::Run); hs = h; hg = call(&pc.game, Role::Game, a, Mode::Run); }
        else { let (h, a) = listen(&pc.game, Role::Game, Mode::Run); hg = h; hs = call(&pc.screen, Role::Screen, a, Mode::Run); }
        until("the first copy", 5000, || same(&g, &s, A) && same(&g, &s, "Status.json") && same(&g, &s, "NavRoute.json"));
        // half a line, then its rest, then many
        add(&g.join(A), b"{ \"timestamp\":\"2026-08-10T10:00:01Z\", \"ev");
        until("half a line", 2000, || same(&g, &s, A));
        add(&g.join(A), b"ent\":\"Docked\" }\r\n");
        until("its rest", 2000, || same(&g, &s, A));
        for i in 0..20 { add(&g.join(A), &lines(3, i)); fs::write(g.join("Status.json"), format!("{{\"Flags\":{i}}}")).unwrap(); std::thread::sleep(ms(10)); }
        until("many lines", 3000, || same(&g, &s, A) && same(&g, &s, "Status.json"));
        // the game starts a new Journal: the last words of the old one are not lost
        add(&g.join(A), b"{\"event\":\"Shutdown\"}\r\n");
        fs::write(g.join(B), b"{\"event\":\"Fileheader\"}\r\n").unwrap();
        let end = Instant::now();
        until("the new Journal", 4000, || same(&g, &s, B));
        if end.elapsed() < ms(1200) { assert!(same(&g, &s, A), "the old one is there to its end while it is still kept"); }
        add(&g.join(B), &lines(5, 1));
        until("the new one grows and the old copy goes", 4000, || same(&g, &s, B) && !s.join(A).exists());
        assert!(g.join(A).exists());
        assert_eq!(names(&s), ["GRAVITAS second screen.txt", B, "NavRoute.json", "Status.json"]);
        let st = until_st(&hs, "status", |x| x.have == fs::metadata(g.join(B)).unwrap().len());
        assert_eq!((st.phase, st.running, st.file.as_deref(), st.other_version.as_deref(), st.times), (Phase::Connected, Some(true), Some(B), Some("0.9.99"), 1));
        let st = until_st(&hg, "the game hears how much there is", |x| x.have == fs::metadata(g.join(B)).unwrap().len());
        assert_eq!((st.phase, st.times), (Phase::Connected, 1));
    }
}

/// Source and Sink without a network between them: what is said, in order.
pub fn talk(src: &mut Source, sink: &mut Sink, running: bool) -> Vec<Msg> {
    let mut said = Vec::new();
    loop {
        let mut quiet = true;
        if let Some(Msg::Have { gen, n }) = sink.answer() { if let Some(m) = src.have(gen, n).unwrap() { said.push(m.clone()); sink.take(m, Instant::now()).unwrap(); } quiet = false; }
        if let Some(m) = src.next(Instant::now(), running) { said.push(m.clone()); sink.take(m, Instant::now()).unwrap(); quiet = false; }
        sink.tick(Instant::now()).unwrap();
        if quiet { return said; }
    }
}
pub fn starts(v: &[Msg]) -> Vec<u64> { v.iter().filter_map(|m| if let Msg::Start { from, .. } = m { Some(*from) } else { None }).collect() }
pub fn data(v: &[Msg]) -> usize { v.iter().map(|m| if let Msg::Data(d) = m { d.len() } else { 0 }).sum() }

#[test]
fn goes_on_at_byte_n() {
    let t = Tmp::new();
    let (g, s) = (t.dir("game"), t.0.join("second-screen"));
    let new = || (Source::new(&g, ms(0), ms(10_000)), Sink::new(Own::open(&s, &[]).unwrap(), ms(0), Default::default()));
    let all = lines(500, 3);
    fs::write(g.join(A), &all).unwrap();
    let (mut a, mut b) = new();
    let v = talk(&mut a, &mut b, true);
    assert_eq!((starts(&v), data(&v)), (vec![0], all.len()));
    assert!(same(&g, &s, A));
    // connection lost, 37 bytes more, connected again: only the 37 travel
    let more = [b'x'; 37];
    add(&g.join(A), &more);
    let (mut a, mut b) = new();
    let v = talk(&mut a, &mut b, true);
    assert_eq!((starts(&v), data(&v)), (vec![all.len() as u64], 37));
    assert!(same(&g, &s, A));
    // nothing new: nothing travels
    let (mut a, mut b) = new();
    assert_eq!(data(&talk(&mut a, &mut b, true)), 0);
    // the copy was cut short in the middle of a line
    let n = all.len() as u64 / 2 + 1;
    fs::OpenOptions::new().write(true).open(s.join(A)).unwrap().set_len(n).unwrap();
    let (mut a, mut b) = new();
    assert_eq!(starts(&talk(&mut a, &mut b, true)), [n]);
    assert!(same(&g, &s, A));
    // the end of the copy is rubbish (power cut): all of it again
    let l = fs::metadata(s.join(A)).unwrap().len();
    { let mut f = fs::OpenOptions::new().write(true).open(s.join(A)).unwrap(); std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(l - 20)).unwrap(); f.write_all(&[0; 20]).unwrap(); }
    let (mut a, mut b) = new();
    assert_eq!(starts(&talk(&mut a, &mut b, true)), [l, 0]);
    assert!(same(&g, &s, A));
    // the copy is longer than the original
    add(&s.join(A), b"zz");
    let (mut a, mut b) = new();
    assert_eq!(starts(&talk(&mut a, &mut b, true)), [0]);
    assert!(same(&g, &s, A));
    // the first copy was cut off: the part goes on, and is not taken for a Journal before it is whole
    fs::remove_file(s.join(A)).unwrap();
    fs::write(s.join(format!("{A}.part")), &all[..1001]).unwrap();
    let (mut a, mut b) = new();
    assert_eq!(starts(&talk(&mut a, &mut b, true)), [1001]);
    assert!(same(&g, &s, A));
    // the original shrinks while connected (never seen from the game): all of it again
    fs::write(g.join(A), b"short").unwrap();
    assert_eq!(starts(&talk(&mut a, &mut b, true)), [0]);
    assert!(same(&g, &s, A));
    // the PC is another one now, with another Journal: the old copy goes
    fs::remove_file(g.join(A)).unwrap();
    fs::write(g.join(B), lines(2, 2)).unwrap();
    let (mut a, mut b) = new();
    talk(&mut a, &mut b, true);
    assert_eq!(names(&s), ["GRAVITAS second screen.txt", B]);
}

#[test]
fn the_old_journal_is_read_to_its_end_first() {
    let t = Tmp::new();
    let g = t.dir("game");
    fs::write(g.join(A), "one\r\n").unwrap();
    let mut a = Source::new(&g, ms(0), ms(60_000));
    while a.next(Instant::now(), true).is_some() {}
    a.have(1, 0).unwrap();
    while a.next(Instant::now(), true).is_some() {}
    // (Windows stamps a folder with a clock of some 16 ms steps: a file made in the same step as the last look is found only by the look that comes every 15 s anyway)
    std::thread::sleep(ms(50));
    fs::write(g.join(B), "two\r\n").unwrap();
    std::thread::sleep(ms(1050));
    // the new one is seen, but not taken in the same look: a last line of the old one that comes this late is still sent
    assert_eq!(a.next(Instant::now(), true), None);
    add(&g.join(A), b"late\r\n");
    assert_eq!(a.next(Instant::now(), true), Some(Msg::Data(b"late\r\n".to_vec())));
    let mut v = Vec::new();
    for _ in 0..3 { v.extend(a.next(Instant::now(), true)); }
    assert_eq!(v, [Msg::Offer { gen: 2, size: 5, name: B.into() }]);
}

#[test]
fn half_written_status_is_not_sent() {
    let t = Tmp::new();
    let g = t.dir("game");
    let mut a = Source::new(&g, ms(0), ms(10_000));
    let mut look = |b: Option<&str>| {
        if let Some(b) = b { fs::write(g.join("Status.json"), b).unwrap(); std::thread::sleep(ms(3)); }
        let mut v = Vec::new();
        while let Some(m) = a.next(Instant::now(), true) { if let Msg::Status(d) = m { v.push(String::from_utf8(d).unwrap()); } }
        v
    };
    assert_eq!(look(Some("{\"Flags\":1}")), ["{\"Flags\":1}"]);
    assert!(look(Some("")).is_empty());
    assert!(look(Some("{\"Fla")).is_empty());
    assert_eq!(look(Some("{\"Flags\":2}\r\n")), ["{\"Flags\":2}\r\n"]);
    assert!(look(None).is_empty());
    assert!(look(Some(&format!("{{\"x\":\"{}\"}}", "a".repeat(1024 * 1024)))).is_empty(), "too big");
    assert_eq!(look(Some("{\"Flags\":3}")), ["{\"Flags\":3}"]);
}

#[test]
fn a_screen_believes_nothing_strange() {
    let t = Tmp::new();
    let own = Own::open(&t.0.join("second-screen"), &[]).unwrap();
    let now = Instant::now();
    let fresh = || Sink::new(own.clone(), ms(0), Default::default());
    let offer = |gen, size, name: &str| Msg::Offer { gen, size, name: name.into() };
    for m in [offer(1, 5, r"..\..\x.log"), offer(1, 5, "Status.json"), offer(0, 5, A), offer(1, 1 << 40, A), Msg::Data(vec![1]), Msg::UpToDate, Msg::Start { gen: 0, from: 0, sum: [0; 32] }, Msg::Same, Msg::Have { gen: 0, n: 0 }] {
        assert_eq!(fresh().take(m.clone(), now), Err(Why::Junk), "{m:?}");
    }
    let mut s = fresh();
    s.take(offer(1, 5, A), now).unwrap();
    assert_eq!(s.take(Msg::Start { gen: 1, from: 9, sum: [0; 32] }, now), Err(Why::Junk));
    // and the Game takes nothing strange from a screen
    let g = t.dir("game");
    fs::write(g.join(A), "0123456789").unwrap();
    let mut a = Source::new(&g, ms(0), ms(1000));
    while a.next(now, true).is_some() {}
    assert_eq!(a.have(2, 0), Err(Why::Junk));
    assert_eq!(a.have(0, 0), Ok(None));
    assert!(matches!(a.have(1, 1 << 60), Ok(Some(Msg::Start { from: 0, .. }))));
    assert_eq!(a.have(1, 11), Err(Why::Junk));
}

// ----- pairing -----
pub fn digits(h: &Handle) -> String { match until_st(h, "digits", |s| matches!(s.phase, Phase::Digits(_))).phase { Phase::Digits(d) => d, _ => unreachable!() } }

#[test]
fn pairs_and_then_runs() {
    for screen_listens in [true, false] {
        let pc = devices(false);
        fs::write(pc.game.dir.join(A), lines(20, 0)).unwrap();
        assert_eq!(start(cfg(&pc.game, Role::Game, Side::Call(at("127.0.0.1:9")), Mode::Run)).err(), Some(Why::NotPaired));
        let (l, c) = if screen_listens { ((&pc.screen, Role::Screen), (&pc.game, Role::Game)) } else { ((&pc.game, Role::Game), (&pc.screen, Role::Screen)) };
        let (hl, a) = listen(l.0, l.1, Mode::Pair);
        let hc = call(c.0, c.1, a, Mode::Pair);
        let (dl, dc) = (digits(&hl), digits(&hc));
        assert_eq!(dl, dc);
        assert!(!pc.game.keys.exists() && !pc.screen.keys.exists());
        // an answer for other digits is no answer
        hl.press("000000x", true);
        std::thread::sleep(ms(150));
        assert_eq!(hl.status().phase, Phase::Digits(dl.clone()));
        hl.press(&dl, true);
        until_st(&hl, "pressed", |s| s.phase == Phase::Pressed(dl.clone()));
        std::thread::sleep(ms(150));
        assert!(!pc.game.keys.exists() && !pc.screen.keys.exists(), "one press saves nothing");
        hc.press(&dc, true);
        until_st(&hl, "paired", |s| s.phase == Phase::Paired);
        until_st(&hc, "paired", |s| s.phase == Phase::Paired);
        drop((hl, hc));
        let (_hl, a) = listen(l.0, l.1, Mode::Run);
        let _hc = call(c.0, c.1, a, Mode::Run);
        until("the first copy", 4000, || same(&pc.game.dir, &pc.screen.dir, A));
    }
}

#[test]
fn digits_differ_nothing_is_saved_and_the_window_closes() {
    let pc = devices(false);
    let (hl, a) = listen(&pc.screen, Role::Screen, Mode::Pair);
    for i in 0..3 {
        let hc = call(&pc.game, Role::Game, a, Mode::Pair);
        let d = digits(&hl);
        digits(&hc);
        // "No" on one side only, once on each, once the other side just goes away
        match i { 0 => hl.press(&d, false), 1 => hc.press(&d, false), _ => drop(call(&pc.game, Role::Game, a, Mode::Pair)) }
        if i < 2 { until_st(&hc, "over", |s| matches!(s.phase, Phase::Ended(_))); }
        drop(hc);
        until_st(&hl, "that try is over", |s| !matches!(s.phase, Phase::Digits(_)));
    }
    assert_eq!(until_st(&hl, "the window", |s| matches!(s.phase, Phase::Ended(_))).phase, Phase::Ended(Why::Window));
    assert!(TcpStream::connect_timeout(&a, ms(300)).is_err(), "the door is shut");
    assert!(!pc.game.keys.exists() && !pc.screen.keys.exists());
    // nobody presses: over by itself, on both sides, and one press alone saves nothing
    let mut c = cfg(&pc.screen, Role::Screen, Side::Listen(at(HERE)), Mode::Pair);
    c.times.press = ms(500);
    c.times.window = ms(1500);
    let hl = start(c).unwrap();
    let hc = call(&pc.game, Role::Game, hl.at.unwrap(), Mode::Pair);
    let d = digits(&hc);
    hc.press(&d, true);
    until_st(&hc, "over", |s| matches!(s.phase, Phase::Ended(_)));
    until_st(&hl, "over", |s| s.phase == Phase::Ended(Why::Window));
    assert!(!pc.game.keys.exists() && !pc.screen.keys.exists());
}

// ----- the other side, made by hand from the same parts (tests_bad.rs attacks with it) -----
pub struct Bad { pub tls: Tls }
impl Bad {
    pub fn new() -> Bad { Bad { tls: Tls::new(&Identity::new(&provider()).unwrap(), Allow::Anybody).unwrap() } }
    pub fn call(&self, to: SocketAddr) -> Link { Link::new(TcpStream::connect(to).unwrap(), self.tls.call(&to).unwrap()).unwrap() }
    pub fn take(&self, l: &TcpListener) -> Link { Link::new(l.accept().unwrap().0, self.tls.answer().unwrap()).unwrap() }
}
pub fn hello(role: Role, pairing: bool, proto: u16) -> Msg { Msg::Hello { proto, role, pairing, version: "0.9.99".into() } }
/// Pumps until a message or the end comes.
pub fn hear(l: &mut Link) -> Result<Msg, Why> {
    let t = Instant::now();
    loop {
        l.pump()?;
        if l.ready() { if let Some(m) = l.next()? { return Ok(m); } }
        if t.elapsed() > ms(4000) { return Err(Why::Silent); }
        std::thread::sleep(ms(1));
    }
}
pub fn ready(l: &mut Link) -> Result<(), Why> { let t = Instant::now(); while !l.ready() { l.pump()?; if t.elapsed() > ms(4000) { return Err(Why::Silent); } std::thread::sleep(ms(1)); } Ok(()) }

// ----- slow, big, stop -----
#[test]
fn only_the_status_changes_for_a_long_time() {
    // supercruise, or walking about: no Journal line for minutes, Status.json all the time
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(5, 0)).unwrap();
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let hg = call(&pc.game, Role::Game, a, Mode::Run);
    until("the copy", 4000, || same(&pc.game.dir, &pc.screen.dir, A));
    let t = Instant::now();
    let mut i = 0;
    while t.elapsed() < quick().silence * 5 / 2 { i += 1; fs::write(pc.game.dir.join("Status.json"), format!("{{\"Flags\":{i}}}")).unwrap(); std::thread::sleep(ms(50)); }
    for h in [&hs, &hg] { let s = h.status(); assert_eq!((s.phase, s.times, s.last), (Phase::Connected, 1, None)); }
    until("the last one", 1000, || same(&pc.game.dir, &pc.screen.dir, "Status.json"));
}

#[test]
fn stop_while_it_is_calling() {
    let pc = devices(true);
    let free = { TcpListener::bind(HERE).unwrap().local_addr().unwrap() };
    let mut h = call(&pc.game, Role::Game, free, Mode::Run);
    std::thread::sleep(ms(50));
    let t = Instant::now();
    h.stop();
    println!("stop while calling: {:?}", t.elapsed());
    assert!(t.elapsed() < quick().connect + ms(200), "not longer than one call takes");
}

#[test]
fn a_screen_that_reads_nothing_holds_nobody() {
    let pc = devices(true);
    let j = pc.game.dir.join(A);
    fs::write(&j, vec![b'x'; 40_000_000]).unwrap();
    let k = Bad { tls: Tls::new(&Keys::load(&pc.screen.keys).unwrap().unwrap().me, Allow::Anybody).unwrap() };
    let door = TcpListener::bind(HERE).unwrap();
    let mut hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Run);
    let mut l = k.take(&door);
    ready(&mut l).unwrap();
    l.limit(BIG);
    l.send(&hello(Role::Screen, false, PROTO)).unwrap();
    loop { if let Msg::Offer { gen, .. } = hear(&mut l).unwrap() { l.send(&Msg::Have { gen, n: 0 }).unwrap(); break; } }
    std::thread::sleep(ms(700));
    let read = hg.status().all;
    assert!(read > 0 && read < 1_000_000, "read from the file without anybody taking it: {read}");
    // the game goes on writing, and even renaming: no handle of ours is in the way
    fs::OpenOptions::new().append(true).open(&j).unwrap().write_all(b"more").unwrap();
    fs::rename(&j, pc.game.dir.join(B)).unwrap();
    let t = Instant::now();
    hg.stop();
    assert!(t.elapsed() < ms(300), "{:?}", t.elapsed());
    // all that was on its way is what Windows held for us, not the file
    let mut n = 0;
    while let Ok(m) = hear(&mut l) { if let Msg::Data(d) = m { n += d.len(); } }
    assert!(n < 12_000_000, "{n}");
    println!("bytes on their way to a screen that does not read: {n}");
}

/// He goes on saying that he is there, and takes nothing.
#[test]
fn a_screen_that_only_talks_is_let_go() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), vec![b'x'; 40_000_000]).unwrap();
    let k = Bad { tls: Tls::new(&Keys::load(&pc.screen.keys).unwrap().unwrap().me, Allow::Anybody).unwrap() };
    let door = TcpListener::bind(HERE).unwrap();
    let hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Run);
    let mut l = k.take(&door);
    ready(&mut l).unwrap();
    l.limit(BIG);
    l.send(&hello(Role::Screen, false, PROTO)).unwrap();
    let gen = loop { if let Msg::Offer { gen, .. } = hear(&mut l).unwrap() { break gen; } };
    l.send(&Msg::Have { gen, n: 0 }).unwrap();
    let t = Instant::now();
    // (sent past `pump`, which would read)
    while hg.status().phase == Phase::Connected { assert!(t.elapsed() < ms(6000), "still held"); let _ = l.send(&Msg::Have { gen, n: 0 }); std::thread::sleep(ms(50)); }
    assert!(t.elapsed() > ms(1200), "too soon: {:?}", t.elapsed());
    assert_eq!(hg.status().last, Some(Why::Silent));
}

/// Remove Device on one of them: the other one hears it and stops waiting, whichever it is.
#[test]
fn the_removed_one_is_told() {
    for (first, turned) in [(Role::Game, false), (Role::Screen, false), (Role::Game, true), (Role::Screen, true)] {
        let pc = devices(true);
        fs::write(pc.game.dir.join(A), lines(5, 1)).unwrap();
        let (mut hg, mut hs);
        if turned { let (h, a) = listen(&pc.game, Role::Game, Mode::Run); hg = h; hs = call(&pc.screen, Role::Screen, a, Mode::Run); } else { let (h, a) = listen(&pc.screen, Role::Screen, Mode::Run); hs = h; hg = call(&pc.game, Role::Game, a, Mode::Run); }
        until("both connected", 4000, || hg.status().phase == Phase::Connected && hs.status().phase == Phase::Connected);
        let left = if first == Role::Game { hg.bye(); &hs } else { hs.bye(); &hg };
        until_st(left, "it knows", |s| s.phase == Phase::Ended(Why::Removed));
    }
}

#[test]
fn nine_megabytes_at_once_and_an_empty_folder() {
    let pc = devices(true);
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let hg = call(&pc.game, Role::Game, a, Mode::Run);
    until_st(&hs, "in, with nothing to send", |s| s.phase == Phase::Connected && s.running == Some(true));
    std::thread::sleep(ms(2500));
    assert_eq!((hg.status().phase, hg.status().times), (Phase::Connected, 1), "the signs of life keep it");
    let b = lines(20_000, 1);
    let b = &b[..9 * 1024 * 1024];
    fs::write(pc.game.dir.join(A), b).unwrap();
    let t = Instant::now();
    until("9 MB", 15_000, || pc.screen.dir.join(A).exists());
    println!("9 MB after {:?}", t.elapsed());
    assert!(fs::read(pc.screen.dir.join(A)).unwrap() == b);
    assert_eq!(hs.status().times, 1);
}

#[test]
fn nothing_is_open_after_stop() {
    let pc = devices(true);
    let (mut hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let mut hg = call(&pc.game, Role::Game, a, Mode::Run);
    until_st(&hs, "in", |s| s.phase == Phase::Connected);
    let t = Instant::now();
    hs.stop();
    assert!(t.elapsed() < ms(300));
    assert_eq!(hs.status().phase, Phase::Off);
    assert!(TcpStream::connect_timeout(&a, ms(300)).is_err());
    until_st(&hg, "the caller noticed", |s| s.phase == Phase::Calling && s.last.is_some());
    // the same port can be opened again at once
    let c = cfg(&pc.screen, Role::Screen, Side::Listen(a), Mode::Run);
    let h2 = start(c).unwrap();
    until_st(&hg, "and is back by itself", |s| s.phase == Phase::Connected);
    hg.stop();
    drop(h2);
    assert!(TcpStream::connect_timeout(&a, ms(300)).is_err());
    fs::remove_dir_all(&pc.screen.dir).unwrap();
}
