//! Journal library, part 9a: the rows of the figures of the log (fig_log.rs), as fig_log_read.rs makes them, and how ships, pilots and missions are called.
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

// what a row is about, per block. The page knows the same numbers (jl-combat.js, jl-flight.js, jl-achieve.js)
pub(super) mod k {
    pub const BOUNTY: u8 = 1; pub const BOND: u8 = 2; pub const CAPITAL: u8 = 3; pub const PVP: u8 = 4; pub const DIED: u8 = 5; pub const SELF: u8 = 6; pub const HELD: u8 = 7; pub const ESCAPED: u8 = 8;
    pub const HOLDS: u8 = 9; pub const SRV: u8 = 10; pub const FIGHTER: u8 = 11; pub const REBUY: u8 = 12; pub const VICTIM: u8 = 13; pub const CRIME: u8 = 14; pub const PAID_BOUNTY: u8 = 15; pub const PAID_BOND: u8 = 16;
    /// (a login: a fight does not go on behind it. No row of the page)
    pub const START: u8 = 30;
    pub const JUMP: u8 = 1; pub const CARRIER: u8 = 2; pub const DOCKED: u8 = 3; pub const UNDOCKED: u8 = 4; pub const LANDED: u8 = 5; pub const LIFTED: u8 = 6; pub const REFUSED: u8 = 7; pub const CANCELLED: u8 = 8;
    pub const TIMEOUT: u8 = 9; pub const DROP: u8 = 10; pub const TAXI: u8 = 11; pub const DROPSHIP: u8 = 12; pub const DEPLOY: u8 = 13; pub const NO_TAXI: u8 = 14; pub const NO_DROPSHIP: u8 = 15;
    /// (a signal he drops at, before the line of the drop itself: `pairs` puts the two together)
    pub const SIGNAL: u8 = 20;
    pub const RANK: u8 = 1; pub const ENGINEER: u8 = 2; pub const JOIN: u8 = 3; pub const LEAVE: u8 = 4; pub const DEFECT: u8 = 5; pub const POWER: u8 = 6; pub const SHIP: u8 = 7; pub const SHIP_SOLD: u8 = 8;
    pub const REDEEMED: u8 = 9; pub const SHIP_NEW: u8 = 10; pub const SUIT: u8 = 11; pub const SUIT_UP: u8 = 12; pub const SUIT_SOLD: u8 = 13; pub const GUN: u8 = 14; pub const GUN_UP: u8 = 15; pub const GUN_SOLD: u8 = 16;
    pub const CARRIER_BUY: u8 = 17; pub const CARRIER_END: u8 = 18; pub const CARRIER_KEEP: u8 = 19; pub const CARRIER_NAME: u8 = 20; pub const CLAIM: u8 = 21; pub const CLAIM_BACK: u8 = 22; pub const BEACON: u8 = 23;
    pub const BUILT: u8 = 24; pub const SQUADRON: u8 = 25; pub const SQUADRON_SEEN: u8 = 26; pub const NEW_CMDR: u8 = 27; pub const CLEARED: u8 = 28; pub const GOAL: u8 = 29;
}
// more about a row, one bit each
pub(super) mod f {
    /// the other one is a player
    pub const PLAYER: u32 = 1;
    /// the name of the Thargoid is worked out from the reward
    pub const THARGOID: u32 = 2;
    /// what the loss cost is known (`n`)
    pub const COST: u32 = 4;
    /// he destroyed himself
    pub const SELF: u32 = 8;
    /// the game also wrote it as a crime against him
    pub const CRIME: u32 = 16;
    pub const SUBMITTED: u32 = 32;
    pub const SUCCESS: u32 = 64;
    /// the pay of a kill of a player stands in a line of its own, the row has both
    pub const PAY: u32 = 128;
    pub const TAXI: u32 = 256;
    pub const CREW: u32 = 512;
    /// a landing or a start with the pilot aboard (without it the ship came or went by itself)
    pub const PILOT: u32 = 1024;
    /// worked out from the coordinates of the two systems, the line has no distance
    pub const CALC: u32 = 2048;
    pub const POS: u32 = 4096;
    pub const RETREAT: u32 = 8192;
    /// the change was found between two lists of the game: it happened before this time
    pub const SEEN: u32 = 16384;
    /// `n` or `m` is in the line
    pub const HAS_N: u32 = 1 << 15;
    pub const HAS_M: u32 = 1 << 16;
    pub const ON_FOOT: u32 = 1 << 17;
    /// the pay of the kill of a player is a bond
    pub const BOND: u32 = 1 << 18;
    /// BoostUsed of a jump (1 to 4) stands from here on
    pub const BOOST: u32 = 20;
}

/// what he is in: his ship, an SRV or another vehicle, on foot, a taxi, the ship of another commander, a fighter
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum In { #[default] Ship, Vehicle, Foot, Taxi, Crew }

/// One row. `a` to `d`, `sys`, `place`, `ship`, `name`, `veh`, `who`: numbers in the names of its Journal, 0 = not known.
#[derive(Clone, PartialEq, Debug, Default)]
pub(super) struct Row { pub k: u8, pub mode: u8, pub line: u32, pub t: i64, pub who: u16, pub sys: u16, pub place: u16, pub ship: u16, pub name: u16, pub veh: u16, pub a: u16, pub b: u16, pub c: u16, pub d: u16, pub n: i64, pub m: i64, pub f: u32 }

/// A line about a mission. `js` = what the page shows of it, as JSON.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Mis { pub k: MisK, pub id: i64, pub line: u32, pub t: i64, pub who: u16, pub sys: u16, pub place: u16, pub js: Box<str> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum MisK { Taken, Done, Failed, GivenUp, Moved }
/// The missions the game lists at a login: [number, name, when it runs out], and 0 it is open, 1 failed, 2 done, 3 it is the Operation he is in (the game lists it like a mission).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct MisList { pub line: u32, pub t: i64, pub who: u16, pub sys: u16, pub place: u16, pub all: Vec<(i64, u16, i64, u8)> }

/// A list of the engineers or of the ranks, the game writes it at every login. `v`: [who or what, name, how far (a name), grade or rank, -1 = none].
#[derive(Clone, PartialEq, Debug)]
pub(super) struct List { pub k: ListK, pub line: u32, pub t: i64, pub who: u16, pub sys: u16, pub v: Vec<(i64, u16, u16, i32)> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum ListK { Engineers, Ranks, Squadron }

pub(super) const RANKS: [&str; 8] = ["Combat", "Trade", "Explore", "Soldier", "Exobiologist", "Empire", "Federation", "CQC"];

pub(super) fn ships() -> &'static HashMap<String, String> { static T: OnceLock<HashMap<String, String>> = OnceLock::new(); T.get_or_init(|| crate::live::ship_names().into_iter().map(|(a, b)| (a.to_lowercase(), b)).collect()) }

/// A ship, a suit or a vehicle by the id of the Journal, as the game shows it. A sign @ in front = the page has the words for it.
pub(super) fn ship_name(id: &str, loc: &str) -> String {
    let l = id.to_lowercase();
    if l.is_empty() { return String::new(); }
    if l.contains("suitai") { return "@foot".into(); }
    for (s, n) in [("flightsuit", "Flight Suit"), ("utilitysuit", "Maverick Suit"), ("explorationsuit", "Artemis Suit"), ("tacticalsuit", "Dominator Suit")] { if l.starts_with(s) { return n.into(); } }
    if let Some(n) = ships().get(&l) { return n.clone(); }
    if l.starts_with("scout") { return "@scout".into(); }
    if l.starts_with("thargon") || l.starts_with("thargoid") || l.starts_with("unknown") { return "@thargoid".into(); }
    if !loc.is_empty() && !loc.starts_with('$') { return loc.to_string(); }
    plain(id)
}

/// $ShipName_Military_Empire; and the like: the words of an id nobody has a text for.
pub(super) fn plain(id: &str) -> String {
    let t = id.trim_start_matches('$').trim_start_matches("POIScene_").split([';', ':']).next().unwrap_or("").trim_end_matches("_name").trim_end_matches("_Name").replace('_', " ");
    let mut c = t.trim().chars();
    match c.next() { Some(x) => x.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

/// The name of a pilot, a station or a faction as a reader knows it, and whether the game marks him as a player.
pub(super) fn name_of(raw: &str, loc: &str) -> (String, bool) {
    if let Some(n) = raw.strip_prefix("Cmdr ").or_else(|| raw.strip_prefix("CMDR ")) { return (n.to_string(), true); }
    if !raw.starts_with('$') { return (raw.to_string(), false); }
    let player = raw.starts_with("$cmdr_");
    if !loc.is_empty() && !loc.starts_with('$') { return (name_of(loc, "").0, player); }
    if let Some((_, n)) = raw.split_once("#name=") { return (n.trim_end_matches(';').to_string(), player); }
    // ($ShipName_General; Quarrelsome Fear: the ship of a wanted captain has a name)
    match raw.split_once(';') { Some((_, n)) if !n.trim().is_empty() => (n.trim().to_string(), player), _ => (plain(raw), player) }
}

pub(super) fn num(v: &Value) -> Option<i64> { v.as_i64().or_else(|| v.as_f64().filter(|x| x.is_finite()).map(|x| x.round() as i64)).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())) }
pub(super) fn milli(x: f64, k: f64) -> i64 { if x.is_finite() { (x * k).round() as i64 } else { 0 } }

/// ("$faction_none;": the line has no faction)
pub(super) fn faction(s: &str) -> String { if s.eq_ignore_ascii_case("faction none") { String::new() } else { s.to_string() } }
pub(super) fn class_of(id: &str) -> Option<i64> { id.to_lowercase().rsplit_once("_class").and_then(|(_, n)| n.parse().ok()) }
/// (Mission_OnFoot_Salvage_MB_name: only when the game has no text for it)
pub(super) fn mission_name(loc: &str, raw: &str) -> String {
    if !loc.is_empty() && !loc.starts_with('$') { return loc.to_string(); }
    let l = raw.to_lowercase();
    if l.starts_with("mission_") { let t = &raw[8..]; let t = t.strip_suffix("_name").unwrap_or(t); return plain(t); }
    plain(raw)
}
