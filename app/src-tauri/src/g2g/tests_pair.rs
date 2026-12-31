//! One pairing window gives a few numbers and no more, whichever side listens and however many ask at once (found by the breaker: 4,855 in 25 s on a listening gaming PC).
use super::engine::*;
use super::frame::Msg;
use super::link::Link;
use super::pair::Pair;
use super::tests_net::*;
use super::{Role, Why, PROTO};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Arc;

/// One call of somebody who wants to know the digits and leaves when he does not like them. Some: he got what makes the digits.
fn one_try(to: SocketAddr, me: &Bad, as_role: Role, i: u32) -> Option<()> {
    let mut l = Link::new(TcpStream::connect(to).ok()?, me.tls.call(&to).ok()?).ok()?;
    ready(&mut l).ok()?;
    l.send(&hello(as_role, true, PROTO)).ok()?;
    if !matches!(hear(&mut l), Ok(Msg::Hello { .. })) { return None; }
    let mut mine = [7u8; 32];
    mine[..4].copy_from_slice(&i.to_be_bytes());
    let mut p = Pair::new(as_role, me.tls.me, l.peer()?, l.channel().ok()?, mine);
    if let Some(m) = p.first() { l.send(&m).ok()?; }
    // (as a gaming PC he hears the seal first, answers with his number and gets the open one)
    for _ in 0..2 {
        let m = hear(&mut l).ok()?;
        let back = p.take(&m).ok()?;
        if matches!(m, Msg::Number(_) | Msg::Open(_)) { return Some(()); }
        if let Some(b) = back { l.send(&b).ok()?; }
    }
    None
}

#[test]
fn a_window_gives_a_few_numbers_whoever_listens_and_however_many_ask() {
    for (role, threads) in [(Role::Game, 1), (Role::Game, 12), (Role::Screen, 1), (Role::Screen, 12)] {
        let pc = devices(false);
        let (h, a) = listen(if role == Role::Game { &pc.game } else { &pc.screen }, role, Mode::Pair);
        let (stop, n) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let all: Vec<_> = (0..threads).map(|t| {
            let (stop, n, me) = (stop.clone(), n.clone(), Bad::new());
            std::thread::spawn(move || for i in 0.. {
                if stop.load(SeqCst) { return; }
                if one_try(a, &me, role.other(), t * 100_000 + i).is_some() { n.fetch_add(1, SeqCst); } else { std::thread::sleep(ms(3)); }
            })
        }).collect();
        until_st(&h, "the window closes", |s| s.phase == Phase::Ended(Why::Window));
        std::thread::sleep(ms(300));
        stop.store(true, SeqCst);
        for x in all { let _ = x.join(); }
        let n = n.load(SeqCst);
        assert!((1..=3).contains(&n), "{role:?} listens, {threads} at once: {n} numbers");
    }
}
