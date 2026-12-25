//! The window of a machine: three drums at the bottom of a deep frame, and the small window over them that counts what
//! was won. The frame stands in the room and is lit there. Whoever plays gets drums of their own right before the
//! painted ones, so that both look the same.

use protocol::slots::{REEL, Symbol};

use super::{symbols::{BOX, FINISHES, INK, symbol}, *};
use characters::kind;

/// How far two symbols are apart on a drum, as an angle, and how large the drums are.
pub const APART: f32 = 0.84;
pub const ROUND: f32 = 0.225;
/// How far the middle of a drum is before its edges. A real one would fill the machine.
const BULGE: f32 = 0.030;
/// How far the drums that turn are before the painted ones, with all that is on those.
pub const BEFORE: f32 = 0.036;
/// How far the front of the frame is before the glass. What drives over the reels stays behind it.
const LIP: f32 = 0.120;
/// The way in at the front and at the bottom, and how wide the frame around it is.
const OPEN: (f32, f32) = (0.760, 0.470);
pub const FLOOR: (f32, f32) = (0.735, 0.446);
const WIDE: f32 = 0.045;
/// From the middle of one drum to the next, and how wide each is.
pub const NEXT: f32 = 0.25;
pub const STRIP: f32 = 0.225;
/// The middle of the window that counts, and its size.
const COUNTS: Vec3 = Vec3::new(0.0, 0.336, 0.070);
const COUNTER: (f32, f32) = (0.40, 0.084);
const DARK: Rgb = 0x14101F;
const RED: Rgb = 0xDE3B2C;

/// The strip of a kind of machine, at its middle and at its ends.
const STRIPS: [(Rgb, Rgb); 4] = [(0xFFF6E0, 0xD8BE8C), (0xEAF0EC, 0x9CACB0), (0xFBE6B6, 0xC8964F), (0xF8F0DE, 0xBFB296)];
/// Its frame: the metal, the corners, and what is around it.
const FRAMES: [(Rgb, Corner, Rgb); 4] = [
    (0xE2A436, Corner::Round(0.055), 0x1F5C5A),
    (0xC3CDD2, Corner::Cut(0.040), 0x8E4632),
    (0xF0B02E, Corner::Notch(0.030), 0x4A4440),
    (0xF1E6CC, Corner::Round(0.024), 0x255F75),
];

/// How far out a drum is at this angle.
pub fn out(angle: f32) -> f32 {
    0.004 + BULGE * angle.cos()
}

/// Where a symbol so many places above the middle of the glass is, on the drum. Its edges go around with it.
pub fn on_drum(reel: usize, above: f32) -> Option<Transform> {
    let angle = above * APART;
    let half = (BOX.1 / 2.0 / ROUND).asin();
    let edge = |a: f32| a.clamp(-FRAC_PI_2, FRAC_PI_2).sin() * ROUND;
    let (low, high) = (edge(angle - half), edge(angle + half));
    (angle.abs() < 1.45).then(|| {
        Transform::from_xyz((reel as f32 - 1.0) * NEXT, (low + high) / 2.0, out(angle) + 0.008)
            .with_rotation(Quat::from_rotation_x(-0.22 * angle)).with_scale(v(1.0, (high - low) / BOX.1, 1.0))
    })
}

/// The three drums without symbols, for the middle of the glass. What a good win is on turns to gold, and for a jackpot
/// all of it does.
pub fn drums(m: &mut Shape, kind: usize, win: Option<Size>) {
    const ROWS: i32 = 6;
    let (paper, shade) = STRIPS[kind];
    let last = (FLOOR.1 / 2.0 / ROUND).asin();
    let at = |i: i32| (i as f32 / ROWS as f32 * 2.0 - 1.0) * last;
    let mut row = |i: i32, (l, r): (f32, f32), back: f32, color: Rgb| {
        let p = |x: f32, i: i32| v(x, at(i).sin() * ROUND, out(at(i)) - back);
        m.quad(p(l, i), p(r, i), p(r, i + 1), p(l, i + 1), color);
    };
    for i in 0..ROWS {
        // The frame throws its shade on them from above.
        let dark = [0.75, 0.12, 0.0, 0.0, 0.35, 1.0][i as usize];
        row(i, (-FLOOR.0 / 2.0, FLOOR.0 / 2.0), 0.004, DARK);
        for reel in 0..3 {
            let x = (reel as f32 - 1.0) * NEXT;
            row(i, (x - STRIP / 2.0, x + STRIP / 2.0), 0.0, signs::fade(shade, INK, 0.12 + dark * 0.35));
            // A printed line along both edges.
            let color = match win {
                Some(Size::Good | Size::Jackpot) if matches!(i, 2 | 3) => 0xFFE27C,
                Some(Size::Jackpot) => signs::fade(0xF79A2E, 0xB4501E, dark),
                _ => signs::fade(paper, shade, dark),
            };
            row(i, (x - STRIP / 2.0 + 0.006, x + STRIP / 2.0 - 0.006), -0.004, color);
        }
    }
    // The line that counts is only seen between them.
    for x in [-NEXT / 2.0, NEXT / 2.0] {
        let (w, z) = ((NEXT - STRIP) / 2.0, out(0.0) + 0.004);
        m.quad(v(x - w, -0.005, z), v(x + w, -0.005, z), v(x + w, 0.005, z), v(x - w, 0.005, z), RED);
    }
}

/// The outline of a frame with fewer points in its corners, as there are 41 of each.
fn outline(corner: Corner, size: (f32, f32)) -> Vec<Vec2> {
    let all = corner.outline(size);
    if all.len() < 24 { all } else { all.into_iter().enumerate().filter(|(i, _)| !matches!(i % 6, 1 | 4)).map(|(_, p)| p).collect() }
}

/// See `signs::rim` and `signs::sheet`.
fn rim(m: &mut Shape, at: Vec3, (w, h): (f32, f32), corner: Corner, far: f32, wide: f32, color: Rgb) {
    let [outer, inner] = [far, far + wide].map(|by| outline(corner.inside(by), (w - by * 2.0, h - by * 2.0)));
    for i in 0..outer.len() {
        let j = (i + 1) % outer.len();
        let [a, b, c, d] = [inner[i], outer[i], outer[j], inner[j]].map(|p| at + p.extend(0.0));
        m.quad(a, b, c, d, color);
    }
}

/// From one outline to another, further to the front or further in. The color goes by the side.
fn slope(m: &mut Shape, corner: [Corner; 2], size: [(f32, f32); 2], z: [f32; 2], color: impl Fn(Vec2) -> Rgb) {
    let [a, b] = [0, 1].map(|k| outline(corner[k], size[k]).into_iter().map(|p| p.extend(z[k])).collect::<Vec<_>>());
    for i in 0..a.len() {
        let j = (i + 1) % a.len();
        let along = (a[j] - a[i]).truncate().normalize_or_zero();
        m.quad(a[i], a[j], b[j], b[i], color(Vec2::new(along.y, -along.x)));
    }
}

/// Twelve lamps around the frame.
pub fn lamps() -> impl Iterator<Item = Vec3> {
    let (x, y) = ((OPEN.0 + WIDE) / 2.0, (OPEN.1 + WIDE) / 2.0);
    let across = [-0.345, -0.115, 0.115, 0.345];
    let sides = [(x, 0.125), (x, -0.125)];
    // Around it clockwise, so that light can run.
    let all = across.map(|a| (a, y)).into_iter().chain(sides).chain(across.map(|a| (-a, -y))).chain(sides.map(|(x, y)| (-x, -y)));
    all.map(|(x, y)| v(x, y, LIP))
}

/// A lamp of the frame, with as few faces as it takes.
pub fn lamp(m: &mut Shape, at: Vec3, size: f32, (light, shade): (Rgb, Rgb)) {
    let p = |i: usize| at + (Vec2::from_angle(i as f32 / 8.0 * TAU) * size).extend(0.0);
    let top = at + v(-0.15, 0.2, 0.6) * size;
    for i in 0..8 {
        m.tri(p(i), p(i + 1), top, if (1..5).contains(&i) { light } else { shade });
    }
}

/// Round and flat behind a lamp that is on: what its light does to the metal.
fn halo(m: &mut Shape, at: Vec3, size: f32, color: Rgb) {
    let dots: Vec<Vec2> = (0..8).map(|i| Vec2::from_angle(i as f32 / 8.0 * TAU) * size).collect();
    kit::fan(m, at, &dots, color);
}

/// Every third lamp of all machines, for one of the three turns that the light takes while it runs. It goes around each
/// frame, and on from one machine to its neighbor.
pub fn chase(turn: i32) -> Shape {
    let mut m = Shape::new();
    for i in 0..sim::casino::DOLLAH {
        // Seen from in front they count to the left, and only in the last row to the right.
        let from = if i < 29 { -(i as i32) } else { i as i32 };
        m.add(&third(turn - from), reels::place(i) * reels::glass());
    }
    m
}

/// Every third lamp of one machine, from this one on.
pub fn third(from: i32) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for (_, at) in lamps().enumerate().filter(|(k, _)| (*k as i32 - from) % 3 == 0) {
        halo(&mut m, at + Vec3::Z * 0.008, 0.0215, 0xF08A2C);
        lamp(&mut m, at + Vec3::Z * 0.013, 0.0172, LIT);
    }
    m
}

const LIT: (Rgb, Rgb) = (0xFFFBEA, 0xFFE08A);

/// The lamps of a win, in the space of the glass: which of the twelve are on. They hide those that run around for nothing.
pub fn cheer(on: impl Fn(usize) -> bool) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for (k, at) in lamps().enumerate() {
        let on = on(k);
        if on {
            // Its light has corners, as in every comic.
            let star: Vec<Vec2> = (0..16).map(|i| Vec2::from_angle(i as f32 / 16.0 * TAU) * [0.0390, 0.0215][i % 2]).collect();
            kit::fan(&mut m, at + Vec3::Z * 0.020, &star, 0xFF7A1C);
            lamp(&mut m, at + Vec3::Z * 0.026, 0.0195, LIT);
        } else {
            halo(&mut m, at + Vec3::Z * 0.020, 0.0225, 0x5E2420);
            lamp(&mut m, at + Vec3::Z * 0.026, 0.0150, (0xB87A48, 0x85482C));
        }
    }
    m
}

/// How large a win is, for everything that makes something of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum Size {
    Small,
    Good,
    Jackpot,
}

impl Size {
    /// Nobody celebrates getting their own stake back.
    pub fn of(stakes: u32) -> Option<Self> {
        match stakes {
            0..2 => None,
            2..15 => Some(Self::Small),
            15..70 => Some(Self::Good),
            _ => Some(Self::Jackpot),
        }
    }

    /// For how many seconds the lamps are on. A jackpot takes as long as its song.
    pub fn lasts(self) -> f32 {
        match self { Self::Small => 1.5, Self::Good => 4.0, Self::Jackpot => 7.3 }
    }

    /// How long its number counts.
    fn counts(self) -> f32 {
        match self { Self::Small => 0.4, Self::Good => 1.2, Self::Jackpot => 3.5 }
    }

    /// Which of the meshes for the lamps it is so long after the reels have stopped: one light goes around once, or two
    /// go around opposite each other, or one half takes turns with the other. No lamp is on more than once a second.
    pub fn lamps(self, since: f32) -> usize {
        match self {
            Self::Small => (since * 8.0) as usize % 12,
            Self::Good => 12 + (since * 6.0) as usize % 6,
            Self::Jackpot => 18 + (since * 2.0) as usize % 2,
        }
    }
}

/// All those meshes: see `Size::lamps`.
pub fn cheers() -> [Shape; 20] {
    std::array::from_fn(|i| cheer(|k| shines(i, k)))
}

/// Whether one of the twelve lamps is on in one of them.
fn shines(i: usize, lamp: usize) -> bool {
    match i {
        0..12 => (i + 12 - lamp) % 12 < 3,
        12..18 => (i + 12 - lamp) % 6 < 2,
        _ => lamp % 2 == i % 2,
    }
}

/// All of it for a machine at which nobody sits, for the middle of its glass.
pub fn window(m: &mut Shape, machine: usize, stops: [usize; 3]) {
    let kind = kind(machine);
    let who = characters::of(machine);
    let (metal, corner, body) = FRAMES[kind];
    let grown = |by: f32| (OPEN.0 + by * 2.0, OPEN.1 + by * 2.0);
    let small = corner.inside(WIDE);
    m.lit();
    // Outside: a step in the color of the machine, and then the metal, whose edges are broken.
    let (step, foot) = (0.050, WIDE + 0.026);
    slope(m, [corner, corner], [grown(foot), grown(foot)], [-0.055, step], |_| body);
    rim(m, Vec3::Z * step, grown(foot), corner, 0.0, 0.014, body);
    slope(m, [corner, corner], [grown(WIDE), grown(WIDE)], [step - 0.004, LIP - 0.014], |_| signs::fade(metal, 0x3A2038, 0.35));
    slope(m, [corner, corner], [grown(WIDE), grown(WIDE - 0.010)], [LIP - 0.014, LIP], |way| if way.y > 0.3 || way.x < -0.8 { signs::fade(metal, 0xFFFFFF, 0.45) } else { signs::fade(metal, 0x3A2038, 0.30) });
    rim(m, Vec3::Z * LIP, grown(WIDE - 0.010), corner, 0.0, WIDE - 0.010, metal);
    m.glowing();
    // Light comes out from under the metal.
    rim(m, Vec3::Z * (step - 0.004), grown(foot - 0.014), corner, 0.0, 0.013, who.glow);
    slope(m, [small, small], [OPEN, FLOOR], [LIP, 0.0], |way| if way.y > 0.5 { DARK } else if way.y < -0.5 { signs::fade(who.glow, 0x6A2F4A, 0.45) } else { 0x2A2040 });
    drums(m, kind, None);
    for (reel, stop) in stops.into_iter().enumerate() {
        for by in -1..=1i32 {
            let Some(at) = on_drum(reel, by as f32) else { continue };
            let mut one = Shape::new();
            one.glowing();
            symbol(&mut one, FINISHES[kind], REEL[(stop as i32 + by).rem_euclid(20) as usize], Vec3::ZERO, 1.0);
            m.add(&one, at);
        }
    }
    // Which line counts: an arrow on each side.
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32, z: f32| v(side * x, y, LIP + z);
        let (far, tip) = (OPEN.0 / 2.0 + 0.038, OPEN.0 / 2.0 - 0.018);
        for (up, color) in [(1.0f32, 0xFF6A4E), (-1.0, 0xB02A28)] {
            let three = [p(far, 0.0, 0.016), p(far, up * 0.036, 0.004), p(tip, 0.0, 0.008)];
            if side * up > 0.0 { m.tri(three[0], three[1], three[2], color) } else { m.tri(three[0], three[2], three[1], color) };
        }
    }
    for at in lamps() {
        dollah::dim(m, at + Vec3::Z * 0.004, 0.0150);
    }
    m.glowing();
    // Lamps need something dark around them, or nobody sees that they are on.
    let at = LIP + 0.004;
    if kind == 2 {
        for y in [-1.0f32, 1.0].map(|side| side * (OPEN.1 + WIDE) / 2.0) {
            for x in [-0.23, 0.0, 0.23] {
                for k in [-1.0f32, 0.0, 1.0] {
                    let (x, h) = (x + k * 0.048, WIDE / 2.0 - 0.008);
                    m.quad(v(x - 0.020, y - h, at), v(x + 0.004, y - h, at), v(x + 0.020, y + h, at), v(x - 0.004, y + h, at), 0x4A3A38);
                }
            }
        }
    } else {
        rim(m, Vec3::Z * at, grown(0.0360), corner.inside(WIDE - 0.0360), 0.0, 0.0270, [0x6A2E1E, 0x4C3038, INK, 0x1C4256][kind]);
    }
    counter(m, machine);
}

/// The window that counts: three arrows down to the reels while there is nothing to count.
fn counter(m: &mut Shape, machine: usize) {
    let who = characters::of(machine);
    let (metal, _, _) = FRAMES[kind(machine)];
    let corner = Corner::Round(0.020);
    let (w, h) = COUNTER;
    let foot = COUNTS - Vec3::Z * 0.010;
    m.lit();
    let mut rest = Shape::new();
    slope(&mut rest, [corner, corner], [(w + 0.030, h + 0.026); 2], [-0.12, 0.012], |_| signs::fade(metal, 0x3A2038, 0.35));
    rim(&mut rest, Vec3::Z * 0.012, (w + 0.030, h + 0.026), corner, 0.0, 0.013, metal);
    m.add(&rest, Transform::from_translation(foot));
    m.glowing();
    // What it is heard through.
    for x in [-0.335f32, 0.335] {
        for y in [-0.024, 0.0, 0.024] {
            m.quad(v(x - 0.062, COUNTS.y + y - 0.006, -0.028), v(x + 0.062, COUNTS.y + y - 0.006, -0.028), v(x + 0.062, COUNTS.y + y + 0.006, -0.028), v(x - 0.062, COUNTS.y + y + 0.006, -0.028), DARK);
        }
    }
    kit::fan(m, foot, &outline(corner, (w, h)), 0x241A38);
    for k in -1..=1 {
        chevron(m, foot + v(k as f32 * 0.085, 0.0, 0.004), 0.030, who.glow);
    }
}

fn chevron(m: &mut Shape, at: Vec3, size: f32, color: Rgb) {
    let p = |x: f32, y: f32| at + v(x, y, 0.0) * size;
    m.quad(p(-1.0, 0.75), p(-1.0, 0.15), p(0.0, -0.75), p(0.0, -0.15), color);
    m.quad(p(0.0, -0.15), p(0.0, -0.75), p(1.0, 0.15), p(1.0, 0.75), color);
}

/// What covers those arrows once there is something to count.
pub fn plate(m: &mut Shape) {
    let corner = Corner::Round(0.018);
    signs::sheet(m, COUNTS - Vec3::Z * 0.002, (COUNTER.0 - 0.004, COUNTER.1 - 0.004), corner, 0x5A1624);
    signs::rim(m, COUNTS + Vec3::Z * 0.002, (COUNTER.0 - 0.004, COUNTER.1 - 0.004), corner, 0.004, 0.005, GOLD);
}

/// The characters of a number that is won, each with a mesh of its own.
pub const DIGITS: &str = "0123456789,";

pub fn digit(m: &mut Shape, what: usize) {
    write(m, Face::Slab, &DIGITS[what..=what], Vec3::ZERO, 0.100, 0.06, GOLD);
}

/// Which character of a text that is, and how far right of its middle, or nothing if the text is shorter.
pub fn spaced(text: &str, i: usize) -> Option<(usize, f32)> {
    let wide = |c: char| if c == ',' { 0.022 } else { 0.049 };
    let what = text.chars().nth(i)?;
    let before: f32 = text.chars().take(i).map(wide).sum();
    let all: f32 = text.chars().map(wide).sum();
    Some((DIGITS.find(what)?, before + (wide(what) - all) / 2.0))
}

/// The same in the window.
pub fn counted_at(text: &str, i: usize) -> Option<(usize, Vec3)> {
    let (what, x) = spaced(text, i)?;
    Some((what, COUNTS + v(x, if DIGITS[what..].starts_with(',') { -0.004 } else { 0.0 }, 0.006)))
}

/// Whether it still counts what was won, so many seconds after the reels have stopped.
pub fn counts(since: f32, stakes: u32) -> bool {
    since < Size::of(stakes).map_or(0.4, Size::counts)
}

/// What the window says so many seconds after the reels have stopped: it counts up, and longer for more.
pub fn counted(since: f32, stakes: u32, points: u32) -> u32 {
    let t = (since / Size::of(stakes).map_or(0.4, Size::counts)).clamp(0.0, 1.0);
    // It runs, and takes its time with the last of it.
    let t = 1.0 - (1.0 - t).powf(1.6);
    // In steps of one point it would only blur.
    if t < 1.0 { (points as f32 * t) as u32 / 5 * 5 } else { points }
}

/// Above and below the symbols that count.
pub fn line(m: &mut Shape) {
    for y in [-0.0925, 0.0925f32] {
        for (h, z, color) in [(0.0062, 0.039, 0x8E1F2B), (0.0034, 0.043, GOLD)] {
            let x = FLOOR.0 / 2.0 - 0.002;
            m.quad(v(-x, y - h, z), v(x, y - h, z), v(x, y + h, z), v(-x, y + h, z), color);
        }
    }
}

/// Whether a symbol is one that a machine of ours can show, for the kit of `reels`.
pub fn known(what: Symbol) -> usize {
    protocol::slots::THREE.iter().position(|t| t.0 == what).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lamps that flash quickly make some people ill. 1.5 times a second is the most in here.
    #[test]
    fn no_lamp_flashes_quickly() {
        for size in [Size::Small, Size::Good, Size::Jackpot] {
            let steps = (size.lasts() * 100.0) as usize;
            for k in 0..12 {
                let on = (0..steps).map(|t| shines(size.lamps(t as f32 / 100.0), k)).collect::<Vec<_>>();
                let times = on.windows(2).filter(|two| !two[0] && two[1]).count();
                assert!(times as f32 <= size.lasts() + 1.0, "{size:?}, lamp {k}: {times} times");
            }
        }
    }
}
