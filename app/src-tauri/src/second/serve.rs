//! The gaming PC's side of the questions: which thread answers what. The connection's thread only puts a question in a line and goes on, so the Journal, Status.json
//! and the signs of life never wait for an answer. A line has its threads only while it has work (and half a minute after), with Second Screen off there is none.
use super::args::{no_user, Args, User};
use super::table::{self, Kind};
use crate::g2g::ask::{No, Question};
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

struct Line { q: Mutex<(VecDeque<Question>, usize, usize)>, more: Condvar, most: usize, low: bool }
impl Line {
    const fn new(most: usize, low: bool) -> Line { Line { q: Mutex::new((VecDeque::new(), 0, 0)), more: Condvar::new(), most, low } }
    // (the questions, how many threads there are, how many of them wait)
    fn lock(&self) -> MutexGuard<'_, (VecDeque<Question>, usize, usize)> { self.q.lock().unwrap_or_else(|e| e.into_inner()) }
}
static LIGHT: Line = Line::new(1, false);
static SLOW: Line = Line::new(1, true);
static LIVE: Line = Line::new(1, false);
static NET: Line = Line::new(2, false);
const REST: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });

/// Never waits.
pub fn put(q: Question) {
    let line: &'static Line = match table::line(&q.name, &q.args) { Some(Kind::Light) => &LIGHT, Some(Kind::Slow) => &SLOW, Some(Kind::Net) => &NET, Some(Kind::Live) => &LIVE, None => return q.answer(Err(No::Refused)) };
    let mut g = line.lock();
    g.0.push_back(q);
    if g.2 >= g.0.len() || g.1 >= line.most { line.more.notify_one(); return; }
    g.1 += 1;
    drop(g);
    if std::thread::Builder::new().name("GRAVITAS answers".into()).spawn(move || work(line)).is_err() {
        let mut g = line.lock();
        g.1 -= 1;
        if g.1 == 0 { g.0.clear(); } // (each says by itself that it was not answered)
    }
}

fn work(line: &'static Line) {
    if line.low { low(); }
    crate::jlib::work_for(crate::jlib::FAR);
    let who = User::here();
    let mut g = line.lock();
    loop {
        if let Some(q) = g.0.pop_front() {
            drop(g);
            if !q.gone() { one(q, &who); }
            g = line.lock();
            continue;
        }
        g.2 += 1;
        let (g2, t) = line.more.wait_timeout(g, REST).unwrap_or_else(|e| e.into_inner());
        g = g2;
        g.2 -= 1;
        if t.timed_out() && g.0.is_empty() { g.1 -= 1; return; }
    }
}

fn one(q: Question, who: &User) {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answer(&q.name, &q.args, who)));
    q.answer(r.unwrap_or(Err(No::Fault)));
}

/// One question, one answer.
pub fn answer(name: &str, args: &[u8], who: &User) -> Result<Result<Vec<u8>, Vec<u8>>, No> {
    let a = Args::of(args).map_err(|_| No::Refused)?;
    if table::changes(name, a.may_flag("force") == Ok(Some(true))) {
        if !super::acts_on() { return Err(No::Refused); }
        done(name);
    }
    let r = table::answer(name, &a).or_else(|| super::acts::act(name, &a)).ok_or(No::Refused)?.map_err(|_| No::Refused)?;
    Ok(match r { Ok(b) => Ok(no_user(b, who)), Err(e) => Err(no_user(e, who)) })
}

/// Each action is one line in GRAVITAS's own log, its name and no value. (A slider sends many: the same one is written once a minute.)
fn done(name: &str) {
    static LAST: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if l.as_ref().is_some_and(|l| l.0 == name && l.1.elapsed() < Duration::from_secs(60)) { return; }
    *l = Some((name.to_string(), std::time::Instant::now()));
    crate::store::log(&format!("second screen: {name}"));
}

/// The game goes first: this thread works when nobody else wants the processor.
fn low() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
}
