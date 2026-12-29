//! Steering wheels as their drivers see them. Each faces +z around its own middle.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::CarKind;

use super::{AMBER, BRASS, CREAM, ICE, INK, LIME, WOOD, craft::{DIM, LIGHT, plate, round, turned}, shade, v};
use crate::{
    art::{Rgb, Shape},
    cabins::{Cabin, Make},
    garage,
    scene::CHROME,
};

/// How many spokes there are, and what they are like.
#[derive(Clone, Copy, PartialEq)]
enum Spokes {
    /// Flat metal with holes in it.
    Drilled,
    /// Two that carry a pad, wide in the middle.
    Pad,
    /// Thin ones, with a ring for the horn.
    Ring,
    /// Four plain ones around a large button.
    Cross,
}

struct Style {
    /// The rim, where hands hold it, and the mark that shows which way is up.
    rim: Rgb,
    grip: Rgb,
    mark: Rgb,
    thick: f32,
    spokes: Spokes,
    /// Spokes, and the middle with its button.
    metal: Rgb,
    hub: Rgb,
    badge: Rgb,
}

fn style(cabin: Cabin) -> Style {
    let Some(colors) = cabin.colors() else { return usual(cabin.kind) };
    let shell = colors.shell;
    let it = Style { rim: shade(shell, 0.66), grip: shade(shell, 1.12), metal: shade(shell, 1.12), hub: shade(shell, 0.88), ..usual(cabin.kind) };
    match cabin.make {
        Make::Limousine | Make::Lowrider(_) => Style { rim: CREAM, grip: CREAM, metal: BRASS, ..usual(CarKind::ShotCaller) }.with_hub(shell),
        Make::Stunt => usual(CarKind::Muscle).with_hub(it.rim),
        Make::Cart => usual(cabin.kind).with_hub(shell),
        _ => it,
    }
}

impl Style {
    fn with_hub(self, hub: Rgb) -> Self {
        Self { hub, ..self }
    }
}

fn usual(kind: CarKind) -> Style {
    use Spokes::*;
    let black = 0x231E38;
    let it = |spokes, rim, grip, mark, thick, metal, hub, badge| Style { rim, grip, mark, thick, spokes, metal, hub, badge };
    match kind {
        CarKind::Muscle => it(Drilled, black, 0x34304E, AMBER, 0.0155, CHROME, black, AMBER),
        CarKind::Dogleg => it(Drilled, black, 0x3A3458, LIME, 0.0155, 0x6E6A8E, black, LIME),
        CarKind::Police => it(Pad, 0x20243A, 0x2F3654, 0x8C96AD, 0.0150, 0x3B4468, 0x2A3150, ICE),
        CarKind::Taxi => it(Pad, 0x2A2026, 0x4A3830, AMBER, 0.0145, 0x4A3830, 0x3A2C28, AMBER),
        CarKind::Sedan => it(Pad, 0x2C2840, 0x4A4560, CHROME, 0.0145, 0x4A4560, 0x3A3650, CHROME),
        CarKind::Pickup => it(Cross, 0x2A2224, 0x4A362C, CREAM, 0.0155, 0x3A2C28, 0x4A362C, CHROME),
        CarKind::Van => it(Cross, 0x26323C, 0x3A4A54, CREAM, 0.0150, 0x3A4A54, 0x2C3842, AMBER),
        CarKind::Truck => it(Cross, 0x2A2430, 0x3E3440, AMBER, 0.0165, 0x8E879C, 0x3E3440, AMBER),
        CarKind::Bus => it(Cross, 0x252A3C, 0x343A50, CREAM, 0.0165, 0x343A50, 0x2A3044, CREAM),
        CarKind::GolfCart => it(Ring, 0x24453A, 0x2F7E5E, BRASS, 0.0140, CHROME, 0x24453A, BRASS),
        CarKind::IceCream => it(Ring, 0xF3E2C4, 0xF3E2C4, 0xD9964A, 0.0140, CHROME, 0x6FB49A, CREAM),
        CarKind::Woodie => it(Ring, 0xF0E2C2, 0xF0E2C2, 0x7A4A2C, 0.0140, CHROME, WOOD, CREAM),
        CarKind::ShotCaller => it(Ring, 0xFBEBCF, 0xFBEBCF, BRASS, 0.0130, BRASS, 0x105E4B, BRASS),
        CarKind::Bogetta => it(Drilled, WOOD, WOOD, CREAM, 0.0130, CHROME, 0x1E5A4A, BRASS),
        CarKind::Albatross => it(Pad, 0x1B2444, 0x2E3E72, ICE, 0.0150, 0x8C96AD, 0x22305C, ICE),
        _ => it(Drilled, 0x211C36, 0x3A3256, AMBER, 0.0155, 0x8E879C, 0x2F2848, AMBER),
    }
}

/// The rim, in the color that `color` has for each of its steps. It gets fatter where that is told.
fn hoop(m: &mut Shape, r: f32, thick: impl Fn(f32) -> f32, (from, to): (f32, f32), steps: usize, color: impl Fn(f32) -> Rgb) {
    const SIDES: usize = 8;
    let closed = to - from > TAU - 0.01;
    let angle = |i: usize| from + (to - from) * if closed { i % steps } else { i } as f32 / steps as f32;
    // Around the tube against the clock, so that a row runs along the rim.
    let rows: Vec<Vec<Vec3>> = (0..=SIDES).map(|k| {
        let b = (k % SIDES) as f32 / SIDES as f32 * TAU;
        (0..=steps).map(|i| {
            let (a, t) = (angle(i), thick(angle(i)));
            let out = r + b.cos() * t;
            v(a.cos() * out, a.sin() * out, b.sin() * t)
        }).collect()
    }).collect();
    m.skin(&rows, |_, i| Some(color(from + (to - from) * (i as f32 + 0.5) / steps as f32)));
}

pub fn bare(cabin: impl Into<Cabin>) -> Shape {
    let cabin = cabin.into();
    let r = garage::wheel_radius(cabin.kind);
    let it = style(cabin);
    let mut m = Shape::new();
    m.indoors();
    // Where the hands go, measured from straight up.
    let from_top = |a: f32| (a - FRAC_PI_2 + PI).rem_euclid(TAU) - PI;
    let held = |a: f32| (0.70..1.75).contains(&from_top(a).abs());
    hoop(&mut m, r, |a| it.thick * if held(a) { 1.10 } else { 1.0 }, (0.0, TAU), 36, |a| if held(a) { it.grip } else { it.rim });
    // Shows which way is up: a band around the rim and no block on it, as that is right below the dials.
    hoop(&mut m, r, |_| it.thick * 1.16, (FRAC_PI_2 - 0.085, FRAC_PI_2 + 0.085), 3, |_| it.mark);
    spokes(&mut m, r, &it);
    m
}

/// A flat bar from the hub to the rim, with an edge above and below.
fn spoke(m: &mut Shape, angle: f32, (from, to): (f32, f32), (near, far): (f32, f32), z: (f32, f32), color: Rgb) {
    let mut it = Shape::new();
    it.numbered(m.number());
    let (a, b) = (z.0, z.1);
    let q = |x: f32, y: f32, z: f32| v(x, y, z);
    it.quad(q(from, -near, a), q(to, -far, b), q(to, far, b), q(from, near, a), color);
    it.quad(q(from, near, a), q(to, far, b), q(to, far, b - 0.008), q(from, near, a - 0.008), shade(color, LIGHT));
    it.quad(q(from, -near, a - 0.008), q(to, -far, b - 0.008), q(to, -far, b), q(from, -near, a), shade(color, DIM));
    m.add(&it, Transform::from_rotation(Quat::from_rotation_z(angle)));
}

fn spokes(m: &mut Shape, r: f32, it: &Style) {
    let boss = |m: &mut Shape, r: f32, out: f32, color: Rgb| {
        turned(m, v(0.0, 0.0, -0.03), &[(r * 0.9, 0.0), (r, 0.018), (r, out + 0.018), (r * 0.90, out + 0.028), (r * 0.55, out + 0.032)], 18, |i| if i == 3 { shade(color, LIGHT) } else { color });
        round(m, v(0.0, 0.0, out + 0.0015), r * 0.56, color);
    };
    match it.spokes {
        Spokes::Drilled => {
            for angle in [0.0, PI, -FRAC_PI_2] {
                spoke(m, angle, (0.030, r - 0.004), (0.020, 0.0125), (0.008, 0.002), it.metal);
                for i in 0..3 {
                    let far = 0.070 + i as f32 * 0.027;
                    let (at, z) = (Vec2::from_angle(angle) * far, 0.0085 - (far - 0.03) / (r - 0.034) * 0.006 + 0.0015);
                    round(m, at.extend(z), 0.0078 - i as f32 * 0.0010, INK);
                }
            }
            boss(m, 0.040, 0.012, it.hub);
            turned(m, v(0.0, 0.0, 0.0125), &[(0.021, 0.0), (0.020, 0.004), (0.017, 0.005)], 20, |_| it.badge);
            round(m, v(0.0, 0.0, 0.0172), 0.0172, it.hub);
        }
        Spokes::Pad => {
            for angle in [-0.10, PI + 0.10] {
                spoke(m, angle, (0.040, r - 0.004), (0.026, 0.017), (0.010, 0.001), it.metal);
            }
            spoke(m, -FRAC_PI_2, (0.030, r - 0.004), (0.020, 0.015), (0.006, 0.001), it.metal);
            plate(m, v(0.0, 0.0, -0.014), (Vec2::new(0.070, 0.044), 0.026), 0.034, 0.009, it.hub);
            plate(m, v(0.0, 0.006, 0.0205), (Vec2::new(0.022, 0.010), 0.0098), 0.003, 0.001, it.badge);
        }
        Spokes::Ring => {
            for angle in [0.0, PI, -FRAC_PI_2] {
                spoke(m, angle, (0.024, r - 0.004), (0.0085, 0.0065), (0.008, 0.001), it.metal);
            }
            // Half a ring that honks.
            hoop(m, r * 0.62, |_| 0.0042, (-PI + 0.12, -0.12), 20, |_| it.metal);
            boss(m, 0.034, 0.016, it.hub);
            turned(m, v(0.0, 0.0, 0.0165), &[(0.022, 0.0), (0.020, 0.004), (0.0, 0.007)], 20, |_| it.badge);
        }
        Spokes::Cross => {
            for angle in [0.42, PI - 0.42, -0.42, PI + 0.42] {
                spoke(m, angle, (0.034, r - 0.004), (0.0135, 0.0095), (0.008, 0.001), it.metal);
            }
            boss(m, 0.052, 0.014, it.hub);
            turned(m, v(0.0, 0.0, 0.0145), &[(0.027, 0.0), (0.025, 0.004), (0.0, 0.006)], 22, |_| it.badge);
        }
    }
}
