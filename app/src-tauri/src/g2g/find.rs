//! How the second screen finds the gaming PC: one small question to everybody in the home network (UDP broadcast, the same port number as the connection), and only the
//! gaming PC that waits answers, with a packet of the same size. So nobody has to type an address.
//!
//! What a listener in the network learns: that a GRAVITAS asks and that one answers. No name, no version, no commander, no key is in it. Looking for the device one is
//! paired with, the question carries a mark made of a fresh random number and that device's key: only it can tell that it is meant, and it is another mark each time.
//! It decides nothing: whoever answers is called, and there the key (or, when pairing, the six digits) says who it is. A false answer costs one call.
//! An answer is never larger than its question and goes only to a home address, so nobody can use it to flood somebody else.
use super::addr::{self, Rules};
use super::Role;
use sha2::{Digest, Sha256};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::os::windows::io::AsRawSocket;
use std::time::{Duration, Instant};

const MAGIC: &[u8; 8] = b"GVFIND01";
const MARK: &[u8] = b"GRAVITAS G2G find 1";
const LEN: usize = 48;
/// answered in one look, the rest of a flood is thrown away
const AT_ONCE: usize = 8;
/// one search: asked three times, a lost packet is nothing unusual in a wireless network
pub const LONG: Duration = Duration::from_millis(900);
const AGAIN: Duration = Duration::from_millis(300);

/// `key`: of the gaming PC that is meant, None while pairing (anybody who waits for a new device).
fn packet(answer: bool, role: Role, nonce: &[u8; 16], key: Option<&[u8; 32]>) -> [u8; LEN] {
    let mut b = [0u8; LEN];
    b[..8].copy_from_slice(MAGIC);
    b[8] = answer as u8;
    b[9] = role.byte();
    b[10] = key.is_some() as u8;
    b[16..32].copy_from_slice(nonce);
    let mut h = Sha256::new();
    h.update(MARK);
    h.update(&b[8..32]);
    h.update(key.unwrap_or(&[0; 32]));
    b[32..].copy_from_slice(&h.finalize()[..16]);
    b
}
fn nonce_of(b: &[u8]) -> Option<[u8; 16]> { (b.len() == LEN && &b[..8] == MAGIC).then(|| b[16..32].try_into().unwrap()) }

/// The one that waits: answers from the address it waits at.
pub struct Ear { s: UdpSocket, rules: Rules, role: Role, key: Option<[u8; 32]> }
impl Ear {
    /// None: the port is taken or not allowed. Then it can still be called by its address.
    pub fn open(rules: &Rules, at: SocketAddr, role: Role, key: Option<[u8; 32]>) -> Option<Ear> {
        if at.is_ipv6() || !rules.ok(&at) { return None; }
        let s = UdpSocket::bind(at).ok()?;
        addr::hops(s.as_raw_socket(), false, 1).ok()?;
        s.set_nonblocking(true).ok()?;
        Some(Ear { s, rules: *rules, role, key })
    }
    pub fn look(&self) {
        let mut b = [0u8; LEN + 1];
        for _ in 0..AT_ONCE {
            let (n, from) = match self.s.recv_from(&mut b) {
                Ok(x) => x,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return,
                // (Windows tells here about an answer that nobody took, or a packet that was too long)
                Err(_) => continue,
            };
            let Some(nonce) = nonce_of(&b[..n]) else { continue };
            if self.rules.ok(&from) && b[..n] == packet(false, self.role.other(), &nonce, self.key.as_ref()) { let _ = self.s.send_to(&packet(true, self.role, &nonce, self.key.as_ref()), from); }
        }
    }
}

/// Asks everybody and gives the first one that answers rightly. `stop` is looked at all the time.
pub fn seek(rules: &Rules, port: u16, role: Role, key: Option<[u8; 32]>, nonce: [u8; 16], stop: impl Fn() -> bool) -> Option<SocketAddr> {
    let (ask, want) = (packet(false, role, &nonce, key.as_ref()), packet(true, role.other(), &nonce, key.as_ref()));
    let all: Vec<(UdpSocket, Vec<SocketAddr>)> = addr::own(rules, port).into_iter().filter_map(|a| {
        let IpAddr::V4(ip) = a.ip() else { return None };
        let s = UdpSocket::bind((ip, 0)).ok()?;
        s.set_broadcast(true).ok()?;
        addr::hops(s.as_raw_socket(), false, 1).ok()?;
        s.set_nonblocking(true).ok()?;
        Some((s, everybody(ip, port)))
    }).collect();
    let (began, mut asked) = (Instant::now(), 0);
    while began.elapsed() < LONG && !stop() && !all.is_empty() {
        if began.elapsed() >= AGAIN * asked { asked += 1; for (s, to) in &all { for a in to { let _ = s.send_to(&ask, a); } } }
        for (s, _) in &all {
            let mut b = [0u8; LEN + 1];
            for _ in 0..AT_ONCE {
                match s.recv_from(&mut b) {
                    Ok((n, from)) if b[..n] == want && from.port() == port && rules.ok(&from) => return Some(from),
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => {}
                }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    None
}

/// Everybody in the network of this address. Two ways of saying it: some routers let only one of them through.
fn everybody(ip: Ipv4Addr, port: u16) -> Vec<SocketAddr> {
    if ip.is_loopback() { return vec![SocketAddr::from((ip, port))]; }
    let o = ip.octets();
    vec![SocketAddr::from((Ipv4Addr::BROADCAST, port)), SocketAddr::from(([o[0], o[1], o[2], 255], port))]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn here() -> (Rules, SocketAddr) { (Rules::loopback_only(), std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()) }
    fn ask(a: SocketAddr, ear: &Ear, key: Option<[u8; 32]>, role: Role) -> Option<SocketAddr> {
        std::thread::scope(|s| { let h = s.spawn(move || seek(&Rules::loopback_only(), a.port(), role, key, [7; 16], || false)); while !h.is_finished() { ear.look(); std::thread::sleep(Duration::from_millis(5)); } h.join().unwrap() })
    }
    #[test]
    fn only_the_one_that_is_meant_answers() {
        let (r, a) = here();
        let pair = Ear::open(&r, a, Role::Game, None).unwrap();
        assert_eq!(ask(a, &pair, None, Role::Screen), Some(a));
        assert_eq!(ask(a, &pair, None, Role::Game), None, "two gaming PCs");
        assert_eq!(ask(a, &pair, Some([1; 32]), Role::Screen), None, "a pairing PC is not the one somebody is paired with");
        drop(pair);
        let run = Ear::open(&r, a, Role::Game, Some([1; 32])).unwrap();
        assert_eq!(ask(a, &run, Some([1; 32]), Role::Screen), Some(a));
        assert_eq!(ask(a, &run, Some([2; 32]), Role::Screen), None);
        assert_eq!(ask(a, &run, None, Role::Screen), None, "a PC that is paired is not offered to others");
    }
    #[test]
    fn junk_is_not_answered_and_stops_nothing() {
        let (r, a) = here();
        let ear = Ear::open(&r, a, Role::Game, None).unwrap();
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        s.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let good = packet(false, Role::Screen, &[3; 16], None);
        for bad in [&b""[..], b"GVFIND01", &[0; 48], &[9; 400], &good[..47], &packet(true, Role::Screen, &[3; 16], None)] { s.send_to(bad, a).unwrap(); ear.look(); }
        let mut b = [0u8; 99];
        assert!(s.recv_from(&mut b).is_err());
        s.send_to(&good, a).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        ear.look();
        assert_eq!(s.recv_from(&mut b).unwrap().0, LEN, "an answer is as long as its question");
    }
    #[test]
    fn nobody_outside_a_home_network_is_listened_at() {
        for s in ["127.0.0.1:47823", "8.8.8.8:47823", "0.0.0.0:47823", "100.64.1.1:47823"] { assert!(Ear::open(&Rules::home(), s.parse().unwrap(), Role::Game, None).is_none(), "{s}"); }
        assert_eq!(everybody("192.168.1.23".parse().unwrap(), 5), ["255.255.255.255:5", "192.168.1.255:5"].map(|s| s.parse().unwrap()));
    }
}
