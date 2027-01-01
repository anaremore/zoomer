//! Looks for faces that lie on each other, or nearly, look the same way and differ in color. On the screen they cut
//! through each other and flicker as the camera moves. Everything that a player can put together is tried: cars with
//! their people, plates, wheels and what is bought for them, from outside and from the driver's seat.
//!
//! How close is too close: corners in the world are only known to about half a millimeter at the end of a course, and
//! the card moves them to a 256th of a pixel. So it takes a little more than that half millimeter up close, and
//! `SLOPE` more for each meter from the camera. Something small is not seen from as far away as something large.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, atomic::{AtomicUsize, Ordering}},
};

use bevy::prelude::*;
use protocol::Tune;
use sim::{CarKind, Damage, Part};

use crate::{
    art::{Facet, Shape},
    cabins::Cabin,
    epic::{self, doll::{Cast, Feel}},
    garage, palace,
    people::{Character, Slot, cast, heads, parts, rear, rig, seat},
    plate::Plate,
    rides, scene,
    rough::crew,
    shop::{ITEMS, Outfit, Shelf, Wear},
    trim,
    tuning::Sits,
    wear,
};

/// In meters: too close from anywhere, and how much more it takes for each meter to the camera.
const APART: f32 = 0.0008;
const SLOPE: f32 = 2.5e-6;
/// How large a pixel is, as a share of how far away it is.
const PIXEL: f32 = 0.65e-3;
/// The cosine of how much two faces lean against each other at most. Those that lean more only meet in a line.
const ALIKE: f32 = 0.9986;
const CELL: f32 = 0.25;
/// What is right before the driver and tiny is looked at like this, as nobody ever sees it from afar.
const LARGER: f32 = 4.0;

struct Face {
    at: [Vec3; 3],
    normal: Vec3,
    color: [u32; 4],
    low: Vec3,
    high: Vec3,
}

/// Those who look at something.
enum Eyes {
    /// From all around, but not from below.
    Around,
    /// From here, which are the places in a car.
    At(Vec<Vec3>),
}

/// A place where two colors fight.
#[derive(Debug)]
struct Fight {
    /// In square centimeters.
    area: f32,
    at: Vec3,
    normal: Vec3,
    gap: f32,
    colors: [[u32; 4]; 2],
}

fn faces(shape: &Shape) -> Vec<Face> {
    let all: Vec<Facet> = shape.clone().take(|_| true);
    all.iter().filter(|f| (f.at[1] - f.at[0]).cross(f.at[2] - f.at[0]).length() > 1e-7).map(|f| {
        let [a, b, c] = f.at;
        let living = crate::art::is_living(f.colors[0][3]);
        let color = f.colors[0].map(|c| (c * 255.0) as u32);
        Face {
            at: f.at,
            normal: f.way(),
            color: if living { [0, 0, 0, color[3]] } else { color },
            low: a.min(b).min(c) - APART * 4.0,
            high: a.max(b).max(c) + APART * 4.0,
        }
    }).collect()
}

/// What is in front of a plane.
fn clip(from: &[Vec3], away: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    (0..from.len()).flat_map(|i| {
        let (c, d) = (from[i], from[(i + 1) % from.len()]);
        let (x, y) = (away(c), away(d));
        let cut = (x * y < 0.0).then(|| c.lerp(d, x / (x - y)));
        (x >= 0.0).then_some(c).into_iter().chain(cut)
    }).collect()
}

fn area(p: &[Vec3]) -> f32 {
    (1..p.len().saturating_sub(1)).map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0]).length() / 2.0).sum()
}

/// The part of `a` that is over `b` and too close to it.
fn overlap(a: &Face, b: &Face) -> Option<(f32, Vec3, f32)> {
    let mut left = a.at.to_vec();
    for k in 0..3 {
        let (p, q) = (b.at[k], b.at[(k + 1) % 3]);
        let into = b.normal.cross(q - p).normalize_or_zero();
        left = clip(&left, |c| into.dot(c - p));
        if left.len() < 3 {
            return None;
        }
    }
    let far = (area(&left).sqrt() / PIXEL).min(1500.0);
    let apart = APART + far * SLOPE;
    let away = |c: Vec3| b.normal.dot(c - b.at[0]);
    left = clip(&left, |c| apart - away(c));
    left = clip(&left, |c| apart + away(c));
    if left.len() < 3 {
        return None;
    }
    let middle = left.iter().sum::<Vec3>() / left.len() as f32;
    Some((area(&left), middle, away(middle).abs()))
}

/// Whether nothing is between this place and somebody this way. Backs of faces are not drawn.
fn open(all: &[Face], from: Vec3, way: Vec3, far: f32) -> bool {
    !all.iter().any(|f| {
        let facing = f.normal.dot(way);
        if facing < 1e-4 {
            return false;
        }
        let t = f.normal.dot(f.at[0] - from) / facing;
        if t < 0.0 || t > far {
            return false;
        }
        let p = from + way * t;
        (0..3).all(|k| (f.at[(k + 1) % 3] - f.at[k]).cross(p - f.at[k]).dot(f.normal) >= 0.0)
    })
}

fn seen(all: &[Face], fight: &Fight, eyes: &Eyes) -> bool {
    let from = fight.at + fight.normal * (fight.gap + 0.0005);
    match eyes {
        Eyes::At(places) => places.iter().any(|eye| {
            let way = *eye - from;
            fight.normal.dot(way) > 0.0 && open(all, from, way.normalize(), way.length())
        }),
        Eyes::Around => (0..120).any(|i| {
            let y = 1.0 - 1.2 * (i as f32 + 0.5) / 120.0;
            let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
            let r = (1.0 - y * y).sqrt();
            let way = Vec3::new(cos * r, y, sin * r);
            fight.normal.dot(way) > 0.1 && open(all, from, way, 30.0)
        }),
    }
}

/// Nobody can tell these apart, so they can't be seen to flicker either.
fn same(a: [u32; 4], b: [u32; 4]) -> bool {
    a[3] == b[3] && (0..3).all(|k| a[k].abs_diff(b[k]) <= 4)
}

/// Everything in a shape that would flicker over at least this many square centimeters.
fn fights(shape: &Shape, eyes: &Eyes, least: f32) -> Vec<Fight> {
    let all = faces(shape);
    let mut cells: HashMap<IVec3, Vec<u32>> = HashMap::new();
    let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
    for (i, f) in all.iter().enumerate() {
        let (a, b) = (cell(f.low), cell(f.high));
        for x in a.x..=b.x {
            for y in a.y..=b.y {
                for z in a.z..=b.z {
                    let middle = (IVec3::new(x, y, z).as_vec3() + 0.5) * CELL;
                    if f.normal.dot(middle - f.at[0]).abs() < CELL * 0.9 {
                        cells.entry(IVec3::new(x, y, z)).or_default().push(i as u32);
                    }
                }
            }
        }
    }
    let mut list: BTreeMap<([u32; 4], [u32; 4], [i32; 3], [i32; 3]), Fight> = BTreeMap::new();
    for (at, cell_faces) in &cells {
        for (n, &i) in cell_faces.iter().enumerate() {
            let a = &all[i as usize];
            for &k in &cell_faces[n + 1..] {
                let b = &all[k as usize];
                // Each pair counts in only one of the cells that both are in.
                if same(a.color, b.color) || a.normal.dot(b.normal) < ALIKE || a.low.cmpgt(b.high).any() || b.low.cmpgt(a.high).any() {
                    continue;
                }
                let Some((area, middle, gap)) = overlap(a, b) else { continue };
                if cell(middle) != *at {
                    continue;
                }
                let colors = [a.color.min(b.color), a.color.max(b.color)];
                let key = (colors[0], colors[1], (middle * 4.0).round().as_ivec3().to_array(), (a.normal * 2.0).round().as_ivec3().to_array());
                let it = list.entry(key).or_insert(Fight { area: 0.0, at: middle, normal: a.normal, gap, colors });
                it.area += area * 1e4;
            }
        }
    }
    list.into_values().filter(|f| f.area > least && seen(&all, f, eyes)).collect()
}

/// Prints what is in one thing, and says how much that was.
fn look(name: &str, shape: &Shape, eyes: &Eyes, least: f32) -> usize {
    // LIKE="waves visor|open at" looks at those only.
    if std::env::var("LIKE").is_ok_and(|like| !like.split('|').any(|l| name.contains(l))) {
        return 0;
    }
    let found = fights(shape, eyes, least);
    for f in &found {
        println!("{name}: {:.2} cm2 at {:.3} faces {:.1} gap {:.2} mm {:x?} {:x?}", f.area, f.at, f.normal, f.gap * 1000.0, f.colors[0], f.colors[1]);
    }
    found.len()
}

/// Looks at many things at once, and fails if there is anything in them.
fn look_at_all(jobs: impl IntoIterator<Item = impl FnOnce() -> usize + Send> + Send) {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 8);
    let (count, queue) = (AtomicUsize::new(0), Mutex::new(jobs.into_iter().collect::<Vec<_>>()));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let job = queue.lock().expect("nobody panics with it").pop();
                let Some(job) = job else { break };
                count.fetch_add(job(), Ordering::Relaxed);
            });
        }
    });
    assert_eq!(count.into_inner(), 0, "places flicker, see above");
}

/// A car and what is on the ground under it.
fn standing(kind: CarKind, paint: crate::art::Rgb, wear: Wear) -> Shape {
    let mut m = trim::whole(kind, paint, wear);
    let road = Sits::of(kind, wear).drop;
    m.add(&crate::shade::shape(sim::Kind::Own(kind)), Transform::from_xyz(0.0, road, 0.0));
    m
}

/// A car as others see it, with somebody in it.
fn outside(kind: CarKind, wear: Wear, who: &Character) -> Shape {
    let paint = garage::paint(kind);
    let mut m = standing(kind, paint, wear);
    m.add(&seat::occupied(kind, paint, who, wear), Transform::IDENTITY);
    m.add(&Plate::default().shape(kind, wear), Transform::IDENTITY);
    m
}

/// The same as its driver sees it.
fn inside(kind: CarKind, wear: Wear, who: &Character) -> (Shape, Eyes) {
    let mut m = standing(kind, garage::paint(kind), wear);
    m.add(&fitted(kind.into(), wear, who), Transform::IDENTITY);
    let eye = garage::fit(kind).eye;
    (m, Eyes::At(vec![eye, eye - Vec3::Z * 0.24]))
}

/// All that is only there for whoever drives.
fn fitted(cabin: Cabin, wear: Wear, who: &Character) -> Shape {
    let (kind, fit) = (cabin.kind, garage::fit(cabin.kind));
    let mut m = Shape::new();
    m.add(&garage::cabin(cabin, trim::paint(wear, cabin.paint), &seat::lap(cabin, who).0.weight()), Transform::from_translation(fit.eye));
    if kind.is_bike() {
        m.add(&crate::bikes::clock(kind), Transform::IDENTITY).add(&crate::bikes::switches(kind), Transform::IDENTITY);
    } else {
        let wheel = Transform::from_translation(fit.eye + garage::steering(kind)).with_rotation(Quat::from_rotation_x(-garage::TILT));
        m.add(&crate::panels::wheels::bare(cabin), wheel);
        for i in 0..2 {
            m.add(&crate::people::rear::pedal(cabin, i), crate::people::rear::pressed(cabin, i, 0.0));
        }
    }
    m.add(&seat::themselves(cabin, who), Transform::IDENTITY);
    if crate::panels::digital::has(kind) {
        m.add(&crate::cluster::all_on(), Transform::from_translation(fit.eye));
    }
    // The glass of the mirrors, in a color of its own.
    for (at, edge, _) in garage::mirrors(cabin) {
        let mut pane = Shape::new();
        for two in edge.windows(2) {
            pane.tri(Vec3::ZERO, two[0].extend(0.0), two[1].extend(0.0), 0x00FF00);
        }
        m.add(&pane, Transform::from_translation(at));
    }
    m
}

/// Something from the road that somebody took: as others see it, and as its driver does.
fn taken(kind: sim::Kind, style: u32, club: Option<u32>) -> [(Shape, Eyes); 2] {
    let (cabin, who) = (Cabin::of(kind, style, club), Character::default());
    let body = match club {
        Some(style) => rides::rolling(crew::taken(style), crew::wheels()),
        None => rides::rolling(rides::driven(kind, style), rides::wheels(kind, style)),
    };
    let (mut seen, mut own) = (body.clone(), body);
    seen.add(&seat::occupied(cabin, cabin.paint, &who, Wear::default()), cabin.frame());
    own.add(&fitted(cabin, Wear::default(), &who), cabin.frame());
    let eye = garage::fit(cabin.kind).eye;
    let eyes = [eye, eye - Vec3::Z * 0.24, seat::beside(cabin.kind, 0)].map(|at| cabin.frame().transform_point(at));
    [(seen, Eyes::Around), (own, Eyes::At(eyes.into()))]
}

fn kinds() -> impl Iterator<Item = CarKind> {
    let only = std::env::var("ONLY").unwrap_or_default();
    CarKind::EVERY.into_iter().filter(move |k| only.is_empty() || format!("{k:?}") == only)
}

fn wearing(item: &'static crate::shop::Item) -> Outfit {
    let mut it = Outfit { driver: Character::default(), wear: Wear::default() };
    it.put_on(item);
    it
}

type Job = Box<dyn FnOnce() -> usize + Send>;

/// Every car, as it comes.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_a_car() {
    let mut jobs: Vec<Job> = Vec::new();
    for kind in kinds() {
        jobs.push(Box::new(move || look(&format!("{kind:?} outside"), &outside(kind, Wear::default(), &Character::default()), &Eyes::Around, 1.0)));
        jobs.push(Box::new(move || {
            let (shape, eyes) = inside(kind, Wear::default(), &Character::default());
            let whole = standing(kind, garage::paint(kind), Wear::default());
            look(&format!("{kind:?} inside"), &shape, &eyes, 0.2) + look(&format!("{kind:?} hood"), &whole, &Eyes::At(vec![garage::fit(kind).hood]), 0.5)
        }));
    }
    // As low as it goes, and with its wheels leaning.
    for kind in kinds().filter(|kind| crate::tuning::fit(*kind).is_some()) {
        let lifted = Tune::lifts(kind).then_some(Tune { height: Tune::LIFTED, camber: 0, tires: 0 });
        for tune in [Tune { height: 2, camber: 2, tires: 0 }, Tune { height: 2, camber: 0, tires: 0 }, Tune { height: 0, camber: 2, tires: 0 }].into_iter().chain(lifted) {
            let wear = Wear::default().tuned(tune);
            jobs.push(Box::new(move || {
                let (shape, eyes) = inside(kind, wear, &Character::default());
                look(&format!("{kind:?} {tune:?}"), &outside(kind, wear, &Character::default()), &Eyes::Around, 1.0)
                    + look(&format!("{kind:?} {tune:?} inside"), &shape, &eyes, 0.2)
            }));
        }
    }
    jobs.push(Box::new(|| look("dump truck", &rides::shape(sim::Kind::Dumper, 0), &Eyes::Around, 1.0)));
    for (name, it) in [("excavator", crate::quarry::digger::house()), ("tracks", crate::quarry::digger::tracks())] {
        jobs.push(Box::new(move || look(name, &it, &Eyes::Around, 4.0)));
    }
    for style in 0..rides::STYLES {
        for kind in [sim::Kind::Car, sim::Kind::Van, sim::Kind::Truck] {
            jobs.push(Box::new(move || look(&format!("{kind:?} {style}"), &rides::shape(kind, style), &Eyes::Around, 1.0)));
        }
    }
    // One of each inside that there is in those, and of each color.
    let road = |kind, styles: std::ops::Range<u32>| styles.map(move |style| (kind, style, None));
    let all = road(sim::Kind::Car, 0..7)
        .chain(road(sim::Kind::Car, sim::studio::PROP..sim::studio::PROP + rides::PROPS))
        .chain([(sim::Kind::Van, 0, None), (sim::Kind::Van, sim::studio::PROP, None), (sim::Kind::Truck, 0, None)])
        .chain((0..crew::STYLES).map(|style| (sim::Kind::Car, 0, Some(style))));
    for (kind, style, club) in all.filter(|_| std::env::var("ONLY").is_err()) {
        jobs.push(Box::new(move || {
            let name = format!("taken {kind:?} {style} {club:?}");
            let [(seen, around), (own, eyes)] = taken(kind, style, club);
            look(&name, &seen, &around, 1.0) + look(&format!("{name} inside"), &own, &eyes, 0.2)
        }));
    }
    // And with a door wide open.
    for (kind, side) in kinds().flat_map(|kind| [-1.0, 1.0].map(|side| (kind, side))) {
        if let Some(m) = crate::doors::swing::wide_open(sim::Kind::Own(kind), 0, side) {
            jobs.push(Box::new(move || look(&format!("{kind:?} open at {side}"), &m, &Eyes::Around, 1.0)));
        }
    }
    look_at_all(jobs);
}

/// The holes of the putting course, with all that is painted on them.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_the_felt() {
    let jobs = palace::build().into_iter().take(sim::putt::HOLES * 2).step_by(2).enumerate().map(|(i, mut piece)| -> Job {
        // Nobody sees what faces the ground.
        piece.shape.take(|f| f.way().y < -0.9);
        Box::new(move || look(&format!("hole {}", i + 1), &piece.shape, &Eyes::Around, 30.0))
    });
    look_at_all(jobs.collect::<Vec<_>>());
}

/// What lies on a road, on top of each other: its paint, the shadow of a car and its lights.
/// The marks of tires are not in it: they are blended over what is there, see `skids`.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_the_road() {
    let glow = ITEMS.iter().find(|it| it.shelf() == Shelf::Glow).expect("there are some");
    let jobs = [("start", scene::start_gate()), ("finish", scene::race_finish()), ("green", scene::green(sim::HALF_ROAD + 2.4))].into_iter().map(|(name, on_it)| -> Job {
        let mut m = scene::road_chunk();
        let place = |z: f32| Transform::from_xyz(0.0, 0.0, z);
        m.add(&on_it, place(-50.0));
        for (kind, z) in [(CarKind::Coupe, -48.0), (CarKind::Bus, -36.0)] {
            let mut car = standing(kind, garage::paint(kind), wearing(glow).wear);
            car.take(|f| f.at.iter().any(|p| p.y > scene::MARK * 2.0));
            car.add(&epic::floor::under_the_car(1), Transform::from_xyz(0.0, epic::floor::HIGH, 3.0));
            m.add(&car, Transform::from_xyz(2.0, 0.0, z));
        }
        m.take(|f| f.way().y < -0.9);
        Box::new(move || look(name, &m, &Eyes::Around, 1.0))
    });
    // What Getaway puts there.
    let more = [("barrier", crate::getaway::barrier()), ("spikes", crate::getaway::spikes()), ("van", crate::getaway::lay_by())].into_iter().map(|(name, on_it)| -> Job {
        let mut m = scene::road_chunk();
        m.add(&on_it, Transform::from_xyz(if name == "spikes" { (sim::HALF_ROAD - 0.6) / 2.0 } else { 0.0 }, 0.0, -50.0));
        m.take(|f| f.way().y < -0.9);
        Box::new(move || look(name, &m, &Eyes::Around, 1.0))
    });
    look_at_all(jobs.chain(more).collect::<Vec<_>>());
}

/// The machines of the casino, painted and played.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_a_machine() {
    let jobs = (0..8).map(|i| -> Job {
        let mut m = crate::lot::casino::machine(i % 4, i > 3);
        m.take(|f| f.way().y < -0.9);
        Box::new(move || look(&format!("machine {i}"), &m, &Eyes::Around, 0.1))
    });
    look_at_all(jobs.collect::<Vec<_>>());
}

/// What stands beside the roads and gets a close look.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_beside_the_road() {
    let mut all: Vec<(String, Shape)> = Vec::new();
    let mut add = |name: String, draw: &dyn Fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        m.take(|f| f.way().y < -0.9);
        all.push((name, m));
    };
    add("gantry".into(), &|m| *m = scene::gantry());
    for (name, it) in [("quarry gate", crate::quarry::props::gate as fn() -> Shape), ("portal", crate::quarry::props::portal), ("stones", crate::quarry::props::heavy)] {
        add(name.into(), &|m| *m = it());
    }
    for way in 0..3 {
        use crate::{lettering::Face, signs::{self, Ad, Front, Icon}};
        let ad = Ad { icon: Icon::Tire, face: Face::Slab, big: "MIRRORS", mid: "USE THEM", small: "WE SELL THEM TOO", colors: [0x2A3A66, 0x3C5088, 0xFFF3DA, 0xF5B82E] };
        add(format!("poster {way}"), &|m| signs::poster(m, Vec3::ZERO, (10.0, 5.0), &ad, way));
        let front = Front { way, face: Face::Script, name: "Moon Coffee", under: "ALL NIGHT", icon: Icon::Cup, color: 0x3FE0E8 };
        add(format!("fascia {way}"), &|m| signs::fascia(m, Vec3::ZERO, (9.0, 1.2), &front, 0x5B4F75));
    }
    for (w, h) in [(2.1, 1.0), (2.6, 1.1), (3.2, 2.3)] {
        add(format!("bend {w}"), &|m| crate::signs::bend(m, Vec3::ZERO, (w, h), true));
    }
    add("night board".into(), &|m| crate::signs::night(m, Vec3::ZERO, (12.0, 4.6), crate::signs::Icon::Moon, ("SLIDE KINDLY", "ASLEEP"), (0xFFB638, 0x3FE0E8)));
    // Chance decides what each of these has, so a few of every kind.
    for seed in 0..12 {
        add(format!("pine {seed}"), &|m| scene::near_pine(m, Vec3::ZERO, 1.2, seed));
        add(format!("hotel {seed}"), &|m| crate::beach::props::hotel(m, ("CASA CADDIE", crate::lettering::Face::Script), (22.0, 14.0, 3 + seed % 4), seed));
        add(format!("stall {seed}"), &|m| crate::beach::props::stall(m, "TACOS", 0x2E8B6F, seed));
        add(format!("building {seed}"), &|m| crate::spiral::building(m, (16.0, 14.0, 4 + seed % 5), seed, Some(1.0)));
        add(format!("parked {seed}"), &|m| *m = crate::rough::parked::car(seed));
    }
    for which in 0..crate::rough::shops::SHOPS.len() {
        add(format!("shop {which}"), &|m| crate::rough::shops::shop(m, &crate::rough::shops::SHOPS[which], 14.0, which as i32));
    }
    all.extend(crate::studio::lunar::samples().into_iter().chain(crate::studio::alpine::samples()).chain(crate::spiral::pass::samples()).chain(crate::spiral::night::samples()).chain(crate::airport::samples()).map(|(name, m)| (name.to_owned(), m)));
    let mut add = |name: String, draw: &dyn Fn(&mut Shape)| {
        let mut m = Shape::new();
        draw(&mut m);
        m.take(|f| f.way().y < -0.9);
        all.push((name, m));
    };
    for which in 0..3 {
        add(format!("stand {which}"), &|m| crate::coast::stall(m, which));
        add(format!("bell tower {which}"), &|m| crate::coast::bell_tower(m, which as i32));
    }
    for which in 0..4 {
        add(format!("overpass {which}"), &|m| *m = crate::highway::build::overpass(which, None));
        add(format!("overpass {which} by night"), &|m| *m = crate::highway::build::overpass(which, Some(0x35E0E8)));
    }
    add("vineyard".into(), &|m| crate::coast::vineyard(m, sim::Road::LongDrive, |x, _| scene::ground(x), (0.0, 30.0), 3));
    add("overlook".into(), &|m| crate::coast::overlook(m));
    add("watchtower".into(), &|m| crate::coast::watchtower(m, 1));
    add("milestone".into(), &|m| crate::coast::milestone(m, "2.5"));
    for which in 0..6 {
        add(format!("landmark {which}"), &|m| crate::beach::front::landmark(m, which));
        add(format!("gap {which}"), &|m| crate::beach::front::gap(m, which, which as i32));
    }
    use crate::lot::{shops, yard};
    for (name, draw) in yard::MADE.into_iter().chain(shops::MADE) {
        add(name.into(), &|m| draw(m));
    }
    all.extend(crate::fairway::samples());
    all.extend(crate::cliffs::samples());
    all.extend(crate::hill::verge::samples());
    all.extend(crate::quarry::benches::build().into_iter().enumerate().map(|(i, draw)| (format!("quarry {i}"), draw())));
    all.extend(crate::quarry::giants::build().into_iter().enumerate().map(|(i, draw)| (format!("giant {i}"), draw())));
    all.extend(crate::quarry::giants::alive().into_iter().enumerate().map(|(i, it)| (format!("giant that moves {i}"), it.0)));
    look_at_all(all.into_iter().map(|(name, m)| -> Job {
        // What a shop has in its window stands anywhere, and narrow sides may meet.
        let least = if name.starts_with("building") { 300.0 } else { 20.0 };
        Box::new(move || look(&name, &m, &Eyes::Around, least))
    }).collect::<Vec<_>>());
}

/// Everything from the shop on every car.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_a_dressed_car() {
    let mut jobs: Vec<Job> = Vec::new();
    for kind in kinds() {
        for item in &ITEMS {
            let on = wearing(item);
            jobs.push(match item.shelf() {
                Shelf::Paint | Shelf::Finish | Shelf::Stripes | Shelf::Wheels | Shelf::Glow | Shelf::Plate => {
                    Box::new(move || look(&format!("{kind:?} {}", item.key), &outside(kind, on.wear, &on.driver), &Eyes::Around, 1.0))
                }
                Shelf::Buddy => Box::new(move || {
                    let mut m = standing(kind, garage::paint(kind), on.wear);
                    let doll = on.wear.buddy().expect("it is one");
                    m.add(&doll.figure(&Cast::default(), &Feel::default()), Transform::from_translation(epic::stand(kind)));
                    look(&format!("{kind:?} {}", item.key), &m, &Eyes::Around, 1.0)
                }),
                Shelf::Sound => Box::new(move || {
                    let mut m = standing(kind, garage::paint(kind), Wear::default());
                    m.add(&crate::speakers::boxes(kind, on.wear.sound().expect("it is one")), Transform::IDENTITY);
                    look(&format!("{kind:?} {}", item.key), &m, &Eyes::Around, 1.0)
                }),
                Shelf::Bobble => Box::new(move || {
                    let small = on.wear.bobble().expect("it is one").figure(&everybody(), &Feel::default());
                    let (mut m, _) = inside(kind, Wear::default(), &Character::default());
                    m.add(&small, epic::dash(kind));
                    let mut large = Shape::new();
                    large.add(&m, Transform::from_scale(Vec3::splat(LARGER)));
                    let eyes = Eyes::At(vec![garage::fit(kind).eye * LARGER]);
                    look(&format!("{kind:?} {} inside", item.key), &large, &eyes, 0.5)
                }),
                _ => continue,
            });
        }
    }
    look_at_all(jobs);
}

/// Every car and some traffic with each panel dented, hanging loose or gone. Crumpled metal may cut
/// through what was on it here and there, but not all along a panel.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_a_wreck() {
    let mut jobs: Vec<Job> = Vec::new();
    for panel in Part::PANELS {
        // One level for each step.
        for level in [30, 60, 100] {
            let mut hurt = Damage::default();
            hurt.set(panel, level);
            hurt.set(Part::FrontLeft, 100);
            let broken = move |whole: &Shape, kind| wear::batter(whole, kind, &hurt, true);
            for kind in kinds() {
                jobs.push(Box::new(move || {
                    let mut m = broken(&trim::whole(kind, garage::paint(kind), Wear::default()), sim::Kind::Own(kind));
                    m.add(&crate::shade::shape(sim::Kind::Own(kind)), Transform::IDENTITY);
                    look(&format!("{kind:?} {panel:?} {}", hurt.step(panel)), &m, &Eyes::Around, 100.0)
                }));
            }
            for (style, kind) in [(0, sim::Kind::Car), (5, sim::Kind::Car), (1, sim::Kind::Van), (2, sim::Kind::Truck)] {
                jobs.push(Box::new(move || {
                    look(&format!("{kind:?}{style} {panel:?} {}", hurt.step(panel)), &broken(&rides::shape(kind, style), kind), &Eyes::Around, 100.0)
                }));
            }
        }
    }
    look_at_all(jobs);
}

fn everybody() -> Cast {
    Cast { rival: Some(cast::look(3)), cuts: 1234, ..default() }
}

/// People in everything that they can put on, two things at a time, and the small figures.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_people() {
    let mut jobs: Vec<Job> = Vec::new();
    let worn = || Slot::ALL.into_iter().filter(|s| !matches!(s, Slot::Body | Slot::Celebration));
    for body in 0..Slot::Body.parts().len() as u8 {
        for a in worn() {
            for b in worn().filter(|b| *b as usize > a as usize) {
                for i in 0..a.parts().len() as u8 {
                    jobs.push(Box::new(move || {
                        (0..b.parts().len() as u8).map(|k| {
                            let mut who = Character::from_text("");
                            for (slot, part) in [(Slot::Body, body), (a, i), (b, k)] {
                                who.wear_part(slot, part);
                            }
                            let name = [(Slot::Body, body), (a, i), (b, k)].map(|(slot, part)| slot.parts()[part as usize].key).join(" ");
                            look(&name, &rig::figure(&who, &rig::Pose::default()), &Eyes::Around, 0.06)
                        }).sum()
                    }));
                }
            }
        }
    }
    // Three moments of every dance, in different clothes. Sleeves may brush past a shirt.
    for (i, part) in Slot::Celebration.parts().iter().enumerate() {
        let parts::Make::Move(dance) = part.make else { continue };
        for k in 0..3 {
            jobs.push(Box::new(move || {
                let who = cast::look(i + k);
                look(&format!("{} {k}", part.key), &rig::figure(&who, &dance(0.7 + k as f32 * 0.9)), &Eyes::Around, 25.0)
            }));
        }
    }
    for item in &ITEMS {
        let wear = wearing(item).wear;
        let Some(doll) = wear.buddy().or(wear.bobble()) else { continue };
        let size = if wear.buddy().is_some() { 1.0 } else { LARGER };
        for i in 0..8 {
            jobs.push(Box::new(move || {
                let feel = epic::rehearsal(i as f32 * 1.7, i as f32 * 0.8, false);
                let mut figure = Shape::new();
                figure.add(&doll.figure(&everybody(), &feel), Transform::from_scale(Vec3::splat(size)));
                look(&format!("{} {i}", item.key), &figure, &Eyes::Around, 0.5)
            }));
        }
    }
    look_at_all(jobs);
}

/// The heads of those one looks at from close by, which are others than those in a crowd, two things at a time.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_heads() {
    let mut jobs: Vec<Job> = Vec::new();
    let worn = [Slot::Shape, Slot::Eyes, Slot::Hair, Slot::Face, Slot::Hat, Slot::Glasses];
    // Whoever has a belly has a rounder head, too.
    let bodies = [0, 6].map(|who| cast::look(who).pick(Slot::Body).part);
    // On felt all of it is made in another way.
    let felt = cast::look(6).pick(Slot::Skin).part;
    // The pupils of Gus Woolly are close on his eyes, and he stays as he is.
    for (body, skin, least) in bodies.into_iter().flat_map(|body| [(body, 0, 0.06), (body, felt, 0.08)]) {
        for (n, a) in worn.into_iter().enumerate() {
            for b in worn.into_iter().skip(n + 1) {
                for i in 0..a.parts().len() as u8 {
                    jobs.push(Box::new(move || {
                        (0..b.parts().len() as u8).map(|k| {
                            let mut who = Character::from_text("");
                            for (slot, part) in [(Slot::Body, body), (Slot::Skin, skin), (a, i), (b, k)] {
                                who.wear_part(slot, part);
                            }
                            let name = [(Slot::Body, body), (Slot::Skin, skin), (a, i), (b, k)].map(|(slot, part)| slot.parts()[part as usize].key).join(" ");
                            look(&name, &parts::handy(&who).1[rig::Joint::Head as usize], &Eyes::Around, least)
                        }).sum()
                    }));
                }
            }
        }
    }
    look_at_all(jobs);
}

/// Everybody whose lips move, with each shape of face, for all that they can say.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_mouths() {
    let mut jobs: Vec<Job> = Vec::new();
    for body in [0, 6].map(|who| cast::look(who).pick(Slot::Body).part) {
        for shape in 0..Slot::Shape.parts().len() as u8 {
            jobs.push(Box::new(move || {
                let mut who = Character::from_text("");
                who.wear_part(Slot::Body, body);
                who.wear_part(Slot::Shape, shape);
                let (limbs, jaw, lips) = parts::talker(&who, false);
                let said = lips.iter().enumerate().flat_map(|(i, pair)| [0.0, 0.35, 1.0].map(|open| (i, pair, open)));
                said.map(|(i, [upper, lower], open)| {
                    let mut head = limbs[rig::Joint::Head as usize].clone();
                    let wide = i as f32 / (heads::SPREADS / 2) as f32 - 1.0;
                    let down = heads::talking(heads::drops(open, wide));
                    head.add(upper, Transform::IDENTITY).add(&jaw, down).add(lower, down);
                    look(&format!("{} {} says {wide} {open}", Slot::Body.parts()[body as usize].key, Slot::Shape.parts()[shape as usize].key), &head, &Eyes::Around, 0.06)
                }).sum()
            }));
        }
    }
    look_at_all(jobs);
}

/// The clothes of those one looks at from close by, two things at a time.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_flickers_on_clothes() {
    fn near(name: &str, who: &Character) -> usize {
        let (frame, limbs) = parts::handy(who);
        let mut all = Shape::new();
        for (limb, place) in limbs.iter().zip(rig::Pose::default().places(&frame)) {
            all.add(limb, place);
        }
        // Trousers may brush past each other at the knee.
        look(name, &all, &Eyes::Around, 0.25)
    }
    let mut jobs: Vec<Job> = Vec::new();
    let worn = [Slot::Top, Slot::Bottoms, Slot::Shoes, Slot::Gloves];
    // Everything that is printed.
    for body in 0..Slot::Body.parts().len() as u8 {
        for slot in worn {
            for part in 0..slot.parts().len() as u8 {
                jobs.push(Box::new(move || {
                    let mut who = Character::from_text("");
                    who.wear_part(Slot::Body, body);
                    who.wear_part(slot, part);
                    (1..who.styles(slot).len()).map(|_| {
                        who.step_style(slot, 1);
                        near(&format!("{} {}", Slot::Body.parts()[body as usize].key, who.to_text()), &who)
                    }).sum()
                }));
            }
        }
    }
    for body in 0..Slot::Body.parts().len() as u8 {
        for (n, a) in worn.into_iter().enumerate() {
            for b in worn.into_iter().skip(n + 1) {
                for i in 0..a.parts().len() as u8 {
                    jobs.push(Box::new(move || {
                        (0..b.parts().len() as u8).map(|k| {
                            let mut who = Character::from_text("");
                            for (slot, part) in [(Slot::Body, body), (a, i), (b, k)] {
                                who.wear_part(slot, part);
                            }
                            let name = [(Slot::Body, body), (a, i), (b, k)].map(|(slot, part)| slot.parts()[part as usize].key).join(" ");
                            near(&name, &who)
                        }).sum()
                    }));
                }
            }
        }
    }
    look_at_all(jobs);
}

/// Round ends that nobody closed: how large, where, and from how many of a hundred sides one looks through them.
/// The backs of faces are not drawn, so there one sees the world behind the car.
fn open_ends(shape: &Shape) -> Vec<(f32, Vec3, usize, [u32; 4])> {
    let all = faces(shape);
    let key = |p: Vec3| (p * 20_000.0).round().as_ivec3();
    let mut edges: HashMap<(IVec3, IVec3), (Vec3, usize)> = HashMap::new();
    for (n, f) in all.iter().enumerate() {
        for k in 0..3 {
            edges.insert((key(f.at[k]), key(f.at[(k + 1) % 3])), (f.at[k], n));
        }
    }
    let mut next: HashMap<IVec3, Vec<(IVec3, Vec3, usize)>> = HashMap::new();
    for (&(a, b), &(at, n)) in edges.iter().filter(|((a, b), _)| !edges.contains_key(&(*b, *a))) {
        next.entry(a).or_default().push((b, at, n));
    }
    let mut found = Vec::new();
    while let Some(&first) = next.keys().min_by_key(|k| k.to_array()) {
        let (mut ring, mut at) = (Vec::new(), first);
        while let Some((b, p, n)) = next.get_mut(&at).and_then(Vec::pop) {
            ring.push((p, n));
            at = b;
            if at == first || ring.len() > 32 {
                break;
            }
        }
        next.retain(|_, ways| !ways.is_empty());
        if at != first || !(4..=32).contains(&ring.len()) {
            continue;
        }
        let middle = ring.iter().map(|r| r.0).sum::<Vec3>() / ring.len() as f32;
        let radius = ring[0].0.distance(middle);
        if !(0.012..0.4).contains(&radius) || ring.iter().any(|r| (r.0.distance(middle) - radius).abs() > radius * 0.04) {
            continue;
        }
        let back = ring.iter().map(|r| all[r.1].at.iter().sum::<Vec3>() / 3.0).sum::<Vec3>() / ring.len() as f32;
        let out = (0..ring.len()).map(|i| (ring[i].0 - middle).cross(ring[(i + 1) % ring.len()].0 - middle)).sum::<Vec3>().normalize_or_zero();
        // A flat face on its own is no pipe.
        if out.dot(middle - back).abs() < radius * 0.1 {
            continue;
        }
        let out = if out.dot(middle - back) < 0.0 { -out } else { out };
        let sides = (0..100)
            .filter(|&i| {
                let y = 1.0 - 1.1 * (i as f32 + 0.5) / 100.0;
                let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
                let r = (1.0 - y * y).sqrt();
                let way = Vec3::new(cos * r, y, sin * r);
                // Something a little way in is as good as a lid.
                out.dot(way) > 0.25 && open(&all, middle - way * 0.12, way, 30.0)
            })
            .count();
        if sides > 5 {
            found.push((radius, middle, sides, all[ring[0].1].color));
        }
    }
    found
}

/// Bars are drawn without their ends, which is fine as long as those are in something.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nobody_looks_into_an_open_end() {
    let mut jobs: Vec<Job> = Vec::new();
    for kind in kinds() {
        jobs.push(Box::new(move || {
            let found = open_ends(&outside(kind, Wear::default(), &Character::default()));
            for (radius, at, sides, color) in &found {
                println!("{kind:?}: {:.0} mm at {at:.3}, seen from {sides} sides, {color:?}", radius * 1000.0);
            }
            found.len()
        }));
    }
    look_at_all(jobs);
}

/// Parts of something that touch none of the rest, and how far they are from it. Nearly touching counts, too. What stands on
/// the road, as wheels do, may be on its own.
fn loose(shape: &Shape) -> Vec<(Vec3, Vec3, f32, usize)> {
    // A truck would take a quarter of an hour that closely.
    let large = shape.bounds().1.distance(shape.bounds().0) > 8.0;
    let step = if large { 0.030 } else { 0.012 };
    // Words are painted this far in front of the metal, and the points are not that close together.
    let near = if large { 0.045 } else { 0.021 };
    let all: Vec<Facet> = shape.clone().take(|_| true);
    let mut group: Vec<usize> = (0..all.len()).collect();
    fn top(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut join = |a: usize, b: usize| {
        let (a, b) = (top(&mut group, a), top(&mut group, b));
        group[a.max(b)] = a.min(b);
    };
    let mut corners: HashMap<IVec3, usize> = HashMap::new();
    for (i, f) in all.iter().enumerate() {
        for p in f.at {
            join(i, *corners.entry((p * 2000.0).round().as_ivec3()).or_insert(i));
        }
    }
    let mut cells: HashMap<IVec3, Vec<(Vec3, usize)>> = HashMap::new();
    let cell = |p: Vec3| (p / near).floor().as_ivec3();
    let around = || (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z))));
    for (i, f) in all.iter().enumerate() {
        let [a, b, c] = f.at;
        let n = ((a.distance(b).max(a.distance(c)).max(b.distance(c)) / step).ceil() as usize).max(1);
        for u in 0..=n {
            for w in 0..=n - u {
                let p = a + (b - a) * (u as f32 / n as f32) + (c - a) * (w as f32 / n as f32);
                // Something is there already, and that has looked around.
                let known = cells.get(&cell(p)).and_then(|all| all.iter().find(|(q, _)| q.distance_squared(p) < (step * 0.42).powi(2)));
                if let Some((_, k)) = known {
                    join(i, *k);
                    continue;
                }
                for by in around() {
                    for (q, k) in cells.get(&(cell(p) + by)).into_iter().flatten() {
                        if q.distance_squared(p) < near * near {
                            join(i, *k);
                        }
                    }
                }
                cells.entry(cell(p)).or_default().push((p, i));
            }
        }
    }
    let mut parts: HashMap<usize, (Vec3, Vec3, usize)> = HashMap::new();
    for (i, f) in all.iter().enumerate() {
        let it = parts.entry(top(&mut group, i)).or_insert((Vec3::MAX, Vec3::MIN, 0));
        f.at.iter().for_each(|p| (it.0, it.1) = (it.0.min(*p), it.1.max(*p)));
        it.2 += 1;
    }
    let most = parts.iter().max_by(|a, b| (a.1.1 - a.1.0).length().total_cmp(&(b.1.1 - b.1.0).length())).map(|(k, _)| *k);
    let points: Vec<(Vec3, usize)> = cells.into_values().flatten().map(|(p, i)| (p, top(&mut group, i))).collect();
    let mut list: Vec<_> = parts.into_iter().filter(|(k, it)| Some(*k) != most && it.0.y > 0.02).map(|(k, (low, high, n))| {
        let own: Vec<Vec3> = points.iter().filter(|p| p.1 == k).map(|p| p.0).step_by(3).collect();
        let far = points.iter().filter(|p| p.1 != k && p.0.cmpgt(low - 0.4).all() && p.0.cmplt(high + 0.4).all()).map(|(p, _)| own.iter().map(|q| q.distance_squared(*p)).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
        ((low + high) / 2.0, high - low, far.sqrt().min(9.0), n)
    }).collect();
    list.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    list
}

fn tell_loose(name: &str, m: &Shape) -> usize {
    let found = loose(m);
    for (at, size, far, n) in &found {
        println!("{name}: at {at:.3} size {size:.3} gap {:.0} mm, {n} faces", far * 1000.0);
    }
    found.len()
}

/// Nothing of a car, or of what is bought for one, hangs in the air. `ONLY=Van` looks at one of them. The gleams on the glass
/// of the Albatross and the Shot Caller do: nobody sees the glass.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_hangs_in_the_air() {
    let mut jobs: Vec<Job> = Vec::new();
    let tell = tell_loose;
    fn whole(kind: CarKind, on: Outfit) -> Shape {
        let paint = garage::paint(kind);
        let mut m = trim::whole(kind, paint, on.wear);
        m.add(&seat::occupied(kind, paint, &on.driver, on.wear), Transform::IDENTITY);
        m.add(&Plate::default().shape(kind, on.wear), Transform::IDENTITY);
        if let Some(sound) = on.wear.sound() {
            m.add(&crate::speakers::boxes(kind, sound), Transform::IDENTITY);
        }
        if let Some(doll) = on.wear.buddy() {
            m.add(&doll.figure(&Cast::default(), &Feel::default()), Transform::from_translation(epic::stand(kind)));
        }
        if let Some(doll) = on.wear.bobble() {
            m.add(&doll.figure(&Cast::default(), &Feel::default()), epic::dash(kind));
        }
        m
    }
    for kind in kinds() {
        jobs.push(Box::new(move || tell(&format!("{kind:?}"), &whole(kind, Outfit { driver: Character::default(), wear: Wear::default() }))));
        for item in ITEMS.iter().filter(|i| matches!(i.shelf(), Shelf::Wheels | Shelf::Plate | Shelf::Buddy | Shelf::Bobble | Shelf::Sound)) {
            jobs.push(Box::new(move || tell(&format!("{kind:?} {}", item.key), &whole(kind, wearing(item)))));
        }
        for item in ITEMS.iter().filter(|i| Tune::lifts(kind) && i.shelf() == Shelf::Wheels) {
            let on = Outfit { driver: Character::default(), wear: wearing(item).wear.tuned(Tune { height: Tune::LIFTED, ..default() }) };
            jobs.push(Box::new(move || tell(&format!("{kind:?} lifted {}", item.key), &whole(kind, on.clone()))));
        }
    }
    look_at_all(jobs);
}

/// The same for the traffic, as it drives and as one gets it by stealing it.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_hangs_from_the_traffic() {
    let mut jobs: Vec<Job> = Vec::new();
    let tell = tell_loose;
    let wanted = |kind: &sim::Kind| std::env::var("ONLY").map_or(true, |only| only == format!("{kind:?}"));
    for (kind, n) in [(sim::Kind::Car, rides::STYLES), (sim::Kind::Van, rides::STYLES), (sim::Kind::Truck, rides::STYLES), (sim::Kind::Taxi, 1)].into_iter().filter(|(kind, _)| wanted(kind)) {
        for style in (0..n).chain(sim::studio::PROP..sim::studio::PROP + rides::PROPS) {
            jobs.push(Box::new(move || tell(&format!("road {kind:?} {style}"), &rides::shape(kind, style))));
            jobs.push(Box::new(move || tell(&format!("taken {kind:?} {style}"), &taken(kind, style, None)[0].0)));
        }
    }
    for style in (0..crew::STYLES).filter(|_| wanted(&sim::Kind::Car)) {
        jobs.push(Box::new(move || tell(&format!("club {style}"), &taken(sim::Kind::Car, 0, Some(style))[0].0)));
    }
    look_at_all(jobs);
}

/// Where the inside of a car comes out of its metal: below the windows somebody beside it, in front of it, behind it or
/// under it sees a piece of it.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn no_inside_comes_through_the_metal() {
    fn tell(name: &str, cabin: Cabin, body: &Shape) -> usize {
        let place = cabin.frame();
        let paint = cabin.paint;
        let mut inside = Shape::new();
        inside.add(&garage::looked_into(cabin, paint, &seat::lap(cabin, &Character::default()).0.weight()), place);
        let belt = garage::fit(cabin.kind).eye.y - 0.30 + place.translation.y;
        let metal = faces(body);
        let mut done = std::collections::HashSet::new();
        let mut looked: HashMap<(IVec3, IVec3), bool> = HashMap::new();
        let mut found: Vec<(Vec3, Vec3)> = Vec::new();
        for f in inside.faces() {
            let [a, b, c] = f.at;
            let n = ((a.distance(b).max(b.distance(c)).max(c.distance(a)) / 0.03).ceil() as usize).max(1);
            for i in 0..=n {
                for j in 0..=n - i {
                    let p = a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32);
                    if p.y > belt || !done.insert((p / 0.02).round().as_ivec3()) {
                        continue;
                    }
                    for way in [Vec3::X * p.x.signum(), Vec3::NEG_Z, Vec3::Z] {
                        // A little beside it, as the halves of a car meet in the very middle. What is open from here all the
                        // way up to the windows is a window itself.
                        let mut out = |up: f32| {
                            let from = p + way * 0.001 + Vec3::new(0.0013, up, 0.0011);
                            *looked.entry((way.as_ivec3(), (from / 0.02).round().as_ivec3())).or_insert_with(|| open(&metal, from, way, 9.0))
                        };
                        if out(0.0) && !(1..).map(|i| i as f32 * 0.02).take_while(|up| p.y + up < belt).all(out) {
                            found.push((way, p));
                        }
                    }
                }
            }
        }
        let mut all = 0;
        for way in [Vec3::X, Vec3::NEG_X, Vec3::NEG_Z, Vec3::Z] {
            let mut left: Vec<Vec3> = found.iter().filter(|f| f.0 == way).map(|f| f.1).collect();
            while let Some(first) = left.pop() {
                let (mut group, mut next) = (vec![first], 0);
                while next < group.len() {
                    let at = group[next];
                    let (near, far): (Vec<_>, Vec<_>) = left.iter().partition(|p| p.distance(at) < 0.08);
                    (left, next) = (far, next + 1);
                    group.extend(near);
                }
                let low = group.iter().copied().reduce(Vec3::min).unwrap_or(first);
                let high = group.iter().copied().reduce(Vec3::max).unwrap_or(first);
                println!("{name}: seen from {way} at {low:.3} to {high:.3}, {} points", group.len());
                all += 1;
            }
        }
        all
    }
    every_cabin(tell);
}

/// Below a car that lies on its roof there is only its floor: neither the cabin nor a pedal comes through that.
#[test]
#[ignore = "a tool"]
fn nothing_comes_through_the_floor() {
    fn tell(name: &str, cabin: Cabin, body: &Shape) -> usize {
        let mut inside = Shape::new();
        inside.add(&garage::looked_into(cabin, cabin.paint, &seat::lap(cabin, &Character::default()).0.weight()), cabin.frame());
        for (which, down) in [(0, 0.0), (0, 1.0), (1, 0.0), (1, 1.0)] {
            inside.add(&rear::pedal(cabin, which), cabin.frame() * rear::pressed(cabin, which, down));
        }
        let metal = faces(body);
        let mut done = std::collections::HashSet::new();
        let mut found: Option<(Vec3, Vec3, usize)> = None;
        for f in inside.faces() {
            let [a, b, c] = f.at;
            let n = ((a.distance(b).max(b.distance(c)).max(c.distance(a)) / 0.03).ceil() as usize).max(1);
            for p in (0..=n).flat_map(|i| (0..=n - i).map(move |j| a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32))) {
                if done.insert((p / 0.02).round().as_ivec3()) && open(&metal, p + Vec3::new(0.0013, -0.001, 0.0011), Vec3::NEG_Y, 9.0) {
                    let it = found.get_or_insert((p, p, 0));
                    *it = (it.0.min(p), it.1.max(p), it.2 + 1);
                }
            }
        }
        if let Some((low, high, n)) = found {
            println!("{name}: at {low:.3} to {high:.3}, {n} points");
        }
        found.map_or(0, |f| f.2)
    }
    every_cabin(tell);
}

fn every_cabin(tell: fn(&str, Cabin, &Shape) -> usize) {
    let mut jobs: Vec<Job> = Vec::new();
    for kind in kinds().filter(|k| !k.is_bike()) {
        jobs.push(Box::new(move || tell(&format!("{kind:?}"), kind.into(), &trim::whole(kind, garage::paint(kind), Wear::default()))));
    }
    for (kind, n) in [(sim::Kind::Car, rides::STYLES), (sim::Kind::Van, 1), (sim::Kind::Truck, 1)] {
        for style in (0..n).chain(sim::studio::PROP..sim::studio::PROP + rides::PROPS) {
            jobs.push(Box::new(move || tell(&format!("taken {kind:?} {style}"), Cabin::of(kind, style, None), &rides::rolling(rides::driven(kind, style), rides::wheels(kind, style)))));
        }
    }
    for style in 0..crew::STYLES {
        jobs.push(Box::new(move || tell(&format!("club {style}"), Cabin::of(sim::Kind::Car, 0, Some(style)), &rides::rolling(crew::taken(style), crew::wheels()))));
    }
    look_at_all(jobs);
}

/// Where the edges of one thing go through the faces of another: how often, and between which corners.
fn crossed(a: &Shape, b: &Shape) -> Option<(usize, Vec3, Vec3)> {
    let bounds = |f: &Facet| (f.at[0].min(f.at[1]).min(f.at[2]), f.at[0].max(f.at[1]).max(f.at[2]));
    let (a, b): (Vec<Facet>, Vec<Facet>) = (a.clone().take(|_| true), b.clone().take(|_| true));
    let (low, high) = a.iter().map(bounds).reduce(|x, y| (x.0.min(y.0), x.1.max(y.1)))?;
    let near: Vec<_> = b.iter().map(|f| (f, bounds(f))).filter(|(_, (l, h))| l.cmple(high).all() && h.cmpge(low).all()).collect();
    let mut found: Option<(usize, Vec3, Vec3)> = None;
    let mut cut = |from: Vec3, to: Vec3, f: &Facet| {
        let (way, u, w) = (to - from, f.at[1] - f.at[0], f.at[2] - f.at[0]);
        let p = way.cross(w);
        let det = u.dot(p);
        if det.abs() < 1e-10 {
            return;
        }
        let s = from - f.at[0];
        let q = s.cross(u);
        let (i, k, t) = (s.dot(p) / det, way.dot(q) / det, w.dot(q) / det);
        if i >= 0.0 && k >= 0.0 && i + k <= 1.0 && (0.0..=1.0).contains(&t) {
            let at = from + way * t;
            let it = found.get_or_insert((0, at, at));
            *it = (it.0 + 1, it.1.min(at), it.2.max(at));
        }
    };
    for f in &a {
        let (l, h) = bounds(f);
        for (g, (gl, gh)) in &near {
            if l.cmple(*gh).all() && h.cmpge(*gl).all() {
                for i in 0..3 {
                    cut(f.at[i], f.at[(i + 1) % 3], g);
                    cut(g.at[i], g.at[(i + 1) % 3], f);
                }
            }
        }
    }
    found
}

/// Whoever stands on the roof goes through nothing there, not through what makes the music, and on a bike not through
/// the rider.
#[test]
#[ignore = "by hand, after changes to what things look like"]
fn nothing_goes_through_a_buddy() {
    let bad = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for kind in kinds() {
            let bad = &bad;
            s.spawn(move || {
                let paint = garage::paint(kind);
                for item in &ITEMS {
                    let on = wearing(item);
                    if on.wear.buddy().is_none() {
                        continue;
                    }
                    let mut car = trim::whole(kind, paint, on.wear);
                    car.add(&seat::occupied(kind, paint, &Character::default(), on.wear), Transform::IDENTITY);
                    let what = if let Some(doll) = on.wear.buddy() {
                        let mut m = Shape::new();
                        m.add(&doll.figure(&Cast::default(), &Feel::default()), Transform::from_translation(epic::stand(kind)));
                        for (name, sound) in ITEMS.iter().filter_map(|i| Some((i.key, wearing(i).wear.sound()?))) {
                            if let Some(at) = crossed(&m, &crate::speakers::boxes(kind, sound)) {
                                bad.lock().unwrap().push(format!("{kind:?} {} and {name}: {at:.2?}", item.key));
                            }
                        }
                        m
                    } else {
                        continue;
                    };
                    // Its soles may rest on it.
                    let sole = epic::stand(kind).y + 0.03;
                    if let Some(at) = crossed(&what, &car).filter(|at| at.2.y > sole) {
                        bad.lock().unwrap().push(format!("{kind:?} {}: {at:.2?}, stands at {:.2?}", item.key, epic::stand(kind)));
                    }
                }
            });
        }
    });
    let mut bad = bad.into_inner().unwrap();
    bad.sort();
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
}
