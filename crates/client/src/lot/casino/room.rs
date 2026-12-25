//! The room as a whole: what it is put together from, and what moves. `light` says how all of it is lit,
//! `carpet`, `shell` and `lounge` are the room itself, `tables`, `slots` and `bar` what one comes for, and `people` who came.

use sim::casino::{BAR, CAGE, FOUNTAIN, HIGH, POKER, PRIZE, SOFAS};

use super::{kit::*, light::LAMPS, outside::{marquee, water}, *};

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
    people::left_behind(&mut m);
    // What nobody ever sees: the tops of beams, the bottoms of what stands on the floor, and backs against a wall.
    m.take(|f| {
        let (way, high) = (f.way(), f.at.iter().fold(f32::MIN, |high, p| high.max(p.y)));
        let against = |out: f32, wall: f32| out > 0.9 && f.at.iter().all(|p| (p.dot(way.round()) - wall).abs() < 0.25);
        way.y > 0.9 && high > 5.5 || way.y < -0.9 && high < 0.3 || against(way.x.abs(), ROOM) || against(-way.z, BACK) || against(way.z, -FRONT - 0.8)
    });
    // Small enough everywhere for the light to change along it.
    let glows = m.take(|f| f.colors[0][3] == 0.0);
    let mut m = lamplight(&light::fine(&m));
    glows.iter().for_each(|f| m.put(f));
    dollah::draw(&mut m);
    m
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
        logos::name_lamps().into_iter().enumerate().filter(|(k, _)| (k % 2 == 1) == odd).for_each(|(_, at)| signs::lamp(&mut name, at, 0.125, 0xFFFDF0));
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
        // Those over the tables are in `tables`, and at the way in there are arches, and
        // one is the sun.
        if at.x == 0.0 || at.x == POKER.x || at.x == light::SUN.x {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p zoomer how_much -- --ignored --nocapture`
    #[test]
    #[ignore = "only counts"]
    fn how_much_there_is_to_draw() {
        let parts: [(&str, fn(&mut Shape)); 17] = [
            ("carpet", carpet::draw), ("shell", shell::draw), ("lounge", lounge::draw), ("railings", tables::railings), ("tables", tables::tables),
            ("over", tables::over_the_tables), ("corners", tables::corners), ("on tables", tables::on_the_tables), ("slots", slots::slots),
            ("bunker", slots::bunker), ("stage", slots::stage), ("bar", bar::bar), ("cage", bar::cage), ("on bar", bar::on_the_bar),
            ("trophies", bar::trophies), ("signs", signs_about), ("hung", hung),
        ];
        for (name, draw) in parts {
            let mut m = Shape::new();
            draw(&mut m);
            let glows = m.take(|f| f.colors[0][3] == 0.0).len();
            println!("{name}: {} drawn, {} once lit", m.triangles() + glows, light::fine(&m).triangles() + glows);
        }
        for i in 0..4 {
            let (mut one, mut m) = (Shape::new(), Shape::new());
            slots::machine(&mut one, i);
            m.add(&one, reels::place(i as usize));
            let glows = m.take(|f| f.colors[0][3] == 0.0).len();
            println!("machine {i}: {} glow, {} once lit, {} more while it is played", glows, light::fine(&m).triangles() + glows, reels::played(i as usize).triangles());
        }
        println!("room: {}", build().triangles());
        for rough in [0.0f32, 0.001, 0.002, 0.004, 0.008, 0.012] {
            println!("at {rough}: {:?}", super::super::crowd().into_iter().map(|all| all.into_iter().map(|s| s.simpler(rough).triangles()).sum::<usize>()).collect::<Vec<_>>());
        }
        for stand in super::super::crowd() {
            let all: usize = stand.iter().map(Seat::triangles).sum();
            println!("{} people: {all}", stand.len());
        }
        let moving = |lever: bool| (0..4).map(|k| slots::moving(k, lever).triangles()).collect::<Vec<_>>();
        println!("figures: {:?}, levers: {:?}", moving(false), moving(true));
    }
}
