//! Tests of the Merits page's numbers (merits.rs). Every Journal here is made up in a temp folder. The one ignored test reads a copy of real Journals (GRAVITAS_JOURNAL_DIR).
use super::*;
use std::fs;
use std::io::Write;

const P: &str = "Zemina Torval";
fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("gv-jlib-merits-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
fn ln(ts: &str, ev: &str, rest: &str) -> String { format!("{{ \"timestamp\":\"2026-08-{ts}Z\", \"event\":\"{ev}\"{}{rest} }}\n", if rest.is_empty() { "" } else { ", " }) }
fn put(d: &Path, name: &str, lines: &[String]) { fs::write(d.join(name), lines.concat()).unwrap(); }
fn add(d: &Path, name: &str, text: &str) { fs::OpenOptions::new().append(true).open(d.join(name)).unwrap().write_all(text.as_bytes()).unwrap(); }
fn head(ts: &str) -> String { ln(ts, "Fileheader", "\"part\":1") }
fn who(ts: &str, n: &str) -> String { ln(ts, "Commander", &format!("\"FID\":\"F{}\", \"Name\":\"{n}\"", n.len())) }
fn gain(ts: &str, n: i64, total: i64) -> String { ln(ts, "PowerplayMerits", &format!("\"Power\":\"{P}\", \"MeritsGained\":{n}, \"TotalMerits\":{total}")) }
fn login(ts: &str, total: i64) -> String { ln(ts, "Powerplay", &format!("\"Power\":\"{P}\", \"Rank\":5, \"Merits\":{total}, \"TimePledged\":1000")) }
fn mode(ts: &str, m: &str) -> String { ln(ts, "GameModeChange", &format!("\"GameMode\":\"{m}\"")) }
fn sys(ts: &str, s: &str) -> String { ln(ts, "FSDJump", &format!("\"StarSystem\":\"{s}\"")) }
fn ask(sh: &Arc<Shared>, stamp: u64) -> Value {
    let mut r = sh.merits_look(&json!({ "stamp": stamp }));
    while r["run"] == true || r["scanning"] == true { std::thread::sleep(Duration::from_millis(2)); r = sh.merits_look(&json!({ "stamp": stamp })); }
    r
}
fn open(d: &Path) -> (Arc<Shared>, Value) { let sh = Shared::new(Some(d.to_path_buf())); sh.look(); let r = ask(&sh, 0); (sh, r) }
/// [gained, taken back, total, system, operation] of every line
fn lines(r: &Value) -> Vec<(i64, i64, i64, String, i64)> {
    r["lines"].as_array().unwrap().iter().map(|x| (x[3].as_i64().unwrap(), x[4].as_i64().unwrap(), x[5].as_i64().unwrap(), r["names"]["names"][x[6].as_u64().unwrap() as usize].as_str().unwrap_or("").to_string(), x[7].as_i64().unwrap())).collect()
}
fn credit(r: &Value) -> i64 { r["lines"].as_array().unwrap().iter().map(|x| x[3].as_i64().unwrap() - x[4].as_i64().unwrap()).sum() }
const A: &str = "Journal.2026-08-01T100000.01.log";
const B: &str = "Journal.2026-08-02T100000.01.log";

#[test]
fn merits_a_line_written_twice_counts_once() {
    let d = tmp("twice");
    // the second 500 did not move the total (the next line begins at 1,500), a login takes 40 back that no line explains whole
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 1000), sys("01T10:01:00", "Sol"), gain("01T10:02:00", 500, 1500), gain("01T10:02:00", 500, 2000), sys("01T10:03:00", "Achenar"), gain("01T10:05:00", 100, 1600)]);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 1560)]);
    let (sh, r) = open(&d);
    assert_eq!(lines(&r), vec![(500, 0, 1500, "Sol".into(), -1), (500, 500, 2000, "Sol".into(), -1), (100, 40, 1600, "Achenar".into(), -1)]);
    assert_eq!((credit(&r), r["gaps"].as_array().unwrap().len()), (560, 0));
    assert_eq!((r["who"][0]["total"].as_i64(), r["who"][0]["base"].as_i64(), r["who"][0]["rank"].as_i64(), r["who"][0]["logins"].as_u64()), (Some(1560), Some(1000), Some(5), Some(2)));
    // nothing new: only the progress is sent
    let s = r["stamp"].as_u64().unwrap();
    let r = ask(&sh, s);
    assert_eq!((r["stamp"].as_u64(), r["lines"].is_null()), (Some(s), true));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_a_line_is_unsure_only_when_it_could_be_another() {
    let d = tmp("unsure");
    // two lines of 30, one in each system, and the login says that one of the two did not count
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 0), sys("01T10:01:00", "Sol"), gain("01T10:02:00", 30, 30), sys("01T10:03:00", "Achenar"), gain("01T10:05:00", 30, 60), gain("01T10:06:00", 7, 67)]);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 37)]);
    let (_, r) = open(&d);
    assert_eq!(r["lines"].as_array().unwrap().iter().map(|x| (x[4].as_i64().unwrap(), x[11].as_u64().unwrap())).collect::<Vec<_>>(), vec![(0, 1), (30, 5), (0, 0)]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_of_operations_and_what_is_known_of_them() {
    let d = tmp("ops");
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 100), sys("01T10:00:03", "Sol"),
        mode("01T10:01:00", "Operation"), ln("01T10:01:05", "Location", "\"StarSystem\":\"Lave\""), gain("01T10:20:00", 40, 140), mode("01T10:21:00", "MainGame"),
        mode("01T11:00:00", "Operation"), mode("01T11:20:00", "MainGame"), gain("01T11:20:48", 42, 182),
        mode("01T12:00:00", "Operation"), mode("01T12:10:00", "Operation")]);
    let (sh, r) = open(&d);
    // [start, end, how, seen, later]
    let ops = |r: &Value| r["ops"].as_array().unwrap().iter().map(|x| (x[4].as_u64().unwrap(), x[5].as_u64().unwrap(), x[6].as_u64().unwrap())).collect::<Vec<_>>();
    assert_eq!(lines(&r), vec![(40, 0, 140, "Lave".into(), 0), (42, 0, 182, "Lave".into(), -1)]);
    assert_eq!(r["names"]["names"][r["ops"][0][7].as_u64().unwrap() as usize], "Lave", "the system of the operation, not the one it was joined from");
    // the first has a line and the total agrees with it, the second none: the total before the later line had not moved. The third ended without a total since, the fourth was running when the
    // Journal ended without a word (months ago: that game does not run any more).
    assert_eq!(ops(&r), vec![(1, 1, 0), (1, 1, 2), (2, 0, 0), (3, 0, 0)]);
    // the game is closed inside the fourth, and the next login says that the total did not move
    let s = r["stamp"].as_u64().unwrap();
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 182)]);
    sh.look();
    let r = ask(&sh, s);
    let from: Vec<u64> = r["from"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    assert_eq!((from[0], from[1], r["lines"].as_array().unwrap().len()), (2, 2, 0), "only what changed is sent");
    assert_eq!(ops(&r), vec![(2, 1, 0), (3, 1, 0)]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_gaps_new_beginnings_and_another_commander() {
    let d = tmp("gaps");
    // 200 more at the second login without a line, then another commander, then the first again: his span is his own
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 100), gain("01T10:02:00", 10, 110)]);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 310), gain("02T10:01:00", 5, 315)]);
    put(&d, "Journal.2026-08-03T100000.01.log", &[head("03T10:00:00"), who("03T10:00:01", "Someone Else"), login("03T10:00:02", 9000), gain("03T10:01:00", 1, 9001)]);
    put(&d, "Journal.2026-08-04T100000.01.log", &[head("04T10:00:00"), who("04T10:00:01", "Tester"), login("04T10:00:02", 315), gain("04T10:01:00", 5, 320), ln("04T10:02:00", "PowerplayLeave", &format!("\"Power\":\"{P}\"")),
        ln("04T10:03:00", "PowerplayJoin", "\"Power\":\"Li Yong-Rui\""), ln("04T10:04:00", "PowerplayMerits", "\"Power\":\"Li Yong-Rui\", \"MeritsGained\":8, \"TotalMerits\":8"),
        ln("04T10:05:00", "PowerplayDefect", "\"FromPower\":\"Li Yong-Rui\", \"ToPower\":\"Denton Patreus\""), ln("04T10:06:00", "PowerplayMerits", "\"Power\":\"Denton Patreus\", \"MeritsGained\":4, \"TotalMerits\":4")]);
    let (_, r) = open(&d);
    assert_eq!(r["gaps"], json!([[r["gaps"][0][0], 200, 0]]));
    assert_eq!(credit(&r), 10 + 5 + 1 + 5 + 8 + 4);
    assert_eq!(r["who"].as_array().unwrap().iter().map(|w| (w["name"].as_str().unwrap(), w["total"].as_i64().unwrap())).collect::<Vec<_>>(), vec![("Tester", 4), ("Someone Else", 9001)]);
    assert_eq!(r["last"], 0);
    // the total fell by more than was earned since the login: a new beginning, no line loses anything
    put(&d, "Journal.2026-08-05T100000.01.log", &[head("05T10:00:00"), who("05T10:00:01", "Someone Else"), login("05T10:00:02", 20)]);
    let (_, r) = open(&d);
    assert_eq!((credit(&r), r["gaps"][1][1].as_i64()), (33, Some(-8981)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_the_old_powerplay_is_left_out_and_a_later_part_goes_on() {
    let d = tmp("old");
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), ln("01T10:00:02", "Powerplay", &format!("\"Power\":\"{P}\", \"Rank\":2, \"Merits\":750, \"Votes\":0, \"TimePledged\":5")), sys("01T10:01:00", "Sol"), gain("01T10:02:00", 10, 60), mode("01T10:03:00", "Operation")]);
    put(&d, "Journal.2026-08-01T100000.02.log", &[ln("01T11:00:00", "Fileheader", "\"part\":2"), gain("01T11:02:00", 10, 70), mode("01T11:03:00", "MainGame"), ln("01T11:05:00", "Shutdown", "")]);
    let (_, r) = open(&d);
    assert_eq!(lines(&r), vec![(10, 0, 60, "Sol".into(), -1), (10, 0, 70, "Sol".into(), 0)]);
    assert_eq!((r["who"][0]["base"].as_i64(), r["ses"].as_array().unwrap().len(), r["gaps"].as_array().unwrap().len()), (Some(50), 1, 0));
    assert_eq!((r["ops"][0][4].as_u64(), r["ses"][0][2].as_i64().unwrap() > 0), (Some(1), true));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_follow_a_growing_journal_and_a_half_written_line() {
    let d = tmp("grow");
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 0), gain("01T10:02:00", 10, 10)]);
    let (sh, r) = open(&d);
    let mut stamp = r["stamp"].as_u64().unwrap();
    let next = gain("01T10:03:00", 5, 15);
    add(&d, A, &next[..60]);
    sh.look();
    let r = ask(&sh, stamp);
    assert!(r["lines"].is_null(), "half a line is nothing yet: {r}");
    add(&d, A, &next[60..]);
    for (i, t) in (0..20).zip((20..).step_by(5)) { if i > 0 { add(&d, A, &gain(&format!("01T10:04:{:02}", i), 5, t - 5)); } sh.look(); let r = ask(&sh, stamp); assert_eq!((r["from"][0].as_u64(), r["lines"].as_array().unwrap().len()), (Some(1 + i), 1)); stamp = r["stamp"].as_u64().unwrap(); }
    let r = ask(&sh, 0);
    assert_eq!((credit(&r), r["lines"][20][1].as_u64()), (110, Some(23)));
    // the library is closed: everything goes. The same question later gets the whole list again
    sh.close();
    assert_eq!(ask(&sh, stamp)["enabled"], false);
    let _ = fs::remove_dir_all(&d);
}

/// [taken back, why] of every line
fn whys(r: &Value) -> Vec<(i64, u64)> { r["lines"].as_array().unwrap().iter().map(|x| (x[4].as_i64().unwrap(), x[11].as_u64().unwrap())).collect() }
const UN: u64 = super::merits::UNSURE as u64;
const OP: u64 = super::merits::OPEN as u64;
const TK: u64 = super::merits::TAKEN as u64;

#[test]
fn merits_the_newest_burst_is_open_until_a_total_agrees() {
    let d = tmp("open");
    // the last two lines say the same in the same second, and nothing after them says whether both count
    let first = [head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 100), sys("01T10:00:03", "Sol"), gain("01T10:01:00", 41, 141), gain("01T10:09:00", 13, 154), gain("01T10:09:00", 13, 167)];
    put(&d, A, &first);
    let (sh, r) = open(&d);
    assert_eq!((whys(&r), r["who"][0]["open"].as_i64()), (vec![(0, 0), (0, 0), (0, OP)], Some(13)));
    // a line alone agrees: both counted, nothing is open any more
    add(&d, A, &gain("01T10:12:00", 5, 172));
    sh.look();
    let r = ask(&sh, 0);
    assert_eq!((whys(&r), r["who"][0]["open"].as_i64()), (vec![(0, 0); 4], Some(0)));
    // or the next login says that one did not
    put(&d, A, &first);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 154)]);
    let (_, r) = open(&d);
    assert_eq!((whys(&r), r["who"][0]["open"].as_i64()), (vec![(0, 0), (0, 0), (13, 0)], Some(0)));
    // a block written twice, and a burst without any repeat: both open. A line that stands alone is not
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 0), gain("01T10:01:00", 7, 7), gain("01T10:02:00", 25, 32), gain("01T10:02:00", 6, 38), gain("01T10:02:01", 25, 63), gain("01T10:02:01", 6, 69)]);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester")]);
    let (_, r) = open(&d);
    assert_eq!((whys(&r), r["who"][0]["open"].as_i64()), (vec![(0, 0), (0, 0), (0, OP), (0, OP), (0, OP)], Some(37)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_taken_back_are_called_doubled_only_when_they_are() {
    let d = tmp("fall");
    let run = |l: &[String], total: i64| { put(&d, A, &[&[head("01T10:00:00"), who("01T10:00:01", "Tester")], l].concat()); put(&d, B, &[head("06T10:00:00"), who("06T10:00:01", "Tester"), login("06T10:00:02", total)]); open(&d).1 };
    let two = |base: i64| vec![login("01T10:00:02", base), gain("01T10:10:00", 200, base + 200), gain("01T11:10:00", 300, base + 500)];
    // the total fell to nothing: a new beginning. The 500 stay earned
    let r = run(&two(0), 0);
    assert_eq!((whys(&r), r["gaps"][0][1].as_i64(), credit(&r), r["who"][0]["total"].as_i64()), (vec![(0, 0), (0, 0)], Some(-500), 500, Some(0)));
    // it fell to where the login began: the game counts none of them, but does not say why
    let r = run(&two(1000), 1000);
    assert_eq!((whys(&r), r["gaps"].as_array().unwrap().len()), (vec![(200, UN | TK), (300, UN | TK)], 0));
    // it fell by the last line, that is no repeat and stands alone; and by a part of what was earned (it could be of either line)
    assert_eq!(whys(&run(&two(1000), 1200)), vec![(0, 0), (300, UN | TK)]);
    assert_eq!(whys(&run(&two(1000), 1100)), vec![(100, UN), (300, UN | TK)]);
    // written twice: a pair, a line and its two parts, the very same line (from nothing on too)
    assert_eq!(whys(&run(&[login("01T10:00:02", 0), gain("01T10:10:00", 8, 8), gain("01T10:10:00", 8, 16)], 8)), vec![(0, 0), (8, 0)]);
    assert_eq!(whys(&run(&[login("01T10:00:02", 0), gain("01T10:10:00", 23, 23), gain("01T10:10:00", 16, 39), gain("01T10:10:00", 7, 46)], 23)), vec![(0, 0), (16, 0), (7, 0)]);
    assert_eq!(whys(&run(&[login("01T10:00:02", 0), gain("01T10:10:00", 10, 10), gain("01T10:10:00", 10, 10), gain("01T10:20:00", 5, 15)], 15)), vec![(10, 0), (0, 0), (0, 0)]);
    // the pair is found, not the newer lines that make the same number by chance
    assert_eq!(whys(&run(&[login("01T10:00:02", 0), gain("01T10:10:00", 20, 20), gain("01T10:10:01", 15, 35), gain("01T10:10:01", 15, 50), gain("01T10:10:01", 8, 58), gain("01T10:10:01", 11, 69), gain("01T10:10:01", 12, 81), gain("01T10:10:01", 8, 89)], 66)),
        vec![(0, 0), (0, 0), (15, 0), (8, 0), (0, 0), (0, 0), (0, 0)]);
    // 30 before midnight and 30 after it, one did not count: neither day is sure
    assert_eq!(whys(&run(&[login("01T20:00:02", 0), gain("01T20:50:00", 30, 30), gain("01T21:05:00", 30, 60), gain("01T21:10:00", 7, 67)], 37)), vec![(0, UN), (30, UN | TK), (0, 0)]);
    // numbers no game writes are no lines of it
    assert_eq!(whys(&run(&[login("01T10:00:02", 0), gain("01T10:10:00", 5, i64::MIN + 2), gain("01T10:11:00", i64::MAX, 5), gain("01T10:12:00", 5, 5)], 5)), vec![(0, 0)]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_what_is_said_of_an_operation_is_true() {
    let d = tmp("seen");
    let seen = |r: &Value| r["ops"].as_array().unwrap().iter().map(|x| x[5].as_u64().unwrap()).collect::<Vec<_>>();
    // 100 more came inside it without a line, and the next login agrees with that total: it stays "rose"
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), login("01T10:00:02", 100), mode("01T10:01:00", "Operation"), gain("01T10:10:00", 40, 240), mode("01T10:20:00", "MainGame"), ln("01T10:30:00", "Shutdown", "")]);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 240)]);
    assert_eq!(seen(&open(&d).1), vec![2]);
    // no Powerplay line at the login: he is not pledged. The LoadGame line after it changes nothing
    let load = |ts: &str| ln(ts, "LoadGame", "\"FID\":\"F6\", \"Commander\":\"Tester\"");
    put(&d, A, &[head("01T10:00:00"), who("01T10:00:01", "Tester"), load("01T10:00:02"), mode("01T10:01:00", "Operation"), mode("01T10:20:00", "MainGame")]);
    put(&d, B, &[head("02T10:00:00"), who("02T10:00:01", "Tester"), login("02T10:00:02", 50), load("02T10:00:03"), mode("02T10:01:00", "Operation"), mode("02T10:20:00", "MainGame"),
        ln("02T10:21:00", "PowerplayLeave", &format!("\"Power\":\"{P}\"")), mode("02T10:22:00", "Operation"), mode("02T10:23:00", "MainGame")]);
    assert_eq!(seen(&open(&d).1), vec![3, 4, 3], "not pledged; no total will come any more; not pledged");
    // the Journals begin in the middle of a session: nothing is known from before
    fs::remove_file(d.join(A)).unwrap();
    fs::remove_file(d.join(B)).unwrap();
    put(&d, "Journal.2026-08-01T100000.02.log", &[ln("01T11:00:00", "Fileheader", "\"part\":2"), mode("01T11:01:00", "Operation"), mode("01T11:03:00", "MainGame"), gain("01T11:05:00", 3, 90)]);
    assert_eq!(seen(&open(&d).1), vec![4]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn merits_every_start_of_the_game_is_a_session() {
    let d = tmp("starts");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let at = |s: i64, ev: &str, rest: &str| format!("{{ \"timestamp\":\"{}\", \"event\":\"{ev}\"{}{rest} }}\n", String::from_utf8_lossy(&lines::stamp(now + s)), if rest.is_empty() { "" } else { ", " });
    let me = "\"FID\":\"F6\", \"Name\":\"Tester\"";
    let pp = format!("\"Power\":\"{P}\", \"Rank\":5, \"Merits\":100, \"TimePledged\":9");
    // the game was killed inside an operation. Two minutes later nobody can know that yet
    put(&d, A, &[at(-900, "Fileheader", "\"part\":1"), at(-899, "Commander", me), at(-898, "Powerplay", &pp), at(-600, "GameModeChange", "\"GameMode\":\"Operation\"")]);
    add(&d, A, &at(-120, "Music", "\"MusicTrack\":\"x\""));
    let (sh, r) = open(&d);
    assert_eq!((r["ops"][0][4].as_u64(), r["ses"][0][2].as_i64()), (Some(0), Some(0)));
    // the next start, still in the menu, ends both, and is no session of anybody yet
    put(&d, B, &[at(-60, "Fileheader", "\"part\":1"), at(-59, "Music", "\"MusicTrack\":\"MainMenu\"")]);
    sh.keep_up(false, true);
    let r = ask(&sh, 0);
    assert_eq!((r["ops"][0][4].as_u64(), r["ops"][0][3].as_i64(), r["ses"][0][2].as_i64()), (Some(3), Some(now - 120), Some(now - 120)));
    assert_eq!(r["ses"].as_array().unwrap().iter().map(|s| s[3].as_i64().unwrap()).collect::<Vec<_>>(), vec![0, u32::MAX as i64]);
    // a start without a line about merits is a session of the commander who played (his name comes from the directory)
    add(&d, B, &at(-30, "Commander", me));
    sh.look();
    let r = ask(&sh, 0);
    assert_eq!(r["ses"].as_array().unwrap().iter().map(|s| (s[3].as_i64().unwrap(), s[2].as_i64().unwrap() == 0)).collect::<Vec<_>>(), vec![(0, false), (0, true)]);
    let _ = fs::remove_dir_all(&d);
}

/// Every login span of real Journals: what the lines are worth together must be the difference of the two totals. Spans where adding up the lines gives another
/// number are listed one by one. GRAVITAS_JOURNAL_DIR=<a copy> cargo test merits_real_numbers -- --ignored --nocapture
#[test]
#[ignore]
fn merits_real_numbers() {
    let dir = PathBuf::from(std::env::var("GRAVITAS_JOURNAL_DIR").expect("GRAVITAS_JOURNAL_DIR"));
    let sh = Shared::new(Some(dir.clone()));
    let t = std::time::Instant::now();
    sh.look();
    println!("directory {:.2} s", t.elapsed().as_secs_f64());
    let t = std::time::Instant::now();
    let r = sh.merits_look(&json!({ "stamp": 0 }));
    println!("first answer {:.1} ms, to read {}", t.elapsed().as_secs_f64() * 1e3, r["of"]);
    let r = ask(&sh, 0);
    println!("all read {:.2} s, answer {} KB", t.elapsed().as_secs_f64(), r.to_string().len() / 1024);
    let mut worst = 0f64;
    for _ in 0..50 { let t = std::time::Instant::now(); ask(&sh, r["stamp"].as_u64().unwrap()); worst = worst.max(t.elapsed().as_secs_f64() * 1e3); }
    println!("nothing new: worst {worst:.2} ms");
    let t = std::time::Instant::now();
    { let mut g = lock(&sh.merits); let lib = lock(&sh.lib); g.settle_again(&lib); }
    println!("the whole sum made again {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
    // a plain second reading, by the logins alone
    let mut names: Vec<(String, PathBuf)> = fs::read_dir(&dir).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).filter(|x| x.0.starts_with("Journal.")).collect();
    names.sort_by_key(|x| lock(&sh.lib).index_of(&x.0));
    // (a span is known by the numbers of its lines, counted in the order of the files: copies of Journals have the same times)
    let (mut spans, mut start): (Vec<(String, usize, usize, i64, i64)>, HashMap<(String, String), (String, usize, i64)>) = (Vec::new(), HashMap::new());
    let mut nth = 0usize;
    let (mut me, mut naive_of) = (String::new(), HashMap::<(String, String), i64>::new());
    for (_, p) in &names {
        for l in fs::read_to_string(p).map(|s| s.lines().map(String::from).collect::<Vec<_>>()).unwrap_or_else(|_| String::from_utf8_lossy(&fs::read(p).unwrap()).lines().map(String::from).collect()) {
            if !(l.contains("\"event\":\"Powerplay") || l.contains("\"event\":\"Commander\"")) { continue; }
            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
            let (s, i) = (|k: &str| v[k].as_str().unwrap_or("").to_string(), |k: &str| v[k].as_i64().unwrap_or(0));
            match v["event"].as_str().unwrap() {
                "Commander" => me = s("FID"),
                // (a new pledge begins at nothing: no span goes over it)
                "PowerplayJoin" | "PowerplayLeave" | "PowerplayDefect" => { start.retain(|k, _| k.0 != me); naive_of.retain(|k, _| k.0 != me); }
                "PowerplayMerits" => { nth += 1; *naive_of.entry((me.clone(), s("Power"))).or_insert(0) += i("MeritsGained"); }
                "Powerplay" if v.get("Votes").is_none() => {
                    let k = (me.clone(), s("Power"));
                    let sum = naive_of.insert(k.clone(), 0).unwrap_or(0);
                    if let Some((ts, n0, m0)) = start.insert(k, (s("timestamp"), nth, i("Merits"))) { spans.push((ts, n0, nth, i("Merits") - m0, sum)); }
                }
                _ => {}
            }
        }
    }
    let g = lock(&sh.merits);
    let m = g.model();
    let (mut bad, mut wrong) = (0, 0);
    assert_eq!(nth, m.gains.len(), "every merit line is known");
    for (ts, n0, n1, truth, naive) in &spans {
        let l: Vec<_> = m.gains[*n0..*n1].iter().collect();
        let credited: i64 = l.iter().map(|x| x.gained - x.back).sum();
        if credited != *truth { bad += 1; println!("NOT EXPLAINED {ts}: lines {credited}, totals {truth}"); }
        if naive != truth {
            wrong += 1;
            if wrong > 40 { continue; }
            let hms = |t: i64| String::from_utf8_lossy(&lines::stamp(t)[11..19]).into_owned();
            let back: Vec<String> = l.iter().filter(|x| x.back > 0).map(|x| format!("{} {}/{}{}", hms(x.t), x.back, x.gained, ["", "?", "o", "o?", "t", "t?", "to", "to?"][x.why as usize])).collect();
            println!("{ts}: added up {naive}, true {truth}, taken back {} in {} lines: {}", naive - truth, back.len(), if back.len() > 9 { format!("{} ... {}", back[..5].join(", "), back[back.len() - 3..].join(", ")) } else { back.join(", ") });
        }
    }
    let late = spans.iter().filter(|s| s.0.as_str() >= "2026-11-01").count();
    println!("{} login spans ({late} since November), {} agree, {bad} do not, adding up is wrong in {wrong}; gaps {:?}", spans.len(), spans.len() - bad, m.gaps);
    println!("{} lines, {} unsure, {} operations: seen {:?}, with a line {}, with a later line {}; {} sessions, commanders {}", m.gains.len(), m.gains.iter().filter(|x| x.why & 1 > 0).count(), m.ops.len(),
        (0..5).map(|k| m.ops.iter().filter(|o| o.seen == k).count()).collect::<Vec<_>>(), (0..m.ops.len()).filter(|o| m.gains.iter().any(|g| g.op == *o as i32)).count(), m.ops.iter().filter(|o| o.later > 0).count(), m.ses.len(), m.who.len());
    assert!(spans.len() > 10 && bad == 0);
}
