//! The attacks: somebody in between, strangers, broken versions, rubbish at the door. Over 127.0.0.1 only, with the helpers of tests_net.rs.
use super::addr::Rules;
use super::engine::{start, Mode, Phase, Side};
use super::frame::Msg;
use super::keys::Keys;
use super::link::Link;
use super::pair::Pair;
use super::tests_net::*;
use super::tls::{Allow, Tls};
use super::{Role, Why, PROTO};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[test]
fn somebody_in_between_shows_other_digits() {
    // he ends TLS on both sides with his own key and does everything right, with his own seal and his own numbers
    for _ in 0..5 {
        let pc = devices(false);
        let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Pair);
        let door = TcpListener::bind(HERE).unwrap();
        let hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Pair);
        let bad = Bad::new();
        let (mut to_game, mut to_screen) = (bad.take(&door), bad.call(a));
        ready(&mut to_game).unwrap();
        ready(&mut to_screen).unwrap();
        to_game.send(&hello(Role::Screen, true, PROTO)).unwrap();
        to_screen.send(&hello(Role::Game, true, PROTO)).unwrap();
        assert!(matches!(hear(&mut to_game), Ok(Msg::Hello { role: Role::Game, .. })));
        assert!(matches!(hear(&mut to_screen), Ok(Msg::Hello { role: Role::Screen, .. })));
        let mut as_screen = Pair::new(Role::Screen, bad.tls.me, to_game.peer().unwrap(), to_game.channel().unwrap(), [1; 32]);
        let mut as_game = Pair::new(Role::Game, bad.tls.me, to_screen.peer().unwrap(), to_screen.channel().unwrap(), [2; 32]);
        to_game.send(&as_screen.first().unwrap()).unwrap();
        let m = hear(&mut to_screen).unwrap(); to_screen.send(&as_game.take(&m).unwrap().unwrap()).unwrap();
        let m = hear(&mut to_screen).unwrap(); assert_eq!(as_game.take(&m), Ok(None));
        let m = hear(&mut to_game).unwrap(); to_game.send(&as_screen.take(&m).unwrap().unwrap()).unwrap();
        let (ds, dg) = (digits(&hs), digits(&hg));
        // he did it right: each side agrees with HIM. Only the player sees that the two differ
        assert_eq!((as_game.digits().unwrap(), as_screen.digits().unwrap()), (&ds[..], &dg[..]));
        assert_ne!(ds, dg);
        hs.press(&ds, false);
        hg.press(&dg, false);
        until_st(&hg, "over", |s| s.phase == Phase::Ended(Why::Digits));
        assert!(!pc.game.keys.exists() && !pc.screen.keys.exists());
    }
}

#[test]
fn somebody_who_only_passes_messages_on_gets_nowhere() {
    // two TLS connections of his own, the messages passed from one into the other: the seal does not fit
    let pc = devices(false);
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Pair);
    let door = TcpListener::bind(HERE).unwrap();
    let hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Pair);
    let bad = Bad::new();
    let (mut x, mut y) = (bad.take(&door), bad.call(a));
    ready(&mut x).unwrap();
    ready(&mut y).unwrap();
    let t = Instant::now();
    while !matches!(hg.status().phase, Phase::Ended(_)) && t.elapsed() < ms(5000) {
        let _ = x.pump(); let _ = y.pump();
        while let Ok(Some(m)) = x.next() { let _ = y.send(&m); }
        while let Ok(Some(m)) = y.next() { let _ = x.send(&m); }
    }
    assert_eq!(hg.status().phase, Phase::Ended(Why::Junk));
    drop((x, y));
    until_st(&hs, "over there too", |s| s.phase == Phase::Waiting);
    assert!(!pc.game.keys.exists() && !pc.screen.keys.exists());
}

/// Passes bytes on, and keeps them.
fn wire(to: SocketAddr) -> (SocketAddr, Arc<Mutex<Vec<u8>>>) {
    let l = TcpListener::bind(HERE).unwrap();
    let (a, seen) = (l.local_addr().unwrap(), Arc::new(Mutex::new(Vec::new())));
    let s2 = seen.clone();
    std::thread::spawn(move || for c in l.incoming().take(1) {
        let c = c.unwrap();
        let d = TcpStream::connect(to).unwrap();
        for (mut from, mut into) in [(c.try_clone().unwrap(), d.try_clone().unwrap()), (d, c)] {
            let s = s2.clone();
            std::thread::spawn(move || { let mut b = [0; 9000]; while let Ok(n) = from.read(&mut b) { if n == 0 { break; } s.lock().unwrap().extend_from_slice(&b[..n]); if into.write_all(&b[..n]).is_err() { break; } } });
        }
    });
    (a, seen)
}

#[test]
fn a_wire_in_between_sees_nothing() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(200, 0)).unwrap();
    let (_hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let (via, seen) = wire(a);
    let _hg = call(&pc.game, Role::Game, via, Mode::Run);
    until("the copy", 4000, || same(&pc.game.dir, &pc.screen.dir, A));
    let seen = seen.lock().unwrap();
    assert!(seen.len() > fs::metadata(pc.game.dir.join(A)).unwrap().len() as usize);
    let key = |d: &Dev| { let k = Keys::load(&d.keys).unwrap().unwrap(); Tls::new(&k.me, Allow::Anybody).unwrap().me.to_vec() };
    for what in [b"timestamp".to_vec(), b"FSDJump".to_vec(), b"Journal".to_vec(), b"0.9.99".to_vec(), b"GVG2".to_vec(), key(&pc.game), key(&pc.screen)] { assert!(!seen.windows(what.len()).any(|w| w == what), "{what:?}"); }
}

#[test]
fn a_changed_byte_ends_it() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(200, 0)).unwrap();
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let l = TcpListener::bind(HERE).unwrap();
    let hg = call(&pc.game, Role::Game, l.local_addr().unwrap(), Mode::Run);
    let mut c = l.accept().unwrap().0;
    let mut d = TcpStream::connect(a).unwrap();
    let (mut c2, mut d2) = (c.try_clone().unwrap(), d.try_clone().unwrap());
    std::thread::spawn(move || { let _ = std::io::copy(&mut d2, &mut c2); });
    let (mut b, mut n) = ([0u8; 4096], 0);
    while let Ok(k) = c.read(&mut b) {
        if k == 0 { break; }
        if (n..n + k).contains(&30_000) { b[30_000 - n] ^= 1; }
        n += k;
        if d.write_all(&b[..k]).is_err() { break; }
    }
    assert!(n > 30_000);
    until_st(&hs, "the screen noticed", |s| s.last == Some(Why::Junk));
    assert!(!pc.screen.dir.join(A).exists(), "only a part, under its other name");
    drop(hg);
}

// ----- keys, versions, roles -----
#[test]
fn a_stranger_does_not_get_in_and_disturbs_nobody() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let bad = Bad::new();
    // (TLS 1.3: the caller is done first, then the listener looks at his key and hangs up)
    let mut b = bad.call(a);
    let r = ready(&mut b).and_then(|_| { let _ = b.send(&hello(Role::Game, false, PROTO)); hear(&mut b).map(|_| ()) });
    assert_eq!(r, Err(Why::Closed), "no Hello, no reason");
    let _hg = call(&pc.game, Role::Game, a, Mode::Run);
    until("the copy", 4000, || same(&pc.game.dir, &pc.screen.dir, A));
    // a second device while one is connected
    for _ in 0..10 { let mut b = bad.call(a); let _ = ready(&mut b); let _ = b.send(&hello(Role::Game, false, PROTO)); assert!(hear(&mut b).is_err()); }
    add(&pc.game.dir.join(A), b"more\r\n");
    until("still following", 2000, || same(&pc.game.dir, &pc.screen.dir, A));
    let s = hs.status();
    assert_eq!((s.phase, s.times), (Phase::Connected, 1));
    // and a listener that is not the paired one hears nothing from the game PC but the TLS greeting
    let door = TcpListener::bind(HERE).unwrap();
    let hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Run);
    let mut l = bad.take(&door);
    assert!(ready(&mut l).is_err());
    until_st(&hg, "wrong key", |s| s.last == Some(Why::WrongKey));
}

#[test]
fn our_own_key_is_a_mirror_not_a_device() {
    let pc = devices(true);
    let (_h, a) = listen(&pc.screen, Role::Screen, Mode::Pair);
    let me = Bad { tls: Tls::new(&Keys::load(&pc.screen.keys).unwrap().unwrap().me, Allow::Anybody).unwrap() };
    let mut l = me.call(a);
    assert_eq!(ready(&mut l), Err(Why::WrongKey), "the caller sees it");
    // and the listener, when the caller does not care: a gate that thinks it is somebody else
    let other = Bad { tls: Tls::with_name(&Keys::load(&pc.screen.keys).unwrap().unwrap().me, Allow::Anybody, [0; 32]).unwrap() };
    let mut l = other.call(a);
    assert_eq!(ready(&mut l).and_then(|_| hear(&mut l).map(|_| ())), Err(Why::Closed));
}

/// A connection from another address of this PC (127.0.0.2). Nothing listens there.
#[test]
fn an_address_that_does_not_count_gets_no_answer() {
    #[link(name = "ws2_32")]
    extern "system" {
        fn socket(af: i32, kind: i32, proto: i32) -> std::os::windows::io::RawSocket;
        fn bind(s: std::os::windows::io::RawSocket, a: *const u8, n: i32) -> i32;
        fn connect(s: std::os::windows::io::RawSocket, a: *const u8, n: i32) -> i32;
    }
    let pc = devices(true);
    let (_h, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let k = Bad { tls: Tls::new(&Keys::load(&pc.game.keys).unwrap().unwrap().me, Allow::Anybody).unwrap() };
    for (last, fine) in [(1u8, true), (2, false)] {
        let sa = |ip: [u8; 4], port: u16| { let mut b = [0u8; 16]; b[0] = 2; b[2..4].copy_from_slice(&port.to_be_bytes()); b[4..8].copy_from_slice(&ip); b };
        let s = unsafe {
            let s = socket(2, 1, 6);
            assert_eq!(bind(s, sa([127, 0, 0, last], 0).as_ptr(), 16), 0);
            assert_eq!(connect(s, sa([127, 0, 0, 1], a.port()).as_ptr(), 16), 0);
            <TcpStream as std::os::windows::io::FromRawSocket>::from_raw_socket(s)
        };
        let mut l = Link::new(s, k.tls.call(&a).unwrap()).unwrap();
        assert_eq!(ready(&mut l).is_ok(), fine, "127.0.0.{last}");
        if !fine { assert_eq!(l.bytes_in, 0); }
    }
}

#[test]
fn the_same_device_that_comes_back_takes_its_own_place() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    // the first connection hangs: the PC fell asleep, nothing was closed
    let k = Keys::load(&pc.game.keys).unwrap().unwrap();
    let old = Bad { tls: Tls::new(&k.me, Allow::Anybody).unwrap() };
    let mut dead = old.call(a);
    ready(&mut dead).unwrap();
    dead.send(&hello(Role::Game, false, PROTO)).unwrap();
    until_st(&hs, "the first", |s| s.times == 1);
    let _hg = call(&pc.game, Role::Game, a, Mode::Run);
    until("the copy, long before the old one is given up", 1500, || same(&pc.game.dir, &pc.screen.dir, A));
    assert_eq!(hs.status().times, 2);
    // silence alone ends it too
    drop(_hg);
    let mut dead = old.call(a);
    ready(&mut dead).unwrap();
    dead.send(&hello(Role::Game, false, PROTO)).unwrap();
    until_st(&hs, "the third", |s| s.times == 3 && s.phase == Phase::Connected);
    until_st(&hs, "given up", |s| s.last == Some(Why::Silent) && s.phase == Phase::Waiting);
}

#[test]
fn other_protocol_same_role_and_not_pairing() {
    let pc = devices(true);
    let key = |d: &Dev| Bad { tls: Tls::new(&Keys::load(&d.keys).unwrap().unwrap().me, Allow::Anybody).unwrap() };
    // what a paired PC with another number, another role, or in pairing hears from the listener
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let knock = |m: Msg| { let mut l = key(&pc.game).call(a); ready(&mut l).unwrap(); l.send(&m).unwrap(); assert!(matches!(hear(&mut l), Ok(Msg::Hello { .. }))); hear(&mut l) };
    assert_eq!(knock(hello(Role::Game, false, PROTO + 1)), Ok(Msg::OtherProtocol));
    assert_eq!(knock(hello(Role::Screen, false, PROTO)), Err(Why::Closed));
    assert_eq!(knock(hello(Role::Game, true, PROTO)), Err(Why::Closed));
    assert_eq!(knock(Msg::Data(vec![1])), Err(Why::Closed));
    assert_eq!(hs.status().times, 0);
    drop(hs);
    // and what the caller says about it
    let door = TcpListener::bind(HERE).unwrap();
    let hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Run);
    for (m, w) in [(hello(Role::Screen, false, 99), Why::Protocol), (Msg::OtherProtocol, Why::Protocol), (hello(Role::Game, false, PROTO), Why::SameRole), (hello(Role::Screen, true, PROTO), Why::NotPairing)] {
        let mut l = key(&pc.screen).take(&door);
        ready(&mut l).unwrap();
        l.send(&m).unwrap();
        until_st(&hg, "the reason", |s| s.last == Some(w));
    }
}

#[test]
fn refused_before_anything_is_opened() {
    let pc = devices(true);
    let go = |side, rules| { let mut c = cfg(&pc.screen, Role::Screen, side, Mode::Run); c.rules = rules; start(c).err() };
    for s in ["8.8.8.8:47823", "0.0.0.0:47823", "[::]:47823", "127.0.0.1:47823", "100.64.1.1:47823"] {
        assert_eq!(go(Side::Listen(at(s)), Rules::home()), Some(Why::Address));
        assert_eq!(go(Side::Call(at(s)), Rules::home()), Some(Why::Address));
    }
    assert!(!pc.screen.dir.exists());
    let mut c = cfg(&pc.screen, Role::Screen, Side::Listen(at(HERE)), Mode::Run);
    c.game_folders = vec![pc.screen.dir.parent().unwrap().into()];
    assert_eq!(start(c).err(), Some(Why::Folder));
    // the port is taken
    let l = TcpListener::bind(HERE).unwrap();
    assert_eq!(go(Side::Listen(l.local_addr().unwrap()), Rules::loopback_only()), Some(Why::Listen));
    // the paired device is a screen, and so are we
    assert_eq!(start(cfg(&pc.screen, Role::Game, Side::Listen(at(HERE)), Mode::Run)).err(), Some(Why::SameRole));
}

// ----- rubbish -----
#[test]
fn rubbish_at_the_door() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let mut held = Vec::new();
    // 60 that open and say nothing, a web browser, random bytes, a record that promises 16 KB, a hello that promises 16 MB
    for _ in 0..60 { held.push(TcpStream::connect(a).unwrap()); }
    for b in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[0x55; 70_000], &[0x16, 3, 1, 0x40, 0], &[0x16, 3, 1, 0x40, 0, 1, 0xff, 0xff, 0xff]] {
        let mut c = TcpStream::connect(a).unwrap();
        let _ = c.write_all(b);
        held.push(c);
    }
    // four that send one byte now and then, and never finish
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let drip: Vec<_> = (0..4).map(|_| { let s = stop.clone(); std::thread::spawn(move || while !s.load(std::sync::atomic::Ordering::SeqCst) {
        if let Ok(mut c) = TcpStream::connect(a) { for b in [0x16u8, 3, 1, 2, 0, 1, 0, 1, 0xfc].iter().cycle().take(40) { if c.write_all(&[*b]).is_err() || s.load(std::sync::atomic::Ordering::SeqCst) { break; } std::thread::sleep(ms(50)); } }
    }) }).collect();
    // all of it comes from the same address as the real PC here (127.0.0.1), the worst case for it
    let _hg = call(&pc.game, Role::Game, a, Mode::Run);
    until("the real one gets in", 6000, || same(&pc.game.dir, &pc.screen.dir, A));
    for i in 0..10 { add(&pc.game.dir.join(A), &lines(1, i)); std::thread::sleep(ms(50)); }
    until("and stays", 3000, || same(&pc.game.dir, &pc.screen.dir, A));
    assert_eq!(hs.status().phase, Phase::Connected);
    // the silent ones are gone after the time for a hello
    std::thread::sleep(ms(1700));
    for c in &mut held { c.set_read_timeout(Some(ms(200))).unwrap(); let mut b = [0; 64]; let r = c.read(&mut b); if let Ok(n) = r { if n > 0 { assert_eq!(b[0], 0x15, "a TLS alert at most"); } } else { assert_ne!(r.unwrap_err().kind(), std::io::ErrorKind::TimedOut); } }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    for d in drip { d.join().unwrap(); }
}

#[test]
fn a_huge_message_after_the_key_ends_it() {
    let pc = devices(true);
    let k = Bad { tls: Tls::new(&Keys::load(&pc.screen.keys).unwrap().unwrap().me, Allow::Anybody).unwrap() };
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    let door = TcpListener::bind(HERE).unwrap();
    let hg = call(&pc.game, Role::Game, door.local_addr().unwrap(), Mode::Run);
    let mut l = k.take(&door);
    ready(&mut l).unwrap();
    l.send(&hello(Role::Screen, false, PROTO)).unwrap();
    until_st(&hg, "in", |s| s.phase == Phase::Connected);
    // the paired screen itself may say only "I have": a status, or something long, ends it
    let _ = l.send(&Msg::Data(vec![0; 60_000]));
    until_st(&hg, "out", |s| s.last == Some(Why::Junk));
    let mut l = k.take(&door);
    ready(&mut l).unwrap();
    l.send(&hello(Role::Screen, false, PROTO)).unwrap();
    until_st(&hg, "in again", |s| s.phase == Phase::Connected);
    let _ = l.send(&Msg::Running(true));
    until_st(&hg, "out again", |s| s.last == Some(Why::Junk) && s.phase == Phase::Calling);
}

