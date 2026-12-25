//! What makes each course a place of its own. **This is where a new course plugs in.**
//!
//! `stage(road)` says everything the scene needs to know about a course:
//!
//! 1. `look`: the light, haze and sky. Start from `CourseLook::sunset()` or
//!    `CourseLook::night()` and change what you like. Everything in the world, the sky and
//!    the other players' cars follow it at once, and nothing else needs to know.
//! 2. `own`: the part of the road the course builds itself. The ordinary road, verges and
//!    trees are left out there. An empty range leaves it all to the ordinary scenery.
//! 3. `build`: everything that stands still, as pieces of about 100 m in world space, so
//!    what is out of sight can be skipped. Place things with `track::at` and
//!    `track::facing`. It runs once, when the course is chosen.
//! 4. `liven`: spawns what moves. Put the `Ground` it is given on every entity, and it goes
//!    when the course does. Animate it in a system of your own, see `place::drift`.
//! 5. `crowd`: people who stand about and watch, and how each of them passes the time.
//! 6. `finish`: what stands at the hole or the finish line. `None` for the ordinary green
//!    and banner.
//! 7. `music`: which folder of songs is played there.
//! 8. `gate`: whether the ordinary start gate stands there. The lamps hang where `scene::start` says.
//!
//! A course that builds the road at the hole itself gets the hole cut out of its flat ground
//! in golf; its `finish` still has to call `cup::inside`.
//!
//! `floor` says how high the ground beside the road is, so that whatever falls off a car
//! lands on it. Add an arm there if yours differs from the ordinary verges.
//!
//! **Light at night.** Shapes made with `Shape::glowing` ignore light, haze and ink, so they
//! read as lamps and neon. Ground made with `Surface::Wet` is lit by the `lamps` of its
//! piece: each one throws a pool of light with a hard edge, and is mirrored in the wet as a
//! streak that reaches for the camera. A piece may list up to `art::LAMPS` of them; those of
//! the pieces next to it are added by themselves if there is room. Streaks need no extra
//! shapes. `Palette::wet` sets how much sky the wet ground shows; leave its last number at 0
//! and use `Surface::Lit` for a dry road.
//!
//! Hot pink belongs to the ball and pure red to tail lights, so neon uses other colors.

use std::ops::Range;

use bevy::prelude::*;
use sim::{COURSE_LENGTH, Kind, Mode, Phase, Road, Weather, World};

use crate::{
    Game,
    art::{Ink, Lamp, Palette, Rgb, Shape},
    audio::Venue,
    airport, beach, coast, country,
    crowd::Seat,
    fairway,
    highway, hill, lot, palace, place, quarry, rain, rough, scene,
    scene::Ground,
    spiral, studio,
    track::at,
};

/// The light, haze and sky of a course.
#[derive(Clone, Copy, PartialEq)]
pub struct CourseLook {
    pub palette: Palette,
    /// Where the light that casts the shadows comes from. It need not be where the sun is
    /// painted: long shadows across the road look best.
    pub light_from: Vec3,
    /// Whether there is water at 3.2 m below the start, and its color.
    pub sea: bool,
    pub water: Rgb,
}

impl CourseLook {
    /// The coast in the evening.
    pub fn sunset() -> Self {
        Self { palette: Palette::sunset(), light_from: Vec3::new(-7.0, 5.5, 2.2), sea: true, water: scene::SEA }
    }

    /// A clear night in the city: moon, stars, a skyline with its lights on, and
    /// headlights on whatever is ahead of the camera.
    pub fn night() -> Self {
        Self { palette: Palette::night(), light_from: Vec3::new(-5.0, 7.0, 3.0), sea: false, water: scene::SEA }
    }

    /// The same course in some weather.
    pub fn under(self, weather: Weather) -> Self {
        match weather {
            Weather::Clear => self,
            Weather::Rain => Self { palette: rain::over(self.palette), ..self },
            Weather::Ice => Self { palette: rain::freeze(self.palette), ..self },
        }
    }
}

/// Part of a course that stands still, in world space.
pub struct Piece {
    pub shape: Shape,
    /// What lights and is mirrored in its `Surface::Wet` ground.
    pub lamps: Vec<Lamp>,
    /// For a course with long views: from how far away a simpler version is drawn, in
    /// meters, and which. Nearest first.
    pub afar: &'static [(f32, Less)],
}

/// What is left of a piece from far away.
#[derive(Clone, Copy)]
pub enum Less {
    /// Only faces of at least this many square meters.
    Faces(f32),
    /// Everything, with nothing further from its place than this many meters. Much more is
    /// left than with `Faces`, but one doesn't see the change even in small things such as
    /// letters and leaves. From afar a version throws the shadow of the next one, and the
    /// last none at all: it has to start further off than shadows are drawn.
    Merged(f32),
}

impl From<Shape> for Piece {
    fn from(shape: Shape) -> Self {
        Self { shape, lamps: Vec::new(), afar: &[] }
    }
}

/// See the top of this file.
pub struct Stage {
    pub look: CourseLook,
    pub music: Venue,
    /// Distances along the road.
    pub own: Range<f32>,
    pub build: fn() -> Vec<Piece>,
    pub liven: fn(&mut Commands, &mut Assets<Mesh>, &Handle<Ink>, Ground),
    /// Who watches, one list for each place. See `crowd`.
    pub crowd: fn() -> Vec<Vec<Seat>>,
    /// Built around the hole: z = 0 is the hole, -z further down the road.
    pub finish: Option<fn(Mode) -> Shape>,
    pub gate: bool,
}

impl Stage {
    /// The ordinary road at sunset, with nothing added.
    pub fn plain() -> Self {
        Self {
            look: CourseLook::sunset(),
            music: Venue::Coast,
            own: 0.0..0.0,
            build: Vec::new,
            liven: |_, _, _, _| {},
            crowd: Vec::new,
            finish: None,
            gate: true,
        }
    }
}

pub fn stage(road: Road) -> Stage {
    match road {
        Road::LongDrive => Stage {
            build: country::build,
            liven: |commands, meshes, ink, tag| {
                coast::sails(Road::LongDrive, commands, meshes, ink, tag.clone());
                fairway::liven(commands, meshes, ink, tag);
            },
            crowd: country::fans,
            ..Stage::plain()
        },
        Road::CoastBends => Stage {
            look: place::morning(),
            own: place::FROM..place::TO,
            build: place::build,
            liven: place::liven,
            crowd: place::crowd,
            ..Stage::plain()
        },
        Road::RoughSide => Stage {
            look: CourseLook::night(),
            music: Venue::Street,
            own: rough::FROM..rough::TO,
            build: rough::build,
            liven: |commands, meshes, ink, tag| {
                rough::strips::liven(commands, meshes, ink, tag.clone());
                rough::crew::liven(commands, meshes, ink, tag);
            },
            crowd: rough::crew::crowd,
            finish: Some(rough::finish),
            ..Stage::plain()
        },
        Road::MidnightSpiral => Stage {
            look: spiral::look(),
            music: Venue::Drift,
            own: spiral::OWN,
            build: spiral::build,
            liven: spiral::liven,
            crowd: spiral::crowd,
            finish: Some(spiral::finish),
            ..Stage::plain()
        },
        Road::BeachBoulevard => Stage {
            look: beach::look(),
            music: Venue::Beach,
            own: beach::FROM..beach::TO,
            build: beach::build,
            liven: beach::liven,
            crowd: beach::props::crowd,
            ..Stage::plain()
        },
        Road::PuttPalace => Stage {
            look: palace::look(0),
            music: Venue::Putt,
            own: palace::FROM..palace::TO,
            build: palace::build,
            liven: palace::liven,
            crowd: palace::crowd,
            // Every hole has its own cup and flag.
            finish: Some(|_| Shape::new()),
            gate: false,
        },
        Road::QuarryDrop => Stage {
            look: quarry::look(),
            music: Venue::Quarry,
            own: quarry::OWN,
            build: quarry::build,
            liven: quarry::liven,
            crowd: quarry::crowd,
            finish: Some(quarry::finish),
            ..Stage::plain()
        },
        Road::MovieStudio => Stage {
            // The films have lights of their own: see `hour`.
            look: studio::look(0),
            own: studio::OWN,
            build: studio::build,
            liven: studio::liven,
            crowd: studio::crowd,
            finish: Some(studio::finish),
            music: Venue::Studio,
            ..Stage::plain()
        },
        Road::Downhill => Stage {
            look: hill::look(0),
            own: hill::OWN,
            build: hill::build,
            liven: hill::liven,
            crowd: hill::crowd,
            finish: Some(hill::finish),
            music: Venue::Hill,
            ..Stage::plain()
        },
        Road::CarMeet => Stage {
            look: lot::look(),
            music: Venue::Mall,
            own: f32::MIN..f32::MAX,
            build: lot::build,
            liven: lot::liven,
            crowd: lot::crowd,
            // Nobody is going anywhere.
            finish: Some(|_| Shape::new()),
            gate: false,
        },
        Road::Casino => Stage {
            look: lot::casino::look(),
            music: Venue::Casino,
            own: f32::MIN..f32::MAX,
            build: lot::casino::build,
            liven: lot::casino::liven,
            crowd: lot::casino::crowd,
            finish: Some(|_| Shape::new()),
            gate: false,
        },
        Road::DriveIn => Stage {
            look: lot::drive_in::look(),
            music: Venue::DriveIn,
            own: f32::MIN..f32::MAX,
            build: lot::drive_in::build,
            liven: lot::drive_in::liven,
            crowd: lot::drive_in::crowd,
            finish: Some(|_| Shape::new()),
            gate: false,
        },
        Road::Rooftop => Stage {
            look: lot::rooftop::look(),
            music: Venue::Rooftop,
            own: f32::MIN..f32::MAX,
            build: lot::rooftop::build,
            liven: lot::rooftop::liven,
            crowd: lot::rooftop::crowd,
            finish: Some(|_| Shape::new()),
            gate: false,
        },
        Road::FinalApproach => Stage {
            // It has a light for every part of the way: see `hour`.
            look: airport::look(0),
            music: Venue::Airport,
            own: airport::OWN,
            build: airport::build,
            liven: airport::liven,
            crowd: airport::crowd,
            finish: Some(airport::finish),
            ..Stage::plain()
        },
        // Has no end, so it is laid piece by piece as one drives. See `highway`.
        Road::CutUp => Stage { own: f32::MIN..f32::MAX, finish: Some(|_| Shape::new()), gate: false, ..Stage::plain() },
    }
}

/// What the light of a world depends on: when it changes, everything has to be lit anew.
pub type Hour = (Road, Weather, usize);

pub fn hour(w: &World) -> Hour {
    let hour = match w.road {
        Road::PuttPalace => palace::hour(w),
        Road::CutUp => highway::hour(w),
        Road::MovieStudio => studio::hour(),
        Road::Downhill => hill::hour(w),
        Road::FinalApproach => airport::hour(),
        Road::Casino => lot::casino::light::hour(),
        Road::DriveIn => lot::drive_in::snacks::hour(),
        _ => 0,
    };
    (w.road, w.weather, hour)
}

/// The light, haze and sky at the moment.
pub fn look((road, weather, hour): Hour) -> CourseLook {
    let look = match road {
        Road::PuttPalace => palace::look(hour),
        Road::CutUp => highway::look(hour),
        Road::MovieStudio => studio::look(hour),
        Road::Downhill => hill::look(hour),
        Road::FinalApproach => airport::look(hour),
        Road::Casino => lot::casino::light::look(hour),
        Road::DriveIn => lot::drive_in::snacks::look(hour),
        _ => stage(road).look,
    };
    let look = look.under(weather);
    // A lot full of lamps that are mirrored in it is hard to look at, in the rain too.
    if road.is_meet() { CourseLook { palette: Palette { wet: Vec4::ZERO, ..look.palette }, ..look } } else { look }
}

pub fn music((road, _, hour): Hour) -> Venue {
    match road {
        Road::PuttPalace if hour >= palace::EVENING => Venue::PuttEvening,
        Road::CutUp => highway::music(hour),
        _ => stage(road).music,
    }
}

/// A place seen from the hole: to the right of it, up, and further down the road. On the putting course it is
/// the cup of the hole that is on.
pub fn by_hole(w: &World, x: f32, y: f32, on: f32) -> Vec3 {
    match palace::cup(w) {
        Some(cup) => cup + Vec3::new(x, y, -on),
        None => at(w.road, x, y, COURSE_LENGTH + on),
    }
}

/// Says so when the legendary car of the course comes into sight.
pub fn rumor(mut game: ResMut<Game>, mut told: Local<bool>) {
    let w = &game.world;
    if w.phase != Phase::Playing {
        *told = false;
        return;
    }
    let near = |i: usize| w.vehicle(i).is_some_and(|b| (0.0..150.0).contains(&(b.s - w.car.s)));
    let seen = w.traffic.vehicles.iter().enumerate().find_map(|(i, v)| match v.kind {
        Kind::Legend(car) if !*told && near(i) => Some(car),
        _ => None,
    });
    if let Some(car) = seen {
        *told = true;
        game.say(format!("IS THAT {}?", car.spec().name.to_uppercase()), 1.8);
    }
}

/// Height above the road of whatever is underfoot, `x` across the road and `s` along it.
pub fn floor(road: Road, x: f32, s: f32) -> f32 {
    match road {
        Road::LongDrive | Road::CoastBends => scene::floor_at(x),
        Road::CutUp => 0.0,
        Road::CarMeet => lot::floor(x, s),
        Road::Casino => lot::casino::floor(x, s),
        Road::DriveIn => lot::drive_in::floor(x, s),
        Road::Rooftop => lot::rooftop::floor(x, s),
        Road::RoughSide => rough::floor(x),
        Road::MidnightSpiral => spiral::floor(x, s),
        Road::BeachBoulevard => beach::floor(x, s),
        Road::PuttPalace => palace::floor(x, s),
        Road::QuarryDrop => sim::quarry::floor(x, s),
        Road::MovieStudio | Road::Downhill | Road::FinalApproach => sim::studio::floor(road, x, s),
    }
}
