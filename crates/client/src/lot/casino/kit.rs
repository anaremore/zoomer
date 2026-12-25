//! What everything in the casino is made of: its colors, and the small things that stand in more than one place.

use super::*;

pub const LEATHER: Rgb = 0xB4563C;
pub const PLASTER: Rgb = 0xF6DDB4;
/// Top Dollah's own: he and his machine are in it, and no other light is.
pub const ROSE: Rgb = 0xFF4F78;
/// Lamps that are to be told from gold ones.
pub const EMBER: Rgb = 0xFF8038;
pub const WOOD: Rgb = 0x7C4530;
pub const WALNUT: Rgb = 0x5F3324;
const LEAF: [Rgb; 3] = [0x4E8A5C, 0x3F7A54, 0x68A070];

/// A floor in pieces small enough for the light to change along it.
pub fn patch(m: &mut Shape, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb) {
    let (a, b) = (((x.1 - x.0) / 1.5).ceil() as i32, ((z.1 - z.0) / 1.5).ceil() as i32);
    for i in 0..a {
        for k in 0..b {
            let at = |i: i32, k: i32| (mix(x.0, x.1, i as f32 / a as f32), mix(z.0, z.1, k as f32 / b as f32));
            let ((x0, z0), (x1, z1)) = (at(i, k), at(i + 1, k + 1));
            m.floor((x0, x1), (z0, z1), y, color);
        }
    }
}

/// A carpet with two borders, half as wide and as long around its middle.
pub fn rug(m: &mut Shape, (x, z): (f32, f32), (w, l): (f32, f32), colors: [Rgb; 3]) {
    for (i, (color, less)) in colors.into_iter().zip([0.0, 0.22, 0.42]).enumerate() {
        patch(m, (x - w + less, x + w - less), (z - l + less, z + l - less), 0.024 + i as f32 * 0.007, color);
    }
}

/// Leaves like swords, on something.
pub fn agave(m: &mut Shape, foot: Vec3, size: f32, seed: i32) {
    for k in 0..9 {
        let a = k as f32 * 2.4 + seed as f32;
        let lean = 0.35 + (k % 3) as f32 * 0.28;
        let tip = foot + v(a.cos() * lean, 1.05 - lean * 0.6, a.sin() * lean) * size;
        let side = v(-a.sin(), 0.0, a.cos()) * 0.09 * size;
        let middle = foot.lerp(tip, 0.45) + Vec3::Y * 0.07 * size;
        let color = LEAF[k % 3];
        m.tri(foot, middle + side, middle - side, color).tri(middle - side, middle + side, tip, color);
        m.tri(foot, middle - side, middle + side, color).tri(middle + side, middle - side, tip, color);
    }
}

pub fn stool(m: &mut Shape, at: Vec3, high: f32) {
    m.lathe(at, &[(0.21, 0.0), (0.2, 0.075), (0.035, 0.10), (0.035, high - 0.1), (0.17, high - 0.08), (0.2, high - 0.05), (0.19, high), (0.0, high + 0.01)], 10, |i| if i < 4 { BRASS } else { LEATHER });
}

pub fn sign(size: (f32, f32), corner: Corner, lines: &[(Face, &str, f32, f32, Rgb)]) -> Shape {
    let mut it = Shape::new();
    signs::board(&mut it, Vec3::ZERO, size, corner, (0.08, 0.05), BRASS, NIGHT);
    for &(face, text, y, high, color) in lines {
        write(&mut it, face, text, v(0.0, y, 0.03), high, size.0 * 0.86, color);
    }
    it
}

/// Bricks one can look through, half of a stand of them, with light in the middle: w wide and h high, from its lower left.
/// Only what one sees is drawn, as there are many of them.
pub fn screen(m: &mut Shape, at: Vec3, (w, h): (f32, f32)) {
    let (across, up) = ((w / 0.46).round() as i32, (h / 0.46).round() as i32);
    let (dx, dy, deep) = (w / across as f32, h / up as f32, 0.13);
    m.glowing().quad(at, at + v(w, 0.0, 0.0), at + v(w, h, 0.0), at + v(0.0, h, 0.0), 0xFFC76A).lit();
    for i in 0..across * up {
        let (a, u) = (i % across, i / across);
        let c = at + v((a as f32 + 0.5) * dx, (u as f32 + 0.5) * dy, 0.0);
        let p = |k: i32, r: f32, z: f32| c + v((k as f32 / 12.0 * TAU).cos() * r, (k as f32 / 12.0 * TAU).sin() * r, z);
        let (r, s) = (dx.min(dy) * 0.32, dx.min(dy) * 0.5);
        let (color, side) = if (a + u) % 2 == 0 { (CLAY, 0x8A4632) } else { (PALM, 0x1F5650) };
        for k in 0..12 {
            m.quad(p(k, r, deep), p(k, s, deep), p(k + 1, s, deep), p(k + 1, r, deep), color);
            m.quad(p(k + 1, r, deep), p(k + 1, r, 0.0), p(k, r, 0.0), p(k, r, deep), side);
            m.quad(p(k, s, deep), p(k, s, 0.0), p(k + 1, s, 0.0), p(k + 1, s, deep), side);
        }
    }
}

/// Fills an outline whose every corner is seen from `at`, for whoever looks along -z at it.
pub fn fan(m: &mut Shape, at: Vec3, dots: &[Vec2], color: Rgb) {
    for (i, a) in dots.iter().enumerate() {
        m.tri(at, at + a.extend(0.0), at + dots[(i + 1) % dots.len()].extend(0.0), color);
    }
}
