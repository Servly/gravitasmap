//! Tests of the parts, without a network.
use super::addr::{self, Rules};
use super::folder::{journal_name, Own};
use super::frame::{Decoder, Msg, BIG, SMALL};
use super::keys::{Identity, Keys, Peer};
use super::pair::Pair;
use super::{tls, Role, Why};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A scratch folder of its own for each test, gone at the end.
pub struct Tmp(pub PathBuf);
impl Tmp {
    pub fn new() -> Tmp {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("g2g-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Tmp(fs::canonicalize(d).unwrap())
    }
    pub fn dir(&self, n: &str) -> PathBuf { let p = self.0.join(n); fs::create_dir_all(&p).unwrap(); p }
}
impl Drop for Tmp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn only_home_addresses() {
    let home = Rules::home();
    let ok = |s: &str| addr::typed(s, 47823).map(|a| home.ok(&a));
    for s in ["10.0.0.1", "172.16.0.1", "172.31.255.254", "192.168.1.34", " 192.168.1.34 ", "192.168.1.34:5000", "169.254.10.20", "fd12:3456::1", "fe80::1%12", "[fe80::1%12]:47823", "::ffff:192.168.1.5"] {
        assert_eq!(ok(s), Some(true), "{s}");
    }
    for s in ["8.8.8.8", "1.1.1.1:47823", "172.15.0.1", "172.32.0.1", "192.169.0.1", "100.64.0.1", "0.0.0.0", "255.255.255.255", "224.0.0.1", "127.0.0.1", "169.254.0.5", "169.254.255.5",
        "::", "::1", "2001:db8::1", "2a00::5", "ff02::1", "fe80::1", "fec0::1", "::ffff:8.8.8.8", "::ffff:127.0.0.1", "192.168.1.1:0"] {
        assert_eq!(ok(s), Some(false), "{s}");
    }
    for s in ["", "gravitasmap.com", "localhost", "192.168.1", "192.168.1.300", "0x7f.1", "3232235777", "192.168.001.001", "a]:1", &"1".repeat(200)] { assert_eq!(ok(s), None, "{s}"); }
    // the test switch lets nothing in but this PC itself
    let l = Rules::loopback_only();
    assert!(l.ok(&"127.0.0.1:1".parse().unwrap()));
    for s in ["192.168.1.34:1", "127.0.0.2:1", "[::1]:1", "0.0.0.0:1"] { assert!(!l.ok(&s.parse().unwrap()), "{s}"); }
    // refused before a socket is opened
    for s in ["0.0.0.0:47823", "[::]:47823", "8.8.8.8:47823"] { assert_eq!(addr::listen(&home, s.parse().unwrap()).err(), Some(Why::Address), "{s}"); }
}

#[test]
fn the_hop_mark_is_really_set() {
    use std::os::windows::io::RawSocket;
    #[link(name = "ws2_32")]
    extern "system" {
        fn socket(af: i32, kind: i32, proto: i32) -> RawSocket;
        fn getsockopt(s: RawSocket, level: i32, name: i32, val: *mut u8, len: *mut i32) -> i32;
        fn closesocket(s: RawSocket) -> i32;
    }
    let l = addr::listen(&Rules::loopback_only(), "127.0.0.1:0".parse().unwrap()).unwrap();
    assert_eq!(l.ttl().unwrap(), 1);
    let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
    assert_ne!(c.ttl().unwrap(), 1);
    addr::fence(&c).unwrap();
    assert_eq!(c.ttl().unwrap(), 1);
    // IPv6: a socket that is never bound, so nothing listens
    unsafe {
        let s = socket(23, 1, 6);
        addr::hops(s, true, 1).unwrap();
        let (mut v, mut n) = (0u32, 4i32);
        assert_eq!(getsockopt(s, 41, 4, &mut v as *mut u32 as *mut u8, &mut n), 0);
        closesocket(s);
        assert_eq!(v, 1);
    }
}

#[test]
fn messages_come_back_the_same_in_any_pieces() {
    let all = vec![
        Msg::Hello { proto: 1, role: Role::Game, pairing: true, version: "0.9.89".into() }, Msg::OtherProtocol, Msg::Seal([1; 32]), Msg::Number([2; 32]), Msg::Open([3; 32]), Msg::Same,
        Msg::Offer { gen: 7, size: 1 << 33, name: "Journal.2026-08-10T100000.01.log".into() }, Msg::Start { gen: 7, from: 12345, sum: [9; 32] }, Msg::Data(vec![5; 64 * 1024]), Msg::UpToDate,
        Msg::Status(b"{}".to_vec()), Msg::Route(vec![b' '; 1024 * 1024]), Msg::Running(false), Msg::Have { gen: 7, n: u64::MAX },
        Msg::Bye, Msg::Ask { id: 5, name: "visits_index".into(), args: b"{}".to_vec() }, Msg::Answer { id: 5, how: super::ask::How::More, bytes: vec![1; super::ask::PIECE] }, Msg::Answer { id: 5, how: super::ask::How::Last, bytes: vec![] },
        Msg::News { kind: 1, bytes: b"null".to_vec() },
    ];
    let mut b = Vec::new();
    for m in &all { m.write(&mut b); }
    for step in [1usize, 3, 7, 4096, 100_000, b.len()] {
        let (mut d, mut got) = (Decoder::new(BIG), Vec::new());
        for c in b.chunks(step) { d.push(c); while let Some(m) = d.next().unwrap() { got.push(m); } }
        assert_eq!(got, all, "pieces of {step}");
        assert_eq!(d.held(), 0);
        if step == 1 { continue; }
    }
}

#[test]
fn broken_messages_are_refused() {
    let one = |limit: usize, b: &[u8]| { let mut d = Decoder::new(limit); d.push(b); d.next() };
    // too long is said from the four bytes alone
    assert_eq!(one(SMALL, &[0, 0, 1, 1]), Err(Why::Junk));
    assert_eq!(one(SMALL, &[0xff; 4]), Err(Why::Junk));
    assert_eq!(one(BIG, &[0xff; 64]), Err(Why::Junk));
    assert_eq!(one(SMALL, &[0, 0, 0, 0]), Err(Why::Junk));
    assert_eq!(one(SMALL, b"GET / HTTP/1.1\r\n\r\n"), Err(Why::Junk));
    assert_eq!(one(SMALL, &[0, 0, 0]), Ok(None));
    let framed = |b: &[u8]| { let mut v = (b.len() as u32).to_be_bytes().to_vec(); v.extend_from_slice(b); one(SMALL, &v) };
    for b in [&[99u8][..], &[1], b"\x01GVG2", b"\x01GVG3\x00\x01\x01\x00", b"\x01GVG2\x00\x01\x03\x00", b"\x01GVG2\x00\x01\x01\x02", b"\x01GVG2\x00\x01\x01\x00\n", b"\x01GVG2\x00\x01\x01\x000123456789012345678901234567890123",
        &[2, 0], &[10; 32], &[13, 1], &[20; 12], &[21; 44], &[22], &[23, 0], &[24], &[26, 2], &[26], &[30; 12]] {
        assert_eq!(framed(b), Err(Why::Junk), "{b:?}");
    }
    // random bytes: never a panic, never more kept than was given
    let mut x = 0x9e3779b97f4a7c15u64;
    for _ in 0..20_000 {
        let mut b = vec![0, 0, 0, 0];
        for _ in 0..(x % 60) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; b.push(x as u8); }
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        let n = (b.len() - 4) as u32;
        b[..4].copy_from_slice(&n.to_be_bytes());
        let _ = one(SMALL, &b);
    }
}

#[test]
fn one_address_cannot_push_the_others_out() {
    use std::net::IpAddr;
    let ip = |n: u8| IpAddr::from([192, 168, 1, n]);
    let mut there: Vec<IpAddr> = vec![ip(5)];
    for _ in 0..100 { if let Some(i) = super::engine::who_goes(&there, ip(66)) { there.remove(i); } there.push(ip(66)); }
    assert_eq!((there[0], there.len()), (ip(5), 1 + super::engine::MAX_EACH));
    for n in 100..200 { if let Some(i) = super::engine::who_goes(&there, ip(n)) { there.remove(i); } there.push(ip(n)); }
    assert_eq!(there.len(), super::engine::MAX_WAITING);
}

fn two_pairs(game_num: [u8; 32], channel_b: [u8; 32], keys_b: ([u8; 32], [u8; 32])) -> (Pair, Pair) {
    (Pair::new(Role::Screen, [1; 32], [2; 32], [7; 32], [11; 32]), Pair::new(Role::Game, keys_b.0, keys_b.1, channel_b, game_num))
}
fn exchange(s: &mut Pair, g: &mut Pair) -> Result<(String, String), Why> {
    let num = g.take(&s.first().unwrap())?.unwrap();
    let open = s.take(&num)?.unwrap();
    assert_eq!(g.take(&open)?, None);
    Ok((s.digits().unwrap().into(), g.digits().unwrap().into()))
}

#[test]
fn six_digits() {
    let k = ([2; 32], [1; 32]);
    let (mut s, mut g) = two_pairs([22; 32], [7; 32], k);
    assert!(s.digits().is_none() && g.digits().is_none() && s.yes().is_none() && g.yes().is_none());
    let (a, b) = exchange(&mut s, &mut g).unwrap();
    assert_eq!(a, b);
    assert!(a.len() == 6 && a.bytes().all(|c| c.is_ascii_digit()));
    // both presses, in any order, and only once
    assert_eq!(s.yes(), Some(Msg::Same));
    assert_eq!(s.yes(), None);
    assert!(!s.done());
    g.take(&Msg::Same).unwrap();
    assert!(!g.done());
    assert_eq!(g.yes(), Some(Msg::Same));
    s.take(&Msg::Same).unwrap();
    assert!(s.done() && g.done());
    assert_eq!(s.take(&Msg::Same), Err(Why::Junk));
    // another number gives other digits, another channel or another key does not even get past the seal
    let (mut s2, mut g2) = two_pairs([23; 32], [7; 32], k);
    assert_ne!(exchange(&mut s2, &mut g2).unwrap().0, a);
    let (mut s3, mut g3) = two_pairs([22; 32], [8; 32], k);
    assert_eq!(exchange(&mut s3, &mut g3), Err(Why::Junk));
    let (mut s4, mut g4) = two_pairs([22; 32], [7; 32], ([2; 32], [3; 32]));
    assert_eq!(exchange(&mut s4, &mut g4), Err(Why::Junk));
    // out of turn: a press before the digits, an opened number that is not the sealed one, the number twice
    let (s, mut g) = two_pairs([22; 32], [7; 32], k);
    assert_eq!(g.take(&Msg::Same), Err(Why::Junk));
    g.take(&s.first().unwrap()).unwrap();
    assert_eq!(g.take(&Msg::Open([12; 32])), Err(Why::Junk));
    let (mut s, _) = two_pairs([22; 32], [7; 32], k);
    s.take(&Msg::Number([5; 32])).unwrap();
    assert_eq!(s.take(&Msg::Number([6; 32])), Err(Why::Junk));
}

#[test]
fn keys_stay_hidden_and_survive() {
    let t = Tmp::new();
    let f = t.0.join("k.json");
    let p = tls::provider();
    assert!(Keys::load(&f).unwrap().is_none());
    let mut k = Keys::load_or_new(&f, &p).unwrap();
    assert!(!f.exists(), "a key is written only when somebody saves it");
    k.peer = Some(Peer { key: [5; 32], role: Role::Screen });
    k.save(&f).unwrap();
    let text = fs::read_to_string(&f).unwrap();
    let secret = text.split("\"key\":\"").nth(1).unwrap()[..64].to_string();
    assert!(!format!("{k:?} {:?}", k.me).contains(&secret[..16]));
    let again = Keys::load(&f).unwrap().unwrap();
    assert_eq!(again.peer, k.peer);
    assert_eq!(again.me.pkcs8(), k.me.pkcs8());
    assert!(!f.with_extension("json.tmp").exists());
    // two devices never have the same key, and removing the other one makes a new one
    assert_ne!(Identity::new(&p).unwrap().pkcs8(), Identity::new(&p).unwrap().pkcs8());
    Keys::remove_peer(&f, &p).unwrap();
    let r = Keys::load(&f).unwrap().unwrap();
    assert!(r.peer.is_none() && r.me.pkcs8() != k.me.pkcs8());
    // a broken file is an error, not a new key
    for bad in ["", "{", "{}", "[]", r#"{"key":"12"}"#, &text.replace("screen", "other"), &text[..text.len() - 5], &"x".repeat(20_000)] {
        fs::write(&f, bad).unwrap();
        assert_eq!(Keys::load(&f).err(), Some(Why::Keys));
        assert_eq!(fs::read_to_string(&f).unwrap(), bad);
    }
}

#[test]
fn journal_names() {
    for n in ["Journal.2026-11-25T123456.01.log", "Journal.261125123456.01.log", "Journal.2026-11-25T123456.112.log"] { assert!(journal_name(n), "{n}"); }
    for n in ["Journal.log", "Journal..log", "journal.261125123456.01.log", r"Journal.261125123456.01.log\..\x.log", "../Journal.261125123456.01.log", "Journal.261125123456.01.log.part", "Journal.261125123456.01.log:x", "Journal.2026-11-25T123456.log",
        "Journal.2026-11-25T123456.a1.log", "JournalAlpha.261125123456.01.log", "Status.json", "Journal.2026-11-25T12345\u{0661}.01.log", "Journal.261125123456.01.log ", "Journal.261125123456.00001.log", ""] { assert!(!journal_name(n), "{n}"); }
}

#[test]
fn the_games_folder_is_refused() {
    let t = Tmp::new();
    let game = t.dir("Saved Games").join("Elite");
    let j = "Journal.2026-08-10T100000.01.log";
    fs::create_dir_all(&game).unwrap();
    fs::write(game.join(j), "game").unwrap();
    let g = vec![game.clone()];
    let no = |p: PathBuf| assert_eq!(Own::open(&p, &g).err(), Some(Why::Folder), "{p:?}");
    no(game.clone());
    no(game.join("second-screen"));
    assert!(!game.join("second-screen").exists(), "nothing may be made in there, not even for a look");
    no(t.0.join("Saved Games"));
    no(t.0.join("copy"));
    no(PathBuf::from("second-screen"));
    no(t.0.join("Frontier Developments").join("second-screen"));
    no(t.0.join("x").join("..").join("Saved Games").join("Elite").join("second-screen"));
    // files and no note of ours: somebody else's folder, with a Journal or with anything
    for f in [j, "Status.json", "notes.txt"] {
        let d = t.dir(&format!("a-{f}")).join("second-screen");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(f), "x").unwrap();
        no(d.clone());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    }
    // links (junctions need no administrator) into the game's folder: the folder itself, and one above it
    let mk = |link: PathBuf, to: &PathBuf| {
        let s = |p: &PathBuf| p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &s(&link), &s(to)]).output().unwrap().status.success());
    };
    mk(t.dir("l1").join("second-screen"), &game);
    no(t.0.join("l1").join("second-screen"));
    mk(t.0.join("l2"), &game);
    no(t.0.join("l2").join("second-screen"));
    assert_eq!(fs::read_dir(&game).unwrap().count(), 1);
    let _ = fs::remove_dir(t.0.join("l1").join("second-screen"));
    let _ = fs::remove_dir(t.0.join("l2"));
    // a new one works, and again on the second start with its copies inside
    let d = t.0.join("data").join("second-screen");
    let o = Own::open(&d, &g).unwrap();
    std::io::Write::write_all(&mut o.create(j).unwrap(), b"copy").unwrap();
    o.create("Status.json").unwrap();
    drop(o);
    let o = Own::open(&d, &g).unwrap();
    assert_eq!(o.len(j), Some(4));
    for n in [r"..\x", "x.txt", "Market.json", r"..\..\Saved Games\Elite\Journal.2026-08-10T100000.01.log"] { assert!(o.create(n).is_err() && !o.remove(n), "{n}"); }
    // a file only the game writes appears in it: refused from then on
    fs::write(d.join("Market.json"), "x").unwrap();
    no(d.clone());
    fs::remove_file(d.join("Market.json")).unwrap();
    // Forget: ours goes, the rest stays (while somebody still uses the folder its note cannot go)
    drop(o);
    fs::write(d.join("mine.txt"), "x").unwrap();
    assert!(Own::open(&d, &g).unwrap().forget());
    assert_eq!(fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>(), ["mine.txt"]);
    assert_eq!(fs::read(game.join(j)).unwrap(), b"game");
}
