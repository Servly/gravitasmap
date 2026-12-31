//! The Mining page's own small Spansh client. Two lines, the names offered while typing and what a button asks: one request at a time in each, and two requests never start
//! closer together than a second, whatever line they are of. Of the names only the newest typing counts: one request runs, one waits, an older one that waits gives up.
//! A second screen asks through the same two lines (its numbers begin at FAR): its typing does not end the typing here, this PC's own question goes first, and its answers have a shelf of their own. Every answer is cut down to what the page shows and kept with its time.
//! When Spansh does not answer, the last answer is given with its age. What goes out: names or numbers of systems, a material, a distance, the filters (body and ring types, volcanism, reserves,
//! pads, demand, the days of the report, kinds of station) and names of powers.
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// An answer is not asked again for this long (seconds).
pub const FRESH_S: i64 = 30 * 60;
/// This many answers are kept, in memory and in the file.
pub const KEEP: usize = 40;
/// Two requests never start closer together than this.
pub const APART: Duration = Duration::from_millis(1000);
/// After a failure the same question is not asked again for this long, unless the player presses again.
const BACK_OFF: Duration = Duration::from_secs(8);
/// The biggest answer read (Sol's dump is 2.3 MB).
const MAX_BYTES: u64 = 24_000_000;
pub const FILE: &str = "mining-cache.json";

#[derive(Clone, Debug, PartialEq)]
pub struct Req { pub url: String, /// None: a GET
    pub body: Option<Value>, /// names while typing: a short wait
    pub quick: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail { /// no answer, or none that could be read
    Down, /// Spansh answered that it does not know this
    Unknown }

pub type Fetch = Box<dyn Fn(&Req) -> Result<Value, Fail> + Send + Sync>;

/// `far`: only the second screen asked for it. Not written to the file, and it takes no place of this PC's own.
struct Kept { key: String, t: i64, v: Value, far: bool }

pub struct Net { fetch: Fetch, dir: Option<PathBuf>, kept: Mutex<Vec<Kept>>, lines: Mutex<[Lane; 2]>, turn: Condvar, last: Mutex<Option<Instant>>, stopped: [AtomicU64; 2], failed: Mutex<Option<(String, Instant)>>, apart: Duration }

/// One of the two lines: NAMES while typing, BUTTON what a button asks. `newest`: the number of the last question of this PC and of the second screen (used for names: their own
/// count, not the page's `no`: typing must not stop the question of a button). `here`: how many of this PC's own wait.
#[derive(Default)]
struct Lane { newest: [u64; 2], busy: bool, here: usize }
const NAMES: usize = 0;
const BUTTON: usize = 1;
/// Its turn: the next one comes when this is dropped, however that happens.
struct Turn<'a>(&'a Net, usize);
impl Drop for Turn<'_> { fn drop(&mut self) { lock(&self.0.lines)[self.1].busy = false; self.0.turn.notify_all(); } }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

/// The names offered while typing wait at most this long, and in a line of their own: a press of a button never waits for them.
const NAMES_WAIT: Duration = Duration::from_secs(6);
/// A question about names ("n" what was typed, "i" the number of a system).
fn is_name(key: &str) -> bool { key.starts_with("n ") || key.starts_with("i ") }

/// The real one.
pub fn spansh(r: &Req) -> Result<Value, Fail> {
    let most = if r.body.is_none() && r.quick { NAMES_WAIT } else { Duration::from_secs(30) };
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).timeout(most).user_agent(&format!("GRAVITAS-app/{}", env!("CARGO_PKG_VERSION"))).build();
    let got = match &r.body { Some(b) => agent.post(&r.url).set("Content-Type", "application/json").send_string(&b.to_string()), None => agent.get(&r.url).call() };
    let resp = got.map_err(|e| if matches!(e, ureq::Error::Status(400 | 404, _)) { Fail::Unknown } else { Fail::Down })?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(resp.into_reader(), MAX_BYTES), &mut text).map_err(|_| Fail::Down)?;
    serde_json::from_str(&text).map_err(|_| Fail::Down)
}

/// Second Screen: the numbers of the other device's page begin here (this window counts from the clock, far below), so one page's Stop never stops the other's search.
pub const FAR: u64 = 1 << 52;

impl Net {
    pub fn new(fetch: Fetch, dir: Option<PathBuf>, apart: Duration) -> Net {
        let kept = dir.as_ref().and_then(|d| std::fs::metadata(d.join(FILE)).ok().filter(|m| m.len() < 40_000_000).and_then(|_| std::fs::read_to_string(d.join(FILE)).ok()))
            .and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.get("kept").and_then(Value::as_array).cloned()).unwrap_or_default().into_iter()
            .filter_map(|k| Some(Kept { key: k.get("k")?.as_str()?.to_string(), t: k.get("t")?.as_i64()?, v: k.get("v")?.clone(), far: false })).take(KEEP).collect();
        Net { fetch, dir, kept: Mutex::new(kept), lines: Mutex::default(), turn: Condvar::new(), last: Mutex::new(None), stopped: [AtomicU64::new(0), AtomicU64::new(0)], failed: Mutex::new(None), apart }
    }

    /// No request of the questions up to this number starts any more (0 is never stopped).
    pub fn stop(&self, no: u64) { self.stopped[(no >= FAR) as usize].fetch_max(no, SeqCst); let _g = lock(&self.lines); self.turn.notify_all(); }
    fn over(&self, no: u64) -> bool { no > 0 && no <= self.stopped[(no >= FAR) as usize].load(SeqCst) }

    /// A new question about names: the one of the same side that waits gives up.
    fn typed(&self, far: bool) -> u64 { let mut g = lock(&self.lines); let n = &mut g[NAMES].newest[far as usize]; *n += 1; let n = *n; self.turn.notify_all(); n }
    /// Waits for the turn in this line. None: a newer name came (`me`), or it was stopped. The second screen's question waits while one of this PC does.
    fn turn(&self, lane: usize, me: Option<u64>, no: u64) -> Option<Turn<'_>> {
        let far = no >= FAR;
        let mut g = lock(&self.lines);
        if !far { g[lane].here += 1; }
        let t = loop {
            if me.is_some_and(|m| g[lane].newest[far as usize] != m) || self.over(no) { break None; }
            if !g[lane].busy && !(far && g[lane].here > 0) { g[lane].busy = true; break Some(Turn(self, lane)); }
            g = self.turn.wait(g).unwrap_or_else(|e| e.into_inner());
        };
        // (one that gives up lets the others look again)
        if !far { g[lane].here -= 1; if t.is_none() { self.turn.notify_all(); } }
        t
    }

    fn find(&self, key: &str, far: bool) -> Option<(i64, Value)> { lock(&self.kept).iter_mut().find(|k| k.key == key).map(|k| { k.far &= far; (k.t, k.v.clone()) }) }

    /// The newest answers first; what does not fit any more goes. Written whole, in one step.
    fn keep(&self, key: &str, t: i64, v: &Value, far: bool) {
        let mut g = lock(&self.kept);
        // (what this PC has asked for once stays its own)
        let far = far && !g.iter().any(|k| k.key == key && !k.far);
        g.retain(|k| k.key != key);
        g.insert(0, Kept { key: key.to_string(), t, v: v.clone(), far });
        // (names are kept in memory only, and never push a real answer out)
        let mut n = [0; 4];
        g.retain(|k| { let n = &mut n[is_name(&k.key) as usize * 2 + k.far as usize]; *n += 1; *n <= KEEP });
        if is_name(key) || far { return; }
        if let Some(d) = &self.dir {
            let all: Vec<Value> = g.iter().filter(|k| !k.far && !is_name(&k.key)).map(|k| json!({"k": k.key, "t": k.t, "v": k.v})).collect();
            crate::store::write_atomic(&d.join(FILE), &json!({"gravitas_mining": 1, "kept": all}).to_string());
        }
    }

    /// `{ok: true, t: when it was asked, old: Spansh did not answer now, v}` or `{ok: false, err: "down" | "unknown" | "stop"}`. `force`: the player wants it asked again.
    /// `cut` turns the answer into what is kept; None: it was no answer to this question.
    pub fn ask(&self, key: &str, r: &Req, force: bool, no: u64, cut: impl Fn(&Value) -> Option<Value>) -> Value {
        let good = |t: i64, v: Value, old: bool| json!({"ok": true, "t": t, "old": old, "v": v});
        let fresh = |k: &Option<(i64, Value)>| k.as_ref().is_some_and(|k| (0..FRESH_S).contains(&(now() - k.0)));
        let before = now();
        let halted = || json!({"ok": false, "err": "stop"});
        if self.over(no) { return halted(); }
        let far = no >= FAR;
        let me = r.quick.then(|| self.typed(far));
        let k = self.find(key, far);
        if !force && fresh(&k) { let k = k.unwrap(); return good(k.0, k.1, false); }
        if !force && lock(&self.failed).as_ref().is_some_and(|f| f.0 == key && f.1.elapsed() < BACK_OFF) { return match k { Some(k) => good(k.0, k.1, true), None => json!({"ok": false, "err": "down"}) }; }
        let Some(gate) = self.turn(if r.quick { NAMES } else { BUTTON }, me, no) else { return halted() };
        // (the same question may have been answered while this one waited)
        if let Some(k) = self.find(key, far).filter(|k| k.0 >= before && !force) { return good(k.0, k.1, false); }
        if self.over(no) { return halted(); }
        // (both lines share the pace: two requests never start closer together than `apart`)
        let at = { let mut l = lock(&self.last); let at = l.map_or_else(Instant::now, |l| (l + self.apart).max(Instant::now())); *l = Some(at); at };
        if let Some(w) = at.checked_duration_since(Instant::now()) { std::thread::sleep(w); }
        if self.over(no) { return halted(); }
        let got = (self.fetch)(r).and_then(|v| cut(&v).ok_or(Fail::Down));
        drop(gate);
        match got {
            Ok(v) => { let t = now(); *lock(&self.failed) = None; self.keep(key, t, &v, far); good(t, v, false) }
            Err(Fail::Unknown) => json!({"ok": false, "err": "unknown"}),
            Err(Fail::Down) => { *lock(&self.failed) = Some((key.to_string(), Instant::now())); match self.find(key, far) { Some(k) => good(k.0, k.1, true), None => json!({"ok": false, "err": "down"}) } }
        }
    }
}
