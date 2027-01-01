//! Meeting, losing each other and stopping: the same role on both, a stranger in the pairing place, what was missed, the last sign, an end nobody waits for.
use super::engine::*;
use super::frame::Msg;
use super::link::Link;
use super::recv::PAST;
use super::tests_net::*;
use super::{Role, Why, PROTO};
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Instant;

fn of(pc: &Pc, r: Role) -> &Dev { if r == Role::Screen { &pc.screen } else { &pc.game } }

#[test]
fn both_chose_the_same_role() {
    for role in [Role::Screen, Role::Game] {
        let pc = devices(false);
        let (h, a) = listen(of(&pc, role), role, Mode::Pair);
        let c = call(of(&pc, role), role, a, Mode::Pair);
        until_st(&c, "the caller says it", |s| s.phase == Phase::Ended(Why::SameRole));
        until_st(&h, "and so does the one who waits, who goes on waiting", |s| s.last == Some(Why::SameRole) && s.phase == Phase::Waiting);
        // the right one comes: the word is gone with the digits
        let c = call(of(&pc, role.other()), role.other(), a, Mode::Pair);
        until_st(&h, "digits", |s| matches!(s.phase, Phase::Digits(_)) && s.last.is_none());
        drop(c);
    }
}

/// Somebody who says Hello (and then nothing) again and again, on `n` connections at once. How often does the true PC get to the digits?
fn with_strangers(role: Role, n: usize) -> usize {
    let pc = devices(false);
    let mut won = 0;
    for _ in 0..12 {
        let (h, a) = listen(of(&pc, role), role, Mode::Pair);
        let stop = Arc::new(AtomicBool::new(false));
        let all: Vec<_> = (0..n).map(|_| {
            let (stop, bad) = (stop.clone(), Bad::new());
            std::thread::spawn(move || while !stop.load(SeqCst) {
                let Ok(s) = TcpStream::connect(a) else { break };
                let Ok(mut l) = Link::new(s, bad.tls.call(&a).unwrap()) else { continue };
                if ready(&mut l).and_then(|_| l.send(&hello(role.other(), true, PROTO))).is_ok() { while !stop.load(SeqCst) && hear(&mut l).is_ok() {} }
            })
        }).collect();
        std::thread::sleep(ms(200));
        let c = call(of(&pc, role.other()), role.other(), a, Mode::Pair);
        let t = Instant::now();
        while t.elapsed() < ms(3000) {
            match c.status().phase { Phase::Digits(_) => { won += 1; break } Phase::Ended(_) => break, _ => std::thread::sleep(ms(5)) }
        }
        stop.store(true, SeqCst);
        drop((h, c));
        for x in all { let _ = x.join(); }
    }
    won
}
#[test]
fn a_stranger_who_only_says_hello_keeps_nobody_out() {
    for role in [Role::Screen, Role::Game] {
        for n in [1, 4] {
            let won = with_strangers(role, n);
            println!("{role:?} waits, {n} strangers: the true device got in {won} of 12");
            assert_eq!(won, 12);
        }
    }
}

#[test]
fn what_was_missed_is_the_past() {
    let pc = devices(true);
    let j = pc.game.dir.join(A);
    let size = || fs::metadata(&j).unwrap().len();
    fs::write(&j, lines(50, 0)).unwrap();
    let mark = Arc::new(AtomicU64::new(0));
    let mut c = cfg(&pc.screen, Role::Screen, Side::Listen(at(HERE)), Mode::Run);
    c.fresh = mark.clone();
    let hs = start(c).unwrap();
    let a = hs.at.unwrap();
    let hg = call(&pc.game, Role::Game, a, Mode::Run);
    until("whole", 4000, || mark.load(SeqCst) == size());
    let first = size();
    add(&j, &lines(5, 1));
    until("a new line", 3000, || same(&pc.game.dir, &pc.screen.dir, A));
    assert_eq!(mark.load(SeqCst), first, "what comes while connected is news");
    drop(hg);
    until_st(&hs, "the cut", |s| s.phase == Phase::Waiting);
    // many lines while nobody listens. At every moment: what lies in the copy beyond the mark was not missed
    add(&j, &lines(30_000, 2));
    let there = size();
    let _hg = call(&pc.game, Role::Game, a, Mode::Run);
    until_st(&hs, "again", |s| s.phase == Phase::Connected);
    let mut held = false;
    until("whole again", 9000, || {
        // (the length first: the mark is there before the bytes are)
        let n = fs::metadata(pc.screen.dir.join(A)).unwrap().len();
        let m = mark.load(SeqCst);
        held |= m == PAST;
        assert!(n <= first.max(m) || m == first && n <= there, "{n} {m}");
        m == there
    });
    assert!(held);
}

#[test]
fn the_last_sign_is_when_it_came_not_when_it_was_missed() {
    // a game PC that falls asleep: the line stays open and nothing comes any more
    let pc = devices(true);
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let k = Bad { tls: super::tls::Tls::new(&super::keys::Keys::load(&pc.game.keys).unwrap().unwrap().me, super::tls::Allow::Anybody).unwrap() };
    let mut l = k.call(a);
    ready(&mut l).unwrap();
    l.send(&hello(Role::Game, false, PROTO)).unwrap();
    until_st(&hs, "connected", |s| s.phase == Phase::Connected);
    l.send(&Msg::Running(true)).unwrap();
    let st = until_st(&hs, "the sign", |s| s.running == Some(true));
    let sent = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    assert!((sent - st.heard).abs() <= 1);
    let st = until_st(&hs, "given up", |s| s.last == Some(Why::Silent));
    assert!((sent - st.heard).abs() <= 1, "{} {}", sent, st.heard);
}

#[test]
fn nobody_waits_for_a_call_that_is_not_answered() {
    let pc = devices(true);
    let free = { TcpListener::bind(HERE).unwrap().local_addr().unwrap() };
    for wait in [0, 20, 100, 400] {
        let mut c = cfg(&pc.screen, Role::Screen, Side::Call(free), Mode::Run);
        c.times.connect = ms(2000);
        let mut h = start(c).unwrap();
        std::thread::sleep(ms(wait));
        let t = Instant::now();
        h.stop();
        assert!(t.elapsed() < ms(150), "after {wait} ms: {:?}", t.elapsed());
    }
    std::thread::sleep(ms(2300));
    super::folder::Own::open(&pc.screen.dir, &[]).unwrap().forget();
    assert!(!pc.screen.dir.exists(), "the thread that ended by itself holds the folder no more");
}

/// By hand: `cargo test how_long_between -- --ignored --nocapture`. With the real waiting times and every core busy: the longest silence between two true signs.
#[test]
#[ignore]
fn how_long_between_two_signs() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    let real = |d: &Dev, r, s| { let mut c = cfg(d, r, s, Mode::Run); c.times = Times::default(); c };
    let hs = start(real(&pc.screen, Role::Screen, Side::Listen(at(HERE)))).unwrap();
    let hg = start(real(&pc.game, Role::Game, Side::Call(hs.at.unwrap()))).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let busy: Vec<_> = (0..std::thread::available_parallelism().unwrap().get() * 2).map(|_| { let s = stop.clone(); std::thread::spawn(move || { let mut x = 1u64; while !s.load(SeqCst) { x = std::hint::black_box(x.wrapping_mul(3)); } }) }).collect();
    let t = Instant::now();
    let (mut last, mut worst) = ([(0i64, Instant::now()); 2], [ms(0); 2]);
    while t.elapsed() < ms(180_000) {
        for (i, h) in [&hs, &hg].into_iter().enumerate() {
            let x = h.status().heard;
            if x != last[i].0 { if last[i].0 != 0 { worst[i] = worst[i].max(last[i].1.elapsed()); } last[i] = (x, Instant::now()); }
        }
        std::thread::sleep(ms(20));
    }
    stop.store(true, SeqCst);
    for b in busy { let _ = b.join(); }
    println!("longest silence heard by the screen {:?}, by the game {:?}, connections {} {}", worst[0], worst[1], hs.status().times, hg.status().times);
}

#[test]
fn the_screen_finds_the_game_by_itself_and_again_when_it_moved() {
    let port = free();
    let door = at(&format!("127.0.0.1:{port}"));
    let pc = devices(true);
    // the address of the last time is somebody else's now: it is asked for and found
    let old = at(&format!("127.0.0.1:{}", free()));
    for last in [None, Some(old)] {
        let hs = start(cfg(&pc.screen, Role::Screen, Side::Find(last, port), Mode::Run)).unwrap();
        std::thread::sleep(ms(300));
        assert_eq!(hs.status().phase, Phase::Calling);
        let _hg = start(cfg(&pc.game, Role::Game, Side::Listen(door), Mode::Run)).unwrap();
        let s = until_st(&hs, "found", |s| s.phase == Phase::Connected);
        assert_eq!(s.met, Some(door));
    }
    // a gaming PC that is paired with somebody else does not answer
    let other = devices(true);
    let _hg = start(cfg(&other.game, Role::Game, Side::Listen(door), Mode::Run)).unwrap();
    let hs = start(cfg(&pc.screen, Role::Screen, Side::Find(None, port), Mode::Run)).unwrap();
    std::thread::sleep(ms(1500));
    let s = hs.status();
    assert!(s.met.is_none() && s.times == 0 && s.phase == Phase::Calling, "{s:?}");
}
fn free() -> u16 { TcpListener::bind(HERE).unwrap().local_addr().unwrap().port() }
