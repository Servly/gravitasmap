//! Journal library, part 9c: what lines say together (fig_log.rs). One thing that happened is one row: the kill of a player and its pay, a death and its rebuy, an attack
//! and the crime it was, a signal and the drop at it. A mission is taken in one Journal and handed in in another. The lists of engineers and ranks the game writes at every
//! start are compared, a difference no line of its own told is a row that says "seen at the start of the game".
use super::read::Facts;
use super::row::{f, k, In, ListK, Mis, MisK, Row};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// two lines about the same moment of a fight (seconds)
const SAME: i64 = 3;
/// an attack is written as a crime a few seconds before or after the loss, an interdiction up to two minutes before its end
const ATTACK: i64 = 15;
const TETHER: i64 = 120;
/// a ship destroys itself some seconds after the button (31 were seen, in an SRV)
const FUSE: i64 = 45;

/// The rows of `v` around row `i`, at most `s` seconds away.
fn near(v: &[Row], i: usize, s: i64) -> impl Iterator<Item = usize> + '_ {
    let t = v[i].t;
    let back = (0..i).rev().take_while(move |j| (t - v[*j].t).abs() <= s);
    back.chain((i + 1..v.len()).take_while(move |j| (v[*j].t - t).abs() <= s))
}
fn who_name(who: &str) -> &str { who.split('\u{1}').nth(1).unwrap_or(who) }

/// A commander in one galaxy: the live game (0), Legacy (1) and a test version (2) have each their own ranks, engineers and missions, although the id is the same.
pub(super) struct Who { pub key: String, pub name: String, pub realm: u8, /// how the Journals write him
    pub raw: Vec<String> }
/// Everybody in the library, and who is meant by what a Journal says.
#[derive(Default)]
pub(super) struct Whos { pub list: Vec<Who>, of: HashMap<String, usize> }
/// (lines before any login)
const NOBODY: usize = usize::MAX;
impl Whos {
    /// A Journal of before 2019 has only the name. It is the commander with an id who has this name, when that is exactly one.
    pub(super) fn of(all: &[(&str, Option<&Facts>)]) -> Whos {
        let raws = || all.iter().filter_map(|x| x.1).flat_map(|x| x.whos.iter().map(|w| x.names[*w as usize].as_str()));
        let cut = |raw: &str| { let mut p = raw.split('\u{1}').map(str::to_string); (p.next().unwrap_or_default(), p.next().unwrap_or_default(), p.next().and_then(|x| x.parse::<u8>().ok()).unwrap_or(0)) };
        let mut ids: HashMap<String, HashSet<String>> = HashMap::new();
        for raw in raws().collect::<HashSet<_>>() { let (id, name, _) = cut(raw); if !id.is_empty() { ids.entry(name).or_default().insert(id); } }
        let (mut w, mut at) = (Whos::default(), HashMap::<String, usize>::new());
        for raw in raws() {
            if let Some(i) = w.of.get(raw) { let name = who_name(raw); if w.list[*i].name != name { w.list[*i].name = name.to_string(); } continue; }
            let (mut id, name, realm) = cut(raw);
            if id.is_empty() { id = match ids.get(&name) { Some(x) if x.len() == 1 => x.iter().next().cloned().unwrap_or_default(), _ => name.clone() }; }
            let key = format!("{id}|{realm}");
            let i = *at.entry(key.clone()).or_insert_with(|| { w.list.push(Who { key, name: String::new(), realm, raw: Vec::new() }); w.list.len() - 1 });
            w.list[i].name = name;
            w.list[i].raw.push(raw.to_string());
            w.of.insert(raw.to_string(), i);
        }
        w
    }
    pub(super) fn get(&self, raw: &str) -> Option<&Who> { self.of.get(raw).map(|i| &self.list[*i]) }
    fn at(&self, x: &Facts, who: u16) -> usize { self.of.get(x.names[who as usize].as_str()).copied().unwrap_or(NOBODY) }
}

/// A death and the rebuy that stands in a later Journal (he left the game before he chose). `rebuy`: [line of the death, cost, what he chose], `gone`: the lines that are told there.
#[derive(Default, PartialEq, Debug)]
pub(super) struct Link { rebuy: Vec<(u32, i64, String)>, gone: Vec<u32> }
/// `all`: the Journals, oldest first, None = one that is not read (whose rebuy comes behind it nobody knows then).
pub(super) fn rebuys(all: &[(&str, Option<&Facts>)], w: &Whos) -> HashMap<String, Link> {
    let mut out: HashMap<String, Link> = HashMap::new();
    let mut open: HashMap<usize, (usize, u32)> = HashMap::new();
    for (i, (name, x)) in all.iter().enumerate() {
        let Some(x) = x else { open.clear(); continue };
        for r in &x.combat {
            if r.k == k::DIED { open.insert(w.at(x, r.who), (i, r.line)); }
            else if r.k == k::REBUY { if let Some((j, line)) = open.remove(&w.at(x, r.who)).filter(|o| o.0 != i) {
                out.entry(all[j].0.to_string()).or_default().rebuy.push((line, r.n, x.names[r.d as usize].clone()));
                out.entry(name.to_string()).or_default().gone.push(r.line);
            } }
        }
    }
    out
}

/// The fights of one Journal, one row each, in the order of the lines, and the names that stand behind those of the Journal.
pub(super) fn fights(x: &Facts, link: Option<&Link>) -> (Vec<Row>, Vec<String>) {
    let v = &x.combat;
    let mut out = v.clone();
    let mut more: Vec<String> = Vec::new();
    let mut used = vec![false; v.len()];
    let killer = |of: u16, who: u16| who > 0 && (of == who || x.names[of as usize].split(", ").any(|n| n.trim_start_matches('\u{2}') == x.names[who as usize]));
    for i in 0..v.len() {
        match v[i].k {
            // (its pay is a bounty with his name, or in a conflict zone a bond of the same moment, which has no name)
            k::PVP => if let Some(j) = near(v, i, SAME).find(|j| !used[*j] && v[*j].k == k::BOUNTY && v[*j].f & f::PLAYER > 0 && v[*j].a == v[i].a) {
                used[j] = true; out[i].n = v[j].n; out[i].b = v[j].b; out[i].f |= f::PAY;
            } else if let Some(j) = near(v, i, 1).find(|j| !used[*j] && v[*j].k == k::BOND && v[*j].a == 0) {
                used[j] = true; (out[i].n, out[i].c, out[i].d) = (v[j].n, v[j].c, v[j].d); out[i].f |= f::PAY | f::BOND;
            },
            k::DIED => {
                // (the button before it, never one of before another death or login)
                if v[i].a == 0 { for j in (0..i).rev().take_while(|j| v[i].t - v[*j].t <= FUSE && !matches!(v[*j].k, k::DIED | k::REBUY | k::START)) { if v[j].k == k::SELF { used[j] = true; out[i].f |= f::SELF; } } }
                // (the SRV he sat in is lost in the same moment: one loss)
                if let Some(j) = near(v, i, SAME).find(|j| !used[*j] && v[*j].k == k::SRV && v[*j].mode == In::Vehicle as u8) { used[j] = true; out[i].mode = v[j].mode; out[i].veh = if v[j].veh > 0 { v[j].veh } else { v[j].b }; }
                if v[i].a > 0 { for j in near(v, i, ATTACK) { if !used[j] && v[j].k == k::VICTIM && killer(v[i].a, v[j].a) { used[j] = true; out[i].f |= f::CRIME; } } }
                if let Some(j) = (i + 1..v.len()).find(|j| matches!(v[*j].k, k::REBUY | k::DIED) && v[*j].who == v[i].who).filter(|j| v[*j].k == k::REBUY) { used[j] = true; out[i].n = v[j].n; out[i].d = v[j].d; out[i].f |= f::COST; }
                else if let Some((_, n, how)) = link.and_then(|l| l.rebuy.iter().find(|r| r.0 == v[i].line)) { more.push(how.clone()); out[i].n = *n; out[i].d = (x.names.len() + more.len() - 1).min(u16::MAX as usize) as u16; out[i].f |= f::COST; }
            }
            k::REBUY if link.is_some_and(|l| l.gone.contains(&v[i].line)) => used[i] = true,
            k::START => used[i] = true,
            k::HELD | k::ESCAPED => for j in near(v, i, TETHER) { if !used[j] && v[j].k == k::VICTIM && v[j].a == v[i].a && x.names[v[j].d as usize] == "interdiction" { used[j] = true; out[i].f |= f::CRIME; } },
            // (the game names him as the offender in some of these lines: that is his own crime, and nearly always it has its own line)
            k::VICTIM if v[i].a > 0 && x.names[v[i].a as usize].to_lowercase() == who_name(&x.names[v[i].who as usize]).to_lowercase() => {
                if near(v, i, SAME).any(|j| v[j].k == k::CRIME && v[j].d == v[i].d) { used[i] = true; } else { out[i].k = k::CRIME; out[i].a = 0; }
            }
            _ => {}
        }
    }
    let mut n = 0;
    out.retain(|_| { n += 1; !used[n - 1] });
    (out, more)
}

/// The flights of one Journal: a signal and the drop at it are one row.
pub(super) fn flights(x: &Facts) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::with_capacity(x.flight.len());
    for r in &x.flight {
        if let Some(s) = out.last_mut().filter(|s| s.k == k::SIGNAL) {
            if r.k == k::DROP && r.t - s.t <= TETHER { let (a, m) = (s.a, s.m); *s = r.clone(); (s.a, s.m) = (a, m); continue; }
            s.k = k::DROP; s.place = 0;
        }
        out.push(r.clone());
    }
    if let Some(s) = out.last_mut().filter(|s| s.k == k::SIGNAL) { s.k = k::DROP; s.place = 0; }
    out
}

#[derive(Default)]
struct Cmdr { eng: HashMap<i64, (String, i32)>, eng_seen: bool, ranks: [Option<i32>; 8], squad: Option<(i64, i32)>, told: bool, power: Option<(String, i64)> }

/// What was reached, oldest Journal first: the rows of each Journal.
pub(super) fn reached(all: &[(&str, Option<&Facts>)], w: &Whos) -> HashMap<String, Vec<Row>> {
    let mut who: HashMap<usize, Cmdr> = HashMap::new();
    let mut out = HashMap::new();
    for (file, x) in all {
        let Some(x) = x else { continue };
        let mut rows: Vec<Row> = Vec::new();
        let (mut g, mut l) = (x.got.iter().peekable(), x.login.iter().peekable());
        loop {
            let take = match (g.peek(), l.peek()) { (None, None) => break, (Some(a), Some(b)) => a.line < b.line, (a, _) => a.is_some() };
            if take {
                let mut r = g.next().unwrap().clone();
                let c = who.entry(w.at(x, r.who)).or_default();
                let twin = |rows: &[Row], ks: &[u8]| rows.iter().rev().take_while(|o| r.t - o.t <= 10).any(|o| ks.contains(&o.k) && o.a == r.a);
                match r.k {
                    k::RANK => { let i = (r.m as usize).min(7); if c.ranks[i] == Some(r.n as i32) { continue; } c.ranks[i] = Some(r.n as i32); }
                    k::ENGINEER => {
                        let old = c.eng.get(&r.m).cloned();
                        let now = (if r.d > 0 { x.names[r.d as usize].clone() } else { old.as_ref().map(|o| o.0.clone()).unwrap_or_default() }, if r.n >= 0 { r.n as i32 } else { old.as_ref().map_or(-1, |o| o.1) });
                        if old.as_ref() == Some(&now) { continue; }
                        if old.is_some_and(|o| o.0 == now.0) { r.d = 0; }   // (only the grade is new)
                        c.eng.insert(r.m, now);
                    }
                    k::SHIP_NEW => if twin(&rows, &[k::SHIP, k::REDEEMED]) { continue; },
                    k::REDEEMED => if twin(&rows, &[k::REDEEMED]) { continue; },
                    k::SQUADRON => c.told = true,
                    // (a rank he had before he left is reached again)
                    k::JOIN | k::LEAVE | k::DEFECT => c.power = None,
                    k::POWER => { let now = Some((x.names[r.a as usize].clone(), r.n)); if c.power == now { continue; } c.power = now; }
                    k::NEW_CMDR | k::CLEARED => *c = Cmdr::default(),
                    _ => {}
                }
                rows.push(r);
                continue;
            }
            let l = l.next().unwrap();
            let c = who.entry(w.at(x, l.who)).or_default();
            let row = |k: u8| Row { k, line: l.line, t: l.t, who: l.who, sys: l.sys, f: f::SEEN, ..Default::default() };
            match l.k {
                ListK::Engineers => {
                    for (id, name, how, rank) in &l.v {
                        let how_s = &x.names[*how as usize];
                        let old = c.eng.get(id);
                        if old.is_some_and(|o| o.0 == *how_s && o.1 == *rank) { continue; }
                        // (-1 no grade and 0 are the same: an engineer of suits and weapons has none)
                        let news = match old { None => c.eng_seen && !how_s.is_empty(), Some(o) => o.0 != *how_s || o.1.max(0) != (*rank).max(0) };
                        if news { let mut r = row(k::ENGINEER); (r.a, r.n, r.m) = (*name, *rank as i64, *id); if old.is_none_or(|o| o.0 != *how_s) { r.d = *how; } rows.push(r); }
                        c.eng.insert(*id, (how_s.clone(), *rank));
                    }
                    c.eng_seen = true;
                }
                ListK::Ranks => for (i, _, _, n) in &l.v {
                    let i = (*i as usize).min(7);
                    if c.ranks[i].is_some_and(|o| *n > o) { let mut r = row(k::RANK); (r.n, r.m) = (*n as i64, i as i64); rows.push(r); }
                    c.ranks[i] = Some(*n);
                },
                ListK::Squadron => for (id, name, rk, n) in &l.v {
                    if c.squad.is_some_and(|o| o != (*id, *n)) && !c.told { let mut r = row(k::SQUADRON_SEEN); (r.a, r.b, r.m) = (*name, *rk, *n as i64); rows.push(r); }
                    c.squad = Some((*id, *n)); c.told = false;
                },
            }
        }
        if !rows.is_empty() { out.insert(file.to_string(), rows); }
    }
    out
}

struct Mission<'a> { file: usize, line: u32, t: i64, who: usize, raw: &'a str, taken: Option<(usize, &'a Mis)>, ends: Vec<(usize, &'a Mis)>, moved: Vec<&'a Mis>, name: &'a str, runs: i64, /// the last list that had it: when, and 0 open, 1 failed, 2 done
    listed: Option<(i64, u8)>, /// it was first heard of in a list: the place he was at
    first: Option<(&'a str, &'a str)> }

/// The missions of all Journals (oldest first), each once (its number is only its own within a commander and a galaxy), as the page gets them, at the Journal of its first line.
/// {id, s: state, f, l0, t0: Journal, line and time it was taken (null: that is in no Journal), f1, l1, t1: its end, w: commander as the Journal writes him, sys, st: where it was taken, a: what was promised, e: what it brought, to: where it was sent on, n: lines that say it failed, lt: the last list with it}
/// The state: done, failed, given (up), open, op (an Operation of the game: it stands in the lists while he is in it, no line says how it ended), gone (the game wrote no end, and its later lists do not have the mission any more).
pub(super) fn missions(all: &[(&str, Option<&Facts>)], w: &Whos) -> HashMap<String, Vec<String>> {
    let all: Vec<(&str, &Facts)> = all.iter().filter_map(|(n, x)| x.map(|x| (*n, x))).collect();
    let all = &all[..];
    let mut by: HashMap<(usize, i64), Mission> = HashMap::new();
    let mut order: Vec<(usize, i64)> = Vec::new();
    let mut newest: HashMap<usize, i64> = HashMap::new();   // commander -> time of the newest list
    let mut places: HashMap<i64, &str> = HashMap::new();
    for (i, (_, x)) in all.iter().enumerate() {
        if !x.mis.is_empty() || x.lists.iter().any(|l| !l.all.is_empty()) || !by.is_empty() { for (a, n) in &x.places { places.insert(*a, x.names[*n as usize].as_str()); } }
        for m in &x.mis {
            let who = w.at(x, m.who);
            let e = by.entry((who, m.id)).or_insert_with(|| { order.push((who, m.id)); Mission { file: i, line: m.line, t: m.t, who, raw: x.names[m.who as usize].as_str(), taken: None, ends: vec![], moved: vec![], name: "", runs: 0, listed: None, first: None } });
            match m.k { MisK::Taken => if e.taken.is_none() { e.taken = Some((i, m)); }, MisK::Moved => e.moved.push(m), _ => e.ends.push((i, m)) }
        }
        for l in &x.lists {
            let who = w.at(x, l.who);
            let n = newest.entry(who).or_insert(l.t);
            *n = (*n).max(l.t);
            for (id, name, runs, what) in &l.all {
                let e = by.entry((who, *id)).or_insert_with(|| { order.push((who, *id)); Mission { file: i, line: l.line, t: l.t, who, raw: x.names[l.who as usize].as_str(), taken: None, ends: vec![], moved: vec![], name: "", runs: 0, listed: None, first: Some((x.names[l.sys as usize].as_str(), x.names[l.place as usize].as_str())) } });
                (e.name, e.runs) = (x.names[*name as usize].as_str(), if *runs > 1_000_000_000 { *runs } else if *runs > 0 { l.t + *runs } else { 0 });
                if e.listed.is_none_or(|o| o.0 <= l.t) { e.listed = Some((l.t, *what)); }
            }
        }
    }
    // (the last Journal's places count for all: a system is known once he was there)
    for (_, x) in all { for (a, n) in &x.places { places.entry(*a).or_insert(x.names[*n as usize].as_str()); } }
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for id in order {
        let m = &by[&id];
        let end = m.ends.iter().find(|e| e.1.k == MisK::Done).or(m.ends.first());
        let last = newest.get(&m.who).copied().unwrap_or(0);
        let state = match (end.map(|e| e.1.k), m.listed) {
            (Some(MisK::Done), _) => "done", (Some(MisK::GivenUp), _) => "given", (Some(_), _) => "failed",
            (None, Some((_, 1))) => "failed",
            (None, Some((_, 3))) if m.taken.is_none() => "op",
            (None, Some((t, _))) if t >= last => "open",
            (None, _) if m.taken.is_some_and(|x| x.1.t >= last) => "open",
            _ => "gone",
        };
        let mut v = json!({ "id": id.1, "s": state, "l": m.line, "w": m.raw });
        if let Some((i, a)) = m.taken {
            let n = &all[i].1.names;
            v["t0"] = json!(a.t);
            v["sys"] = json!(n[a.sys as usize]);
            v["st"] = json!(n[a.place as usize]);
            v["a"] = serde_json::from_str(&a.js).unwrap_or(Value::Null);
        } else if m.ends.is_empty() && m.moved.is_empty() { v["name"] = json!(m.name); }
        if let (Some((sys, st)), None) = (m.first, m.taken) { v["tl"] = json!(m.t); v["sys"] = json!(sys); v["st"] = json!(st); }
        if let Some((i, e)) = end {
            let n = &all[*i].1.names;
            v["t1"] = json!(e.t); v["l1"] = json!(e.line); if *i != m.file { v["f1"] = json!(all[*i].0); }
            v["sys1"] = json!(n[e.sys as usize]); v["st1"] = json!(n[e.place as usize]);
            let mut x: Value = serde_json::from_str(&e.js).unwrap_or(Value::Null);
            for fx in x.get_mut("fx").and_then(Value::as_array_mut).into_iter().flatten() { for i in fx[1].as_array_mut().into_iter().flatten() { let a = i[1].as_i64().unwrap_or(0); i[1] = places.get(&a).map_or(Value::Null, |n| json!(n)); } }
            v["e"] = x;
            if m.ends.len() > 1 { v["n"] = json!(m.ends.len()); }
        }
        // where he was sent on. With another system the old station is gone, also when the line names no new one; without a system it is another place of the same one
        let mut to: Option<Value> = None;
        for r in &m.moved {
            let Ok(mut r) = serde_json::from_str::<Value>(&r.js) else { continue };
            if let (None, Some(o)) = (r.get("sys"), &to) { if let Some(s) = o.get("sys") { r["sys"] = s.clone(); } if r.get("st").is_none() { if let Some(s) = o.get("st") { r["st"] = s.clone(); } } }
            to = Some(r);
        }
        if let Some(r) = to { v["to"] = r; }
        if let Some((t, w)) = m.listed { v["lt"] = json!(t); v["lw"] = json!(w); }
        if m.runs > 0 { v["runs"] = json!(m.runs); }
        out.entry(all[m.file].0.to_string()).or_default().push(v.to_string());
    }
    out
}
