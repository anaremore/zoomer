//! What a golf cart loses when it is wrecked. It has no doors and no steel, so its rubber bumpers come off, and the step
//! under each side.

use bevy::prelude::*;
use sim::Part;

use crate::{
    art::{Facet, Rgb, Shape},
    bodywork::{SEAL, v},
    fleet::{CART_BACK, CART_NOSE},
    scene::{CHROME, DARK},
};

/// Where its two halves are along it.
pub const HALVES: (f32, f32) = (-0.86, 0.68);
/// How far its bumpers stand out, in front and behind.
pub const OUT: (f32, f32) = (0.05, 0.04);
/// The step on the right.
const STEP: (Vec3, Vec3) = (Vec3::new(0.58, 0.33, -0.2), Vec3::new(0.08, 0.06, 0.62));

/// The right half of a bumper, this far out from the metal.
pub fn bumper(m: &mut Shape, part: Part, out: f32, color: Rgb) {
    let mut it = Shape::new();
    if part == Part::Nose {
        CART_NOSE.band(&mut it, (0.30, 0.40), out, |z| z < -0.26, color);
        m.add(&it, Transform::from_xyz(0.0, 0.0, HALVES.0));
    } else {
        CART_BACK.band(&mut it, (0.28, 0.40), out, |z| z > 0.40, color);
        m.add(&it, Transform::from_xyz(0.0, 0.0, HALVES.1));
    }
}

pub fn step(m: &mut Shape) {
    m.cube(STEP.0, STEP.1, CHROME);
}

/// As `albatross::places`.
pub fn places(part: Part) -> Option<[Transform; 3]> {
    let turned = |at: Vec3, about: Vec3, turn: Quat| Transform::from_translation(about + turn * (at - about)).with_rotation(turn);
    Some(match part {
        Part::Nose | Part::Tail => {
            let end = if part == Part::Nose { -1.0 } else { 1.0 };
            let at = v(0.0, 0.35, end * 1.28);
            // It still hangs on one side, and the other is on the road.
            let turn = Quat::from_rotation_y(-0.10) * Quat::from_rotation_z(-end * 0.23);
            let mut hangs = turned(at, v(end * -0.60, 0.35, end * 1.28), turn);
            hangs.translation.z += end * 0.07;
            let lies = Transform::from_xyz(0.0, 0.07, end * 1.50).with_rotation(Quat::from_rotation_y(0.09));
            [Transform::from_translation(at), hangs, lies]
        }
        Part::Left | Part::Right => {
            let side = part.place().0;
            let at = STEP.0 * v(side, 1.0, 1.0);
            let hangs = turned(at, at.with_z(STEP.0.z - STEP.1.z / 2.0), Quat::from_rotation_y(side * 0.16) * Quat::from_rotation_x(0.42));
            let lies = Transform::from_xyz(side * 0.78, 0.04, at.z).with_rotation(Quat::from_rotation_y(side * 0.12));
            [Transform::from_translation(at), hangs, lies]
        }
        _ => return None,
    })
}

/// As `albatross::take_off`.
pub fn take_off(m: &mut Shape, part: Part, bare: Rgb) -> Shape {
    let Some([home, ..]) = places(part) else { return Shape::new() };
    let ends = part.place().0 == 0.0;
    let mut own = Shape::new();
    if ends { bumper(&mut own, part, if part == Part::Nose { OUT.0 } else { OUT.1 }, SEAL) } else { step(&mut own) };
    own.mirrored();
    let own: Vec<Facet> = own.faces().filter(|f| ends || f.at[0].x * part.place().0 > 0.0).collect();
    // On a lifted one whatever is near a wheel is a little further from it, see `tuning::roomy`.
    let same = |a: Vec3, b: Vec3| a.xy().distance_squared(b.xy()) < 1e-7 && (a.z - b.z).abs() < 0.08;
    let is_own = |f: &Facet| own.iter().any(|g| (0..3).all(|k| same(g.at[k], f.at[k])));
    let mut loose = Shape::new();
    for f in m.take(is_own) {
        loose.put(&f);
        if ends {
            // Its other side. The step is closed.
            let in_a_little = (f.at[1] - f.at[0]).cross(f.at[2] - f.at[0]).normalize_or_zero() * -0.006;
            let [a, b, c] = f.at.map(|p| p + in_a_little);
            loose.lit().tri(a, c, b, DARK);
        }
    }
    if ends {
        // What it was on.
        let mut under = Shape::new();
        bumper(&mut under, part, 0.012, bare);
        m.add(under.mirrored(), Transform::IDENTITY);
    }
    let mut it = Shape::new();
    it.add(&loose, Transform::from_translation(-home.translation));
    it
}

/// Where the metal of a side is that gets dents: under the bench. Nothing is ahead of that.
pub fn flank(part: Part) -> Vec3 {
    v(part.place().0 * 0.61, 0.53, 0.30)
}

/// How much of a dent there is room for, 0..1. What is beside the wheels, below the lamps, keeps its shape, or it would go
/// through them.
pub fn room(panel: Part, p: Vec3) -> f32 {
    if panel.place().0 != 0.0 {
        return 1.0;
    }
    let corner = ((p.x.abs() - 0.42) / 0.12).clamp(0.0, 1.0) * ((0.48 - p.y) / 0.10).clamp(0.0, 1.0);
    1.0 - corner * 0.9
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{garage, legends::albatross, shop::Wear, trim};
    use protocol::Tune;
    use sim::CarKind;

    /// Its parts are found by where they are. If somebody moves one of them, nothing would come off, and nobody would be told.
    #[test]
    fn cars_have_what_they_lose() {
        let lifted = Wear::default().tuned(Tune { height: Tune::LIFTED, ..Tune::default() });
        for (kind, wear) in [(CarKind::GolfCart, Wear::default()), (CarKind::GolfCart, lifted), (CarKind::Albatross, Wear::default())] {
            let mut car = trim::loaded(kind, garage::paint(kind), wear);
            for part in Part::PANELS {
                let take_off = if kind == CarKind::GolfCart { take_off } else { albatross::take_off };
                assert!(take_off(&mut car, part, 0).faces().count() >= 12, "{kind:?} has no {part:?} to lose");
            }
        }
    }
}
