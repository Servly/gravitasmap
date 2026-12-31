//! Live, the second screen's side: asks the gaming PC for its HUD (hud_send.rs) and paints each window with the HUD's own code at the size of the gaming PC's game window, so every
//! picture is the one that lies over the game. Nothing of Windows is made here: the pictures go to the page, which puts them where they are over there.
//! Kept in memory only. Painted again: only what changed.
use crate::hud::paint::Picture;
use crate::hud::{anim, pieces, place, slots as columns};
use crate::i18n::I18n;
use crate::mapcap::Shot;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The most points of one picture and of all together (4 bytes each, and the page gets a copy). All 23 windows on a 3840 x 2160 screen at the largest size stay under it (tests_live.rs).
const ONE: f64 = 16e6;
const ALL: f64 = 64e6;
/// The reasons the page has a sentence for (hud_send.rs `none`).
const WHYS: &[&str] = &["", "off", "game", "ship", "map", "look", "keys"];

/// A window as it is laid out.
pub struct Pic {
    /// what the picture was painted from
    key: String,
    /// goes up when it is painted again (the page has it already or not)
    pub no: u64,
    pub pic: Picture,
    vend: Option<f64>,
    pub on: bool,
    pub op: f32,
    z: i64,
}
#[derive(Default)]
pub struct Show {
    rev: u64,
    why: String,
    base: Value,
    /// (window, change, card and place, look)
    items: Vec<(String, u64, Value, Value)>,
    pub pics: HashMap<String, Pic>,
    tr: Option<(String, I18n)>,
    shot: Option<Arc<Shot>>,
    no: u64,
}
static SHOW: Mutex<Option<Show>> = Mutex::new(None);

impl Show {
    /// The gaming PC's answer. False: it does not fit what is here, ask for everything.
    pub fn take(&mut self, v: &Value) -> bool {
        if v["same"] == true { return true; }
        let (Some(rev), list) = (v["rev"].as_u64(), v["items"].as_array().cloned().unwrap_or_default()) else { return false };
        let mut items = Vec::new();
        for i in list.iter().take(80) {
            let (Some(k), Some(r)) = (i[0].as_str(), i[1].as_u64()) else { return false };
            if i[2].is_array() { items.push((k.to_string(), r, i[2].clone(), i[3].clone())); } else {
                let Some(o) = self.items.iter().find(|o| o.0 == k && o.1 == r) else { return false };
                items.push(o.clone());
            }
        }
        let why = v["why"].as_str().filter(|w| WHYS.contains(w)).unwrap_or("none").to_string();
        (self.rev, self.why, self.base, self.items) = (rev, why, v["base"].clone(), items);
        // a game window no screen can show: nothing is painted from that
        let side = |k: &str| self.base[k].as_f64().is_some_and(|n| (0.0..=16384.0).contains(&n));
        if !self.base.is_null() && !(side("w") && side("h")) { (self.why, self.base) = ("fault".into(), Value::Null); self.items.clear(); }
        true
    }
    /// The size of the game's window over there.
    pub fn size(&self) -> (f64, f64) { let n = |k: &str| self.base[k].as_f64().unwrap_or(0.0); (n("w"), n("h")) }
    /// The number of the System Map's picture that is wanted and not here.
    fn wants(&self) -> Option<u64> { self.items.iter().find_map(|i| i.2[1]["map"]["id"].as_u64()).filter(|id| self.shot.as_ref().map(|s| s.id) != Some(*id)) }

    #[cfg(test)]
    pub fn lend(&mut self, s: Shot) { self.shot = Some(Arc::new(s)); }

    /// live.rs `layout`, without its windows: the same order, the same starts, the same picture.
    pub fn arrange(&mut self) {
        let ((w, h), us, bg) = (self.size(), self.base["scale"].as_f64().unwrap_or(1.0).clamp(0.5, 2.0), self.base["ground"] == true);
        let (gui, all_op) = (self.base["gui"].as_i64().unwrap_or(0), self.base["op"].as_i64().unwrap_or(100).clamp(10, 100) as f32 / 100.0);
        if w < 100.0 || h < 100.0 { self.pics.clear(); return; }
        let lang = self.base["lang"].as_str().unwrap_or("en").to_string();
        if self.tr.as_ref().map(|t| &t.0) != Some(&lang) { self.tr = Some((lang.clone(), I18n::new(&lang))); self.pics.clear(); }
        let Some((_, tr)) = &self.tr else { return };
        let cols: columns::Slots = self.base["cols"].as_object().into_iter().flatten().filter_map(|(k, c)| Some((k.clone(), (c[0].as_str()?.to_string(), c[1].as_f64()?)))).collect();
        let all: Vec<Value> = self.items.iter().map(|i| i.2.clone()).collect();
        let shot = self.shot.as_ref().map(|s| s.id);
        let _with = crate::mapcap::borrow(self.shot.clone());
        let mut cursor: HashMap<String, f64> = HashMap::new();
        let mut keep = Vec::new();
        self.pics.retain(|k, _| self.items.iter().any(|i| &i.0 == k));
        for a in columns::ordered(&all, &cols) {
            let Some(k) = a[0].as_str() else { continue };
            let m = &a[1];
            let look = self.items.iter().find(|i| i.0 == k).map(|i| i.3.clone()).unwrap_or(Value::Null);
            // (as far as each goes in the settings: settings_io.rs)
            let l = |i: usize| { let n = look[i].as_i64().unwrap_or(-1); if n < 0 { -1 } else { match i { 1 => n.min(100), 2 => n.clamp(30, 200), _ => n.clamp(10, 100) } } };
            let (xp, yp, col) = (a[2].as_f64().unwrap_or(0.0), a[3].as_f64().unwrap_or(0.0), a[4].as_str().unwrap_or("#ff7100"));
            let sh = a[5].as_array().map(|v| (v.first().and_then(Value::as_f64).unwrap_or(0.0), a[5][1].as_i64().unwrap_or(0), a[5][2].as_i64().unwrap_or(100), a[5][3].as_i64().unwrap_or(100))).unwrap_or((0.0, 0, 100, 100));
            let at = a[6].as_array();
            let v0 = at.and_then(|p| { let ck = place::cursor_key(p)?; let after = cursor.get(&ck).copied().or_else(|| place::start_of(p, w, h))?; Some(columns::start(&cols, k, &ck, after)) });
            let s = pieces::scale(h, if l(2) > 0 { l(2) as f64 / 100.0 } else { us });
            let (bg_w, ga) = match l(1) { 0 => (false, 190u8), g if g > 0 => (true, (g as f64 * 2.55).round() as u8), _ => (bg, 190u8) };
            let lean = look[0].as_f64().unwrap_or(1.0).clamp(0.0, 2.0);
            let key = format!("{m}|{xp}|{yp}|{col}|{sh:?}|{at:?}|{v0:?}|{s:.4}|{w}|{h}|{bg_w}|{lean}|{ga}|{:?}", m["map"]["id"].as_u64().map(|id| shot == Some(id)));
            if self.pics.get(k).is_none_or(|p| p.key != key) {
                let held: f64 = self.pics.iter().filter(|p| p.0 != k).map(|p| p.1.pic.w as f64 * p.1.pic.h as f64).sum();
                let Some(p) = crate::hud::paint::within(ONE.min(ALL - held), || place::paint(tr, m, xp, yp, col, sh, at.map(|p| p.as_slice()), v0, s, w, h, bg_w, lean, ga)) else { continue };
                self.no += 1;
                self.pics.insert(k.to_string(), Pic { key, no: self.no, pic: p.pic, vend: p.vend, on: true, op: 1.0, z: 0 });
            }
            let Some(p) = self.pics.get_mut(k) else { continue };
            (p.on, p.op, p.z) = (anim::seen_in(&a[7], gui), if l(3) > 0 { l(3) as f32 / 100.0 } else { all_op }, look[4].as_i64().unwrap_or(0));
            if let (Some(pl), Some(v)) = (at, p.vend) { if let Some(ck) = place::cursor_key(pl).filter(|_| columns::takes_room(&cols, k)) { cursor.insert(ck, v); } }
            keep.push(k.to_string());
        }
        self.pics.retain(|k, _| keep.contains(k));
    }

    /// For the page: the length of a JSON text (4 bytes), the text, then the pictures one after another (RGBA as a canvas takes them). A picture the page has (`have`) is not sent again.
    pub fn out(&self, have: u64) -> Vec<u8> {
        let order = crate::live::stack_order(self.pics.iter().map(|(k, p)| (k.as_str(), p.z, p.pic.w as i64 * p.pic.h as i64)).collect());
        let (mut wins, mut at) = (Vec::new(), 0usize);
        for k in &order {
            let p = &self.pics[k];
            let new = p.no > have;
            wins.push(json!({ "k": k, "no": p.no, "x": p.pic.x, "y": p.pic.y, "w": p.pic.w, "h": p.pic.h, "on": p.on, "op": p.op, "at": if new { json!(at) } else { Value::Null } }));
            if new { at += p.pic.rgba.len(); }
        }
        let (w, h) = self.size();
        let head = json!({ "ok": true, "no": self.no, "why": self.why, "w": w, "h": h, "wins": wins }).to_string();
        let mut b = Vec::with_capacity(4 + head.len() + at);
        b.extend_from_slice(&(head.len() as u32).to_le_bytes());
        b.extend_from_slice(head.as_bytes());
        for k in order.iter().filter(|k| self.pics[*k].no > have) {
            for px in self.pics[k].pic.rgba.chunks_exact(4) {
                let a = px[3] as u32;
                let c = |v: u8| if a == 0 { 0 } else { ((v as u32 * 255 + a / 2) / a).min(255) as u8 };
                b.extend_from_slice(&[c(px[0]), c(px[1]), c(px[2]), px[3]]);
            }
        }
        b
    }
}

/// The System Map's points out of the gaming PC's answer.
pub fn shot_of(v: &Value) -> Option<Shot> {
    use std::io::Read;
    let (w, h) = (v["w"].as_u64().filter(|n| (1..=8192).contains(n))? as u32, v["h"].as_u64().filter(|n| (1..=8192).contains(n))? as u32);
    if w as f64 * h as f64 > ONE { return None; }
    let hex = v["z"].as_str()?.as_bytes();
    let d = |c: u8| (c as char).to_digit(16).map(|x| x as u8);
    let z: Vec<u8> = hex.chunks_exact(2).map(|p| Some(d(p[0])? << 4 | d(p[1])?)).collect::<Option<_>>()?;
    let (n, mut rgba) = (w as usize * h as usize * 4, Vec::new());
    flate2::read::DeflateDecoder::new(&z[..]).take(n as u64 + 1).read_to_end(&mut rgba).ok()?;
    (rgba.len() == n).then(|| Shot { id: v["id"].as_u64().unwrap_or(0), system: String::new(), w, h, rgba, at: std::time::Instant::now(), ms: 0 })
}

/// One question to the gaming PC, waited for (never on the window's own thread).
fn ask(name: &str, args: Value, slow: bool) -> Result<Value, &'static str> {
    let (tx, rx) = std::sync::mpsc::channel();
    super::gate::asker().ask(name, serde_json::to_vec(&args).unwrap_or_default(), slow, Box::new(move |r| { let _ = tx.send(r); }));
    match rx.recv_timeout(Duration::from_secs(20)) { Ok(Ok(Ok(b))) => serde_json::from_slice(&b).map_err(|_| "fault"), Ok(Err(crate::g2g::ask::No::Cut)) => Err("cut"), _ => Err("fault") }
}

/// The page's look, a few times a second while it shows. `have`: the newest picture it has.
pub fn view(have: u64) -> Vec<u8> {
    let no = |why: &str| { let t = json!({ "ok": false, "why": why }).to_string(); [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat() };
    if !super::is_screen() { return no("cut"); }
    if !super::same() { return no("version"); }
    // (taken out while the questions run: whoever forgets it never waits for an answer. The numbers begin at the clock, so a page never takes a new picture for one it has)
    let mut s = SHOW.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_else(|| Show { no: super::hud_send::now() as u64, ..Default::default() });
    for _ in 0..2 {
        match ask("live_frame", json!({ "rev": s.rev }), false) { Err(w) => { put_back(s); return no(w); } Ok(v) => if s.take(&v) { break; } else { s.rev = 0; s.items.clear(); } }
    }
    let want = s.wants();
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(id) = want { if let Some(p) = ask("live_map", json!({ "id": id }), true).ok().and_then(|v| shot_of(&v)) { s.shot = Some(Arc::new(p)); } }
        s.arrange();
        s.out(have)
    }));
    match done { Ok(b) => { put_back(s); b } Err(_) => no("fault") }
}
fn put_back(s: Show) { let mut g = SHOW.lock().unwrap_or_else(|e| e.into_inner()); if super::is_screen() { *g = Some(s); } }
/// Nothing of the gaming PC stays in memory.
pub fn forget() { *SHOW.lock().unwrap_or_else(|e| e.into_inner()) = None; }
