//! Questions and answers: the pages of the second screen ask the GRAVITAS on the gaming PC (notes/g2g-design-2.md). Both ends of it, without knowing one name of a
//! question: which names there are and what they may do is the app's business (second/table.rs).
//!  - `Asker` (Screen): takes a question, gives the answer to whoever asked. When the line is cut every open question ends at once.
//!  - `Desk` (Game): one for each connection. It hands a question to the app and sends the answer in pieces, one piece at a time, so that the Journal, Status.json
//!    and the signs of life always go first. A connection that ended takes its unsent answers with it.
//!  - `News` (Game): what is told without being asked: always the newest state of each kind, never a pile of old ones.
//! Nothing of this is ever written to disk.
use super::frame::Msg;
use super::Why;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::Thread;
use std::time::{Duration, Instant};

/// A question with its values
pub const MAX_ASK: usize = 64 * 1024;
pub const MAX_ANSWER: usize = 16 * 1024 * 1024;
pub const PIECE: usize = 32 * 1024;
/// what may wait here to be sent, all answers of a connection together. An answer beyond it is told as too big (a second screen of ours never comes near it)
pub const WAITING: usize = 32 * 1024 * 1024;
/// questions that are open at once, both kinds together. A Screen that sends more is not ours
pub const OPEN: usize = 8;
/// of these at most so many slow ones: a page that waits for its live data never stands behind them
pub const SLOW: usize = 3;
/// what may wait on the Screen for its turn
const MAX_WAIT: usize = 256;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// no connection, or it was cut while the question was open
    Cut,
    /// too much was asked at once
    Full,
    /// the question or its answer is too big
    Big,
    /// the gaming PC does not answer this
    Refused,
    /// the gaming PC tried and could not
    Fault,
}

/// What came back: the answer, or the error the question itself gave (both as the app wrote them).
pub type Reply = Result<Vec<u8>, Vec<u8>>;
pub type Done = Box<dyn FnOnce(Result<Reply, No>) + Send>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

// ---------------------------------------------------------------- Screen
struct Open { slow: bool, got: Vec<u8>, done: Done }
#[derive(Default)]
struct In { up: bool, next: u32, wait: VecDeque<(bool, String, Vec<u8>, Done)>, open: HashMap<u32, Open>, wake: Option<Thread> }

#[derive(Default)]
pub struct Asker(Mutex<In>);

impl Asker {
    /// Never waits. `done` is called once, whatever happens (on the connection's thread, or here when it is refused at once).
    pub fn ask(&self, name: &str, args: Vec<u8>, slow: bool, done: Done) {
        let mut g = lock(&self.0);
        let no = if !g.up { No::Cut } else if name.len() > 60 || args.len() + name.len() + 16 > MAX_ASK { No::Big } else if g.wait.len() >= MAX_WAIT { No::Full } else {
            g.wait.push_back((slow, name.to_string(), args, done));
            if let Some(t) = &g.wake { t.unpark(); }
            return;
        };
        drop(g);
        done(Err(no));
    }

    #[cfg(test)]
    pub fn ask_is_down(&self) -> bool { !lock(&self.0).up }

    /// The connection begins (`t`: its thread, to be woken) or is over.
    pub(crate) fn up(&self, t: Option<Thread>) {
        let mut g = lock(&self.0);
        g.up = t.is_some();
        g.wake = t;
        let all: Vec<Done> = g.wait.drain(..).map(|w| w.3).collect::<Vec<_>>().into_iter().chain(g.open.drain().map(|o| o.1.done).collect::<Vec<_>>()).collect();
        drop(g);
        for d in all { d(Err(No::Cut)); }
    }

    /// Is an answer awaited? Then the thread looks often.
    pub(crate) fn waits(&self) -> bool { let g = lock(&self.0); !g.open.is_empty() || !g.wait.is_empty() }

    /// The next question that may go now, in the order they came, but a slow one does not hold up the others.
    pub(crate) fn next(&self) -> Option<Msg> {
        let mut g = lock(&self.0);
        if g.open.len() >= OPEN { return None; }
        let full = g.open.values().filter(|o| o.slow).count() >= SLOW;
        let i = g.wait.iter().position(|w| !(full && w.0))?;
        let (slow, name, args, done) = g.wait.remove(i)?;
        g.next = g.next.wrapping_add(1);
        let id = g.next;
        g.open.insert(id, Open { slow, got: Vec::new(), done });
        Some(Msg::Ask { id, name, args })
    }

    pub(crate) fn take(&self, id: u32, how: How, b: Vec<u8>) -> Result<(), Why> {
        let mut g = lock(&self.0);
        let o = g.open.get_mut(&id).ok_or(Why::Junk)?;
        if o.got.len() + b.len() > MAX_ANSWER || (how == How::More && b.is_empty()) { return Err(Why::Junk); }
        if how == How::More { o.got.extend_from_slice(&b); return Ok(()); }
        let mut o = g.open.remove(&id).ok_or(Why::Junk)?;
        drop(g);
        (o.done)(match how {
            How::Refused => Err(No::Refused),
            How::Fault => Err(No::Fault),
            How::Big => Err(No::Big),
            How::Packed => { o.got.extend_from_slice(&b); unpack(&o.got).map(Ok).ok_or(No::Fault) }
            _ => { if o.got.is_empty() { o.got = b } else { o.got.extend_from_slice(&b) } Ok(if how == How::Error { Err(o.got) } else { Ok(o.got) }) }
        });
        Ok(())
    }
}

/// What a piece of an answer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How { More, Last, Error, Refused, Fault, Big,
    /// the last piece of an answer that was packed as a whole
    Packed }
impl How {
    pub fn byte(self) -> u8 { self as u8 }
    pub fn of(b: u8) -> Option<How> { [How::More, How::Last, How::Error, How::Refused, How::Fault, How::Big, How::Packed].get(b as usize).copied() }
}

/// Answers from this size on are packed (a list of 7,500 Journals is 2.5 MB of much the same words). Smaller ones are not worth the work.
pub const PACK: usize = 16 * 1024;
fn pack(b: &[u8]) -> Option<Vec<u8>> {
    use std::io::Write;
    let mut z = flate2::write::DeflateEncoder::new(Vec::with_capacity(b.len() / 6), flate2::Compression::fast());
    z.write_all(b).ok()?;
    z.finish().ok().filter(|z| z.len() < b.len())
}
/// None: broken, or more than an answer may be (a small packed thing can be endless when it is opened).
fn unpack(z: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut b = Vec::new();
    flate2::read::DeflateDecoder::new(z).take(MAX_ANSWER as u64 + 1).read_to_end(&mut b).ok()?;
    (b.len() <= MAX_ANSWER).then_some(b)
}

// ---------------------------------------------------------------- Game
/// One question, for the app to answer from any thread. Dropped without an answer it says so itself.
pub struct Question { pub name: String, pub args: Vec<u8>, id: u32, desk: Option<Arc<Mutex<Out>>> }
impl Question {
    /// Has the one who asked gone? Then nobody needs to begin.
    pub fn gone(&self) -> bool { self.desk.as_ref().map_or(true, |d| lock(d).over) }
    pub fn answer(mut self, r: Result<Reply, No>) { self.put(r); }
    fn put(&mut self, r: Result<Reply, No>) {
        let Some(d) = self.desk.take() else { return };
        let (how, b) = match r {
            // (packed here, on the thread that worked the answer out: the connection's thread never does)
            Ok(Ok(b)) if b.len() <= MAX_ANSWER => match (b.len() >= PACK).then(|| pack(&b)).flatten() { Some(z) => (How::Packed, z), None => (How::Last, b) },
            Ok(Err(b)) if b.len() <= MAX_ANSWER => (How::Error, b),
            Ok(_) | Err(No::Big) => (How::Big, vec![]),
            Err(No::Refused) => (How::Refused, vec![]),
            Err(_) => (How::Fault, vec![]),
        };
        let mut g = lock(&d);
        if g.over { return; }
        let held: usize = g.q.iter().map(|a| a.2.len()).sum();
        let (how, b) = if held + b.len() > WAITING { (How::Big, vec![]) } else { (how, b) };
        g.q.push_back((self.id, how, b, 0));
        g.wake.unpark();
    }
}
impl Drop for Question { fn drop(&mut self) { self.put(Err(No::Fault)); } }

struct Out { q: VecDeque<(u32, How, Vec<u8>, usize)>, over: bool, wake: Thread }

pub(super) struct Desk { out: Arc<Mutex<Out>>, open: usize, asked: Option<(Instant, Instant)> }
impl Desk {
    pub fn new(wake: Thread) -> Desk { Desk { out: Arc::new(Mutex::new(Out { q: VecDeque::new(), over: false, wake })), open: 0, asked: None } }

    pub fn take(&mut self, id: u32, name: String, args: Vec<u8>) -> Result<Question, Why> {
        if self.open >= OPEN { return Err(Why::Junk); }
        self.open += 1;
        self.heard(Instant::now());
        Ok(Question { name, args, id, desk: Some(self.out.clone()) })
    }
    // (when the asking began, the last question)
    fn heard(&mut self, now: Instant) { self.asked = Some((self.asked.filter(|a| now.duration_since(a.1) < Duration::from_secs(2)).map_or(now, |a| a.0), now)); }
    /// Is the next question near? Right after one, and while somebody works in a page over there (it asks again and again). A window nobody uses asks every 3 s
    /// for its settings: that alone does not keep this thread looking 30 times a second.
    pub fn lively(&self, now: Instant) -> bool {
        self.asked.is_some_and(|(first, last)| now.duration_since(last) < Duration::from_millis(if last.duration_since(first) > Duration::from_secs(1) { 3000 } else { 300 }))
    }

    /// The next piece. The answers take turns, so a small one never waits for a big one.
    pub fn piece(&mut self) -> Option<Msg> {
        let mut g = lock(&self.out);
        let (id, how, b, at) = g.q.pop_front()?;
        let to = (at + PIECE).min(b.len());
        let last = to == b.len();
        let bytes = b[at..to].to_vec();
        if last { self.open -= 1; } else { g.q.push_back((id, how, b, to)); }
        Some(Msg::Answer { id, how: if last { how } else { How::More }, bytes })
    }
}
impl Drop for Desk { fn drop(&mut self) { let mut g = lock(&self.out); g.over = true; g.q.clear(); } }

/// How many kinds of news there are.
pub const NEWS: usize = 2;
#[derive(Default)]
struct NewsIn { all: [(u64, Arc<Vec<u8>>); NEWS], wake: Option<Thread> }
#[derive(Default)]
pub struct News(Mutex<NewsIn>);
impl News {
    pub fn tell(&self, kind: usize, b: Vec<u8>) {
        if b.is_empty() || b.len() > super::frame::MAX_JSON { return; }
        let mut g = lock(&self.0);
        if *g.all[kind].1 == b { return; }
        g.all[kind] = (g.all[kind].0 + 1, Arc::new(b));
        if let Some(t) = &g.wake { t.unpark(); }
    }
    pub(super) fn wake(&self, t: Option<Thread>) { lock(&self.0).wake = t; }
    pub(super) fn next(&self, told: &mut [u64; NEWS]) -> Option<Msg> {
        let g = lock(&self.0);
        let i = (0..NEWS).find(|i| g.all[*i].0 != told[*i])?;
        told[i] = g.all[i].0;
        Some(Msg::News { kind: i as u8, bytes: g.all[i].1.to_vec() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// what the one who asked gets for this answer, and how many bytes went over
    fn over(b: Vec<u8>, spoil: impl Fn(&mut Vec<u8>)) -> (Result<Reply, No>, usize) {
        let (asker, mut desk, (tx, rx)) = (Asker::default(), Desk::new(std::thread::current()), channel());
        asker.up(Some(std::thread::current()));
        asker.ask("x", vec![], false, Box::new(move |r| { let _ = tx.send(r); }));
        let Some(Msg::Ask { id, name, args }) = asker.next() else { panic!() };
        desk.take(id, name, args).unwrap().answer(Ok(Ok(b)));
        let mut n = 0;
        while let Some(Msg::Answer { id, how, mut bytes }) = desk.piece() { n += bytes.len(); spoil(&mut bytes); let _ = asker.take(id, how, bytes); }
        (rx.try_recv().unwrap(), n)
    }

    #[test]
    fn a_big_answer_is_packed_and_comes_out_the_same() {
        let text = |n: usize| (0..n).flat_map(|i| format!("{{\"name\":\"Journal.2026-08-{i:05}.01.log\",\"n\":{}}},", i * 7919 % 1000).into_bytes()).collect::<Vec<u8>>();
        for n in [0usize, 1, 300, 5000, 60_000] {
            let b = text(n);
            let (r, sent) = over(b.clone(), |_| {});
            assert!(r == Ok(Ok(b.clone())), "{n}");
            assert!(if b.len() < PACK { sent == b.len() } else { sent * 3 < b.len() }, "{n}: {sent} of {}", b.len());
        }
        // what cannot be packed goes as it is
        let mut x = 1u64;
        let noise: Vec<u8> = (0..200_000).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect();
        assert!(over(noise.clone(), |_| {}) == (Ok(Ok(noise.clone())), noise.len()));
    }

    #[test]
    fn a_window_nobody_uses_does_not_keep_the_line_awake() {
        let (t0, mut d) = (Instant::now(), Desk::new(std::thread::current()));
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert!(!d.lively(at(0)));
        // four at once every 3 s
        for r in 0..5 { for k in 0..4 { d.heard(at(r * 3000 + k)); } assert!(d.lively(at(r * 3000 + 200)) && !d.lively(at(r * 3000 + 400))); }
        // somebody works in it: twice a second
        for r in 0..5 { d.heard(at(20_000 + r * 500)); }
        assert!(d.lively(at(22_000 + 2900)) && !d.lively(at(22_000 + 3100)));
    }

    #[test]
    fn answers_nobody_takes_do_not_pile_up() {
        let mut d = Desk::new(std::thread::current());
        for id in 0..OPEN as u32 { d.take(id, "x".into(), vec![]).unwrap().answer(Ok(Err(vec![1; MAX_ANSWER]))); }
        let held: usize = lock(&d.out).q.iter().map(|a| a.2.len()).sum();
        assert!(held <= WAITING && held >= MAX_ANSWER, "{held}");
        let mut ends = [0; 2];
        while let Some(Msg::Answer { how, .. }) = d.piece() { match how { How::Error => ends[0] += 1, How::Big => ends[1] += 1, _ => {} } }
        assert_eq!(ends, [2, 6], "each of them has an end all the same");
    }

    #[test]
    fn an_empty_piece_is_not_ours() {
        let asker = Asker::default();
        asker.up(Some(std::thread::current()));
        asker.ask("x", vec![], false, Box::new(|_| ()));
        let Some(Msg::Ask { id, .. }) = asker.next() else { panic!() };
        assert_eq!(asker.take(id, How::More, vec![1]), Ok(()));
        assert_eq!(asker.take(id, How::More, vec![]), Err(Why::Junk));
    }

    #[test]
    fn a_packed_thing_that_is_broken_or_endless_is_no_answer() {
        assert_eq!(over(vec![b'a'; 100_000], |b| { b.pop(); }).0, Err(No::Fault), "cut");
        assert_eq!(over(vec![b'a'; 100_000], |b| b.iter_mut().for_each(|x| *x = 0xff)).0, Err(No::Fault), "junk");
        let bomb = pack(&vec![0u8; MAX_ANSWER + 1]).unwrap();
        assert!(bomb.len() < 200_000 && unpack(&bomb).is_none());
        assert_eq!(unpack(&pack(&vec![0u8; MAX_ANSWER]).unwrap()).map(|b| b.len()), Some(MAX_ANSWER));
    }
}
