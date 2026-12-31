//! The bond lines read in one pass (bonds.rs lines_of) against the reading of app 0.9.88, which is kept here word for word (`old`): the same lines, the same view().
//! cargo test bonds. With the real library: GRAVITAS_LIB=<a scratch copy of the Journals> cargo test one_pass_real -- --ignored --nocapture
use crate::bonds::*;

/// bonds.rs of app 0.9.88: every Journal read whole, and once more for its first lines.
mod old {
    use super::super::{json, s_of, Path, PathBuf, Value, TAGS};

    fn journals(folder: &Path) -> Vec<PathBuf> {
        crate::journal::journal_files(folder)
    }

    fn has(ln: &[u8], pat: &[u8]) -> bool {
        ln.windows(pat.len()).any(|w| w == pat)
    }

    /// Whose Journal this is: (CMDR, legacy game). Legacy and Odyssey Journals of one CMDR are different money (like claims.rs events_of).
    fn who_of(path: &Path) -> (Option<String>, Option<bool>) {
        let (mut cmdr, mut legacy): (Option<String>, Option<bool>) = (None, None);
        let Ok(t) = std::fs::read(path) else { return (cmdr, legacy) };
        for ln in t.split(|b| *b == b'\n').take(40) {
            let head = legacy.is_none() && has(ln, b"\"Fileheader\"");
            let who = cmdr.is_none() && (has(ln, b"\"Commander\"") || has(ln, b"\"LoadGame\""));
            if !head && !who { continue; }
            let Ok(e) = serde_json::from_slice::<Value>(ln.trim_ascii()) else { continue };
            match s_of(&e, "event") {
                "Fileheader" if legacy.is_none() => legacy = Some(matches!(s_of(&e, "gameversion").split('.').next().unwrap_or(""), "1" | "2" | "3")),
                "Commander" | "LoadGame" if cmdr.is_none() => {
                    let n = s_of(&e, "Name");
                    let n = if n.is_empty() { s_of(&e, "Commander") } else { n };
                    if !n.is_empty() { cmdr = Some(n.to_string()); }
                }
                _ => {}
            }
        }
        (cmdr, legacy)
    }

    pub fn scan_events(folder: &Path, skip: Option<&Path>) -> Vec<Value> {
        let files = journals(folder);
        let mine = skip.map(who_of).filter(|w| w.0.is_some()).or_else(|| files.last().map(|p| who_of(p)));
        let tags: Vec<Vec<u8>> = TAGS.iter().map(|t| format!("\"{t}\"").into_bytes()).collect();
        let mut out: Vec<Value> = Vec::new();
        for p in files {
            if skip.map(|s| s.file_name() == p.file_name()).unwrap_or(false) {
                continue;
            }
            if let Some(m) = &mine {
                let w = who_of(&p);
                if w.0.is_some() && &w != m {
                    continue;
                }
            }
            if crate::journal::too_big(&p) { continue; }
            let Ok(bytes) = std::fs::read(&p) else { continue };
            out.push(json!({"event": "Fileheader"}));
            for ln in bytes.split(|b| *b == b'\n') {
                if ln.len() > 1_000_000 || !tags.iter().any(|t| has(ln, t)) {
                    continue;
                }
                if let Ok(e) = serde_json::from_slice::<Value>(ln.trim_ascii()) {
                    out.push(e);
                }
            }
        }
        out
    }
}

/// What matters of the lines: every money line whole, with whether you were in a wing when it was written.
fn money(v: &[Value]) -> Vec<(bool, &Value)> {
    let mut wing = false;
    let mut out = Vec::new();
    for e in v {
        match s_of(e, "event") {
            "WingJoin" | "WingAdd" => wing = true,
            "WingLeave" | "LoadGame" | "Fileheader" => wing = false,
            ev if MONEY.contains(&ev) => out.push((wing, e)),
            _ => {}
        }
    }
    out
}

fn view(lines: &[Value], base: &str) -> String {
    view_of(lines.to_vec(), base)
}
fn view_of(lines: Vec<Value>, base: &str) -> String {
    let mut b = Bonds::default();
    b.past.now = lines;
    b.set_base(base);
    b.view().to_string()
}

fn same(folder: &Path, newest: Option<&Path>, what: &str) -> usize {
    let (was, is) = (old::scan_events(folder, newest), scan_events(folder, newest));
    assert!(money(&was) == money(&is), "{what}: {} money lines before, {} now", money(&was).len(), money(&is).len());
    for base in ["", "2026-12-01T10:30:00Z"] {
        assert_eq!(view(&was, base), view(&is, base), "{what}");
    }
    money(&is).len()
}

/// Journals of every ugly kind, with lines that end just before, on and just after the end of a piece.
#[test]
fn one_pass_gives_the_lines_the_old_reading_gave() {
    let runs: u64 = std::env::var("BONDS_RUNS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let dir = std::env::temp_dir().join(format!("gravitas_bonds_pass_{}", std::process::id()));
    let mut n = 0;
    for seed in 1..=runs {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut rnd = move |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
        let mut last = dir.clone();
        for i in 0..5 {
            let nl: &[u8] = if rnd(2) == 0 { b"\r\n" } else { b"\n" };
            let mut t: Vec<u8> = Vec::new();
            for k in 0..rnd(45) {
                if k == 0 || rnd(30) == 0 {
                    t.extend(format!("{{\"event\":\"Fileheader\",\"gameversion\":\"{}\"}}", ["4.0.0.1", "4.1", "3.8.0.0", ""][(rnd(9) / 2).min(3) as usize]).bytes());
                } else if (1..38).contains(&k) && rnd(9) == 0 || i == 4 && k == 1 {
                    let who = if i == 4 || rnd(4) > 0 { "Ada" } else { "Bob" };
                    t.extend(if rnd(3) > 0 { format!("{{\"event\":\"Commander\",\"Name\":\"{who}\"}}") } else { format!("{{ \"event\": \"LoadGame\", \"Commander\":\"{who}\", \"Ship\":\"x\" }}") }.bytes());
                } else {
                    match rnd(10) {
                        0 => t.extend(vec![b'x'; rnd(3000) as usize]),
                        1 => t.extend((0..rnd(300)).map(|_| rnd(256) as u8).filter(|b| *b != b'\n')),
                        2 => { let want = 256 * 1024 - 1000 + rnd(2000) as usize; if t.len() < want { let l = want - t.len(); t.extend(b"{\"event\":\"Scan\",\"p\":\""); t.extend(vec![b'p'; l]); t.extend(b"\"}"); } }
                        3 => t.extend(br#"{"event":"RedeemVoucher","Type":"CombatBond","Faction":"Red Ring","Amount":5}"#),
                        4 => t.extend(br#"{"event":"ReceiveText","Message":"FactionKillBond \"FactionKillBond\" "}"#),
                        5 => t.extend(br#"{"event":"WingJoin","Others":[ "LoadGame" ]}"#),
                        6 => t.extend(br#"{"event":"FactionKillBond","Reward":1,"Awardin"#),
                        7 if rnd(6) == 0 => { t.extend(b"{\"event\":\"FactionKillBond\",\"Reward\":7,\"AwardingFaction\":\"Far\",\"p\":\""); let l = 1_000_000 - 80 + rnd(40) as usize; t.extend(vec![b'p'; l]); t.extend(b"\"}"); }
                        _ => t.extend(format!("{{\"timestamp\":\"2026-12-01T10:{:02}:00Z\",\"event\":\"FactionKillBond\",\"Reward\":{},\"AwardingFaction\":\"$faction_X;\",\"AwardingFaction_Localised\":\"{}\"}}", rnd(60), rnd(900) + 1, ["Red Ring", "Blue Ring", "Ünite"][rnd(3) as usize]).bytes()),
                    }
                }
                t.extend(nl);
            }
            if rnd(3) == 0 { t.truncate(t.len().saturating_sub(rnd(60) as usize)); }
            last = dir.join(format!("Journal.2026-12-01T10000{i}.01.log"));
            std::fs::write(&last, t).unwrap();
        }
        // (the newest Journal names a CMDR here: without that the old reading left everything out, see older_tests.rs)
        if who_of(&last, &mut Vec::new()).unwrap().0.is_some() {
            n += same(&dir, Some(&last), &format!("seed {seed}"));
            n += same(&dir, None, &format!("seed {seed}, all"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("{runs} folders, {n} money lines compared");
    assert!(n > 100, "{n}");
}

/// The real library, with many different newest Journals: as if the app had been started after each of them.
#[test]
#[ignore]
fn one_pass_real_library() {
    let Some(dir) = std::env::var_os("GRAVITAS_LIB").map(PathBuf::from) else { println!("set GRAVITAS_LIB to a scratch copy of the Journals"); return };
    let files = crate::journal::journal_files(&dir);
    println!("{} Journals, {} money lines", files.len(), same(&dir, None, "all"));
    let named: Vec<&PathBuf> = files.iter().filter(|p| who_of(p, &mut Vec::new()).unwrap().0.is_some()).collect();
    println!("newest: {} money lines", same(&dir, named.last().map(|p| p.as_path()), "the newest left out"));
    // the lines are the same for the folder as a whole, so the figure is compared as it stood after every tenth Journal
    let (mut was, mut is, mut buf, mut n, mut owed) = (Vec::new(), Vec::new(), Vec::new(), 0, 0);
    let tags: Vec<Vec<u8>> = TAGS.iter().map(|t| format!("\"{t}\"").into_bytes()).collect();
    let re = Regex::new(&format!("\"(?:{})\"", TAGS.join("|"))).unwrap();
    for (i, p) in files.iter().enumerate() {
        let b = std::fs::read(p).unwrap();
        was.push(json!({"event": "Fileheader"}));
        is.push(json!({"event": "Fileheader"}));
        was.extend(b.split(|b| *b == b'\n').filter(|l| tags.iter().any(|t| memmem::find(l, t).is_some())).filter_map(|l| serde_json::from_slice::<Value>(l.trim_ascii()).ok()));
        read_pieces(p, &mut buf, |_| true, |piece| lines_in(piece, &re, &mut is)).unwrap();
        if i % 10 == 9 || i + 1 == files.len() {
            let v = view(&is, "");
            assert_eq!(view(&was, ""), v, "after {}", p.display());
            n += 1;
            owed += usize::from(!v.starts_with("{\"total\":0,"));
        }
    }
    println!("{n} views the same, {owed} of them with bonds owed");
}

/// One reading of GRAVITAS_LIB for the measuring script: SCAN=old or new. Prints what it found.
#[test]
#[ignore]
fn scan_once_for_measuring() {
    let Some(dir) = std::env::var_os("GRAVITAS_LIB").map(PathBuf::from) else { return };
    let newest = crate::journal::newest(&dir);
    let t0 = std::time::Instant::now();
    let v = if std::env::var("SCAN").as_deref() == Ok("old") { old::scan_events(&dir, newest.as_deref()) } else { scan_events(&dir, newest.as_deref()) };
    let ms = t0.elapsed().as_millis();
    println!("SCAN {{\"ms\": {ms}, \"lines\": {}, \"view\": {}}}", v.len(), view_of(v, "")); // (not a copy: the peak memory is the reading's own)
}
