//! Who drives the legendary cars. Each sits in their car for everyone to see, notices who
//! is after them, and has opinions about it. What they do with the car is decided in
//! `sim::bodies`; here they only talk and wave their arms.

use std::sync::LazyLock;

use bevy::prelude::*;
use sim::{CarKind, Event, Kind, Phase};

use super::tricks::{self, Hopper};
use crate::{
    film::Aside,
    Game,
    audio::GameEvent,
    garage,
    people::{
        Character,
        barks::{Barks, Moment, Who},
        seat::{self, Act, Driver},
    },
    plate::Plate,
    scene::{Look, TrafficBody},
    settings::Settings,
};

struct Owner {
    car: CarKind,
    /// As in `lines.txt`.
    key: &'static str,
    name: &'static str,
    plate: &'static str,
    look: &'static str,
}

const OWNERS: [Owner; 6] = [
    Owner {
        car: CarKind::Dogleg,
        key: "dogleg",
        name: "Max Angle, in the Dogleg",
        plate: "SIDEWAYS",
        look: "body=tall; skin=plain:honey; hair=mullet:ink; face=none; hat=none; glasses=goggles:ink/amber; \
               top=polo:ink/amber; bottoms=tracksuit:ink/cream; shoes=trainers:cream/ink; \
               gloves=driving:black; celebration=sprinkler",
    },
    Owner {
        car: CarKind::Woodie,
        key: "sandpiper",
        name: "Sunny Dunes, in the Sandpiper",
        plate: "LOW TIDE",
        look: "body=regular; skin=sun_cream:chestnut; hair=curls:blond; hat=bucket:cream/teal; \
               glasses=sunglasses:ink/teal; top=hawaiian:teal/amber; bottoms=shorts:cream/teal; \
               shoes=sandals:brown/cream; celebration=aeroplane",
    },
    Owner {
        car: CarKind::Albatross,
        key: "albatross",
        name: "Commodore Thrust, in the Albatross",
        plate: "3 UNDER",
        look: "body=compact; skin=rosy:peach; hair=horseshoe:silver; face=handlebar:silver; hat=none; \
               glasses=goggles:brown/amber; top=tuxedo:navy/cream; bottoms=chinos:navy/ink; \
               shoes=boots:black/amber; gloves=driving:brown; celebration=bow",
    },
    Owner {
        car: CarKind::Bogetta,
        key: "bogetta",
        name: "Fia Hamper, in La Bogetta",
        plate: "PIC NIC",
        look: "body=compact; skin=freckles:peach; hair=ponytail:rust; hat=none; glasses=round:black; \
               top=argyle:pine/cream; bottoms=plus_fours:cream/pine; shoes=golf:cream/brown; \
               gloves=driving:brown; celebration=fist_pump",
    },
    Owner {
        car: CarKind::ShotCaller,
        key: "shot_caller",
        name: "Slow Roll Ray, in the Shot Caller",
        plate: "NO HURRY",
        look: "body=broad; skin=plain:copper; hair=bald:ink; face=moustache:ink; hat=flat_cap:cream/amber; \
               glasses=aviators:ink/amber; top=polo:cream/amber; bottoms=chinos:tan/ink; \
               shoes=golf:cream/brown; celebration=slow_clap",
    },
    Owner {
        car: CarKind::ChipShot,
        key: "chip_shot",
        name: "Ada Ptor, in The Chip Shot",
        plate: "NO GAS",
        look: "body=tall; skin=plain:umber; hair=short:silver; face=clean; hat=none; glasses=round:black; \
               top=racer:ink/gray; bottoms=tracksuit:ink/gray; shoes=boots:black/ink; \
               gloves=driving:black; celebration=too_smooth",
    },
];

fn owner(car: CarKind) -> Option<usize> {
    OWNERS.iter().position(|o| o.car == car)
}

/// Whoever drives it before a player does.
pub fn person(car: CarKind) -> Option<Character> {
    static LOOKS: LazyLock<Vec<Character>> =
        LazyLock::new(|| OWNERS.iter().map(|o| Character::from_text(o.look)).collect());
    Some(LOOKS[owner(car)?])
}

pub fn name(car: CarKind) -> &'static str {
    owner(car).map_or("Somebody", |i| OWNERS[i].name)
}

/// The car that a section of `lines.txt` is about.
pub fn named(key: &str) -> Option<CarKind> {
    OWNERS.iter().find(|o| o.key == key).map(|o| o.car)
}

pub fn plate(car: CarKind) -> Option<Plate> {
    Some(Plate::new(OWNERS[owner(car)?].plate))
}

/// The driver of one of them in traffic.
#[derive(Component)]
pub struct Star {
    vehicle: usize,
    /// Seats, dashboard and driver.
    inside: Entity,
    person: Entity,
    /// Only for cars that hop.
    hopper: Option<Hopper>,
}

impl Star {
    /// The body of one that hops, which is drawn on its own, and what is inside that.
    pub fn shell(&self) -> Option<(Entity, Entity)> {
        self.hopper.as_ref().map(|h| (h.body, self.inside))
    }
}

/// Seats a driver in every legendary car that has just been put on the road.
pub fn seat_them(
    mut commands: Commands,
    game: Res<Game>,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    fresh: Query<(Entity, &TrafficBody, &Mesh3d), Added<TrafficBody>>,
) {
    for (entity, body, whole) in &fresh {
        let Some(v) = game.world.traffic.vehicles.get(body.0) else { continue };
        let Kind::Legend(car) = v.kind else { continue };
        let (Some(who), Some(plate)) = (person(car), plate(car)) else { continue };
        let hopper = tricks::hops(car).then(|| Hopper::new(&mut commands, &mut meshes, &look.ink, car, whole.0.clone(), entity));
        let on = hopper.as_ref().map_or(entity, |h| h.body);
        let paint = garage::paint(car);
        let (inside, person) = seat::spawn_stranger(&mut commands, &mut meshes, &look.ink, (car, paint), &who, plate, on);
        commands.entity(entity).insert(Star { vehicle: body.0, inside, person, hopper });
    }
}

/// What was true at the last look, to notice what has changed.
#[derive(Default)]
pub struct Before {
    clock: f32,
    announced: bool,
    chased: bool,
    /// Where across the road they were heading.
    aim: f32,
    stopped: bool,
    met: bool,
}

/// Seen from this far, the commentator lets something slip.
const RUMOR: f32 = 420.0;

pub fn act(
    game: Res<Game>,
    settings: Res<Settings>,
    mut events: MessageReader<GameEvent>,
    mut barks: ResMut<Barks>,
    mut stars: Query<(&Star, &mut Mesh3d)>,
    mut drivers: Query<&mut Driver>,
    mut shown: Query<(&mut Visibility, &mut Transform), Without<Star>>,
    (mut before, mut aside): (Local<Before>, Local<Aside<Before>>),
) {
    aside.turn(game.film.take(), &mut before);
    // Whatever they said then was said then.
    let quiet = game.film.is_rolling();
    let w = &game.world;
    if w.clock < before.clock {
        *before = Before::default();
    }
    before.clock = w.clock;
    let touched = events.read().any(|GameEvent(e)| matches!(e, Event::Bump(_) | Event::Rammed(_) | Event::Crash));
    for (star, mut mesh) in &mut stars {
        let Some(Kind::Legend(car)) = w.traffic.vehicles.get(star.vehicle).map(|v| v.kind) else { continue };
        let loose = w.loose_at(star.vehicle);
        let wrecked = loose.is_some_and(|l| l.wrecked.is_some());
        let at_home = w.has_driver(star.vehicle as u32);
        if let Ok((mut v, _)) = shown.get_mut(star.person) {
            v.set_if_neq(if at_home { Visibility::Inherited } else { Visibility::Hidden });
        }
        let Some(b) = w.vehicle(star.vehicle) else { continue };
        let gap = b.s - w.car.s;
        let stopped = b.vs.abs() < 2.0;
        if let Some(hopper) = &star.hopper {
            let hard = if stopped { 1.0 } else { 0.35 };
            hopper.hop(&mut mesh, &mut shown, at_home && !wrecked, tricks::hop(w.time, hard));
        }
        let near = gap.abs() < 45.0;
        if let Ok(mut driver) = drivers.get_mut(star.inside) {
            let want = if stopped && !wrecked { Act::Idle } else if before.chased && near && gap > 0.0 { Act::Taunt } else { Act::Drive };
            if driver.act != want {
                (driver.act, driver.since) = (want, 0.0);
            }
        }
        if w.phase != Phase::Playing || !at_home || game.paused {
            continue;
        }
        if !quiet && !before.announced && (60.0..RUMOR).contains(&gap) && settings.commentator {
            before.announced = barks.butt_in(Who::Commentator, Moment::Rumor);
        }
        if !settings.drivers_talk || wrecked {
            continue;
        }
        let me = Who::Legend(car);
        let chased = (-12.0..70.0).contains(&gap) && w.car.speed > 15.0 && w.foot.is_none();
        let aim = loose.map_or(b.x, |l| l.aim);
        let moment = if touched && gap.abs() < 8.0 && (b.x - w.car.x).abs() < 4.0 {
            Some(Moment::Hit)
        } else if stopped && !before.stopped && before.met && near {
            Some(Moment::Caught)
        } else if chased && !before.chased {
            Some(Moment::Chased)
        } else if chased && near && (aim - before.aim).abs() > 2.0 {
            Some(Moment::Dodge)
        } else if before.met && !(-60.0..180.0).contains(&gap) {
            before.met = false;
            Some(Moment::Escape)
        } else {
            None
        };
        before.met |= chased;
        (before.chased, before.aim, before.stopped) = (chased, aim, stopped);
        match moment.filter(|_| !quiet) {
            // That is news, whatever they were saying.
            Some(Moment::Caught) => _ = barks.say(me, Moment::Caught),
            Some(moment) => _ = barks.butt_in(me, moment),
            None => {}
        }
    }
}
