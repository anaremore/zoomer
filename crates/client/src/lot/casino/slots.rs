//! The Bunker: the machines, what is around them, and the cart that can be won.

use sim::casino::{ENDS, HIGH, MACHINES, PRIZE, SEAT, SLOTS, TAKEN};

use protocol::slots::{STAKE, Symbol, THREE};

use super::{kit::*, light::lamplight, *};

/// One machine, its front at z = 0 and looking along it. What is on its reels is no win, as always.
fn machine(m: &mut Shape, i: i32) {
    let r = |k: i32| (rand(i + 2500, k) * 20.0) as usize;
    characters::cabinet(m, i as usize);
    let tilt = |y: f32| -0.05 - (y - 0.9) / 0.85 * 0.17 + 0.012;
    let glass = |m: &mut Shape, x: (f32, f32), y: (f32, f32), out: f32, color: Rgb| {
        m.quad(v(x.0, y.0, tilt(y.0) + out), v(x.1, y.0, tilt(y.0) + out), v(x.1, y.1, tilt(y.1) + out), v(x.0, y.1, tilt(y.1) + out), color);
    };
    m.glowing();
    // A line of light around the glass, so that a row of them reads from the door.
    glass(m, (-0.395, 0.395), (1.065, 1.675), 0.002, characters::of(i as usize).glow);
    glass(m, (-0.375, 0.375), (1.085, 1.655), 0.005, 0x1C2C44);
    for k in 0..3 {
        let x = -0.25 + k as f32 * 0.25;
        glass(m, (x - 0.11, x + 0.11), (1.16, 1.58), 0.01, 0xFFF6E0);
    }
    let mut reels = Shape::new();
    reels::still(&mut reels, [r(1), r(2), r(3)]);
    m.add(&reels, reels::glass());
    m.lit();
}

pub fn slots(m: &mut Shape) {
    for i in 0..MACHINES {
        let mut one = Shape::new();
        machine(&mut one, i as i32);
        if TAKEN.contains(&i) {
            stool(&mut one, v(0.0, 0.0, SEAT), 0.62);
        }
        m.add(&one, reels::place(i));
    }
    let island = SLOTS[1];
    spine(m);
    // What the corner is called.
    for turn in [-FRAC_PI_2, FRAC_PI_2] {
        let mut sign = Shape::new();
        signs::board(&mut sign, v(0.0, 0.0, 0.25), (8.4, 1.5), Corner::Step(0.22), (0.24, 0.1), BRASS, NIGHT);
        neon(&mut sign, Face::Deco, "THE BUNKER", v(0.0, 0.24, 0.29), 0.86, 7.4, GOLD);
        write(&mut sign, Face::Road, "ONE PULL, THREE SAND TRAPS", v(0.0, -0.45, 0.29), 0.3, 7.4, CREAM);
        m.add(&sign, stand(island.x, 3.75, island.s, turn));
    }
    for s in [-3.6, 3.6] {
        m.rod(v(island.x, 4.4, -island.s + s), v(island.x, HIGH, -island.s + s), 0.04, 5, BRASS);
    }
}

/// Between the two rows of the island: a wall that shines over the machines, and says what three of a kind bring.
fn spine(m: &mut Shape) {
    let it = SLOTS[1];
    let (c, long) = (v(it.x, 0.0, -it.s), it.half_length * 2.0 - 0.1);
    m.cube(c + Vec3::Y * 1.2, v(0.20, 2.4, long), WALNUT);
    m.cube(c + Vec3::Y * 2.62, v(0.16, 0.44, long), NIGHT);
    for y in [2.40, 2.85] {
        m.cube(c + Vec3::Y * y, v(0.24, 0.06, long + 0.04), BRASS);
    }
    for turn in [-FRAC_PI_2, FRAC_PI_2] {
        let mut side = Shape::new();
        side.glowing();
        for (y, color) in [(2.915, GOLD), (2.975, ROSE)] {
            side.rod(v(-long / 2.0, y, 0.05), v(long / 2.0, y, 0.05), 0.02, 5, color);
        }
        for gap in 0..11 {
            // In the gaps between the figures.
            let x = (gap as f32 - 5.0) * it.half_length * 2.0 / 12.0;
            let (what, times) = THREE[[0, 2, 1, 4, 3, 5][gap % 6]];
            for k in 0..3 {
                reels::symbol(&mut side, what, v(x - 0.28 + k as f32 * 0.14, 2.62, 0.085), 0.92);
            }
            let (text, color) = if what == Symbol::Flag { ("BONUS".into(), GOLD) } else { (crate::finale::thousands(times * STAKE), LIGHT) };
            write(&mut side, Face::Slab, &text, v(x + 0.29, 2.62, 0.085), 0.17, 0.30, color);
        }
        m.add(&side, stand(it.x, 0.0, it.s, turn));
    }
    // The same light behind those along the wall.
    let wall = SLOTS[0];
    m.glowing();
    for (y, color) in [(2.36, ROSE), (2.44, GOLD)] {
        m.rod(v(ROOM - 0.22, y, -wall.s - wall.half_length), v(ROOM - 0.22, y, -wall.s + wall.half_length), 0.022, 5, color);
    }
    m.lit();
}

/// The golden cart, to turn on its stand.
pub fn prize() -> (Shape, Transform) {
    let home = Transform::from_xyz(PRIZE.x, 0.42, -PRIZE.s);
    let mut there = Shape::new();
    there.add(&crate::garage::with_front_wheels(CarKind::GolfCart, GOLD), home);
    let mut back = Shape::new();
    back.add(&lamplight(&there), Transform::from_translation(-home.translation));
    (back, home)
}

/// What moves on the machines: the figure on top and the lever, as the lamps show them, and where each belongs.
pub fn moving(kind: usize, lever: bool) -> Shape {
    let at = reels::part_at(kind, lever);
    let mut there = Shape::new();
    there.add(&if lever { characters::lever(kind) } else { characters::figure(kind) }, at);
    let mut back = Shape::new();
    back.add(&lamplight(&there), Transform::from_matrix(at.to_matrix().inverse()));
    back
}

/// The stool of a machine at which nobody sits, as the lamps show it there.
pub fn pushed_in(machine: usize) -> Shape {
    let at = reels::stool_at(machine, 0.0);
    let (mut one, mut there, mut back) = (Shape::new(), Shape::new(), Shape::new());
    stool(&mut one, Vec3::ZERO, 0.62);
    there.add(&one, at);
    back.add(&lamplight(&there), Transform::from_matrix(at.to_matrix().inverse()));
    back
}

/// The aisle of the machines: sand on the floor, towers at the ends of the island, and ribs overhead.
pub fn bunker(m: &mut Shape) {
    patch(m, (18.4, 21.6), (78.4, 103.6), 0.024, 0x2E7D78);
    patch(m, (18.6, 21.4), (78.6, 103.4), 0.031, 0xD9B06C);
    // Raked.
    for i in 0..24 {
        let z = 79.2 + i as f32;
        for k in 0..6 {
            let x = |k: i32| 18.8 + k as f32 * 0.4;
            let wave = |k: i32| (x(k) * 2.1 + i as f32).sin() * 0.14;
            m.quad(v(x(k), 0.037, z + 0.07 + wave(k)), v(x(k + 1), 0.037, z + 0.07 + wave(k + 1)), v(x(k + 1), 0.037, z + wave(k + 1)), v(x(k), 0.037, z + wave(k)), 0xC79A55);
        }
    }
    for (it, turn) in ENDS.into_iter().zip([0.0, PI]) {
        let mut t = Shape::new();
        let (w, d) = (it.half_width * 2.0, it.half_length * 2.0);
        t.block((0.0, 0.18), (w / 2.0 + 0.04, -d / 2.0 - 0.04, d / 2.0 + 0.04), (w / 2.0 + 0.04, -d / 2.0 - 0.04, d / 2.0 + 0.04), WALNUT);
        t.block((0.18, 2.55), (w / 2.0, -d / 2.0, d / 2.0), (w / 2.0, -d / 2.0, d / 2.0 - 0.12), CLAY);
        t.block((2.55, 2.70), (w / 2.0 + 0.10, -d / 2.0 - 0.1, d / 2.0 + 0.1), (w / 2.0 + 0.10, -d / 2.0 - 0.1, d / 2.0 + 0.1), BRASS);
        for x in [-0.72, 0.72] {
            t.cube(v(x, 1.36, d / 2.0 - 0.03), v(0.09, 2.3, 0.10), BRASS);
        }
        signs::board(&mut t, v(0.0, 1.82, d / 2.0 + 0.10), (1.30, 1.0), Corner::Round(0.12), (0.12, 0.05), BRASS, NIGHT);
        write(&mut t, Face::Slab, "TOP PRIZE", v(0.0, 2.04, d / 2.0 + 0.12), 0.17, 1.1, LIGHT);
        neon(&mut t, Face::Slab, "5,500", v(0.0, 1.70, d / 2.0 + 0.12), 0.36, 1.1, GOLD);
        signs::board(&mut t, v(0.0, 0.885, d / 2.0 + 0.012), (1.30, 0.46), Corner::Round(0.06), (0.03, 0.03), BRASS, NIGHT);
        write(&mut t, Face::Road, "THREE FLAGS OPEN", v(0.0, 0.99, d / 2.0 + 0.03), 0.15, 1.15, LIGHT);
        neon(&mut t, Face::Road, "THE BUNKER", v(0.0, 0.80, d / 2.0 + 0.03), 0.20, 1.15, GOLD);
        m.add(&t, stand(it.x, 0.0, it.s, turn));
        agave(m, v(it.x, 2.68, -it.s), 0.7, it.s as i32);
    }
    for z in [84.5f32, 91.0, 97.5] {
        m.cube(v(20.6, 4.75, z), v(6.6, 0.30, 0.28), PALM);
        m.cube(v(20.6, 4.58, z), v(6.6, 0.07, 0.34), BRASS);
        m.glowing();
        for k in 0..9 {
            m.sphere(v(17.9 + k as f32 * 0.66, 4.50, z), Vec3::splat(0.07), (5, 8), |_, _| [LIGHT, GOLD][k % 2]);
        }
        m.lit();
        for x in [17.5, 23.0] {
            m.rod(v(x, 4.9, z), v(x, HIGH, z), 0.03, 5, BRASS);
        }
    }
}

/// The stand of the car that can be won.
pub fn stage(m: &mut Shape) {
    let foot = v(PRIZE.x, 0.0, -PRIZE.s);
    m.lathe(foot, &[(2.1, 0.0), (2.1, 0.14), (1.95, 0.16), (1.95, 0.36), (2.0, 0.38), (2.0, 0.42), (0.0, 0.42)], 28, |i| match i { 0 | 4 | 5 => BRASS, 6 => CREAM, _ => NIGHT });
    m.glowing();
    for k in 0..28 {
        let a = (k as f32 + 0.5) / 28.0 * TAU;
        m.sphere(foot + v(a.cos() * 1.97, 0.26, a.sin() * 1.97), Vec3::splat(0.045), (4, 6), |_, _| LIGHT);
    }
    m.lit();
    let mut sign = Shape::new();
    signs::board(&mut sign, Vec3::ZERO, (4.6, 1.3), Corner::Notch(0.3), (0.16, 0.1), BRASS, NIGHT);
    neon(&mut sign, Face::Deco, "MAKE A HOLE IN ONE, WIN IT", v(0.0, 0.18, 0.04), 0.42, 4.0, GOLD);
    write(&mut sign, Face::Road, "THERE IS NO GOLF IN HERE", v(0.0, -0.32, 0.04), 0.24, 4.0, CREAM);
    // From both sides, as one also comes from the cage.
    for (s, turn) in [(-0.09, 0.0), (0.09, PI)] {
        m.add(&sign, stand(PRIZE.x, 4.3, PRIZE.s + s, turn));
    }
    for x in [-1.8, 1.8] {
        m.rod(v(PRIZE.x + x, 4.9, foot.z), v(PRIZE.x + x, HIGH, foot.z), 0.03, 5, BRASS);
    }
}
