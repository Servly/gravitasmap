//! Which addresses G2G talks to: a home network only. Everything is refused BEFORE a socket is opened.
//!  - IPv4: 10/8, 172.16/12, 192.168/16 and 169.254/16 (two devices on one cable). Not 100.64/10 (providers and VPNs use it).
//!  - IPv6: fe80::/10 (never leaves the network cable) and fc00::/7 (private).
//!  - Packets are marked to die at the first router (`fence`): IP_TTL 1, for IPv6 IPV6_UNICAST_HOPS 1.
//!    What that is worth exactly: the listening socket carries the mark before it answers anybody, so an answer to a stranger behind a router never arrives.
//!    On the calling side Rust's standard library opens the connection first, so the empty "may I" packet leaves with the normal mark, and the mark
//!    is set before the first byte of ours is sent.
use super::Why;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::os::windows::io::{AsRawSocket, RawSocket};

/// Which addresses count. The app only ever uses `home()`.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    loopback: bool,
}

impl Rules {
    pub fn home() -> Rules { Rules { loopback: false } }
    /// The test switch: ONLY 127.0.0.1 and nothing else, so a test can never make Windows ask its firewall question.
    /// It does not exist in the app (cargo feature `g2g-probe`, tests).
    #[cfg(any(test, feature = "g2g-probe"))]
    pub fn loopback_only() -> Rules { Rules { loopback: true } }

    pub fn ok(&self, a: &SocketAddr) -> bool {
        let ip = plain(a.ip());
        if a.port() == 0 && !self.loopback { return false; }
        if self.loopback { return ip == IpAddr::from([127, 0, 0, 1]); }
        match ip {
            IpAddr::V4(v) => v.is_private() || (v.is_link_local() && v.octets()[2] != 0 && v.octets()[2] != 255),
            // (a link-local address without the number of its network card reaches nobody)
            IpAddr::V6(v) => is_unique_local(&v) || (is_link_local(&v) && scope(a) != 0),
        }
    }
}

fn scope(a: &SocketAddr) -> u32 { match a { SocketAddr::V6(v) => v.scope_id(), _ => 0 } }
fn is_unique_local(v: &Ipv6Addr) -> bool { v.segments()[0] & 0xfe00 == 0xfc00 }
fn is_link_local(v: &Ipv6Addr) -> bool { v.segments()[0] & 0xffc0 == 0xfe80 }

/// An IPv4 address that is dressed as an IPv6 one (::ffff:1.2.3.4) is judged as what it is.
pub fn plain(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v) => v.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        _ => ip,
    }
}

/// What the player typed: an address, with or without a port. No names: a name would be asked from a server.
pub fn typed(text: &str, port: u16) -> Option<SocketAddr> {
    let t = text.trim();
    if t.len() > 80 { return None; }
    if let Ok(ip) = t.parse::<IpAddr>() { return Some(SocketAddr::new(ip, port)); }
    if let Ok(a) = t.parse::<SocketAddr>() { return Some(a); }
    // fe80::1%12 without a port: Rust reads the card's number only inside brackets
    format!("[{t}]:{port}").parse::<SocketAddr>().ok()
}

/// The addresses of this PC that G2G may use, as Windows lists them (an empty name means "this computer", no server is asked).
pub fn own(rules: &Rules, port: u16) -> Vec<SocketAddr> {
    if rules.loopback { return vec![SocketAddr::from(([127, 0, 0, 1], port))]; }
    let mut v: Vec<SocketAddr> = ("", port).to_socket_addrs().map(|i| i.filter(|a| rules.ok(a)).collect()).unwrap_or_default();
    // IPv4 first: that is what a player can type
    v.sort_by_key(|a| a.is_ipv6());
    v.dedup();
    v
}

/// Listens on exactly this one address of this PC, never on "all of them".
pub fn listen(rules: &Rules, at: SocketAddr) -> Result<TcpListener, Why> {
    if !rules.ok(&at) { return Err(Why::Address); }
    let l = TcpListener::bind(at).map_err(|_| Why::Listen)?;
    hops(l.as_raw_socket(), at.is_ipv6(), 1).map_err(|_| Why::Listen)?;
    l.set_nonblocking(true).map_err(|_| Why::Listen)?;
    Ok(l)
}

/// Marks one connection, before the first byte is sent on it. A connection that cannot be marked is not used.
pub fn fence(s: &TcpStream) -> io::Result<()> {
    let v6 = s.peer_addr()?.is_ipv6();
    hops(s.as_raw_socket(), v6, 1)
}

#[link(name = "ws2_32")]
extern "system" {
    fn setsockopt(s: RawSocket, level: i32, name: i32, val: *const u8, len: i32) -> i32;
}

/// How many routers a packet of this socket may pass. The standard library knows only the IPv4 half.
pub(super) fn hops(s: RawSocket, v6: bool, n: u32) -> io::Result<()> {
    // (ws2ipdef.h / ws2tcpip.h: IPPROTO_IP 0 + IP_TTL 4, IPPROTO_IPV6 41 + IPV6_UNICAST_HOPS 4)
    let level = if v6 { 41 } else { 0 };
    let r = unsafe { setsockopt(s, level, 4, &n as *const u32 as *const u8, 4) };
    if r == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
