//! The Divot: tall, soft, and never clean. It takes a piece of every fairway home.

use super::*;

const FRONT: (f32, f32) = (-0.77, 0.36);
const REAR: (f32, f32) = (0.69, 0.335);
const HEAD: (Vec3, f32) = (Vec3::new(0.0, 0.36, -0.77), 0.46);
const GRIP: Vec3 = Vec3::new(0.335, 1.215, -0.27);
const DIAL: (Vec3, f32) = (Vec3::new(0.0, 1.290, -0.430), 0.85);
const MIRROR: Vec3 = Vec3::new(0.315, 1.385, -0.36);
const PLATE: Vec3 = Vec3::new(0.0, 0.72, 1.035);
const GRASS: Rgb = 0x6FA03C;
const EARTH: Rgb = 0x6B4630;

pub fn make() -> Make {
    Make {
        paint: 0x3E9C5A,
        fit: Fit {
            front: (0.0, FRONT.0, FRONT.1),
            exhaust: v(0.17, 0.83, 0.86),
            camera: (2.10, 4.0),
            eye: v(0.0, 1.56, 0.10),
            hood: v(0.0, 1.33, -0.68),
        },
        rear: (REAR.0, REAR.1, 0.13),
        slim: 0.10,
        wheel: knobbly,
        head: HEAD,
        grip: GRIP,
        dial: DIAL,
        nose: false,
        seat: v(0.0, 0.945, 0.20),
        peg: v(0.175, 0.415 + ANKLE * 0.86, 0.06),
        pillion: v(0.0, 0.965, 0.55),
        leans: 0.12,
        tucks: 0.45,
        scale: 0.86,
        rests: [(0.415, 1.215), (0.215, 0.42)],
        drags: None,
        bench: Bench {
            engine: v(0.12, 0.55, -0.07),
            chain: v(0.13, 0.41, 0.42),
            side: v(0.17, 0.86, -0.24),
            nose: v(0.0, 0.86, -1.12),
            tail: v(0.0, 0.95, 1.00),
            ahead: -1.38,
        },
        plate: PLATE,
        mirror: MIRROR,
        body,
        bars,
        legs,
        arm,
        hinge: (0.455, 0.20),
    }
}

/// A wheel with spokes, and a tire that is all teeth.
fn knobbly(radius: f32, width: f32) -> Shape {
    let (r, w) = (radius - 0.016, width / 2.0);
    let mut it = Shape::new();
    it.lathe(
        Vec3::ZERO,
        &[(r * 0.77, -w * 0.62), (r * 0.86, -w * 0.96), (r * 0.95, -w * 0.84), (r, -w * 0.4), (r, w * 0.4), (r * 0.95, w * 0.84), (r * 0.86, w * 0.96), (r * 0.77, w * 0.62)],
        28,
        |_| RUBBER,
    );
    it.lathe(Vec3::ZERO, &[(r * 0.72, -w * 0.50), (r * 0.79, -w * 0.72), (r * 0.79, w * 0.72), (r * 0.72, w * 0.50), (r * 0.72, -w * 0.50)], 28, |_| ACCENT);
    const TEETH: usize = 20;
    for i in 0..TEETH * 2 {
        // Every other one sits further out, over the shoulder.
        let (a, middle) = (i as f32 / TEETH as f32 * PI, i % 2 == 0);
        let turn = Transform::from_rotation(Quat::from_rotation_y(a));
        let mut tooth = Shape::new();
        if middle {
            tooth.cube(v(0.0, 0.0, r + 0.003), v(0.042, w * 0.56, 0.026), DARK);
        } else {
            for side in [-1.0, 1.0] {
                tooth.cube(v(0.0, side * w * 0.66, r * 0.975), v(0.040, w * 0.44, 0.030), DARK);
            }
        }
        it.add(&tooth, turn);
    }
    for i in 0..18 {
        let (a, side) = (i as f32 / 18.0 * PI * 2.0, if i % 2 == 0 { 1.0 } else { -1.0 });
        let b = a + side * 0.45;
        it.rod(v(a.sin() * r * 0.12, side * w * 0.66, a.cos() * r * 0.12), v(b.sin() * r * 0.74, side * w * 0.12, b.cos() * r * 0.74), 0.0045, 5, CHROME);
    }
    it.lathe(
        Vec3::ZERO,
        &[(0.0, -w * 1.02), (r * 0.10, -w), (r * 0.15, -w * 0.72), (r * 0.09, -w * 0.4), (r * 0.09, w * 0.4), (r * 0.15, w * 0.72), (r * 0.10, w), (0.0, w * 1.02)],
        14,
        |_| 0x8E879C,
    );
    let mut m = Shape::new();
    m.add(&it, Transform::from_rotation(Quat::from_rotation_z(-PI / 2.0)));
    m
}

/// The tank, and what sticks out in front of it to keep the mud off the knees.
const TANK: Tube = Tube {
    wide: &[(-0.52, 0.02), (-0.44, 0.150), (-0.30, 0.185), (-0.14, 0.150), (0.04, 0.085), (0.12, 0.02)],
    low: &[(-0.52, 0.735), (-0.40, 0.640), (-0.24, 0.720), (0.12, 0.800)],
    high: &[(-0.52, 0.790), (-0.42, 0.965), (-0.26, 1.035), (-0.10, 1.000), (0.12, 0.905)],
};
const TAILS: Tube = Tube {
    wide: &[(0.10, 0.02), (0.20, 0.080), (0.60, 0.105), (0.90, 0.090), (1.06, 0.02)],
    low: &[(0.10, 0.800), (0.55, 0.825), (0.80, 0.870), (1.06, 0.965)],
    high: &[(0.10, 0.850), (0.55, 0.880), (0.80, 0.925), (1.06, 0.990)],
};

fn body(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    TANK.skin(&mut m, |at, up| Some(if up > 0.32 && up < 0.60 && at.z < -0.14 { PAINT } else { paint }));
    TAILS.skin(&mut m, |_, _| Some(paint));
    TAILS.close(&mut m, paint);
    m.mirrored();
    m.surface(Surface::Lit);
    // Pegs with teeth.
    let mut pegs = Shape::new();
    pegs.bar(v(0.105, 0.392, 0.06), v(0.225, 0.398, 0.06), 0.016, 8, CHROME);
    pegs.mirrored();
    m.add(&pegs, Transform::IDENTITY);
    // Boards for a number that nobody asked for.
    let mut boards = Shape::new();
    boards.block((0.0, 0.17), (0.007, -0.10, 0.11), (0.007, -0.17, 0.17), PAINT);
    for side in [-1.0, 1.0] {
        m.add(&boards, Transform::from_xyz(side * 0.128, 0.690, 0.42));
        m.bar(v(side * 0.075, 0.775, 0.42), v(side * 0.124, 0.775, 0.42), 0.020, 8, DARK);
    }
    // The frame goes round the engine, and shows it off.
    let mut frame = Shape::new();
    pipe(&mut frame, &[v(0.030, 0.90, -0.505), v(0.075, 0.42, -0.375), v(0.105, 0.305, -0.24), v(0.110, 0.300, 0.14), v(0.100, 0.52, 0.24), v(0.075, 0.80, 0.20)], 0.020, DARK);
    frame.bar(v(0.095, 0.56, 0.235), v(0.070, 0.80, 0.60), 0.014, 8, DARK);
    frame.mirrored();
    m.add(&frame, Transform::IDENTITY);
    // One big spring in the middle.
    let (low, high) = (v(0.0, 0.43, 0.29), v(0.0, 0.76, 0.17));
    m.bar(low, high, 0.020, 8, CHROME);
    // It hangs from the frame, and sits between the two arms.
    m.bar(v(-0.080, 0.750, 0.190), v(0.080, 0.750, 0.190), 0.015, 8, DARK);
    for i in 0..6 {
        let at = low.lerp(high, 0.16 + i as f32 * 0.13);
        m.bar(at, at + (high - low).normalize() * 0.022, 0.046, 12, ACCENT);
    }
    // One cylinder, standing up.
    m.bar(v(-0.095, 0.415, -0.06), v(0.095, 0.415, -0.06), 0.112, 18, 0x8E879C);
    m.bar(v(0.090, 0.415, -0.06), v(0.112, 0.415, -0.06), 0.080, 16, CHROME);
    m.bar(v(-0.112, 0.415, -0.06), v(-0.090, 0.415, -0.06), 0.080, 16, CHROME);
    m.bar(v(-0.080, 0.440, 0.10), v(0.080, 0.440, 0.10), 0.080, 16, 0x8E879C);
    let mut barrel = Shape::new();
    let mut profile = vec![(0.056, 0.09)];
    for i in 0..5 {
        let y = 0.115 + i as f32 * 0.030;
        profile.extend([(0.058, y), (0.082, y + 0.004), (0.082, y + 0.014), (0.058, y + 0.018)]);
    }
    barrel.lathe(Vec3::ZERO, &profile, 14, |i| if i % 4 == 0 { SEAL } else { 0xA79DB0 });
    barrel.lathe(Vec3::Y * 0.258, &[(0.058, 0.0), (0.072, 0.006), (0.066, 0.040), (0.0, 0.052)], 14, |_| 0x8E879C);
    m.add(&barrel, Transform::from_xyz(0.0, 0.415, -0.075).with_rotation(Quat::from_rotation_x(-0.18)));
    // A plate for the rocks under it.
    m.block((0.240, 0.272), (0.085, -0.20, 0.12), (0.115, -0.27, 0.14), CHROME);
    // The pipe goes up and out of the water.
    pipe(&mut m, &[v(0.03, 0.615, -0.175), v(0.090, 0.560, -0.265), v(0.138, 0.480, -0.200), v(0.150, 0.500, -0.02), v(0.150, 0.630, 0.13), v(0.158, 0.700, 0.30)], 0.021, CHROME);
    m.bar(v(0.157, 0.690, 0.285), v(0.172, 0.820, 0.79), 0.044, 12, 0x8E879C);
    m.bar(v(0.1717, 0.817, 0.78), v(0.1732, 0.830, 0.83), 0.047, 12, CHROME);
    m.bar(v(0.1731, 0.829, 0.826), v(0.1734, 0.832, 0.838), 0.030, 10, DARK);
    // A plank of a seat, flat so that one can move about on it.
    soft(&mut m, v(0.0, 0.915, 0.30), v(0.105, 0.040, 0.40), 0.08, DARK);
    // The divot. It means to put it back.
    m.blob(v(0.0, 0.985, 0.90), v(0.105, 0.045, 0.115), 0.25, 5, EARTH);
    for i in 0..17 {
        let (a, far) = (i as f32 * 2.4, (i as f32 / 17.0).sqrt());
        let root = v(a.sin() * 0.078 * far, 1.012 - 0.012 * far, 0.90 + a.cos() * 0.088 * far);
        let tip = root + v(a.sin() * 0.030, 0.055 + 0.022 * (i as f32 * 0.618).fract(), a.cos() * 0.030);
        let mut blade = Shape::new();
        blade.lathe(Vec3::ZERO, &[(0.013, 0.0), (0.010, 0.03), (0.0, (tip - root).length())], 4, |_| if i % 3 == 0 { 0x8DBB4E } else { GRASS });
        m.add(&blade, Transform::from_translation(root).with_rotation(Quat::from_rotation_arc(Vec3::Y, (tip - root).normalize())));
    }
    lamp(&mut m, v(0.0, 0.905, 1.005), 0.034, false, TAIL);
    m.surface(Surface::Lit);
    crate::plate::holder(&mut m, v(0.0, 0.885, 0.955), PLATE, 0.52);
    m
}

/// Forks as long as they come, in rubber boots.
fn legs() -> Shape {
    let mut m = Shape::new();
    let (along, foot) = (Quat::from_rotation_x(HEAD.1) * Vec3::Y, v(0.100, FRONT.1, FRONT.0));
    m.bar(foot, foot + along * 0.30, 0.031, 10, ACCENT);
    for i in 0..7 {
        let at = foot + along * (0.285 + i as f32 * 0.032);
        m.bar(at, at + along * 0.022, 0.039, 10, DARK);
    }
    m.sphere(foot, v(0.030, 0.040, 0.046), (6, 10), |_, _| DARK);
    m.mirrored();
    m
}

/// Long, because it has far to go.
fn arm() -> Shape {
    let mut m = Shape::new();
    m.bar(v(0.100, 0.335, 0.70), v(0.090, 0.455, 0.20), 0.027, 10, 0x8E879C);
    m.sphere(v(0.105, 0.335, 0.69), v(0.024, 0.040, 0.050), (6, 10), |_, _| DARK);
    m.mirrored();
    m.bar(v(-0.094, 0.440, 0.285), v(0.094, 0.440, 0.285), 0.016, 8, 0x8E879C);
    m
}

fn bars(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    // High above the wheel, which comes up a long way on landing.
    const FENDER: Tube = Tube {
        wide: &[(-1.24, 0.015), (-1.12, 0.065), (-0.82, 0.095), (-0.56, 0.080), (-0.44, 0.02)],
        low: &[(-1.24, 0.800), (-0.82, 0.855), (-0.44, 0.785)],
        high: &[(-1.24, 0.820), (-1.05, 0.880), (-0.82, 0.898), (-0.60, 0.872), (-0.44, 0.805)],
    };
    m.surface(Surface::Paint);
    FENDER.skin(&mut m, |_, _| Some(paint));
    FENDER.close(&mut m, paint);
    m.mirrored();
    m.surface(Surface::Lit);
    let mut half = Shape::new();
    let along = Quat::from_rotation_x(HEAD.1) * Vec3::Y;
    let foot = v(0.100, FRONT.1, FRONT.0);
    // What the lower half of the fork slides on.
    half.bar(foot + along * 0.22, foot + along * 0.88, 0.025, 10, CHROME);
    // Wide and flat, with a pad across the middle.
    pipe(&mut half, &[v(0.050, 1.140, -0.395), v(0.155, 1.215, -0.350), GRIP + v(0.075, -0.002, 0.010)], 0.0150, 0x8E879C);
    half.bar(GRIP - v(0.060, 0.001, 0.012), GRIP + v(0.062, -0.002, 0.009), 0.0220, 10, SEAL);
    half.bar(GRIP + v(0.060, -0.002, 0.0085), GRIP + v(0.078, -0.002, 0.011), 0.0250, 10, ACCENT);
    // Shields for the knuckles.
    let guard = v(GRIP.x, GRIP.y - 0.012, GRIP.z - 0.105);
    half.block_at(guard.x, (guard.y - 0.040, guard.y + 0.048), (0.070, guard.z - 0.010, guard.z + 0.010), (0.082, guard.z + 0.004, guard.z + 0.024), paint);
    half.rod(v(0.215, 1.213, -0.323), v(0.268, 1.200, -0.372), 0.009, 6, DARK);
    pipe(&mut half, &[v(0.210, 1.210, -0.330), v(0.245, 1.200, -0.335), GRIP + v(0.045, -0.014, -0.055)], 0.007, CHROME);
    mirrors::mirror(&mut half, CarKind::DirtBike, v(0.205, 1.214, -0.328), MIRROR, [DARK; 3]);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m.bar(v(-0.110, 1.226, -0.362), v(0.110, 1.226, -0.362), 0.024, 10, ACCENT);
    for y in [0.985, 1.135] {
        let z = HEAD.0.z + (y - HEAD.0.y) * HEAD.1.tan();
        m.cube(v(0.0, y, z), v(0.255, 0.032, 0.080), DARK);
        // What holds the board, which leans.
        let board = -0.600 + (y - 0.925) / 0.290 * 0.100;
        for x in [-0.055, 0.055] {
            m.bar(v(x, y, z), v(x, y, board - 0.012), 0.010, 6, DARK);
        }
    }
    // The board in front, with a lamp because the law says so.
    m.block((0.925, 1.215), (0.085, -0.660, -0.600), (0.115, -0.560, -0.500), PAINT);
    lamp(&mut m, v(0.0, 1.035, -0.632), 0.060, true, LAMP);
    m.surface(Surface::Lit);
    m.bar(v(0.0, 1.135, -0.42), DIAL.0 - v(0.0, 0.035, 0.018), 0.012, 6, DARK);
    super::dial(&mut m, DIAL, 0.046);
    m
}
