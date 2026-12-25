//! What the shop doesn't sell: things that are earned on the road, and then are theirs for good.
//!
//! `FEATS` is all of it. A new one is a line there, and an `earned` item in `shop::ITEMS`. The
//! counter, its place in the settings file, the shop and the message follow from there. All of
//! it is only for looks, so nobody checks it but this game.
//!
//! Only what the player drives counts: no bot, no replay, no round to try something on.

use std::{collections::VecDeque, f32::consts::TAU, ops::DerefMut};

use bevy::{prelude::*, text::FontSize};
use identity::friends::Code;
use sim::{Event, Life, Mode, Phase, Road, Weather, World as Course};

use crate::{
    Game, NO_TRAFFIC,
    audio::GameEvent,
    boards::Boards,
    clips::Told,
    hud::{ACCENT, CREAM, DIM, PANEL},
    menu::{INK, Menu},
    net::{Player, Room, Session, Status},
    scene::Draw,
    settings::Settings,
    shop::{self, Item},
};

pub struct Feat {
    /// Of its counter in the settings file. Never change these, nor what the counter means.
    pub key: &'static str,
    /// Key of what it earns.
    pub item: &'static str,
    /// What to do for it.
    pub text: &'static str,
    pub goal: u32,
    /// What the counter says once this has happened.
    count: fn(u32, &Deed) -> u32,
}

/// Something the player did.
pub enum Deed<'a> {
    Cut,
    /// Out of the car, in a crash.
    Thrown,
    /// So many tricks in a row.
    Combo(u32),
    /// Mini golf: in the cup with the first stroke.
    Ace,
    /// Seconds.
    Drift(f32),
    /// Got to the end of a round, and how much traffic there was, as in `SPACINGS`.
    Finish(&'a Course, usize),
    /// Won a match with people in it.
    Won,
    /// Finished ahead of somebody, for this many times now.
    Beat(u32),
    /// A place on the leaderboard of a week.
    Placed(u32),
}

/// How the end of a round has to be.
fn finish(deed: &Deed, test: fn(&Course, usize) -> bool) -> u32 {
    u32::from(matches!(deed, Deed::Finish(w, density) if test(w, *density)))
}

/// Counts as "Cut up traffic", also after it is earned: see the Cut counter.
const CUTS: &str = "cuts";
const HEAVY: usize = 2;
/// The counter with one bit for every course in golf, and then for every one as a race.
const COURSES: &str = "courses";

/// The legendary cars that they own, wherever each came from. See `Feat::done`.
const LEGENDS: &str = "legends";

pub static FEATS: [Feat; 16] = [
    Feat { key: "top_ten", item: "gold", goal: 1, text: "Be among the best ten on a leaderboard of the week", count: |n, d| n.max(u32::from(matches!(d, Deed::Placed(1..=10)))) },
    Feat { key: "wins", item: "number", goal: 1, text: "Win a match against at least one real person", count: |n, d| n.saturating_add(u32::from(matches!(d, Deed::Won))) },
    Feat { key: CUTS, item: "shark", goal: 100, text: "Cut up traffic 100 times", count: |n, d| n.saturating_add(u32::from(matches!(d, Deed::Cut))) },
    Feat { key: "clean_races", item: "pearl", goal: 3, text: "Finish 3 races in heavy traffic without a crash", count: |n, d| {
        n.saturating_add(finish(d, |w, density| w.mode == Mode::Race && density == HEAVY && w.crashes == 0 && w.deaths == 0))
    } },
    Feat { key: "long_drift", item: "donut", goal: 8, text: "Hold one drift for 8 seconds", count: |n, d| if let Deed::Drift(seconds) = d { n.max(*seconds as u32) } else { n } },
    Feat { key: "rainy", item: "trail_ducks", goal: 5, text: "Finish 5 rounds in the rain", count: |n, d| n.saturating_add(finish(d, |w, _| w.weather == Weather::Rain)) },
    Feat { key: COURSES, item: "blast_kraken", goal: 10, text: "Finish Long Drive, Coast Bends, Rough Side, Midnight Spiral and Beach Boulevard, each in golf and as a race", count: |n, d| {
        // Newer courses don't make it any longer for those who are at it.
        let Some(w) = (if let Deed::Finish(w, _) = d { Some(w) } else { None }).filter(|w| Road::LEGENDARY.contains(&w.road)) else { return n };
        n | 1 << (w.road.index() as usize + if w.mode == Mode::Race { Road::LEGENDARY.len() } else { 0 })
    } },
    Feat { key: "birdie", item: "bobble_golfer", goal: 1, text: "Golf, with traffic: finish 3 under par after style", count: |n, d| {
        n.max(finish(d, |w, density| w.mode == Mode::Golf && density != NO_TRAFFIC && w.net_strokes() + 3 <= w.road.par()))
    } },
    Feat { key: "same_rival", item: "bobble_rival", goal: 3, text: "Finish ahead of the same real player 3 times", count: |n, d| if let Deed::Beat(times) = d { n.max(*times) } else { n } },
    Feat { key: "thrown_out", item: "hat_cone", goal: 10, text: "Get thrown out of your car 10 times", count: |n, d| n.saturating_add(u32::from(matches!(d, Deed::Thrown))) },
    Feat { key: "stolen", item: "eyes_disguise", goal: 1, text: "Finish a round in a stolen car", count: |n, d| {
        n.max(finish(d, |w, _| w.foot.is_none() && w.ride < w.own(0)))
    } },
    Feat { key: "combo", item: "eyes_shield", goal: 10, text: "Reach a x10 combo", count: |n, d| if let Deed::Combo(run) = d { n.max(*run) } else { n } },
    Feat { key: "on_foot", item: "move_feet", goal: 1, text: "Finish a round on foot", count: |n, d| {
        n.max(finish(d, |w, _| w.foot.is_some() && w.life == Life::Alive))
    } },
    Feat { key: "perfect_swing", item: "move_swing", goal: 1, text: "Golf on Long Drive or Midnight Spiral, with traffic: 12 strokes or fewer after style", count: |n, d| {
        let fits = |w: &Course, density| {
            w.mode == Mode::Golf && density != NO_TRAFFIC && matches!(w.road, Road::LongDrive | Road::MidnightSpiral) && w.net_strokes() <= 12
        };
        n.max(finish(d, fits))
    } },
    Feat { key: LEGENDS, item: "paint_midas", goal: Road::LEGENDARY.len() as u32, text: "Own all five legendary cars", count: |n, _| n },
    Feat { key: "mini_ace", item: "ball_ace", goal: 1, text: "Mini golf on Putt Palace: a hole in one", count: |n, d| n.saturating_add(u32::from(matches!(d, Deed::Ace))) },
];

/// What earns this item, if it isn't for sale.
pub fn behind(item: &Item) -> Option<&'static Feat> {
    FEATS.iter().find(|f| f.item == item.key)
}

impl Feat {
    /// How far the player is, up to the goal.
    pub fn done(&self, settings: &Settings) -> u32 {
        if self.key == LEGENDS {
            return Road::LEGENDARY.into_iter().filter(|r| settings.unlocked.contains(&r.legend())).count() as u32;
        }
        let n = settings.counts.get(self.key);
        let n = if self.key == COURSES { (n & ((1 << (2 * Road::LEGENDARY.len())) - 1)).count_ones() } else { n };
        n.min(self.goal)
    }
}

/// The player finished on this course. Whether it is time again to mention the legendary car that
/// drives there: after the first time, and then after every fifth.
pub fn mention(settings: &mut Settings, road: Road) -> bool {
    let key = format!("finishes_{}", road.index());
    let times = settings.counts.get(&key).saturating_add(1);
    settings.counts.set(&key, times);
    times % 5 == 1
}

/// How often the player has cut up traffic.
pub fn cuts(settings: &Settings) -> u32 {
    settings.counts.get(CUTS)
}

/// For the one byte in which others hear of it: exact up to 99, and then in hundreds. Older
/// versions of the game read anything from 99 on as 99.
pub fn squeeze(cuts: u32) -> u8 {
    if cuts < 100 { cuts as u8 } else { (cuts / 100 + 99).min(255) as u8 }
}

pub fn unsqueeze(byte: u8) -> u32 {
    if byte < 100 { byte.into() } else { (u32::from(byte) - 99) * 100 }
}

/// Every counter by its name, also those that this version doesn't know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts(Vec<(String, u32)>);

impl Counts {
    fn get(&self, key: &str) -> u32 {
        self.0.iter().find(|c| c.0 == key).map_or(0, |c| c.1)
    }

    fn set(&mut self, key: &str, n: u32) {
        match self.0.iter_mut().find(|c| c.0 == key) {
            Some(old) => old.1 = n,
            None => self.0.push((key.into(), n)),
        }
    }

    /// For the settings file.
    pub fn to_text(&self) -> String {
        self.0.iter().map(|(key, n)| format!("{key}={n}")).collect::<Vec<_>>().join(" ")
    }

    /// Whatever is damaged only loses itself.
    pub fn from_text(text: &str) -> Self {
        let mut it = Self::default();
        for (key, n) in text.split_whitespace().filter_map(|c| c.split_once('=')).take(200) {
            if let (true, Ok(n)) = (shop::is_key(key), n.parse()) {
                it.set(key, n);
            }
        }
        it
    }
}

/// How often each of the others was behind us, the latest one last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beaten(Vec<(Code, u32)>);

impl Beaten {
    /// More than anybody meets three times.
    const MOST: usize = 60;

    fn again(&mut self, who: Code) -> u32 {
        let at = self.0.iter().position(|b| b.0 == who);
        let times = at.map_or(0, |at| self.0.remove(at).1).saturating_add(1);
        self.0.push((who, times));
        let old = self.0.len().saturating_sub(Self::MOST);
        self.0.drain(..old);
        times
    }

    pub fn to_text(&self) -> String {
        self.0.iter().map(|(who, n)| format!("{who}={n}")).collect::<Vec<_>>().join(" ")
    }

    pub fn from_text(text: &str) -> Self {
        let mut it = Self::default();
        for (who, n) in text.split_whitespace().filter_map(|b| b.split_once('=')).take(Self::MOST) {
            if let (Some(who), Ok(n)) = (Code::read(who), n.parse())
                && it.0.iter().all(|b| b.0 != who)
            {
                it.0.push((who, n));
            }
        }
        it
    }
}

/// Writes down what the player did, and gives them what it earns. Settings that stay the same
/// are not touched, so nothing is saved for nothing.
pub fn note(settings: &mut impl DerefMut<Target = Settings>, deed: Deed) -> Vec<&'static Item> {
    let mut new = Vec::new();
    for feat in &FEATS {
        let was = settings.counts.get(feat.key);
        let now = (feat.count)(was, &deed);
        if now != was {
            settings.counts.set(feat.key, now);
            if let Some(item) = grant(settings, feat) {
                settings.fresh.push(item.key.into());
                new.push(item);
            }
        }
    }
    new
}

/// Among what was bought, where older versions of the game find it too.
fn grant(settings: &mut Settings, feat: &Feat) -> Option<&'static Item> {
    let item = shop::find(feat.item).filter(|i| !settings.has(i) && feat.done(settings) >= feat.goal)?;
    settings.bought.push(item.key.into());
    Some(item)
}

/// A legendary car became theirs, which may have been the last one of them.
pub fn collected(settings: &mut Settings) -> Option<&'static Item> {
    let item = grant(settings, FEATS.iter().find(|f| f.key == LEGENDS)?)?;
    settings.fresh.push(item.key.into());
    Some(item)
}

/// After loading: whatever the counters say is earned is there, whatever happened to the file.
pub fn settle(settings: &mut Settings) {
    for feat in &FEATS {
        grant(settings, feat);
    }
}

/// What was just earned and hasn't been shown yet.
#[derive(Resource, Default)]
pub struct News(pub VecDeque<&'static Item>);

pub fn plugin(app: &mut App) {
    app.init_resource::<News>().add_systems(Update, (watch.after(crate::advance).before(Draw).before(crate::clips::begin), show.after(Draw).in_set(Told)));
}

/// Whether the player drives this round, it is a real one, and what they do in it is worth something. Under a silly rule
/// anybody could do anything.
pub fn counts(game: &Game, settings: &Settings) -> bool {
    game.silly.is_none() && drives(game, settings)
}

/// The same under any rule: an evening is won with the silly ones too.
fn drives(game: &Game, settings: &Settings) -> bool {
    let theirs = !game.helped && !game.bot && !game.backdrop && !game.is_watching() && game.actor.is_none();
    theirs && !game.encore && settings.trial.is_none() && game.at.is_none() && game.hurt.is_whole()
}

pub fn watch(
    game: Res<Game>,
    session: Option<Res<Session>>,
    mut boards: Option<ResMut<Boards>>,
    mut settings: ResMut<Settings>,
    mut events: MessageReader<GameEvent>,
    mut news: ResMut<News>,
    mut before: Local<(Status, bool)>,
    mut garage: Local<usize>,
) {
    let mut new = Vec::new();
    let (w, theirs) = (&game.world, counts(&game, &settings));
    let mut crashed = false;
    for &GameEvent(event) in events.read().filter(|_| theirs) {
        new.extend(match event {
            Event::CutUp(..) => note(&mut settings, Deed::Cut),
            Event::Sunk(_, 1) => note(&mut settings, Deed::Ace),
            Event::Drift(seconds, _) => note(&mut settings, Deed::Drift(seconds)),
            // Whoever dies on foot was in no car, so there was no crash right before it.
            Event::Died if crashed => note(&mut settings, Deed::Thrown),
            // A ball that somebody put back in front of the car can't have come far.
            Event::Holed | Event::Finished if !w.is_ghost() && !game.dropped => {
                note(&mut settings, Deed::Finish(w, game.density))
            }
            _ => vec![],
        });
        crashed = event == Event::Crash;
    }
    if theirs && w.combo > 1 {
        new.extend(note(&mut settings, Deed::Combo(w.combo)));
    }
    // Won alone or in a match, it ends up in the garage.
    if std::mem::replace(&mut *garage, settings.unlocked.len()) != settings.unlocked.len() {
        new.extend(collected(&mut settings));
    }
    if let Some(boards) = &mut boards
        && let Some(place) = boards.bypass_change_detection().placed.take()
    {
        new.extend(note(&mut settings, Deed::Placed(place)));
    }
    if let Some(session) = session {
        let (was, drove) = *before;
        // An evening is one match, all of which has to be theirs. By its end the bot may drive around behind the results.
        let goes_on = matches!(was, Status::Playing | Status::Between);
        let drove = (drove || !goes_on) && (session.status != Status::Playing || drives(&game, &settings));
        *before = (session.status, drove);
        if goes_on && session.status == Status::Results && drove
            && let Some(room) = session.played()
        {
            new.extend(after_match(&mut settings, room));
        }
    }
    if !new.is_empty() {
        news.0.extend(new);
    }
}

/// Bots are nobody, and neither is somebody who came too late to play. A whole evening goes by its points, however its
/// last event went for anybody.
fn after_match(settings: &mut impl DerefMut<Target = Settings>, room: &Room) -> Vec<&'static Item> {
    let evening = room.is_ceremony();
    let order: Vec<(usize, &Player)> = if evening { room.standings() } else { room.ranking().into_iter().enumerate().collect() };
    let scored = |p: &Player| protocol::total(&p.points) > 0;
    let played = |p: &Player| if evening { p.playing || scored(p) } else { p.result.is_some() };
    let ended = |p: &Player| if evening { scored(p) } else { p.result.is_some_and(|r| r.holed) };
    let Some(place) = order.iter().find(|o| o.1.id == room.you && ended(o.1)).map(|o| o.0) else { return vec![] };
    if place == 0 && order.iter().any(|o| o.1.id != room.you && played(o.1)) {
        settings.style_points = settings.style_points.saturating_add(crate::purse::WON);
    }
    let behind: Vec<&Player> = order.iter().filter(|o| o.0 > place && !o.1.bot && played(o.1)).map(|o| o.1).collect();
    let mut new = Vec::new();
    if place == 0 && !behind.is_empty() {
        new.extend(note(settings, Deed::Won));
    }
    for who in behind.iter().filter_map(|p| p.who) {
        if shop::find("bobble_rival").is_some_and(|i| settings.has(i)) {
            // Nobody needs to know any more.
            settings.beaten = Beaten::default();
            break;
        }
        let times = settings.beaten.again(who);
        new.extend(note(settings, Deed::Beat(times)));
    }
    new
}

// ----------------------------------------------------------------- Message

/// Seconds that it stays.
const SHOWN_FOR: f32 = 6.0;

/// The message about something that was earned, and since when it is up.
#[derive(Component)]
pub struct Unlocked(f32);

/// Never over the road, nor over anything else to read: in the sky on the right at a meet,
/// below the picture at the end of a round, and in the corner of a page.
fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    (menu, session): (Res<Menu>, Res<Session>),
    mut game: ResMut<Game>,
    mut news: ResMut<News>,
    mut shown: Query<(Entity, &mut Unlocked, &mut Node, &mut UiTransform)>,
    notices: Query<&Visibility, With<crate::friends::Strip>>,
    mut sounds: MessageWriter<GameEvent>,
) {
    let ending = !menu.open && (game.ending().is_some() || game.wreck.is_some());
    let place = |mut node: Node| {
        (node.left, node.right) = if ending { (px(28), auto()) } else { (auto(), px(28)) };
        (node.top, node.bottom) = if menu.open || ending { (auto(), px(5)) } else { (px(215), auto()) };
        node
    };
    if let Ok((entity, mut it, mut node, mut transform)) = shown.single_mut() {
        it.0 += time.delta_secs().min(0.05);
        // Out from the edge of the screen, and back.
        let away = (1.0 - it.0 / 0.25).max(1.0 - (SHOWN_FOR - it.0) / 0.25).clamp(0.0, 1.0).powi(2);
        transform.translation = Val2::px(away * if ending { -560.0 } else { 560.0 }, 0.0);
        let moved = place(node.clone());
        node.set_if_neq(moved);
        if it.0 >= SHOWN_FOR {
            commands.entity(entity).despawn();
        }
        return;
    }
    // It is something in the shop, so it can wait until the round is over.
    let drives = !menu.open && matches!(game.world.phase, Phase::Ready(_) | Phase::Playing) && !game.world.is_meet() && game.wreck.is_none();
    // The end itself only begins one frame after the last one of the round.
    let g = &*game;
    let ends = !menu.open && g.world.phase == Phase::Done && g.finale.is_none() && g.wreck.is_none() && !g.onlooker && !g.backdrop;
    // News of a friend is in the same corner.
    let taken = notices.iter().any(|seen| *seen != Visibility::Hidden);
    if news.0.is_empty() || drives || ends || taken {
        return;
    }
    // At the end of a round played alone the card has a line for it.
    if ending && crate::results::is_up(&game, &session) && game.world.putt.is_none() && game.wreck.is_none() {
        sounds.write(GameEvent(Event::StyleStroke));
        game.earned.extend(news.0.drain(..));
        return;
    }
    let Some(item) = news.0.pop_front() else { return };
    sounds.write(GameEvent(Event::StyleStroke));
    let [bold, medium] = ["Bold", "Medium"].map(|w| assets.load(format!("embedded://zoomer/fonts/Kanit-{w}Italic.ttf")));
    let write = |text: String, font: &Handle<Font>, size: f32, color: Color| {
        let font = TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() };
        (Text::new(text), font, TextColor(color), TextLayout::no_wrap())
    };
    let node = place(Node {
        position_type: PositionType::Absolute,
        align_items: AlignItems::Center,
        column_gap: px(18),
        padding: UiRect::new(px(18), px(24), px(3), px(5)),
        border: UiRect::left(px(6)),
        ..default()
    });
    let look = (BackgroundColor(PANEL.with_alpha(0.975)), BorderColor::all(ACCENT), GlobalZIndex(5));
    let strip = commands.spawn((Unlocked(0.0), node, UiTransform::from_translation(Val2::px(-2000.0, 0.0)), look)).id();
    commands.entity(strip).with_children(|all| {
        // A seal like the one for a place on the leaderboards, only small.
        all.spawn(Node { width: px(62), height: px(62), flex_shrink: 0.0, ..default() }).with_children(|seal| {
            let middle = |size: f32| Node {
                position_type: PositionType::Absolute,
                left: px(31.0 - size / 2.0),
                top: px(31.0 - size / 2.0),
                width: px(size),
                height: px(size),
                ..default()
            };
            for i in 0..4 {
                let turned = UiTransform::from_rotation(Rot2::radians(i as f32 * TAU / 16.0));
                seal.spawn((middle(48.0), BackgroundColor(ACCENT), turned));
            }
            let round = Node { border_radius: BorderRadius::MAX, border: UiRect::all(px(3)), ..middle(44.0) };
            seal.spawn((round, BackgroundColor(Color::srgb(1.0, 0.87, 0.48)), BorderColor::all(INK)));
            // A tick, of two bars.
            for (x, y, long, turn) in [(24.5, 33.5, 14.0, 0.8), (34.5, 30.0, 24.0, -0.95)] {
                let bar = Node { left: px(x - long / 2.0), top: px(y - 2.5), width: px(long), height: px(5), ..middle(0.0) };
                seal.spawn((bar, BackgroundColor(INK), UiTransform::from_rotation(Rot2::radians(turn))));
            }
        });
        let words = Node { flex_direction: FlexDirection::Column, ..default() };
        all.spawn(words).with_children(|words| {
            words.spawn(write("UNLOCKED".into(), &bold, 19.0, ACCENT));
            words.spawn(write(item.name.into(), &bold, 30.0, CREAM));
            words.spawn(write(format!("{}, in the shop", item.shelf().name()), &medium, 18.0, DIM));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::ITEMS;

    #[test]
    fn what_is_earned_cannot_be_bought_and_everything_can_be_had() {
        let mut s = Settings { style_points: u32::MAX, ..default() };
        s.unlock(sim::CarKind::ShotCaller);
        for item in &ITEMS {
            assert_eq!(item.price == 0, behind(item).is_some(), "{} is neither for sale nor earned, or both", item.key);
            assert_eq!(s.buy(item), item.price > 0, "{}", item.key);
        }
        assert!(FEATS.iter().all(|f| shop::find(f.item).is_some() && shop::is_key(f.key)));
        let same = |a: &Feat, b: &Feat| a.key == b.key || a.item == b.item;
        assert!(FEATS.iter().enumerate().all(|(i, a)| FEATS[..i].iter().all(|b| !same(a, b))), "two share a counter");
    }

    #[test]
    fn midas_wants_every_legend_however_old() {
        let midas = shop::find("paint_midas").unwrap();
        let mut s = Settings::default();
        // Special, but no legend.
        s.unlock(sim::CarKind::Taxi);
        for (i, road) in Road::LEGENDARY.into_iter().enumerate() {
            assert_eq!(behind(midas).unwrap().done(&s), i as u32);
            assert!(collected(&mut s).is_none());
            s.unlock(road.legend());
        }
        // From before there was such a thing.
        let mut old = s.clone();
        settle(&mut old);
        assert!(old.has(midas) && old.fresh.is_empty());
        assert!(collected(&mut s).is_some() && s.has(midas) && collected(&mut s).is_none());
    }

    #[test]
    fn only_what_the_player_drives_counts() {
        type Change = fn(&mut Game, &mut Settings);
        let cases: [(&str, u32, Change); 7] = [
            ("alone", 1, |_, _| {}),
            ("the bot", 0, |g, _| g.bot = true),
            ("helped by the bot before", 0, |g, _| g.helped = true),
            ("behind a menu", 0, |g, _| g.begin(default(), default(), true)),
            ("trying something on", 0, |_, s| s.trial = Some("gold")),
            ("only the end of a round", 0, |g, _| g.begin_encore(default(), default())),
            ("somebody's replay", 0, |g, _| {
                let setup = sim::Setup {
                    road: default(), mode: Mode::Race, density: 1, car: default(), harm: default(), weather: default(), seed: 1,
                };
                let (mut w, mut recorder) = (Course::with_mode(1, crate::SPACINGS[1].0, Mode::Race), sim::Recorder::new(setup));
                while w.phase != sim::Phase::Done {
                    let drive = recorder.take(sim::bot::drive(&w));
                    w.step(drive, &mut vec![]);
                }
                g.watch(&recorder.finish(&w).unwrap(), "Robin".into());
            }),
        ];
        for (what, cuts_then, change) in cases {
            let (mut game, mut settings) = (Game::new(default(), default(), false), Settings::default());
            change(&mut game, &mut settings);
            let mut app = App::new();
            app.insert_resource(game).insert_resource(settings).init_resource::<News>().add_message::<GameEvent>().add_systems(Update, watch);
            app.world_mut().write_message(GameEvent(Event::CutUp(0.1, true, 50.0)));
            app.update();
            assert_eq!(cuts(app.world().resource()), cuts_then, "{what}");
        }
    }

    #[test]
    fn an_evening_is_won_by_its_points_if_they_drove_in_all_of_it() {
        let player = |id: u8, points: u8| Player {
            id, who: Some(Code([id; 16])), name: String::new(), color: id, car: default(), driver: default(), plate: default(), wear: default(),
            cuts: 0, rival: None, bot: false, ready: false, connected: true, away: false, reading: true, suggests: None, deaths: 0,
            playing: true, watching: false, wins: 0, card: default(), best: 0, points: [points, 0, 0, 0, 0], result: None,
        };
        let card = Room {
            code: String::new(), you: 0, host: 0, setup: default(), green: None,
            night: Some(protocol::Night { event: 5, events: 5, plan: [protocol::Event::PARTY; 5], stage: protocol::Stage::Over }),
            players: vec![player(1, 3), player(0, 5)],
            hear: default(), name: String::new(), locked: false, seats: 4, bots: default(), counts: false, heist: None, table: None,
            poker: None, slots: vec![], tees: vec![], hole: None, settled: vec![], closes: false,
        };
        // The bot helps in the first event, or never.
        let won = |steps: &[Status], helped: bool| {
            let mut app = App::new();
            app.insert_resource(Game::new(default(), default(), false)).init_resource::<Settings>().init_resource::<News>();
            app.insert_resource(Session { card: Some(card.clone()), ..default() }).add_message::<GameEvent>().add_systems(Update, watch);
            for (i, status) in steps.iter().enumerate() {
                let mut game = app.world_mut().resource_mut::<Game>();
                game.silly = Some(protocol::Silly { rule: protocol::Rule::Ice, leader: 1 });
                game.helped = helped && i == 0;
                app.world_mut().resource_mut::<Session>().status = *status;
                app.update();
            }
            let settings = app.world().resource::<Settings>();
            (settings.style_points, settings.counts.get("wins"))
        };
        let whole = [Status::Playing, Status::Between, Status::Playing, Status::Results];
        assert_eq!(won(&whole, false), (crate::purse::WON, 1));
        assert_eq!(won(&whole, true), (0, 0));
        assert_eq!(won(&[Status::Playing, Status::Between, Status::Results], false), (crate::purse::WON, 1), "ends between two events");
    }
}
