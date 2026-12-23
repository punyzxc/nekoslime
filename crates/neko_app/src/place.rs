//! A place of the little world is a pair of files: a model and a description of its colours, lights and camera.
//!
//! `assets/places/<name>.json` names the model next to it. A new place needs these two files and a [`crate::stage::Place`].
use crate::{
    isles::{Crane, Raised},
    materials::{Decor, DecorLook, DecorMaterial},
    props,
    scene::{Backdrop, KeyLight, Leaf, Textures},
    sky::{Shine, Sky, Sweep},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::storage::ShaderBuffer,
};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceFile {
    model: String,
    pub camera: Shot,
    /// Other ways to look at the same place.
    #[serde(default)]
    pub shots: BTreeMap<String, Shot>,
    /// By the names of materials in the model.
    materials: BTreeMap<String, Look>,
    /// Light that comes from everywhere.
    air: AirLight,
    lights: Vec<Light>,
    /// Things whose names start like this swing by so many radians.
    #[serde(default)]
    sway: BTreeMap<String, f32>,
    /// Things whose names start like this throw no shadow, because nobody would see it.
    #[serde(default)]
    lit: Vec<String>,
    /// Things whose names start like this float up and down by so much, all parts of an island together.
    #[serde(default)]
    pub float: BTreeMap<String, f32>,
    /// Leaves in front of the lens, the player may switch them off.
    #[serde(default)]
    foliage: Vec<String>,
}

/// Where the camera stands and what it looks at.
#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    pub at: [f32; 3],
    /// Degrees down.
    pub pitch: f32,
    /// Degrees to the left around what it looks at.
    #[serde(default)]
    pub yaw: f32,
    /// Vertical angle of view in degrees.
    pub lens: f32,
    pub distance: f32,
    /// The proportions of a window that this shot was made for; a narrower one opens the lens.
    pub aspect: f32,
    /// The sharp plane is this much nearer than `at`.
    pub near: f32,
    /// Smaller = softer things out of focus.
    pub aperture: f32,
}

impl Shot {
    /// On the way from this shot to another one.
    pub fn mix(&self, to: &Self, u: f32) -> Self {
        let go = |a: f32, b: f32| a + (b - a) * u;
        Self {
            at: std::array::from_fn(|i| go(self.at[i], to.at[i])),
            pitch: go(self.pitch, to.pitch),
            yaw: go(self.yaw, to.yaw),
            lens: go(self.lens, to.lens),
            distance: go(self.distance, to.distance),
            aspect: go(self.aspect, to.aspect),
            near: go(self.near, to.near),
            aperture: go(self.aperture, to.aperture),
        }
    }
}

/// Kinds of surfaces, in the order of `decor.wesl`.
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Plain,
    Boards,
    Wool,
    Plaid,
    Window,
    Shade,
    Leaf,
    China,
    Curtain,
    Glow,
    Cloud,
    Sky,
}

/// Colour and strength of the light from above and of the light that the floor gives back.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AirLight {
    night: [(String, f32); 2],
    day: [(String, f32); 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    kind: Kind,
    /// Main colour.
    a: String,
    /// Main colour by day, if it is another one.
    #[serde(default)]
    day: Option<String>,
    /// Second colour.
    #[serde(default)]
    b: Option<String>,
    #[serde(default = "half")]
    rough: f32,
    #[serde(default = "third")]
    shine: f32,
    /// How much of the light of the cats it takes.
    #[serde(default = "half")]
    glow: f32,
    /// Its own number: width of a board, strength of a lamp, number of a drawing.
    #[serde(default)]
    own: f32,
    /// Leaves: how much light comes through. Windows: brightness.
    #[serde(default)]
    through: f32,
    /// Depends on the kind, see the shader.
    #[serde(default)]
    at: [f32; 4],
}

fn half() -> f32 {
    0.5
}
fn third() -> f32 {
    0.3
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Shape {
    /// Lights a small area and throws the shadows of the place.
    Spot,
    Point,
    /// Parallel rays from `from` towards the middle, without shadows.
    Far,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    shape: Shape,
    from: [f32; 3],
    #[serde(default)]
    to: [f32; 3],
    /// Colour and strength.
    night: (String, f32),
    day: (String, f32),
    #[serde(default = "far")]
    range: f32,
    #[serde(default)]
    radius: f32,
    #[serde(default)]
    angles: [f32; 2],
    /// It is the moon and the sun: it goes round and one hands over to the other.
    #[serde(default)]
    sky: bool,
}

fn far() -> f32 {
    60.
}

/// Whoever has it moves a little in the draught.
#[derive(Component)]
pub struct Sway {
    strength: f32,
    phase: f32,
}

/// Hangs in the air and slowly goes up and down.
#[derive(Component, Clone)]
pub struct Float {
    base: Vec3,
    high: f32,
    phase: f32,
    /// Its number among the islands.
    island: usize,
}

impl Float {
    /// Where it is at this moment.
    pub fn now(&self, t: f32, raised: &Raised) -> Vec3 {
        let p = self.phase;
        let way = Vec3::new(0.35 * (t * 0.23 + p).sin(), (t * 0.46 + p).sin(), 0.);
        self.base + way * self.high + Vec3::Y * raised.high(self.island)
    }
}

impl PlaceFile {
    pub fn read(assets: &Path, name: &str) -> Result<Self, String> {
        let path = assets.join("places").join(format!("{name}.json"));
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// How a thing called `name` floats.
    pub fn float(&self, name: &str, base: Vec3) -> Float {
        let all = &mut self.float.iter().enumerate();
        let island = all.find(|(_, (p, _))| name.starts_with(*p));
        let phase = |p: &str| p.bytes().map(f32::from).sum::<f32>() * 0.7;
        Float {
            base,
            high: island.map_or(0., |(_, (_, high))| *high),
            phase: island.map_or(0., |(_, (p, _))| phase(p)),
            island: island.map_or(usize::MAX, |(i, _)| i),
        }
    }

    /// Puts everything on the stage under `root`. `pieces`: the cats whose glow falls on things, `cats`: distance to them.
    /// Returns the lowest and the highest corner of every part, and the points that the model marks.
    pub fn build(
        &self,
        commands: &mut Commands,
        root: Entity,
        assets: &Path,
        textures: &Textures,
        sky: &Sky,
        pieces: &Handle<ShaderBuffer>,
        cats: &dyn Fn(Vec3) -> f32,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<DecorMaterial>,
    ) -> Result<(Boxes, Marks), String> {
        let path = assets.join("places").join(&self.model);
        let (parts, marks) = parts(&path)?;
        let mut boxes = Boxes::new();
        for part in &parts {
            boxes.insert(part.name.clone(), part.reach);
            if cfg!(debug_assertions) {
                let deep = part.points.iter().map(|p| -cats(*p)).fold(0., f32::max);
                if deep > SINK {
                    warn!("a cat goes through {} by {deep:.3}", part.name);
                }
            }
        }
        let mut paints = BTreeMap::new();
        for (name, look) in &self.materials {
            // a drawing is measured from the middle of what it is drawn on, so things may be moved freely
            let on = parts
                .iter()
                .find(|p| p.material == *name && look.kind == Kind::China);
            let middle = on.map_or(Vec3::ZERO, |p| (p.reach.0 + p.reach.1) / 2.);
            let decor = Decor {
                pieces: pieces.clone(),
                look: look
                    .for_shader(middle, &self.air)
                    .map_err(|e| format!("{name}: {e}"))?,
                wood_color: textures.wood_color.clone(),
                wood_surface: textures.wood_surface.clone(),
                noise: textures.noise.clone(),
                sky: sky.buffer.clone(),
            };
            paints.insert(name.as_str(), materials.add(look.material(decor)));
        }
        let mut silhouettes = BTreeMap::new();
        // what has the same paint and moves together is one task for the card and not twenty
        let mut same: BTreeMap<_, (String, Vec<_>)> = BTreeMap::new();
        for (i, part) in parts.into_iter().enumerate() {
            let paint = paints
                .get(part.material.as_str())
                .ok_or_else(|| format!("{}: no colours for {}", path.display(), part.material))?;
            let kind = self.materials[&part.material].kind;
            let lit = matches!(
                kind,
                Kind::Window | Kind::Shade | Kind::Glow | Kind::Leaf | Kind::Cloud | Kind::Sky
            ) || self.lit.iter().any(|p| part.name.starts_with(p));
            let island = self.float(&part.name, Vec3::ZERO).island;
            if !lit {
                silhouettes
                    .entry(island)
                    .or_insert_with(|| (Silhouette::default(), part.name.clone(), paint.clone()))
                    .0
                    .add(&part.points, &part.index);
            }
            debug!("{i}: {}", part.name);
            let sway = self.sway.iter();
            let sway = sway
                .filter(|(p, _)| part.name.starts_with(*p))
                .map(|(_, s)| *s)
                .next();
            let leaf = self.foliage.iter().any(|p| part.name.starts_with(p));
            let crane = Crane::part(&part.name);
            if sway.is_none() && !leaf && crane.is_none() && kind != Kind::Sky {
                same.entry((part.material, island))
                    .or_insert_with(|| (part.name, vec![]))
                    .1
                    .push((part.mesh, part.at));
                continue;
            }
            let mut thing = commands.spawn((
                Mesh3d(meshes.add(part.mesh)),
                MeshMaterial3d(paint.clone()),
                part.at,
                // nothing throws a shadow by itself, see `Silhouette`
                NotShadowCaster,
                self.float(&part.name, part.at.translation),
                ChildOf(root),
            ));
            if let Some(strength) = sway {
                thing.insert(Sway {
                    strength,
                    // all parts of one thing swing together
                    phase: part.at.translation.x * 3.1 + part.at.translation.z,
                });
            }
            if leaf {
                thing.insert(Leaf);
            }
            if let Some(crane) = crane {
                thing.insert(crane);
            }
            if kind == Kind::Sky {
                thing.insert((Backdrop, NoFrustumCulling));
            }
        }
        for ((material, _), (name, things)) in same {
            let Some(mesh) = props::merged(things) else {
                continue;
            };
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(paints[material.as_str()].clone()),
                Transform::default(),
                NotShadowCaster,
                self.float(&name, Vec3::ZERO),
                ChildOf(root),
            ));
        }
        for (shape, name, paint) in silhouettes.into_values() {
            commands.spawn((
                Mesh3d(meshes.add(shape.mesh())),
                MeshMaterial3d(paint),
                Transform::default(),
                self.float(&name, Vec3::ZERO),
                RenderLayers::layer(SHADOWS),
                ChildOf(root),
            ));
        }
        for light in &self.lights {
            light.spawn(commands, root);
        }
        Ok((boxes, marks))
    }
}

impl Look {
    fn for_shader(&self, middle: Vec3, air: &AirLight) -> Result<DecorLook, String> {
        let color = |hex: &str| {
            Srgba::hex(hex)
                .map(|c| LinearRgba::from(c).to_vec3())
                .map_err(|e| format!("{hex}: {e}"))
        };
        let glow = |(hex, strength): &(String, f32)| color(hex).map(|c| (c * *strength).extend(0.));
        let b = self.b.as_deref().map(color).transpose()?;
        let mut look = DecorLook {
            kind: Vec4::new(self.kind as u8 as f32, self.own, 0., self.glow),
            a: color(&self.a)?.extend(1.),
            b: b.unwrap_or(Vec3::splat(self.through)).extend(self.rough),
            at: Vec4::from(self.at) + middle.extend(0.),
            day: color(self.day.as_ref().unwrap_or(&self.a))?.extend(1.),
            up: glow(&air.night[0])?,
            low: glow(&air.night[1])?,
            up_day: glow(&air.day[0])?,
            low_day: glow(&air.day[1])?,
        };
        if self.kind == Kind::Window || self.kind == Kind::Leaf {
            look.b.x = self.through;
        }
        Ok(look)
    }

    fn material(&self, extension: Decor) -> DecorMaterial {
        DecorMaterial {
            base: StandardMaterial {
                reflectance: self.shine,
                // things are hollow, and through a gap one must see their inner wall and not the sky behind them
                double_sided: true,
                cull_mode: None,
                ..default()
            },
            extension,
        }
    }
}

impl Light {
    pub fn spawn(&self, commands: &mut Commands, root: Entity) {
        let shine = Shine::new((&self.night.0, self.night.1), (&self.day.0, self.day.1));
        let from = Vec3::from(self.from);
        let place = Transform::from_translation(from).looking_at(self.to.into(), Vec3::Y);
        let mut light = commands.spawn((shine, place, ChildOf(root)));
        match self.shape {
            Shape::Spot => light.insert((
                SpotLight {
                    range: self.range,
                    radius: self.radius,
                    shadow_maps_enabled: true,
                    inner_angle: self.angles[0],
                    outer_angle: self.angles[1],
                    ..default()
                },
                KeyLight,
                RenderLayers::from_layers(&[0, SHADOWS]),
            )),
            Shape::Point => light.insert(PointLight {
                range: self.range,
                radius: self.radius,
                shadow_maps_enabled: false,
                ..default()
            }),
            Shape::Far => light.insert(DirectionalLight {
                shadow_maps_enabled: false,
                ..default()
            }),
        };
        if self.sky {
            light.insert(Sweep {
                from,
                to: self.to.into(),
            });
        }
    }
}

/// What only the lamps see.
const SHADOWS: usize = 3;

/// All things that move together as one shape that is there only for the shadow. The card gets one task instead of forty.
#[derive(Default)]
struct Silhouette {
    points: Vec<[f32; 3]>,
    index: Vec<u32>,
}

impl Silhouette {
    fn add(&mut self, points: &[Vec3], index: &[u32]) {
        let first = self.points.len() as u32;
        self.points.extend(points.iter().map(Vec3::to_array));
        self.index.extend(index.iter().map(|i| first + i));
    }

    fn mesh(self) -> Mesh {
        let n = self.points.len();
        // the shaders of things expect all of this, though a shadow needs only the points
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32, 1., 0.]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0f32; 2]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1f32; 4]; n])
        .with_inserted_indices(Indices::U32(self.index))
    }
}

pub struct Part {
    pub name: String,
    pub material: String,
    pub mesh: Mesh,
    pub at: Transform,
    reach: (Vec3, Vec3),
    /// Where its points stand.
    points: Vec<Vec3>,
    index: Vec<u32>,
}

/// The lowest and the highest corner of every part, by name.
pub type Boxes = BTreeMap<String, (Vec3, Vec3)>;
/// Points of a model without a shape, by name: where a cat stands, where smoke rises.
pub type Marks = BTreeMap<String, Vec3>;

/// Soft cats may press into soft things this deep.
const SINK: f32 = 0.035;

/// Reads a model right away: the size of the files is small, and nobody has to wait for them later.
pub fn parts(path: &Path) -> Result<(Vec<Part>, Marks), String> {
    let bad = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let bytes = std::fs::read(path).map_err(|e| bad(&e))?;
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&bytes).map_err(|e| bad(&e))?;
    let blob = blob.ok_or_else(|| bad(&"no data inside"))?;
    let (mut parts, mut marks) = (vec![], Marks::new());
    for node in document.nodes() {
        let at = Transform::from_matrix(Mat4::from_cols_array_2d(&node.transform().matrix()));
        let Some(mesh) = node.mesh() else {
            marks.insert(node.name().unwrap_or_default().to_owned(), at.translation);
            continue;
        };
        for p in mesh.primitives() {
            let read = p.reader(|_| Some(&blob));
            let (Some(points), Some(normals), Some(index)) = (
                read.read_positions(),
                read.read_normals(),
                read.read_indices(),
            ) else {
                return Err(bad(&format!("{:?} is not complete", node.name())));
            };
            let points: Vec<_> = points.collect();
            let there: Vec<_> = points.iter().map(|p| at * Vec3::from(*p)).collect();
            // a single broken normal becomes a sparkling dot that the blur turns into a square
            let normals: Vec<[f32; 3]> = normals
                .map(|n| Vec3::from(n).try_normalize().unwrap_or(Vec3::Y).into())
                .collect();
            let uv: Vec<[f32; 2]> = read.read_tex_coords(0).map_or_else(
                || vec![[0.; 2]; points.len()],
                // the picture grows down in glTF, in our shaders it grows up
                |uv| uv.into_f32().map(|[u, v]| [u, 1. - v]).collect(),
            );
            let shade: Vec<[f32; 4]> = read.read_colors(0).map_or_else(
                || vec![[1.; 4]; points.len()],
                |c| c.into_rgba_f32().collect(),
            );
            let index: Vec<u32> = index.into_u32().collect();
            let mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shade)
            .with_inserted_indices(Indices::U32(index.clone()));
            parts.push(Part {
                name: node.name().unwrap_or_default().to_owned(),
                material: p.material().name().unwrap_or_default().to_owned(),
                mesh,
                at,
                reach: there
                    .iter()
                    .fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p))),
                points: there,
                index,
            });
        }
    }
    Ok((parts, marks))
}

/// How far every part of a model reaches.
#[cfg(test)]
pub fn boxes(path: &Path) -> Result<Boxes, String> {
    let (parts, _) = parts(path)?;
    Ok(parts.into_iter().map(|p| (p.name, p.reach)).collect())
}

/// Only the marked points of a model.
#[cfg(test)]
pub fn marks(path: &Path) -> Result<Marks, String> {
    parts(path).map(|(_, marks)| marks)
}

pub fn sway(time: Res<Time>, mut things: Query<(&mut Transform, &Sway)>) {
    let t = time.elapsed_secs();
    for (mut place, sway) in &mut things {
        let (s, p) = (sway.strength, sway.phase);
        place.rotation = Quat::from_euler(
            EulerRot::XYZ,
            s * 0.6 * (t * 0.42 + p).sin(),
            s * 0.5 * (t * 0.31 + p * 2.).cos(),
            s * (t * 0.53 + p).sin(),
        );
    }
}

pub fn float(time: Res<Time>, raised: Res<Raised>, mut things: Query<(&mut Transform, &Float)>) {
    let t = time.elapsed_secs();
    for (mut place, float) in &mut things {
        if float.high == 0. {
            continue;
        }
        place.translation = float.now(t, &raised);
    }
}
