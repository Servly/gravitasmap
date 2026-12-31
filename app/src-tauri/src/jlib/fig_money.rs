//! Journal library, part 10: the CREDITS. What came in, what went out, and how much of it the game wrote down.
//! The truth is the game's own balance: `Credits` in every `LoadGame`, `PlayerBalance` in every `CarrierBankTransfer`. Between two such readings stand the lines with an
//! amount. What they do not explain is a row of its own (REST, "not written by the game"), with the exact amount, booked when the second reading shows it. So for any
//! stretch of time the lines and the rests together are always the change of the balance. Nothing is guessed: what kind of money a rest is, is not said, only what
//! else stands in the lines of that time (`Hint`: an operation, a delivery to a construction site: such lines have no amount).
//! Measured on 1,439 spans of real Journals: 1,029 agree to 5 credits (the game rounds), nearly all the others hold such a line. Found there and kept here:
//! - `NpcCrewPaidWage` is no cost of its own. What exploration data and combat bonds bring is written after the crew's share. Organic data, bounties and codex vouchers are
//!   written before it, and the share that then goes is another number than the line says. So the line moves nothing, the difference is in the rest.
//! - `CrimeBountyPayoff` is what was paid only when it is a fine alone. With a bounty in it, another sum is paid.
//! - Bounty, FactionKillBond and the like are claims. Their money comes with RedeemVoucher and is counted there. A transfer to the carrier is a move, no expense.
//! - What the crew takes stands in no line, but the game's own figure `NpcCrew_TotalWages` (Statistics, written after each LoadGame) counts it. Where it is known at both
//!   ends of a span (such a line, and no wage between it and the end) and its change, less the share that is already out of the exploration lines, is the rest to 5 credits, that is a kind of its own (SHARE). Else nothing is booked.
//! Each Journal is read once, newest first, the newest from where it had ended. Kept are the numbers and where the line stands, never a text. Nothing runs by itself, nothing is
//! written, the game's files are only read.
use super::dir::Lib;
use super::lines::{for_each_line_from, int_after, kind_of, str_after, ts_secs};
use super::{lock, starts_a_line, Shared};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What money can be. Its place in the list is its number. The window has a name for each (`jl.cr.k.<name>`).
pub(super) const KINDS: [&str; 28] = ["bounty", "bond", "voucher", "explore", "organic", "mission", "donation", "goods", "fuel", "repair", "ammo", "rebuy", "fines", "ships", "modules", "transport", "suits", "micro", "taxi", "crew",
    "data", "rescue", "goal", "power", "carrier", "engineer", "bank", "share"];
/// the number of what the crew took, known from the game's own Statistics
pub(super) const SHARE: u8 = KINDS.len() as u8 - 1;
/// the number of what the game did not write
pub(super) const REST: u8 = 255;
/// Journals that grew by less than this together are read at once, on the asking thread
const SMALL: u64 = 2 << 20;
/// Update 14 (29 Nov 2022) parted the galaxies: since then a game of version 3 has a balance of its own (Legacy)
const SPLIT: i64 = 1_669_680_000;
/// a line longer than this comes as its beginning alone
const LARGE: usize = 16 << 10;
/// so many points of a graph are sent as they are, of more only the last of each day
const POINTS: usize = 3000;
/// no number of the game is larger: what a broken line has beyond it cannot make a sum run over
const MOST: i64 = 1_000_000_000_000_000_000;
/// at most so many rows in one answer
const ROWS: usize = 200;

fn kind_no(name: &str) -> u8 { KINDS.iter().position(|k| *k == name).unwrap_or(0) as u8 }

/// what else stands in the lines of a span that does not add up (places in `Row::hints`)
const HINTS: usize = 7;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hint { Op, Site, Claim, Payoff, Crew, New, Unread }

#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Money(u8), Read, Login, Wealth, Coins, Merits, Wages, Cut, Tells(Hint), Who }

/// One line that matters (one with two sums, a module bought for an old one, is two of these). `at`, `len`: where the line is. Who: `a` = the numbers of id and name.
#[derive(Clone, Copy, Debug)]
struct Ev { t: i64, a: i64, at: u64, len: u32, line: u32, what: What }

#[derive(Clone, Default, Debug)]
struct Mark { at: u64, n: u32, ev: usize, realm: u8 }

const NOTHING: Ev = Ev { t: 0, a: 0, at: 0, len: 0, line: 0, what: What::Who };

/// What one Journal says. `realm`: 0 the live game, 1 a game of version 3, 2 a test version.
#[derive(Clone, Default, Debug)]
struct Facts { size: u64, mark: Mark, realm: u8, ev: Vec<Ev>, names: Vec<String> }

fn int(v: &Value, k: &str) -> i64 {
    match v.get(k) { Some(Value::Number(n)) => n.as_i64().or(n.as_f64().map(|f| f as i64)).unwrap_or(0), Some(Value::String(s)) => s.trim().parse().unwrap_or(0), _ => 0 }.clamp(-MOST, MOST)
}
fn total(i: impl Iterator<Item = i64>) -> i64 { i.fold(0, i64::saturating_add).clamp(-MOST, MOST) }
fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> { v.get(k).and_then(Value::as_array).into_iter().flatten() }

/// The sums of a line as [kind, amount], more is above nothing. Fields as the game's manual and real lines have them.
fn sums(kind: &[u8], v: &Value) -> [(&'static str, i64); 2] {
    let i = |k: &str| int(v, k);
    let one = |k: &'static str, n: i64| [(k, n), (k, 0)];
    match kind {
        b"RefuelAll" | b"RefuelPartial" => one("fuel", -i("Cost")),
        b"Repair" | b"RepairAll" => one("repair", -i("Cost")),
        b"BuyAmmo" | b"RestockVehicle" => one("ammo", -i("Cost")),
        b"Resurrect" => one("rebuy", -i("Cost")),
        b"PayFines" | b"PayBounties" | b"PayLegacyFines" => one("fines", -i("Amount")),
        b"CrimeBountyPayoff" => one("fines", if owed(v) { 0 } else { -total(list(v, "Jurisdictions").map(|j| int(j, "Fine"))) }),
        b"MarketBuy" | b"BuyDrones" => one("goods", -i("TotalCost")),
        b"MarketSell" | b"SellDrones" => one("goods", i("TotalSale")),
        b"ModuleBuy" | b"ModuleBuyAndStore" => [("modules", -i("BuyPrice")), ("modules", i("SellPrice"))],
        b"ModuleSell" | b"ModuleSellRemote" => one("modules", i("SellPrice")),
        b"ModuleStore" | b"MassModuleStore" | b"ModuleRetrieve" => one("modules", -i("Cost")),
        b"FetchRemoteModule" => one("transport", -i("TransferCost")),
        b"ShipyardTransfer" => one("transport", -i("TransferPrice")),
        b"ShipyardBuy" | b"ShipyardSwap" => [("ships", -i("ShipPrice")), ("ships", i("SellPrice"))],
        b"ShipyardSell" | b"SellShipOnRebuy" => one("ships", i("ShipPrice")),
        b"BuySuit" | b"BuyWeapon" => one("suits", -i("Price")),
        b"SellSuit" | b"SellWeapon" => one("suits", i("Price")),
        b"UpgradeSuit" | b"UpgradeWeapon" => one("suits", -i("Cost")),
        b"BuyMicroResources" => one("micro", -i("Price")),
        b"SellMicroResources" => one("micro", i("Price")),
        b"BookTaxi" | b"BookDropship" => one("taxi", -i("Cost")),
        b"CancelTaxi" | b"CancelDropship" => one("taxi", i("Refund")),
        b"CrewHire" => one("crew", -i("Cost")),
        b"BuyExplorationData" | b"BuyTradeData" => one("data", -i("Cost")),
        b"SearchAndRescue" => one("rescue", i("Reward")),
        b"CommunityGoalReward" => one("goal", i("Reward")),
        b"PowerplaySalary" => one("power", i("Amount")),
        b"PowerplayFastTrack" => one("power", -i("Cost")),
        b"CarrierBuy" => one("carrier", -i("Price")),
        b"EngineerContribution" => one("engineer", if v.get("Type").and_then(Value::as_str) == Some("Credits") { -i("Quantity") } else { 0 }),
        b"CarrierBankTransfer" => one("bank", i("Withdraw") - i("Deposit")),
        b"MultiSellExplorationData" | b"SellExplorationData" => one("explore", if v.get("TotalEarnings").is_some() { i("TotalEarnings") } else { i("BaseValue") + i("Bonus") }),
        b"SellOrganicData" => one("organic", total(list(v, "BioData").map(|b| int(b, "Value") + int(b, "Bonus")))),
        b"MissionCompleted" => [("mission", i("Reward")), ("donation", -if v.get("Donated").is_some() { i("Donated") } else { i("Donation") })],
        b"RedeemVoucher" => one(match v.get("Type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase().as_str() { "bounty" => "bounty", "combatbond" => "bond", "trade" => "goods", _ => "voucher" }, i("Amount")),
        _ => one("fuel", 0),
    }
}
/// A payoff with a bounty in it: the sum that is paid is another one than the line says.
fn owed(v: &Value) -> bool { list(v, "Jurisdictions").any(|j| int(j, "Bounty") != 0) }

/// What of an exploration sale the crew had already taken when the line was written.
fn cut(kind: &[u8], v: &Value) -> i64 {
    if !matches!(kind, b"MultiSellExplorationData" | b"SellExplorationData") || v.get("TotalEarnings").is_none() { return 0; }
    int(v, "BaseValue") + int(v, "Bonus") - int(v, "TotalEarnings")
}
/// 0 the live game, 1 a game of version 3 beside it (Legacy), 2 a test version
pub(super) fn realm_of(v: &Value, t: i64) -> u8 {
    let g = v.get("gameversion").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
    if g.contains("beta") || g.contains("alpha") { 2 } else if t >= SPLIT && matches!(g.as_bytes().first(), Some(b'1'..=b'3')) { 1 } else { 0 }
}

/// The kinds of line with an amount (`sums`). The page gets them too (mod.rs `figs`): the list under the block shows these lines
pub(super) const PAID: [&str; 55] = ["RefuelAll", "RefuelPartial", "Repair", "RepairAll", "BuyAmmo", "RestockVehicle", "Resurrect", "PayFines", "PayBounties", "PayLegacyFines", "CrimeBountyPayoff", "MarketBuy", "BuyDrones", "MarketSell", "SellDrones",
    "ModuleBuy", "ModuleBuyAndStore", "ModuleSell", "ModuleSellRemote", "ModuleStore", "MassModuleStore", "ModuleRetrieve", "FetchRemoteModule", "ShipyardTransfer", "ShipyardBuy", "ShipyardSwap", "ShipyardSell", "SellShipOnRebuy",
    "BuySuit", "BuyWeapon", "SellSuit", "SellWeapon", "UpgradeSuit", "UpgradeWeapon", "BuyMicroResources", "SellMicroResources", "BookTaxi", "BookDropship", "CancelTaxi", "CancelDropship", "CrewHire", "BuyExplorationData", "BuyTradeData",
    "SearchAndRescue", "CommunityGoalReward", "PowerplaySalary", "PowerplayFastTrack", "CarrierBuy", "CarrierBankTransfer", "EngineerContribution", "MultiSellExplorationData", "SellExplorationData", "SellOrganicData", "MissionCompleted", "RedeemVoucher"];
/// The kinds this part reads (a Journal without any is not opened).
fn read() -> impl Iterator<Item = &'static str> { PAID.iter().chain(&["LoadGame", "Commander", "Statistics", "PowerplayMerits"]).copied() }

impl Facts {
    fn name(&mut self, s: &str) -> i64 {
        if let Some(i) = self.names.iter().position(|x| x == s) { return i as i64; }
        self.names.push(s.to_string());
        self.names.len() as i64 - 1
    }

    fn take(&mut self, line: &[u8], at: u64, n: u32) {
        let Some(kind) = kind_of(line) else { return };
        let tells = |h: Hint| Some(What::Tells(h));
        let hint = match kind {
            b"ColonisationContribution" => tells(Hint::Site),
            b"ColonisationSystemClaim" => tells(Hint::Claim),
            b"NewCommander" | b"ClearSavedGame" => tells(Hint::New),
            b"GameModeChange" | b"NpcCrewPaidWage" | b"Statistics" | b"PowerplayMerits" | b"Powerplay" | b"Commander" | b"LoadGame" | b"Fileheader" => None,
            k if PAID.iter().any(|r| r.as_bytes() == k) => None,
            _ => return,
        };
        let Some(t) = str_after(line, b"\"timestamp\":\"").and_then(|t| ts_secs(t.as_bytes())) else { return };
        let mut put = |what: What, a: i64| self.ev.push(Ev { t, a, at, len: line.len() as u32, line: n, what });
        if let Some(h) = hint { put(h, 0); return; }
        // (these lines are long or many: the one number is taken out of them)
        match kind {
            b"Statistics" => {
                if let Some(x) = int_after(line, b"\"Current_Wealth\":") { put(What::Wealth, x); }
                if let Some(x) = int_after(line, b"\"MercCoins_Current\":") { put(What::Coins, x); }
                if let Some(x) = int_after(line, b"\"NpcCrew_TotalWages\":") { put(What::Wages, x); }
                return;
            }
            b"PowerplayMerits" => { if let Some(x) = int_after(line, b"\"TotalMerits\":") { put(What::Merits, x); } return; }
            // (the Powerplay of before 2024 counted votes, its merits are another thing)
            b"Powerplay" => { if let (None, Some(x)) = (int_after(line, b"\"Votes\":"), int_after(line, b"\"Merits\":")) { put(What::Merits, x); } return; }
            _ => {}
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        match kind {
            b"Fileheader" => self.realm = realm_of(&v, t),
            b"Commander" | b"LoadGame" => {
                let name = if kind == b"LoadGame" { s("Commander") } else { s("Name") };
                if name.is_empty() { return; }
                let id = if s("FID").is_empty() { name } else { s("FID") };
                let a = self.name(id) << 32 | self.name(name);
                let mut put = |what: What, a: i64| self.ev.push(Ev { t, a, at, len: line.len() as u32, line: n, what });
                put(What::Who, a);
                if kind == b"LoadGame" { put(What::Login, 0); }
                if kind == b"LoadGame" && v.get("Credits").is_some_and(Value::is_number) { put(What::Read, int(&v, "Credits")); }
            }
            b"GameModeChange" => { if s("GameMode") == "Operation" { put(What::Tells(Hint::Op), 0); } }
            b"NpcCrewPaidWage" => { if int(&v, "Amount") != 0 { put(What::Tells(Hint::Crew), 0); } }
            _ => {
                if kind == b"CrimeBountyPayoff" && owed(&v) { put(What::Tells(Hint::Payoff), 0); }
                for (k, n) in sums(kind, &v) { if n != 0 { put(What::Money(kind_no(k)), n); } }
                let c = cut(kind, &v);
                if c != 0 { put(What::Cut, c); }
                if kind == b"CarrierBankTransfer" && v.get("PlayerBalance").is_some_and(Value::is_number) { put(What::Read, int(&v, "PlayerBalance")); }
            }
        }
    }

    /// Reads the Journal from its last known line on (that one may have been half written). False: it could not be read, or the reading was stopped.
    fn read(&mut self, path: &Path, stop: &AtomicBool) -> bool {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if self.size > 0 && (len < self.size || !starts_a_line(path, self.mark.at)) { *self = Facts::default(); }
        let m = self.mark.clone();
        self.ev.truncate(m.ev);
        self.realm = m.realm;
        let (mut n, mut whole) = (m.n, true);
        let r = for_each_line_from(path, m.at, |off, line| {
            if stop.load(Ordering::Relaxed) { whole = false; return false; }
            self.mark = Mark { at: off, n, ev: self.ev.len(), realm: self.realm };
            self.take(line, off, n);
            n += 1;
            true
        });
        if let (Ok(b), true) = (&r, whole) { self.size = *b; }
        whole && r.is_ok()
    }
}

/// A line with money, or a rest (`kind` REST, and SHARE where the game's Statistics explain it: `t0` is the reading before, `hints` what else was in between). `bal`: the balance after it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Row { f: u32, line: u32, at: u64, len: u32, pub t: i64, pub kind: u8, pub n: i64, pub bal: i64, pub t0: i64, pub hints: [u32; HINTS] }

/// The money of one commander in one galaxy. `read`: the last balance the game wrote and when, `now`: the same with the lines since. `spans`: how many readings follow another
/// one, `exact`: with nothing left over, `near`: with 5 credits or less. The graphs are (time, value).
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Acc { pub id: String, pub name: String, pub realm: u8, pub first: Option<(i64, i64)>, pub read: Option<(i64, i64)>, pub now: i64, pub open: u32, pub spans: u32, pub exact: u32, pub near: u32, pub t: i64, pub login: i64,
    pub rows: Vec<Row>, pub lines: [Vec<(i64, i64)>; 4] }

#[derive(Clone, Default, PartialEq, Debug)]
struct Model { files: Vec<String>, acc: Vec<Acc>, last: usize }

impl Model {
    /// `src`: the Journals in their order. None: one that has such lines and cannot be read.
    fn fold(src: &[(&str, i64, Option<&Facts>)]) -> Model {
        let mut m = Model { files: src.iter().map(|s| s.0.to_string()).collect(), ..Default::default() };
        let mut ids: HashMap<(String, u8), usize> = HashMap::new();
        let mut ev: Vec<Vec<(u32, Ev)>> = Vec::new();
        // (the Journals of before the game wrote an id have the name alone: they belong to the one id that has this name later, if it is only one)
        let mut fid: HashMap<&str, HashSet<&str>> = HashMap::new();
        for f in src.iter().filter_map(|s| s.2) { for e in f.ev.iter().filter(|e| e.what == What::Who) { let (i, n) = pair(f, e.a); if i != n { fid.entry(n).or_default().insert(i); } } }
        let (mut who, mut holes): (Option<(String, String)>, Vec<i64>) = (None, Vec::new());
        for (i, (_, t0, f)) in src.iter().enumerate() {
            let Some(f) = f else { holes.push(*t0); continue };
            // (a later part of a Journal goes on with the commander of the part before)
            let mut a: Option<usize> = None;
            let mut account = |who: &(String, String), acc: &mut Vec<Acc>, ev: &mut Vec<Vec<(u32, Ev)>>| {
                let k = *ids.entry((who.0.clone(), f.realm)).or_insert_with(|| { acc.push(Acc { id: who.0.clone(), realm: f.realm, ..Default::default() }); ev.push(Vec::new()); acc.len() - 1 });
                acc[k].name = who.1.clone();
                k
            };
            for e in &f.ev {
                if e.what == What::Who {
                    let (mut i, n) = pair(f, e.a);
                    if i == n { if let Some(x) = fid.get(n).filter(|x| x.len() == 1).and_then(|x| x.iter().next()) { i = x; } }
                    let w = (i.to_string(), n.to_string());
                    a = Some(account(&w, &mut m.acc, &mut ev));
                    who = Some(w);
                    continue;
                }
                if a.is_none() { let Some(w) = &who else { continue }; a = Some(account(w, &mut m.acc, &mut ev)); }
                if let Some(a) = a { ev[a].push((i as u32, *e)); }
            }
        }
        for (a, mut ev) in m.acc.iter_mut().zip(ev) {
            for h in &holes { ev.push((0, Ev { t: *h, a: 0, at: 0, len: 0, line: 0, what: What::Tells(Hint::Unread) })); }
            // (in the order of time: two games at once write two Journals. Lines of the same second stay as they were written)
            ev.sort_by_key(|e| e.1.t);
            // what the game had counted for the crew at each reading: the Statistics line after it, or else before it, with no wage in between
            let (mut at, mut near) = (vec![None; ev.len()], None);
            let mut see = |i: usize, e: &Ev| match e.what { What::Wages => near = Some(e.a), What::Read => at[i] = at[i].or(near), What::Tells(Hint::Crew) => near = None, _ => {} };
            for (i, (_, e)) in ev.iter().enumerate().rev() { see(i, e); }
            see(0, &Ev { what: What::Tells(Hint::Crew), ..NOTHING });
            for (i, (_, e)) in ev.iter().enumerate() { see(i, e); }
            let (mut hints, mut wages, mut gone) = ([0u32; HINTS], None, 0i64);
            for (i, (f, e)) in ev.into_iter().enumerate() {
                let row = |kind: u8, n: i64, bal: i64, t0: i64, hints: [u32; HINTS]| Row { f, line: e.line, at: e.at, len: e.len, t: e.t, kind, n, bal, t0, hints };
                if !matches!(e.what, What::Tells(_)) { a.t = a.t.max(e.t); }
                match e.what {
                    What::Tells(h) => hints[h as usize] += 1,
                    What::Login => a.login = a.login.max(e.t),
                    What::Wages => {}
                    What::Cut => gone = gone.saturating_add(e.a),
                    What::Money(k) => { a.now = a.now.saturating_add(e.a); if a.read.is_some() { a.open += 1; } a.rows.push(row(k, e.a, a.now, 0, [0; HINTS])); }
                    What::Read => {
                        match a.read {
                            // (money before the first balance is known by its lines alone: they stay, the balance begins here)
                            None => { a.first = Some((e.t, e.a)); let d = e.a.saturating_sub(a.now); for r in &mut a.rows { r.bal = r.bal.saturating_add(d); } }
                            Some((t0, _)) => {
                                let mut rest = e.a.saturating_sub(a.now);
                                // (never a rule, never a guess: only when the game's own count says this very sum)
                                let share = match (wages, at[i]) { (Some(x), Some(y)) if hints[Hint::Unread as usize] == 0 => gone.saturating_sub(i64::saturating_sub(y, x)), _ => 0 };
                                let share = if share < -5 && rest.saturating_sub(share).unsigned_abs() <= 5 { share } else { 0 };
                                rest -= share;
                                a.spans += 1;
                                a.exact += (rest == 0) as u32;
                                a.near += (rest != 0 && rest.abs() <= 5) as u32;
                                // (the balance in a transfer stands after it: what no line said came before the line itself)
                                let own = a.rows.pop_if(|r| r.f == f && r.line == e.line);
                                let before = e.a.saturating_sub(own.as_ref().map_or(0, |r| r.n));
                                if share != 0 { a.rows.push(row(SHARE, share, before.saturating_sub(rest), t0, hints)); hints[Hint::Crew as usize] = 0; }
                                if rest != 0 { a.rows.push(row(REST, rest, before, t0, hints)); }
                                if let Some(r) = own { a.rows.push(Row { bal: e.a, ..r }); }
                            }
                        }
                        a.now = e.a;
                        a.read = Some((e.t, e.a));
                        a.open = 0;
                        (hints, wages, gone) = ([0; HINTS], at[i], 0);
                        a.lines[0].push((e.t, e.a));
                    }
                    What::Wealth => a.lines[1].push((e.t, e.a)),
                    What::Coins => a.lines[2].push((e.t, e.a)),
                    What::Merits => a.lines[3].push((e.t, e.a)),
                    What::Who => {}
                }
            }
        }
        m.acc.retain(|a| a.read.is_some());
        m.last = (0..m.acc.len()).max_by_key(|i| (m.acc[*i].login, m.acc[*i].t)).unwrap_or(0);
        m
    }
}

fn pair(f: &Facts, a: i64) -> (&str, &str) { (&f.names[(a >> 32) as usize], &f.names[(a & 0xffff_ffff) as usize]) }

#[derive(Default)]
struct Reading { stop: AtomicBool, running: AtomicBool, done: AtomicU32, of: AtomicU32, seen: AtomicU64, facts: Mutex<HashMap<String, Facts>>, bad: Mutex<HashSet<String>> }

#[derive(Default)]
pub struct Money { read: Arc<Reading>, model: Model, stamp: u64, made_of: (u64, u64, bool) }
static NEXT: AtomicU64 = AtomicU64::new(1);

fn kinds_of(lib: &Lib) -> Vec<u16> { read().filter_map(|k| lib.kinds.get(k)).filter_map(|i| u16::try_from(i).ok()).collect() }

impl Money {
    pub fn clear(&mut self) { self.read.stop.store(true, Ordering::SeqCst); *self = Money::default(); }

    /// The Journals of the directory that have such lines, newest first, and when they began. What is known of one that has left the library goes.
    fn journals(&self, lib: &Lib) -> Vec<(String, i64)> {
        let mut facts = lock(&self.read.facts);
        if facts.len() > lib.files.len() { let have: HashSet<&str> = lib.files.iter().map(|x| x.name.as_str()).collect(); facts.retain(|n, _| have.contains(n.as_str())); }
        let kinds = kinds_of(lib);
        lib.files.iter().rev().filter(|f| kinds.iter().any(|k| f.count_of(*k) > 0)).map(|f| (f.name.clone(), f.t0)).collect()
    }

    /// Adds everything up again. (A long library takes tens of milliseconds: the directory is not held meanwhile, every page needs it)
    fn settle(&mut self, files: &[(String, i64)]) {
        let (facts, bad) = (lock(&self.read.facts), lock(&self.read.bad));
        // (while older Journals are still being read the account begins with the newest unbroken run of those that are: a hole would look like money nobody wrote down)
        let mut src: Vec<(&str, i64, Option<&Facts>)> = Vec::new();
        for (name, t0) in files {
            match facts.get(name) {
                Some(x) => src.push((name, *t0, Some(x))),
                None if bad.contains(name) => src.push((name, *t0, None)),
                None => break,
            }
        }
        src.reverse();
        let new = Model::fold(&src);
        if new == self.model && self.stamp > 0 { return; }
        self.model = new;
        self.stamp = NEXT.fetch_add(1, Ordering::SeqCst);
    }
}

/// The player's clock: [[UTC second, seconds ahead of UTC from then on], ...], as the window sends it.
struct Clock(Vec<(i64, i64)>);
impl Clock {
    fn new(v: Option<&Value>) -> Clock { Clock(v.and_then(Value::as_array).into_iter().flatten().filter_map(super::ask::clock_step).collect()) }
    /// the number of the day (days since 1970) on this clock
    fn day(&self, t: i64) -> i64 { let i = self.0.partition_point(|x| x.0 <= t); (t + self.0.get(i.max(1) - 1).map_or(0, |x| x.1)).div_euclid(86_400) }
}

/// The points of a graph: all of them, or the last of each day.
fn thin(p: &[(i64, i64)], c: &Clock) -> Value {
    if p.len() <= POINTS { return json!(p); }
    json!(p.iter().enumerate().filter(|(i, x)| p.get(i + 1).is_none_or(|y| c.day(y.0) != c.day(x.0))).map(|x| x.1).collect::<Vec<_>>())
}

impl Shared {
    fn money_read(self: &Arc<Self>, r: &Arc<Reading>) {
        if r.running.load(Ordering::SeqCst) { return; }
        let todo: Vec<(String, u64)> = {
            let (lib, facts) = (lock(&self.lib), lock(&r.facts));
            let kinds = kinds_of(&lib);
            lib.files.iter().rev().filter(|f| kinds.iter().any(|k| f.count_of(*k) > 0)).filter_map(|f| match facts.get(&f.name).map(|x| x.size) { Some(s) if s == f.size => None, s => Some((f.name.clone(), f.size.saturating_sub(s.unwrap_or(0)))) }).collect()
        };
        if todo.is_empty() { return; }
        let todo: Vec<(String, u64, PathBuf)> = todo.into_iter().map(|(n, b)| { let p = self.path_of_name(&n); (n, b, p) }).collect();
        let one = |r: &Reading, name: &str, path: &Path| {
            let mut f = lock(&r.facts).get(name).cloned().unwrap_or_default();
            if f.read(path, &r.stop) { lock(&r.facts).insert(name.to_string(), f); lock(&r.bad).remove(name); }
            else if !r.stop.load(Ordering::Relaxed) && !lock(&r.bad).insert(name.to_string()) { r.done.fetch_add(1, Ordering::SeqCst); return; }   // (still not to be read: nothing new)
            r.done.fetch_add(1, Ordering::SeqCst);
            r.seen.fetch_add(1, Ordering::SeqCst);
        };
        r.done.store(0, Ordering::SeqCst);
        r.of.store(todo.len() as u32, Ordering::SeqCst);
        if todo.iter().map(|x| x.1).sum::<u64>() < SMALL { for (n, _, p) in &todo { one(r, n, p); } return; }
        r.running.store(true, Ordering::SeqCst);
        let r2 = Arc::clone(r);
        let spawned = std::thread::Builder::new().name("GRAVITAS jlib money".into()).spawn(move || {
            super::low_priority();
            let _end = crate::guard::AtEnd(|| r2.running.store(false, Ordering::SeqCst));
            for (n, _, p) in &todo { if r2.stop.load(Ordering::Relaxed) { break; } one(&r2, n, p); }
        });
        if spawned.is_err() { r.running.store(false, Ordering::SeqCst); }
    }

    /// The window's question about once a second. `stamp` = the answer it has (nothing new: only the progress is sent), `tz` its clock, `who` the id and galaxy of the commander it
    /// shows (null: who played last). A day: [number of the day, balance at its end, [kind, came in, lines, went out, lines, ...]], newest first, REST among the kinds.
    pub fn money_look(self: &Arc<Self>, a: &Value) -> Value {
        if !self.enabled.load(Ordering::SeqCst) { return json!({ "ok": false, "enabled": false }); }
        self.keep_up(true, false);
        let mut g = lock(&self.money);
        let r = Arc::clone(&g.read);
        self.money_read(&r);
        let run = r.running.load(Ordering::SeqCst);
        // (the numbers first: what comes after them is in the next answer)
        let of = (self.rev.load(Ordering::SeqCst), r.seen.load(Ordering::SeqCst), run);
        if of != g.made_of || g.stamp == 0 { let files = g.journals(&lock(&self.lib)); g.settle(&files); g.made_of = of; }
        let p = lock(&self.prog);
        let mut v = json!({ "ok": true, "enabled": true, "stamp": g.stamp, "run": run, "read": r.done.load(Ordering::SeqCst), "of": r.of.load(Ordering::SeqCst), "scanning": self.scanning.load(Ordering::SeqCst), "done": p.done, "todo": p.total,
            "days": self.days.load(Ordering::SeqCst) });
        if a.get("stamp").and_then(Value::as_u64) == Some(g.stamp) { return v; }
        let m = &g.model;
        v["who"] = m.acc.iter().map(|a| json!({ "id": a.id, "name": a.name, "realm": a.realm })).collect();
        v["bad"] = json!(lock(&r.bad).len());
        let Some((i, x)) = pick(m, a) else { return v };
        let c = Clock::new(a.get("tz"));
        let mut days: BTreeMap<i64, (i64, BTreeMap<u8, [i64; 4]>)> = BTreeMap::new();
        for r in &x.rows {
            let d = days.entry(c.day(r.t)).or_default();
            d.0 = r.bal;
            let k = d.1.entry(r.kind).or_default();
            let s = if r.n > 0 { 0 } else { 2 };
            k[s] = k[s].saturating_add(r.n);
            k[s + 1] += 1;
        }
        v["at"] = json!(i);
        v["first"] = json!(x.first);
        v["last"] = json!(x.read);
        v["now"] = json!(x.now);
        v["open"] = json!(x.open);
        v["t"] = json!(x.t);
        v["spans"] = json!([x.spans, x.exact, x.near]);
        v["list"] = days.iter().rev().map(|(d, (b, k))| json!([d, b, k.iter().flat_map(|(k, s)| [*k as i64, s[0], s[1], s[2], s[3]]).collect::<Vec<_>>()])).collect();
        v["lines"] = x.lines.iter().map(|l| thin(l, &c)).collect();
        v["kinds"] = json!(KINDS);
        v
    }

    /// The rows of the list, newest first: `day` and `kind` choose among them (null: all), `from`, `n` which of these. A row: [Journal, line, time, kind, amount, balance after it, text, 1 when only the
    /// line's beginning was sent], a rest: [Journal, line, time, REST, amount, balance, the reading before, its hints].
    pub fn money_rows(&self, a: &Value) -> Value {
        let g = lock(&self.money);
        let Some((_, x)) = pick(&g.model, a) else { return json!({ "ok": true, "stamp": g.stamp, "total": 0, "from": 0, "rows": [] }) };
        let (day, kind, c) = (a.get("day").and_then(Value::as_i64), a.get("kind").and_then(Value::as_u64), Clock::new(a.get("tz")));
        let num = |k: &str| a.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
        let (from, n) = (num("from"), num("n").min(ROWS));
        let mut total = 0;
        let mut rows: Vec<&Row> = Vec::new();
        for r in x.rows.iter().rev() {
            if kind.is_some_and(|k| k != r.kind as u64) || day.is_some_and(|d| d != c.day(r.t)) { continue; }
            if total >= from && rows.len() < n { rows.push(r); }
            total += 1;
        }
        let mut open: Option<(u32, Option<std::fs::File>)> = None;
        let out: Vec<Value> = rows.into_iter().map(|r| {
            let f = &g.model.files[r.f as usize];
            if r.kind == REST || r.kind == SHARE { return json!([f, r.line, r.t, r.kind, r.n, r.bal, r.t0, r.hints]); }
            if open.as_ref().is_none_or(|o| o.0 != r.f) { open = Some((r.f, std::fs::File::open(self.path_of_name(f)).ok())); }
            let text = open.as_mut().and_then(|o| o.1.as_mut()).and_then(|h| part(h, r.at, (r.len as usize).min(LARGE)));
            json!([f, r.line, r.t, r.kind, r.n, r.bal, text, (r.len as usize > LARGE) as u8])
        }).collect();
        json!({ "ok": true, "stamp": g.stamp, "total": total, "from": from, "rows": out })
    }
}

fn part(f: &mut std::fs::File, at: u64, n: usize) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut b = vec![0u8; n];
    f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut b)).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// The commander the window asks for, else the one who entered the game last.
fn pick<'a>(m: &'a Model, a: &Value) -> Option<(usize, &'a Acc)> {
    let w = a.get("who").and_then(Value::as_array).and_then(|w| Some((w.first()?.as_str()?, w.get(1)?.as_u64()? as u8)));
    let i = w.and_then(|(id, r)| m.acc.iter().position(|x| x.id == id && x.realm == r)).unwrap_or(m.last);
    m.acc.get(i).map(|x| (i, x))
}

pub fn look(a: &Value) -> Value { super::shared().money_look(a) }
pub fn rows(a: &Value) -> Value { super::shared().money_rows(a) }
