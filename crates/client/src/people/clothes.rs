//! What people one looks at from close by have on: tops, bottoms, shoes and gloves with a real cut. Crowds have the simple
//! ones of `parts`, whose tables also say what there is and in which colors.
//!
//! - one idea for each thing, and the rest of it is plain cloth
//! - cloth ends in a hem that stands off, and is dark inside
//! - what is sewn on follows what it is sewn to, see `Shell::on`
//! - patterns are part of the cloth and never lie on top of it
//! - one fold above an elbow or a knee and one below it, on the side where the cloth gets pushed together

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{
    Character, Slot, fine,
    parts::{Cover, Kit, Part, WHITE, dim, mix, v},
    rig::{ARMS, Joint, LEGS},
};
use crate::art::{Rgb, Shape, scatter};

pub mod outfits;

/// What light falls on and comes back from.
const SHINE: Rgb = 0xE9ECD0;
/// How much darker cloth is where one looks into it.
const INSIDE: f32 = 0.62;

/// What cloth looks like, in the two colors of what is made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Print {
    /// The way it was drawn first, as nothing else is.
    Own,
    Plain,
    Stripes,
    Upright,
    Pins,
    /// One stripe across the chest.
    Band,
    /// The right side in one color and the left one in the other.
    Halves,
    /// Above in one color and below in the other.
    Blocks,
    Squares,
    Gingham,
    Tartan,
    Diamonds,
    Zigzag,
    Dots,
    Flowers,
    Sunset,
    /// Two broad ones from top to bottom, as on shirts for bowling.
    Panels,
}

/// How many there can be of one thing, as they have to fit into two bits.
#[cfg(test)]
pub const MOST: usize = 4;

/// What each thing comes in, with names. The first is what everybody had before there was a choice, and the places
/// of the others are saved and sent: only add new ones at the end.
pub fn styles(slot: Slot, key: &str) -> &'static [(&'static str, Print)] {
    match (slot, key) {
        (Slot::Top, "polo") => &[("Plain", Print::Plain), ("Stripes", Print::Stripes), ("Chest band", Print::Band), ("Halves", Print::Halves)],
        (Slot::Top, "hawaiian") => &[("Blossoms", Print::Own), ("Sunset", Print::Sunset), ("Waves", Print::Zigzag), ("Bowling", Print::Panels)],
        (Slot::Top, "tuxedo") => &[("Plain", Print::Plain), ("Pinstripes", Print::Pins), ("Tartan", Print::Tartan), ("Dots", Print::Dots)],
        (Slot::Top, "argyle") => &[("Argyle", Print::Own), ("Plain", Print::Plain), ("Stripes", Print::Stripes), ("Zigzag", Print::Zigzag)],
        (Slot::Top, "scoop") => &[("Stripes", Print::Own), ("Plain", Print::Plain), ("Gingham", Print::Gingham), ("Dots", Print::Dots)],
        (Slot::Top, "racer") => &[("Chest band", Print::Own), ("Halves", Print::Halves), ("Checkered", Print::Squares), ("Hoops", Print::Stripes)],
        (Slot::Top, "robe") => &[("Plain", Print::Plain), ("Stripes", Print::Upright), ("Tartan", Print::Tartan), ("Dots", Print::Dots)],
        (Slot::Top, "tee") => &[("Plain", Print::Own), ("Stripes", Print::Stripes), ("Chest band", Print::Band), ("Zigzag", Print::Zigzag)],
        (Slot::Bottoms, "chinos") => &[("Plain", Print::Plain), ("Pinstripes", Print::Pins), ("Tartan", Print::Tartan), ("Dots", Print::Dots)],
        (Slot::Bottoms, "plus_fours") => &[("Plain", Print::Plain), ("Tartan", Print::Tartan), ("Gingham", Print::Gingham)],
        (Slot::Bottoms, "shorts") => &[("Plain", Print::Plain), ("Blossoms", Print::Flowers), ("Stripes", Print::Upright), ("Gingham", Print::Gingham)],
        (Slot::Bottoms, "checks") => &[("Checks", Print::Own), ("Harlequin", Print::Diamonds), ("Tartan", Print::Tartan), ("Zigzag", Print::Zigzag)],
        (Slot::Bottoms, "tracksuit") => &[("Side stripe", Print::Own), ("Plain", Print::Plain), ("Two colors", Print::Blocks), ("Halves", Print::Halves)],
        (Slot::Bottoms, "turn_ups") => &[("Plain", Print::Own), ("Pinstripes", Print::Pins), ("Tartan", Print::Tartan)],
        (Slot::Shoes, "golf") => &[("Saddle", Print::Own), ("Plain", Print::Plain), ("Two colors", Print::Blocks)],
        (Slot::Shoes, "trainers") => &[("Stripe", Print::Own), ("Plain", Print::Plain), ("Checkered", Print::Squares)],
        (Slot::Shoes, "sandals") => &[("Plain", Print::Plain), ("Striped", Print::Stripes), ("Argyle", Print::Diamonds)],
        _ => &[],
    }
}

/// Whether nothing is seen of the legs of whoever wears this, except for the ankles.
pub fn covers_legs(it: &Character) -> bool {
    matches!(it.part(Slot::Bottoms).key, "chinos" | "checks" | "tracksuit" | "plus_fours" | "torn" | "uniform")
}

/// Draws what somebody has on there, unless it is made with care already.
pub fn wear(kit: &mut Kit, it: &Character, slot: Slot) -> bool {
    let (a, b) = (it.paint(slot, 0), it.paint(slot, 1));
    // How much of the shin is left above boots, and 0 without any.
    let boot = match it.part(Slot::Shoes).key {
        "boots" => BOOT,
        "tall" => outfits::TALL,
        _ => 0.0,
    };
    let cloth = Cloth { print: it.print(slot), a, b };
    match (slot, it.part(slot).key) {
        (Slot::Top, "polo") => polo(kit, cloth),
        (Slot::Top, "hawaiian") => hawaiian(kit, cloth),
        (Slot::Top, "tuxedo") => tuxedo(kit, cloth),
        (Slot::Top, "argyle") => argyle(kit, cloth),
        (Slot::Top, "hi_vis") => hi_vis(kit, a, b),
        (Slot::Top, "scoop") => scoop(kit, cloth),
        (Slot::Top, "racer") => racer(kit, cloth),
        (Slot::Top, "robe") => robe(kit, cloth),
        (Slot::Top, "tee") if cloth.print != Print::Own => tee(kit, cloth.toned()),
        (Slot::Bottoms, "chinos") => chinos(kit, cloth, boot),
        (Slot::Bottoms, "plus_fours") => plus_fours(kit, cloth, boot),
        (Slot::Bottoms, "shorts") if cloth.print == Print::Plain => fine::shorts(kit, a, b),
        (Slot::Bottoms, "shorts") => shorts(kit, cloth, 0.88, true),
        (Slot::Bottoms, "turn_ups") if cloth.print != Print::Own => shorts(kit, cloth.toned(), 1.01, false),
        (Slot::Bottoms, "checks") if cloth.print == Print::Own => checks(kit, a, b, boot),
        (Slot::Bottoms, "checks") => trousers(kit, cloth, b, 0.96, boot),
        (Slot::Bottoms, "tracksuit") => tracksuit(kit, cloth, boot),
        (Slot::Top, "leather") => outfits::leather(kit, cloth),
        (Slot::Top, "uniform") => outfits::uniform_shirt(kit, cloth),
        (Slot::Bottoms, "torn") => outfits::torn(kit, cloth, boot),
        (Slot::Bottoms, "uniform") => outfits::uniform_trousers(kit, cloth, boot, outfits::leaves_the_belt_free(it.part(Slot::Top).key)),
        (Slot::Shoes, "tall") => outfits::tall_boots(kit, a, b),
        (Slot::Shoes, "golf") => golf_shoes(kit, cloth),
        (Slot::Shoes, "sandals") => sandals(kit, a, Cloth { a: b, b: a, ..cloth }, it.part(Slot::Bottoms).key == "plus_fours"),
        (Slot::Shoes, "trainers") => trainers(kit, cloth),
        (Slot::Shoes, "boots") => boots(kit, a, b),
        (Slot::Shoes, "flippers") => fine::flippers(kit, a, b),
        (Slot::Shoes, "bunny") => bunny(kit, a, b),
        (Slot::Gloves, "golf") => golf_glove(kit, a),
        (Slot::Gloves, "driving") => driving_gloves(kit, a),
        (Slot::Gloves, "rubber") => rubber_gloves(kit, a, it.part(Slot::Top)),
        (Slot::Gloves, "boxing") => boxing_gloves(kit, a, b),
        _ => return false,
    }
    true
}

// ------------------------------------------------------------------- Tools

/// Once around a body or a limb: how high, half the width and depth, and how far right and back its middle is.
#[derive(Clone, Copy)]
struct Hoop {
    y: f32,
    x: f32,
    z: f32,
    at: Vec2,
}

fn hoop(y: f32, x: f32, z: f32) -> Hoop {
    Hoop { y, x, z, at: Vec2::ZERO }
}

fn round(y: f32, r: f32) -> Hoop {
    hoop(y, r, r)
}

impl Hoop {
    fn back(self, by: f32) -> Self {
        Self { at: self.at + Vec2::Y * by, ..self }
    }

    fn aside(self, by: f32) -> Self {
        Self { at: self.at + Vec2::X * by, ..self }
    }

    fn more(self, by: f32) -> Self {
        Self { x: self.x + by, z: self.z + by, ..self }
    }

    fn to(self, other: Self, t: f32) -> Self {
        Self { y: self.y.lerp(other.y, t), x: self.x.lerp(other.x, t), z: self.z.lerp(other.z, t), at: self.at.lerp(other.at, t) }
    }

    /// The point in that direction: 0 is right, and a quarter further is ahead.
    fn point(&self, a: f32, out: f32) -> Vec3 {
        let (s, c) = a.sin_cos();
        v(self.at.x + c * (self.x + out), self.y, self.at.y - s * (self.z + out))
    }

    /// As many points as there are sides. The first side looks right, and there is one that looks straight ahead if their
    /// number can be divided by four.
    fn points(&self, sides: usize) -> Vec<Vec3> {
        (0..sides).map(|i| self.point((i as f32 - 0.5) / sides as f32 * TAU, 0.0)).collect()
    }
}

/// How far ahead a side looks, from 1 at the toes to -1 at the heel.
fn ahead(side: usize, sides: usize) -> f32 {
    (side as f32 / sides as f32 * TAU).sin()
}

/// Closes both ends of rows of points that go around something.
fn close(m: &mut Shape, rows: &[Vec<Vec3>], ends: [Rgb; 2]) {
    let middle = |row: &[Vec3]| row.iter().sum::<Vec3>() / row.len() as f32;
    let (low, high) = (&rows[0], &rows[rows.len() - 1]);
    let n = low.len();
    for i in 0..n {
        let j = (i + 1) % n;
        m.tri(low[j], low[i], middle(low), ends[0]).tri(high[i], high[j], middle(high), ends[1]);
    }
}

/// Cloth through rows of points from the bottom up, with a color for each row and side. It is round where it bends a
/// little, and has an edge where it bends a lot.
fn sew(rows: &[Vec<Vec3>], ends: [Rgb; 2], color: impl Fn(usize, usize) -> Rgb) -> Shape {
    let mut m = Shape::new();
    let n = rows[0].len();
    for (i, pair) in rows.windows(2).enumerate() {
        for k in 0..n {
            let j = (k + 1) % n;
            m.quad(pair[0][k], pair[0][j], pair[1][j], pair[1][k], color(i, k));
        }
    }
    close(&mut m, rows, ends);
    m.soften();
    m
}

/// The same around hoops.
fn wrap(hoops: &[Hoop], sides: usize, ends: [Rgb; 2], color: impl Fn(usize, usize) -> Rgb) -> Shape {
    sew(&hoops.iter().map(|h| h.points(sides)).collect::<Vec<_>>(), ends, color)
}

/// Cloth of diamonds. Each of them is around a corner where row and side are even together, or odd together.
fn diamonds(rows: &[Vec<Vec3>], ends: [Rgb; 2], color: impl Fn(usize, usize) -> Rgb) -> Shape {
    let mut m = Shape::new();
    let n = rows[0].len();
    for i in 0..rows.len() - 1 {
        for k in 0..n {
            let j = (k + 1) % n;
            let (a, b, c, d) = (rows[i][k], rows[i][j], rows[i + 1][j], rows[i + 1][k]);
            if (i + k) % 2 == 0 {
                m.tri(a, b, d, color(i, k)).tri(b, c, d, color(i + 1, j));
            } else {
                m.tri(a, b, c, color(i, j)).tri(a, c, d, color(i + 1, k));
            }
        }
    }
    close(&mut m, rows, ends);
    m.soften();
    m
}

/// Printed cloth, with a color for each row. `bloom` says which color the blossom at a corner has, if there is one.
fn printed(rows: &[Vec<Vec3>], ends: [Rgb; 2], cloth: impl Fn(usize) -> Rgb, dots: bool, bloom: impl Fn(usize, usize) -> Option<Rgb>) -> Shape {
    let mut m = Shape::new();
    let n = rows[0].len();
    for i in 0..rows.len() - 1 {
        let color = cloth(i);
        for k in 0..n {
            let j = (k + 1) % n;
            let p = [rows[i][k], rows[i][j], rows[i + 1][j], rows[i + 1][k]];
            let own = [bloom(i, k), bloom(i, j), bloom(i + 1, j), bloom(i + 1, k)];
            if own == [None; 4] {
                m.quad(p[0], p[1], p[2], p[3], color);
                continue;
            }
            // A quarter of a blossom in each corner that has one, two round leaves of it with a notch between them, and
            // cloth in between.
            let at = |q: usize, along: f32, across: f32| {
                let (next, before, far) = (p[(q + 1) % 4], p[(q + 3) % 4], p[(q + 2) % 4]);
                p[q].lerp(next, along).lerp(before.lerp(far, along), across)
            };
            let middle = p.iter().sum::<Vec3>() / 4.0;
            let mut edge: Vec<Vec3> = Vec::new();
            for q in 0..4 {
                let Some(own) = own[q] else {
                    edge.push(p[q]);
                    continue;
                };
                let leaf: &[(f32, f32)] = if dots { &[(0.0, 0.29), (0.205, 0.205), (0.29, 0.0)] } else { &[(0.0, 0.22), (0.16, 0.44), (0.40, 0.40), (0.44, 0.16), (0.22, 0.0)] };
                let leaf: Vec<_> = leaf.iter().map(|&(x, y)| at(q, x, y)).collect();
                // The tips of a blossom hide a corner of the cloth from its middle, so that gets a piece of its own.
                let (before, after) = (at(q, 0.0, 0.5), at(q, 0.5, 0.0));
                if !dots {
                    m.tri(before, leaf[0], leaf[1], color).tri(leaf[3], leaf[4], after, color);
                }
                for pair in leaf.windows(2) {
                    m.tri(p[q], pair[1], pair[0], own);
                }
                if dots {
                    edge.extend(leaf);
                } else {
                    edge.extend([before, leaf[1], leaf[2], leaf[3], after]);
                }
            }
            for i in 0..edge.len() {
                m.tri(middle, edge[i], edge[(i + 1) % edge.len()], color);
            }
        }
    }
    close(&mut m, rows, ends);
    m.soften();
    m
}

/// Which blossoms there are at the corners of cloth in the first color: in the other one, white ones and dark ones.
fn blossoms(color: Rgb, flower: Rgb, seed: usize) -> impl Fn(usize, usize) -> Option<Rgb> {
    move |row, side| match scatter((row + seed) as i32 * 31 + 5, side as i32 * 3) {
        _ if (row + side) % 2 == 1 => None,
        r if r < 0.36 => Some(flower),
        r if r < 0.62 => Some(WHITE),
        r if r < 0.84 => Some(dim(color, 0.72)),
        _ => None,
    }
}

/// Cloth in two colors.
#[derive(Clone, Copy)]
struct Cloth {
    print: Print,
    a: Rgb,
    b: Rgb,
}

/// The hem of a piece: how many of its hoops it has, and its color.
type Hem = (usize, Rgb);

impl Cloth {
    /// For what has only one color to choose: the other is a lighter one of it, or a darker one if it is light itself.
    fn toned(self) -> Self {
        let light = [16, 8, 0].iter().map(|at| self.a >> at & 255).sum::<Rgb>() > 420;
        Self { b: if light { dim(self.a, 0.66) } else { mix(self.a, 0xFBEBCF, 0.55) }, ..self }
    }

    fn plain(self) -> Self {
        Self { print: Print::Plain, ..self }
    }

    /// Dots or blossoms, but none at the ends and on the hem.
    fn printed_on(self, rows: &[Vec<Vec3>], ends: [Rgb; 2], (start, hem): Hem, side: f32) -> Shape {
        let (last, dots) = (rows.len() - 1, self.print == Print::Dots);
        let bloom = blossoms(self.a, self.b, if side < 0.0 { 20 } else { 41 });
        printed(rows, ends, |i| if i < start { hem } else { self.a }, dots, |i, k| match i {
            _ if i <= start || i == last => None,
            _ if dots => ((i + k) % 2 == 0).then_some(self.b),
            _ => bloom(i, k),
        })
    }

    /// For sleeves, which don't have what is only on the chest.
    fn sleeve(self) -> Self {
        if matches!(self.print, Print::Band | Print::Panels) { self.plain() } else { self }
    }

    /// Around hoops from the bottom up. `side` is -1 or 1 for an arm or a leg, and 0 for a body.
    fn around(self, hoops: &[Hoop], sides: usize, hem: Hem, ends: [Rgb; 2], side: f32) -> Shape {
        self.bent(hoops, sides, hem, ends, side, |p| p)
    }

    /// The same with every point moved. What is printed on it is as wide as it is high wherever that is, also on shoulders.
    fn bent(self, hoops: &[Hoop], sides: usize, (from, hem): Hem, ends: [Rgb; 2], side: f32, bend: impl Fn(Vec3) -> Vec3) -> Shape {
        let Self { print, a, b } = self;
        let all = &hoops[from.saturating_sub(1)..];
        // How far it is along the cloth from its lower end.
        let mut far = vec![0.0];
        for p in all.windows(2) {
            let out = ((p[1].x - p[0].x).abs() + (p[1].z - p[0].z).abs()) / 2.0;
            far.push(far[far.len() - 1] + (p[1].y - p[0].y).hypot(out).max(1e-5));
        }
        let long = far[far.len() - 1];
        let wide = all.iter().map(|h| (h.x + h.z) / 2.0).fold(0.0, f32::max);
        let at = |s: f32| {
            let i = far.windows(2).position(|f| s <= f[1]).unwrap_or(far.len() - 2);
            all[i].to(all[i + 1], ((s - far[i]) / (far[i + 1] - far[i])).clamp(0.0, 1.0))
        };
        let turn = TAU / sides as f32;
        let even = |step: f32| {
            let count = (long / step).round().max(1.0);
            (count as usize, long / count)
        };
        let below: Vec<Hoop> = hoops[..from.saturating_sub(1)].to_vec();
        let start = below.len();
        let usual: Vec<f32> = (0..sides).map(|i| (i as f32 - 0.5) * turn).collect();
        let go = |h: &Hoop, angles: &[f32]| angles.iter().map(|a| bend(h.point(*a, 0.0))).collect::<Vec<_>>();

        // What does not follow rows and sides.
        if matches!(print, Print::Zigzag | Print::Diamonds | Print::Dots | Print::Flowers) {
            let (count, step) = even(if print == Print::Zigzag { wide * turn * 0.85 } else { wide * turn });
            let mut rows: Vec<_> = below.iter().map(|h| go(h, &usual)).collect();
            rows.extend((0..=count).map(|i| {
                let off = if print == Print::Zigzag && i > 0 && i < count { step * 0.40 } else { 0.0 };
                usual.iter().enumerate().map(|(k, a)| {
                    let s = i as f32 * step + if k % 2 == 0 { off } else { -off };
                    bend(at(s).point(*a, 0.0))
                }).collect()
            }));
            return match print {
                Print::Zigzag => sew(&rows, ends, |i, _| if i < start { hem } else if (i - start) % 2 == 1 { b } else { a }),
                Print::Diamonds => diamonds(&rows, ends, |i, _| if i < start { hem } else if (i - start) % 2 == 1 { b } else { a }),
                _ => self.printed_on(&rows, ends, (start, hem), side),
            };
        }

        // Where a side begins and of which kind it is, and the same for the rows.
        let (mut around, mut up): (Vec<(f32, usize)>, Vec<(f32, usize)>) = (usual.iter().copied().zip(0..).collect(), vec![(0.0, 0)]);
        let line = 0.0042 / wide;
        let steps = |step: f32| {
            let (count, step) = even(step);
            (0..count).map(|i| (i as f32 * step, i)).collect::<Vec<_>>()
        };
        match print {
            Print::Pins => around = usual.iter().flat_map(|a| [(a - line, 1), (a + line, 0)]).collect(),
            Print::Halves => around.iter_mut().for_each(|a| a.0 += turn / 2.0),
            Print::Stripes => up = steps(0.050),
            Print::Squares | Print::Gingham => up = steps(wide * turn),
            Print::Band => up = [0.0, 0.50, 0.68].into_iter().zip(0..).map(|(t, i)| (long * t, i)).collect(),
            Print::Sunset => up = [0.0, 0.20, 0.38, 0.54, 0.70].into_iter().zip(0..).map(|(t, i)| (long * t, i)).collect(),
            Print::Tartan => {
                // Cloth, and a band with a line in its middle.
                around = (0..sides / 2).flat_map(|i| {
                    let from = usual[i * 2];
                    [(from, 0), (from + turn, 1), (from + turn * 1.5 - line, 2), (from + turn * 1.5 + line, 1)]
                }).collect();
                let (count, step) = even(wide * turn * 2.0);
                let thin = 0.0042;
                up = (0..count).flat_map(|i| {
                    let from = i as f32 * step;
                    [(from, 0), (from + step * 0.5, 1), (from + step * 0.75 - thin, 2), (from + step * 0.75 + thin, 1)]
                }).collect();
            }
            _ => {}
        }
        // It bends where the hoops are, too, unless the print does so right beside them.
        let mut cuts: Vec<(f32, usize)> = up.clone();
        cuts.push((long, 0));
        for s in &far {
            if cuts.iter().all(|c| (c.0 - s).abs() > if up.len() > 1 { 0.009 } else { 1e-6 }) {
                cuts.push((*s, up.iter().rev().find(|c| c.0 <= *s).map_or(0, |c| c.1)));
            }
        }
        cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
        let angles: Vec<f32> = around.iter().map(|a| a.0).collect();
        let mut rows: Vec<_> = below.iter().map(|h| go(h, &angles)).collect();
        rows.extend(cuts.iter().map(|c| go(&at(c.0), &angles)));
        let ahead = |k: usize| {
            // How many sides it is away from the middle, in front or behind.
            let quarter = sides as f32 / 4.0;
            let k = k as f32;
            (k - quarter).abs().min((k - quarter * 3.0).abs())
        };
        sew(&rows, ends, |i, k| {
            if i < start {
                return hem;
            }
            let (row, col) = (cuts[i - start].1, around[k].1);
            let other = match print {
                Print::Stripes => row % 2 == 1,
                Print::Band => row == 1,
                Print::Upright => col % 2 == 0,
                Print::Pins => col == 1,
                Print::Squares => (row + col) % 2 == 1,
                Print::Halves if side == 0.0 => (sides / 4..sides * 3 / 4).contains(&col),
                Print::Halves => side < 0.0,
                Print::Panels => (1.5..3.5).contains(&ahead(col)),
                Print::Gingham => return [a, mix(a, b, 0.5), b][row % 2 + col % 2],
                Print::Tartan if row == 2 || col == 2 => true,
                Print::Tartan => return [a, mix(a, b, 0.24), mix(a, b, 0.48)][row + col],
                // The sea below, and the sun above.
                Print::Sunset => return [dim(a, 0.70), a, mix(a, WHITE, 0.45), mix(b, WHITE, 0.45), b][row],
                _ => false,
            };
            if other { b } else { a }
        })
    }
}

/// Hoops that something can be sewn to.
struct Shell(Vec<Hoop>);

impl Shell {
    fn ring(&self, y: f32) -> Hoop {
        let all = &self.0;
        let i = all.windows(2).position(|p| y <= p[1].y && p[1].y > p[0].y).unwrap_or(all.len() - 2);
        let (a, b) = (all[i], all[i + 1]);
        a.to(b, ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0))
    }

    /// Hoops in even steps between two heights.
    fn between(&self, (low, high): (f32, f32), steps: usize) -> Vec<Hoop> {
        (0..=steps).map(|i| self.ring(low.lerp(high, i as f32 / steps as f32))).collect()
    }

    /// Where it is this far to the side and up, seen from the front (-1) or from behind (1), and which way it looks there.
    fn on(&self, x: f32, y: f32, face: f32) -> (Vec3, Vec3) {
        let h = self.ring(y);
        let c = ((x - h.at.x) / h.x).clamp(-0.985, 0.985);
        let s = (1.0 - c * c).sqrt();
        let out = v(c / h.x, 0.0, face * s / h.z).normalize();
        // On shoulders that is up more than out.
        let (low, high) = (self.ring(y - 0.012), self.ring(y + 0.012));
        let steep = |a: f32, b: f32| (a - b) / (high.y - low.y).max(1e-4);
        let up = c * c * steep(low.x, high.x) + s * s * steep(low.z, high.z);
        (v(h.at.x + c * h.x, y, h.at.y + face * s * h.z), (out + Vec3::Y * up.clamp(-0.5, 2.5)).normalize())
    }

    /// A piece of cloth on it, from the bottom up: how high, and from where to where. It is this thick.
    fn patch(&self, m: &mut Shape, rows: &[(f32, f32, f32)], thick: f32, color: Rgb) {
        self.patch_on(m, -1.0, rows, thick, color);
    }

    fn patch_on(&self, m: &mut Shape, face: f32, rows: &[(f32, f32, f32)], thick: f32, color: Rgb) {
        // It bends wherever that does.
        let mut all = vec![rows[0]];
        for pair in rows.windows(2) {
            let ((y0, a0, b0), (y1, a1, b1)) = (pair[0], pair[1]);
            for h in self.0.iter().filter(|h| h.y > y0 + 0.004 && h.y < y1 - 0.004) {
                let t = (h.y - y0) / (y1 - y0);
                if h.y > all[all.len() - 1].0 + 0.004 {
                    all.push((h.y, a0.lerp(a1, t), b0.lerp(b1, t)));
                }
            }
            all.push(pair[1]);
        }
        let wide = all.iter().map(|r| (r.1 - r.2).abs()).fold(0.0, f32::max);
        let steps = (wide / 0.036).ceil().max(1.0) as usize;
        let grid: Vec<Vec<Vec3>> = all.iter().map(|&(y, a, b)| {
            // From the left of whoever looks at it.
            let (from, to) = if face < 0.0 { (a.max(b), a.min(b)) } else { (a.min(b), a.max(b)) };
            let at = |t: f32, out: f32| {
                let (p, way) = self.on(from.lerp(to, t), y, face);
                p + way * out
            };
            let mut row = vec![at(0.0, -0.005)];
            row.extend((0..=steps).map(|i| at(i as f32 / steps as f32, thick)));
            row.push(at(1.0, -0.005));
            row
        }).collect();
        let mut it = Shape::new();
        for pair in grid.windows(2) {
            for k in 0..steps + 2 {
                it.quad(pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k], color);
            }
        }
        // The hem below and above.
        let (low, high) = (&grid[0], &grid[grid.len() - 1]);
        let under = |p: &[Vec3], k: usize| p[0].lerp(p[steps + 2], (k as f32 - 1.0) / steps as f32);
        for k in 1..=steps {
            it.quad(under(low, k + 1), under(low, k), low[k], low[k + 1], color);
            it.quad(under(high, k), under(high, k + 1), high[k + 1], high[k], color);
        }
        it.soften();
        m.add(&it, Transform::IDENTITY);
    }

    fn button(&self, m: &mut Shape, (x, y): (f32, f32), r: f32, out: f32, color: Rgb) {
        let (at, way) = self.on(x, y, -1.0);
        let mut it = Shape::new();
        it.lathe(Vec3::ZERO, &[(r, -0.004), (r, 0.004), (r * 0.7, 0.006), (0.0, 0.006)], 8, |_| color);
        m.add(&it, Transform::from_translation(at + way * out).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)));
    }
}

fn put(kit: &mut Kit, joint: Joint, it: &Shape) {
    kit.limb(joint).add(it, Transform::IDENTITY);
}

// -------------------------------------------------------------------- Tops

/// How a top is cut.
#[derive(Clone, Copy)]
struct Cut {
    /// Over the belt instead of behind it.
    hangs: bool,
    /// How far it stands off.
    loose: f32,
    /// From the neck to where it begins.
    neck: f32,
}

const SHIRT: Cut = Cut { hangs: false, loose: 0.0, neck: 0.020 };

/// The top of a sleeve is that much larger than the arm.
const CAP: f32 = 0.012;

/// A top from the hem to the neck.
fn cut(kit: &Kit, it: Cut) -> Shell {
    let (f, flat) = (kit.frame, fine::behind(kit));
    let at = |y: f32, more: f32| {
        let (x, z, back) = fine::trunk(kit, y / f.torso);
        hoop(y, x, z).back(back).more(more + it.loose)
    };
    let waist = |y: f32, x: f32, z: f32| hoop(y, f.waist.0 + x, f.waist.1 + z - flat).back(-flat);
    let mut rows = if it.hangs {
        // Straight down over belts and their buckles.
        vec![waist(-0.086, 0.024, 0.028), waist(-0.086, 0.034, 0.041), waist(-0.066, 0.036, 0.043), waist(0.040, 0.031 + it.loose, 0.037 + it.loose)]
    } else {
        // Tucked in, so it is a little too long there and falls over the belt.
        vec![waist(-0.050, -0.012, -0.012), waist(0.030, 0.010, 0.010), waist(0.046, 0.024, 0.024), at(0.075, 0.012)]
    };
    rows.extend([0.27, 0.40, 0.55, 0.68, 0.77].map(|t| at(f.torso * t, 0.0)));
    // From the neck it falls in one line that touches the round top of the arm.
    let round = f.arm_radius + CAP;
    let own = fine::neck(kit) + it.neck;
    let (neck, joint) = (vec2(own, 0.040), vec2(f.shoulders, -0.05));
    let way = joint - neck;
    let line = Vec2::from_angle((round / way.length()).asin()).rotate(way.normalize());
    let touches = (way.length_squared() - round * round).sqrt();
    let deep = f.chest.1 + it.loose;
    rows.push(hoop(f.torso - 0.078, f.shoulders - 0.008 + it.loose, deep * 0.98));
    rows.push(hoop(f.torso - 0.036, f.shoulders + 0.006 + it.loose, deep * 0.90));
    rows.extend([0.86, 0.62, 0.34, 0.0].map(|k| {
        let p = neck + line * touches * k;
        hoop(f.torso + p.y, p.x, (own * 0.98).lerp(deep * 0.86, k.powf(0.7)))
    }));
    // Never two at the same height but at the hem.
    let mut last = f32::MIN;
    rows.retain(|h| {
        let keep = h.y > last + 0.004 || h.y == last;
        last = last.max(h.y);
        keep
    });
    Shell(rows)
}

/// The round top of a sleeve.
fn cap(rows: &mut Vec<Hoop>, r: f32) {
    rows.extend([(0.0, 1.0), (0.38, 0.925), (0.71, 0.704), (0.92, 0.392), (0.99, 0.14)].map(|(up, wide)| round(r * up, r * wide)));
}

/// Short ones, down to this share of the arm, with a hem that is this wide.
fn short_sleeves(kit: &mut Kit, share: f32, wide: f32, cloth: Cloth, hem: Rgb) {
    let rows = short(kit, share, wide, 0.0);
    for (arm, .., side) in ARMS {
        let it = cloth.sleeve().around(&rows, 12, (4, hem), [dim(hem, INSIDE), cloth.a], side);
        put(kit, arm, &it);
    }
}

fn short(kit: &Kit, share: f32, wide: f32, loose: f32) -> Vec<Hoop> {
    let (len, r) = (kit.frame.arm, kit.frame.arm_radius + loose);
    let low = -len * share;
    let mut rows = vec![round(low, r + 0.013), round(low, r + 0.021), round(low + wide, r + 0.021), round(low + wide + 0.002, r + 0.016), round(-len * 0.30, r + 0.017), round(-len * 0.10, r + 0.013)];
    cap(&mut rows, kit.frame.arm_radius + CAP);
    rows
}

/// Cuffs: their color, how much wider they are than the sleeve, and where on the forearm they begin and end.
type Cuff = (Rgb, f32, f32, f32);

/// Long ones.
fn long_sleeves(kit: &mut Kit, loose: f32, cuff: Cuff, cloth: Cloth) {
    let cloth = cloth.sleeve();
    long_sleeves_by(kit, loose, cuff, |rows, hem, ends, side| cloth.around(rows, 12, hem, ends.map(|c| c.unwrap_or(cloth.a)), side));
}

/// The same with whatever makes them of hoops.
fn long_sleeves_by(kit: &mut Kit, loose: f32, (cuff, out, begin, end): Cuff, make: impl Fn(&[Hoop], Hem, [Option<Rgb>; 2], f32) -> Shape) {
    let (arm_long, long, r) = (kit.frame.arm, kit.frame.forearm, kit.frame.arm_radius);
    let wide = r + loose;
    let mut upper = vec![
        round(-arm_long, wide + 0.009),
        round(-arm_long * 0.92, wide + 0.014).back(-0.003),
        round(-arm_long * 0.83, wide + 0.009),
        round(-arm_long * 0.45, wide + 0.012),
        round(-arm_long * 0.12, wide + 0.012),
    ];
    cap(&mut upper, r + CAP);
    let wrist = r * 0.88 + loose + 0.006;
    let mut lower = vec![
        round(-long * end, wrist + out - 0.007),
        round(-long * end, wrist + out),
        round(-long * begin, wrist + out),
        round(-long * begin + 0.002, wrist),
        round(-long * 0.42, wide + 0.006),
        round(-long * 0.27, wide + 0.007),
        round(-long * 0.17, wide + 0.013).back(-0.003),
    ];
    lower.extend([(0.0, 1.0), (0.5, 0.866), (0.85, 0.527), (0.99, 0.14)].map(|(up, k)| round((wide + 0.010) * up, (wide + 0.010) * k)));
    for (arm, forearm, _, side) in ARMS {
        put(kit, arm, &make(&upper, (0, cuff), [None; 2], side));
        put(kit, forearm, &make(&lower, (4, cuff), [Some(dim(cuff, INSIDE)), None], side));
    }
}

/// Folded over all around the neck, with two points in front. They are `gap` apart, as an angle, and reach this far down.
fn collar(kit: &mut Kit, on: &Shell, (gap, down): (f32, f32), color: Rgb) {
    const STEPS: usize = 14;
    let (top, own) = (kit.frame.torso, on.0[on.0.len() - 1].x);
    let mut rows: [Vec<Vec3>; 4] = Default::default();
    for i in 0..=STEPS {
        // From beside the buttons around the back to their other side, in smaller steps in front.
        let t = i as f32 / STEPS as f32 * 2.0 - 1.0;
        let a = FRAC_PI_2 + PI + t.signum() * t.abs().powf(0.80) * (PI - gap);
        let tip = (1.0 - i.min(STEPS - i) as f32 / 1.4).max(0.0);
        let edge = on.ring(top + 0.022 - down * tip);
        rows[0].push(edge.point(a, 0.001));
        rows[1].push(edge.point(a, 0.010) + Vec3::Y * 0.005);
        rows[2].push(hoop(top + 0.054, own + 0.003, own).point(a, 0.0));
        rows[3].push(hoop(top + 0.034, own - 0.008, own - 0.010).point(a, 0.0));
    }
    let mut m = Shape::new();
    for pair in rows.windows(2) {
        for i in 0..STEPS {
            m.quad(pair[0][i], pair[0][i + 1], pair[1][i + 1], pair[1][i], color);
        }
    }
    for (i, turned) in [(0, false), (STEPS, true)] {
        for k in 1..3 {
            let (a, b, c) = (rows[0][i], rows[k][i], rows[k + 1][i]);
            if turned { m.tri(a, c, b, color) } else { m.tri(a, b, c, color) };
        }
    }
    m.soften();
    put(kit, Joint::Torso, &m);
}

/// In front of whatever is widest there: the neck of slim people, and the chest of others.
fn bow_tie(kit: &mut Kit, on: &Shell, color: Rgb) {
    let chest = on.on(0.0, kit.frame.torso - 0.014, -1.0).0.z - 0.016;
    fine::bow_at(kit, chest.min(-(fine::neck(kit) + 0.066)), color);
}

/// With a placket down to the chest.
fn polo(kit: &mut Kit, cloth: Cloth) {
    let (color, trim) = (cloth.a, cloth.b);
    let (body, y) = (cut(kit, SHIRT), kit.frame.torso);
    let mut m = cloth.around(&body.0, 20, (0, color), [color, dim(color, INSIDE)], 0.0);
    body.patch(&mut m, &[(y * 0.66, 0.020, -0.020), (y + 0.012, 0.020, -0.020)], 0.006, trim);
    for t in [0.71, 0.84] {
        body.button(&mut m, (0.0, y * t), 0.0095, 0.007, WHITE);
    }
    put(kit, Joint::Torso, &m);
    short_sleeves(kit, 0.74, 0.030, cloth, trim);
    collar(kit, &body, (0.16, 0.062), trim);
}

/// Wide, open at the neck, and never tucked in.
fn hawaiian(kit: &mut Kit, cloth: Cloth) {
    let (color, flower) = (cloth.a, cloth.b);
    let (y, skin) = (kit.frame.torso, kit.skin);
    let body = cut(kit, Cut { hangs: true, loose: 0.008, neck: 0.026 });
    let mut rows: Vec<_> = body.0[..2].to_vec();
    rows.extend(body.between((-0.070, y - 0.036), 8));
    rows.extend(body.0.iter().filter(|h| h.y > y - 0.030));
    let points: Vec<_> = rows.iter().map(|h| h.points(16)).collect();
    let n = points.len();
    let bloom = blossoms(color, flower, 0);
    let mut m = if cloth.print == Print::Own {
        printed(&points, [dim(color, INSIDE); 2], |_| color, false, |i, k| if i < 2 || i + 1 == n { None } else { bloom(i, k) })
    } else {
        cloth.around(&body.0, 20, (2, dim(color, 0.80)), [dim(color, INSIDE); 2], 0.0)
    };
    // Skin down to the first button, and both edges of the cloth.
    body.patch(&mut m, &[(y * 0.79, 0.003, -0.003), (y * 0.90, 0.030, -0.030), (y + 0.038, 0.052, -0.052)], 0.004, skin);
    let seam = dim(color, 0.80);
    body.patch(&mut m, &[(-0.084, 0.004, -0.004), (y * 0.79, 0.004, -0.004)], 0.004, seam);
    for t in [0.18, 0.44, 0.70] {
        body.button(&mut m, (-0.016, y * t), 0.0085, 0.002, WHITE);
    }
    // The collar goes on as two flat lapels.
    for side in [-1.0, 1.0] {
        body.patch(&mut m, &[(y * 0.775, 0.0, side * 0.006), (y * 0.86, side * 0.016, side * 0.062), (y * 0.885, side * 0.022, side * 0.080), (y * 0.915, side * 0.030, side * 0.060), (y + 0.020, side * 0.046, side * 0.078)], 0.010, if cloth.print == Print::Sunset { flower } else { color });
    }
    put(kit, Joint::Torso, &m);
    // The sun of a sunset is on the shoulders, and so are the sleeves.
    let collar_color = if cloth.print == Print::Sunset { flower } else { color };
    collar(kit, &body, (0.42, 0.012), collar_color);
    if cloth.print != Print::Own {
        let high = if cloth.print == Print::Sunset { Cloth { print: Print::Plain, a: flower, b: color } } else { cloth };
        return short_sleeves(kit, 0.84, 0.022, high, if cloth.print == Print::Panels { flower } else { high.a });
    }
    let wide = short(kit, 0.84, 0.022, 0.006);
    let shell = Shell(wide.clone());
    let len = kit.frame.arm;
    let mut rows = wide[..3].to_vec();
    rows.extend(shell.between((-len * 0.84 + 0.026, -len * 0.10), 3));
    cap(&mut rows, kit.frame.arm_radius + CAP);
    let points: Vec<_> = rows.iter().map(|h| h.points(10)).collect();
    for (arm, .., side) in ARMS {
        let seed = if side < 0.0 { 20 } else { 41 };
        let bloom = blossoms(color, flower, seed);
        let it = printed(&points, [dim(color, INSIDE), color], |_| color, false, |i, k| if (3..7).contains(&i) { bloom(i, k) } else { None });
        put(kit, arm, &it);
    }
}

/// A jacket with one button and pointed lapels.
fn tuxedo(kit: &mut Kit, cloth: Cloth) {
    let (color, front) = (cloth.a, cloth.b);
    let y = kit.frame.torso;
    let satin = dim(color, 0.70);
    let body = cut(kit, Cut { hangs: true, loose: 0.004, neck: 0.020 });
    // The two halves part below the button, where they are round.
    let (half, middle) = (kit.frame.waist.0 + 0.034, -fine::behind(kit));
    let mut m = cloth.bent(&body.0, 24, (0, color), [dim(color, INSIDE), dim(front, INSIDE)], 0.0, |mut p| {
        let off = (p.x / half).clamp(-1.0, 1.0).asin();
        if p.z < middle && p.y < 0.05 && off.abs() < 0.60 {
            p.y += (0.05 - p.y) * (1.0 - off.abs() / 0.60).powf(0.8);
        }
        p
    });
    // The shirt, and what lies over its edges.
    body.patch(&mut m, &[(y * 0.40, 0.002, -0.002), (y * 0.62, 0.030, -0.030), (y * 0.84, 0.050, -0.050), (y + 0.036, 0.062, -0.062)], 0.004, front);
    for side in [-1.0, 1.0] {
        let lapel = [(0.385, 0.000, 0.010), (0.50, 0.013, 0.040), (0.64, 0.030, 0.068), (0.765, 0.040, 0.094), (0.80, 0.044, 0.064), (0.90, 0.052, 0.074), (1.00, 0.056, 0.084)];
        body.patch(&mut m, &lapel.map(|(t, a, b)| (y * t, side * a, side * b)), 0.011, satin);
    }
    body.button(&mut m, (0.0, y * 0.36), 0.012, 0.003, dim(color, 0.60));
    for t in [0.62, 0.76] {
        body.button(&mut m, (0.0, y * t), 0.0065, 0.004, dim(color, 0.70));
    }
    put(kit, Joint::Torso, &m);
    long_sleeves(kit, 0.003, (color, 0.004, 0.84, 0.90), cloth);
    // The cuffs of the shirt come out below.
    let (len, r) = (kit.frame.forearm, kit.frame.arm_radius * 0.88 + 0.006);
    let cuff = wrap(&[round(-len * 0.975, r - 0.005), round(-len * 0.975, r + 0.001), round(-len * 0.89, r + 0.001)], 12, [dim(front, INSIDE), front], |_, _| front);
    for (_, forearm, ..) in ARMS {
        put(kit, forearm, &cuff);
    }
    collar(kit, &body, (0.16, 0.046), front);
    bow_tie(kit, &body, satin);
}

/// Knitted, over a shirt with a tie.
fn argyle(kit: &mut Kit, cloth: Cloth) {
    let (color, diamond) = (cloth.a, cloth.b);
    const SIDES: usize = 20;
    let y = kit.frame.torso;
    let rib = dim(color, 0.80);
    let body = cut(kit, Cut { loose: 0.004, ..SHIRT });
    // The cuff at the waist is as knitted ones are: tight, with the rest of it falling over.
    let mut low = body.0[..2].to_vec();
    low.extend([body.ring(0.050).more(0.002), body.ring(0.076).more(0.001)]);
    put(kit, Joint::Torso, &wrap(&low, SIDES, [rib; 2], |_, _| rib));
    let mut rows = vec![body.ring(0.078).more(-0.006)];
    rows.extend(body.between((0.080, y * 0.80), 6));
    rows.extend(body.0.iter().filter(|h| h.y > y * 0.80 + 0.008));
    let points: Vec<_> = rows.iter().map(|h| h.points(SIDES)).collect();
    let mut m = if cloth.print == Print::Own {
        // Corner 5 and 6 are to both sides of the middle.
        diamonds(&points, [color; 2], |i, k| if i % 2 == 0 && (2..=6).contains(&i) && (2..=9).contains(&k) { diamond } else { color })
    } else {
        cloth.around(&rows, SIDES, (0, color), [color; 2], 0.0)
    };
    body.patch(&mut m, &[(y * 0.74, 0.002, -0.002), (y + 0.036, 0.062, -0.062)], 0.004, WHITE);
    body.patch(&mut m, &[(y * 0.765, 0.004, -0.004), (y * 0.86, 0.017, -0.017), (y * 0.985, 0.010, -0.010)], 0.011, diamond);
    body.patch(&mut m, &[(y * 0.975, 0.015, -0.015), (y + 0.022, 0.018, -0.018)], 0.017, diamond);
    for side in [-1.0, 1.0] {
        body.patch(&mut m, &[(y * 0.715, 0.0, side * 0.004), (y * 0.745, 0.0, side * 0.018), (y + 0.024, side * 0.058, side * 0.076)], 0.0070, rib);
    }
    put(kit, Joint::Torso, &m);
    long_sleeves(kit, 0.0, (WHITE, 0.004, 0.82, 0.95), Cloth { print: Print::Plain, a: WHITE, b: WHITE });
    collar(kit, &body, (0.18, 0.052), WHITE);
}

/// A vest with a zipper over a shirt, and bands that shine around it and over both shoulders.
fn hi_vis(kit: &mut Kit, color: Rgb, shirt: Rgb) {
    let y = kit.frame.torso;
    let body = cut(kit, Cut { hangs: true, loose: 0.010, neck: 0.030 });
    let mut m = wrap(&body.0, 20, [dim(color, INSIDE), shirt], |_, _| color);
    for t in [0.14, 0.38] {
        let (low, high) = (y * t, y * (t + 0.10));
        let mut rows = vec![body.ring(low)];
        rows.extend(body.between((low, high), 2).iter().map(|h| h.more(0.006)));
        rows.push(body.ring(high));
        m.add(&wrap(&rows, 20, [SHINE; 2], |_, _| SHINE), Transform::IDENTITY);
    }
    // Over the shoulders, in front and behind.
    let x = kit.frame.shoulders * 0.50;
    for face in [-1.0, 1.0] {
        for side in [-1.0, 1.0] {
            let at = |y: f32| (y, side * (x - 0.021), side * (x + 0.021));
            body.patch_on(&mut m, face, &[at(y * 0.475), at(y * 0.80), at(y - 0.010)], 0.007, SHINE);
        }
    }
    // The shirt is under it at the neck.
    body.patch(&mut m, &[(y * 0.88, 0.003, -0.003), (y * 0.94, 0.056, -0.056), (y + 0.038, 0.092, -0.092)], 0.005, shirt);
    body.patch(&mut m, &[(-0.084, 0.006, -0.006), (y * 0.90, 0.006, -0.006)], 0.010, dim(color, 0.66));
    put(kit, Joint::Torso, &m);
    short_sleeves(kit, 0.72, 0.024, Cloth { print: Print::Plain, a: shirt, b: shirt }, dim(shirt, 0.82));
    collar(kit, &body, (0.16, 0.056), shirt);
}

/// Stripes from top to bottom, and a bow tie.
fn scoop(kit: &mut Kit, cloth: Cloth) {
    let (color, stripe) = (cloth.a, cloth.b);
    let (body, y) = (cut(kit, SHIRT), kit.frame.torso);
    // The one in the middle is where the buttons are.
    let (front, sleeve) = if cloth.print == Print::Own { (Cloth { print: Print::Upright, ..cloth }, cloth.plain()) } else { (cloth, cloth) };
    let mut m = front.around(&body.0, 20, (0, color), [color, dim(color, INSIDE)], 0.0);
    for t in [0.22, 0.42, 0.62, 0.82] {
        body.button(&mut m, (0.0, y * t), 0.0090, 0.000, dim(stripe, 0.72));
    }
    put(kit, Joint::Torso, &m);
    short_sleeves(kit, 0.74, 0.042, sleeve, stripe);
    collar(kit, &body, (0.16, 0.052), color);
    bow_tie(kit, &body, stripe);
}

/// One piece, with a collar that stands up and a stripe along the arms.
fn racer(kit: &mut Kit, cloth: Cloth) {
    let (color, stripe) = (cloth.a, cloth.b);
    let (body, y) = (cut(kit, SHIRT), kit.frame.torso);
    let (from, to) = (y * 0.60, y * 0.76);
    let mut rows: Vec<_> = body.0.iter().filter(|h| (h.y - from).abs() > 0.02 && (h.y - to).abs() > 0.02).copied().collect();
    rows.extend([body.ring(from), body.ring(to)]);
    rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut m = if cloth.print == Print::Own {
        wrap(&rows, 20, [color, dim(stripe, INSIDE)], |i, k| match k {
            _ if rows[i].y > from - 0.001 && rows[i].y < to - 0.001 => WHITE,
            0 | 1 | 9 | 10 | 11 | 19 => stripe,
            _ => color,
        })
    } else {
        cloth.around(&body.0, 20, (0, color), [color, dim(stripe, INSIDE)], 0.0)
    };
    body.patch(&mut m, &[(0.040, 0.0055, -0.0055), (y + 0.012, 0.0055, -0.0055)], 0.006, dim(color, 0.66));
    let own = body.0[body.0.len() - 1];
    let neck = [own.more(0.012), own.more(0.010), own.more(0.003), own.more(-0.006), own.more(-0.008)];
    let neck: Vec<_> = neck.iter().zip([0.014, 0.034, 0.062, 0.064, 0.040]).map(|(h, up)| Hoop { y: y + up, ..*h }).collect();
    m.add(&wrap(&neck, 16, [stripe, dim(stripe, INSIDE)], |_, _| stripe), Transform::IDENTITY);
    put(kit, Joint::Torso, &m);
    let cuff = (stripe, 0.002, 0.84, 0.95);
    if cloth.print != Print::Own {
        return long_sleeves(kit, 0.0, cuff, cloth);
    }
    // The first side looks right and the seventh left, and those are the outer ones of one arm and the inner ones of the other.
    long_sleeves_by(kit, 0.0, cuff, |rows, (hem, cuff), ends, _| {
        wrap(rows, 12, ends.map(|c| c.unwrap_or(color)), |i, k| if i + 1 < hem { cuff } else if k % 6 == 0 { stripe } else { color })
    });
}

/// Thick and soft, with a collar down to the belt and a skirt that parts in front.
fn robe(kit: &mut Kit, cloth: Cloth) {
    let (color, trim) = (cloth.a, cloth.b);
    let (f, skin, flat) = (kit.frame, kit.skin, fine::behind(kit));
    let (y, w) = (f.torso, f.waist);
    let body = cut(kit, Cut { loose: 0.008, neck: 0.030, ..SHIRT });
    let mut m = cloth.around(&body.0, 20, (0, color), [color, dim(trim, INSIDE)], 0.0);
    body.patch(&mut m, &[(y * 0.60, 0.002, -0.002), (y * 0.80, 0.036, -0.036), (y + 0.036, 0.060, -0.060)], 0.004, skin);
    for (side, thick) in [(-1.0, 0.013), (1.0, 0.017)] {
        // One half goes over the other.
        let end = if side > 0.0 { -0.030 } else { 0.010 };
        body.patch(&mut m, &[(0.060, side * end, side * (end + 0.044)), (y * 0.50, side * -0.008, side * 0.040), (y * 0.66, side * 0.008, side * 0.062), (y * 0.84, side * 0.034, side * 0.086), (y + 0.024, side * 0.050, side * 0.094)], thick, trim);
    }
    put(kit, Joint::Torso, &m);
    collar(kit, &body, (0.48, 0.0), trim);
    long_sleeves(kit, 0.008, (trim, 0.013, 0.62, 0.92), cloth);

    // The belt, tied on one side.
    let around = |y: f32, out: f32| hoop(y, w.0 + out, w.1 + out - flat).back(-flat);
    let mut m = wrap(&[around(-0.132, 0.034), around(-0.030, 0.034), around(0.018, 0.030)], 20, [dim(color, INSIDE), color], |_, _| color);
    let belt = [around(-0.012, 0.028), around(-0.010, 0.042), around(0.036, 0.042), around(0.038, 0.028)];
    m.add(&wrap(&belt, 20, [trim; 2], |_, _| trim), Transform::IDENTITY);
    let z = -w.1 - 0.046;
    let p = |x: f32, y: f32, out: f32| v(x, y, z - out);
    fine::tress(&mut m, &[(p(0.034, 0.030, 0.0), 0.012, 0.010), (p(0.034, -0.004, 0.004), 0.012, 0.010)], Vec3::NEG_Z, 6, trim);
    for (x, low) in [(0.056, -0.165), (0.016, -0.135)] {
        fine::tress(&mut m, &[(p(0.034, 0.010, 0.0), 0.010, 0.007), (p(x, -0.050, 0.010), 0.014, 0.006), (p(x, low, 0.022), 0.015, 0.006)], Vec3::NEG_Z, 6, trim);
    }
    put(kit, Joint::Hips, &m);
    // Each leg has one half of the skirt, so that it goes along when they walk and lies on their knees when they sit.
    let (hip, low) = (w.0 * 0.5, -f.thigh * 0.82);
    for (thigh, .., side) in LEGS {
        // As far as the outside, and over the other half in the middle.
        let ring = |y: f32, out: f32, over: f32| {
            // With a belly there is less behind than in front, but never less than a leg.
            let deep = (w.1 - flat).max(f.leg_radius + flat) + out;
            hoop(y, (w.0 + out + over) / 2.0, deep).aside(side * ((w.0 + out - over) / 2.0 - hip)).back(-flat - side * 0.006)
        };
        let rows = [ring(low, 0.052, 0.040), ring(low, 0.062, 0.050), ring(low + 0.026, 0.062, 0.050), ring(low + 0.028, 0.057, 0.045), ring(-0.10, 0.036, 0.048), ring(-0.02, 0.012, 0.012), ring(0.02, -0.04, -0.03)];
        put(kit, thigh, &cloth.around(&rows, 16, (4, dim(color, 0.88)), [dim(color, INSIDE), color], side));
    }
}

/// The pocket tee of `woolly` with something printed on it, and so without the pocket.
fn tee(kit: &mut Kit, cloth: Cloth) {
    let (color, y) = (cloth.a, kit.frame.torso);
    let dark = dim(color, 0.80);
    let body = cut(kit, Cut { hangs: true, ..SHIRT });
    let mut m = cloth.around(&body.0, 20, (2, dark), [dim(color, INSIDE); 2], 0.0);
    let own = body.0[body.0.len() - 1];
    let neck: Vec<_> = [(0.012, 0.024), (0.009, 0.040), (-0.004, 0.050), (-0.012, 0.046)].map(|(out, up)| Hoop { y: y + up, ..own.more(out) }).to_vec();
    m.add(&wrap(&neck, 20, [dark, dim(color, INSIDE)], |_, _| dark), Transform::IDENTITY);
    put(kit, Joint::Torso, &m);
    short_sleeves(kit, 0.74, 0.022, cloth, dark);
}

// ----------------------------------------------------------------- Bottoms

/// The round top of a leg, wide enough to go on from the hips.
fn hip(kit: &Kit, more: f32) -> f32 {
    (kit.frame.leg_radius * 1.12).max(kit.frame.waist.0 * 0.5 * 0.93) + more
}

fn dome(rows: &mut Vec<Hoop>, r: f32) {
    rows.extend([(0.0, 1.0), (0.45, 0.893), (0.80, 0.60), (0.97, 0.24)].map(|(up, k)| round(r * up, r * k)));
}

/// The hips, as wide as `fine::seat` has them.
fn hips(kit: &mut Kit, cloth: Cloth) {
    let (w, r, back) = (kit.frame.waist, kit.frame.leg_radius, -fine::behind(kit));
    let deep = w.1.max(r) + back;
    let rows = [hoop(-0.165, w.0 * 0.42, deep * 0.42), hoop(-0.130, w.0 * 0.80, deep * 0.74).back(back * 0.4), hoop(-0.065, w.0 + 0.002, deep * 0.97).back(back), hoop(0.030, w.0 + 0.016, deep + 0.016).back(back)];
    put(kit, Joint::Hips, &cloth.around(&rows, 20, (0, cloth.a), [cloth.a; 2], 0.0));
}

/// The shirt over the round tops of the legs, for wide hips: whoever bends far forward has that in the open behind,
/// and everybody else inside their shirt.
pub fn stretch(kit: &mut Kit, color: Rgb) {
    if kit.belly() <= 0.0 {
        return;
    }
    let (apart, r) = (kit.frame.waist.0 * 0.5, hip(kit, 0.0).max(kit.frame.leg_radius + 0.014));
    // Round at both ends and straight between them, as the legs are side by side.
    let around = |y: f32, round: f32| -> Vec<Vec3> {
        self::round(y, round).points(20).into_iter().map(|p| p + Vec3::X * if p.x.abs() > 1e-4 { apart * p.x.signum() } else { 0.0 }).collect()
    };
    let mut rows: Vec<_> = [0.22_f32, 0.50, 0.78, 0.94].map(|up| around((r + 0.012) * up, (r + 0.012) * (1.0 - up * up).sqrt())).into();
    rows.push(around(r + 0.012, 0.01));
    put(kit, Joint::Hips, &sew(&rows, [color; 2], |_, _| color));
}

/// Printed ones down to this share of the thigh, with a belt or with a band.
fn shorts(kit: &mut Kit, cloth: Cloth, share: f32, belted: bool) {
    let (color, r, len) = (cloth.a, kit.frame.leg_radius, kit.frame.thigh);
    hips(kit, cloth);
    if belted {
        fine::belt_on(kit, cloth.b);
    } else {
        let (w, back) = (kit.frame.waist, -fine::behind(kit));
        let around = |y: f32, out: f32| hoop(y, w.0 + out, w.1.max(r) + back + out).back(back);
        let band = [around(-0.006, 0.014), around(-0.004, 0.021), around(0.032, 0.021), around(0.034, 0.014)];
        put(kit, Joint::Hips, &wrap(&band, 20, [dim(color, 0.80); 2], |_, _| dim(color, 0.80)));
    }
    let top = (r + 0.014).max(kit.frame.waist.0 * 0.5 * 0.93);
    let low = -len * share;
    let mut rows = vec![round(low, r + 0.018), round(low, r + 0.036), round(low + len * 0.09, r + 0.036), round(low + len * 0.09 + 0.002, r + 0.030), round(-len * 0.45, r + 0.032), round(-len * 0.12, top)];
    dome(&mut rows, top);
    for (thigh, .., side) in LEGS {
        put(kit, thigh, &cloth.around(&rows, 12, (4, dim(color, 0.86)), [dim(color, INSIDE), color], side));
    }
}

/// How high boots are, as a share of the shin. Trousers are tucked in there, and fall over the edge a little.
const BOOT: f32 = 0.60;

/// Trousers down to the shoes, wider or narrower at the hem, from the hem up: for the thigh, and for the shin.
fn long_legs(kit: &Kit, hem: f32, boot: f32) -> [Vec<Hoop>; 2] {
    let (thigh, shin, r) = (kit.frame.thigh, kit.frame.shin, kit.frame.leg_radius);
    let top = hip(kit, 0.0);
    let mut upper = vec![round(-thigh, r * 0.97), round(-thigh * 0.93, r * 1.02 + 0.002).back(0.003), round(-thigh * 0.84, r * 0.99), round(-thigh * 0.45, r * 1.05), round(-thigh * 0.18, (r * 1.12).lerp(top, 0.7))];
    dome(&mut upper, top);
    // One fold where it stands on the shoe.
    let mut lower = vec![
        round(0.009 - shin, r * hem - 0.006),
        round(0.009 - shin, r * hem + 0.004),
        round(-shin * 0.90, r * hem + 0.001),
        round(-shin * 0.84, r * hem + 0.007).back(-0.004),
        round(-shin * 0.75, r * hem),
        round(-shin * 0.45, r * 0.95),
        round(-shin * 0.22, r * 0.95),
        round(-shin * 0.12, r * 1.00).back(0.003),
    ];
    if boot > 0.0 {
        // Up at the calf there is more of a leg in it.
        let (low, high) = if boot < BOOT { (0.80, 0.95) } else { (0.68, 0.84) };
        let above = lower.iter().position(|h| h.y > -shin * (boot - 0.095)).unwrap_or(0);
        lower.splice(..above, [round(-shin * 0.90, r * 0.54), round(-shin * (boot + 0.04), r * low), round(-shin * (boot - 0.012), r * high), round(-shin * (boot - 0.075), r * 0.97)]);
    }
    dome(&mut lower, r * 0.98);
    [upper, lower]
}

/// Long ones with a belt, down to the shoes.
fn trousers(kit: &mut Kit, cloth: Cloth, belt: Rgb, hem: f32, boot: f32) {
    let color = cloth.a;
    hips(kit, cloth);
    fine::belt_on(kit, belt);
    let [upper, lower] = long_legs(kit, hem, boot);
    for (thigh, shin, _, side) in LEGS {
        put(kit, thigh, &cloth.around(&upper, 12, (0, color), [color; 2], side));
        put(kit, shin, &cloth.around(&lower, 12, (if boot > 0.0 { 0 } else { 2 }, dim(color, 0.88)), [dim(color, INSIDE), color], side));
    }
}

/// With a slanted pocket on each side.
fn chinos(kit: &mut Kit, cloth: Cloth, boot: f32) {
    trousers(kit, cloth, cloth.b, 0.88, boot);
    let [upper, _] = long_legs(kit, 0.88, boot);
    let (len, shell) = (kit.frame.thigh, Shell(upper));
    for (thigh, .., side) in LEGS {
        let mut m = Shape::new();
        let at = kit.frame.leg_radius * 1.12;
        shell.patch(&mut m, &[(-len * 0.34, side * at * 0.84, side * at * 0.89), (-len * 0.07, side * at * 0.57, side * at * 0.62)], 0.002, dim(cloth.a, 0.80));
        put(kit, thigh, &m);
    }
}

/// Squares all the way down.
fn checks(kit: &mut Kit, color: Rgb, check: Rgb, boot: f32) {
    const SIDES: usize = 16;
    fine::seat_by(kit, |i, k| if (i + k) % 2 == 0 { check } else { color }, check);
    let [upper, lower] = long_legs(kit, 0.96, boot);
    // Each of them is two sides wide.
    let pick = |i: usize, k: usize| if (i + (k + 1) / 2 % 8) % 2 == 0 { color } else { check };
    let (thigh_long, r) = (kit.frame.thigh, kit.frame.leg_radius);
    let (high, low) = (Shell(upper), Shell(lower));
    // As high as they are wide.
    let steps = |len: f32| (len / (r * TAU / 8.0) / 2.0).round().max(1.0) as usize * 2;
    let count = steps(thigh_long);
    let mut upper = high.between((-thigh_long, 0.0), count);
    dome(&mut upper, hip(kit, 0.0));
    upper.remove(count + 1);
    let mut lower = vec![low.0[0]];
    lower.extend(low.between((low.0[0].y + 0.001, 0.0), steps(-low.0[0].y)));
    let last = lower.len() - 1;
    dome(&mut lower, r * 0.98);
    lower.remove(last + 1);
    for (thigh, shin, ..) in LEGS {
        put(kit, thigh, &wrap(&upper, SIDES, [color; 2], |i, k| pick(i.min(count), k)));
        put(kit, shin, &wrap(&lower, SIDES, [dim(check, INSIDE), color], |i, k| pick(i.min(last) + 1, k)));
    }
}

/// With a stripe down the side, tied at the waist and tight at the ankle.
fn tracksuit(kit: &mut Kit, cloth: Cloth, boot: f32) {
    let (color, stripe) = (cloth.a, cloth.b);
    let (w, r, flat) = (kit.frame.waist, kit.frame.leg_radius, fine::behind(kit));
    let around = |y: f32, out: f32| hoop(y, w.0 + out, w.1.max(r) + out - flat).back(-flat);
    let rows = [hoop(-0.165, w.0 * 0.42, w.1.max(r) * 0.42), hoop(-0.130, w.0 * 0.80, w.1.max(r) * 0.74).back(-flat * 0.4), around(-0.065, 0.004), around(-0.020, 0.018), around(-0.017, 0.022), around(0.030, 0.022), around(0.034, 0.016)];
    let halves = cloth.print == Print::Halves;
    let points: Vec<Vec<Vec3>> = rows.iter().map(|h| (0..20).map(|i| h.point(i as f32 / 20.0 * TAU, 0.0)).collect()).collect();
    let mut m = sew(&points, [color; 2], |i, k| {
        let own = if halves && (5..15).contains(&k) { stripe } else { color };
        if i > 2 { dim(own, 0.80) } else { own }
    });
    for (side, low) in [(-1.0, -0.085), (1.0, -0.066)] {
        let z = -w.1.max(r) - 0.026;
        fine::tress(&mut m, &[(v(side * 0.006, 0.008, z), 0.0050, 0.0050), (v(side * 0.016, -0.030, z - 0.001), 0.0050, 0.0050), (v(side * 0.018, low, z + 0.004), 0.0050, 0.0050)], Vec3::NEG_Z, 5, stripe);
    }
    put(kit, Joint::Hips, &m);
    let [upper, mut lower] = long_legs(kit, 0.98, boot);
    let shin = kit.frame.shin;
    if boot == 0.0 {
        lower.splice(..3, [round(0.009 - shin, r * 0.76), round(0.009 - shin, r * 0.80 + 0.010), round(-shin * 0.905, r * 0.80 + 0.010), round(-shin * 0.90, r * 0.84)]);
    }
    for (thigh, calf, _, side) in LEGS {
        let outer = if side > 0.0 { 0 } else { 6 };
        let striped = |k: usize| cloth.print == Print::Own && k == outer;
        let high = if halves && side < 0.0 { stripe } else { color };
        let low = if cloth.print == Print::Blocks { stripe } else { high };
        put(kit, thigh, &wrap(&upper, 12, [high; 2], |_, k| if striped(k) { stripe } else { high }));
        // The other color goes all around the knee.
        put(kit, calf, &wrap(&lower, 12, [dim(low, INSIDE), low], |i, k| match i {
            0..=2 if boot == 0.0 => dim(low, 0.80),
            _ if striped(k) => stripe,
            _ => low,
        }));
    }
}

/// Wide down to below the knee, where a band holds them over knitted socks.
fn plus_fours(kit: &mut Kit, cloth: Cloth, boot: f32) {
    let (color, socks) = (cloth.a, cloth.b);
    let belt = dim(color, 0.70);
    hips(kit, cloth);
    fine::belt_on(kit, belt);
    let (thigh, shin, r) = (kit.frame.thigh, kit.frame.shin, kit.frame.leg_radius);
    let mut upper = vec![round(-thigh, r + 0.027), round(-thigh * 0.90, r + 0.034), round(-thigh * 0.50, r + 0.026), round(-thigh * 0.16, hip(kit, 0.006))];
    dome(&mut upper, hip(kit, 0.0));
    // It falls over the band.
    let knee = r + 0.030;
    let mut pouf = vec![round(-0.118, r * 0.94), round(-0.128, r + 0.014), round(-0.120, r + 0.030), round(-0.085, r + 0.040), round(-0.030, r + 0.036)];
    dome(&mut pouf, knee);
    let band = [round(-0.156, r * 0.88), round(-0.156, r + 0.004), round(-0.112, r + 0.006)];
    // Not just as wide as a shoe is at the top.
    let ankle = if boot > 0.0 { r * 0.50 } else if (0.0415..0.0545).contains(&(r * 0.62)) { 0.0545 } else { r * 0.62 };
    let calf = Shell(vec![round(-shin + 0.002, ankle), round(-shin * 0.82, (r * 0.61).max(ankle - 0.002)), round(-shin * 0.60, r * 0.76).back(0.004), round(-shin * 0.48, r * 0.89).back(0.007), round(-0.120, r * 0.93).back(0.004)]);
    let rows: Vec<_> = calf.between((-shin + 0.002, -0.120), 6).iter().map(|h| h.points(10)).collect();
    let dark = dim(socks, 0.74);
    for (leg, calf, _, side) in LEGS {
        put(kit, leg, &cloth.around(&upper, 12, (0, color), [color; 2], side));
        // In tall boots nobody sees the socks.
        let mut m = if boot == outfits::TALL { Shape::new() } else { diamonds(&rows, [socks; 2], |i, _| if i % 2 == 0 { dark } else { socks }) };
        m.add(&wrap(&band, 12, [dim(color, INSIDE), belt], |_, _| belt), Transform::IDENTITY);
        m.add(&cloth.around(&pouf, 12, (2, color), [dim(color, INSIDE), color], side), Transform::IDENTITY);
        put(kit, calf, &m);
    }
}

// ------------------------------------------------------------------- Shoes

const AROUND: usize = 16;

/// Once around a foot at this height: half its width, and where the heel and the toes are. The heel is narrower.
fn outline((y, half, heel, toe): (f32, f32, f32, f32)) -> Vec<Vec3> {
    (0..AROUND).map(|i| {
        let (s, c) = ((i as f32 - 0.5) / AROUND as f32 * TAU).sin_cos();
        let wide = if s < 0.0 { 1.0 + s * 0.14 } else { 1.0 };
        v(c.signum() * c.abs().powf(if s < 0.0 { 0.82 } else { 0.70 }) * half * wide, y, (heel + toe) / 2.0 + s.signum() * s.abs().powf(0.92) * (toe - heel) / 2.0)
    }).collect()
}

/// A flat sole and what is above it, from the bottom up. `color` is for a row of the upper part and how far ahead a side looks.
fn shoe(sole: &[(f32, f32, f32, f32)], rubber: Rgb, upper: &[(f32, f32, f32, f32)], inside: Rgb, color: impl Fn(usize, f32) -> Rgb) -> Shape {
    let rows = |all: &[(f32, f32, f32, f32)]| all.iter().map(|r| outline(*r)).collect::<Vec<_>>();
    let mut m = sew(&rows(sole), [rubber; 2], |_, _| rubber);
    m.add(&sew(&rows(upper), [rubber, inside], |i, k| color(i, ahead(k, AROUND))), Transform::IDENTITY);
    m
}

/// From side to side over the instep, at these heights and places.
fn laces(m: &mut Shape, at: &[(f32, f32)], color: Rgb) {
    for &(y, z) in at {
        m.bar(v(-0.024, y, z), v(0.024, y, z), 0.0062, 5, color);
    }
}

/// Low ones, as most are.
const LOW: [(f32, f32, f32, f32); 6] = [
    (-0.064, 0.050, 0.069, -0.200),
    (-0.044, 0.050, 0.069, -0.196),
    (-0.024, 0.049, 0.067, -0.172),
    (-0.006, 0.047, 0.064, -0.128),
    (0.012, 0.049, 0.061, -0.086),
    (0.032, 0.051, 0.060, -0.062),
];
const LACED: [(f32, f32); 3] = [(-0.006, -0.128), (0.007, -0.103), (0.019, -0.080)];

/// Two colors, with the darker one across the middle.
fn golf_shoes(kit: &mut Kit, cloth: Cloth) {
    let (color, saddle) = (cloth.a, cloth.b);
    const SOLE: Rgb = 0x5A4238;
    let sole = [(-0.080, 0.050, 0.070, -0.203), (-0.076, 0.052, 0.072, -0.205), (-0.063, 0.052, 0.072, -0.205), (-0.060, 0.049, 0.069, -0.202)];
    let mut m = shoe(&sole, SOLE, &LOW, dim(color, INSIDE), |i, front| match cloth.print {
        Print::Own if i > 0 && (-0.25..0.45).contains(&front) => saddle,
        // The toes and the heel.
        Print::Blocks if front > 0.60 && i < 3 || front < -0.55 => saddle,
        _ => color,
    });
    laces(&mut m, &LACED, saddle);
    for (_, _, foot, _) in LEGS {
        put(kit, foot, &m);
    }
}

/// With a thick sole, a cap over the toes and a stripe.
fn trainers(kit: &mut Kit, cloth: Cloth) {
    let (color, sole) = (cloth.a, cloth.b);
    let rubber = [(-0.080, 0.049, 0.068, -0.198), (-0.074, 0.052, 0.072, -0.205), (-0.050, 0.052, 0.072, -0.205), (-0.047, 0.049, 0.069, -0.202)];
    let mut m = Shape::new();
    if cloth.print == Print::Squares {
        // In squares that are as long as they are high.
        let rows: Vec<_> = LOW.iter().map(|r| outline(*r)).collect();
        m.add(&shoe(&rubber, sole, &LOW[..2], color, |_, _| color), Transform::IDENTITY);
        m.add(&sew(&rows[1..], [color, dim(color, INSIDE)], |i, k| if (i + k) % 2 == 0 { color } else { sole }), Transform::IDENTITY);
    } else {
        let own = cloth.print == Print::Own;
        m = shoe(&rubber, sole, &LOW, dim(color, INSIDE), |i, front| match i {
            1 if front > 0.60 => sole,
            1..=3 if own && (0.0..0.20).contains(&front) => sole,
            4 => dim(color, 0.82),
            _ => color,
        });
    }
    laces(&mut m, &LACED, sole);
    for (_, _, foot, _) in LEGS {
        put(kit, foot, &m);
    }
}

/// The lower half of a boot, with a toe in another color or without.
fn boot_foot(color: Rgb, sole: Rgb, toe: Option<Rgb>) -> Shape {
    let rubber = [(-0.080, 0.056, 0.074, -0.203), (-0.080, 0.060, 0.080, -0.210), (-0.054, 0.060, 0.080, -0.210), (-0.051, 0.057, 0.076, -0.206)];
    let upper = [(-0.056, 0.057, 0.076, -0.205), (-0.030, 0.058, 0.077, -0.204), (-0.006, 0.056, 0.075, -0.188), (0.014, 0.053, 0.072, -0.140), (0.034, 0.050, 0.069, -0.090)];
    shoe(&rubber, sole, &upper, dim(color, 0.78), |i, front| if i < 2 && front > 0.60 { toe.unwrap_or(color) } else { color })
}

/// Laced up over the ankle, with a full toe and a thick edge at the top.
fn boots(kit: &mut Kit, color: Rgb, sole: Rgb) {
    let (shin, r) = (kit.frame.shin, kit.frame.leg_radius);
    let dark = dim(color, 0.78);
    let mut foot_shape = boot_foot(color, sole, Some(dark));
    laces(&mut foot_shape, &[(0.014, -0.138), (0.027, -0.108)], sole);
    let top = -shin * BOOT;
    let rows = [
        round(-shin - 0.006, 0.050_f32.max(r * 0.70)).back(-0.004),
        round(-shin * 0.88, r * 0.73),
        round(top - 0.026, r * 0.83),
        round(top - 0.024, r * 0.83 + 0.004),
        round(top - 0.012, r * 0.83 + 0.007),
        round(top, r * 0.83 + 0.004),
        round(top + 0.001, r * 0.83 - 0.004),
    ];
    let mut shaft = wrap(&rows, 12, [color, dim(color, INSIDE)], |i, _| if i > 1 { dark } else { color });
    let shell = Shell(rows.to_vec());
    for i in 0..2 {
        let y = (-shin * 0.88).lerp(top - 0.042, i as f32);
        let z = shell.on(0.0, y, -1.0).0.z + 0.001;
        shaft.bar(v(-0.022, y, z), v(0.022, y, z), 0.0060, 5, sole);
    }
    for (_, calf, foot, _) in LEGS {
        put(kit, foot, &foot_shape);
        put(kit, calf, &shaft);
    }
}

/// Two straps over a sock that is pulled up.
fn sandals(kit: &mut Kit, leather: Rgb, cloth: Cloth, stockings: bool) {
    let sock = cloth.a;
    let (shin, r) = (kit.frame.shin, kit.frame.leg_radius);
    let sole = [(-0.080, 0.054, 0.073, -0.212), (-0.080, 0.056, 0.075, -0.215), (-0.060, 0.056, 0.075, -0.215), (-0.058, 0.052, 0.071, -0.211)].map(outline);
    let foot_shape = [(0.064, 0.024, -0.064, -0.026), (0.052, 0.037, -0.064, 0.004), (0.012, 0.041, -0.064, 0.016), (-0.045, 0.043, -0.064, -0.008), (-0.110, 0.047, -0.064, -0.030), (-0.165, 0.042, -0.064, -0.040), (-0.196, 0.023, -0.062, -0.048)];
    let strap = |m: &mut Shape, from: f32, to: f32| {
        let at = |z: f32, out: f32| {
            let i = foot_shape.windows(2).position(|p| z >= p[1].0).unwrap_or(5);
            let (a, b) = (foot_shape[i], foot_shape[i + 1]);
            let t = (z - a.0) / (b.0 - a.0);
            (z, a.1.lerp(b.1, t) + out, -0.066, a.3.lerp(b.3, t) + out)
        };
        fine::last(m, &[at(from, 0.006), at((from + to) / 2.0, 0.006), at(to, 0.006)], 10, leather);
    };
    // Hardly thicker than the leg in it.
    let high = -shin * 0.50;
    let rows = [
        round(-shin - 0.012, r * 0.52 + 0.005),
        round(-shin * 0.95, r * 0.54 + 0.005),
        round(-shin * 0.78, r * 0.60 + 0.005),
        round(-shin * 0.62, r * 0.71 + 0.004).back(0.003),
        round(high - 0.026, r * 0.79 + 0.004).back(0.004),
        round(high - 0.025, r * 0.79 + 0.007).back(0.004),
        round(high, r * 0.83 + 0.007).back(0.004),
        round(high, r * 0.80).back(0.004),
    ];
    let leg = if stockings {
        // Only the ankle, as the stockings of plus fours are over it.
        cloth.around(&rows.map(|h| Hoop { x: h.x - 0.007, z: h.z - 0.007, ..h })[..3], 12, (0, sock), [sock; 2], 0.0)
    } else {
        let mut leg = cloth.around(&rows[..5], 12, (0, sock), [sock; 2], 0.0);
        leg.add(&wrap(&rows[4..], 12, [sock, dim(sock, INSIDE)], |_, _| dim(sock, 0.88)), Transform::IDENTITY);
        leg
    };
    let mut m = sew(&sole, [leather; 2], |_, _| leather);
    fine::last(&mut m, &foot_shape, 10, sock);
    strap(&mut m, -0.105, -0.152);
    strap(&mut m, -0.010, -0.050);
    for (_, calf, foot, _) in LEGS {
        put(kit, foot, &m);
        put(kit, calf, &leg);
    }
}

/// Fur all over, with a face at the toes.
fn bunny(kit: &mut Kit, fur: Rgb, inside: Rgb) {
    let mut m = Shape::new();
    let body = [(0.084, 0.030, -0.066, -0.030), (0.066, 0.056, -0.080, 0.006), (0.015, 0.066, -0.080, 0.022), (-0.050, 0.069, -0.080, 0.010), (-0.115, 0.074, -0.080, 0.012), (-0.165, 0.068, -0.080, 0.002), (-0.202, 0.046, -0.078, -0.018), (-0.218, 0.020, -0.066, -0.034)];
    fine::last(&mut m, &body, 12, fur);
    // Where one gets in.
    m.add(&wrap(&[hoop(0.010, 0.054, 0.060).back(0.010), hoop(0.030, 0.058, 0.064).back(0.010), hoop(0.036, 0.048, 0.054).back(0.010)], 12, [fur, dim(inside, INSIDE)], |_, _| inside), Transform::IDENTITY);
    for side in [-1.0, 1.0] {
        // Each ear leans out and back a little, and is hollow in front.
        let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
        fine::tress(&mut m, &[(p(0.026, -0.006, -0.140), 0.013, 0.010), (p(0.034, 0.040, -0.136), 0.020, 0.010), (p(0.042, 0.080, -0.128), 0.016, 0.008), (p(0.046, 0.098, -0.123), 0.007, 0.005)], Vec3::NEG_Z, 7, fur);
        fine::tress(&mut m, &[(p(0.030, 0.018, -0.1455), 0.007, 0.0030), (p(0.035, 0.042, -0.1435), 0.012, 0.0045), (p(0.0415, 0.076, -0.1345), 0.008, 0.0030)], Vec3::NEG_Z, 6, inside);
        fine::tress(&mut m, &[(p(0.028, -0.028, -0.206), 0.0065, 0.006), (p(0.028, -0.018, -0.201), 0.0065, 0.006)], Vec3::NEG_Z, 6, 0x241D3A);
    }
    fine::tress(&mut m, &[(v(0.007, -0.038, -0.219), 0.007, 0.006), (v(-0.007, -0.038, -0.219), 0.007, 0.006)], Vec3::NEG_Z, 6, inside);
    for (_, _, foot, _) in LEGS {
        put(kit, foot, &m);
    }
}

// ------------------------------------------------------------------ Gloves

/// On the left hand only, closed with a tab on its back.
fn golf_glove(kit: &mut Kit, color: Rgb) {
    fine::glove(kit, -1.0, color, color);
    strap(kit, -1.0, color, dim(color, 0.80));
}

/// The end of a glove at the wrist, with a tab over it on the back of the hand.
fn strap(kit: &mut Kit, side: f32, color: Rgb, tab: Rgb) {
    let r = kit.frame.arm_radius;
    let (.., hand, _) = ARMS[usize::from(side > 0.0)];
    let at = |y: f32, out: f32| hoop(y, r * 0.80 + out, r * 0.80 + out);
    let rows = [at(0.004, 0.0), at(0.005, 0.003), at(0.027, 0.0035), at(0.028, 0.0)];
    let outer = if side > 0.0 { 0 } else { 6 };
    let it = wrap(&rows, 12, [color, dim(color, INSIDE)], |_, k| if k == outer || k == outer + 1 || k == (outer + 11) % 12 { tab } else { color });
    put(kit, hand, &it);
}

/// Without fingertips, and with an opening on the back of the hand.
fn driving_gloves(kit: &mut Kit, color: Rgb) {
    let (skin, size) = (kit.skin, fine::palm(&kit.frame));
    for (_, _, hand, side) in ARMS {
        fine::glove(kit, side, color, skin);
        strap(kit, side, color, dim(color, 0.74));
        // It lies in the back of the hand.
        let mut hole = Shape::new();
        hole.sphere(v(side * 0.006, -0.030, 0.0), v(0.0260, 0.017, 0.0175), (6, 10), |_, _| skin);
        hole.soften();
        kit.limb(hand).add(&hole, Transform::from_scale(Vec3::splat(size)));
    }
}

/// Halfway up to the elbow, with a thick edge.
fn rubber_gloves(kit: &mut Kit, color: Rgb, top: &Part) {
    let (len, r) = (kit.frame.forearm, kit.frame.arm_radius);
    // Over a sleeve, or into one that is wide.
    let under = if top.cover == Cover::All { r + 0.016 } else { r * 0.90 };
    let wide = top.key == "robe";
    let (end, edge) = if wide { (0.70, r + 0.012) } else { (0.44, (r * 1.40).max(under + 0.014)) };
    let narrow = if wide { r * 0.92 } else { under };
    let rows = [
        round(-len - 0.010, r * 0.80),
        round(-len * 0.95, narrow),
        round(-len * 0.72, narrow.lerp(edge, 0.35)),
        round(-len * end - 0.016, edge),
        round(-len * end - 0.015, edge + 0.006),
        round(-len * end, edge + 0.006),
        round(-len * end + 0.001, edge - 0.004),
    ];
    let it = wrap(&rows, 12, [color, dim(color, INSIDE)], |i, _| if i > 2 { dim(color, 0.88) } else { color });
    for (_, forearm, _, side) in ARMS {
        fine::glove(kit, side, color, color);
        put(kit, forearm, &it);
    }
}

/// One thick mitten with the thumb along its side.
fn boxing_gloves(kit: &mut Kit, color: Rgb, cuff: Rgb) {
    for (_, _, hand, side) in ARMS {
        let rows = [
            hoop(-0.186, 0.024, 0.028),
            hoop(-0.178, 0.048, 0.056),
            hoop(-0.150, 0.069, 0.080),
            hoop(-0.110, 0.076, 0.090),
            hoop(-0.065, 0.069, 0.082),
            hoop(-0.028, 0.058, 0.064),
            hoop(-0.008, 0.054, 0.056),
        ].map(|h| h.back(-0.010 * ((-0.02 - h.y) / 0.10).clamp(0.0, 1.0)));
        let mut m = wrap(&rows, 14, [color; 2], |_, _| color);
        let p = |inward: f32, y: f32, z: f32| v(-side * inward, y, z);
        fine::tress(&mut m, &[(p(0.030, -0.030, -0.040), 0.018, 0.018), (p(0.046, -0.062, -0.066), 0.027, 0.026), (p(0.048, -0.104, -0.076), 0.027, 0.025), (p(0.040, -0.134, -0.074), 0.019, 0.018)], Vec3::NEG_Z, 9, color);
        // Over any sleeve but the widest.
        let wide = (kit.frame.arm_radius * 0.88 + 0.018).max(0.057);
        let wrist = [round(-0.018, wide - 0.007), round(-0.016, wide + 0.001), round(0.040, wide), round(0.050, wide - 0.006), round(0.047, wide - 0.014)];
        m.add(&wrap(&wrist, 14, [cuff, dim(cuff, 0.45)], |_, _| cuff), Transform::IDENTITY);
        put(kit, hand, &m);
    }
}
