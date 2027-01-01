//! Talking to the others. The microphone is only open while voice is switched on
//! and there is somebody to hear it, or its settings are being changed. It never is
//! while another program is in front.

pub mod line;
pub mod lips;
pub mod mic;

use std::{
    collections::HashMap,
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
    time::{Duration, Instant},
};

use bevy::{platform::cell::SyncCell, prelude::*, text::FontSize};

use crate::{
    Game,
    audio::{self, Ears, VoiceEffects, who_hears},
    chat::{Chat, player_color},
    emotes::Emotes,
    hud::{ACCENT, CREAM, PANEL},
    binds::{Action, DEVICES},
    input::{Controls, Device},
    menu::{Menu, microphone},
    people::parts,
    net::{MAX_PLAYERS, Online, Player, Session, Status},
    settings::Settings,
};
use protocol::Hear;
use line::{Heard, Line, Mouth, Place};
use mic::{Mic, Shared, Source};

/// Somebody is shown as talking for this long after we heard them.
const LINGERS: Duration = Duration::from_millis(250);
/// In place of a microphone's id: only listen.
pub const NO_MIC: &str = "none";

/// How loud one other player is, for as long as the game runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuned {
    pub volume: f32,
    pub muted: bool,
}

impl Default for Tuned {
    fn default() -> Self {
        Self { volume: 1.0, muted: false }
    }
}

#[derive(Resource, Default)]
pub struct Voice {
    shared: Arc<Shared>,
    mouth: Arc<Mouth>,
    heard: Heard,
    lips: Arc<lips::Lips>,
    /// What is shown of them, by player.
    shown: HashMap<u8, lips::Shown>,
    line: Option<Line>,
    mic: Option<Mic>,
    /// By room and player.
    tuned: HashMap<u8, Tuned>,
    room: String,
    /// Those whom the player has blocked, by their number in the room.
    pub silenced: Vec<u8>,
    /// Those who are muted for good, by their number in the room as well.
    pub muted: Vec<u8>,
    /// Names of what is plugged in, once somebody wants to choose.
    pub microphones: Vec<(String, String)>,
    pub speakers: Vec<(String, String)>,
    looking: Option<SyncCell<mpsc::Receiver<[Vec<(String, String)>; 2]>>>,
    looked: bool,
    /// Automated run: no real devices.
    pretend: bool,
}

impl Voice {
    /// Whether this player is saying something, muted or not. Nothing is known of those
    /// who are blocked.
    pub fn is_talking(&self, id: u8) -> bool {
        !self.silenced.contains(&id) && self.heard.lock().unwrap().iter().any(|h| h.0 == id && h.1.elapsed() < LINGERS)
    }

    /// How far the mouth of another player is open, 0..1. Whoever is muted or blocked keeps it shut, and so does everybody
    /// if the player wants no voice effects.
    pub fn mouth(&self, id: u8, settings: &Settings) -> f32 {
        if settings.voice_effects != VoiceEffects::Off && self.gain(id) > 0.0 && self.is_talking(id) { audio::said(id) } else { 0.0 }
    }

    /// Which lips go with it, from -1 for "oo" to 1 for "ee". Only of those whose lips we read, and shut with the jaw.
    pub fn wide(&self, id: u8, settings: &Settings) -> f32 {
        let open = ((self.mouth(id, settings) - 0.04) / 0.20).clamp(0.0, 1.0);
        self.shown.get(&id).map_or(0.0, |s| s.wide()) * open
    }

    /// The same for our own, which others see.
    pub fn own_mouth(&self, settings: &Settings) -> f32 {
        if settings.voice_effects != VoiceEffects::Off && self.is_sending() { self.shared.mouth.get() } else { 0.0 }
    }

    /// Others hear us right now.
    pub fn is_sending(&self) -> bool {
        self.line.is_some() && self.shared.sending.load(Relaxed)
    }

    /// 0 to 1.
    pub fn level(&self) -> f32 {
        self.shared.level.get()
    }

    /// The microphone is loud enough for the noise gate, or the button is held.
    pub fn is_open(&self) -> bool {
        self.shared.sending.load(Relaxed)
    }

    pub fn has_mic(&self) -> bool {
        self.mic.is_some()
    }

    pub fn problem(&self) -> Option<String> {
        self.mic.as_ref()?;
        self.shared.problem.lock().unwrap().clone()
    }

    pub fn tuned(&self, id: u8) -> Tuned {
        let tuned = self.tuned.get(&id).copied().unwrap_or_default();
        Tuned { muted: tuned.muted || self.muted.contains(&id), ..tuned }
    }

    pub fn tune(&mut self, id: u8) -> &mut Tuned {
        self.tuned.entry(id).or_default()
    }

    /// For what `Voices` in the mixer needs to know.
    pub fn gain(&self, id: u8) -> f32 {
        let t = self.tuned(id);
        if t.muted || self.silenced.contains(&id) { 0.0 } else { t.volume }
    }

    /// As if this player were talking until then. For pictures.
    pub fn pretend_talking(&mut self, id: u8, until: Instant) {
        self.heard.lock().unwrap().push((id, until));
    }
}

/// Whether holding the button to talk does anything now.
pub fn pushes(settings: &Settings, session: &Session) -> bool {
    let heard = session.room.as_ref().is_some_and(|r| r.hear != Hear::Off);
    session.house.voice && heard && settings.voice && settings.microphone != NO_MIC && !settings.open_mic
}

pub fn plugin(app: &mut App) {
    let automated = |a: String| {
        ["--screenshots", "--along", "--menu-shots", "--net-create", "--net-join", "--net-alone", "--net-orders", "--offscreen"].contains(&a.as_str())
    };
    app.insert_resource(Voice { pretend: std::env::args().any(automated), ..default() })
        .add_systems(Startup, setup)
        .add_systems(Update, show.in_set(crate::clips::Told))
        .add_systems(PreUpdate, read)
        .add_systems(PostUpdate, run);
}

/// Who is talking, while driving. Also those who are behind us.
#[derive(Component)]
struct Talkers;
#[derive(Component)]
struct Row(usize);
#[derive(Component)]
struct Name(usize);

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let font: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    commands.spawn((
        OnAir,
        Visibility::Hidden,
        // In front of every page.
        GlobalZIndex(50),
        Node {
            position_type: PositionType::Absolute,
            right: px(28),
            top: px(14),
            padding: UiRect::axes(px(12), px(1)),
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(PANEL),
        children![
            (OnAirText, Text::new(""), TextFont { font: font.clone().into(), font_size: FontSize::Px(20.0), ..default() }, TextColor(CREAM)),
            icon(ACCENT),
        ],
    ));
    commands
        .spawn((
            Talkers,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                right: px(28),
                top: px(110),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: px(3),
                ..default()
            },
        ))
        .with_children(|all| {
            for i in 0..MAX_PLAYERS {
                let paper = Node {
                    padding: UiRect::axes(px(12), px(1)),
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                };
                all.spawn((Row(i), paper, BackgroundColor(PANEL))).with_children(|row| {
                    row.spawn((
                        Name(i),
                        Text::new(""),
                        TextFont { font: font.clone().into(), font_size: FontSize::Px(20.0), ..default() },
                        TextColor(CREAM),
                    ));
                    row.spawn(icon(ACCENT));
                });
            }
        });
}

/// Shown wherever the list of who talks isn't.
#[derive(Component)]
struct OnAir;
#[derive(Component)]
struct OnAirText;

/// A small microphone.
pub fn icon(color: Color) -> impl Bundle {
    let part = |(node, full): (Node, bool)| {
        let (fill, edge) = if full { (color, Color::NONE) } else { (Color::NONE, color) };
        (node, BackgroundColor(fill), BorderColor::all(edge))
    };
    let [head, cup, foot] = microphone().map(part);
    (Node { width: px(18), height: px(26), flex_shrink: 0.0, ..default() }, children![head, cup, foot])
}

fn show(
    voice: Res<Voice>,
    (game, session, emotes): (Res<Game>, Res<Session>, Res<Emotes>),
    menu: Res<Menu>,
    mut on_air_text: Single<&mut Text, (With<OnAirText>, Without<Name>)>,
    mut all: Single<&mut Visibility, With<Talkers>>,
    mut on_air: Single<&mut Visibility, (With<OnAir>, Without<Talkers>)>,
    mut rows: Query<(&Row, &mut Node)>,
    mut names: Query<(&Name, &mut Text, &mut TextColor)>,
) {
    let room = session.room.as_ref().filter(|_| session.status == Status::Playing && !menu.open);
    all.set_if_neq(if room.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    on_air.set_if_neq(if room.is_none() && voice.is_sending() { Visibility::Inherited } else { Visibility::Hidden });
    let hears = if voice.is_sending() { who_hears(&game, &session, &voice, &emotes) } else { String::new() };
    if room.is_none() && voice.is_sending() && on_air_text.0 != hears {
        on_air_text.0.clone_from(&hears);
    }
    let Some(room) = room else { return };
    let talks = |p: &&Player| {
        if p.id == room.you { voice.is_sending() } else { voice.is_talking(p.id) && voice.gain(p.id) > 0.0 }
    };
    let talking: Vec<&Player> = room.players.iter().filter(talks).collect();
    for (row, mut node) in &mut rows {
        let display = if row.0 < talking.len() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (name, mut text, mut color) in &mut names {
        let Some(p) = talking.get(name.0) else { continue };
        let new: &str = if p.id == room.you { &hears } else { &p.name };
        if text.0 != new {
            text.0 = new.into();
        }
        color.set_if_neq(TextColor(player_color(p.color)));
    }
}

/// Reads the lips of those who are heard. With voice effects off nobody's are.
fn read(mut voice: ResMut<Voice>, settings: Res<Settings>, session: Res<Session>) {
    let voice = &mut *voice;
    let players = session.room.iter().flat_map(|r| r.players.iter().filter(|p| p.id != r.you && !p.bot));
    let on = settings.voice && settings.voice_effects != VoiceEffects::Off;
    let ids: Vec<u8> = players.filter(|p| on && parts::has_lips(&p.driver) && voice.gain(p.id) > 0.0).map(|p| p.id).collect();
    let now = Instant::now();
    voice.shown.retain(|id, _| ids.contains(id));
    for &id in &ids {
        voice.shown.entry(id).or_insert_with(|| lips::Shown::new(now)).follow(&voice.lips, id, audio::playing(id), now);
    }
    voice.lips.want(ids);
}

fn run(
    mut voice: ResMut<Voice>,
    settings: Res<Settings>,
    session: Res<Session>,
    online: Res<Online>,
    ears: Res<Ears>,
    menu: Res<Menu>,
    chat: Res<Chat>,
    controls: Res<Controls>,
) {
    let voice = &mut *voice;
    let code = session.room.as_ref().map_or("", |r| &r.code);
    if voice.room != code {
        // Somebody else has that number now.
        voice.room = code.into();
        voice.tuned.clear();
        voice.heard.lock().unwrap().clear();
    }

    let place = online.place().filter(|_| settings.voice && session.house.voice);
    // On the server of that room. In the settings may be another one by now, or half of one.
    let place = place.map(|(code, token)| Place { server: online.server().into(), code, token });
    if voice.line.as_ref().map(|l| &l.place) != place.as_ref() {
        voice.line = place.map(|p| Line::open(p, voice.mouth.clone(), ears.voices.clone(), voice.heard.clone(), voice.lips.clone()));
    }

    // Nobody would hear it alone, among bots, in a match or on a server without voices.
    let near = |r: &super::net::Room| r.players.iter().any(|p| p.id != r.you && !p.bot && !p.has_left());
    let heard = session.house.voice && session.room.as_ref().is_some_and(|r| near(r) && (session.status != Status::Playing || session.watching || r.hear != Hear::Off));
    let wanted = settings.voice && settings.microphone != NO_MIC && !controls.is_away() && (heard || menu.shows_voice());
    let source = match voice.pretend {
        true => Source::Pretend,
        false => Source::Device(settings.microphone.clone()),
    };
    if voice.mic.as_ref().map(|m| &m.source) != wanted.then_some(&source) {
        // The old one closes before the new one opens.
        voice.mic = None;
        if wanted {
            voice.mic = Some(Mic::open(source, voice.shared.clone(), voice.mouth.clone()));
        }
    }
    let typing = chat.busy || (menu.open && menu.typing().is_some());
    // Letters are only for the text then.
    let talks = |d: &Device| controls.on(*d, Action::Talk) > 0.5 && !(typing && *d == Device::Keyboard);
    voice.shared.talk.store(DEVICES.iter().any(talks) && !menu.asks(), Relaxed);
    voice.shared.open.store(settings.open_mic || voice.pretend, Relaxed);
    voice.shared.gate.set(settings.noise_gate);
    voice.shared.gain.set(settings.mic_volume);

    if menu.shows_devices() && !voice.looked && !voice.pretend {
        voice.looked = true;
        let (tell, found) = mpsc::channel();
        voice.looking = Some(SyncCell::new(found));
        std::thread::spawn(move || drop(tell.send(mic::devices())));
    } else if !menu.shows_devices() {
        // Something may have been plugged in by the next time.
        voice.looked = false;
    }
    if let Some(found) = &mut voice.looking
        && let Ok([microphones, speakers]) = found.get().try_recv()
    {
        (voice.microphones, voice.speakers) = (microphones, speakers);
        voice.looking = None;
    }
}
