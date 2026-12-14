//! Slingshot's route search: which neutron stars to stop at. The game plots the normal jumps between two stops itself.
//!
//! From a neutron star the first jump reaches range × multiplier (6 for the Caspian's drive, 4 otherwise), every further one the
//! normal range. The search is A* on the number of jumps. A quick greedy pass finds a route first, the careful passes then try to
//! beat it (the guess of what is left, distance / boosted range, never overstates it in the last of them). Where neutron stars are
//! rare the greedy passes carry the trip, and the worst answer is always "plain jumps straight there".
use super::index::{cell_of, Index, Star, CELL_LY, UNITS};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// a chain of normal jumps never runs perfectly straight: each one counts for a little less than the full range
pub const STRAIGHT: f64 = 0.97;
/// the boosted jump is planned a hair under its full reach (the reach shrinks a little with a full fuel tank)
pub const BOOST_MARGIN: f64 = 0.998;
/// how many jumps ahead one step looks at first (more only when there is no star at all)
const AHEAD: u32 = 4;
/// the passes: weight on the guess, whether the guess is rounded up to whole jumps, best stars kept per number of jumps, most steps.
/// The last one only runs when the others found nothing better than jumping straight there.
const PASSES: [(f64, bool, usize, u32); 4] = [(1.6, false, 4, 40_000), (1.15, false, 4, 30_000), (1.0, true, 4, 25_000), (4.0, false, 6, 200_000)];

pub struct Ask {
    pub start: [f64; 3],
    /// the ship sits at a neutron star, supercharge to come (or done)
    pub start_boost: bool,
    pub goal: [f64; 3],
    pub range: f64,
    pub mult: f64,
    /// the range after 0, 1, 2 … jumps (the tank gets lighter on the way); empty: `range` all the way
    pub later: Vec<f64>,
    /// 0: any route. Otherwise only one with fewer jumps than this is looked for (the quick look of a route being flown).
    pub beat: u32,
}

impl Ask {
    fn range_after(&self, jumps: u32) -> f64 {
        self.later.get(jumps as usize).or(self.later.last()).copied().unwrap_or(self.range)
    }
    fn longest(&self) -> f64 {
        self.later.iter().copied().fold(self.range, f64::max)
    }
}

#[derive(Debug, Clone)]
pub struct Leg {
    /// None: the destination itself
    pub star: Option<Star>,
    pub pos: [f64; 3],
    pub jumps: u32,
    pub dist: f64,
}

pub struct Found {
    pub legs: Vec<Leg>,
    pub expanded: u32,
    /// which pass found it (PASSES.len(): none did, this is straight there)
    pub pass: usize,
    pub jumps: u32,
}

struct Node {
    pos: [f64; 3],
    star: Option<Star>,
    parent: u32,
    jumps: u32,
    g: u32,
    goal: bool,
}

pub fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// jumps to cover `d` when the first reaches `first` and each further one `step`
pub fn jumps_for(d: f64, first: f64, step: f64) -> u32 {
    if d <= first { 1 } else { 1 + ((d - first) / step).ceil() as u32 }
}

pub fn plan(index: &mut Index, ask: &Ask, mut alive: impl FnMut() -> bool) -> Result<Found, String> {
    if !(ask.range.is_finite() && (5.0..=500.0).contains(&ask.range) && (1.0..=10.0).contains(&ask.mult)) || ask.later.iter().any(|r| !(5.0..=500.0).contains(r)) {
        return Err("range".into());
    }
    if ask.start.iter().chain(&ask.goal).any(|v| !v.is_finite() || v.abs() > 200_000.0) {
        return Err("position".into());
    }
    index.drop_cache();
    let range = ask.range_after(0);
    let first = if ask.start_boost { range * ask.mult * BOOST_MARGIN } else { range };
    let d = dist(ask.start, ask.goal);
    // what is always possible: plain jumps, straight there
    let straight = jumps_for(d, first, range * STRAIGHT);
    let mut best = Found { legs: vec![Leg { star: None, pos: ask.goal, jumps: straight, dist: d }], expanded: 0, pass: PASSES.len(), jumps: straight };
    let mut expanded = 0;
    for (pass, p) in PASSES.iter().enumerate() {
        if pass == PASSES.len() - 1 && (best.pass < pass || ask.beat > 0) {
            break;
        }
        let beat = if ask.beat > 0 { best.jumps.min(ask.beat) } else { best.jumps };
        let found = search(index, ask, *p, beat, &mut alive);
        match found {
            Ok((f, n)) => {
                expanded += n;
                if let Some(mut f) = f {
                    f.pass = pass;
                    best = f;
                }
            }
            Err(e) => {
                index.drop_cache();
                return Err(e);
            }
        }
    }
    index.drop_cache();
    best.expanded = expanded;
    Ok(best)
}

fn search(index: &mut Index, ask: &Ask, (weight, whole, keep, budget): (f64, bool, usize, u32), beat: u32, alive: &mut impl FnMut() -> bool) -> Result<(Option<Found>, u32), String> {
    // (the guess of what is left uses the longest reach there will be, so it never overstates)
    let boosted = ask.longest() * ask.mult * BOOST_MARGIN;
    // in thousandths of a jump
    let guess = |d: f64| {
        let h = d / boosted;
        (if whole { h.ceil() } else { h } * weight * 1000.0) as u64
    };
    let mut nodes: Vec<Node> = vec![Node { pos: ask.start, star: None, parent: u32::MAX, jumps: 0, g: 0, goal: false }];
    let mut seen: HashMap<u64, u32> = HashMap::new();
    // only a route with fewer jumps than this is wanted
    let mut goal_g = beat;
    let mut goal_node = 0u32;
    let mut open: BinaryHeap<Reverse<(u64, u64, u32)>> = BinaryHeap::new();
    open.push(Reverse((guess(dist(ask.start, ask.goal)), 0, 0)));
    let mut expanded = 0u32;
    while let Some(Reverse((_, _, id))) = open.pop() {
        let n = &nodes[id as usize];
        if n.goal {
            goal_node = id;
            break;
        }
        let (pos, g, star) = (n.pos, n.g, n.star);
        if star.is_some_and(|s| seen.get(&s.id64).is_some_and(|&best| best < g)) {
            continue;
        }
        expanded += 1;
        if expanded > budget {
            break;
        }
        if expanded % 128 == 0 && !alive() {
            return Err("stopped".into());
        }
        // the reach from here: that of the tank as it will be after g jumps
        let range = ask.range_after(g);
        let step = range * STRAIGHT;
        // (a start with no neutron star cannot be supercharged: only the start itself has no star and is not the goal)
        let first = if star.is_some() || ask.start_boost { range * ask.mult * BOOST_MARGIN } else { range };
        let d = dist(pos, ask.goal);
        // the destination by plain jumps from here (with the first one boosted at a neutron star): a route is always at hand
        let straight = jumps_for(d, first, step);
        if g + straight < goal_g {
            goal_g = g + straight;
            goal_node = nodes.len() as u32;
            nodes.push(Node { pos: ask.goal, star: None, parent: id, jumps: straight, g: goal_g, goal: true });
            open.push(Reverse((goal_g as u64 * 1000, 0, goal_node)));
        }
        let mut ahead = AHEAD;
        loop {
            let reach = first + (ahead - 1) as f64 * step;
            let lo = |c: usize| cell_of(pos[c] - reach);
            let hi = |c: usize| cell_of(pos[c] + reach);
            // a gap so wide that looking at every cell would cost more than it helps: give up this way
            if (hi(0) - lo(0) + 1) as i64 * (hi(1) - lo(1) + 1) as i64 * (hi(2) - lo(2) + 1) as i64 > 60_000 {
                break;
            }
            // best[k] = the stars k jumps away that end nearest the destination
            let mut best: Vec<Vec<(f64, Star)>> = vec![Vec::with_capacity(keep + 1); ahead as usize];
            let mut any = false;
            let reach_u = (reach * UNITS) as i64;
            let (px, py, pz) = ((pos[0] * UNITS) as i64, (pos[1] * UNITS) as i64, (pos[2] * UNITS) as i64);
            for cx in lo(0)..=hi(0) {
                for cy in lo(1)..=hi(1) {
                    for cz in lo(2)..=hi(2) {
                        // a cell wholly out of reach, or with no point nearer the destination than here, is not read
                        let near = |p: [f64; 3]| {
                            let c = [cx, cy, cz];
                            let mut q = [0.0; 3];
                            for i in 0..3 {
                                let a = c[i] as f64 * CELL_LY;
                                q[i] = p[i].clamp(a, a + CELL_LY);
                            }
                            dist(q, p)
                        };
                        if near(pos) > reach || near(ask.goal) >= d {
                            continue;
                        }
                        for s in index.cell(cx, cy, cz)?.iter() {
                            let (dx, dy, dz) = (s.x as i64 - px, s.y as i64 - py, s.z as i64 - pz);
                            if dx * dx + dy * dy + dz * dz > reach_u * reach_u {
                                continue;
                            }
                            let p = s.pos();
                            let left = dist(p, ask.goal);
                            if left >= d - 1.0 {
                                continue;
                            }
                            let k = jumps_for(dist(pos, p), first, step);
                            if k > ahead {
                                continue;
                            }
                            any = true;
                            let list = &mut best[(k - 1) as usize];
                            if list.len() == keep && left >= list[keep - 1].0 {
                                continue;
                            }
                            let at = list.partition_point(|e| e.0 <= left);
                            list.insert(at, (left, *s));
                            list.truncate(keep);
                        }
                    }
                }
            }
            for (i, list) in best.iter().enumerate() {
                let k = i as u32 + 1;
                for (left, s) in list {
                    let ng = g + k;
                    if ng + (*left / boosted).ceil() as u32 >= goal_g || seen.get(&s.id64).is_some_and(|&b| b <= ng) {
                        continue;
                    }
                    seen.insert(s.id64, ng);
                    let nid = nodes.len() as u32;
                    nodes.push(Node { pos: s.pos(), star: Some(*s), parent: id, jumps: k, g: ng, goal: false });
                    open.push(Reverse((ng as u64 * 1000 + guess(*left), (*left * 4.0) as u64, nid)));
                }
            }
            if any || d <= reach {
                break;
            }
            ahead *= 2; // a gap with no neutron star: look further (normal jumps carry the ship across)
        }
    }
    if goal_node == 0 {
        return Ok((None, expanded));
    }
    let mut legs = Vec::new();
    let mut at = goal_node;
    while at != 0 {
        let n = &nodes[at as usize];
        legs.push(Leg { star: n.star, pos: n.pos, jumps: n.jumps, dist: dist(nodes[n.parent as usize].pos, n.pos) });
        at = n.parent;
    }
    legs.reverse();
    let jumps = nodes[goal_node as usize].g;
    Ok((Some(Found { legs, expanded, pass: 0, jumps }), expanded))
}
