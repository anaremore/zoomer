//! The four kinds of machines in the casino, and Top Dollah: what they are called, what they look like, who stands on top,
//! and what they have to say. The reels are the same in all but his.

use super::*;

const INK: Rgb = 0x23202E;
const STEEL: Rgb = 0xC9D2D6;
const RUBBER: Rgb = 0x3F3935;
const RED: Rgb = 0xD2452E;

pub struct Character {
    pub name: &'static str,
    /// The body, its trim, and the letters over the glass.
    pub body: Rgb,
    pub trim: Rgb,
    pub glow: Rgb,
    /// What it says when nothing was won.
    lines: &'static [&'static str],
}

pub const ALL: [Character; 4] = [
    Character {
        name: "Mulligan Millions",
        body: 0x2E7D78,
        trim: 0xD99B2B,
        glow: GOLD,
        lines: &[
            "Another pull. We will not tell the handicap committee.",
            "That spin sliced straight into the parking lot.",
            "Take a mulligan. Your bumper already took three.",
            "Smooth swing. Terrible alignment. Classic you.",
            "You park like you putt. Three feet short and crooked.",
            "Close to par, if par were twelve.",
            "The valet asked if your alignment is a joke.",
            "Nice recovery. Still out of bounds though.",
        ],
    },
    Character {
        name: "Tow Money",
        body: 0xC96E4B,
        trim: 0xE8A838,
        glow: 0xFF9A4A,
        lines: &[
            "Hook is warm. Leave the transmission in neutral.",
            "That spin had the traction of bald summer tires.",
            "We charge extra if it is stuck in a sand trap.",
            "Your luck just threw a rod on the back nine.",
            "No need to steer. You were not using it anyway.",
            "Flat tire, flat wallet. We can fix one of those.",
            "That sounded expensive. Do have it looked at.",
            "We towed your last cart out of the water hazard.",
        ],
    },
    Character {
        name: "Bunker Buster",
        body: 0xD99B2B,
        trim: 0x4A4440,
        glow: AQUA,
        lines: &[
            "Digging deeper rarely fixes a bad lie.",
            "You found the only sand trap in a paved lot.",
            "Low gear, high hopes, zero forward progress.",
            "That reel bounced like a cart off a curb.",
            "Something shiny was down there. It moved.",
            "Heavy machinery is no substitute for a clean drive.",
            "Three gears forward and you still backed into a palm.",
            "Sand in the gearbox. Story of your afternoon.",
        ],
    },
    Character {
        name: "Fore!closure",
        body: 0x35809A,
        trim: 0xDDD0BA,
        glow: LIGHT,
        lines: &[
            "Sign here. The house already measured your trunk.",
            "Your credit score just missed a two-foot putt.",
            "That spin is now property of the desert.",
            "We accept style points, keys, and spare tires.",
            "Notice of default. Please shift gently next time.",
            "Late on the turn, late on the payment.",
            "The bank appreciates your generous donation.",
            "Your hood ornament looks lovely on our mantel.",
        ],
    },
];

/// There is only one of these, see `sim::casino::DOLLAH`.
static TOP: Character = Character {
    name: "Top Dollah",
    body: 0xFBF0DC,
    trim: 0xFFB838,
    glow: 0xFFE49A,
    lines: &[
        "Pull quietly. I am asleep.",
        "Leather seats. Rubber luck.",
        "I would lend you some. I won't.",
        "The top is down. So are you.",
    ],
};

/// Which of the kinds a machine is: 0 to 3 in turn, and 4 for Top Dollah.
pub fn kind(machine: usize) -> usize {
    if machine == casino::DOLLAH { ALL.len() } else { machine % ALL.len() }
}

pub fn of(machine: usize) -> &'static Character {
    ALL.get(kind(machine)).unwrap_or(&TOP)
}

/// What a machine says about a pull, if it can be bothered. It never asks for another one.
pub fn remark(machine: usize, pull: u32, stops: [u8; 3], brings: u32) -> Option<&'static str> {
    use protocol::slots::{Symbol, shown};
    let count = |what: Symbol| shown(machine, stops).into_iter().filter(|s| *s == what).count();
    if count(Symbol::Albatross) == 2 {
        return Some("Two albatrosses. The third one saw you drive.");
    }
    if brings == 1 {
        return Some("Lemon law. Money back.");
    }
    if brings >= 15 {
        return Some(["The house is thrilled for you. Truly.", "Well played. It was not, but well played.", "Somebody call the valet. This one can tip."][pull as usize % 3]);
    }
    (brings == 0 && pull.is_multiple_of(3)).then(|| of(machine).lines).map(|all| all[(pull / 3) as usize % all.len()])
}

/// The cabinet, without its glass. The front is towards +z.
pub fn cabinet(m: &mut Shape, machine: usize) {
    let who = of(machine);
    m.cube(v(0.0, 0.45, -0.35), v(0.86, 0.9, 0.6), who.body);
    m.block((0.9, 1.75), (0.43, -0.66, -0.05), (0.43, -0.66, -0.22), CREAM);
    m.cube(v(0.0, 1.98, -0.42), v(0.86, 0.46, 0.44), who.body);
    m.cube(v(0.0, 0.93, 0.0), v(0.9, 0.1, 0.34), who.trim);
    m.cube(v(0.0, 0.3, -0.04), v(0.5, 0.16, 0.12), CHROME);
    let front = -0.045;
    match kind(machine) {
        0 => {
            // Diamonds as on a sweater, and shoulders in steps.
            for i in 0..5 {
                let c = v(-0.32 + i as f32 * 0.16, 0.62, front);
                m.quad(c - Vec3::Y * 0.10, c + Vec3::X * 0.07, c + Vec3::Y * 0.10, c - Vec3::X * 0.07, if i % 2 == 0 { CREAM } else { who.trim });
            }
            m.cube(v(0.0, 2.235, -0.42), v(0.66, 0.06, 0.38), who.trim);
        }
        1 => {
            for i in 0..5 {
                let x = -0.38 + i as f32 * 0.17;
                m.quad(v(x, 0.50, front), v(x + 0.085, 0.50, front), v(x + 0.165, 0.74, front), v(x + 0.08, 0.74, front), if i % 2 == 0 { who.trim } else { RUBBER });
            }
            for side in [-1.0, 1.0] {
                m.cube(v(side * 0.39, 0.12, -0.02), v(0.10, 0.24, 0.12), RUBBER);
            }
            m.cube(v(0.0, 2.235, -0.40), v(0.88, 0.05, 0.52), RUBBER);
        }
        2 => {
            for side in [-1.0f32, 1.0] {
                m.cube(v(side * 0.36, 0.13, -0.02), v(0.13, 0.26, 0.16), who.trim);
                for y in [0.06, 0.13, 0.20] {
                    m.cube(v(side * 0.36, y, 0.065), v(0.135, 0.018, 0.012), 0x8A8078);
                }
                m.rod(v(side * 0.41, 1.75, -0.16), v(side * 0.41, 2.26, -0.16), 0.022, 5, who.trim);
            }
            m.rod(v(-0.41, 2.26, -0.16), v(0.41, 2.26, -0.16), 0.022, 5, who.trim);
            m.quad(v(-0.25, 0.50, front), v(0.25, 0.50, front), v(0.29, 0.74, front), v(-0.29, 0.74, front), STEEL);
        }
        3 => {
            for i in 0..5 {
                m.cube(v(-0.36 + i as f32 * 0.18, 0.62, -0.04), v(0.05, 0.34, 0.03), who.trim);
            }
            m.cube(v(0.0, 2.235, -0.42), v(0.9, 0.05, 0.5), who.trim);
            let (a, b, c) = (v(-0.43, 2.26, -0.2), v(0.43, 2.26, -0.2), v(0.0, 2.40, -0.2));
            m.tri(a, b, c, who.trim);
            let back = Vec3::Z * -0.10;
            m.tri(b + back, a + back, c + back, who.trim).quad(a, c, c + back, a + back, who.trim).quad(c, b, b + back, c + back, who.trim);
        }
        _ => {}
    }
    m.glowing();
    signs::sheet(m, v(0.0, 1.98, -0.195), (0.78, 0.38), Corner::Round(0.02), who.glow);
    signs::sheet(m, v(0.0, 1.98, -0.190), (0.75, 0.35), Corner::Round(0.015), 0x2B2140);
    let (first, second) = who.name.split_once(' ').unwrap_or(("Fore!", "closure"));
    write(m, Face::Slab, first, v(0.0, 2.055, -0.184), 0.15, 0.66, who.glow);
    write(m, Face::Slab, second, v(0.0, 1.905, -0.184), 0.15, 0.66, LIGHT);
    for k in 0..4 {
        m.cube(v(-0.27 + k as f32 * 0.18, 0.99, 0.06), v(0.1, 0.03, 0.08), [GOLD, AQUA, LIGHT, 0xFF9A4A][k]);
    }
    m.lit();
    // The gate of the shifter.
    m.cube(v(0.475, 1.02, -0.22), v(0.09, 0.05, 0.18), STEEL);
    m.cube(v(0.475, 1.047, -0.22), v(0.03, 0.006, 0.13), INK);
}

/// Where the lever begins.
pub fn lever_at() -> Vec3 {
    v(0.475, 1.05, -0.24)
}

/// A gear lever, from where it turns. That of Top Dollah is like the first.
pub fn lever(kind: usize) -> Shape {
    let mut m = Shape::new();
    let long = [0.50, 0.56, 0.46, 0.52][kind % 4];
    let top = v(0.0, long, 0.0);
    m.lathe(Vec3::ZERO, &[(0.042, 0.0), (0.034, 0.03), (0.036, 0.04), (0.024, 0.08), (0.0, 0.085)], 8, |_| RUBBER);
    m.rod(Vec3::ZERO, top, 0.016, 6, CHROME);
    match kind % 4 {
        0 => _ = m.sphere(top, Vec3::splat(0.058), (6, 10), |_, _| 0xFBF4E4),
        1 => {
            m.cube(top, v(0.05, 0.10, 0.05), RUBBER);
            m.cube(top + v(0.0, 0.06, 0.0), v(0.07, 0.03, 0.07), 0xE8A838);
        }
        2 => {
            m.rod(top - Vec3::X * 0.09, top + Vec3::X * 0.09, 0.024, 7, 0xE8A838);
            for side in [-1.0, 1.0] {
                m.sphere(top + Vec3::X * side * 0.09, Vec3::splat(0.032), (4, 7), |_, _| RUBBER);
            }
        }
        _ => {
            // The hammer of an auctioneer.
            m.rod(top - Vec3::Z * 0.075, top + Vec3::Z * 0.075, 0.036, 9, 0xD99B2B);
            for side in [-1.0f32, 1.0] {
                m.rod(top + Vec3::Z * side * 0.055, top + Vec3::Z * side * 0.085, 0.043, 9, 0x7C4530);
            }
        }
    }
    m
}

/// Who stands on top: from the middle of the roof, half a meter high.
pub fn figure(kind: usize) -> Shape {
    let mut m = Shape::new();
    match kind % 4 {
        0 => {
            // A golf ball of good family.
            m.lathe(Vec3::ZERO, &[(0.17, 0.0), (0.17, 0.03), (0.10, 0.05), (0.08, 0.09), (0.0, 0.09)], 12, |_| 0xD99B2B);
            let c = v(0.0, 0.25, 0.0);
            m.sphere(c, Vec3::splat(0.165), (8, 14), |_, _| 0xFBF4E4);
            m.lathe(c + Vec3::Y * 0.055, &[(0.164, 0.0), (0.160, 0.045), (0.0, 0.045)], 14, |_| 0x2E7D78);
            m.block((c.y + 0.052, c.y + 0.066), (0.12, 0.10, 0.26), (0.12, 0.10, 0.26), 0xD99B2B);
            for side in [-1.0f32, 1.0] {
                m.sphere(c + v(side * 0.055, 0.015, 0.150), v(0.024, 0.030, 0.016), (4, 7), |_, _| INK);
                m.rod(c + v(side * 0.02, -0.040, 0.166), c + v(side * 0.095, -0.062, 0.145), 0.014, 5, STEEL);
                m.rod(c + v(side * 0.095, -0.062, 0.145), c + v(side * 0.120, -0.035, 0.130), 0.010, 5, STEEL);
                let tie = c + v(0.0, -0.140, 0.130);
                let (a, b) = (tie + v(side * 0.075, 0.032, 0.0), tie + v(side * 0.075, -0.032, 0.0));
                if side > 0.0 { m.tri(tie, b, a, 0xC96E4B) } else { m.tri(tie, a, b, 0xC96E4B) };
            }
        }
        1 => {
            // The smallest tow truck in the state.
            for (x, z) in [(-0.17, 0.10), (0.15, 0.10), (-0.17, -0.10), (0.15, -0.10)] {
                m.rod(v(x, 0.055, z - 0.025), v(x, 0.055, z + 0.025), 0.055, 10, RUBBER);
                m.rod(v(x, 0.055, z - 0.028), v(x, 0.055, z + 0.028), 0.026, 8, STEEL);
            }
            m.cube(v(0.0, 0.10, 0.0), v(0.52, 0.06, 0.19), RUBBER);
            m.cube(v(0.20, 0.155, 0.0), v(0.14, 0.08, 0.18), 0xE8A838);
            m.cube(v(0.075, 0.20, 0.0), v(0.13, 0.17, 0.18), 0xC96E4B);
            m.cube(v(0.080, 0.235, 0.0), v(0.135, 0.06, 0.150), 0x1E3440);
            m.cube(v(0.075, 0.235, 0.0), v(0.09, 0.06, 0.185), 0x1E3440);
            m.cube(v(0.28, 0.11, 0.0), v(0.03, 0.05, 0.21), STEEL);
            m.cube(v(-0.12, 0.145, 0.0), v(0.25, 0.03, 0.18), 0xC96E4B);
            let tip = v(-0.27, 0.36, 0.0);
            for side in [-1.0, 1.0] {
                m.rod(v(-0.03, 0.15, side * 0.07), tip, 0.012, 5, 0xE8A838);
            }
            m.rod(tip, tip - Vec3::Y * 0.14, 0.006, 4, INK);
            m.rod(tip - v(0.0, 0.18, 0.022), tip - v(0.0, 0.18, -0.022), 0.045, 9, RUBBER);
            m.glowing();
            m.lathe(v(0.075, 0.285, 0.0), &[(0.024, 0.0), (0.024, 0.03), (0.0, 0.045)], 8, |_| 0xFFB838);
            for side in [-1.0, 1.0] {
                m.cube(v(0.272, 0.165, side * 0.06), v(0.012, 0.03, 0.03), LIGHT);
            }
        }
        2 => {
            // A bulldozer on a bunker of its own.
            m.lathe(Vec3::ZERO, &[(0.33, 0.0), (0.28, 0.035), (0.12, 0.060), (0.0, 0.065)], 14, |_| 0xE0B983);
            for side in [-1.0f32, 1.0] {
                m.cube(v(-0.03, 0.105, side * 0.085), v(0.26, 0.085, 0.05), 0x4A4440);
                for x in [-0.11, -0.03, 0.05] {
                    m.rod(v(x, 0.105, side * 0.085 - 0.029), v(x, 0.105, side * 0.085 + 0.029), 0.024, 8, 0xD99B2B);
                }
                m.rod(v(0.06, 0.13, side * 0.10), v(0.17, 0.10, side * 0.10), 0.010, 5, RUBBER);
                m.rod(v(-0.13, 0.17, side * 0.055), v(-0.13, 0.33, side * 0.055), 0.008, 4, RUBBER);
                m.rod(v(-0.01, 0.17, side * 0.055), v(-0.01, 0.33, side * 0.055), 0.008, 4, RUBBER);
            }
            m.cube(v(0.05, 0.175, 0.0), v(0.13, 0.08, 0.10), 0xD99B2B);
            m.cube(v(-0.07, 0.155, 0.0), v(0.13, 0.04, 0.12), 0xD99B2B);
            m.cube(v(-0.07, 0.335, 0.0), v(0.16, 0.016, 0.14), 0xD99B2B);
            m.lathe(v(0.075, 0.21, 0.025), &[(0.010, 0.0), (0.010, 0.09), (0.0, 0.09)], 6, |_| RUBBER);
            m.sphere(v(-0.07, 0.245, 0.0), Vec3::splat(0.042), (5, 8), |_, _| 0xF0DFC4);
            m.cube(v(-0.055, 0.268, 0.0), v(0.10, 0.012, 0.075), 0x2E7D78);
            m.cube(v(0.185, 0.105, 0.0), v(0.022, 0.12, 0.26), STEEL);
            m.rod(v(-0.24, 0.03, -0.10), v(-0.24, 0.36, -0.10), 0.007, 4, CREAM);
            m.tri(v(-0.24, 0.36, -0.10), v(-0.24, 0.27, -0.10), v(-0.13, 0.315, -0.10), RED);
            m.tri(v(-0.24, 0.36, -0.102), v(-0.13, 0.315, -0.102), v(-0.24, 0.27, -0.102), RED);
        }
        _ => {
            // Somebody's home, until this morning.
            m.cube(v(0.0, 0.10, 0.0), v(0.58, 0.04, 0.32), 0x5E8A5C);
            m.cube(v(-0.08, 0.20, -0.04), v(0.28, 0.17, 0.18), 0xF0DFC4);
            for side in [-1.0f32, 1.0] {
                let at = Transform::from_xyz(-0.08 + side * 0.085, 0.315, -0.03).with_rotation(Quat::from_rotation_z(side * 0.24));
                let mut roof = Shape::new();
                roof.cube(Vec3::ZERO, v(0.20, 0.022, 0.25), 0x2E7D78);
                m.add(&roof, at);
            }
            m.cube(v(-0.17, 0.36, -0.07), v(0.045, 0.12, 0.05), 0xC96E4B);
            m.cube(v(-0.08, 0.175, 0.053), v(0.055, 0.115, 0.012), 0x7C4530);
            m.glowing();
            for x in [-0.165, 0.005] {
                m.cube(v(x, 0.215, 0.053), v(0.055, 0.055, 0.012), LIGHT);
            }
            m.lit();
            m.rod(v(0.19, 0.12, 0.08), v(0.19, 0.32, 0.08), 0.010, 5, RUBBER);
            m.cube(v(0.19, 0.27, 0.092), v(0.17, 0.10, 0.016), RED);
            let mut word = Shape::new();
            write(&mut word, Face::Slab, "GONE", Vec3::ZERO, 0.06, 0.14, CREAM);
            m.add(&word, Transform::from_xyz(0.19, 0.27, 0.104));
        }
    }
    m
}
