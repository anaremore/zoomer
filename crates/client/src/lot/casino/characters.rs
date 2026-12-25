//! The four kinds of machines in the casino: what they are called, what they look like, who stands on top, and what they
//! have to say. The reels are the same in all of them.

use protocol::slots::{REEL, STAKE, Symbol, THREE, pays};

use super::{glass::Size, symbols::{INK, symbol}, *};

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
    lines: [&'static str; 8],
}

pub const ALL: [Character; 4] = [
    Character {
        name: "Mulligan Millions",
        body: 0x2E7D78,
        trim: 0xD99B2B,
        glow: GOLD,
        lines: [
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
        lines: [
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
        lines: [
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
        lines: [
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

/// Which of them a machine is.
pub fn kind(machine: usize) -> usize {
    machine % ALL.len()
}

pub fn of(machine: usize) -> &'static Character {
    &ALL[kind(machine)]
}

/// What a machine says about a pull, if it can be bothered. It never asks for another one.
pub fn remark(machine: usize, pull: u32, stops: [u8; 3], brings: u32) -> Option<&'static str> {
    let count = |what: Symbol| stops.iter().filter(|s| REEL[usize::from(**s) % 20] == what).count();
    if count(Symbol::Albatross) == 2 {
        return Some("Two albatrosses. The third one saw you drive.");
    }
    if Size::of(brings) >= Some(Size::Good) {
        return Some(["The house is thrilled for you. Truly.", "Well played. It was not, but well played.", "Somebody call the valet. This one can tip."][pull as usize % 3]);
    }
    (brings == 0 && pull.is_multiple_of(3)).then(|| of(machine).lines[(pull / 3) as usize % 8])
}

/// The front of the lower half, where the belly is.
const FRONT: f32 = -0.05;
/// Before this lies the list of whoever plays, so the names stay behind it.
const NAME: f32 = -0.190;
const DARK: Rgb = 0x2B2140;
const BRIGHT: Rgb = 0xF4F1E6;
const SMOKE: Rgb = 0x4C5663;
const SKIN: Rgb = 0xFBF4E4;
/// Its shade, and its dents.
const SHADE: Rgb = 0xDCC6A4;

/// A body from the floor up, of rows with a height, half a width, and where its front is. It has no back and no bottom.
fn tower(m: &mut Shape, rows: &[(f32, f32, f32)], back: f32, color: impl Fn(usize) -> (Rgb, Rgb)) {
    for (i, two) in rows.windows(2).enumerate() {
        let [(y, w, z), (up, top, far)] = [two[0], two[1]];
        let (front, side) = color(i);
        m.quad(v(-w, y, z), v(w, y, z), v(top, up, far), v(-top, up, far), front);
        if up > y || w != top {
            m.quad(v(w, y, z), v(w, y, back), v(top, up, back), v(top, up, far), side);
            m.quad(v(-w, y, back), v(-w, y, z), v(-top, up, far), v(-top, up, back), side);
        }
    }
}

/// A board with this outline, counter-clockwise, that goes back from its front. Nobody sees it from below.
fn plate(m: &mut Shape, dots: &[(f32, f32)], (back, front): (f32, f32), face: Option<Rgb>, side: Rgb) {
    let at = |i: usize, z: f32| v(dots[i % dots.len()].0, dots[i % dots.len()].1, z);
    for i in 0..dots.len() {
        let (a, b) = (at(i, front), at(i + 1, front));
        if (b - a).normalize_or_zero().x < 0.9 {
            m.quad(at(i, back), at(i + 1, back), b, a, side);
        }
        if let Some(face) = face.filter(|_| i > 0 && i + 1 < dots.len()) {
            m.tri(at(0, front), a, b, face);
        }
    }
}

/// A box with only what one sees of it here: no back and no bottom.
fn crate_of(m: &mut Shape, (x, w): (f32, f32), (low, high): (f32, f32), (back, front): (f32, f32), color: Rgb) {
    let mut one = Shape::new();
    tower(&mut one, &[(low, w, front), (high, w, front), (high, w, back)], back, |_| (color, color));
    m.add(&one, Transform::from_xyz(x, 0.0, 0.0));
}

fn crate_at(m: &mut Shape, c: Vec3, size: Vec3, color: Rgb) {
    let h = size / 2.0;
    crate_of(m, (c.x, h.x), (c.y - h.y, c.y + h.y), (c.z - h.z, c.z + h.z), color);
}

/// A rectangle that faces whoever plays.
fn pane(m: &mut Shape, x: (f32, f32), y: (f32, f32), z: f32, color: Rgb) {
    m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
}

/// Round and flat, with as few faces as it takes.
fn dot(m: &mut Shape, at: Vec3, r: f32, sides: usize, color: Rgb) {
    let p = |i: usize| at + (Vec2::from_angle((i as f32 + 0.5) / sides as f32 * TAU) * r).extend(0.0);
    for i in 1..sides - 1 {
        m.tri(p(0), p(i), p(i + 1), color);
    }
}

/// Bands as chrome has them where nothing is mirrored: the sky, metal, the ground, metal.
fn chrome(m: &mut Shape, x: (f32, f32), y: (f32, f32), z: f32) {
    let mut from = y.0;
    for (share, color) in [(0.34, 0x9FB0B8), (0.50, SMOKE), (0.74, STEEL), (1.0, BRIGHT)] {
        let to = mix(y.0, y.1, share);
        pane(m, x, (from, to), z, color);
        from = to;
    }
}

/// What was left in a tray, lying against its back. There is a tee on every coin.
fn coins(m: &mut Shape, machine: usize, most: usize, wide: f32, at: Vec3) {
    let count = [3, 7, 2, 5][(machine / 4 + machine) % 4].min(most);
    let lies = Quat::from_rotation_x(-0.75);
    for k in 0..count {
        let second = k >= 4;
        let x = if second { (k as f32 - 5.0) * 0.32 } else { (k as f32 + 0.5) / count.min(4) as f32 * 2.0 - 1.0 } + (rand(machine as i32, k as i32 + 40) - 0.5) * 0.16;
        let at = at + v(x * wide, if second { 0.026 } else { 0.0 }, if second { 0.012 } else { 0.0 }) + lies * Vec3::Z * k as f32 * 0.012;
        let mut one = Shape::new();
        dot(&mut one, Vec3::ZERO, 0.042, 6, 0xA8641A);
        dot(&mut one, Vec3::Z * 0.004, 0.032, 6, 0xFFD166);
        one.tri(v(-0.013, 0.013, 0.008), v(0.0, -0.019, 0.008), v(0.013, 0.013, 0.008), 0xA8641A);
        m.add(&one, Transform::from_translation(at).with_rotation(lies * Quat::from_rotation_z((rand(machine as i32, k as i32) - 0.5) * 1.2)));
    }
}

/// A slip of paper that nobody came back for, out of every third machine.
fn ticket(m: &mut Shape, machine: usize, at: Vec3) {
    if machine % 3 != 1 {
        return;
    }
    let p = |x: f32, y: f32, z: f32| at + v(x, y, z);
    m.quad(p(-0.035, -0.035, 0.030), p(0.035, -0.035, 0.030), p(0.035, 0.0, 0.0), p(-0.035, 0.0, 0.0), 0xFFFDF2);
    m.quad(p(-0.030, -0.110, 0.022), p(0.040, -0.105, 0.022), p(0.035, -0.035, 0.030), p(-0.035, -0.035, 0.030), 0xEFE3C8);
    m.quad(p(-0.020, -0.075, 0.032), p(0.026, -0.073, 0.032), p(0.026, -0.060, 0.034), p(-0.020, -0.062, 0.034), 0xB8453A);
}

/// Where the hands are: a desk that leans towards whoever sits there, three small buttons and the one that counts.
fn deck(m: &mut Shape, wide: f32, (top, edge, line): (Rgb, Rgb, Rgb), big: Rgb) {
    let (low, high) = ((0.955, 0.17), (1.015, 0.02));
    m.quad(v(-wide, low.0, low.1), v(wide, low.0, low.1), v(wide, high.0, high.1), v(-wide, high.0, high.1), top);
    m.quad(v(-wide, 0.865, 0.145), v(wide, 0.865, 0.145), v(wide, low.0, low.1), v(-wide, low.0, low.1), edge);
    for side in [-1.0f32, 1.0] {
        let q = [v(side * wide, 0.865, 0.145), v(side * wide, 0.865, FRONT), v(side * wide, high.0, FRONT), v(side * wide, high.0, high.1), v(side * wide, low.0, low.1)];
        for i in 1..4 {
            if side > 0.0 { m.tri(q[0], q[i], q[i + 1], edge) } else { m.tri(q[0], q[i + 1], q[i], edge) };
        }
    }
    let on = Transform::from_xyz(0.0, 0.985, 0.095).with_rotation(Quat::from_rotation_x(0.3805));
    let mut keys = Shape::new();
    keys.block_at(0.235, (0.0, 0.016), (0.112, -0.060, 0.060), (0.104, -0.052, 0.052), BRIGHT);
    keys.glowing();
    keys.block_at(0.235, (0.016, 0.042), (0.092, -0.042, 0.042), (0.080, -0.030, 0.030), signs::fade(big, 0x3A1030, 0.35));
    pane_up(&mut keys, 0.235, (0.074, 0.024), 0.046, big);
    for (k, color) in [GOLD, AQUA, 0xFF9A4A].into_iter().enumerate() {
        let x = -0.335 + k as f32 * 0.145;
        keys.block_at(x, (0.0, 0.028), (0.056, -0.040, 0.040), (0.046, -0.028, 0.028), signs::fade(color, 0x3A1030, 0.30));
        pane_up(&mut keys, x, (0.042, 0.024), 0.032, color);
    }
    m.add(&keys, on);
    m.glowing();
    pane(m, (-wide + 0.02, wide - 0.02), (0.890, 0.902), 0.158, line);
    m.lit();
}

/// Lies on the desk.
fn pane_up(m: &mut Shape, x: f32, (w, d): (f32, f32), y: f32, color: Rgb) {
    m.floor((x - w, x + w), (-d, d), y, color);
}

/// The cabinet, without its glass. The front is towards +z. Each kind is a thing of its own: a cup, a truck, a digger
/// and a house.
pub fn cabinet(m: &mut Shape, machine: usize) {
    match kind(machine) {
        0 => trophy(m, machine),
        1 => truck(m, machine),
        2 => digger(m, machine),
        _ => house(m, machine),
    }
    m.lit();
    // The gate of the shifter, as far out as it is.
    let x = lever_at(kind(machine)).x;
    m.cube(v(x / 2.0 + 0.2325, 1.02, -0.22), v(x - 0.385, 0.05, 0.18), STEEL);
    pane_up_at(m, v(x, 1.049, -0.22), (0.015, 0.065), INK);
}

fn pane_up_at(m: &mut Shape, at: Vec3, (w, d): (f32, f32), color: Rgb) {
    m.floor((at.x - w, at.x + w), (at.z - d, at.z + d), at.y, color);
}

/// An arch around the names, as wide as this on each side, from the lower right to the lower left.
pub fn arch(r: f32) -> Vec<(f32, f32)> {
    let mut all = vec![(r, 1.765)];
    all.extend((0..=11).map(|i| i as f32 / 11.0 * PI).map(|a| (a.cos() * r, 1.875 + a.sin() * r)));
    all.push((-r, 1.765));
    all
}

/// What the committee gives to whoever took the most mulligans.
fn trophy(m: &mut Shape, machine: usize) {
    let who = &ALL[0];
    let (light, deep, brass) = (0x4FA79B, 0x1F5C5A, who.trim);
    // On a plinth, as anything that was won.
    tower(m, &[(0.0, 0.45, 0.05), (0.10, 0.45, 0.05), (0.10, 0.43, 0.02), (0.15, 0.43, 0.02), (0.15, 0.39, FRONT)], -0.62, |i| [(0x5F3324, 0x5F3324), (0x8C5238, 0x8C5238), (brass, brass), (GOLD, GOLD)][i]);
    tower(m, &[(0.15, 0.39, FRONT), (0.90, 0.39, FRONT), (1.76, 0.42, -0.22)], -0.62, |_| (deep, who.body));
    for side in [-1.0f32, 1.0] {
        // Fluted, as the clubhouse is.
        crate_of(m, (side * 0.395, 0.050), (0.15, 0.87), (FRONT, -0.005), who.body);
        pane(m, (side * 0.395 - 0.032, side * 0.395 - 0.012), (0.19, 0.83), 0.0, light);
        pane(m, (side * 0.395 + 0.008, side * 0.395 + 0.020), (0.19, 0.83), 0.0, light);
    }
    let [wide, step, inside] = [0.445, 0.405, 0.375].map(arch);
    plate(m, &wide, (-0.62, -0.235), None, who.body);
    plate(m, &step, (-0.235, -0.140), None, 0xB87A1E);
    let ring = |m: &mut Shape, a: &[(f32, f32)], b: &[(f32, f32)], (from, to): (f32, f32), color: &dyn Fn(usize) -> Rgb| {
        for i in 0..a.len() - 1 {
            let (a, b) = ([a[i], a[i + 1]].map(|p| v(p.0, p.1, from)), [b[i], b[i + 1]].map(|p| v(p.0, p.1, to)));
            m.quad(b[0], a[0], a[1], b[1], color(i));
        }
    };
    ring(m, &wide, &step, (-0.235, -0.235), &|_| light);
    ring(m, &step, &inside, (-0.140, -0.140), &|i| if (4..9).contains(&i) { 0xFFD166 } else { brass });
    for (l, r, back, front) in [(0.405, 0.445, -0.62, -0.235), (-0.445, -0.405, -0.62, -0.235), (0.375, 0.405, -0.235, -0.140), (-0.405, -0.375, -0.235, -0.140)] {
        // Whoever sits looks at it from below.
        m.quad(v(l, 1.765, back), v(r, 1.765, back), v(r, 1.765, front), v(l, 1.765, front), deep);
    }
    m.glowing();
    ring(m, &inside, &inside, (-0.140, NAME - 0.004), &|_| 0x8A4A1E);
    // The sun behind the name.
    let low = v(0.0, 1.765, NAME - 0.004);
    for (i, two) in inside.windows(2).enumerate() {
        m.tri(low, v(two[0].0, two[0].1, low.z), v(two[1].0, two[1].1, low.z), if i % 2 == 0 { 0x241A40 } else { 0x3F3158 });
    }
    write(m, Face::Slab, "Mulligan", v(0.0, 2.050, NAME), 0.225, 0.66, GOLD);
    write(m, Face::Slab, "Millions", v(0.0, 1.875, NAME), 0.225, 0.69, LIGHT);
    m.lit();
    deck(m, 0.44, (who.body, deep, GOLD), 0xFF5A45);
    // Last light on the ninth: it went past the hole, and it still counts.
    signs_frame(m, (0.325, 0.40, 0.835), brass);
    m.glowing();
    let z = |layer: i32| FRONT + 0.006 + layer as f32 * 0.004;
    pane(m, (-0.325, 0.325), (0.60, 0.835), z(0), 0xF4813A);
    pane(m, (-0.325, 0.325), (0.40, 0.60), z(0), 0x2F7D5E);
    let sun = |r: f32, i: usize| v(-0.10 + (i as f32 / 8.0 * PI).cos() * r, 0.60 + (i as f32 / 8.0 * PI).sin() * r, 0.0);
    for i in 0..8 {
        m.tri(v(-0.10, 0.60, z(2)), sun(0.105, i) + Vec3::Z * z(2), sun(0.105, i + 1) + Vec3::Z * z(2), 0xFFF0B0);
    }
    for i in [0, 2, 4, 6] {
        m.tri(v(-0.10, 0.60, z(1)), sun(0.21, i) + Vec3::Z * z(1), sun(0.21, i + 1) + Vec3::Z * z(1), 0xFFB648);
    }
    m.quad(v(-0.325, 0.40, z(3)), v(0.325, 0.40, z(3)), v(0.325, 0.60, z(3)), v(-0.325, 0.535, z(3)), 0x4FA060);
    m.tri(v(0.095, 0.505, z(4)), v(0.215, 0.505, z(4)), v(0.155, 0.518, z(4)), INK).tri(v(0.215, 0.505, z(4)), v(0.095, 0.505, z(4)), v(0.155, 0.492, z(4)), INK);
    pane(m, (0.151, 0.161), (0.505, 0.77), z(5), LIGHT);
    m.tri(v(0.161, 0.77, z(5)), v(0.161, 0.67, z(5)), v(0.28, 0.72, z(5)), RED);
    for (x, y) in [(-0.26, 0.425), (-0.165, 0.455), (-0.07, 0.48), (0.025, 0.495)] {
        m.quad(v(x, y, z(5)), v(x + 0.055, y + 0.012, z(5)), v(x + 0.055, y + 0.024, z(5)), v(x, y + 0.012, z(5)), LIGHT);
    }
    dot(m, v(0.265, 0.485, z(5)), 0.030, 8, 0xFFFFFF);
    m.lit();
    tray(m, 0.27, (brass, 0xB87A1E));
    coins(m, machine, 3, 0.19, v(0.0, 0.275, 0.035));
    ticket(m, machine, v(-0.365, 0.76, 0.004));
}

/// A frame around the picture on the belly: half its width, and from where to where it goes.
fn signs_frame(m: &mut Shape, (w, low, high): (f32, f32, f32), color: Rgb) {
    let (t, z) = (0.018, FRONT + 0.022);
    crate_at(m, v(0.0, low - t / 2.0, z - 0.011), v(w * 2.0 + t * 2.0, t, 0.022), color);
    crate_at(m, v(0.0, high + t / 2.0, z - 0.011), v(w * 2.0 + t * 2.0, t, 0.022), color);
}

/// A basin for what comes out, with a dark throat over it.
fn tray(m: &mut Shape, w: f32, (color, side): (Rgb, Rgb)) {
    let (low, high, out) = (0.17, 0.275, 0.090);
    pane(m, (-w, w), (0.20, 0.365), FRONT + 0.004, 0x1A1426);
    m.quad(v(-w + 0.02, low, out - 0.03), v(w - 0.02, low, out - 0.03), v(w, high, out), v(-w, high, out), color);
    m.quad(v(-w, high, out), v(w, high, out), v(w - 0.025, high, out - 0.025), v(-w + 0.025, high, out - 0.025), 0xFFD98A);
    for s in [-1.0f32, 1.0] {
        let q = [v(s * (w - 0.02), low, out - 0.03), v(s * w, low, FRONT), v(s * w, high, FRONT), v(s * w, high, out)];
        if s > 0.0 { m.quad(q[0], q[1], q[2], q[3], side) } else { m.quad(q[1], q[0], q[3], q[2], side) };
        let t = [v(s * (w - 0.025), high, out - 0.025), v(s * w, high, out), v(s * w, high, FRONT), v(s * (w - 0.025), high, FRONT)];
        if s > 0.0 { m.quad(t[0], t[1], t[2], t[3], color) } else { m.quad(t[1], t[0], t[3], t[2], color) };
    }
    m.quad(v(-w + 0.025, 0.225, out - 0.025), v(w - 0.025, 0.225, out - 0.025), v(w - 0.025, 0.300, FRONT + 0.008), v(-w + 0.025, 0.300, FRONT + 0.008), 0x3A2840);
}

/// It came for your car and stayed.
fn truck(m: &mut Shape, machine: usize) {
    let who = &ALL[1];
    let (deep, shade) = (0x8E4632, 0xA85A3C);
    tower(m, &[(0.0, 0.34, -0.13), (0.14, 0.34, -0.13)], -0.62, |_| (INK, INK));
    tower(m, &[(0.14, 0.37, FRONT), (0.90, 0.40, FRONT), (1.76, 0.42, -0.22), (1.76, 0.365, -0.185), (2.20, 0.335, -0.215)], -0.62, |i| (if i == 1 { deep } else { who.body }, [shade, who.body, shade, who.body][i]));
    for side in [-1.0f32, 1.0] {
        let x = side * 0.385;
        // A fender over a tire, which has white on its wall.
        m.block_at(x, (0.0, 0.31), (0.052, -0.33, 0.055), (0.052, -0.35, 0.075), RUBBER);
        m.quad(v(x - 0.068, 0.30, 0.10), v(x + 0.068, 0.30, 0.10), v(x + 0.068, 0.43, 0.085), v(x - 0.068, 0.43, 0.085), who.body);
        m.quad(v(x - 0.068, 0.43, 0.085), v(x + 0.068, 0.43, 0.085), v(x + 0.050, 0.485, 0.0), v(x - 0.050, 0.485, 0.0), signs::fade(who.body, 0xFFE0B0, 0.35));
        let out = |z: f32, y: f32| v(side * 0.453, y, z);
        let arc = [out(0.10, 0.30), out(-0.40, 0.30), out(-0.33, 0.42), out(-0.05, 0.49), out(0.0, 0.485), out(0.085, 0.43)];
        for i in 1..5 {
            if side > 0.0 { m.tri(arc[0], arc[i], arc[i + 1], who.trim) } else { m.tri(arc[0], arc[i + 1], arc[i], who.trim) };
        }
        let mut wheel = Shape::new();
        for (k, (r, color)) in [(0.165, RUBBER), (0.120, BRIGHT), (0.085, RUBBER), (0.055, STEEL)].into_iter().enumerate() {
            dot(&mut wheel, Vec3::Z * k as f32 * 0.004, r, 10, color);
        }
        m.add(&wheel, Transform::from_xyz(side * 0.440, 0.165, -0.12).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
        // Pipes behind the cab: what one sees of it over everybody's heads.
        m.rod(v(side * 0.415, 1.74, -0.36), v(side * 0.415, 2.56, -0.36), 0.030, 6, STEEL);
        m.rod(v(side * 0.415, 2.27, -0.36), v(side * 0.415, 2.46, -0.36), 0.042, 6, BRIGHT);
        m.quad(v(side * 0.415 - 0.030, 2.56, -0.33), v(side * 0.415 + 0.030, 2.56, -0.33), v(side * 0.415 + 0.030, 2.59, -0.39), v(side * 0.415 - 0.030, 2.59, -0.39), INK);
    }
    // The visor, with the lamps of something wide.
    let visor = [(0.445, 2.185, -0.035), (0.445, 2.255, -0.075)];
    tower(m, &[visor[0], visor[1], (2.28, 0.40, -0.56)].map(|r| if r.0 < 1.0 { (r.1, r.0, r.2) } else { r }), -0.56, |i| [(who.trim, who.trim), (0xF4C25A, 0xF4C25A)][i]);
    m.quad(v(-0.445, 2.185, -0.215), v(0.445, 2.185, -0.215), v(0.445, 2.185, -0.035), v(-0.445, 2.185, -0.035), 0x6A3626);
    m.glowing();
    for k in -2..=2 {
        glass::lamp(m, v(k as f32 * 0.185, 2.220, -0.050), 0.026, (0xFFE2A6, 0xF08A24));
    }
    // A windscreen, with the name on it.
    let screen = |m: &mut Shape, w: f32, (low, high): (f32, f32), z: f32, color: Rgb| _ = m.quad(v(-w, low, z), v(w, low, z), v(w - 0.024, high, z), v(-w + 0.024, high, z), color);
    screen(m, 0.352, (1.772, 2.178), NAME + 0.008, who.glow);
    screen(m, 0.336, (1.788, 2.162), NAME + 0.012, 0x2A2348);
    m.quad(v(-0.326, 1.800, NAME + 0.016), v(-0.245, 1.800, NAME + 0.016), v(-0.120, 2.150, NAME + 0.016), v(-0.306, 2.150, NAME + 0.016), 0x3B3560);
    write(m, Face::Stencil, "TOW", v(0.0, 2.075, NAME + 0.020), 0.265, 0.56, who.glow);
    write(m, Face::Stencil, "MONEY", v(0.0, 1.885, NAME + 0.020), 0.235, 0.61, LIGHT);
    m.lit();
    deck(m, 0.44, (who.body, deep, who.glow), 0xFFC53A);
    // Five level bars, and two eyes that have seen you park.
    pane(m, (-0.215, 0.215), (0.475, 0.850), FRONT + 0.006, 0x1A1426);
    for k in 0..5 {
        let y = 0.512 + k as f32 * 0.073;
        m.quad(v(-0.205, y - 0.022, FRONT + 0.016), v(0.205, y - 0.022, FRONT + 0.016), v(0.205, y, 0.0), v(-0.205, y, 0.0), 0x8FA0AA);
        m.quad(v(-0.205, y, 0.0), v(0.205, y, 0.0), v(0.205, y + 0.022, FRONT + 0.016), v(-0.205, y + 0.022, FRONT + 0.016), BRIGHT);
    }
    for side in [-1.0f32, 1.0] {
        let at = v(side * 0.312, 0.660, FRONT);
        m.rod(at, at + Vec3::Z * 0.075, 0.084, 10, STEEL);
        m.glowing();
        dot(m, at + Vec3::Z * 0.076, 0.084, 10, BRIGHT);
        dot(m, at + Vec3::Z * 0.080, 0.068, 10, 0xFFE9A8);
        // Tired lids.
        dot(m, at + v(-side * 0.012, -0.012, 0.084), 0.030, 8, INK);
        let lid = |x: f32, y: f32| at + v(x * side, y, 0.089);
        let q = [lid(-0.082, 0.004), lid(0.082, 0.030), lid(0.060, 0.080), lid(-0.060, 0.080)];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], deep) } else { m.quad(q[1], q[0], q[3], q[2], deep) };
        m.lit();
    }
    // The bumper is a mouth, and what comes out lies on its lip.
    for (from, to) in [(-0.452, -0.24), (0.24, 0.452)] {
        chrome(m, (from, to), (0.175, 0.300), 0.125);
        m.floor((from, to), (FRONT, 0.125), 0.300, BRIGHT);
    }
    pane(m, (-0.24, 0.24), (0.20, 0.42), FRONT + 0.006, 0x1A1426);
    chrome(m, (-0.24, 0.24), (0.175, 0.245), 0.125);
    m.floor((-0.24, 0.24), (0.100, 0.125), 0.245, BRIGHT);
    m.quad(v(-0.24, 0.215, 0.100), v(0.24, 0.215, 0.100), v(0.24, 0.300, FRONT + 0.010), v(-0.24, 0.300, FRONT + 0.010), 0x5A2A34);
    pane(m, (-0.262, 0.262), (0.410, 0.445), 0.030, STEEL);
    m.floor((-0.262, 0.262), (FRONT, 0.030), 0.445, BRIGHT);
    for side in [-1.0f32, 1.0] {
        // The lips are thick, and one sees how thick from inside.
        let q = [v(side * 0.24, 0.245, 0.125), v(side * 0.24, 0.300, 0.125), v(side * 0.24, 0.300, FRONT), v(side * 0.24, 0.245, FRONT)];
        if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], SMOKE) } else { m.quad(q[1], q[0], q[3], q[2], SMOKE) };
    }
    coins(m, machine, 7, 0.18, v(0.0, 0.285, 0.040));
    m.glowing();
    pane(m, (-0.125, 0.125), (0.060, 0.165), 0.129, 0x35809A);
    pane(m, (-0.115, 0.115), (0.070, 0.155), 0.133, 0xFFFDF2);
    write(m, Face::Road, "OWE 1", v(0.0, 0.112, 0.137), 0.092, 0.20, 0x1F4A66);
    m.lit();
    ticket(m, machine, v(0.300, 0.86, 0.152));
}

/// There is something under every bunker, if one only digs long enough.
fn digger(m: &mut Shape, machine: usize) {
    let who = &ALL[2];
    let (deep, iron) = (0xA8641A, who.trim);
    tower(m, &[(0.10, 0.30, FRONT), (0.90, 0.40, FRONT), (1.76, 0.42, -0.22), (1.76, 0.33, -0.21), (2.15, 0.33, -0.21)], -0.62, |i| (if i == 1 { deep } else { who.body }, [deep, who.body, deep, deep][i]));
    // A cage around the name: one can look through between them.
    for side in [-1.0f32, 1.0] {
        for (z, color) in [(-0.17, iron), (-0.52, 0x3A3532)] {
            crate_of(m, (side * 0.418, 0.027), (1.72, 2.225), (z - 0.027, z + 0.027), color);
        }
        for k in 0..3 {
            let (y, w) = (1.81 + k as f32 * 0.155, 0.027);
            m.quad(v(side * 0.418 - w, y, -0.139), v(side * 0.418 + w, y + 0.040, -0.139), v(side * 0.418 + w, y + 0.095, -0.139), v(side * 0.418 - w, y + 0.055, -0.139), who.body);
        }
    }
    tower(m, &[(2.225, 0.45, -0.115), (2.262, 0.45, -0.115), (2.262, 0.45, -0.60)], -0.60, |i| [(iron, iron), (0x6A6058, iron)][i]);
    m.quad(v(-0.45, 2.225, -0.60), v(0.45, 2.225, -0.60), v(0.45, 2.225, -0.115), v(-0.45, 2.225, -0.115), 0x2A2628);
    m.glowing();
    signs::sheet(m, v(0.0, 1.958, NAME), (0.655, 0.372), Corner::Cut(0.03), who.glow);
    signs::sheet(m, v(0.0, 1.958, NAME + 0.004), (0.625, 0.342), Corner::Cut(0.024), 0x2A2348);
    write(m, Face::Block, "BUNKER", v(0.0, 2.040, NAME + 0.008), 0.190, 0.57, who.glow);
    write(m, Face::Block, "BUSTER", v(0.0, 1.878, NAME + 0.008), 0.190, 0.57, LIGHT);
    m.lit();
    deck(m, 0.44, (who.body, iron, who.glow), 0xFF5A45);
    // Sand all over the desk.
    for (x, w, h) in [(-0.33, 0.12, 0.060), (-0.20, 0.10, 0.036), (0.36, 0.08, 0.048)] {
        m.tri(v(x - w, 1.005, 0.050), v(x + w, 1.005, 0.050), v(x - w * 0.2, 1.005 + h, 0.034), if h > 0.04 { 0xF2D08A } else { 0xD9A95A });
    }
    // Tracks.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.360;
        let (l, r) = (x - 0.090, x + 0.090);
        let round = [(0.03, 0.0), (0.105, 0.075), (0.105, 0.235), (0.03, 0.31), (-0.50, 0.31)];
        for (i, two) in round.windows(2).enumerate() {
            let [(z, y), (far, up)] = [two[0], two[1]];
            m.quad(v(l, y, z), v(r, y, z), v(r, up, far), v(l, up, far), [0x3A3532, 0x2E2A2C, 0x3A3532, 0x4A4440][i]);
        }
        for (y, z) in [(0.055, 0.098), (0.155, 0.120), (0.255, 0.098)] {
            crate_of(m, (x, 0.098), (y - 0.018, y + 0.018), (0.0, z), 0x8A8078);
        }
        let out = |z: f32, y: f32| v(side * 0.450, y, z);
        let flat = [out(0.03, 0.0), out(-0.50, 0.0), out(-0.57, 0.15), out(-0.50, 0.31), out(0.03, 0.31), out(0.105, 0.235), out(0.105, 0.075)];
        for i in 1..6 {
            if side > 0.0 { m.tri(flat[0], flat[i], flat[i + 1], 0x4A4440) } else { m.tri(flat[0], flat[i + 1], flat[i], 0x4A4440) };
        }
        let mut wheels = Shape::new();
        for z in [-0.03, -0.23, -0.43] {
            dot(&mut wheels, v(-side * z, 0.155, 0.004), 0.080, 8, who.body);
        }
        m.add(&wheels, Transform::from_xyz(side * 0.450, 0.0, 0.0).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
    // Its blade is the tray: it pushes together what others have lost.
    let blade = [(0.030, 0.150), (0.110, 0.108), (0.215, 0.105), (0.300, 0.150)];
    for (i, two) in blade.windows(2).enumerate() {
        let [(y, z), (up, far)] = [two[0], two[1]];
        m.quad(v(-0.262, y, z), v(0.262, y, z), v(0.262, up, far), v(-0.262, up, far), [0x9FB0B8, STEEL, BRIGHT][i]);
    }
    m.quad(v(-0.262, 0.300, 0.150), v(0.262, 0.300, 0.150), v(0.262, 0.335, FRONT), v(-0.262, 0.335, FRONT), SMOKE);
    for k in [-1, 1] {
        let x = k as f32 * 0.120;
        m.quad(v(x - 0.055, 0.262, 0.136), v(x - 0.015, 0.262, 0.136), v(x + 0.045, 0.298, 0.155), v(x + 0.005, 0.298, 0.155), 0x4A4440);
    }
    m.tri(v(-0.235, 0.0, 0.225), v(0.235, 0.0, 0.225), v(0.02, 0.135, 0.120), 0xF2D08A).tri(v(-0.235, 0.0, 0.225), v(0.02, 0.135, 0.120), v(-0.235, 0.0, 0.10), 0xD9A95A).tri(v(0.02, 0.135, 0.120), v(0.235, 0.0, 0.225), v(0.235, 0.0, 0.10), 0xC08A4A);
    coins(m, machine, 3, 0.13, v(0.0, 0.085, 0.178));
    // What lies under the green.
    signs_frame(m, (0.315, 0.40, 0.835), iron);
    m.glowing();
    let z = |layer: i32| FRONT + 0.006 + layer as f32 * 0.004;
    pane(m, (-0.315, 0.315), (0.745, 0.835), z(0), 0x7CCFD0);
    pane(m, (-0.315, 0.315), (0.40, 0.555), z(0), 0x9A5230);
    let ground = |m: &mut Shape, (l, r): (f32, f32), (a, b): (f32, f32), layer: i32, color: Rgb| {
        m.quad(v(-0.315, l, z(layer)), v(0.315, r, z(layer)), v(0.315, b, z(layer)), v(-0.315, a, z(layer)), color);
    };
    ground(m, (0.53, 0.50), (0.755, 0.740), 1, 0xF2C878);
    ground(m, (0.640, 0.655), (0.755, 0.740), 2, 0xFFE2A0);
    ground(m, (0.738, 0.722), (0.765, 0.750), 3, 0x4FA060);
    // A pit through all of it, down to the golden one.
    m.quad(v(-0.045, 0.43, z(4)), v(0.105, 0.43, z(4)), v(0.165, 0.752, z(4)), v(-0.095, 0.760, z(4)), 0x54283A);
    for i in 0..6 {
        let a = |k: f32| ((k / 6.0 * TAU).cos(), (k / 6.0 * TAU).sin());
        let ((c, s), (d, t)) = (a(i as f32), a(i as f32 + 0.45));
        m.tri(v(0.03, 0.49, z(5)), v(0.03 + c * 0.085, 0.49 + s * 0.085, z(5)), v(0.03 + d * 0.085, 0.49 + t * 0.085, z(5)), 0xE8842E);
    }
    dot(m, v(0.03, 0.49, z(6)), 0.044, 8, GOLD);
    dot(m, v(0.018, 0.503, z(7)), 0.014, 6, 0xFFF6DC);
    // A boot and a bone, for whoever digs next to it.
    m.quad(v(-0.255, 0.575, z(4)), v(-0.215, 0.575, z(4)), v(-0.215, 0.665, z(4)), v(-0.265, 0.665, z(4)), 0x7C4530).quad(v(-0.255, 0.545, z(4)), v(-0.150, 0.545, z(4)), v(-0.155, 0.585, z(4)), v(-0.255, 0.600, z(4)), 0x7C4530);
    pane(m, (-0.262, -0.145), (0.537, 0.549), z(5), INK);
    m.quad(v(0.205, 0.565, z(4)), v(0.225, 0.555, z(4)), v(0.280, 0.650, z(4)), v(0.260, 0.660, z(4)), 0xFFFDF2);
    for (x, y) in [(0.200, 0.568), (0.220, 0.548), (0.262, 0.664), (0.286, 0.650)] {
        dot(m, v(x, y, z(4)), 0.019, 6, 0xFFFDF2);
    }
    m.lit();
    ticket(m, machine, v(-0.355, 0.80, FRONT + 0.004));
}

/// The bank says it was a good drive.
fn house(m: &mut Shape, machine: usize) {
    let who = &ALL[3];
    let (paint, shade, trim, roof) = (0x5E9FB2, 0x35809A, 0xF1E6CC, 0xB9503A);
    tower(m, &[(0.0, 0.45, 0.06), (0.10, 0.45, 0.06), (0.10, 0.385, FRONT)], -0.62, |i| [(0x8C7B74, 0x6E5F60), (0xB8A89A, 0xB8A89A)][i]);
    // Clapboards: every row hangs over the one below.
    const ROWS: usize = 4;
    let mut wall = Vec::new();
    for i in 0..ROWS {
        let y = |k: usize| 0.10 + k as f32 * 0.80 / ROWS as f32;
        wall.extend([(y(i), 0.402, FRONT + 0.012), (y(i + 1), 0.388, FRONT)]);
    }
    // Every other row has seen more sun.
    tower(m, &wall, -0.62, |i| [(paint, shade), (shade, shade), (0x74AFC0, 0x3F8CA6), (shade, shade)][i % 4]);
    tower(m, &[(0.90, 0.40, FRONT), (1.76, 0.42, -0.22), (1.76, 0.40, -0.205), (2.10, 0.40, -0.205)], -0.62, |i| (if i == 0 { shade } else { paint }, shade));
    // The gable, and a roof that hangs over on every side.
    let eave = [(0.455, 2.075), (0.0, 2.395)];
    m.tri(v(-0.40, 2.10, -0.205), v(0.40, 2.10, -0.205), v(0.0, 2.375, -0.205), paint);
    for side in [-1.0f32, 1.0] {
        let p = |(x, y): (f32, f32), up: f32, z: f32| v(side * x, y + up, z);
        let (low, top) = (eave[0], eave[1]);
        let mut face = |q: [Vec3; 4], color: Rgb| _ = if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[1], q[0], q[3], q[2], color) };
        face([p(low, 0.0, -0.095), p(low, 0.062, -0.095), p(top, 0.062, -0.095), p(top, 0.0, -0.095)], trim);
        // Under it.
        face([p(low, 0.0, -0.62), p(low, 0.0, -0.095), p(top, 0.0, -0.095), p(top, 0.0, -0.62)], 0x9A8C86);
        face([p(low, 0.0, -0.095), p(low, 0.0, -0.62), p(low, 0.062, -0.62), p(low, 0.062, -0.095)], trim);
        // Shingles.
        for k in 0..2 {
            let at = |t: f32| (mix(low.0, top.0, t), mix(low.1, top.1, t));
            let (a, b) = (at(k as f32 / 2.0), at((k + 1) as f32 / 2.0));
            face([p(a, 0.078, -0.080), p(a, 0.078, -0.62), p(b, 0.064, -0.62), p(b, 0.064, -0.080)], [roof, 0xCF6A48][k]);
            face([p(a, 0.060, -0.080), p(a, 0.078, -0.080), p(b, 0.064, -0.080), p(b, 0.060, -0.080)], 0x8E3A30);
        }
    }
    crate_at(m, v(0.30, 2.36, -0.42), v(0.11, 0.30, 0.13), 0xA04A38);
    m.glowing();
    signs::sheet(m, v(0.0, 1.930, NAME), (0.770, 0.320), Corner::Round(0.02), who.glow);
    signs::sheet(m, v(0.0, 1.930, NAME + 0.004), (0.742, 0.292), Corner::Round(0.02), DARK);
    write(m, Face::Slab, "FORE!", v(0.0, 2.005, NAME + 0.008), 0.255, 0.68, 0xFF6A4E);
    write(m, Face::Slab, "CLOSURE", v(0.0, 1.850, NAME + 0.008), 0.165, 0.68, LIGHT);
    // Somebody is still up there.
    dot(m, v(0.0, 2.205, NAME - 0.008), 0.080, 8, trim);
    dot(m, v(0.0, 2.205, NAME - 0.004), 0.063, 8, 0xFFC85A);
    for x in [-0.021, 0.021] {
        dot(m, v(x, 2.200, NAME), 0.013, 5, INK);
    }
    m.lit();
    deck(m, 0.44, (0xCF6A48, 0x8E3A30, who.glow), 0xFFC53A);
    // The porch: two posts, a door with a notice on it, and boards over the windows.
    for side in [-1.0f32, 1.0] {
        crate_of(m, (side * 0.412, 0.026), (0.10, 0.865), (-0.002, 0.050), trim);
        let x = side * 0.262;
        crate_at(m, v(x, 0.590, FRONT + 0.010), v(0.205, 0.300, 0.040), trim);
        m.glowing();
        pane(m, (x - 0.082, x + 0.082), (0.460, 0.720), FRONT + 0.034, 0x2A2348);
        m.lit();
        for (a, b, z) in [(0.485, 0.590, 0.046), (0.690, 0.600, 0.054)] {
            let (l, r) = (x - 0.115, x + 0.115);
            m.quad(v(l, a - 0.024, FRONT + z), v(r, b - 0.024, FRONT + z), v(r, b + 0.024, FRONT + z), v(l, a + 0.024, FRONT + z), 0xC98E5A);
        }
    }
    crate_at(m, v(0.0, 0.480, FRONT + 0.012), v(0.290, 0.760, 0.044), trim);
    pane(m, (-0.120, 0.120), (0.110, 0.835), FRONT + 0.040, 0x6A2F3A);
    pane(m, (-0.055, 0.055), (0.365, 0.395), FRONT + 0.046, INK);
    m.glowing();
    let mut notice = Shape::new();
    notice.glowing();
    pane(&mut notice, (-0.135, 0.135), (-0.070, 0.070), 0.0, RED);
    write(&mut notice, Face::Stencil, "GONE", Vec3::Z * 0.004, 0.135, 0.235, 0xFFFDF2);
    m.add(&notice, Transform::from_xyz(0.0, 0.625, FRONT + 0.062).with_rotation(Quat::from_rotation_z(0.10)));
    dot(m, v(0.088, 0.435, FRONT + 0.052), 0.018, 8, GOLD);
    m.lit();
    ticket(m, machine, v(0.0, 0.380, FRONT + 0.052));
    // A mat with a last word. What is paid lies on it.
    m.quad(v(-0.230, 0.108, 0.150), v(0.230, 0.108, 0.150), v(0.230, 0.150, 0.0), v(-0.230, 0.150, 0.0), 0xB98A4E);
    m.quad(v(-0.230, 0.060, 0.150), v(0.230, 0.060, 0.150), v(0.230, 0.108, 0.150), v(-0.230, 0.108, 0.150), 0x7C5A34);
    let mut word = Shape::new();
    write(&mut word, Face::Stencil, "BYE", Vec3::ZERO, 0.125, 0.20, INK);
    m.add(&word, Transform::from_xyz(-0.105, 0.134, 0.078).with_rotation(Quat::from_rotation_x(-1.30)));
    coins(m, machine, 2, 0.060, v(0.130, 0.160, 0.070));
}

/// The middle of the list over the glass.
const LIST: Vec3 = Vec3::new(0.0, 1.98, -0.168);

/// Where each of the lines that `THREE` names is in the list of a kind, around `LIST`, and how large: the cup has them
/// in an arch, the truck in a rack of plates, the digger in the ground with the best one at the bottom, and the house
/// in its rooms.
fn rows(kind: usize) -> [((f32, f32), (f32, f32)); 6] {
    match kind {
        0 => [((0.0, 0.122), (0.290, 0.200)), ((-0.236, -0.033), (0.226, 0.092)), ((0.0, -0.033), (0.226, 0.092)), ((0.236, -0.033), (0.226, 0.092)), ((-0.236, -0.137), (0.226, 0.092)), ((0.0, -0.137), (0.226, 0.092))],
        1 => [((-0.239, -0.029), (0.240, 0.334)), ((0.126, 0.086), (0.470, 0.104)), ((0.006, -0.029), (0.230, 0.104)), ((0.246, -0.029), (0.230, 0.104)), ((0.006, -0.144), (0.230, 0.104)), ((0.246, -0.144), (0.230, 0.104))],
        2 => [((0.0, -0.133), (0.660, 0.112)), ((0.0, -0.034), (0.660, 0.078)), ((0.168, 0.045), (0.324, 0.072)), ((-0.168, 0.045), (0.324, 0.072)), ((0.168, 0.120), (0.324, 0.070)), ((-0.168, 0.120), (0.324, 0.070))],
        _ => [((0.0, 0.168), (0.390, 0.104)), ((-0.187, 0.050), (0.364, 0.090)), ((0.187, 0.050), (0.364, 0.090)), ((-0.187, -0.050), (0.364, 0.090)), ((0.187, -0.050), (0.364, 0.090)), ((-0.187, -0.150), (0.364, 0.090))],
    }
}

/// What two or one of something bring, as the rules have it.
fn fewer(what: Symbol, count: usize) -> u32 {
    let stop = |what: Symbol| REEL.iter().position(|s| *s == what).expect("on every reel") as u8;
    pays([0, 1, 2].map(|i| stop(if i < count { what } else { Symbol::Tire }))) * STAKE
}

/// Around the line that has won: a frame, for a middle and a size of one.
pub fn won(kind: usize, line: usize) -> Transform {
    let ((x, y), (w, h)) = rows(kind)[line];
    Transform::from_translation(LIST + v(x, y, 0.014)).with_scale(v(w / 0.300, h / 0.100, 1.0))
}

pub fn frame(m: &mut Shape) {
    signs::rim(m, Vec3::ZERO, (0.312, 0.112), Corner::Round(0.02), 0.0, 0.014, RED);
    signs::rim(m, Vec3::Z * 0.004, (0.308, 0.108), Corner::Round(0.02), 0.0, 0.007, LIGHT);
}

/// What the list of a kind is on, with an edge: the outline of its sign.
fn paper(m: &mut Shape, kind: usize, layer: i32, (edge, face): (Rgb, Option<Rgb>)) {
    for (i, color) in [Some(edge), face].into_iter().enumerate() {
        let Some(color) = color else { continue };
        let (at, less) = (LIST + Vec3::Z * (layer + i as i32) as f32 * 0.004, i as f32);
        match kind {
            0 => {
                let r = 0.374 - less * 0.012;
                let dots: Vec<Vec2> = arch(r).into_iter().map(|p| Vec2::new(p.0, if p.1 < 1.8 { p.1 + (0.374 - r) } else { p.1 }) - Vec2::Y * LIST.y).collect();
                kit::fan(m, at, &dots, color);
            }
            3 => {
                let (w, low, eave, top) = (0.385 - less * 0.012, -0.206 + less * 0.012, 0.112 - less * 0.008, 0.366 - less * 0.016);
                kit::fan(m, at, &[(-w, low), (w, low), (w, eave), (0.0, top), (-w, eave)].map(Vec2::from), color);
            }
            _ => signs::sheet(m, at, ([0.0, 0.760, 0.700][kind] - less * 0.020, [0.0, 0.420, 0.416][kind] - less * 0.020), Corner::Cut(0.012), color),
        }
    }
}

/// What the list turns into for whoever has won all there is. It covers everything on it, and how much it is the window
/// below counts.
pub fn jackpot(m: &mut Shape, kind: usize) {
    m.glowing();
    paper(m, kind, 11, (GOLD, Some(0x7A1A30)));
    let c = LIST + v(0.0, [-0.015, 0.0, 0.0, -0.020][kind], 0.0);
    // Rays as far as its edge.
    let mut inside = Shape::new();
    paper(&mut inside, kind, 0, (GOLD, None));
    let edge: Vec<[Vec2; 2]> = inside.faces().map(|f| [f.at[1] - c, f.at[2] - c].map(|p| p.truncate() * 0.96)).collect();
    let far = |a: f32| {
        let way = Vec2::from_angle(a);
        way * edge.iter().filter_map(|[p, q]| {
            let (side, across) = (*q - *p, way.perp_dot(*q - *p));
            let (t, u) = (p.perp_dot(side) / across, p.perp_dot(way) / across);
            (across.abs() > 1e-6 && t > 0.0 && (0.0..=1.0).contains(&u)).then_some(t)
        }).fold(0.0, f32::max)
    };
    for i in 0..18 {
        let at = |k: f32| (far((i as f32 + k) / 18.0 * TAU)).extend(0.052);
        m.tri(c + Vec3::Z * 0.052, c + at(0.0), c + at(0.5), 0x9A2846);
    }
    for (by, z, color) in [(v(0.006, -0.007, 0.0), 0.056, 0x35101E), (Vec3::ZERO, 0.060, GOLD)] {
        write(m, Face::Fat, "JACKPOT", c + by + Vec3::Z * z, 0.270, 0.67, color);
    }
}

/// What everything brings, for whoever plays. It takes the place of the name.
pub fn list(m: &mut Shape, kind: usize) {
    let who = &ALL[kind];
    m.glowing();
    paper(m, kind, 0, (who.glow, (kind != 2).then_some(DARK)));
    let at = |x: f32, y: f32, layer: i32| LIST + v(x, y, layer as f32 * 0.004);
    let bar = |m: &mut Shape, (x, y): (f32, f32), (w, h): (f32, f32), layer: i32, color: Rgb| signs::sheet(m, at(x, y, layer), (w, h), Corner::Cut(0.012), color);
    match kind {
        0 => {
            // A laurel frame for the bird.
            signs::rim(m, at(0.0, 0.122, 2), (0.290, 0.200), Corner::Round(0.05), 0.0, 0.006, GOLD);
        }
        1 => {
            for ((x, y), (w, h)) in rows(1) {
                bar(m, (x, y), (w, h), 2, 0xDDE3E0);
                for side in [-1.0, 1.0] {
                    dot(m, at(x + side * (w / 2.0 - 0.012), y + h / 2.0 - 0.012, 3), 0.0055, 6, 0x7D8C94);
                }
            }
        }
        2 => {
            for (y, h, color) in [(0.182, 0.040, 0x7CCFD0), (0.123, 0.078, 0x3F9058), (0.045, 0.078, 0xEBC27A), (-0.034, 0.080, 0xC98448), (-0.134, 0.120, 0x4A2438)] {
                pane(m, (-0.340, 0.340), (LIST.y + y - h / 2.0, LIST.y + y + h / 2.0), LIST.z + 0.004, color);
            }
        }
        _ => {
            for i in 1..6 {
                let ((x, y), (w, h)) = rows(3)[i];
                bar(m, (x, y), (w, h), 2, 0x3D3158);
            }
            signs::rim(m, at(0.0, 0.168, 2), (0.390, 0.104), Corner::Cut(0.02), 0.0, 0.006, GOLD);
        }
    }
    let (dark, bright) = (0x2B2140, if kind == 1 { 0xB23A24 } else { GOLD });
    for (i, (what, times)) in THREE.into_iter().enumerate() {
        let ((x, y), (w, h)) = rows(kind)[i];
        let (text, special) = if what == Symbol::Flag { ("BUNKER".into(), true) } else { (crate::finale::thousands(times * STAKE), i == 0) };
        // Bright ground takes dark letters.
        let plain = if kind == 1 || kind == 2 && matches!(i, 2 | 3) { dark } else { LIGHT };
        let color = if special && !(kind == 2 && i == 2) { bright } else { plain };
        let small = match i { 0 => format!("2 = {}   1 = {}", fewer(what, 2), fewer(what, 1)), 1 => format!("2 = {}", fewer(what, 2)), _ => String::new() };
        if i == 0 && kind < 2 {
            // The best one stands over what it brings.
            let size = if kind == 0 { 0.62 } else { 1.0 };
            symbol(m, glass::finish(kind), what, at(x, y + h * if kind == 0 { 0.21 } else { 0.20 }, 5), size);
            write(m, Face::Slab, &text, at(x, y - h * if kind == 0 { 0.23 } else { 0.20 }, 5), if kind == 0 { 0.108 } else { 0.120 }, w * 0.86, color);
            if kind == 0 {
                // There is no room under it, so they are left and right.
                for (side, count) in [(-1.0, 2), (1.0, 1)] {
                    write(m, Face::Slab, &format!("{count} = {}", fewer(what, count)), at(side * 0.226, 0.054, 5), 0.054, 0.155, 0xD6C6DE);
                }
            } else {
                write(m, Face::Slab, &small, at(x, y - h * 0.385, 5), 0.050, w * 0.92, plain);
            }
            continue;
        }
        let size = (h * if i == 0 { 0.80 } else { 0.92 } / symbols::BOX.1).min(w * 0.42 / symbols::BOX.0);
        let left = x - w / 2.0 + size * symbols::BOX.0 / 2.0 + 0.008;
        symbol(m, glass::finish(kind), what, at(left, y, 5), size);
        let (from, to) = (left + size * symbols::BOX.0 / 2.0 + 0.008, x + w / 2.0 - 0.010);
        // Two of them bring something as well: that is behind it where there is room, and in the arch it has a place of its own.
        let end = if small.is_empty() || kind == 0 { to } else { mix(from, to, if kind == 3 { 0.60 } else { 0.52 }) };
        write(m, Face::Slab, &text, at((from + end) / 2.0, y, 5), (h * 0.80).min(0.090), end - from, color);
        if end < to {
            if i == 0 && kind == 3 {
                for (up, count) in [(0.018, 2), (-0.022, 1)] {
                    write(m, Face::Slab, &format!("{count} = {}", fewer(what, count)), at((end + to) / 2.0 + 0.004, y + up, 5), 0.044, to - end - 0.012, 0xD6C6DE);
                }
            } else {
                write(m, Face::Slab, &small, at((end + to) / 2.0 + 0.006, y, 5), 0.056, to - end - 0.016, if plain == dark { dark } else { 0xE2D4E4 });
            }
        }
    }
    match kind {
        0 => {
            // Two sevens bring something as well.
            for x in [0.160, 0.205] {
                symbol(m, glass::finish(0), Symbol::Seven, at(x, -0.137, if x < 0.2 { 2 } else { 7 }), 0.36);
            }
            write(m, Face::Slab, &fewer(Symbol::Seven, 2).to_string(), at(0.285, -0.137, 5), 0.066, 0.09, LIGHT);
        }
        1 => {
            bar(m, (0.0, 0.176), (0.740, 0.048), 2, who.glow);
            write(m, Face::Stencil, "TOW MONEY", at(-0.170, 0.176, 3), 0.054, 0.36, dark);
            write(m, Face::Road, "THREE IN A ROW", at(0.190, 0.176, 3), 0.044, 0.33, dark);
        }
        2 => _ = write(m, Face::Block, "BUNKER BUSTER", at(0.0, 0.182, 3), 0.036, 0.62, dark),
        _ => {
            write(m, Face::Slab, "Fore!closure", at(0.187, -0.150, 5), 0.060, 0.33, 0xFF7A5E);
        }
    }
}

/// Where the lever of a kind begins. The two that are wide at the top stand further out, or the frame hides them.
pub fn lever_at(kind: usize) -> Vec3 {
    v([0.475, 0.475, 0.545, 0.565][kind], 1.05, -0.24)
}

/// What is pulled, from where it turns: a driver, a gear knob, a handle with two grips, and the hammer of an auctioneer.
pub fn lever(kind: usize) -> Shape {
    let mut m = Shape::new();
    let long = [0.50, 0.54, 0.46, 0.50][kind];
    let top = v(0.0, long, 0.0);
    m.block((0.0, 0.05), (0.038, -0.038, 0.038), (0.024, -0.024, 0.024), RUBBER);
    m.rod(Vec3::Y * 0.04, top, 0.016, 5, if kind == 3 { 0x5A3428 } else { STEEL });
    match kind {
        0 => {
            // The club stands on its head, with the face to the front.
            m.rod(v(0.0, 0.16, 0.0), v(0.0, 0.34, 0.0), 0.022, 5, INK);
            m.sphere(top + v(0.0, 0.020, -0.030), v(0.052, 0.044, 0.082), (4, 8), |r, _| if r == 2 { 0xD2452E } else { 0xB83A2C });
            dot(&mut m, top + v(0.0, 0.022, 0.054), 0.036, 6, STEEL);
        }
        1 => {
            m.sphere(top, v(0.056, 0.060, 0.056), (5, 8), |_, _| 0x2E2A38);
            // The pattern of the gears.
            m.glowing();
            let on = |m: &mut Shape, x: (f32, f32), y: (f32, f32)| pane(m, x, (top.y + y.0, top.y + y.1), 0.058, CREAM);
            for x in [-0.024, 0.0, 0.024] {
                on(&mut m, (x - 0.004, x + 0.004), (-0.022, 0.022));
            }
            on(&mut m, (-0.024, 0.024), (-0.004, 0.004));
        }
        2 => {
            m.rod(top - Vec3::X * 0.10, top + Vec3::X * 0.10, 0.026, 6, 0xF0B02E);
            for side in [-1.0f32, 1.0] {
                m.cube(top + Vec3::X * side * 0.085, v(0.060, 0.072, 0.072), RUBBER);
            }
        }
        _ => {
            // Across, so that whoever sits there sees what it is. Pale, as the wall behind it is red.
            m.rod(top - Vec3::X * 0.110, top + Vec3::X * 0.110, 0.066, 6, 0xFBEFD6);
            for side in [-1.0f32, 1.0] {
                let c = top + Vec3::X * side * 0.066;
                m.rod(c - Vec3::X * 0.016, c + Vec3::X * 0.016, 0.075, 6, GOLD);
            }
        }
    }
    m
}

/// Who stands on top: from the middle of the roof, half a meter high.
pub fn figure(kind: usize) -> Shape {
    let mut m = Shape::new();
    match kind {
        0 => {
            // A golf ball of good family.
            let up = Vec3::Y * 0.055;
            m.lathe(up, &[(0.15, 0.0), (0.075, 0.055), (0.075, 0.115)], 7, |i| if i == 0 { GOLD } else { 0xD99B2B });
            let c = v(0.0, 0.25, 0.0) + up;
            // Drawn with its shade, so that its face stays clean.
            m.glowing().lathe(c, &[(0.075, -0.147), (0.146, -0.076), (0.166, 0.0), (0.150, 0.068)], 12, |i| [SHADE, SKIN, SKIN][i]);
            for (turn, y, r) in [(0.72f32, 0.030, 0.158), (1.02, -0.012, 0.162), (0.66, -0.062, 0.152)] {
                for side in [-1.0f32, 1.0] {
                    let mut dent = Shape::new();
                    dent.glowing();
                    dot(&mut dent, v(0.0, y, r + 0.006), 0.015, 5, SHADE);
                    m.add(&dent, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(side * turn)));
                }
            }
            m.lit().lathe(c + Vec3::Y * 0.060, &[(0.168, 0.0), (0.145, 0.085), (0.0, 0.125)], 8, |i| if i == 0 { 0x2E7D78 } else { 0x4FA79B });
            m.block((c.y + 0.052, c.y + 0.068), (0.12, 0.10, 0.26), (0.12, 0.10, 0.26), 0xD99B2B);
            for side in [-1.0f32, 1.0] {
                dot(&mut m, c + v(side * 0.055, 0.012, 0.166), 0.028, 8, INK);
                dot(&mut m, c + v(side * 0.055 + 0.008, 0.022, 0.171), 0.009, 5, SKIN);
                // Two fat drops that touch, with their ends up. What is below them in the middle keeps them from being a grin.
                let p = |x: f32, y: f32| c + v(side * x, y, 0.180 - x * x * 3.4);
                for [a, b, d] in [[(0.0, -0.040), (0.016, -0.066), (0.044, -0.082)], [(0.0, -0.040), (0.044, -0.082), (0.040, -0.042)], [(0.040, -0.042), (0.044, -0.082), (0.078, -0.072)], [(0.078, -0.072), (0.112, -0.028), (0.040, -0.042)], [(0.078, -0.072), (0.116, -0.054), (0.112, -0.028)]] {
                    let [a, b, d] = [a, b, d].map(|q| p(q.0, q.1));
                    if side > 0.0 { m.tri(a, b, d, 0x6A3A2A) } else { m.tri(a, d, b, 0x6A3A2A) };
                }
                let tie = c + v(0.0, -0.160, 0.115);
                let (a, b) = (tie + v(side * 0.090, 0.042, 0.0), tie + v(side * 0.090, -0.042, 0.0));
                if side > 0.0 { m.tri(tie, b, a, RED) } else { m.tri(tie, a, b, RED) };
            }
        }
        1 => {
            // The smallest tow truck in the state.
            let up = |x: f32, y: f32, z: f32| v(x, y + 0.02, z);
            for (x, z) in [(-0.17, 0.10), (0.15, 0.10), (-0.17, -0.10), (0.15, -0.10)] {
                m.rod(up(x, 0.055, z - 0.025), up(x, 0.055, z + 0.025), 0.055, 8, RUBBER);
                dot(&mut m, up(x, 0.055, z + 0.029), 0.028, 8, STEEL);
            }
            m.cube(up(0.0, 0.10, 0.0), v(0.52, 0.06, 0.19), RUBBER);
            m.cube(up(0.20, 0.155, 0.0), v(0.14, 0.08, 0.18), 0xE8A838);
            m.cube(up(0.075, 0.20, 0.0), v(0.13, 0.17, 0.18), 0xC96E4B);
            m.cube(up(0.080, 0.235, 0.0), v(0.135, 0.06, 0.150), 0x1E3440);
            m.cube(up(0.075, 0.235, 0.0), v(0.09, 0.06, 0.190), 0x1E3440);
            m.cube(up(0.28, 0.11, 0.0), v(0.03, 0.05, 0.21), STEEL);
            m.cube(up(-0.12, 0.145, 0.0), v(0.25, 0.03, 0.18), 0xC96E4B);
            let tip = up(-0.27, 0.36, 0.0);
            for side in [-1.0, 1.0] {
                m.rod(up(-0.03, 0.15, side * 0.07), tip, 0.014, 4, 0xE8A838);
            }
            m.rod(tip, tip - Vec3::Y * 0.14, 0.007, 3, INK);
            m.rod(tip - v(0.0, 0.18, 0.022), tip - v(0.0, 0.18, -0.022), 0.045, 8, RUBBER);
            m.glowing();
            m.lathe(up(0.075, 0.285, 0.0), &[(0.026, 0.0), (0.026, 0.03), (0.0, 0.045)], 6, |_| 0xFFB838);
            for side in [-1.0, 1.0] {
                m.cube(up(0.272, 0.165, side * 0.06), v(0.012, 0.03, 0.03), LIGHT);
            }
        }
        2 => {
            // A bulldozer on a bunker of its own.
            m.lathe(Vec3::ZERO, &[(0.33, 0.0), (0.27, 0.045), (0.0, 0.065)], 9, |i| if i == 0 { 0xC79A55 } else { 0xF2D08A });
            for side in [-1.0f32, 1.0] {
                m.cube(v(-0.03, 0.105, side * 0.085), v(0.27, 0.090, 0.055), 0x4A4440);
                if side > 0.0 {
                    for x in [-0.12, -0.03, 0.06] {
                        dot(&mut m, v(x, 0.105, 0.117), 0.032, 7, GOLD);
                    }
                }
                m.rod(v(0.06, 0.13, side * 0.10), v(0.17, 0.10, side * 0.10), 0.012, 4, RUBBER);
                m.rod(v(-0.13, 0.17, side * 0.055), v(-0.13, 0.33, side * 0.055), 0.010, 3, RUBBER);
                m.rod(v(-0.01, 0.17, side * 0.055), v(-0.01, 0.33, side * 0.055), 0.010, 3, RUBBER);
            }
            m.cube(v(0.05, 0.175, 0.0), v(0.13, 0.08, 0.10), 0xF0B02E);
            m.cube(v(-0.07, 0.155, 0.0), v(0.13, 0.04, 0.12), 0xD99B2B);
            m.cube(v(-0.07, 0.338, 0.0), v(0.18, 0.024, 0.15), 0xF0B02E);
            m.cube(v(0.075, 0.26, 0.025), v(0.020, 0.09, 0.020), RUBBER);
            m.sphere(v(-0.07, 0.245, 0.0), Vec3::splat(0.045), (4, 6), |_, _| SKIN);
            m.cube(v(-0.055, 0.272, 0.0), v(0.10, 0.016, 0.080), 0x2E7D78);
            m.cube(v(0.185, 0.115, 0.0), v(0.026, 0.14, 0.28), STEEL);
            m.rod(v(-0.24, 0.03, -0.10), v(-0.24, 0.36, -0.10), 0.009, 3, CREAM);
            m.tri(v(-0.24, 0.36, -0.10), v(-0.24, 0.25, -0.10), v(-0.11, 0.305, -0.10), RED);
        }
        _ => {
            // Somebody's home, until this morning.
            let up = |x: f32, y: f32, z: f32| v(x, y + 0.115, z);
            m.cube(up(0.0, 0.10, 0.0), v(0.52, 0.05, 0.30), 0x5E8A5C);
            m.cube(up(-0.08, 0.20, -0.04), v(0.28, 0.17, 0.18), 0xF0DFC4);
            for side in [-1.0f32, 1.0] {
                let at = Transform::from_translation(up(-0.08 + side * 0.085, 0.320, -0.03)).with_rotation(Quat::from_rotation_z(-side * 0.42));
                let mut roof = Shape::new();
                roof.cube(Vec3::ZERO, v(0.21, 0.028, 0.25), 0x2E7D78);
                m.add(&roof, at);
            }
            m.tri(up(-0.22, 0.285, 0.050), up(0.06, 0.285, 0.050), up(-0.08, 0.350, 0.050), 0xF0DFC4);
            m.cube(up(-0.17, 0.37, -0.07), v(0.05, 0.12, 0.05), 0xC96E4B);
            m.cube(up(-0.08, 0.175, 0.053), v(0.060, 0.115, 0.012), 0x7C4530);
            m.glowing();
            for x in [-0.165, 0.005] {
                m.quad(up(x - 0.03, 0.185, 0.056), up(x + 0.03, 0.185, 0.056), up(x + 0.03, 0.245, 0.056), up(x - 0.03, 0.245, 0.056), LIGHT);
            }
            m.lit();
            m.rod(up(0.17, 0.12, 0.08), up(0.17, 0.32, 0.08), 0.012, 4, RUBBER);
            m.cube(up(0.17, 0.27, 0.096), v(0.18, 0.11, 0.018), RED);
            let mut word = Shape::new();
            write(&mut word, Face::Stencil, "GONE", Vec3::ZERO, 0.080, 0.15, CREAM);
            m.add(&word, Transform::from_translation(up(0.17, 0.27, 0.110)));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p zoomer what_a_machine_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "only counts"]
    fn what_a_machine_costs() {
        let mut most = 0;
        for i in 0..sim::casino::MACHINES.min(41) {
            let kind = kind(i);
            let count = |draw: &dyn Fn(&mut Shape)| {
                let (mut one, mut m) = (Shape::new(), Shape::new());
                draw(&mut one);
                m.add(&one, reels::place(i));
                let glows = m.take(|f| f.colors[0][3] == 0.0).len();
                (glows, light::fine(&m).triangles())
            };
            let (body, window) = (count(&|m| cabinet(m, i)), count(&|m| glass::window(m, i, [3, 9, 14])));
            let (figure, lever) = (figure(kind).triangles(), lever(kind).triangles());
            let all = body.0 + body.1 + window.0 + window.1 + figure + lever;
            println!("{i} {}: {all} (what glows and what is lit: body {body:?}, window {window:?}; figure {figure}, lever {lever})", ALL[kind].name);
            most = most.max(all);
        }
        assert!(most <= 2500, "there are 41 of them, and one has {most}");
    }
}
