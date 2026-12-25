//! The four kinds of machines in the casino: what they are called, what they look like, who stands on top, and what they
//! have to say. The reels are the same in all of them. What Dollah says is here as well, how he looks is in `dollah`.

use protocol::slots::{HITS, Roll, SPOTS, Symbol, shown};

use super::{glass::Size, symbols::INK, *};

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

/// The kind of Top Dollah, after those of all others.
pub const OWN: usize = ALL.len();

/// Which of them a machine is.
pub fn kind(machine: usize) -> usize {
    if machine == casino::DOLLAH { OWN } else { machine % ALL.len() }
}

pub fn of(machine: usize) -> &'static Character {
    ALL.get(kind(machine)).unwrap_or(&TOP)
}

/// What Dollah says to it when he lies on his driveway, or has rolled there. Picked by the pull, as everything they say.
pub fn says(pull: u32, roll: &Roll) -> &'static str {
    let up = roll.at > roll.from;
    let all: &[&'static str] = match roll.hits {
        0 => &["Finally. Somebody drive me home.", "I roll up. You swing. Mind the paint.", "Uphill all the way. I had it built."],
        _ if usize::from(roll.at) == SPOTS.len() - 1 => &["Home. Take what you can carry."],
        HITS => &["Close enough. Leave me here.", "I will walk from here. Tomorrow.", "Send my shell to the polisher."],
        _ if up => &["Oh, that was me? Lovely.", "Straight past the mailbox.", "Keep going. My slippers are up there."],
        _ => &["That was the wrong way. I checked.", "I know this ditch. Nice ditch.", "The neighbors are waving again."],
    };
    all[pull as usize % all.len()]
}

/// What a machine says about a pull, if it can be bothered. It never asks for another one.
pub fn remark(machine: usize, pull: u32, stops: [u8; 3], brings: u32) -> Option<&'static str> {
    let count = |what: Symbol| shown(machine, stops).into_iter().filter(|s| *s == what).count();
    if count(Symbol::Albatross) == 2 {
        return Some("Two albatrosses. The third one saw you drive.");
    }
    if brings == 1 {
        return Some("Lemon law. Money back.");
    }
    if Size::of(brings) >= Some(Size::Good) {
        return Some(["The house is thrilled for you. Truly.", "Well played. It was not, but well played.", "Somebody call the valet. This one can tip."][pull as usize % 3]);
    }
    // Dollah has fewer of them.
    (brings == 0 && pull.is_multiple_of(3)).then(|| of(machine).lines).map(|all| all[(pull / 3) as usize % all.len()])
}

/// The front of the lower half, where the belly is.
const FRONT: f32 = -0.05;
/// Before this lies the list of whoever plays, so the names stay behind it.
const NAME: f32 = -0.190;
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
    tower(m, &[(0.14, 0.37, FRONT), (0.90, 0.40, FRONT), (1.76, 0.42, -0.22), (1.76, 0.365, -0.185), (2.03, 0.350, -0.205)], -0.62, |i| (if i == 1 { deep } else { who.body }, [shade, who.body, shade, who.body][i]));
    // It ends behind its name, but whoever looks down from above sees the lid.
    m.floor((-0.350, 0.350), (-0.62, -0.205), 2.03, who.body);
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
    }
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
    tower(m, &[(0.10, 0.30, FRONT), (0.90, 0.40, FRONT), (1.76, 0.42, -0.22), (1.76, 0.33, -0.21), (2.03, 0.33, -0.21)], -0.62, |i| (if i == 1 { deep } else { who.body }, [deep, who.body, deep, deep][i]));
    m.floor((-0.33, 0.33), (-0.62, -0.21), 2.03, deep);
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
    crate_at(m, v(0.30, 2.52, -0.42), v(0.14, 0.035, 0.16), trim);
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

/// Who stands on the cup: from the middle of the roof, half a meter high. The others have theirs in the name.
pub fn figure() -> Shape {
    let mut m = Shape::new();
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
    // The second try, and he would like it to be known.
    let hand = c + v(0.262, 0.130, 0.040);
    m.rod(c + v(0.140, -0.030, 0.0), hand, 0.022, 5, 0x6A3A2A);
    m.sphere(hand, Vec3::splat(0.046), (4, 6), |_, _| SKIN);
    for lean in [-0.030, 0.034] {
        m.rod(hand + v(lean * 0.6, 0.020, 0.0), hand + v(lean * 1.5, 0.125, 0.0), 0.017, 4, SKIN);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_machine_has_words_for_every_pull() {
        for machine in 0..casino::MACHINES {
            let said = (0..48).filter(|pull| remark(machine, *pull, [1, 2, 3], 0).is_some()).count();
            assert_eq!(said, 16, "machine {machine}");
        }
    }

    /// `cargo test -p zoomer what_a_machine_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "only counts"]
    fn what_a_machine_costs() {
        for (what, _) in protocol::slots::THREE {
            let mut m = Shape::new();
            symbols::symbol(&mut m, &symbols::ENAMEL, what, Vec3::ZERO, 1.0);
            println!("{what:?} {}", m.triangles());
        }
        let mut most = 0;
        for i in 0..sim::casino::DOLLAH {
            let kind = kind(i);
            let count = |draw: &dyn Fn(&mut Shape)| {
                let (mut one, mut m) = (Shape::new(), Shape::new());
                draw(&mut one);
                m.add(&one, reels::place(i));
                let glows = m.take(|f| f.colors[0][3] == 0.0).len();
                (glows, light::fine(&m).triangles())
            };
            let (body, window) = (count(&|m| cabinet(m, i)), count(&|m| glass::window(m, i, [3, 9, 14])));
            let (lever, figure) = (lever(kind).triangles(), if kind == 0 { figure().triangles() } else { 0 });
            let name = |plain: bool| logos::name(kind, 0, plain).triangles() + logos::name(kind, 1, plain).triangles();
            // The few within five meters have a finer name.
            let all = body.0 + body.1 + window.0 + window.1 + name(true) + figure + lever;
            println!("{i} {}: {all} (what glows and what is lit: body {body:?}, window {window:?}; name {}, from close by {}, figure {figure}, lever {lever})", ALL[kind].name, name(true), name(false));
            most = most.max(all);
        }
        assert!(most <= 2500, "there are 41 of them, and one has {most}");
    }
}
