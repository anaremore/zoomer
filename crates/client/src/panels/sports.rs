//! Those that were made to be driven: two domes, and nothing in the way.

use super::{AMBER, Colors, EDGE, FRONT, INK, Place, craft::{eyeball, key, knob, lid, plate, recess, vent}, mount, readout, shade, small_dial, v};
use crate::{art::Shape, scene::CHROME, signs::{Face, write}};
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
    readout(m, v(0.312, -0.2375, FRONT + 0.002), v(0.112, 0.026, 0.004), Face::Kanit, "PAR 4", p.it.hot);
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
    // What it has under the hood, on a plate across all of the car.
    mount(m, (0.388, 0.30), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.140, 0.032), 0.006), 0.007, 0.002, p.paint);
        plate(m, v(0.0, 0.0, 0.007), (Vec2::new(0.046, 0.024), 0.005), 0.004, 0.0015, CHROME);
        write(m, Face::Slab, "V8", v(0.0, 0.0, 0.0126), 0.036, 0.074, INK);
        for (x, share) in [(-0.094, 0.62), (0.094, 0.30)] {
            knob(m, v(x, 0.0, 0.007), 0.0165, 0.017, (shade(shell, 0.80), AMBER), share);
        }
    });
    // Switches, all of them down but one.
    mount(m, (0.388, 0.74), |m| {
        for i in 0..4 {
            let x = -0.084 + i as f32 * 0.056;
            plate(m, v(x, 0.0, 0.0), (Vec2::new(0.013, 0.018), 0.005), 0.004, 0.001, shade(shell, 1.30));
            let up = if i == 1 { 0.016 } else { -0.016 };
            m.rod(v(x, 0.0, 0.004), v(x, up, 0.024), 0.0048, 7, CHROME).sphere(v(x, up, 0.024), Vec3::splat(0.0056), (5, 8), |_, _| CHROME);
        }
    });
    mount(m, (0.755, 0.50), |m| {
        lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.010), shade(shell, 1.04), CHROME);
        m.cube(v(0.0, -0.020, 0.0100), v(0.36, 0.010, 0.0016), p.paint);
    });
    mount(m, (-0.340, 0.42), |m| eyeball(m, Vec3::ZERO, 0.036, CHROME, shade(shell, 1.9)));
}

pub fn dogleg(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.10), edge: shade(shell, EDGE), band: p.it.hot, low: shade(shell, 0.84) });
    p.column(m, shade(shell, 0.80), CHROME);
    p.domes(m, 0.101, 3.2, [shade(shell, 0.76), shade(shell, 1.36), shade(shell, 1.10)]);
    p.dials(m);
    ladder(m, [p.it.hot, p.it.hot, AMBER, 0xE0533A]);
    p.hump(m, (0.312, 0.086), -0.150, -0.80, [shade(shell, 0.76), shade(shell, 1.36), shade(shell, 1.10)]);
    for x in [0.2725, 0.3515] {
        vent(m, v(x, -0.191, FRONT + 0.0005), (Vec2::new(0.0365, 0.0255), 0.004), 3, shade(shell, 1.36), shade(shell, 1.9));
    }
    readout(m, v(0.312, -0.2375, FRONT + 0.002), v(0.124, 0.026, 0.004), Face::Kanit, "HOLE 18", p.it.hot);
    // Two more dials for whoever built the engine, and a knob for how much of it there is.
    mount(m, (0.388, 0.48), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.128, 0.050), 0.016), 0.007, 0.002, shade(shell, 1.20));
        for (x, share) in [(-0.080, 0.62), (0.002, 0.38)] {
            small_dial(m, v(x, 0.0, 0.007), 0.036, &p.it, share);
        }
        knob(m, v(0.082, 0.0, 0.007), 0.0215, 0.020, (shade(shell, 0.70), p.it.hot), 0.85);
    });
    mount(m, (0.755, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.010), shade(shell, 1.06), CHROME));
    mount(m, (-0.335, 0.42), |m| eyeball(m, Vec3::ZERO, 0.036, shade(shell, 1.36), shade(shell, 1.9)));
}
