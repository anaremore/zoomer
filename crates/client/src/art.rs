//! Shared look: the three custom shaders and a tiny low-poly mesh builder.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        RenderApp,
        extract_component::ExtractComponent,
        render_resource::{
            AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
    },
    shader::ShaderRef,
    tasks::{ComputeTaskPool, TaskPool},
};

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/ink.wesl");
    embedded_asset!(app, "shaders/ghost_prepass.wesl");
    embedded_asset!(app, "shaders/sky.wesl");
    embedded_asset!(app, "shaders/print.wesl");
    embedded_asset!(app, "fonts/Kanit-BoldItalic.ttf");
    embedded_asset!(app, "fonts/Kanit-MediumItalic.ttf");
    app.add_plugins((
        MaterialPlugin::<Ink>::default(),
        MaterialPlugin::<Sky>::default(),
        FullscreenMaterialPlugin::<Print>::default(),
    ));
}

/// One material for the whole world. Color lives in the mesh.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Ink {}

impl Material for Ink {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/ink.wesl".into()
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The depth pass draws both sides unless told otherwise, and then the inside
        // of the car's windows hides the whole world from the driver.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Sky {}

impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/sky.wesl".into()
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Seen from the inside.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Speed, time, flash, strength. See `print.wesl`.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct Print {
    pub settings: Vec4,
}

impl FullscreenMaterial for Print {
    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/print.wesl".into()
    }

    fn schedule_configs(
        system: ScheduleConfigs<BoxedSystem>,
    ) -> ScheduleConfigs<BoxedSystem> {
        // Speed lines and grain go on top of motion blur, not through it.
        system
            .in_set(Core3dSystems::PostProcess)
            .after(bevy::post_process::motion_blur::motion_blur)
            .before(bevy::core_pipeline::tonemapping::tonemapping)
    }
}

/// An sRGB color as printed on the palette, e.g. `0xE8503A`.
pub type Rgb = u32;

fn linear(color: Rgb, alpha: f32) -> [f32; 4] {
    let c = Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8).to_linear();
    [c.red, c.green, c.blue, alpha]
}

/// What a face is made of. See `ink.wesl`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Lit,
    /// Shiny, with the sky in it.
    Paint,
    Glass,
    /// Lets light through.
    Leaves,
}

/// Builds flat-shaded meshes. Forward is -z, up is y, right is x.
#[derive(Clone, Default)]
pub struct Shape {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    alpha: Option<f32>,
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    /// Following faces ignore light and shadow.
    pub fn glowing(&mut self) -> &mut Self {
        self.alpha = Some(0.0);
        self
    }

    /// Following faces are lit from the front whatever is above them, so the inside of
    /// a car is not a black hole.
    pub fn indoors(&mut self) -> &mut Self {
        self.alpha = Some(0.85);
        self
    }

    pub fn sea(&mut self) -> &mut Self {
        self.alpha = Some(0.5);
        self
    }

    pub fn lit(&mut self) -> &mut Self {
        self.alpha = None;
        self
    }

    pub fn surface(&mut self, surface: Surface) -> &mut Self {
        self.alpha = Some(match surface {
            Surface::Lit => 1.0,
            Surface::Paint => 2.0,
            Surface::Glass => 3.0,
            Surface::Leaves => 4.0,
        });
        self
    }

    /// A smooth sheet through a grid of points. Seen from the front, rows go up and
    /// each row runs to the right. Faces whose color is `None` are left out. A sheet
    /// whose rows end where they began is smooth across the seam.
    pub fn skin(
        &mut self,
        rows: &[Vec<Vec3>],
        color: impl Fn(usize, usize) -> Option<Rgb>,
    ) -> &mut Self {
        let (n, k) = (rows.len(), rows[0].len());
        let mut normals = vec![vec![Vec3::ZERO; k]; n];
        for i in 0..n - 1 {
            for j in 0..k - 1 {
                let (a, b, c, d) = (rows[i][j], rows[i][j + 1], rows[i + 1][j + 1], rows[i + 1][j]);
                let face = (c - a).cross(d - b);
                for (p, q) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                    normals[p][q] += face;
                }
            }
        }
        for (row, normals) in rows.iter().zip(&mut normals) {
            if row[0].distance(row[k - 1]) < 1e-4 {
                let both = normals[0] + normals[k - 1];
                (normals[0], normals[k - 1]) = (both, both);
            }
        }
        for i in 0..n - 1 {
            for j in 0..k - 1 {
                let Some(color) = color(i, j) else { continue };
                let color = linear(color, self.alpha.unwrap_or(1.0));
                let corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i, j), (i + 1, j + 1), (i + 1, j)];
                for face in corners.chunks(3) {
                    let p = [0, 1, 2].map(|q| rows[face[q].0][face[q].1]);
                    let flat = (p[1] - p[0]).cross(p[2] - p[0]);
                    if flat.length_squared() < 1e-12 {
                        continue;
                    }
                    self.positions.extend(p);
                    self.normals.extend(
                        [0, 1, 2].map(|q| normals[face[q].0][face[q].1].normalize_or(flat.normalize())),
                    );
                    self.colors.extend([color; 3]);
                }
            }
        }
        self
    }

    /// A round bar between two points.
    pub fn rod(&mut self, from: Vec3, to: Vec3, radius: f32, sides: usize, color: Rgb) -> &mut Self {
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
        let ring = |at: Vec3| -> Vec<Vec3> {
            (0..=sides)
                .map(|i| {
                    let a = (i % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                    at + turn * Vec3::new(a.cos() * radius, 0.0, -a.sin() * radius)
                })
                .collect()
        };
        self.skin(&[ring(from), ring(to)], |_, _| Some(color))
    }

    /// A smooth round shape from radius and height pairs, bottom to top.
    pub fn lathe(
        &mut self,
        base: Vec3,
        profile: &[(f32, f32)],
        sides: usize,
        color: impl Fn(usize) -> Rgb,
    ) -> &mut Self {
        let rows: Vec<Vec<Vec3>> = profile
            .iter()
            .map(|&(r, y)| {
                (0..=sides)
                    .map(|i| {
                        let a = (i % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                        base + Vec3::new(a.cos() * r, y, -a.sin() * r)
                    })
                    .collect()
            })
            .collect();
        self.skin(&rows, |i, _| Some(color(i)))
    }

    /// A smooth lump, squashed by `radius` and knobbly by `rough`.
    pub fn blob(&mut self, center: Vec3, radius: Vec3, rough: f32, seed: i32, color: Rgb) -> &mut Self {
        let (rings, sides) = (7, 11);
        let rows: Vec<Vec<Vec3>> = (0..=rings)
            .map(|r| {
                let a = r as f32 / rings as f32 * std::f32::consts::PI;
                (0..=sides)
                    .map(|s| {
                        let b = (s % sides) as f32 / sides as f32 * std::f32::consts::TAU;
                        let pole = r == 0 || r == rings;
                        let n = if pole { 0.5 } else { scatter(seed, r * 31 + (s % sides) as i32) };
                        let way = Vec3::new(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin());
                        center + radius * way * (1.0 + (n - 0.5) * rough)
                    })
                    .collect()
            })
            .collect();
        self.skin(&rows, |_, _| Some(color))
    }

    /// Adds the same shape on the other side of x = 0.
    pub fn mirrored(&mut self) -> &mut Self {
        let flip = |p: &Vec3| Vec3::new(-p.x, p.y, p.z);
        for i in (0..self.positions.len()).step_by(3) {
            for k in [i, i + 2, i + 1] {
                self.positions.push(flip(&self.positions[k]));
                self.normals.push(flip(&self.normals[k]));
                self.colors.push(self.colors[k]);
            }
        }
        self
    }

    #[cfg(test)]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (low, high) = (Vec3::MAX, Vec3::MIN);
        self.positions.iter().fold((low, high), |(low, high), p| (low.min(*p), high.max(*p)))
    }

    #[cfg(test)]
    pub fn points(&self) -> impl Iterator<Item = &Vec3> {
        self.positions.iter()
    }

    #[cfg(test)]
    pub fn normals(&self) -> impl Iterator<Item = &Vec3> {
        self.normals.iter()
    }

    /// Only its outline is left: everything in one color.
    pub fn silhouette(&mut self, color: Rgb) -> &mut Self {
        self.colors.fill(linear(color, 0.0));
        self
    }

    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        self.positions.len() / 3
    }

    /// Counter-clockwise when seen from the front.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Rgb) -> &mut Self {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.positions.extend([a, b, c]);
        self.normals.extend([n; 3]);
        self.colors.extend([linear(color, self.alpha.unwrap_or(1.0)); 3]);
        self
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Rgb) -> &mut Self {
        self.tri(a, b, c, color).tri(a, c, d, color)
    }

    /// Horizontal rectangle facing up.
    pub fn floor(&mut self, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb) -> &mut Self {
        self.quad(
            Vec3::new(x.0, y, z.1),
            Vec3::new(x.1, y, z.1),
            Vec3::new(x.1, y, z.0),
            Vec3::new(x.0, y, z.0),
            color,
        )
    }

    /// A block whose top may be narrower or shifted: `(half width, front z, back z)`.
    pub fn block(
        &mut self,
        y: (f32, f32),
        bottom: (f32, f32, f32),
        top: (f32, f32, f32),
        color: Rgb,
    ) -> &mut Self {
        self.block_at(0.0, y, bottom, top, color)
    }

    pub fn block_at(
        &mut self,
        x: f32,
        y: (f32, f32),
        bottom: (f32, f32, f32),
        top: (f32, f32, f32),
        color: Rgb,
    ) -> &mut Self {
        let t = Self::corners(x, y.1, top);
        self.tub(x, y, bottom, top, color).quad(t[0], t[1], t[2], t[3], color)
    }

    fn corners(x: f32, y: f32, (w, front, back): (f32, f32, f32)) -> [Vec3; 4] {
        [(-w, back), (w, back), (w, front), (-w, front)].map(|(dx, z)| Vec3::new(x + dx, y, z))
    }

    /// The same as `block_at` without the top, for things one can look into.
    pub fn tub(
        &mut self,
        x: f32,
        y: (f32, f32),
        bottom: (f32, f32, f32),
        top: (f32, f32, f32),
        color: Rgb,
    ) -> &mut Self {
        let (b, t) = (Self::corners(x, y.0, bottom), Self::corners(x, y.1, top));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(b[i], b[j], t[j], t[i], color);
        }
        self.quad(b[3], b[2], b[1], b[0], color)
    }

    /// Plain box from center and full size.
    pub fn cube(&mut self, center: Vec3, size: Vec3, color: Rgb) -> &mut Self {
        let h = size / 2.0;
        let slab = (h.x, center.z - h.z, center.z + h.z);
        self.block_at(center.x, (center.y - h.y, center.y + h.y), slab, slab, color)
    }

    /// Upright tapered column. A zero top radius makes a cone.
    pub fn column(
        &mut self,
        base: Vec3,
        height: f32,
        radius: (f32, f32),
        sides: usize,
        color: Rgb,
    ) -> &mut Self {
        let point = |i: usize, r: f32, y: f32| {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            base + Vec3::new(a.cos() * r, y, -a.sin() * r)
        };
        for i in 0..sides {
            let (a, b) = (point(i, radius.0, 0.0), point(i + 1, radius.0, 0.0));
            let (c, d) = (point(i + 1, radius.1, height), point(i, radius.1, height));
            self.quad(a, b, c, d, color);
            self.tri(d, c, base + Vec3::Y * height, color);
            self.tri(b, a, base, color);
        }
        self
    }

    /// Wheel with a pale hubcap, axle along x.
    pub fn wheel(&mut self, center: Vec3, radius: f32, width: f32, hub: Rgb) -> &mut Self {
        const SIDES: usize = 10;
        let point = |i: usize, r: f32, x: f32| {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            center + Vec3::new(x, a.sin() * r, a.cos() * r)
        };
        let h = width / 2.0;
        for i in 0..SIDES {
            self.quad(
                point(i, radius, h),
                point(i + 1, radius, h),
                point(i + 1, radius, -h),
                point(i, radius, -h),
                0x1D1830,
            );
            for (x, r, color) in [(h, radius, 0x1D1830), (h + 0.01, radius * 0.58, hub)] {
                self.tri(center + Vec3::X * x, point(i + 1, r, x), point(i, r, x), color);
                self.tri(center - Vec3::X * x, point(i, r, -x), point(i + 1, r, -x), color);
            }
        }
        self
    }

    /// Flat disc facing +z.
    pub fn disc(&mut self, center: Vec3, radius: f32, color: Rgb) -> &mut Self {
        const SIDES: usize = 18;
        let point = |i: usize| {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            center + Vec3::new(a.cos(), a.sin(), 0.0) * radius
        };
        for i in 0..SIDES {
            self.tri(center, point(i), point(i + 1), color);
        }
        self
    }

    /// The rim of a steering wheel: a ring around the z axis.
    pub fn ring(&mut self, center: Vec3, radius: f32, thick: f32, color: Rgb) -> &mut Self {
        const AROUND: usize = 28;
        const SIDES: usize = 6;
        let point = |i: usize, k: usize| {
            let turn = std::f32::consts::TAU;
            let (a, b) = (i as f32 / AROUND as f32 * turn, k as f32 / SIDES as f32 * turn);
            let out = radius + b.cos() * thick;
            center + Vec3::new(a.cos() * out, a.sin() * out, b.sin() * thick)
        };
        for i in 0..AROUND {
            for k in 0..SIDES {
                self.quad(point(i, k), point(i + 1, k), point(i + 1, k + 1), point(i, k + 1), color);
            }
        }
        self
    }

    /// Faceted ball, colored by latitude (0 bottom to 1 top) and side.
    pub fn sphere(
        &mut self,
        center: Vec3,
        radius: Vec3,
        (rings, sides): (usize, usize),
        color: impl Fn(usize, usize) -> Rgb,
    ) -> &mut Self {
        let point = |r: usize, s: usize| {
            let a = r as f32 / rings as f32 * std::f32::consts::PI;
            let b = s as f32 / sides as f32 * std::f32::consts::TAU;
            center + radius * Vec3::new(a.sin() * b.cos(), -a.cos(), -a.sin() * b.sin())
        };
        for r in 0..rings {
            for s in 0..sides {
                let c = color(r, s);
                if r > 0 {
                    self.tri(point(r, s), point(r, s + 1), point(r + 1, s + 1), c);
                }
                if r + 1 < rings {
                    self.tri(point(r, s), point(r + 1, s + 1), point(r + 1, s), c);
                }
            }
        }
        self
    }

    /// Everything in another shape, moved, turned or scaled.
    pub fn add(&mut self, other: &Shape, place: Transform) -> &mut Self {
        self.positions.extend(other.positions.iter().map(|&p| place.transform_point(p)));
        self.normals.extend(other.normals.iter().map(|&n| place.rotation * n));
        self.colors.extend(&other.colors);
        self
    }

    /// Moves faces that are already there indoors. See `indoors`.
    pub fn brighten(&mut self) -> &mut Self {
        self.colors.iter_mut().filter(|c| c[3] == 1.0).for_each(|c| c[3] = 0.85);
        self
    }

    /// The same shape with every point moved, and its faces lit to match.
    pub fn warped(&self, f: impl Fn(Vec3) -> Vec3) -> Mesh {
        let positions: Vec<Vec3> = self.positions.iter().map(|&p| f(p)).collect();
        let face = |p: &[Vec3]| (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let normals = positions
            .chunks(3)
            .zip(self.positions.chunks(3).zip(self.normals.chunks(3)))
            .flat_map(|(new, (old, n))| {
                // Round things stay smooth: their normals turn along with the face.
                let turn = Quat::from_rotation_arc(face(old), face(new));
                [0, 1, 2].map(|i| (turn * n[i]).normalize_or(Vec3::Y))
            })
            .collect();
        Self { positions, normals, colors: self.colors.clone(), alpha: None }.build()
    }

    /// Cuts a square out of everything flat near the ground, around a point on it.
    pub fn punch(&mut self, middle: Vec3, half: f32) -> &mut Self {
        type Corner = (Vec3, Vec3, [f32; 4]);
        // The part of a face on one side of a line across x (0) or z (2).
        fn side(face: &[Corner], axis: usize, at: f32, sign: f32) -> Vec<Corner> {
            let mut kept = Vec::new();
            for (i, &a) in face.iter().enumerate() {
                let b = face[(i + 1) % face.len()];
                let (da, db) = ((a.0[axis] - at) * sign, (b.0[axis] - at) * sign);
                if da >= 0.0 {
                    kept.push(a);
                }
                if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                    let t = da / (da - db);
                    kept.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t), a.2));
                }
            }
            kept
        }
        let old = std::mem::take(self);
        self.alpha = old.alpha;
        for i in (0..old.positions.len()).step_by(3) {
            let corner = |j: usize| (old.positions[j], old.normals[j], old.colors[j]);
            let mut rest = vec![corner(i), corner(i + 1), corner(i + 2)];
            let mut pieces = Vec::new();
            if rest.iter().all(|c| (c.0.y - middle.y).abs() < 0.1) {
                for (axis, sign) in [(0, 1.0), (0, -1.0), (2, 1.0), (2, -1.0)] {
                    let edge = middle[axis] + sign * half;
                    pieces.push(side(&rest, axis, edge, sign));
                    rest = side(&rest, axis, edge, -sign);
                }
                // Nothing of it was over the hole, so it can stay whole.
                if rest.len() < 3 {
                    pieces = vec![vec![corner(i), corner(i + 1), corner(i + 2)]];
                }
            } else {
                pieces.push(rest);
            }
            for piece in pieces.iter().filter(|p| p.len() >= 3) {
                for j in 1..piece.len() - 1 {
                    for (p, n, c) in [piece[0], piece[j], piece[j + 1]] {
                        self.positions.push(p);
                        self.normals.push(n);
                        self.colors.push(c);
                    }
                }
            }
        }
        self
    }

    /// The corners of every face and which way it looks.
    #[cfg(test)]
    pub fn faces(&self) -> impl Iterator<Item = ([Vec3; 3], Vec3)> {
        self.positions.chunks(3).map(|p| ([p[0], p[1], p[2]], (p[1] - p[0]).cross(p[2] - p[0])))
    }

    /// Corners that are the same in every way are stored, sent and worked out only once.
    pub fn build(&self) -> Mesh {
        let count = self.positions.len();
        let corner = |i: usize| {
            let (p, n, c) = (self.positions[i], self.normals[i], self.colors[i]);
            [p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], c[3]].map(f32::to_bits)
        };
        // Twins are nearly always close together, so remembering the latest corner in each
        // of a few slots finds them, much faster than remembering them all.
        const SLOTS: u32 = 13;
        let mut seen = vec![u32::MAX; 1 << SLOTS];
        let mut kept: Vec<usize> = Vec::with_capacity(count);
        let indices: Vec<u32> = (0..count)
            .map(|i| {
                let it = corner(i);
                let mixed = it.iter().fold(0_u64, |h, &v| {
                    (h.rotate_left(5) ^ u64::from(v)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                });
                let slot = &mut seen[(mixed >> (64 - SLOTS)) as usize];
                if kept.get(*slot as usize).is_none_or(|&k| corner(k) != it) {
                    *slot = kept.len() as u32;
                    kept.push(i);
                }
                *slot
            })
            .collect();
        let positions: Vec<Vec3> = kept.iter().map(|&i| self.positions[i]).collect();
        let normals: Vec<Vec3> = kept.iter().map(|&i| self.normals[i]).collect();
        let colors: Vec<[f32; 4]> = kept.iter().map(|&i| self.colors[i]).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices))
    }
}

/// Makes meshes on all cores at once, and returns them in order.
pub fn build_all<J: FnOnce() -> Mesh + Send>(jobs: impl IntoIterator<Item = J>) -> Vec<Mesh> {
    ComputeTaskPool::get_or_init(TaskPool::default).scope(|scope| {
        for job in jobs {
            scope.spawn(async move { job() });
        }
    })
}

/// Repeatable 0..1 value for placing scenery.
pub fn scatter(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face of a closed convex shape must point away from its middle.
    fn assert_outward(shape: &Shape, middle: Vec3) {
        for (p, n) in shape.positions.chunks(3).zip(shape.normals.chunks(3)) {
            let face = (p[0] + p[1] + p[2]) / 3.0;
            if n[0].length() > 0.5 {
                assert!((face - middle).dot(n[0]) > -1e-4, "inside-out face at {face}");
            }
        }
    }

    #[test]
    fn meshes_share_corners_but_draw_the_same_triangles() {
        let mut s = Shape::new();
        s.floor((-10.0, 10.0), (-10.0, 10.0), 0.0, 0).punch(Vec3::new(1.0, 0.0, 2.0), 3.5);
        s.cube(Vec3::Y * 5.0, Vec3::ONE, 0x808080).blob(Vec3::Y * 9.0, Vec3::ONE, 0.2, 3, 0x123456);
        let mesh = s.build();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(kept)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        assert!(kept.len() * 2 < s.positions.len());
        let drawn: Vec<Vec3> = mesh.indices().unwrap().iter().map(|i| kept[i].into()).collect();
        assert_eq!(drawn, s.positions);
    }

    #[test]
    fn a_hole_takes_away_just_its_own_size() {
        let mut s = Shape::new();
        s.floor((-10.0, 10.0), (-10.0, 10.0), 0.0, 0).cube(Vec3::Y * 3.0, Vec3::ONE, 0);
        let area = |s: &Shape| -> f32 { s.faces().map(|(_, n)| n.length() / 2.0).sum() };
        let before = area(&s);
        s.punch(Vec3::new(1.0, 0.0, 2.0), 3.5);
        assert!((before - area(&s) - 49.0).abs() < 0.01);
        for (corners, normal) in s.faces() {
            assert!(normal.y >= -1e-3 || corners[0].y > 1.0, "turned over");
        }
        // Off to one side it changes nothing.
        let faces = s.positions.len();
        s.punch(Vec3::new(40.0, 0.0, 0.0), 3.5);
        assert_eq!(s.positions.len(), faces);
    }

    #[test]
    fn shapes_are_not_inside_out() {
        let mut s = Shape::new();
        s.block((0.0, 2.0), (1.0, -2.0, 2.0), (0.7, -1.0, 1.5), 0);
        assert_outward(&s, Vec3::new(0.0, 1.0, 0.0));
        let mut s = Shape::new();
        s.column(Vec3::ZERO, 3.0, (1.0, 0.4), 7, 0);
        assert_outward(&s, Vec3::Y * 1.0);
        let mut s = Shape::new();
        s.wheel(Vec3::ZERO, 0.4, 0.3, 0);
        assert_outward(&s, Vec3::ZERO);
        let mut s = Shape::new();
        s.sphere(Vec3::ZERO, Vec3::ONE, (6, 9), |_, _| 0);
        assert_outward(&s, Vec3::ZERO);
        let mut s = Shape::new();
        s.blob(Vec3::ZERO, Vec3::ONE, 0.2, 3, 0);
        assert_outward(&s, Vec3::ZERO);
        let mut s = Shape::new();
        s.rod(Vec3::new(-1.0, 0.5, 0.0), Vec3::new(1.0, -0.5, 0.0), 0.2, 6, 0);
        assert_outward(&s, Vec3::ZERO);
    }
}
