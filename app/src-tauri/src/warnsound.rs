//! Local Instance's warning sound: it plays with "You are not alone" (lookout.rs), also while the game is behind another window.
//! The sounds are WAV files built into the program (build.rs, sounds/, not in the public repository). A build without them has no sound and
//! the app hides these settings.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

include!(concat!(env!("OUT_DIR"), "/sounds.rs"));

/// the sound a new player hears (Burak, 17 Dec 2026)
pub const DEFAULT_PICK: &str = "boom_signal";
pub const DEFAULT_VOLUME: u8 = 70;

/// the names in the list (names of sounds: the same in every language)
const NAMES: &[(&str, &str)] = &[
    ("biodynamic", "Biodynamic"), ("sci_tech", "Sci-Tech"), ("deep_brass", "Deep Brass"), ("dramatic_trailer", "Dramatic Trailer"), ("long_braam", "Long Braam"),
    ("short_braam", "Braam"), ("deep_drama", "Deep Dramatic"), ("boom_signal", "Boom Signal 2"), ("horror", "Horror Braam"), ("horror_2", "Horror Braam 3"),
];

pub static ON: AtomicBool = AtomicBool::new(true);
static VOLUME: AtomicU8 = AtomicU8::new(DEFAULT_VOLUME);
static PICK: Mutex<String> = Mutex::new(String::new());
/// what is playing: Windows reads this memory while the sound runs, so it is stopped before it is replaced
static PLAYING: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// (tests only count the rings, nothing is played)
#[cfg(test)]
pub static RUNG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The chosen sound's id: the player's, else the default one, else the first there is ("" with no sounds).
pub fn pick() -> &'static str {
    let want = PICK.lock().map(|p| p.clone()).unwrap_or_default();
    let have = |id: &str| SOUNDS.iter().find(|s| s.0 == id).map(|s| s.0);
    have(&want).or_else(|| have(DEFAULT_PICK)).or_else(|| SOUNDS.first().map(|s| s.0)).unwrap_or("")
}

pub fn set_pick(id: &str) {
    if let Ok(mut p) = PICK.lock() { *p = id.to_string(); }
}

/// 0 to 100 (%)
pub fn volume() -> u8 { VOLUME.load(Relaxed) }
pub fn set_volume(v: u64) { VOLUME.store(v.min(100) as u8, Relaxed); }

/// What the page shows: on or off, the chosen one, the volume, and the list (empty = a build without sounds).
pub fn info() -> serde_json::Value {
    let list: Vec<serde_json::Value> = SOUNDS.iter().map(|(id, _)| serde_json::json!([id, NAMES.iter().find(|n| n.0 == *id).map_or(*id, |n| n.1)])).collect();
    serde_json::json!({ "on": ON.load(Relaxed), "pick": pick(), "volume": volume(), "list": list })
}

/// Somebody came into the empty instance: the sound, if it is on.
pub fn ring() {
    if !ON.load(Relaxed) { return; }
    #[cfg(test)]
    RUNG.fetch_add(1, Relaxed);
    #[cfg(not(test))]
    play();
}

/// The WAV with its samples scaled. The steps follow the ear (the square of the percentage: 50 sounds about half as loud). None = silent, or not
/// a WAV with 16-bit samples.
fn scaled(wav: &[u8], percent: u8) -> Option<Vec<u8>> {
    if percent == 0 || wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" { return None; }
    let gain = (f32::from(percent.min(100)) / 100.0).powi(2);
    let mut out = wav.to_vec();
    let mut i = 12;
    while i + 8 <= out.len() {
        let len = u32::from_le_bytes(out[i + 4..i + 8].try_into().ok()?) as usize;
        if &out[i..i + 4] == b"data" {
            let end = (i + 8).saturating_add(len).min(out.len());
            for s in out[i + 8..end].chunks_exact_mut(2) {
                let v = (f32::from(i16::from_le_bytes([s[0], s[1]])) * gain).round() as i16;
                s.copy_from_slice(&v.to_le_bytes());
            }
            return Some(out);
        }
        i = i.checked_add(8 + len + (len & 1))?;
    }
    None
}

/// Plays the chosen sound at the chosen volume (the warning, and the page's Test button). A sound still running is cut off.
pub fn play() {
    let id = pick();
    let Some((_, wav)) = SOUNDS.iter().find(|s| s.0 == id) else { return };
    let Ok(mut held) = PLAYING.lock() else { return };
    stop_sound();
    let Some(buf) = scaled(wav, volume()) else { held.clear(); return };
    *held = buf;
    // (a sound that does not start leaves a line in the log, so a player's report can tell)
    if !start_sound(&held) { crate::store::log(&format!("warning sound: Windows did not play {id}")); }
}

#[cfg(windows)]
fn stop_sound() {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_FLAGS};
    unsafe { let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0)); }
}

#[cfg(windows)]
fn start_sound(wav: &[u8]) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    // (SND_MEMORY: the pointer is the WAV itself, not a name. It stays in PLAYING until the next stop.)
    unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT).as_bool() }
}

#[cfg(not(windows))]
fn stop_sound() {}
#[cfg(not(windows))]
fn start_sound(_wav: &[u8]) -> bool { false }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_sound_is_a_wav_that_scales() {
        for (id, wav) in SOUNDS {
            assert!(NAMES.iter().any(|n| n.0 == *id), "no name for {id}");
            let full = scaled(wav, 100).unwrap_or_else(|| panic!("{id} is not a 16-bit WAV"));
            assert_eq!(full.as_slice(), *wav, "100 % leaves {id} as it is");
            let loudest = |w: &[u8]| w[44..].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap_or(0);
            let half = scaled(wav, 50).unwrap();
            let (a, b) = (f64::from(loudest(wav)), f64::from(loudest(&half)));
            assert!((b / a - 0.25).abs() < 0.01, "{id}: 50 % is a quarter of the height, got {}", b / a);
            assert!(scaled(wav, 0).is_none(), "0 % plays nothing");
        }
    }

    /// Windows takes our WAVs from memory. By hand (it needs a sound device): the default one at 1 %, too quiet to hear.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn windows_plays_every_sound() {
        use windows::core::PCWSTR;
        use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
        for (id, wav) in SOUNDS.iter().filter(|s| s.0 == DEFAULT_PICK) {
            let quiet = scaled(wav, 1).unwrap();
            let t = std::time::Instant::now();
            let ok = unsafe { PlaySoundW(PCWSTR(quiet.as_ptr().cast()), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT).as_bool() };
            println!("{id}: {ok}, {:.1} s", t.elapsed().as_secs_f64());
            assert!(ok, "{id} did not play");
        }
        // and the app's own way: it starts, and a second call cuts the first one off
        set_volume(1);
        assert!(start_sound(&scaled(SOUNDS[0].1, 1).unwrap()));
        stop_sound();
    }

    #[test]
    fn the_default_is_one_of_the_sounds_and_a_wrong_name_falls_back_to_it() {
        if SOUNDS.is_empty() { return; } // (a public clone has no sounds)
        assert!(SOUNDS.iter().any(|s| s.0 == DEFAULT_PICK));
        set_pick("no such sound");
        assert_eq!(pick(), DEFAULT_PICK);
        set_pick("horror");
        assert_eq!(pick(), "horror");
        set_pick("");
        assert_eq!(pick(), DEFAULT_PICK);
    }
}
