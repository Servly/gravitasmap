//! The supercharged first jump of a long stretch, and what the card may honestly ask the pilot to do.
//! Some stops lie beyond one supercharged jump (there is no neutron star in between). The game's route plotter does not use the
//! supercharge (measured in the game, 17 Dec 2026: 11 jumps plotted for a stretch that is 1 boosted + 5 plain), so plotting there
//! throws it away. At the neutron star a system is named to TARGET for the boosted jump; the rest is plotted from there as usual.
//! And the card says "jump" only when the ship can reach the stop. Pure numbers: no state, no network.
use super::route::{dist, jumps_for, STRAIGHT};
use super::steer::{Fuel, Now};
use super::{Ship, Stop};

/// how far short of the supercharged reach a system is looked for, and how far around that point (ly; the wider one when the first is empty)
const SHORT: f64 = 0.95;
pub const AROUND: [f64; 2] = [40.0, 100.0];
/// the game may let a jump go a hair farther than the numbers say
const SLACK: f64 = 1.002;

/// The system to target for the boosted jump. Kept while the ship sits at `from` and the next stop is still `to`; never saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Via {
    pub name: String,
    pub id64: u64,
    pub pos: [f64; 3],
    pub from: u64,
    pub to: u64,
    pub to_name: String,
}

/// The via, when it still belongs to where the ship is and to the stop ahead.
pub fn active<'a>(via: Option<&'a Via>, here: u64, next: Option<&Stop>) -> Option<&'a Via> {
    via.filter(|v| v.from == here && next.is_some_and(|s| s.id64 == v.to && s.name == v.to_name))
}

/// (plain, supercharged) reach of the next jump with the fuel aboard, ly. None: the ship or the tank is not known.
pub fn reach(ship: &Ship, fuel: Option<f64>, mult: f64) -> Option<(f64, f64)> {
    if !ship.drive.known() {
        return None;
    }
    let r = ship.drive.reach(fuel?, ship.cargo);
    (r.is_finite() && r > 1.0).then_some((r, r * mult))
}

/// What the pilot can do with the stop on the card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    /// one jump: it can be made
    Jump,
    /// one jump, once the drive is supercharged here
    Supercharge,
    /// farther than one jump: the game plots it
    Plot,
    /// farther than one supercharged jump, at a neutron star: a system on the way has to be targeted
    Aside,
}

/// `d`: the stop's distance from here (None: not known, then the route's `jumps` decides). `boosted`: supercharged now.
/// `star`: at a neutron star, so the drive can be.
pub fn aim(d: Option<f64>, jumps: u32, reach: Option<(f64, f64)>, boosted: bool, star: bool) -> Aim {
    let too_far = if boosted || star { Aim::Aside } else { Aim::Plot };
    let (Some(d), Some((plain, boost))) = (d, reach) else {
        return if jumps <= 1 { Aim::Jump } else { too_far };
    };
    let within = |r: f64| d <= r * SLACK;
    if within(if boosted { boost } else { plain }) {
        Aim::Jump
    } else if star && !boosted && within(boost) {
        Aim::Supercharge
    } else {
        too_far
    }
}

/// Where to ask for a system: just short of the supercharged reach, on the line to the stop.
pub fn aim_point(now: &Now, to: [f64; 3]) -> [f64; 3] {
    let d = dist(now.pos, to);
    let t = if d > 0.0 { (SHORT * now.first() / d).min(1.0) } else { 0.0 };
    [0, 1, 2].map(|i| now.pos[i] + (to[i] - now.pos[i]) * t)
}

/// Plain jumps from `from` to `to`.
pub fn plain_jumps(from: [f64; 3], to: [f64; 3], plain: f64) -> u32 {
    jumps_for(dist(from, to), plain, plain * STRAIGHT)
}

/// The system to target: within the supercharged reach, the fewest plain jumps on to the stop, then the nearest to it. Only one that
/// saves jumps against plotting the whole way from here.
pub fn pick<'a>(now: &Now, to: [f64; 3], here: u64, to_id: u64, stars: &'a [Fuel]) -> Option<&'a Fuel> {
    let plain = now.reaches()[0];
    let without = plain_jumps(now.pos, to, plain);
    stars
        .iter()
        .filter(|s| s.id64 != here && s.id64 != to_id && dist(now.pos, s.pos) <= now.first())
        .map(|s| (plain_jumps(s.pos, to, plain), dist(s.pos, to), s))
        .filter(|(n, _, _)| 1 + n < without)
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, s)| s)
}

#[cfg(test)]
mod tests {
    use super::super::model::Drive;
    use super::*;

    fn now() -> Now {
        let drive = Drive { max_range: 92.971107, unladen: 1183.650024, booster: 10.5, power: 2.5025, per_jump: 6.8 };
        Now { pos: [0.0, 0.0, 0.0], boost: true, fuel: 218.0, cargo: 36.0, drive, mult: 6.0, scale: 1.0 }
    }

    fn star(x: f64, z: f64, id: u64) -> Fuel {
        Fuel { name: format!("S{id}"), id64: id, pos: [x, 0.0, z] }
    }

    #[test]
    fn the_card_says_jump_only_when_the_ship_can() {
        let reach = Some((80.0, 480.0));
        // the screenshots of 17 Dec: 509 and 843 ly, "Targeted · jump"
        assert_eq!(aim(Some(508.8), 2, reach, true, true), Aim::Aside);
        assert_eq!(aim(Some(843.4), 6, reach, false, true), Aim::Aside);
        assert_eq!(aim(Some(472.0), 1, reach, true, true), Aim::Jump);
        assert_eq!(aim(Some(480.5), 1, reach, true, true), Aim::Jump, "a hair over is the game's to judge");
        assert_eq!(aim(Some(472.0), 1, reach, false, true), Aim::Supercharge);
        assert_eq!(aim(Some(472.0), 6, reach, false, false), Aim::Plot);
        assert_eq!(aim(Some(75.0), 1, reach, false, false), Aim::Jump);
        // nothing known of the ship: the route's own count decides
        assert_eq!(aim(None, 1, reach, false, false), Aim::Jump);
        assert_eq!(aim(Some(843.0), 6, None, false, false), Aim::Plot);
        assert_eq!(aim(Some(843.0), 6, None, true, true), Aim::Aside);
    }

    #[test]
    fn the_system_named_is_in_reach_and_leaves_the_fewest_jumps() {
        let n = now();
        let first = n.first();
        assert!(first > 460.0 && first < 500.0, "{first}");
        let to = [843.0, 0.0, 0.0];
        let at = aim_point(&n, to);
        assert!((at[0] - 0.95 * first).abs() < 0.01 && at[1] == 0.0);
        let stars = [star(first + 5.0, 0.0, 1), star(300.0, 0.0, 2), star(460.0, 10.0, 3), star(455.0, 0.0, 4)];
        // (the first is out of reach; 3 is the nearest to the stop among those with the fewest jumps on)
        assert_eq!(pick(&n, to, 99, 7, &stars).unwrap().id64, 3);
        assert!(pick(&n, to, 3, 4, &stars[2..]).is_none(), "never here, never the stop itself");
        // a system that saves no jump is not named
        assert!(pick(&n, to, 99, 7, &[star(5.0, 0.0, 8)]).is_none());
        assert!(pick(&n, to, 99, 7, &[]).is_none());
    }

    #[test]
    fn a_via_belongs_to_one_place_and_one_stop() {
        let stop = Stop { name: "Far".into(), id64: 7, pos: Some([843.0, 0.0, 0.0]), jumps: 6, dist: 843.0, neutron: true, fill: 0.0 };
        let via = Via { name: "On the way".into(), id64: 3, pos: [460.0, 0.0, 0.0], from: 99, to: 7, to_name: "Far".into() };
        assert!(active(Some(&via), 99, Some(&stop)).is_some());
        assert!(active(Some(&via), 3, Some(&stop)).is_none(), "arrived, or gone elsewhere");
        assert!(active(Some(&via), 99, Some(&Stop { id64: 8, ..stop.clone() })).is_none(), "the route changed");
        assert!(active(Some(&via), 99, None).is_none());
        assert!(active(None, 99, Some(&stop)).is_none());
    }
}
