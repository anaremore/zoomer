//! Those that are in no hurry: a counter with a round frame on it, and the long ones for the boulevard.

use super::{AMBER, BRASS, CREAM, Colors, DARK, EDGE, FRONT, INK, Panes, Place, Visor, WOOD, barrel, craft::{fill, key, knob, lid, plate, raised, recess, ring, screen, tell, tuner, turned, vent}, mount, shade, v};
use crate::{art::{Rgb, Shape}, bodywork::Frame, cabins::Make, scene::CHROME, signs::{Face, write}};
use bevy::prelude::*;

/// A round frame on a foot, with a dial on both sides of the lever's letters.
fn stand(m: &mut Shape, p: &Place, body: Rgb, letters: [&str; 3]) {
    let at = v(0.0, -0.157, FRONT);
    m.block((-0.26, -0.200), (0.110, -0.80, -0.735), (0.085, -0.80, -0.735), shade(body, 0.62));
    // Its back is as wide as it was, but rounder.
    plate(m, at - Vec3::Z * 0.110, STAND, 0.114, 0.012, body);
    faces(m, p, letters);
}

const STAND: Frame = (Vec2::new(0.196, 0.060), 0.056);

/// The same for those who look in, moved as `shown` says and only as deep as there is room before the windshield. It has a back.
pub fn stands_back(m: &mut Shape, p: &Place, panes: &Panes, body: Rgb, letters: [&str; 3]) {
    let mut it = Shape::new();
    faces(it.indoors(), p, letters);
    m.add(&it, p.dials);
    let edge = 0.012;
    let edges = |less: f32, z: f32| ring(v(0.0, -0.157, FRONT + 0.004), STAND, less, z).into_iter().map(|q| p.dials.transform_point(q)).collect::<Vec<_>>();
    let (front, side) = (edges(edge, 0.0), edges(0.0, -edge));
    let back: Vec<_> = side.iter().map(|q| q.with_z((panes.ahead(q.y) + 0.004).min(q.z))).collect();
    let glass: Vec<_> = back.iter().rev().copied().collect();
    m.skin(&[back, side.clone()], |_, _| Some(shade(body, 0.80)));
    m.skin(&[side, front.clone()], |_, _| Some(body));
    fill(m, &front, body);
    fill(m, &glass, shade(body, 0.62));
}

fn faces(m: &mut Shape, p: &Place, letters: [&str; 3]) {
    let at = v(0.0, -0.157, FRONT);
    recess(m, at + Vec3::Z * 0.0035, (Vec2::new(0.183, 0.0475), 0.046), (0.0035, 0.004), p.it.rim, CREAM);
    p.dials(m);
    plate(m, at + Vec3::Z * 0.0036, (Vec2::new(0.0200, 0.0385), 0.010), 0.004, 0.0015, p.it.face);
    m.glowing();
    for (i, text) in letters.into_iter().enumerate() {
        write(m, Face::Deco, text, v(0.0, -0.1325 - i as f32 * 0.0245, FRONT + 0.0085), 0.021, 0.034, if i == 0 { AMBER } else { CREAM });
    }
    m.indoors();
}

pub fn golf_cart(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.12), edge: shade(shell, EDGE), band: CREAM, low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.72), CREAM);
    stand(m, p, shade(p.paint, 0.9), ["F", "N", "R"]);
    // The key, and a lamp that says it is charged.
    mount(m, (-0.180, 0.42), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.040, 0.030), 0.012), 0.006, 0.002, shade(shell, 1.24));
        turned(m, v(-0.012, 0.0, 0.006), &[(0.014, 0.0), (0.013, 0.006), (0.0, 0.007)], 16, |_| CHROME);
        m.cube(v(-0.012, 0.0, 0.020), v(0.005, 0.020, 0.022), CHROME);
        tell(m, v(0.022, 0.0, 0.006), 0.006, AMBER);
    });
    // A basket for the card, the pencil and whatever was found in the rough.
    mount(m, (0.500, 0.50), |m| {
        recess(m, Vec3::ZERO, (Vec2::new(0.225, 0.058), 0.016), (0.007, 0.012), shade(shell, 1.24), shade(shell, 0.40));
        let mut card = Shape::new();
        card.indoors().cube(Vec3::ZERO, v(0.110, 0.080, 0.004), CREAM);
        card.cube(v(0.0, 0.0290, 0.0028), v(0.108, 0.018, 0.0020), p.paint);
        for i in 0..3 {
            card.cube(v(0.0, 0.006 - i as f32 * 0.016, 0.0026), v(0.090, 0.004, 0.0016), 0x9A96AE);
        }
        card.rod(v(0.062, -0.040, 0.006), v(0.074, 0.040, 0.006), 0.0045, 6, AMBER);
        m.add(&card, Transform::from_xyz(-0.105, -0.004, 0.006).with_rotation(Quat::from_rotation_z(0.06)));
        plate(m, v(0.0, -0.038, 0.004), (Vec2::new(0.216, 0.012), 0.005), 0.015, 0.003, shade(shell, 1.10));
    });
}

/// What it says between the dials of the ice cream van.
pub const GEARS: [&str; 3] = ["1", "2", "3"];

pub fn ice_cream(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.16), edge: shade(shell, EDGE), band: CREAM, low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.66), CREAM);
    if p.dials == Transform::IDENTITY {
        stand(m, p, shade(p.paint, 0.9), GEARS);
    }
    // Three drawers, as in a kitchen.
    for (i, (x, half)) in [(-0.335, 0.075), (0.420, 0.135), (0.790, 0.200)].into_iter().enumerate() {
        mount(m, (x, 0.50), |m| {
            plate(m, Vec3::ZERO, (Vec2::new(half + 0.004, 0.058), 0.014), 0.0016, 0.0004, shade(shell, 0.42));
            plate(m, v(0.0, 0.0, 0.0016), (Vec2::new(half, 0.054), 0.012), 0.009, 0.003, CREAM);
            let long = (half * 0.55).min(0.080);
            for side in [-1.0, 1.0] {
                m.rod(v(side * long, 0.018, 0.010), v(side * long, 0.018, 0.028), 0.0055, 8, CHROME);
            }
            m.rod(v(-long - 0.006, 0.018, 0.029), v(long + 0.006, 0.018, 0.029), 0.0065, 8, CHROME);
            if i == 1 {
                raised(m, Face::Deco, "CONES", v(0.0, -0.020, 0.0106), (0.034, 0.170), CREAM);
            } else if i == 2 {
                raised(m, Face::Deco, "SPRINKLES", v(0.0, -0.020, 0.0106), (0.034, 0.290), CREAM);
            }
        });
    }
}

/// Long and low: one wide window with both dials in it, and a crest between them.
fn window(m: &mut Shape, p: &Place, top: Rgb, crest: Option<&str>) {
    let (shell, rim, at) = (p.it.shell, p.it.rim, v(0.0, -0.178, FRONT));
    let visor = Visor { low: -0.262, wall: FRONT - 0.010, out: 0.030, front: -0.86, thick: 0.010, colors: [shade(shell, 0.72), shade(shell, 1.20), top] };
    // Its corners are no rounder than those of the frame, which would come out of them.
    visor.draw(m, (-0.234, 0.234), 32, |x| -0.262 + 0.151 * (1.0 - (x / 0.234).abs().min(1.0).powi(8)).powf(1.0 / 8.0));
    recess(m, at - Vec3::Z * 0.006, (Vec2::new(0.213, 0.0595), 0.040), (0.009, 0.013), rim, 0x1C2A2C);
    p.dials(m);
    let Some(crest) = crest else { return };
    let mut shield = Shape::new();
    shield.glowing();
    let b = 0.022;
    let edge = [v(-b, 0.030, 0.0), v(-b, -0.012, 0.0), v(0.0, -0.036, 0.0), v(b, -0.012, 0.0), v(b, 0.030, 0.0), v(0.0, 0.036, 0.0)];
    for (size, z, color) in [(1.0, 0.0, shade(rim, 0.72)), (0.86, 0.0012, rim)] {
        for i in 0..6 {
            shield.tri(Vec3::Z * z, edge[i] * size + Vec3::Z * z, edge[(i + 1) % 6] * size + Vec3::Z * z, color);
        }
    }
    raised(&mut shield, Face::Cinema, crest, v(0.0, 0.002, 0.0012), (0.027, 0.034), rim);
    m.add(&shield, Transform::from_translation(at + Vec3::Z * 0.006));
    m.indoors();
}

pub fn shot_caller(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.16), edge: shade(shell, EDGE), band: BRASS, low: shade(shell, 0.82) });
    p.column(m, shade(shell, 0.72), CREAM);
    window(m, p, shade(shell, 1.16), Some("SC"));
    switches(m, p, shade(shell, 1.16));
    // Buttoned like the seats, with a line of brass above and below.
    mount(m, (0.785, 0.50), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.245, 0.062), 0.010), 0.006, 0.002, BRASS);
        let count = 7;
        let wide = 0.474 / count as f32;
        for i in 0..count {
            plate(m, v(-0.237 + (i as f32 + 0.5) * wide, 0.0, 0.005), (Vec2::new(wide / 2.0 - 0.0008, 0.055), 0.006), 0.008, 0.005, CREAM);
        }
    });
    mount(m, (0.388, 0.34), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.120, 0.031), 0.014), 0.007, 0.002, BRASS);
        screen(m, v(0.0, 0.0, 0.0072), (Vec2::new(0.060, 0.0200), 0.006), (0.0025, 0.0045), shade(BRASS, 1.12), (Face::Deco, "SLOW JAMS", 0xFFD890));
        for (x, share) in [(-0.089, 0.6), (0.089, 0.3)] {
            knob(m, v(x, 0.0, 0.007), 0.0175, 0.017, (CREAM, shell), share);
        }
    });
    mount(m, (0.388, 0.80), |m| {
        for i in 0..5 {
            key(m, v(-0.076 + i as f32 * 0.038, 0.0, 0.0), (0.030, 0.018), if i == 2 { BRASS } else { CREAM }, None);
        }
    });
    mount(m, (-0.330, 0.42), |m| vent(m, Vec3::ZERO, (Vec2::new(0.054, 0.030), 0.014), 3, BRASS, shade(shell, 1.5)));
}

/// Up. Down. Up. In a housing of their own that belongs to the dashboard, as deep as the vents of other cars.
fn switches(m: &mut Shape, p: &Place, top: Rgb) {
    let (shell, at) = (p.it.shell, v(0.324, -0.204, FRONT));
    p.hump(m, (at.x, 0.090), -0.146, -0.80, [shade(shell, 0.72), shade(shell, 1.20), top]);
    recess(m, at + Vec3::Z * 0.0005, (Vec2::new(0.072, 0.0400), 0.010), (0.004, 0.010), p.it.rim, INK);
    for i in 0..4 {
        let foot = at + v(-0.045 + i as f32 * 0.030, 0.0, 0.0015);
        let up = if i % 2 == 0 { 1.0 } else { -1.0 };
        m.rod(foot, foot + v(0.0, up * 0.016, 0.020), 0.0042, 6, CHROME);
        m.sphere(foot + v(0.0, up * 0.016, 0.020), Vec3::splat(0.0072), (5, 7), |_, _| CHROME);
        // Which way is up, and which way is down.
        for side in [-1.0f32, 1.0] {
            let q = |x: f32, y: f32| foot + v(x * side, side * y, 0.0012);
            m.tri(q(-0.0048, 0.0245), q(0.0048, 0.0245), q(0.0, 0.0310), CREAM);
        }
    }
}

/// The limousines of the film studio and the lowriders of the club: the same, with nothing on it that shouts.
pub fn long(m: &mut Shape, p: &Place) {
    let (shell, metal) = (p.it.shell, p.it.rim);
    p.body(m, &Colors { top: shade(shell, 1.12), edge: shade(shell, EDGE), band: p.it.band.unwrap_or(metal), low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.72), CREAM);
    let mut dials = Shape::new();
    window(dials.indoors(), p, shade(shell, 1.12), None);
    if let Make::Lowrider(_) = p.cabin.make {
        switches(m, p, shade(shell, 1.12));
    }
    for (i, color) in [0x4FB878, AMBER].into_iter().enumerate() {
        tell(&mut dials, v(0.0, -0.162 - i as f32 * 0.032, FRONT - 0.0045), 0.0080, color);
    }
    m.add(&dials, p.dials);
    mount(m, (0.388, 0.34), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.120, 0.031), 0.014), 0.007, 0.002, shade(shell, 0.62));
        tuner(m, v(0.0, 0.0, 0.0072), Vec2::new(0.060, 0.0200), metal, CREAM, 0.42);
        for (x, share) in [(-0.089, 0.6), (0.089, 0.3)] {
            knob(m, v(x, 0.0, 0.007), 0.0175, 0.017, (CREAM, shell), share);
        }
    });
    mount(m, (0.388, 0.80), |m| {
        for i in 0..5 {
            key(m, v(-0.076 + i as f32 * 0.038, 0.0, 0.0), (0.030, 0.018), shade(shell, 1.5), None);
        }
    });
    mount(m, (0.755, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.205, 0.054), 0.014), shade(shell, 1.06), metal));
    mount(m, (-0.330, 0.42), |m| vent(m, Vec3::ZERO, (Vec2::new(0.054, 0.030), 0.014), 3, metal, shade(shell, 1.5)));
}

/// When the next wave is due, more or less. Its case grows out of the dashboard like that of the dials.
fn clock(m: &mut Shape, p: &Place, top: Rgb) {
    let (at, half, low, high) = (v(0.326, -0.205, FRONT), 0.070, -0.262, -0.142);
    let visor = Visor { low, wall: FRONT, out: 0.022, front: -0.82, thick: 0.009, colors: [shade(p.it.shell, 0.72), shade(p.it.shell, 1.20), top] };
    visor.draw(m, (at.x - half, at.x + half), 20, |x| low + (high - low) * (1.0 - ((x - at.x).abs() / half).min(1.0).powf(2.8)).powf(1.0 / 2.8));
    barrel(m, at - Vec3::Z * 0.002, 0.038, 0.011, BRASS);
    m.glowing().disc(at + Vec3::Z * 0.0085, 0.034, CREAM);
    m.cube(at + v(0.0, 0.010, 0.010), v(0.004, 0.024, 0.001), DARK).cube(at + v(0.008, 0.0, 0.011), v(0.020, 0.004, 0.001), DARK);
    m.indoors();
}

pub fn woodie(m: &mut Shape, p: &Place) {
    let pale = 0xEBC68C;
    // Painted above, planks below, as on the outside.
    p.body(m, &Colors { top: shade(p.paint, 0.80), edge: shade(p.paint, 0.98), band: pale, low: shade(WOOD, 0.72) });
    p.column(m, shade(WOOD, 0.62), CREAM);
    window(m, p, shade(p.paint, 0.80), Some("SW"));
    clock(m, p, shade(p.paint, 0.80));
    let reach = p.w * 0.97;
    for (i, by) in [1.02, 0.90, 1.08].into_iter().enumerate() {
        mount(m, (p.middle, 0.195 + i as f32 * 0.318), |m| {
            plate(m, Vec3::ZERO, (Vec2::new(reach, 0.0225), 0.003), 0.004, 0.0015, shade(WOOD, by));
            // Grain, a few long strokes of it.
            for k in 0..5 {
                let x = -reach + 0.18 + (k * 3 + i) as f32 * 0.113;
                m.cube(v(x, (k as f32 * 2.3 + i as f32).sin() * 0.011, 0.0044), v(0.150 + k as f32 * 0.018, 0.0026, 0.0014), shade(WOOD, by * 0.84));
            }
        });
    }
    mount(m, (0.388, 0.50), |m| {
        plate(m, v(0.0, 0.0, 0.004), (Vec2::new(0.120, 0.040), 0.018), 0.008, 0.003, CREAM);
        tuner(m, v(0.0, 0.0, 0.0122), Vec2::new(0.059, 0.0200), CHROME, 0xFFD890, 0.30);
        for (x, share) in [(-0.087, 0.6), (0.087, 0.3)] {
            knob(m, v(x, 0.0, 0.012), 0.0180, 0.017, (p.paint, CREAM), share);
        }
    });
    mount(m, (0.755, 0.50), |m| lid(m, Vec3::Z * 0.0058, (Vec2::new(0.205, 0.050), 0.012), shade(WOOD, 1.16), CHROME));
}
