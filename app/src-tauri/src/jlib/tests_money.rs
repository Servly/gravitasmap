//! Tests of the Credits block (fig_money.rs). Every Journal here is made up in a temp folder. The ignored test reads a copy of real Journals (GRAVITAS_JOURNAL_DIR).
use super::fig_money::{KINDS, REST, SHARE};
use super::*;
use std::fs;
use std::io::Write;

fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("gv-jlib-money-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
fn ln(ts: &str, ev: &str, rest: &str) -> String { format!("{{ \"timestamp\":\"2026-08-{ts}Z\", \"event\":\"{ev}\"{}{rest} }}\n", if rest.is_empty() { "" } else { ", " }) }
fn put(d: &Path, name: &str, lines: &[String]) { fs::write(d.join(name), lines.concat()).unwrap(); }
fn add(d: &Path, name: &str, text: &str) { fs::OpenOptions::new().append(true).open(d.join(name)).unwrap().write_all(text.as_bytes()).unwrap(); }
fn head(ts: &str, ver: &str) -> String { ln(ts, "Fileheader", &format!("\"part\":1, \"gameversion\":\"{ver}\"")) }
fn load(ts: &str, who: &str, cr: i64) -> String { ln(ts, "LoadGame", &format!("\"FID\":\"F-{who}\", \"Commander\":\"{who}\", \"Credits\":{cr}, \"Loan\":0")) }
fn fuel(ts: &str, n: i64) -> String { ln(ts, "RefuelAll", &format!("\"Cost\":{n}, \"Amount\":1.5")) }
fn open(d: &Path) -> Arc<Shared> { let sh = Shared::new(Some(d.to_path_buf())); sh.look(); sh }
/// (a look at the folders that is under way comes first: while it runs the newest Journal is not asked for its new lines, they are in the answer after it)
fn calm(sh: &Arc<Shared>) { while sh.scanning.load(Ordering::SeqCst) { std::thread::sleep(std::time::Duration::from_millis(2)); } }
fn ask(sh: &Arc<Shared>, a: Value) -> Value { calm(sh); sh.money_look(&a) }
fn rows(sh: &Arc<Shared>, a: Value) -> Vec<Value> { let mut a = a; a["n"] = json!(200); sh.money_rows(&a)["rows"].as_array().unwrap().clone() }
/// [kind, amount, balance after it] of the whole list, oldest first
fn all(sh: &Arc<Shared>) -> Vec<(String, i64, i64)> { rows(sh, json!({})).iter().rev().map(|r| { let k = r[3].as_u64().unwrap(); (KINDS.get(k as usize).unwrap_or(&"rest").to_string(), r[4].as_i64().unwrap(), r[5].as_i64().unwrap()) }).collect() }
fn own(v: &[(&str, i64, i64)]) -> Vec<(String, i64, i64)> { v.iter().map(|x| (x.0.to_string(), x.1, x.2)).collect() }
/// Whatever happens: first balance + every line and rest since = the balance, and the balance runs through every row.
fn adds_up(r: &Value, sh: &Arc<Shared>) {
    let now = r["now"].as_i64().unwrap();
    let who = r["who"][r["at"].as_u64().unwrap() as usize].clone();
    let (mut b, mut start, mut from) = (None, None, 0);
    let mut v = Vec::new();
    loop { let x = sh.money_rows(&json!({ "who": [who["id"], who["realm"]], "from": from, "n": 200 }))["rows"].as_array().unwrap().clone(); if x.is_empty() { break; } from += x.len(); v.extend(x); }
    for x in v.iter().rev() {
        let (n, bal) = (x[4].as_i64().unwrap(), x[5].as_i64().unwrap());
        if let Some(b) = b { assert_eq!(b + n, bal, "{x}"); }
        start = start.or(Some(bal - n));
        b = Some(bal);
    }
    let days: i64 = r["list"].as_array().unwrap().iter().flat_map(|d| d[2].as_array().unwrap().chunks(5).map(|k| k[1].as_i64().unwrap() + k[3].as_i64().unwrap()).collect::<Vec<_>>()).sum();
    assert_eq!((b, r["list"][0][1].as_i64(), start.unwrap() + days), (Some(now), Some(now), now));
}
const A: &str = "Journal.2026-08-01T100000.01.log";
const B: &str = "Journal.2026-08-02T100000.01.log";
const C: &str = "Journal.2026-08-03T100000.01.log";
const V: &str = "4.3.1.0";

#[test]
fn money_the_kinds_and_their_signs() {
    let d = tmp("kinds");
    let t = "01T10:00:02";
    let l = |e: &str, r: &str| ln(t, e, r);
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 10_000_000),
        fuel(t, 100), l("RepairAll", "\"Cost\":200"), l("BuyAmmo", "\"Cost\":300"), l("MarketBuy", "\"Type\":\"gold\", \"TotalCost\":4000"), l("MarketSell", "\"Type\":\"gold\", \"TotalSale\":9000"),
        l("ModuleBuy", "\"BuyPrice\":5000, \"SellPrice\":700"), l("ShipyardBuy", "\"ShipPrice\":60000"), l("Bounty", "\"TotalReward\":777"), l("FactionKillBond", "\"Reward\":888"),
        l("RedeemVoucher", "\"Type\":\"bounty\", \"Amount\":1000"), l("RedeemVoucher", "\"Type\":\"CombatBond\", \"Amount\":2000"), l("RedeemVoucher", "\"Type\":\"codex\", \"Amount\":3000"),
        l("SellOrganicData", "\"BioData\":[ { \"Value\":10, \"Bonus\":40 }, { \"Value\":5, \"Bonus\":0 } ]"), l("MultiSellExplorationData", "\"BaseValue\":50, \"Bonus\":5, \"TotalEarnings\":52"), l("SellExplorationData", "\"BaseValue\":50, \"Bonus\":5"),
        l("MissionCompleted", "\"Reward\":500"), l("MissionCompleted", "\"Donation\":\"70\", \"Donated\":70, \"Reward\":0"), l("NpcCrewPaidWage", "\"Amount\":12345"),
        l("CrimeBountyPayoff", "\"Jurisdictions\":[ { \"Fine\":400, \"Bounty\":0 }, { \"Fine\":50, \"Bounty\":0 } ]"), l("CrimeBountyPayoff", "\"Jurisdictions\":[ { \"Fine\":400, \"Bounty\":9000 } ]"),
        l("EngineerContribution", "\"Type\":\"Credits\", \"Quantity\":80"), l("EngineerContribution", "\"Type\":\"Commodity\", \"Quantity\":90"), l("BuyMicroResources", "\"Price\":60, \"TotalCount\":2"), l("CancelTaxi", "\"Refund\":7")]);
    let sh = open(&d);
    let got: Vec<(String, i64)> = all(&sh_ready(&sh)).into_iter().map(|x| (x.0, x.1)).collect();
    let want = [("fuel", -100), ("repair", -200), ("ammo", -300), ("goods", -4000), ("goods", 9000), ("modules", -5000), ("modules", 700), ("ships", -60000), ("bounty", 1000), ("bond", 2000), ("voucher", 3000), ("organic", 55), ("explore", 52), ("explore", 55),
        ("mission", 500), ("donation", -70), ("fines", -450), ("engineer", -80), ("micro", -60), ("taxi", 7)];
    assert_eq!(got, want.map(|x| (x.0.to_string(), x.1)).to_vec());
    let r = ask(&sh, json!({}));
    assert_eq!((r["now"].as_i64(), r["open"].as_u64(), r["last"][1].as_i64()), (Some(10_000_000 + want.iter().map(|x| x.1).sum::<i64>()), Some(20), Some(10_000_000)), "lines since the last reading: not confirmed yet");
    // the text of a row, and one kind alone
    let one = rows(&sh, json!({ "kind": KINDS.iter().position(|k| *k == "ships") }));
    assert_eq!((one.len(), one[0][0].as_str(), one[0][1].as_u64(), one[0][6].as_str().unwrap().contains("ShipyardBuy")), (1, Some(A), Some(8), true));
    let _ = fs::remove_dir_all(&d);
}
/// (the first question reads the Journals)
fn sh_ready(sh: &Arc<Shared>) -> Arc<Shared> { ask(sh, json!({})); Arc::clone(sh) }

#[test]
fn money_what_the_lines_do_not_say_has_its_own_row() {
    let d = tmp("rest");
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 1000), fuel("01T22:30:00", 100), ln("01T22:40:00", "ColonisationContribution", "\"MarketID\":1"), ln("01T22:41:00", "GameModeChange", "\"GameMode\":\"Operation\""), ln("01T22:42:00", "GameModeChange", "\"GameMode\":\"Open\"")]);
    put(&d, B, &[head("02T01:00:00", V), load("02T01:00:01", "One", 5900),
        // the balance of a transfer is a reading, a move is no gain and no expense
        ln("02T02:00:00", "CarrierBankTransfer", "\"Deposit\":900, \"PlayerBalance\":4950, \"CarrierBalance\":900"), fuel("02T02:01:00", 50)]);
    let sh = sh_ready(&open(&d));
    assert_eq!(all(&sh), own(&[("fuel", -100, 900), ("rest", 5000, 5900), ("rest", -50, 5850), ("bank", -900, 4950), ("fuel", -50, 4900)]));
    let r = ask(&sh, json!({ "tz": [[0, 3 * 3600]] }));
    adds_up(&r, &sh);
    // on a clock three hours ahead the fuel of 22:30 is of the next day, as the player sees it
    let days = r["list"].as_array().unwrap();
    assert_eq!((days.len(), r["spans"].clone()), (1, json!([2, 0, 0])));
    assert_eq!(ask(&sh, json!({ "tz": [[0, 0]] }))["list"].as_array().unwrap().iter().map(|d| d[1].as_i64().unwrap()).collect::<Vec<_>>(), [4900, 900]);
    let rest = rows(&sh, json!({ "kind": REST }));
    assert_eq!((rest.len(), rest[1][6].as_i64(), rest[1][7].clone()), (2, ts_of("01T10:00:01"), json!([1, 1, 0, 0, 0, 0, 0])), "the reading before, and what else was in between");
    let _ = fs::remove_dir_all(&d);
}
fn ts_of(s: &str) -> Option<i64> { lines::ts_secs(format!("2026-08-{s}Z").as_bytes()) }

#[test]
fn money_two_commanders_and_two_galaxies() {
    let d = tmp("who");
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 1000), fuel("01T10:01:00", 10), load("01T11:00:00", "Two", 50), fuel("01T11:01:00", 1)]);
    put(&d, B, &[head("02T10:00:00", V), fuel("02T10:00:01", 2), load("02T10:01:00", "One", 990)]);   // (a later part: its first lines are of the one before)
    put(&d, C, &[head("03T10:00:00", "3.8.0.1"), load("03T10:00:01", "One", 7), fuel("03T10:01:00", 3)]);
    let sh = sh_ready(&open(&d));
    let r = ask(&sh, json!({}));
    assert_eq!(r["who"], json!([{ "id": "F-One", "name": "One", "realm": 0 }, { "id": "F-Two", "name": "Two", "realm": 0 }, { "id": "F-One", "name": "One", "realm": 1 }]));
    assert_eq!((r["at"].as_u64(), r["now"].as_i64()), (Some(2), Some(4)), "who played last");
    let r = ask(&sh, json!({ "who": ["F-One", 0] }));
    assert_eq!((r["now"].as_i64(), r["spans"].clone()), (Some(990), json!([1, 1, 0])));
    let r = ask(&sh, json!({ "who": ["F-Two", 0] }));
    assert_eq!((r["now"].as_i64(), r["open"].as_u64()), (Some(47), Some(2)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn money_a_running_game_and_a_new_save() {
    let d = tmp("live");
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 1000)]);
    let sh = sh_ready(&open(&d));
    let s = ask(&sh, json!({}))["stamp"].as_u64().unwrap();
    let r = ask(&sh, json!({ "stamp": s }));
    assert!(r["stamp"].as_u64() == Some(s) && r.get("list").is_none(), "nothing new: no list");
    // half a line is no line yet, its other half brings it once
    let l = fuel("01T10:05:00", 40);
    add(&d, A, &l[..50]);
    assert_eq!(ask(&sh, json!({}))["now"], 1000);
    add(&d, A, &l[50..]);
    assert_eq!(ask(&sh, json!({}))["now"], 960);
    add(&d, A, &ln("01T10:06:00", "Music", "\"MusicTrack\":\"NoTrack\""));
    let s = ask(&sh, json!({}))["stamp"].as_u64().unwrap();
    add(&d, A, &ln("01T10:07:00", "Music", "\"MusicTrack\":\"NoTrack\""));
    assert_eq!(ask(&sh, json!({ "stamp": s }))["stamp"].as_u64(), Some(s), "a line without money changes nothing");
    assert_eq!(all(&sh).len(), 1);
    // a save begun again: the difference says so
    put(&d, B, &[head("02T10:00:00", V), ln("02T10:00:01", "ClearSavedGame", "\"Name\":\"One\", \"FID\":\"F-One\""), load("02T10:00:02", "One", 100)]);
    sh.keep_up(true, true);
    assert_eq!(all(&sh_ready(&sh)), own(&[("fuel", -40, 960), ("rest", -860, 100)]));
    assert_eq!(rows(&sh, json!({ "kind": REST }))[0][7][5], 1);
    sh.close();
    assert_eq!(ask(&sh, json!({}))["enabled"], false);
    let _ = fs::remove_dir_all(&d);
}

fn stat(ts: &str, wages: i64) -> String { ln(ts, "Statistics", &format!("\"Bank_Account\":{{ \"Current_Wealth\":5 }}, \"Crew\":{{ \"NpcCrew_TotalWages\":{wages} }}")) }
fn organic(ts: &str, n: i64) -> String { ln(ts, "SellOrganicData", &format!("\"BioData\":[ {{ \"Value\":{n}, \"Bonus\":0 }} ]")) }

/// The crew's share is said only where the game's own Statistics say it.
#[test]
fn money_the_crew_share_is_known_or_left_alone() {
    let d = tmp("crew");
    let wage = |ts: &str| ln(ts, "NpcCrewPaidWage", "\"Amount\":777");
    // 1: 6,000 taken of 100,000. 2: 540 were already out of the exploration line, only a rounding is left. 3: both, and 3 credits of rounding
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 1_000_000), stat("01T10:00:05", 50), organic("01T10:01:00", 100_000), wage("01T10:01:01"),
        load("01T11:00:00", "One", 1_094_000), stat("01T11:00:05", 6050), ln("01T11:01:00", "MultiSellExplorationData", "\"BaseValue\":9000, \"Bonus\":0, \"TotalEarnings\":8460"), wage("01T11:01:01"),
        load("01T12:00:00", "One", 1_102_459), stat("01T12:00:05", 6590), ln("01T12:01:00", "MultiSellExplorationData", "\"BaseValue\":9000, \"Bonus\":0, \"TotalEarnings\":8460"), organic("01T12:02:00", 1000), wage("01T12:02:01"),
        load("01T13:00:00", "One", 1_111_856), stat("01T13:00:05", 7190)]);
    // 4: no Statistics line at this end. 5: another sum than the count says
    put(&d, B, &[head("02T10:00:00", V), organic("02T10:00:01", 1000), wage("02T10:00:02"), load("02T10:01:00", "One", 1_112_796), organic("02T10:02:00", 1000), wage("02T10:02:01"),
        load("02T11:00:00", "One", 1_113_736), stat("02T11:00:05", 7310), organic("02T11:01:00", 1000), wage("02T11:01:01"), load("02T12:00:00", "One", 1_120_000), stat("02T12:00:05", 7370)]);
    // 6: the balance of a transfer ends a span too, the Statistics line comes later and no wage is in between
    put(&d, C, &[head("03T10:00:00", V), load("03T10:00:01", "One", 1_120_000), stat("03T10:00:05", 7370), organic("03T10:01:00", 1000), wage("03T10:01:01"), ln("03T10:02:00", "CarrierBankTransfer", "\"Deposit\":1000, \"PlayerBalance\":1119940"),
        load("03T11:00:00", "One", 1_119_940), stat("03T11:00:05", 7430)]);
    let sh = sh_ready(&open(&d));
    let got: Vec<(String, i64)> = all(&sh).into_iter().filter(|x| x.0 == "share" || x.0 == "rest").map(|x| (x.0, x.1)).collect();
    assert_eq!(got, [("share", -6000), ("rest", -1), ("share", -60), ("rest", -3), ("rest", -60), ("rest", -60), ("rest", 5264), ("share", -60)].map(|x| (x.0.to_string(), x.1)).to_vec());
    adds_up(&ask(&sh, json!({})), &sh);
    // (newest first: the transfer's own row shows the balance its line has, what the crew took came before it)
    let r = rows(&sh, json!({}));
    let i = r.iter().position(|x| x[4] == -1000).unwrap();
    assert_eq!([(r[i][3].as_u64(), r[i][5].as_i64()), (r[i + 1][3].as_u64(), r[i + 1][5].as_i64())], [(Some(KINDS.len() as u64 - 2), Some(1_119_940)), (Some(SHARE as u64), Some(1_120_940))]);
    let r = rows(&sh, json!({ "kind": REST }));
    assert_eq!((r[0][7][4].as_u64(), rows(&sh, json!({ "kind": SHARE }))[0][6].is_i64()), (Some(1), true), "not explained: the hint names the crew");
    let _ = fs::remove_dir_all(&d);
}

/// Before the game wrote ids: one name is one commander, unless two ids have it.
#[test]
fn money_a_name_without_an_id_is_the_same_commander() {
    let old = |ts: &str, n: &str, c: i64| ln(ts, "LoadGame", &format!("\"Commander\":\"{n}\", \"Credits\":{c}"));
    let id = |ts: &str, f: &str, c: i64| ln(ts, "LoadGame", &format!("\"FID\":\"{f}\", \"Commander\":\"One\", \"Credits\":{c}"));
    let d = tmp("fid");
    put(&d, A, &[head("01T10:00:00", V), old("01T10:00:01", "One", 100), fuel("01T10:01:00", 10)]);
    put(&d, B, &[head("02T10:00:00", V), id("02T10:00:01", "F1", 90)]);
    let r = ask(&open(&d), json!({}));
    assert_eq!((r["who"].as_array().unwrap().len(), r["who"][0]["id"].as_str(), r["spans"].clone(), r["first"][1].as_i64()), (1, Some("F1"), json!([1, 1, 0]), Some(100)));
    put(&d, C, &[head("03T10:00:00", V), id("03T10:00:01", "F2", 5)]);
    assert_eq!(ask(&open(&d), json!({}))["who"].as_array().unwrap().len(), 3, "two ids: nobody knows whose it was");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn money_a_journal_with_only_the_name_and_numbers_too_large() {
    let d = tmp("odd");
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 1000)]);
    put(&d, B, &[head("02T10:00:00", V), ln("02T10:00:01", "Commander", "\"FID\":\"F-Two\", \"Name\":\"Two\"")]);
    put(&d, C, &[ln("02T10:01:00", "Fileheader", "\"part\":2, \"gameversion\":\"4.3\""), fuel("02T10:02:00", 100), load("02T10:03:00", "Two", 50)]);
    let sh = sh_ready(&open(&d));
    let r = ask(&sh, json!({ "who": ["F-One", 0] }));
    assert_eq!((r["now"].as_i64(), r["open"].as_u64()), (Some(1000), Some(0)), "the fuel is not his");
    let m = i64::MAX;
    put(&d, C, &[head("03T10:00:00", V), load("03T10:00:01", "One", m), ln("03T10:01:00", "MarketSell", &format!("\"TotalSale\":{m}")), ln("03T10:01:01", "RefuelAll", &format!("\"Cost\":{}", i64::MIN)),
        ln("03T10:01:02", "SellOrganicData", &format!("\"BioData\":[ {{ \"Value\":{m}, \"Bonus\":{m} }}, {{ \"Value\":{m}, \"Bonus\":{m} }} ]")), (0..12).map(|i| ln(&format!("03T10:02:{i:02}"), "MarketSell", &format!("\"TotalSale\":{m}"))).collect(), load("03T11:00:00", "One", 7)]);
    let sh = open(&d);
    assert_eq!(ask(&sh, json!({}))["now"], 7);
    let _ = fs::remove_dir_all(&d);
}

/// Journals that are not read yet are no hole: the account begins with the newest unbroken run.
#[test]
fn money_a_library_half_read_tells_nothing_wrong() {
    let d = tmp("half");
    put(&d, A, &[head("01T10:00:00", V), load("01T10:00:01", "One", 1000), fuel("01T10:01:00", 100)]);
    // (more than what is read at once: this one goes to the thread, the newest first)
    put(&d, B, &[head("02T10:00:00", V), load("02T10:00:01", "One", 900), fuel("02T10:01:00", 100), ln("02T10:02:00", "Music", &format!("\"x\":\"{}\"", "y".repeat(3 << 20)))]);
    put(&d, C, &[head("03T10:00:00", V), load("03T10:00:01", "One", 800)]);
    let sh = open(&d);
    for _ in 0..500 {
        let r = sh.money_look(&json!({}));
        if r.get("spans").is_some() { assert_eq!((r["spans"][0].clone(), r["now"].clone()), (r["spans"][1].clone(), json!(800)), "never a rest while it reads"); }
        if r["run"] == false && r["spans"][0] == 2 { let _ = fs::remove_dir_all(&d); return; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("not read");
}

/// GRAVITAS_JOURNAL_DIR=<copy> [GV_MONEY_OUT=<file>] cargo test money_real_numbers -- --ignored --nocapture : the file goes to the second program, which counts for itself
#[test]
#[ignore]
fn money_real_numbers() {
    let d = PathBuf::from(std::env::var("GRAVITAS_JOURNAL_DIR").expect("GRAVITAS_JOURNAL_DIR = a copy of the Journals"));
    let t = Instant::now();
    let sh = open(&d);
    println!("library: {:?} ms", t.elapsed());
    let (t, mut first, mut worst) = (Instant::now(), None, std::time::Duration::ZERO);
    let r = loop {
        let q = Instant::now();
        let r = sh.money_look(&json!({ "tz": [[0, 3 * 3600]] }));
        worst = worst.max(q.elapsed());
        if r.get("now").is_some() && first.is_none() { first = Some(t.elapsed()); }
        if r["run"] == false && r["scanning"] == false && r.get("now").is_some() && r["read"] == r["of"] { break r; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    println!("first figures: {first:?}, all: {:?}, longest answer: {worst:?}, days {}, bytes of the answer {} (ms)", t.elapsed(), r["list"].as_array().unwrap().len(), r.to_string().len());
    adds_up(&r, &sh);
    let q = Instant::now();
    for _ in 0..100 { ask(&sh, json!({ "stamp": r["stamp"] })); }
    println!("nothing new: {:?} each, {} (ms)", q.elapsed() / 100, r["spans"]);
    let mut out = Vec::new();
    loop { let v = sh.money_rows(&json!({ "from": out.len(), "n": 200 })); let a = v["rows"].as_array().unwrap(); if a.is_empty() { break; } out.extend(a.iter().map(|x| json!([x[0], x[1], x[2], x[3], x[4], x[5], if x[3] == REST { x[6].clone() } else { json!(0) }]))); }
    println!("rows: {} read in {:?} ms", out.len(), q.elapsed());
    if let Ok(p) = std::env::var("GV_MONEY_OUT") { fs::write(p, json!({ "look": r, "rows": out }).to_string()).unwrap(); }
}
