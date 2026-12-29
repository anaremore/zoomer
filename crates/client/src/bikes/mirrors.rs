//! What each bike has for looking back: a shape of its own on every one of them.

use super::*;

/// How much of a mirror is glass, the rest is its rim.
const GLASS: f32 = 0.88;

/// A line drawn tightly around circles, against the clock as seen from behind.
fn around(circles: &[(f32, f32, f32)]) -> Vec<Vec2> {
    let ways = (0..40).map(|i| Vec2::from_angle(i as f32 / 40.0 * 2.0 * PI));
    ways.filter_map(|way| {
        let ends = circles.iter().map(|&(x, y, r)| Vec2::new(x, y) + way * r);
        ends.max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)))
    }).collect()
}

/// The outline of the right one, around the point it is fixed at.
fn outline(kind: CarKind) -> Vec<Vec2> {
    match kind {
        // A teardrop.
        CarKind::Cruiser => around(&[(-0.024, -0.002, 0.050), (0.086, 0.012, 0.009)]),
        // A blade, swept up to its tip.
        CarKind::Rocket => around(&[(-0.070, -0.010, 0.010), (0.030, -0.036, 0.012), (0.100, 0.036, 0.007), (-0.045, 0.034, 0.012)]),
        // Six sides that take a fall.
        CarKind::DirtBike => around(&[(-0.066, 0.0, 0.008), (-0.036, -0.044, 0.008), (0.036, -0.044, 0.008), (0.066, 0.0, 0.008), (0.036, 0.044, 0.008), (-0.036, 0.044, 0.008)]),
        _ => around(&[(0.0, 0.0, 0.060)]),
    }
}

/// The glass on one side of it: the middle, and the outline around that.
pub fn glass(kind: CarKind, at: Vec3, side: f32) -> (Vec3, Vec<Vec2>) {
    let mut edge: Vec<Vec2> = outline(kind).into_iter().map(|p| p * GLASS * Vec2::new(side, 1.0)).collect();
    if side < 0.0 {
        edge.reverse();
    }
    (at * v(side, 1.0, 1.0) + Vec3::Z * 0.016, edge)
}

/// The right one: its stalk, a shell that is round in front, a rim, and the glass a little deeper in that. `mirror` puts
/// the picture in front of the glass.
pub fn mirror(m: &mut Shape, kind: CarKind, foot: Vec3, at: Vec3, [stalk, shell, rim]: [Rgb; 3]) {
    m.rod(foot, at + v(-0.020, -0.018, -0.006), 0.008, 6, stalk);
    let edge = outline(kind);
    let ring = |share: f32, z: f32| -> Vec<Vec3> {
        edge.iter().chain(&edge[..1]).map(|p| at + (*p * share).extend(z)).collect()
    };
    m.skin(&[ring(0.02, -0.026), ring(0.55, -0.023), ring(0.86, -0.013), ring(1.0, 0.002), ring(1.0, 0.020)], |_, _| Some(shell));
    m.skin(&[ring(1.0, 0.020), ring(GLASS, 0.020)], |_, _| Some(rim));
    m.skin(&[ring(GLASS, 0.020), ring(GLASS, 0.010)], |_, _| Some(rim));
    m.skin(&[ring(GLASS, 0.010), ring(0.01, 0.010)], |_, _| Some(0x8FA7C4));
}
