//! The words that come up while driving: what somebody just did, what it was worth, and what went
//! wrong. `Game::say` and `Game::tell` put them on the `Board`, and this draws them.
//!
//! They look like the title of the game: cream letters on a block of ink, so they can be read before
//! snow, night and fog alike. What it was worth stands on a plate in the color of that kind of feat.
//!
//! The newest is up in the sky, where the road and the ball are not. Those before it shrink and move
//! above it. The same feat again adds to the one that is there.
//!
//! Each is one picture, painted on another thread. After that, only one small sheet moves.

use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use sim::Phase;

use crate::{Game, art::Rgb, clips::Told, finale::thousands, lettering::FONT, menu::Menu, scene::Draw, settings::Settings};

static MEDIUM: LazyLock<FontRef<'static>> = LazyLock::new(|| {
    FontRef::try_from_slice(include_bytes!("fonts/Kanit-MediumItalic.ttf")).expect("the font is built in")
});

/// What it is about, which is told by its color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Drift,
    Air,
    Wall,
    Cut,
    Stunt,
    /// The ball, and strokes.
    Golf,
    Trouble,
    News,
}

impl Kind {
    fn accent(self) -> Rgb {
        match self {
            Kind::Drift => 0xFF3D95,
            Kind::Air => 0x4CC3F2,
            Kind::Wall => 0x2FCDB0,
            Kind::Cut => 0xAB86FF,
            Kind::Stunt => 0xB9DB3E,
            Kind::Golf => 0xF5B82E,
            // Not red, which is for tail lights.
            Kind::Trouble => 0xF0793A,
            Kind::News => 0xB3A3B8,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Callout {
    kind: Kind,
    title: String,
    /// In smaller letters under it.
    low: String,
    points: f32,
    /// Stands on the plate if there are no points.
    prize: &'static str,
    /// How long the feat took.
    took: f32,
    lasts: f32,
}

impl Callout {
    /// The second line of `text`, if there is one, is the small one.
    pub fn new(kind: Kind, text: impl Into<String>, lasts: f32) -> Self {
        let text = text.into();
        let (title, low) = text.split_once('\n').unwrap_or((&text, ""));
        Self { kind, title: title.to_uppercase(), low: low.into(), points: 0.0, prize: "", took: 0.0, lasts }
    }

    pub fn worth(self, points: f32) -> Self {
        Self { points, ..self }
    }

    pub fn wins(self, prize: &'static str) -> Self {
        Self { prize, ..self }
    }

    pub fn took(self, seconds: f32) -> Self {
        Self { took: seconds, ..self }
    }

    /// 0 to 2. Whatever takes a stroke off is as big as it gets.
    fn grade(&self) -> usize {
        match self.points {
            _ if !self.prize.is_empty() => 2,
            400.0.. => 2,
            150.0.. => 1,
            _ => 0,
        }
    }
}

/// One that is up.
#[derive(Debug)]
struct Up {
    what: Callout,
    id: u32,
    /// How often in a row.
    times: u32,
    age: f32,
    left: f32,
    /// Seconds since something was added to it.
    added: f32,
    /// Belongs to the score of Cut Up. See `Board::feed`.
    fed: bool,
}

/// Everything that is up, the newest last.
#[derive(Default, Debug)]
pub struct Board {
    all: Vec<Up>,
    next: u32,
}

const MOST: usize = 3;
const LEAVES: f32 = 0.16;

impl Board {
    pub fn push(&mut self, what: Callout) {
        let same = |up: &Up| up.what.kind == what.kind && up.what.title == what.title && !up.fed;
        if let Some(i) = self.all.iter().position(same) {
            let mut up = self.all.remove(i);
            let sum = up.what.points > 0.0 && what.points > 0.0;
            if sum {
                (up.what.points, up.what.took) = (up.what.points + what.points, up.what.took + what.took);
                up.times += 1;
            } else {
                up.what = what.clone();
            }
            (up.left, up.added) = (what.lasts, 0.0);
            self.all.push(up);
            return;
        }
        // The latest news is all that matters of them.
        self.all.retain(|up| !up.fed && (up.what.kind != Kind::News || what.kind != Kind::News));
        self.add(what, false);
    }

    /// The one line under the score of Cut Up. All that comes while it is up is added up there, under the last name.
    pub fn feed(&mut self, what: Callout) {
        if let Some(up) = self.all.iter_mut().find(|up| up.fed && up.what.points > 0.0 && what.points > 0.0) {
            let points = up.what.points + what.points;
            (up.left, up.added) = (what.lasts, 0.0);
            up.what = what.worth(points);
            return;
        }
        self.all.clear();
        self.add(what, true);
    }

    /// What the feed says, if it is worth points.
    pub fn fed(&self) -> Option<&str> {
        self.all.iter().find(|up| up.fed && up.what.points > 0.0).map(|up| &*up.what.title)
    }

    fn add(&mut self, what: Callout, fed: bool) {
        self.next = self.next.wrapping_add(1);
        self.all.push(Up { id: self.next, times: 1, age: 0.0, left: what.lasts, added: 1.0, fed, what });
        if self.all.len() > MOST {
            self.all.remove(0);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        for up in &mut self.all {
            (up.age, up.added, up.left) = (up.age + dt, up.added + dt, up.left - dt);
        }
        self.all.retain(|up| up.left > 0.0);
    }

    /// Whether there is something in the place of the big words of the HUD.
    pub fn is_up(&self) -> bool {
        self.all.iter().any(|up| !up.fed)
    }

    /// In Cut Up only its own line counts.
    pub fn only_fed(&mut self) {
        self.all.retain(|up| up.fed);
    }

    pub fn clear(&mut self) {
        self.all.clear();
    }
}

// ----------------------------------------------------------------- On the page

/// Holds all of them. Its top edge is where the newest begins.
#[derive(Component)]
struct Place;

/// The big words of the HUD. What goes below them has to stay below these pictures too.
#[derive(Component)]
pub struct Under;

/// One of the sheets, and which picture is on it.
#[derive(Component, Default)]
struct Sheet {
    id: Option<u32>,
    look: Option<Look>,
    painting: Option<(Look, Task<Picture>)>,
    /// In pixels of the page.
    size: Vec2,
    /// Height of its middle and how large it is, on the way to where it belongs.
    at: Option<Vec2>,
}

/// Everything that a picture depends on.
#[derive(Clone, PartialEq)]
struct Look {
    kind: Kind,
    title: String,
    plate: String,
    low: String,
    grade: usize,
    /// Dots for each pixel of the page.
    fine: f32,
    size: f32,
}

impl Look {
    /// Small print is only for the newest: the others are too small for it.
    fn of(up: &Up, fine: f32, newest: bool) -> Self {
        let it = &up.what;
        let plate = if it.points >= 1.0 { format!("+{}", thousands(it.points.round() as u32)) } else { it.prize.into() };
        let mut low = Vec::new();
        if up.times > 1 {
            low.push(format!("{} in a row", up.times));
        }
        if it.took > 0.0 {
            low.push(format!("{:.1} seconds", it.took));
        }
        if !it.low.is_empty() {
            low.push(it.low.clone());
        }
        let grade = it.grade();
        let size = match it.kind {
            // Under the big number, which it must not outshine.
            _ if up.fed => 0.6,
            Kind::News => 0.8,
            _ => [0.92, 1.06, 1.24][grade],
        };
        Self { kind: it.kind, title: it.title.clone(), plate, low: if newest { low.join("   ") } else { String::new() }, grade, fine, size }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(Draw).in_set(Told));
}

pub fn spawn(commands: &mut Commands, parent: Entity) {
    let place = Node { position_type: PositionType::Absolute, width: percent(100), top: percent(19), ..default() };
    commands.spawn((ChildOf(parent), Place, place, Visibility::Hidden)).with_children(|all| {
        for _ in 0..MOST {
            let node = Node { position_type: PositionType::Absolute, left: percent(50), ..default() };
            all.spawn((Sheet::default(), node, ImageNode::default(), UiTransform::default(), Visibility::Hidden));
        }
    });
}

/// How tall the ones before the newest are, and how far apart.
const ROW: (f32, f32) = (46.0, 48.0);

fn show(
    time: Res<Time<Real>>,
    (game, menu, settings): (Res<Game>, Res<Menu>, Res<Settings>),
    card: Res<crate::card::Up>,
    mut images: ResMut<Assets<Image>>,
    place: Single<(&mut Visibility, &mut Node, &ComputedNode), With<Place>>,
    mut under: Single<&mut Node, (With<Under>, Without<Place>, Without<Sheet>)>,
    mut sheets: Query<(&mut Sheet, &mut Node, &mut ImageNode, &mut UiTransform, &mut Visibility), Without<Place>>,
) {
    let mut low = 0.0_f32;
    let (mut seen, mut node, page) = place.into_inner();
    let w = &game.world;
    let on = !menu.open && !game.paused && !card.0 && w.phase == Phase::Playing && game.wreck.is_none() && !game.film.is_rolling();
    seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    let up = &game.callouts.all;
    // Under the multiplier.
    let top = if w.is_cut_up() { px(158) } else { percent(19) };
    if node.top != top {
        node.top = top;
    }
    let fine = 1.0 / page.inverse_scale_factor().max(0.01);
    let moves = settings.effects.strength() >= 1.0;
    let dt = time.delta_secs().min(0.05);
    // The board of Getaway hangs lower than the strip with the ball.
    let rows = if w.chase.is_some() || w.tug.is_some() { 1 } else { 2 };

    for (mut sheet, _, mut image, _, mut seen) in &mut sheets {
        if sheet.id.is_some_and(|id| !up.iter().any(|up| up.id == id)) {
            *sheet = default();
            // Lets go of the picture.
            *image = default();
            seen.set_if_neq(Visibility::Hidden);
        }
    }
    for (back, up) in up.iter().rev().enumerate() {
        let mine = sheets.iter().position(|s| s.0.id == Some(up.id)).or_else(|| sheets.iter().position(|s| s.0.id.is_none()));
        let Some((mut sheet, mut node, mut image, mut turn, mut seen)) = mine.and_then(|i| sheets.iter_mut().nth(i)) else { continue };
        sheet.id = Some(up.id);
        if let Some((look, task)) = &mut sheet.painting
            && let Some(picture) = block_on(poll_once(task))
        {
            let (look, size) = (look.clone(), picture.size.as_vec2() / look.fine);
            (sheet.look, sheet.size, sheet.painting) = (Some(look), size, None);
            image.image = images.add(picture.image());
            (node.width, node.height) = (px(size.x), px(size.y));
            node.margin = UiRect::new(px(-size.x / 2.0), px(0), px(-size.y / 2.0), px(0));
        }
        let look = Look::of(up, fine, back == 0);
        if sheet.painting.is_none() && sheet.look.as_ref() != Some(&look) {
            let wanted = look.clone();
            sheet.painting = Some((look, AsyncComputeTaskPool::get().spawn(async move { paint(&wanted) })));
        }
        if sheet.look.is_none() || back > rows {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        }
        seen.set_if_neq(Visibility::Inherited);
        if back == 0 && on && !up.fed {
            // It is turned a little, so one end hangs lower.
            low = sheet.size.y + sheet.size.x * 0.018;
        }
        let goal = match back {
            0 => Vec2::new(sheet.size.y / 2.0, 1.0),
            _ => Vec2::new(-ROW.0 / 2.0 - ROW.1 * (back - 1) as f32, (ROW.0 / sheet.size.y).min(1.0)),
        };
        let at = sheet.at.map_or(goal, |at| at.lerp(goal, 1.0 - (-dt * 20.0).exp()));
        sheet.at = Some(at);
        let (pose, clear) = pose(up, back, moves);
        turn.set_if_neq(UiTransform {
            translation: Val2::px(pose.x, at.x),
            scale: Vec2::splat(at.y * pose.y),
            rotation: Rot2::radians(pose.z),
        });
        let color = Color::WHITE.with_alpha(clear);
        if image.color != color {
            image.color = color;
        }
    }
    // With a height of 0 the words could be squeezed to nothing.
    let least = if low > 0.0 { px(low) } else { Val::Auto };
    if under.min_height != least {
        under.min_height = least;
    }
}

/// How far it is moved to the right, how much larger it is and how it is turned, and then how solid it is.
fn pose(up: &Up, back: usize, moves: bool) -> (Vec3, f32) {
    let solid = (up.age / 0.07).min(up.left / LEAVES).clamp(0.0, 1.0) * if back > 0 { 0.92 } else { 1.0 };
    let tilt = if up.fed || up.what.kind == Kind::News { 0.0 } else { -0.035 };
    if !moves {
        return (Vec3::new(0.0, 1.0, tilt), solid);
    }
    // Comes down on the page a little too hard, and settles.
    let hard = [0.35, 0.5, 0.85][up.what.grade()];
    let t = (up.age / 0.2).min(1.0);
    let past = 1.0 - (1.0 - t).powi(3) * (1.0 - 2.7 * t);
    let add = (1.0 - up.added / 0.18).clamp(0.0, 1.0);
    let gone = (1.0 - up.left / LEAVES).clamp(0.0, 1.0);
    let large = 1.0 + hard * (1.0 - past) + 0.16 * add * add;
    (Vec3::new(90.0 * gone * gone, large, tilt - 0.06 * hard * (1.0 - past)), solid)
}

// ----------------------------------------------------------------- The picture

struct Picture {
    size: UVec2,
    data: Vec<u8>,
}

impl Picture {
    fn image(self) -> Image {
        let size = Extent3d { width: self.size.x, height: self.size.y, depth_or_array_layers: 1 };
        Image::new(size, TextureDimension::D2, self.data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
    }
}

const INK: Rgb = 0x1B1430;
const CREAM: Rgb = 0xFAEBCF;
/// Everything here is in pixels of the page, for words of size 1.
///
/// Height of capitals: the title, what is on the plate, and what is below.
const CAPS: (f32, f32, f32) = (50.0, 38.0, 16.0);
/// Ink around everything, and how far the block reaches down and to the right.
const EDGE: f32 = 4.5;
const BLOCK: f32 = 5.0;
/// The bar under the title: how far below the letters, and how thick.
const BAR: (f32, f32) = (9.0, 7.0);
/// How far the letters lean, to the right for each step up.
const LEAN: f32 = 0.2;
/// Nothing is wider than this. The panels in the corners need the rest.
const WIDEST: f32 = 880.0;
/// Painted this much larger, for smooth edges.
const FINER: usize = 2;

type Tone = [f32; 3];

fn tone(color: Rgb) -> Tone {
    [16, 8, 0].map(|by| ((color >> by) & 255) as f32)
}

fn mix(a: Tone, b: Tone, t: f32) -> Tone {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A line of text: how large its font has to be for capitals that high, and how wide it gets.
fn measure(font: &FontRef, text: &str, caps: f32) -> (PxScale, f32) {
    let tall = font.outline(font.glyph_id('H')).map_or(1.0, |o| o.bounds.max.y.max(o.bounds.min.y));
    let scale = PxScale::from(caps * font.height_unscaled() / tall);
    let font = font.as_scaled(scale);
    let (mut x, mut last) = (0.0, None);
    for id in text.chars().map(|c| font.glyph_id(c)) {
        x += last.replace(id).map_or(0.0, |last| font.kern(last, id)) + font.h_advance(id);
    }
    (scale, x)
}

/// Something that leans like the letters: the left and right edge at the baseline, the top and the bottom.
#[derive(Clone, Copy)]
struct Slab {
    x: (f32, f32),
    y: (f32, f32),
}

impl Slab {
    /// How much of the dot around there it covers.
    fn covers(&self, x: f32, y: f32) -> f32 {
        let x = x + y * LEAN;
        let inside = (x - self.x.0).min(self.x.1 - x).min(y - self.y.0).min(self.y.1 - y);
        (inside + 0.5).clamp(0.0, 1.0)
    }

    fn scaled(self, by: f32) -> Self {
        Self { x: (self.x.0 * by, self.x.1 * by), y: (self.y.0 * by, self.y.1 * by) }
    }
}

struct Canvas {
    size: (usize, usize),
    /// Where the title begins on its baseline.
    from: Vec2,
}

impl Canvas {
    /// How much of each dot the text covers. It begins at `at`, seen from the title.
    fn write(&self, font: &FontRef, text: &str, scale: PxScale, at: Vec2) -> Vec<f32> {
        let mut dots = vec![0.0_f32; self.size.0 * self.size.1];
        let (sized, at) = (font.as_scaled(scale), at + self.from);
        let (mut x, mut last) = (at.x, None);
        for id in text.chars().map(|c| font.glyph_id(c)) {
            x += last.replace(id).map_or(0.0, |last| sized.kern(last, id));
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(x, at.y));
            if let Some(glyph) = font.outline_glyph(glyph) {
                let from = glyph.px_bounds().min;
                glyph.draw(|gx, gy, cover| {
                    let (gx, gy) = (gx as i32 + from.x as i32, gy as i32 + from.y as i32);
                    if (0..self.size.0 as i32).contains(&gx) && (0..self.size.1 as i32).contains(&gy) {
                        let dot = &mut dots[gy as usize * self.size.0 + gx as usize];
                        *dot = dot.max(cover);
                    }
                });
            }
            x += sized.h_advance(id);
        }
        dots
    }

    /// Every dot that the slab touches, with its place from the title and how much of it is covered.
    fn each(&self, slab: Slab, mut then: impl FnMut(usize, f32, f32, f32)) {
        let inside = |n: f32, most: usize| (n.max(0.0) as usize).min(most);
        for y in inside(slab.y.0 + self.from.y - 1.0, self.size.1)..inside(slab.y.1 + self.from.y + 2.0, self.size.1) {
            let up = y as f32 + 0.5 - self.from.y;
            let lean = self.from.x - up * LEAN;
            for x in inside(slab.x.0 + lean - 1.0, self.size.0)..inside(slab.x.1 + lean + 2.0, self.size.0) {
                let along = x as f32 + 0.5 - self.from.x;
                let much = slab.covers(along, up);
                if much > 0.0 {
                    then(y * self.size.0 + x, along, up, much);
                }
            }
        }
    }
}

/// How far each dot is from the nearest that is `on`, after Felzenszwalb and Huttenlocher.
fn distances(on: &[bool], (wide, tall): (usize, usize)) -> Vec<f32> {
    const FAR: f32 = 1e9;
    let mut all: Vec<f32> = on.iter().map(|on| if *on { 0.0 } else { FAR }).collect();
    let most = wide.max(tall);
    let (mut line, mut tops, mut ends) = (vec![0.0; most], vec![0_usize; most], vec![0.0_f32; most + 1]);
    let mut pass = |all: &mut [f32], from: usize, step: usize, n: usize| {
        for i in 0..n {
            line[i] = all[from + i * step];
        }
        let meet = |line: &[f32], p: usize, q: usize| {
            ((line[q] + (q * q) as f32) - (line[p] + (p * p) as f32)) / (2 * (q - p)) as f32
        };
        let mut k = 0;
        (tops[0], ends[0], ends[1]) = (0, -FAR, FAR);
        for q in 1..n {
            let mut s = meet(&line, tops[k], q);
            while k > 0 && s <= ends[k] {
                k -= 1;
                s = meet(&line, tops[k], q);
            }
            // The first may be hidden too.
            if s > ends[k] {
                k += 1;
            }
            (tops[k], ends[k + 1]) = (q, FAR);
            if k > 0 {
                ends[k] = s;
            }
        }
        let mut k = 0;
        for i in 0..n {
            while ends[k + 1] < i as f32 {
                k += 1;
            }
            let off = i as f32 - tops[k] as f32;
            all[from + i * step] = off * off + line[tops[k]];
        }
    };
    for x in 0..wide {
        pass(&mut all, x, wide, tall);
    }
    for y in 0..tall {
        pass(&mut all, y * wide, 1, wide);
    }
    all.iter_mut().for_each(|d| *d = d.sqrt());
    all
}

fn paint(look: &Look) -> Picture {
    let (_, long) = measure(&FONT, &look.title, CAPS.0);
    let (_, worth) = measure(&FONT, &look.plate, CAPS.1);
    let (_, below) = measure(&MEDIUM, &look.low, CAPS.2);
    let plated = !look.plate.is_empty();
    let foot = BAR.0 + BAR.1;

    // From left to right. All of it is seen from where the title begins on its baseline.
    let mut slabs: Vec<Slab> = Vec::new();
    let mut end = long + 6.0;
    let mut plate = None;
    if plated {
        let from = long + 14.0;
        end = from + worth + 34.0;
        plate = Some(Slab { x: (from, end), y: (-CAPS.0 - 2.0, foot) });
        slabs.extend(plate);
        // Cut off it.
        for i in 0..look.grade {
            let wide = [9.0, 5.0][i];
            slabs.push(Slab { x: (end + 7.0, end + 7.0 + wide), y: (-CAPS.0 - 2.0, foot) });
            end += 7.0 + wide;
        }
    }
    slabs.push(Slab { x: (-4.0, long + if plated { 20.0 } else { 6.0 }), y: (BAR.0, foot) });
    let mut start = -4.0_f32;
    if look.grade == 2 {
        // Behind it, as after something fast.
        for (y, wide, high) in [(-42.0, 40.0, 7.0), (-24.0, 78.0, 9.0), (-6.0, 52.0, 7.0)] {
            slabs.push(Slab { x: (-14.0 - wide, -14.0), y: (y - high / 2.0, y + high / 2.0) });
            start = start.min(-14.0 - wide);
        }
    }
    // In ink only.
    let under = (!look.low.is_empty()).then_some(Slab { x: (2.0, 2.0 + below + 24.0), y: (foot, foot + CAPS.2 + 14.0) });
    if let Some(under) = under {
        end = end.max(under.x.1);
    }
    // Or bits of sky show between the feet of the letters, and before the plate.
    let mut gaps = vec![Slab { x: (4.0, long - 6.0), y: (-CAPS.0 * 0.4, foot) }];
    gaps.extend(plated.then_some(Slab { x: (long - 20.0, long + 18.0), y: (-CAPS.0 * 0.62, foot) }));
    let bottom = under.map_or(foot, |u| u.y.1);
    // With a clear dot around it, however small it gets.
    let (top, room) = (-CAPS.0 - 2.0, EDGE + BLOCK + 2.0 / look.fine.min(1.0));
    // What leans reaches further right at the top, and further left at the bottom.
    let (left, right) = (start - bottom * LEAN - room, end - top * LEAN + room);

    let size = look.size * (WIDEST / ((right - left) * look.size)).min(1.0);
    let by = look.fine * size * FINER as f32;
    let round = |n: f32| (n.ceil() as usize).next_multiple_of(FINER).max(FINER);
    let canvas = Canvas {
        size: (round((right - left) * by), round((bottom - top + 2.0 * room) * by)),
        from: Vec2::new(-left * by, (room - top) * by),
    };
    let write = |font: &FontRef, text: &str, caps: f32, at: Vec2| canvas.write(font, text, measure(font, text, caps * by).0, at * by);
    let title = write(&FONT, &look.title, CAPS.0, Vec2::ZERO);
    let slabs: Vec<Slab> = slabs.into_iter().map(|s| s.scaled(by)).collect();
    let (plate, under) = (plate.map(|p| p.scaled(by)), under.map(|u| u.scaled(by)));
    let gaps = gaps.into_iter().map(|g| g.scaled(by));

    // All that is solid, then the block behind it, and ink around that.
    let (wide, tall) = canvas.size;
    let deep = (BLOCK * by) as u32;
    let mut behind: Vec<u32> = title.iter().map(|much| if *much > 0.5 { 0 } else { u32::MAX }).collect();
    for slab in slabs.iter().copied().chain(under).chain(gaps) {
        canvas.each(slab, |i, _, _, much| {
            if much > 0.5 {
                behind[i] = 0;
            }
        });
    }
    for i in wide + 1..wide * tall {
        if i % wide > 0 {
            behind[i] = behind[i].min(behind[i - wide - 1].saturating_add(1));
        }
    }
    let solid: Vec<bool> = behind.iter().map(|n| *n <= deep).collect();
    let far = distances(&solid, canvas.size);
    let edge = EDGE * by;

    let (ink, cream, accent) = (tone(INK), tone(CREAM), tone(look.kind.accent()));
    let mut picture = vec![ink; wide * tall];
    for slab in &slabs {
        canvas.each(*slab, |i, _, _, much| picture[i] = mix(picture[i], accent, much));
    }
    let letters = |picture: &mut [Tone], words: &[f32], color: Tone| {
        for (dot, much) in picture.iter_mut().zip(words).filter(|(_, much)| **much > 0.0) {
            *dot = mix(*dot, color, *much);
        }
    };
    if let Some(plate) = plate {
        // Printed dots, larger towards the lower right.
        let (dark, step) = (mix(accent, ink, 0.24), 5.6 * by);
        canvas.each(plate, |i, x, y, much| {
            let (u, v) = ((x + y) / step, (x - y) / step);
            let off = Vec2::new(u - u.round(), v - v.round()).length() * step * std::f32::consts::FRAC_1_SQRT_2;
            let along = ((x - plate.x.0) / (plate.x.1 - plate.x.0) + (y - plate.y.0) / (plate.y.1 - plate.y.0)) / 2.0;
            let dot = (along - 0.45).max(0.0) * 0.8 * step;
            if dot > 0.5 {
                picture[i] = mix(picture[i], dark, (dot - off + 0.5).clamp(0.0, 1.0) * much);
            }
        });
        let words = write(&FONT, &look.plate, CAPS.1, Vec2::new(long + 28.0, (foot - 2.0 - CAPS.0 + CAPS.1) / 2.0));
        letters(&mut picture, &words, ink);
    }
    // The lower part of the letters is in the shade, as if they were cut out.
    let shade = mix(cream, accent, if look.kind == Kind::News { 0.25 } else { 0.38 });
    let from = ((canvas.from.y - CAPS.0 * 0.36 * by) as usize).min(tall) * wide;
    letters(&mut picture[..from], &title[..from], cream);
    letters(&mut picture[from..], &title[from..], shade);
    if under.is_some() {
        let words = write(&MEDIUM, &look.low, CAPS.2, Vec2::new(14.0 - (foot + 8.0 + CAPS.2) * LEAN + 2.0, foot + 7.0 + CAPS.2));
        letters(&mut picture, &words, cream);
    }

    // Down to its size.
    let size = UVec2::new((wide / FINER) as u32, (tall / FINER) as u32);
    let mut data = Vec::with_capacity((size.x * size.y * 4) as usize);
    let share = 1.0 / (FINER * FINER) as f32;
    for y in 0..tall / FINER {
        for x in 0..wide / FINER {
            let (mut color, mut solid) = ([0.0; 3], 0.0);
            for i in 0..FINER * FINER {
                let dot = (y * FINER + i / FINER) * wide + x * FINER + i % FINER;
                color = std::array::from_fn(|c| color[c] + picture[dot][c] * share);
                solid += (edge - far[dot] + 0.5).clamp(0.0, 1.0) * share;
            }
            data.extend([color[0], color[1], color[2], solid * 255.0].map(|c| c.round() as u8));
        }
    }
    Picture { size, data }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_feat_adds_up_and_others_make_room() {
        let mut board = Board::default();
        let drift = |points| Callout::new(Kind::Drift, "Drift", 1.2).worth(points).took(1.5);
        board.push(drift(100.0));
        board.tick(0.5);
        board.push(Callout::new(Kind::Wall, "Wall pass", 1.2).worth(60.0));
        board.push(drift(320.0));
        let up = board.all.last().unwrap();
        assert_eq!((board.all.len(), up.what.points, up.what.took, up.times, up.left), (2, 420.0, 3.0, 2, 1.2));
        assert_eq!(up.what.grade(), 2);
        for i in 0..9 {
            board.push(Callout::new(Kind::Trouble, format!("Trouble {i}"), 1.0));
        }
        assert_eq!(board.all.len(), MOST);
        board.push(Callout::new(Kind::News, "One", 1.0));
        board.push(Callout::new(Kind::News, "Two", 1.0));
        assert_eq!(board.all.iter().filter(|up| up.what.kind == Kind::News).count(), 1);
        board.tick(1.1);
        assert!(!board.is_up());
    }

    /// Whatever it says, it stays between the panels, and nothing is cut off at its edges.
    #[test]
    fn pictures_have_room_for_all_of_it() {
        let words = ["AIR", "THROUGH THE DOOR", "SOMETHING THAT GOES ON FOR A LOT LONGER THAN ANYBODY CAN READ"];
        for (title, grade, fine) in words.into_iter().flat_map(|w| [(w, 0, 0.3), (w, 2, 1.0), (w, 1, 1.6)]) {
            let look = Look {
                kind: Kind::Air,
                title: title.into(),
                plate: "+12,345".into(),
                low: "12 in a row   10.0 seconds".into(),
                grade,
                fine,
                size: 1.24,
            };
            let Picture { size, data } = paint(&look);
            assert!(size.x as f32 <= WIDEST * fine + 2.0, "{title}: {size}");
            let clear = |x: u32, y: u32| data[((y * size.x + x) * 4 + 3) as usize] == 0;
            assert!((0..size.x).all(|x| clear(x, 0) && clear(x, size.y - 1)), "{title}");
            assert!((0..size.y).all(|y| clear(0, y) && clear(size.x - 1, y)), "{title}");
        }
    }
}
