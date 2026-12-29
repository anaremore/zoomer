//! Those that somebody has to drive: one flat box, and dials like old televisions.

use super::{AMBER, CREAM, Colors, EDGE, FRONT, ICE, INK, Place, craft::{key, knob, lid, plate, recess, screen, tell, tuner, vent}, hood, mount, shade, v};
use crate::{art::{Rgb, Shape}, cabins::Make, scene::CHROME, signs::Face};
use bevy::prelude::*;

/// What all three have: the box with both dials and three lamps in it, and a smaller one next to it.
fn boxes(m: &mut Shape, p: &Place, colors: &Colors, lamps: [Rgb; 3]) {
    let shell = p.it.shell;
    p.body(m, colors);
    p.column(m, shade(shell, 0.80), colors.edge);
    hood(m, (-0.222, 0.222), -0.106, [shade(shell, 0.62), shade(shell, 1.32), colors.top]);
    plate(m, v(0.0, -0.186, FRONT), (Vec2::new(0.198, 0.0655), 0.014), 0.0035, 0.001, shade(shell, 0.42));
    p.dials(m);
    for (i, color) in lamps.into_iter().enumerate() {
        tell(m, v(0.0, -0.152 - i as f32 * 0.032, FRONT + 0.0035), 0.0085, color);
    }
    p.hump(m, (0.312, 0.088), -0.150, -0.80, [shade(shell, 0.62), shade(shell, 1.32), colors.top]);
}

pub fn police(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    boxes(m, p, &Colors { top: shade(shell, 1.12), edge: shade(shell, EDGE), band: 0x8C96AD, low: shade(shell, 0.86) }, [0x4FA8F0, AMBER, shade(shell, 0.8)]);
    // Nobody was that fast. Yet.
    screen(m, v(0.314, -0.190, FRONT + 0.0005), (Vec2::new(0.070, 0.0265), 0.005), (0.004, 0.007), shade(shell, 1.32), (Face::Road, "LOCK 199", ICE));
    for (i, color) in [0x4FA8F0, AMBER, CREAM].into_iter().enumerate() {
        key(m, v(0.264 + i as f32 * 0.048, -0.2375, FRONT), (0.038, 0.024), color, None);
    }
    // The radio, and what the lights on the roof do.
    mount(m, (0.393, 0.28), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.130, 0.027), 0.005), 0.007, 0.002, shade(shell, 0.52));
        screen(m, v(-0.022, 0.0, 0.0072), (Vec2::new(0.058, 0.0180), 0.004), (0.002, 0.004), shade(shell, 1.32), (Face::Road, "DISPATCH", ICE));
        for (x, share) in [(-0.104, 0.5), (0.060, 0.2), (0.104, 0.8)] {
            knob(m, v(x, 0.0, 0.007), 0.0150, 0.016, (shade(shell, 1.5), CREAM), share);
        }
    });
    mount(m, (0.393, 0.74), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.130, 0.027), 0.005), 0.007, 0.002, shade(shell, 1.24));
        for i in 0..5 {
            key(m, v(-0.100 + i as f32 * 0.050, 0.0, 0.007), (0.040, 0.032), shade(shell, 0.62), Some([0x4FA8F0, 0x4FA8F0, AMBER, CREAM, CREAM][i]));
        }
    });
    mount(m, (0.765, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.008), shade(shell, 1.06), 0x8C96AD));
    mount(m, (-0.340, 0.42), |m| vent(m, Vec3::ZERO, (Vec2::new(0.056, 0.030), 0.005), 3, shade(shell, 1.32), shade(shell, 1.8)));
}

pub fn taxi(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    boxes(m, p, &Colors { top: shade(shell, 1.10), edge: shade(shell, EDGE), band: INK, low: shade(shell, 0.86) }, [0x4FB878, AMBER, shade(shell, 0.8)]);
    let count = (p.w / 0.032) as i32;
    for i in 0..count {
        m.cube(v(p.middle - p.w * 0.80 + (i as f32 + 0.5) * p.w * 1.6 / count as f32, -0.2815, -0.6475), v(0.026, 0.0165, 0.0050), p.paint);
    }
    // The meter runs, whatever happens.
    screen(m, v(0.314, -0.190, FRONT + 0.0005), (Vec2::new(0.070, 0.0275), 0.006), (0.004, 0.009), AMBER, (Face::Road, "$ 18.00", AMBER));
    for (i, color) in [AMBER, CREAM, 0xC98B5A].into_iter().enumerate() {
        key(m, v(0.264 + i as f32 * 0.048, -0.2375, FRONT), (0.038, 0.024), color, None);
    }
    mount(m, (0.393, 0.30), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.120, 0.028), 0.006), 0.007, 0.002, shade(shell, 1.24));
        tuner(m, v(0.0, 0.0, 0.0072), Vec2::new(0.062, 0.0190), shade(shell, 1.7), CREAM, 0.80);
        for (x, share) in [(-0.090, 0.5), (0.090, 0.2)] {
            knob(m, v(x, 0.0, 0.007), 0.0165, 0.016, (shade(shell, 0.62), CREAM), share);
        }
    });
    mount(m, (0.393, 0.76), |m| {
        recess(m, Vec3::ZERO, (Vec2::new(0.092, 0.012), 0.005), (0.004, 0.005), shade(shell, 1.32), INK);
        for x in [-0.040, 0.044] {
            plate(m, v(x, 0.0, 0.003), (Vec2::new(0.008, 0.016), 0.004), 0.012, 0.003, CREAM);
        }
    });
    // Whose cab this is, for whoever sits here.
    mount(m, (0.735, 0.50), |m| {
        lid(m, Vec3::ZERO, (Vec2::new(0.205, 0.054), 0.010), shade(shell, 1.08), AMBER);
        plate(m, v(-0.120, -0.006, 0.0096), (Vec2::new(0.056, 0.034), 0.005), 0.004, 0.001, CREAM);
        m.cube(v(-0.150, -0.006, 0.0144), v(0.036, 0.046, 0.0016), 0x7FA8C4).cube(v(-0.150, -0.016, 0.0156), v(0.026, 0.022, 0.0016), 0x3A2E50);
        m.sphere(v(-0.150, 0.004, 0.0155), v(0.0085, 0.0100, 0.003), (5, 9), |_, _| 0xC98B5A);
        for i in 0..3 {
            m.cube(v(-0.097, 0.010 - i as f32 * 0.014, 0.0144), v([0.044, 0.030, 0.038][i], 0.005, 0.0016), 0x6E6A86);
        }
    });
    mount(m, (-0.330, 0.42), |m| vent(m, Vec3::ZERO, (Vec2::new(0.052, 0.030), 0.008), 3, shade(shell, 1.32), shade(shell, 1.7)));
}

pub fn sedan(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    let colors = Colors { top: shade(shell, 1.08), edge: shade(shell, EDGE), band: p.it.band.unwrap_or(p.paint), low: shade(shell, 0.88) };
    boxes(m, p, &colors, [0x4FB878, AMBER, shade(shell, 0.8)]);
    if p.cabin.make == Make::Crew {
        // What the camera on the roof sees, or at least that it does.
        screen(m, v(0.312, -0.200, FRONT + 0.0005), (Vec2::new(0.072, 0.0370), 0.006), (0.004, 0.008), shade(shell, 1.32), (Face::Road, "TAKE 9", ICE));
    } else {
        for x in [0.2725, 0.3515] {
            vent(m, v(x, -0.200, FRONT + 0.0005), (Vec2::new(0.0365, 0.0330), 0.008), 4, shade(shell, 1.32), shade(shell, 1.5));
        }
    }
    mount(m, (0.393, 0.30), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.120, 0.030), 0.008), 0.007, 0.002, shade(shell, 0.52));
        screen(m, v(0.0, 0.0075, 0.0072), (Vec2::new(0.060, 0.0150), 0.004), (0.002, 0.004), shade(shell, 1.24), (Face::Road, "FM 104", 0xFFD890));
        for (x, share) in [(-0.090, 0.5), (0.090, 0.3)] {
            knob(m, v(x, 0.0, 0.007), 0.0165, 0.015, (shade(shell, 1.24), CREAM), share);
        }
        for i in 0..4 {
            key(m, v(-0.042 + i as f32 * 0.028, -0.0175, 0.007), (0.022, 0.010), shade(shell, 1.24), None);
        }
    });
    mount(m, (0.393, 0.76), |m| {
        for (i, share) in [0.25, 0.6, 0.4].into_iter().enumerate() {
            knob(m, v(-0.072 + i as f32 * 0.072, 0.0, 0.0), 0.0165, 0.014, (shade(shell, 1.24), CREAM), share);
        }
    });
    mount(m, (0.735, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.205, 0.054), 0.014), if p.cabin.make == Make::Wagon { colors.band } else { shade(shell, 1.02) }, CHROME));
    mount(m, (-0.330, 0.42), |m| vent(m, Vec3::ZERO, (Vec2::new(0.052, 0.030), 0.010), 3, shade(shell, 1.32), shade(shell, 1.5)));
}
