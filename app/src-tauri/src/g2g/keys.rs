//! This device's own key and the one device it is paired with: `second-screen-keys.json` in the app's data folder.
//! The key is an Ed25519 key, made here from Windows's random numbers, and it is used for nothing else. The file is plain text (PRIVACY.md says so),
//! it is not in the settings export. The secret is never logged, never shown: the types that hold it print "(hidden)".
use super::{Role, Why};
use rustls::crypto::CryptoProvider;
use serde_json::{json, Value};
use std::fmt;
use std::fs;
use std::path::Path;

pub const FILE: &str = "second-screen-keys.json";
const MAX_FILE: u64 = 16 * 1024;

#[derive(Clone)]
pub struct Identity {
    seed: [u8; 32],
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("Identity(hidden)") }
}

impl Identity {
    pub fn new(p: &CryptoProvider) -> Result<Identity, Why> { Ok(Identity { seed: random(p)? }) }
    /// The key in the form rustls reads: PKCS#8 for Ed25519 (RFC 8410) is these 16 bytes and the 32 of the key.
    pub(super) fn pkcs8(&self) -> Vec<u8> {
        let mut v = vec![0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];
        v.extend_from_slice(&self.seed);
        v
    }
}

pub fn random(p: &CryptoProvider) -> Result<[u8; 32], Why> {
    let mut b = [0u8; 32];
    p.secure_random.fill(&mut b).map_err(|_| Why::Broken)?;
    Ok(b)
}

/// The paired device: its public key and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub key: [u8; 32],
    pub role: Role,
}

#[derive(Clone, Debug)]
pub struct Keys {
    pub me: Identity,
    pub peer: Option<Peer>,
}

impl Keys {
    /// Ok(None): there is no file yet. A file that cannot be understood is an error, it is never quietly replaced.
    pub fn load(file: &Path) -> Result<Option<Keys>, Why> {
        let len = match fs::metadata(file) {
            Ok(m) => m.len(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Why::Keys),
        };
        if len > MAX_FILE { return Err(Why::Keys); }
        let v: Value = serde_json::from_slice(&fs::read(file).map_err(|_| Why::Keys)?).map_err(|_| Why::Keys)?;
        let key = |v: &Value| v.as_str().and_then(unhex);
        let seed = key(&v["key"]).ok_or(Why::Keys)?;
        let peer = match &v["peer"] {
            Value::Null => None,
            p => {
                let role = match p["role"].as_str() { Some("game") => Role::Game, Some("screen") => Role::Screen, _ => return Err(Why::Keys) };
                Some(Peer { key: key(&p["key"]).ok_or(Why::Keys)?, role })
            }
        };
        Ok(Some(Keys { me: Identity { seed }, peer }))
    }

    pub fn load_or_new(file: &Path, p: &CryptoProvider) -> Result<Keys, Why> {
        match Keys::load(file)? {
            Some(k) => Ok(k),
            None => Ok(Keys { me: Identity::new(p)?, peer: None }),
        }
    }

    /// Written beside the old file and then put in its place, so a power cut leaves the old or the new one, never half of one.
    pub fn save(&self, file: &Path) -> Result<(), Why> {
        let peer = self.peer.map(|p| json!({ "key": hex(&p.key), "role": if p.role == Role::Game { "game" } else { "screen" } }));
        let text = json!({ "v": 1, "key": hex(&self.me.seed), "peer": peer }).to_string();
        let tmp = file.with_extension("json.tmp");
        let done = (|| {
            use std::io::Write;
            let mut f = fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, file)
        })();
        if done.is_err() { let _ = fs::remove_file(&tmp); }
        done.map_err(|_: std::io::Error| Why::Keys)
    }

    /// "Remove Device": the other device is forgotten, and this one gets a new key, so the old pairing is worth nothing on either side.
    pub fn remove_peer(file: &Path, p: &CryptoProvider) -> Result<(), Why> {
        Keys { me: Identity::new(p)?, peer: None }.save(file)
    }
}

pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() { *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?; }
    Some(out)
}
