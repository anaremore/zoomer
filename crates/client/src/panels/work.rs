//! Those that earn their keep: flat, wide and wiped down once a week.

use super::{AMBER, CREAM, Colors, EDGE, FRONT, INK, Place, RUST, craft::{key, knob, lid, plate, recess, screen, tell, tuner, vent}, hood, mount, shade, small_dial, v};
use crate::{art::Shape, scene::CHROME, signs::Face};
use bevy::prelude::*;

pub fn pickup(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    // Painted steel under the pad, as on the outside.
    let steel = shade(p.paint, 0.74);
    p.body(m, &Colors { top: shade(shell, 1.05), edge: shade(shell, EDGE), band: CHROME, low: steel });
    p.column(m, shade(shell, 0.80), CREAM);
    hood(m, (-0.246, 0.293), -0.098, [shade(shell, 0.70), shade(shell, 1.32), shade(shell, 1.05)]);
    p.dials(m);
    for (i, (x, y)) in [(0.125, -0.150), (0.195, -0.150), (0.160, -0.214)].into_iter().enumerate() {
        small_dial(m, v(x, y, FRONT), 0.031, &p.it, [0.7, 0.45, 0.25][i]);
    }
    for (i, color) in [AMBER, CREAM, p.paint, RUST].into_iter().enumerate() {
        key(m, v(0.258, -0.142 - i as f32 * 0.028, FRONT), (0.036, 0.022), color, None);
    }
    // A radio that gets one station.
    mount(m, (0.405, 0.34), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.128, 0.034), 0.010), 0.007, 0.002, shade(shell, 1.36));
        tuner(m, v(0.0, 0.0085, 0.0072), Vec2::new(0.066, 0.0165), CHROME, CREAM, 0.12);
        for (x, share) in [(-0.098, 0.55), (0.098, 0.2)] {
            knob(m, v(x, 0.002, 0.007), 0.0185, 0.018, (shade(shell, 0.80), CREAM), share);
        }
        for i in 0..5 {
            key(m, v(-0.048 + i as f32 * 0.024, -0.021, 0.007), (0.019, 0.010), CREAM, None);
        }
    });
    mount(m, (0.405, 0.80), |m| {
        recess(m, Vec3::ZERO, (Vec2::new(0.100, 0.0115), 0.005), (0.004, 0.005), CHROME, INK);
        for x in [-0.052, 0.030] {
            plate(m, v(x, 0.0, 0.003), (Vec2::new(0.008, 0.016), 0.004), 0.012, 0.003, CREAM);
        }
    });
    mount(m, (0.815, 0.52), |m| {
        lid(m, Vec3::ZERO, (Vec2::new(0.215, 0.054), 0.014), shade(p.paint, 0.82), CHROME);
    });
    mount(m, (-0.345, 0.45), |m| vent(m, Vec3::ZERO, (Vec2::new(0.060, 0.032), 0.008), 3, CHROME, shade(shell, 1.3)));
}

pub fn van(m: &mut Shape, p: &Place) {
    let (shell, band) = (p.it.shell, p.it.band.unwrap_or(p.paint));
    p.body(m, &Colors { top: shade(shell, 1.10), edge: shade(shell, EDGE), band, low: shade(shell, 0.88) });
    p.column(m, shade(shell, 0.80), CREAM);
    hood(m, (-0.246, 0.293), -0.098, [shade(shell, 0.72), shade(shell, 1.32), shade(shell, 1.10)]);
    p.dials(m);
    for (i, (x, y)) in [(0.125, -0.150), (0.195, -0.150), (0.160, -0.214)].into_iter().enumerate() {
        small_dial(m, v(x, y, FRONT), 0.031, &p.it, [0.7, 0.45, 0.25][i]);
    }
    for (i, color) in [AMBER, CREAM, band, CREAM].into_iter().enumerate() {
        key(m, v(0.258, -0.142 - i as f32 * 0.028, FRONT), (0.036, 0.022), color, None);
    }
    mount(m, (0.375, 0.48), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.092, 0.046), 0.012), 0.006, 0.002, shade(shell, 1.24));
        for (x, share) in [(-0.045, 0.3), (0.045, 0.7)] {
            knob(m, v(x, 0.0, 0.006), 0.0235, 0.018, (shade(shell, 0.66), CREAM), share);
        }
    });
    // An open shelf, full of places to go.
    mount(m, (0.790, 0.50), |m| {
        recess(m, Vec3::ZERO, (Vec2::new(0.300, 0.058), 0.014), (0.007, 0.012), shade(shell, 1.24), INK);
        for (x, wide, high, lean, color) in [(-0.225, 0.090, 0.066, 0.05, CREAM), (-0.130, 0.080, 0.058, -0.04, 0xC98B5A), (-0.040, 0.085, 0.070, 0.0, 0x4F9A8C)] {
            let mut map = Shape::new();
            map.indoors();
            for k in 0..3 {
                map.cube(v((k as f32 - 1.0) * wide / 3.0, 0.0, 0.004 + (k % 2) as f32 * 0.003), v(wide / 3.0, high, 0.003), shade(color, [1.0, 0.88, 1.0][k]));
            }
            m.add(&map, Transform::from_xyz(x, -0.050 + high / 2.0, 0.0).with_rotation(Quat::from_rotation_z(lean)));
        }
        plate(m, v(0.0, -0.040, 0.006), (Vec2::new(0.292, 0.010), 0.004), 0.010, 0.003, shade(shell, 1.24));
    });
    mount(m, (-0.345, 0.45), |m| vent(m, Vec3::ZERO, (Vec2::new(0.060, 0.032), 0.012), 3, shade(shell, 1.32), shade(shell, 1.6)));
}

pub fn truck(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.08), edge: shade(shell, EDGE), band: p.it.band.unwrap_or(CHROME), low: shade(shell, 0.86) });
    p.column(m, shade(shell, 0.80), CHROME);
    hood(m, (-0.246, 0.293), -0.098, [shade(shell, 0.62), shade(shell, 1.36), shade(shell, 1.08)]);
    p.dials(m);
    for (i, (x, y)) in [(0.125, -0.150), (0.195, -0.150), (0.125, -0.216), (0.195, -0.216)].into_iter().enumerate() {
        small_dial(m, v(x, y, FRONT), 0.030, &p.it, [0.7, 0.45, 0.25, 0.6][i]);
    }
    for (i, color) in [AMBER, CREAM, CREAM, RUST].into_iter().enumerate() {
        key(m, v(0.258, -0.142 - i as f32 * 0.028, FRONT), (0.036, 0.022), color, None);
    }
    // Everything on a big one has a switch of its own.
    mount(m, (0.415, 0.28), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.140, 0.026), 0.006), 0.006, 0.002, shade(shell, 1.30));
        for i in 0..5 {
            let on = [AMBER, CREAM, CREAM, AMBER, CREAM][i];
            key(m, v(-0.104 + i as f32 * 0.052, 0.0, 0.006), (0.036, 0.034), shade(shell, 0.62), Some(on));
        }
    });
    mount(m, (0.415, 0.74), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.140, 0.028), 0.006), 0.006, 0.002, INK);
        screen(m, v(-0.034, 0.0, 0.0062), (Vec2::new(0.056, 0.0185), 0.004), (0.002, 0.004), shade(shell, 1.5), (Face::Road, "CB 19", AMBER));
        for (x, share) in [(0.052, 0.4), (0.104, 0.75)] {
            knob(m, v(x, 0.0, 0.006), 0.0165, 0.016, (shade(shell, 1.5), CREAM), share);
        }
    });
    mount(m, (0.905, 0.50), |m| lid(m, Vec3::ZERO, (Vec2::new(0.250, 0.056), 0.010), shade(shell, 1.10), CHROME));
    mount(m, (-0.355, 0.45), |m| vent(m, Vec3::ZERO, (Vec2::new(0.066, 0.034), 0.006), 3, CHROME, shade(shell, 1.7)));
}

pub fn bus(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.12), edge: shade(shell, EDGE), band: p.paint, low: shade(shell, 0.88) });
    p.column(m, shade(shell, 0.80), CREAM);
    hood(m, (-0.246, 0.293), -0.098, [shade(shell, 0.72), shade(shell, 1.32), shade(shell, 1.12)]);
    p.dials(m);
    for (i, (x, y)) in [(0.125, -0.150), (0.195, -0.150), (0.160, -0.214)].into_iter().enumerate() {
        small_dial(m, v(x, y, FRONT), 0.031, &p.it, [0.7, 0.45, 0.25][i]);
    }
    for i in 0..4 {
        key(m, v(0.258, -0.142 - i as f32 * 0.028, FRONT), (0.036, 0.022), if i == 0 { p.paint } else { CREAM }, None);
    }
    // One switch for each door. It has two.
    mount(m, (0.400, 0.40), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.120, 0.038), 0.008), 0.006, 0.002, shade(shell, 1.26));
        for (x, up) in [(-0.066, 1.0f32), (0.0, -1.0)] {
            plate(m, v(x, 0.0, 0.006), (Vec2::new(0.022, 0.026), 0.006), 0.004, 0.001, INK);
            m.rod(v(x, 0.0, 0.008), v(x, up * 0.016, 0.030), 0.006, 8, CHROME).sphere(v(x, up * 0.016, 0.030), Vec3::splat(0.0095), (6, 9), |_, _| p.paint);
        }
        tell(m, v(0.064, 0.0, 0.006), 0.012, p.paint);
    });
    // Whoever stands beside the driver needs something to hold on to.
    mount(m, (0.960, 0.45), |m| {
        plate(m, Vec3::ZERO, (Vec2::new(0.340, 0.056), 0.010), 0.006, 0.002, shade(shell, 1.06));
        for x in [-0.27, 0.27] {
            m.rod(v(x, 0.010, 0.004), v(x, 0.010, 0.048), 0.011, 9, CHROME);
        }
        m.rod(v(-0.30, 0.010, 0.050), v(0.30, 0.010, 0.050), 0.0135, 10, CHROME);
        for x in [-0.30, 0.30] {
            m.sphere(v(x, 0.010, 0.050), Vec3::splat(0.0136), (6, 10), |_, _| CHROME);
        }
    });
    mount(m, (-0.355, 0.45), |m| vent(m, Vec3::ZERO, (Vec2::new(0.066, 0.034), 0.006), 3, shade(shell, 1.32), shade(shell, 1.7)));
}
