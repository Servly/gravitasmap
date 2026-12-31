//! The messages: 4 bytes length (big endian), 1 byte kind, the rest. They travel only inside TLS.
//! A length is judged before a single byte is kept for it, and each side has the smallest limit that fits what it may receive at that moment.
use super::ask::{How, MAX_ASK, NEWS, PIECE};
use super::{Role, Why};

/// What anybody may send before he is let in.
pub const SMALL: usize = 256;
/// The biggest piece of a game file in one message, and the biggest Status.json or NavRoute.json that is sent at all.
pub const CHUNK: usize = 64 * 1024;
pub const MAX_JSON: usize = 1024 * 1024;
pub const BIG: usize = MAX_JSON + 1;
const MAGIC: &[u8; 4] = b"GVG2";

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// the first message of both sides
    Hello { proto: u16, role: Role, pairing: bool, version: String },
    /// "we cannot talk": our protocol numbers differ. The only reason that is ever told
    OtherProtocol,
    /// "the player removed you here": the last word of a connection. Both say it
    Bye,
    // --- pairing
    Seal([u8; 32]),
    Number([u8; 32]),
    Open([u8; 32]),
    /// the player pressed "Same Number"
    Same,
    // --- Game to Screen
    /// this Journal is the current one. `gen` counts up with each offer, so an answer to an older one is not mistaken
    Offer { gen: u32, size: u64, name: String },
    /// what follows starts at this byte, and the bytes before it have this SHA-256
    Start { gen: u32, from: u64, sum: [u8; 32] },
    Data(Vec<u8>),
    /// that was everything the file has at this moment
    UpToDate,
    Status(Vec<u8>),
    Route(Vec<u8>),
    /// is the game running. Also the sign of life, said every `Times::alive` whatever else is said, and always answered with Have
    Running(bool),
    /// a piece of the answer to question `id` (ask.rs)
    Answer { id: u32, how: How, bytes: Vec<u8> },
    /// told without being asked: the newest of its kind
    News { kind: u8, bytes: Vec<u8> },
    // --- Screen to Game: these two and nothing else
    Have { gen: u32, n: u64 },
    /// a question of a page: its name and its values (JSON)
    Ask { id: u32, name: String, args: Vec<u8> },
}

impl Msg {
    pub fn write(&self, out: &mut Vec<u8>) {
        let at = out.len();
        out.extend_from_slice(&[0; 4]);
        let mut put = |kind: u8, parts: &[&[u8]]| {
            out.push(kind);
            for p in parts { out.extend_from_slice(p); }
        };
        match self {
            Msg::Hello { proto, role, pairing, version } => put(1, &[MAGIC, &proto.to_be_bytes(), &[role.byte(), *pairing as u8], version.as_bytes()]),
            Msg::OtherProtocol => put(2, &[]),
            Msg::Bye => put(3, &[]),
            Msg::Seal(b) => put(10, &[b]),
            Msg::Number(b) => put(11, &[b]),
            Msg::Open(b) => put(12, &[b]),
            Msg::Same => put(13, &[]),
            Msg::Offer { gen, size, name } => put(20, &[&gen.to_be_bytes(), &size.to_be_bytes(), name.as_bytes()]),
            Msg::Start { gen, from, sum } => put(21, &[&gen.to_be_bytes(), &from.to_be_bytes(), sum]),
            Msg::Data(d) => put(22, &[d]),
            Msg::UpToDate => put(23, &[]),
            Msg::Status(d) => put(24, &[d]),
            Msg::Route(d) => put(25, &[d]),
            Msg::Running(b) => put(26, &[&[*b as u8]]),
            Msg::Answer { id, how, bytes } => put(27, &[&id.to_be_bytes(), &[how.byte()], bytes]),
            Msg::News { kind, bytes } => put(28, &[&[*kind], bytes]),
            Msg::Have { gen, n } => put(30, &[&gen.to_be_bytes(), &n.to_be_bytes()]),
            Msg::Ask { id, name, args } => put(31, &[&id.to_be_bytes(), &[name.len() as u8], name.as_bytes(), args]),
        }
        let len = (out.len() - at - 4) as u32;
        out[at..at + 4].copy_from_slice(&len.to_be_bytes());
    }

    /// The inside of one message (kind and content). Exactly the shape, or nothing.
    fn read(b: &[u8]) -> Option<Msg> {
        let (kind, b) = b.split_first()?;
        let bit = |x: u8| match x { 0 => Some(false), 1 => Some(true), _ => None };
        Some(match kind {
            1 => {
                let b = b.strip_prefix(MAGIC)?;
                if b.len() < 4 || b.len() > 4 + 32 { return None; }
                let version = std::str::from_utf8(&b[4..]).ok()?;
                if !version.bytes().all(|c| c.is_ascii_alphanumeric() || b".-+ ".contains(&c)) { return None; }
                Msg::Hello { proto: u16::from_be_bytes([b[0], b[1]]), role: Role::of(b[2])?, pairing: bit(b[3])?, version: version.to_string() }
            }
            2 if b.is_empty() => Msg::OtherProtocol,
            3 if b.is_empty() => Msg::Bye,
            10 => Msg::Seal(b.try_into().ok()?),
            11 => Msg::Number(b.try_into().ok()?),
            12 => Msg::Open(b.try_into().ok()?),
            13 if b.is_empty() => Msg::Same,
            20 if b.len() > 12 => Msg::Offer { gen: u32_of(&b[..4])?, size: u64_of(&b[4..12])?, name: std::str::from_utf8(&b[12..]).ok()?.to_string() },
            21 if b.len() == 44 => Msg::Start { gen: u32_of(&b[..4])?, from: u64_of(&b[4..12])?, sum: b[12..].try_into().ok()? },
            22 if !b.is_empty() && b.len() <= CHUNK => Msg::Data(b.to_vec()),
            23 if b.is_empty() => Msg::UpToDate,
            24 if !b.is_empty() => Msg::Status(b.to_vec()),
            25 if !b.is_empty() => Msg::Route(b.to_vec()),
            26 if b.len() == 1 => Msg::Running(bit(b[0])?),
            27 if b.len() >= 5 && b.len() <= 5 + PIECE => Msg::Answer { id: u32_of(&b[..4])?, how: How::of(b[4])?, bytes: b[5..].to_vec() },
            28 if b.len() > 1 && (b[0] as usize) < NEWS => Msg::News { kind: b[0], bytes: b[1..].to_vec() },
            31 if b.len() > 5 && b.len() <= MAX_ASK => {
                let (name, args) = b[5..].split_at_checked(b[4] as usize)?;
                if name.is_empty() || !name.iter().all(|c| c.is_ascii_lowercase() || *c == b'_') { return None; }
                Msg::Ask { id: u32_of(&b[..4])?, name: String::from_utf8(name.to_vec()).ok()?, args: args.to_vec() }
            }
            30 if b.len() == 12 => Msg::Have { gen: u32_of(&b[..4])?, n: u64_of(&b[4..])? },
            _ => return None,
        })
    }
}

fn u32_of(b: &[u8]) -> Option<u32> { b.try_into().ok().map(u32::from_be_bytes) }
fn u64_of(b: &[u8]) -> Option<u64> { b.try_into().ok().map(u64::from_be_bytes) }

/// Puts the messages together again from whatever pieces arrive.
pub struct Decoder {
    buf: Vec<u8>,
    at: usize,
    pub limit: usize,
}

impl Decoder {
    pub fn new(limit: usize) -> Decoder { Decoder { buf: Vec::new(), at: 0, limit } }
    pub fn push(&mut self, b: &[u8]) { self.buf.extend_from_slice(b); }
    pub fn held(&self) -> usize { self.buf.len() - self.at }

    pub fn next(&mut self) -> Result<Option<Msg>, Why> {
        let b = &self.buf[self.at..];
        if b.len() < 4 { self.tidy(); return Ok(None); }
        let len = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
        if len == 0 || len > self.limit { return Err(Why::Junk); }
        if b.len() < 4 + len { self.tidy(); return Ok(None); }
        let m = Msg::read(&b[4..4 + len]).ok_or(Why::Junk)?;
        self.at += 4 + len;
        if self.at > 2 * CHUNK { self.tidy(); }
        Ok(Some(m))
    }

    /// What was read is thrown away, and a buffer that grew for one big message is given back.
    fn tidy(&mut self) {
        if self.at > 0 { self.buf.drain(..self.at); self.at = 0; }
        if self.buf.is_empty() && self.buf.capacity() > 2 * CHUNK { self.buf = Vec::new(); }
    }
}
