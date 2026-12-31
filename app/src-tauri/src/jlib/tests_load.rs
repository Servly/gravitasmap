//! What a very long library costs (ignored tests, they only measure and print): 7,500 made-up Journals in a temp folder, or with GRAVITAS_JOURNAL_DIR=<folder> the Journals in it (read only).
//! (with GRAVITAS_JOURNAL_DIR the game's own folder is fine: nothing is written)
//! cargo test jlib_load -- --ignored --nocapture --test-threads=1
use super::near::near;
use super::*;
use std::fmt::Write;
use std::sync::atomic::AtomicBool;

/// what this process has read from files so far, and the memory it holds of its own (MB)
fn counters() -> (f64, f64) {
    use windows::Win32::System::{ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX}, Threading::{GetCurrentProcess, GetProcessIoCounters, IO_COUNTERS}};
    let (mut io, mut m) = (IO_COUNTERS::default(), PROCESS_MEMORY_COUNTERS_EX::default());
    unsafe {
        GetProcessIoCounters(GetCurrentProcess(), &mut io).unwrap();
        GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32).unwrap();
    }
    (io.ReadTransferCount as f64 / 1e6, m.PrivateUsage as f64 / 1e6)
}

/// 7,500 sessions of about 40 KB: jumps, trade, missions, merits (as many lines with money as real Journals have, 12), and Thargoids in every second one
fn made_up() -> PathBuf {
    let d = std::env::temp_dir().join(format!("gravitas_jlib_load_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (mut cr, mut merits) = (1_000_000i64, 0);
    for i in 0..7500usize {
        let day = format!("{:04}-{:02}-{:02}T{:02}", 2017 + i / 750, 1 + i % 750 / 63, 1 + i % 750 % 63 / 3, 4 + i % 3 * 6);
        let (mut t, mut s) = (0, String::with_capacity(50_000));
        let mut l = |ev: &str, rest: String| { t += 1; let _ = writeln!(s, "{{ \"timestamp\":\"{day}:{:02}:{:02}Z\", \"event\":\"{ev}\", {rest} }}", t / 60, t % 60); };
        l("Fileheader", "\"part\":1, \"Odyssey\":true, \"gameversion\":\"4.1.0.0\"".into());
        l("Commander", "\"FID\":\"F1\", \"Name\":\"Tester\"".into());
        l("LoadGame", format!("\"FID\":\"F1\", \"Commander\":\"Tester\", \"Credits\":{cr}, \"Ship\":\"python\", \"ShipID\":3"));
        l("Statistics", format!("\"Bank_Account\":{{ \"Current_Wealth\":{} }}, \"Crew\":{{ \"NpcCrew_TotalWages\":0 }}, \"pad\":\"{}\"", cr * 2, "0123456789 ".repeat(400)));
        l("Powerplay", format!("\"Power\":\"Test\", \"Rank\":5, \"Merits\":{merits}, \"TimePledged\":1000"));
        for k in 0..30 {
            l("FSDJump", format!("\"StarSystem\":\"Test Sector AB-C d{}\", \"SystemAddress\":{}, \"StarPos\":[1.0,2.0,3.0], \"JumpDist\":20.5, \"FuelUsed\":3.1, \"pad\":\"{}\"", i * 7 % 4000 + k, k, "Faction word ".repeat(40)));
            l("ReceiveText", "\"From\":\"\", \"Message\":\"$COMMS_entered:#name=Test;\", \"Channel\":\"npc\"".into());
            if k % 6 == 0 {
                l("RefuelAll", "\"Cost\":100, \"Amount\":3.1".into());
                l("MarketSell", "\"Type\":\"gold\", \"Count\":1, \"SellPrice\":9000, \"TotalSale\":9000, \"AvgPricePaid\":1".into());
                cr += 8900;
            }
            if k % 10 == 0 { l("MissionCompleted", format!("\"MissionID\":{}, \"Name\":\"Mission_Courier\", \"Reward\":500", i * 100 + k)); merits += 10; l("PowerplayMerits", format!("\"Power\":\"Test\", \"MeritsGained\":10, \"TotalMerits\":{}", merits)); cr += 500; }
            if i % 2 == 0 && k % 3 == 0 { l("FactionKillBond", format!("\"Reward\":{}, \"AwardingFaction\":\"$x;\", \"VictimFaction\":\"$faction_Thargoid;\"", if i >= 6000 { 24_000_000 } else { 80_000 })); }
        }
        l("Shutdown", "\"x\":1".into());
        std::fs::write(d.join(format!("Journal.{day}0000.01.log", day = &day)), &s).unwrap();
    }
    d
}

/// The longest time another page would have waited for the directory while `f` runs (ms), and how long `f` took (ms).
fn waits(sh: &Arc<Shared>, f: impl FnOnce()) -> (f64, f64) {
    let (go, sh2) = (Arc::new(AtomicBool::new(true)), Arc::clone(sh));
    let go2 = Arc::clone(&go);
    let h = std::thread::spawn(move || { let mut worst = 0f64; while go2.load(Ordering::SeqCst) { let t = Instant::now(); drop(lock(&sh2.lib)); worst = worst.max(t.elapsed().as_secs_f64() * 1e3); std::thread::yield_now(); } worst });
    std::thread::sleep(Duration::from_millis(5));
    let t = Instant::now();
    f();
    let took = t.elapsed().as_secs_f64() * 1e3;
    go.store(false, Ordering::SeqCst);
    (h.join().unwrap(), took)
}

#[test]
#[ignore]
fn jlib_load_numbers() {
    let (dir, own) = match std::env::var("GRAVITAS_JOURNAL_DIR") { Ok(d) => (PathBuf::from(d), false), Err(_) => (made_up(), true) };
    let sh = Shared::new(Some(dir.clone()));
    let t = Instant::now();
    sh.look();
    { let l = lock(&sh.lib); println!("directory: {} Journals, {:.0} MB, {} lines in {:?}, {:.1} MB held", l.files.len(), l.size() as f64 / 1e6, l.lines(), t.elapsed(), l.bytes() as f64 / 1e6);
      let (k, mut left) = (l.kinds.get("FactionKillBond").map_or(u16::MAX, |k| k as u16), 12u64 << 20);
      let new = l.files.iter().rev().take_while(|f| { let fits = f.size <= left; left = left.saturating_sub(f.size); fits }).count();
      println!("the newest 12 MB: {new} Journals; older ones with a kill bond: {}", l.files.iter().rev().skip(new).filter(|f| f.count_of(k) > 0).count()); }
    for q in ["basilik", "basilik", "zzzzqqqqzz"] {
        let (a, t) = (counters(), Instant::now());
        let r = near(&sh, q, 6);
        let b = counters();
        println!("near {q}: {:.1} ms, {:.1} MB read, memory {:+.1} MB, {r}", t.elapsed().as_secs_f64() * 1e3, b.0 - a.0, b.1 - a.1);
    }
    sh.idle();
    let pause = || std::thread::sleep(Duration::from_millis(3));
    let (mem, io, t) = (counters().1, counters().0, Instant::now());
    let m = loop { let r = sh.money_look(&json!({})); if r["run"] == false && r["scanning"] == false && r["stamp"].as_u64() > Some(0) { let r2 = sh.money_look(&json!({ "stamp": r["stamp"] })); if r2.get("list").is_none() { break r; } } pause(); };
    println!("money: {:.1} MB read in {:.0} ms, {:.1} MB held, {} rows", counters().0 - io, t.elapsed().as_secs_f64() * 1e3, counters().1 - mem, sh.money_rows(&json!({ "n": 1 }))["total"]);
    let (_, still) = waits(&sh, || { sh.money_look(&json!({ "stamp": m["stamp"] })); });
    for _ in 0..3 { sh.rev.fetch_add(1, Ordering::SeqCst); let (w, t) = waits(&sh, || { sh.money_look(&json!({ "stamp": m["stamp"] })); }); println!("money, the library moved and nothing is new in it: answer {t:.1} ms (nothing moved {still:.1}), the directory was not free for {w:.1} ms"); }
    let (mem, io, t) = (counters().1, counters().0, Instant::now());
    let m = loop { let r = sh.merits_look(&json!({})); if r["run"] == false && r["scanning"] == false && r["read"] == r["of"] { break sh.merits_look(&json!({ "stamp": 0 })); } pause(); };
    println!("merits: {:.1} MB read in {:.0} ms, {:.1} MB held, {} lines", counters().0 - io, t.elapsed().as_secs_f64() * 1e3, counters().1 - mem, m["lines"].as_array().map_or(0, Vec::len));
    for _ in 0..3 { sh.rev.fetch_add(1, Ordering::SeqCst); let (w, t) = waits(&sh, || { sh.merits_look(&json!({ "stamp": m["stamp"] })); }); println!("merits, the same: answer {t:.1} ms, not free for {w:.1} ms"); }
    let mem = counters().1;
    sh.stats_look(&json!({}));
    println!("statistics: {:.2} MB held", counters().1 - mem);
    let mem = counters().1;
    loop { let r = sh.figlog_look(&json!({ "block": "combat" })); if r["run"] == false && r["read"] == r["of"] { break; } pause(); }
    println!("figures of the log: {:.1} MB held", counters().1 - mem);
    let mem = counters().1;
    sh.idle();
    println!("idle: {:+.1} MB", counters().1 - mem);
    if own { let _ = std::fs::remove_dir_all(&dir); }
}
