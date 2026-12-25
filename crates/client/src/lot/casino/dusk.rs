//! The light on the front of the casino. The sun goes down behind the house, so its front is in the shade, and everything
//! there is painted as its own lamps show it, with the same three tones as the room: see `Surface::Lamplit` and `light`.

use sim::casino::CANOPY;

use super::*;
use crate::art::linear;

/// Lights in the ground that shine up a wall: where, and how high that goes.
pub const UP: [(f32, f32); 16] = [
    (-56.2, 6.4), (-45.8, 6.4), (-35.6, 6.4), (-25.3, 6.4), (25.3, 6.4), (35.6, 6.4), (45.8, 6.4), (56.2, 6.4),
    (-22.0, 8.6), (-13.7, 7.0), (-9.0, 7.0), (9.0, 7.0), (13.7, 7.0), (22.0, 8.6), (-19.6, 8.0), (19.6, 8.0),
];
/// How far in front of the wall they are.
pub const OFF: f32 = 0.45;
/// Bulbs under the folded roof: from the middle to the side, and one row behind the other.
pub const BULBS: ([f32; 7], [f32; 3]) = ([-12.86, -8.57, -4.29, 0.0, 4.29, 8.57, 12.86], [116.0, 120.0, 124.0]);
/// The giant tee on the roof of the left wing.
pub const TEE: Vec3 = Vec3::new(-35.6, LOW + 0.4, -FRONT - 4.0);

/// How much light gets to `p`, on something that faces `way`, and what the tubes add to its color.
fn lit(p: Vec3, way: Vec3) -> (f32, Vec3) {
    let mut much: f32 = 0.20;
    let mut glow = Vec3::ZERO;
    let mut tube = |color: Rgb, far: f32, reach: f32, strong: f32| {
        let [r, g, b, _] = linear(color, 0.0);
        glow += v(r, g, b) * strong * (1.0 - far / reach).max(0.0).powi(2);
    };
    if p.y < super::TOP + 0.5 && p.z < -FRONT + 1.6 {
        for (x, high) in UP {
            let up = p.y.max(0.0);
            let across = (p.x - x) / (0.75 + up * 0.26);
            much += 1.15 * (1.0 - across * across).max(0.0) * (1.0 - up / high).max(0.0).powf(0.7);
        }
        // The bills have a light of their own, so that one can read them.
        if (p.y - 2.9).abs() < 2.4 && [10.2, 17.2].iter().any(|x| (p.x.abs() - x).abs() < 1.8) && p.z > -FRONT + 0.2 {
            much += 0.42;
        }
        // The line of light along the edge of the roof.
        let (edge, color) = if p.x.abs() > ROOM { (LOW, AQUA) } else { (super::TOP, ROSE_TUBE) };
        tube(color, (edge - p.y).abs(), 2.6, 1.6);
        // The doors are open, and it is bright in there.
        let door = v((p.x.abs() - DOOR).max(0.0), (p.y - DOOR_HIGH).max(0.0) * 0.8, 0.0).length();
        much += 0.65 * (1.0 - door / 3.2).max(0.0);
    }
    let (wide, from, to, high) = CANOPY;
    if p.x.abs() < wide + 1.0 && (-to - 1.0..=-from + 1.0).contains(&p.z) && p.y < high + 1.7 {
        let near = BULBS.1.iter().flat_map(|z| BULBS.0.iter().map(move |x| v(*x, high + 0.3, *z))).map(|b| b.distance(p)).fold(f32::MAX, f32::min);
        // Less on what looks away from them.
        much += (1.0 - near / 4.6).max(0.0) * if way.y < -0.2 { 0.82 } else { 0.62 };
        tube(GOLD, (p.y - high).abs() + (p.z + from - 0.6).abs() * 0.5, 1.6, 0.9);
    }
    let from_tee = p - TEE;
    if v(from_tee.x, 0.0, from_tee.z).length() < 4.0 && from_tee.y > 0.0 {
        let neck = NECK_TEE - from_tee.y;
        much += (1.0 - (neck.abs() / 4.6)).max(0.0) * 0.9 + 0.35 * (1.0 - from_tee.y / 4.0).max(0.0);
        // The ball is only lit from below.
        much += if neck < -1.0 { -way.y * 0.42 } else { 0.0 };
        tube(ROSE_TUBE, neck.abs(), 2.6, 0.8);
    }
    (much, glow)
}

/// The tubes along the high roof.
pub const ROSE_TUBE: Rgb = 0xFF5A6E;
/// How far up the tee its lights are.
pub const NECK_TEE: f32 = 8.4;

/// Everything as those lamps show it. What glows stays, and so does what looks at the sky.
pub fn painted(m: &mut Shape) -> Shape {
    let rest = m.take(|f| f.colors[0][3] != 1.0 || f.way().y > 0.7);
    let mut out = Shape::new();
    rest.iter().for_each(|f| out.put(f));
    for mut face in m.refined(1.5).faces() {
        let way = face.way();
        for (color, p) in face.colors.iter_mut().zip(face.at) {
            let (much, glow) = lit(p, way);
            for i in 0..3 {
                color[i] = (color[i] * (1.0 + glow[i]) + glow[i] * 0.10).min(1.0);
            }
            color[3] = Surface::Lamplit.number() + (much + glow.max_element() * 0.12).clamp(0.0, 0.95);
        }
        out.put(&face);
    }
    out
}

/// Bulbs that light up one after the other, in three turns.
pub const TURNS: usize = 3;

/// Along the folded edge of the roof one drives under, and down the arrow at the highway.
fn bulbs(mut each: impl FnMut(usize, Vec3, f32)) {
    let (half, from, _, y) = CANOPY;
    let folds = 14;
    for i in 0..folds * 3 {
        let along = i as f32 / 3.0;
        let (n, t) = (along as i32, along.fract());
        let h = |n: i32| if n % 2 == 1 { 1.25 } else { 0.0 };
        // From both sides to the middle, as everything here points at the doors.
        let k = if i < folds * 3 / 2 { i } else { folds * 3 - i };
        each(k as usize, v(-half + along * half * 2.0 / folds as f32, y + mix(h(n), h(n + 1), t) + 0.17, -from + 0.66), 1.0);
    }
    let it = casino::PYLON;
    for (k, (x, up)) in ARROW.into_iter().enumerate() {
        for way in [-1.0f32, 1.0] {
            each(k, v(it.x + x, up, -it.s + way * 0.60), way);
        }
    }
}

/// Where the arrow on the big sign goes, seen from the highway: over the top and down to the way in.
pub const ARROW: [(f32, f32); 15] = [
    (4.35, 11.4), (4.55, 10.7), (4.6, 10.0), (4.5, 9.3), (4.25, 8.6), (3.85, 7.9), (3.3, 7.25), (2.6, 6.7), (1.8, 6.3), (1.0, 6.05), (0.2, 5.9), (-0.6, 5.8), (-1.4, 5.75), (-2.2, 5.7), (-3.0, 5.7),
];

/// All of them, a little dark, or those whose turn it is.
pub fn marquee_lamps(turn: Option<usize>) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let (size, color) = if turn.is_some() { (0.15, 0xFFFDF0) } else { (0.105, 0xE89A3C) };
    bulbs(|k, at, way| {
        if turn.is_none_or(|t| k % TURNS == t) {
            let p = |i: i32| {
                let a = i as f32 / 6.0 * TAU;
                at + v(a.cos() * size * way, a.sin() * size, 0.0)
            };
            for i in 0..6 {
                m.tri(p(i), p(i + 1), at + Vec3::Z * size * way, color);
            }
        }
    });
    m
}
