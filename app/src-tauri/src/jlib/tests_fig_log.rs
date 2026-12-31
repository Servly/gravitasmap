//! Tests of the figures of the log (fig_log.rs). Every name and number here is made up.
#[path = "tests_fig_log2.rs"]
mod repaired;

use crate::jlib::Shared;
use super::row::k;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const J1: &str = "Journal.2026-11-02T180000.01.log";
const J2: &str = "Journal.2026-11-03T180000.01.log";

fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("gv-jlib-figlog-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
/// One line: `day`, `sec` = the time, the rest its fields.
fn l(day: u32, sec: u32, ev: &str, more: &str) -> String { format!("{{ \"timestamp\":\"2026-11-{day:02}T{:02}:{:02}:{:02}Z\", \"event\":\"{ev}\"{}{more} }}\r\n", 18 + sec / 3600, sec / 60 % 60, sec % 60, if more.is_empty() { "" } else { ", " }) }
fn start(day: u32, who: &str) -> String {
    l(day, 0, "Commander", &format!("\"FID\":\"F{who}\", \"Name\":\"{who}\"")) + &l(day, 1, "LoadGame", &format!("\"FID\":\"F{who}\", \"Commander\":\"{who}\", \"Ship\":\"Cutter\", \"ShipID\":7, \"ShipName\":\"Grey Owl\", \"FuelCapacity\":64.0, \"GameMode\":\"Open\""))
        + &l(day, 2, "Location", "\"Docked\":true, \"StationName\":\"Port One\", \"StationType\":\"Orbis\", \"StarSystem\":\"Alpha\", \"SystemAddress\":1, \"StarPos\":[0.0,0.0,0.0]")
}
struct Seen { gen: u64, seq: u64, g: Vec<(String, Vec<String>, Vec<Value>)>, last: Value }
/// everything one block gives, as the page collects it
fn all(sh: &Arc<Shared>, block: &str) -> Seen {
    let s = more(sh, block, Seen { gen: 0, seq: 0, g: vec![], last: Value::Null });
    // (every row stands on a line of a kind the page lists under the block, or on a list of a login: with a kind missing there the page would lack lines the block counts)
    let kinds = sh.dir_json(None, false)["figs"][if block == "reached" { "achievements" } else { block }].clone();
    for (name, _, rows) in &s.g {
        let Ok(text) = fs::read_to_string(sh.path_of_name(name)) else { continue };
        let lines: Vec<&str> = text.lines().collect();
        for r in rows {
            let Some(line) = (if block == "missions" { r["l"].as_u64() } else { r[2].as_u64() }).and_then(|n| lines.get(n as usize)) else { continue };
            let v: Value = serde_json::from_str(line).unwrap_or(Value::Null);
            assert!(v["event"].is_null() || kinds.as_array().unwrap().contains(&v["event"]) || super::read::LOGIN.iter().any(|k| v["event"] == *k), "{block} has a row of {} that its list does not", v["event"]);
        }
    }
    s
}
fn more(sh: &Arc<Shared>, block: &str, mut s: Seen) -> Seen {
    let t = Instant::now();
    loop {
        let r = sh.figlog_look(&json!({ "block": block, "since": s.seq, "gen": s.gen }));
        assert_eq!(r["ok"], true, "{r}");
        if r["gen"].as_u64().unwrap() != s.gen { s.g.clear(); }
        (s.gen, s.seq) = (r["gen"].as_u64().unwrap(), r["seq"].as_u64().unwrap());
        for x in serde_json::from_str::<Vec<Value>>(r["g"].as_str().unwrap()).unwrap() {
            let name = x[0].as_str().unwrap().to_string();
            s.g.retain(|y| y.0 != name);
            s.g.push((name, x[2].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect(), x[3].as_array().unwrap().clone()));
        }
        let end = r["more"] == false && r["run"] == false && r["scanning"] == false;
        s.last = r;
        if end { s.g.sort_by(|a, b| a.0.cmp(&b.0)); return s; }
        assert!(t.elapsed() < Duration::from_secs(60), "{}", s.last);
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn lib(d: &Path) -> Arc<Shared> { let sh = Shared::new(Some(d.to_path_buf())); sh.look(); sh }
/// a row with its names: [what, line, a, b, c, d, n, m, bits, ship, its name, suit or vehicle, system, place]
fn plain(s: &Seen) -> Vec<Value> {
    s.g.iter().flat_map(|(_, n, r)| r.iter().map(move |r| { let nm = |i: usize| n[r[i].as_u64().unwrap() as usize].clone(); json!([r[0], r[2], nm(10), nm(11), nm(12), nm(13), r[14], r[15], r[16], nm(7), nm(8), nm(9), nm(5), nm(6)]) })).collect()
}
fn of(v: &[Value], k: u8) -> Vec<Value> { v.iter().filter(|r| r[0] == k).cloned().collect() }

#[test]
fn figlog_one_fight_is_one_row() {
    let d = tmp("fights");
    let mut s = start(2, "TESTER");                                                                                                                                     // lines 0 to 2
    s += &l(2, 10, "Undocked", "\"StationName\":\"Port One\", \"StationType\":\"Orbis\", \"Taxi\":false, \"Multicrew\":false");
    // a player killed: two lines, one row, with the pay
    s += &l(2, 20, "Bounty", "\"Rewards\":[ { \"Faction\":\"Blue\", \"Reward\":5000 } ], \"PilotName\":\"$cmdr_decorate:#name=RIVAL ONE;\", \"PilotName_Localised\":\"CMDR RIVAL ONE\", \"Target\":\"anaconda\", \"TotalReward\":5000, \"VictimFaction\":\"$faction_none;\"");
    s += &l(2, 20, "PVPKill", "\"Victim\":\"RIVAL ONE\", \"CombatRank\":3");
    // the same player again, a minute later: another fight, without pay
    s += &l(2, 90, "PVPKill", "\"Victim\":\"RIVAL ONE\", \"CombatRank\":3");
    // interdicted by a player: a crime against him, and he gave in. Then killed: a crime again, and the rebuy
    s += &l(2, 100, "CrimeVictim", "\"Offender\":\"RIVAL TWO\", \"CrimeType\":\"interdiction\", \"Bounty\":1000");
    s += &l(2, 110, "Interdicted", "\"Submitted\":true, \"Interdictor\":\"RIVAL TWO\", \"IsPlayer\":true, \"CombatRank\":8");
    s += &l(2, 119, "CrimeVictim", "\"Offender\":\"RIVAL TWO\", \"CrimeType\":\"murder\", \"Bounty\":7000");
    s += &l(2, 120, "Died", "\"KillerName\":\"Cmdr RIVAL TWO\", \"KillerShip\":\"python_nx\", \"KillerRank\":\"Elite\"");
    s += &l(2, 130, "Resurrect", "\"Option\":\"rebuy\", \"Cost\":123456, \"Bankrupt\":false");
    // a death the game names nobody for, no rebuy yet
    s += &l(2, 200, "Died", "");
    // killed by a wing
    s += &l(2, 300, "Died", "\"Killers\":[ { \"Name\":\"Cmdr RIVAL ONE\", \"Ship\":\"vulture\", \"Rank\":\"Master\" }, { \"Name\":\"Cmdr RIVAL TWO\", \"Ship\":\"python\", \"Rank\":\"Elite\" } ]");
    // the button, thought better of (no loss), and later the button that was meant
    s += &l(2, 400, "SelfDestruct", "");
    s += &l(2, 600, "SelfDestruct", "");
    s += &l(2, 608, "Died", "");
    // a Thargoid by its reward, a bond, both paid out
    s += &l(2, 700, "FactionKillBond", "\"Reward\":8000000, \"AwardingFaction\":\"Pilots\", \"AwardingFaction_Localised\":\"Pilots\", \"VictimFaction\":\"$faction_Thargoid;\", \"VictimFaction_Localised\":\"Thargoids\"");
    s += &l(2, 710, "FactionKillBond", "\"Reward\":40000, \"AwardingFaction\":\"Blue\", \"VictimFaction\":\"Red\"");
    s += &l(2, 800, "RedeemVoucher", "\"Type\":\"CombatBond\", \"Amount\":8040000, \"Faction\":\"\"");
    s += &l(2, 801, "RedeemVoucher", "\"Type\":\"bounty\", \"Amount\":3750, \"Factions\":[ { \"Faction\":\"Blue\", \"Amount\":3750 } ], \"BrokerPercentage\":25.0");
    s += &l(2, 802, "RedeemVoucher", "\"Type\":\"codex\", \"Amount\":99");
    // the game calls him the offender: his own crime, once
    s += &l(2, 900, "CommitCrime", "\"CrimeType\":\"fireInNoFireZone\", \"Faction\":\"Blue\", \"Fine\":100");
    s += &l(2, 900, "CrimeVictim", "\"Offender\":\"TESTER\", \"CrimeType\":\"fireInNoFireZone\", \"Fine\":100");
    // he interdicts somebody
    s += &l(2, 950, "Interdiction", "\"Success\":false, \"IsPlayer\":false, \"Interdicted\":\"Fred\", \"Faction\":\"Red\"");
    fs::write(d.join(J1), s).unwrap();
    let r = plain(&all(&lib(&d), "combat"));
    let p = of(&r, k::PVP);
    assert_eq!(p.len(), 2);
    assert_eq!((&p[0][2], &p[0][6], &p[0][7], &p[0][8]), (&json!("RIVAL ONE"), &json!(5000), &json!(4), &json!(1 + 128)), "the kill of a player and its pay are one row");
    assert_eq!((&p[1][6], &p[1][8]), (&json!(0), &json!(1)));
    assert!(of(&r, k::BOUNTY).is_empty(), "{r:?}");
    let h = of(&r, k::HELD);
    assert_eq!((h.len(), &h[0][2], &h[0][8]), (1, &json!("RIVAL TWO"), &json!(1 + 16 + 32)));
    let x = of(&r, k::DIED);
    assert_eq!(x.len(), 4);
    assert_eq!((&x[0][2], &x[0][3], &x[0][4], &x[0][5], &x[0][6], &x[0][8]), (&json!("RIVAL TWO"), &json!("Python Mk II"), &json!("Elite"), &json!("rebuy"), &json!(123456), &json!(1 + 4 + 16)));
    assert_eq!((&x[1][2], &x[1][6], &x[1][8]), (&json!(""), &json!(0), &json!(0)), "nobody is named, no cost is known");
    assert_eq!((&x[2][2], &x[2][7], &x[2][8]), (&json!("\u{2}RIVAL ONE, \u{2}RIVAL TWO"), &json!(2), &json!(1)));
    assert_eq!((&x[3][2], &x[3][8]), (&json!(""), &json!(8)), "he did it himself");
    assert_eq!(of(&r, k::SELF).len(), 1, "a button without a loss is not a loss");
    assert!(of(&r, k::REBUY).is_empty() && of(&r, k::VICTIM).is_empty());
    let b = of(&r, k::BOND);
    assert_eq!((b.len(), &b[0][2], &b[0][8], &b[1][2], &b[1][8]), (2, &json!("Cyclops"), &json!(2), &json!(""), &json!(0)));
    assert_eq!((of(&r, k::PAID_BOND)[0][6].clone(), of(&r, k::PAID_BOUNTY)[0][6].clone(), of(&r, k::PAID_BOUNTY)[0][7].clone()), (json!(8040000), json!(3750), json!(2500)));
    assert_eq!(of(&r, k::CRIME).len(), 1);
    assert_eq!((of(&r, k::HOLDS)[0][2].clone(), of(&r, k::HOLDS)[0][8].clone()), (json!("Fred"), json!(0)));
    assert!(r.iter().filter(|x| x[1].as_u64() < Some(10)).all(|x| x[9] == "Imperial Cutter" && x[10] == "Grey Owl" && x[12] == "Alpha"), "{r:?}");
    let _ = fs::remove_dir_all(d);
}

fn mis(day: u32, sec: u32, ev: &str, id: u64, more: &str) -> String { l(day, sec, ev, &format!("\"Name\":\"Mission_Test_name\", \"LocalisedName\":\"Test {id}\", \"MissionID\":{id}{more}")) }

#[test]
fn figlog_a_mission_is_put_together_over_the_journals() {
    let d = tmp("missions");
    let mut a = start(2, "TESTER");
    a += &mis(2, 10, "MissionAccepted", 1, ", \"Faction\":\"Blue\", \"DestinationSystem\":\"Beta\", \"DestinationStation\":\"Dock B\", \"Influence\":\"++\", \"Reputation\":\"+\", \"Reward\":1000, \"Expiry\":\"2026-11-09T18:00:00Z\"");
    a += &mis(2, 11, "MissionAccepted", 2, ", \"Faction\":\"Blue\", \"Donation\":\"450000\"");
    a += &mis(2, 12, "MissionCompleted", 2, ", \"Faction\":\"Blue\", \"Donation\":\"450000\", \"Donated\":450000, \"FactionEffects\":[ { \"Faction\":\"Blue\", \"Effects\":[], \"Influence\":[ { \"SystemAddress\":1, \"Trend\":\"UpGood\", \"Influence\":\"+++\" }, { \"SystemAddress\":77, \"Trend\":\"DownBad\", \"Influence\":\"+\" } ], \"ReputationTrend\":\"UpGood\", \"Reputation\":\"++\" } ]");
    a += &mis(2, 13, "MissionAccepted", 3, ", \"Faction\":\"Red\"");
    a += &mis(2, 14, "MissionAccepted", 4, ", \"Faction\":\"Red\", \"Reward\":500");
    a += &mis(2, 15, "MissionAccepted", 5, ", \"Faction\":\"Red\"");
    let mut b = start(3, "TESTER");
    b += &l(3, 5, "Missions", "\"Active\":[ { \"MissionID\":1, \"Name\":\"Mission_Test_name\", \"PassengerMission\":false, \"Expires\":500 }, { \"MissionID\":4, \"Name\":\"Mission_Test_name\", \"PassengerMission\":false, \"Expires\":500 }, { \"MissionID\":9, \"Name\":\"Mission_Old_Thing_name\", \"PassengerMission\":false, \"Expires\":600 } ], \"Failed\":[], \"Complete\":[]");
    b += &mis(3, 20, "MissionRedirected", 1, ", \"NewDestinationStation\":\"Dock C\", \"NewDestinationSystem\":\"Gamma\"");
    b += &mis(3, 30, "MissionCompleted", 1, ", \"Faction\":\"Blue\", \"Reward\":900");
    b += &mis(3, 40, "MissionFailed", 3, "");
    b += &mis(3, 41, "MissionFailed", 3, "");
    b += &mis(3, 50, "MissionCompleted", 8, ", \"Faction\":\"Blue\", \"Reward\":77");
    b += &mis(3, 60, "MissionAccepted", 6, ", \"Faction\":\"Blue\"");
    b += &mis(3, 61, "MissionAbandoned", 6, "");
    fs::write(d.join(J1), a).unwrap();
    fs::write(d.join(J2), b).unwrap();
    let sh = lib(&d);
    let s = all(&sh, "missions");
    let m = |id: u64| s.g.iter().flat_map(|x| x.2.iter()).filter(|x| x["id"] == id).cloned().collect::<Vec<_>>();
    for id in [1, 2, 3, 4, 5, 6, 8, 9] { assert_eq!(m(id).len(), 1, "mission {id} once"); }
    let x = &m(1)[0];
    assert_eq!((&x["s"], &x["a"]["pay"], &x["e"]["pay"], &x["f1"], &x["a"]["st"], &x["to"]["st"]), (&json!("done"), &json!(1000), &json!(900), &json!(J2), &json!("Dock B"), &json!("Dock C")));
    assert_eq!((&x["sys"], &x["st"]), (&json!("Alpha"), &json!("Port One")));
    let x = &m(2)[0];
    assert_eq!((&x["e"]["gave"], &x["a"]["don"], &x["e"]["fx"]), (&json!(450000), &json!(450000), &json!([["Blue", [["+++", "Alpha"], ["-", null]], "++"]])), "a system no Journal names stays without a name");
    assert_eq!((&m(3)[0]["s"], &m(3)[0]["n"]), (&json!("failed"), &json!(2)));
    assert_eq!(m(4)[0]["s"], "open");
    assert_eq!(m(5)[0]["s"], "gone", "the later list does not have it, and no line says how it ended");
    assert_eq!(m(6)[0]["s"], "given");
    assert_eq!((&m(8)[0]["s"], &m(8)[0]["t0"], &m(8)[0]["a"]), (&json!("done"), &Value::Null, &Value::Null), "its start is in no Journal");
    assert_eq!((&m(9)[0]["s"], &m(9)[0]["name"], &m(9)[0]["tl"].is_i64()), (&json!("open"), &json!("Old Thing"), &true));
    // handed in now: only the Journal it was taken in is given again
    let mut f = fs::OpenOptions::new().append(true).open(d.join(J2)).unwrap();
    f.write_all(mis(3, 90, "MissionCompleted", 4, ", \"Faction\":\"Red\", \"Reward\":500").as_bytes()).unwrap();
    drop(f);
    let (gen, seq) = (s.gen, s.seq);
    let r = sh.figlog_look(&json!({ "block": "missions", "since": seq, "gen": gen }));
    let g: Vec<Value> = serde_json::from_str(r["g"].as_str().unwrap()).unwrap();
    assert_eq!((g.len(), &g[0][0], r["run"].as_bool()), (1, &json!(J1), Some(false)));
    assert!(g[0][3].as_array().unwrap().iter().any(|x| x["id"] == 4 && x["s"] == "done"));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_the_station_is_known_after_a_login_on_foot() {
    let d = tmp("foot");
    let mut a = l(2, 0, "Commander", "\"FID\":\"F1\", \"Name\":\"TESTER\"");
    a += &l(2, 1, "Location", "\"Docked\":false, \"OnFoot\":true, \"StarSystem\":\"Alpha\", \"SystemAddress\":1, \"StarPos\":[0.0,0.0,0.0], \"Body\":\"Port One\", \"BodyType\":\"Station\"");
    a += &l(2, 2, "Embark", "\"SRV\":false, \"Taxi\":false, \"Multicrew\":false, \"ID\":7, \"StarSystem\":\"Alpha\", \"Body\":\"Port One\", \"OnStation\":true, \"OnPlanet\":false, \"StationName\":\"Port One\"");
    a += &mis(2, 3, "MissionAccepted", 1, ", \"Faction\":\"Blue\"");
    fs::write(d.join(J1), a).unwrap();
    let s = all(&lib(&d), "missions");
    let x = s.g[0].2[0].clone();
    assert_eq!((&x["sys"], &x["st"]), (&json!("Alpha"), &json!("Port One")));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_flights_say_only_what_is_known() {
    let d = tmp("flights");
    // the game starts on foot: no ship until a line says which
    let mut a = l(2, 0, "Commander", "\"FID\":\"F1\", \"Name\":\"TESTER\"") + &l(2, 1, "LoadGame", "\"FID\":\"F1\", \"Commander\":\"TESTER\", \"Ship\":\"UtilitySuit_Class3\", \"ShipID\":4293000000, \"FuelCapacity\":0.0");
    a += &l(2, 2, "Location", "\"Docked\":false, \"OnFoot\":true, \"StarSystem\":\"Alpha\", \"SystemAddress\":1, \"StarPos\":[0.0,0.0,0.0], \"Body\":\"Alpha 1\"");
    a += &l(2, 3, "Liftoff", "\"PlayerControlled\":false, \"StarSystem\":\"Alpha\", \"Body\":\"Alpha 1\"");
    a += &l(2, 9, "Loadout", "\"Ship\":\"python_nx\", \"ShipID\":3, \"ShipName\":\"Night Heron\"");
    a += &l(2, 20, "FSDJump", "\"Taxi\":false, \"Multicrew\":false, \"StarSystem\":\"Beta\", \"SystemAddress\":2, \"StarPos\":[3.0,4.0,0.0], \"JumpDist\":5.000, \"FuelUsed\":1.234567, \"BoostUsed\":4");
    a += &l(2, 30, "SupercruiseDestinationDrop", "\"Type\":\"$USS_Type_Salvage;\", \"Type_Localised\":\"Encoded emissions\", \"Threat\":2");
    a += &l(2, 33, "SupercruiseExit", "\"Taxi\":false, \"Multicrew\":false, \"StarSystem\":\"Beta\", \"Body\":\"Beta 3\"");
    a += &l(2, 60, "Docked", "\"StationName\":\"$EXT_PANEL_ColonisationShip; Hope\", \"StationName_Localised\":\"Colonisation Ship: Hope\", \"StationType\":\"SurfaceStation\", \"StarSystem\":\"Beta\", \"SystemAddress\":2");
    a += &l(2, 70, "ShipyardSwap", "\"ShipType\":\"cutter\", \"ShipID\":8");
    a += &l(2, 80, "Undocked", "\"StationName\":\"$EXT_PANEL_ColonisationShip; Hope\", \"StationType\":\"SurfaceStation\", \"Taxi\":false, \"Multicrew\":false");
    a += &l(2, 90, "FSDJump", "\"Taxi\":true, \"Multicrew\":false, \"StarSystem\":\"Gamma\", \"SystemAddress\":3, \"StarPos\":[3.0,4.0,12.0], \"JumpDist\":12.000");
    a += &l(2, 95, "CarrierJump", "\"Docked\":true, \"StationName\":\"X1X-11X\", \"StationType\":\"FleetCarrier\", \"StarSystem\":\"Delta\", \"SystemAddress\":4, \"StarPos\":[3.0,4.0,112.0]");
    fs::write(d.join(J1), &a).unwrap();
    // the second part of the same session: it does not say who plays
    let b = l(2, 200, "FSDJump", "\"Taxi\":false, \"Multicrew\":false, \"StarSystem\":\"Epsilon\", \"SystemAddress\":5, \"StarPos\":[3.0,4.0,122.0], \"JumpDist\":10.000");
    fs::write(d.join(J1.replace(".01.", ".02.")), &b).unwrap();
    let sh = lib(&d);
    let s = all(&sh, "flight");
    let r = plain(&s);
    assert_eq!((&of(&r, k::LIFTED)[0][9], &of(&r, k::LIFTED)[0][8]), (&json!(""), &json!(0)), "the ship is not known, and nobody was aboard");
    let j = of(&r, k::JUMP);
    assert_eq!((&j[0][2], &j[0][6], &j[0][7], &j[0][8], &j[0][9], &j[0][10]), (&json!("Alpha"), &json!(5000), &json!(1235), &json!((1 << 15) + (1 << 16) + (4 << 20)), &json!("Python Mk II"), &json!("Night Heron")));
    assert_eq!((&j[1][2], &j[1][8], &j[1][9]), (&json!("Beta"), &json!(256 + (1 << 15)), &json!("")), "a taxi is not his ship");
    let x = of(&r, k::DROP);
    assert_eq!((x.len(), &x[0][2], &x[0][7], &x[0][13]), (1, &json!("Encoded emissions"), &json!(3), &json!("Beta 3")), "a signal and the drop at it are one row");
    let x = of(&r, k::DOCKED);
    assert_eq!((&x[0][13], &x[0][8]), (&json!("Colonisation Ship: Hope"), &json!(0)), "a docking has no distance");
    assert_eq!((&of(&r, k::UNDOCKED)[0][9], &of(&r, k::UNDOCKED)[0][10]), (&json!("Imperial Cutter"), &json!("")), "a ship whose name no line gave has none");
    let x = of(&r, k::CARRIER);
    assert_eq!((&x[0][2], &x[0][6], x[0][8].as_u64().unwrap() & 2048), (&json!("Gamma"), &json!(100000), 2048));
    let (n, two) = s.g.iter().find(|x| x.0.contains(".02.")).map(|x| (&x.1, &x.2)).unwrap();
    assert_eq!((n[two[0][4].as_u64().unwrap() as usize].as_str(), n[two[0][10].as_u64().unwrap() as usize].as_str()), ("F1\u{1}TESTER\u{1}0", "Delta"), "the part before says who plays and where he was");
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_what_grows_is_read_from_its_end() {
    let d = tmp("grow");
    fs::write(d.join(J1), start(2, "TESTER") + &l(2, 20, "Bounty", "\"PilotName\":\"Old\", \"Target\":\"eagle\", \"TotalReward\":1, \"VictimFaction\":\"Red\"")).unwrap();
    fs::write(d.join(J2), start(3, "TESTER")).unwrap();
    let sh = lib(&d);
    let s = all(&sh, "combat");
    let app = |x: &str| fs::OpenOptions::new().append(true).open(d.join(J2)).unwrap().write_all(x.as_bytes()).unwrap();
    // a kill of a player: the first of its two lines is there, the second only by half
    let (a, b) = (l(3, 20, "PVPKill", "\"Victim\":\"RIVAL\", \"CombatRank\":1"), l(3, 20, "Bounty", "\"PilotName\":\"$cmdr_decorate:#name=RIVAL;\", \"Target\":\"eagle\", \"TotalReward\":900, \"VictimFaction\":\"$faction_none;\""));
    app(&a);
    app(&b[..60]);
    let s = more(&sh, "combat", s);
    let r = plain(&s);
    assert_eq!((of(&r, k::PVP).len(), of(&r, k::BOUNTY).len(), &of(&r, k::PVP)[0][6]), (1, 1, &json!(0)));
    let before = s.seq;
    app(&b[60..]);
    let s = more(&sh, "combat", s);
    let r = plain(&s);
    assert_eq!((of(&r, k::PVP).len(), of(&r, k::BOUNTY).len(), &of(&r, k::PVP)[0][6]), (1, 1, &json!(900)), "the pay came to its kill");
    assert!(s.seq > before);
    // a line about something else: nothing is sent again, and the mark goes on
    app(&l(3, 30, "Music", "\"MusicTrack\":\"Combat\""));
    let x = sh.figlog_look(&json!({ "block": "combat", "since": s.seq, "gen": s.gen }));
    assert_eq!((x["g"].as_str(), x["seq"].as_u64()), (Some("[]"), Some(s.seq)));
    // the same for a flight that is only added to, and an answer for another `gen` begins again
    let f = all(&sh, "flight");
    app(&l(3, 40, "Undocked", "\"StationName\":\"Port One\", \"StationType\":\"Orbis\", \"Taxi\":false, \"Multicrew\":false"));
    let x = sh.figlog_look(&json!({ "block": "flight", "since": f.seq, "gen": f.gen }));
    assert!(x["g"].as_str().unwrap().contains(J2) && !x["g"].as_str().unwrap().contains(J1));
    let x = sh.figlog_look(&json!({ "block": "combat", "since": s.seq, "gen": s.gen + 1000 }));
    assert!(x["g"].as_str().unwrap().contains(J1), "another library: everything again");
    assert_eq!(sh.figlog_look(&json!({ "block": "nothing" }))["ok"], false);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_what_was_reached_counts_once() {
    let d = tmp("reached");
    let eng = |a: &str| format!("\"Engineers\":[ {a} ]");
    let e = |id: u32, how: &str, rank: &str| format!("{{ \"Engineer\":\"Smith {id}\", \"EngineerID\":{id}, \"Progress\":\"{how}\"{rank} }}");
    let ranks = |c: u32| format!("\"Combat\":{c}, \"Trade\":1, \"Explore\":2, \"Soldier\":0, \"Exobiologist\":0, \"Empire\":0, \"Federation\":0, \"CQC\":0");
    let mut a = start(2, "TESTER") + &l(2, 3, "Rank", &ranks(3)) + &l(2, 4, "EngineerProgress", &eng(&[e(1, "Known", ""), e(2, "Unlocked", ", \"RankProgress\":0, \"Rank\":2")].join(", ")));
    a += &l(2, 5, "SquadronStartup", "\"SquadronID\":5, \"SquadronName\":\"OWLS\", \"CurrentRank\":3, \"CurrentRankName\":\"Pilot\"");
    a += &l(2, 50, "EngineerProgress", "\"Engineer\":\"Smith 1\", \"EngineerID\":1, \"Progress\":\"Invited\"");   // he sees it happen
    a += &l(2, 60, "Promotion", "\"Combat\":4");
    a += &l(2, 70, "ShipyardBuy", "\"ShipType\":\"python\", \"ShipPrice\":57000000, \"StoreOldShip\":\"Cutter\", \"StoreShipID\":7");
    a += &l(2, 71, "ShipyardNew", "\"ShipType\":\"python\", \"NewShipID\":9");
    a += &l(2, 80, "UpgradeSuit", "\"Name\":\"utilitysuit_class3\", \"Class\":4, \"Cost\":1000");
    let mut b = start(3, "TESTER") + &l(3, 3, "Rank", &ranks(5)) + &l(3, 4, "EngineerProgress", &eng(&[e(1, "Invited", ""), e(2, "Unlocked", ", \"RankProgress\":0, \"Rank\":3"), e(3, "Known", "")].join(", ")));
    b += &l(3, 5, "SquadronStartup", "\"SquadronID\":5, \"SquadronName\":\"OWLS\", \"CurrentRank\":2, \"CurrentRankName\":\"Officer\"");
    // another commander on this PC: his lists are the first of his own, no news
    b += &start(3, "OTHER");
    b += &(l(3, 9, "Rank", &ranks(8)) + &l(3, 9, "EngineerProgress", &eng(&e(1, "Unlocked", ", \"RankProgress\":0, \"Rank\":5"))));
    b += &l(3, 90, "PowerplayRank", "\"Power\":\"Someone\", \"Rank\":2");
    b += &l(3, 91, "PowerplayRank", "\"Power\":\"Someone\", \"Rank\":2");
    fs::write(d.join(J1), a).unwrap();
    fs::write(d.join(J2), b).unwrap();
    let r = plain(&all(&lib(&d), "reached"));
    let x = of(&r, k::RANK);
    assert_eq!((x.len(), &x[0][6], &x[0][8], &x[1][6], &x[1][8]), (2, &json!(4), &json!(0), &json!(5), &json!(16384)), "the list after a promotion is no second one, a rank no line told is seen in the list");
    let x = of(&r, k::ENGINEER);
    assert_eq!(x.len(), 3, "{x:?}");
    assert_eq!((&x[0][2], &x[0][5], &x[0][8]), (&json!("Smith 1"), &json!("Invited"), &json!(0)));
    assert_eq!((&x[1][2], &x[1][5], &x[1][6], &x[1][8]), (&json!("Smith 2"), &json!(""), &json!(3), &json!(16384)), "only the grade is new");
    assert_eq!((&x[2][2], &x[2][5]), (&json!("Smith 3"), &json!("Known")));
    assert_eq!((of(&r, k::SHIP).len(), of(&r, k::SHIP_NEW).len(), &of(&r, k::SHIP)[0][6]), (1, 0, &json!(57000000)), "bought and brought is one ship");
    assert_eq!((&of(&r, k::SUIT_UP)[0][2], &of(&r, k::SUIT_UP)[0][7]), (&json!("Maverick Suit"), &json!(4)));
    assert_eq!((of(&r, k::SQUADRON_SEEN).len(), of(&r, k::POWER).len()), (1, 1));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_a_journal_that_left_takes_its_rows_along() {
    let d = tmp("left");
    fs::write(d.join(J1), start(2, "TESTER") + &mis(2, 9, "MissionAccepted", 1, "")).unwrap();
    fs::write(d.join(J2), start(3, "TESTER") + &mis(3, 9, "MissionCompleted", 1, ", \"Reward\":5")).unwrap();
    let sh = lib(&d);
    let s = all(&sh, "missions");
    assert_eq!(s.g[0].2[0]["s"], "done");
    fs::remove_file(d.join(J1)).unwrap();
    sh.look();
    let s2 = more(&sh, "missions", Seen { gen: s.gen, seq: s.seq, g: vec![], last: Value::Null });
    assert_ne!(s2.gen, s.gen, "the page begins again");
    assert_eq!((s2.g.len(), &s2.g[0].0[..], &s2.g[0].2[0]["t0"]), (1, J2, &Value::Null));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_the_page_gets_the_kinds_of_every_block() {
    let d = tmp("kinds");
    fs::write(d.join(J1), start(2, "TESTER")).unwrap();
    let figs = lib(&d).dir_json(None, false)["figs"].clone();
    for (block, has) in [("combat", "Died"), ("missions", "MissionCompleted"), ("flight", "FSDJump"), ("achievements", "Promotion"), ("merits", "PowerplayMerits"), ("statistics", "Statistics"), ("credits", "MarketSell")] {
        let l = figs[block].as_array().unwrap();
        assert!(l.contains(&json!(has)) && ["Commander", "LoadGame", "Missions", "Rank", "GameModeChange"].iter().all(|k| !l.contains(&json!(k))), "{block}: {l:?}");
        assert_eq!(l.iter().collect::<std::collections::HashSet<_>>().len(), l.len(), "{block}: a kind stands twice");
    }
    assert_eq!(figs.as_object().unwrap().len(), 7);
    let _ = fs::remove_dir_all(d);
}
