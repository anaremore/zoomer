//! Keys and buttons drawn into what the game says, instead of their names.
//!
//! Such a text is still a single string. Where there is something to press it has a mark: how that looks, and its
//! name. `binds::Names` makes them, and `Names::press` has only the name. The menus draw the marks in every text of
//! theirs, see `menu::ui`, and everything else has `Marked` for it. A `Text` can't draw them.

mod rehearsal;

#[cfg(test)]
use std::borrow::Cow;

use bevy::{
    prelude::*,
    text::{FontSize, LineBreak},
};

use crate::{
    Effects,
    clips::Told,
    hud::{ACCENT, CREAM, DIM},
    menu::{INK, ui::Fonts},
    settings::Settings,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Right,
    Down,
    Left,
}
use Way::*;

/// How something to press looks. What has no letters of its own gets its name written on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Key,
    Arrow(Way),
    /// All four arrow keys.
    Arrows,
    Mouse,
    RightMouse,
    LeftMouse,
    Green,
    Red,
    Blue,
    Yellow,
    Cross,
    Circle,
    Square,
    Triangle,
    /// Any other button, and pedals.
    Button,
    LeftShoulder,
    RightShoulder,
    Trigger,
    DPad(Way),
    /// A stick, pushed one way, or pressed.
    Stick,
    Tilt(Way),
    Click,
    /// Two windows and three lines, as on the buttons in the middle.
    View,
    Lines,
    Plus,
    Minus,
    LeftPaddle,
    RightPaddle,
    /// The red dial of a wheel, turned, or pressed.
    DialLeft,
    DialRight,
    DialPress,
}

/// Their numbers in the marks.
const LOOKS: [Look; 40] = {
    use Look::*;
    [
        Key, Arrow(Up), Arrow(Right), Arrow(Down), Arrow(Left), Arrows, Mouse, RightMouse, Green, Red, Blue, Yellow, Cross,
        Circle, Square, Triangle, Button, LeftShoulder, RightShoulder, Trigger, DPad(Up), DPad(Right), DPad(Down),
        DPad(Left), Stick, Tilt(Up), Tilt(Right), Tilt(Down), Tilt(Left), Click, View, Lines, Plus, Minus, LeftPaddle,
        RightPaddle, DialLeft, DialRight, DialPress, LeftMouse,
    ]
};

// From the part of Unicode that is for private use.
const BEGINS: char = '\u{F8F0}';
const ENDS: char = '\u{F8F1}';
const FIRST: u32 = 0xF800;

/// A mark for a text.
pub fn mark(look: Look, name: &str) -> String {
    let at = LOOKS.iter().position(|l| *l == look).expect("every look is in the list");
    let look = char::from_u32(FIRST + at as u32).expect("these are characters");
    format!("{BEGINS}{look}{name}{ENDS}")
}

/// A key that never changes.
pub fn key(name: &str) -> String {
    mark(Look::Key, name)
}

pub fn has_marks(text: &str) -> bool {
    text.contains(BEGINS)
}

#[derive(Debug, PartialEq)]
enum Piece<'a> {
    Words(&'a str),
    Press(Look, &'a str),
}

/// Takes a text apart. Players write some of what is shown, so anything may be in it.
fn pieces(mut text: &str) -> Vec<Piece<'_>> {
    let mut all = Vec::new();
    while let Some((before, rest)) = text.split_once(BEGINS) {
        if !before.is_empty() {
            all.push(Piece::Words(before));
        }
        let look = rest.chars().next().and_then(|c| LOOKS.get((c as u32).checked_sub(FIRST)? as usize).map(|l| (*l, c.len_utf8())));
        text = match look.and_then(|(look, long)| Some((look, rest[long..].split_once(ENDS)?))) {
            Some((look, (name, after))) if !name.contains([BEGINS, '\n']) => {
                all.push(Piece::Press(look, name));
                after
            }
            _ => rest,
        };
    }
    if !text.is_empty() {
        all.push(Piece::Words(text));
    }
    all
}

/// The same with names, for the tests.
#[cfg(test)]
pub fn plain(text: &str) -> Cow<'_, str> {
    if !has_marks(text) {
        return text.into();
    }
    pieces(text).into_iter().map(|p| match p { Piece::Words(t) | Piece::Press(_, t) => t }).collect::<String>().into()
}

/// How the words between look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub size: f32,
    pub heavy: bool,
    pub color: Color,
    pub shadow: f32,
    pub center: bool,
    /// Goes on in the next line where there is no more room.
    pub wrap: bool,
}

/// A text with marks, for whatever isn't built with `menu::ui`. It draws itself again when it changes.
#[derive(Component)]
#[require(Node)]
pub struct Marked {
    pub text: String,
    pub style: Style,
    /// Waits for somebody to do it, so that now and then the key goes down by itself.
    pub waits: bool,
}

impl Marked {
    pub fn new(text: impl Into<String>, style: Style) -> Self {
        Self { text: text.into(), style, waits: false }
    }
}

/// The only thing in a `Marked` without marks, whose numbers may change all the time.
#[derive(Component)]
struct Plain;

/// Goes down now and then. The distance in pixels, or none for what gets a little smaller instead.
#[derive(Component)]
struct Taps(Option<f32>);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (draw, tap).chain().after(Told));
    rehearsal::plugin(app);
}

fn draw(
    mut commands: Commands,
    fonts: Res<Fonts>,
    mut marked: Query<(Entity, &Marked, &mut Node, Option<&Children>), Changed<Marked>>,
    mut plain: Query<&mut Text, With<Plain>>,
) {
    for (entity, marked, mut node, kids) in &mut marked {
        let simple = !has_marks(&marked.text);
        if simple
            && let Some([only]) = kids.map(|k| &**k)
            && let Ok(mut text) = plain.get_mut(*only)
        {
            text.0.clone_from(&marked.text);
            continue;
        }
        commands.entity(entity).despawn_children();
        if simple {
            commands.spawn((ChildOf(entity), Plain, words(&marked.text, &marked.style, &fonts)));
        } else {
            node.flex_direction = FlexDirection::Column;
            node.align_items = if marked.style.center { AlignItems::Center } else { AlignItems::Start };
            lay(&mut commands, entity, &marked.text, &marked.style, &fonts, marked.waits);
        }
    }
}

fn tap(time: Res<Time<Real>>, settings: Res<Settings>, mut all: Query<(&Taps, &mut UiTransform)>) {
    const EVERY: f32 = 2.4;
    const TAKES: f32 = 0.3;
    let t = time.elapsed_secs() % EVERY / TAKES;
    let down = if t < 1.0 && settings.effects == Effects::Full { (t * std::f32::consts::PI).sin() } else { 0.0 };
    for (taps, mut place) in &mut all {
        place.set_if_neq(match taps.0 {
            Some(far) => UiTransform::from_translation(Val2::px(0.0, down * far)),
            None => UiTransform::from_scale(Vec2::splat(1.0 - 0.08 * down)),
        });
    }
}

// ----------------------------------------------------------------- Laying it out

fn words(text: &str, style: &Style, fonts: &Fonts) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font: if style.heavy { fonts.bold.clone() } else { fonts.medium.clone() }.into(),
            font_size: FontSize::Px(style.size),
            ..default()
        },
        TextColor(style.color),
        TextLayout {
            justify: if style.center { Justify::Center } else { Justify::Left },
            linebreak: if style.wrap { LineBreak::WordOrCharacter } else { LineBreak::NoWrap },
        },
        // Nothing is seen of one without an offset.
        TextShadow { offset: Vec2::splat(style.shadow), color: if style.shadow > 0.0 { INK } else { Color::NONE } },
    )
}

/// Puts a text with marks into a column, line by line.
pub fn lay(commands: &mut Commands, column: Entity, text: &str, style: &Style, fonts: &Fonts, waits: bool) {
    // As wide as in the font.
    let space = if style.heavy { 0.205 } else { 0.22 } * style.size;
    let several = text.contains('\n');
    for line in text.split('\n') {
        if !has_marks(line) {
            commands.spawn((ChildOf(column), words(line, style, fonts)));
            continue;
        }
        let row = Node {
            max_width: percent(100),
            // Keys are higher than letters, so they would touch those in the next line.
            margin: UiRect::vertical(px(if several { style.size * 0.06 } else { 0.0 })),
            align_items: AlignItems::Center,
            justify_content: if style.center { JustifyContent::Center } else { JustifyContent::Start },
            flex_wrap: if style.wrap { FlexWrap::Wrap } else { FlexWrap::NoWrap },
            ..default()
        };
        let row = commands.spawn((ChildOf(column), row)).id();
        let mut last: Option<Entity> = None;
        let mut gaps: Vec<(Entity, f32)> = Vec::new();
        let gap = |last: Option<Entity>, spaces: usize, gaps: &mut Vec<(Entity, f32)>| {
            if let Some(last) = last.filter(|_| spaces > 0) {
                gaps.push((last, spaces as f32 * space));
            }
        };
        for piece in pieces(line) {
            match piece {
                Piece::Press(look, name) => {
                    last = Some(Pen::new(commands, fonts, style.size).press(row, look, name, waits));
                }
                Piece::Words(text) => {
                    let inner = text.trim_matches(' ');
                    let spaces = text.len() - text.trim_start_matches(' ').len();
                    if let Some(last) = last.filter(|_| spaces > 0) {
                        // A little more room than between words.
                        gaps.push((last, spaces as f32 * space + 0.08 * style.size));
                    }
                    // A word at a time where lines may break.
                    let mut parts: Vec<(&str, usize)> = vec![(inner, 0)];
                    if style.wrap {
                        parts.clear();
                        for word in inner.split(' ') {
                            match parts.last_mut() {
                                Some(before) if word.is_empty() => before.1 += 1,
                                _ => parts.push((word, 1)),
                            }
                        }
                        if let Some(end) = parts.last_mut() {
                            end.1 = 0;
                        }
                    }
                    for (word, spaces) in parts.into_iter().filter(|p| !p.0.is_empty()) {
                        let id = commands.spawn((ChildOf(row), words(word, style, fonts))).id();
                        gap(Some(id), spaces, &mut gaps);
                        last = Some(id);
                    }
                    if !inner.is_empty() {
                        gap(last, text.len() - text.trim_end_matches(' ').len(), &mut gaps);
                    }
                }
            }
        }
        if style.wrap {
            // What is around it becomes as wide as the words, and then rounding can leave a hair too little for them. This
            // counts as two pixels there, and as nothing where lines break.
            commands.spawn((ChildOf(row), Node { width: px(2), min_width: px(0), flex_basis: px(0), ..default() }));
        }
        for (id, wide) in gaps {
            commands.entity(id).entry::<Node>().and_modify(move |mut node| node.margin.right = px(wide));
        }
    }
}

// ----------------------------------------------------------------- Drawing

/// The side of a key.
const SIDE: Color = Color::srgb(0.66, 0.56, 0.46);
/// Gamepads and wheels are dark, as most of them are.
const SHELL: Color = Color::srgb(0.20, 0.17, 0.30);
const GREEN: Color = Color::srgb(0.45, 0.80, 0.36);
const RED: Color = Color::srgb(0.95, 0.36, 0.32);
const BLUE: Color = Color::srgb(0.40, 0.67, 0.98);
const YELLOW: Color = Color::srgb(0.99, 0.80, 0.24);
const ROSE: Color = Color::srgb(0.98, 0.56, 0.78);
const DIAL: Color = Color::srgb(0.86, 0.17, 0.20);

struct Pen<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    font: Handle<Font>,
    /// How high it all is, in pixels. Everything else is a share of this.
    high: f32,
}

/// A part of a drawing: the middle, the size, and how round the corners are.
#[derive(Clone, Copy)]
struct Part {
    at: Vec2,
    size: Vec2,
    round: f32,
    turn: f32,
    fill: Color,
    /// Width and color.
    edge: (f32, Color),
}

fn part(x: f32, y: f32, wide: f32, high: f32) -> Part {
    Part { at: Vec2::new(x, y), size: Vec2::new(wide, high), round: 0.0, turn: 0.0, fill: Color::NONE, edge: (0.0, Color::NONE) }
}

fn disc(x: f32, y: f32, size: f32) -> Part {
    part(x, y, size, size).round(size / 2.0)
}

impl Part {
    fn round(self, round: f32) -> Self {
        Self { round, ..self }
    }
    /// Clockwise, in degrees.
    fn turn(self, turn: f32) -> Self {
        Self { turn, ..self }
    }
    fn fill(self, fill: Color) -> Self {
        Self { fill, ..self }
    }
    fn edge(self, wide: f32, color: Color) -> Self {
        Self { edge: (wide, color), ..self }
    }
}

impl<'a, 'w, 's> Pen<'a, 'w, 's> {
    fn new(commands: &'a mut Commands<'w, 's>, fonts: &Fonts, size: f32) -> Self {
        Self { commands, font: fonts.bold.clone(), high: (size * 1.35).round() }
    }

    fn px(&self, share: f32) -> Val {
        px(share * self.high)
    }

    fn draw(&mut self, parent: Entity, p: Part) -> Entity {
        let node = Node {
            position_type: PositionType::Absolute,
            left: self.px(p.at.x - p.size.x / 2.0),
            top: self.px(p.at.y - p.size.y / 2.0),
            width: self.px(p.size.x),
            height: self.px(p.size.y),
            border: UiRect::all(px(if p.edge.0 > 0.0 { (p.edge.0 * self.high).max(1.2) } else { 0.0 })),
            border_radius: BorderRadius::all(self.px(p.round)),
            ..default()
        };
        let turn = UiTransform::from_rotation(Rot2::degrees(p.turn));
        self.commands.spawn((ChildOf(parent), node, BackgroundColor(p.fill), BorderColor::all(p.edge.1), turn)).id()
    }

    fn letters(&mut self, parent: Entity, text: &str, size: f32, color: Color) {
        let font = TextFont { font: self.font.clone().into(), font_size: FontSize::Px(size * self.high), ..default() };
        self.commands.spawn((ChildOf(parent), Text::new(text), font, TextColor(color), TextLayout::no_wrap()));
    }

    /// Letters in the middle of a place of their own.
    fn letter_at(&mut self, parent: Entity, at: Vec2, text: &str, size: f32, color: Color) {
        let place = self.draw(parent, part(at.x, at.y, 1.0, 1.0));
        self.commands.entity(place).entry::<Node>().and_modify(|mut n| (n.align_items, n.justify_content) = (AlignItems::Center, JustifyContent::Center));
        self.letters(place, text, size, color);
    }

    /// Room for something, as wide as what is in it but no less than this.
    fn room(&mut self, row: Entity, wide: f32, padding: f32) -> Entity {
        let node = Node {
            height: px(self.high),
            min_width: self.px(wide),
            flex_shrink: 0.0,
            padding: UiRect::horizontal(self.px(padding)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        self.commands.spawn((ChildOf(row), node, UiTransform::default())).id()
    }

    /// The whole of a button, behind what is on it. The cream edge shows it on a dark road, the dark face on a
    /// bright one.
    fn shell(&mut self, room: Entity, corners: [f32; 2], inset: f32, fill: Color, edge: Color) {
        let [left, right] = corners.map(|c| self.px(c));
        let below = self.px(corners[0].min(corners[1]));
        let node = Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: self.px(inset),
            bottom: self.px(inset),
            border: UiRect::all(px((0.06 * self.high).max(1.2))),
            border_radius: BorderRadius::new(left, right, below, below),
            ..default()
        };
        self.commands.spawn((ChildOf(room), node, BackgroundColor(fill), BorderColor::all(edge)));
    }

    /// An arrow in a square of this size. With `onto` it points at a line.
    fn arrow(&mut self, parent: Entity, at: Vec2, size: f32, way: Way, color: Color, onto: bool) {
        let turn = match way { Up => 0.0, Right => 90.0, Down => 180.0, Left => 270.0 };
        let all = self.draw(parent, part(at.x, at.y, size, size).turn(turn));
        let (middle, thick) = (size / 2.0, size * 0.2);
        let down = if onto { size * 0.12 } else { 0.0 };
        self.draw(all, part(middle, middle + down + size * 0.04, thick, size * 0.84).round(thick / 2.0).fill(color));
        // Two arms that meet at its tip.
        let long = size * 0.52;
        for side in [-1.0, 1.0] {
            let (x, y) = (middle + side * long * 0.31, down + size * 0.09 + long * 0.31);
            self.draw(all, part(x, y, long, thick).round(thick / 2.0).turn(45.0 * side).fill(color));
        }
        if onto {
            self.draw(all, part(middle, size * 0.02, size * 0.9, thick).round(thick / 2.0).fill(color));
        }
    }

    fn press(&mut self, row: Entity, look: Look, name: &str, waits: bool) -> Entity {
        let text = written(look, name);
        let edge = (0.06 * self.high).max(1.2) / self.high;
        let middle = Vec2::splat(0.5);
        let wide = match look {
            Look::Key => match name {
                "Space" => 2.6,
                "Enter" => 1.9,
                _ if text.chars().count() > 1 => 1.35,
                _ => 1.0,
            },
            Look::Arrows => 1.5,
            Look::Mouse | Look::RightMouse | Look::LeftMouse => 0.72,
            Look::LeftShoulder | Look::RightShoulder => 1.45,
            Look::Trigger => 1.15,
            Look::Tilt(_) | Look::Click | Look::DialLeft | Look::DialRight | Look::DialPress => 1.6,
            Look::LeftPaddle | Look::RightPaddle => 1.3,
            _ => 1.0,
        };
        let long = text.chars().count() > 1;
        let padding = match look {
            Look::Key | Look::Arrow(_) => 0.0,
            Look::Button | Look::LeftShoulder | Look::RightShoulder | Look::Trigger if long => 0.28,
            _ => 0.0,
        };
        let room = self.room(row, wide, padding);
        let mut taps = (room, None);
        match look {
            Look::Key | Look::Arrow(_) => {
                self.shell(room, [0.2; 2], 0.0, SIDE, INK);
                let node = Node {
                    height: self.px(0.86),
                    min_width: self.px(wide),
                    margin: UiRect::bottom(self.px(0.14)),
                    padding: UiRect::horizontal(self.px(if long { 0.26 } else { 0.0 })),
                    border: UiRect::all(self.px(edge)),
                    border_radius: BorderRadius::all(self.px(0.2)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                let face = (ChildOf(room), node, BackgroundColor(CREAM), BorderColor::all(INK), UiTransform::default());
                let face = self.commands.spawn(face).id();
                match look {
                    // From inside its border.
                    Look::Arrow(way) => self.arrow(face, Vec2::new(0.5 - edge, 0.43 - edge), 0.5, way, INK, false),
                    // Small signs need more, and some are only at the top of their line.
                    _ if text.starts_with(['`', '\'', '^', '\u{B4}', '"']) => {
                        self.letters(face, text, 1.0, INK);
                        self.commands.entity(face).entry::<Node>().and_modify(|mut n| n.align_items = AlignItems::Start);
                    }
                    _ if text.starts_with([',', '.', ';', '-', '=']) => self.letters(face, text, 0.85, INK),
                    _ => self.letters(face, text, if long { 0.57 } else { 0.68 }, INK),
                }
                taps = (face, Some(self.high * 0.08));
            }
            Look::Arrows => {
                for (x, y, way) in [(0.75, 0.26, Up), (0.26, 0.74, Left), (0.75, 0.74, Down), (1.24, 0.74, Right)] {
                    self.draw(room, part(x, y, 0.49, 0.49).round(0.12).fill(CREAM).edge(0.04, INK));
                    self.arrow(room, Vec2::new(x, y), 0.27, way, INK, false);
                }
            }
            Look::Mouse | Look::RightMouse | Look::LeftMouse => {
                self.shell(room, [0.34; 2], 0.0, CREAM, INK);
                if look == Look::RightMouse {
                    let node = Node { position_type: PositionType::Absolute, right: self.px(edge), top: self.px(edge), width: self.px(0.36 - edge), height: self.px(0.42), border_radius: BorderRadius::top_right(self.px(0.28)), ..default() };
                    self.commands.spawn((ChildOf(room), node, BackgroundColor(ACCENT)));
                } else if look == Look::LeftMouse {
                    let node = Node { position_type: PositionType::Absolute, left: self.px(edge), top: self.px(edge), width: self.px(0.36 - edge), height: self.px(0.42), border_radius: BorderRadius::top_left(self.px(0.28)), ..default() };
                    self.commands.spawn((ChildOf(room), node, BackgroundColor(ACCENT)));
                }
                self.draw(room, part(0.36, 0.24, edge, 0.42).fill(INK));
                self.draw(room, part(0.36, 0.45, 0.66, edge).fill(INK));
            }
            Look::Green | Look::Red | Look::Blue | Look::Yellow => {
                let fill = match look { Look::Green => GREEN, Look::Red => RED, Look::Blue => BLUE, _ => YELLOW };
                self.shell(room, [0.5; 2], 0.0, fill, INK);
                self.letters(room, text, 0.72, INK);
            }
            Look::Cross | Look::Circle | Look::Square | Look::Triangle => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                let thick = 0.105;
                match look {
                    Look::Cross => for turn in [45.0, -45.0] {
                        self.draw(room, part(0.5, 0.5, 0.6, thick).round(0.03).turn(turn).fill(BLUE));
                    },
                    Look::Circle => _ = self.draw(room, disc(0.5, 0.5, 0.54).edge(thick, RED)),
                    Look::Square => _ = self.draw(room, part(0.5, 0.5, 0.46, 0.46).round(0.02).edge(thick, ROSE)),
                    // Three sides around its middle.
                    _ => for turn in [0.0, 120.0, 240.0_f32] {
                        let (sin, cos) = turn.to_radians().sin_cos();
                        let far = 0.155;
                        self.draw(room, part(0.5 - sin * far, 0.53 + cos * far, 0.59, thick).round(thick / 2.0).turn(turn).fill(GREEN));
                    },
                }
            }
            Look::Button => {
                self.shell(room, [0.5; 2], if long { 0.04 } else { 0.0 }, SHELL, CREAM);
                self.letters(room, text, if long { 0.55 } else { 0.66 }, CREAM);
            }
            Look::LeftShoulder | Look::RightShoulder => {
                let corners = if look == Look::LeftShoulder { [0.46, 0.16] } else { [0.16, 0.46] };
                self.shell(room, corners, 0.08, SHELL, CREAM);
                self.letters(room, text, 0.6, CREAM);
            }
            Look::Trigger => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                // Its lower end is wide.
                let node = Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: self.px(0.45),
                    bottom: px(0),
                    border: UiRect { left: self.px(edge), right: self.px(edge), bottom: self.px(edge), top: px(0) },
                    border_radius: BorderRadius::bottom(self.px(0.12)),
                    ..default()
                };
                self.commands.spawn((ChildOf(room), node, BackgroundColor(SHELL), BorderColor::all(CREAM)));
                self.letters(room, text, 0.6, CREAM);
            }
            Look::DPad(way) => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                let (thick, dark) = (0.24, DIM.mix(&SHELL, 0.45));
                self.draw(room, part(0.5, 0.5, 0.72, thick).round(0.05).fill(dark));
                self.draw(room, part(0.5, 0.5, thick, 0.72).round(0.05).fill(dark));
                let to = middle + toward(way) * 0.23;
                self.draw(room, part(to.x, to.y, 0.27, 0.27).round(0.05).fill(ACCENT));
            }
            Look::Stick | Look::Tilt(_) | Look::Click => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                let lean = if let Look::Tilt(way) = look { toward(way) * 0.06 } else { Vec2::ZERO };
                let at = middle + lean;
                self.draw(room, disc(at.x, at.y, 0.66).fill(CREAM));
                self.letter_at(room, at, text, 0.52, INK);
                let beside = Vec2::new(1.17, 0.5);
                match look {
                    Look::Tilt(way) => self.arrow(room, beside, 0.5, way, ACCENT, false),
                    Look::Click => self.arrow(room, beside, 0.5, Down, ACCENT, true),
                    _ => {}
                }
            }
            Look::View => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                self.draw(room, part(0.42, 0.42, 0.34, 0.3).round(0.03).edge(0.07, CREAM));
                self.draw(room, part(0.57, 0.57, 0.34, 0.3).round(0.03).fill(SHELL).edge(0.07, CREAM));
            }
            Look::Lines => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                for y in [0.34, 0.5, 0.66] {
                    self.draw(room, part(0.5, y, 0.46, 0.08).round(0.03).fill(CREAM));
                }
            }
            Look::Plus | Look::Minus => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                self.draw(room, part(0.5, 0.5, 0.52, 0.13).round(0.04).fill(CREAM));
                if look == Look::Plus {
                    self.draw(room, part(0.5, 0.5, 0.13, 0.52).round(0.04).fill(CREAM));
                }
            }
            Look::LeftPaddle | Look::RightPaddle => {
                // The rim of the wheel, and what is behind it.
                self.shell(room, [0.24; 2], 0.0, SHELL, CREAM);
                let side = if look == Look::LeftPaddle { -1.0 } else { 1.0 };
                let x = 0.65 - side * 0.16;
                self.draw(room, disc(x, 0.5, 0.66).edge(0.09, DIM));
                self.draw(room, part(x, 0.5, 0.5, 0.09).fill(DIM));
                self.draw(room, part(0.65 + side * 0.38, 0.5, 0.17, 0.6).round(0.07).turn(side * 8.0).fill(ACCENT));
            }
            Look::DialLeft | Look::DialRight | Look::DialPress => {
                self.shell(room, [0.5; 2], 0.0, SHELL, CREAM);
                self.draw(room, disc(0.5, 0.5, 0.7).fill(DIAL));
                self.draw(room, disc(0.5, 0.5, 0.32).edge(0.06, CREAM));
                let beside = Vec2::new(1.17, 0.5);
                match look {
                    Look::DialLeft => self.arrow(room, beside, 0.5, Left, ACCENT, false),
                    Look::DialRight => self.arrow(room, beside, 0.5, Right, ACCENT, false),
                    Look::DialPress => self.arrow(room, beside, 0.5, Down, ACCENT, true),
                    _ => {}
                }
            }
        }
        if waits {
            self.commands.entity(taps.0).insert(Taps(taps.1));
        }
        room
    }
}

fn toward(way: Way) -> Vec2 {
    match way {
        Up => Vec2::NEG_Y,
        Right => Vec2::X,
        Down => Vec2::Y,
        Left => Vec2::NEG_X,
    }
}

/// What is on it, which is shorter than its name for some.
fn written(look: Look, name: &str) -> &str {
    match look {
        Look::Stick | Look::Tilt(_) | Look::Click => if name.starts_with('R') { "R" } else { "L" },
        Look::Trigger if name == "Left trigger" => "LT",
        Look::Trigger if name == "Right trigger" => "RT",
        Look::Button => name.strip_prefix("Button ").unwrap_or(name),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_come_apart_again() {
        for look in LOOKS {
            let text = format!("Hold {}  to go", mark(look, "Name"));
            assert_eq!(pieces(&text), [Piece::Words("Hold "), Piece::Press(look, "Name"), Piece::Words("  to go")]);
            assert_eq!(plain(&text), "Hold Name  to go");
        }
        // Players can write anything into a chat.
        let c = mark(Look::Key, "C");
        for odd in [&c[..c.len() - 3], &c[..3], &format!("{BEGINS}x{ENDS}"), &format!("{BEGINS}{c}"), "\u{F8F0}\u{F8FF}\u{F8F1}"] {
            pieces(odd);
            assert!(!has_marks(&plain(odd)), "{odd:?}");
        }
    }
}
