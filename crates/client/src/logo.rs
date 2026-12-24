//! The name of the game as `logo/logo.svg` has it, drawn here from its shapes for the size it is shown at.
//! So it is sharp on every screen, and no large picture has to be in the program.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};

use crate::{
    Effects, lettering,
    menu::{Menu, draw, ui::Fonts},
    settings::Settings,
    warm::Warming,
};

const DRAWING: &str = include_str!("../logo/logo.svg");
/// What stands below it in the main menu, and nowhere else. A long one gets smaller letters.
const TAG: &str = "Drive like nobody’s putting.";
const INK: &str = "#241a38";
/// Whether it comes in with a show when the menu opens for the first time, or is just there.
const SHOW: bool = true;
/// The shard, six letters and the ball, from back to front.
const PIECES: usize = 8;
const BALL: usize = PIECES - 1;
/// How wide it is in the main menu, in the units of its layout.
const WIDTH: f32 = 800.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Entrance>()
        .add_systems(Update, (fit.before(draw), enter.after(draw).run_if(|e: Res<Entrance>| !e.over)));
}

// ----------------------------------------------------------------- Shapes

/// Areas of one color, laid over what came before.
struct Paint {
    color: Vec3,
    /// Where one lies within another there is a hole. Otherwise they add up.
    holes: bool,
    edges: Vec<(Vec2, Vec2)>,
}

/// The lines around some areas.
fn around(areas: impl IntoIterator<Item = Vec<Vec2>>) -> Vec<(Vec2, Vec2)> {
    areas.into_iter().flat_map(|a| (0..a.len()).map(move |i| (a[i], a[(i + 1) % a.len()])).collect::<Vec<_>>()).collect()
}

struct Drawing {
    from: Vec2,
    size: Vec2,
    pieces: Vec<Vec<Paint>>,
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[at..].split('"').next()
}

fn number(tag: &str, name: &str) -> f32 {
    attribute(tag, name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn color(text: &str) -> Vec3 {
    let part = |i: usize| text.get(i..i + 2).and_then(|t| u8::from_str_radix(t, 16).ok()).unwrap_or(0);
    Vec3::new(part(1).into(), part(3).into(), part(5).into())
}

/// Knows only what is in that file, just as `logo/logo.py` does: paths of straight lines, circles, and `use`.
fn read(svg: &str) -> Drawing {
    let mut drawing = Drawing { from: Vec2::ZERO, size: Vec2::ONE, pieces: vec![] };
    let mut named: Vec<(&str, &str)> = vec![];
    for tag in svg.split('<') {
        let moved = Vec2::new(number(tag, "x"), number(tag, "y"));
        let mut it = tag;
        if tag.starts_with("svg") {
            let v: Vec<f32> = attribute(tag, "viewBox").unwrap_or("").split(' ').filter_map(|n| n.parse().ok()).collect();
            if let [x, y, w, h] = v[..] {
                (drawing.from, drawing.size) = (Vec2::new(x, y), Vec2::new(w, h));
            }
        } else if tag.starts_with("g ") {
            drawing.pieces.push(vec![]);
        } else if tag.starts_with("use") {
            let name = attribute(tag, "href").unwrap_or("").trim_start_matches('#');
            it = named.iter().find(|n| n.0 == name).map_or("", |n| n.1);
        } else if let Some(name) = attribute(tag, "id") {
            named.push((name, tag));
        }
        let lines: Vec<(Vec<Vec2>, bool)> = if it.starts_with("circle") {
            let (middle, r) = (Vec2::new(number(it, "cx"), number(it, "cy")), number(it, "r"));
            vec![((0..120).map(|i| middle + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 120.0) * r).collect(), true)]
        } else if it.starts_with("path") {
            let point = |p: &str| p.split_once(',').and_then(|(x, y)| Some(moved + Vec2::new(x.parse().ok()?, y.parse().ok()?)));
            let parts = attribute(it, "d").unwrap_or("").split('M').filter(|p| !p.is_empty());
            parts.map(|p| (p.trim_end_matches(['Z', ' ']).split(' ').filter_map(point).collect(), p.contains('Z'))).collect()
        } else {
            continue;
        };
        let Some(piece) = drawing.pieces.last_mut() else { continue };
        let stroke = attribute(it, "stroke").map(|c| {
            let (half, sharp) = (number(it, "stroke-width") / 2.0, attribute(it, "stroke-miterlimit").is_some());
            let edges = around(lines.iter().flat_map(|(points, closed)| edge(points, *closed, half, sharp)));
            Paint { color: color(c), holes: false, edges }
        });
        if let Some(c) = attribute(it, "fill").filter(|c| *c != "none") {
            piece.push(Paint { color: color(c), holes: true, edges: around(lines.into_iter().map(|l| l.0)) });
        }
        piece.extend(stroke);
    }
    drawing
}

/// A line along these points, with sharp or round corners.
fn edge(points: &[Vec2], closed: bool, half: f32, sharp: bool) -> Vec<Vec<Vec2>> {
    let n = points.len();
    let mut areas = vec![];
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let way = (b - a).normalize_or_zero();
        let side = way.perp() * half;
        areas.push(vec![a + side, b + side, b - side, a - side]);
        if !closed && i + 2 >= n {
            continue;
        }
        if !sharp {
            areas.push((0..12).map(|k| b + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0) * half).collect());
            continue;
        }
        let next = (points[(i + 2) % n] - b).normalize_or_zero();
        // On the outside of the corner.
        let out = if way.perp_dot(next) < 0.0 { half } else { -half };
        let (from, to) = (way.perp() * out, next.perp() * out);
        let open = 1.0 + way.dot(next);
        if open > 1e-3 {
            areas.push(vec![b, b + from, b + (from + to) / open, b + to]);
        }
    }
    // All the same way around, so that they add up where they overlap.
    for area in &mut areas {
        let turn: f32 = (0..area.len()).map(|i| area[i].perp_dot(area[(i + 1) % area.len()])).sum();
        if turn < 0.0 {
            area.reverse();
        }
    }
    areas
}

/// Straight colors from 0 to 255 and how solid they are, from 0 to 1.
struct Canvas {
    size: UVec2,
    pixels: Vec<Vec4>,
}

/// One piece at this many pixels per unit, with its top left corner in the whole picture.
fn paint(piece: &[Paint], from: Vec2, scale: f32) -> (UVec2, Canvas) {
    /// Lines looked at in each row of pixels.
    const FINE: usize = 6;
    let points = || piece.iter().flat_map(|p| p.edges.iter()).map(|e| (e.0 - from) * scale);
    let low = points().fold(Vec2::MAX, Vec2::min).floor().max(Vec2::ZERO);
    let high = points().fold(Vec2::ZERO, Vec2::max).ceil().max(low + 1.0);
    let size = (high - low).as_uvec2();
    let wide = size.x as usize;
    // What can't be seen has the color of the edge, which shows when a letter is drawn larger.
    let ink = color(INK);
    let mut canvas = Canvas { size, pixels: vec![ink.extend(0.0); wide * size.y as usize] };
    let mut covered = vec![0.0_f32; wide];
    let mut cuts: Vec<(f32, i32)> = vec![];
    for paint in piece {
        let at = |p: Vec2| (p - from) * scale - low;
        let lines: Vec<_> = paint.edges.iter().map(|(a, b)| (at(*a), at(*b))).filter(|(a, b)| a.y != b.y).collect();
        let top = lines.iter().map(|(a, b)| a.y.min(b.y)).fold(f32::MAX, f32::min).max(0.0) as usize;
        let end = (lines.iter().map(|(a, b)| a.y.max(b.y)).fold(0.0, f32::max).ceil() as usize).min(size.y as usize);
        for row in top..end {
            covered.fill(0.0);
            for part in 0..FINE {
                let y = row as f32 + (part as f32 + 0.5) / FINE as f32;
                cuts.clear();
                cuts.extend(lines.iter().filter(|(a, b)| (a.y <= y) != (b.y <= y)).map(|(a, b)| {
                    (a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y), if a.y < b.y { 1 } else { -1 })
                }));
                cuts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let mut turns = 0;
                for i in 1..cuts.len() {
                    turns += cuts[i - 1].1;
                    if if paint.holes { i % 2 == 0 } else { turns == 0 } {
                        continue;
                    }
                    let (a, b) = (cuts[i - 1].0.clamp(0.0, wide as f32), cuts[i].0.clamp(0.0, wide as f32));
                    for (x, share) in covered.iter_mut().enumerate().take(b.ceil() as usize).skip(a as usize) {
                        *share += (b.min(x as f32 + 1.0) - a.max(x as f32)).max(0.0) / FINE as f32;
                    }
                }
            }
            for (pixel, share) in canvas.pixels[row * wide..].iter_mut().zip(&covered).filter(|(_, s)| **s > 0.0) {
                pixel_over(pixel, paint.color, share.min(1.0));
            }
        }
    }
    (low.as_uvec2(), canvas)
}

fn pixel_over(under: &mut Vec4, color: Vec3, share: f32) {
    let left = under.w * (1.0 - share);
    let all = left + share;
    *under = ((under.truncate() * left + color * share) / all).extend(all);
}

/// The strip below the name with what is written on it, slanted as the letters are and rising like the shard.
fn tag(text: &str) -> Vec<Paint> {
    const MIDDLE: Vec2 = Vec2::new(802.0, 616.0);
    const HIGH: f32 = 60.0;
    const MOST: f32 = 550.0;
    const LEAN: f32 = 0.2;
    let (letters, wide) = lettering::outline(lettering::Face::Kanit, text);
    let size = (MOST / wide).min(1.6);
    let half = Vec2::new(wide * size / 2.0 + 30.0, HIGH / 2.0);
    let up = Vec2::from_angle(-0.087);
    // From the middle of the strip, with y going up.
    let at = |x: f32, y: f32| MIDDLE + up.rotate(Vec2::new(x, -y));
    let strip = |from: f32, to: f32| vec![at(from - LEAN * half.y, -half.y), at(to - LEAN * half.y, -half.y), at(to + LEAN * half.y, half.y), at(from + LEAN * half.y, half.y)];
    // As high above the middle as capitals reach below their tops.
    let low = -11.5 * size;
    let place = |p: Vec2| at((p.x - wide / 2.0) * size + 4.0, p.y * size + low);
    let words = letters.into_iter().flatten().map(|(a, b)| (place(a), place(b))).collect();
    vec![
        Paint { color: color(INK), holes: false, edges: around([strip(-half.x, half.x)]) },
        Paint { color: color("#ffac2b"), holes: false, edges: around([strip(-half.x, 10.0 - half.x)]) },
        Paint { color: color("#fff3df"), holes: false, edges: words },
    ]
}

/// All of it for something that isn't on the screen, this many pixels wide:
/// its size, and the pixels from 0 to 1 with how solid they are.
pub fn whole(wide: usize) -> ((usize, usize), Vec<[f32; 4]>) {
    let drawing = read(DRAWING);
    let scale = wide as f32 / drawing.size.x;
    let size = (wide, (drawing.size.y * scale).ceil() as usize);
    let mut all = vec![Vec4::ZERO; size.0 * size.1];
    for piece in &drawing.pieces {
        let (at, canvas) = paint(piece, drawing.from, scale);
        for (i, from) in canvas.pixels.iter().enumerate().filter(|(_, p)| p.w > 0.0) {
            let (x, y) = (at.x as usize + i % canvas.size.x as usize, at.y as usize + i / canvas.size.x as usize);
            if x < size.0 && y < size.1 {
                pixel_over(&mut all[y * size.0 + x], from.truncate(), from.w);
            }
        }
    }
    (size, all.into_iter().map(|p| (p.truncate() / 255.0).extend(p.w).to_array()).collect())
}

// ------------------------------------------------------------ On the menu

/// The pictures of the pieces, at the size that they are shown at now.
#[derive(Default)]
pub struct Logo {
    pieces: Vec<(Handle<Image>, Node)>,
    scale: f32,
}

#[derive(Component)]
pub struct Piece(usize);

/// Room for it in the layout of the main menu.
pub fn node() -> Node {
    // In the open sky, away from the car and the road, whatever the shape of the window.
    Node { position_type: PositionType::Absolute, right: px(28), top: px(20), width: px(WIDTH), height: px(376), ..default() }
}

impl Logo {
    pub fn spawn(&self, commands: &mut Commands, parent: Entity) {
        for (i, (image, node)) in self.pieces.iter().enumerate() {
            commands.spawn((Piece(i), ImageNode::new(image.clone()), node.clone(), UiTransform::default(), ChildOf(parent)));
        }
    }
}

/// Draws it again when the window has another size.
fn fit(
    mut fonts: ResMut<Fonts>,
    ui: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut shown: Query<(&Piece, &mut Node)>,
    mut last: Local<f32>,
) {
    let drawn = 1124.0;
    let pixels = ui.0 * window.scale_factor();
    let scale = pixels * WIDTH / drawn;
    // Not for every step while somebody pulls at the window.
    let calm = *last == scale;
    *last = scale;
    let logo = &mut fonts.bypass_change_detection().logo;
    if logo.scale == scale || !logo.pieces.is_empty() && !calm {
        return;
    }
    let mut drawing = read(DRAWING);
    drawing.pieces.push(tag(TAG));
    let mut pieces = Vec::with_capacity(PIECES + 1);
    for (i, piece) in drawing.pieces.iter().enumerate() {
        let (at, canvas) = paint(piece, drawing.from, scale);
        let data = canvas.pixels.iter().flat_map(|p| (p.truncate() / 255.0).extend(p.w).to_array()).map(|v| (v * 255.0).round() as u8).collect();
        let size = Extent3d { width: canvas.size.x, height: canvas.size.y, depth_or_array_layers: 1 };
        let image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        // Whole pixels, so that each of the picture is one of the screen.
        let corner = at.as_vec2();
        let node = Node {
            position_type: PositionType::Absolute,
            left: px(corner.x / pixels),
            top: px(corner.y / pixels),
            width: px(canvas.size.x as f32 / pixels),
            height: px(canvas.size.y as f32 / pixels),
            ..default()
        };
        for (_, mut old) in shown.iter_mut().filter(|(p, _)| p.0 == i) {
            *old = node.clone();
        }
        let handle = logo.pieces.get(i).map(|p| p.0.clone()).unwrap_or_else(|| images.reserve_handle());
        let _ = images.insert(&handle, image);
        pieces.push((handle, node));
    }
    *logo = Logo { pieces, scale };
}

/// The letters slam in one after the other, the shard shoots through behind them, the ball bounces to its
/// place, and the strip with the tag line comes last.
/// Only once, when the menu opens for the first time.
#[derive(Resource, Default)]
pub struct Entrance {
    clock: f32,
    over: bool,
    /// For pictures of it.
    held: bool,
}

impl Entrance {
    const LONG: f32 = 0.9;

    /// Stops at this moment of it.
    pub fn hold(&mut self, at: f32) {
        *self = Self { clock: at, over: false, held: at < Self::LONG };
    }

    pub fn step(&mut self, by: f32) {
        self.hold(self.clock + by);
    }
}

fn enter(mut entrance: ResMut<Entrance>, menu: Res<Menu>, warming: Res<Warming>, settings: Res<Settings>, time: Res<Time<Real>>, mut pieces: Query<(&Piece, &mut UiTransform)>) {
    if !menu.is_home() {
        return;
    }
    if !entrance.held && !warming.is_on() {
        // Frames take long while the game starts, and it would be over before anybody sees it.
        entrance.clock += time.delta_secs().min(1.0 / 30.0);
        let skipped = !SHOW || settings.effects != Effects::Full || menu.is_pressed();
        entrance.over = skipped || entrance.clock >= Entrance::LONG;
    }
    for (piece, mut to) in &mut pieces {
        *to = if entrance.over { UiTransform::IDENTITY } else { place(piece.0, entrance.clock) };
    }
}

/// Where a piece is at this second of the entrance.
fn place(piece: usize, now: f32) -> UiTransform {
    let gone = UiTransform::from_scale(Vec2::ZERO);
    let from = |start: f32, long: f32| ((now - start) / long).clamp(0.0, 1.0);
    match piece {
        0 => {
            let t = from(0.34, 0.24);
            if t <= 0.0 {
                return gone;
            }
            // Along its own slant, stretched as long as it is quick.
            let left = (1.0 - t).powi(3);
            UiTransform { translation: Val2::px(-900.0 * left, 260.0 * left), scale: Vec2::new(1.0 + 0.8 * left, 1.0 - 0.45 * left), ..default() }
        }
        BALL => {
            let t = from(0.44, 0.38);
            if t <= 0.0 {
                return gone;
            }
            // Down onto the R, and from there in a small hop to its place.
            const HIT: f32 = 0.45;
            let (x, y) = if t < HIT {
                let t = t / HIT;
                (-150.0 + 115.0 * t, -190.0 + 172.0 * t * t)
            } else {
                let t = (t - HIT) / (1.0 - HIT);
                (-35.0 * (1.0 - t), -18.0 * (1.0 - t) - 4.0 * 34.0 * t * (1.0 - t))
            };
            let flat = 0.35 * (1.0 - (t - HIT).abs() / 0.09).max(0.0);
            UiTransform { translation: Val2::px(x, y), scale: Vec2::new(1.0 + flat, 1.0 - flat), ..default() }
        }
        PIECES => {
            let t = from(0.7, 0.2);
            if t <= 0.0 {
                return gone;
            }
            let left = (1.0 - t).powi(3);
            UiTransform { translation: Val2::px(700.0 * left, -61.0 * left), scale: Vec2::new(1.0 + 0.5 * left, 1.0), ..default() }
        }
        letter => {
            let start = (letter - 1) as f32 * 0.065;
            let t = from(start, 0.12);
            if t <= 0.0 {
                return gone;
            }
            // Down onto the page, and a little too far.
            let after = from(start + 0.12, 0.12);
            let left = 1.0 - t * t;
            let deep = 0.09 * (after * std::f32::consts::PI).sin();
            UiTransform { translation: Val2::px(60.0 * left, -90.0 * left), scale: Vec2::splat(1.0 + 1.1 * left - deep), ..default() }
        }
    }
}

#[cfg(test)]
mod tests {
    /// A change to the file that this or Python can't read would only show as a letter that is missing.
    #[test]
    fn every_piece_is_there() {
        let drawing = super::read(super::DRAWING);
        assert_eq!(drawing.pieces.len(), super::PIECES);
        assert!(drawing.pieces.iter().all(|p| !p.is_empty() && p.iter().all(|p| p.edges.len() > 2)));
    }
}
