//! A panic in one of the app's threads must never be silent or final. The panic hook writes it into gravitas.log (thread, place, message), and
//! `keep_running` starts a thread's work again after a short pause instead of letting that feature die for the rest of the session
//! (the overlay windows, the map, the update check). A loop that panics again and again is slowed down, so it can never eat the CPU.
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

/// Writes every panic of every thread into gravitas.log. Called once at start.
pub fn install_panic_log() {
    std::panic::set_hook(Box::new(|info| {
        let t = std::thread::current();
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        crate::store::log(&format!("PANIC in thread '{}' at {}: {}", t.name().unwrap_or("?"), place, msg.chars().take(300).collect::<String>()));
    }));
}

/// Runs `f` (a thread's whole work). If it panics, it is run again after a pause: 1 s the first times, up to 30 s when it keeps failing.
/// It returns when `f` returns normally.
pub fn keep_running(name: &str, f: impl Fn()) {
    let mut fails = 0u32;
    loop {
        let started = Instant::now();
        match catch_unwind(AssertUnwindSafe(&f)) {
            Ok(()) => return,
            Err(_) => {
                // (a run that lasted a minute was healthy: the next failure starts the count again)
                fails = if started.elapsed() > Duration::from_secs(60) { 1 } else { fails + 1 };
                let wait = Duration::from_secs((1u64 << (fails.min(6) - 1)).min(30));
                crate::store::log(&format!("thread '{name}' stopped by a panic: starting it again in {} s (failure {fails})", wait.as_secs()));
                std::thread::sleep(wait);
            }
        }
    }
}

/// What a reader's thread does at its end, also when a panic ends it: a flag "running" that stays set would say "reading" for the rest of the session. After a panic
/// it waits first, because the page asks a few times a second and would start the same reading, and the same panic, again at once. For threads of our own only.
pub struct AtEnd<F: Fn()>(pub F);
const AFTER_PANIC: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 10_000 });
impl<F: Fn()> Drop for AtEnd<F> {
    fn drop(&mut self) {
        if std::thread::panicking() { std::thread::sleep(AFTER_PANIC); }
        (self.0)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn a_thread_that_panics_is_started_again_and_a_normal_end_stops() {
        let n = AtomicU32::new(0);
        std::panic::set_hook(Box::new(|_| {})); // (quiet in the test output)
        keep_running("test", || {
            if n.fetch_add(1, Ordering::SeqCst) < 2 { panic!("boom"); }
        });
        let _ = std::panic::take_hook();
        assert_eq!(n.load(Ordering::SeqCst), 3, "two panics, then a clean run");
    }

    #[test]
    fn the_end_of_a_thread_is_done_after_a_panic_too() {
        static RUNS: AtomicU32 = AtomicU32::new(0);
        for ill in [false, true] {
            RUNS.store(1, Ordering::SeqCst);
            let t = Instant::now();
            let r = std::thread::spawn(move || { let _end = AtEnd(|| RUNS.store(0, Ordering::SeqCst)); if ill { panic!("made up: a thread that panics"); } }).join();
            assert_eq!((r.is_err(), RUNS.load(Ordering::SeqCst), t.elapsed() >= AFTER_PANIC), (ill, 0, ill));
        }
    }
}
