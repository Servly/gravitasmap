//! Journal library, part 9d: how a line about a fight, a mission or something reached becomes a row (fig_log_read.rs reads the Journal and knows where he is and in what).
use super::Facts;
use crate::jlib::fig_log::row::*;
use crate::jlib::ask::kill_name;
use crate::jlib::lines::ts_secs;
use serde_json::{json, Value};

/// One line, taken apart.
pub(super) struct Js<'a>(pub &'a Value);
impl Js<'_> {
    pub fn s(&self, k: &str) -> &str { self.0.get(k).and_then(Value::as_str).unwrap_or("") }
    /// (a number, also one written as text: Donation is "450000" and Donated is 450000)
    pub fn i(&self, k: &str) -> Option<i64> { num(self.0.get(k)?) }
    pub fn b(&self, k: &str) -> bool { self.0.get(k).and_then(Value::as_bool).unwrap_or(false) }
    pub fn loc(&self, k: &str) -> &str { self.0.get(format!("{k}_Localised")).and_then(Value::as_str).unwrap_or("") }
    pub fn name(&self, k: &str) -> (String, bool) { name_of(self.s(k), self.loc(k)) }
    pub fn ship(&self, k: &str) -> String { ship_name(self.s(k), self.loc(k)) }
}

impl Facts {
    pub(super) fn list(&mut self, k: ListK, line: u32, t: i64, v: Vec<(i64, u16, u16, i32)>) {
        // (the same list again in the same Journal says nothing new)
        if self.login.iter().rev().find(|x| x.k == k).is_some_and(|x| x.v == v && x.who == self.st.who) { return; }
        self.login.push(List { k, line, t, who: self.st.who, sys: self.st.sys, v });
    }

    pub(super) fn fight(&mut self, kind: &[u8], line: &[u8], j: &Js, n: u32, t: i64) -> Option<()> {
        let mut r = self.row(0, n, t);
        let mark = |r: &mut Row, p: bool| if p { r.f |= f::PLAYER; };
        let rank = |j: &Js| j.i("CombatRank").map_or(0, |x| x + 1);
        match kind {
            b"Bounty" => {
                let (nm, p) = j.name("PilotName"); mark(&mut r, p);
                (r.k, r.a, r.b, r.c) = (k::BOUNTY, self.id(&nm), self.id(&j.ship("Target")), self.id(&faction(&j.name("VictimFaction").0)));
                r.n = j.i("TotalReward").or(j.i("Reward")).unwrap_or(0); r.m = j.i("SharedWithOthers").unwrap_or(0);
            }
            b"FactionKillBond" | b"CapShipBond" => {
                (r.k, r.c, r.d) = (if kind == b"CapShipBond" { k::CAPITAL } else { k::BOND }, self.id(&j.name("VictimFaction").0), self.id(&j.name("AwardingFaction").0));
                r.n = j.i("Reward").unwrap_or(0);
                if let Some(x) = kill_name(line) { r.a = self.id(x); r.f |= f::THARGOID; }
            }
            b"PVPKill" => { (r.k, r.a, r.m) = (k::PVP, self.id(&j.name("Victim").0), rank(j)); r.f |= f::PLAYER; }
            b"Died" => {
                r.k = k::DIED;
                if let Some(a) = j.0.get("Killers").and_then(Value::as_array) {
                    let mut names = Vec::new();
                    for x in a { let x = Js(x); let (nm, p) = x.name("Name"); mark(&mut r, p); names.push(if p { format!("\u{2}{nm}") } else { nm }); }   // (a wing can have both: each player is marked)
                    r.m = a.len() as i64;
                    r.a = self.id(&names.join(", "));
                    if let Some(x) = a.first() { let x = Js(x); r.b = self.id(&x.ship("Ship")); r.c = self.id(x.s("Rank")); }
                } else { let (nm, p) = j.name("KillerName"); mark(&mut r, p); (r.a, r.b, r.c) = (self.id(&nm), self.id(&j.ship("KillerShip")), self.id(j.s("KillerRank"))); }
            }
            b"SelfDestruct" => r.k = k::SELF,
            b"Interdicted" | b"EscapeInterdiction" | b"Interdiction" => {
                let (nm, p) = j.name(if kind == b"Interdiction" { "Interdicted" } else { "Interdictor" });
                r.k = match kind { b"Interdicted" => k::HELD, b"EscapeInterdiction" => k::ESCAPED, _ => k::HOLDS };
                mark(&mut r, p || j.b("IsPlayer"));
                r.a = self.id(if nm.is_empty() && j.b("IsThargoid") { "@thargoid" } else { &nm }); r.c = self.id(&j.name("Faction").0); r.d = self.id(j.s("Power")); r.m = rank(j);
                if j.b("Submitted") { r.f |= f::SUBMITTED; } if j.b("Success") { r.f |= f::SUCCESS; }
            }
            b"SRVDestroyed" | b"FighterDestroyed" => { r.k = if kind == b"SRVDestroyed" { k::SRV } else { k::FIGHTER }; r.b = self.id(&if kind == b"SRVDestroyed" { j.ship("SRVType") } else { "@fighter".into() }); if self.st.mode == In::Vehicle { self.st.mode = In::Ship; } }
            b"Resurrect" => {
                (r.k, r.n, r.d) = (k::REBUY, j.i("Cost").unwrap_or(0), self.id(j.s("Option"))); r.f |= f::COST;
                // (after a death on foot he stands in a hospital. Where he is the next line says)
                self.st.mode = if j.s("Option") == "recover" { In::Foot } else { In::Ship }; self.st.place = 0; self.st.docked = false;
            }
            b"CrimeVictim" | b"CommitCrime" => {
                let (nm, p) = j.name(if kind == b"CrimeVictim" { "Offender" } else { "Victim" }); mark(&mut r, p);
                (r.k, r.a, r.d) = (if kind == b"CrimeVictim" { k::VICTIM } else { k::CRIME }, self.id(&nm), self.id(j.s("CrimeType")));
                let (mut b, mut fine, mut fac) = (j.i("Bounty").unwrap_or(0), j.i("Fine").unwrap_or(0), j.name("Faction").0);
                for x in j.0.get("Jurisdictions").and_then(Value::as_array).into_iter().flatten() { let x = Js(x); b += x.i("Bounty").unwrap_or(0); fine += x.i("Fine").unwrap_or(0); if fac.is_empty() { fac = x.name("Name").0; } }
                (r.n, r.m, r.c) = (b, fine, self.id(&fac));
            }
            _ => {
                r.k = match j.s("Type") { "bounty" => k::PAID_BOUNTY, "CombatBond" => k::PAID_BOND, _ => return None };
                r.n = j.i("Amount").unwrap_or(0);
                let a = j.0.get("Factions").and_then(Value::as_array);
                let mut nm: Vec<String> = a.into_iter().flatten().map(|x| Js(x).name("Faction").0).filter(|x| !x.is_empty()).collect();
                if nm.is_empty() && !j.s("Faction").is_empty() { nm.push(j.name("Faction").0); }
                r.c = self.id(&nm.join(", "));
                r.m = j.0.get("BrokerPercentage").and_then(Value::as_f64).map_or(0, |x| milli(x, 100.0));
            }
        }
        self.combat.push(r);
        Some(())
    }

    pub(super) fn gained(&mut self, kind: &[u8], j: &Js, n: u32, t: i64) -> Option<()> {
        let mut r = self.row(0, n, t);
        let price = |r: &mut Row, x: Option<i64>| if let Some(x) = x { r.n = x; r.f |= f::HAS_N; };
        match kind {
            b"PowerplayJoin" | b"PowerplayLeave" | b"PowerplayRank" => { r.k = match kind { b"PowerplayJoin" => k::JOIN, b"PowerplayLeave" => k::LEAVE, _ => k::POWER }; r.a = self.id(j.s("Power")); price(&mut r, j.i("Rank")); }
            b"PowerplayDefect" => { r.k = k::DEFECT; r.a = self.id(j.s("ToPower")); r.b = self.id(j.s("FromPower")); }
            b"ShipyardBuy" => { r.k = k::SHIP; r.a = self.id(&j.ship("ShipType")); price(&mut r, j.i("ShipPrice")); if !j.s("SellOldShip").is_empty() { r.b = self.id(&j.ship("SellOldShip")); if let Some(x) = j.i("SellPrice") { r.m = x; r.f |= f::HAS_M; } } }
            b"ShipyardSell" | b"SellShipOnRebuy" => { r.k = k::SHIP_SOLD; r.a = self.id(&j.ship("ShipType")); price(&mut r, j.i("ShipPrice")); r.b = self.id(j.s("System")); }
            b"ShipRedeemed" | b"ShipyardRedeem" => { r.k = k::REDEEMED; r.a = self.id(&j.ship("ShipType")); }
            b"BuySuit" | b"UpgradeSuit" | b"SellSuit" => { r.k = match kind { b"BuySuit" => k::SUIT, b"UpgradeSuit" => k::SUIT_UP, _ => k::SUIT_SOLD }; r.a = self.id(&j.ship("Name")); price(&mut r, j.i("Price").or(j.i("Cost"))); r.m = j.i("Class").or_else(|| class_of(j.s("Name"))).unwrap_or(0); }
            b"BuyWeapon" | b"UpgradeWeapon" | b"SellWeapon" => { r.k = match kind { b"BuyWeapon" => k::GUN, b"UpgradeWeapon" => k::GUN_UP, _ => k::GUN_SOLD }; let nm = if j.loc("Name").is_empty() { j.s("Name") } else { j.loc("Name") }; r.a = self.id(&name_of(nm, "").0); price(&mut r, j.i("Price").or(j.i("Cost"))); r.m = j.i("Class").unwrap_or(0); }
            b"CarrierBuy" => { r.k = k::CARRIER_BUY; r.a = self.id(j.s("Callsign")); r.b = self.id(j.s("CarrierType")); r.c = self.id(j.s("Location")); price(&mut r, j.i("Price")); }
            b"CarrierDecommission" | b"CarrierCancelDecommission" => { r.k = if kind == b"CarrierDecommission" { k::CARRIER_END } else { k::CARRIER_KEEP }; r.b = self.id(j.s("CarrierType")); price(&mut r, j.i("ScrapRefund")); }
            b"CarrierNameChange" => { r.k = k::CARRIER_NAME; r.a = self.id(j.s("Name")); r.b = self.id(j.s("Callsign")); }
            b"ColonisationSystemClaim" | b"ColonisationSystemClaimRelease" => { r.k = if kind == b"ColonisationSystemClaim" { k::CLAIM } else { k::CLAIM_BACK }; r.a = self.id(j.s("StarSystem")); }
            b"ColonisationBeaconDeployed" => r.k = k::BEACON,
            b"CompleteConstruction" => r.k = k::BUILT,
            b"NewCommander" => r.k = k::NEW_CMDR,
            b"ClearSavedGame" => r.k = k::CLEARED,
            b"CommunityGoalReward" => { r.k = k::GOAL; r.a = self.id(j.s("Name")); price(&mut r, j.i("Reward")); }
            _ => { r.k = k::SQUADRON; r.a = self.id(j.s("SquadronName")); r.d = self.id(std::str::from_utf8(kind).unwrap_or("")); let old = j.s("OldRankName"); let new = j.s("NewRankName"); r.b = self.id(new); r.c = self.id(old); r.n = j.i("OldRank").unwrap_or(-1); r.m = j.i("NewRank").unwrap_or(-1); }
        }
        self.got.push(r);
        Some(())
    }

    pub(super) fn mission(&mut self, kind: &[u8], j: &Js, n: u32, t: i64) -> Option<()> {
        if kind == b"Missions" {
            let mut all = Vec::new();
            for (what, key) in [(0u8, "Active"), (1, "Failed"), (2, "Complete")] { for m in j.0.get(key).and_then(Value::as_array).into_iter().flatten() { let m = Js(m); if let Some(id) = m.i("MissionID") { let l = if m.s("LocalisedName").is_empty() { m.loc("Name") } else { m.s("LocalisedName") }; let nm = self.id(&mission_name(l, m.s("Name"))); all.push((id, nm, m.i("Expires").unwrap_or(0), if self.st.op && what == 0 && !m.s("Name").to_lowercase().starts_with("mission_") { 3 } else { what })); } } }
            self.lists.push(MisList { line: n, t, who: self.st.who, sys: self.st.sys, place: self.st.place, all });
            return Some(());
        }
        let k = match kind { b"MissionAccepted" => MisK::Taken, b"MissionCompleted" => MisK::Done, b"MissionFailed" => MisK::Failed, b"MissionAbandoned" => MisK::GivenUp, b"MissionRedirected" => MisK::Moved, _ => return None };
        let id = j.i("MissionID")?;
        let mut o = serde_json::Map::new();
        o.insert("name".into(), json!(mission_name(j.s("LocalisedName"), j.s("Name"))));
        let mut put = |key: &str, v: String| if !v.is_empty() { o.insert(key.into(), json!(v)); };
        put("fac", j.name("Faction").0); put("tfac", j.name("TargetFaction").0);
        let to = if k == MisK::Moved { ["NewDestinationSystem", "NewDestinationStation", "NewDestinationSettlement"] } else { ["DestinationSystem", "DestinationStation", "DestinationSettlement"] };
        put("sys", j.s(to[0]).into()); put("st", { let a = j.name(to[1]).0; if a.is_empty() { j.name(to[2]).0 } else { a } });
        put("good", j.name("Commodity").0); put("target", { let a = j.name("Target").0; if a.is_empty() { j.name("TargetType").0 } else { a } });
        put("pass", j.name("PassengerType").0);
        put("inf", j.s("Influence").into()); put("rep", j.s("Reputation").into());
        for (key, f) in [("count", "Count"), ("kills", "KillCount"), ("npass", "PassengerCount"), ("pay", "Reward"), ("don", "Donation"), ("gave", "Donated"), ("fine", "Fine")] { if let Some(x) = j.i(f) { o.insert(key.into(), json!(x)); } }
        if let Some(x) = ts_secs(j.s("Expiry").as_bytes()) { o.insert("end".into(), json!(x)); }
        if j.b("Wing") { o.insert("wing".into(), json!(1)); }
        // what it brought to whom: [faction, influence ("+++", "-"), the system's address, reputation]
        let sign = |trend: &str, x: &str| if x.is_empty() || x == "None" { String::new() } else if trend.starts_with("Down") { x.replace('+', "-") } else { x.to_string() };
        if let Some(a) = j.0.get("FactionEffects").and_then(Value::as_array) {
            let l: Vec<Value> = a.iter().map(Js).map(|x| {
                let inf: Vec<Value> = x.0.get("Influence").and_then(Value::as_array).into_iter().flatten().map(Js).map(|i| json!([sign(i.s("Trend"), i.s("Influence")), i.i("SystemAddress").unwrap_or(0)])).filter(|i| i[0] != "").collect();
                json!([x.name("Faction").0, inf, sign(x.s("ReputationTrend"), x.s("Reputation"))])
            }).filter(|x| x[0] != "" || x[1].as_array().is_some_and(|i| !i.is_empty()) || x[2] != "").collect();
            if !l.is_empty() { o.insert("fx".into(), Value::Array(l)); }
        }
        let goods: Vec<Value> = ["CommodityReward", "MaterialsReward"].iter().filter_map(|x| j.0.get(*x).and_then(Value::as_array)).flatten().map(Js).map(|x| json!([x.i("Count").unwrap_or(0), x.name("Name").0])).collect();
        if !goods.is_empty() { o.insert("got".into(), Value::Array(goods)); }
        let permits: Vec<Value> = j.0.get("PermitsAwarded").and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(|s| json!(s)).or_else(|| x.get("Name").cloned())).collect();
        if !permits.is_empty() { o.insert("permit".into(), Value::Array(permits)); }
        self.mis.push(Mis { k, id, line: n, t, who: self.st.who, sys: self.st.sys, place: if self.st.docked || self.st.mode == In::Foot { self.st.place } else { 0 }, js: Value::Object(o).to_string().into() });
        Some(())
    }
}
