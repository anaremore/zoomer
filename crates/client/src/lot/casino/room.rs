//! The room as a whole: what it is put together from, who is in it, and what moves. `light` says how all of it is lit,
//! `carpet`, `shell` and `lounge` are the room itself, and `tables`, `slots` and `bar` what one comes for.

use sim::casino::{BAR, BENCHES, CAGE, FOUNTAIN, HIGH, POKER, PRIZE, SEAT, SOFAS, TAKEN};

use super::{kit::*, light::LAMPS, outside::{MARQUEE, marquee, water}, *};

pub use super::{light::lamplight, tables::{HEIGHT, bet_place}};

pub fn build() -> Shape {
    let mut m = Shape::new();
    carpet::draw(&mut m);
    shell::draw(&mut m);
    lounge::draw(&mut m);
    tables::railings(&mut m);
    tables::tables(&mut m);
    tables::over_the_tables(&mut m);
    tables::corners(&mut m);
    tables::on_the_tables(&mut m);
    slots::slots(&mut m);
    slots::bunker(&mut m);
    slots::stage(&mut m);
    bar::bar(&mut m);
    bar::cage(&mut m);
    bar::on_the_bar(&mut m);
    bar::trophies(&mut m);
    signs_about(&mut m);
    hung(&mut m);
    // Small enough everywhere for the light to change along it.
    let glows = m.take(|f| f.colors[0][3] == 0.0);
    let mut m = lamplight(&light::fine(&m));
    glows.iter().for_each(|f| m.put(f));
    m
}

/// People at the machines and at the bar. Nobody is at the tables but those who play.
pub fn crowd() -> Vec<Seat> {
    let who = |i: i32| Character::random(i as u32 * 53 + 9011);
    let mut all = Vec::new();
    for (k, i) in TAKEN.into_iter().enumerate() {
        all.push(Seat::new(who(k as i32), reels::place(i) * Transform::from_xyz(0.0, 0.62, SEAT), Way::Sit));
    }
    for (k, i) in [0, 1, 3, 4, 6, 7].into_iter().enumerate() {
        let x = BAR.x - BAR.half_width + 0.9 + i as f32 * 1.78;
        all.push(Seat::new(who(k as i32 + 20), stand(x, 0.78, BAR.s - 1.05, 0.0), Way::Sit).with(Holds::Cup));
    }
    // Behind the bar and the bars.
    all.push(Seat::new(who(30), stand(BAR.x + 1.0, 0.0, BAR.s + 1.6, PI), Way::Nod));
    all.push(Seat::new(who(31), stand(CAGE.x - 2.2, 0.0, CAGE.s + 0.3, PI), Way::Any));
    // Two who had enough, and some who wait for somebody else to have it.
    for (k, (n, a)) in [(0, 0.5f32), (0, 2.3), (0, 4.0), (1, 1.2), (1, 5.4)].into_iter().enumerate() {
        let it = SOFAS[n];
        let at = stand(it.x + a.sin() * 1.28, 0.5, it.s - a.cos() * 1.28, a + PI);
        let seat = Seat::new(who(k as i32 + 40), at, Way::Sit);
        all.push(if k % 2 == 0 { seat.with(Holds::Cup) } else { seat });
    }
    for (k, (n, along)) in [(0, -0.7f32), (1, 0.75), (1, -0.1)].into_iter().enumerate() {
        let (it, way) = (BENCHES[n], -BENCHES[n].x.signum());
        all.push(Seat::new(who(k as i32 + 50), stand(it.x + way * 0.25, 0.5, it.s + along, -way * FRAC_PI_2), Way::Sit));
    }
    // Two who only look on.
    all.push(Seat::new(who(33), stand(-6.6, 0.0, -84.0, -0.9), Way::Nod).with(Holds::Cup));
    all.push(Seat::new(who(34), stand(6.9, 0.0, -84.4, 0.9), Way::Any));
    all
}

fn signs_about(m: &mut Shape) {
    m.add(&sign((2.1, 0.75), Corner::Cut(0.12), &[(Face::Deco, "HOUSE CREDIT", 0.13, 0.24, GOLD), (Face::Road, "LEAVE THE KEYS", -0.16, 0.17, CREAM)]), stand(CAGE.x + CAGE.half_width + 0.12, 2.3, CAGE.s, FRAC_PI_2));
    m.add(&sign((2.2, 0.6), Corner::Round(0.1), &[(Face::Deco, "NO DRIVING RANGE", 0.0, 0.24, AQUA)]), stand(-ROOM + 0.16, 1.8, -80.0, FRAC_PI_2));
    m.add(&sign((2.7, 0.8), Corner::Step(0.08), &[(Face::Deco, "RESERVED", 0.14, 0.26, GOLD), (Face::Road, "FOR HIGH HANDICAPS", -0.17, 0.18, CREAM)]), stand(-ROOM + 0.16, 1.75, -102.0, FRAC_PI_2));
}

fn fan() -> Shape {
    let mut m = Shape::new();
    m.lathe(v(0.0, -0.12, 0.0), &[(0.0, 0.0), (0.12, 0.02), (0.15, 0.14), (0.05, 0.22), (0.0, 0.22)], 12, |_| BRASS);
    for k in 0..4 {
        let mut blade = Shape::new();
        blade.cube(v(0.75, 0.0, 0.0), v(1.0, 0.025, 0.24), 0x9A5A3C).cube(v(0.2, 0.0, 0.0), v(0.2, 0.03, 0.07), BRASS);
        m.add(&blade, Transform::from_rotation(Quat::from_rotation_y(k as f32 * FRAC_PI_2) * Quat::from_rotation_x(0.16)));
    }
    m
}

/// The things here that move, how, and where they are.
pub fn moving() -> Vec<(Shape, Transform, How)> {
    let mut all = Vec::new();
    // As the lamps show it there, but around its own middle.
    let inside = |shape: &Shape, home: Transform| {
        let (mut there, mut back) = (Shape::new(), Shape::new());
        there.add(shape, home);
        back.add(&room::lamplight(&there), Transform::from_matrix(home.to_matrix().inverse()));
        back
    };
    let places = [(BAR.x, BAR.s - 2.4), (SOFAS[0].x, SOFAS[0].s), (SOFAS[1].x, SOFAS[1].s)];
    for (x, s) in places {
        let home = Transform::from_xyz(x, 5.55, -s);
        all.push((inside(&fan(), home), home, How::Turn { home, speed: 2.6 }));
    }
    let home = Transform::from_xyz(FOUNTAIN.x, 0.62, -FOUNTAIN.s);
    all.push((water(), home, How::Breathe { home }));
    // Bulbs that take turns, once a second: slower than anything that could bother anybody.
    for odd in [false, true] {
        let mut lights = Shape::new();
        let mut name = Shape::new();
        signs::every_other(&mut name, Vec3::Z * 0.03, (MARQUEE.0 - 0.55, MARQUEE.1 - 0.55), 0.62, 0.125, 0xFFFDF0, odd);
        lights.add(&name, marquee());
        for k in (0..28).filter(|k| (k % 2 == 1) == odd) {
            let a = (k as f32 + 0.5) / 28.0 * TAU;
            lights.glowing().sphere(v(PRIZE.x + a.cos() * 1.97, 0.26, -PRIZE.s + a.sin() * 1.97), Vec3::splat(0.066), (4, 6), |_, _| 0xFFFDF0).lit();
        }
        all.push((lights, Transform::default(), How::Blink { odd }));
    }
    let mut weed = Shape::new();
    weed.surface(Surface::Leaves).blob(Vec3::ZERO, Vec3::splat(0.55), 0.55, 5, 0xB59A5E).lit();
    for i in 0..22 {
        let way = |k: i32| v(rand(i, k) - 0.5, rand(i, k + 1) - 0.5, rand(i, k + 2) - 0.5).normalize_or(Vec3::Y) * 0.72;
        weed.rod(way(90), way(95), 0.018, 3, 0x8A7448);
    }
    all.push((weed, Transform::default(), How::Roll));
    all
}

/// The lamps over the floor, wherever `LAMPS` says that there is light, and what the fans hang from.
fn hung(m: &mut Shape) {
    for (at, ..) in LAMPS {
        // Those over the tables are in `tables`, and at the way in there are arches.
        if at.x == 0.0 || at.x == POKER.x {
            continue;
        }
        m.rod(at + Vec3::Y * 0.3, v(at.x, HIGH, at.z), 0.025, 5, BRASS);
        m.lathe(at + Vec3::Y * 0.02, &[(0.62, 0.0), (0.50, 0.16), (0.16, 0.34), (0.0, 0.36)], 16, |i| if i == 1 { CLAY } else { BRASS });
        m.lathe(at + Vec3::Y * 0.015, &[(0.0, 0.0), (0.62, 0.004)], 16, |_| LIGHT);
        m.glowing().sphere(at, Vec3::splat(0.21), (8, 12), |_, _| LIGHT).lit();
    }
    for (x, s) in [(BAR.x, BAR.s - 2.4), (SOFAS[0].x, SOFAS[0].s), (SOFAS[1].x, SOFAS[1].s)] {
        m.rod(v(x, 5.6, -s), v(x, HIGH, -s), 0.03, 6, BRASS);
    }
}
