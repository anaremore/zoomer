//! A tiny way to describe menus as plain data. A page is rebuilt whenever its
//! description changes, so nothing on screen can drift from the game's state.

use std::collections::{BTreeMap, BTreeSet};

use bevy::{prelude::*, text::{FontSize, LineBreak}};

use super::Id;
use crate::{prompts, hud::{ACCENT, CREAM, DIM, EMPTY, PANEL, PINK}, results::Act};

/// Text and marks on top of the amber highlight.
pub const INK: Color = Color::srgb(0.14, 0.11, 0.23);

/// What the mouse and the live display need to find again on screen.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// Can be focused and chosen.
    Item(Id),
    /// Clicking here steps the item by this much instead of choosing it.
    Arrow(Id, i32),
    /// The bar of a slider, or the box of a field.
    Track(Id),
    /// What is typed in a field, from this letter on. Clicking it puts the caret there.
    Letters(Id, usize),
    Live(Live),
    /// Can be clicked while the game goes on. The numbers are up to whoever draws them.
    Button(u8),
}

/// Parts that change every frame, updated in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Live {
    Steer,
    Gas,
    Brake,
    Buttons,
    Caret,
    /// How loud the microphone is.
    Voice,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    text: String,
    pub size: f32,
    heavy: bool,
    color: Color,
    shadow: f32,
    wrap: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct El {
    pub node: Node,
    pub fill: Color,
    pub edge: Color,
    pub words: Option<Words>,
    pub spot: Option<Spot>,
    /// Moves by itself at the end of a round.
    pub act: Option<Act>,
    /// Shows the car on its turntable.
    pub car: bool,
    /// Shows what is tried on in the shop.
    pub goods: bool,
    /// Shows the film of the course.
    pub film: bool,
    /// Shows the driver on their stage.
    pub driver: bool,
    /// Shows a still picture of this course.
    pub course: Option<sim::Road>,
    /// Shows what this silly rule is like.
    pub rule: Option<protocol::Rule>,
    /// Shows the podium of Party Night.
    pub podium: bool,
    /// Shows the name of the game.
    pub logo: bool,
    /// Shows a small car in this color: one that somebody has won.
    pub won: Option<Color>,
    /// Shows the wheel to mix a color on: all of the disc, or only its rim.
    pub wheel: Option<bool>,
    /// Turned by so many degrees.
    pub turn: f32,
    pub kids: Vec<El>,
}

impl El {
    pub fn new(node: Node) -> Self {
        Self { node, fill: Color::NONE, edge: Color::NONE, words: None, spot: None, act: None, car: false, goods: false, film: false, driver: false, course: None, rule: None, podium: false, logo: false, won: None, wheel: None, turn: 0.0, kids: vec![] }
    }

    pub fn fill(mut self, color: Color) -> Self {
        self.fill = color;
        self
    }

    pub fn edge(mut self, color: Color) -> Self {
        self.edge = color;
        self
    }

    pub fn spot(mut self, spot: Spot) -> Self {
        self.spot = Some(spot);
        self
    }

    pub fn kids(mut self, kids: impl IntoIterator<Item = El>) -> Self {
        self.kids.extend(kids);
        self
    }

    /// Lets text run over several lines, no wider than this.
    pub fn wrap(mut self, width: f32) -> Self {
        self.node.max_width = px(width);
        if let Some(words) = &mut self.words {
            words.wrap = true;
        }
        self
    }

    pub fn shadow(mut self, offset: f32) -> Self {
        if let Some(words) = &mut self.words {
            words.shadow = offset;
        }
        self
    }

    /// Every item that can be focused, in reading order.
    pub fn items(&self, found: &mut Vec<Id>) {
        if let Some(Spot::Item(id)) = self.spot {
            found.push(id);
        }
        self.kids.iter().for_each(|k| k.items(found));
    }

    pub fn any(&self, is: fn(&El) -> bool) -> bool {
        is(self) || self.kids.iter().any(|k| k.any(is))
    }

    #[cfg(test)]
    pub fn all_text(&self) -> String {
        let own = self.words.as_ref().map_or(String::new(), |w| format!("{}|", prompts::plain(&w.text)));
        self.kids.iter().fold(own, |all, k| all + &k.all_text())
    }

    /// Whether nothing but what is written differs, so that `rewrite` is enough. Keys and buttons are drawn again.
    pub fn is_like(&self, other: &El) -> bool {
        let bare = |el: &El| {
            let words = el.words.as_ref().map(|w| (w.size, w.heavy, w.color, w.shadow, w.wrap));
            (words, el.fill, el.edge, el.spot, el.act, (el.car, el.goods, el.film, el.driver, el.course, el.rule, el.podium, el.logo, el.won, el.wheel, el.turn))
        };
        let marked = |el: &El| el.words.as_ref().is_some_and(|w| prompts::has_marks(&w.text));
        bare(self) == bare(other)
            && (self.words == other.words || !marked(self) && !marked(other))
            && self.node == other.node
            && self.kids.len() == other.kids.len()
            && self.kids.iter().zip(&other.kids).all(|(a, b)| a.is_like(b))
    }

    /// Changes only the words that differ from `old`, which is on the screen as `at`.
    /// Whether everything was found there.
    pub fn rewrite(&self, old: &El, at: Entity, kids: &Query<&Children>, texts: &mut Query<&mut Text>) -> bool {
        if let (Some(new), Some(old)) = (&self.words, &old.words)
            && new.text != old.text
        {
            let Ok(mut text) = texts.get_mut(at) else { return false };
            text.0.clone_from(&new.text);
        }
        if self.kids.is_empty() {
            return true;
        }
        let Ok(there) = kids.get(at) else { return false };
        there.len() == self.kids.len()
            && self.kids.iter().zip(&old.kids).zip(there).all(|((new, old), at)| new.rewrite(old, *at, kids, texts))
    }

    /// All letters in it, by how large and how heavy they are.
    pub fn letters(&self, all: &mut BTreeMap<(u32, bool), BTreeSet<char>>) {
        if let Some(w) = &self.words {
            all.entry((w.size.to_bits(), w.heavy)).or_default().extend(w.text.chars());
        }
        self.kids.iter().for_each(|kid| kid.letters(all));
    }

    /// No letters are smaller than `least`.
    pub fn spawn(&self, commands: &mut Commands, fonts: &Fonts, parent: Option<Entity>, least: f32) -> Entity {
        let marked = self.words.as_ref().filter(|w| prompts::has_marks(&w.text));
        let mut node = self.node.clone();
        if marked.is_some() {
            node.flex_direction = FlexDirection::Column;
        }
        let mut e = commands.spawn((node, BackgroundColor(self.fill), BorderColor::all(self.edge)));
        if let Some(parent) = parent {
            e.insert(ChildOf(parent));
        }
        if let Some(spot) = self.spot {
            e.insert(spot);
        }
        if let Some(act) = self.act {
            // Out of sight until `results` has put it in its place.
            e.insert((act, UiTransform::default(), Visibility::Hidden));
        }
        if self.turn != 0.0 {
            e.insert(UiTransform { rotation: Rot2::degrees(self.turn), ..default() });
        }
        if self.car {
            e.insert(ImageNode::new(fonts.car.clone()));
        }
        if self.goods {
            e.insert(ImageNode::new(fonts.goods.clone()));
        }
        if self.film {
            e.insert(ImageNode::new(fonts.film.clone()));
        }
        if self.driver {
            e.insert(ImageNode::new(fonts.driver.clone()));
        }
        if let Some(color) = self.won {
            e.insert(ImageNode { color, ..ImageNode::new(fonts.won.clone()) });
        }
        if let Some(disc) = self.wheel {
            e.insert(ImageNode::new(fonts.wheels[usize::from(disc)].clone()));
        }
        if self.podium {
            e.insert(ImageNode::new(fonts.podium.clone()));
        }
        if let Some(road) = self.course {
            e.insert(ImageNode::new(fonts.courses[road as usize].clone()));
        }
        if let Some(rule) = self.rule {
            e.insert(ImageNode::new(fonts.rules[rule as usize].clone()));
        }
        if let Some(w) = self.words.as_ref().filter(|_| marked.is_none()) {
            e.insert((
                Text::new(w.text.clone()),
                TextFont {
                    font: if w.heavy { fonts.bold.clone() } else { fonts.medium.clone() }.into(),
                    font_size: FontSize::Px(w.size.max(least)),
                    ..default()
                },
                TextColor(w.color),
            ));
            // A single word can be too long as well, such as a name.
            e.insert(if w.wrap { TextLayout::linebreak(LineBreak::WordOrCharacter) } else { TextLayout::no_wrap() });
            if w.shadow > 0.0 {
                e.insert(TextShadow { offset: Vec2::splat(w.shadow), color: INK });
            }
        }
        let id = e.id();
        if let Some(w) = marked {
            let style = prompts::Style { size: w.size.max(least), heavy: w.heavy, color: w.color, shadow: w.shadow, center: false, wrap: w.wrap };
            prompts::lay(commands, id, &w.text, &style, fonts, false);
        }
        if self.logo {
            fonts.logo.spawn(commands, id);
        }
        for kid in &self.kids {
            kid.spawn(commands, fonts, Some(id), least);
        }
        id
    }
}

#[derive(Resource)]
pub struct Fonts {
    pub bold: Handle<Font>,
    pub medium: Handle<Font>,
    /// The picture of the car being chosen.
    pub car: Handle<Image>,
    pub goods: Handle<Image>,
    /// The film of the course being chosen.
    pub film: Handle<Image>,
    pub driver: Handle<Image>,
    pub podium: Handle<Image>,
    /// See `drawn::won`.
    pub won: Handle<Image>,
    /// The rim and the disc, see `dial`.
    pub wheels: [Handle<Image>; 2],
    /// By `Road::index`.
    pub courses: [Handle<Image>; sim::Road::EVERY.len() + 6],
    pub rules: [Handle<Image>; protocol::Rule::EVERY.len()],
    pub logo: crate::logo::Logo,
}

// ----------------------------------------------------------------- Pieces

fn words(text: impl Into<String>, size: f32, heavy: bool, color: Color) -> El {
    let mut el = El::new(Node { flex_shrink: 0.0, ..default() });
    let text = text.into();
    el.words = Some(Words { text, size, heavy, color, shadow: 0.0, wrap: false });
    el
}

pub fn bold(text: impl Into<String>, size: f32, color: Color) -> El {
    words(text, size, true, color)
}

pub fn medium(text: impl Into<String>, size: f32, color: Color) -> El {
    words(text, size, false, color)
}

pub fn line(gap: f32) -> El {
    El::new(Node { align_items: AlignItems::Center, column_gap: px(gap), ..default() })
}

pub fn column(gap: f32) -> El {
    El::new(Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() })
}

/// Pushes what follows to the right.
pub fn spring() -> El {
    El::new(Node { flex_grow: 1.0, ..default() })
}

pub fn space(height: f32) -> El {
    El::new(Node { height: px(height), flex_shrink: 0.0, ..default() })
}

pub fn dot(size: f32, color: Color) -> El {
    El::new(Node {
        width: px(size),
        height: px(size),
        flex_shrink: 0.0,
        border_radius: BorderRadius::MAX,
        ..default()
    })
    .fill(color)
}

/// The parts of a small microphone, 18 wide and 26 high, and whether each is filled
/// or only has a border.
pub fn microphone() -> [(Node, bool); 3] {
    let part = |left: f32, top: f32, width: f32, height: f32| Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    };
    let cup = Node {
        border: UiRect::new(px(2.5), px(2.5), px(0), px(2.5)),
        border_radius: BorderRadius::bottom(px(9)),
        ..part(0.0, 9.0, 18.0, 12.0)
    };
    [
        (Node { border_radius: BorderRadius::MAX, ..part(4.5, 0.0, 9.0, 16.0) }, true),
        (cup, false),
        (part(7.75, 21.0, 2.5, 5.0), true),
    ]
}

/// Somebody is talking.
pub fn talking(color: Color) -> El {
    El::new(Node { width: px(18), height: px(26), flex_shrink: 0.0, ..default() }).kids(
        microphone().map(|(node, full)| {
            let part = El::new(node);
            if full { part.fill(color) } else { part.edge(color) }
        }),
    )
}

/// Three bars that say how good a connection is, 22 wide and 20 high, the lowest first.
pub fn signal_bars() -> [Node; 3] {
    [0u8, 1, 2].map(|i| {
        let height = 8.0 + 6.0 * f32::from(i);
        Node { position_type: PositionType::Absolute, left: px(8.0 * f32::from(i)), top: px(20.0 - height), width: px(6), height: px(height), ..default() }
    })
}

/// Bars that aren't filled stay there as a shadow, so that one sees out of how many it is. Their number says it all.
pub fn signal_ink(bar: usize, full: usize, color: Color) -> Color {
    if bar < full { color } else { color.with_alpha(0.28) }
}

/// How good somebody's connection is.
pub fn signal_icon(full: usize, color: Color) -> El {
    let bars = signal_bars().into_iter().enumerate();
    El::new(Node { width: px(22), height: px(20), flex_shrink: 0.0, ..default() }).kids(bars.map(|(i, bar)| El::new(bar).fill(signal_ink(i, full, color))))
}

/// The dark panel with an amber left edge used all over the game.
pub fn panel(width: f32) -> El {
    El::new(Node {
        flex_direction: FlexDirection::Column,
        width: px(width),
        padding: UiRect::new(px(14), px(20), px(16), px(16)),
        border: UiRect::left(px(6)),
        row_gap: px(4),
        ..default()
    })
    // More solid than on the road, because there is more to read.
    .fill(PANEL.with_alpha(0.975))
    .edge(ACCENT)
}

/// What is typed in a field that has focus, with the caret in it and `after` letters behind that. About `fits` letters
/// have room: of a longer text the part around the caret shows.
pub fn typed(id: Id, text: &str, after: usize, size: f32, fits: usize) -> (JustifyContent, [El; 3]) {
    let count = text.chars().count();
    let after = after.min(count);
    let before: String = text.chars().take(count - after).collect();
    let to_end = count > fits && count - after > fits / 5;
    let rest = text.chars().skip(count - after).take(if to_end { fits * 4 / 5 } else { after }).collect::<String>();
    // It takes no room, so that no letter moves when it does.
    let (left, right) = if after == 0 { (1, -4) } else { (-1, -2) };
    let margin = UiRect { left: px(left), right: px(right), ..default() };
    let caret = El::new(Node { width: px(3), height: px(28), margin, flex_shrink: 0.0, ..default() });
    (if to_end { JustifyContent::End } else { JustifyContent::Start }, [
        bold(before, size, CREAM).spot(Spot::Letters(id, 0)),
        caret.fill(PINK).spot(Spot::Live(Live::Caret)),
        bold(rest, size, CREAM).spot(Spot::Letters(id, count - after)),
    ])
}

/// Builds rows that know whether they have focus, and how many letters are behind the caret.
#[derive(Clone, Copy)]
pub struct Rows(pub Option<Id>, pub usize);

impl Rows {
    pub fn focused(self, id: Id) -> bool {
        self.0 == Some(id)
    }

    /// Text color for something inside this row.
    pub fn ink(self, id: Id, normal: Color) -> Color {
        if self.focused(id) { INK } else { normal }
    }

    pub fn row(self, id: Id, height: f32) -> El {
        El::new(Node {
            width: percent(100),
            height: px(height),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(16), px(0)),
            align_items: AlignItems::Center,
            column_gap: px(16),
            ..default()
        })
        .fill(if self.focused(id) { ACCENT } else { Color::NONE })
        .spot(Spot::Item(id))
    }

    /// Something to choose, in large type.
    pub fn button(self, id: Id, text: &str, size: f32) -> El {
        self.row(id, size * 1.5).kids([bold(text, size, self.ink(id, CREAM))])
    }

    /// The same place in the layout, but it can't be chosen yet.
    pub fn waiting(self, text: &str, size: f32) -> El {
        El::new(Node {
            height: px(size * 1.5),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(16), px(0)),
            align_items: AlignItems::Center,
            ..default()
        })
        .kids([bold(text, size, DIM)])
    }

    pub fn setting(self, id: Id, label: &str, control: impl IntoIterator<Item = El>) -> El {
        self.row(id, 54.0)
            .kids([medium(label, 27.0, self.ink(id, CREAM)), spring()])
            .kids(control)
    }

    /// `‹ value ›`, stepped with left and right.
    pub fn choice(self, id: Id, label: &str, value: &str) -> El {
        self.stepper(id, label, [bold(value, 27.0, self.ink(id, CREAM))])
    }

    /// The same with anything between the arrows.
    pub fn stepper(self, id: Id, label: &str, value: impl IntoIterator<Item = El>) -> El {
        self.wide_stepper(id, label, 190.0, value)
    }

    /// With room for long values, so the arrows stay where they are.
    pub fn wide_stepper(self, id: Id, label: &str, width: f32, value: impl IntoIterator<Item = El>) -> El {
        let arrow = |text, step| {
            El::new(Node {
                width: px(44),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .spot(Spot::Arrow(id, step))
            .kids([bold(text, 34.0, self.ink(id, ACCENT))])
        };
        let middle = El::new(Node {
            min_width: px(width),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(12),
            ..default()
        })
        .kids(value);
        self.setting(id, label, [arrow("‹", -1), middle, arrow("›", 1)])
    }

    /// `share` is how full the bar is, 0..1.
    pub fn slider(self, id: Id, label: &str, share: f32, value: &str) -> El {
        let share = percent(share.clamp(0.0, 1.0) * 100.0);
        // Taller than it looks, so it is easy to grab.
        let track = El::new(Node {
            width: px(300),
            height: px(44),
            align_items: AlignItems::Center,
            ..default()
        })
        .spot(Spot::Track(id))
        .kids([
            El::new(Node { width: percent(100), height: px(12), ..default() })
                .fill(if self.focused(id) { INK.with_alpha(0.3) } else { EMPTY })
                .kids([El::new(Node { width: share, height: percent(100), ..default() })
                    .fill(self.ink(id, ACCENT))]),
            El::new(Node {
                position_type: PositionType::Absolute,
                left: share,
                top: px(8),
                margin: UiRect::left(px(-5)),
                width: px(10),
                height: px(28),
                ..default()
            })
            .fill(self.ink(id, CREAM)),
        ]);
        let value = El::new(Node {
            width: px(130),
            justify_content: JustifyContent::End,
            ..default()
        })
        .kids([bold(value, 27.0, self.ink(id, CREAM))]);
        self.setting(id, label, [track, value])
    }

    /// Type straight into it while it has focus.
    pub fn field(self, id: Id, label: &str, text: &str, hint: &str, width: f32) -> El {
        let (side, shown) = if self.focused(id) {
            let (side, shown) = typed(id, text, self.1, 25.0, (width / 14.0) as usize);
            (side, shown.to_vec())
        } else if text.is_empty() {
            (JustifyContent::Start, vec![medium(hint, 25.0, DIM)])
        } else {
            (JustifyContent::Start, vec![bold(text, 25.0, CREAM).spot(Spot::Letters(id, 0))])
        };
        let inside = El::new(Node {
            width: px(width),
            height: px(42),
            padding: UiRect::axes(px(12), px(0)),
            align_items: AlignItems::Center,
            justify_content: side,
            overflow: Overflow::clip(),
            ..default()
        })
        .fill(if self.focused(id) { INK } else { EMPTY })
        .spot(Spot::Track(id))
        .kids(shown);
        self.setting(id, label, [inside])
    }
}
