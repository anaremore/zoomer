//! Draws the car from above for the part diagram: its own shape, flattened once, with every part
//! in the state that it is in. Works on the finished shape of any car, so new ones get theirs
//! by themselves. What is broken differs in shape and not only in color: dents, doors that hang
//! open, bumpers that are gone, burst tires, and signs with a stroke through them.
//!
//! All of this happens on a thread of its own, and only when a car or its damage changes.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use sim::{CarKind, Damage, Part};

use crate::{
    art::{Rgb, Shape, Surface},
    bodywork::SHADE,
    garage,
};

/// How large the picture is on the page.
pub const SIZE: Vec2 = Vec2::new(124.0, 180.0);
/// Dots on the canvas for each pixel of the page, and then for each pixel of the picture.
const FINE: f32 = 4.0;
const SHRINK: usize = 2;
const WIDE: usize = (SIZE.x * FINE) as usize;
const TALL: usize = (SIZE.y * FINE) as usize;
/// Room for the car itself. Around it are the wheels, and doors that hang open.
const ROOM: Vec2 = Vec2::new(78.0 * FINE, 150.0 * FINE);
/// Long vehicles are drawn shorter than they are, or nobody could tell their parts apart.
const SLIMMEST: f32 = 62.0 * FINE;

const INK: Rgb = 0x120C22;
const HURT: Rgb = 0xF5B82E;
const BROKEN: Rgb = 0xEC6A35;
const HEALED: Rgb = 0x3FD0B4;
const BRIGHT: Rgb = 0xFFF1D6;
const GLASS: Rgb = 0x2A2350;

type Tone = [f32; 3];

fn tone(color: Rgb) -> Tone {
    [16, 8, 0].map(|by| ((color >> by) & 255) as f32 / 255.0)
}

fn mix(a: Tone, b: Tone, t: f32) -> Tone {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// What a dot of the car belongs to.
#[derive(Clone, Copy, PartialEq)]
enum Area {
    None,
    Body,
    Hood,
    Panel(Part),
}

/// A car seen from above, whole.
pub struct Plan {
    colors: Vec<Tone>,
    areas: Vec<Area>,
    /// Half of the car in dots, and that of the body where the doors are.
    half: Vec2,
    doors: f32,
    /// Bikes have one wheel at each end, and nothing on them hangs open.
    slim: bool,
    /// The wheels of a racer stand beside its narrow body.
    open: bool,
    wheel: Vec2,
    /// From the middle to where a wheel is, to the front and to the back.
    axles: [f32; 2],
}

const MIDDLE: Vec2 = Vec2::new(WIDE as f32 / 2.0, TALL as f32 / 2.0);

/// Every value as the middle one of those around it, so that mirrors and aerials don't count.
fn calm(values: &[f32], reach: usize) -> Vec<f32> {
    (0..values.len())
        .map(|i| {
            let mut near = values[i.saturating_sub(reach)..(i + reach + 1).min(values.len())].to_vec();
            near.sort_by(f32::total_cmp);
            near[near.len() / 2]
        })
        .collect()
}

/// The color of a face, and whether that is glass.
fn seen(color: [f32; 4]) -> (Tone, bool) {
    let is = |s: Surface| color[3] == s.number();
    let lively = [(Surface::Galaxy, 0x6A4FC0), (Surface::Lava, 0xC8502A), (Surface::Chrome, 0xC9CFE0), (Surface::Gold, 0xE0B040)];
    if let Some((_, plain)) = lively.into_iter().find(|l| is(l.0)) {
        return (tone(plain), false);
    }
    let c = Color::linear_rgb(color[0], color[1], color[2]).to_srgba();
    ([c.red, c.green, c.blue], is(Surface::Glass))
}

impl Plan {
    /// `whole` may have its wheels or not: they are drawn larger than they are anyway.
    pub fn new(kind: CarKind, whole: &Shape) -> Self {
        let spec = kind.spec();
        let (w, l) = (spec.half_width, spec.half_length);
        let slim = w < 0.5;
        let fit = (ROOM.x / (2.0 * w)).min(ROOM.y / (2.0 * l));
        let half = Vec2::new((fit * w).max(if slim { 0.0 } else { SLIMMEST / 2.0 }), fit * l);
        let scale = half / Vec2::new(w, l);
        let hollow = garage::hollow(kind).filter(|_| !garage::roofless(kind));

        let count = WIDE * TALL;
        let mut high = vec![0.0f32; count];
        let mut colors = vec![[0.0; 3]; count];
        let mut kinds = vec![0u8; count];
        let sun = Vec3::new(-0.45, 0.8, -0.4);
        for face in whole.faces() {
            // Not its shadow on the road.
            if face.at.iter().all(|p| p.y < SHADE + 0.01) {
                continue;
            }
            let p = face.at.map(|p| MIDDLE + Vec2::new(p.x, p.z) * scale);
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            // Nor what faces down, such as the lining of a roof.
            if area > -1e-3 {
                continue;
            }
            let (color, glass) = seen(face.colors[0]);
            let low = p[0].min(p[1]).min(p[2]).max(Vec2::ZERO).as_uvec2();
            let top = p[0].max(p[1]).max(p[2]).min(Vec2::new(WIDE as f32 - 1.0, TALL as f32 - 1.0));
            if top.x < 0.0 || top.y < 0.0 {
                continue;
            }
            let top = top.as_uvec2();
            for y in low.y..=top.y {
                for x in low.x..=top.x {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let a = (p[1] - at).perp_dot(p[2] - at) / area;
                    let b = (p[2] - at).perp_dot(p[0] - at) / area;
                    let c = 1.0 - a - b;
                    if a < 0.0 || b < 0.0 || c < 0.0 {
                        continue;
                    }
                    let height = face.at[0].y * a + face.at[1].y * b + face.at[2].y * c;
                    let i = y as usize * WIDE + x as usize;
                    if height <= high[i] {
                        continue;
                    }
                    high[i] = height;
                    let normal = face.normals[0] * a + face.normals[1] * b + face.normals[2] * c;
                    let light = normal.normalize_or(Vec3::Y).dot(sun);
                    // As flat as everything else in the game.
                    let light = if light > 0.72 { 1.0 } else if light > 0.35 { 0.86 } else { 0.68 };
                    // Looking in through a window that is only a hole.
                    let inside = hollow.is_some_and(|(w, front, back)| {
                        let at = (at - MIDDLE) / scale;
                        at.x.abs() < w && at.y > front && at.y < back && height < spec.height * 0.66
                    });
                    (colors[i], kinds[i]) = if glass || inside { (tone(GLASS), 2) } else { (color.map(|c| c * light), 1) };
                }
            }
        }
        let is_in = |x: usize, y: usize| kinds[y * WIDE + x] > 0;

        // Where the body ends: in every row on both sides, and in every column at both ends.
        let sides: Vec<f32> = (0..TALL).map(|y| (0..WIDE / 2).find(|&x| is_in(x, y)).map_or(0.0, |x| MIDDLE.x - x as f32)).collect();
        let sides = calm(&sides, 26);
        let ends = |back: bool| {
            let at = |x: usize, k: usize| is_in(x, if back { TALL - 1 - k } else { k });
            let all: Vec<f32> = (0..WIDE).map(|x| (0..TALL / 2).find(|&k| at(x, k)).map_or(0.0, |k| MIDDLE.y - k as f32)).collect();
            calm(&all, 18)
        };
        let (nose, tail) = (ends(false), ends(true));
        let middle = TALL / 2;
        let doors = sides[middle - 60..middle + 60].iter().sum::<f32>() / 120.0;
        let open = !slim && doors < half.x * 0.75;

        let (strip, bumper) = (if slim { 4.0 } else { 9.5 } * FINE, if slim { 7.0 } else { 9.0 } * FINE);
        // The hood ends where the windshield begins. Buses and vans have next to none.
        let front = garage::hollow(kind).map_or(-0.3 * l, |h| h.1) * scale.y;
        let front = front.clamp(-half.y * 0.62, -half.y * 0.2);
        let mut areas = vec![Area::None; count];
        for y in 0..TALL {
            for x in 0..WIDE {
                if !is_in(x, y) {
                    continue;
                }
                let at = Vec2::new(x as f32, y as f32) + 0.5 - MIDDLE;
                // What is far outside of the body is the wheels of an open racer.
                if open && at.x.abs() > doors * 1.15 && at.y.abs() > half.y * 0.36 {
                    areas[y * WIDE + x] = Area::Body;
                    continue;
                }
                areas[y * WIDE + x] = if nose[x] > 0.0 && -at.y > nose[x] - bumper {
                    Area::Panel(Part::Nose)
                } else if tail[x] > 0.0 && at.y > tail[x] - bumper {
                    Area::Panel(Part::Tail)
                } else if at.y.abs() < half.y * 0.36 && at.x.abs() > sides[y] - strip {
                    Area::Panel(if at.x < 0.0 { Part::Left } else { Part::Right })
                } else if !slim && at.y < front && at.x.abs() < sides[y] - strip * 0.8 {
                    Area::Hood
                } else {
                    Area::Body
                };
            }
        }

        // Lines where something stands over something else, and between the parts.
        let mut lines = vec![0.0f32; count];
        for y in 3..TALL - 3 {
            for x in 3..WIDE - 3 {
                let i = y * WIDE + x;
                for (far, by) in [(2, [2, 2 * WIDE]), (1, [1, WIDE])].into_iter().flat_map(|(f, two)| two.map(|b| (f, b))) {
                    let (a, b) = (i - by, i + by);
                    if areas[a] == Area::None || areas[b] == Area::None {
                        continue;
                    }
                    if areas[a] != areas[b] {
                        lines[i] = 0.9;
                    } else if far == 2 && (high[a] - high[b]).abs() > 0.13 || far == 1 && kinds[a] != kinds[b] {
                        lines[i] = lines[i].max(0.55);
                    }
                }
            }
        }
        for (color, line) in colors.iter_mut().zip(&lines) {
            *color = mix(*color, tone(INK), *line);
        }

        let fit = garage::fit(kind);
        // Those whose wheels are part of the body have them where the rules say.
        let axles = [fit.front.1.abs() * scale.y, crate::bikes::make(kind).map_or(half.y * 0.62, |m| m.rear.0 * scale.y)];
        let round = if slim { 12.0 * FINE } else { (fit.front.2 * scale.y).clamp(12.0 * FINE, 15.0 * FINE) };
        let wheel = Vec2::new(if slim { 5.0 } else { 6.5 } * FINE, round);
        Self { colors, areas, half, doors, slim, open, wheel, axles }
    }

    fn color(&self, at: Vec2) -> Option<(Tone, Area)> {
        if at.x < 0.0 || at.y < 0.0 || at.x >= WIDE as f32 || at.y >= TALL as f32 {
            return None;
        }
        let i = at.y as usize * WIDE + at.x as usize;
        (self.areas[i] != Area::None).then(|| (self.colors[i], self.areas[i]))
    }

    /// Where the middle of a part is in the picture, in pixels of the page.
    pub fn place(&self, part: Part) -> Vec2 {
        self.spot(part) / FINE
    }

    fn spot(&self, part: Part) -> Vec2 {
        let (x, _) = part.place();
        MIDDLE + match part {
            _ if part.is_tire() => {
                let front = matches!(part, Part::FrontLeft | Part::FrontRight);
                let y = if front { -self.axles[0] } else { self.axles[1] };
                // Those of an open racer are where they can be seen anyway.
                let out = if self.open { -self.wheel.x } else { 2.8 * FINE };
                Vec2::new(if self.slim { 0.0 } else { x * (self.half.x + out) }, y)
            }
            Part::Engine => Vec2::new(0.0, -self.half.y * if self.slim { 0.02 } else { 0.66 }),
            Part::Steering => Vec2::new(0.0, -self.half.y * if self.slim { 0.36 } else { 0.24 }),
            Part::Drivetrain => Vec2::new(0.0, self.half.y * if self.slim { 0.32 } else { 0.56 }),
            Part::Nose => Vec2::new(0.0, -self.half.y + 4.0 * FINE),
            Part::Tail => Vec2::new(0.0, self.half.y - 4.0 * FINE),
            _ => Vec2::new(x * (self.doors - 4.0 * FINE), 0.0),
        }
    }
}

/// What to draw.
#[derive(Clone, Copy, PartialEq)]
pub struct Sheet {
    pub damage: Damage,
    /// A part that somebody works on, and how far that is, 0..1.
    pub mending: Option<(Part, f32)>,
    /// Only these parts, and all in one bright color, to lay over the rest for a moment.
    pub only: Option<u16>,
}

pub fn bit(part: Part) -> u16 {
    1 << part as u16
}

struct Canvas {
    colors: Vec<Tone>,
    cover: Vec<f32>,
}

impl Canvas {
    /// Paints everything within `reach` of a point, with what `f` says of a dot: color and cover.
    fn paint(&mut self, middle: Vec2, reach: Vec2, f: impl Fn(Vec2) -> Option<(Tone, f32)>) {
        let low = (middle - reach).max(Vec2::ZERO).as_uvec2();
        let high = (middle + reach).clamp(Vec2::ZERO, Vec2::new(WIDE as f32, TALL as f32)).as_uvec2();
        for y in low.y..high.y {
            for x in low.x..high.x {
                if let Some((color, cover)) = f(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                    let i = y as usize * WIDE + x as usize;
                    let cover = cover.clamp(0.0, 1.0);
                    let below = self.cover[i];
                    let all = cover + below * (1.0 - cover);
                    if all > 0.0 {
                        self.colors[i] = mix(self.colors[i], color, cover / all);
                    }
                    self.cover[i] = all;
                }
            }
        }
    }
}

/// How far a point is from a box with round corners, negative inside.
fn slab(at: Vec2, half: Vec2, round: f32) -> f32 {
    let q = at.abs() - half + round;
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - round
}

/// How far a point is from a line with round ends.
fn rod(at: Vec2, a: Vec2, b: Vec2, thick: f32) -> f32 {
    let way = b - a;
    let along = ((at - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (at - a - way * along).length() - thick
}

fn cover(far: f32) -> f32 {
    (0.5 - far).clamp(0.0, 1.0)
}

/// Turns a point back by an angle.
fn unturn(at: Vec2, angle: f32) -> Vec2 {
    Vec2::from_angle(-angle).rotate(at)
}

/// The signs on engine, steering and drivetrain, about as large as 1 in every direction.
fn sign(part: Part, p: Vec2, slim: bool) -> f32 {
    match part {
        // Handlebars, with grips on them.
        Part::Steering if slim => {
            let q = Vec2::new(p.x.abs(), p.y);
            rod(q, Vec2::new(0.0, -0.22), Vec2::new(0.42, -0.22), 0.09)
                .min(rod(q, Vec2::new(0.42, -0.22), Vec2::new(0.66, 0.12), 0.09))
                .min(rod(q, Vec2::new(0.66, 0.12), Vec2::new(0.78, 0.36), 0.16))
                .min(rod(q, Vec2::new(0.0, -0.22), Vec2::new(0.0, 0.42), 0.13))
        }
        // A block with a cap on top, a fan in front and a pipe behind.
        Part::Engine => slab(p - Vec2::new(0.02, 0.08), Vec2::new(0.44, 0.36), 0.08)
            .min(slab(p - Vec2::new(0.02, -0.46), Vec2::new(0.30, 0.09), 0.04))
            .min(slab(p - Vec2::new(0.02, -0.34), Vec2::new(0.09, 0.12), 0.0))
            .min(slab(p - Vec2::new(-0.72, 0.08), Vec2::new(0.09, 0.30), 0.04))
            .min(slab(p - Vec2::new(-0.55, 0.08), Vec2::new(0.15, 0.08), 0.0))
            .min(slab(p - Vec2::new(0.60, 0.14), Vec2::new(0.18, 0.20), 0.05)),
        // A steering wheel.
        Part::Steering => ((p.length() - 0.64).abs() - 0.13)
            .min(p.length() - 0.2)
            .min(rod(p, Vec2::new(-0.6, 0.0), Vec2::new(0.6, 0.0), 0.1))
            .min(rod(p, Vec2::ZERO, Vec2::new(0.0, 0.6), 0.1)),
        // A cog.
        _ => {
            let step = TAU / 8.0;
            let angle = (p.y.atan2(p.x) + step / 2.0).rem_euclid(step) - step / 2.0;
            let tooth = slab(Vec2::from_angle(angle) * p.length() - Vec2::new(0.62, 0.0), Vec2::new(0.18, 0.13), 0.03);
            (p.length() - 0.56).min(tooth).max(0.24 - p.length())
        }
    }
}

pub fn draw(plan: &Plan, sheet: &Sheet) -> Vec<u8> {
    let mut m = Canvas { colors: vec![tone(INK); WIDE * TALL], cover: vec![0.0; WIDE * TALL] };
    let damage = &sheet.damage;
    let glows = sheet.only.is_some();
    let on = |part: Part| sheet.only.is_none_or(|only| only & bit(part) != 0);
    // What a part looks like at a dot: healed from one end on.
    let state = move |part: Part, along: f32| -> Tone {
        if glows {
            return tone(BRIGHT);
        }
        match sheet.mending {
            Some((p, done)) if p == part && along < done => tone(HEALED),
            _ if damage.step(part) >= 2 => tone(BROKEN),
            _ => tone(HURT),
        }
    };
    let plain = |color: Tone| -> Tone {
        let light = color[0] * 0.35 + color[1] * 0.5 + color[2] * 0.15;
        // Its own paint shimmers through, but nothing in it looks like a warning.
        mix([0.20 + light * 0.46, 0.17 + light * 0.43, 0.30 + light * 0.46], color, 0.36)
    };

    let bent = [0.0, 0.2, 0.42][damage.step(Part::Steering).min(2) as usize] * if damage.bent_left { -1.0 } else { 1.0 };
    let wheels = |m: &mut Canvas, over: bool| {
        for tire in Part::TIRES {
            let right = tire.place().0 > 0.0;
            if !on(tire) || plan.slim && right {
                continue;
            }
            let (front, step) = (tire.place().1 > 0.0, damage.step(tire));
            // Nobody would see a broken one under a bike.
            let above = plan.slim && (step > 0 || glows);
            if above != over {
                continue;
            }
            let (middle, half) = (plan.spot(tire), plan.wheel);
            let turn = if front { bent } else { 0.0 };
            let burst = step >= 2;
            let half = if burst { half * Vec2::new(1.5, 0.94) } else { half };
            m.paint(middle, half * 2.0, |at| {
                let p = unturn(at - middle, turn);
                // A burst one is in rags.
                let rag = if burst { ((p.y / half.y * 9.0).sin() * 0.5 + (p.y / half.y * 23.0).sin() * 0.3) * 1.6 * FINE } else { 0.0 };
                // One that loses air has a bite out of it.
                let bite = if step == 1 { 4.2 * FINE - (p - Vec2::new(half.x * if right { 1.1 } else { -1.1 }, 0.0)).length() } else { -1e3 };
                let far = slab(p, half - Vec2::new(rag.max(0.0), 0.0), half.x * 0.55).max(bite);
                // On top of everything else it needs an edge.
                if above && far > 0.0 {
                    return Some((tone(INK), cover(far - 1.4 * FINE)));
                }
                if far > 0.5 {
                    return None;
                }
                let along = 0.5 - p.y / half.y * 0.5;
                let color = if step == 0 && !glows { tone(0x6E6492) } else { state(tire, along) };
                let tread = !burst && (p.y / (2.6 * FINE)).rem_euclid(1.0) < 0.3;
                Some((if tread { mix(color, tone(INK), 0.4) } else { color }, cover(far)))
            });
        }
    };
    // They stick out from under the body, but the covers of an open racer must not hide them.
    if !plan.open {
        wheels(&mut m, false);
    }

    let hurt = |panel: Part| damage.step(panel);
    if !glows {
        m.paint(MIDDLE, MIDDLE, |at| {
            let (color, area) = plan.color(at)?;
            match area {
                // What has come off leaves a hole.
                Area::Panel(p) if hurt(p) > 0 => Some((tone(0x1E1735), 1.0)),
                Area::Hood if hurt(Part::Engine) > 0 => {
                    let light = color.iter().sum::<f32>() / 3.0;
                    let spot = plan.spot(Part::Engine);
                    let hot = state(Part::Engine, 0.5 - (at.y - spot.y) / (32.0 * FINE));
                    Some((mix(mix(tone(INK), hot, 0.35 + light * 0.5), hot, 0.4), 1.0))
                }
                _ => Some((plain(color), 1.0)),
            }
        });
    }
    if plan.open {
        wheels(&mut m, false);
    }
    for panel in Part::PANELS {
        let step = hurt(panel);
        if !on(panel) || step == 0 && !glows {
            continue;
        }
        let side = matches!(panel, Part::Left | Part::Right);
        let way = match panel {
            Part::Nose => Vec2::NEG_Y,
            Part::Tail => Vec2::Y,
            Part::Left => Vec2::NEG_X,
            _ => Vec2::X,
        };
        let out = way.x + way.y;
        let spot = plan.spot(panel);
        // Doors swing from their front edge, bumpers hang from one end.
        let (hinge, angle, off) = match (step, side) {
            (2, _) if plan.slim => (spot, 0.0, way * 3.0 * FINE),
            (2, true) => (MIDDLE + Vec2::new(way.x * plan.doors, -plan.half.y * 0.36), -way.x * 0.36, way * 1.0 * FINE),
            (2, false) => (spot + Vec2::new(-plan.half.x * 0.8, 0.0), out * 0.17, way * 2.5 * FINE),
            _ => (spot, 0.0, Vec2::ZERO),
        };
        let mine = |at: Vec2| plan.color(at).filter(|c| c.1 == Area::Panel(panel));
        let reach = if side { Vec2::new(26.0 * FINE, plan.half.y * 0.5) } else { Vec2::new(plan.half.x * 1.3, 24.0 * FINE) };
        m.paint(spot, reach, |at| {
            let mut from = unturn(at - off - hinge, angle) + hinge;
            let rel = from - spot;
            let (along, long) = if side { (rel.y, plan.half.y * 0.36) } else { (rel.x, plan.half.x) };
            if step == 1 {
                // Pushed in, deepest in the middle and never evenly.
                let t = along / long;
                let deep = (1.0 - (t * 1.25 - 0.12).powi(2)).max(0.0) * (0.72 + 0.28 * (t * 13.0).sin());
                from += way * deep * 6.0 * FINE;
            }
            let color = mine(from)?.0;
            if step == 3 {
                // Only a dashed line is left of it.
                let edge = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].iter().any(|d| mine(from + *d * 1.9 * FINE).is_none());
                let dash = (along / (4.5 * FINE)).rem_euclid(2.0) < 1.25;
                let along = 0.5 + along / long * 0.5 * if side { -1.0 } else { 1.0 };
                let healed = sheet.mending.is_some_and(|(p, done)| p == panel && along < done);
                return (edge && dash || healed || glows).then(|| (state(panel, along), 1.0));
            }
            let along = 0.5 + along / long * 0.5 * if side { -1.0 } else { 1.0 };
            let light = (color[0] + color[1] + color[2]) / 3.0;
            Some((mix(tone(INK), state(panel, along), if glows { 1.0 } else { (0.62 + light).min(1.0) }), 1.0))
        });
    }

    wheels(&mut m, true);

    // Signs for what is inside. Nothing is there while all is well.
    for part in [Part::Steering, Part::Drivetrain, Part::Engine] {
        let step = damage.step(part);
        if !on(part) || step == 0 && !glows {
            continue;
        }
        let (middle, size) = (plan.spot(part), if plan.slim { 12.5 } else if step >= 2 { 15.5 } else { 13.0 } * FINE);
        let tilt = if part == Part::Steering { bent * 1.6 } else { 0.0 };
        m.paint(middle, Vec2::splat(size * 1.3), |at| {
            let p = at - middle;
            let far = p.length() - size;
            let color = state(part, 0.5 - p.y / size * 0.5);
            let dark = tone(INK);
            let ring = 2.4 * FINE;
            if glows {
                return Some((color, cover(far)));
            }
            let mark = cover(sign(part, unturn(p, tilt) / (size * 0.78), plan.slim) * size * 0.78);
            if step >= 2 {
                // Full, with a stroke through it.
                let a = Vec2::new(0.62, -0.62) * size;
                let slash = cover(rod(p, a, -a, 1.1 * FINE));
                let gap = cover(rod(p, a, -a, 2.3 * FINE));
                let color = mix(mix(mix(color, dark, mark), color, gap), dark, slash);
                let edge = cover(far + 1.2 * FINE);
                Some((mix(dark, color, edge), cover(far)))
            } else {
                let inside = cover(far + ring);
                Some((mix(color, mix(dark, color, mark), inside), cover(far)))
            }
        });
    }

    shrink(&m, !glows)
}

/// Puts an edge around it all and makes the picture, four dots for each of its pixels.
fn shrink(m: &Canvas, edge: bool) -> Vec<u8> {
    let mut far = vec![1e6f32; WIDE * TALL];
    if edge {
        for (far, cover) in far.iter_mut().zip(&m.cover) {
            if *cover > 0.5 {
                *far = 0.0;
            }
        }
        // Twice over it, there and back, is close enough to the true distance.
        let diagonal = std::f32::consts::SQRT_2;
        for y in 1..TALL {
            for x in 1..WIDE - 1 {
                let i = y * WIDE + x;
                far[i] = far[i].min(far[i - 1] + 1.0).min(far[i - WIDE] + 1.0).min(far[i - WIDE - 1] + diagonal).min(far[i - WIDE + 1] + diagonal);
            }
        }
        for y in (0..TALL - 1).rev() {
            for x in (1..WIDE - 1).rev() {
                let i = y * WIDE + x;
                far[i] = far[i].min(far[i + 1] + 1.0).min(far[i + WIDE] + 1.0).min(far[i + WIDE + 1] + diagonal).min(far[i + WIDE - 1] + diagonal);
            }
        }
    }
    let line = (tone(0xD9CCE6), 1.1 * FINE);
    let (w, h) = (WIDE / SHRINK, TALL / SHRINK);
    let mut data = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (mut color, mut full) = ([0.0; 3], 0.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (y * SHRINK + dy) * WIDE + x * SHRINK + dx;
                let around = if edge { cover(far[i] - line.1) } else { 0.0 };
                let all = m.cover[i].max(around);
                let dot = mix(line.0, m.colors[i], if all > 0.0 { m.cover[i] / all } else { 1.0 });
                color = std::array::from_fn(|k| color[k] + dot[k] * all);
                full += all;
            }
            data.extend(color.map(|c| (c / f32::max(full, 1e-6) * 255.0).round() as u8));
            data.push((full / 4.0 * 255.0).round() as u8);
        }
    }
    data
}

pub fn image(data: Vec<u8>) -> Image {
    let size = Extent3d { width: (WIDE / SHRINK) as u32, height: (TALL / SHRINK) as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// `--diagrams DIR` draws every car in many states, each as bare dots (248 x 360, RGBA), to look at.
pub fn all(folder: &str) -> std::io::Result<()> {
    let states = [
        "", "engine=40,front-left=40,rear-right=40,steering=40,drivetrain=40,nose=30,left=30,right=30,tail=30",
        "engine=90,front-left=90,rear-right=90,steering=90,drivetrain=90,nose=60,left=60,right=60,tail=60",
        "nose=95,tail=95,left=95,right=95,front-right=80", "engine=100", "nose=30,right=30,front-right=40",
        "steering=90,front-left=90",
    ];
    for kind in CarKind::EVERY {
        let body = crate::trim::loaded(kind, garage::paint(kind), default());
        let begun = std::time::Instant::now();
        let plan = Plan::new(kind, &body);
        let planned = begun.elapsed();
        for (i, state) in states.iter().enumerate() {
            let damage = crate::wear::parse(state);
            let damage = if kind.is_bike() { damage.on_two_wheels() } else { damage };
            let mending = (i == 6).then_some((Part::FrontLeft, 0.6));
            let data = draw(&plan, &Sheet { damage, mending, only: None });
            std::fs::write(format!("{folder}/{:02}-{i}.rgba", kind.index()), data)?;
        }
        println!("{kind:?}: planned in {planned:?}, with 7 pictures {:?}", begun.elapsed());
    }
    Ok(())
}
