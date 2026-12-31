//! Pairing: the sealed number, the open number, and six digits that the player compares by eye.
//!   Screen -> Game   Seal    SHA-256 over the channel, both keys and the Screen's secret number
//!   Game   -> Screen Number  the Game's number
//!   Screen -> Game   Open    the Screen's secret number (the Game checks the seal)
//! Then both make the digits from: the two keys, the two numbers, and the bytes only the two ends of this TLS connection share.
//! Somebody in between holds two connections with two keys. He must lock himself in (seal, or number) before he knows what the digits will be, so all he
//! can do is guess: one chance in a million for each try, and the window closes after a few (engine.rs counts a try from its first message on, so one that he drops counts too).
//! Whoever hears the last secret number knows the digits a moment before the other side. That is so in every exchange of this kind: one of the two is first. He cannot
//! change them any more, he can only leave, and leaving has used up a try. So it is the limit that keeps him out, not the order.
use super::frame::Msg;
use super::{Role, Why};
use sha2::{Digest, Sha256};

const SEAL: &[u8] = b"GRAVITAS G2G seal 1";
const DIGITS: &[u8] = b"GRAVITAS G2G digits 1";

#[derive(Clone, Copy, Debug, PartialEq)]
enum At { Seal, Number, Open, Shown }

pub struct Pair {
    role: Role,
    screen_key: [u8; 32],
    game_key: [u8; 32],
    channel: [u8; 32],
    mine: [u8; 32],
    seal: [u8; 32],
    at: At,
    digits: Option<String>,
    said_yes: bool,
    heard_yes: bool,
}

impl Pair {
    /// `mine` is a fresh random number, used for this one try.
    pub fn new(role: Role, me: [u8; 32], peer: [u8; 32], channel: [u8; 32], mine: [u8; 32]) -> Pair {
        let (screen_key, game_key) = if role == Role::Screen { (me, peer) } else { (peer, me) };
        let at = if role == Role::Screen { At::Number } else { At::Seal };
        Pair { role, screen_key, game_key, channel, mine, seal: [0; 32], at, digits: None, said_yes: false, heard_yes: false }
    }

    /// What this side says first, if it is the one that begins.
    pub fn first(&self) -> Option<Msg> { (self.role == Role::Screen).then(|| Msg::Seal(self.seal_of(&self.mine))) }

    fn seal_of(&self, n: &[u8; 32]) -> [u8; 32] {
        let mut h = Sha256::new();
        for p in [SEAL, &self.channel[..], &self.screen_key, &self.game_key, n] { h.update(p); }
        h.finalize().into()
    }

    fn show(&mut self, screen_num: &[u8; 32], game_num: &[u8; 32]) {
        let mut h = Sha256::new();
        for p in [DIGITS, &self.channel[..], &self.screen_key, &self.game_key, screen_num, game_num] { h.update(p); }
        let b: [u8; 32] = h.finalize().into();
        let n = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) % 1_000_000;
        self.digits = Some(format!("{n:06}"));
        self.at = At::Shown;
    }

    /// One message of the other side. Anything out of turn ends the try. The answer, if there is one, is sent back.
    pub fn take(&mut self, m: &Msg) -> Result<Option<Msg>, Why> {
        match (self.at, m) {
            (At::Seal, Msg::Seal(s)) => {
                self.seal = *s;
                self.at = At::Open;
                Ok(Some(Msg::Number(self.mine)))
            }
            (At::Number, Msg::Number(g)) => {
                let mine = self.mine;
                self.show(&mine, g);
                Ok(Some(Msg::Open(mine)))
            }
            (At::Open, Msg::Open(s)) => {
                if self.seal_of(s) != self.seal { return Err(Why::Junk); }
                let mine = self.mine;
                self.show(s, &mine);
                Ok(None)
            }
            (At::Shown, Msg::Same) if !self.heard_yes => { self.heard_yes = true; Ok(None) }
            _ => Err(Why::Junk),
        }
    }

    pub fn digits(&self) -> Option<&str> { self.digits.as_deref() }
    /// The numbers were exchanged: from here on it counts as a try.
    pub fn counts(&self) -> bool { matches!(self.at, At::Open | At::Shown) }
    /// The player pressed "Same Number" while these digits were on the screen.
    pub fn yes(&mut self) -> Option<Msg> {
        if self.at != At::Shown || self.said_yes { return None; }
        self.said_yes = true;
        Some(Msg::Same)
    }
    pub fn said_yes(&self) -> bool { self.said_yes }
    /// both presses are there
    pub fn done(&self) -> bool { self.said_yes && self.heard_yes }
}
