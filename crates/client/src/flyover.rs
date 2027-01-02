//! A film of the course for the menus: a camera flying over the very road that is
//! about to be driven, cutting from one good spot to the next.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::ShadowFilteringMethod,
    prelude::*,
    render::render_resource::TextureFormat,
};
use sim::{COURSE_LENGTH, Road};

use crate::{
    Game,
    menu::Menu,
    scene::{self, Look},
    settings::MatchSetup,
    track::at,
};

/// Size in the menus. The picture is twice as fine.
pub const SIZE: (f32, f32) = (748.0, 210.0);
/// The sky follows the camera it is drawn for, so this one brings its own.
const SKY: usize = 7;
/// Where the way through the middle of Divot Downs begins.
const MIDDLE: f32 = sim::dirt::SHORT + sim::dirt::FORK;
/// Seconds until the next cut.
const SHOT: f32 = 5.5;

#[derive(Resource)]
pub struct Film(pub Handle<Image>);

#[derive(Component)]
pub struct Drone;

pub fn plugin(app: &mut App) {
    let size = (SIZE.0 as u32 * 2, SIZE.1 as u32 * 2);
    let image = Image::new_target_texture(size.0, size.1, TextureFormat::Rgba8UnormSrgb, None);
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Film(image))
        .add_systems(PostStartup, setup)
        .add_systems(Update, fly.after(scene::Draw).in_set(crate::clips::Told));
}

fn setup(mut commands: Commands, film: Res<Film>, look: Res<Look>) {
    commands.spawn((
        Drone,
        Camera3d::default(),
        Camera { order: -3, is_active: false, ..default() },
        RenderTarget::Image(film.0.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        RenderLayers::from_layers(&[0, SKY]),
        Projection::Perspective(PerspectiveProjection { fov: 0.62, far: 4000.0, ..default() }),
        Transform::default(),
        children![(look.sky(), RenderLayers::layer(SKY))],
    ));
}

/// Across the road, up, and along it.
type Spot = (f32, f32, f32);

/// Where the camera is and what it looks at, at the start and at the end of a shot.
fn shots(road: Road) -> Vec<[Spot; 4]> {
    if road == Road::PuttPalace {
        // Over each hole, from behind the tee towards the cup.
        let over = |h: &sim::putt::Hole| {
            let (x, s) = h.cup;
            [(0.0, 16.0, h.from - 14.0), (x * 0.5, 22.0, s - 40.0), (0.0, 0.0, h.tee.1 + 14.0), (x, 0.0, s)]
        };
        return sim::putt::holes().iter().map(over).collect();
    }
    if road == Road::CutUp {
        // Along with the car, as a road without an end has no best places.
        return vec![
            [(-9.0, 5.0, -26.0), (-5.0, 8.0, -20.0), (0.0, 1.0, 26.0), (0.0, 0.0, 40.0)],
            [(8.0, 2.0, 34.0), (-7.0, 3.6, 28.0), (0.0, 1.0, 0.0), (0.0, 1.0, -6.0)],
            [(-3.0, 30.0, -60.0), (3.0, 20.0, -34.0), (0.0, 0.0, 40.0), (0.0, 0.0, 70.0)],
        ];
    }
    if road == Road::CarMeet {
        return vec![
            [(-24.0, 3.0, -232.0), (-10.0, 6.0, -214.0), (6.0, 4.0, -100.0), (0.0, 6.0, -100.0)],
            [(-30.0, 2.0, -246.0), (-32.0, 2.6, -190.0), (-54.0, 1.6, -226.0), (-54.0, 1.6, -178.0)],
            [(6.0, 3.0, -188.0), (14.0, 5.0, -176.0), (40.0, 2.0, -150.0), (42.0, 2.0, -146.0)],
            [(-40.0, 20.0, -262.0), (-10.0, 26.0, -262.0), (0.0, 0.0, -150.0), (0.0, 0.0, -150.0)],
        ];
    }
    if road == Road::Casino {
        return vec![
            [(-26.0, 3.0, -236.0), (-10.0, 5.0, -206.0), (4.0, 6.0, -120.0), (0.0, 6.0, -112.0)],
            [(24.0, 2.0, -166.0), (12.0, 3.4, -162.0), (-4.0, 4.0, -120.0), (-2.0, 7.0, -120.0)],
            [(4.0, 2.6, -105.0), (2.0, 3.2, -98.0), (-3.0, 1.6, -84.0), (-1.0, 1.4, -84.0)],
            [(46.0, 22.0, -258.0), (16.0, 28.0, -262.0), (0.0, 0.0, -150.0), (0.0, 0.0, -140.0)],
        ];
    }
    let hole = COURSE_LENGTH;
    let middle: &[[Spot; 4]] = match road {
        Road::LongDrive => &[
            [(-30.0, 16.0, 700.0), (-34.0, 22.0, 760.0), (0.0, 2.0, 790.0), (0.0, 2.0, 850.0)],
            [(12.0, 1.6, 1400.0), (11.6, 3.0, 1470.0), (0.0, 9.0, 1545.0), (0.0, 11.0, 1545.0)],
            [(-12.2, 2.4, 1890.0), (-11.8, 3.4, 1990.0), (0.0, 6.0, 1990.0), (-3.0, 7.0, 2090.0)],
        ],
        Road::CoastBends => &[
            [(-26.0, 12.0, 560.0), (-20.0, 18.0, 640.0), (62.0, 20.0, 790.0), (62.0, 24.0, 790.0)],
            [(-46.0, 13.0, 1310.0), (-40.0, 17.0, 1370.0), (14.0, 9.0, 1440.0), (16.0, 10.0, 1490.0)],
            [(-6.0, 5.0, 1490.0), (0.0, 7.0, 1560.0), (4.0, 9.0, 1600.0), (2.0, 7.0, 1690.0)],
            [(-34.0, 30.0, 1960.0), (-30.0, 36.0, 2040.0), (0.0, 0.0, 2110.0), (0.0, 0.0, 2190.0)],
        ],
        Road::RoughSide => &[
            [(12.0, 9.0, 640.0), (6.0, 11.0, 690.0), (-6.0, 3.0, 740.0), (0.0, 3.0, 800.0)],
            [(10.0, 3.0, 1000.0), (8.0, 6.0, 1040.0), (-16.0, 6.0, 1060.0), (-10.0, 5.0, 1120.0)],
            [(-3.0, 4.0, 1490.0), (0.0, 5.0, 1540.0), (0.0, 5.0, 1590.0), (0.0, 5.0, 1650.0)],
            [(-12.0, 6.0, 2540.0), (-8.0, 3.5, 2590.0), (15.0, 2.0, 2606.0), (17.0, 2.0, 2640.0)],
        ],
        Road::MidnightSpiral => &[
            [(-9.0, 13.0, 95.0), (-7.0, 9.0, 150.0), (0.0, 2.0, 170.0), (4.0, 3.0, 240.0)],
            [(40.0, 64.0, 545.0), (14.0, 52.0, 600.0), (-30.0, 16.0, 1000.0), (-30.0, 24.0, 1000.0)],
            [(4.0, 2.2, 1190.0), (4.0, 2.2, 1290.0), (2.0, 2.0, 1230.0), (2.0, 2.0, 1330.0)],
            [(14.0, 12.0, 1560.0), (18.0, 16.0, 1600.0), (-40.0, 14.0, 1644.0), (-60.0, 22.0, 1650.0)],
            [(-6.0, 7.0, 1945.0), (0.0, 6.0, 2050.0), (0.0, 7.0, 2030.0), (0.0, 4.0, 2130.0)],
        ],
        Road::BeachBoulevard => &[
            [(26.0, 5.0, 610.0), (30.0, 9.0, 690.0), (4.0, 2.0, 760.0), (-6.0, 4.0, 830.0)],
            [(4.0, 26.0, 1010.0), (12.0, 30.0, 1090.0), (60.0, 2.0, 1290.0), (70.0, 6.0, 1370.0)],
            [(9.0, 1.7, 1070.0), (32.0, 2.2, 1219.0), (45.0, 2.0, 1243.0), (89.0, 6.0, 1387.0)],
            [(120.0, 34.0, 1290.0), (60.0, 40.0, 1330.0), (90.0, 6.0, 1390.0), (40.0, 0.0, 1470.0)],
            [(20.0, 10.0, 1960.0), (22.0, 14.0, 2030.0), (0.0, 2.0, 2110.0), (0.0, 2.0, 2190.0)],
        ],
        Road::QuarryDrop => &[
            [(-8.0, 9.0, 20.0), (-4.0, 7.0, 62.0), (4.0, 2.0, 90.0), (6.0, -6.0, 150.0)],
            [(24.0, 16.0, 1010.0), (22.0, 11.0, 1060.0), (-4.0, 8.0, 1090.0), (-4.0, 1.0, 1150.0)],
            [(-8.0, 13.0, 2738.0), (-2.0, 9.0, 2785.0), (26.0, -3.0, 2805.0), (12.0, -9.0, 2880.0)],
            [(110.0, 70.0, 1960.0), (90.0, 52.0, 2010.0), (0.0, 0.0, 2040.0), (0.0, 0.0, 2080.0)],
            [(30.0, 20.0, 1560.0), (27.0, 12.0, 1590.0), (-6.0, 3.0, 1606.0), (-6.0, 2.0, 1640.0)],
            [(6.0, 8.0, 175.0), (-6.0, 14.0, 225.0), (-50.0, 48.0, 340.0), (-58.0, 44.0, 342.0)],
        ],
        Road::MovieStudio => &[
            [(-7.0, 7.0, 168.0), (-3.0, 3.5, 205.0), (2.0, 3.0, 240.0), (0.0, 3.0, 262.0)],
            [(-9.0, 9.0, 700.0), (-6.0, 4.0, 760.0), (4.0, 4.0, 770.0), (0.0, 4.0, 835.0)],
            [(9.0, 3.0, 1238.0), (6.0, 2.2, 1262.0), (0.0, 13.0, 1303.0), (0.0, 14.0, 1303.0)],
            [(8.0, 10.0, 1655.0), (4.0, 5.0, 1705.0), (-8.0, 3.0, 1740.0), (-10.0, 5.0, 1790.0)],
            [(9.0, 6.0, 2170.0), (5.0, 3.5, 2205.0), (-14.0, 6.0, 2265.0), (-22.0, 8.0, 2290.0)],
            [(0.0, 9.0, 2585.0), (-3.0, 5.0, 2632.0), (2.0, 4.0, 2690.0), (4.0, 5.0, 2720.0)],
        ],
        Road::Downhill => &[
            [(-9.0, 7.0, 70.0), (-6.0, 4.0, 130.0), (2.0, -2.0, 170.0), (0.0, 0.0, 250.0)],
            [(17.0, 9.0, 800.0), (9.0, 5.0, 845.0), (0.0, 2.0, 862.0), (0.0, 0.0, 930.0)],
            [(-34.0, 24.0, 1170.0), (-26.0, 18.0, 1240.0), (0.0, 0.0, 1300.0), (0.0, 0.0, 1370.0)],
            [(34.0, 32.0, 1960.0), (24.0, 26.0, 2030.0), (0.0, 0.0, 2110.0), (0.0, 0.0, 2230.0)],
            [(-8.0, 6.0, 2690.0), (-3.0, 4.0, 2760.0), (0.0, 2.0, 2840.0), (0.0, 0.0, 2920.0)],
        ],
        // Along the belt, over the planes, the cargo plane from outside, out of it into the morning, and the runway.
        Road::FinalApproach => &[
            [(-9.0, 6.0, 500.0), (-7.0, 4.0, 572.0), (2.0, 2.0, 570.0), (0.0, 2.0, 650.0)],
            [(10.0, 24.0, 960.0), (4.0, 15.0, 1035.0), (-20.0, 4.0, 1070.0), (-14.0, 5.0, 1140.0)],
            [(-9.0, 5.0, 1385.0), (-4.0, 3.5, 1436.0), (0.0, 13.0, 1490.0), (0.0, 12.5, 1490.0)],
            [(2.0, 6.0, 1548.0), (-3.0, 4.0, 1608.0), (0.0, 5.0, 1660.0), (-4.0, 6.0, 1720.0)],
            [(-88.0, 30.0, 1440.0), (-70.0, 22.0, 1420.0), (0.0, 9.0, 1540.0), (0.0, 10.0, 1520.0)],
            [(-8.0, 4.0, 1935.0), (-6.0, 7.0, 1985.0), (44.0, 26.0, 2055.0), (58.0, 34.0, 2055.0)],
            [(10.0, 3.0, 2215.0), (8.0, 9.0, 2290.0), (0.0, 4.0, 2320.0), (-2.0, 2.0, 2400.0)],
        ],
        Road::DivotDowns => &[
            [(40.0, 30.0, 60.0), (34.0, 24.0, 110.0), (-20.0, 0.0, 200.0), (-30.0, 0.0, 260.0)],
            [(-6.0, 3.0, 430.0), (-2.0, 4.0, 520.0), (0.0, 1.0, 500.0), (-4.0, 1.0, 640.0)],
        ],
        // Off the oval and into the middle, the whoops, the half turn, and over the Big Divot beside the front straight.
        Road::ShortGame => &[
            [(34.0, 20.0, 300.0), (26.0, 15.0, 330.0), (-16.0, 0.0, 380.0), (-18.0, 0.0, 430.0)],
            [(-16.0, 6.0, MIDDLE + 84.0), (-12.0, 5.0, MIDDLE + 110.0), (0.0, 1.0, MIDDLE + 120.0), (0.0, 2.0, MIDDLE + 176.0)],
            [(14.0, 12.0, MIDDLE + 200.0), (12.0, 9.0, MIDDLE + 250.0), (0.0, 1.0, MIDDLE + 262.0), (0.0, 1.0, MIDDLE + 316.0)],
        ],
        // The bowl and the table, up over the top and off The Drop, and the big line.
        Road::BunkerHill => &[
            [(34.0, 12.0, 250.0), (26.0, 8.0, 300.0), (0.0, 1.0, 340.0), (0.0, 2.0, 400.0)],
            [(26.0, 20.0, 800.0), (20.0, 14.0, 840.0), (0.0, 14.0, 770.0), (0.0, 8.0, 800.0)],
            [(-22.0, 9.0, 1300.0), (-16.0, 6.0, 1330.0), (0.0, 7.0, 1262.0), (0.0, 5.0, 1280.0)],
        ],
        Road::PuttPalace | Road::CutUp | Road::CarMeet | Road::Casino => &[],
    };
    let grid = road.front_row();
    let start = [(-9.0, 2.6, grid - 12.0), (-6.0, 7.0, grid + 4.0), (0.0, 3.0, grid + 40.0), (0.0, 2.0, grid + 70.0)];
    if road == Road::ShortGame {
        // Every lap ends in the middle there.
        let line = MIDDLE + sim::dirt::LINE;
        return [&[start], middle, &[[(-11.0, 5.0, line - 75.0), (-8.0, 4.0, line - 44.0), (0.0, 3.0, line - 22.0), (0.0, 3.0, line)]]].concat();
    }
    let finish = [(-26.0, 15.0, hole - 95.0), (-17.0, 8.0, hole - 48.0), (0.0, 1.0, hole), (0.0, 3.0, hole)];
    [&[start], middle, &[finish]].concat()
}

/// The camera `t` seconds into the film, which runs in a loop.
fn frame(world: &sim::World, t: f32) -> Transform {
    let road = world.road;
    let shots = shots(road);
    let t = t / SHOT;
    let [from, to, look, end] = shots[t as usize % shots.len()];
    let k = t.fract();
    let from_car = if road == Road::CutUp { world.car.s } else { 0.0 };
    let place = |(x, y, s): Spot| {
        let s = s + from_car;
        // The camera has to fit into a tunnel too.
        if from_car > 0.0 && crate::highway::is_inside(s) { at(road, x.clamp(-8.0, 8.0), y.min(4.0), s) } else { at(road, x, y, s) }
    };
    let p = |a: Spot, b: Spot| place(a).lerp(place(b), k);
    Transform::from_translation(p(from, to)).looking_at(p(look, end), Vec3::Y)
}

pub fn fly(
    time: Res<Time<Real>>,
    game: Res<Game>,
    menu: Res<Menu>,
    mut drone: Single<(&mut Camera, &mut Transform), With<Drone>>,
    mut film: Local<(Option<Road>, f32)>,
) {
    let on = menu.shows.film;
    let (camera, place) = &mut *drone;
    if camera.is_active != on {
        camera.is_active = on;
    }
    let road = game.world.road;
    // Every course starts its film from the top.
    if !on || film.0 != Some(road) {
        *film = (on.then_some(road), 0.0);
    }
    film.1 += time.delta_secs().min(0.1);
    **place = frame(&game.world, film.1);
    if on && road == Road::MovieStudio {
        crate::studio::seen_from(place.translation);
    }
    if on && road == Road::FinalApproach {
        crate::airport::seen_from(place.translation);
    }
    if on && road == Road::Casino {
        crate::lot::casino::light::seen_from(place.translation);
    }
}

/// The course from above, start on the left, as points within `size`. The bends are drawn
/// up to four times too wide, or a course miles long would look straight.
pub fn map(setup: &MatchSetup, size: Vec2) -> Vec<Vec2> {
    if setup.is_putt() {
        return putts(size);
    }
    // Enough for a spiral to look round.
    const POINTS: usize = 150;
    let place = |i: usize| -> (f32, f32) { match setup.road {
        // One lap, from its own line beside the start back to there.
        Road::ShortGame => {
            use sim::dirt::{AROUND, ASIDE, FORK, JOIN, LINE, LONG, SHORT};
            let on = (LINE + AROUND * (i % POINTS) as f32 / POINTS as f32) % AROUND;
            if on < LONG {
                return (0.0, SHORT + FORK + on);
            }
            // From one middle of the road to the other.
            let s = JOIN + on - LONG;
            (-ASIDE * (1.0 - (s - JOIN).min(FORK - s) / 60.0).max(0.0), s)
        }
        // All laps are the same line.
        road => (0.0, road.round().unwrap_or(COURSE_LENGTH) * i as f32 / POINTS as f32),
    } };
    let line: Vec<Vec2> = (0..=POINTS).map(|i| { let (x, s) = place(i); at(setup.road, x, 0.0, s).xz() }).collect();
    // Turned so the hole is level with the start, and the oval lies on its side: there is more room that way.
    let way = if setup.road.is_downs() { Vec2::NEG_Y } else { (line[POINTS] - line[0]).normalize_or(Vec2::X) };
    let line: Vec<Vec2> = line.iter().map(|p| Vec2::new(way.x, -way.y).rotate(p - line[0])).collect();
    let low = line.iter().copied().reduce(Vec2::min).unwrap_or_default();
    let high = line.iter().copied().reduce(Vec2::max).unwrap_or_default();
    let across = (high - low).max(Vec2::splat(1.0));
    let along = (size / across).min_element();
    let scale = Vec2::new(along, (size.y / across.y).min(along * 4.0));
    let edge = (size - across * scale) / 2.0;
    let middle = |p: Vec2| (p - low + (across - (high - low)) / 2.0) * scale + edge;
    line.into_iter().map(middle).collect()
}

/// The nine holes in a row, each from its tee to its cup by the way a car takes.
fn putts(size: Vec2) -> Vec<Vec2> {
    let holes = sim::putt::holes();
    let wide = size.x / holes.len() as f32;
    let one = |(i, h): (usize, &sim::putt::Hole)| {
        // Close enough together that they look like a line.
        let points = [&[h.tee], &h.route[..], &[h.cup]].concat();
        let scale = (size.y / (h.to - h.from)).min((wide - 6.0) / (h.across.1 - h.across.0));
        let middle = Vec2::new(wide * (i as f32 + 0.5), size.y / 2.0);
        let place = move |(x, s): (f32, f32)| {
            middle + Vec2::new(x - (h.across.0 + h.across.1) / 2.0, (h.from + h.to) / 2.0 - s) * scale
        };
        let steps = points.windows(2).flat_map(|p| {
            let (a, b) = (place(p[0]), place(p[1]));
            let count = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
            (0..count).map(move |i| a.lerp(b, i as f32 / count as f32))
        });
        steps.chain([place(h.cup)]).collect::<Vec<_>>()
    };
    holes.iter().enumerate().flat_map(one).collect()
}
