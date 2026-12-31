//! Journal library, part 9b: what the figures of the log (fig_log.rs) take from one Journal: its fights, missions, flights and achievements, read in one go.
//! Kept are small rows of numbers and the few names they need. A row says what the line says and what was known at that moment: the system and the place (the station he
//! was docked at, the body, the signal he dropped at), and the ship he flew. What the Journal does not say stays empty (0), nothing is guessed: a game that starts on foot
//! has no word about the ship until the next `Loadout`.
#[path = "fig_log_take.rs"]
mod take;

use super::row::*;
use crate::jlib::lines::{for_each_line_from, kind_of, ts_secs};
use crate::jlib::starts_a_line;
use serde::Deserialize;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use take::Js;

/// The kinds of line behind the rows of each block. The page gets them too (mod.rs `figs`): the list under a block shows these lines
pub(super) const COMBAT: &[&str] = &["Bounty", "FactionKillBond", "CapShipBond", "PVPKill", "Died", "SelfDestruct", "Interdicted", "EscapeInterdiction", "Interdiction", "SRVDestroyed", "FighterDestroyed", "Resurrect", "CrimeVictim", "CommitCrime", "RedeemVoucher"];
pub(super) const MISSIONS: &[&str] = &["MissionAccepted", "MissionCompleted", "MissionFailed", "MissionAbandoned", "MissionRedirected"];
pub(super) const FLIGHT: &[&str] = &["FSDJump", "CarrierJump", "Docked", "Undocked", "SupercruiseExit", "SupercruiseDestinationDrop", "Touchdown", "Liftoff", "DockingDenied", "DockingCancelled", "DockingTimeout",
    "BookTaxi", "BookDropship", "CancelTaxi", "CancelDropship", "DropshipDeploy"];
pub(super) const REACHED: &[&str] = &["Promotion", "EngineerProgress", "PowerplayJoin", "PowerplayLeave", "PowerplayDefect", "PowerplayRank", "ShipyardBuy", "ShipyardSell", "ShipyardNew", "SellShipOnRebuy", "ShipRedeemed", "ShipyardRedeem",
    "BuySuit", "UpgradeSuit", "SellSuit", "BuyWeapon", "UpgradeWeapon", "SellWeapon", "CarrierBuy", "CarrierDecommission", "CarrierCancelDecommission", "CarrierNameChange", "ColonisationSystemClaim", "ColonisationSystemClaimRelease",
    "ColonisationBeaconDeployed", "CompleteConstruction", "SquadronCreated", "JoinedSquadron", "LeftSquadron", "KickedFromSquadron", "DisbandedSquadron", "AppliedToSquadron", "InvitedToSquadron", "SquadronPromotion", "SquadronDemotion",
    "WonATrophyForSquadron", "NewCommander", "ClearSavedGame", "CommunityGoalReward"];
/// The lists the game writes at every login. A block compares them to see what no line told, the page does not list them: thousands of equal lines would bury the others
pub(super) const LOGIN: &[&str] = &["LoadGame", "Commander", "Location", "Missions", "Rank", "SquadronStartup"];
/// the kinds a Journal must have one of to be read: every line that is a row or a list, and every login
pub(super) fn kinds() -> impl Iterator<Item = &'static str> { LOGIN.iter().chain(COMBAT).chain(MISSIONS).chain(FLIGHT).chain(REACHED).copied() }
/// Update 14 (29 Nov 2022) parted the galaxies: since then a game of version 3 is a galaxy of its own, Legacy (the same rule: fig_money.rs)
const SPLIT: i64 = 1_669_680_000;

/// Where a Journal stands: small enough to be remembered before every line, so that the last one can be read again when it was half written.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct St { who: u16, sys: u16, place: u16, docked: bool, signal: bool, ship: u16, name: u16, id: i64, mode: In, veh: u16, suit: u16, op: bool, pos: Option<[f64; 3]> }

#[derive(Clone, Default, Debug)]
struct Mark { at: u64, n: u32, st: St, realm: u8, len: [usize; 7] }

/// What one Journal says.
#[derive(Clone, Default, Debug)]
pub(super) struct Facts {
    pub size: u64, mark: Mark, st: St, realm: u8, /// the commanders who played in it (numbers of `names`)
    pub whos: Vec<u16>, ids: HashMap<String, u16>, pub names: Vec<String>, ships: Vec<(i64, u16, u16)>, seeded: bool,
    pub combat: Vec<Row>, pub flight: Vec<Row>, pub got: Vec<Row>, pub mis: Vec<Mis>, pub lists: Vec<MisList>, pub login: Vec<List>, pub places: Vec<(i64, u16)>,
}

/// The long lines (a system with all its factions) are not taken apart as a whole, only these fields.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Big<'a> {
    #[serde(borrow, rename = "timestamp")] ts: Cow<'a, str>, #[serde(borrow, rename = "StarSystem")] sys: Cow<'a, str>, #[serde(rename = "SystemAddress")] addr: i64, #[serde(rename = "StarPos")] pos: Option<[f64; 3]>,
    #[serde(borrow, rename = "Body")] body: Cow<'a, str>, #[serde(borrow, rename = "StationName")] station: Cow<'a, str>, #[serde(borrow, rename = "StationName_Localised")] station_l: Cow<'a, str>, #[serde(borrow, rename = "StationType")] kind: Cow<'a, str>,
    #[serde(rename = "Docked")] docked: bool, #[serde(rename = "Taxi")] taxi: bool, #[serde(rename = "Multicrew")] crew: bool, #[serde(rename = "OnFoot")] foot: bool, #[serde(rename = "InSRV")] srv: bool,
    #[serde(rename = "JumpDist")] dist: Option<f64>, #[serde(rename = "FuelUsed")] fuel: Option<f64>, #[serde(rename = "BoostUsed")] boost: Option<f64>,
    #[serde(borrow, rename = "Ship")] ship: Cow<'a, str>, #[serde(rename = "ShipID")] id: Option<i64>, #[serde(borrow, rename = "ShipName")] name: Cow<'a, str>,
}

impl Facts {
    pub(super) fn id(&mut self, s: &str) -> u16 {
        if s.is_empty() { return 0; }
        if let Some(i) = self.ids.get(s) { return *i; }
        if self.names.len() >= u16::MAX as usize { return 0; }
        self.names.push(s.to_string());
        let i = (self.names.len() - 1) as u16;
        self.ids.insert(s.to_string(), i);
        i
    }
    fn row(&self, k: u8, line: u32, t: i64) -> Row {
        let s = &self.st;
        let own = matches!(s.mode, In::Ship | In::Vehicle);
        Row { k, mode: s.mode as u8, line, t, who: s.who, sys: s.sys, place: s.place, ship: if own { s.ship } else { 0 }, name: if own { s.name } else { 0 }, veh: match s.mode { In::Vehicle => s.veh, In::Foot => s.suit, _ => 0 }, ..Default::default() }
    }
    /// a row about a flight: the taxi and the ship of another commander say so themselves
    fn flown(&self, k: u8, line: u32, t: i64, taxi: bool, crew: bool) -> Row {
        let s = &self.st;
        let own = !taxi && !crew;
        Row { mode: if taxi { In::Taxi } else if crew { In::Crew } else { In::Ship } as u8, ship: if own { s.ship } else { 0 }, name: if own { s.name } else { 0 }, veh: 0, f: if taxi { f::TAXI } else { 0 } | if crew { f::CREW } else { 0 }, ..self.row(k, line, t) }
    }
    fn board(&mut self, id: i64) {
        self.st.mode = In::Ship;
        if id < 0 || id == self.st.id { return; }
        (self.st.id, self.st.ship, self.st.name) = match self.ships.iter().rev().find(|x| x.0 == id) { Some(x) => *x, None => (id, 0, 0) };
    }

    fn big(&mut self, kind: &[u8], line: &[u8], n: u32) -> Option<()> {
        let b: Big = serde_json::from_slice(line).ok()?;
        let t = ts_secs(b.ts.as_bytes())?;
        if kind == b"Loadout" {
            let (s, nm) = (self.id(&ship_name(&b.ship, "")), self.id(b.name.trim()));
            if s > 0 { (self.st.ship, self.st.name, self.st.id) = (s, nm, b.id.unwrap_or(-1)); self.ships.push((self.st.id, s, nm)); }
            return Some(());
        }
        let (was, from) = (self.st, self.st.sys);
        let sys = self.id(&b.sys);
        if sys > 0 { self.st.sys = sys; if b.addr != 0 && self.places.last().map(|p| p.0) != Some(b.addr) { self.places.push((b.addr, sys)); } }
        if b.pos.is_some() { self.st.pos = b.pos; }
        let station = self.id(&name_of(&b.station, &b.station_l).0);
        match kind {
            b"Location" => {
                self.st.docked = b.docked; self.st.signal = false;
                self.st.place = if station > 0 { station } else { self.id(&b.body) };
                self.st.mode = if b.foot { In::Foot } else if b.taxi { In::Taxi } else if b.crew { In::Crew } else if b.srv { In::Vehicle } else if was.mode == In::Taxi || was.mode == In::Crew { In::Ship } else { was.mode };
            }
            b"FSDJump" => {
                (self.st.docked, self.st.place, self.st.signal) = (false, 0, false);
                let mut r = self.flown(k::JUMP, n, t, b.taxi, b.crew);
                r.a = from;
                if let Some(d) = b.dist { r.n = milli(d, 1000.0); r.f |= f::HAS_N; }
                if let Some(d) = b.fuel { r.m = milli(d, 1000.0); r.f |= f::HAS_M; }
                r.f |= (b.boost.unwrap_or(0.0).clamp(0.0, 9.0) as u32) << f::BOOST;
                self.flight.push(r);
            }
            b"CarrierJump" => {
                (self.st.docked, self.st.place, self.st.signal) = (b.docked, if station > 0 { station } else if was.docked { was.place } else { 0 }, false);
                let mut r = self.flown(k::CARRIER, n, t, b.taxi, b.crew);
                r.a = from;
                if b.foot { r.f |= f::ON_FOOT; r.mode = In::Foot as u8; (r.ship, r.name) = (0, 0); }
                // (the line has no distance, but the place of both systems: he was aboard, so the carrier came from where he was)
                if let (Some(p), Some(q)) = (was.pos, b.pos) { r.n = milli(((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt(), 1000.0); r.f |= f::HAS_N | f::CALC; }
                self.flight.push(r);
            }
            _ => {   // Docked
                // (the carrier he dropped at was called "[ABC] NAME X1X-1XX" there, here it is only its number)
                let long = self.names[was.place as usize].clone();
                self.st.docked = true;
                self.st.place = if was.signal && !b.station.is_empty() && long.len() > b.station.len() && long.ends_with(b.station.as_ref()) { was.place } else { station };
                self.st.signal = false;
                let mut r = self.flown(k::DOCKED, n, t, b.taxi, b.crew);
                r.b = self.id(&b.kind);
                self.flight.push(r);
            }
        }
        Some(())
    }

    fn take(&mut self, line: &[u8], n: u32) -> Option<()> {
        let kind = kind_of(line)?;
        match kind {
            b"FSDJump" | b"Location" | b"CarrierJump" | b"Docked" | b"Loadout" => return self.big(kind, line, n),
            b"Fileheader" | b"LoadGame" | b"Commander" | b"QuitACrew" | b"GameModeChange" | b"ShipyardSwap" | b"ShipyardNew" | b"SetUserShipName" | b"Embark" | b"Disembark" | b"LaunchSRV" | b"LaunchVessel" | b"LaunchFighter" | b"DockSRV" | b"DockVessel" | b"DockFighter" | b"VehicleSwitch" | b"SuitLoadout" | b"SwitchSuitLoadout"
            | b"Undocked" | b"SupercruiseEntry" | b"SupercruiseExit" | b"SupercruiseDestinationDrop" | b"ApproachBody" | b"LeaveBody" | b"ApproachSettlement" | b"Touchdown" | b"Liftoff" | b"DockingDenied" | b"DockingCancelled" | b"DockingTimeout" | b"BookTaxi" | b"BookDropship" | b"CancelTaxi" | b"CancelDropship" | b"DropshipDeploy"
            | b"Bounty" | b"FactionKillBond" | b"CapShipBond" | b"PVPKill" | b"Died" | b"SelfDestruct" | b"Interdicted" | b"EscapeInterdiction" | b"Interdiction" | b"SRVDestroyed" | b"FighterDestroyed" | b"Resurrect" | b"CrimeVictim" | b"CommitCrime" | b"RedeemVoucher"
            | b"MissionAccepted" | b"MissionCompleted" | b"MissionFailed" | b"MissionAbandoned" | b"MissionRedirected" | b"Missions"
            | b"Promotion" | b"Rank" | b"EngineerProgress" | b"PowerplayJoin" | b"PowerplayLeave" | b"PowerplayDefect" | b"PowerplayRank" | b"ShipyardBuy" | b"ShipyardSell" | b"SellShipOnRebuy" | b"ShipRedeemed" | b"ShipyardRedeem" | b"BuySuit" | b"UpgradeSuit" | b"SellSuit" | b"BuyWeapon" | b"UpgradeWeapon" | b"SellWeapon"
            | b"CarrierBuy" | b"CarrierDecommission" | b"CarrierCancelDecommission" | b"CarrierNameChange" | b"ColonisationSystemClaim" | b"ColonisationSystemClaimRelease" | b"ColonisationBeaconDeployed" | b"CompleteConstruction" | b"SquadronStartup" | b"SquadronCreated" | b"JoinedSquadron" | b"LeftSquadron" | b"KickedFromSquadron" | b"DisbandedSquadron"
            | b"AppliedToSquadron" | b"InvitedToSquadron" | b"SquadronPromotion" | b"SquadronDemotion" | b"WonATrophyForSquadron" | b"NewCommander" | b"ClearSavedGame" | b"CommunityGoalReward" => {}
            _ => return None,
        }
        let v: Value = serde_json::from_slice(line).ok()?;
        let j = Js(&v);
        let t = ts_secs(j.s("timestamp").as_bytes())?;
        let (taxi, crew) = (j.b("Taxi"), j.b("Multicrew"));
        if kind.starts_with(b"Mission") { return self.mission(kind, &j, n, t); }
        match kind {
            // 0 the live game, 1 Legacy, 2 a test version
            b"Fileheader" => { let g = j.s("gameversion").to_ascii_lowercase(); self.realm = if g.contains("beta") || g.contains("alpha") { 2 } else if t >= SPLIT && matches!(g.as_bytes().first(), Some(b'1'..=b'3')) { 1 } else { 0 }; }
            // (back in his own game: where that is no line has said yet. The game also writes this line at every login, with an empty name)
            b"QuitACrew" => if self.st.mode == In::Crew { self.st = St { mode: In::Ship, sys: 0, place: 0, docked: false, signal: false, pos: None, ..self.st }; },
            b"Commander" | b"LoadGame" => {
                let nm = if kind == b"LoadGame" { j.s("Commander") } else { j.s("Name") };
                if nm.is_empty() { return None; }
                let who = self.id(&format!("{}\u{1}{nm}\u{1}{}", j.s("FID"), self.realm));
                if !self.whos.contains(&who) { self.whos.push(who); }
                self.st = St { who, id: -1, op: self.st.op, ..St::default() };
                self.combat.push(self.row(k::START, n, t));
                if kind == b"LoadGame" {
                    let (raw, sh) = (j.s("Ship").to_lowercase(), j.ship("Ship"));
                    let sh = self.id(&sh);
                    if raw.contains("suit") { (self.st.mode, self.st.suit) = (In::Foot, sh); }
                    // (an SRV has no tank of its own in this line, every ship has one)
                    else if sh > 0 && j.i("FuelCapacity") == Some(0) { (self.st.mode, self.st.veh) = (In::Vehicle, sh); }
                    else if sh > 0 { let nm = self.id(j.s("ShipName").trim()); (self.st.ship, self.st.name, self.st.id) = (sh, nm, j.i("ShipID").unwrap_or(-1)); self.ships.push((self.st.id, sh, nm)); }
                }
            }
            b"GameModeChange" => self.st.op = j.s("GameMode") == "Operation",
            b"ShipyardSwap" | b"ShipyardNew" => {
                let (sh, id) = (self.id(&j.ship("ShipType")), j.i(if kind == b"ShipyardNew" { "NewShipID" } else { "ShipID" }).unwrap_or(-1));
                if kind == b"ShipyardNew" { let mut r = self.row(k::SHIP_NEW, n, t); r.a = sh; self.got.push(r); }
                let nm = self.ships.iter().rev().find(|x| x.0 == id && x.1 == sh).map_or(0, |x| x.2);
                (self.st.ship, self.st.name, self.st.id) = (sh, nm, id);
                self.ships.push((id, sh, nm));
            }
            b"SetUserShipName" => { let nm = self.id(j.s("UserShipName").trim()); let id = j.i("ShipID").unwrap_or(-1); if id == self.st.id { self.st.name = nm; self.ships.push((id, self.st.ship, nm)); } }
            b"Embark" => { self.aboard(&j); if taxi { self.st.mode = In::Taxi; } else if crew { self.st.mode = In::Crew; } else if j.b("SRV") { self.st.mode = In::Vehicle; } else { self.board(j.i("ID").unwrap_or(-1)); } }
            b"Disembark" => { self.aboard(&j); self.st.mode = In::Foot; }
            b"LaunchSRV" | b"LaunchVessel" | b"LaunchFighter" => if j.b("PlayerControlled") { self.st.mode = In::Vehicle; let nm = match kind { b"LaunchSRV" => j.ship("SRVType"), b"LaunchVessel" => j.ship("VesselType"), _ => "@fighter".into() }; self.st.veh = self.id(&nm); },
            b"DockSRV" | b"DockVessel" | b"DockFighter" => if self.st.mode == In::Vehicle { self.st.mode = In::Ship; },
            b"VehicleSwitch" => { if j.s("To") == "Mothership" { self.st.mode = In::Ship; } else { self.st.mode = In::Vehicle; self.st.veh = self.id("@fighter"); } }
            b"SuitLoadout" | b"SwitchSuitLoadout" => self.st.suit = self.id(&j.ship("SuitName")),
            b"Undocked" => { let mut r = self.flown(k::UNDOCKED, n, t, taxi, crew); let nm = self.id(&j.name("StationName").0); if !(self.st.docked && self.st.place > 0) { r.place = nm; self.st.place = nm; } r.b = self.id(j.s("StationType")); self.flight.push(r); self.st.docked = false; }
            b"SupercruiseEntry" | b"LeaveBody" => { if !j.s("StarSystem").is_empty() { self.st.sys = self.id(j.s("StarSystem")); } if !self.st.docked { self.st.place = 0; } self.st.signal = false; }
            b"ApproachBody" => { self.st.place = self.id(j.s("Body")); }
            b"ApproachSettlement" => { self.st.place = self.id(&j.name("Name").0); }
            b"SupercruiseDestinationDrop" => { let mut r = self.row(k::SIGNAL, n, t); r.a = self.id(&j.name("Type").0); r.m = j.i("Threat").unwrap_or(0) + 1; self.st.place = r.a; self.st.signal = true; self.flight.push(r); }
            b"SupercruiseExit" => {
                self.st.sys = self.id(j.s("StarSystem")); let body = self.id(j.s("Body")); let mut r = self.flown(k::DROP, n, t, taxi, crew); r.place = body; self.flight.push(r);
                if !self.st.signal { self.st.place = body; }
            }
            b"Touchdown" | b"Liftoff" => {
                if !j.s("StarSystem").is_empty() { self.st.sys = self.id(j.s("StarSystem")); }
                let (body, near) = (self.id(j.s("Body")), self.id(&j.name("NearestDestination").0));
                let mut r = self.flown(if kind == b"Touchdown" { k::LANDED } else { k::LIFTED }, n, t, taxi, crew);
                (r.place, r.a) = (body, near);
                if j.b("PlayerControlled") { r.f |= f::PILOT; }
                if let (Some(a), Some(o)) = (v.get("Latitude").and_then(Value::as_f64), v.get("Longitude").and_then(Value::as_f64)) { (r.n, r.m) = (milli(a, 1e6), milli(o, 1e6)); r.f |= f::POS; }
                self.flight.push(r);
                if kind == b"Touchdown" && j.b("PlayerControlled") { self.st.place = if near > 0 { near } else { body }; }
            }
            b"DockingDenied" | b"DockingCancelled" | b"DockingTimeout" => {
                let mut r = self.flown(match kind { b"DockingDenied" => k::REFUSED, b"DockingCancelled" => k::CANCELLED, _ => k::TIMEOUT }, n, t, false, false);
                if matches!(self.st.mode, In::Taxi | In::Crew) { (r.ship, r.name, r.mode) = (0, 0, self.st.mode as u8); }
                r.place = self.id(&j.name("StationName").0); r.b = self.id(j.s("StationType")); r.d = self.id(j.s("Reason")); self.flight.push(r);
            }
            b"BookTaxi" | b"BookDropship" | b"CancelTaxi" | b"CancelDropship" => {
                let mut r = self.row(match kind { b"BookTaxi" => k::TAXI, b"BookDropship" => k::DROPSHIP, b"CancelTaxi" => k::NO_TAXI, _ => k::NO_DROPSHIP }, n, t);
                (r.ship, r.name, r.veh, r.mode) = (0, 0, 0, In::Taxi as u8);
                r.a = self.id(j.s("DestinationSystem")); r.c = self.id(&j.name("DestinationLocation").0);
                if let Some(c) = j.i("Cost").or(j.i("Refund")) { r.n = c; r.f |= f::HAS_N; }
                if j.b("Retreat") { r.f |= f::RETREAT; }
                self.flight.push(r);
            }
            b"DropshipDeploy" => { self.st.sys = self.id(j.s("StarSystem")); let body = self.id(j.s("Body")); let mut r = self.row(k::DEPLOY, n, t); (r.ship, r.name, r.veh, r.mode) = (0, 0, 0, In::Taxi as u8); r.place = body; self.flight.push(r); self.st.mode = In::Foot; if self.st.place == 0 { self.st.place = body; } }
            b"Promotion" | b"Rank" => {
                let all: Vec<(i64, i32)> = RANKS.iter().enumerate().filter_map(|(i, x)| j.i(x).map(|n| (i as i64, n as i32))).collect();
                if kind == b"Promotion" { for (i, x) in all { let mut r = self.row(k::RANK, n, t); r.a = self.id(RANKS[i as usize]); (r.n, r.m) = (x as i64, i); self.got.push(r); } }
                else { self.list(ListK::Ranks, n, t, all.into_iter().map(|(i, x)| (i, 0, 0, x)).collect()); }
            }
            b"EngineerProgress" => {
                let one = |s: &mut Self, e: &Value| { let e = Js(e); (e.i("EngineerID").unwrap_or(-1), s.id(e.s("Engineer")), s.id(e.s("Progress")), e.i("Rank").unwrap_or(-1) as i32) };
                if let Some(a) = v.get("Engineers").and_then(Value::as_array) { let l = a.iter().map(|e| one(self, e)).collect(); self.list(ListK::Engineers, n, t, l); }
                else { let x = one(self, &v); let mut r = self.row(k::ENGINEER, n, t); (r.a, r.d, r.n, r.m) = (x.1, x.2, x.3 as i64, x.0); self.got.push(r); }
            }
            b"SquadronStartup" => { let (nm, rk) = (self.id(j.s("SquadronName")), self.id(j.s("CurrentRankName"))); self.list(ListK::Squadron, n, t, vec![(j.i("SquadronID").unwrap_or(0), nm, rk, j.i("CurrentRank").unwrap_or(-1) as i32)]); }
            b"Bounty" | b"FactionKillBond" | b"CapShipBond" | b"PVPKill" | b"Died" | b"SelfDestruct" | b"Interdicted" | b"EscapeInterdiction" | b"Interdiction" | b"SRVDestroyed" | b"FighterDestroyed" | b"Resurrect" | b"CrimeVictim" | b"CommitCrime" | b"RedeemVoucher" => return self.fight(kind, line, &j, n, t),
            _ => return self.gained(kind, &j, n, t),
        }
        Some(())
    }

    /// Boarding or leaving the ship inside a station: the line names the station. After a login on foot no Docked line did.
    fn aboard(&mut self, j: &Js) {
        if j.b("OnStation") && !j.s("StationName").is_empty() { self.st.place = self.id(&j.name("StationName").0); self.st.docked = true; self.st.signal = false; }
    }

    /// who plays at the end of this Journal, as `id\u{1}name\u{1}galaxy` (no id: a Journal of before 2019)
    pub(super) fn me(&self) -> &str { self.names.get(self.st.who as usize).map(String::as_str).unwrap_or("") }
    /// How many rows of each sort stand before the last line, which may be read again.
    pub(super) fn sure(&self) -> [usize; 7] { self.mark.len }

    pub(super) fn lens(&self) -> [usize; 7] { [self.combat.len(), self.flight.len(), self.got.len(), self.mis.len(), self.lists.len(), self.login.len(), self.ships.len()] }

    /// Reads the Journal from its last known line on. `before`: the part of the same session before this one. False: it could not be read, or the reading was stopped.
    pub(super) fn read(&mut self, path: &Path, stop: &AtomicBool, before: Option<&Facts>) -> bool {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if self.size > 0 && (len < self.size || !starts_a_line(path, self.mark.at)) { *self = Facts::default(); }
        if self.names.is_empty() { self.names.push(String::new()); }
        if !self.seeded { self.seeded = true; self.mark.st.id = -1; if let Some(b) = before { self.seed(b); } }
        let m = self.mark.clone();
        let l = m.len;
        self.combat.truncate(l[0]); self.flight.truncate(l[1]); self.got.truncate(l[2]); self.mis.truncate(l[3]); self.lists.truncate(l[4]); self.login.truncate(l[5]); self.ships.truncate(l[6]);
        (self.st, self.realm) = (m.st, m.realm);
        let (mut n, mut whole) = (m.n, true);
        let r = for_each_line_from(path, m.at, |off, line| {
            if stop.load(Ordering::Relaxed) { whole = false; return false; }
            self.mark = Mark { at: off, n, st: self.st, realm: self.realm, len: self.lens() };
            let _ = self.take(line, n);
            n += 1;
            true
        });
        if let (Ok(b), true) = (&r, whole) { self.size = *b; }
        whole && r.is_ok()
    }

    /// A session of more than 500,000 lines goes on in a second Journal, which does not say again who plays, where and in what.
    fn seed(&mut self, b: &Facts) {
        let s = b.st;
        let mut to = |i: u16| self.id(b.names.get(i as usize).map(String::as_str).unwrap_or(""));
        let x = St { who: to(s.who), sys: to(s.sys), place: to(s.place), ship: to(s.ship), name: to(s.name), veh: to(s.veh), suit: to(s.suit), ..s };
        let ships: Vec<_> = b.ships.iter().map(|x| (x.0, to(x.1), to(x.2))).collect();
        self.ships = ships;
        if x.who > 0 { self.whos.push(x.who); }
        (self.mark.st, self.mark.realm) = (x, b.realm);
        self.mark.len[6] = self.ships.len();
    }
}
