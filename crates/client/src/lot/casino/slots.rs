//! The Bunker: the machines, what is around them, and the cart that can be won.

use sim::casino::{DOLLAH, ENDS, HIGH, PRIZE, SEAT, SLOTS, TAKEN};

use protocol::slots::{opens, pays};

use super::{kit::*, light::lamplight, *};

/// One machine, its front at z = 0 and looking along it.
pub fn machine(m: &mut Shape, i: i32) {
    characters::cabinet(m, i as usize);
    let mut front = Shape::new();
    glass::window(&mut front, i as usize, lost(i).map(usize::from));
    m.add(&front, reels::glass());
}

/// Where the reels of a machine stand at which nobody sits. That is no win, as always.
fn lost(i: i32) -> [u8; 3] {
    (0..).map(|k| [1, 2, 3].map(|reel| (rand(i + 2500, reel + k * 3) * 20.0) as u8)).find(|stops| pays(0, *stops) == 0 && !opens(0, *stops)).expect("most are lost")
}

pub fn slots(m: &mut Shape) {
    // The last one is a car: see `dollah`.
    for i in 0..DOLLAH {
        let mut one = Shape::new();
        machine(&mut one, i as i32);
        if TAKEN.contains(&i) {
            stool(&mut one, v(0.0, 0.0, SEAT), 0.62);
        }
        m.add(&one, reels::place(i));
    }
    spine(m);
    // What the corner is called, over the sand: for whoever walks in there, and a little for the doors, where it must
    // not be over the car that one can win.
    let name = stand(20.2, 3.95, -87.8, -0.22);
    m.add(&logos::bunker(), name.with_scale(v(0.72, 0.72, 0.42)));
    for along in [-2.2, 2.2] {
        let at = name * v(along, 0.1, 0.0);
        m.rod(at, at.with_y(HIGH), 0.04, 5, BRASS);
    }
}

/// Between the two rows of the island: a wall that shines over the machines, and is quiet behind their names.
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
        for (y, color) in [(2.915, GOLD), (2.975, EMBER)] {
            side.rod(v(-long / 2.0, y, 0.05), v(long / 2.0, y, 0.05), 0.02, 5, color);
        }
        m.add(&side, stand(it.x, 0.0, it.s, turn));
    }
    // The same light behind those along the wall.
    let wall = SLOTS[0];
    m.glowing();
    for (y, color) in [(2.36, EMBER), (2.44, GOLD)] {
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
    there.add(&if lever { characters::lever(kind) } else { characters::figure() }, at);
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

/// The aisle of the machines: sand on the floor, a tower at the far end of the island, and ribs overhead.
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
    // At the other end there is Top Dollah: see `dollah`. This one is plain, or there would be two top prizes.
    {
        let (it, turn) = (ENDS[1], PI);
        let mut t = Shape::new();
        let (w, d) = (it.half_width * 2.0, it.half_length * 2.0);
        t.block((0.0, 0.18), (w / 2.0 + 0.04, -d / 2.0 - 0.04, d / 2.0 + 0.04), (w / 2.0 + 0.04, -d / 2.0 - 0.04, d / 2.0 + 0.04), WALNUT);
        t.block((0.18, 2.55), (w / 2.0, -d / 2.0, d / 2.0), (w / 2.0, -d / 2.0, d / 2.0 - 0.12), CLAY);
        t.block((2.55, 2.70), (w / 2.0 + 0.10, -d / 2.0 - 0.1, d / 2.0 + 0.1), (w / 2.0 + 0.10, -d / 2.0 - 0.1, d / 2.0 + 0.1), BRASS);
        for x in [-0.72, 0.72] {
            t.cube(v(x, 1.36, d / 2.0 - 0.03), v(0.09, 2.3, 0.10), BRASS);
        }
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
    // How it is won, small and to one side of it. A golden cart is its own sign.
    let easel = stand(PRIZE.x + 0.47, 0.42, PRIZE.s - 1.68, -0.62);
    let words = [(Face::Road, "MAKE A HOLE IN ONE", 0.085, 0.155, CREAM), (Face::Road, "WIN IT", -0.085, 0.190, CREAM)];
    m.add(&sign((1.06, 0.44), Corner::Round(0.05), &words), easel * Transform::from_xyz(0.0, 0.50, 0.0).with_rotation(Quat::from_rotation_x(-0.20)));
    for (x, z) in [(-0.38, -0.02), (0.38, -0.02), (0.0, -0.42)] {
        m.rod(easel * v(x, 0.0, z), easel * v(x * 0.7, 0.66, -0.20), 0.022, 5, BRASS);
    }
}
