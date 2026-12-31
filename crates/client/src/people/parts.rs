//! Every part a character can wear, one table for each slot. Only add new parts at the
//! end of a table, because their place in it is what is sent to other players.
//!
//! A shape is a function that draws onto the limbs of a `Kit`. Limbs hang down from
//! their joint, and -z is forward. The head is drawn at normal size: chin at y = 0.05,
//! eyes at 0.225, top at 0.37, with a radius of about 0.13.

use bevy::prelude::*;

use super::{
    Character, Slot, cast, clothes, fine::{self, Shows}, glasses::{self, Living}, hats, heads::{self, Build, Eyes}, mask, moves, woolly,
    rig::{
        ARMS, Frame, JOINTS, Joint, LEGS, Pose, aeroplane, bow, chicken, fist_pump, guitar, moonwalk, robot,
        slow_clap, sprinkler,
    },
};
use crate::art::{Rgb, Shape, scatter};

#[derive(Clone, Copy)]
pub struct Part {
    /// As written in the settings file. Never change these.
    pub key: &'static str,
    pub name: &'static str,
    /// Its usual colors, by name. An empty name means it has no such color.
    pub paints: [&'static str; 2],
    pub cover: Cover,
    /// Which color the sleeves are, for tops.
    pub sleeve: usize,
    pub make: Make,
    /// Pieces that move by themselves.
    pub living: Option<&'static Living>,
    /// A dance that brings its own floor.
    pub floor: bool,
    /// Never on somebody made up, only on whoever picks it.
    pub own: bool,
}

/// What a part hides of the driver: the forearms for a top, the hands for gloves, and
/// the top of the hair for a hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Nothing,
    /// Only the left hand.
    Left,
    All,
}

#[derive(Clone, Copy)]
pub enum Make {
    Build(Frame),
    /// Gets both colors.
    Draw(fn(&mut Kit, Rgb, Rgb)),
    Move(fn(f32) -> Pose),
    Shape(&'static Build),
    Eyes(&'static Eyes),
}

impl Part {
    pub fn colors(&self, slot: Slot) -> [u8; 2] {
        let find = |name| slot.palette().iter().position(|c| c.0 == name).unwrap_or(0) as u8;
        self.paints.map(find)
    }

    /// How many colors there are to choose.
    pub fn color_count(&self) -> usize {
        self.paints.iter().filter(|p| !p.is_empty()).count()
    }

    const fn covers(mut self, cover: Cover) -> Self {
        self.cover = cover;
        self
    }

    const fn lit_up(mut self) -> Self {
        self.floor = true;
        self
    }

    const fn picked(mut self) -> Self {
        self.own = true;
        self
    }

    const fn alive(mut self, living: &'static Living) -> Self {
        self.living = Some(living);
        self
    }

    const fn sleeves(mut self, color: usize) -> Self {
        self.sleeve = color;
        self
    }
}

const fn part(
    key: &'static str,
    name: &'static str,
    paints: [&'static str; 2],
    make: fn(&mut Kit, Rgb, Rgb),
) -> Part {
    Part { key, name, paints, cover: Cover::Nothing, sleeve: 0, make: Make::Draw(make), living: None, floor: false, own: false }
}

const fn body(key: &'static str, name: &'static str, frame: Frame) -> Part {
    let make = Make::Build(frame);
    Part { key, name, paints: ["", ""], cover: Cover::Nothing, sleeve: 0, make, living: None, floor: false, own: false }
}

const fn dance(key: &'static str, name: &'static str, pose: fn(f32) -> Pose) -> Part {
    let make = Make::Move(pose);
    Part { key, name, paints: ["", ""], cover: Cover::Nothing, sleeve: 0, make, living: None, floor: false, own: false }
}

const fn shape(key: &'static str, name: &'static str, build: &'static Build) -> Part {
    let make = Make::Shape(build);
    Part { key, name, paints: ["", ""], cover: Cover::Nothing, sleeve: 0, make, living: None, floor: false, own: false }
}

const fn eyes(key: &'static str, name: &'static str, eyes: &'static Eyes) -> Part {
    let make = Make::Eyes(eyes);
    Part { key, name, paints: ["brown", ""], cover: Cover::Nothing, sleeve: 0, make, living: None, floor: false, own: false }
}

// ------------------------------------------------------------------ Tables

pub fn table(slot: Slot) -> &'static [Part] {
    match slot {
        Slot::Body => &BODIES,
        Slot::Skin => &SKINS,
        Slot::Hair => &HAIR,
        Slot::Face => &FACES,
        Slot::Hat => &HATS,
        Slot::Glasses => &GLASSES,
        Slot::Top => &TOPS,
        Slot::Bottoms => &BOTTOMS,
        Slot::Shoes => &SHOES,
        Slot::Gloves => &GLOVES,
        Slot::Celebration => &CELEBRATIONS,
        Slot::Shape => &SHAPES,
        Slot::Eyes => &EYES,
    }
}

pub(crate) const REGULAR: Frame = Frame {
    thigh: 0.40,
    shin: 0.38,
    torso: 0.52,
    shoulders: 0.235,
    chest: (0.20, 0.135),
    waist: (0.165, 0.125),
    arm: 0.28,
    forearm: 0.25,
    arm_radius: 0.05,
    leg_radius: 0.078,
    head: 1.15,
};

static BODIES: [Part; 6] = [
    body("regular", "Regular", REGULAR),
    body("tall", "Tall", Frame {
        thigh: 0.48,
        shin: 0.46,
        torso: 0.55,
        shoulders: 0.225,
        chest: (0.185, 0.125),
        waist: (0.15, 0.115),
        arm: 0.32,
        forearm: 0.29,
        arm_radius: 0.045,
        leg_radius: 0.07,
        ..REGULAR
    }),
    body("broad", "Broad", Frame {
        torso: 0.56,
        shoulders: 0.31,
        chest: (0.265, 0.17),
        waist: (0.20, 0.145),
        arm_radius: 0.066,
        leg_radius: 0.09,
        ..REGULAR
    }),
    body("round", "Round", Frame {
        thigh: 0.35,
        shin: 0.34,
        shoulders: 0.255,
        chest: (0.225, 0.18),
        waist: (0.275, 0.255),
        arm_radius: 0.057,
        leg_radius: 0.092,
        head: 1.2,
        ..REGULAR
    }),
    body("compact", "Compact", Frame {
        thigh: 0.29,
        shin: 0.28,
        torso: 0.44,
        shoulders: 0.21,
        chest: (0.18, 0.13),
        waist: (0.16, 0.125),
        arm: 0.23,
        forearm: 0.21,
        head: 1.22,
        ..REGULAR
    }),
    body("lanky", "Lanky", woolly::BUILD).picked(),
];

static SHAPES: [Part; 7] = [
    shape("round", "Round", &heads::ROUND),
    shape("square", "Square", &heads::SQUARE),
    shape("long", "Long", &heads::LONG),
    shape("heart", "Heart", &heads::HEART),
    shape("jaw", "Heavy jaw", &heads::JAW),
    shape("weathered", "Weathered", &heads::WEATHERED),
    shape("soft", "Soft", &heads::SOFT).picked(),
];

static EYES: [Part; 6] = [
    eyes("easy", "Easygoing", &heads::EASY),
    eyes("awake", "Wide awake", &heads::AWAKE),
    eyes("sleepy", "Sleepy", &heads::SLEEPY),
    eyes("squint", "Squinting", &heads::SQUINT),
    eyes("smiling", "Smiling", &heads::SMILING),
    eyes("lashes", "Long lashes", &heads::LASHES),
];

static SKINS: [Part; 5] = [
    part("plain", "Plain", ["copper", ""], |_, _, _| {}),
    part("freckles", "Freckles", ["peach", ""], |kit, skin, _| {
        let spot = if kit.fine { mix(skin, 0xA8502E, 0.55) } else { dim(skin, 0.68) };
        for side in [-1.0, 1.0] {
            for (x, y) in [(0.03, 0.19), (0.055, 0.2), (0.075, 0.185), (0.06, 0.172), (0.04, 0.165)] {
                kit.on_face(side * x, y, (0.011, 0.011), spot);
            }
        }
    }),
    part("rosy", "Rosy cheeks", ["porcelain", ""], |kit, skin, _| {
        if kit.fine {
            return heads::rosy(kit, mix(skin, 0xE07A55, 0.42));
        }
        for side in [-1.0, 1.0] {
            kit.on_face(side * 0.072, 0.178, (0.042, 0.03), mix(skin, 0xE07A55, 0.55));
        }
    }),
    part("sun_cream", "Sun cream", ["chestnut", ""], |kit, _, _| {
        if kit.fine {
            return heads::cream(kit, WHITE);
        }
        kit.on_face(0.0, 0.196, (0.15, 0.022), WHITE);
        kit.head().cube(v(0.0, 0.196, -0.158), v(0.04, 0.03, 0.035), WHITE);
    }),
    // A material: `woolly::bare` sews every shape of face and all eyes out of it.
    part("felt", "Felt", ["peach", ""], |_, _, _| {}).picked(),
];

static HAIR: [Part; 17] = [
    part("short", "Short", ["brown", ""], |kit, color, _| {
        if kit.near() {
            return heads::short(kit, color);
        }
        kit.hair_cap(color);
        kit.hair_back(0.13, color);
    }),
    part("bald", "Bald", ["ink", ""], |_, _, _| {}),
    part("horseshoe", "Horseshoe", ["silver", ""], |kit, color, _| {
        if kit.near() {
            return heads::horseshoe(kit, color);
        }
        kit.hair_back(0.14, color);
    }),
    part("curls", "Big curls", ["ink", ""], |kit, color, _| {
        if kit.near() {
            return heads::curls(kit, color);
        }
        kit.hair_cap(color);
        let (tucked, low) = (kit.tucked, kit.low);
        let m = kit.head();
        for i in 0..18 {
            // Around the back and sides, in three rows.
            let (row, turn) = (i / 6, (i % 6) as f32 / 5.0 * 3.9 - 0.38);
            if tucked && row == 2 || low && row == 1 {
                continue;
            }
            if low {
                // They come out from under it.
                let at = v(turn.cos() * 0.112, 0.155 - turn.sin() * 0.045, turn.sin() * 0.118 + 0.01);
                m.sphere(at, Vec3::splat(0.054), (4, 6), |_, _| color);
                continue;
            }
            let out = [0.13, 0.145, 0.1][row];
            let at = v(turn.cos() * out, 0.17 + row as f32 * 0.095, turn.sin() * out + 0.01);
            m.sphere(at, Vec3::splat(0.066), (4, 6), |_, _| color);
        }
    }),
    part("ponytail", "Ponytail", ["rust", ""], |kit, color, _| {
        if kit.near() {
            return heads::ponytail(kit, color);
        }
        kit.hair_cap(color);
        kit.hair_back(0.13, color);
        let mut tail = [(-0.08, 0.012, 0.012, 0.2), (0.02, 0.045, 0.04, 0.215), (0.17, 0.05, 0.045, 0.2), (0.26, 0.02, 0.03, 0.15)];
        if kit.low {
            tail = [(-0.12, 0.012, 0.012, 0.165), (-0.04, 0.042, 0.036, 0.175), (0.08, 0.046, 0.038, 0.160), (0.15, 0.02, 0.03, 0.125)];
        }
        if kit.seated {
            tail = tail.map(|(y, wide, thick, z)| (y, wide, thick * 0.7, z - 0.05));
        }
        loft(kit.head(), &tail, 7, |_, _| color);
    }),
    part("mullet", "Mullet", ["blond", ""], |kit, color, _| {
        if kit.near() {
            return heads::mullet(kit, color);
        }
        kit.hair_cap(color);
        kit.hair_back(0.13, color);
        let back = [(-0.06, 0.09, 0.025, 0.115), (0.05, 0.115, 0.05, 0.1), (0.17, 0.125, 0.07, 0.075)];
        loft(kit.head(), &back, 10, |_, _| color);
    }),
    part("nape", "Curls in the neck", ["brown", ""], woolly::nape).picked(),
    part("flat_top", "Flat top", ["ink", ""], |kit, color, _| heads::flat_top(kit, color)).picked(),
    part("afro", "Afro", ["ink", ""], |kit, color, _| heads::afro(kit, color)).picked(),
    part("braids", "Braids", ["ink", ""], |kit, color, _| heads::braids(kit, color)).picked(),
    part("bun", "Bun", ["brown", ""], |kit, color, _| heads::bun(kit, color)).picked(),
    part("side_part", "Side part", ["brown", ""], |kit, color, _| heads::side_part(kit, color)).picked(),
    part("shaggy", "Surfer hair", ["blond", ""], |kit, color, _| heads::shaggy(kit, color)).picked(),
    part("pompadour", "Pompadour", ["ink", ""], |kit, color, _| heads::pompadour(kit, color)).picked(),
    part("bob", "Bob", ["ink", ""], |kit, color, _| heads::bob(kit, color)).picked(),
    part("waves", "Long waves", ["rust", ""], |kit, color, _| heads::waves(kit, color)).picked(),
    part("mohawk", "Mohawk", ["lime", ""], |kit, color, _| heads::mohawk(kit, color)).picked(),
];

static FACES: [Part; 6] = [
    part("clean", "Clean shaven", ["", ""], |_, _, _| {}),
    part("moustache", "Moustache", ["brown", ""], |kit, color, _| {
        if kit.near() {
            return kit.grown(heads::moustache, color);
        }
        for side in [-1.0, 1.0] {
            let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
            let m = kit.head();
            slab(m, side, [p(0.0, 0.142, -0.158), p(0.062, 0.122, -0.138), p(0.058, 0.15, -0.14), p(0.0, 0.172, -0.158)], color);
        }
    }),
    part("handlebar", "Handlebar", ["brown", ""], |kit, color, _| {
        if kit.near() {
            return kit.grown(heads::handlebar, color);
        }
        for side in [-1.0, 1.0] {
            let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
            let m = kit.head();
            slab(m, side, [p(0.0, 0.138, -0.158), p(0.075, 0.13, -0.135), p(0.075, 0.153, -0.135), p(0.0, 0.17, -0.158)], color);
            slab(m, side, [p(0.07, 0.13, -0.136), p(0.112, 0.17, -0.13), p(0.098, 0.183, -0.13), p(0.06, 0.153, -0.138)], color);
        }
    }),
    part("beard", "Full beard", ["brown", ""], |kit, color, _| {
        if kit.near() {
            return kit.grown(heads::beard, color);
        }
        let m = kit.head();
        let rings = [(0.01, 0.045, 0.045, -0.05), (0.05, 0.095, 0.105, -0.03), (0.11, 0.13, 0.133, -0.02), (0.165, 0.132, 0.128, -0.018)];
        loft(m, &rings, 10, |_, _| color);
        m.cube(v(0.0, 0.163, -0.146), v(0.13, 0.024, 0.03), color);
        // The mouth, on top of it.
        m.cube(v(0.0, 0.132, -0.15), v(0.05, 0.012, 0.012), 0x4A2430);
    }),
    part("scowl", "Scowl", ["brown", ""], |kit, color, _| {
        if kit.near() {
            return kit.grown(heads::scowl, color);
        }
        for side in [-1.0, 1.0] {
            let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
            slab(kit.head(), side, [p(0.012, 0.243, -0.153), p(0.088, 0.272, -0.133), p(0.086, 0.297, -0.133), p(0.012, 0.268, -0.153)], color);
        }
    }),
    part("curly", "Curly beard", ["brown", "silver"], woolly::beard).picked(),
];

static HATS: [Part; 14] = [
    part("none", "None", ["", ""], |_, _, _| {}),
    part("visor", "Golf visor", ["cream", "teal"], |kit, color, trim| {
        if kit.near() {
            return hats::visor(kit, color, trim);
        }
        let m = kit.head();
        loft(m, &[(0.27, 0.146, 0.156, 0.0), (0.325, 0.141, 0.151, 0.0)], 14, |_, _| color);
        loft(m, &[(0.283, 0.149, 0.159, 0.0), (0.298, 0.148, 0.158, 0.0)], 14, |_, _| trim);
        kit.brim(0.270, 0.27, color);
    }),
    part("bucket", "Bucket hat", ["amber", "teal"], |kit, color, trim| {
        if kit.near() {
            return hats::bucket(kit, color, trim);
        }
        let m = kit.head();
        loft(m, &[(0.245, 0.215, 0.225, 0.0), (0.29, 0.147, 0.157, 0.0)], 14, |_, _| color);
        loft(m, &[(0.29, 0.147, 0.157, 0.0), (0.32, 0.144, 0.153, 0.0)], 14, |_, _| trim);
        loft(m, &[(0.32, 0.142, 0.151, 0.0), (0.41, 0.115, 0.125, 0.0)], 14, |_, _| color);
    })
    .covers(Cover::All),
    part("hard_hat", "Hard hat", ["amber", "cream"], |kit, color, badge| {
        if kit.near() {
            return hats::hard_hat(kit, color, badge);
        }
        let m = kit.head();
        let dome = [(0.275, 0.158, 0.17, 0.0), (0.34, 0.15, 0.162, 0.0), (0.395, 0.115, 0.125, 0.0), (0.425, 0.055, 0.06, 0.0)];
        loft(m, &dome, 14, |_, _| color);
        loft(m, &[(0.262, 0.175, 0.19, 0.0), (0.28, 0.172, 0.187, 0.0)], 14, |_, _| color);
        kit.brim(0.264, 0.25, color);
        let m = kit.head();
        m.block((0.33, 0.44), (0.022, -0.158, 0.158), (0.018, -0.07, 0.07), color);
        m.cube(v(0.0, 0.318, -0.166), v(0.06, 0.045, 0.02), badge);
    })
    .covers(Cover::All),
    part("crown", "Crown", ["amber", "teal"], |kit, color, jewel| {
        if kit.near() {
            return fine::crown(kit, color, jewel);
        }
        let m = kit.head();
        loft(m, &[(0.315, 0.142, 0.15, 0.0), (0.375, 0.152, 0.16, 0.0)], 14, |_, _| color);
        for i in 0..7 {
            let a = i as f32 / 7.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
            let at = v(a.cos() * 0.128, 0.365, -a.sin() * 0.136);
            m.column(at, 0.095, (0.034, 0.008), 4, color);
            m.sphere(at + Vec3::Y * 0.1, Vec3::splat(0.017), (4, 5), |_, _| WHITE);
            m.cube(v(a.cos() * 0.147, 0.345, -a.sin() * 0.155), Vec3::splat(0.026), jewel);
        }
    }),
    part("paper", "Ice cream hat", ["cream", "mint"], |kit, color, stripe| {
        if kit.near() {
            // Folded flat at the top.
            let folded = [(0.283, 0.150, 0.172, -0.004), (0.303, 0.147, 0.176, -0.004), (0.338, 0.126, 0.184, -0.004), (0.410, 0.026, 0.192, -0.004)];
            return loft(kit.head(), &folded, 16, |row, _| if row == 1 { stripe } else { color });
        }
        let m = kit.head();
        m.block((0.285, 0.41), (0.142, -0.175, 0.165), (0.035, -0.2, 0.19), color);
        m.block((0.305, 0.335), (0.138, -0.186, 0.176), (0.112, -0.192, 0.182), stripe);
    })
    .covers(Cover::All),
    part("flat_cap", "Flat cap", ["olive", "brown"], |kit, color, button| {
        if kit.near() {
            return hats::flat_cap(kit, color, button);
        }
        let m = kit.head();
        let top = [(0.278, 0.142, 0.155, 0.0), (0.325, 0.172, 0.19, -0.012), (0.380, 0.13, 0.145, 0.0)];
        loft(m, &top, 12, |_, _| color);
        kit.brim(0.276, 0.225, dim(color, 0.85));
        let m = kit.head();
        m.sphere(v(0.0, 0.384, 0.0), v(0.02, 0.012, 0.02), (4, 6), |_, _| button);
    })
    .covers(Cover::All),
    // From the shop, like everything else that `shop::ITEMS` names.
    part("top_hat", "Top hat", ["ink", "plum"], |kit, color, band| {
        if kit.near() {
            return hats::top_hat(kit, color, band);
        }
        let m = kit.head();
        loft(m, &[(0.283, 0.225, 0.24, 0.0), (0.298, 0.23, 0.245, 0.0)], 16, |_, _| color);
        loft(m, &[(0.29, 0.138, 0.148, 0.0), (0.355, 0.137, 0.147, 0.0)], 14, |_, _| band);
        loft(m, &[(0.355, 0.134, 0.144, 0.0), (0.60, 0.156, 0.166, 0.0)], 14, |_, _| color);
    })
    .covers(Cover::All),
    part("propeller", "Propeller cap", ["teal", "amber"], |kit, a, b| {
        if kit.near() {
            return hats::propeller(kit, a, b);
        }
        let m = kit.head();
        let dome = [(0.278, 0.146, 0.158, 0.0), (0.33, 0.141, 0.152, 0.0), (0.385, 0.105, 0.113, 0.0), (0.41, 0.045, 0.05, 0.0)];
        loft(m, &dome, 14, |_, side| if side / 2 % 2 == 0 { a } else { b });
        kit.brim(0.278, 0.245, a);
        let m = kit.head();
        m.column(v(0.0, 0.405, 0.0), 0.045, (0.012, 0.012), 6, WHITE);
        m.block_at(0.095, (0.447, 0.459), (0.085, -0.03, 0.012), (0.085, -0.022, 0.02), b);
        m.block_at(-0.095, (0.447, 0.459), (0.085, -0.012, 0.03), (0.085, -0.02, 0.022), a);
        m.sphere(v(0.0, 0.46, 0.0), Vec3::splat(0.02), (4, 6), |_, _| WHITE);
    })
    .covers(Cover::All),
    part("cone", "Traffic cone", ["orange", "cream"], |kit, color, band| {
        if kit.near() {
            return hats::cone(kit, color, band);
        }
        let m = kit.head();
        m.block((0.285, 0.31), (0.19, -0.19, 0.19), (0.18, -0.18, 0.18), dim(color, 0.8));
        let r = |y: f32| 0.15 - (y - 0.31) * 0.34;
        for (low, high, stripe) in [(0.31, 0.41, false), (0.41, 0.50, true), (0.50, 0.57, false), (0.57, 0.63, true), (0.63, 0.69, false)] {
            loft(m, &[(low, r(low), r(low), 0.0), (high, r(high), r(high), 0.0)], 14, |_, _| if stripe { band } else { color });
        }
    })
    .covers(Cover::All),
    part("green", "Hole in one", ["lime", "orange"], |kit, grass, flag| {
        if kit.near() {
            return hats::green(kit, grass, flag);
        }
        let m = kit.head();
        loft(m, &[(0.29, 0.15, 0.16, 0.0), (0.35, 0.20, 0.21, 0.0), (0.385, 0.235, 0.25, 0.0)], 16, |row, _| if row == 0 { 0x6B4A3A } else { dim(grass, 0.75) });
        loft(m, &[(0.385, 0.235, 0.25, 0.0), (0.40, 0.225, 0.24, 0.0)], 16, |_, _| grass);
        loft(m, &[(0.399, 0.036, 0.036, 0.05), (0.404, 0.034, 0.034, 0.05)], 10, |_, _| 0x241D3A);
        m.column(v(0.0, 0.40, 0.05), 0.33, (0.007, 0.007), 5, WHITE);
        for (a, b) in [(0.0, 0.004), (0.004, 0.0)] {
            // Both sides of the flag.
            let p = [v(0.0, 0.725, 0.05 + a), v(0.0, 0.625, 0.05 + a), v(0.15, 0.675, 0.05 + a)];
            if a > b { m.tri(p[0], p[1], p[2], flag) } else { m.tri(p[1], p[0], p[2], flag) };
        }
        m.sphere(v(0.10, 0.422, -0.09), Vec3::splat(0.024), (5, 7), |_, _| WHITE);
    })
    .covers(Cover::All),
    part("beanie", "Beanie", ["moss", ""], woolly::beanie).covers(Cover::All).picked(),
    part("peaked", "Peaked cap", ["navy", "amber"], |kit, color, gold| {
        if kit.near() {
            return hats::peaked(kit, color, gold);
        }
        let m = kit.head();
        loft(m, &[(0.272, 0.146, 0.157, 0.0), (0.314, 0.146, 0.157, 0.0)], 14, |_, _| dim(color, 0.62));
        let top = [(0.312, 0.146, 0.157, 0.0), (0.352, 0.186, 0.182, 0.008), (0.376, 0.150, 0.150, 0.008)];
        loft(m, &top, 14, |_, _| color);
        kit.brim(0.270, 0.235, 0x241D3A);
        kit.head().cube(v(0.0, 0.330, -0.170), v(0.036, 0.046, 0.014), gold);
    })
    .covers(Cover::All),
    part("ski_mask", "Ski mask", ["black", ""], mask::ski_mask).covers(Cover::All).picked(),
];

static GLASSES: [Part; 18] = [
    part("none", "None", ["", ""], |_, _, _| {}),
    part("sunglasses", "Sunglasses", ["ink", "teal"], |kit, frame, lens| {
        if kit.near() {
            return glasses::near_sunglasses(kit, frame, lens);
        }
        for side in [-1.0, 1.0] {
            let m = kit.head();
            m.cube(v(side * 0.05, 0.224, -0.148), v(0.088, 0.062, 0.02), frame);
            m.glowing().cube(v(side * 0.05, 0.222, -0.157), v(0.07, 0.044, 0.008), lens).lit();
        }
        kit.temples(frame);
    }),
    part("aviators", "Aviators", ["ink", "amber"], |kit, lens, frame| {
        if kit.near() {
            return glasses::near_aviators(kit, lens, frame);
        }
        for side in [-1.0, 1.0] {
            let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
            let m = kit.head();
            let drop = |x: f32, y: f32| [p(0.012 - x / 2.0, 0.21 - y, -0.158), p(0.075 + x, 0.18 - y, -0.142), p(0.098 + x, 0.25 + y, -0.13), p(0.01 - x / 2.0, 0.25 + y, -0.158)];
            slab(m, side, drop(0.004, 0.007), frame);
            m.glowing();
            slab(m, side, drop(-0.006, -0.003).map(|q| q - Vec3::Z * 0.008), lens);
            m.lit();
        }
        kit.temples(frame);
    }),
    part("round", "Round glasses", ["black", ""], |kit, frame, _| {
        if kit.near() {
            return glasses::near_round(kit, frame, 0);
        }
        for side in [-1.0, 1.0] {
            kit.head().ring(v(side * 0.052, 0.224, -0.152), 0.036, 0.0065, frame);
        }
        kit.temples(frame);
    }),
    part("eye_patch", "Eye patch", ["black", ""], |kit, color, _| {
        if kit.near() {
            return glasses::near_eye_patch(kit, color, 0);
        }
        let r = kit.strap(0.1352);
        let m = kit.head();
        m.cube(v(-0.05, 0.224, -0.142), v(0.066, 0.063, 0.03), color);
        loft(m, &[(0.243, r, r + 0.015, 0.0), (0.256, r, r + 0.015, 0.0)], 14, |_, _| color);
    }),
    part("goggles", "Goggles", ["orange", "sky"], |kit, strap, lens| {
        if kit.near() {
            return glasses::near_goggles(kit, strap, lens);
        }
        let r = kit.strap(0.1370);
        loft(kit.head(), &[(0.208, r, r + 0.013, 0.0), (0.246, r, r + 0.013, 0.0)], 14, |_, _| strap);
        let m = kit.head();
        m.block((0.182, 0.27), (0.112, -0.168, -0.1), (0.112, -0.168, -0.1), strap);
        m.glowing().cube(v(0.0, 0.228, -0.172), v(0.19, 0.056, 0.012), lens).lit();
    }),
    part("three_d", "3D glasses", ["cream", ""], glasses::three_d),
    part("huge", "Way too big", ["orange", "teal"], glasses::huge),
    part("hearts", "Heart eyes", ["cream", "orange"], glasses::hearts),
    part("monocle", "Monocle", ["amber", ""], glasses::monocle),
    part("shutters", "Shutters", ["lime", ""], glasses::shutters),
    part("stars", "Star power", ["ink", "amber"], glasses::stars),
    part("disguise", "Clever disguise", ["black", "brown"], glasses::disguise),
    part("shield", "Speed shield", ["ink", "teal"], glasses::shield),
    part("pixels", "Eight bits", ["black", "cream"], glasses::pixels),
    part("hypno", "Hypnosis", ["ink", "cream"], glasses::hypno_frame).alive(&glasses::HYPNO),
    part("loud", "Loud shades", ["ink", "teal"], glasses::loud_frame).alive(&glasses::LOUD),
    part("clear", "Clear frames", ["frost", ""], woolly::clear).picked(),
];

static TOPS: [Part; 11] = [
    part("polo", "Polo shirt", ["teal", "cream"], |kit, color, trim| {
        if kit.fine {
            return fine::polo(kit, color, trim);
        }
        kit.shirt(|_, _| color);
        kit.sleeves(0.72, color);
        for (arm, .., side) in ARMS {
            let (r, y) = (kit.frame.arm_radius + 0.02, -kit.frame.arm * 0.72);
            tube(kit.limb(arm), (y - 0.003, y + 0.03), (r, r), trim);
            // The two points of the collar.
            let y = kit.frame.torso;
            let z = -kit.frame.chest.1 * 0.72;
            kit.limb(Joint::Torso).cube(v(side * 0.045, y - 0.012, z - 0.012), v(0.07, 0.04, 0.03), trim);
        }
        kit.collar(trim);
        for t in [0.72, 0.84] {
            kit.button(0.0, t, 0.02, WHITE);
        }
    }),
    part("hawaiian", "Hawaiian shirt", ["teal", "amber"], |kit, color, flower| {
        let print = move |row: usize, side: usize| match scatter(row as i32 * 31, side as i32) {
            r if r < 0.24 => flower,
            r if r < 0.42 => WHITE,
            r if r < 0.56 => dim(color, 0.75),
            _ => color,
        };
        kit.shirt(print);
        let (len, r) = (kit.frame.arm, kit.frame.arm_radius);
        for (arm, ..) in ARMS {
            if kit.fine {
                let rows = [0.85, 0.60, 0.36, 0.12].map(|t| (-len * t, r + 0.020 + t * 0.014));
                fine::limb(kit.limb(arm), (r + 0.018, (r + 0.018) * 0.42), &rows, 10, |row, side| print(row + 9, side));
                continue;
            }
            let rings: Vec<Ring> = (0..5)
                .map(|i| (-len * 0.85 + i as f32 * len * 0.24, r + 0.032 - i as f32 * 0.003, r + 0.032 - i as f32 * 0.003, 0.0))
                .collect();
            loft(kit.limb(arm), &rings, 9, |row, side| print(row + 9, side));
        }
        // Open at the neck, with a wide collar.
        let skin = kit.skin;
        if kit.fine {
            fine::strip(kit, &[(0.0, 0.80, 0.004), (0.0, 0.90, 0.026), (0.0, 1.0, 0.046)], 0.010, skin);
        } else {
            for (t, w) in [(0.98, 0.075), (0.91, 0.05), (0.84, 0.026)] {
                kit.badge(0.0, t, (w, 0.045), skin);
            }
        }
        kit.collar(color);
    }),
    part("tuxedo", "Tuxedo", ["ink", "cream"], |kit, color, front| {
        // The front panel gets narrower towards the button.
        kit.shirt(move |row, side| match (row, side) {
            (4.., 3) => front,
            _ => color,
        });
        kit.sleeves(1.0, color);
        kit.long_sleeves(color);
        let (len, r) = (kit.frame.forearm, kit.frame.arm_radius);
        for (_, forearm, _, side) in ARMS {
            tube(kit.limb(forearm), (-len, -len * 0.88), (r + 0.008, r + 0.008), front);
            if kit.fine {
                // From the button up to the collar.
                let lapel = [(0.44, 0.022, 0.006), (0.56, 0.050, 0.018), (0.70, 0.060, 0.022), (0.84, 0.060, 0.020), (0.94, 0.054, 0.014)];
                fine::strip(kit, &lapel.map(|(t, x, wide)| (side * x, t, wide)), 0.010, dim(color, 0.7));
                continue;
            }
            for t in [0.58, 0.68, 0.78, 0.88] {
                kit.badge(side * 0.058, t, (0.032, 0.062), dim(color, 0.7));
            }
        }
        kit.button(0.0, 0.42, 0.024, dim(color, 0.6));
        kit.button(0.0, 0.68, 0.016, dim(color, 0.7));
        kit.collar(front);
        kit.bow_tie(dim(color, 0.7));
    })
    .covers(Cover::All),
    part("argyle", "Argyle vest", ["pine", "amber"], |kit, color, diamond| {
        kit.shirt(move |row, side| {
            let front = (1..=5).contains(&side) && (1..=6).contains(&row);
            if front && (row + side) % 2 == 0 { diamond } else { color }
        });
        kit.sleeves(1.0, WHITE);
        kit.long_sleeves(WHITE);
        if kit.fine {
            fine::strip(kit, &[(0.0, 0.84, 0.006), (0.0, 0.92, 0.028), (0.0, 1.0, 0.046)], 0.010, WHITE);
            // A tie.
            fine::strip(kit, &[(0.0, 0.87, 0.010), (0.0, 0.94, 0.012), (0.0, 1.0, 0.010)], 0.015, diamond);
        } else {
            for (t, w) in [(0.98, 0.075), (0.91, 0.045)] {
                kit.badge(0.0, t, (w, 0.045), WHITE);
            }
            kit.badge(0.0, 0.92, (0.03, 0.09), diamond);
        }
        kit.collar(WHITE);
    })
    .covers(Cover::All)
    .sleeves(WHITE_SLEEVES),
    part("hi_vis", "Hi-vis vest", ["orange", "navy"], |kit, color, shirt| {
        kit.shirt(|_, _| color);
        kit.sleeves(0.75, shirt);
        kit.collar(shirt);
        let frame = kit.frame;
        for t in [0.2, 0.42] {
            if kit.fine {
                fine::hoop(kit, (t, t + 0.08), 0.007, SHINE);
                continue;
            }
            let (a, b) = (girth(&frame, t), girth(&frame, t + 0.08));
            let y = |t: f32| frame.torso * t;
            let rings = [(y(t), a.0 + 0.02, a.1 + 0.02, 0.0), (y(t + 0.08), b.0 + 0.02, b.1 + 0.02, 0.0)];
            loft(kit.limb(Joint::Torso), &rings, 14, |_, _| SHINE);
        }
        for side in [-1.0, 1.0] {
            if kit.fine {
                fine::strip(kit, &[0.52, 0.62, 0.72, 0.82, 0.90].map(|t| (side * 0.1, t, 0.02)), 0.010, SHINE);
                continue;
            }
            for t in [0.56, 0.66, 0.76, 0.86] {
                kit.badge(side * 0.1, t, (0.04, 0.062), SHINE);
            }
        }
        kit.badge(0.0, 0.5, (0.012, frame.torso * 0.9), dim(color, 0.7));
    })
    .sleeves(1),
    part("scoop", "Scoop uniform", ["cream", "mint"], |kit, color, stripe| {
        kit.shirt(move |_, side| if side % 2 == 0 { stripe } else { color });
        kit.sleeves(0.72, color);
        kit.collar(color);
        kit.bow_tie(stripe);
        let (r, y) = (kit.frame.arm_radius + 0.02, -kit.frame.arm * 0.72);
        for (arm, ..) in ARMS {
            let r = if kit.fine { r + 0.009 } else { r };
            tube(kit.limb(arm), (y - 0.003, y + 0.04), (r, r), stripe);
        }
    }),
    part("racer", "Racing suit", ["amber", "navy"], |kit, color, stripe| {
        // Dark sides, and a band across the chest.
        kit.shirt(move |row, side| match (row, side) {
            (_, 0 | 6 | 7 | 13) => stripe,
            (5 | 6, _) => WHITE,
            _ => color,
        });
        kit.sleeves(1.0, color);
        kit.long_sleeves(color);
        let (arm_long, long, r) = (kit.frame.arm, kit.frame.forearm, kit.frame.arm_radius);
        for (arm, forearm, _, side) in ARMS {
            kit.limb(arm).cube(v(side * (r + 0.012), -arm_long * 0.5, 0.0), v(0.02, arm_long * 0.98, 0.045), stripe);
            kit.limb(forearm).cube(v(side * (r + 0.003), -long * 0.45, 0.0), v(0.02, long * 0.85, 0.045), stripe);
            tube(kit.limb(forearm), (-long * 0.95, -long * 0.84), (r + 0.006, r + 0.006), stripe);
        }
        kit.collar(stripe);
        kit.badge(-0.09, 0.80, (0.07, 0.045), WHITE);
        kit.badge(0.0, 0.5, (0.01, kit.frame.torso * 0.9), dim(color, 0.7));
    })
    .covers(Cover::All),
    part("robe", "Bathrobe", ["lilac", "cream"], |kit, color, trim| {
        kit.shirt(|_, _| color);
        kit.sleeves(1.0, color);
        kit.long_sleeves(color);
        let (frame, skin) = (kit.frame, kit.skin);
        for (_, forearm, ..) in ARMS {
            // Wide cuffs.
            let (len, r) = (frame.forearm, frame.arm_radius);
            tube(kit.limb(forearm), (-len * 0.92, -len * 0.62), (r + 0.026, r + 0.02), trim);
        }
        if kit.fine {
            fine::strip(kit, &[(0.0, 0.66, 0.006), (0.0, 0.78, 0.030), (0.0, 0.90, 0.046), (0.0, 1.0, 0.060)], 0.010, skin);
            for side in [-1.0, 1.0] {
                let edge = [(0.58, 0.012), (0.70, 0.030), (0.80, 0.046), (0.90, 0.060), (0.99, 0.070)];
                fine::strip(kit, &edge.map(|(t, x)| (side * x, t, 0.017)), 0.015, trim);
            }
        } else {
            for (t, w) in [(0.98, 0.085), (0.90, 0.06), (0.82, 0.04), (0.74, 0.02)] {
                kit.badge(0.0, t, (w, 0.045), skin);
            }
            for side in [-1.0, 1.0] {
                for (t, x) in [(0.97, 0.075), (0.88, 0.062), (0.79, 0.047), (0.70, 0.032), (0.61, 0.018)] {
                    kit.badge(side * x, t, (0.036, 0.055), trim);
                }
            }
        }
        kit.collar(trim);
        // The skirt, and a belt with a bow.
        let w = frame.waist;
        let m = kit.limb(Joint::Hips);
        let rings = [(-0.27, w.0 + 0.075, w.1 + 0.085, 0.0), (-0.1, w.0 + 0.045, w.1 + 0.05, 0.0), (0.05, w.0 + 0.024, w.1 + 0.024, 0.0)];
        loft(m, &rings, 14, |_, _| color);
        loft(m, &[(0.02, w.0 + 0.042, w.1 + 0.042, 0.0), (0.065, w.0 + 0.042, w.1 + 0.042, 0.0)], 14, |_, _| trim);
        m.cube(v(0.03, -0.05, -w.1 - 0.062), v(0.03, 0.17, 0.02), trim);
        m.cube(v(-0.03, -0.03, -w.1 - 0.058), v(0.03, 0.13, 0.02), trim);
    })
    .covers(Cover::All),
    part("tee", "Pocket tee", ["charcoal", ""], woolly::tee).picked(),
    part("leather", "Leather jacket", ["ink", "cream"], |kit, color, under| {
        kit.shirt(move |_, side| if side == 3 { under } else { color });
        kit.sleeves(1.0, color);
        kit.long_sleeves(color);
        kit.collar(color);
        for side in [-1.0, 1.0] {
            for t in [0.68, 0.80, 0.92] {
                kit.badge(side * 0.066, t, (0.040, 0.066), mix(color, WHITE, 0.09));
            }
        }
    })
    .covers(Cover::All),
    part("uniform", "Uniform shirt", ["navy", "amber"], |kit, color, gold| {
        kit.shirt(|_, _| color);
        kit.sleeves(1.0, color);
        kit.long_sleeves(color);
        for side in [-1.0, 1.0] {
            kit.badge(side * 0.085, 0.64, (0.066, 0.070), dim(color, 0.80));
        }
        kit.badge(-0.085, 0.80, (0.036, 0.042), gold);
        for t in [0.30, 0.50, 0.70] {
            kit.button(0.0, t, 0.016, gold);
        }
        kit.collar(color);
    })
    .covers(Cover::All),
];

static BOTTOMS: [Part; 8] = [
    part("chinos", "Chinos", ["tan", "brown"], |kit, color, belt| {
        kit.seat(color, belt);
        kit.trousers(|_, _| color);
    }),
    part("plus_fours", "Plus fours", ["tan", "cream"], |kit, color, socks| {
        kit.seat(color, dim(color, 0.7));
        let (thigh, shin, r) = (kit.frame.thigh, kit.frame.shin, kit.frame.leg_radius);
        for (leg, calf, ..) in LEGS {
            tube(kit.limb(leg), (-thigh, 0.03), (r + 0.035, r + 0.015), color);
            let baggy = [(-0.13, r * 0.75, r * 0.75, 0.0), (-0.09, r + 0.045, r + 0.045, 0.0), (0.0, r + 0.04, r + 0.04, 0.0), (0.05, r * 0.8, r * 0.8, 0.0)];
            loft(kit.limb(calf), &baggy, 9, |_, _| color);
            if kit.fine {
                // Over the knee, however far it is bent.
                fine::puff(kit.limb(calf), Vec3::ZERO, Vec3::splat(r + 0.030), (7, 11), color);
            }
            let rings: Vec<Ring> = (0..7)
                .map(|i| {
                    let t = i as f32 / 6.0;
                    let r = r * (0.66 + t * 0.32);
                    (-shin + 0.002 + t * (shin - 0.1), r, r, 0.0)
                })
                .collect();
            loft(kit.limb(calf), &rings, 9, |row, side| {
                if (row + side) % 3 == 0 { dim(socks, 0.72) } else { socks }
            });
        }
    }),
    part("shorts", "Shorts", ["olive", "tan"], |kit, color, belt| {
        if kit.fine {
            return fine::shorts(kit, color, belt);
        }
        kit.seat(color, belt);
        let (len, r) = (kit.frame.thigh, kit.frame.leg_radius);
        for (leg, _, _, side) in LEGS {
            let m = kit.limb(leg);
            tube(m, (-len * 0.86, 0.03), (r + 0.028, r + 0.014), color);
            m.cube(v(side * (r + 0.018), -len * 0.5, 0.0), v(0.03, 0.12, 0.1), dim(color, 0.82));
        }
    }),
    part("checks", "Loud checks", ["amber", "plum"], |kit, color, check| {
        kit.seat(color, check);
        kit.trousers(move |row, side| if (row + side) % 2 == 0 { color } else { check });
    }),
    part("tracksuit", "Tracksuit", ["navy", "lime"], |kit, color, stripe| {
        kit.seat(color, color);
        kit.trousers(|_, _| color);
        let (thigh, shin, r) = (kit.frame.thigh, kit.frame.shin, kit.frame.leg_radius);
        for (leg, calf, _, side) in LEGS {
            kit.limb(leg).cube(v(side * (r + 0.01), -thigh / 2.0, 0.0), v(0.02, thigh * 0.98, 0.035), stripe);
            kit.limb(calf).cube(v(side * (r * 0.92 + 0.012), -shin / 2.0, 0.0), v(0.02, shin * 0.96, 0.035), stripe);
        }
    }),
    part("turn_ups", "Long shorts", ["drab", ""], woolly::shorts).picked(),
    part("torn", "Torn jeans", ["sky", "cherry"], |kit, color, patch| {
        kit.seat(color, 0x2B2347);
        kit.trousers(|_, _| color);
        let (thigh, shin, r, skin) = (kit.frame.thigh, kit.frame.shin, kit.frame.leg_radius, kit.skin);
        kit.limb(Joint::ThighR).cube(v(0.0, -thigh * 0.74, -r * 0.98), v(0.060, 0.032, 0.016), skin);
        kit.limb(Joint::ShinL).cube(v(0.0, -shin * 0.23, -r * 0.94), v(0.054, 0.028, 0.016), skin);
        kit.limb(Joint::ThighL).cube(v(0.0, -thigh * 0.50, -r * 1.04), v(0.050, 0.050, 0.016), patch);
    }),
    part("uniform", "Uniform trousers", ["ink", "amber"], |kit, color, stripe| {
        kit.seat(color, 0x241D3A);
        kit.trousers(|_, _| color);
        let (thigh, shin, r) = (kit.frame.thigh, kit.frame.shin, kit.frame.leg_radius);
        for (leg, calf, _, side) in LEGS {
            kit.limb(leg).cube(v(side * (r + 0.008), -thigh / 2.0, 0.0), v(0.02, thigh * 0.98, 0.016), stripe);
            kit.limb(calf).cube(v(side * (r * 0.92 + 0.010), -shin / 2.0, 0.0), v(0.02, shin * 0.96, 0.016), stripe);
        }
    }),
];

/// The bottom of a shoe, measured from the ankle: how far down it is, where the heel and the toe end,
/// half its width, and how far out from the leg its middle is.
pub struct Sole {
    pub deep: f32,
    pub heel: f32,
    pub toe: f32,
    pub half: f32,
    pub out: f32,
}

const fn sole(deep: f32, heel: f32, toe: f32, half: f32, out: f32) -> Sole {
    Sole { deep, heel, toe, half, out }
}

/// In the order of `SHOES`, which is also that of the footprints in `skids.wesl`.
pub static SOLES: [Sole; 8] = [
    sole(0.080, 0.072, -0.205, 0.052, 0.0),
    sole(0.080, 0.072, -0.205, 0.052, 0.0),
    sole(0.090, 0.075, -0.215, 0.056, 0.0),
    sole(0.084, 0.080, -0.210, 0.060, 0.0),
    sole(0.080, 0.072, -0.440, 0.120, 0.03),
    sole(0.085, 0.080, -0.220, 0.072, 0.0),
    sole(0.080, 0.088, -0.221, 0.061, 0.0),
    sole(0.084, 0.080, -0.210, 0.060, 0.0),
];

static SHOES: [Part; 8] = [
    part("golf", "Golf shoes", ["cream", "brown"], |kit, color, saddle| {
        for (_, _, foot, _) in LEGS {
            if kit.fine {
                fine::shoe(kit.limb(foot), color, 0x5A4238);
                fine::strap(kit.limb(foot), (0.010, -0.085), 0.003, saddle);
                continue;
            }
            shoe(kit.limb(foot), color, 0x5A4238);
            kit.limb(foot).block((-0.055, 0.012), (0.053, -0.1, 0.0), (0.045, -0.055, 0.02), saddle);
        }
    }),
    part("sandals", "Socks and sandals", ["brown", "cream"], |kit, leather, sock| {
        let (shin, r) = (kit.frame.shin, kit.frame.leg_radius);
        for (_, calf, foot, _) in LEGS {
            tube(kit.limb(calf), (-shin, -shin * 0.5), (r * 0.70, r * 0.92), sock);
            tube(kit.limb(calf), (-shin * 0.58, -shin * 0.48), (r * 1.02, r * 1.04), dim(sock, 0.85));
            let near = kit.fine;
            let m = kit.limb(foot);
            if near {
                fine::shoe(m, sock, leather);
                fine::strap(m, (-0.110, -0.155), 0.005, leather);
                fine::strap(m, (-0.025, -0.065), 0.005, leather);
                continue;
            }
            shoe(m, sock, leather);
            m.block((-0.066, -0.016), (0.053, -0.155, -0.115), (0.043, -0.145, -0.11), leather);
            m.block((-0.066, 0.004), (0.053, -0.07, -0.03), (0.043, -0.065, -0.03), leather);
        }
    }),
    part("trainers", "Trainers", ["sky", "cream"], |kit, color, sole| {
        for (_, _, foot, side) in LEGS {
            let near = kit.fine;
            let m = kit.limb(foot);
            if near {
                fine::shoe(m, color, sole);
                // The toe and the laces.
                fine::strap(m, (-0.150, -0.196), 0.003, sole);
                fine::strap(m, (-0.045, -0.085), 0.003, sole);
                continue;
            }
            shoe(m, color, sole);
            m.cube(v(0.0, -0.075, -0.07), v(0.112, 0.03, 0.29), sole);
            m.cube(v(side * 0.05, -0.035, -0.05), v(0.012, 0.022, 0.09), sole);
            m.cube(v(0.0, -0.012, -0.095), v(0.05, 0.02, 0.06), sole);
        }
    }),
    part("boots", "Work boots", ["tan", "ink"], |kit, color, sole| {
        let (shin, r) = (kit.frame.shin, kit.frame.leg_radius);
        for (_, calf, foot, _) in LEGS {
            tube(kit.limb(calf), (-shin, -shin * 0.52), (r * 0.95, r * 1.12), color);
            tube(kit.limb(calf), (-shin * 0.58, -shin * 0.48), (r * 1.18, r * 1.2), dim(color, 0.8));
            if kit.fine {
                fine::shoe(kit.limb(foot), color, sole);
                fine::strap(kit.limb(foot), (-0.135, -0.196), 0.004, dim(color, 0.8));
                continue;
            }
            shoe(kit.limb(foot), color, sole);
            kit.limb(foot).cube(v(0.0, -0.07, -0.065), v(0.12, 0.028, 0.29), sole);
        }
    }),
    part("flippers", "Flippers", ["amber", "ink"], |kit, color, strap| {
        if kit.fine {
            return fine::flippers(kit, color, strap);
        }
        for (_, _, foot, side) in LEGS {
            let m = kit.limb(foot);
            shoe(m, color, color);
            let (x, y) = (side * 0.03, (-0.078, -0.055));
            m.block_at(x, y, (0.12, -0.44, -0.12), (0.115, -0.43, -0.12), color);
            for i in [-1.0, 0.0, 1.0] {
                m.cube(v(x + i * 0.07, -0.05, -0.28), v(0.016, 0.016, 0.28), dim(color, 0.78));
            }
            m.block((-0.03, 0.006), (0.054, -0.01, 0.03), (0.05, -0.01, 0.03), strap);
        }
    }),
    part("bunny", "Bunny slippers", ["cream", "lilac"], |kit, fur, inside| {
        for (_, _, foot, _) in LEGS {
            let m = kit.limb(foot);
            m.sphere(v(0.0, -0.035, -0.07), v(0.075, 0.05, 0.15), (6, 9), |_, _| fur);
            for side in [-1.0, 1.0] {
                // The ears stand up at the toes, where no shin gets to.
                m.block_at(side * 0.034, (0.0, 0.095), (0.018, -0.175, -0.145), (0.012, -0.160, -0.138), fur);
                m.block_at(side * 0.034, (0.015, 0.082), (0.010, -0.180, -0.15), (0.006, -0.166, -0.145), inside);
                m.cube(v(side * 0.03, -0.012, -0.195), v(0.016, 0.018, 0.016), 0x241D3A);
            }
            m.cube(v(0.0, -0.032, -0.216), v(0.022, 0.016, 0.014), inside);
            m.sphere(v(0.0, -0.025, 0.085), Vec3::splat(0.032), (4, 6), |_, _| fur);
        }
    }),
    part("runners", "Running shoes", ["frost", "orange"], woolly::runners).picked(),
    part("tall", "Tall boots", ["cherry", "amber"], |kit, color, laces| {
        let (shin, r) = (kit.frame.shin, kit.frame.leg_radius);
        for (_, calf, foot, _) in LEGS {
            let m = kit.limb(calf);
            tube(m, (-shin, -shin * 0.36), (r * 0.95, r * 1.14), color);
            tube(m, (-shin * 0.42, -shin * 0.34), (r * 1.18, r * 1.2), dim(color, 0.8));
            m.cube(v(0.0, -shin * 0.68, -r * 1.02), v(0.034, shin * 0.42, 0.020), laces);
            if kit.fine {
                fine::shoe(kit.limb(foot), color, 0x241D3A);
                continue;
            }
            shoe(kit.limb(foot), color, 0x241D3A);
        }
    }),
];

static GLOVES: [Part; 5] = [
    part("none", "None", ["", ""], |_, _, _| {}),
    part("golf", "Golf glove", ["cream", ""], |kit, color, _| kit.glove(-1.0, color))
        .covers(Cover::Left),
    part("driving", "Driving gloves", ["brown", ""], |kit, color, _| {
        let skin = kit.skin;
        for (_, _, hand, side) in ARMS {
            if kit.fingers {
                fine::glove(kit, side, color, skin);
                continue;
            }
            kit.glove(side, color);
            let m = kit.limb(hand);
            // Bare fingertips and an opening on the back.
            m.sphere(v(0.0, -0.105, -0.004), v(0.028, 0.032, 0.04), (4, 7), |_, _| skin);
            m.cube(v(side * 0.034, -0.045, 0.0), v(0.012, 0.03, 0.035), skin);
        }
    })
    .covers(Cover::All),
    part("rubber", "Rubber gloves", ["amber", ""], |kit, color, _| {
        let (len, r) = (kit.frame.forearm, kit.frame.arm_radius);
        for (_, forearm, _, side) in ARMS {
            kit.glove(side, color);
            tube(kit.limb(forearm), (-len, -len * 0.42), (r * 0.95, r * 1.5), color);
        }
    })
    .covers(Cover::All),
    part("boxing", "Boxing gloves", ["rust", "cream"], |kit, color, cuff| {
        for (_, _, hand, side) in ARMS {
            let m = kit.limb(hand);
            m.sphere(v(0.0, -0.085, -0.01), v(0.075, 0.095, 0.09), (6, 9), |_, _| color);
            m.sphere(v(-side * 0.04, -0.06, -0.07), v(0.035, 0.055, 0.035), (5, 7), |_, _| color);
            tube(m, (-0.02, 0.05), (0.062, 0.058), cuff);
        }
    })
    .covers(Cover::All),
];

static CELEBRATIONS: [Part; 19] = [
    dance("fist_pump", "Fist pump", fist_pump),
    dance("aeroplane", "Aeroplane", aeroplane),
    dance("bow", "Grand bow", bow),
    dance("slow_clap", "Slow clap", slow_clap),
    dance("sprinkler", "The sprinkler", sprinkler),
    dance("robot", "The robot", robot),
    dance("chicken", "The chicken", chicken),
    dance("guitar", "Air guitar", guitar),
    dance("moonwalk", "Backwards walk", moonwalk),
    dance("tube_man", "Tube man", moves::tube_man),
    dance("switch_up", "The switch-up", moves::switch_up),
    dance("too_smooth", "Too smooth", moves::too_smooth),
    dance("barbecue", "Barbecue dad", moves::barbecue),
    dance("wave", "The wave", moves::wave_machine),
    dance("faint", "The faint", moves::faint),
    dance("quick_feet", "Quick feet", moves::quick_feet),
    dance("perfect_swing", "The perfect swing", moves::perfect_swing),
    dance("main_character", "Main character", moves::main_character).lit_up(),
    dance("worm", "The worm", moves::worm).lit_up(),
];

// ---------------------------------------------------------------- Building

pub const WHITE: Rgb = 0xFFF6E4;
/// A `sleeve` that is always white instead of one of the part's colors.
pub const WHITE_SLEEVES: usize = 2;
const SHINE: Rgb = 0xE9ECD0;

/// Everything about one character while they are being drawn.
pub struct Kit {
    pub frame: Frame,
    limbs: [Shape; JOINTS],
    pub skin: Rgb,
    /// There is a hat over the top of the hair.
    pub tucked: bool,
    /// And it comes down over the back of the head.
    pub low: bool,
    /// It has no top, but a band that presses the hair down.
    pub band: bool,
    /// Something is right behind their head, so long hair hangs down close to the neck.
    pub seated: bool,
    /// A mask hides all of the head but the eyes.
    pub hood: bool,
    /// There is only stubble at the sides, which a strap goes over.
    pub shaved: bool,
    /// They wear a false nose over their own.
    pub masked: bool,
    /// Which hands have gloves on.
    pub gloved: Cover,
    /// Made the way of `fine` and `heads`, for whoever one looks at from close by.
    pub fine: bool,
    /// Sewn, see `woolly::bare`.
    pub felt: bool,
    pub shape: &'static Build,
    pub eyes: (&'static Eyes, Rgb),
    /// How the corners of the mouth and the brows are: 1 is a smile, and below 0 is a bad mood.
    pub mood: f32,
    /// They have a monocle, and with one of those a brow is always up.
    pub monocle: bool,
    /// What moves when they talk, in the place of the head. See `heads::talking`.
    pub jaw: Shape,
    /// Whether their lips move, too, and those for each of the sounds then. See `heads::lips`.
    pub speaks: bool,
    pub lips: Vec<[Shape; 2]>,
    /// With fingers, and not only mittens.
    pub fingers: bool,
    /// What their hands do, if they have some.
    pub shows: Shows,
    /// How closely they go around what they hold, see `fine::snug`.
    pub snug: f32,
}

/// How they are built.
pub fn frame(it: &Character) -> Frame {
    match it.part(Slot::Body).make {
        Make::Build(frame) => frame,
        _ => REGULAR,
    }
}

/// That, and a shape for every joint.
pub fn build(it: &Character) -> (Frame, [Shape; JOINTS]) {
    whole(drawn(it, Need::All { seated: false }, false, is_king(it), always(it), (Shows::Open, 1.0)))
}

/// The same for those who are looked at from close by: with fingers, and with a face that has everything.
#[cfg(test)]
pub fn handy(it: &Character) -> (Frame, [Shape; JOINTS]) {
    whole(speaking(it))
}

/// That with the jaw apart, for whoever may talk.
pub fn speaking(it: &Character) -> (Frame, [Shape; JOINTS], Shape) {
    drawn(it, Need::All { seated: false }, true, !is_felt(it), has_fingers(it), (Shows::Open, 1.0))
}

/// The same for somebody in a crowd whom one can walk up to, in one piece, and with the right hand around what it holds.
pub fn met(it: &Character, holds: bool) -> (Frame, [Shape; JOINTS]) {
    let (frame, mut limbs) = whole(speaking(it));
    if holds && has_fingers(it) {
        let (_, mut shut, _) = drawn(it, Need::Hands, true, !is_felt(it), true, (Shows::Shut, 1.0));
        limbs[Joint::HandR as usize] = std::mem::take(&mut shut[Joint::HandR as usize]);
    }
    (frame, limbs)
}

/// The same for whoever sits in a seat, seen from so close by or not.
pub fn seated(it: &Character, near: bool) -> (Frame, [Shape; JOINTS], Shape) {
    let (fine, fingers) = if near { (!is_felt(it), has_fingers(it)) } else { (is_king(it), always(it)) };
    drawn(it, Need::All { seated: true }, near, fine, fingers, (Shows::Open, 1.0))
}

/// The same for whoever looks down at themselves, without the head they never see.
pub fn below(it: &Character) -> (Frame, [Shape; JOINTS]) {
    let (frame, limbs, _) = drawn(it, Need::Below, true, !is_felt(it), has_fingers(it), (Shows::Open, 1.0));
    (frame, limbs)
}

fn whole((frame, mut limbs, jaw): (Frame, [Shape; JOINTS], Shape)) -> (Frame, [Shape; JOINTS]) {
    limbs[Joint::Head as usize].add(&jaw, Transform::IDENTITY);
    (frame, limbs)
}

/// What presses their hair in, if they wear something like that.
fn band(near: bool, it: &Character) -> Option<heads::Band> {
    const VISOR: [(f32, f32, f32); 2] = [(0.268, 0.1384, 0.1484), (0.333, 0.1318, 0.1418)];
    const CROWN: [(f32, f32, f32); 4] = [(0.298, 0.1310, 0.1430), (0.322, 0.1340, 0.1460), (0.384, 0.1430, 0.1550), (0.450, 0.1500, 0.1620)];
    const PLAIN: [(f32, f32, f32); 2] = [(0.313, 0.1358, 0.1438), (0.377, 0.1448, 0.1528)];
    match it.part(Slot::Hat).key {
        "visor" => Some(heads::Band { rings: &VISOR, tilt: Quat::IDENTITY }),
        "crown" if near => Some(heads::Band { rings: &CROWN, tilt: fine::askew() }),
        "crown" => Some(heads::Band { rings: &PLAIN, tilt: Quat::IDENTITY }),
        _ => None,
    }
}

fn is_felt(it: &Character) -> bool {
    it.part(Slot::Skin).key == "felt"
}

/// Those who are made with care in a crowd and in traffic, too.
fn is_king(it: &Character) -> bool {
    cast::CAST[it.voice as usize].key == "doug" && !is_felt(it)
}

/// Whether somebody can have fingers, and not only mittens.
pub fn has_fingers(it: &Character) -> bool {
    it.part(Slot::Gloves).key != "boxing"
}

/// Whether they have them in a crowd and in traffic, too.
pub fn always(it: &Character) -> bool {
    (is_king(it) || is_felt(it)) && has_fingers(it)
}

/// The left and the right hand of whoever has fingers, for all that they show.
pub fn hands(it: &Character, snug: f32) -> Option<[[Shape; 2]; Shows::ALL.len()]> {
    has_fingers(it).then(|| Shows::ALL.map(|shows| {
        let (_, mut limbs, _) = drawn(it, Need::Hands, true, !is_felt(it), true, (shows, snug));
        ARMS.map(|(_, _, hand, _)| std::mem::take(&mut limbs[hand as usize]))
    }))
}

/// How the seven look at the world, by their voice.
const MOODS: [f32; cast::CAST.len()] = [0.8, 1.0, 1.0, 0.5, 0.5, 0.8, 0.5];

/// How much of somebody is needed. What isn't may be there or not.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    All { seated: bool },
    /// All but the head.
    Below,
    Hands,
}

impl Need {
    fn head(self) -> bool {
        matches!(self, Need::All { .. })
    }
}

/// `near` is for whoever one looks at from close by: their clothes are those of `clothes`.
fn drawn(it: &Character, need: Need, near: bool, fine: bool, fingers: bool, hands: (Shows, f32)) -> (Frame, [Shape; JOINTS], Shape) {
    let kit = kitted(it, need, near, fine, fingers, hands, false);
    (kit.frame, kit.limbs, kit.jaw)
}

/// Whether their lips can move apart from the jaw. Beards, masks and felt only have the jaw.
pub fn has_lips(it: &Character) -> bool {
    !is_felt(it) && it.part(Slot::Hat).key != "ski_mask" && matches!(it.part(Slot::Face).key, "clean" | "scowl")
}

/// Whose lips are read from their voice, see `voice::lips`. For now only Skip's, as long as he wears no beard.
pub fn reads_lips(it: &Character) -> bool {
    cast::CAST[it.voice as usize % cast::CAST.len()].key == "skip" && has_lips(it)
}

/// All their limbs, their jaw and their lips, for whoever is looked at from close by. In a car they are `seated`.
pub fn talker(it: &Character, seated: bool) -> ([Shape; JOINTS], Shape, Vec<[Shape; 2]>) {
    let kit = kitted(it, Need::All { seated }, true, !is_felt(it), has_fingers(it), (Shows::Open, 1.0), has_lips(it));
    (kit.limbs, kit.jaw, kit.lips)
}

fn kitted(it: &Character, need: Need, near: bool, fine: bool, fingers: bool, (shows, snug): (Shows, f32), speaks: bool) -> Kit {
    let felt = !fine && is_felt(it);
    let shape = match it.part(Slot::Shape).make {
        Make::Shape(shape) => shape,
        _ => &heads::ROUND,
    };
    let eyes = match it.part(Slot::Eyes).make {
        Make::Eyes(eyes) => eyes,
        _ => &heads::EASY,
    };
    let mut kit = Kit {
        frame: frame(it),
        limbs: std::array::from_fn(|_| Shape::new()),
        skin: it.paint(Slot::Skin, 0),
        tucked: it.part(Slot::Hat).cover == Cover::All,
        low: it.part(Slot::Hat).key == "beanie",
        band: it.part(Slot::Hat).key == "visor",
        seated: need == Need::All { seated: true },
        hood: it.part(Slot::Hat).key == "ski_mask",
        shaved: it.part(Slot::Hair).key == "mohawk",
        masked: it.part(Slot::Glasses).key == "disguise",
        gloved: it.part(Slot::Gloves).cover,
        fine,
        felt,
        shape,
        eyes: (eyes, it.paint(Slot::Eyes, 0)),
        mood: MOODS[usize::from(it.voice).min(MOODS.len() - 1)],
        monocle: it.part(Slot::Glasses).key == "monocle",
        jaw: Shape::new(),
        speaks,
        lips: Vec::new(),
        fingers,
        shows,
        snug,
    };
    let face = it.part(Slot::Face).key;
    // Whoever dyes a mohawk leaves the brows as they grow.
    let natural = if it.part(Slot::Hair).key == "mohawk" { 0.42 } else { 1.0 };
    let brow = (face != "scowl").then(|| dim(it.paint(Slot::Hair, 0), natural));
    if fine {
        if need.head() {
            heads::head(&mut kit, matches!(face, "beard" | "curly"));
        }
        fine::limbs(&mut kit, near && clothes::covers_legs(it));
    } else if felt {
        woolly::bare(&mut kit, brow, face);
    } else {
        kit.bare();
    }
    if let Some(color) = brow.filter(|_| !felt && need.head()).map(|color| dim(color, 0.8)) {
        if fine {
            heads::brows(&mut kit, color);
        } else {
            for side in [-1.0, 1.0] {
                let up = kit.cocked(side);
                kit.on_face(side * 0.05, 0.266 + up, (0.046, 0.013), color);
            }
        }
    }
    for slot in Slot::ALL.into_iter().filter(|&slot| match need {
        Need::All { .. } => true,
        Need::Below => !matches!(slot, Slot::Hair | Slot::Face | Slot::Hat | Slot::Glasses),
        Need::Hands => slot == Slot::Gloves,
    }) {
        // Hair, a beard and freckles are under a mask, only brows are not.
        if kit.hood && (matches!(slot, Slot::Hair | Slot::Skin) || slot == Slot::Face && face != "scowl") {
            continue;
        }
        if let Make::Draw(draw) = it.part(slot).make {
            let from = kit.head().count();
            if !(near && clothes::wear(&mut kit, it, slot)) {
                draw(&mut kit, it.paint(slot, 0), it.paint(slot, 1));
            }
            if near && slot == Slot::Top {
                clothes::stretch(&mut kit, it.paint(slot, 0));
            }
            if let Some(band) = (slot == Slot::Hair).then(|| band(kit.near(), it)).flatten() {
                heads::press(&mut kit, from, &band);
            }
            if kit.near() && matches!(slot, Slot::Hat | Slot::Glasses) {
                heads::fit(&mut kit, from);
            }
        }
    }
    if fine {
        let hands = ARMS.map(|arm| arm.2 as usize);
        let needed = |i: usize| match need {
            Need::All { .. } => true,
            Need::Below => i != Joint::Head as usize,
            Need::Hands => hands.contains(&i),
        };
        kit.limbs.iter_mut().enumerate().filter(|(i, _)| needed(*i)).for_each(|(_, limb)| limb.soften());
        kit.jaw.soften();
        kit.lips.iter_mut().flatten().for_each(Shape::soften);
    }
    kit
}

/// Height, half width, half depth, and how far back its middle is.
pub(super) type Ring = (f32, f32, f32, f32);

pub(super) fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The same color, darker.
pub(super) fn dim(color: Rgb, by: f32) -> Rgb {
    mix(0, color, by)
}

pub(super) fn mix(a: Rgb, b: Rgb, share: f32) -> Rgb {
    [16, 8, 0].into_iter().fold(0, |all, at| {
        let (a, b) = ((a >> at & 255) as f32, (b >> at & 255) as f32);
        all | ((a + (b - a) * share) as u32) << at
    })
}

/// A closed skin over rings stacked from the bottom up. The color is picked by row and
/// side; with 14 sides, side 3 is the middle of the front.
pub(super) fn loft(m: &mut Shape, rings: &[Ring], sides: usize, color: impl Fn(usize, usize) -> Rgb) {
    let point = |&(y, rx, rz, z): &Ring, i: usize| {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        v(a.cos() * rx, y, z - a.sin() * rz)
    };
    for (row, pair) in rings.windows(2).enumerate() {
        for i in 0..sides {
            let (low, high) = (&pair[0], &pair[1]);
            m.quad(point(low, i), point(low, i + 1), point(high, i + 1), point(high, i), color(row, i));
        }
    }
    let (first, last) = (&rings[0], &rings[rings.len() - 1]);
    for i in 0..sides {
        m.tri(point(first, i + 1), point(first, i), v(0.0, first.0, first.3), color(0, i));
        m.tri(point(last, i), point(last, i + 1), v(0.0, last.0, last.3), color(rings.len() - 2, i));
    }
}

/// A sleeve or trouser leg between two heights, with a radius at each.
fn tube(m: &mut Shape, y: (f32, f32), r: (f32, f32), color: Rgb) {
    loft(m, &[(y.0, r.0, r.0, 0.0), (y.1, r.1, r.1, 0.0)], 9, |_, _| color);
}

/// A thin plate on the face, given by its front: bottom inside, bottom outside, top
/// outside and top inside, on this side of the nose.
fn slab(m: &mut Shape, side: f32, front: [Vec3; 4], color: Rgb) {
    let order = if side < 0.0 { [0, 1, 2, 3] } else { [3, 2, 1, 0] };
    let f = order.map(|i| front[i]);
    let b = f.map(|p| p + Vec3::Z * 0.02);
    m.quad(f[0], f[1], f[2], f[3], color);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.quad(f[j], f[i], b[i], b[j], color);
    }
}

fn shoe(m: &mut Shape, color: Rgb, sole: Rgb) {
    m.block((-0.08, -0.062), (0.052, -0.205, 0.072), (0.052, -0.205, 0.072), sole);
    m.block((-0.062, 0.0), (0.05, -0.2, 0.068), (0.036, -0.09, 0.055), color);
}

/// Half width and half depth of the torso, from the waist (0) to the shoulders (1).
pub(super) fn girth(frame: &Frame, t: f32) -> (f32, f32) {
    let (w, c) = (frame.waist, frame.chest);
    let steps = [(0.0, w), (0.35, (w.0 * 1.02, w.1 * 1.03)), (0.75, c), (1.0, (c.0 * 0.9, c.1 * 0.7))];
    for pair in steps.windows(2) {
        let ((t0, a), (t1, b)) = (pair[0], pair[1]);
        if t <= t1 {
            let share = ((t - t0) / (t1 - t0)).max(0.0);
            return (a.0.lerp(b.0, share), a.1.lerp(b.1, share));
        }
    }
    steps[3].1
}

impl Kit {
    /// How far a belly stands out over the chest, in meters.
    pub(super) fn belly(&self) -> f32 {
        (self.frame.waist.1 - self.frame.chest.1).max(0.0)
    }

    pub fn limb(&mut self, joint: Joint) -> &mut Shape {
        &mut self.limbs[joint as usize]
    }

    pub fn head(&mut self) -> &mut Shape {
        self.limb(Joint::Head)
    }

    /// Whether hair and the like are made for a look from close by.
    pub fn near(&self) -> bool {
        self.fine || self.felt
    }

    /// How much higher the brow on this side is.
    pub fn cocked(&self, side: f32) -> f32 {
        if !self.monocle || side < 0.0 { 0.0 } else if self.tucked { 0.008 } else { 0.016 }
    }

    /// Something of hair on a face, whatever that is made of.
    fn grown(&mut self, draw: fn(&mut Kit, Rgb), color: Rgb) {
        if self.felt { woolly::grown(self, draw, color) } else { draw(self, color) }
    }

    /// How wide a strap around the head is. Below the band of a visor there is more hair in its way.
    fn strap(&self, usual: f32) -> f32 {
        if self.hood { usual + 0.0050 } else if self.shaved { usual + 0.0085 } else if self.band { 0.1455 } else if self.low { usual + 0.0030 } else { usual }
    }

    /// The peak of a cap, reaching this far forward.
    pub(super) fn brim(&mut self, y: f32, reach: f32, color: Rgb) {
        if self.near() {
            return fine::peak(self.head(), y, reach, color);
        }
        self.head().block((y - 0.012, y + 0.008), (0.1, -reach, -0.09), (0.115, -reach + 0.02, -0.09), color);
    }

    /// The person under the clothes.
    fn bare(&mut self) {
        let (skin, f, hood) = (self.skin, self.frame, self.hood);
        let nose = dim(skin, 0.93);
        let m = self.head();
        m.column(v(0.0, -0.05, 0.0), 0.16, (0.06, 0.055), 9, skin);
        let skull = [
            (0.045, 0.06, 0.065, -0.02),
            (0.08, 0.098, 0.108, -0.012),
            (0.17, 0.125, 0.136, 0.0),
            (0.27, 0.128, 0.142, 0.0),
            (0.335, 0.105, 0.118, 0.0),
            (0.372, 0.05, 0.058, 0.0),
        ];
        loft(m, &skull, 14, |_, _| skin);
        m.block((0.165, 0.232), (0.021, -0.172, -0.12), (0.011, -0.145, -0.12), nose);
        if !hood {
            m.cube(v(0.0, 0.122, -0.128), v(0.062, 0.013, 0.02), 0x5A2C38);
        }
        for side in [-1.0, 1.0] {
            if !hood {
                m.sphere(v(side * 0.128, 0.205, 0.005), v(0.02, 0.036, 0.026), (5, 6), |_, _| skin);
            }
            m.cube(v(side * 0.05, 0.224, -0.131), v(0.036, 0.04, 0.014), WHITE);
            m.cube(v(side * 0.047, 0.223, -0.138), v(0.02, 0.032, 0.01), 0x241D3A);
        }
        // Limbs end a little early, so that nothing that is worn ends in the same plane.
        const SHORT: f32 = 0.004;
        for (arm, forearm, hand, side) in ARMS {
            let r = f.arm_radius;
            let m = self.limb(arm);
            tube(m, (SHORT - f.arm, 0.0), (r * 0.88, r), skin);
            m.sphere(Vec3::ZERO, Vec3::splat(r), (4, 8), |_, _| skin);
            let m = self.limb(forearm);
            tube(m, (SHORT - f.forearm, 0.0), (r * 0.66, r * 0.88), skin);
            m.sphere(Vec3::ZERO, Vec3::splat(r * 0.9), (4, 8), |_, _| skin);
            if self.fingers || self.in_glove(side) {
                continue;
            }
            // Palms face in and thumbs point forward.
            let m = self.limb(hand);
            m.sphere(v(0.0, -0.06, 0.0), v(0.032, 0.068, 0.046), (6, 8), |_, _| skin);
            m.sphere(v(-side * 0.008, -0.045, -0.045), v(0.016, 0.034, 0.018), (4, 6), |_, _| skin);
        }
        if self.fingers {
            fine::hands(self);
        }
        for (thigh, shin, ..) in LEGS {
            let r = f.leg_radius;
            tube(self.limb(thigh), (SHORT - f.thigh, 0.0), (r * 0.82, r), skin);
            let m = self.limb(shin);
            let calf = [(SHORT - f.shin, 0.55), (-f.shin * 0.75, 0.62), (-f.shin * 0.3, 0.88), (0.0, 0.82)];
            let calf = calf.map(|(y, k)| (y, r * k, r * k, 0.0));
            loft(m, &calf, 9, |_, _| skin);
            m.sphere(Vec3::ZERO, Vec3::splat(r * 0.84), (4, 8), |_, _| skin);
        }
    }

    /// A flat mark on the front of the head.
    fn on_face(&mut self, x: f32, y: f32, size: (f32, f32), color: Rgb) {
        if self.fine {
            return heads::mark(self, (x, y), size, color);
        }
        let z = -0.139 * (1.0 - (x / 0.128).powi(2)).max(0.0).sqrt();
        self.head().cube(v(x, y, z), v(size.0, size.1, 0.012), color);
    }

    /// Hair on top of the head, or the edge of it under a hat.
    pub(super) fn hair_cap(&mut self, color: Rgb) {
        let tucked = self.tucked;
        let full = [(0.285, 0.134, 0.147, 0.004), (0.35, 0.128, 0.14, 0.004), (0.392, 0.07, 0.08, 0.004)];
        let rings = if tucked { &full[..1] } else { &full[..] };
        if rings.len() > 1 {
            loft(self.head(), rings, 12, |_, _| color);
        }
    }

    /// Hair round the back and sides, down to this height.
    fn hair_back(&mut self, low: f32, color: Rgb) {
        let top = if self.low { 0.212 } else { 0.295 };
        let rings = [(low, 0.108, 0.095, 0.045), (low + 0.06, 0.134, 0.115, 0.035), (top, 0.137, 0.12, 0.034)];
        loft(self.head(), &rings, 12, |_, _| color);
    }

    /// Bars from the glasses to the ears, and the bridge.
    pub(super) fn temples(&mut self, color: Rgb) {
        if self.near() {
            return glasses::bows(self, 0.234, 0.0052, color);
        }
        let m = self.head();
        m.cube(v(0.0, 0.234, -0.157), v(0.03, 0.01, 0.01), color);
        for side in [-1.0, 1.0] {
            m.cube(v(side * 0.129, 0.234, -0.07), v(0.012, 0.014, 0.14), color);
            m.cube(v(side * 0.108, 0.234, -0.137), v(0.05, 0.014, 0.012), color);
        }
    }

    /// The torso in 8 rows and 14 sides, and round shoulders.
    fn shirt(&mut self, color: impl Fn(usize, usize) -> Rgb) {
        if self.fine {
            return fine::shirt(self, 14, color);
        }
        let f = self.frame;
        // Tucked in, and not just as wide as the trousers there: both would shine through each other.
        let mut rings: Vec<Ring> = vec![(-0.05, f.waist.0 - 0.012, f.waist.1 - 0.012, 0.0)];
        rings.extend((1..=8).map(|i| {
            let t = i as f32 / 8.0;
            let (x, z) = girth(&f, t);
            (t * f.torso, x + 0.006, z + 0.006, 0.0)
        }));
        rings.push((f.torso + 0.035, 0.08, 0.075, 0.0));
        loft(self.limb(Joint::Torso), &rings, 14, |row, side| color(row.min(8), side));
    }

    /// Sleeves this far down the upper arm.
    fn sleeves(&mut self, share: f32, color: Rgb) {
        if self.fine {
            return fine::sleeves(self, share, color);
        }
        let (len, r) = (self.frame.arm, self.frame.arm_radius);
        for (arm, ..) in ARMS {
            let m = self.limb(arm);
            tube(m, (-len * share, 0.0), (r + 0.012, r + 0.02), color);
            m.sphere(Vec3::ZERO, Vec3::splat(r + 0.022), (5, 9), |_, _| color);
        }
    }

    fn long_sleeves(&mut self, color: Rgb) {
        if self.fine {
            return fine::long_sleeves(self, color);
        }
        let (len, r) = (self.frame.forearm, self.frame.arm_radius);
        for (_, forearm, ..) in ARMS {
            let m = self.limb(forearm);
            tube(m, (-len * 0.9, 0.0), (r, r + 0.01), color);
            m.sphere(Vec3::ZERO, Vec3::splat(r + 0.012), (5, 9), |_, _| color);
        }
    }

    fn collar(&mut self, color: Rgb) {
        if self.fine {
            return fine::collar(self, color);
        }
        let y = self.frame.torso;
        let rings = [(y - 0.01, 0.098, 0.092, 0.0), (y + 0.05, 0.076, 0.074, 0.0)];
        loft(self.limb(Joint::Torso), &rings, 12, |_, _| color);
    }

    /// Something flat on the chest: how far to the side, and how far up from the waist.
    fn badge(&mut self, x: f32, t: f32, size: (f32, f32), color: Rgb) {
        if self.fine {
            return fine::badge(self, x, t, size, color);
        }
        let (rx, rz) = girth(&self.frame, t);
        let z = -(rz + 0.008) * (1.0 - (x / rx).powi(2)).max(0.0).sqrt();
        let y = self.frame.torso * t;
        self.limb(Joint::Torso).cube(v(x, y, z), v(size.0, size.1, 0.024), color);
    }

    fn button(&mut self, x: f32, t: f32, size: f32, color: Rgb) {
        if self.fine {
            return fine::button(self, x, t, size, color);
        }
        let (_, rz) = girth(&self.frame, t);
        let y = self.frame.torso * t;
        self.limb(Joint::Torso).cube(v(x, y, -rz - 0.014), v(size, size, 0.02), color);
    }

    fn bow_tie(&mut self, color: Rgb) {
        if self.fine {
            return fine::bow_tie(self, color);
        }
        let at = v(0.0, self.frame.torso + 0.005, -0.112);
        let m = self.limb(Joint::Torso);
        m.cube(at, v(0.026, 0.028, 0.03), color);
        for side in [-1.0, 1.0] {
            m.cube(at + v(side * 0.034, 0.0, 0.002), v(0.036, 0.044, 0.02), color);
        }
    }

    /// The hips and a belt.
    fn seat(&mut self, color: Rgb, belt: Rgb) {
        if self.fine {
            return fine::seat(self, color, belt);
        }
        let w = self.frame.waist;
        let r = self.frame.leg_radius;
        let m = self.limb(Joint::Hips);
        let rings = [
            (-0.11, w.0 * 0.5 + r * 0.7, r * 1.0, 0.0),
            (-0.05, w.0 + 0.012, w.1.max(r) + 0.012, 0.0),
            (0.03, w.0 + 0.016, w.1 + 0.016, 0.0),
        ];
        loft(m, &rings, 14, |_, _| color);
        loft(m, &[(-0.012, w.0 + 0.022, w.1 + 0.022, 0.0), (0.034, w.0 + 0.022, w.1 + 0.022, 0.0)], 14, |_, _| belt);
        m.cube(v(0.0, 0.009, -w.1 - 0.022), v(0.05, 0.04, 0.014), 0xDCCDBE);
    }

    fn trousers(&mut self, color: impl Fn(usize, usize) -> Rgb) {
        if self.fine {
            return fine::trousers(self, color);
        }
        const ROWS: usize = 4;
        let (thigh, shin, r) = (self.frame.thigh, self.frame.shin, self.frame.leg_radius);
        for (leg, calf, ..) in LEGS {
            for (joint, len, low, high, row) in
                [(leg, thigh, 0.95, 1.12, ROWS), (calf, shin * 0.97, 0.92, 0.95, 0)]
            {
                let rings: Vec<Ring> = (0..=ROWS)
                    .map(|i| {
                        let t = i as f32 / ROWS as f32;
                        let r = r * low.lerp(high, t);
                        (-len * (1.0 - t), r, r, 0.0)
                    })
                    .collect();
                loft(self.limb(joint), &rings, 10, |i, side| color(i + row, side));
            }
            self.limb(calf).sphere(Vec3::ZERO, Vec3::splat(r * 0.95), (4, 10), |_, side| color(ROWS, side));
        }
    }

    /// Whether nothing is seen of this bare hand. Drawn below a thin glove it would flicker through it.
    pub(super) fn in_glove(&self, side: f32) -> bool {
        self.gloved == Cover::All || self.gloved == Cover::Left && side < 0.0
    }

    /// Covers one hand.
    fn glove(&mut self, side: f32, color: Rgb) {
        if self.fingers {
            return fine::glove(self, side, color, color);
        }
        let r = self.frame.arm_radius;
        let (.., hand, _) = ARMS[usize::from(side > 0.0)];
        let m = self.limb(hand);
        m.sphere(v(0.0, -0.06, 0.0), v(0.037, 0.074, 0.051), (6, 8), |_, _| color);
        m.sphere(v(-side * 0.008, -0.045, -0.047), v(0.02, 0.039, 0.022), (4, 6), |_, _| color);
        tube(m, (-0.02, 0.03), (r * 0.8, r * 0.86), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::each;

    /// Every part on everybody, with and without a hat, from close by and from far away: `Shape::build` looks at the corners.
    #[test]
    fn everything_can_be_worn() {
        let mut all = std::collections::HashSet::new();
        for who in (0..cast::CAST.len()).map(cast::look) {
            for hat in [0, 2, 11] {
                for slot in Slot::ALL {
                    for part in 0..slot.parts().len() as u8 {
                        let mut it = who;
                        it.picks[Slot::Hat as usize].part = hat;
                        it.picks[slot as usize].part = part;
                        // How somebody celebrates changes nothing about them.
                        it.picks[Slot::Celebration as usize] = who.picks[Slot::Celebration as usize];
                        all.insert(it);
                    }
                }
            }
        }
        each(all, |it| for (_, limbs) in [handy(&it), build(&it)] {
            limbs.iter().for_each(|limb| assert!(limb.is_sound(), "{it:?}"));
        });
    }

    /// Whoever leaves parts of somebody out gets the rest as it always is.
    #[test]
    fn what_is_left_out_changes_nothing_else() {
        let mut all = Vec::new();
        for who in (0..cast::CAST.len()).map(cast::look) {
            for slot in Slot::ALL {
                all.extend((0..slot.parts().len() as u8).map(|part| {
                    let mut it = who;
                    it.wear_part(slot, part);
                    it
                }));
            }
        }
        let same = |a: &Shape, b: &Shape| {
            a.count() == b.count() && a.faces().zip(b.faces()).all(|(a, b)| a.at == b.at && a.normals == b.normals && a.colors == b.colors)
        };
        each(all, |it| {
            let (whole, below) = (handy(&it).1, below(&it).1);
            for (i, (whole, below)) in whole.iter().zip(&below).enumerate().filter(|(i, _)| *i != Joint::Head as usize) {
                assert!(same(whole, below), "limb {i} of {}", it.to_text());
            }
            let Some(hands) = hands(&it, 1.0) else { return };
            for (arm, hand) in ARMS.iter().zip(&hands[Shows::Open as usize]) {
                assert!(same(&whole[arm.2 as usize], hand), "a hand of {}", it.to_text());
            }
        });
    }

    /// Hair stays inside of a crown and of a visor, whatever it is and whoever wears it.
    #[test]
    fn no_hair_comes_through_a_band() {
        let key = |slot: Slot, key: &str| slot.parts().iter().position(|p| p.key == key).unwrap() as u8;
        for (hat, skin) in ["visor", "crown"].into_iter().flat_map(|hat| [(hat, 0), (hat, key(Slot::Skin, "felt"))]) {
            let wears = |hair: u8| {
                let mut it = cast::look(0);
                for (slot, part) in [(Slot::Hat, key(Slot::Hat, hat)), (Slot::Skin, skin), (Slot::Body, 0), (Slot::Hair, hair)] {
                    it.wear_part(slot, part);
                }
                it
            };
            let faces = |it: &Character| {
                let limbs = handy(it).1;
                assert!(limbs[Joint::Head as usize].is_sound());
                limbs[Joint::Head as usize].faces().map(|f| f.at).collect::<Vec<_>>()
            };
            let known: std::collections::HashSet<_> = faces(&wears(key(Slot::Hair, "bald"))).iter().map(|at| at.map(|p| p.to_array().map(f32::to_bits))).collect();
            let band = band(true, &wears(0)).unwrap();
            for (hair, part) in Slot::Hair.parts().iter().enumerate() {
                let out = faces(&wears(hair as u8)).iter().filter(|at| !known.contains(&at.map(|p| p.to_array().map(f32::to_bits)))).flatten().filter(|p| band.lets_out(**p)).count();
                assert_eq!(out, 0, "{} with a {hat} on skin {skin}", part.key);
            }
        }
    }

    /// Felt is one of the skins and not a face of its own: whatever one can pick beside it is there to see, eyes in every color too.
    #[test]
    fn felt_shows_every_choice() {
        let drawn = |it: &Character| {
            let (_, limbs, jaw) = speaking(it);
            let corners = limbs.iter().chain([&jaw]).flat_map(Shape::faces).flat_map(|f| [0, 1, 2].map(|i| (f.at[i].to_array().map(f32::to_bits), f.colors[i].map(f32::to_bits))));
            corners.collect::<Vec<_>>()
        };
        let mut gus = cast::look(6);
        for slot in [Slot::Hat, Slot::Glasses, Slot::Face] {
            gus.wear_part(slot, 0);
        }
        for slot in Slot::ALL.into_iter().filter(|s| !matches!(s, Slot::Skin | Slot::Celebration)) {
            let colors = if slot == Slot::Eyes { slot.palette().len() } else { 1 };
            let mut seen = std::collections::HashMap::new();
            for part in 0..slot.parts().len() as u8 {
                let mut it = gus;
                it.wear_part(slot, part);
                for _ in 0..colors {
                    it.step_color(slot, 0, 1);
                    if let Some(twin) = seen.insert(drawn(&it), it.to_text()) {
                        panic!("these look the same on felt:\n{twin}\n{}", it.to_text());
                    }
                }
            }
        }
    }

    /// How many triangles everybody has, from afar and from close by, and every piece of clothing.
    #[test]
    #[ignore]
    fn what_people_cost() {
        let count = |(_, limbs): (Frame, [Shape; JOINTS])| limbs.iter().map(Shape::triangles).sum::<usize>();
        for (who, it) in cast::CAST.iter().enumerate() {
            println!("{}: {} {}", it.name, count(build(&cast::look(who))), count(handy(&cast::look(who))));
        }
        for slot in [Slot::Top, Slot::Bottoms, Slot::Shoes, Slot::Gloves] {
            for part in 0..slot.parts().len() as u8 {
                let mut it = cast::look(0);
                it.wear_part(slot, part);
                let all = [false, true].map(|near| {
                    let mut kit = whole(drawn(&it, Need::All { seated: false }, near, near, has_fingers(&it), (Shows::Open, 1.0)));
                    kit.1[Joint::Head as usize] = Shape::new();
                    count(kit)
                });
                println!("  {slot:?} {}: {} {}", slot.parts()[part as usize].key, all[0], all[1]);
                for _ in 1..it.styles(slot).len() {
                    it.step_style(slot, 1);
                    let mut kit = whole(drawn(&it, Need::All { seated: false }, true, true, has_fingers(&it), (Shows::Open, 1.0)));
                    kit.1[Joint::Head as usize] = Shape::new();
                    println!("    {}: {}", it.style(slot).map_or("", |s| s.0), count(kit));
                }
            }
        }
    }
}
