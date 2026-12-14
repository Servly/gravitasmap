//! Slingshot's live look: after every arrival the next stretch of the route is looked at again with the fuel aboard now. A lighter
//! tank reaches farther, so a way with fewer jumps may open; a heavier one may not make the planned hop. It also sees the fuel
//! running low before the end, and says how much to scoop and where. Numbers and the star list only: no state, no network.
use super::index::Index;
use super::model::Drive;
use super::route::{self, dist, jumps_for, BOOST_MARGIN, STRAIGHT};
use super::Stop;

/// how many stops ahead one look covers
pub const WINDOW: usize = 12;
/// the part of a full jump's fuel a coming jump is taken to burn (less than it does, so the tank is not thought lighter than it will be)
const BURN: f64 = 0.8;
/// the live reach is planned a little under what the numbers say
const MARGIN: f64 = 0.995;
/// how many jumps ahead the reach is worked out for one by one
const DEPTH: usize = 24;

#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub pos: [f64; 3],
    /// the ship can supercharge (or has): the next jump goes `mult` times as far
    pub boost: bool,
    /// the main tank, t
    pub fuel: f64,
    pub cargo: f64,
    pub drive: Drive,
    pub mult: f64,
    /// the player's own margin: the range the route was planned with over the ship's own (1: the ship's)
    pub scale: f64,
}

impl Now {
    /// The plain reach with this much aboard.
    fn reach_with(&self, fuel: f64) -> f64 {
        (self.drive.reach(fuel, self.cargo) * self.scale * MARGIN).clamp(5.0, 500.0)
    }

    /// The plain reach after 0, 1, 2 … more jumps.
    pub fn reaches(&self) -> Vec<f64> {
        let m = self.drive.per_jump;
        (0..DEPTH).map(|k| self.reach_with((self.fuel - k as f64 * BURN * m).max(m.min(self.fuel)))).collect()
    }

    /// The reach of the very next jump, supercharged when it can be.
    pub fn first(&self) -> f64 {
        let r = self.reach_with(self.fuel);
        if self.boost { r * self.mult * BOOST_MARGIN } else { r }
    }
}

/// Looks for a way with fewer jumps to the stop `WINDOW` ahead (or the next fuel stop, or the end). The route's stops with that
/// stretch replaced; None: the plan stays as it is.
pub fn shorten(ix: &mut Index, now: &Now, stops: &[Stop], next: usize) -> Option<Vec<Stop>> {
    if next >= stops.len() || !now.drive.known() {
        return None;
    }
    let end = (next + WINDOW - 1).min(stops.len() - 1);
    // never across a fuel stop: what lies behind it is flown with another tank
    let end = (next..=end).find(|&i| stops[i].fill > 0.0).unwrap_or(end);
    if stops[next..=end].iter().any(|s| s.pos.is_none()) {
        return None;
    }
    let goal = stops[end].pos?;
    if dist(now.pos, goal) < 1.0 {
        return None;
    }
    // what the route as it stands needs, measured the same way as a new one would be: with the tank as it will be at each hop (a hop
    // may take more jumps than planned, or fewer)
    let later = now.reaches();
    let (mut from, mut boost, mut planned) = (now.pos, now.boost, 0u32);
    for s in &stops[next..=end] {
        let to = s.pos?;
        let r = later[(planned as usize).min(later.len() - 1)];
        planned += jumps_for(dist(from, to), if boost { r * now.mult * BOOST_MARGIN } else { r }, r * STRAIGHT);
        (from, boost) = (to, s.neutron);
    }
    if planned <= 1 {
        return None;
    }
    let found = route::plan(ix, &route::Ask { start: now.pos, start_boost: now.boost, goal, range: later[0], mult: now.mult, later, beat: planned }, || true).ok()?;
    if found.jumps >= planned {
        return None;
    }
    let mut new = stops[..next].to_vec();
    let n = found.legs.len();
    for (i, l) in found.legs.iter().enumerate() {
        let at_goal = i + 1 == n || l.star.is_some_and(|s| s.id64 == stops[end].id64);
        if at_goal {
            new.push(Stop { jumps: l.jumps, dist: l.dist, ..stops[end].clone() });
            break;
        }
        let s = l.star?;
        new.push(Stop { name: ix.name(s.name), id64: s.id64, pos: Some(l.pos), jumps: l.jumps, dist: l.dist, neutron: true, fill: 0.0 });
    }
    new.extend_from_slice(&stops[end + 1..]);
    Some(new)
}

/// The fuel each coming stop's hop burns, from here on (a gap's further jumps count as full ones).
fn burns(now: &Now, stops: &[Stop], next: usize) -> Vec<f64> {
    let m = now.drive.per_jump;
    let (mut from, mut boost, mut fuel) = (now.pos, now.boost, now.fuel);
    stops[next..].iter().map(|s| {
        let to = s.pos.unwrap_or(from);
        let d = if s.pos.is_some() { dist(from, to) } else { s.dist };
        let first = now.drive.burn(d, if boost { now.mult } else { 1.0 }, fuel, now.cargo).min(m);
        let burned = first + s.jumps.saturating_sub(1) as f64 * m;
        fuel = if s.fill > 0.0 { s.fill } else { (fuel - burned).max(0.0) };
        (from, boost) = (to, s.neutron);
        burned
    }).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Need {
    /// what the tank should hold after scooping, t (a whole 5)
    pub fill: f64,
    /// the first stop the tank would reach below the reserve
    pub at: usize,
}

/// Is the fuel going to run low on the way? `cap` is the tank, `reserve` what should never be gone under.
pub fn need(now: &Now, stops: &[Stop], next: usize, cap: f64, reserve: f64) -> Option<Need> {
    if next >= stops.len() || !now.drive.known() || cap <= 0.0 {
        return None;
    }
    let (mut fuel, mut total, mut low) = (now.fuel, 0.0, None);
    let mut filled_later = false;
    for (k, b) in burns(now, stops, next).into_iter().enumerate() {
        fuel -= b;
        total += b;
        if fuel < reserve && low.is_none() {
            low = Some(next + k);
        }
        if stops[next + k].fill > 0.0 {
            filled_later = true;
            break;
        }
    }
    let at = low?;
    // the end is reached with a jump's fuel to spare: nothing to do (the card's warning still speaks)
    if !filled_later && now.fuel - total >= now.drive.per_jump {
        return None;
    }
    let m = now.drive.per_jump;
    // carrying more than needed costs reach, stopping often costs time: about sqrt(2 x ship x full jump) is a good load
    let load = (2.0 * now.drive.unladen * m).sqrt() + reserve;
    let fill = load.min(total + reserve + m).max(now.fuel + 2.0 * m);
    Some(Need { fill: ((fill / 5.0).ceil() * 5.0).min(cap), at })
}

/// A planned detour for fuel that is not reached yet is taken out again; the stop behind it is measured from here.
pub fn without_fuel_stops(now: &Now, stops: &[Stop], next: usize) -> Vec<Stop> {
    let mut out = stops[..next.min(stops.len())].to_vec();
    let mut skipped = false;
    let mut from = now.pos;
    let mut boost = now.boost;
    for s in &stops[next.min(stops.len())..] {
        // (only a detour put in for fuel goes; the destination stays whatever it carries)
        if s.fill > 0.0 && out.len() + 1 < stops.len() {
            skipped = true;
            continue;
        }
        let mut s = s.clone();
        if skipped {
            if let Some(p) = s.pos {
                let d = dist(from, p);
                let r = now.reach_with(now.fuel);
                s.jumps = jumps_for(d, if boost { r * now.mult * BOOST_MARGIN } else { r }, r * STRAIGHT);
                s.dist = d;
            }
            skipped = false;
        }
        (from, boost) = (s.pos.unwrap_or(from), s.neutron);
        out.push(s);
    }
    out
}

/// A scoopable star to fill up at.
#[derive(Debug, Clone, PartialEq)]
pub struct Fuel {
    pub name: String,
    pub id64: u64,
    pub pos: [f64; 3],
}

/// Where to ask for fuel stars: a point towards the next stop that the next jump reaches, and how far around it (a plain jump,
/// so the next stop is one jump on from there).
pub fn fuel_search(now: &Now, to: [f64; 3], fill: f64) -> ([f64; 3], f64) {
    let d = dist(now.pos, to);
    let t = if d > 0.0 { (0.9 * now.first() / d).min(1.0) } else { 0.0 };
    let at = [0, 1, 2].map(|i| now.pos[i] + (to[i] - now.pos[i]) * t);
    (at, (now.reach_with(fill) * STRAIGHT).floor())
}

/// The star to fill up at: one jump from here, and as near the next stop as can be.
pub fn pick_fuel<'a>(now: &Now, to: [f64; 3], here: u64, stars: &'a [Fuel]) -> Option<&'a Fuel> {
    stars.iter().filter(|s| s.id64 != here && dist(now.pos, s.pos) <= now.first()).min_by(|a, b| dist(a.pos, to).total_cmp(&dist(b.pos, to)))
}

/// The route with the fuel star put in before the next stop.
pub fn with_fuel_stop(now: &Now, stops: &[Stop], next: usize, star: &Fuel, fill: f64) -> Vec<Stop> {
    let mut out = stops[..next].to_vec();
    out.push(Stop { name: star.name.clone(), id64: star.id64, pos: Some(star.pos), jumps: 1, dist: dist(now.pos, star.pos), neutron: false, fill });
    let mut rest = stops[next..].to_vec();
    if let Some(s) = rest.first_mut() {
        if let Some(p) = s.pos {
            let d = dist(star.pos, p);
            let r = now.reach_with(fill);
            s.jumps = jumps_for(d, r, r * STRAIGHT);
            s.dist = d;
        }
    }
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(fuel: f64) -> Now {
        let drive = Drive { max_range: 92.915726, unladen: 1184.45, booster: 10.5, power: 2.5025, per_jump: 6.8 };
        Now { pos: [0.0, 0.0, 0.0], boost: true, fuel, cargo: 36.0, drive, mult: 6.0, scale: 1.0 }
    }

    fn stop(x: f64, jumps: u32) -> Stop {
        Stop { name: format!("S{x}"), id64: x as u64, pos: Some([x, 0.0, 0.0]), jumps, dist: 450.0, neutron: true, fill: 0.0 }
    }

    #[test]
    fn a_lighter_tank_reaches_farther() {
        assert!(now(64.0).first() > now(256.0).first() + 30.0);
        let r = now(200.0).reaches();
        assert!(r.windows(2).all(|w| w[1] >= w[0]) && r[23] > r[0]);
    }

    #[test]
    fn fuel_running_out_before_the_end_asks_for_a_stop() {
        // 30 full hops of 450 ly: about 190 t; with 60 aboard it runs low on the way
        let stops: Vec<Stop> = (1..=30).map(|i| stop(450.0 * i as f64, 1)).collect();
        let n = need(&now(60.0), &stops, 0, 256.0, 25.6).unwrap();
        assert!(n.at >= 3 && n.at <= 8, "{n:?}");
        assert!(n.fill > 100.0 && n.fill <= 170.0, "{n:?}");
        // enough aboard for the whole way: nothing
        assert_eq!(need(&now(250.0), &stops, 0, 256.0, 25.6), None);
        // nearly at the end: under the reserve, but it gets there with a jump to spare
        assert_eq!(need(&now(30.0), &stops[..2], 0, 256.0, 25.6), None);
        // a short way to go takes on only what it needs
        let n = need(&now(12.0), &stops[..5], 0, 256.0, 25.6).unwrap();
        assert!(n.fill < 75.0, "{n:?}");
        assert_eq!(n.at, 0);
    }

    #[test]
    fn a_fuel_star_goes_in_before_the_next_stop_and_comes_out_again() {
        let stops = vec![stop(450.0, 1), stop(900.0, 1)];
        let n = now(20.0);
        let (at, around) = fuel_search(&n, [450.0, 0.0, 0.0], 120.0);
        assert_eq!(at, [450.0, 0.0, 0.0]);
        assert!(around > 70.0 && around < 90.0, "{around}");
        let star = |x: f64, z: f64, id| Fuel { name: format!("F{id}"), id64: id, pos: [x, 0.0, z] };
        let stars = [star(700.0, 0.0, 1), star(435.0, 10.0, 2), star(440.0, 40.0, 3)];
        // (the first is out of reach, of the others the nearer to the next stop)
        let best = pick_fuel(&n, [450.0, 0.0, 0.0], 99, &stars).unwrap();
        assert_eq!(best.id64, 2);
        let with = with_fuel_stop(&n, &stops, 0, best, 120.0);
        assert_eq!((with.len(), with[0].fill, with[0].jumps, with[1].jumps, with[2].jumps), (3, 120.0, 1, 1, 1));
        // (there is a jump's fuel left at the star, and nothing runs low behind the filling)
        assert_eq!(need(&n, &with, 0, 256.0, 6.8), None);
        let back = without_fuel_stops(&n, &with, 0);
        assert_eq!(back.iter().map(|s| s.id64).collect::<Vec<_>>(), vec![450, 900]);
        assert_eq!((back[0].jumps, back[0].dist), (1, 450.0));
    }
}
