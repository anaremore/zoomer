//! The Mulligan: long, low and in no hurry. It carries a whole golf bag, and forgives a lot.

use super::*;

const FRONT: (f32, f32) = (-0.95, 0.33);
const REAR: (f32, f32) = (0.80, 0.32);
const HEAD: (Vec3, f32) = (Vec3::new(0.0, 0.33, -0.95), 0.52);
const GRIP: Vec3 = Vec3::new(0.36, 1.13, -0.17);
const DIAL: (Vec3, f32) = (Vec3::new(0.0, 0.993, -0.492), 0.90);
const MIRROR: Vec3 = Vec3::new(0.36, 1.25, -0.36);
const PLATE: Vec3 = Vec3::new(0.0, 0.50, 1.275);

pub fn make() -> Make {
    Make {
        paint: 0x23707A,
        fit: Fit {
            front: (0.0, FRONT.0, FRONT.1),
            exhaust: v(0.20, 0.34, 1.26),
            camera: (1.95, 4.4),
            eye: v(0.0, 1.36, 0.22),
            hood: v(0.0, 1.20, -0.66),
        },
        rear: (REAR.0, REAR.1, 0.20),
        slim: 0.13,
        wheel: |radius, width| wheel(radius, width, [CHROME, PAINT, PAINT]),
        head: HEAD,
        grip: GRIP,
        dial: DIAL,
        nose: false,
        seat: v(0.0, 0.635, 0.33),
        peg: v(0.235, 0.30 + ANKLE * 0.88, -0.17),
        pillion: v(0.0, 0.735, 0.80),
        // Feet first and arms wide, whatever the wind says.
        leans: 0.0,
        tucks: 0.12,
        scale: 0.88,
        rests: [(0.43, 1.13), (0.30, 0.42)],
        drags: Some((0.237, 1.282)),
        bench: Bench {
            engine: v(0.16, 0.52, -0.13),
            chain: v(0.20, 0.37, 0.30),
            side: v(0.16, 0.76, -0.12),
            nose: v(0.0, 0.67, -1.08),
            tail: v(0.0, 0.60, 1.18),
            ahead: -1.32,
        },
        plate: PLATE,
        mirror: MIRROR,
        body,
        bars,
        legs,
        arm,
        hinge: (0.33, 0.30),
    }
}

const TANK: Tube = Tube {
    wide: &[(-0.56, 0.03), (-0.48, 0.115), (-0.30, 0.165), (-0.08, 0.125), (0.10, 0.045), (0.14, 0.015)],
    low: &[(-0.56, 0.80), (-0.45, 0.725), (-0.20, 0.70), (0.14, 0.655)],
    high: &[(-0.56, 0.85), (-0.45, 0.93), (-0.28, 0.945), (-0.05, 0.86), (0.14, 0.69)],
};
const TAILS: Tube = Tube {
    wide: &[(0.30, 0.02), (0.38, 0.115), (0.80, 0.14), (1.12, 0.125), (1.24, 0.03)],
    low: &[(0.30, 0.50), (0.50, 0.48), (0.80, 0.52), (1.10, 0.44), (1.24, 0.36)],
    high: &[(0.30, 0.56), (0.45, 0.635), (0.80, 0.725), (1.08, 0.64), (1.24, 0.43)],
};
const FENDER: Tube = Tube {
    wide: &[(-1.29, 0.015), (-1.20, 0.08), (-0.95, 0.10), (-0.72, 0.09), (-0.63, 0.02)],
    low: &[(-1.29, 0.42), (-1.15, 0.50), (-0.95, 0.535), (-0.75, 0.50), (-0.63, 0.40)],
    high: &[(-1.29, 0.46), (-1.15, 0.64), (-0.95, 0.705), (-0.75, 0.64), (-0.63, 0.45)],
};

/// One of the two cylinders, from the crank up to its lid, with fins all along.
fn cylinder(m: &mut Shape, tilt: f32) {
    let mut it = Shape::new();
    let mut profile = vec![(0.060, 0.08)];
    for i in 0..6 {
        let y = 0.10 + i as f32 * 0.030;
        profile.extend([(0.062, y), (0.090, y + 0.004), (0.090, y + 0.015), (0.062, y + 0.019)]);
    }
    it.lathe(Vec3::ZERO, &profile, 14, |i| if i % 4 == 0 { SEAL } else { 0xA79DB0 });
    it.lathe(Vec3::Y * 0.27, &[(0.062, 0.0), (0.084, 0.008), (0.080, 0.050), (0.045, 0.068), (0.0, 0.072)], 14, |_| CHROME);
    m.add(&it, Transform::from_xyz(0.0, 0.36, -0.13).with_rotation(Quat::from_rotation_x(tilt)));
}

fn body(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    TANK.skin(&mut m, |at, up| Some(if (0.38..0.66).contains(&up) && at.z < -0.10 { PAINT } else { paint }));
    TAILS.skin(&mut m, |_, up| Some(if up > 0.90 { PAINT } else { paint }));
    TAILS.close(&mut m, paint);
    m.mirrored();
    m.surface(Surface::Lit);
    // The frame, seen only where nothing else is in the way.
    let mut half = Shape::new();
    pipe(&mut half, &[v(0.030, 0.82, -0.60), v(0.095, 0.30, -0.42), v(0.105, 0.225, -0.30), v(0.105, 0.225, 0.36), v(0.10, 0.52, 0.50)], 0.021, DARK);
    // The upper end of its spring.
    half.bar(v(0.150, 0.438, 0.72), v(0.150, 0.60, 0.62), 0.016, 8, CHROME);
    // Boards for the feet, far ahead.
    half.block_at(0.235, (0.262, 0.290), (0.060, -0.34, -0.03), (0.066, -0.35, -0.02), DARK);
    half.bar(v(0.10, 0.262, -0.19), v(0.20, 0.262, -0.19), 0.014, 6, CHROME);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m.bar(v(0.0, 0.84, -0.60), v(0.0, 0.62, 0.42), 0.030, 8, DARK);
    let along = Quat::from_rotation_x(HEAD.1) * Vec3::Y;
    let tube = |y: f32| HEAD.0 + along * ((y - HEAD.0.y) / along.y);
    m.bar(tube(0.76), tube(0.925), 0.046, 12, DARK);
    // Two big cylinders and all the noise they make.
    m.bar(v(-0.115, 0.36, -0.13), v(0.115, 0.36, -0.13), 0.125, 20, 0x8E879C);
    m.bar(v(0.110, 0.36, -0.13), v(0.135, 0.36, -0.13), 0.095, 18, CHROME);
    m.bar(v(-0.135, 0.36, -0.13), v(-0.110, 0.36, -0.13), 0.095, 18, CHROME);
    m.bar(v(-0.10, 0.35, 0.16), v(0.10, 0.35, 0.16), 0.105, 18, 0x8E879C);
    cylinder(&mut m, -0.40);
    cylinder(&mut m, 0.40);
    // What it breathes through.
    m.bar(v(0.085, 0.565, -0.13), v(0.150, 0.565, -0.13), 0.066, 18, CHROME);
    m.bar(v(0.148, 0.565, -0.13), v(0.156, 0.565, -0.13), 0.040, 14, ACCENT);
    pipe(&mut m, &[v(0.08, 0.55, -0.31), v(0.165, 0.47, -0.33), v(0.185, 0.32, -0.22), v(0.190, 0.265, -0.05), v(0.190, 0.262, 0.40)], 0.026, CHROME);
    pipe(&mut m, &[v(0.08, 0.55, 0.05), v(0.175, 0.50, 0.08), v(0.195, 0.395, 0.18), v(0.198, 0.372, 0.40)], 0.026, CHROME);
    for (y, end) in [(0.262, 1.20), (0.372, 1.10)] {
        let (from, to) = (v(0.192, y, 0.38), v(0.205, y + 0.02, end));
        m.bar(from, to, 0.043, 12, CHROME);
        m.bar(to - Vec3::Z * 0.004, to + v(0.0, 0.004, 0.075), 0.052, 12, CHROME);
        m.bar(to + v(0.0, 0.004, 0.068), to + v(0.0, 0.005, 0.082), 0.040, 12, DARK);
    }
    // An armchair, and a stool for a friend.
    soft(&mut m, v(0.0, 0.625, 0.33), v(0.175, 0.055, 0.20), 0.13, TAN);
    soft(&mut m, v(0.0, 0.705, 0.54), v(0.150, 0.060, 0.055), 0.05, TAN);
    soft(&mut m, v(0.0, 0.718, 0.80), v(0.125, 0.040, 0.17), 0.09, TAN);
    // A bag for sandwiches on the right.
    soft(&mut m, v(0.235, 0.565, 0.84), v(0.066, 0.115, 0.19), 0.06, TAN);
    soft(&mut m, v(0.238, 0.655, 0.84), v(0.074, 0.040, 0.20), 0.07, 0x9A5F38);
    for z in [0.75, 0.93] {
        m.cube(v(0.3075, 0.610, z), v(0.012, 0.13, 0.024), DARK);
        m.cube(v(0.3140, 0.585, z), v(0.012, 0.030, 0.036), CHROME);
    }
    // And one for clubs on the left, for the next try.
    let (low, high) = (v(-0.245, 0.395, 0.42), v(-0.245, 0.640, 1.06));
    let along = (high - low).normalize();
    m.bar(low, high, 0.082, 14, PAINT);
    m.bar(low - along * 0.012, low + along * 0.07, 0.089, 14, 0x9A5F38);
    m.bar(low - along * 0.016, low - along * 0.011, 0.089, 14, 0x9A5F38);
    m.bar(high - along * 0.07, high + along * 0.012, 0.091, 14, 0x9A5F38);
    m.bar(high + along * 0.010, high + along * 0.016, 0.076, 14, DARK);
    for (x, y, long, color) in [(-0.035, 0.030, 0.20, CHROME), (0.030, 0.034, 0.25, CHROME), (0.0, -0.030, 0.17, 0xC6533B)] {
        let from = high + v(x, y * along.z, -y * along.y);
        let to = from + along * long;
        m.rod(from, to, 0.008, 6, CHROME);
        m.sphere(to, v(0.020, 0.040, 0.030), (6, 8), |_, _| color);
    }
    m.cube(v(-0.150, 0.52, 0.74), v(0.05, 0.035, 0.10), DARK);
    lamp(&mut m, v(0.0, 0.605, 1.155), 0.052, false, TAIL);
    m.surface(Surface::Lit);
    crate::plate::holder(&mut m, v(0.0, 0.555, 1.13), PLATE, 0.52);
    m
}

/// Long forks, thicker at the bottom.
fn legs() -> Shape {
    let mut m = Shape::new();
    let (along, foot) = (Quat::from_rotation_x(HEAD.1) * Vec3::Y, v(0.112, FRONT.1, FRONT.0));
    m.bar(foot, foot + along * 0.36, 0.034, 10, 0x8E879C);
    m.sphere(foot, v(0.038, 0.044, 0.044), (6, 10), |_, _| CHROME);
    m.mirrored();
    m
}

/// It holds the back wheel.
fn arm() -> Shape {
    let mut m = Shape::new();
    m.bar(v(0.125, 0.32, 0.82), v(0.125, 0.33, 0.30), 0.026, 8, DARK);
    m.sphere(v(0.140, 0.32, 0.80), v(0.030, 0.042, 0.042), (6, 10), |_, _| CHROME);
    m.bar(v(0.150, 0.34, 0.78), v(0.150, 0.535, 0.66), 0.024, 8, CHROME);
    m.mirrored();
    m
}

fn bars(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    FENDER.skin(&mut m, |_, up| Some(if up > 0.90 { PAINT } else { paint }));
    FENDER.close(&mut m, paint);
    m.mirrored();
    m.surface(Surface::Lit);
    let mut half = Shape::new();
    // What the lower half of the fork slides on.
    let along = Quat::from_rotation_x(HEAD.1) * Vec3::Y;
    let foot = v(0.112, FRONT.1, FRONT.0);
    half.bar(foot + along * 0.28, foot + along * 0.74, 0.024, 10, CHROME);
    // Handlebars that come all the way back to an armchair.
    let inward = super::along(CarKind::Cruiser, 1.0);
    let ahead = v(-inward.z, 0.0, inward.x);
    let at = |along: f32, before: f32, up: f32| GRIP + inward * along + ahead * before + Vec3::Y * up;
    pipe(&mut half, &[v(0.050, 0.955, -0.575), v(0.075, 1.09, -0.545), v(0.225, 1.165, -0.48), v(0.262, 1.152, -0.36), at(0.10, 0.0, 0.004), at(0.02, 0.0, 0.0), at(-0.05, 0.0, 0.0)], 0.016, CHROME);
    half.bar(at(0.060, 0.0, 0.0), at(-0.065, 0.0, 0.0), 0.024, 10, SEAL);
    half.bar(at(-0.062, 0.0, 0.0), at(-0.082, 0.0, 0.0), 0.027, 10, CHROME);
    pipe(&mut half, &[at(0.120, 0.004, -0.004), at(0.128, 0.034, -0.014), at(0.010, 0.060, -0.022)], 0.008, CHROME);
    mirrors::mirror(&mut half, CarKind::Cruiser, v(0.300, 1.158, -0.36), MIRROR, [CHROME; 3]);
    // A small lamp on each side of the big one.
    half.rod(v(0.07, 0.80, -0.70), v(0.185, 0.80, -0.72), 0.011, 6, CHROME);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    for side in [-1.0, 1.0] {
        lamp(&mut m, v(side * 0.20, 0.80, -0.735), 0.042, true, ACCENT);
        m.surface(Surface::Lit);
    }
    for y in [0.745, 0.945] {
        let z = HEAD.0.z + (y - HEAD.0.y) * HEAD.1.tan();
        m.cube(v(0.0, y, z), v(0.275, 0.034, 0.085), CHROME);
    }
    m.blob(v(0.0, 0.865, -0.755), v(0.112, 0.108, 0.115), 0.0, 1, CHROME);
    lamp(&mut m, v(0.0, 0.862, -0.862), 0.088, true, LAMP);
    m.surface(Surface::Lit);
    // The dial sits right behind the handlebars and above the tank, and turns without touching it.
    m.bar(v(0.0, 0.955, -0.56), DIAL.0 - v(0.0, 0.035, 0.02), 0.012, 6, CHROME);
    super::dial(&mut m, DIAL, 0.066);
    m
}
