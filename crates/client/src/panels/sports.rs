//! Those that were made to be driven: two domes, and nothing in the way.

use super::{AMBER, CREAM, Colors, EDGE, FRONT, INK, Place, craft::{eyeball, key, knob, lid, plate, recess, screen, tuner, vent}, digital, mount, shade, v};
use crate::{art::{Rgb, Shape}, scene::CHROME, signs::Face};
use bevy::prelude::*;

/// Lamps between the dials that say when to shift, lowest first.
fn ladder(m: &mut Shape, colors: [u32; 4]) {
    recess(m, v(0.0, -0.206, FRONT + 0.0005), (Vec2::new(0.0145, 0.040), 0.006), (0.003, 0.006), INK, INK);
    m.glowing();
    for (i, color) in colors.into_iter().enumerate() {
        m.cube(v(0.0, -0.232 + i as f32 * 0.0172, FRONT + 0.004), v(0.0165, 0.0105, 0.005), color);
    }
    m.indoors();
}

pub fn coupe(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.12), edge: shade(shell, EDGE), band: p.paint, low: shade(shell, 0.80) });
    p.column(m, shade(shell, 0.80), CHROME);
    p.domes(m, 0.101, 3.2, [shade(shell, 0.78), shade(shell, 1.30), shade(shell, 1.12)]);
    p.dials(m);
    ladder(m, [p.paint, p.paint, AMBER, p.it.hot]);
    // Air, and what one plays for.
    p.hump(m, (0.312, 0.086), -0.150, -0.80, [shade(shell, 0.78), shade(shell, 1.30), shade(shell, 1.12)]);
    for x in [0.2725, 0.3515] {
        vent(m, v(x, -0.191, FRONT + 0.0005), (Vec2::new(0.0365, 0.0255), 0.008), 3, shade(shell, 1.30), shade(shell, 1.75));
    }
    screen(m, v(0.312, -0.2375, FRONT + 0.0005), (Vec2::new(0.052, 0.0135), 0.004), (0.002, 0.005), shade(shell, 1.30), (Face::Kanit, "PAR 4", p.it.hot));
    // The radio, with the heater below it.
    mount(m, (0.388, 0.32), |m| {
        plate(m, v(0.0, 0.0, 0.0), (Vec2::new(0.118, 0.030), 0.008), 0.007, 0.002, shade(shell, 1.42));
        for (x, share) in [(-0.092, 0.7), (0.092, 0.4)] {
            knob(m, v(x, 0.0, 0.007), 0.0145, 0.016, (shade(shell, 0.66), CHROME), share);
        }
        recess(m, v(0.0, 0.007, 0.007), (Vec2::new(0.060, 0.0115), 0.003), (0.002, 0.004), shade(shell, 0.62), INK);
        for i in 0..4 {
            key(m, v(-0.045 + i as f32 * 0.030, -0.0155, 0.007), (0.024, 0.010), shade(shell, 2.1), (i == 1).then_some(AMBER));
        }
    });
    mount(m, (0.388, 0.76), |m| {
        for (i, share) in [0.25, 0.6, 0.9].into_iter().enumerate() {
            knob(m, v(-0.072 + i as f32 * 0.072, 0.0, 0.0), 0.0165, 0.014, (shade(shell, 1.42), p.paint), share);
        }
    });
    mount(m, (0.755, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.225, 0.054), 0.012), shade(shell, 1.02), CHROME));
    mount(m, (-0.335, 0.42), |m| eyeball(m, Vec3::ZERO, 0.036, shade(shell, 1.30), shade(shell, 1.75)));
}

pub fn muscle(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.10), edge: shade(shell, EDGE), band: p.paint, low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.80), CHROME);
    // Two tunnels, as deep as they come.
    p.domes(m, 0.098, 2.1, [shade(shell, 0.74), shade(shell, 1.42), shade(shell, 1.10)]);
    p.dials(m);
    ladder(m, [p.paint, p.paint, AMBER, 0xE0533A]);
    p.hump(m, (0.312, 0.086), -0.150, -0.80, [shade(shell, 0.74), shade(shell, 1.42), shade(shell, 1.10)]);
    for x in [0.2725, 0.3515] {
        eyeball(m, v(x, -0.196, FRONT + 0.0005), 0.0335, CHROME, shade(shell, 1.9));
    }
    // The radio it left the factory with. Nobody has heard it over the engine yet.
    mount(m, (0.388, 0.30), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.140, 0.032), 0.006), 0.007, 0.002, shade(shell, 1.30));
        tuner(m, v(0.0, 0.0, 0.0072), Vec2::new(0.066, 0.0205), CHROME, CREAM, 0.64);
        for (x, share) in [(-0.102, 0.62), (0.102, 0.30)] {
            knob(m, v(x, 0.0, 0.007), 0.0165, 0.017, (CHROME, INK), share);
        }
    });
    switches(m, 0.74, shade(shell, 1.30));
    mount(m, (0.755, 0.50), |m| {
        lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.010), shade(shell, 1.04), CHROME);
        m.cube(v(0.0, -0.020, 0.0100), v(0.36, 0.010, 0.0016), p.paint);
        // What it has under the hood.
        for side in [-1.0f32, 1.0] {
            let mut bar = Shape::new();
            bar.indoors();
            plate(&mut bar, Vec3::ZERO, (Vec2::new(0.0040, 0.0215), 0.0012), 0.0045, 0.0016, CHROME);
            m.add(&bar, Transform::from_xyz(0.150 + side * 0.0095, 0.006, 0.0094).with_rotation(Quat::from_rotation_z(-side * 0.46)));
        }
    });
    mount(m, (-0.340, 0.42), |m| eyeball(m, Vec3::ZERO, 0.036, CHROME, shade(shell, 1.9)));
}

/// The car for the stunts: the same without all that could come loose.
pub fn stunt(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.10), edge: shade(shell, EDGE), band: p.it.band.unwrap_or(p.paint), low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.80), CHROME);
    let sides = [shade(shell, 0.74), shade(shell, 1.42), shade(shell, 1.10)];
    p.domes(m, 0.098, 2.1, sides);
    p.dials(m);
    ladder(m, [CREAM, CREAM, AMBER, 0xE0533A]);
    p.hump(m, (0.312, 0.086), -0.150, -0.80, sides);
    for x in [0.2725, 0.3515] {
        eyeball(m, v(x, -0.196, FRONT + 0.0005), 0.0335, shade(shell, 1.6), shade(shell, 1.9));
    }
    switches(m, 0.50, shade(shell, 1.30));
    mount(m, (0.755, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.010), shade(shell, 1.04), CHROME));
    mount(m, (-0.340, 0.42), |m| eyeball(m, Vec3::ZERO, 0.036, shade(shell, 1.6), shade(shell, 1.9)));
}

/// Four in a row, all of them down but one.
fn switches(m: &mut Shape, down: f32, plates: Rgb) {
    mount(m, (0.388, down), |m| {
        for i in 0..4 {
            let x = -0.084 + i as f32 * 0.056;
            plate(m, v(x, 0.0, 0.0), (Vec2::new(0.013, 0.018), 0.005), 0.004, 0.001, plates);
            let up = if i == 1 { 0.016 } else { -0.016 };
            m.rod(v(x, 0.0, 0.004), v(x, up, 0.024), 0.0048, 7, CHROME).sphere(v(x, up, 0.024), Vec3::splat(0.0056), (5, 8), |_, _| CHROME);
        }
    });
}

/// The only one without a needle. Whoever ordered it could not wait for the future.
pub fn dogleg(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.10), edge: shade(shell, EDGE), band: p.it.hot, low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.80), CHROME);
    let sides = [shade(shell, 0.76), shade(shell, 1.36), shade(shell, 1.10)];
    digital::hood(m, sides);
    digital::cluster(m, shade(shell, 0.62));
    digital::box_beside(m, sides);
    let soft = shade(shell, 1.75);
    for x in [0.2750, 0.3510] {
        vent(m, v(x, -0.187, FRONT + 0.0005), (Vec2::new(0.0350, 0.0245), 0.003), 4, shade(shell, 1.36), shade(shell, 1.9));
    }
    // Square keys, and all but one are off.
    for i in 0..4 {
        key(m, v(0.2565 + i as f32 * 0.0375, -0.2345, FRONT), (0.0330, 0.0215), soft, (i == 2).then_some(AMBER));
    }
    // Warm or cold, up or down, and how much of it.
    mount(m, (0.388, 0.48), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.128, 0.0460), 0.004), 0.007, 0.002, shade(shell, 1.36));
        for (i, share) in [0.72, 0.30].into_iter().enumerate() {
            let y = 0.0300 - i as f32 * 0.0255;
            recess(m, v(-0.004, y, 0.0072), (Vec2::new(0.100, 0.0048), 0.0015), (0.0014, 0.0030), shade(shell, 1.8), 0x0C0D15);
            for k in 0..9 {
                m.cube(v(-0.084 + k as f32 * 0.020, y - 0.0090, 0.0080), v(if k % 4 == 0 { 0.0030 } else { 0.0016 }, 0.0040, 0.0024), soft);
            }
            plate(m, v(-0.088 + share * 0.168, y, 0.0078), (Vec2::new(0.0072, 0.0092), 0.002), 0.012, 0.003, if i == 0 { p.it.hot } else { CREAM });
        }
        for i in 0..5 {
            key(m, v(-0.088 + i as f32 * 0.044, -0.0275, 0.007), (0.036, 0.022), soft, (i == 1).then_some(p.it.hot));
        }
    });
    mount(m, (0.755, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.005), shade(shell, 1.06), INK));
    mount(m, (-0.335, 0.42), |m| vent(m, Vec3::ZERO, (Vec2::new(0.054, 0.032), 0.003), 4, shade(shell, 1.36), shade(shell, 1.9)));
}
