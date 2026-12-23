//! What people have in their hands while they repair a car.

use bevy::prelude::*;

use crate::{
    art::{Rgb, Shape},
    scene::{ACCENT, CHROME, DARK},
};

const RED: Rgb = 0xD8433B;
const WOOD: Rgb = 0xC98B5A;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    /// Its jaws are at `WRENCH` over where one holds it.
    Wrench,
    /// Four arms around the axle, which is z.
    Cross,
    Jack,
    /// Carries the car, one meter high before it is made as high as it has to be.
    Post,
    Lever,
    /// Lifts one end of a bike by its axle. It is for the front or the back, and so there is a left one.
    Stand(bool),
    Hammer,
    /// A suction cup that sticks to what is ahead of it, with a grip across.
    Cup,
    /// To lie on, under a car.
    Board,
    /// Holds up a hood, one meter long.
    Prop,
    // And parts of the car itself.
    Worn,
    Spare,
    Piece,
}

pub const WRENCH: f32 = 0.27;
pub const HAMMER: f32 = 0.27;
/// From the middle to where one holds the cross.
pub const ARM: f32 = 0.20;
pub const LEVER: f32 = 0.52;
/// The middle of the pin and of the bar of a stand.
pub const STAND: (Vec3, Vec3) = (Vec3::new(0.0, 0.42, -0.34), Vec3::new(0.0, 0.32, 0.26));
/// From the cup to the grip.
pub const CUP: f32 = 0.15;

/// None for the parts of a car, which look different on each.
pub fn draw(thing: Thing) -> Option<Shape> {
    let mut m = Shape::new();
    let v = Vec3::new;
    m.lit();
    match thing {
        Thing::Wrench => {
            m.cube(v(0.0, 0.08, 0.0), v(0.034, 0.32, 0.018), CHROME);
            m.cube(v(0.0, WRENCH - 0.03, 0.0), v(0.09, 0.04, 0.024), CHROME);
            for side in [-1.0, 1.0] {
                m.cube(v(side * 0.034, WRENCH + 0.012, 0.0), v(0.024, 0.05, 0.024), CHROME);
            }
            m.cube(v(0.0, -0.085, 0.0), v(0.065, 0.045, 0.024), CHROME);
        }
        Thing::Cross => {
            m.rod(v(-ARM - 0.05, 0.0, 0.0), v(ARM + 0.05, 0.0, 0.0), 0.016, 6, CHROME);
            m.rod(v(0.0, -ARM - 0.05, 0.004), v(0.0, ARM + 0.05, 0.004), 0.016, 6, CHROME);
            m.rod(v(0.0, 0.0, -0.09), v(0.0, 0.0, 0.03), 0.027, 8, ACCENT);
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let end = v(x, y, 0.0) * (ARM + 0.05);
                m.rod(end * 0.86, end * 1.08, 0.025, 6, RED);
            }
        }
        // Reaches out from under the car, along -z.
        Thing::Jack => {
            m.cube(v(0.0, 0.075, -0.18), v(0.20, 0.07, 0.56), RED);
            m.cube(v(0.0, 0.13, -0.38), v(0.13, 0.06, 0.13), DARK);
            for (x, z) in [(-1.0, 0.04), (1.0, 0.04), (-1.0, -0.40), (1.0, -0.40)] {
                m.rod(v(x * 0.09, 0.045, z), v(x * 0.135, 0.045, z), 0.045, 8, DARK);
            }
        }
        Thing::Post => {
            m.rod(Vec3::ZERO, Vec3::Y * 0.96, 0.035, 8, CHROME);
            m.rod(Vec3::Y * 0.92, Vec3::Y, 0.07, 8, DARK);
        }
        // Its rollers are at 0. The pin goes into the axle from the side where nobody works, and the bar at
        // the other end is for whoever pushes it down.
        Thing::Stand(left) => {
            let far = if left { 1.0 } else { -1.0 };
            let (pin, bar) = (STAND.0, STAND.1);
            let (foot, knee) = (v(far * 0.21, 0.05, 0.0), v(far * 0.21, pin.y, pin.z));
            m.rod(foot, knee, 0.020, 8, RED);
            m.sphere(knee, Vec3::splat(0.030), (6, 8), |_, _| RED);
            m.rod(knee, v(far * 0.02, pin.y, pin.z), 0.013, 8, CHROME);
            m.rod(v(-0.21, 0.05, 0.0), v(0.21, 0.05, 0.0), 0.018, 8, RED);
            m.rod(foot, v(far * 0.17, bar.y, bar.z), 0.018, 8, RED);
            m.rod(v(-far * 0.17, 0.05, 0.0), v(-far * 0.17, bar.y, bar.z), 0.018, 8, RED);
            m.rod(v(-0.19, bar.y, bar.z), v(0.19, bar.y, bar.z), 0.022, 8, ACCENT);
            for x in [-1.0, 1.0] {
                m.rod(v(x * 0.215, 0.05, 0.0), v(x * 0.255, 0.05, 0.0), 0.05, 10, DARK);
            }
        }
        Thing::Lever => {
            m.rod(Vec3::ZERO, Vec3::Y * (LEVER - 0.1), 0.016, 6, CHROME);
            m.rod(Vec3::Y * (LEVER - 0.12), Vec3::Y * (LEVER + 0.06), 0.026, 6, ACCENT);
        }
        Thing::Hammer => {
            m.rod(Vec3::Y * -0.08, Vec3::Y * HAMMER, 0.017, 6, WOOD);
            m.cube(v(0.0, HAMMER, -0.01), v(0.065, 0.065, 0.15), 0x8B8FA8);
            m.cube(v(0.0, HAMMER, -0.09), v(0.08, 0.08, 0.03), CHROME);
        }
        Thing::Cup => {
            let mut it = Shape::new();
            it.lit();
            it.lathe(Vec3::ZERO, &[(0.0, 0.02), (0.125, 0.0), (0.12, 0.022), (0.05, 0.055), (0.026, 0.07), (0.022, CUP), (0.0, CUP)], 14, |i| {
                if i < 4 { RED } else { WOOD }
            });
            it.rod(v(-0.16, CUP, 0.0), v(0.16, CUP, 0.0), 0.022, 6, WOOD);
            m.add(&it, Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
        }
        Thing::Board => {
            m.cube(v(0.0, 0.095, 0.0), v(0.44, 0.035, 1.0), RED);
            m.cube(v(0.0, 0.13, -0.40), v(0.30, 0.04, 0.16), DARK);
            for (x, z) in [(-1.0, -0.42), (1.0, -0.42), (-1.0, 0.42), (1.0, 0.42)] {
                m.rod(v(x * 0.15, 0.036, z), v(x * 0.19, 0.036, z), 0.036, 8, DARK);
            }
        }
        Thing::Prop => {
            m.rod(Vec3::ZERO, Vec3::Y, 0.012, 5, CHROME);
        }
        Thing::Worn | Thing::Spare | Thing::Piece => return None,
    }
    Some(m)
}
