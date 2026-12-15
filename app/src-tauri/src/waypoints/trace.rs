//! WAYPOINTS' own clock: how long a position takes from the game's write to the picture on the screen. OFF unless GRAVITAS_WP_TRACE is set in the
//! environment (never in a Store build), and then it only writes TIMES to gravitas.log, 25 writes at a time: no position, no place, no name.
//!   gap  = time between two writes of Status.json by the game (its own rhythm: nothing GRAVITAS does can be faster than this)
//!   age  = how old the file was when GRAVITAS read it (the wait for the next look, 15 ms at most while a place is guided)
//!   lag  = from the read to the windows being updated on the screen (reading, model, painting, handing the picture to Windows)
//! The three numbers say where any delay is: in the game, in the waiting, or in GRAVITAS's own work.
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::devenv::var_os("GRAVITAS_WP_TRACE").is_some_and(|v| v != "0"))
}

#[derive(Default)]
struct T {
    last_write: Option<SystemTime>,
    pending: Option<Instant>,
    gap: Vec<f64>,
    age: Vec<f64>,
    lag: Vec<f64>,
}
static T: Mutex<Option<T>> = Mutex::new(None);

fn ms(d: Duration) -> f64 { d.as_secs_f64() * 1000.0 }

/// Status.json was read and its file time (when the game wrote it) was `written`.
pub fn read(written: SystemTime) {
    if !on() { return; }
    let Ok(mut g) = T.lock() else { return };
    let t = g.get_or_insert_with(T::default);
    t.age.push(SystemTime::now().duration_since(written).map(ms).unwrap_or(0.0));
    if let Some(prev) = t.last_write { if let Ok(d) = written.duration_since(prev) { t.gap.push(ms(d)); } }
    t.last_write = Some(written);
    t.pending = Some(Instant::now());
}

/// The windows were just updated on the screen (the end of a live-loop step).
pub fn shown() {
    if !on() { return; }
    let Ok(mut g) = T.lock() else { return };
    let Some(t) = g.as_mut() else { return };
    let Some(t0) = t.pending.take() else { return };
    t.lag.push(ms(t0.elapsed()));
    if t.lag.len() >= 25 {
        let line = format!("wp trace, 25 writes (ms, least / middle / most): gap {}, age {}, lag {}", sum(&mut t.gap), sum(&mut t.age), sum(&mut t.lag));
        t.gap.clear(); t.age.clear(); t.lag.clear();
        drop(g);
        crate::store::log(&line);
    }
}

fn sum(v: &mut [f64]) -> String {
    if v.is_empty() { return "-".into(); }
    v.sort_by(|a, b| a.total_cmp(b));
    format!("{:.0} / {:.0} / {:.0}", v[0], v[v.len() / 2], v[v.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_says_least_middle_most_and_survives_nothing() {
        assert_eq!(sum(&mut []), "-");
        assert_eq!(sum(&mut [30.0, 10.0, 20.0]), "10 / 20 / 30");
        assert_eq!(sum(&mut [5.0]), "5 / 5 / 5");
    }
}
