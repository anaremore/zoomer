//! One small strip on the road for when a connection gets bad, one's own or another player's. As long as all is well
//! there is nothing. The bars beside every name are in the lobby: see `menu::pages`.

use bevy::{prelude::*, text::FontSize};
use protocol::Signal;

use crate::{
    chat::player_color,
    clips::Told,
    hud::{CREAM, HelpPanel, PANEL, PINK},
    menu::{pages::shorten, signal_bars, signal_ink},
    net::{Session, Status},
    scene::Draw,
};

/// It stays for at least this long, in seconds, so that nothing flashes.
const STAYS: f32 = 3.0;

/// The most urgent one is first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Trouble {
    Reconnecting,
    Weak,
    TheyAreLost,
    TheyAreWeak,
}

/// What is wrong, with whom if it isn't oneself, and with how many more.
#[derive(Clone, PartialEq)]
struct Weak {
    trouble: Trouble,
    /// Name and color.
    who: Option<(String, u8)>,
    more: usize,
}

impl Weak {
    fn words(&self) -> String {
        let words = match self.trouble {
            Trouble::Reconnecting => "Reconnecting",
            Trouble::Weak => "Your connection is weak",
            Trouble::TheyAreLost => "lost the connection",
            Trouble::TheyAreWeak => "weak connection",
        };
        if self.more > 0 { format!("{words}  +{}", self.more) } else { words.into() }
    }

    fn bars(&self) -> usize {
        usize::from(matches!(self.trouble, Trouble::Weak | Trouble::TheyAreWeak))
    }
}

/// What the strip says, and for how long it has.
#[derive(Resource, Default)]
pub struct Warning {
    now: Option<Weak>,
    age: f32,
    hidden: bool,
}

impl Warning {
    /// It has the place of the line about Party Night then.
    pub fn is_up(&self) -> bool {
        self.now.is_some() && !self.hidden
    }

    /// Something worse is said at once, and everything else once this has been read.
    fn follow(&mut self, new: Option<Weak>, dt: f32) {
        self.age += dt;
        let worse = new.as_ref().is_some_and(|n| self.now.as_ref().is_none_or(|o| n.trouble < o.trouble));
        if self.now != new && (worse || self.age >= STAYS) {
            (self.now, self.age) = (new, 0.0);
        }
    }
}

/// The one thing to say about the connections in this match, if any.
fn trouble(session: &Session) -> Option<Weak> {
    let room = session.room.as_ref()?;
    let own = |trouble| Some(Weak { trouble, who: None, more: 0 });
    let poor = |id: u8| match session.signal(id) {
        Some(Signal::Poor { tens }) => Some(tens),
        _ => None,
    };
    if session.reconnecting {
        return own(Trouble::Reconnecting);
    } else if session.silent || poor(room.you).is_some() {
        return own(Trouble::Weak);
    }
    // Whoever is done or only looks on holds up nobody.
    let others = room.players.iter().filter(|p| p.id != room.you && p.playing && !p.bot && p.result.is_none());
    let mut all: Vec<_> = others.filter_map(|p| if p.connected { Some((poor(p.id)?, p)) } else { Some((u8::MAX, p)) }).collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    let (_, worst) = all.first()?;
    let trouble = if worst.connected { Trouble::TheyAreWeak } else { Trouble::TheyAreLost };
    Some(Weak { trouble, who: Some((shorten(&worst.name, 12), worst.color)), more: all.len() - 1 })
}

#[derive(Component)]
pub(crate) struct Strip;
#[derive(Component)]
pub(crate) struct Bar(usize);
#[derive(Component)]
pub(crate) struct Name;
#[derive(Component)]
pub(crate) struct Words;

pub fn plugin(app: &mut App) {
    app.init_resource::<Warning>().add_systems(Update, show.after(Draw).in_set(Told));
}

/// Where Party Night has its line: below the panel of the hole, and above what the others say.
pub fn spawn(commands: &mut Commands, parent: Entity, bold: Handle<Font>, medium: Handle<Font>) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(28),
        top: px(149),
        padding: UiRect::axes(px(12), px(1)),
        column_gap: px(10),
        align_items: AlignItems::Center,
        ..default()
    };
    let font = |font: Handle<Font>| TextFont { font: font.into(), font_size: FontSize::Px(20.0), ..default() };
    commands.spawn((ChildOf(parent), Strip, node, BackgroundColor(PANEL), Visibility::Hidden)).with_children(|strip| {
        strip.spawn(Node { width: px(22), height: px(20), flex_shrink: 0.0, ..default() }).with_children(|icon| {
            signal_bars().into_iter().enumerate().for_each(|(i, bar)| _ = icon.spawn((Bar(i), bar, BackgroundColor(PINK))));
        });
        strip.spawn((Name, Text::new(""), font(bold), TextColor(CREAM), TextLayout::no_wrap(), Node { display: Display::None, ..default() }));
        strip.spawn((Words, Text::new(""), font(medium), TextColor(CREAM), TextLayout::no_wrap()));
    });
}

pub(crate) fn show(
    session: Res<Session>,
    time: Res<Time<Real>>,
    mut warning: ResMut<Warning>,
    helps: Query<&InheritedVisibility, With<HelpPanel>>,
    mut strip: Single<&mut Visibility, With<Strip>>,
    mut bars: Query<(&Bar, &mut BackgroundColor)>,
    name: Single<(&mut Text, &mut TextColor, &mut Node), With<Name>>,
    mut words: Single<&mut Text, (With<Words>, Without<Name>)>,
) {
    if session.status != Status::Playing || session.alone || session.watching {
        *warning = Warning::default();
    } else {
        warning.follow(trouble(&session), time.delta_secs());
    }
    // The list of all buttons may be this high.
    warning.hidden = helps.iter().any(|h| h.get());
    strip.set_if_neq(if warning.is_up() { Visibility::Inherited } else { Visibility::Hidden });
    let Some(weak) = &warning.now else { return };
    for (bar, mut color) in &mut bars {
        color.set_if_neq(BackgroundColor(signal_ink(bar.0, weak.bars(), PINK)));
    }
    let (mut text, mut color, mut node) = name.into_inner();
    let display = if weak.who.is_some() { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if let Some((who, print)) = &weak.who {
        if text.0 != *who {
            text.0.clone_from(who);
        }
        color.set_if_neq(TextColor(player_color(*print)));
    }
    let new = weak.words();
    if words.0 != new {
        words.0 = new;
    }
}
