//! `--postcards LIST --into DIR` takes the pictures and clips that a list asks for, such as those of
//! the README in `scripts/pictures.txt`. `--only NAME` takes one, or all whose names begin like that.
//! Time goes by in even steps here, so nothing depends on how fast the computer is.
//!
//! A line is a name and then what differs from the usual:
//! - `race`, `rain`, `hud` (everything on the glass), `calm` (less motion blur), `metric`,
//!   `talk` (with what people say) and `brutal` (the damage of that name)
//! - `road=1 seed=7 traffic=1 car=0 driver=0 wear=gold,flames view=2`: as in the switches of the game
//!   Everybody's car stands as `wear=tune_slammed,tune_leans_lots` says
//! - `dressed=hat=cone;top=robe`: what the driver wears instead of their own things, as in the settings file
//! - `talks`: everybody moves their mouth as if they said something
//! - `mouth=0.4,1`: everybody holds their mouth that far open and that wide, from -1 for "oo" to 1 for "ee"
//! - `poised`: who stands there doesn't breathe or look around, to compare two pictures of them
//! - `any`: on the putting course, any car instead of the golf cart
//! - `at=900`: where on the road it begins, in meters. Without it the car stands on the grid.
//! - `after=6`: seconds to drive before the picture, and `clip=3`: seconds of film instead of one picture
//! - `from=X,Y,S,X,Y,S,WIDE`: where the camera is, how far right of the car, up and ahead of it, what it
//!   looks at, and how wide it sees. `to=` is where it is at the end of a clip.
//!   With `rides` it is fixed to the car and turns with it
//! - `spot=X,Y,S,X,Y,S,WIDE`: the same for a camera that stays where it is, across and along the road
//! - `sees=drift|cut|flip|crash|holed`: people hear of that half a second after the picture or clip begins
//! - `tells=drift,5.6,2.1,312;crash,6`: this happens to the player that many seconds after the card begins, with the
//!   points and all, to see the words it brings up. See `told` for what there is
//! - `empty`: nobody stands beside the road, to see what they cost
//! - `ball=60`: puts the ball that far ahead at the start
//! - `x=-1.8`: how far right of the middle of the road the car stays
//! - `slide=0.6`: the car goes sideways, by that much
//! - `hole=6`: on the putting course, which hole. `stand=X,S,YAW` holds the car there, `lie=X,S` the ball:
//!   across, and along from the beginning of the hole. `afoot=X,S` has the player jog there, on the spot
//! - `rolled=90,1`: the car hangs there rolled over to the right by so many degrees, that high up, to see it from below
//! - `walks=X,S,ACROSS,ALONG,RUN,SHOES`: the player is on foot from the start, that far right of the middle of the
//!   road and ahead of the car, and goes that way, 1 is all of it, in these shoes. `punch=5.8`: hits out at that second
//! - `drive=X,S,YAW,SPEED` and `roll=X,S,ACROSS,ALONG`: sends the car or the ball off from there as the clip
//!   begins. Nobody is at the wheel then. On a hilly road that is along from the start of the road, and the bot
//!   takes over again once the car has come down and slowed down
//! - `trick=FROM,TO,PUSH,HELP;...`: from one second of the clip to another a bike does tricks, with that much gas, or
//!   brakes below zero. 0 is Normal, 1 Relaxed and 2 Sim
//! - `slides=lamps,14`: at the mall, somebody slides round the two lamps in the middle, or on the painted `ring`, so many
//!   meters from their middles, from the start of the card, and looks where it goes. See `drifter.rs`
//! - `rival`: another player does what `drive` and `roll` say, and we look on
//! - `time=300`: no picture, but with `--time` how long that many frames take there
//! - `hurt=engine=90,left=60`: what is broken from the start, as in the switch, and `struck=` what breaks a
//!   quarter of a second into the clip, on the others, too. The bot gets out and repairs what it can't drive with
//! - `act=intro|doom|stroll|encore`: the introduction, a deadly crash, a walk, or the last seconds of a good round
//! - `bots=3`: a match against that many on a server of our own, and `chase` makes it Getaway. Their seconds
//!   count from when it begins, with its introduction
//! - `on=ball|foot|robber|1`: `from=` and `to=` are about the ball, whoever is on foot, the robber or one of the
//!   others instead of the car. With `pans`, the eye of `spot=` stays where it is and follows them
//! - `bass=1,1.4,2.7`: a heavy note hits at those seconds of the clip, for the speakers and all that jumps with them
//! - `slow=1,2.5,0.3`: from one second of the clip to another, time goes by that fast
//! - `does=wave`: what the driver does as it begins, as it is called in the settings file
//! - `bare`: no words or signs at all, not even the one over the ball or the line where it would go. `clear`: no smoke, to see what tires leave
//! - `rule=black-ice`: with this silly rule of Party Night
//! - `with=CAR,X,S,TURNED,STEERS,LEANS,DRIVER;...`: up to three others, that far right of the car and ahead of it
//! - `faint`: one can look through these, as through others who are close and can't be run into
//! - `beside=1`: the player sits in the car of the first of these, and so do the others. That one stands `X` right of the
//!   middle of the road and at `S`. With 0 all of them sit in the player's car
//! - `near=truck,X,S;...`: somebody of the traffic is there, `car`, `van` or `truck`
//! - `taken=car,8`: the player drives one from the road, `car`, `van`, `truck`, `taxi` or `club`, in that style.
//!   With `beside=1` that is what the first of the others drives
//! - `packed=5`: everybody else is around the car, that many meters apart, or with `alone` nowhere to be seen
//! - `table=1`: cards are on the table in the casino, where the player sits, and so does everybody in `with`. 1 is our
//!   turn, 2 is the end of the round and 3 is before it. With 4 all of them play the slots, 5 has
//!   the bunker open, and 6 shows what was in it. With 7 to 11 they pull shortly before the picture, or just as the
//!   clip begins: 7 loses, 8 is good, 10 a jackpot and 11 small. With 9 it is a hand of poker. `pulls=0.3`: they do
//!   so that many seconds into the clip. From 12 to 15 it is Top Dollah: 12 is his jackpot, 15 gives the stake back,
//!   and 13 and 14 are three keys. He is hit 6 and 10 seconds after the pull, up into his garage or back down, so
//!   `pulls=-5` shows the open driveway with its first choice, `pulls=-7` how he rolls, and `pulls=-9` the second one.
//!   With 10 everybody has the jackpot, to see it on several machines, and with 16 only the player, as in a real game.
//!   With 17 the player has split at the cards, and with 18 somebody else has just won at poker.
//!   19 is the next hand there, and with 20 one puts everything in and another gives up. `pulls=-0.8`: that happens so
//!   many seconds before the picture. With 21 the list of what beats what is open
//! - `job=1,2`: at the mall, the odd job of the first, second, third or fourth day, and how much of it is done.
//!   0 is before Phil has told us. With `talk` he says what it is
//! - `dj=1`: at the mall, the note about the song that begins, and with 2 the list of DJ Mulligan. More are in `Dj::pose`
//! - `points=500`: the style points that the player has
//! - `laps=1`: that far into Cut Up, which goes through the city by night on its second lap. Then come the
//!   mountain, the canyon, the boulevard and the rough side. With `chase` the Getaway there has that scenery
//! - `wheel=0,0;2,450;...`: how far the steering wheel is turned at which second of the clip, in degrees to the right, and
//!   `pedals=0,1,0;...` how far the gas and the brake are pressed
//! - `looks=0,0,0;1,1.2,-0.2;...`: how far to the right and up everybody looks at which second of the clip
//! - `speed=40`: always that fast. `turn=0.4` keeps the front wheels turned, and `boost`
//!   the flames on. `boost=1,2.5`: only from one second of the clip to another, and the tank runs dry over it
//! - `lift=X,Y,S`: the ball stays there, as seen from the car
//! - `meets=truck,X,S,SPEED,TURNED;...`: as the clip begins these are there, as seen from the car, and drive on by
//!   themselves. `evict` has the drivers of all cars among them thrown out
//! - `flung=X,Y,ACROSS,UP,ALONG`: the player flies off from there as the clip begins, at that many m/s
//! - `sparks=X,S,HOW MANY;...`: they fly from there just before the picture
//!
//! With `--film` clips are films with 60 pictures a second and sound, `NAME.mp4` and `NAME.wav`. That takes `ffmpeg`.

use std::{io::Write, process::{Child, Command, Stdio}, str::FromStr, sync::{Mutex, mpsc}, thread::JoinHandle, time::{Duration, Instant}};

use bevy::{app::AppExit, prelude::*, render::view::screenshot::{ScreenshotCaptured, save_to_disk}, time::TimeUpdateStrategy};
use protocol::Rule;
use sim::{CarKind, Event, Forecast, Harm, Kind, Life, Mode, Road};

use crate::{
    Burst, Game, MatchSetup,
    audio::{FILM_RATE, GameEvent, Take, FilmTape},
    bass::Bass,
    emotes::{Choice, Emotes, Shown},
    epic::Groove,
    hud::Hud,
    net::{Player, Remote, Request, Room, Session, Status},
    offscreen::Canvas,
    lot::{dj::Dj, jobs::Jobs},
    people::{Character, Slot, barks::{Barks, Who}, cast},
    scene::Still,
    settings::{Settings, View},
    shop,
    stroll::Actor,
    timing,
};

const RATE: u32 = FILM_RATE;
/// A clip has every third frame, unless it is a film.
const EVERY: u32 = 3;
/// Films take at least this long for a frame, so that a server of our own keeps up.
const LEAST: Duration = Duration::from_millis(14);

#[derive(Clone, Default)]
struct Card {
    name: String,
    race: bool,
    rain: bool,
    hud: bool,
    calm: bool,
    metric: bool,
    any: bool,
    empty: bool,
    talk: bool,
    brutal: bool,
    poised: bool,
    talks: bool,
    mouth: Option<[f32; 2]>,
    road: u8,
    seed: u64,
    traffic: usize,
    car: u8,
    driver: usize,
    dressed: String,
    wear: String,
    view: i32,
    taken: Option<(String, u32)>,
    at: f32,
    after: f32,
    clip: f32,
    from: Option<[f32; 7]>,
    to: Option<[f32; 7]>,
    spot: Option<[f32; 7]>,
    sees: String,
    tells: Vec<(f32, Event)>,
    ball: f32,
    x: Option<f32>,
    slide: f32,
    hole: usize,
    stand: Option<[f32; 3]>,
    rolled: Option<[f32; 2]>,
    lie: Option<[f32; 2]>,
    afoot: Option<[f32; 2]>,
    walks: Option<[f32; 6]>,
    beside: Option<u8>,
    punch: Option<f32>,
    /// Which way the driver looks: to the right and up.
    glance: Option<[f32; 2]>,
    /// How far away the camera is at a meet, as a share of the usual.
    zoom: Option<f32>,
    drive: Option<[f32; 4]>,
    trick: Vec<[f32; 4]>,
    roll: Option<[f32; 4]>,
    slides: Option<(bool, f32)>,
    rival: bool,
    time: u32,
    bots: u8,
    chase: bool,
    job: Option<[f32; 2]>,
    dj: u8,
    points: u32,
    on: String,
    pans: bool,
    rides: bool,
    slow: Option<[f32; 3]>,
    bass: Vec<f32>,
    does: String,
    bare: bool,
    clear: bool,
    act: String,
    hurt: sim::Damage,
    struck: Option<sim::Damage>,
    rule: Option<Rule>,
    with: Vec<[f32; 7]>,
    near: Vec<(Kind, [f32; 2])>,
    packed: f32,
    laps: u32,
    table: u32,
    pulls: Option<f32>,
    alone: bool,
    speed: f32,
    turn: f32,
    wheel: Vec<[f32; 2]>,
    /// From when to when in a clip they steer that far (or as the bot does for 2, and round a bend of dirt for 3), with that much gas and the handbrake (or off the bike for 2), and
    /// where the rider of a bike has their weight, as `Input::walk` has it.
    hands: Vec<[f32; 7]>,
    pedals: Vec<[f32; 3]>,
    looks: Vec<[f32; 3]>,
    boost: bool,
    faint: bool,
    boosts: Option<[f32; 2]>,
    lift: Option<[f32; 3]>,
    sparks: Vec<[f32; 3]>,
    meets: Vec<(Kind, [f32; 4])>,
    evict: bool,
    flung: Option<[f32; 5]>,
}

impl Card {
    fn read(line: &str) -> Result<Self, String> {
        fn number<T: FromStr>(text: &str) -> Result<T, String> {
            text.parse().map_err(|_| format!("{text:?} is no number that fits"))
        }
        fn numbers<const N: usize>(text: &str) -> Result<Option<[f32; N]>, String> {
            let numbers = text.split(',').map(number).collect::<Result<Vec<f32>, _>>()?;
            numbers.try_into().map(Some).map_err(|_| format!("{text:?} has to be {N} numbers"))
        }
        fn list<const N: usize>(text: &str) -> Result<Vec<[f32; N]>, String> {
            text.split(';').filter_map(|it| numbers(it).transpose()).collect()
        }
        fn rule(text: &str) -> Result<Rule, String> {
            Rule::EVERY.into_iter().find(|r| r.key() == text).ok_or(format!("{text:?} is no rule"))
        }
        fn near<const N: usize>(text: &str) -> Result<(Kind, [f32; N]), String> {
            let (kind, place) = text.split_once(',').unwrap_or((text, ""));
            let kind = match kind {
                "car" => Kind::Car,
                "van" => Kind::Van,
                "truck" => Kind::Truck,
                _ => return Err(format!("{kind:?} is nobody on the road")),
            };
            Ok((kind, numbers(place)?.unwrap_or([0.0; N])))
        }
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default().to_string();
        let mut c = Self { name, seed: 7, traffic: 1, after: 6.0, ..Self::default() };
        for word in words {
            let (what, value) = word.split_once('=').unwrap_or((word, ""));
            match what {
                "race" => c.race = true,
                "rain" => c.rain = true,
                "hud" => c.hud = true,
                "rival" => c.rival = true,
                "calm" => c.calm = true,
                "metric" => c.metric = true,
                "any" => c.any = true,
                "empty" => c.empty = true,
                "talk" => c.talk = true,
                "chase" => c.chase = true,
                "pans" => c.pans = true,
                "rides" => c.rides = true,
                "bare" => c.bare = true,
                "faint" => c.faint = true,
                "clear" => c.clear = true,
                "bots" => c.bots = number(value)?,
                "on" => c.on = value.into(),
                "slow" => c.slow = numbers(value)?,
                "bass" => c.bass = value.split(',').map(number).collect::<Result<_, _>>()?,
                "does" => c.does = value.into(),
                "brutal" => c.brutal = true,
                "poised" => c.poised = true,
                "talks" => c.talks = true,
                "mouth" => c.mouth = numbers(value)?,
                "road" => c.road = number(value)?,
                "seed" => c.seed = number(value)?,
                "traffic" => c.traffic = number(value)?,
                "car" => c.car = number(value)?,
                "driver" => c.driver = number(value)?,
                "dressed" => c.dressed = value.into(),
                "wear" => c.wear = value.replace(',', " "),
                "view" => c.view = number(value)?,
                "taken" => {
                    let (kind, style) = value.split_once(',').unwrap_or((value, "0"));
                    c.taken = Some((kind.into(), number(style)?));
                }
                "at" => c.at = number(value)?,
                "after" => c.after = number(value)?,
                "clip" => c.clip = number(value)?,
                "from" => c.from = numbers(value)?,
                "spot" => c.spot = numbers(value)?,
                "sees" => c.sees = value.into(),
                "tells" => c.tells = value.split(';').map(told).collect::<Result<_, _>>()?,
                "to" => c.to = numbers(value)?,
                "ball" => c.ball = number(value)?,
                "x" => c.x = Some(number(value)?),
                "slide" => c.slide = number(value)?,
                "hole" => c.hole = number(value)?,
                "stand" => c.stand = numbers(value)?,
                "rolled" => c.rolled = numbers(value)?,
                "lie" => c.lie = numbers(value)?,
                "afoot" => c.afoot = numbers(value)?,
                "walks" => c.walks = numbers(value)?,
                "beside" => c.beside = Some(number(value)?),
                "punch" => c.punch = Some(number(value)?),
                "dj" => c.dj = number(value)?,
                "points" => c.points = number(value)?,
                "job" => c.job = numbers(value)?,
                "glance" => c.glance = numbers(value)?,
                "zoom" => c.zoom = Some(number(value)?),
                "drive" => c.drive = numbers(value)?,
                "trick" => c.trick = list(value)?,
                "roll" => c.roll = numbers(value)?,
                "slides" => {
                    let (what, r) = value.split_once(',').unwrap_or((value, "13"));
                    c.slides = Some((what == "ring", number(r)?));
                }
                "time" => c.time = number(value)?,
                "act" => c.act = value.into(),
                "rule" => c.rule = Some(rule(value)?),
                "with" => c.with = list(value)?,
                "near" => c.near = value.split(';').map(near).collect::<Result<_, _>>()?,
                "packed" => c.packed = number(value)?,
                "laps" => c.laps = number(value)?,
                "table" => c.table = number(value)?,
                "pulls" => c.pulls = Some(number(value)?),
                "alone" => c.alone = true,
                "speed" => c.speed = number(value)?,
                "turn" => c.turn = number(value)?,
                "wheel" => c.wheel = list(value)?,
                "hands" => c.hands = list(value)?,
                "pedals" => c.pedals = list(value)?,
                "looks" => c.looks = list(value)?,
                "boost" if value.is_empty() => c.boost = true,
                "boost" => c.boosts = numbers(value)?,
                "lift" => c.lift = numbers(value)?,
                "sparks" => c.sparks = list(value)?,
                "meets" => c.meets = value.split(';').map(near).collect::<Result<_, _>>()?,
                "evict" => c.evict = true,
                "flung" => c.flung = numbers(value)?,
                "hurt" => c.hurt = crate::wear::parse(value),
                "struck" => c.struck = Some(crate::wear::parse(value)),
                _ => return Err(format!("{}: what is {word:?}?", c.name)),
            }
        }
        Ok(c)
    }

    /// What `hands` say.
    fn hand(w: &sim::World, &[_, _, steer, gas, brake, aside, ahead]: &[f32; 7]) -> sim::Input {
        let steer = if steer >= 3.0 {
            // On dirt, and round the bend whatever the back wheel does.
            let (c, v) = (&w.car, w.car.speed.max(5.0));
            let bend = w.road.curvature(c.s + v * 0.35) * w.road.gain(c.x, c.s);
            let asks = bend * v * v + ((-2.0 - c.x) * 1.2 - v * c.yaw.sin() * 1.9).clamp(-7.0, 7.0) + 9.81 * w.road.slope(c.x, c.s).0;
            (asks / 11.5 - (c.drift * asks.signum() - 0.3).max(0.0) * asks.signum() * 1.2).clamp(-1.0, 1.0)
        } else if steer >= 2.0 {
            sim::bot::drive(w).steer
        } else {
            steer
        };
        sim::Input { steer, throttle: gas, handbrake: brake > 0.0, door: brake >= 2.0 && w.foot.is_none(), walk: (aside, ahead), help: sim::Help::Normal, ..sim::Input::default() }
    }

    /// What the rider of a bike does so many seconds into the clip.
    fn stunt(&self, t: f32) -> sim::Input {
        let Some([_, _, push, help]) = self.trick.iter().find(|[from, to, ..]| (*from..*to).contains(&t)) else { return sim::Input::default() };
        sim::Input { trick: true, throttle: push.max(0.0), brake: (-push).max(0.0), help: sim::Help::ALL[*help as usize % 3], ..sim::Input::default() }
    }
}

/// What `tells` can say: a name, when, and the numbers that belong to it.
fn told(text: &str) -> Result<(f32, Event), String> {
    let mut parts = text.split(',');
    let name = parts.next().unwrap_or_default();
    let numbers: Vec<f32> = parts.filter_map(|n| n.parse().ok()).collect();
    let n = |i: usize| numbers.get(i).copied().unwrap_or(0.0);
    let event = match name {
        "drift" => Event::Drift(n(1), n(2)),
        "air" => Event::Flew(n(1), n(2), false),
        "clean" => Event::Flew(n(1), n(2), true),
        "wall" => Event::WallPass(0.3, n(1)),
        "cut" => Event::CutUp(0.6, false, n(1)),
        "last" => Event::CutUp(0.2, false, n(1)),
        "threaded" => Event::CutUp(0.6, true, n(1)),
        "near" => Event::NearMiss(0.3, n(1)),
        "door" => Event::Stunt(sim::studio::Trick::Door, n(1)),
        "star" => Event::Stunt(sim::studio::Trick::Star, n(1)),
        "carry" => Event::Stunt(sim::studio::Trick::CarryOn, n(1)),
        "wingman" => Event::Stunt(sim::studio::Trick::Wingman, n(1)),
        "wheelie" => Event::Trick(sim::Move::Wheelie, n(1), n(2)),
        "endo" => Event::Trick(sim::Move::Endo, n(1), n(2)),
        "backflip" => Event::Trick(sim::Move::Backflip, n(1), n(2)),
        "frontflip" => Event::Trick(sim::Move::Frontflip, n(1), n(2)),
        "stroke" => Event::StyleStroke,
        "hit" => Event::Hit(n(1)),
        "crash" => Event::Crash,
        "thrown" => Event::Died,
        "borrowed" => Event::GotIn,
        "sunk" => Event::Sunk(n(1) as u8, n(2) as u32),
        "next" => Event::NextHole(n(1) as u8),
        _ => return Err(format!("nothing happens that is called {name:?}")),
    };
    Ok((n(0), event))
}

#[derive(Resource)]
struct Rack {
    folder: String,
    cards: Vec<Card>,
    /// Which one is being taken, and how many frames it has had.
    now: usize,
    frame: u32,
    /// Whether the first one has been taken before.
    warm: bool,
    /// Told when it changes, to find the second at which a clip should begin.
    life: Life,
    /// So many frames nothing is asked for, until the menus have seen that a made up match is over.
    rests: u32,
    /// The game as another player has it.
    rival: Option<sim::World>,
    /// The line that somebody slides along, and where on it they are.
    slides: Option<(crate::drifter::Line, usize)>,
    /// Clips are films.
    films: bool,
    film: Option<Film>,
    writers: Vec<JoinHandle<()>>,
    /// When the last frame was.
    last: Instant,
}

/// Hands pictures to `ffmpeg`, in order.
struct Film {
    pictures: mpsc::SyncSender<(u32, Vec<u8>)>,
}

impl Film {
    fn begin(name: String, size: UVec2) -> (Self, JoinHandle<()>) {
        let (pictures, waiting) = mpsc::sync_channel::<(u32, Vec<u8>)>(8);
        let writer = std::thread::spawn(move || {
            let mut ffmpeg = encoder(&name, size);
            let mut pipe = ffmpeg.stdin.take().expect("it has one");
            let (mut early, mut next) = (std::collections::BTreeMap::new(), 0);
            for (n, picture) in waiting {
                early.insert(n, picture);
                while let Some(picture) = early.remove(&next) {
                    next += 1;
                    if let Err(e) = pipe.write_all(&picture) {
                        panic!("ffmpeg does not take the pictures of {name}: {e}");
                    }
                }
            }
            drop(pipe);
            println!("{name}: {next} pictures, {:?}", ffmpeg.wait());
        });
        (Self { pictures }, writer)
    }
}

/// Nearly without loss, as it will be cut and saved again.
fn encoder(name: &str, size: UVec2) -> Child {
    let size = format!("{}x{}", size.x, size.y);
    let from = ["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-"];
    let colors = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p";
    let to = ["-vf", colors, "-c:v", "libx264", "-preset", "veryfast", "-crf", "11", "-g", "30", "-threads", "6"];
    let marks = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"];
    Command::new("ffmpeg").args(from).args(to).args(marks).arg(name).stdin(Stdio::piped()).spawn().expect("films need ffmpeg")
}

pub fn plugin(app: &mut App, list: &str, folder: String, only: &str, films: bool) {
    let text = std::fs::read_to_string(list).unwrap_or_else(|e| panic!("Could not read {list}: {e}"));
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && l.starts_with(only));
    let cards = lines.map(Card::read).collect::<Result<Vec<_>, _>>().unwrap_or_else(|e| panic!("{list}: {e}"));
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    app.insert_resource(Rack { folder, cards, now: 0, frame: 0, warm: false, life: Life::Alive, rests: 0, rival: None, slides: None, films, film: None, writers: Vec::new(), last: Instant::now() })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / RATE))
        .add_systems(First, take)
        .add_systems(Update, people)
        .add_systems(Update, look.after(crate::glide::show).before(crate::scene::Draw))
        .add_systems(Update, air.after(crate::epic::smoke::tires).before(crate::epic::puffs::Drawn))
        .add_systems(Last, (hear, notes))
        .add_systems(Update, guest.after(crate::net::Receive).after(crate::glide::show).before(crate::emotes::run).before(crate::scene::Draw))
        .add_systems(PostUpdate, clear.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
}

/// Hides those beside the road if the card says so.
fn people(rack: Res<Rack>, mut all: Query<&mut Visibility, With<crate::crowd::Stand>>) {
    let hides = rack.cards.get(rack.now).is_some_and(|c| c.empty);
    for mut it in &mut all {
        it.set_if_neq(if hides { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// The other player, whom the connection would have cleared away.
fn guest(mut rack: ResMut<Rack>, mut session: ResMut<Session>, mut game: ResMut<Game>) {
    if let Some(theirs) = &rack.rival {
        session.status = crate::net::Status::Playing;
        session.remotes = vec![seen(theirs)];
        let mut ball = sim::Guest::new(1);
        ball.ball = theirs.ball;
        game.world.guests = vec![ball];
    }
    if rack.frame == 0 && session.room.as_ref().is_some_and(|r| r.code.is_empty()) {
        // Those of the card before. Leaving would begin something else.
        rack.rests = 5;
        (session.status, session.room) = (Status::Offline, None);
        session.remotes.clear();
        return;
    }
    let Some(card) = rack.cards.get(rack.now).filter(|_| rack.frame > 0) else { return };
    // The rules have had their say about these by now.
    if card.boost || card.speed > 0.0 {
        game.world.car.boosting = card.boost;
    }
    if card.turn != 0.0 {
        game.world.car.steered = card.turn;
    }
    if card.with.is_empty() && !card.rival {
        return;
    }
    let w = &game.world;
    session.status = Status::Playing;
    // Whoever drives needs a place in the room, or nobody is seen at the wheel.
    let mut drivers: Vec<f32> = card.with.iter().map(|it| it[6]).collect();
    if card.rival {
        drivers = vec![card.driver as f32 + 1.0];
    } else {
        session.remotes = (1..).zip(&card.with).map(|(id, &[car, x, s, turned, steers, leans, _])| Remote {
            id,
            slot: id,
            kind: CarKind::from_index(car as u8),
            car: if card.beside == Some(1) { sim::Vec3 { x, y: 0.0, s } } else { sim::Vec3 { x: w.car.x + x, y: 0.0, s: w.car.s + s } },
            car_speed: w.car.speed,
            drift: turned,
            steered: steers,
            lean: leans,
            up: if w.road.is_dirt() { w.road.floor(w.car.x + x, w.car.s + s) } else { 0.0 },
            boosting: card.boost,
            ride: w.own(id.into()),
            ball: sim::Vec3 { x: 0.0, y: 0.0, s: -400.0 },
            solid: !card.faint,
            ..default()
        }).collect();
    }
    if !card.wear.is_empty() {
        // Or these would be cars from the garage as it built them.
        session.remotes.iter().for_each(|r| game.world.set_player(r.id.into(), r.kind, u32::from(r.id) + 1));
    }
    let t = rack.frame.saturating_sub(1) as f32 / RATE as f32 - card.after;
    for r in &mut session.remotes {
        if let Some(struck) = card.struck.filter(|_| t >= 0.25) {
            r.damage = struck;
        }
        if !card.wheel.is_empty() {
            r.steered = (between::<2, 1>(&card.wheel, t)[0].to_radians() / 3.0).clamp(-2.7, 2.7);
        }
        if !card.looks.is_empty() {
            r.gaze = between(&card.looks, t).into();
        }
        if !card.pedals.is_empty() {
            // Nothing is sent but how fast they go.
            let steps = (t.max(0.0) * 60.0) as usize;
            r.car_speed += (0..steps).map(|i| between(&card.pedals, i as f32 / 60.0)).map(|[gas, brake]: [f32; 2]| ((gas - 0.35) * 9.0 - brake * 12.0) / 60.0).sum::<f32>();
        }
    }
    if let Some(host) = card.beside {
        // Their own car, or one that they have from the road.
        let taken = card.taken.as_ref().and_then(|(kind, style)| borrowed(&mut game.world, kind, *style));
        let w = &game.world;
        let vehicle = taken.unwrap_or(w.own(host.into()));
        if let Some(r) = session.remotes.iter_mut().find(|r| r.id == host && taken.is_some()) {
            (r.ride, r.kind) = (vehicle, w.traffic.vehicles[vehicle as usize].kind.car());
        }
        let sits = |x: f32, s: f32, yaw: f32| Some(sim::Walker { act: sim::Act::Riding(vehicle), ..sim::Walker::at(x, s, yaw) });
        for r in session.remotes.iter_mut().filter(|r| r.id != host) {
            r.foot = sits(w.car.x, w.car.s, w.car.yaw);
        }
        if let Some(r) = session.remotes.iter().find(|r| r.id == host) {
            let body = r.sits_in().body();
            if taken.is_none() {
                game.world.set_player(host.into(), r.kind, u32::from(host) + 1);
            }
            game.world.driven = vec![sim::Driven { vehicle, slot: host, body, seat: true }];
            game.world.foot = sits(body.x, body.s, body.yaw);
        }
    }
    let players = |id: u8, driver: f32| Player {
        id,
        who: None,
        name: String::new(),
        color: id,
        car: CarKind::Coupe,
        driver: cast::look(driver as usize),
        plate: default(),
        wear: shop::Wear::default().tuned(shop::Wear::from_text(&card.wear).tune()),
        cuts: 0,
        rival: None,
        bot: true,
        ready: true,
        connected: true,
        away: false,
        reading: false,
        suggests: None,
        deaths: 0,
        playing: true,
        watching: false,
        wins: 0,
        card: default(),
        best: 0,
        points: default(),
        result: None,
    };
    if session.room.is_none() {
        session.room = Some(Room {
            code: String::new(),
            you: 0,
            host: 1,
            setup: default(),
            green: None,
            night: None,
            players: std::iter::once(players(0, card.driver as f32)).chain((1..).zip(&drivers).map(|(id, driver)| players(id, *driver))).collect(),
            hear: default(),
            name: String::new(),
            locked: false,
            seats: 4,
            bots: default(),
            counts: false,
            heist: None,
            table: None,
            poker: None,
            slots: Vec::new(),
            dj: None,
            hole: None,
            settled: vec![],
            closes: false,
        });
    }
    if card.table > 0 {
        let others = card.with.len() as u8;
        // The signs over the cards are for whoever is inside.
        let (x, s) = if matches!(card.table, 9 | 18..=21) { sim::casino::POKER_STOOLS[0] } else { sim::casino::STOOLS[1] };
        game.world.foot = Some(sim::Walker::at(x, s, 0.0));
        for (r, (x, s)) in session.remotes.iter_mut().zip([0, 2, 3].map(|i| sim::casino::STOOLS[i])) {
            r.foot = Some(sim::Walker::at(x, s, 0.0));
        }
        if let Some(room) = &mut session.room {
            room.you = 0;
            for (player, name) in room.players.iter_mut().zip(["", "Mia", "Theo", "WWWWWWWWWWWWWWWW"]) {
                player.name = name.into();
            }
            let until = game.world.tick + 8 * sim::TICK_RATE;
            // In a clip the hand still goes on at first.
            let ends = card.clip == 0.0 && card.pulls.is_none() || rack.frame as f32 / RATE as f32 > card.after + card.pulls.unwrap_or(1.0);
            if matches!(card.table, 9 | 18..=21) {
                (room.poker, room.hole) = (Some(protocol::poker::Table { until, ..crate::lot::casino::poker_sample(others, card.table, ends) }), Some([protocol::cards::Card(0), protocol::cards::Card(13)]));
            } else if card.table > 3 && card.table != 17 {
                // Three albatrosses for the player, and nothing for whoever sits beside them.
                room.slots = (0..=others).map(|i| protocol::slots::Play { player: i, machine: 3 + i, pull: card.table + 1, stops: [0, i * 4, i * 7], ..default() }).collect();
                if (12..16).contains(&card.table) {
                    use protocol::slots::{DRIVE, PUTT, Roll, rolls};
                    let since = rack.frame as f32 / RATE as f32 - card.after - card.pulls.unwrap_or(if card.clip > 0.0 { 0.0 } else { -2.9 });
                    let play = &mut room.slots[0];
                    (play.machine, play.pull) = (sim::casino::DOLLAH as u8, 99 + u32::from(since > 0.0));
                    play.stops = match card.table { 12 => [0; 3], 15 => [1, 2, 0], _ => [2, 1, 1] };
                    if matches!(card.table, 13 | 14) && (0.0..14.5).contains(&since) {
                        let up = card.table == 13;
                        let (begins, clubs) = if up { (5, [DRIVE, DRIVE]) } else { (4, [PUTT, DRIVE]) };
                        let hits = usize::from(since > 6.0) + usize::from(since > 10.0);
                        let at = |hits: usize| clubs[..hits].iter().fold(begins, |at, far| rolls(at, *far, up));
                        let before = hits.saturating_sub(1);
                        play.roll = Some(Roll { hits: hits as u8, at: at(hits) as u8, from: at(before) as u8, hard: hits > 0 && clubs[before] == DRIVE, until: game.world.tick + 9 * sim::TICK_RATE });
                    }
                } else if card.table > 6 {
                    let pulled = rack.frame as f32 > (card.after + card.pulls.unwrap_or(if card.clip > 0.0 { -2.0 } else { -2.9 })) * RATE as f32;
                    let stops = match card.table { 7 => [1, 3, 7], 8 => [3, 8, 12], 10 | 16 => [0, 0, 0], _ => [0, 0, 3] };
                    // The jackpot is for everybody, to see it on several kinds of machines.
                    for play in room.slots.iter_mut().take(if card.table == 10 { 4 } else { 1 }) {
                        (play.stops, play.pull) = (stops, 99 + u32::from(pulled));
                    }
                } else if card.table > 4 {
                    use protocol::slots::{Bunker, Find};
                    let picked = (card.table > 5).then_some((2, [Find::Boot, Find::Points, Find::Ball]));
                    (room.slots[0].stops, room.slots[0].bunker) = ([2, 6, 9], Some(Bunker { dig: 0, won: if card.table > 5 { 8 } else { 2 }, picked, until: 0 }));
                }
            } else {
                room.table = Some(protocol::cards::Table { until, ..crate::lot::casino::table::sample(if ends { card.table } else { 1 }, others) });
            }
        }
    }
}

/// Puts the traffic and the ball where the card wants them.
fn arrange(card: &Card, w: &mut sim::World) {
    if card.speed > 0.0 {
        // The bot is not asked.
        (w.car.speed, w.boost) = (card.speed, 0.0);
    }
    w.set_twist(card.rule.and_then(|rule| protocol::Silly { rule, leader: 0 }.twist(0)));
    if card.boost {
        w.boost = 1.0;
    }
    if let Some([x, y, s]) = card.lift {
        w.ball.pos = sim::Vec3 { x: w.car.x + x, y, s: w.car.s + s };
        w.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: w.car.speed };
    }
    if let Some(run) = w.cut.as_mut().filter(|_| card.laps > 0) {
        run.laps = card.laps;
    }
    if card.near.is_empty() && card.packed == 0.0 && !card.alone {
        return;
    }
    let (car, time, own) = ((w.car.x, w.car.s, w.car.speed), w.time, w.own(0) as usize);
    let mut places: Vec<(usize, f32, f32)> = Vec::new();
    let vehicles = &w.traffic.vehicles[..own];
    for &(kind, [x, s]) in &card.near {
        let free = (0..own).find(|&i| vehicles[i].kind == kind && vehicles[i].speed > 0.0 && !places.iter().any(|p| p.0 == i));
        places.extend(free.map(|i| (i, car.0 + x, car.1 + s)));
    }
    let placed: Vec<usize> = places.iter().map(|p| p.0).collect();
    let others = (0..own).filter(|i| !placed.contains(i));
    if card.alone {
        places.extend(others.map(|i| (i, 0.0, car.1 - 400.0)));
    } else if card.packed > 0.0 {
        // Each lane is filled from behind, and nobody stands in another or in the car.
        let mut ends: [f32; sim::LANES] = std::array::from_fn(|lane| car.1 - 40.0 - 3.1 * lane as f32);
        for i in others {
            // Those on the left come towards us.
            let half = sim::LANES / 2;
            let lane = i % half + if vehicles[i].speed > 0.0 { half } else { 0 };
            let (x, half) = (sim::lane_x(lane), vehicles[i].kind.size().2);
            let mut s = ends[lane] + half;
            if (x - car.0).abs() < 2.5 && (s - car.1).abs() < half + 5.0 {
                s = car.1 + half + 6.0;
            }
            ends[lane] = s + half + card.packed * (0.6 + 0.8 * ((i * 37 % 17) as f32 / 16.0));
            places.push((i, x, s));
        }
    }
    for (i, x, s) in places {
        let gone = s - w.traffic.position(i, time);
        let v = &mut std::sync::Arc::make_mut(&mut w.traffic.vehicles)[i];
        v.x = x;
        v.start += (f64::from(gone) * sim::UNITS as f64) as i64;
        // Those that go along with the car stay where they are.
        if v.speed > 0.0 && car.2 != v.speed {
            v.start -= (f64::from(car.2 - v.speed) * f64::from(time) * sim::UNITS as f64) as i64;
            v.speed = car.2;
        }
    }
}

/// Puts the player into a vehicle from the road, as if they had taken it.
fn hand_over(w: &mut sim::World, kind: &str, style: u32) {
    let Some(i) = borrowed(w, kind, style) else { return };
    let (x, s, speed) = (w.car.x, w.car.s, w.car.speed);
    w.car = sim::Car::new(w.traffic.vehicles[i as usize].kind.car());
    (w.car.x, w.car.s, w.car.speed) = (x, s, speed);
    w.drive_off(i);
    w.ride = i;
}

/// One of them from the road, in that style.
fn borrowed(w: &mut sim::World, kind: &str, style: u32) -> Option<u32> {
    let own = w.own(0);
    let found = (0..own).find(|&i| match (kind, w.traffic.vehicles[i as usize].kind) {
        ("club", _) => crate::rough::crew::style(w, i).is_some(),
        ("van", kind) => kind == Kind::Van,
        ("truck", kind) => kind == Kind::Truck,
        ("taxi", kind) => kind == Kind::Taxi,
        (_, kind) => kind == Kind::Car && crate::rough::crew::style(w, i).is_none(),
    });
    match found {
        Some(i) => std::sync::Arc::make_mut(&mut w.traffic.vehicles)[i as usize].color = style,
        None => println!("there is no {kind} on this road"),
    }
    found
}

/// Puts vehicles in the way, and throws the player at them. Returns the cars among those.
fn stage(card: &Card, w: &mut sim::World) -> Vec<u32> {
    let (car, own) = (w.car.body(), w.own(0));
    let mut free: Vec<u32> = (0..own).filter(|&i| w.traffic.vehicles[i as usize].speed > 0.0 && !crate::foot::runs(i)).collect();
    let mut cars = Vec::new();
    for &(kind, [x, s, speed, yaw]) in &card.meets {
        let at = free.iter().position(|&i| w.traffic.vehicles[i as usize].kind == kind);
        let Some(vehicle) = at.map(|at| free.remove(at)) else { continue };
        if kind == Kind::Car {
            cars.push(vehicle);
        }
        let (half_width, _, half_length) = kind.size();
        let (x, s, yaw) = (car.x + x, car.s + s, yaw + if speed < 0.0 { std::f32::consts::PI } else { 0.0 });
        let y = w.ground(x, s);
        let (vx, vs) = (speed.abs() * yaw.sin(), speed.abs() * yaw.cos());
        let body = sim::Body { x, y, s, yaw, vx, vs, spin: 0.0, half_width, half_length, mass: kind.mass() };
        // Whoever stands across the road has given up on it.
        let wrecked = (yaw.sin().abs() > 0.3 || speed == 0.0).then_some(0.0);
        w.put(sim::Loose { vehicle, body, rise: 0.0, roll: 0.0, roll_speed: 0.0, wrecked, accel: 0.0, aim: x, empty: None });
    }
    if let Some([x, y, vx, vy, vs]) = card.flung {
        w.abandon(w.ride, car, w.car.damage);
        let (x, s) = (car.x + x, car.s);
        let act = sim::Act::Tumbling(0.0);
        w.foot = Some(sim::Walker { y: w.ground(x, s) + y, vx, vy, vs, act, safe: 0.8, ..sim::Walker::at(x, s, vx.atan2(vs)) });
    }
    cars
}

/// The sound of one more picture.
fn hear(tape: Res<FilmTape>) {
    if let Some(tape) = &tape.0 {
        let _ = tape.send(Take::Picture);
    }
}

/// Says what happens in a film and when, for whoever cuts it.
fn notes(rack: Res<Rack>, mut events: MessageReader<GameEvent>) {
    let Some(card) = rack.cards.get(rack.now).filter(|_| rack.film.is_some()) else { return events.clear() };
    let t = rack.frame.saturating_sub(1) as f32 / RATE as f32 - card.after;
    for GameEvent(event) in events.read() {
        if !matches!(event, Event::Scrape | Event::Overtook(_) | Event::Rub(_)) {
            println!("{} {t:.2} {event:?}", card.name);
        }
    }
}

/// What a list of seconds and numbers says for some second, softly from one to the next.
fn between<const N: usize, const M: usize>(list: &[[f32; N]], t: f32) -> [f32; M] {
    let next = list.iter().position(|it| it[0] > t).unwrap_or(list.len());
    let (from, to) = (&list[next.saturating_sub(1)], &list[next.min(list.len() - 1)]);
    let part = ((t - from[0]) / (to[0] - from[0]).max(0.001)).clamp(0.0, 1.0);
    let part = part * part * (3.0 - 2.0 * part);
    std::array::from_fn(|i| from[i + 1] + (to[i + 1] - from[i + 1]) * part)
}

/// Points the camera where the card says, once everything is where it is in this picture.
fn look(rack: Res<Rack>, mut game: ResMut<Game>, session: Res<Session>, mut still: ResMut<Still>, mut controls: ResMut<crate::input::Controls>, mut playing: ResMut<crate::lot::casino::table::Playing>) {
    let Some(card) = rack.cards.get(rack.now) else { return };
    playing.ranks = card.table == 21;
    if let Some(zoom) = card.zoom {
        controls.zoom_to(zoom);
    }
    if let Some(way) = card.glance {
        controls.glance = way.into();
        if let Some(seat) = game.world.foot.filter(|_| card.beside.is_some()) {
            controls.orbit = Vec2::new(seat.yaw + way[0], way[1] - 0.12);
        }
    }
    // What `take` counts is one ahead by now.
    let t = rack.frame.saturating_sub(1) as f32 / RATE as f32;
    let part = ((t - card.after) / card.clip.max(0.01)).clamp(0.0, 1.0);
    if !card.wheel.is_empty() {
        let [turned] = between(&card.wheel, t - card.after);
        controls.turned = f32::to_radians(turned);
        game.world.car.steered = (controls.turned / 3.0).clamp(-sim::LOCK, sim::LOCK);
    }
    if let Some((line, at)) = &rack.slides
        && card.slides.is_some()
    {
        // A head takes a moment to come round.
        let way = crate::drifter::eyes(line, &game.world.car, *at);
        controls.glance.x += (way - controls.glance.x) * 0.12;
    }
    if !card.looks.is_empty() {
        let way = Vec2::from(between::<3, 2>(&card.looks, t - card.after));
        controls.glance = way;
        controls.orbit = way + Vec2::X * game.world.foot.map_or(0.0, |f| f.yaw);
    }
    if !card.pedals.is_empty() {
        game.pressed = between(&card.pedals, t - card.after).into();
    }
    let w = &game.world;
    let car = || sim::Vec3 { x: w.car.x, y: if w.road.tumbles() { w.car.fall.y } else { 0.0 }, s: w.car.s };
    let other = |id: u8| session.remotes.iter().find(|r| r.id == id).map(|r| r.car);
    let what = match &*card.on {
        "ball" => w.ball.pos,
        "foot" => w.foot.map_or_else(car, |f| sim::Vec3 { x: f.x, y: f.y, s: f.s }),
        "robber" => w.chase.and_then(|c| other(c.robber)).unwrap_or_else(car),
        nth => nth.parse::<usize>().ok().and_then(|n| session.remotes.get(n.checked_sub(1)?)).map_or_else(car, |r| r.car),
    };
    still.0 = match (card.spot, card.from) {
        (Some([x, y, s, to_x, to_y, to_s, wide]), _) if card.pans => Some([x, y, s, what.x + to_x, what.y + to_y, what.s + to_s, wide]),
        (Some(spot), _) => Some(spot),
        (_, Some(from)) => {
            let to = card.to.unwrap_or(from);
            let [x, y, s, to_x, to_y, to_s, wide]: [f32; 7] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part);
            let (sin, cos) = if card.rides { (w.car.yaw + w.car.drift).sin_cos() } else { (0.0, 1.0) };
            let turned = |x: f32, s: f32| (x * cos + s * sin, s * cos - x * sin);
            let ((x, s), (to_x, to_s)) = (turned(x, s), turned(to_x, to_s));
            Some([what.x + x, what.y + y, what.s + s, what.x + to_x, what.y + to_y, what.s + to_s, wide])
        }
        _ => None,
    };
}

fn take(
    mut commands: Commands,
    mut rack: ResMut<Rack>,
    mut game: ResMut<Game>,
    mut settings: ResMut<Settings>,
    canvas: Res<Canvas>,
    (time, tape, groove): (Res<Time<Real>>, Res<FilmTape>, Res<Groove>),
    (mut pace, mut emotes, mut session): (ResMut<TimeUpdateStrategy>, ResMut<Emotes>, ResMut<Session>),
    mut requests: MessageWriter<Request>,
    (mut exit, warming): (MessageWriter<AppExit>, Res<crate::warm::Warming>),
    mut events: MessageWriter<GameEvent>,
    (mut jobs, mut barks, mut dj, mut bass): (ResMut<Jobs>, ResMut<Barks>, ResMut<Dj>, ResMut<Bass>),
) {
    let rack = &mut *rack;
    if rack.films {
        std::thread::sleep(LEAST.saturating_sub(rack.last.elapsed()));
        rack.last = Instant::now();
        crate::net::film(time.last_update().unwrap_or(rack.last));
    }
    if rack.rests > 0 {
        rack.rests -= 1;
        return;
    }
    // A match has to come about first.
    let plays = rack.cards.get(rack.now).is_none_or(|c| c.bots == 0) || session.status == Status::Playing;
    if rack.frame == 1 && !plays {
        // Nobody looks at the window, and without a bot that would pause it.
        game.bot = true;
        return;
    }
    let frame = rack.frame;
    rack.frame += 1;
    let Some(card) = rack.cards.get(rack.now) else {
        // The last pictures are still being written.
        if frame > 240 && rack.writers.iter().all(JoinHandle::is_finished) {
            exit.write(AppExit::Success);
        }
        return;
    };
    if frame == 0 {
        crate::people::rig::POISED.store(card.poised, std::sync::atomic::Ordering::Relaxed);
        crate::people::rig::CHATTER.store(card.talks, std::sync::atomic::Ordering::Relaxed);
        *crate::people::rig::HELD.lock().unwrap() = card.mouth.map(|[open, wide]| (open, wide));
        settings.car = CarKind::from_index(card.car);
        settings.style_points = card.points;
        settings.driver = Character::from_text(&format!("{};{}", cast::look(card.driver).to_text(), card.dressed));
        settings.looks = default();
        settings.view = View::Chase.step(card.view);
        settings.units = if card.metric { crate::settings::Units::Metric } else { crate::settings::Units::Standard };
        settings.effects = if card.calm { crate::Effects::Reduced } else { crate::Effects::Full };
        (settings.commentator, settings.drivers_talk) = (card.talk, card.talk);
        if rack.films {
            settings.music = 0.0;
        }
        emotes.me = None;
        let mut outfit = settings.outfit();
        card.wear.split_whitespace().filter_map(shop::find).for_each(|i| outfit.put_on(i));
        card.wear.split_whitespace().filter_map(shop::read_mix).for_each(|color| outfit.wear.mix(color));
        outfit.wear = outfit.wear.tuned(shop::Wear::from_text(&card.wear).tune());
        settings.set_outfit(outfit);
        // On all of them, as a round may be one in a cart.
        CarKind::GARAGE.into_iter().for_each(|car| settings.looks.put(car, outfit.wear));
        let setup = MatchSetup {
            mode: if card.race { Mode::Race } else { Mode::Golf },
            road: Road::from_index(card.road),
            seed: card.seed,
            density: card.traffic,
            harm: if card.brutal { Harm::Brutal } else { Harm::Normal },
            weather: if card.rain { Forecast::Rain } else { Forecast::Clear },
            carts: !card.any,
            chase: card.chase,
            begins: if card.chase { (card.laps % u32::from(protocol::SCENERIES)) as u8 } else { 0 },
            silly: card.rule.map(|rule| protocol::Silly { rule, leader: 0 }),
            contact: card.bots > 0,
            ..default()
        }
        .tidy();
        if card.bots > 0 {
            let car = settings.car;
            settings.car = setup.car(car);
            requests.write(Request::Alone(setup, protocol::Bots { count: card.bots, skill: protocol::Skill::Normal }));
            return;
        }
        if session.status != Status::Offline {
            requests.write(Request::Leave);
        }
        // The next car is not in the middle of what flew about here.
        game.bursts.clear();
        game.adrift = false;
        game.at = (card.at > 0.0).then_some(card.at);
        match &*card.act {
            "encore" => {
                game.begin_encore(setup, settings.car);
                // Or it waits for somebody to look.
                game.bot = true;
            }
            _ => game.begin(setup, settings.car, true),
        }
        if let Some((kind, style)) = card.taken.as_ref().filter(|_| card.beside.is_none()) {
            hand_over(&mut game.world, kind, *style);
        }
        // Crashes behind the menus have no replay.
        game.backdrop = card.act.is_empty() && card.job.is_none() && card.dj == 0;
        if card.at > 0.0 {
            game.world.car.speed = 40.0;
            if game.world.road.is_dirt() {
                game.world.car.fall.y = game.world.road.floor(game.world.car.x, game.world.car.s);
            }
        }
        game.world.car.damage = card.hurt;
        if card.ball != 0.0 {
            game.world.drop_ball(card.ball);
        }
        game.actor = match &*card.act {
            "doom" => Some(Actor::doomed()),
            "stroll" => Some(Actor::default()),
            _ => None,
        };
        if let Some([x, s, .., shoes]) = card.walks {
            if settings.driver.pick(Slot::Shoes).part != shoes as u8 {
                settings.driver.wear_part(Slot::Shoes, shoes as u8);
            }
            game.world.phase = sim::Phase::Playing;
            game.world.car.speed = 0.0;
            let s = game.world.car.s + s;
            game.world.foot = Some(sim::Walker { y: game.world.ground(x, s), ..sim::Walker::at(x, s, 0.0) });
        }
        if let Some([.., help]) = card.trick.first() {
            // Another one than they ride off with would not count.
            settings.handling = sim::Help::ALL[*help as usize % 3];
        }
        if card.act == "intro" {
            game.world.show_intro();
        }
        if card.hole > 0 {
            game.world.phase = sim::Phase::Playing;
            game.world.go_to_hole(card.hole - 1, 0);
        }
    }
    if let Some([day, on]) = card.job {
        jobs.show(day as u32, on as usize);
        if frame == 2 && card.talk && let Some(moment) = jobs.told() {
            barks.say(Who::Phil, moment);
        }
    }
    if card.dj > 0 {
        dj.pose(card.dj);
    }
    if card.bots > 0 {
        game.bot = true;
    }
    let (begins, sent) = ((card.after * RATE as f32) as u32, card.drive.is_some() || card.roll.is_some());
    if card.rival {
        hold(card, &mut game.world);
        if frame == 0 {
            rack.rival = None;
        } else if frame == begins {
            let mut theirs = game.world.clone();
            send(card, &mut theirs);
            rack.rival = Some(theirs);
        }
        if let Some(theirs) = &mut rack.rival {
            for _ in 0..sim::TICK_RATE / RATE {
                let input = if !card.trick.is_empty() { card.stunt((frame - begins) as f32 / RATE as f32) } else if comes_to(theirs) { sim::bot::drive(theirs) } else { sim::Input::default() };
                theirs.step(input, &mut Vec::new());
            }
        }
    } else if frame < begins || !sent {
        hold(card, &mut game.world);
    } else if frame == begins {
        (game.bot, game.adrift) = (false, true);
        send(card, &mut game.world);
    } else if game.adrift && card.trick.is_empty() && comes_to(&game.world) {
        (game.bot, game.adrift) = (true, false);
    }
    let t = (frame as f32 - begins as f32) / RATE as f32;
    let hands = card.hands.iter().find(|[from, to, ..]| (*from..*to).contains(&t));
    game.script = (!card.trick.is_empty() && !card.rival && frame >= begins).then(|| card.stunt((frame - begins) as f32 / RATE as f32));
    if let Some(hands) = hands {
        game.script = Some(Card::hand(&game.world, hands));
    }
    if let Some([_, _, across, along, run, _]) = card.walks {
        game.world.boost = 1.0;
        let punch = card.punch.is_some_and(|at| frame == (at * RATE as f32) as u32);
        game.script = Some(sim::Input { walk: (across, along), run: run > 0.0, punch, ..sim::Input::default() });
    }
    if let Some((ring, r)) = card.slides {
        use crate::drifter::{Hands, Line};
        let hands = if ring { Hands::RING } else { Hands::LAMPS };
        if frame == 0 {
            let line = if ring { Line::ring(r) } else { Line::lamps(r) };
            let car = &mut game.world.car;
            [car.x, car.s, car.yaw] = line.start(0);
            car.speed = hands.speed;
            rack.slides = Some((line, 0));
        }
        if let Some((line, at)) = &mut rack.slides {
            let (input, now) = crate::drifter::drive(line, &hands, &game.world.car, *at, crate::drifter::restless(frame as f32 / RATE as f32));
            *at = now;
            game.script = Some(input);
        }
    }
    let t = frame as f32 / RATE as f32;
    if game.world.life != rack.life {
        rack.life = game.world.life;
        println!("{} at {t:.1} s: {:?}", card.name, rack.life);
    }
    if card.slide != 0.0 {
        // Into it within a second, and it moves a little, as a slide does.
        let car = &mut game.world.car;
        car.drift = card.slide * (t.min(1.0) + 0.12 * (t * 2.3).sin());
        car.wheelspin = 1.0;
        car.steered = -car.drift * 0.8;
    }
    if let Some(x) = card.x {
        let car = &mut game.world.car;
        car.x += (x - car.x) * if frame == 0 { 1.0 } else { 0.08 };
    }
    arrange(card, &mut game.world);
    if let Some([from, to]) = card.boosts {
        // The bot boosts as long as there is some.
        let part = (t - card.after - from) / (to - from);
        game.world.boost = if (0.0..1.0).contains(&part) { 1.0 - 0.94 * part } else { 0.0 };
    }
    if frame == begins && !(card.meets.is_empty() && card.flung.is_none()) {
        (game.bot, game.adrift) = (false, true);
        game.world.car.speed = 0.0;
        let cars = stage(card, &mut game.world);
        events.write_batch(cars.into_iter().filter(|_| card.evict).map(|vehicle| GameEvent(Event::Evicted(vehicle))));
    }
    if (begins.saturating_sub(8)..begins).contains(&frame) && frame % 3 == 0 {
        let (x, s) = (game.world.car.x, game.world.car.s);
        game.bursts.extend(card.sparks.iter().map(|it| Burst::Pileup(x + it[0], s + it[1], it[2])));
    }
    if let Some(struck) = card.struck.filter(|_| frame == begins + RATE / 4) {
        game.world.car.damage = game.world.car.damage.worse_of(&struck);
    }
    game.staged.extend(card.tells.iter().filter(|t| (t.0 * RATE as f32) as u32 == frame).map(|t| t.1));
    if frame == begins + RATE / 2 {
        let event = match card.sees.as_str() {
            "drift" => Some(Event::Drift(3.0, 800.0)),
            "cut" => Some(Event::CutUp(0.2, true, 150.0)),
            "flip" => Some(Event::Trick(sim::Move::Backflip, 1.0, 400.0)),
            "crash" => Some(Event::Crash),
            "holed" => Some(Event::Holed),
            _ => None,
        };
        if let Some(event) = event {
            events.write(GameEvent(event));
        }
    }
    if card.time > 0 {
        // Out of the window first, which has to happen only once.
        if frame == 1 && rack.now == 0 {
            timing::run_free();
        } else if frame == begins {
            // How long the robot thinks is not what players wait for.
            (game.bot, game.adrift) = (false, true);
            timing::restart();
        } else if frame == begins + card.time {
            println!("---- {}", card.name);
            timing::report();
            (rack.now, rack.frame) = (rack.now + 1, 0);
        }
        return;
    }
    let ends = begins + (card.clip * RATE as f32) as u32;
    let film = rack.films && card.clip > 0.0;
    let now = |at: &f32| frame == begins + (at * RATE as f32) as u32;
    bass.noted = (!card.bass.is_empty()).then(|| card.bass.iter().any(now));
    let slow = card.slow.filter(|[from, to, _]| (*from..*to).contains(&(t - card.after))).map_or(1.0, |s| s[2]);
    *pace = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(slow / RATE as f32));
    if frame == begins && let Some(what) = Choice::from_text(&card.does).filter(|_| !card.does.is_empty()) {
        // Whatever it is, they have it here. Nothing of this is saved.
        let what = if let Choice::Dance(d) = what { protocol::Emote::Dance(d) } else { what.emote(&settings) };
        emotes.me = Some(Shown::new(what, &groove, game.world.foot.is_some()));
        // Whoever sits in the same car does it too, to see it from there.
        if card.beside.is_some() {
            session.emoted = session.remotes.iter().map(|r| (r.id, Some(what))).collect();
        }
    }
    if film && (begins..ends).contains(&frame) {
        if frame == begins && let Some(tape) = &tape.0 {
            let _ = tape.send(Take::Begin(format!("{}/{}.wav", rack.folder, card.name).into()));
        }
        let (n, name) = (frame - begins, format!("{}/{}.mp4", rack.folder, card.name));
        let film = rack.film.get_or_insert_with(|| {
            let (film, writer) = Film::begin(name, canvas.size());
            rack.writers.push(writer);
            film
        });
        let pictures = Mutex::new(film.pictures.clone());
        commands.spawn(canvas.shot()).observe(move |shot: On<ScreenshotCaptured>| {
            if let Some(data) = &shot.image.data {
                let _ = pictures.lock().unwrap().send((n, data.clone()));
            }
        });
    }
    if film && frame == ends {
        if let Some(tape) = &tape.0 {
            let _ = tape.send(Take::End);
        }
        // Done as soon as the last of its pictures has come.
        drop(rack.film.take());
    }
    if !film && (begins..=ends).contains(&frame) && (frame - begins) % EVERY == 0 {
        let name = match card.clip {
            0.0 => format!("{}/{}.png", rack.folder, card.name),
            _ => format!("{}/{}-{:03}.png", rack.folder, card.name, (frame - begins) / EVERY),
        };
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
    }
    // One more, as the HUD is only cleared for the card of this frame.
    if frame > ends {
        // The first one is taken again until the graphics card is ready.
        let again = (!std::mem::replace(&mut rack.warm, true) || warming.is_on()) && !film;
        (rack.now, rack.frame) = (rack.now + usize::from(!again), 0);
    }
}

/// Keeps the car as a card wants it, and on the putting course also where it wants it, and the ball.
fn hold(card: &Card, w: &mut sim::World) {
    if let Some([roll, up]) = card.rolled {
        let mut held = sim::Tumble::default();
        (held.tilt.roll, held.high, w.car.fall.y) = (roll.to_radians(), up + sim::middle(&w.car.kind.spec()), up);
        w.car.tumble = Some(held);
    }
    let Some(hole) = w.putt.as_ref().map(|round| round.map()) else { return };
    if let Some([x, s, yaw]) = card.stand {
        // Or there are lines as if it were fast.
        w.boost = 0.0;
        w.car = sim::Car::new(w.car.kind);
        (w.car.x, w.car.s, w.car.yaw) = (x, hole.from + s, yaw);
        // Over a pit it hangs in the air, as in the middle of a jump.
        let over = hole.pits.iter().any(|p| p.has(x, hole.from + s));
        w.car.fall.y = if over { 2.8 } else { hole.floor(x, hole.from + s) };
    }
    if let Some([x, s]) = card.lie {
        let s = hole.from + s;
        w.ball.pos = sim::Vec3 { x, y: hole.floor(x, s) + sim::BALL_RADIUS, s };
        w.ball.vel = sim::Vec3 { x: 0.0, y: 0.0, s: 0.0 };
    }
    if let Some([x, s]) = card.afoot {
        let s = hole.from + s;
        w.foot = Some(sim::Walker { y: hole.floor(x, s), vs: 4.5, ..sim::Walker::at(x, s, 0.0) });
    }
}

/// Whether whoever was sent off a ramp can do something again.
fn comes_to(w: &sim::World) -> bool {
    w.road.tumbles() && (w.foot.is_some() || w.car.grounded() > 0.9 && w.car.speed.abs() < 12.0 || w.car.is_overturned() && w.car.speed.abs() < 1.0)
}

/// A player as the others get to see them. How high their car is they are only told on hilly roads.
fn seen(w: &sim::World) -> Remote {
    let tilt = w.car.tumble.map_or_else(|| sim::Tilt::on(w.road, w.car.x, w.car.s, w.car.heading()), |t| t.tilt);
    let (lean, pitch) = if w.car.kind.is_bike() { (w.car.balance().lean, w.car.balance().pitch) } else { (tilt.roll, tilt.pitch) };
    Remote {
        id: 1,
        slot: 1,
        kind: w.car.kind,
        car: sim::Vec3 { x: w.car.x, y: 0.0, s: w.car.s },
        car_speed: w.car.speed,
        yaw: w.car.yaw,
        drift: w.car.drift,
        lean,
        pitch,
        up: w.car.fall.y,
        lies: w.car.is_overturned(),
        flies: w.car.balance().flying,
        foot: w.foot,
        ride: w.ride,
        crashed: w.crashed > 0.0,
        ball: w.ball.pos,
        ball_speed: w.ball.vel.x.hypot(w.ball.vel.s),
        ..Remote::default()
    }
}

/// Sends the car and the ball off, if the card says so.
fn send(card: &Card, w: &mut sim::World) {
    if let Some([x, s, yaw, speed]) = card.drive.filter(|_| w.road.tumbles()) {
        w.car = sim::Car::new(w.car.kind);
        (w.car.x, w.car.s, w.car.yaw, w.car.speed, w.car.fall.y) = (x, s, yaw, speed, w.road.floor(x, s));
        return;
    }
    let Some(hole) = w.putt.as_ref().map(|round| round.map()) else { return };
    if let Some([x, s, yaw, speed]) = card.drive {
        let s = hole.from + s;
        w.car = sim::Car::new(w.car.kind);
        (w.car.x, w.car.s, w.car.yaw, w.car.speed, w.car.fall.y) = (x, s, yaw, speed, hole.floor(x, s));
    }
    if let Some([x, s, vx, vs]) = card.roll {
        let s = hole.from + s;
        w.ball = sim::Ball {
            pos: sim::Vec3 { x, y: hole.floor(x, s) + sim::BALL_RADIUS, s },
            vel: sim::Vec3 { x: vx, y: 0.0, s: vs },
            ..sim::Ball::default()
        };
    }
}

/// Without smoke, if the card says so.
fn air(rack: Res<Rack>, mut puffs: ResMut<crate::epic::puffs::Puffs>) {
    if rack.cards.get(rack.now).is_some_and(|c| c.clear) {
        puffs.clear();
    }
}

/// Nothing on the glass, where a picture is about the road.
fn clear(rack: Res<Rack>, mut lines: ResMut<GizmoConfigStore>, mut hud: Query<&mut Visibility, With<Hud>>, mut all: Query<&mut Visibility, (Or<(With<Node>, With<crate::scene::BallMarker>)>, Without<ChildOf>, Without<Hud>)>) {
    let Some(card) = rack.cards.get(rack.now) else { return };
    if !card.hud {
        hud.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    lines.config_mut::<DefaultGizmoConfigGroup>().0.enabled = !card.bare;
    if card.bare {
        all.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
}
