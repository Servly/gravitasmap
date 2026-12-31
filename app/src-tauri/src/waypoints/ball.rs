//! WAYPOINTS: rings and lines on a ball (feedback row 10, Dec 2026). Vectors instead of angles, so the poles and the 180 degree line are places like any
//! other, and a ring keeps its radius ON THE GROUND at every zoom, latitude and body size. Own code, f64 all through, nothing here knows the game.
//! A point of the ball is a vector of length 1. The flat picture round a point (`Frame::flat`) is the one the Waypoint Map has always had: distance and
//! bearing from the middle are exactly geo.rs's numbers (the compass says the same), checked by a test.
use super::geo::FALLBACK_RADIUS;
use std::f64::consts::{PI, TAU};

pub type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: V3) -> f64 { dot(a, a).sqrt() }
/// A body's radius that can be used (else the same stand-in geo.rs has).
pub fn sane(radius: f64) -> f64 { if radius.is_finite() && radius > 0.0 { radius } else { FALLBACK_RADIUS } }

/// Latitude and longitude (degrees) as a point of the ball.
pub fn unit(lat: f64, lon: f64) -> V3 {
    let ((sp, cp), (sl, cl)) = (lat.to_radians().sin_cos(), lon.to_radians().sin_cos());
    [cp * cl, cp * sl, sp]
}
/// ... and back.
pub fn latlon(v: V3) -> (f64, f64) { (v[2].atan2(v[0].hypot(v[1])).to_degrees(), v[1].atan2(v[0]).to_degrees()) }

/// The angle between two points of the ball, 0 to PI (exact for close points too, unlike an arc cosine).
pub fn angle(a: V3, b: V3) -> f64 { norm(cross(a, b)).atan2(dot(a, b)) }

/// The axes of a place: up, east and north.
#[derive(Clone, Copy, Debug)]
pub struct Frame { pub u: V3, pub e: V3, pub n: V3 }

impl Frame {
    pub fn at(lat: f64, lon: f64) -> Frame {
        let ((sp, cp), (sl, cl)) = (lat.to_radians().sin_cos(), lon.to_radians().sin_cos());
        Frame { u: [cp * cl, cp * sl, sp], e: [-sl, cl, 0.0], n: [-sp * cl, -sp * sl, cp] }
    }
    /// The axes of a point given as a vector (at a pole: any two, they only have to stand square on each other).
    pub fn of(v: V3) -> Frame { let (la, lo) = latlon(v); Frame::at(la, lo) }
    /// The point `along` radians away in the direction `brg` (radians, north = 0, east = PI / 2).
    pub fn out(&self, along: f64, brg: f64) -> V3 {
        let ((sa, ca), (sb, cb)) = (along.sin_cos(), brg.sin_cos());
        let mut p = [0.0; 3];
        for i in 0..3 { p[i] = self.u[i] * ca + (self.e[i] * sb + self.n[i] * cb) * sa; }
        p
    }
    /// The direction (radians, north = 0, east = PI / 2) in which a point lies.
    pub fn towards(&self, v: V3) -> f64 { let (x, y) = (dot(v, self.e), dot(v, self.n)); if x == 0.0 && y == 0.0 { 0.0 } else { x.atan2(y) } }
    /// Where a point stands on the flat map round this place, metres east and north: its distance and its bearing from here are true.
    pub fn flat(&self, radius: f64, v: V3) -> (f64, f64) {
        let (x, y, z) = (dot(v, self.e), dot(v, self.n), dot(v, self.u));
        let s = x.hypot(y);
        if s < 1e-15 { return if z >= 0.0 { (0.0, 0.0) } else { (PI * radius, 0.0) }; }
        let k = radius * s.atan2(z) / s;
        (x * k, y * k)
    }
    /// The same on a map that keeps AREAS (Lambert): what an area is worked out on. Only for points less than a quarter turn away.
    pub fn equal_area(&self, radius: f64, v: V3) -> (f64, f64) {
        let k = radius * (2.0 / (1.0 + dot(v, self.u)).max(1e-9)).sqrt();
        (dot(v, self.e) * k, dot(v, self.n) * k)
    }
}

/// The point `dist` metres from a place in the direction `brg` (degrees), along the ground.
pub fn dest(radius: f64, lat: f64, lon: f64, brg: f64, dist: f64) -> (f64, f64) { latlon(Frame::at(lat, lon).out(dist / sane(radius), brg.to_radians())) }

/// How much of a ring a round view shows. `d` = from the view's middle to the ring's own middle, `r` = the ring's radius, `reach` = how far the view
/// reaches, all metres along the ground. None: no part of it is in view. Some(half): the part within `half` radians of the direction towards the view's
/// middle, seen from the ring's middle (PI: all of it). Written with half-angle sines (haversines): a 5 km ring on a big planet keeps its millimetres.
pub fn ring_in_view(radius: f64, d: f64, r: f64, reach: f64) -> Option<f64> {
    let big = sane(radius);
    let (d, r, p) = (d / big, r / big, (reach / big).min(PI));
    if !(r > 0.0 && r < PI && d.is_finite() && p > 0.0) || (d - r).abs() > p { return None; }
    let q = d.sin() * r.sin();
    if q <= 1e-300 { return Some(PI); } // (the view's middle is the ring's middle: all of it is equally far)
    let h = ((p / 2.0).sin().powi(2) - ((d - r) / 2.0).sin().powi(2)) / q;
    Some(if h >= 1.0 { PI } else { 2.0 * h.max(0.0).sqrt().asin() })
}

/// The points of a ring (or of the part of it that is in view, see `ring_in_view`): `off` metres is how far the straight pieces between them may be from the
/// true ring. The whole ring is closed (its last point is not the first again). At most `RING_MAX` points.
pub const RING_MAX: usize = 180;
pub fn ring_points(radius: f64, at: (f64, f64), r: f64, towards: V3, half: f64, off: f64) -> Vec<V3> {
    let big = sane(radius);
    let f = Frame::at(at.0, at.1);
    let whole = half >= PI;
    let brg = f.towards(towards);
    // (a piece of angle a leaves a circle of radius r by r x a x a / 8)
    let step = (8.0 * off.max(1e-6) / r.max(1e-6)).sqrt().min(PI / 6.0);
    let n = ((2.0 * half / step).ceil() as usize).clamp(if whole { 12 } else { 2 }, RING_MAX);
    let count = if whole { n } else { n + 1 };
    (0..count).map(|i| f.out(r / big, if whole { i as f64 * TAU / n as f64 } else { brg - half + 2.0 * half * i as f64 / n as f64 })).collect()
}

#[cfg(test)]
mod tests {
    use super::super::geo;
    use super::*;

    /// The places a ring has to be right at: the equator, a middle latitude, close to both poles, on a pole, across the 180 degree line.
    const SPOTS: [(f64, f64); 9] = [(0.0, 0.0), (4.744758, 23.822693), (-40.691704, 82.196411), (89.99, 10.0), (-89.999, -170.0), (90.0, 0.0), (-90.0, 45.0), (12.0, 179.9999), (-12.0, -180.0)];
    /// Radii of bodies: a tiny moon, small moons, a planet, a giant rock.
    const BODIES: [f64; 5] = [120_000.0, 300_000.0, 1_036_862.4375, 6_371_000.0, 20_000_000.0];

    #[test]
    fn a_vector_and_a_latitude_are_the_same_place() {
        for (la, lo) in SPOTS {
            let (a, o) = latlon(unit(la, lo));
            assert!((a - la).abs() < 1e-9, "{la} {lo}: {a}");
            if la.abs() < 90.0 { assert!(geo::wrap180(o - lo).abs() < 1e-7, "{la} {lo}: {o}"); }
        }
    }

    #[test]
    fn every_point_of_a_ring_is_its_radius_away_on_the_ground_by_the_other_formula() {
        // (geo::distance is the haversine the compass uses: another way to the same number)
        for big in BODIES {
            for at in SPOTS {
                for r in [10.0, 1_000.0, 5_000.0, 10_000.0, 100_000.0, 300_000.0] {
                    if r >= big * PI * 0.99 { continue; }
                    let pts = ring_points(big, at, r, [1.0, 0.0, 0.0], PI, r / 1000.0);
                    assert!(pts.len() >= 12);
                    for p in &pts {
                        let (la, lo) = latlon(*p);
                        let d = geo::distance(big, at.0, at.1, la, lo);
                        assert!((d - r).abs() < 0.001 + r * 1e-9, "body {big} at {at:?} ring {r}: {d}");
                    }
                    // the bearings go once round (a pole has no north: any start will do)
                    if at.0.abs() < 89.9 {
                        let (la, lo) = latlon(pts[0]);
                        assert!(geo::turn(geo::bearing(at.0, at.1, la, lo), 0.0).abs() < 0.01, "{at:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn dest_agrees_with_distance_and_bearing() {
        for big in BODIES {
            for at in SPOTS {
                for brg in [0.0, 37.0, 90.0, 200.0, 359.0] {
                    for d in [3.0, 5_000.0, 250_000.0] {
                        if d >= big * PI { continue; }
                        let p = dest(big, at.0, at.1, brg, d);
                        assert!((geo::distance(big, at.0, at.1, p.0, p.1) - d).abs() < 0.01, "{big} {at:?} {brg} {d}");
                        if at.0.abs() < 89.0 && d > 100.0 { assert!(geo::wrap180(geo::bearing(at.0, at.1, p.0, p.1) - brg).abs() < 1e-4, "{big} {at:?} {brg} {d}"); }
                    }
                }
            }
        }
    }

    #[test]
    fn the_flat_map_has_the_compass_s_own_distance_and_bearing() {
        let mut n = 0;
        for big in BODIES {
            for at in [(4.7, 23.8), (-60.0, 179.95), (88.0, -3.0)] {
                let f = Frame::at(at.0, at.1);
                for (dla, dlo) in [(0.001, 0.002), (-0.3, 0.1), (1.5, -4.0), (0.0, 30.0), (-100.0, 90.0)] {
                    let (la, lo) = (f64::clamp(at.0 + dla, -90.0, 90.0), geo::wrap180(at.1 + dlo));
                    let (x, y) = f.flat(big, unit(la, lo));
                    let a = geo::aim(big, at, 0.0, (la, lo));
                    assert!((x.hypot(y) - a.dist).abs() < 0.001 + a.dist * 1e-9, "{big} {at:?} {dla} {dlo}: {} {}", x.hypot(y), a.dist);
                    assert!(geo::wrap180(x.atan2(y).to_degrees() - a.bearing).abs() < 1e-5, "{at:?} {dla} {dlo}");
                    n += 1;
                }
            }
        }
        assert_eq!(n, 75);
        let f = Frame::at(10.0, 20.0);
        assert_eq!(f.flat(1e6, f.u), (0.0, 0.0));
        let far = f.flat(1e6, [-f.u[0], -f.u[1], -f.u[2]]);
        assert!((far.0.hypot(far.1) - PI * 1e6).abs() < 1.0, "the other side of the ball is half a turn away: {far:?}");
    }

    #[test]
    fn the_part_of_a_ring_in_view_is_the_part_that_is_near_enough() {
        // counted point by point with the other formula: exactly the points within `reach` are inside the angle
        for big in [300_000.0, 1_036_862.4375, 20_000_000.0] {
            for at in [(4.7, 23.8), (89.95, 12.0), (-30.0, 179.98)] {
                for (d, r, reach) in [(0.0, 5_000.0, 10_000.0), (0.0, 5_000.0, 100.0), (4_990.0, 5_000.0, 50.0), (5_020.0, 5_000.0, 50.0), (3_000.0, 5_000.0, 2_500.0), (12_000.0, 5_000.0, 20_000.0), (12_000.0, 5_000.0, 5_000.0), (900.0, 1_000.0, 200.0), (100_000.0, 100_000.0, 40.0)] {
                    let me = dest(big, at.0, at.1, 63.0, d);
                    let v = unit(me.0, me.1);
                    let f = Frame::at(at.0, at.1);
                    let got = ring_in_view(big, d, r, reach);
                    let brg = f.towards(v);
                    let (mut seen, mut wrong) = (0, 0);
                    for i in 0..20_000 {
                        let a = i as f64 * TAU / 20_000.0;
                        let near = angle(f.out(r / big, a), v) * big <= reach;
                        let off = (a - brg + PI).rem_euclid(TAU) - PI;
                        if near { seen += 1; }
                        if near != got.is_some_and(|h| d == 0.0 || off.abs() <= h) { wrong += 1; }
                    }
                    assert!(wrong <= 2, "body {big} at {at:?} d {d} r {r} reach {reach}: {wrong} of 20000 wrong, {seen} seen, {got:?}");
                    if seen == 0 && got.is_some() { assert!(got.unwrap() < 0.001 * reach / r.min(reach), "{got:?}"); }
                }
            }
        }
        assert!(ring_in_view(100_000.0, 0.0, 400_000.0, 1e9).is_none(), "a ring longer than half way round the ball is no ring");
        assert!(ring_in_view(f64::NAN, f64::NAN, 5.0, 5.0).is_none());
    }

    #[test]
    fn the_straight_pieces_of_a_ring_stay_as_close_as_asked_and_few() {
        let big = 1_036_862.0;
        let at = (4.7, 23.8);
        for (d, r, reach) in [(0.0, 5_000.0, 10_000.0), (4_990.0, 5_000.0, 50.0), (9_800.0, 10_000.0, 500.0), (0.0, 100.0, 100_000.0), (60_000.0, 50_000.0, 20_000.0)] {
            let me = dest(big, at.0, at.1, 250.0, d);
            let half = ring_in_view(big, d, r, reach).unwrap();
            let pts = ring_points(big, at, r, unit(me.0, me.1), half, reach / 1000.0);
            assert!(pts.len() <= RING_MAX, "{}", pts.len());
            let f = Frame::at(at.0, at.1);
            for w in pts.windows(2) {
                let (a, b) = (f.flat(big, w[0]), f.flat(big, w[1]));
                let mid = ((a.0 + b.0) / 2.0).hypot((a.1 + b.1) / 2.0);
                assert!((mid - r).abs() < reach / 1000.0 * 1.05 + 0.001, "d {d} r {r} reach {reach}: {} m off with {} points", r - mid, pts.len());
            }
        }
    }
}
