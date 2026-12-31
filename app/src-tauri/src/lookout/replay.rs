//! Tests only: how many names of a wing are right, wrong or missing over real netLogs and Journals (scratch copies, never the game's folder).
//! LK_NETS and LK_JRNS: the two folders. LK_LAG: seconds a Journal line comes late. LK_TZ: hours the file names are ahead of UTC (default 3).
//! LK_SHOW: a part of one netLog's name, LK_FROM and LK_TO (HH:MM:SS): what the window showed, step by step. LK_OUT: a file for one line per case,
//! to compare two versions. Nothing printed or kept here holds a machine, user or commander number, an address or a name: only M1, P1.
//!
//! What is right is worked out apart from the app's own rules:
//! - machine to commander: the game's wake lines (`LeavesWake called for commander C`, then that machine leaves my Island), not used by the app.
//! - commander to name: a WingAdd that stands alone beside one `new member is C`. A = both of these. B = one of them and the group list. C = only what
//!   the app itself uses (the group list and the voice session), so it proves nothing. No answer = not known.
use super::*;
use std::collections::BTreeMap;

fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
fn stamp(s: &str) -> Option<i64> {
    let d: String = s.chars().take(19).filter(char::is_ascii_digit).collect();
    if d.len() < 14 { return None; }
    let n = |a: usize, b: usize| d[a..b].parse::<i64>().unwrap_or(0);
    Some(days(n(0, 4), n(4, 6), n(6, 8)) * 86400 + n(8, 10) * 3600 + n(10, 12) * 60 + n(12, 14))
}
fn num_after(l: &str, mark: &str) -> Option<u64> { l.find(mark).and_then(|i| digits(&l[i + mark.len()..])).map(|d| d.0) }
/// (`0x..` right after the mark, the number after the next `: `)
fn sess_after(l: &str, mark: &str) -> Option<(u64, u64)> {
    let r = &l[l.find(mark)? + mark.len()..];
    let (s, r) = r.trim_start().split_once(": ")?;
    Some((u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()?, digits(r)?.0))
}

struct Net { name: String, ev: Vec<(i64, String)> }
type Jr = Vec<(i64, Value)>;

fn load() -> (Vec<Net>, Jr) {
    let dir = |k: &str| { let mut v: Vec<PathBuf> = std::fs::read_dir(std::env::var(k).unwrap_or_else(|_| panic!("set {k}"))).unwrap().flatten().map(|e| e.path()).collect(); v.sort(); v };
    let tz: i64 = std::env::var("LK_TZ").ok().and_then(|t| t.parse().ok()).unwrap_or(3);
    let mut nets = Vec::new();
    for f in dir("LK_NETS") {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let Some(st) = name.strip_prefix("netLog.").and_then(stamp) else { continue };
        let st = st - tz * 3600;
        let (mut day, mut last) = (st.div_euclid(86400), st.rem_euclid(86400));
        let mut ev = Vec::new();
        for l in String::from_utf8_lossy(&std::fs::read(&f).unwrap()).lines() {
            let Some(t) = line_time(l).map(i64::from) else { continue };
            if t < last - 43200 { day += 1; }
            last = t;
            if l.contains("Session") || l.contains("[Wing]") || l.contains("[Operation") { ev.push((day * 86400 + t, l.to_string())); }
        }
        nets.push(Net { name, ev });
    }
    let first = nets.iter().filter_map(|n| n.ev.first()).map(|e| e.0).min().unwrap_or(0) - 86400;
    let mut jr = Vec::new();
    for f in dir("LK_JRNS") {
        let n = f.file_name().unwrap().to_string_lossy().to_string();
        if n.strip_prefix("Journal.").and_then(stamp).is_none_or(|t| t < first) { continue; }
        for l in String::from_utf8_lossy(&std::fs::read(&f).unwrap()).lines() {
            if !["\"Wing", "\"Commander\"", "\"LoadGame\""].iter().any(|k| l.contains(k)) { continue; }
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            if let Some(t) = v["timestamp"].as_str().and_then(stamp) { jr.push((t, v)); }
        }
    }
    jr.sort_by_key(|e| e.0);
    (nets, jr)
}

fn others(v: &Value) -> Vec<String> { v["Others"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect() }
/// the one with more than twice the votes of the next
fn clear_top<T: Clone + Ord>(m: &BTreeMap<T, usize>) -> Option<T> {
    let mut v: Vec<(usize, &T)> = m.iter().map(|(k, n)| (*n, k)).collect();
    v.sort_by(|a, b| b.cmp(a));
    (v.first()?.0 > 2 * v.get(1).map_or(0, |x| x.0)).then(|| v[0].1.clone())
}

/// (netLog, machine) -> (name, 'A' | 'B' | 'C')
fn truth(nets: &[Net], jr: &Jr) -> HashMap<(usize, u64), (String, char)> {
    let mine: HashSet<String> = jr.iter().filter_map(|(_, v)| v["Commander"].as_str().map(String::from)).collect();
    let adds: Vec<(i64, &str)> = jr.iter().filter(|(_, v)| v["event"] == "WingAdd").filter_map(|(t, v)| Some((*t, v["Name"].as_str()?))).filter(|a| !mine.contains(a.1)).collect();
    let joins: Vec<(i64, Vec<String>)> = jr.iter().filter(|(_, v)| v["event"] == "WingJoin").map(|(t, v)| (*t, others(v))).collect();
    let (mut solo, mut slot): (HashMap<u64, BTreeMap<String, usize>>, HashMap<u64, BTreeMap<String, usize>>) = Default::default();
    let mut user: HashMap<u64, u64> = HashMap::new(); // user -> commander
    let mut base = 0u64;
    let mut my_user = 0u64;
    for n in nets {
        let mut new: Vec<(i64, u64)> = Vec::new();
        let mut grp: Vec<u64> = Vec::new();
        for (t, l) in &n.ev {
            if let Some(c) = num_after(l, "new member is ") { if num_after(l, " I am ") != Some(c) { new.push((*t, c)); } }
            let cu = l.contains(" slot ").then(|| Some((num_after(l, " commander ")?, num_after(l, " user ")?))).flatten();
            if let Some((c, u)) = cu {
                user.insert(u, c);
                if l.contains("other slot") { grp.push(c); } else { my_user = u; }
            } else if !grp.is_empty() {
                let g = std::mem::take(&mut grp);
                let c: Vec<&Vec<String>> = joins.iter().filter(|j| (-1..=4).contains(&(t - j.0))).map(|j| &j.1).collect();
                if c.len() == 1 && c[0].len() == g.len() { for (c, n) in g.iter().zip(c[0]) { *slot.entry(*c).or_default().entry(n.clone()).or_default() += 1; } }
            }
            if let Some((s, _)) = sess_after(l, "IJoinSession:MyTalk: ") { if my_user > 0 { base = s - my_user; } }
        }
        for (t, c) in &new {
            if new.iter().any(|(a, d)| d != c && (a - t).abs() <= 6) { continue; }
            let near: HashSet<&str> = adds.iter().filter(|a| (a.0 - t).abs() <= 6).map(|a| a.1).collect();
            if near.len() == 1 { *solo.entry(*c).or_default().entry(near.into_iter().next().unwrap().to_string()).or_default() += 1; }
        }
    }
    let mut out = HashMap::new();
    for (fi, n) in nets.iter().enumerate() {
        let (mut wake, mut voice): (HashMap<u64, BTreeMap<u64, usize>>, HashMap<u64, BTreeMap<u64, usize>>) = Default::default();
        let (mut isl, mut talk): (u64, HashMap<u64, bool>) = Default::default();
        for (k, (t, l)) in n.ev.iter().enumerate() {
            if let Some((s, _)) = sess_after(l, "IJoinSession:Island: ") { isl = s; }
            if let Some(c) = num_after(l, "LeavesWake called for commander (") {
                if n.ev[k + 1..].iter().take(2).any(|q| q.1.contains("is in my location session")) {
                    let mut gone: HashSet<u64> = HashSet::new();
                    let mut torn = false;
                    for (a, q) in n.ev[k + 1..].iter().take(13) {
                        if a - t > 1 || q.contains("ILeftSession") { break; }
                        if q.contains("LeavesWake called") { torn = true; break; }
                        if let Some(r) = q.find(" LeftSession(").and_then(|i| q[i..].split_once("): ")) { if let Some((s, m)) = sess_after(r.1, "") { if s == isl { gone.insert(m); } } }
                    }
                    if gone.len() == 1 && !torn { *wake.entry(gone.into_iter().next().unwrap()).or_default().entry(c).or_default() += 1; }
                }
            }
            if let Some((s, _)) = sess_after(l, "IJoinSession:Talk: ") { talk.insert(s, false); }
            if let Some((s, m)) = sess_after(l, " JoinSession:Talk: ") { if let Some(x) = talk.get_mut(&s) { if !*x { *x = true; *voice.entry(m).or_default().entry(s.wrapping_sub(base)).or_default() += 1; } } }
        }
        for m in wake.keys().chain(voice.keys()).copied().collect::<HashSet<u64>>() {
            let w = wake.get(&m).and_then(clear_top);
            let v = voice.get(&m).and_then(clear_top).and_then(|u| user.get(&u).copied());
            if let (Some(a), Some(b)) = (w, v) { if a != b { println!("wake and voice disagree in file {fi}"); } }
            let Some(c) = w.or(v) else { continue };
            let s = solo.get(&c).and_then(clear_top);
            let g = slot.get(&c).and_then(clear_top);
            if let (Some(a), Some(b)) = (&s, &g) { if a != b { println!("alone and group list disagree"); } }
            let grade = match (w.is_some(), s.is_some()) { (true, true) => 'A', (false, false) => 'C', _ => 'B' };
            if let Some(n) = s.or(g) { out.insert((fi, m), (n, grade)); }
        }
    }
    out
}

#[derive(Default, Clone)]
struct Case { op: bool, group: usize, secs: [u32; 3], last: usize, guess: bool, first: Option<u32>, n: u32, size: usize }

#[test]
#[ignore]
fn replay_names() {
    let (nets, jr) = load();
    let truth = truth(&nets, &jr);
    let lag: i64 = std::env::var("LK_LAG").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
    let show = std::env::var("LK_SHOW").ok();
    let sec = |k: &str| std::env::var(k).ok().and_then(|t| line_time(&format!("{{{t}GMT")));
    let (from, to) = (sec("LK_FROM").unwrap_or(0), sec("LK_TO").unwrap_or(86400));
    let mut lines: Vec<String> = Vec::new();
    // [group I joined | the rest][outside | in an operation][A B C -][right wrong nameless]
    let mut sum = [[[[0usize; 3]; 4]; 2]; 2];
    let (mut ever_wrong, mut wrong_guess, mut wrong_sure) = (0, 0, 0);
    for (fi, n) in nets.iter().enumerate() {
        if show.as_ref().is_some_and(|s| !n.name.contains(s.as_str())) || !n.ev.iter().any(|e| e.1.contains("JoinSession:WingSession")) { continue; }
        let (a, b) = (n.ev[0].0, n.ev.last().unwrap().0);
        let j: Vec<&(i64, Value)> = jr.iter().filter(|e| e.0 >= a - 600 && e.0 <= b).collect();
        let base = Instant::now() + Duration::from_secs(1000);
        let mut l = Lookout::new();
        let (mut ni, mut ji) = (0, 0);
        let (mut part, mut group) = (0usize, 0usize);
        let mut cases: BTreeMap<(usize, u64), Case> = BTreeMap::new();
        let mut plab: HashMap<String, usize> = HashMap::new();
        let mut mlab: HashMap<u64, usize> = HashMap::new();
        let mut old = String::new();
        let mut had = false;
        for t in a..=b {
            let now = base + Duration::from_secs((t - a) as u64);
            let mut what: Vec<String> = Vec::new();
            while ji < j.len() && j[ji].0 + lag <= t {
                let v = &j[ji].1;
                if v["event"] == "WingJoin" { group = others(v).len(); }
                l.feed_journal(v, now);
                what.push(format!("{}{}", v["event"].as_str().unwrap_or(""), others(v).iter().map(String::as_str).chain(v["Name"].as_str()).filter(|_| v["event"] != "Commander").map(|x| { let k = plab.len() + 1; format!(" P{}", plab.entry(x.to_string()).or_insert(k)) }).collect::<String>()));
                ji += 1;
            }
            let s = ni;
            while ni < n.ev.len() && n.ev[ni].0 <= t { ni += 1; }
            if ni > s {
                let text: Vec<&str> = n.ev[s..ni].iter().map(|e| e.1.as_str()).collect();
                let op = l.op.is_some();
                l.read(&text.join("\n"), now);
                if text.iter().any(|x| x.contains("Preparing to load into op")) { part += 1; what.push("OPERATION STARTS".into()); }
                else if op && l.op.is_none() { part += 1; group = 0; what.push("OPERATION ENDS".into()); }
                else if had && l.wing.is_empty() { part += 1; }
            } else { l.tick(now); }
            had = !l.wing.is_empty();
            let mut line = String::new();
            for m in l.wing.iter().filter(|m| Some(**m) != l.me) {
                let shown = l.shown(m);
                let tr = truth.get(&(fi, *m));
                let state = match (shown, tr) { (None, _) => 2, (Some(s), Some(t)) if *s == t.0 => 0, (Some(_), Some(_)) => 1, _ => 0 };
                let k = mlab.len() + 1; let ml = *mlab.entry(*m).or_insert(k);
                let mut p = |x: &String| { let k = plab.len() + 1; format!("P{}", plab.entry(x.clone()).or_insert(k)) };
                line += &format!("  M{ml} {}{}{}", shown.map_or("Player N".into(), &mut p), if shown.is_some() && !l.names.contains_key(m) && !l.linked.contains_key(m) { " (order)" } else { "" }, tr.map_or(" [?]".into(), |t| format!(" [is {} {}]", p(&t.0), t.1)));
                let c = cases.entry((part, *m)).or_default();
                c.op = l.op.is_some(); c.group = group; c.secs[state] += 1; c.last = state; c.guess = shown.is_some() && !l.names.contains_key(m) && !l.linked.contains_key(m); c.n += 1; c.size = c.size.max(l.wing.len());
                if state != 2 && c.first.is_none() { c.first = Some(c.n - 1); }
            }
            let tod = t.rem_euclid(86400) as u32;
            if show.is_some() && (line != old || !what.is_empty()) && tod >= from && tod <= to { println!("{:02}:{:02}:{:02} {}\n         {}", tod / 3600, tod / 60 % 60, tod % 60, what.join(", "), line); }
            old = line;
        }
        for ((part, m), c) in &cases {
            if c.n < 8 { continue; }
            let g = truth.get(&(fi, *m)).map_or('-', |t| t.1);
            let gi = "ABC-".find(g).unwrap();
            // (a name that cannot be judged counts as "right" in the last column only: shown)
            sum[(c.group < 2) as usize][c.op as usize][gi][c.last] += 1;
            if c.secs[1] > 0 { ever_wrong += 1; }
            if c.last == 1 { if c.guess { wrong_guess += 1 } else { wrong_sure += 1 } }
            lines.push(format!("f{fi} part{part} M{} op={} group={} size={} truth={g} last={} guess={} right_s={} wrong_s={} none_s={} first={:?}", mlab[m], c.op, c.group, c.size, ["right", "wrong", "none"][c.last], c.guess, c.secs[0], c.secs[1], c.secs[2], c.first));
        }
    }
    println!("lag {lag} s. A: known apart from the app's rules, B: half, C: only by the app's own rule, -: not known (the first number is then 'a name shown')");
    for (i, w) in ["a group of 2 or 3 I joined, and its operation", "everything else"].iter().enumerate() { for (o, p) in ["outside an operation", "in an operation"].iter().enumerate() {
        println!("{w}, {p}: {}", "ABC-".chars().enumerate().map(|(k, c)| { let s = sum[i][o][k]; format!("{c} right {} wrong {} nameless {}", s[0], s[1], s[2]) }).collect::<Vec<_>>().join(" | "));
    } }
    println!("cases {}, a wrong name at any second {ever_wrong}, wrong at the end: by order {wrong_guess}, called sure {wrong_sure}", lines.len());
    if let Ok(f) = std::env::var("LK_OUT") { std::fs::write(f, lines.join("\n")).unwrap(); }
}

/// GRAVITAS started while the game was running: before every group I joined the netLog is cut 5 seconds before, read as at a start, and followed from there.
#[test]
#[ignore]
fn replay_names_opened_late() {
    let (nets, jr) = load();
    let truth = truth(&nets, &jr);
    let dir = std::env::temp_dir().join(format!("gv_lookout_late_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut joins, mut n) = (0, [0usize; 4]);
    for (fi, net) in nets.iter().enumerate() {
        for (tj, _) in jr.iter().filter(|e| e.1["event"] == "WingJoin" && others(&e.1).len() > 1) {
            let cut = net.ev.partition_point(|e| e.0 < tj - 5);
            if cut == 0 || net.ev.last().unwrap().0 < tj + 5 { continue; }
            std::fs::write(dir.join("netLog.2026-12-06T000000.01.log"), net.ev[..cut].iter().map(|e| e.1.clone() + "\n").collect::<String>()).unwrap();
            let mut l = Lookout::new();
            l.use_dir(dir.clone());
            l.poll();
            let (base, t0) = (Instant::now(), net.ev[cut - 1].0);
            joins += 1;
            let (mut ni, mut ji) = (cut, jr.partition_point(|e| e.0 < *tj));
            for t in *tj..=tj + 20 {
                let now = base + Duration::from_secs((t - t0) as u64);
                while ji < jr.len() && jr[ji].0 <= t { l.feed_journal(&jr[ji].1, now); ji += 1; }
                while ni < net.ev.len() && net.ev[ni].0 <= t { l.read(&net.ev[ni].1, now); ni += 1; }
                l.tick(now);
            }
            for m in l.wing.iter() { n[match (l.shown(m), truth.get(&(fi, *m))) { (Some(s), Some(t)) if *s == t.0 => 0, (Some(_), Some(_)) => 1, (None, _) => 2, _ => 3 }] += 1; }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("opened late, {joins} groups of 2 or 3: right {} wrong {} nameless {} shown but not known {}", n[0], n[1], n[2], n[3]);
}

/// What link.rs costs: every line it looks at in the biggest netLog, read ten times.
#[test]
#[ignore]
fn cost_of_the_link() {
    let f = std::fs::read_dir(std::env::var("LK_NETS").unwrap()).unwrap().flatten().max_by_key(|e| e.metadata().unwrap().len()).unwrap().path();
    let text = String::from_utf8_lossy(&std::fs::read(f).unwrap()).to_string();
    let (now, mut l) = (Instant::now(), Lookout::new());
    let t = Instant::now();
    for _ in 0..10 { l.link_lines(&text, now); }
    let link = t.elapsed() / 10;
    let t = Instant::now();
    for _ in 0..10 { l.replay = true; l.read(&text, now); }
    println!("{} KB, {} lines: link {link:?}, the reading there was before {:?}; held in memory: {} machines", text.len() / 1024, text.lines().count(), t.elapsed() / 10, l.link.machines().len());
}
