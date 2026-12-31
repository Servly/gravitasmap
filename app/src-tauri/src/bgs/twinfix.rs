//! BGS Watch, the snapshots already saved: places where two look-alike systems (twins, C12-6 and C12-8) changed values EXACTLY and came back. That is a swap of an older
//! version (feedback row 14), not the game: over 300,000 steps of real histories no pair of other systems ever did it and came back.
//! Nothing is repaired by itself. `find` only reports, the player says which of the two is right, `fix` then swaps the two values in those snapshots
//! (marked as the Edit table marks a typed value), after a copy of each file: snap-<id>.json.twins-<stamp>. `undo` brings the two systems' rows back from that copy.
use super::model::{Snapshot, StoredRow};
use super::snap::norm;
use super::snapstore::Store;
use super::twins::are_twins;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Run { pub ids: Vec<String>, pub from: String, pub to: String, pub closed: bool }

/// One STRETCH of the history of a pair. Inside it every change of places is the exact exchange, so one answer settles all of it. Where a tick may hide what
/// happened the stretch ends: what comes after is another finding with its own answer.
#[derive(Clone, Debug)]
pub struct Finding {
    /// the first snapshot this answer settles: names the finding together with the pair
    pub at: String,
    pub a: String,
    pub b: String,
    /// the snapshots in which the two stand the other way round than before the first change
    pub runs: Vec<Run>,
    /// the other snapshots of the same stretch: they are the wrong ones when the first ones were already swapped
    pub others: Vec<String>,
    /// the values of a and b in the last snapshot of the stretch after swapping the runs
    pub now: (i32, i32),
    /// the times of the first and the last snapshot of the stretch
    pub from: String,
    pub to: String,
    /// the stretch holds the newest reading of the pair: only then can the game be asked which is right now
    pub newest: bool,
    /// the times of the snapshots inside the stretch in which only one of the two has a value: nobody can say which one it is, so no answer changes them
    pub left: Vec<String>,
    /// the smallest difference of the two values at a change: with 1 or 2 (0.1, 0.2) two systems may really have crossed
    pub gap: i32,
}

/// `all` is oldest first (Store::all)
pub fn find(all: &[Snapshot]) -> Vec<Finding> {
    let maps: Vec<HashMap<String, (i32, &StoredRow)>> = all.iter().map(|s| s.rows.iter().filter_map(|r| r.inf_x10.map(|v| (norm(&r.system), (v, r)))).collect()).collect();
    let mut names: Vec<&String> = maps.iter().flat_map(|m| m.keys()).collect();
    names.sort();
    names.dedup();
    // the pairs that differ in one character share the name with that character left out
    let mut same: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, n) in names.iter().enumerate() {
        for (at, c) in n.char_indices() { same.entry(format!("{}\u{0}{}", &n[..at], &n[at + c.len_utf8()..])).or_default().push(i); }
    }
    let mut pairs: Vec<(usize, usize)> = same.values().flat_map(|v| v.iter().enumerate().flat_map(move |(k, &i)| v[k + 1..].iter().map(move |&j| (i.min(j), i.max(j))))).collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs.into_iter().filter(|&(i, j)| are_twins(names[i], names[j])).flat_map(|(i, j)| pair(all, &maps, names[i], names[j])).collect()
}

/// one snapshot of a stretch: `turned` = the other way round than at the start, `told` = the player told these two apart here before
struct Step { k: usize, x: i32, y: i32, turned: bool, told: bool }

fn pair(all: &[Snapshot], maps: &[HashMap<String, (i32, &StoredRow)>], a: &str, b: &str) -> Vec<Finding> {
    let mut stretches: Vec<Vec<Step>> = Vec::new();
    for (k, m) in maps.iter().enumerate() {
        let (Some(&(x, ra)), Some(&(y, _))) = (m.get(a), m.get(b)) else { continue };
        let told = ra.told_from.iter().any(|t| t == b);
        let before = stretches.last().and_then(|s| s.last()).map(|s| (s.x, s.y, s.turned));
        let turned = before.and_then(|(p, q, was)| {
            if (x, y) == (p, q) { return Some(was).filter(|_| p != q); }
            if p == q || x == y { return None; }                                  // equal values: nobody can say which is which afterwards
            if x == q && y == p { return Some(!was); }                            // the exact exchange
            // the higher one is the lower one now, or one value is exactly the other's old one: a crossing, or an exchange with a tick in it
            if (x > y) != (p > q) || x == q || y == p { return None; }
            Some(was)
        });
        match (turned, stretches.last_mut()) {
            (Some(turned), Some(s)) => s.push(Step { k, x, y, turned, told }),
            _ => stretches.push(vec![Step { k, x, y, turned: false, told }]),
        }
    }
    let newest = stretches.last().and_then(|s| s.last()).map(|s| s.k);
    stretches.iter().filter_map(|s| {
        let mut runs: Vec<Run> = Vec::new();
        for (n, t) in s.iter().enumerate() {
            if !t.turned { if let (Some(r), true) = (runs.last_mut(), n > 0 && s[n - 1].turned) { r.closed = true; } continue; }
            if !s[n - 1].turned { runs.push(Run { ids: vec![], from: all[t.k].data_utc.clone(), to: String::new(), closed: false }); }
            let r = runs.last_mut()?;
            if !t.told { r.ids.push(all[t.k].id.clone()); }
            r.to = all[t.k].data_utc.clone();
        }
        // one change that never came back may be the game's own: only a stretch in which the values came back counts
        if !runs.iter().any(|r| r.closed) { return None; }
        let turns: Vec<&[Step]> = s.windows(2).filter(|w| w[0].turned != w[1].turned).collect();
        // changes of places the player has answered already are not asked again
        if turns.iter().all(|w| w[0].told && w[1].told) { return None; }
        runs.retain(|r| !r.ids.is_empty());
        let open = s.iter().find(|t| !t.told)?;
        let end = s.last()?;
        Some(Finding {
            at: all[open.k].id.clone(), a: maps[end.k].get(a)?.1.system.clone(), b: maps[end.k].get(b)?.1.system.clone(), runs,
            others: s.iter().filter(|t| !t.turned && !t.told).map(|t| all[t.k].id.clone()).collect(),
            now: if end.turned { (end.y, end.x) } else { (end.x, end.y) },
            from: all[s[0].k].data_utc.clone(), to: all[end.k].data_utc.clone(), newest: newest == Some(end.k),
            left: (s[0].k + 1..end.k).filter(|&k| maps[k].contains_key(a) != maps[k].contains_key(b)).map(|k| all[k].data_utc.clone()).collect(),
            gap: turns.iter().map(|w| (w[0].x - w[0].y).abs()).min()?,
        })
    }).collect()
}

pub fn report(st: &Store, now: i64) -> Value {
    let all = st.all();
    let f: Vec<Value> = find(&all).iter().map(|f| {
        let ids: Vec<&String> = f.runs.iter().flat_map(|r| &r.ids).collect();
        json!({"at": f.at, "a": f.a, "b": f.b, "from": f.from, "to": f.to, "newest": f.newest, "gap_x10": f.gap, "left": f.left,
               "runs": f.runs.iter().map(|r| json!({"from": r.from, "to": r.to, "n": r.ids.len(), "closed": r.closed})).collect::<Vec<_>>(),
               "first": {"n": ids.len(), "a_x10": f.now.0, "b_x10": f.now.1}, "second": {"n": f.others.len(), "a_x10": f.now.1, "b_x10": f.now.0}, "ids": ids})
    }).collect();
    json!({"ok": true, "found": f, "last": last(st, &all, now)})
}

/// `code` = the text the page shows (bgs.tw.err.<code>)
fn fail(code: &str, m: &str) -> Value { json!({"ok": false, "code": code, "error": m}) }

/// All of `list` or nothing: when one file cannot be written, those written before it get their old content back (half done would be a new false swap).
/// Err(true) = everything is as it was, Err(false) = a file could not be brought back (its copy is kept then).
fn all_or_none(st: &Store, list: &[Snapshot], all: &[Snapshot]) -> Result<(), bool> {
    st.rewrite(list).map_err(|_| st.put_back(&list.iter().filter_map(|n| all.iter().find(|s| s.id == n.id).cloned()).collect::<Vec<_>>()))
}

fn not_written(back: bool) -> Value {
    if back { fail("write", "a snapshot could not be saved, nothing was changed") } else { fail("half", "a snapshot could not be saved, and another could not be brought back: its copy is kept") }
}

/// the copies of a repair are kept this long, and only those of the last repairs. Those of the newest repair stay in any case.
const KEEP_DAYS: i64 = 30;
const KEEP_REPAIRS: usize = 5;

pub fn time_of(stamp: &str) -> Option<i64> {
    let s = stamp.as_bytes();
    if s.len() != 15 || !stamp.is_ascii() { return None; }
    super::timeutil::parse_iso(&format!("{}-{}-{}T{}:{}:{}Z", &stamp[..4], &stamp[4..6], &stamp[6..8], &stamp[9..11], &stamp[11..13], &stamp[13..15]))
}

/// After a repair the old copies go: older than KEEP_DAYS, or of a repair before the last KEEP_REPAIRS. The stamps are in the order the repairs were made (`next_stamp`), so the last one is the
/// newest repair even when the clock was set back, and it always stays. A stamp from the future is not old.
fn tidy(st: &Store, now: i64) {
    let v = st.stamps();
    for (i, s) in v.iter().enumerate() { if i + 1 < v.len() && (i + KEEP_REPAIRS < v.len() || time_of(s).map_or(false, |t| t < now - KEEP_DAYS * 86400)) { st.drop_stamp(s); } }
}

/// the name of a new repair: the time now, but always after the newest one there is (two in one second, a clock that was set back)
fn next_stamp(st: &Store, now: i64) -> Option<String> {
    let s = super::timeutil::fmt_id(st.stamps().last().and_then(|s| time_of(s)).map_or(now, |t| now.max(t + 1)));
    time_of(&s).map(|_| s)
}

/// The newest repair that can be taken back, found from the copies on disk: the two systems are those that were told apart since the copy was made.
fn last(st: &Store, all: &[Snapshot], now: i64) -> Option<Value> {
    st.stamps().iter().rev().find_map(|stamp| {
        let (a, b) = all.iter().find_map(|s| {
            let old = st.copy_of(&s.id, stamp)?;
            s.rows.iter().find_map(|r| {
                let o = &old.rows[row_of(&old, &r.system)?];
                let with = r.told_from.iter().find(|t| !o.told_from.contains(t))?;
                Some((r.system.clone(), s.rows[row_of(s, with)?].system.clone()))
            })
        })?;
        // a time that is still to come says nothing (the clock was wrong): no time then
        Some(json!({"a": a, "b": b, "stamp": stamp, "at": time_of(stamp).filter(|t| *t <= now).map(super::timeutil::fmt_iso)}))
    })
}

fn row_of(s: &Snapshot, n: &str) -> Option<usize> { s.rows.iter().position(|r| norm(&r.system) == norm(n)) }

/// the finding the player clicked on, as `report` gave it, and the number of snapshots his button showed
pub struct Which { pub at: String, pub a: String, pub b: String, pub to: String, pub n: usize }

/// Puts one finding right. `first` = the values before its first change are right (the runs are swapped back), else the others are.
/// What is swapped is worked out again here, and must be what the page showed: `n` snapshots in a stretch that ends at `to`. The NAMES change rows: a value keeps its own marks (not looked at, how sure, the star), the answer was about the names only.
pub fn fix(st: &Store, w: &Which, first: bool, now: i64) -> Value {
    let (a, b) = (w.a.as_str(), w.b.as_str());
    let all = st.all();
    let Some(f) = find(&all).into_iter().find(|f| f.at == w.at && f.to == w.to && norm(&f.a) == norm(a) && norm(&f.b) == norm(b)) else { return fail("gone", "the snapshots changed since this was shown") };
    let runs: Vec<String> = f.runs.iter().flat_map(|r| r.ids.clone()).collect();
    let swap: &[String] = if first { &runs } else { &f.others };
    if swap.len() != w.n { return fail("gone", "the snapshots changed since this was shown"); }
    let Some(stamp) = next_stamp(st, now) else { return fail("copy", "no free name for the copies") };
    let mut list: Vec<Snapshot> = Vec::new();
    for s in all.iter().filter(|s| runs.contains(&s.id) || f.others.contains(&s.id)) {
        let mut s = s.clone();
        let (Some(i), Some(j)) = (row_of(&s, a), row_of(&s, b)) else { return fail("gone", "snapshot not found") };
        if swap.contains(&s.id) {
            // the rows change places and the names (with what belongs to a name) go back to where they were
            let (na, nb) = ((s.rows[i].system.clone(), s.rows[i].told_from.clone()), (s.rows[j].system.clone(), s.rows[j].told_from.clone()));
            s.rows.swap(i, j);
            for (k, n) in [(i, na), (j, nb)] { let r = &mut s.rows[k]; (r.system, r.told_from) = n; r.edited = true; }
        }
        for (k, o) in [(i, b), (j, a)] { let o = norm(o); if !s.rows[k].told_from.contains(&o) { s.rows[k].told_from.push(o); } }
        list.push(s);
    }
    // a copy of every file first: when one cannot be made, nothing is changed
    for s in &list { if !st.keep_copy(&s.id, &stamp) { st.drop_stamp(&stamp); return fail("copy", "a copy of the snapshot could not be made, nothing was changed"); } }
    match all_or_none(st, &list, &all) {
        Ok(()) => { tidy(st, now); json!({"ok": true, "snapshots": swap.len(), "stamp": stamp, "left": f.left}) }
        Err(back) => { if back { st.drop_stamp(&stamp); } not_written(back) }
    }
}

/// Brings the rows of the two systems back from the copies `fix` made. Everything else the player changed since then stays, also a value of these two he typed
/// after the repair: such a snapshot is left as it is and counted in `kept`. The copies have done their work then and go.
pub fn undo(st: &Store, a: &str, b: &str, stamp: &str) -> Value {
    let all = st.all();
    // Every copy needs its snapshot, and the other way round: with one of them gone, or moved to another time by an older version, bringing back the rest would be a new swap.
    let copies = st.copies(stamp);
    if copies.is_empty() { return fail("nocopy", "the copy was not found"); }
    if copies.iter().any(|id| { let was = st.copy_of(id, stamp); !all.iter().any(|s| s.id == *id && was.as_ref().map_or(false, |o| o.taken_utc == s.taken_utc)) }) {
        return fail("moved", "a snapshot of this repair is gone or has another time now, nothing was changed");
    }
    let (mut list, mut back, mut kept) = (Vec::new(), 0, 0);
    for s in &all {
        let Some(old) = st.copy_of(&s.id, stamp) else { continue };
        let (Some(oi), Some(oj)) = (row_of(&old, a), row_of(&old, b)) else { continue };
        let (Some(i), Some(j)) = (row_of(s, a), row_of(s, b)) else { kept += 1; continue };
        let (was, is) = ((old.rows[oi].inf_x10, old.rows[oj].inf_x10), (s.rows[i].inf_x10, s.rows[j].inf_x10));
        if is != was && is != (was.1, was.0) { kept += 1; continue; }
        if is != was { back += 1; }
        let mut s = s.clone();
        s.rows[i] = old.rows[oi].clone();
        s.rows[j] = old.rows[oj].clone();
        list.push(s);
    }
    if list.is_empty() && kept == 0 { return fail("nocopy", "the copy was not found"); }
    match all_or_none(st, &list, &all) { Ok(()) => { st.drop_stamp(stamp); json!({"ok": true, "snapshots": back, "kept": kept}) }, Err(back) => not_written(back) }
}
