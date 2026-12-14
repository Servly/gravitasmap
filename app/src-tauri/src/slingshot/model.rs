//! Slingshot's fuel and range: what one jump reaches and burns with the fuel aboard now. Pure numbers, no state.
//!
//! The game's own MaxJumpRange (the Loadout) anchors it, so no table of the drive's optimal mass is needed:
//!   reach(fuel) = (MaxJumpRange - booster) x (unladen + M) / (unladen + fuel + cargo) + booster
//!   fuel burned = M x (distance / (boost x reach))^P
//! M is the most fuel the drive burns in one jump, P its fuel power, booster the Guardian FSD booster's light years, boost what the
//! jump is supercharged by (1, 4 or 6). The reserve tank does not count in the mass. Checked on 14 Dec 2026 against 78 jumps of one
//! ship (a Mk II SCO drive): the 49 supercharged ones came out exact, the plain ones within 0.02 t.

/// The most fuel one jump burns on the Mk II SCO drive (6x at a neutron star). Its fuel power is its own too.
const MKII_PER_JUMP: f64 = 6.8;
const MKII_POWER: f64 = 2.5025;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    /// the Loadout's MaxJumpRange: one jump's fuel aboard, no cargo
    pub max_range: f64,
    pub unladen: f64,
    /// the Guardian FSD booster's light years (0: none)
    pub booster: f64,
    /// the fuel power (0: no drive known)
    pub power: f64,
    /// the most fuel one jump burns (0: not known yet, it is worked out from the first jumps flown)
    pub per_jump: f64,
}

/// The Guardian FSD booster's light years by its size.
pub fn booster_ly(item: &str) -> f64 {
    if !item.contains("guardianfsdbooster") {
        return 0.0;
    }
    match () {
        _ if item.contains("size5") => 10.5,
        _ if item.contains("size4") => 9.25,
        _ if item.contains("size3") => 7.75,
        _ if item.contains("size2") => 6.0,
        _ => 4.0,
    }
}

/// (fuel power, most fuel per jump or 0) of a Frame Shift Drive by its item name.
/// The power goes with the size: 2.00 at size 2, 0.15 more each size up.
pub fn drive_numbers(item: &str) -> (f64, f64) {
    if item.contains("overchargebooster_mkii") {
        return (MKII_POWER, MKII_PER_JUMP);
    }
    let size = item.split("_size").nth(1).and_then(|s| s.split('_').next()).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    if !item.contains("hyperdrive") || !(2..=8).contains(&size) {
        return (0.0, 0.0);
    }
    (2.0 + 0.15 * (size - 2) as f64, 0.0)
}

impl Drive {
    /// Enough is known to work out reach and fuel.
    pub fn known(&self) -> bool {
        self.power > 1.0 && self.per_jump > 0.0 && self.unladen > 0.0 && self.max_range > self.booster
    }

    /// One plain jump's reach with this fuel and cargo aboard. With less fuel than one full jump burns, the fuel sets the limit.
    pub fn reach(&self, fuel: f64, cargo: f64) -> f64 {
        if !self.known() || fuel <= 0.0 {
            return 0.0;
        }
        let r = (self.max_range - self.booster) * (self.unladen + self.per_jump) / (self.unladen + fuel + cargo.max(0.0)) + self.booster;
        r * (fuel / self.per_jump).min(1.0).powf(1.0 / self.power)
    }

    /// The fuel a jump of `ly` burns, supercharged `boost` times, with this much aboard before it.
    pub fn burn(&self, ly: f64, boost: f64, fuel: f64, cargo: f64) -> f64 {
        let r = self.reach(fuel.max(self.per_jump), cargo) * boost.max(1.0);
        if r <= 0.0 {
            return 0.0;
        }
        self.per_jump * (ly.max(0.0) / r).powf(self.power)
    }

    /// The most fuel per jump that explains a jump flown: `burned` for `ly`, with `fuel` aboard before it.
    /// None when the numbers make no sense (the burn grows with M, so it is found by halving).
    pub fn per_jump_from(&self, ly: f64, burned: f64, boost: f64, fuel: f64, cargo: f64) -> Option<f64> {
        if !(self.power > 1.0 && self.unladen > 0.0 && ly > 0.0 && burned > 0.05 && fuel >= burned) {
            return None;
        }
        let (mut lo, mut hi) = (0.3, 30.0);
        for _ in 0..50 {
            let m = (lo + hi) / 2.0;
            let d = Drive { per_jump: m, ..*self };
            // (a tank with less than m aboard cannot have burned more than it holds: the halving handles it through reach)
            if d.burn(ly, boost, fuel, cargo) > burned {
                hi = m;
            } else {
                lo = m;
            }
        }
        let m = (lo + hi) / 2.0;
        (m > 0.35 && m < 29.0 && burned <= m * 1.02).then_some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk2() -> Drive {
        Drive { max_range: 92.915726, unladen: 1184.449951, booster: 10.5, power: 2.5025, per_jump: 6.8 }
    }

    #[test]
    fn the_game_s_max_range_comes_out_again() {
        assert!((mk2().reach(6.8, 0.0) - 92.915726).abs() < 1e-9);
        // a full tank and a hold of cargo cost light years, a lighter tank gives them back
        let (full, half) = (mk2().reach(256.0, 36.0), mk2().reach(64.0, 36.0));
        assert!(full > 76.0 && full < 78.0, "{full}");
        assert!(half > full + 9.0, "{half}");
        // a jump at the limit burns the most one jump may
        assert!((mk2().burn(6.0 * full, 6.0, 256.0, 36.0) - 6.8).abs() < 1e-6);
        // an almost empty tank reaches less, not more
        assert!(mk2().reach(2.0, 0.0) < mk2().reach(6.8, 0.0) * 0.7);
    }

    #[test]
    fn the_most_fuel_per_jump_is_found_from_a_jump() {
        let d = mk2();
        for (ly, boost, fuel) in [(461.0, 6.0, 250.0), (60.0, 1.0, 100.0), (300.0, 4.0, 40.0)] {
            let burned = d.burn(ly, boost, fuel, 36.0);
            let m = Drive { per_jump: 0.0, ..d }.per_jump_from(ly, burned, boost, fuel, 36.0).unwrap();
            assert!((m - 6.8).abs() < 0.01, "{ly} {boost} {fuel}: {m}");
        }
        assert_eq!(d.per_jump_from(100.0, 0.0, 1.0, 100.0, 0.0), None);
        assert_eq!(d.per_jump_from(100.0, 5.0, 1.0, 2.0, 0.0), None);
    }

    #[test]
    fn drives_by_their_names() {
        assert_eq!(drive_numbers("int_hyperdrive_overcharge_size8_class5_overchargebooster_mkii"), (2.5025, 6.8));
        assert_eq!(drive_numbers("int_hyperdrive_overcharge_size5_class5"), (2.45, 0.0));
        assert_eq!(drive_numbers("int_hyperdrive_size2_class1_free"), (2.0, 0.0));
        assert_eq!(drive_numbers("int_powerplant_size5_class5"), (0.0, 0.0));
        assert_eq!(drive_numbers(""), (0.0, 0.0));
        assert_eq!((booster_ly("int_guardianfsdbooster_size5"), booster_ly("int_guardianfsdbooster_size1"), booster_ly("int_cargorack_size5_class1")), (10.5, 4.0, 0.0));
    }
}
