//! WAYPOINTS: the maths on a ball (distance, bearing, the turn to make) and reading a pasted or typed position.
//! Own code, f64 all through. A body is a ball of the radius the game gives (Status.json PlanetRadius, metres); nothing here knows the game.
//! Every function takes degrees (as the game writes them) and gives degrees or metres.

/// Radius used only when the game did not give one (a typed list with no live body). Never shown as a fact.
pub const FALLBACK_RADIUS: f64 = 1_000_000.0;

/// Whole turn into -180..180 (180 stays 180, -180 becomes 180).
pub fn wrap180(a: f64) -> f64 {
    if !a.is_finite() { return 0.0; }
    let m = (a + 180.0).rem_euclid(360.0) - 180.0;
    if m <= -180.0 { 180.0 } else { m }
}

/// Great-circle distance in metres (haversine) on a ball of this radius.
pub fn distance(radius: f64, lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = if radius.is_finite() && radius > 0.0 { radius } else { FALLBACK_RADIUS };
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    // (rounding can leave a hair above 1: asin would give NaN)
    2.0 * r * a.sqrt().min(1.0).asin()
}

/// Initial bearing from point 1 to point 2, 0..360 (north = 0, east = 90). The same point gives 0.
pub fn bearing(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dl = (lon2 - lon1).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    if x == 0.0 && y == 0.0 { return 0.0; }
    let b = y.atan2(x).to_degrees().rem_euclid(360.0);
    if b >= 360.0 { 0.0 } else { b }
}

/// How far to turn from `heading` to face `bearing`, -180..180 (positive = turn right).
pub fn turn(bearing: f64, heading: f64) -> f64 { wrap180(bearing - heading) }

/// One answer for the compass: where the place is from here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim { pub dist: f64, pub bearing: f64, pub turn: f64 }

pub fn aim(radius: f64, from: (f64, f64), heading: f64, to: (f64, f64)) -> Aim {
    let dist = distance(radius, from.0, from.1, to.0, to.1);
    let b = bearing(from.0, from.1, to.0, to.1);
    Aim { dist, bearing: b, turn: turn(b, heading) }
}

/// The straight way to a place from a height: what the windows show while flying. `ground` is the distance along the ball, `alt` the height above
/// it (the game's Altitude: above the terrain close to a body, above the mean radius higher up. The place's own height is not known, so it is taken
/// to be level with that). `dist` is the shortest way that does not go through the ball: the straight line while the place is in sight, beyond the
/// horizon the line to the horizon and then along the surface (no jump between the two). `down` is the angle below the local horizon to look at it,
/// in degrees (beyond the horizon: the dip of the horizon).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight { pub dist: f64, pub down: f64, pub seen: bool }

pub fn sight(radius: f64, ground: f64, alt: f64) -> Sight {
    let r = if radius.is_finite() && radius > 0.0 { radius } else { FALLBACK_RADIUS };
    let g = if ground.is_finite() { ground.max(0.0) } else { 0.0 };
    let h = if alt.is_finite() { alt.max(0.0) } else { 0.0 };
    if h == 0.0 { return Sight { dist: g, down: 0.0, seen: g == 0.0 }; }
    let th = (g / r).min(std::f64::consts::PI);
    let dip = (r / (r + h)).min(1.0).acos();
    if th <= dip {
        // (the chord written with the half angle: the plain law of cosines loses the metres on a big ball)
        let s2 = (th / 2.0).sin().powi(2);
        Sight { dist: (h * h + 4.0 * r * (r + h) * s2).sqrt(), down: (h + 2.0 * r * s2).atan2(r * th.sin()).to_degrees(), seen: true }
    } else {
        Sight { dist: (h * (2.0 * r + h)).sqrt() + r * (th - dip), down: dip.to_degrees(), seen: false }
    }
}

/// The straight-line metres of one degree of latitude on this ball (a step the game takes in degrees, told in metres).
pub fn metres_per_degree(radius: f64) -> f64 {
    let r = if radius.is_finite() && radius > 0.0 { radius } else { FALLBACK_RADIUS };
    r * std::f64::consts::PI / 180.0
}

pub fn valid(lat: f64, lon: f64) -> bool { lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0 }

/// "4,744758" or "4.744758" as a number (one decimal comma or point; nothing else).
pub fn num(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() || t.matches('.').count() > 1 { return None; }
    let v: f64 = t.parse().ok()?;
    v.is_finite().then_some(v)
}

/// A position typed or pasted by a person: `4,744758; 23,822693`, `4.744758, 23.822693`, `4.74 23.82`, `-12.5 33.1`,
/// `4.74 S 23.82 E`, `4.74° S, 23.82° E`, `N 4.74 E 23.82`. Exactly two numbers are needed (one number, three, or text that is not a position
/// gives None: a guess would put a place on the wrong side of a planet). Out of range (lat beyond 90, lon beyond 180) gives None.
pub fn parse_position(text: &str) -> Option<(f64, f64)> {
    use regex::Regex;
    use std::sync::OnceLock;
    static SUFFIX: OnceLock<Regex> = OnceLock::new();
    static PREFIX: OnceLock<Regex> = OnceLock::new();
    // (the degree sign is a space; a real minus sign and the dashes are read as a hyphen)
    let t = text.replace(['\u{b0}', '\u{ba}'], " ").replace(['\u{2212}', '\u{2013}', '\u{2014}'], "-");
    let t = t.trim();
    if t.is_empty() || t.len() > 200 { return None; }
    let prefix_style = t.chars().next().is_some_and(|c| matches!(c.to_ascii_uppercase(), 'N' | 'S' | 'E' | 'W'));
    let mut found: Vec<(Option<char>, f64)> = Vec::new();
    if prefix_style {
        let re = PREFIX.get_or_init(|| Regex::new(r"(?i)([NSEW])\s*([-+]?\d+(?:[.,]\d+)?)").unwrap());
        for c in re.captures_iter(t) {
            found.push((c[1].chars().next().map(|x| x.to_ascii_uppercase()), num(&c[2])?));
        }
    } else {
        let re = SUFFIX.get_or_init(|| Regex::new(r"(?i)([-+]?\d+(?:[.,]\d+)?)(?:\s*([NSEW])\b)?").unwrap());
        for c in re.captures_iter(t) {
            found.push((c.get(2).and_then(|m| m.as_str().chars().next()).map(|x| x.to_ascii_uppercase()), num(&c[1])?));
        }
    }
    if found.len() != 2 { return None; }
    // anything left over that is not a separator or a word of the kind "lat" makes the text not a position
    let (mut a, mut b) = (found[0], found[1]);
    let is_lat = |l: Option<char>| matches!(l, Some('N') | Some('S'));
    let is_lon = |l: Option<char>| matches!(l, Some('E') | Some('W'));
    if is_lon(a.0) || is_lat(b.0) { std::mem::swap(&mut a, &mut b); }
    if is_lon(a.0) || is_lat(b.0) { return None; } // (two of the same kind: "4 N 5 N")
    let sign = |l: Option<char>, v: f64| match l { Some('S') | Some('W') => -v.abs(), Some('N') | Some('E') => v.abs(), _ => v };
    let (lat, lon) = (sign(a.0, a.1), sign(b.0, b.1));
    valid(lat, lon).then_some((lat, lon))
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: f64 = 1_036_862.4375; // Luchtaine A 1 c, as Status.json gave it
    fn near(a: f64, b: f64, e: f64) -> bool { (a - b).abs() <= e }

    #[test]
    fn on_the_ground_the_straight_way_is_the_ground_way() {
        for g in [0.0, 5.0, 920.0, 50_000.0, 900_000.0] {
            let s = sight(R, g, 0.0);
            assert_eq!((s.dist, s.down), (g, 0.0));
        }
        assert_eq!(sight(R, 920.0, f64::NAN).dist, 920.0);
        assert_eq!(sight(R, 920.0, -30.0).dist, 920.0);
    }

    #[test]
    fn close_to_the_place_it_is_the_flat_triangle() {
        let s = sight(R, 1000.0, 1000.0);
        assert!(near(s.dist, 1000.0 * 2f64.sqrt(), 1.0) && near(s.down, 45.0, 0.05) && s.seen, "{s:?}");
        let s = sight(R, 0.0, 2500.0);
        assert!(near(s.dist, 2500.0, 0.001) && near(s.down, 90.0, 1e-6), "straight below: {s:?}");
        // a descent Burak flew: 920 m along the ground at 1,955 m of height is 2.16 km away, not 920 m
        let s = sight(R, 920.0, 1955.0);
        assert!(near(s.dist, 2161.0, 3.0) && near(s.down, 64.8, 0.2), "{s:?}");
    }

    #[test]
    fn far_off_the_ball_bends_and_there_is_no_jump_at_the_horizon() {
        // from orbit: 70 km along the ground at 613 km of height (matches the law of cosines on the same numbers)
        let (h, g) = (613_228.0, 69_750.0);
        let s = sight(R, g, h);
        let law = ((R + h).powi(2) + R * R - 2.0 * R * (R + h) * (g / R).cos()).sqrt();
        assert!(near(s.dist, law, 0.01) && s.seen, "{s:?} {law}");
        for h in [50.0, 3000.0, 100_000.0] {
            let edge = R * (R / (R + h)).acos();
            let (a, b) = (sight(R, edge - 0.01, h), sight(R, edge + 0.01, h));
            assert!(a.seen && !b.seen, "{h}: {a:?} {b:?}");
            assert!(near(a.dist, b.dist, 0.1) && near(a.down, b.down, 0.001), "{h}: {a:?} {b:?}");
        }
        // farther along the ground is never a shorter way (Nearest First stays right), and a ball of no radius does not give NaN
        let mut last = -1.0;
        for i in 0..400 { let d = sight(R, i as f64 * 8000.0, 5000.0).dist; assert!(d > last, "{i}"); last = d; }
        assert!(sight(0.0, 920.0, 1955.0).dist.is_finite() && sight(f64::NAN, f64::INFINITY, 10.0).dist.is_finite());
    }

    #[test]
    fn wrap_turns_into_minus_180_to_180() {
        assert_eq!(wrap180(0.0), 0.0);
        assert_eq!(wrap180(190.0), -170.0);
        assert_eq!(wrap180(-190.0), 170.0);
        assert_eq!(wrap180(180.0), 180.0);
        assert_eq!(wrap180(-180.0), 180.0);
        assert_eq!(wrap180(540.0), 180.0);
        assert_eq!(wrap180(359.0), -1.0);
        assert_eq!(wrap180(f64::NAN), 0.0);
        assert!(near(wrap180(-725.5), -5.5, 1e-9));
    }

    #[test]
    fn one_degree_of_latitude_is_the_same_everywhere() {
        let d = distance(R, 10.0, 20.0, 11.0, 20.0);
        assert!(near(d, metres_per_degree(R), 1e-6), "{d}");
        // (Earth-like check: 6,371 km, one degree 111.19 km)
        assert!(near(distance(6_371_000.0, 0.0, 0.0, 1.0, 0.0), 111_194.9, 1.0));
    }

    #[test]
    fn distance_is_symmetric_and_zero_for_the_same_point() {
        assert_eq!(distance(R, 4.7, 23.8, 4.7, 23.8), 0.0);
        let (a, b) = (distance(R, 4.7, 23.8, -30.0, -120.0), distance(R, -30.0, -120.0, 4.7, 23.8));
        assert!(near(a, b, 1e-6));
    }

    #[test]
    fn the_far_side_is_half_a_circumference_and_never_nan() {
        let half = std::f64::consts::PI * R;
        assert!(near(distance(R, 0.0, 0.0, 0.0, 180.0), half, 1e-3));
        assert!(near(distance(R, 45.0, 10.0, -45.0, -170.0), half, 1e-3));
        assert!(near(distance(R, 90.0, 0.0, -90.0, 0.0), half, 1e-3));
        assert!(distance(R, 12.0, 100.0, -12.0, -80.0).is_finite());
    }

    #[test]
    fn east_west_wrap_at_180_takes_the_short_way() {
        // 179.9 and -179.9 are 0.2 degrees apart, not 359.8
        let d = distance(R, 0.0, 179.9, 0.0, -179.9);
        assert!(near(d, 0.2 * metres_per_degree(R), 1e-3), "{d}");
        assert!(near(bearing(0.0, 179.9, 0.0, -179.9), 90.0, 1e-9)); // east over the line
        assert!(near(bearing(0.0, -179.9, 0.0, 179.9), 270.0, 1e-9));
    }

    #[test]
    fn bearings_of_the_four_points() {
        assert!(near(bearing(0.0, 0.0, 1.0, 0.0), 0.0, 1e-9));
        assert!(near(bearing(0.0, 0.0, 0.0, 1.0), 90.0, 1e-9));
        assert!(near(bearing(0.0, 0.0, -1.0, 0.0), 180.0, 1e-9));
        assert!(near(bearing(0.0, 0.0, 0.0, -1.0), 270.0, 1e-9));
        assert_eq!(bearing(5.0, 5.0, 5.0, 5.0), 0.0);
    }

    #[test]
    fn at_the_poles_distance_and_bearing_are_finite() {
        // from the north pole every direction is south: the bearing is what the formula gives and must be a number from 0 to 360
        let b = bearing(90.0, 0.0, 10.0, 45.0);
        assert!(b.is_finite() && (0.0..360.0).contains(&b), "{b}");
        let d = distance(R, 90.0, 0.0, 80.0, 45.0);
        assert!(near(d, 10.0 * metres_per_degree(R), 1e-6), "{d}");
        // towards the pole: due north from anywhere
        assert!(near(bearing(80.0, 30.0, 90.0, 0.0), 0.0, 1e-9));
        assert!(near(distance(R, 89.999999, 10.0, 89.999999, -170.0), 2.0 * 0.000001 * metres_per_degree(R), 1e-3));
    }

    #[test]
    fn a_known_great_circle() {
        // Paris to New York on a 6,371 km ball: 5,837 km, initial bearing about 291.8 degrees (standard worked example)
        let (la1, lo1, la2, lo2) = (48.8566, 2.3522, 40.7128, -74.0060);
        assert!(near(distance(6_371_000.0, la1, lo1, la2, lo2), 5_837_000.0, 3_000.0));
        assert!(near(bearing(la1, lo1, la2, lo2), 291.8, 0.3));
    }

    #[test]
    fn small_and_large_bodies_scale_with_the_radius() {
        // the same two coordinates on a 200 km moon and a 20,000 km giant: distance scales with the radius
        let (small, big) = (distance(200_000.0, 1.0, 1.0, 2.0, 3.0), distance(20_000_000.0, 1.0, 1.0, 2.0, 3.0));
        assert!(near(big / small, 100.0, 1e-9));
        // a tiny asteroid, 50 km: 100 m is a big angle
        let d = distance(50_000.0, 0.0, 0.0, 0.0, 0.1146);
        assert!(near(d, 100.0, 0.2), "{d}");
        // no radius given (0, negative, NaN): falls back, never divides by zero
        assert!(distance(0.0, 0.0, 0.0, 1.0, 0.0).is_finite());
        assert!(distance(f64::NAN, 0.0, 0.0, 1.0, 0.0).is_finite());
    }

    #[test]
    fn the_turn_is_relative_to_the_heading_and_wraps() {
        assert_eq!(turn(10.0, 350.0), 20.0); // across north
        assert_eq!(turn(350.0, 10.0), -20.0);
        assert_eq!(turn(90.0, 90.0), 0.0);
        assert_eq!(turn(270.0, 90.0), 180.0); // straight behind
        assert_eq!(turn(0.0, 180.0), 180.0);
        let a = aim(R, (4.744758, 23.822693), 304.0, (4.7945, 23.9225));
        assert!(a.dist > 1_000.0 && a.dist < 20_000.0);
        assert!((-180.0..=180.0).contains(&a.turn));
        assert!(near(wrap180(a.bearing - 304.0), a.turn, 1e-9));
    }

    #[test]
    fn positions_people_type() {
        let ok = |t: &str, la: f64, lo: f64| {
            let p = parse_position(t).unwrap_or_else(|| panic!("not read: {t}"));
            assert!(near(p.0, la, 1e-9) && near(p.1, lo, 1e-9), "{t} -> {p:?}");
        };
        ok("4,744758; 23,822693", 4.744758, 23.822693);
        ok("4.744758, 23.822693", 4.744758, 23.822693);
        ok("4.744758,23.822693", 4.744758, 23.822693);
        ok("4.74 23.82", 4.74, 23.82);
        ok("-12.5 33.1", -12.5, 33.1);
        ok("  -12,5   -33,1 ", -12.5, -33.1);
        ok("4.74 S 23.82 E", -4.74, 23.82);
        ok("4.74\u{b0} S, 23.82\u{b0} W", -4.74, -23.82);
        ok("12.5 N, 33.1 W", 12.5, -33.1);
        ok("N 4.74 E 23.82", 4.74, 23.82);
        ok("S4.74 W23.82", -4.74, -23.82);
        ok("23.82 E 4.74 N", 4.74, 23.82); // (the other way round: the letters say which is which)
        ok("\u{2212}12.5 33.1", -12.5, 33.1); // (a real minus sign)
        ok("90 180", 90.0, 180.0);
        ok("-90, -180", -90.0, -180.0);
        ok("0 0", 0.0, 0.0);
    }

    #[test]
    fn text_that_is_not_one_position_is_refused() {
        for bad in ["", "  ", "hello", "4.744758", "4,744758", "1 2 3", "1 2 3 4", "91 0", "0 181", "-91 5", "5 -181", "4 N 5 N", "4 E 5 W", "nan nan", "1e5 2",
                    "4.7.4 23.8", "N", "4.74 23.82 extra 5"] {
            assert_eq!(parse_position(bad), None, "{bad:?} must not be read");
        }
        assert_eq!(parse_position(&"1 ".repeat(200)), None);
    }

    #[test]
    fn numbers_need_one_decimal_mark() {
        assert_eq!(num("4,5"), Some(4.5));
        assert_eq!(num(" -4.25 "), Some(-4.25));
        assert_eq!(num("4.5.6"), None);
        assert_eq!(num("4,5,6"), None);
        assert_eq!(num(""), None);
        assert_eq!(num("abc"), None);
        assert_eq!(num("inf"), None);
    }
}
