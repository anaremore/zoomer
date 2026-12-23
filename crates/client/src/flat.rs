//! Looks for faces that lie in the same plane, look the same way, overlap and differ in color. On the screen they cut
//! through each other and flicker as the camera moves. Prints a list, so it is only run by hand:
//! `cargo test -p zoomer flat -- --ignored --nocapture`

use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::{ecs::world::CommandQueue, mesh::{Indices, VertexAttributeValues}, prelude::*};
use sim::Road;

use crate::{art::Ink, courses, scene::{self, Ground}, track::{at, facing}};

/// How far apart two planes are at most, in meters, and the smallest overlap that counts, in square meters.
const APART: f32 = 0.005;
const LEAST: f32 = 0.02;
const CELL: f32 = 2.0;

struct Face {
    at: [Vec3; 3],
    normal: Vec3,
    color: [f32; 4],
    /// Which mesh it is in.
    of: usize,
}

fn faces(mesh: &Mesh, place: Transform, of: usize, all: &mut Vec<Face>) {
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { return };
    let Some(Indices::U32(corners)) = mesh.indices() else { return };
    for three in corners.chunks(3) {
        let p = [0, 1, 2].map(|k| place.transform_point(at[three[k] as usize].into()));
        let normal = (p[1] - p[0]).cross(p[2] - p[0]);
        // Nobody sees what faces the ground.
        if normal.length() / 2.0 > LEAST && normal.normalize().y > -0.9 {
            all.push(Face { at: p, normal: normal.normalize(), color: colors[three[0] as usize], of });
        }
    }
}

/// The part of one triangle that is inside another, and how large it is.
fn overlap(a: &Face, b: &Face) -> (f32, Vec3) {
    let mut left = a.at.to_vec();
    for k in 0..3 {
        let (p, q) = (b.at[k], b.at[(k + 1) % 3]);
        let into = b.normal.cross(q - p).normalize_or_zero();
        let side = |c: Vec3| into.dot(c - p);
        left = (0..left.len()).flat_map(|i| {
            let (c, d) = (left[i], left[(i + 1) % left.len()]);
            let (x, y) = (side(c), side(d));
            let cut = (x * y < 0.0).then(|| c.lerp(d, x / (x - y)));
            (x >= 0.0).then_some(c).into_iter().chain(cut)
        }).collect();
        if left.len() < 3 {
            return (0.0, Vec3::ZERO);
        }
    }
    let area = (1..left.len() - 1).map(|i| (left[i] - left[0]).cross(left[i + 1] - left[0]).length() / 2.0).sum();
    (area, left.iter().sum::<Vec3>() / left.len() as f32)
}

macro_rules! courses {
    ($($name:ident $road:ident),*) => {
        $(#[test]
        #[ignore = "only prints a list"]
        fn $name() {
            same_plane(Road::$road);
        })*
    };
}
courses!(long LongDrive, coast CoastBends, rough RoughSide, spiral MidnightSpiral, beach BeachBoulevard, palace PuttPalace);

fn same_plane(road: Road) {
    let mut all = Vec::new();
    let courses::Stage { build, liven, .. } = courses::stage(road);
    let pieces = build();
    for (i, piece) in pieces.iter().enumerate() {
        faces(&piece.shape.build(), Transform::IDENTITY, i, &mut all);
    }
    if road != Road::PuttPalace {
        for (i, mesh) in scene::ordinary(road).iter().enumerate() {
            faces(mesh, Transform::IDENTITY, 9000 + i, &mut all);
        }
    }
    let mut world = World::new();
    world.init_resource::<Assets<StandardMaterial>>();
    let mut meshes = Assets::<Mesh>::default();
    let mut queue = CommandQueue::default();
    liven(&mut Commands::new(&mut queue, &world), &mut meshes, &Handle::default(), Ground);
    queue.apply(&mut world);
    // Water is clear, and gets its height while playing. The audience is put in its place on the card.
    let mut things = world.query_filtered::<(Entity, &Mesh3d), With<MeshMaterial3d<Ink>>>();
    let found: Vec<_> = things.iter(&world).map(|(e, mesh)| (e, mesh.0.clone())).collect();
    for (i, (e, mesh)) in found.into_iter().enumerate() {
        let mut place = Transform::IDENTITY;
        let mut up = Some(e);
        while let Some(e) = up {
            place = world.get::<Transform>(e).copied().unwrap_or_default() * place;
            up = world.get::<ChildOf>(e).map(|c| c.parent());
        }
        if let Some(mesh) = meshes.get(&mesh) {
            faces(mesh, place, pieces.len() + i, &mut all);
        }
    }
    let mut cells: HashMap<IVec3, Vec<usize>> = HashMap::new();
    for (i, f) in all.iter().enumerate() {
        let low = f.at[0].min(f.at[1]).min(f.at[2]) - APART;
        let high = f.at[0].max(f.at[1]).max(f.at[2]) + APART;
        let (a, b) = ((low / CELL).floor().as_ivec3(), (high / CELL).floor().as_ivec3());
        for x in a.x..=b.x {
            for y in a.y..=b.y {
                for z in a.z..=b.z {
                    // Only where its plane goes through the cell.
                    let middle = (IVec3::new(x, y, z).as_vec3() + 0.5) * CELL;
                    if f.normal.dot(middle - f.at[0]).abs() < CELL * 0.88 {
                        cells.entry(IVec3::new(x, y, z)).or_default().push(i);
                    }
                }
            }
        }
    }
    let mut seen = HashSet::new();
    // Those of the same two colors in the same meter belong to one mistake.
    let mut list: BTreeMap<(usize, usize, usize, [u32; 3], [u32; 3], [i32; 3]), (usize, f32, Vec3, Vec3, f32)> = BTreeMap::new();
    let key = |c: [f32; 4]| [c[0], c[1], c[2]].map(|x| (x * 255.0) as u32);
    for cell in cells.values() {
        for (n, &i) in cell.iter().enumerate() {
            for &k in &cell[n + 1..] {
                let (a, b) = (&all[i], &all[k]);
                if a.normal.dot(b.normal) < 0.9998 || key(a.color) == key(b.color) || !seen.insert((i.min(k), i.max(k))) {
                    continue;
                }
                let (area, middle) = overlap(a, b);
                let gap = a.normal.dot(middle - b.at[0]).abs();
                if area < LEAST || gap > APART {
                    continue;
                }
                let far = |s: &i32| (at(road, 0.0, 0.0, *s as f32).distance(middle) * 100.0) as i32;
                // The putting course is straight.
                let s = if road == Road::PuttPalace { -middle.z as i32 } else { (-40..460).map(|i| i * 10).min_by_key(far).unwrap_or(0) };
                let (of, colors) = ((a.of.min(b.of), a.of.max(b.of)), (key(a.color).min(key(b.color)), key(a.color).max(key(b.color))));
                let it = list.entry((s as usize & 0xffff, of.0, of.1, colors.0, colors.1, (middle / 3.0).round().as_ivec3().to_array())).or_insert((0, 0.0, middle, a.normal, gap));
                it.0 += 1;
                it.1 += area;
            }
        }
    }
    let total: usize = list.values().map(|it| it.0).sum();
    for ((s, a, b, c, d, _), (n, area, at, normal, gap)) in &list {
        println!("s {s} x {:.1} mesh {a}/{b} n={n} {area:.2}m2 at {:.1},{:.1},{:.1} faces {:.1},{:.1},{:.1} gap {:.1}mm {c:?} {d:?}", if road == Road::PuttPalace { at.x } else { (facing(road, *s as f32, 0.0).inverse() * (*at - crate::track::at(road, 0.0, 0.0, *s as f32))).x }, at.x, at.y, -at.z, normal.x, normal.y, normal.z, gap * 1000.0);
    }
    println!("{total} pairs in {} places, {} faces, {} pieces", list.len(), all.len(), pieces.len());
}

/// The same for every car, from outside, with the posts, and as the driver sees it.
#[test]
#[ignore = "only prints a list"]
fn same_plane_on_cars() {
    for i in 0.. {
        let kind = sim::CarKind::from_index(i);
        if kind.index() != i {
            break;
        }
        let paint = crate::garage::paint(kind);
        let mut whole = crate::garage::loaded(kind, paint);
        crate::garage::pillars(&mut whole, kind, paint);
        let mut inside = crate::garage::body(kind, paint);
        inside.add(&crate::garage::cabin(kind, paint), Transform::from_translation(crate::garage::fit(kind).eye));
        for (name, shape) in [("outside", whole), ("inside", inside)] {
            let mesh = shape.build();
            let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
            let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { continue };
            let Some(Indices::U32(corners)) = mesh.indices() else { continue };
            let all: Vec<Face> = corners.chunks(3).filter_map(|three| {
                let p = [0, 1, 2].map(|k| Vec3::from(at[three[k] as usize]));
                let normal = (p[1] - p[0]).cross(p[2] - p[0]);
                let color = colors[three[0] as usize];
                (normal.length() > 1e-4).then(|| Face { at: p, normal: normal.normalize(), color, of: 0 })
            }).collect();
            let key = |c: [f32; 4]| [c[0], c[1], c[2]].map(|x| (x * 255.0) as u32);
            let mut list: BTreeMap<_, (f32, Vec3, Vec3)> = BTreeMap::new();
            for (n, a) in all.iter().enumerate() {
                for b in &all[n + 1..] {
                    let near = a.normal.dot(a.at[0] - b.at[0]).abs() < 0.0008;
                    if !near || a.normal.dot(b.normal) < 0.9998 || key(a.color) == key(b.color) {
                        continue;
                    }
                    let (area, middle) = overlap(a, b);
                    if area > 0.0001 {
                        let it = list.entry((key(a.color), key(b.color), (middle * 3.0).round().as_ivec3().to_array())).or_insert((0.0, middle, a.normal));
                        it.0 += area;
                    }
                }
            }
            for ((c, d, _), (area, at, normal)) in list.iter().filter(|it| it.1.0 > 0.0004) {
                println!("{kind:?} {name}: {:.1} cm2 at {at:.2} faces {normal:.1} {c:?} {d:?}", area * 10000.0);
            }
        }
    }
}
