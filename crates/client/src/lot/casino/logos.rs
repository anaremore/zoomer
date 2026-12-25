//! The names of the machines as real signs have them: thick letters that lock into each other, on a plate that is a
//! step wider than they are, and in each of them one thing that says what the machine is about.
//!
//! Nothing here is drawn on: an outline is a plate, a highlight is a slanted edge that a lamp shines on. The outline of
//! a whole word comes from how far every place is from its letters (`grown`), so it closes what is narrow, and is one
//! piece, which is cheaper than a rim for each letter.
//!
//! What is over the glass of a machine is drawn where it is there: x from its middle, y from the floor. The names of
//! the house and of the mall are made in the same way, only larger.

use std::collections::BTreeMap;

use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster};
use protocol::slots::{REEL, STAKE, Symbol, THREE, pays};

use super::{kit::ROSE, light::lamplight, symbols::{INK, symbol}, *};
use crate::{lettering::finely, scene::Draw};

const PAPER: Rgb = 0xFFFDF2;
const STEEL: Rgb = 0xC9D2D6;
const BRIGHT: Rgb = 0xF4F1E6;
const RUBBER: Rgb = 0x3F3935;
const WINE: Rgb = 0xA82E54;
const VELVET: Rgb = 0x2B1838;
const DRY: Rgb = 0xFFE2A0;
const RED: Rgb = 0xD2452E;

type Dot = (f32, f32);
/// The outline of a piece, counter-clockwise. Around a hole it goes the other way.
pub type Ring = Vec<Vec2>;

// ------------------------------------------------------------------- Outlines

fn area(ring: &[Vec2]) -> f32 {
    (0..ring.len()).map(|i| ring[i].perp_dot(ring[(i + 1) % ring.len()])).sum::<f32>() / 2.0
}

fn poly(dots: &[Dot]) -> Ring {
    let mut ring: Ring = dots.iter().map(|d| Vec2::from(*d)).collect();
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

fn rect(x: (f32, f32), y: (f32, f32)) -> Ring {
    poly(&[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)])
}

fn oval(c: Dot, (w, h): (f32, f32), sides: usize) -> Ring {
    (0..sides).map(|i| Vec2::from_angle((i as f32 + 0.5) / sides as f32 * TAU) * Vec2::new(w, h) + Vec2::from(c)).collect()
}

/// A smooth line through all of these.
fn smooth(dots: &[Dot], closed: bool, steps: usize) -> Ring {
    let n = dots.len() as i32;
    let p = |i: i32| Vec2::from(dots[if closed { i.rem_euclid(n) } else { i.clamp(0, n - 1) } as usize]);
    let mut all: Ring = (0..if closed { n } else { n - 1 }).flat_map(|i| {
        let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        (0..steps).map(move |k| k as f32 / steps as f32).map(move |t| (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t) * 0.5)
    }).collect();
    if !closed {
        all.push(p(n - 1));
    }
    all
}

fn blob(dots: &[Dot]) -> Ring {
    let mut ring = smooth(dots, true, 4);
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// A stroke, as wide as `wide` says at its ends and in between.
fn stroke(dots: &[Dot], wide: &[f32], bent: bool) -> Ring {
    let along = if bent { smooth(dots, false, 4) } else { dots.iter().map(|d| Vec2::from(*d)).collect() };
    let last = along.len() - 1;
    let side = |i: usize, way: f32| {
        let (a, b) = ((along[i] - along[i.saturating_sub(1)]).normalize_or_zero(), (along[(i + 1).min(last)] - along[i]).normalize_or_zero());
        let on = (a + b).normalize_or(Vec2::X);
        let k = i as f32 / last as f32 * (wide.len() - 1) as f32;
        let w = mix(wide[k as usize], wide[(k as usize + 1).min(wide.len() - 1)], k.fract());
        along[i] + on.perp() * way * w / 2.0 / on.dot(if a == Vec2::ZERO { b } else { a }).max(0.6)
    };
    (0..=last).map(|i| side(i, -1.0)).chain((0..=last).rev().map(|i| side(i, 1.0))).collect()
}

fn turned(ring: &[Vec2], degrees: f32, about: Dot) -> Ring {
    let (turn, c) = (Vec2::from_angle(degrees.to_radians()), Vec2::from(about));
    ring.iter().map(|p| c + turn.rotate(*p - c)).collect()
}

fn shifted(ring: &[Vec2], by: Dot) -> Ring {
    ring.iter().map(|p| *p + Vec2::from(by)).collect()
}

/// The same with left and right changed.
fn mirrored(ring: &[Vec2]) -> Ring {
    ring.iter().rev().map(|p| Vec2::new(-p.x, p.y)).collect()
}

/// Every side goes out by as much. A sharp corner is cut short.
fn wider(ring: &[Vec2], by: f32) -> Ring {
    let n = ring.len();
    let out = |i: usize| -(ring[(i + 1) % n] - ring[i % n]).normalize_or_zero().perp();
    (0..n).map(|i| {
        let (a, b) = (out(i + n - 1), out(i));
        ring[i] + (a + b) * by / (1.0 + a.dot(b)).max(0.5)
    }).collect()
}

/// What of a piece is within another one that has no dents.
fn within(ring: &[Vec2], edge: &[Vec2]) -> Ring {
    let mut left = ring.to_vec();
    for i in 0..edge.len() {
        let (a, side) = (edge[i], edge[(i + 1) % edge.len()] - edge[i]);
        let away = |p: Vec2| side.perp_dot(p - a);
        left = (0..left.len()).flat_map(|k| {
            let (p, q) = (left[k], left[(k + 1) % left.len()]);
            let (x, y) = (away(p), away(q));
            (x >= 0.0).then_some(p).into_iter().chain((x * y < 0.0).then(|| p.lerp(q, x / (x - y))))
        }).collect();
    }
    left
}

/// The same line without the corners that nobody would miss.
fn simpler(ring: &[Vec2], by: f32) -> Ring {
    fn keep(all: &[Vec2], from: usize, to: usize, by: f32, kept: &mut Vec<usize>) {
        let (a, b) = (all[from], all[to % all.len()]);
        let way = (b - a).normalize_or_zero();
        let far = |i: usize| if way == Vec2::ZERO { a.distance(all[i]) } else { way.perp_dot(all[i] - a).abs() };
        if let Some(most) = (from + 1..to).max_by(|&i, &j| far(i).total_cmp(&far(j))).filter(|&i| far(i) > by) {
            keep(all, from, most, by, kept);
            kept.push(most);
            keep(all, most, to, by, kept);
        }
    }
    let far = (0..ring.len()).max_by(|&i, &j| ring[i].distance_squared(ring[0]).total_cmp(&ring[j].distance_squared(ring[0]))).unwrap_or(0);
    if far == 0 {
        return ring.to_vec();
    }
    let mut kept = vec![0];
    keep(ring, 0, far, by, &mut kept);
    kept.push(far);
    keep(ring, far, ring.len(), by, &mut kept);
    kept.into_iter().map(|i| ring[i]).collect()
}

/// The outline of everything that is at most `by` away from some pieces, or at least so deep inside if that is less
/// than nothing. `fine` is how far it may be off.
fn grown(rings: &[Ring], by: f32, fine: f32) -> Vec<Ring> {
    let cell = fine * 2.2;
    let reach = by.abs() + cell * 2.0;
    let (low, high) = rings.iter().flatten().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let low = low - reach - cell;
    let (w, h) = (((high.x + reach - low.x) / cell) as usize + 3, ((high.y + reach - low.y) / cell) as usize + 3);
    // How far from the nearest side every corner of a grid is.
    let mut far = vec![reach; w * h];
    let edges: Vec<(Vec2, Vec2)> = rings.iter().flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()]))).collect();
    for &(a, b) in &edges {
        let index = |p: Vec2| ((p - low) / cell).max(Vec2::ZERO);
        let (from, to) = (index(a.min(b) - reach), index(a.max(b) + reach));
        let long = (b - a).length_squared().max(1e-12);
        for y in from.y as usize..=(to.y as usize).min(h - 1) {
            for x in from.x as usize..=(to.x as usize).min(w - 1) {
                let p = low + Vec2::new(x as f32, y as f32) * cell;
                let near = a + (b - a) * ((p - a).dot(b - a) / long).clamp(0.0, 1.0);
                far[y * w + x] = far[y * w + x].min(p.distance(near));
            }
        }
    }
    // Inside is where the outlines go around more often one way than the other.
    for y in 0..h {
        let at = low.y + y as f32 * cell;
        let mut crossed: Vec<(f32, i32)> = edges.iter().filter(|(a, b)| (a.y <= at) != (b.y <= at)).map(|(a, b)| (a.x + (b.x - a.x) * (at - a.y) / (b.y - a.y), if b.y > a.y { 1 } else { -1 })).collect();
        crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut next, mut turns) = (0, 0);
        for x in 0..w {
            while next < crossed.len() && crossed[next].0 <= low.x + x as f32 * cell {
                turns += crossed[next].1;
                next += 1;
            }
            if turns != 0 {
                far[y * w + x] *= -1.0;
            }
        }
    }
    // Where it is exactly as far as asked for, cell by cell, with what is inside on the left.
    let much = |x: usize, y: usize| by - far[y * w + x];
    let mut next: BTreeMap<(usize, bool), ((usize, bool), Vec2)> = BTreeMap::new();
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let value = corners.map(|(x, y)| much(x, y));
            // Each side of a cell by its lower left corner, and whether it goes up.
            let sides = [(y * w + x, false), (y * w + x + 1, true), ((y + 1) * w + x, false), (y * w + x, true)];
            let cut = |i: usize| {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                let t = value[i] / (value[i] - value[(i + 1) % 4]);
                low + Vec2::new(a.0 as f32, a.1 as f32).lerp(Vec2::new(b.0 as f32, b.1 as f32), t) * cell
            };
            for i in 0..4 {
                // It leaves the piece here, and comes back in at the next side where it does.
                if value[i] > 0.0 && value[(i + 1) % 4] <= 0.0 {
                    let from = (1..=4).map(|k| (i + 4 - k) % 4).find(|&k| value[k] <= 0.0 && value[(k + 1) % 4] > 0.0).expect("it came in somewhere");
                    next.insert(sides[i], (sides[from], cut(i)));
                }
            }
        }
    }
    let mut all = Vec::new();
    while let Some((&first, _)) = next.iter().next() {
        let (mut ring, mut at) = (Vec::new(), first);
        while let Some((to, p)) = next.remove(&at) {
            ring.push(p);
            at = to;
        }
        // Holes as small as this are where dirt collects.
        let size = area(&ring);
        if size.abs() > (fine * 6.0).powi(2) {
            all.push(simpler(&ring, fine));
        }
    }
    if all.iter().max_by(|a, b| area(a).abs().total_cmp(&area(b).abs())).is_some_and(|r| area(r) < 0.0) {
        all.iter_mut().for_each(|r| r.reverse());
    }
    all.retain(|r| r.len() > 2);
    all
}

/// Cuts pieces with holes into triangles.
fn cut(rings: &[Ring]) -> Vec<[Vec2; 3]> {
    let inside = |p: Vec2, ring: &[Vec2]| (0..ring.len()).filter(|&i| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
    }).count() % 2 == 1;
    let mut done = Vec::new();
    for outer in rings.iter().filter(|r| area(r) > 0.0) {
        let mut ring = outer.clone();
        let mut holes: Vec<&Ring> = rings.iter().filter(|r| area(r) < 0.0 && inside(r[0], outer)).collect();
        let right = |r: &Ring| (0..r.len()).max_by(|&i, &j| r[i].x.total_cmp(&r[j].x)).unwrap_or(0);
        holes.sort_by(|a, b| b[right(b)].x.total_cmp(&a[right(a)].x));
        for hole in holes {
            // A slit from its rightmost corner to the nearest one that can be seen from there.
            let from = right(hole);
            let p = hole[from];
            let crosses = |a: Vec2, b: Vec2| (0..ring.len()).any(|i| {
                let (c, d) = (ring[i], ring[(i + 1) % ring.len()]);
                c != b && d != b && (b - a).perp_dot(c - a) * (b - a).perp_dot(d - a) < 0.0 && (d - c).perp_dot(a - c) * (d - c).perp_dot(b - c) < 0.0
            });
            let sees = |i: usize| {
                let (a, q, b) = (ring[(i + ring.len() - 1) % ring.len()], ring[i], ring[(i + 1) % ring.len()]);
                let (left, right) = ((q - a).perp_dot(p - q) > 0.0, (b - q).perp_dot(p - q) > 0.0);
                (if (q - a).perp_dot(b - q) >= 0.0 { left && right } else { left || right }) && !crosses(p, q)
            };
            let Some(to) = (0..ring.len()).filter(|&i| sees(i)).min_by(|&i, &j| ring[i].distance_squared(p).total_cmp(&ring[j].distance_squared(p))) else { continue };
            let around: Vec<Vec2> = (0..=hole.len()).map(|k| hole[(from + k) % hole.len()]).chain([ring[to]]).collect();
            ring.splice(to + 1..to + 1, around);
        }
        while ring.len() > 3 {
            let n = ring.len();
            let three = |i: usize| [ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]];
            let ear = |i: usize| {
                let [a, b, c] = three(i);
                (b - a).perp_dot(c - b) > 1e-9 && !ring.iter().any(|p| *p != a && *p != b && *p != c && (b - a).perp_dot(*p - a) >= 0.0 && (c - b).perp_dot(*p - b) >= 0.0 && (a - c).perp_dot(*p - c) >= 0.0)
            };
            let short = |i: usize| three(i)[0].distance_squared(three(i)[2]);
            let flat = |i: usize| { let [a, b, c] = three(i); (b - a).perp_dot(c - b).abs() };
            let next = (0..n).filter(|&i| ear(i)).min_by(|&i, &j| short(i).total_cmp(&short(j)));
            let i = next.or_else(|| (0..n).min_by(|&i, &j| flat(i).total_cmp(&flat(j)))).unwrap_or(0);
            if next.is_some() {
                done.push(three(i));
            }
            ring.remove(i);
        }
        done.extend(<[Vec2; 3]>::try_from(ring).ok().filter(|t| area(t) > 1e-9));
    }
    done
}

// ------------------------------------------------------------------- Letters

/// One letter: its outline and the holes in it.
pub type Letter = Vec<Ring>;

/// The letters of a line as the font has them, capitals one high, on y 0. See `finely` for `round`.
fn line(face: Face, text: &str, round: f32) -> Vec<Letter> {
    let rings = |edges: &[(Vec2, Vec2)]| {
        let mut all: Letter = Vec::new();
        for (i, &(a, b)) in edges.iter().enumerate() {
            if i == 0 || edges[i - 1].1.distance(a) > 1e-3 {
                all.push(Vec::new());
            }
            all.last_mut().expect("just begun").push(b);
        }
        // In a font, ink is on the right.
        all.iter_mut().for_each(|r| r.reverse());
        all.retain(|r| r.len() > 2);
        all
    };
    let high = finely(face, "H", round).iter().flatten().map(|e| e.0.y).fold(0.0, f32::max);
    finely(face, text, round).iter().map(|edges| rings(edges).into_iter().map(|r| r.into_iter().map(|p| p / high).collect()).collect()).collect()
}

fn bounds(letter: &[Ring]) -> (Vec2, Vec2) {
    letter.iter().flatten().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)))
}

/// Letters side by side by their outlines, thicker than in the font, from 0 to 1 along x.
pub fn word(face: Face, text: &str, gap: f32, fat: f32) -> Vec<Letter> {
    let mut x = 0.0;
    let mut all: Vec<Letter> = line(face, text, 2.5).into_iter().map(|letter| {
        let letter: Letter = letter.iter().map(|r| wider(r, fat)).collect();
        let (low, high) = bounds(&letter);
        let at = x - low.x;
        x += high.x - low.x + gap;
        letter.iter().map(|r| shifted(r, (at, 0.0))).collect()
    }).collect();
    let wide = x - gap;
    all.iter_mut().flatten().flatten().for_each(|p| p.x /= wide);
    all
}

/// Moves every corner. Long sides are cut first, so that they bend as well.
pub fn bent(letters: &[Letter], longest: f32, to: impl Fn(Vec2) -> Vec2) -> Vec<Letter> {
    letters.iter().map(|letter| letter.iter().map(|ring| {
        let all: Ring = (0..ring.len()).flat_map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let n = ((b.x - a.x).abs() / longest).ceil().max(1.0) as usize;
            (0..n).map(move |k| a.lerp(b, k as f32 / n as f32))
        }).map(&to).collect();
        simpler(&all, 0.0016)
    }).collect()).collect()
}

/// Stands a letter a little askew, around its middle, and somewhere else.
fn askew(letter: &mut Letter, degrees: f32, by: Dot) {
    let (low, high) = bounds(letter);
    let c = (low + high) / 2.0;
    letter.iter_mut().for_each(|r| *r = shifted(&turned(r, degrees, c.into()), by));
}

// ------------------------------------------------------------------- What is thick

/// How a piece is made: its front, its sides, how far its edges are slanted, and whether it has a light of its own.
#[derive(Clone, Copy)]
pub struct Stuff {
    face: Rgb,
    side: Rgb,
    slant: f32,
    glows: bool,
}

pub const fn lit(face: Rgb, side: Rgb, slant: f32) -> Stuff {
    Stuff { face, side, slant, glows: false }
}

/// Its front is of glass with a lamp behind it, as with the letters of a real sign. The edges are not.
pub const fn glows(face: Rgb, side: Rgb, slant: f32) -> Stuff {
    Stuff { face, side, slant, glows: true }
}

pub struct Maker {
    pub m: Shape,
    /// How far off outlines may be.
    fine: f32,
    /// For whoever is far away: no slanted edges, and nothing small.
    plain: bool,
    /// Hangs so high that nobody ever sees its top.
    overhead: bool,
    /// Can be seen from behind.
    pub backs: bool,
}

impl Maker {
    pub fn new(fine: f32, plain: bool) -> Self {
        Self { m: Shape::new(), fine: if plain { fine * 4.5 } else { fine }, plain, overhead: false, backs: false }
    }

    /// Pieces without sides, lying on something.
    fn flat(&mut self, rings: &[Ring], z: f32, color: Rgb) {
        self.m.glowing();
        for [a, b, c] in cut(rings) {
            self.m.tri(a.extend(z), b.extend(z), c.extend(z), color);
        }
        self.m.lit();
    }

    /// Pieces with holes, from `back` to `front`.
    pub fn solid(&mut self, rings: &[Ring], (back, front): (f32, f32), it: Stuff) {
        let slant = if self.plain { 0.0 } else { it.slant };
        let rings: Vec<Ring> = rings.iter().map(|r| simpler(r, self.fine * 0.6)).filter(|r| r.len() > 2).collect();
        let inner: Vec<Ring> = if slant > 0.0 { rings.iter().map(|r| wider(r, -slant)).collect() } else { rings.clone() };
        let edge = front - slant * 0.8;
        self.m.lit();
        for (ring, less) in rings.iter().zip(&inner) {
            for i in 0..ring.len() {
                let j = (i + 1) % ring.len();
                let (a, b) = (ring[i], ring[j]);
                // How much this side faces up.
                let up = -(b - a).normalize_or_zero().x;
                if if self.plain { up < 0.3 } else { !self.overhead || up < 0.95 } {
                    self.m.quad(a.extend(back), b.extend(back), b.extend(edge), a.extend(edge), it.side);
                }
                if slant > 0.0 {
                    // The lamps hang above, so only edges that look up are lighter. On glass they shine like the front:
                    // they are too narrow for the dots of a shade.
                    let color = if up > 0.3 { signs::fade(it.face, PAPER, 0.30) } else { signs::fade(it.face, it.side, if up < -0.3 { 0.60 } else if it.glows { 0.25 } else { 0.0 }) };
                    if it.glows {
                        self.m.glowing();
                    }
                    self.m.quad(a.extend(edge), b.extend(edge), less[j].extend(front), less[i].extend(front), color);
                    self.m.lit();
                }
            }
        }
        if self.backs {
            for [a, b, c] in cut(&rings) {
                self.m.tri(a.extend(back), c.extend(back), b.extend(back), it.side);
            }
        }
        if it.glows {
            self.m.glowing();
        }
        for [a, b, c] in cut(&inner) {
            self.m.tri(a.extend(front), b.extend(front), c.extend(front), it.face);
        }
        self.m.lit();
    }

    fn piece(&mut self, ring: &[Vec2], z: (f32, f32), it: Stuff) {
        self.solid(&[ring.to_vec()], z, it);
    }

    /// What words stand on: one outline around all of them.
    fn plate(&mut self, words: &[&[Letter]], by: f32, z: (f32, f32), it: Stuff) {
        let all: Vec<Ring> = words.iter().flat_map(|w| w.iter()).flatten().cloned().collect();
        // Out too far and back again, so that no gap stays open that is only good for dust.
        let edge = grown(&grown(&all, by * 1.7, self.fine), -by * 0.7, self.fine);
        self.solid(&edge, z, it);
    }

    /// Nearly all that a sign costs. So an edge is one slope from the back to the front: light where it looks up, and as
    /// dark as the sides everywhere else.
    pub fn letters(&mut self, word: &[Letter], (back, front): (f32, f32), it: Stuff) {
        let slant = if self.plain { 0.0 } else { it.slant * 0.8 };
        for letter in word {
            let rings: Vec<Ring> = letter.iter().map(|r| simpler(r, self.fine * 0.6)).filter(|r| r.len() > 2).collect();
            let inner: Vec<Ring> = rings.iter().map(|r| wider(r, -slant)).collect();
            for (ring, less) in rings.iter().zip(&inner) {
                for i in 0..ring.len() {
                    let j = (i + 1) % ring.len();
                    let up = -(ring[j] - ring[i]).normalize_or_zero().x;
                    // Whoever is far away stands lower than all of them.
                    if up > 0.3 && self.plain {
                        continue;
                    }
                    let light = up > 0.8;
                    if light && it.glows {
                        self.m.glowing();
                    }
                    self.m.quad(ring[i].extend(back), ring[j].extend(back), less[j].extend(front), less[i].extend(front), if light { signs::fade(it.face, PAPER, 0.30) } else { it.side });
                    self.m.lit();
                }
            }
            if it.glows {
                self.m.glowing();
            }
            for [a, b, c] in cut(&inner) {
                self.m.tri(a.extend(front), b.extend(front), c.extend(front), it.face);
            }
            self.m.lit();
        }
    }

    /// Round in the light of the room.
    fn ball(&mut self, c: Vec3, r: Vec3, detail: (usize, usize), color: Rgb) {
        let from = self.m.count();
        self.m.lit().sphere(c, r, detail, |_, _| color);
        self.m.bend(from, |p| (p - c) / (r * r));
    }

    /// Two eyes that look somewhere, with lids that are down so far and lean so much.
    fn eyes(&mut self, (x, y): Dot, (r, gap): (f32, f32), z: f32, look: Dot, lid: Option<(f32, f32, Rgb)>) {
        for side in [-1.0f32, 1.0] {
            let c = (x + side * gap, y);
            let eye = oval(c, (r, r * 1.2), if self.plain { 8 } else { 14 });
            self.piece(&wider(&eye, r * 0.20), (z - r * 0.5, z), lit(INK, INK, 0.0));
            self.piece(&eye, (z, z + 0.004), glows(PAPER, PAPER, 0.0));
            self.piece(&within(&oval((c.0 + look.0 * r, c.1 + look.1 * r), (r * 0.58, r * 0.68), 10), &eye), (z + 0.004, z + 0.008), glows(INK, INK, 0.0));
            if let Some((down, lean, color)) = lid {
                let over = turned(&rect((c.0 - r * 2.0, c.0 + r * 2.0), (c.1 + r * 1.2 * (1.0 - 2.0 * down), c.1 + r * 3.0)), side * lean, c);
                self.piece(&within(&wider(&eye, r * 0.24), &over), (z, z + 0.008 + r * 0.35), lit(color, color, r * 0.15));
            }
        }
    }
}

// ------------------------------------------------------------------- The four along the walls

/// What a sign turns around, and what it shrinks to: the middle of its name.
const MIDDLE: [Vec3; 4] = [Vec3::new(0.0, 2.026, 0.0), Vec3::new(0.0, 2.075, 0.0), Vec3::new(0.0, 2.05, 0.0), Vec3::new(0.0, 2.05, 0.0)];

/// The name over a machine. `part` 0 is what stands still, and 1 what stirs when something is won: the truck, the jaw that
/// has the letter, and the club, which answers a pull as well. The cup has somebody on top for that.
pub fn name(kind: usize, part: usize, plain: bool) -> Shape {
    // Handwriting is all curves, so it has to do with fewer corners.
    let mut k = Maker::new(if kind == 0 { 0.0034 } else { 0.0022 }, plain);
    match (kind, part) {
        (0, 0) => mulligan(&mut k),
        (1, 0) => {
            money(&mut k);
            tow(&mut k);
        }
        (1, _) => cab(&mut k),
        (2, 0) => {
            buster(&mut k);
            digs(&mut k);
        }
        (2, _) => jaw(&mut k),
        (3, 0) => closure(&mut k),
        (3, _) => club(&mut k),
        _ => {}
    }
    let mut m = Shape::new();
    // The brass arch of the cup goes around its name, and only the first and the last letter get out of it.
    let size = if kind == 0 { 0.82 } else { 1.0 };
    let foot = Vec3::Y * 1.80;
    m.add(&k.m, Transform::from_translation(foot - MIDDLE[kind]) * Transform::from_scale(v(size, size, 1.0)) * Transform::from_translation(-foot));
    m
}

/// Signed by hand, and counted in slabs of gold.
fn mulligan(k: &mut Maker) {
    // Without slanted edges: the letters have enough of them.
    let plate = lit(0x7A2338, 0x4A1428, 0.0);
    // Low letters are taller than in the font, and what hangs down hangs less, so that it reads from far away.
    let tall = |y: f32| if y > 0.5 { 0.64 + (y - 0.5) * 0.80 } else if y > 0.0 { y * 1.28 } else { y * 0.45 };
    let hand: Vec<Letter> = line(Face::Script, "Mulligan", 2.5).iter().map(|l| l.iter().map(|r| wider(&simpler(r, 0.016), 0.030)).collect()).collect();
    let (low, high) = bounds(&hand.concat());
    let hand = bent(&hand, 0.2, |p| {
        let t = (p.x - low.x) / (high.x - low.x);
        Vec2::new((t - 0.5) * 0.900, 2.052 + tall(p.y) * 0.215 + 0.060 * (t.clamp(0.0, 1.0) * PI).sin() + (t - 0.5) * 0.02)
    });
    let slab = bent(&word(Face::Slab, "MILLIONS", 0.05, 0.02), 0.04, |p| {
        let x = (p.x - 0.5) * 0.790;
        let (foot, head) = (1.800 - 0.10 * x * x, 1.985 + 0.055 * (x * 3.6).cos());
        Vec2::new(x, mix(foot, head, p.y))
    });
    k.plate(&[&hand, &slab], 0.022, (-0.200, -0.112), plate);
    k.letters(&slab, (-0.112, -0.078), glows(0xFFC94E, 0xB87A1E, 0.0070));
    // It lies on the other word.
    k.letters(&hand, (-0.112, -0.036), glows(0xFFF6DC, 0xC9A676, 0.0060));
}

const LEAN: f32 = 5.0;

fn uphill(ring: &[Vec2]) -> Ring {
    turned(ring, LEAN, (0.0, 2.05))
}

/// What it has on the hook.
fn money(k: &mut Maker) {
    let mut all = bent(&word(Face::Stencil, "MONEY", 0.05, 0.02), 1.0, |p| Vec2::new(-0.410 + 0.835 * p.x, 1.795 + 0.040 * (1.0 - p.x) + p.y * 0.200));
    // Only its first letter is off the ground so far.
    for (letter, (turn, by)) in all.iter_mut().zip([(9.0, (0.0, 0.026)), (-5.0, (0.0, 0.0)), (2.0, (0.0, -0.002)), (-3.0, (0.0, 0.0)), (4.0, (0.0, 0.0))]) {
        askew(letter, turn, by);
    }
    k.plate(&[&all], 0.022, (-0.200, -0.105), lit(0x3A1E3C, 0x2A1430, 0.006));
    // Like the plate of a car.
    k.letters(&all, (-0.105, -0.066), glows(BRIGHT, 0x6F828C, 0.0075));
}

/// A tired truck with its own name on the bed.
fn tow(k: &mut Maker) {
    let (yellow, dark) = (0xFFC53A, lit(0x3A1E3C, 0x2A1430, 0.006));
    let all: Vec<Letter> = bent(&word(Face::Stencil, "TOW", 0.05, 0.02), 1.0, |p| Vec2::new(-0.375 + 0.475 * p.x, 2.088 + p.y * 0.225));
    let all: Vec<Letter> = all.iter().map(|l| l.iter().map(|r| uphill(r)).collect()).collect();
    k.plate(&[&all], 0.020, (-0.200, -0.100), dark);
    k.letters(&all, (-0.100, -0.060), glows(yellow, 0x9A5E18, 0.0080));
    // The boom goes up behind the letters, and the rope comes down before them.
    let tip = Vec2::new(-0.405, 2.520);
    k.piece(&uphill(&poly(&[(0.150, 2.300), (0.215, 2.300), (tip.x + 0.030, tip.y + 0.028), (tip.x - 0.018, tip.y - 0.016)])), (-0.170, -0.135), lit(0xE8A838, 0xA8641A, 0.008));
    let end = uphill(&[tip])[0];
    k.m.rod(end.extend(-0.175), end.extend(-0.040), 0.026, if k.plain { 6 } else { 10 }, STEEL);
    k.piece(&oval(end.into(), (0.026, 0.026), 10), (-0.046, -0.038), lit(STEEL, STEEL, 0.004));
    let hook = Vec2::new(-0.395, 2.075);
    k.m.rod((hook + Vec2::Y * 0.030).extend(-0.046), end.extend(-0.046), 0.0075, 5, STEEL);
    k.piece(&stroke(&[(hook.x, hook.y + 0.035), (hook.x + 0.002, hook.y - 0.020), (hook.x + 0.032, hook.y - 0.050), (hook.x + 0.062, hook.y - 0.030), (hook.x + 0.060, hook.y)], &[0.020, 0.026, 0.026, 0.026, 0.010], true), (-0.060, -0.032), lit(0xE8A838, 0xA8641A, 0.004));
    k.piece(&uphill(&rect((0.130, 0.495), (2.052, 2.092))), (-0.150, -0.046), lit(STEEL, 0x4C5663, 0.006));
    for x in [0.215, 0.405] {
        let c = uphill(&[Vec2::new(x, 2.058)])[0].into();
        let sides = if k.plain { 10 } else { 18 };
        k.piece(&oval(c, (0.052, 0.052), sides), (-0.110, -0.024), lit(RUBBER, 0x2A2430, 0.010));
        k.piece(&oval(c, (0.026, 0.026), 10), (-0.024, -0.016), lit(BRIGHT, STEEL, 0.004));
    }
}

/// The cab on it: a round old thing that wants to go to bed.
fn cab(k: &mut Maker) {
    let cab = uphill(&blob(&[(0.125, 2.075), (0.125, 2.250), (0.140, 2.395), (0.185, 2.440), (0.275, 2.432), (0.318, 2.335), (0.345, 2.265), (0.430, 2.245), (0.466, 2.205), (0.470, 2.090), (0.400, 2.062), (0.200, 2.060)]));
    k.piece(&cab, (-0.160, -0.060), lit(0xE2603F, 0xA83A32, 0.016));
    // Its window is an eye, with a lid that can hardly be held up.
    let eye = uphill(&blob(&[(0.182, 2.270), (0.184, 2.372), (0.214, 2.402), (0.262, 2.396), (0.300, 2.330), (0.318, 2.268), (0.250, 2.262)]));
    k.piece(&wider(&eye, 0.009), (-0.070, -0.054), lit(INK, INK, 0.0));
    k.piece(&eye, (-0.054, -0.050), glows(PAPER, PAPER, 0.0));
    k.piece(&within(&uphill(&oval((0.262, 2.292), (0.025, 0.031), 12)), &eye), (-0.050, -0.045), glows(INK, INK, 0.0));
    k.piece(&within(&wider(&eye, 0.011), &uphill(&poly(&[(0.10, 2.272), (0.40, 2.352), (0.40, 2.50), (0.10, 2.50)]))), (-0.054, -0.036), lit(0xE8A838, 0xA8641A, 0.004));
    let light = uphill(&[Vec2::new(0.446, 2.190)])[0];
    k.ball(light.extend(-0.066), Vec3::new(0.022, 0.028, 0.020), if k.plain { (3, 6) } else { (6, 10) }, LIGHT);
}

/// Two words in the ground. The upper one has a gap.
fn buster(k: &mut Maker) {
    let mut stone = stones();
    stone.remove(2);
    let glass = bent(&word(Face::Block, "BUSTER", 0.05, 0.03), 0.06, |p| {
        let x = (p.x - 0.5) * 0.840;
        Vec2::new(x, mix(1.785, 2.045 - 0.040 * (x * 3.4).cos(), p.y))
    });
    // The hole is part of the plate.
    let gap = vec![vec![poly(&[(-0.115, 1.95), (0.060, 1.95), (0.030, 2.200), (-0.110, 2.200)])]];
    k.plate(&[&stone, &glass, &gap], 0.022, (-0.200, -0.105), lit(0x54283A, 0x3A1424, 0.006));
    k.letters(&stone, (-0.105, -0.072), glows(0xF6E3BC, 0xB08A5A, 0.0080));
    k.letters(&glass, (-0.105, -0.058), glows(AQUA, 0x147480, 0.0085));
}

/// The upper word of it, with its third letter where the jaw has it.
fn stones() -> Vec<Letter> {
    let mut all = bent(&word(Face::Block, "BUNKER", 0.05, 0.02), 1.0, |p| Vec2::new(-0.437 + 0.874 * p.x, 2.062 + p.y * 0.190));
    for (letter, (turn, by)) in all.iter_mut().zip([(4.0, (0.0, 0.0)), (-3.0, (0.0, -0.003)), (13.0, (-0.005, 0.120)), (-4.0, (0.0, 0.0)), (3.0, (0.0, 0.0)), (-4.0, (0.0, 0.003))]) {
        askew(letter, turn, by);
    }
    all
}

/// The paint of the excavator, and its shade.
const DIGGER: (Rgb, Rgb) = (0xF0B02E, 0xA8641A);

/// The middle of the upper end of what it has in its jaw.
fn bite(letter: &[Ring]) -> Vec2 {
    let (low, high) = bounds(letter);
    Vec2::new((low.x + high.x) / 2.0, high.y)
}

/// The arm of an excavator that hasn't had breakfast.
fn digs(k: &mut Maker) {
    let c = bite(&stones().remove(2));
    let q = |x: f32, y: f32| (c.x + x, c.y + y);
    let arm = lit(DIGGER.0, DIGGER.1, 0.012);
    // From behind the words, over the top, and down.
    k.piece(&poly(&[(0.300, 1.98), (0.420, 1.98), (0.470, 2.33), (0.432, 2.565), (0.352, 2.655), (0.275, 2.600), (0.330, 2.520), (0.358, 2.330)]), (-0.215, -0.155), arm);
    let p = q(0.082, 0.070);
    k.piece(&poly(&[(0.415, 2.655), (0.385, 2.560), (p.0 + 0.030, p.1 - 0.030), (p.0 - 0.028, p.1 + 0.020), (p.0 + 0.045, p.1 + 0.120)]), (-0.155, -0.095), arm);
    for (c, front) in [((0.372, 2.605), -0.080), (p, -0.036)] {
        k.piece(&oval(c, (0.032, 0.032), 10), (-0.150, front), lit(0x4C5663, 0x3A3F4A, 0.006));
    }
}

/// Its jaw is before what it holds.
fn jaw(k: &mut Maker) {
    let (yellow, deep) = DIGGER;
    let n = stones().remove(2);
    let c = bite(&n);
    let q = |x: f32, y: f32| (c.x + x, c.y + y);
    k.solid(&n, (-0.105, -0.066), glows(0xF6E3BC, 0xB08A5A, 0.0080));
    k.piece(&blob(&[q(-0.170, 0.000), q(-0.155, 0.080), q(-0.085, 0.130), q(0.010, 0.135), q(0.095, 0.105), q(0.120, 0.040), q(0.080, -0.010), q(0.0, 0.004), q(-0.08, -0.008)]), (-0.110, -0.040), lit(yellow, deep, 0.016));
    for i in 0..5 {
        let (x, y) = q(-0.138 + i as f32 * 0.045, if matches!(i, 1..=3) { -0.002 } else { 0.006 });
        k.piece(&poly(&[(x - 0.018, y + 0.012), (x + 0.018, y + 0.012), (x + 0.002, y - 0.042)]), (-0.060, -0.034), lit(BRIGHT, 0x9FB0B8, 0.004));
    }
    k.eyes(q(-0.045, 0.128), (0.036, 0.047), -0.032, (-0.10, -0.30), Some((0.32, -14.0, yellow)));
}

/// Behind the word and the mark after it, so that they are one shout.
const DARK: Stuff = lit(0x34142E, 0x240C22, 0.006);

/// Nailed over the front of the house.
fn closure(k: &mut Maker) {
    let up = |x: f32| 2.345 - 0.62 * x.abs();
    let shout = bent(&word(Face::Block, "FORE", 0.05, 0.02), 0.05, |p| {
        let x = -0.415 + 0.680 * p.x;
        Vec2::new(x, mix(1.950, up(x - 0.02), p.y))
    });
    // Down behind the plank, and over to the mark, so that no wall shows in between.
    let foot = vec![vec![rect((-0.40, 0.30), (1.92, 2.02))], vec![rect((0.22, 0.30), (1.96, 2.14))]];
    k.plate(&[&shout, &foot], 0.024, (-0.120, -0.074), DARK);
    k.letters(&shout, (-0.074, -0.038), glows(0xFF5A45, 0x8E1E2C, 0.0090));
    let nailed = |ring: &[Vec2], turn: f32| turned(ring, turn, (0.0, 1.860));
    let wood = lit(0xD99A5A, 0x7C4A2A, 0.007);
    k.piece(&nailed(&poly(&[(-0.445, 1.785), (0.432, 1.785), (0.448, 1.830), (0.430, 1.866), (0.445, 1.932), (-0.430, 1.932), (-0.446, 1.890), (-0.428, 1.850)]), 1.8), (-0.075, -0.034), wood);
    let mut last = bent(&word(Face::Block, "CLOSURE", 0.05, 0.0), 1.0, |p| Vec2::new((p.x - 0.5) * 0.780, 1.803 + p.y * 0.112));
    for letter in &mut last {
        *letter = letter.iter().map(|r| nailed(r, 1.8)).collect();
    }
    k.letters(&last, (-0.034, -0.014), glows(LIGHT, 0x6A3C20, 0.0050));
}

/// The ball at the foot of the mark, and where the club turns.
const LIES: Vec2 = Vec2::new(0.345, 2.006);

/// The mark behind the shout: a club that comes down on a ball.
fn club(k: &mut Maker) {
    let c = |x: f32, y: f32| (LIES.x + x * 1.14, LIES.y + y * 1.14);
    let shaft = poly(&[c(-0.014, 0.062), c(0.014, 0.062), c(0.024, 0.200), c(-0.016, 0.200)]);
    let head = turned(&poly(&[c(-0.066, 0.180), c(-0.046, 0.166), c(0.015, 0.164), c(0.062, 0.180), c(0.088, 0.210), c(0.086, 0.242), c(0.058, 0.266), c(0.016, 0.276), c(-0.028, 0.272), c(-0.062, 0.256), c(-0.072, 0.220)]), 14.0, c(0.0, 0.2));
    let whole = vec![vec![shaft.clone()], vec![head.clone()], vec![oval(c(0.0, 0.0), (0.054, 0.054), 14)]];
    // Before the edge of the roof.
    k.plate(&[&whole], 0.020, (-0.120, -0.048), DARK);
    k.piece(&shaft, (-0.048, -0.020), lit(STEEL, 0x4C5663, 0.005));
    k.piece(&head, (-0.048, 0.008), lit(0xFF5A45, 0x8E1E2C, 0.016));
    let detail = if k.plain { (4, 8) } else { (8, 14) };
    k.ball(LIES.extend(-0.036), Vec3::splat(0.054), detail, PAPER);
}

// ------------------------------------------------------------------- While somebody plays

/// The board under the small name with what everything brings: its middle, its front, and its size.
const LIST: Vec3 = Vec3::new(0.0, 1.905, -0.100);
const WIDE: (f32, f32) = (0.850, 0.262);

/// Which line of the list that is: those that `THREE` names, then two sevens, and two albatrosses or one.
pub fn line_of(shown: [Symbol; 3]) -> Option<usize> {
    let count = |what: Symbol| shown.iter().filter(|s| **s == what).count();
    let three = THREE.iter().position(|(what, _)| count(*what) == 3);
    three.or(match (count(Symbol::Albatross), count(Symbol::Seven)) { (2, _) => Some(7), (_, 2) => Some(6), (1, _) => Some(8), _ => None })
}

/// Which of the frames goes around that line.
pub fn framed(line: usize) -> usize {
    match line { 0 => 0, 7 | 8 => 2, _ => 1 }
}

/// Where each of these lines is in the list, around its middle, and how large.
fn row(line: usize) -> ((f32, f32), (f32, f32)) {
    match line {
        0 => ((-0.281, 0.0), (0.262, 0.236)),
        7 | 8 => ((-0.281, -0.0525 - (line - 7) as f32 * 0.0400), (0.226, 0.036)),
        _ => ((if line % 2 == 1 { -0.010 } else { 0.273 }, 0.079 - ((line - 1) / 2) as f32 * 0.079), (0.268, 0.074)),
    }
}

/// What two or one of something bring, as the rules have it.
fn fewer(what: Symbol, count: usize) -> u32 {
    let stop = |what: Symbol| REEL.iter().position(|s| *s == what).expect("on every reel") as u8;
    pays(0, [0, 1, 2].map(|i| stop(if i < count { what } else { Symbol::Tire }))) * STAKE
}

/// Where the line that has won is, for the frame around it.
pub fn won(line: usize) -> Transform {
    let ((x, y), _) = row(line);
    Transform::from_translation(LIST + v(x, y, 0.026))
}

/// The frame itself, see `framed`.
pub fn frame(m: &mut Shape, which: usize) {
    let (_, (w, h)) = row([0, 1, 7][which]);
    signs::rim(m, Vec3::ZERO, (w + 0.010, h + 0.010), Corner::Round(0.016), 0.0, 0.012, RED);
    signs::rim(m, Vec3::Z * 0.004, (w + 0.006, h + 0.006), Corner::Round(0.016), 0.0, 0.006, LIGHT);
}

/// What everything brings. The best one has a side for itself.
pub fn list(m: &mut Shape, kind: usize) {
    let (edge, side, ground, cell) = [(GOLD, 0x8A5218, 0x3E1428, 0x7A2338), (BRIGHT, 0x9FB0B8, 0x2A1430, 0x54294E), (AQUA, 0x147480, 0x3A1424, 0x6A3040), (0xFF5A45, 0x8E1E2C, 0x241A40, 0x46386A)][kind];
    let mut k = Maker::new(0.002, false);
    k.piece(&shifted(&corners(WIDE, 0.024), (LIST.x, LIST.y)), (-0.200, LIST.z), lit(edge, side, 0.008));
    let there = reels::place(kind);
    let mut lights = Shape::new();
    lights.add(&k.m, there);
    m.add(&lamplight(&lights), Transform::from_matrix(there.to_matrix().inverse()));
    m.glowing();
    let at = |x: f32, y: f32, layer: i32| LIST + v(x, y, 0.004 + layer as f32 * 0.004);
    signs::sheet(m, at(0.0, 0.0, 0), (WIDE.0 - 0.022, WIDE.1 - 0.022), Corner::Round(0.016), ground);
    // The same print on every machine: it is small, and has to be read.
    let finish = &symbols::ENAMEL;
    for (i, (what, times)) in THREE.into_iter().enumerate() {
        let ((x, y), (w, h)) = row(i);
        signs::sheet(m, at(x, y, 1), (w - 0.006, h - 0.006), Corner::Round(0.010), cell);
        let bunker = what == Symbol::Flag;
        let text = if bunker { "BUNKER".into() } else { crate::finale::thousands(times * STAKE) };
        if i == 0 {
            symbol(m, finish, what, at(x, y + 0.064, 2), 0.52);
            write(m, Face::Slab, &text, at(x, y - 0.008, 4), 0.084, w * 0.84, GOLD);
            for (line, text, count) in [(7, "TWO", 2), (8, "ONE", 1)] {
                let ((x, y), (w, _)) = row(line);
                write(m, Face::Slab, &format!("{text}  {}", fewer(what, count)), at(x, y, 4), 0.055, w * 0.92, LIGHT);
            }
            continue;
        }
        symbol(m, finish, what, at(x - 0.080, y, 2), 0.40);
        write(m, Face::Slab, &text, at(x + 0.046, y, 4), 0.066, 0.148, if bunker { GOLD } else { LIGHT });
    }
    // Two sevens bring something as well, where the sixth would be.
    let (x, y) = (0.273, -0.079);
    signs::sheet(m, at(x, y, 1), (0.262, 0.068), Corner::Round(0.010), cell);
    for (k, x) in [x - 0.094, x - 0.046].into_iter().enumerate() {
        symbol(m, finish, Symbol::Seven, at(x, y, 2 + 5 * k as i32), 0.36);
    }
    write(m, Face::Slab, &fewer(Symbol::Seven, 2).to_string(), at(x + 0.060, y, 4), 0.066, 0.110, LIGHT);
    m.lit();
}

/// What the list turns into for whoever has won all there is. It covers everything on it, and how much it is the window
/// below counts.
pub fn jackpot(m: &mut Shape) {
    let mut k = Maker::new(0.002, false);
    let (w, h) = (WIDE.0 + 0.010, WIDE.1 + 0.010);
    let middle = LIST.truncate();
    k.piece(&shifted(&corners((w, h), 0.028), middle.into()), (-0.120, -0.046), glows(GOLD, 0xB87A1E, 0.008));
    k.m.glowing();
    let at = |p: Vec2, z: f32| (middle + p).extend(z);
    signs::sheet(&mut k.m, at(Vec2::ZERO, -0.042), (w - 0.036, h - 0.036), Corner::Round(0.016), 0x7A1A30);
    // Rays as far as its edge.
    let edge = Vec2::new(w, h) / 2.0 - 0.018;
    let far = |i: f32| { let way = Vec2::from_angle(i / 18.0 * TAU); at(way * (edge / way.abs().max(Vec2::splat(1e-4))).min_element().min(edge.length() * 0.97), -0.038) };
    for i in 0..18 {
        k.m.tri(at(Vec2::ZERO, -0.038), far(i as f32), far(i as f32 + 0.5), 0x9A2846);
    }
    let word = bent(&word(Face::Fat, "JACKPOT", 0.03, 0.02), 0.06, |p| {
        let x = (p.x - 0.5) * 0.760;
        Vec2::new(x, middle.y + mix(-0.082, 0.062 + 0.020 * (x * 3.4).cos(), p.y))
    });
    k.plate(&[&word], 0.012, (-0.040, -0.024), lit(0x35101E, 0x35101E, 0.0));
    k.letters(&word, (-0.024, 0.004), glows(0xFFCF5C, 0xB87A1E, 0.0060));
    m.add(&k.m, Transform::IDENTITY);
}

/// A rectangle around the middle, with round corners.
fn corners((w, h): (f32, f32), r: f32) -> Ring {
    let mut ring: Ring = Vec::new();
    for (k, (x, y)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        ring.extend((0..=3).map(|i| Vec2::new(x * (w / 2.0 - r), y * (h / 2.0 - r)) + Vec2::from_angle((k as f32 + i as f32 / 3.0) * FRAC_PI_2) * r));
    }
    ring
}

/// The name of a machine, or the part of it that moves.
#[derive(Component)]
pub struct Sign {
    machine: usize,
    part: usize,
    /// 1 is small, over the list, while somebody plays.
    small: f32,
}

/// The list of a machine that is played. It waits until the name is out of its way.
#[derive(Component)]
pub struct Listed(pub usize);

/// From here on the simpler ones will do.
const FAR: f32 = 5.0;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, moves.after(Draw));
}

pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    for kind in 0..4 {
        for part in 0..if kind == 0 { 1 } else { 2 } {
            for (plain, from, to) in [(false, 0.0, FAR), (true, FAR, 300.0)] {
                let at = sits(kind, part, 0.0, 0.0);
                let (mut there, mut back) = (Shape::new(), Shape::new());
                there.add(&name(kind, part, plain), at);
                back.add(&lamplight(&there), Transform::from_matrix(at.to_matrix().inverse()));
                let mesh = meshes.add(back.build());
                for machine in (0..casino::MACHINES).filter(|i| characters::kind(*i) == kind) {
                    let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) };
                    commands.spawn((tag.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.clone()), sits(machine, part, 0.0, 0.0), range, NotShadowCaster, Sign { machine, part, small: 0.0 }));
                }
            }
        }
    }
}

/// Where a name is: how small it has become, and how far its other part has stirred, from 0 to 1.
fn sits(machine: usize, part: usize, small: f32, stirred: f32) -> Transform {
    let kind = characters::kind(machine);
    let small = small * small * (3.0 - 2.0 * small);
    // What stands highest gets smallest: whoever sits there sees no further up.
    let (less, up) = [(0.63, 0.138), (0.50, 0.133), (0.44, 0.117), (0.52, 0.138)][kind];
    let size = mix(1.0, less, small);
    let home = reels::place(machine) * Transform::from_translation(MIDDLE[kind].lerp(v(0.0, 2.050 + up, 0.045), small)).with_scale(v(size, size, 1.0));
    if part == 0 {
        return home;
    }
    // The truck jumps on its wheels, and the jaw tries to get the letter out.
    if kind != 3 {
        return home * Transform::from_xyz(0.0, [0.0, 0.028, 0.040][kind] * stirred, 0.0);
    }
    let turn = 0.22 * stirred;
    let pivot = (LIES - MIDDLE[kind].truncate()).extend(0.0);
    home * Transform::from_translation(pivot) * Transform::from_rotation(Quat::from_rotation_z(turn)) * Transform::from_translation(-pivot)
}

/// Once for a small win, twice for a good one, and three times for all there is. For the club every pull is a stroke, too.
fn stirs(mood: &reels::Mood) -> f32 {
    let stroke = |t: f32| if (0.0..1.0).contains(&t) { (t * PI).sin() } else { 0.0 };
    let pulls = if characters::kind(mood.machine) == 3 { stroke(mood.age / 0.7) } else { 0.0 };
    let wins = mood.win.map_or(0.0, |(size, since)| {
        let (t, times) = (since / 0.8, match size { glass::Size::Small => 1.0, glass::Size::Good => 2.0, glass::Size::Jackpot => 3.0 });
        if t < times { stroke(t.fract()) } else { 0.0 }
    });
    pulls.max(wins)
}

/// A name makes room for the list as soon as somebody sits down.
fn moves(time: Res<Time<Real>>, game: Res<Game>, won: Res<reels::Won>, mut all: Query<(&mut Sign, &mut Transform)>, mut lists: Query<(&Listed, &mut Visibility)>) {
    // Nobody sees them from the lot.
    if game.world.road != Road::Casino || !game.world.foot.is_some_and(|f| f.s > casino::FRONT - 12.0) {
        return;
    }
    for (mut it, mut place) in &mut all {
        let mood = won.moods.iter().find(|m| m.machine == it.machine);
        let to = f32::from(mood.is_some());
        if it.small != to {
            it.small += (to - it.small).clamp(-time.delta_secs() * 2.8, time.delta_secs() * 2.8);
        }
        place.set_if_neq(sits(it.machine, it.part, it.small, mood.map_or(0.0, stirs)));
    }
    for (list, mut shown) in &mut lists {
        let free = all.iter().any(|(it, _)| it.machine == list.0 && it.small > 0.9);
        shown.set_if_neq(if free { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The name of a kind as it is on a machine, for the test that looks for flickering.
#[cfg(test)]
pub fn shown(kind: usize, played: bool) -> Shape {
    let mut m = Shape::new();
    for part in 0..2 {
        m.add(&name(kind, part, false), Transform::from_matrix(reels::place(kind).to_matrix().inverse()) * sits(kind, part, f32::from(played), 0.0));
    }
    m
}

// ------------------------------------------------------------------- Top Dollah

/// The rear of his car, with a fin at its far end, which is on the right.
fn fin() -> Ring {
    let mut ring = smooth(&[(-1.045, -0.42), (-1.045, 0.30), (-0.96, 0.50), (-0.70, 0.565), (-0.10, 0.580), (0.45, 0.655), (0.86, 0.800), (1.13, 0.960), (1.165, 0.930), (1.055, 0.62), (1.02, 0.30), (1.045, -0.10), (1.045, -0.44), (0.94, -0.625), (0.60, -0.665), (-0.60, -0.665), (-0.95, -0.620)], true, 5);
    ring.reverse();
    ring
}

/// His name, and his shell is the O in it. Around the middle of the sign, whose front is at z 0.
fn top_dollah(k: &mut Maker) {
    let (r, o) = (0.340, Vec2::new(-0.300, -0.095));
    let gold = glows(0xFFCF5C, 0xB87A1E, 0.018);
    let d = bent(&word(Face::Fat, "D", 0.0, 0.03), 1.0, |p| Vec2::new(-0.985 + 0.430 * p.x + 0.02 * p.y, -0.500 + p.y * 0.500));
    let rest = bent(&word(Face::Fat, "LLAH", 0.02, 0.03), 0.08, |p| {
        let x = -0.005 + 0.975 * p.x;
        Vec2::new(x, mix(-0.500 + 0.03 * x, 0.020 + 0.03 * x + 0.10 * x.max(0.0).powf(1.3), p.y))
    });
    let top = bent(&word(Face::Fat, "TOP", 0.06, 0.03), 1.0, |p| Vec2::new(0.040 + 0.690 * p.x, 0.165 + 0.105 * p.x + p.y * (0.290 + 0.035 * p.x)));
    let hole = vec![vec![oval(o.into(), (r, r), 24)]];
    k.plate(&[&d, &rest, &hole], 0.046, (0.0, 0.055), lit(ROSE, WINE, 0.0));
    k.plate(&[&top], 0.036, (0.0, 0.045), lit(WINE, 0x5E1636, 0.0));
    k.letters(&d, (0.055, 0.125), gold);
    k.letters(&rest, (0.055, 0.125), gold);
    k.letters(&top, (0.045, 0.105), glows(PAPER, 0xD8B8A8, 0.014));
    // His shell, in plates.
    const PARTS: usize = 11;
    for i in 0..PARTS {
        let (a, b) = ((i as f32 + 0.04) / PARTS as f32 * TAU + 0.2, (i as f32 + 0.96) / PARTS as f32 * TAU + 0.2);
        let arc = |r: f32, t: f32| o + Vec2::from_angle(mix(a, b, t)) * r;
        k.piece(&[arc(r, 0.0), arc(r, 0.5), arc(r, 1.0), arc(r * 0.68, 1.0), arc(r * 0.68, 0.0)], (0.050, 0.135), lit(GOLD, 0xA8641A, 0.030));
    }
    k.flat(&[oval(o.into(), (r * 0.74, r * 0.74), 18)], 0.062, 0x7A1E40);
}

/// One of the two plates on his mast, its front at z 0. On the left one the fin is on the left.
pub fn board(left: bool) -> Shape {
    let mut k = Maker { overhead: true, ..Maker::new(0.0075, false) };
    let out = if left { mirrored(&fin()) } else { fin() };
    let less = |by: f32| grown(std::slice::from_ref(&out), -by, 0.010);
    k.piece(&out, (-0.130, 0.0), lit(GOLD, 0xB87A1E, 0.018));
    k.flat(&less(0.038), 0.007, 0x54203F);
    k.flat(&less(0.140), 0.014, VELVET);
    k.m.add(&{
        let mut name = Maker { overhead: true, ..Maker::new(0.0060, false) };
        top_dollah(&mut name);
        name.m
    }, Transform::from_xyz(0.0, 0.0, 0.012));
    bulbs(left).into_iter().for_each(|(at, _)| dollah::dim(&mut k.m, at, 0.030));
    k.m.lit();
    k.m
}

/// Where the bulbs of a plate are, and which each is, counted both ways from the corner under the bow.
pub fn bulbs(left: bool) -> Vec<(Vec3, f32)> {
    let line = grown(&[if left { mirrored(&fin()) } else { fin() }], -0.088, 0.006).remove(0);
    let long: f32 = (0..line.len()).map(|i| line[i].distance(line[(i + 1) % line.len()])).sum();
    let count = (long / 0.27 / 2.0).round() as usize * 2;
    let (mut all, mut gone) = (Vec::new(), 0.0);
    for i in 0..line.len() {
        let (a, b) = (line[i], line[(i + 1) % line.len()]);
        while all.len() < count && gone + a.distance(b) >= long / count as f32 * all.len() as f32 {
            all.push(a.lerp(b, (long / count as f32 * all.len() as f32 - gone) / a.distance(b)).extend(0.009));
        }
        gone += a.distance(b);
    }
    let near = |at: &Vec3| at.y + if left { -at.x } else { at.x };
    let first = (0..all.len()).min_by(|&i, &j| near(&all[i]).total_cmp(&near(&all[j]))).unwrap_or(0);
    let count = all.len();
    all.into_iter().enumerate().map(|(i, at)| { let k = (i + count - first) % count; (at, k.min(count - k) as f32) }).collect()
}

// ------------------------------------------------------------------- The house

/// The outline of a board for the name of a place, that much around all of its words. It has no holes.
pub fn board_around(words: &[&[Letter]], by: f32) -> Vec<Ring> {
    let all: Vec<Ring> = words.iter().flat_map(|w| w.iter()).flatten().cloned().collect();
    let mut edge = grown(&grown(&all, by + 0.8, 0.05), -0.8, 0.05);
    edge.retain(|r| area(r) > 0.0);
    edge
}

/// Signed by hand, as `The Lucky Lie` is everywhere, and going uphill. What is said under it is written into the corner that
/// the tail of the y leaves free. Around the middle of the sign, the front of its board at z 0.
struct House {
    name: Vec<Letter>,
    the: Vec<Letter>,
    under: Ring,
}

/// Where the line under the name is, and how wide.
const UNDER: (Vec2, f32) = (Vec2::new(4.15, -1.62), 6.3);

fn house() -> House {
    let hand = |text: &str, (left, right): Dot, foot: f32, high: f32| {
        let all: Vec<Letter> = line(Face::Script, text, 0.6).iter().map(|l| l.iter().map(|r| wider(&simpler(r, 0.004), 0.022)).collect()).collect();
        let (low, top) = bounds(&all.concat());
        bent(&all, 0.3, |p| {
            let x = mix(left, right, (p.x - low.x) / (top.x - low.x));
            // What hangs down hangs less.
            Vec2::new(x, foot + x * 0.045 + if p.y < 0.0 { p.y * 0.72 } else { p.y } * high)
        })
    };
    let (c, half) = (UNDER.0, UNDER.1 / 2.0);
    House { name: hand("Lucky Lie", (-7.7, 7.7), -0.75, 3.35), the: hand("The", (-4.75, -1.60), 2.02, 1.05), under: rect((c.x - half, c.x + half), (c.y - 0.22, c.y + 0.22)) }
}

impl House {
    fn edge(&self, by: f32) -> Vec<Ring> {
        board_around(&[&self.name, &self.the, &[vec![self.under.clone()]]], by)
    }
}

pub fn lucky_lie() -> Shape {
    let it = house();
    let mut k = Maker { backs: true, ..Maker::new(0.020, false) };
    k.solid(&it.edge(0.86), (-0.44, -0.08), lit(BRASS, 0x9A6420, 0.0));
    k.backs = false;
    k.solid(&it.edge(0.70), (-0.08, 0.0), lit(NIGHT, NIGHT, 0.0));
    k.letters(&it.name, (0.0, 0.56), glows(GOLD, 0xB06A1A, 0.065));
    k.letters(&it.the, (0.0, 0.34), glows(0xFFF1CC, 0xA8763A, 0.05));
    k.m.glowing();
    write(&mut k.m, Face::Deco, "OPEN UNTIL YOU BREAK EVEN", UNDER.0.extend(0.03), 0.50, UNDER.1, AQUA);
    name_lamps().into_iter().enumerate().for_each(|(i, at)| signs::lamp(&mut k.m, at, 0.09, [0xFFF3CF, GOLD][i % 2]));
    k.m.lit();
    k.m
}

/// Where the bulbs around it are. They are even in number, as every other one shines.
pub fn name_lamps() -> Vec<Vec3> {
    let line = house().edge(0.42).remove(0);
    let long = |i: usize| line[i].distance(line[(i + 1) % line.len()]);
    let all: f32 = (0..line.len()).map(long).sum();
    let count = (all / 0.90 / 2.0).round() as usize * 2;
    let (mut lamps, mut gone) = (Vec::new(), 0.0);
    for i in 0..line.len() {
        while lamps.len() < count && gone + long(i) >= all / count as f32 * lamps.len() as f32 {
            lamps.push(line[i].lerp(line[(i + 1) % line.len()], (all / count as f32 * lamps.len() as f32 - gone) / long(i)).extend(0.03));
        }
        gone += long(i);
    }
    lamps
}

// ------------------------------------------------------------------- The bunker

/// The name of the corner, sinking into what it is named after. Eight meters long, around its middle, to be read from
/// both sides: two halves, back to back.
pub fn bunker() -> Shape {
    let half = half();
    let mut m = Shape::new();
    for turn in [0.0, PI] {
        m.add(&half, Transform::from_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

/// One side of it. Where it ends the other one begins, at z 0, but the letters don't go the same way on both. So what
/// reaches that far or stands free has a back.
fn half() -> Shape {
    let mut k = Maker { overhead: true, ..Maker::new(0.014, false) };
    let side = 0xB08A5A;
    let mut name = bent(&word(Face::Deco, "BUNKER", 0.08, 0.045), 0.1, |p| Vec2::new(-2.30 + 5.10 * p.x, -0.620 + p.y * (1.17 + 0.12 * (2.0 * p.x - 1.0).powi(2))));
    // It has been going down for a while.
    for (letter, (turn, down)) in name.iter_mut().zip([(-4.0, 0.0), (3.0, -0.05), (-3.0, 0.03), (4.0, -0.03), (-4.0, 0.02), (7.0, 0.11)]) {
        askew(letter, turn, (0.0, down));
    }
    k.backs = true;
    // A little into the other half, so that its back is not where that of the sand is.
    k.plate(&[&name], 0.10, (-0.010, 0.320), lit(0x2A2348, 0x1A1630, 0.0));
    k.backs = false;
    // In the light of the room: he on his mast is the star.
    k.letters(&name, (0.320, 0.560), lit(GOLD, 0xB06A1A, 0.036));
    // Where the hole would be.
    k.m.rod(v(-3.42, -0.50, 0.400), v(-3.36, 1.02, 0.400), 0.030, 8, PAPER);
    k.ball(v(-3.358, 1.04, 0.400), Vec3::splat(0.055), (6, 10), GOLD);
    let cloth = |x: f32| 0.045 * ((x + 3.36) * 4.6).sin();
    let mut flag: Ring = (0..=6).map(|i| i as f32 / 6.0).map(|t| Vec2::new(-3.375 + 1.02 * t, 0.440 + cloth(-3.375 + 1.02 * t))).collect();
    flag.push(Vec2::new(-2.500, 0.700));
    flag.extend((0..=6).rev().map(|i| i as f32 / 6.0).map(|t| Vec2::new(-3.360 + 1.02 * t, 0.960 + cloth(-3.360 + 1.02 * t))));
    k.backs = true;
    k.piece(&flag, (0.380, 0.420), lit(0x2F9A5C, 0x1F7348, 0.012));
    // The sand lies before the feet of the letters. Below it is the same left and right, so that both halves meet.
    // Not even the corners may differ there, so none is left out.
    (k.backs, k.fine) = (true, 0.0);
    k.piece(&blob(&[(-4.0, -0.42), (-3.70, -0.34), (-3.25, -0.28), (-2.65, -0.42), (-2.1, -0.36), (-1.3, -0.46), (-0.5, -0.38), (0.4, -0.47), (1.2, -0.43), (1.9, -0.50), (2.45, -0.48), (3.1, -0.30), (3.70, -0.32), (4.0, -0.42), (4.07, -0.54), (3.78, -0.71), (2.5, -0.80), (1.4, -0.84), (0.0, -0.85), (-1.4, -0.84), (-2.5, -0.80), (-3.78, -0.71), (-4.07, -0.54)]), (0.0, 0.650), lit(DRY, side, 0.060));
    k.m
}
