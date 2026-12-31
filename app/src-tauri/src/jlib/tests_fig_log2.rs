//! More tests of the figures of the log: what a breaker found on 31 Dec 2026. Each was red before its repair. Every name and number here is made up.
use super::*;

/// one Journal of a commander, from its Fileheader on
fn head(day: u32, ver: &str, id: &str, name: &str) -> String {
    let id = if id.is_empty() { String::new() } else { format!("\"FID\":\"{id}\", ") };
    l(day, 0, "Fileheader", &format!("\"part\":1, \"gameversion\":\"{ver}\"")) + &l(day, 0, "Commander", &format!("{id}\"Name\":\"{name}\"")) + &l(day, 1, "LoadGame", &format!("{id}\"Commander\":\"{name}\", \"Ship\":\"Cutter\", \"ShipID\":7, \"FuelCapacity\":64.0"))
}
fn jn(day: u32) -> String { format!("Journal.2026-11-{day:02}T180000.01.log") }
fn write(d: &Path, day: u32, s: String) { fs::write(d.join(jn(day)), s).unwrap(); }
fn missions(d: &Path) -> Vec<Value> { all(&lib(d), "missions").g.into_iter().flat_map(|x| x.2).collect() }
/// (what, names of a, bits) of the rows
fn combat(d: &Path) -> Vec<Value> { plain(&all(&lib(d), "combat")) }
const LIVE: &str = "4.4.2.1";
const LEGACY: &str = "3.8.0.1";

#[test]
fn figlog_destroyed_in_the_srv_by_his_own_hand() {
    let d = tmp("boom");
    let srv = "\"SRVType\":\"testbuggy\", \"SRVType_Localised\":\"SRV Scarab\"";
    let mut s = head(2, LIVE, "F1", "TESTER") + &l(2, 5, "LaunchSRV", &format!("{srv}, \"ID\":5, \"PlayerControlled\":true"));
    s += &(l(2, 30, "SelfDestruct", "") + &l(2, 61, "SRVDestroyed", &format!("\"ID\":5, {srv}")) + &l(2, 61, "Died", "") + &l(2, 70, "Resurrect", "\"Option\":\"rejoin\", \"Cost\":0"));
    // the button was pressed, but a rebuy, a death or a login is in between: another loss
    s += &(l(2, 100, "SelfDestruct", "") + &l(2, 110, "Died", "") + &l(2, 112, "Resurrect", "\"Option\":\"rebuy\", \"Cost\":9") + &l(2, 130, "Died", ""));
    s += &(l(2, 200, "SelfDestruct", "") + &l(2, 205, "LoadGame", "\"FID\":\"F1\", \"Commander\":\"TESTER\", \"Ship\":\"Cutter\", \"ShipID\":7, \"FuelCapacity\":64.0") + &l(2, 210, "Died", ""));
    write(&d, 2, s);
    let r = combat(&d);
    let x = of(&r, k::DIED);
    assert_eq!((x.len(), &x[0][8], &x[0][11]), (4, &json!(4 + 8), &json!("SRV Scarab")), "{r:?}");
    assert_eq!((&x[1][8], &x[2][8], &x[3][8]), (&json!(4 + 8), &json!(0), &json!(0)));
    assert!(of(&r, k::SRV).is_empty(), "the SRV and the death are one loss");
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_legacy_and_live_are_two_commanders() {
    let d = tmp("realms");
    let ranks = |day, n: i32, e: i32| l(day, 3, "Rank", &format!("\"Combat\":{n}")) + &l(day, 4, "EngineerProgress", &format!("\"Engineers\":[ {{ \"Engineer\":\"Smith\", \"EngineerID\":1, \"Progress\":\"Unlocked\", \"Rank\":{e} }} ]"));
    let none = "\"Active\":[], \"Failed\":[], \"Complete\":[]";
    for day in 2..8 {
        let live = day % 2 == 0;
        let mut s = head(day, if live { LIVE } else { LEGACY }, "F1", "TESTER") + &if live { ranks(day, 5, 5) } else { ranks(day, 4, 2) };
        if day == 6 { s += &(l(day, 5, "Missions", none) + &mis(day, 10, "MissionAccepted", 50, ", \"Faction\":\"Blue\"")); }
        if day == 7 { s += &l(day, 5, "Missions", none); }
        write(&d, day, s);
    }
    write(&d, 8, head(8, "4.5.0.0 (beta 1)", "F1", "TESTER") + &ranks(8, 1, 1));
    let sh = lib(&d);
    let a = all(&sh, "reached");
    assert!(a.g.iter().all(|x| x.2.is_empty()), "nothing was reached between two galaxies: {:?}", a.g);
    let m = all(&sh, "missions");
    assert_eq!(m.g[0].2[0]["s"], "open", "the list of Legacy says nothing about a mission of the live game");
    let who = m.last["who"].as_array().unwrap();
    assert_eq!(who.iter().map(|w| (w[1].clone(), w[2].clone())).collect::<Vec<_>>(), vec![(json!("TESTER"), json!(0)), (json!("TESTER"), json!(1)), (json!("TESTER"), json!(2))]);
    assert_eq!(m.last["me"], who[2][0]);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_a_mission_number_belongs_to_one_account() {
    let d = tmp("twoacc");
    write(&d, 2, head(2, LIVE, "F1", "ANNA") + &mis(2, 10, "MissionAccepted", 5, ", \"Faction\":\"Blue\", \"Reward\":1000"));
    write(&d, 3, head(3, LIVE, "F2", "BERT") + &mis(3, 10, "MissionAccepted", 5, ", \"Faction\":\"Red\", \"Reward\":2000") + &mis(3, 20, "MissionCompleted", 5, ", \"Faction\":\"Red\", \"Reward\":2000"));
    let m = missions(&d);
    assert_eq!(m.iter().map(|x| (x["s"].clone(), x["a"]["fac"].clone())).collect::<Vec<_>>(), vec![(json!("open"), json!("Blue")), (json!("done"), json!("Red"))]);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_a_name_without_an_id_joins_the_one_who_has_it() {
    let d = tmp("nofid");
    let list = "\"Active\":[], \"Failed\":[], \"Complete\":[]";
    write(&d, 2, head(2, "3.0.4", "", "TESTER") + &mis(2, 10, "MissionAccepted", 5, ", \"Faction\":\"Blue\""));
    write(&d, 3, head(3, LIVE, "F1", "TESTER") + &l(3, 5, "Missions", list));
    let s = all(&lib(&d), "missions");
    // (the first one is of version 3 and of after Update 14: Legacy. One of before is the live game of that time)
    assert_eq!(s.last["who"].as_array().unwrap().len(), 2);
    write(&d, 2, head(2, "3.0.4", "", "TESTER").replace("2026-11", "2018-06") + &mis(2, 10, "MissionAccepted", 5, ", \"Faction\":\"Blue\"").replace("2026-11", "2018-06"));
    let s = all(&lib(&d), "missions");
    assert_eq!((s.last["who"].as_array().unwrap().len(), &s.g[0].2[0]["s"]), (1, &json!("gone")), "the later list of the same commander does not have it any more");
    // two ids with this name: nobody knows which
    write(&d, 4, head(4, LIVE, "F2", "TESTER"));
    let s = all(&lib(&d), "missions");
    assert_eq!((s.last["who"].as_array().unwrap().len(), &s.g[0].2[0]["s"]), (3, &json!("open")));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_a_wing_has_players_and_others() {
    let d = tmp("wing");
    let mut s = head(2, LIVE, "F1", "TESTER") + &l(2, 20, "CrimeVictim", "\"Offender\":\"RIVAL ONE\", \"CrimeType\":\"murder\", \"Bounty\":7000");
    s += &l(2, 21, "Died", "\"Killers\":[ { \"Name\":\"Fred\", \"Ship\":\"python\", \"Rank\":\"Elite\" }, { \"Name\":\"Cmdr RIVAL ONE\", \"Ship\":\"vulture\", \"Rank\":\"Master\" } ]");
    s += &(l(2, 100, "PVPKill", "\"Victim\":\"RIVAL A\", \"CombatRank\":3") + &l(2, 100, "FactionKillBond", "\"Reward\":40000, \"AwardingFaction\":\"Blue\", \"VictimFaction\":\"Red\""));
    // (his own name, written otherwise by the game: his own crime)
    s += &l(2, 200, "CrimeVictim", "\"Offender\":\"Tester\", \"CrimeType\":\"assault\", \"Fine\":100");
    write(&d, 2, s);
    let r = combat(&d);
    assert_eq!((r.len(), &r[2][0]), (3, &json!(k::CRIME)), "{r:?}");
    assert_eq!((&r[0][2], &r[0][8]), (&json!("Fred, \u{2}RIVAL ONE"), &json!(1 + 16)));
    assert_eq!((&r[1][0], &r[1][6], &r[1][8]), (&json!(k::PVP), &json!(40000), &json!(1 + 128 + (1 << 18))), "the kill of a player and its bond are one row");
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_the_rebuy_in_the_next_journal() {
    let d = tmp("later");
    let back = |day, n: i64| l(day, 9, "Resurrect", &format!("\"Option\":\"rebuy\", \"Cost\":{n}"));
    write(&d, 2, head(2, LIVE, "F1", "ANNA") + &l(2, 50, "Died", "\"KillerName\":\"Cmdr RIVAL Z\", \"KillerShip\":\"python\", \"KillerRank\":\"Elite\""));
    let sh = lib(&d);
    let first = all(&sh, "combat");
    assert_eq!(of(&plain(&first), k::DIED)[0][8], 1);
    // somebody else plays in between and pays for a loss of his own: that is not hers
    write(&d, 3, head(3, LIVE, "F2", "BERT") + &back(3, 5));
    write(&d, 4, head(4, LIVE, "F1", "ANNA") + &back(4, 777));
    sh.look();
    let s = more(&sh, "combat", first);
    let r = plain(&s);
    assert_eq!((of(&r, k::DIED).len(), &r[0][5], &r[0][6], &r[0][8]), (1, &json!("rebuy"), &json!(777), &json!(1 + 4)), "{r:?}");
    assert_eq!(of(&r, k::REBUY).iter().map(|x| x[6].clone()).collect::<Vec<_>>(), vec![json!(5)]);
    // in one Journal too
    let e = tmp("later2");
    write(&e, 2, head(2, LIVE, "F1", "ANNA") + &l(2, 50, "Died", "") + &l(2, 60, "LoadGame", "\"FID\":\"F2\", \"Commander\":\"BERT\", \"Ship\":\"Cutter\", \"ShipID\":7, \"FuelCapacity\":64.0") + &l(2, 70, "Resurrect", "\"Option\":\"rebuy\", \"Cost\":5"));
    let r = combat(&e);
    assert_eq!((r.len(), &r[0][8]), (2, &json!(0)), "{r:?}");
    let _ = (fs::remove_dir_all(d), fs::remove_dir_all(e));
}

#[test]
fn figlog_a_journal_that_is_held_keeps_what_was_known() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tmp("held");
    let kill = |day, sec| l(day, sec, "PVPKill", "\"Victim\":\"RIVAL A\", \"CombatRank\":3");
    for day in 2..5 { write(&d, day, head(day, LIVE, "F1", "TESTER") + &kill(day, 20) + &mis(day, 30, "MissionAccepted", day as u64, "")); }
    let sh = lib(&d);
    assert_eq!((all(&sh, "combat").g.len(), all(&sh, "missions").g.len()), (3, 3));
    // the one in the middle grows and is held by another program at once
    let p = d.join(jn(3));
    fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(kill(3, 90).as_bytes()).unwrap();
    let held = { sh.look(); fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap() };
    for _ in 0..3 {
        let (c, m) = (all(&sh, "combat"), all(&sh, "missions"));
        assert_eq!((c.g.iter().map(|x| x.2.len()).sum::<usize>(), m.g.len()), (3, 3), "what was known stays, and the others are not hidden");
        assert_eq!(c.last["bad"], 1, "{}", c.last);
        assert_eq!(c.last["run"], false);
    }
    drop(held);
    // (it is asked again when it grew, or some seconds later)
    fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(kill(3, 95).as_bytes()).unwrap();
    sh.look();
    let c = all(&sh, "combat");
    assert_eq!((c.g[1].2.len(), &c.last["bad"]), (3, &json!(0)));
    // a later part of a session whose first part is held: its rows wait, they are never shown as nobody's
    let part = |n: u32| d.join(format!("Journal.2026-11-09T180000.{n:02}.log"));
    fs::write(part(1), head(9, LIVE, "F1", "TESTER")).unwrap();
    fs::write(part(2), kill(9, 20)).unwrap();
    sh.look();
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(part(1)).unwrap();
    let c = all(&sh, "combat");
    assert!(c.g.iter().all(|x| !x.0.contains("11-09")) && c.last["bad"] == 2, "{}", c.last);
    drop(held);
    fs::write(part(2), kill(9, 20) + &kill(9, 30)).unwrap();
    sh.look();
    assert_eq!(all(&sh, "combat").g.last().map(|x| x.2.len()), Some(2));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_a_redirect_with_only_a_system() {
    let d = tmp("sent");
    let m = |sec, a: &str, b: &str| mis(2, sec, "MissionRedirected", 1, &format!(", \"NewDestinationSystem\":\"{a}\", \"NewDestinationStation\":\"{b}\""));
    let start = head(2, LIVE, "F1", "TESTER") + &mis(2, 10, "MissionAccepted", 1, ", \"DestinationSystem\":\"Beta\", \"DestinationStation\":\"Dock B\"");
    write(&d, 2, start + &m(20, "Gamma", "Dock G") + &m(30, "", "Dock H"));
    let x = &missions(&d)[0]["to"];
    assert_eq!((&x["sys"], &x["st"]), (&json!("Gamma"), &json!("Dock H")));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn figlog_the_small_things() {
    let d = tmp("small");
    // a rank of a power reached again after he had left it
    let p = |sec, ev: &str, more: &str| l(2, sec, ev, &format!("\"Power\":\"Sun\"{more}"));
    write(&d, 2, head(2, LIVE, "F1", "TESTER") + &p(10, "PowerplayJoin", "") + &p(20, "PowerplayRank", ", \"Rank\":2") + &p(30, "PowerplayLeave", "") + &p(40, "PowerplayJoin", "") + &p(50, "PowerplayRank", ", \"Rank\":2"));
    // the third part of a session, and one with only a promotion or a kill in it
    fs::write(d.join("Journal.2026-11-02T180000.02.log"), l(2, 100, "Music", "\"MusicTrack\":\"x\"")).unwrap();
    fs::write(d.join("Journal.2026-11-02T180000.03.log"), l(2, 200, "Promotion", "\"Combat\":4")).unwrap();
    fs::write(d.join("Journal.2026-11-02T180000.04.log"), l(2, 300, "PVPKill", "\"Victim\":\"RIVAL A\", \"CombatRank\":3")).unwrap();
    // he leaves the ship of another commander: what comes then is his own
    write(&d, 3, head(3, LIVE, "F1", "TESTER") + &l(3, 5, "Location", "\"Docked\":false, \"Multicrew\":true, \"StarSystem\":\"Beta\", \"SystemAddress\":2, \"StarPos\":[0.0,0.0,0.0]") + &l(3, 6, "QuitACrew", "\"Captain\":\"RIVAL A\"") + &l(3, 9, "PVPKill", "\"Victim\":\"RIVAL B\", \"CombatRank\":3"));
    let sh = lib(&d);
    let a = all(&sh, "reached");
    assert_eq!(a.g[0].2.iter().map(|r| r[0].as_u64().unwrap() as u8).collect::<Vec<_>>(), vec![k::JOIN, k::POWER, k::LEAVE, k::JOIN, k::POWER]);
    assert_eq!((a.g.len(), a.g[1].0.ends_with(".03.log")), (2, true), "{:?}", a.g);
    let who = |s: &Seen, i: usize| s.g[i].1[s.g[i].2[0][4].as_u64().unwrap() as usize].clone();
    assert!(who(&a, 1).starts_with("F1\u{1}TESTER"), "{:?}", a.g[1]);
    let c = all(&sh, "combat");
    let own: Vec<_> = c.g.iter().filter(|x| !x.2.is_empty()).collect();
    assert_eq!(own.len(), 2);
    assert!(own[0].1.iter().any(|n| n.starts_with("F1\u{1}TESTER")), "the fourth part has a commander");
    let r = plain(&c);
    assert_eq!((&own[1].2[0][1], &r[1][9], &r[1][12]), (&json!(0), &json!("Imperial Cutter"), &json!("")), "his own ship, and where that is no line says: {r:?}");
    let _ = fs::remove_dir_all(d);
}
