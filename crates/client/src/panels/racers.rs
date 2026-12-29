//! Two that were built around one person: an arch in the color of the car, with two dials that stick out of it.

use super::{BRASS, CREAM, Colors, FRONT, ICE, Place, Visor, craft::{arch, knob, plate, raised, tell, turned}, gauges, mount, shade, v};
use crate::{art::{Rgb, Shape}, scene::CHROME, signs::{Face, bolts}};
use bevy::prelude::*;

/// The arch over the dials from the eyes: how high its edge is, that far out of the middle. Where the wall under it
/// is, and where it ends, is what the bodies of these two rise up to.
pub fn crest(x: f32, wide: f32) -> f32 {
    -0.262 + 0.125 * arch(x / wide, 0.7)
}

pub const ARCH: (f32, f32) = (FRONT, -0.88);

/// Half its width. It stays between the sides of the hole in the body, and what rises to it off the number on them.
pub fn across(hole: f32) -> f32 {
    hole - 0.010
}

fn cowl(m: &mut Shape, p: &Place, number: (Face, &str), rim: Rgb) {
    let shell = p.it.shell;
    let wide = across(crate::garage::hollow(p.cabin).map_or(p.w, |h| h.0));
    let visor = Visor { low: -0.262, wall: FRONT, out: 0.008, front: ARCH.1, thick: 0.007, colors: [shade(p.paint, 0.90), p.paint, shade(p.paint, 1.06)] };
    for (from, to) in [(-wide, 0.0), (0.0, wide)] {
        visor.draw(m, (from, to), 14, |x| crest(x, wide));
    }
    // A plate of its own for what is to be read, with its number standing on it.
    plate(m, v(0.0, -0.200, FRONT), (Vec2::new(0.200, 0.052), 0.030), 0.0035, 0.001, shell);
    for gauge in gauges(p.cabin) {
        turned(m, gauge.at - Vec3::Z * 0.10, &[(0.060, 0.0), (0.0685, 0.03), (0.0705, 0.10)], 28, |_| rim);
    }
    p.dials(m);
    tell(m, v(0.0, -0.166, FRONT + 0.0035), 0.0075, p.it.hot);
    raised(m, number.0, number.1, v(0.0, -0.213, FRONT + 0.0035), (0.046, 0.046), rim);
}

/// Little levers in a row, each on its own round plate.
fn levers(m: &mut Shape, ups: &[bool], step: f32, metal: Rgb, tip: Rgb) {
    for (i, up) in ups.iter().enumerate() {
        let x = (i as f32 - (ups.len() - 1) as f32 / 2.0) * step;
        turned(m, v(x, 0.0, 0.0), &[(0.0125, 0.0), (0.0115, 0.005), (0.0070, 0.007), (0.0, 0.007)], 14, |_| metal);
        let y = if *up { 0.015 } else { -0.015 };
        m.rod(v(x, 0.0, 0.004), v(x, y, 0.026), 0.0042, 7, metal).sphere(v(x, y, 0.026), Vec3::splat(0.0062), (5, 8), |_, _| tip);
    }
}

pub(super) fn albatross(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(shell, 1.12), edge: shade(shell, 1.30), band: p.paint, low: shade(shell, 0.90) });
    p.column(m, shade(shell, 0.72), CHROME);
    cowl(m, p, (Face::Stencil, "-3"), CHROME);
    // Riveted like a wing. One of these lets the parachute go.
    for (x, half) in [(-0.330, 0.110), (0.330, 0.110)] {
        mount(m, (x, 0.45), |m| {
            plate(m, Vec3::ZERO, (Vec2::new(half, 0.050), 0.006), 0.005, 0.0015, shade(shell, 1.36));
            bolts(m, Vec3::Z * 0.0052, (half * 2.0 - 0.022, 0.078), 0.0045, CHROME);
            if x < 0.0 {
                levers(m, &[true, true, false], 0.056, CHROME, ICE);
            } else {
                raised(m, Face::Stencil, "CHUTE", v(0.0, 0.015, 0.0050), (0.036, 0.130), shade(shell, 1.9));
                m.rod(v(0.0, -0.018, 0.004), v(0.0, -0.018, 0.022), 0.006, 8, CHROME);
                m.rod(v(-0.030, -0.018, 0.025), v(0.030, -0.018, 0.025), 0.0075, 9, p.it.hot);
            }
        });
    }
}

pub(super) fn bogetta(m: &mut Shape, p: &Place) {
    let shell = p.it.shell;
    p.body(m, &Colors { top: shade(p.paint, 0.86), edge: shade(p.paint, 0.98), band: BRASS, low: shade(shell, 0.94) });
    p.column(m, shade(shell, 0.72), CHROME);
    cowl(m, p, (Face::Deco, "62"), BRASS);
    mount(m, (-0.300, 0.42), |m| levers(m, &[false, true, false], 0.050, CHROME, CREAM));
    mount(m, (0.300, 0.42), |m| {
        knob(m, v(-0.030, 0.0, 0.0), 0.0180, 0.017, (CREAM, shell), 0.4);
        turned(m, v(0.034, 0.0, 0.0), &[(0.017, 0.0), (0.016, 0.006), (0.0, 0.007)], 18, |_| CHROME);
        m.cube(v(0.034, 0.0, 0.020), v(0.005, 0.022, 0.022), BRASS);
    });
}
