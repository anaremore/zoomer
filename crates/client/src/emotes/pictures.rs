//! The little pictures on the wheel of emotes and over the others' cars. They are drawn here
//! from round strokes, light with a dark edge, so that they can be read on anything.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use protocol::Emote;

use super::cars::Trick;
use crate::people::{
    gestures::Gesture,
    rig::{ARMS, Joint, LEGS, Pose},
    parts, rig,
};

/// Pixels along each side.
const SIZE: usize = 128;
const LIGHT: [f32; 3] = [0.98, 0.92, 0.81];
const DARK: [f32; 3] = [0.11, 0.08, 0.18];
const AMBER: [f32; 3] = [0.96, 0.72, 0.18];
const TEAL: [f32; 3] = [0.18, 0.75, 0.69];

#[derive(Resource)]
pub struct Pictures {
    gestures: Vec<Handle<Image>>,
    dances: Vec<Handle<Image>>,
    cars: Vec<Handle<Image>>,
}

impl FromWorld for Pictures {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut add = |strokes: Vec<Stroke>| images.add(image(&strokes));
        let gestures = Gesture::ALL.map(|g| add(gesture(g))).to_vec();
        let dances = (0..protocol::DANCES).map(|i| add(dancer(i))).collect();
        let cars = Trick::ALL.iter().map(|t| add(car(*t))).collect();
        Self { gestures, dances, cars }
    }
}

impl Pictures {
    pub fn of(&self, emote: Emote) -> Handle<Image> {
        let (list, i) = match emote {
            Emote::Gesture(i) => (&self.gestures, i),
            Emote::Dance(i) => (&self.dances, i),
            Emote::Car(i) => (&self.cars, i),
        };
        list.get(usize::from(i)).cloned().unwrap_or_default()
    }
}

/// A line with round ends, in a square from -1 to 1 with y up.
struct Stroke {
    from: Vec2,
    to: Vec2,
    thick: f32,
    color: [f32; 3],
    /// Drawn on top of everything so far, with an edge of its own.
    over: bool,
}

fn stroke(from: (f32, f32), to: (f32, f32), thick: f32, color: [f32; 3]) -> Stroke {
    Stroke { from: from.into(), to: to.into(), thick, color, over: false }
}

fn dot(at: (f32, f32), thick: f32, color: [f32; 3]) -> Stroke {
    stroke(at, at, thick, color)
}

/// A bent line through all of these.
fn path(points: &[(f32, f32)], thick: f32, color: [f32; 3]) -> Vec<Stroke> {
    points.windows(2).map(|p| stroke(p[0], p[1], thick, color)).collect()
}

/// Part of a circle, from one angle to another, in degrees from the right and upwards.
fn arc(at: (f32, f32), r: f32, (from, to): (f32, f32), thick: f32, color: [f32; 3]) -> Vec<Stroke> {
    let points: Vec<_> = (0..=10)
        .map(|i| {
            let (sin, cos) = from.lerp(to, i as f32 / 10.0).to_radians().sin_cos();
            (at.0 + cos * r, at.1 + sin * r)
        })
        .collect();
    path(&points, thick, color)
}

/// Starts a new layer, which hides part of the one below.
fn over(mut strokes: Vec<Stroke>) -> Vec<Stroke> {
    if let Some(first) = strokes.first_mut() {
        first.over = true;
    }
    strokes
}

fn image(strokes: &[Stroke]) -> Image {
    const EDGE: f32 = 0.075;
    let soft = 2.0 / SIZE as f32;
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    let mut starts: Vec<usize> = strokes.iter().enumerate().filter(|(i, s)| *i == 0 || s.over).map(|(i, _)| i).collect();
    starts.push(strokes.len());
    for y in 0..SIZE {
        for x in 0..SIZE {
            let at = Vec2::new((x as f32 + 0.5) * soft - 1.0, 1.0 - (y as f32 + 0.5) * soft);
            let (mut color, mut full) = (Vec3::from(DARK), 0.0_f32);
            for layer in starts.windows(2) {
                let layer = &strokes[layer[0]..layer[1]];
                let far = |s: &Stroke| {
                    let way = s.to - s.from;
                    let along = ((at - s.from).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    (at - s.from - way * along).length() - s.thick
                };
                let cover = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
                let edge = layer.iter().map(|s| cover(far(s) - EDGE)).fold(0.0, f32::max);
                color = color.lerp(DARK.into(), edge);
                full = full.max(edge);
                for s in layer {
                    color = color.lerp(s.color.into(), cover(far(s)));
                }
            }
            data.extend(color.to_array().map(|c| (c * 255.0).round() as u8));
            data.push((full * 255.0).round() as u8);
        }
    }
    let size = Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// An arm with a closed hand on top.
fn fist(x: f32, y: f32) -> Vec<Stroke> {
    let mut all = vec![stroke((x, y - 0.75), (x, y - 0.3), 0.2, TEAL)];
    all.extend(over(vec![stroke((x - 0.14, y - 0.06), (x + 0.14, y - 0.06), 0.27, LIGHT), stroke((x - 0.16, y + 0.12), (x + 0.16, y + 0.12), 0.22, LIGHT)]));
    all
}

/// A long open car from the side, with what it does.
fn car(it: Trick) -> Vec<Stroke> {
    let (tilt, up) = if it == Trick::Hop { (0.26_f32, 0.16) } else { (0.0, 0.0) };
    // Tipped back over its rear wheel, which is on the right.
    let p = |x: f32, y: f32| {
        let at = Vec2::from_angle(-tilt).rotate(Vec2::new(x - 0.5, y)) + Vec2::new(0.5, up);
        (at.x, at.y)
    };
    let mut all = Vec::new();
    match it {
        Trick::Hop => {
            for x in [-0.72, -0.42] {
                all.extend(path(&[(x - 0.12, -0.62), (x, -0.48), (x + 0.12, -0.62)], 0.05, AMBER));
            }
        }
        Trick::Glow => {
            for (i, color) in [AMBER, TEAL, AMBER, TEAL, AMBER].into_iter().enumerate() {
                let x = (i as f32 - 2.0) * 0.32;
                all.push(stroke((x, -0.50), (x * 1.25, -0.78), 0.06, color));
            }
        }
        Trick::Trunk => all.push(stroke((0.40, 0.10), (0.66, 0.66), 0.085, TEAL)),
        Trick::Flames => {
            all.push(stroke((0.80, -0.16), (0.94, -0.06), 0.05, LIGHT));
            all.extend([stroke((0.72, -0.18), (0.94, -0.30), 0.10, AMBER), stroke((0.70, -0.14), (0.92, 0.10), 0.06, AMBER)]);
        }
        Trick::Chute => {
            for y in [0.0, 0.32, 0.64] {
                all.push(stroke((0.40, 0.02), (0.84, y), 0.025, LIGHT));
            }
            all.extend(arc((0.62, 0.32), 0.34, (-80.0, 80.0), 0.09, AMBER));
        }
        Trick::Picnic => {
            all.extend(over(vec![stroke((0.22, 0.22), (0.22, 0.44), 0.09, LIGHT), stroke((0.22, 0.52), (0.22, 0.60), 0.045, LIGHT)]));
            all.extend(over(vec![dot((0.40, 0.84), 0.05, AMBER)]));
            all.extend(over(vec![stroke((0.44, 0.18), (0.66, 0.18), 0.13, AMBER)]));
        }
        Trick::Surf => {
            all.extend(arc((-0.44, 0.10), 0.56, (20.0, 190.0), 0.09, TEAL));
            all.extend(arc((-0.10, 0.22), 0.20, (0.0, 200.0), 0.07, LIGHT));
        }
        Trick::Speaker => {
            // A horn on the roof that looks ahead, and what comes out of it.
            all.extend([stroke((0.10, 0.52), (-0.10, 0.52), 0.07, AMBER), stroke((-0.10, 0.52), (-0.24, 0.52), 0.13, AMBER)]);
            all.push(stroke((-0.30, 0.36), (-0.30, 0.68), 0.05, AMBER));
            for r in [0.24, 0.42] {
                all.extend(arc((-0.36, 0.52), r, (145.0, 215.0), 0.045, LIGHT));
            }
        }
        Trick::Overclock => {
            // Five fins behind the cabin, each further out than the one before.
            for i in 0..5 {
                let x = 0.02 + i as f32 * 0.155;
                all.push(stroke((x, 0.06), (x, 0.22 + i as f32 * 0.12), 0.05, AMBER));
            }
        }
    }
    let mut body = vec![stroke(p(-0.74, -0.10), p(0.76, -0.06), 0.15, TEAL), stroke(p(-0.12, 0.04), p(-0.26, 0.34), 0.05, LIGHT)];
    if it == Trick::Trunk {
        // What was in there comes out as noise.
        body.extend(arc((0.62, 0.16), 0.24, (20.0, 80.0), 0.045, AMBER));
        body.extend(arc((0.62, 0.16), 0.42, (24.0, 72.0), 0.045, AMBER));
    }
    all.extend(over(body));
    for x in [-0.48, 0.50] {
        all.extend(over(vec![dot(p(x, -0.28), 0.17, DARK), dot(p(x, -0.28), 0.09, LIGHT)]));
    }
    all
}

fn gesture(it: Gesture) -> Vec<Stroke> {
    match it {
        Gesture::Wave => {
            let mut all = vec![stroke((0.0, -0.8), (0.0, -0.5), 0.2, TEAL)];
            // Four fingers and a thumb.
            let fingers = [((-0.2, 0.0), (-0.36, 0.52)), ((-0.07, 0.05), (-0.13, 0.68)), ((0.07, 0.05), (0.11, 0.68)), ((0.2, 0.0), (0.34, 0.54))];
            all.extend(over(vec![stroke((-0.1, -0.16), (0.1, -0.16), 0.24, LIGHT), stroke((0.16, -0.26), (0.5, 0.06), 0.105, LIGHT)]));
            all.extend(fingers.map(|(a, b)| stroke(a, b, 0.095, LIGHT)));
            all.extend(arc((0.0, -0.1), 0.88, (22.0, 48.0), 0.05, AMBER));
            all.extend(arc((0.0, -0.1), 0.88, (132.0, 158.0), 0.05, AMBER));
            all
        }
        Gesture::ThumbsUp => {
            let mut all = vec![stroke((-0.75, -0.3), (-0.5, -0.3), 0.27, TEAL)];
            all.extend(over(vec![stroke((-0.12, -0.05), (0.02, 0.62), 0.17, LIGHT), stroke((-0.2, -0.3), (0.1, -0.3), 0.36, LIGHT)]));
            for i in 0..4 {
                let y = 0.0 - i as f32 * 0.21;
                all.extend(over(vec![stroke((0.12, y), (0.44 - (i as f32 - 1.0).abs() * 0.04, y), 0.075, LIGHT)]));
            }
            all
        }
        Gesture::Clap => {
            let hand = |side: f32| {
                let p = |x: f32, y: f32| (x * side, y);
                let mut hand = vec![stroke(p(0.62, -0.74), p(0.45, -0.46), 0.17, TEAL)];
                hand.extend(over(vec![
                    stroke(p(0.34, -0.26), p(0.2, 0.0), 0.2, LIGHT),
                    stroke(p(0.24, 0.02), p(0.1, 0.36), 0.12, LIGHT),
                    stroke(p(0.4, -0.02), p(0.42, 0.22), 0.09, LIGHT),
                ]));
                hand
            };
            let mut all = hand(-1.0);
            all.extend(over(hand(1.0)));
            for (a, b) in [((0.0, 0.66), (0.0, 0.88)), ((-0.32, 0.6), (-0.46, 0.78)), ((0.32, 0.6), (0.46, 0.78))] {
                all.push(stroke(a, b, 0.05, AMBER));
            }
            all
        }
        Gesture::Laugh => {
            let mut all = vec![dot((0.0, 0.0), 0.78, AMBER)];
            for x in [-0.32, 0.32] {
                all.extend(path(&[(x - 0.16, 0.12), (x, 0.3), (x + 0.16, 0.12)], 0.05, DARK));
            }
            // A mouth wide open.
            for i in 0..=6 {
                let y = -0.12 - i as f32 * 0.06;
                let half = 0.44 * (1.0 - (i as f32 / 7.0).powi(2)).sqrt();
                all.push(stroke((-half, y), (half, y), 0.05, DARK));
            }
            all.push(stroke((-0.36, -0.13), (0.36, -0.13), 0.05, LIGHT));
            for x in [-0.72, 0.72] {
                all.extend(over(vec![stroke((x, 0.02), (x * 1.08, -0.18), 0.09, TEAL)]));
            }
            all
        }
        Gesture::Point => {
            let mut all = vec![stroke((-0.8, -0.1), (-0.56, -0.1), 0.24, TEAL)];
            all.extend(over(vec![stroke((-0.24, -0.1), (0.02, -0.1), 0.32, LIGHT), stroke((0.0, 0.12), (0.78, 0.12), 0.115, LIGHT), stroke((-0.2, 0.2), (0.02, 0.38), 0.1, LIGHT)]));
            for i in 0..3 {
                let y = -0.08 - i as f32 * 0.17;
                all.extend(over(vec![stroke((0.05, y), (0.24 - i as f32 * 0.03, y), 0.065, LIGHT)]));
            }
            all
        }
        Gesture::Facepalm => {
            let mut all = vec![dot((-0.06, 0.08), 0.68, AMBER)];
            // A mouth that has seen enough.
            all.extend(arc((-0.1, -0.52), 0.2, (35.0, 145.0), 0.05, DARK));
            all.extend(path(&[(-0.52, 0.12), (-0.34, 0.06)], 0.05, DARK));
            all.extend(over(vec![stroke((0.86, -0.78), (0.6, -0.34), 0.17, TEAL)]));
            let fingers = [((0.4, 0.08), (-0.12, 0.46)), ((0.34, 0.0), (-0.26, 0.28)), ((0.3, -0.1), (-0.24, 0.08)), ((0.5, 0.1), (0.2, 0.6))];
            all.extend(over(vec![stroke((0.44, -0.1), (0.34, 0.02), 0.22, LIGHT)]));
            all.extend(fingers.map(|(a, b)| stroke(a, b, 0.085, LIGHT)));
            all
        }
        Gesture::Shrug => {
            let mut all = vec![stroke((0.0, -0.72), (0.0, -0.3), 0.3, TEAL)];
            for side in [-1.0, 1.0] {
                all.extend(path(&[(side * 0.24, -0.16), (side * 0.52, -0.42), (side * 0.72, 0.02)], 0.1, TEAL));
                all.push(stroke((side * 0.66, 0.1), (side * 0.9, 0.12), 0.08, LIGHT));
            }
            all.extend(over(vec![dot((0.08, 0.36), 0.32, LIGHT)]));
            all.extend([dot((-0.02, 0.42), 0.045, DARK), dot((0.22, 0.38), 0.045, DARK)]);
            all.extend(path(&[(0.0, 0.2), (0.18, 0.18)], 0.035, DARK));
            all
        }
        Gesture::Fist => {
            let mut all = fist(0.0, 0.0);
            for i in 0..4 {
                let x = -0.24 + i as f32 * 0.16;
                all.extend(over(vec![stroke((x, 0.0), (x, 0.2), 0.06, LIGHT)]));
            }
            all.extend(over(vec![stroke((-0.2, -0.18), (0.1, -0.16), 0.08, LIGHT)]));
            for side in [-1.0, 1.0] {
                for r in [0.6, 0.82] {
                    let (from, to) = if side > 0.0 { (-18.0, 30.0) } else { (150.0, 198.0) };
                    all.extend(arc((0.0, 0.0), r, (from, to), 0.05, AMBER));
                }
            }
            all
        }
    }
}

/// Somebody in the middle of this dance, seen from the front.
fn dancer(which: u8) -> Vec<Stroke> {
    let frame = parts::REGULAR;
    let points = |pose: &Pose| {
        pose.places(&frame).map(|p| {
            // Turned a little, so that arms and legs that go forward can be seen.
            let p = Quat::from_rotation_y(0.55) * p.translation;
            Vec2::new(-p.x, p.y)
        })
    };
    // The moment at which they take up the most room.
    let spread = |t: f32| {
        let p = points(&rig::dance(which, t));
        let at = |j: Joint| p[j as usize];
        let hands = at(Joint::HandL).distance(at(Joint::HandR)) + (at(Joint::HandL).y - at(Joint::HandR).y).abs();
        hands + at(Joint::FootL).distance(at(Joint::FootR)) + (at(Joint::HandL).y.max(at(Joint::HandR).y) - 0.9) * 0.6
    };
    let best = (0..64).map(|i| i as f32 * 0.125).max_by(|a, b| spread(*a).total_cmp(&spread(*b))).unwrap_or(0.0);
    let pose = rig::dance(which, best);
    let head = pose.places(&frame)[Joint::Head as usize].transform_point(Vec3::Y * 0.22);
    let head = Quat::from_rotation_y(0.55) * head;
    let p = points(&pose);
    let (low, high) = p.iter().chain([&Vec2::new(-head.x, head.y + 0.16)]).fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let scale = 1.72 / (high - low + 0.12).max_element().max(1.2);
    let middle = (low + high) * 0.5;
    let fit = |v: Vec2| {
        let v = (v - middle) * scale;
        (v.x, v.y)
    };
    let at = |j: Joint| fit(p[j as usize]);
    let mut all = Vec::new();
    for (a, b, c, _) in LEGS {
        all.extend(path(&[at(a), at(b), at(c)], 0.13, TEAL));
    }
    let neck = (p[Joint::ArmL as usize] + p[Joint::ArmR as usize]) * 0.5;
    all.extend(over(vec![stroke(at(Joint::Hips), fit(neck), 0.21, AMBER)]));
    for (a, b, c, _) in ARMS {
        all.extend(path(&[at(a), at(b), at(c)], 0.105, AMBER));
        all.push(dot(at(c), 0.13, LIGHT));
    }
    all.extend(over(vec![dot(fit(Vec2::new(-head.x, head.y)), 0.23, LIGHT)]));
    all
}
