//! One connection: a socket that never waits, TLS on top, messages on top of that. Whoever drives it calls `pump` and gets on with his life.
//! Nothing in here can grow without an end: no more is read while a longest message is waiting to be handled, and whoever sends asks `idle_out` first.
use super::frame::{Decoder, Msg, SMALL};
use super::{tls, Why};
use rustls::Connection;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

const READ_AT_ONCE: usize = 256 * 1024;

pub struct Link {
    sock: TcpStream,
    tls: Connection,
    dec: Decoder,
    /// the other side closed its end: what already came is still read
    ended: bool,
    /// the last moment something true (TLS checked it) came in
    pub heard: Instant,
    /// the last moment the other side took something of what waits for it
    taken: Instant,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

impl Link {
    /// `sock` has already been through addr::fence.
    pub fn new(sock: TcpStream, mut tls: Connection) -> Result<Link, Why> {
        sock.set_nonblocking(true).map_err(|_| Why::Closed)?;
        let _ = sock.set_nodelay(true);
        // (the limit is kept by us: a message is only handed over when the last one has left)
        tls.set_buffer_limit(None);
        Ok(Link { sock, tls, dec: Decoder::new(SMALL), ended: false, heard: Instant::now(), taken: Instant::now(), bytes_in: 0, bytes_out: 0 })
    }

    pub fn ready(&self) -> bool { !self.tls.is_handshaking() }
    pub fn peer(&self) -> Option<[u8; 32]> { tls::peer_key(&self.tls) }
    pub fn channel(&self) -> Result<[u8; 32], Why> { tls::channel(&self.tls) }
    /// everything we said has been taken by Windows
    pub fn idle_out(&self) -> bool { !self.tls.wants_write() }
    /// How long something of ours has been waiting without one byte of it being taken.
    pub fn stuck(&self) -> Duration { if self.idle_out() { Duration::ZERO } else { self.taken.elapsed() } }
    pub fn limit(&mut self, n: usize) { self.dec.limit = n; }
    pub fn held(&self) -> usize { self.dec.held() }

    /// Moves what can be moved without waiting. True when something moved.
    pub fn pump(&mut self) -> Result<bool, Why> {
        let mut moved = self.push_out()?;
        let mut got = 0;
        let mut plain = [0u8; 16 * 1024];
        // (more than one longest message is there already: it is handled first)
        while !self.ended && got < READ_AT_ONCE && self.dec.held() <= self.dec.limit + 4 {
            match self.tls.read_tls(&mut self.sock) {
                Ok(0) => self.ended = true,
                Ok(n) => { got += n; self.bytes_in += n as u64; }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => self.ended = true,
            }
            let st = match self.tls.process_new_packets() {
                Ok(st) => st,
                Err(e) => {
                    // (TLS has a short word for it: it is offered once, not waited for)
                    let _ = self.tls.write_tls(&mut self.sock);
                    return Err(tls::why(&e));
                }
            };
            let mut left = st.plaintext_bytes_to_read();
            if left > 0 { self.heard = Instant::now(); }
            while left > 0 {
                let n = self.tls.reader().read(&mut plain).map_err(|_| Why::Closed)?;
                if n == 0 { break; }
                self.dec.push(&plain[..n]);
                left -= n.min(left);
            }
            if st.peer_has_closed() { self.ended = true; }
        }
        moved |= got > 0;
        moved |= self.push_out()?;
        Ok(moved)
    }

    fn push_out(&mut self) -> Result<bool, Why> {
        let mut moved = false;
        while self.tls.wants_write() && !self.ended {
            match self.tls.write_tls(&mut self.sock) {
                Ok(0) => return Err(Why::Closed),
                Ok(n) => { moved = true; self.taken = Instant::now(); self.bytes_out += n as u64; }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                // (what the other side said before it went is still worth reading)
                Err(_) => self.ended = true,
            }
        }
        Ok(moved)
    }

    /// The next message, if one is complete. Closed only after the last complete one was given out.
    pub fn next(&mut self) -> Result<Option<Msg>, Why> {
        match self.dec.next()? {
            Some(m) => Ok(Some(m)),
            None if self.ended => Err(Why::Closed),
            None => Ok(None),
        }
    }

    pub fn send(&mut self, m: &Msg) -> Result<(), Why> {
        let mut b = Vec::new();
        m.write(&mut b);
        if self.idle_out() { self.taken = Instant::now(); }
        self.tls.writer().write_all(&b).map_err(|_| Why::Closed)?;
        self.push_out().map(|_| ())
    }

    /// Says goodbye the TLS way. Not waited for.
    pub fn close(&mut self) {
        self.tls.send_close_notify();
        let _ = self.push_out();
    }
}
