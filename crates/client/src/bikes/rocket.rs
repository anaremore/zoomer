//! The Shank: all engine and no manners.

use super::*;

const FRONT: (f32, f32) = (-0.70, 0.30);
const REAR: (f32, f32) = (0.70, 0.31);
const HEAD: (Vec3, f32) = (Vec3::new(0.0, 0.30, -0.70), 0.42);
const GRIP: Vec3 = Vec3::new(0.265, 0.905, -0.33);
const DIAL: (Vec3, f32) = (Vec3::new(0.0, 1.005, -0.475), 0.62);
const MIRROR: Vec3 = Vec3::new(0.285, 1.095, -0.50);
const PLATE: Vec3 = Vec3::new(0.0, 0.59, 0.985);

pub fn make() -> Make {
    Make {
        paint: 0x7B45C8,
        fit: Fit {
            front: (0.0, FRONT.0, FRONT.1),
            exhaust: v(0.19, 0.47, 0.92),
            camera: (1.80, 3.8),
            eye: v(0.0, 1.29, 0.04),
            hood: v(0.0, 1.17, -0.66),
        },
        rear: (REAR.0, REAR.1, 0.19),
        slim: 0.12,
        wheel: |radius, width| wheel(radius, width, [ACCENT, RUBBER, 0x5A5078]),
        head: HEAD,
        grip: GRIP,
        dial: DIAL,
        nose: true,
        seat: v(0.0, 0.775, 0.30),
        // High up and behind, or they would be on the road in every bend.
        peg: v(0.165, 0.385 + ANKLE * 0.86, 0.34),
        pillion: v(0.0, 0.930, 0.74),
        leans: 0.42,
        tucks: 1.0,
        scale: 0.86,
        rests: [(0.33, 0.905), (0.215, 0.40)],
        drags: None,
        bench: Bench {
            engine: v(0.20, 0.44, -0.04),
            chain: v(0.17, 0.36, 0.46),
            side: v(0.20, 0.58, -0.14),
            nose: v(0.0, 0.79, -0.95),
            tail: v(0.0, 0.90, 0.97),
            ahead: -1.16,
        },
        plate: PLATE,
        mirror: MIRROR,
        body,
        bars,
        legs,
        arm,
        hinge: (0.36, 0.18),
    }
}

/// From the nose over the front wheel down to the belly.
const FAIRING: Tube = Tube {
    wide: &[(-1.00, 0.015), (-0.90, 0.095), (-0.65, 0.185), (-0.30, 0.205), (0.05, 0.180), (0.24, 0.120), (0.32, 0.03)],
    low: &[(-1.00, 0.720), (-0.80, 0.665), (-0.46, 0.645), (-0.355, 0.40), (-0.30, 0.225), (0.10, 0.185), (0.32, 0.26)],
    high: &[(-1.00, 0.755), (-0.88, 0.860), (-0.66, 0.955), (-0.45, 0.930), (-0.30, 0.840), (0.05, 0.660), (0.32, 0.42)],
};
const TANK: Tube = Tube {
    wide: &[(-0.40, 0.03), (-0.32, 0.120), (-0.14, 0.160), (0.04, 0.120), (0.16, 0.055), (0.20, 0.02)],
    low: &[(-0.40, 0.75), (0.20, 0.68)],
    high: &[(-0.40, 0.86), (-0.28, 0.955), (-0.12, 0.975), (0.04, 0.890), (0.20, 0.770)],
};
const TAILS: Tube = Tube {
    wide: &[(0.08, 0.03), (0.16, 0.110), (0.36, 0.145), (0.62, 0.130), (0.88, 0.070), (1.00, 0.02)],
    low: &[(0.08, 0.52), (0.40, 0.610), (0.70, 0.725), (1.00, 0.850)],
    high: &[(0.08, 0.72), (0.40, 0.755), (0.50, 0.850), (0.62, 0.915), (0.84, 0.935), (1.00, 0.885)],
};

/// The bubble in front of the dial: across from -1 to 1, and how far up it. Its foot goes down into the fairing all around.
fn bubble(across: f32, up: f32) -> Vec3 {
    let (wide, side) = (0.150 - up * up * 0.050, across * across);
    v(across * wide, 0.910 + up * 0.195 - side * (0.130 - 0.055 * up), -0.80 + up * 0.20 + side * 0.075)
}

fn body(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.surface(Surface::Paint);
    // Its belly has been in the cream.
    FAIRING.skin(&mut m, |_, up| Some(if up < 0.33 { PAINT } else if up < 0.39 { ACCENT } else { paint }));
    TANK.skin(&mut m, |_, up| Some(if up > 0.93 { PAINT } else { paint }));
    TAILS.skin(&mut m, |at, up| Some(if up > 0.86 && at.z > 0.50 { PAINT } else { paint }));
    FAIRING.close(&mut m, paint);
    TAILS.close(&mut m, paint);
    m.mirrored();
    let sheet = |way: f32, back: f32| -> Vec<Vec<Vec3>> {
        (0..=6).map(|i| (0..=10).map(|j| bubble(way * (j as f32 / 5.0 - 1.0), i as f32 / 6.0) + Vec3::Z * back).collect()).collect()
    };
    m.surface(Surface::Glass);
    m.skin(&sheet(-1.0, 0.0), |_, _| Some(crate::scene::GLASS));
    m.skin(&sheet(1.0, 0.006), |_, _| Some(crate::scene::GLASS));
    m.surface(Surface::Lit);
    // A rim around it, and two gleams on it as on any other glass.
    let edge: Vec<Vec3> = (0..=6).map(|i| (-1.0, i as f32 / 6.0)).chain((1..=9).map(|j| (j as f32 / 5.0 - 1.0, 1.0))).chain((0..=6).rev().map(|i| (1.0, i as f32 / 6.0)))
        .map(|(across, up)| bubble(across, up) + Vec3::Z * 0.003).collect();
    pipe(&mut m, &edge, 0.0065, DARK);
    for (from, wide) in [(-0.52, 0.20), (-0.22, 0.07)] {
        let rows: Vec<Vec<Vec3>> = (0..=4).map(|i| {
            let up = 0.34 + i as f32 * 0.13;
            [from + wide, from].map(|x| bubble(x + up * 0.34, up) + v(0.0, 0.002, -0.003)).to_vec()
        }).collect();
        m.skin(&rows, |_, _| Some(0xFFFFFF));
    }
    let mut half = Shape::new();
    // Gills for the heat.
    for i in 0..3 {
        let z = -0.14 + i as f32 * 0.075;
        let across = curve(FAIRING.wide, z) * 0.985;
        half.add(Shape::new().cube(Vec3::ZERO, v(0.022, 0.150, 0.026), DARK), Transform::from_xyz(across, 0.43, z).with_rotation(Quat::from_rotation_x(0.45)));
    }
    // Pegs, no longer than a shoe is wide.
    half.bar(v(0.10, 0.365, 0.35), v(0.205, 0.372, 0.35), 0.014, 8, DARK);
    half.bar(v(0.105, 0.37, 0.35), v(0.105, 0.60, 0.26), 0.016, 6, DARK);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m.bar(v(0.0, 0.42, 0.40), v(0.0, 0.66, 0.34), 0.034, 10, ACCENT);
    // One fat pipe.
    pipe(&mut m, &[v(0.08, 0.235, 0.12), v(0.150, 0.265, 0.34), v(0.172, 0.335, 0.50)], 0.026, CHROME);
    m.bar(v(0.170, 0.325, 0.48), v(0.188, 0.455, 0.84), 0.050, 14, 0x8E879C);
    m.bar(v(0.1875, 0.452, 0.832), v(0.190, 0.469, 0.880), 0.054, 14, CHROME);
    m.bar(v(0.1899, 0.468, 0.876), v(0.1902, 0.471, 0.886), 0.038, 12, DARK);
    soft(&mut m, v(0.0, 0.757, 0.31), v(0.125, 0.026, 0.155), 0.09, DARK);
    // Its wing is the iron that this shot was played with.
    let mut iron = Shape::new();
    iron.block((-0.012, 0.012), (0.165, -0.055, 0.050), (0.150, -0.050, 0.055), CHROME);
    for i in 0..4 {
        iron.cube(v(0.0, 0.0125, -0.030 + i as f32 * 0.022), v(0.21, 0.004, 0.006), DARK);
    }
    m.add(&iron, Transform::from_xyz(0.0, 1.005, 0.93).with_rotation(Quat::from_rotation_x(0.22)));
    for side in [-1.0, 1.0] {
        m.rod(v(side * 0.045, 0.90, 0.88), v(side * 0.075, 1.0, 0.93), 0.010, 6, CHROME);
    }
    // Eyes that have not slept.
    for side in [-1.0, 1.0] {
        let mut eye = Shape::new();
        eye.glowing().sphere(Vec3::ZERO, v(0.058, 0.021, 0.030), (8, 12), |_, _| LAMP);
        m.add(&eye, Transform::from_xyz(side * 0.068, 0.782, -0.915).with_rotation(Quat::from_rotation_y(side * -0.75) * Quat::from_rotation_z(side * 0.35)));
    }
    m.glowing().sphere(v(0.0, 0.866, 0.992), v(0.052, 0.022, 0.030), (6, 12), |_, _| TAIL);
    m.surface(Surface::Lit);
    crate::plate::holder(&mut m, v(0.0, 0.81, 0.86), PLATE, 0.52);
    // The handlebars turn under the dial, which looks ahead with the nose.
    m.bar(v(0.0, 0.900, -0.52), DIAL.0 - v(0.0, 0.035, 0.018), 0.012, 6, DARK);
    super::dial(&mut m, DIAL, 0.054);
    m
}

/// Thin ones that go up into thick ones.
fn legs() -> Shape {
    let mut m = Shape::new();
    let (along, foot) = (Quat::from_rotation_x(HEAD.1) * Vec3::Y, v(0.098, FRONT.1, FRONT.0));
    m.bar(foot, foot + along * 0.25, 0.021, 10, CHROME);
    m.sphere(foot, v(0.032, 0.040, 0.052), (6, 10), |_, _| DARK);
    m.mirrored();
    m
}

/// What holds the back wheel, thick enough to be proud of.
fn arm() -> Shape {
    let mut m = Shape::new();
    m.bar(v(0.115, 0.31, 0.71), v(0.105, 0.36, 0.18), 0.034, 10, 0x8E879C);
    m.sphere(v(0.130, 0.31, 0.70), v(0.026, 0.048, 0.048), (6, 10), |_, _| DARK);
    m.mirrored();
    m
}

fn bars(paint: Rgb) -> Shape {
    let mut m = Shape::new();
    const FENDER: Tube = Tube {
        wide: &[(-0.96, 0.030), (-0.90, 0.075), (-0.70, 0.088), (-0.50, 0.080), (-0.42, 0.015)],
        low: &[(-0.96, 0.485), (-0.90, 0.505), (-0.70, 0.560), (-0.42, 0.440)],
        high: &[(-0.96, 0.505), (-0.90, 0.562), (-0.82, 0.612), (-0.70, 0.642), (-0.55, 0.606), (-0.42, 0.470)],
    };
    m.surface(Surface::Paint);
    FENDER.skin(&mut m, |_, _| Some(paint));
    FENDER.close(&mut m, paint);
    m.mirrored();
    m.surface(Surface::Lit);
    let mut half = Shape::new();
    let along = Quat::from_rotation_x(HEAD.1) * Vec3::Y;
    let foot = v(0.098, FRONT.1, FRONT.0);
    half.bar(foot + along * 0.20, foot + along * 0.66, 0.030, 10, ACCENT);
    // Short ones, and low.
    let root = foot + along * 0.655;
    pipe(&mut half, &[root, v(0.145, 0.915, -0.400), GRIP + v(0.060, -0.006, 0.018)], 0.0145, DARK);
    half.bar(GRIP - v(0.062, -0.006, 0.020), GRIP + v(0.055, -0.006, 0.018), 0.0215, 10, SEAL);
    half.bar(GRIP + v(0.053, -0.0055, 0.0175), GRIP + v(0.070, -0.007, 0.022), 0.0245, 10, ACCENT);
    pipe(&mut half, &[v(0.170, 0.915, -0.392), v(0.200, 0.905, -0.425), GRIP + v(0.052, -0.012, -0.050)], 0.007, CHROME);
    mirrors::mirror(&mut half, CarKind::Rocket, v(0.165, 0.918, -0.395), MIRROR, [DARK, paint, DARK]);
    half.mirrored();
    m.add(&half, Transform::IDENTITY);
    m.cube(v(0.0, 0.905, -0.430), v(0.250, 0.028, 0.075), DARK);
    m
}
