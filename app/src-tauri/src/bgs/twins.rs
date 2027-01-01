//! BGS Watch, twins: known systems whose names differ by ONE character (C12-6 and C12-8). A single misread digit used to make two of them change places
//! in silence (feedback row 14). Here the rows of such names are decided TOGETHER, after the names were matched one by one:
//! 1. the pictures of the one character that differs are compared with each other, the arrangement that fits better wins,
//! 2. a pair whose two arrangements fit almost equally well is a question to the player (both rows marked, `Cell::twins` names the other row),
//! 3. so is a pair whose values would have changed places since the last snapshot: in 300,000 steps of real histories that happened once.
//! The last snapshot never CHANGES a name (it may hold the swap itself), it only takes a question away where the pictures lean the same way. A value is never moved.
//! Only the built-in shapes are used: a shape learned from an older swap would repeat it.
use super::model::{Cell, Snapshot};
use super::snap::{lev, norm};
use super::tpl::{Templates, NPIX, WIDTH_W_NAME};
use std::collections::HashMap;

/// Two arrangements closer than this are not told apart by the pictures. Measured by softcmp.rs (0 = the same, 1 = nothing in common): of 320 real pairs on sharp and on
/// softened pages (1080p, 1440p) the right arrangement always wins, by 0.46 or more on sharp pages, 0.32 in the worst softened one (tests13.rs).
/// Two pictures made 55 % of the other character, the worst lie the tests can tell, stay below.
pub const T_PAIR: f32 = 0.42;
/// Characters that do not look alike (B and C, 4 and 6) stand much further apart on real pages: less than this is strange and is asked.
pub const T_FAR: f32 = 0.7;
const ALIKE: &str = "689035";
/// enough when both names also have exactly the values of the last snapshot
pub const T_PAIR_BEFORE: f32 = 0.25;
/// One row alone, when its twin has no row at all: the picture must fit the character of the name better than the twin's by this much, else it is a doubt.
pub const T_ALONE: f32 = 0.03;
/// one row alone, a letter: the picture fits the read character better than the one of its name by this much. A mere misreading on real pages: 0.026.
pub const T_CLEAR: f32 = 0.05;

/// the place where two names of the same length differ, when it is exactly one place and a letter or a digit on both sides
pub fn twin_place(a: &[char], b: &[char]) -> Option<usize> {
    if a.len() != b.len() { return None; }
    let mut at = None;
    for i in 0..a.len() { if a[i] != b[i] { if at.is_some() { return None; } at = Some(i); } }
    at.filter(|&i| a[i].is_alphanumeric() && b[i].is_alphanumeric())
}

pub fn are_twins(a: &str, b: &str) -> bool { twin_place(&norm(a).chars().collect::<Vec<_>>(), &norm(b).chars().collect::<Vec<_>>()).is_some() }

fn no_space(s: &str) -> Vec<char> { s.chars().filter(|c| !c.is_whitespace()).collect() }

/// Which character of the read text stands for the character `at` of the name (both without spaces). A lost hyphen moves the places, so the two are laid side by side.
/// None when the text is too far from the name to say, or when that character was not cut out.
pub fn place_in_read(read: &[char], name: &[char], at: usize) -> Option<usize> {
    let (n, m) = (read.len(), name.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for i in 0..=n { for j in 0..=m {
        d[i][j] = if i == 0 { j } else if j == 0 { i } else { (d[i - 1][j - 1] + (read[i - 1] != name[j - 1]) as usize).min(d[i - 1][j] + 1).min(d[i][j - 1] + 1) };
    } }
    if d[n][m] > 3 { return None; }
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        if d[i][j] == d[i - 1][j - 1] + (read[i - 1] != name[j - 1]) as usize {
            if j - 1 == at { return Some(i - 1); }
            i -= 1; j -= 1;
        } else if d[i][j] == d[i - 1][j] + 1 { i -= 1; } else { if j - 1 == at { return None; } j -= 1; }
    }
    None
}

/// how badly the picture fits the character (small = good), the reader's own measure
pub fn cost(base: &Templates, g: &(Vec<u8>, f32), ch: char) -> f32 {
    let f = &base.name;
    let mut best = 9.0f32;
    for (i, &c) in f.ch.iter().enumerate() {
        if c as char != ch { continue; }
        let s: u32 = f.canv[i * NPIX..(i + 1) * NPIX].iter().zip(&g.0).map(|(&a, &b)| { let d = a as i32 - b as i32; (d * d) as u32 }).sum();
        best = best.min(s as f32 / 65025.0 / super::tpl::COST_DIV + WIDTH_W_NAME * (f.w[i] - g.1).abs());
    }
    best
}

/// The cost of every character of `chars` for the place `at` (counted without spaces) of the row's name. All equal = the row says nothing about it.
pub fn costs_at(c: &Cell, name: &str, at: usize, chars: &[char], base: &Templates) -> Vec<f32> {
    let read = no_space(&norm(&c.read_name));
    let Some(p) = place_in_read(&read, &no_space(name), at) else { return vec![0.0; chars.len()] };
    match c.name_glyphs.get(p).filter(|_| c.name_glyphs.len() == read.len()) {
        Some(g) => super::softcmp::rank(base, g, chars).unwrap_or_else(|| chars.iter().map(|&x| cost(base, g, x)).collect()),
        // no picture (never in the app): the text alone
        None => chars.iter().map(|&x| if read[p] == x { 0.0 } else { 1.0 }).collect(),
    }
}

/// the reasons and the state that belong to a (new) name
fn renamed(c: &mut Cell) {
    c.reasons.retain(|r| *r != "snapped" && *r != "name_weak");
    if norm(&c.read_name) == norm(&c.system) { c.name_state = "exact"; } else {
        c.name_state = "snapped";
        c.reasons.push("snapped");
        if !c.name_alts.contains(&c.read_name) { c.name_alts.insert(0, c.read_name.clone()); }
    }
}

/// where the word that holds character `p` of the name stands in the picture ([0; 4] = not known)
fn word_box(c: &Cell, p: usize) -> [i64; 4] {
    let sys: Vec<char> = norm(&c.system).chars().collect();
    let (from, to) = (sys[..p].iter().rposition(|x| *x == ' ').map_or(0, |i| i + 1), sys[p..].iter().position(|x| *x == ' ').map_or(sys.len(), |i| p + i));
    let at = sys[..p].iter().filter(|x| **x != ' ').count();
    let Some(g) = place_in_read(&no_space(&norm(&c.read_name)), &no_space(&norm(&c.system)), at) else { return [0; 4] };
    let n = c.name_spots.len();
    if g >= n { return [0; 4]; }
    let mut b = c.name_spots[g];
    for s in &c.name_spots[g.saturating_sub(p - from)..(g + to - p).min(n)] { b = [b[0].min(s[0]), b[1].min(s[1]), b[2].max(s[2]), b[3].max(s[3])]; }
    b
}

/// the player is asked about this row's name
fn doubt(c: &mut Cell) {
    c.name_state = "snapped";
    if !c.reasons.contains(&"name_twin") { c.reasons.push("name_twin"); }
}

/// The best arrangement of the rows of one group: `order[r]` = which name row r takes. Only names the rows already have change hands.
fn arrange(cost: &[Vec<f32>]) -> Vec<usize> {
    let n = cost.len();
    let mut o: Vec<usize> = (0..n).collect();
    for _ in 0..50 {
        let mut better = false;
        for a in 0..n { for b in a + 1..n {
            if cost[a][o[b]] + cost[b][o[a]] < cost[a][o[a]] + cost[b][o[b]] - 1e-6 { o.swap(a, b); better = true; }
            for c in b + 1..n {
                let now = cost[a][o[a]] + cost[b][o[b]] + cost[c][o[c]];
                if cost[a][o[b]] + cost[b][o[c]] + cost[c][o[a]] < now - 1e-6 { let t = o[a]; o[a] = o[b]; o[b] = o[c]; o[c] = t; better = true; }
                else if cost[a][o[c]] + cost[b][o[a]] + cost[c][o[b]] < now - 1e-6 { let t = o[c]; o[c] = o[b]; o[b] = o[a]; o[a] = t; better = true; }
            }
        } }
        if !better { break; }
    }
    o
}

/// rows whose names are the same but for the one character at `at` (counted without spaces)
struct Group { at: usize, rows: Vec<usize> }

fn groups(cells: &[Cell]) -> Vec<Group> {
    let mut m: HashMap<(usize, String), Vec<usize>> = HashMap::new();
    for (i, c) in cells.iter().enumerate() {
        if !named(c) { continue; }
        let n: Vec<char> = norm(&c.system).chars().collect();
        let mut at = 0;
        for p in 0..n.len() {
            if n[p] == ' ' { continue; }
            if n[p].is_alphanumeric() { let mut k = n.clone(); k[p] = '\u{0}'; m.entry((at, k.into_iter().collect())).or_default().push(i); }
            at += 1;
        }
    }
    let mut g: Vec<Group> = m.into_iter().filter(|(_, r)| r.len() > 1).map(|((at, _), rows)| Group { at, rows }).collect();
    g.sort_by(|a, b| a.rows.cmp(&b.rows).then(a.at.cmp(&b.at)));
    g
}

fn named(c: &Cell) -> bool { !c.system.is_empty() && c.name_state != "not_in_list" }

fn char_at(name: &str, at: usize) -> char { no_space(name).get(at).copied().unwrap_or(' ') }

/// The values of the two rows would have changed places since the last snapshot: both exactly, or one exactly while the other moved as well.
fn changed_places(x: (i32, i32), was: (i32, i32)) -> bool {
    was.0 != was.1 && x.0 != x.1 && x.0 != was.0 && x.1 != was.1 && (x.0 == was.1 || x.1 == was.0)
}

pub fn settle(cells: &mut [Cell], known: &[String], prev: Option<&Snapshot>, base: &Templates) {
    // 1. the best arrangement of every group (a name can be in two groups, C12-6 with C12-8 and with C11-6: a second round sees the new names)
    let mut close: Vec<(usize, usize, f32)> = Vec::new();
    for _ in 0..3 {
        let (mut moved, mut open) = (false, Vec::new());
        for g in groups(cells) {
            let names: Vec<String> = g.rows.iter().map(|&r| cells[r].system.clone()).collect();
            let chars: Vec<char> = names.iter().map(|n| char_at(&norm(n), g.at)).collect();
            let cost: Vec<Vec<f32>> = g.rows.iter().map(|&r| costs_at(&cells[r], &norm(&cells[r].system), g.at, &chars, base)).collect();
            let o = arrange(&cost);
            for (i, &r) in g.rows.iter().enumerate() {
                if o[i] != i { cells[r].system = names[o[i]].clone(); renamed(&mut cells[r]); moved = true; }
            }
            // how much worse is it when two rows, or three, change places
            let n = g.rows.len();
            let e = |a: usize, b: usize| cost[a][o[b]] - cost[a][o[a]];
            for a in 0..n { for b in a + 1..n {
                let gain = e(a, b) + e(b, a);
                let alike = ALIKE.contains(chars[o[a]]) && ALIKE.contains(chars[o[b]]);
                if gain < if alike { T_PAIR } else { T_FAR } { open.push((g.rows[a], g.rows[b], gain)); }
                for c in b + 1..n {
                    if e(a, b) + e(b, c) + e(c, a) < T_PAIR || e(a, c) + e(c, b) + e(b, a) < T_PAIR { open.extend([(g.rows[a], g.rows[b], 0.0), (g.rows[b], g.rows[c], 0.0)]); }
                }
            } }
        }
        close = open;
        if !moved { break; }
    }
    // 2. the last snapshot. It never changes a name: where the pictures lean to these names and both names still have exactly the values they had,
    //    there is nothing to ask. (An old swap cannot hide here: the pictures would lean the other way.)
    let was: HashMap<String, i32> = prev.map(|p| p.rows.iter().filter_map(|r| r.inf_x10.map(|v| (norm(&r.system), v))).collect()).unwrap_or_default();
    let as_before = |c: &Cell| c.inf_x10.is_some() && !c.inf_unsure && was.get(&norm(&c.system)).copied() == c.inf_x10;
    let mut unclear: Vec<(usize, usize)> = close.into_iter().filter(|&(a, b, gain)| !(gain >= T_PAIR_BEFORE && as_before(&cells[a]) && as_before(&cells[b]))).map(|(a, b, _)| (a, b)).collect();
    // values that changed places
    if !was.is_empty() {
        for g in groups(cells) {
            for (i, &a) in g.rows.iter().enumerate() { for &b in &g.rows[i + 1..] {
                let (Some(x), Some(y)) = (cells[a].inf_x10, cells[b].inf_x10) else { continue };
                let (Some(&p), Some(&q)) = (was.get(&norm(&cells[a].system)), was.get(&norm(&cells[b].system))) else { continue };
                if changed_places((x, y), (p, q)) { unclear.push((a, b)); }
            } }
        }
    }
    unclear.sort();
    unclear.dedup();
    for (a, b) in unclear {
        // the same value in both rows: whichever is which, the numbers are right
        if cells[a].inf_x10.is_some() && cells[a].inf_x10 == cells[b].inf_x10 { continue; }
        // the very same name twice (no known list yet): nothing to choose between, each is an ordinary unsure name
        if norm(&cells[a].system) == norm(&cells[b].system) {
            for r in [a, b] { let c = &mut cells[r]; c.name_state = "unsure"; if !c.reasons.contains(&"name_weak") { c.reasons.push("name_weak"); } }
            continue;
        }
        let at = twin_place(&norm(&cells[a].system).chars().collect::<Vec<_>>(), &norm(&cells[b].system).chars().collect::<Vec<_>>());
        for (r, o) in [(a, b), (b, a)] {
            let pos = cells[o].pos;
            doubt(&mut cells[r]);
            cells[r].twins.push(pos);
            if let Some(p) = at { cells[r].twin_box = word_box(&cells[r], p); }
        }
    }
    if !known.is_empty() { alone(cells, known, base, &was); }
}

/// A row whose twin is known but has no row in this list. The picture decides whether the player is asked: it must speak clearly for the name, else he is.
/// A name is never changed here.
fn alone(cells: &mut [Cell], known: &[String], base: &Templates, was: &HashMap<String, i32>) {
    let kn: Vec<Vec<char>> = known.iter().map(|k| norm(k).chars().collect()).collect();
    let taken: std::collections::HashSet<Vec<char>> = cells.iter().filter(|c| named(c)).map(|c| norm(&c.system).chars().collect()).collect();
    let nameless: Vec<String> = cells.iter().filter(|c| !named(c)).map(|c| norm(&c.read_name)).collect();
    for c in cells.iter_mut() {
        if !named(c) || !c.twins.is_empty() { continue; }
        // gates.rs asks about every exact name with such a twin when the reading was not very sure: here the picture has the last word (without one
        // that question stays)
        if !c.name_glyphs.is_empty() && c.name_glyphs.len() == no_space(&norm(&c.read_name)).len() { c.reasons.retain(|r| *r != "name_twin"); }
        let sys = norm(&c.system);
        let me: Vec<char> = sys.chars().collect();
        // 1. The name was matched over another character, and no row has the name as it was read: is it a new system? Only where the read name can be one: a letter for
        //    a letter or a digit for a digit, in a sector code (CR-J, C12-8) or in a number at the end (HIP 95718). A digit of the last code always asks, the picture
        //    cannot speak for the name then. Elsewhere a misreading is far more likely: only when the picture clearly shows the read character.
        //    A hyphen read as a space, or lost, changes no name: both are compared without hyphens.
        let flat = |s: &str| -> Vec<char> { s.chars().filter(|x| !x.is_whitespace() && *x != '-').collect() };
        let (read, name) = (flat(&norm(&c.read_name)), flat(&sys));
        let mut ask = false;
        if let Some(p) = twin_place(&read, &name) {
            let at = (0..me.len()).filter(|&i| me[i] != ' ' && me[i] != '-').nth(p).unwrap_or(0);
            let mut as_read = me.clone();
            as_read[at] = read[p];
            let word: Vec<char> = { let from = me[..at].iter().rposition(|x| *x == ' ').map_or(0, |i| i + 1); me[from..].iter().take_while(|x| **x != ' ').copied().collect() };
            let end = !me[at..].contains(&' ');
            let (code, digits) = (word.contains(&'-'), name[p].is_ascii_digit() && read[p].is_ascii_digit());
            let can = (digits || (name[p].is_alphabetic() && read[p].is_alphabetic())) && (code || (end && word.iter().all(|x| x.is_ascii_digit())));
            if can && !taken.contains(&as_read) {
                // the picture of exactly this character of the read text (laying the texts side by side can be a place off when a hyphen is missing)
                let text = no_space(&norm(&c.read_name));
                let g = (0..text.len()).filter(|&i| text[i] != '-').nth(p).and_then(|i| c.name_glyphs.get(i)).filter(|_| c.name_glyphs.len() == text.len());
                let k = g.map_or([1.0, 0.0], |g| [cost(base, g, name[p]), cost(base, g, read[p])]);
                ask = k[0] - k[1] >= if digits && end && code { 0.0 } else { T_CLEAR };
            }
        }
        // 2. another row reads like this name too, or only its last word could be read and it is the same: the first of the two took the name because it came first
        let last = |s: &str| s.rsplit(' ').next().unwrap_or("").to_string();
        let wanted = nameless.iter().any(|r| lev(r, &sys) <= 1 || last(r) == last(&sys));
        // 3. a known twin without a row
        for o in kn.iter().filter(|o| !taken.contains(*o)) {
            let Some(p) = twin_place(&me, o) else { continue };
            let at = me[..p].iter().filter(|x| **x != ' ').count();
            let k = costs_at(c, &sys, at, &[me[p], o[p]], base);
            // the same value as in the last snapshot, and the twin had another one: it is this system
            let before = k[1] > k[0] && !c.inf_unsure && c.inf_x10.is_some() && was.get(&sys).copied() == c.inf_x10 && was.get(&o.iter().collect::<String>()).copied() != c.inf_x10;
            if wanted || (k[1] - k[0] < T_ALONE && !before) {
                ask = true;
                let o: String = o.iter().collect();
                if let Some(o) = known.iter().find(|x| norm(x) == o) { if !c.name_alts.contains(o) { c.name_alts.insert(0, o.clone()); } }
            }
        }
        if ask || c.reasons.contains(&"name_twin") { doubt(c); } else if c.name_state == "snapped" && !c.reasons.contains(&"snapped") { c.name_state = "exact"; }
    }
}
