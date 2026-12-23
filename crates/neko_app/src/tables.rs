//! What surrounds the box on every island. The box, the cats and the main light are always the same, see `scene.rs`; the rest is a setting.
//!
//! The first island has its setting in code. Any other one is a pair of files: `assets/tables/<island>.json` and the model it names.
//! An island without such files borrows the table of the first one.
use crate::{
    Screen,
    game::{Game, Library},
    materials::{Air, Surface, SurfaceLook, SurfaceMaterial},
    place::{Light, Marks, parts},
    props,
    scene::{AirLayer, Foliage, Leaf, MainCamera, steam},
    sky::Sky,
};
use bevy::{light::NotShadowCaster, prelude::*};
use neko_core::Cell;
use neko_slime::Dice;
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

/// The root of everything that belongs to the table of one island.
#[derive(Component)]
pub struct Setting {
    pub island: String,
    /// The sun comes through leaves and not through a window.
    pub leaves: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    model: String,
    /// The sun comes through leaves and not through a window.
    #[serde(default)]
    leaves: bool,
    /// By the names of materials in the model.
    materials: BTreeMap<String, Paint>,
    lights: Vec<Light>,
    /// Things whose names start like this throw no shadow.
    #[serde(default)]
    lit: Vec<String>,
    /// Plants whose names start like this move in the wind.
    #[serde(default)]
    wind: Vec<String>,
    /// Those of them that hang close to the lens, the player may switch them off.
    #[serde(default)]
    foliage: Vec<String>,
    #[serde(default)]
    fireflies: usize,
}

/// Kinds of surfaces out of `surface.wesl` that a file may ask for.
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Plain,
    Leaf,
    /// Shines by night, by day it only has its colour.
    Glow,
    /// Two soft shades side by side.
    Moss,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paint {
    kind: Kind,
    a: String,
    /// Moss: the second shade.
    #[serde(default)]
    b: Option<String>,
    #[serde(default = "rough")]
    rough: f32,
    #[serde(default = "shine")]
    shine: f32,
    /// Glow: how strong it is, at which height it is the brightest and how far that reaches.
    #[serde(default)]
    glow: [f32; 3],
}

fn rough() -> f32 {
    0.8
}
fn shine() -> f32 {
    0.22
}

impl Paint {
    fn material(&self, base: &Surface) -> Result<SurfaceMaterial, String> {
        let color = |hex: &str| {
            Srgba::hex(hex)
                .map(|c| LinearRgba::from(c).to_vec4())
                .map_err(|e| format!("{hex}: {e}"))
        };
        let a = color(&self.a)?;
        let b = color(self.b.as_deref().unwrap_or(&self.a))?;
        let kind = match self.kind {
            Kind::Plain => 4.,
            Kind::Leaf => 5.,
            Kind::Glow => 6.,
            Kind::Moss => 8.,
        };
        let sheet = self.kind == Kind::Leaf;
        let [strength, high, reach] = self.glow;
        Ok(SurfaceMaterial {
            base: StandardMaterial {
                reflectance: self.shine,
                double_sided: sheet,
                cull_mode: if sheet {
                    None
                } else {
                    StandardMaterial::default().cull_mode
                },
                ..default()
            },
            extension: Surface {
                look: SurfaceLook {
                    kind: Vec4::new(kind, strength, high, reach),
                    a: a.truncate().extend(0.),
                    b: b.truncate().extend(self.rough),
                },
                ..base.clone()
            },
        })
    }
}

/// One mushroom for a cell of the box: its parts and their paints.
type Sprout = Vec<(Handle<Mesh>, Handle<SurfaceMaterial>)>;

/// The mushrooms that may grow in the box, and for which level they were planted.
#[derive(Resource, Default)]
pub struct Posts {
    kinds: Vec<Sprout>,
    planted: Option<usize>,
}

/// A mushroom that stands in a cell of the box. It is springy, like everything here.
#[derive(Component)]
pub struct Post {
    /// How far it leans, radians, and its speed.
    lean: Vec2,
    push: Vec2,
    /// Height against rest, and its speed.
    tall: Vec2,
    phase: f32,
    yaw: f32,
}

/// Somebody has landed: where and how fast.
#[derive(Message)]
pub struct Thud(pub Vec3, pub f32);

/// A light that flies among the plants.
#[derive(Component)]
pub struct Firefly {
    middle: Vec3,
    phase: f32,
}

/// Builds the settings of all islands that have files. `root`: the place of the table.
pub fn build(
    commands: &mut Commands,
    root: Entity,
    assets: &Path,
    library: &Library,
    base: &Surface,
    sky: &Sky,
    meshes: &mut Assets<Mesh>,
    surfaces: &mut Assets<SurfaceMaterial>,
    airs: &mut Assets<Air>,
) -> Result<Posts, String> {
    let mut posts = Posts::default();
    for chapter in &library.chapters {
        let path = assets.join("tables").join(format!("{}.json", chapter.id));
        if !path.exists() {
            continue;
        }
        let bad = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let text = std::fs::read_to_string(&path).map_err(|e| bad(&e))?;
        let file: TableFile = serde_json::from_str(&text).map_err(|e| bad(&e))?;
        let setting = Setting {
            island: chapter.id.clone(),
            leaves: file.leaves,
        };
        let stage = (setting, Transform::default(), Visibility::Inherited);
        let here = commands.spawn((stage, ChildOf(root))).id();
        let made = file.build(
            commands, here, assets, base, sky, meshes, surfaces, airs, &mut posts,
        );
        made.map_err(|e| bad(&e))?;
    }
    Ok(posts)
}

fn starts(all: &[String], name: &str) -> bool {
    all.iter().any(|p| name.starts_with(p))
}

impl TableFile {
    fn build(
        &self,
        commands: &mut Commands,
        root: Entity,
        assets: &Path,
        base: &Surface,
        sky: &Sky,
        meshes: &mut Assets<Mesh>,
        surfaces: &mut Assets<SurfaceMaterial>,
        airs: &mut Assets<Air>,
        posts: &mut Posts,
    ) -> Result<(), String> {
        let (parts, marks) = parts(&assets.join("tables").join(&self.model))?;
        let mut paints = BTreeMap::new();
        for (name, paint) in &self.materials {
            let made = paint.material(base).map_err(|e| format!("{name}: {e}"))?;
            paints.insert(name.as_str(), surfaces.add(made));
        }
        let mut sprouts: BTreeMap<String, Sprout> = BTreeMap::new();
        // what has the same paint is one task for the card
        let mut same: BTreeMap<(String, bool), Vec<(Mesh, Transform)>> = BTreeMap::new();
        for (i, part) in parts.into_iter().enumerate() {
            let paint = paints
                .get(part.material.as_str())
                .ok_or_else(|| format!("no colours for {}", part.material))?;
            let mut mesh = part.mesh;
            if self.materials[&part.material].kind == Kind::Glow {
                // the pattern of leaves has nothing to do on a lamp
                let flat = vec![[0f32; 2]; mesh.count_vertices()];
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, flat);
            }
            if part.name.starts_with("post") {
                let (kind, _) = part.name.split_once('_').unwrap_or((&part.name, ""));
                let mesh = meshes.add(mesh.transformed_by(part.at));
                let sprout = sprouts.entry(kind.to_owned()).or_default();
                sprout.push((mesh, paint.clone()));
                continue;
            }
            let lit = starts(&self.lit, &part.name);
            if !starts(&self.wind, &part.name) {
                let key = (part.material, lit);
                same.entry(key).or_default().push((mesh, part.at));
                continue;
            }
            let plant = Foliage::new(part.at, i as f32 * 1.9);
            let look = (Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()));
            let mut plant = commands.spawn((look, part.at, plant, ChildOf(root)));
            if lit {
                plant.insert(NotShadowCaster);
            }
            if starts(&self.foliage, &part.name) {
                plant.insert(Leaf);
            }
        }
        for ((material, lit), things) in same {
            let Some(mesh) = props::merged(things) else {
                continue;
            };
            let look = (
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(paints[material.as_str()].clone()),
            );
            let mut thing = commands.spawn((look, Transform::default(), ChildOf(root)));
            if lit {
                thing.insert(NotShadowCaster);
            }
        }
        posts.kinds.extend(sprouts.into_values());
        for light in &self.lights {
            light.spawn(commands, root);
        }
        self.air(commands, root, &marks, base, sky, meshes, airs);
        Ok(())
    }

    /// Steam and fireflies.
    fn air(
        &self,
        commands: &mut Commands,
        root: Entity,
        marks: &Marks,
        base: &Surface,
        sky: &Sky,
        meshes: &mut Assets<Mesh>,
        airs: &mut Assets<Air>,
    ) {
        let mut air = |kind: f32, strength: f32, tint: f32| {
            MeshMaterial3d(airs.add(Air {
                look: Vec4::new(kind, strength, 16. / 9., tint),
                noise: base.noise.clone(),
                sky: sky.buffer.clone(),
            }))
        };
        for (_, mug) in marks.iter().filter(|(name, _)| name.starts_with("steam")) {
            let quad = meshes.add(Rectangle::new(1., 1.));
            commands.spawn((Mesh3d(quad), air(0., 1., 0.), steam(*mug), ChildOf(root)));
        }
        let light = air(3., 4.5, 1.);
        let mut dice = Dice(0xF1E_F1E5);
        for i in 0..self.fireflies {
            // around the box, never over it
            let side = [-1., 1.][i % 2];
            let middle = if i % 3 == 0 {
                Vec3::new(side * (0.4 + 4.8 * dice.roll()), 0.10, -3.75)
            } else {
                Vec3::new(
                    side * (4.9 + 0.8 * dice.roll()),
                    0.35,
                    4.2 * dice.roll() - 2.6,
                )
            };
            let own = (i as f32 * 0.618).fract();
            commands.spawn((
                Mesh3d(meshes.add(props::halo(0.40, own))),
                light.clone(),
                Transform::from_translation(middle),
                Firefly {
                    middle: middle + Vec3::Y * 0.5 * dice.roll(),
                    phase: 40. * dice.roll(),
                },
                NotShadowCaster,
                AirLayer,
                ChildOf(root),
            ));
        }
    }
}

/// Only the setting of the island where one plays is seen. While the game is loading, all of them are.
pub fn change(
    screen: Res<State<Screen>>,
    game: Res<Game>,
    library: Res<Library>,
    mut sky: ResMut<Sky>,
    mut settings: Query<(&Setting, &mut Visibility)>,
) {
    let world = &library.levels[game.level].world;
    let own = settings.iter().any(|(s, _)| s.island == *world);
    let world = if own { world } else { &library.chapters[0].id };
    let loading = *screen.get() == Screen::Loading;
    for (setting, mut visible) in &mut settings {
        let here = setting.island == *world;
        visible.set_if_neq(if here || loading {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if here && sky.leaves != setting.leaves {
            sky.leaves = setting.leaves;
        }
    }
}

/// Mushrooms grow in the cells where nobody may lie.
pub fn plant(
    mut commands: Commands,
    game: Res<Game>,
    library: Res<Library>,
    mut posts: ResMut<Posts>,
    root: Query<(Entity, &crate::stage::Place)>,
    old: Query<Entity, With<Post>>,
) {
    if posts.planted == Some(game.level) || posts.kinds.is_empty() {
        return;
    }
    posts.planted = Some(game.level);
    for e in &old {
        commands.entity(e).despawn();
    }
    let table = root.iter().find(|(_, p)| **p == crate::stage::Place::Table);
    let Some((root, _)) = table else {
        return;
    };
    let level = &library.levels[game.level];
    let board = level.puzzle.board();
    let cells = (0..board.height() as i8)
        .flat_map(|y| (0..board.width() as i8).map(move |x| Cell::new(x, y)))
        .filter(|c| board.inside(*c).is_some_and(|bit| board.free() & bit == 0));
    for (i, cell) in cells.enumerate() {
        let [x, z] = level.world(cell);
        let own = (game.level * 5 + i * 7 + cell.x as usize) as f32;
        let post = Post {
            lean: Vec2::ZERO,
            push: Vec2::ZERO,
            tall: Vec2::X,
            phase: own,
            yaw: own * 2.4,
        };
        // not two of the same kind side by side
        let sprout = &posts.kinds[(game.level + i) % posts.kinds.len()];
        let place = Transform::from_xyz(x, 0., z);
        let stage = (post, place, Visibility::Inherited, ChildOf(root));
        commands.spawn(stage).with_children(|p| {
            for (mesh, paint) in sprout {
                p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone())));
            }
        });
    }
}

/// Mushrooms sway a little, and shiver when somebody lies down beside them.
pub fn sway_posts(
    time: Res<Time>,
    mut thuds: MessageReader<Thud>,
    mut posts: Query<(&mut Transform, &mut Post)>,
) {
    let dt = time.delta_secs().min(0.05) / 4.;
    let t = time.elapsed_secs();
    let thuds: Vec<_> = thuds.read().collect();
    for (mut place, mut post) in &mut posts {
        for Thud(at, speed) in &thuds {
            let away = (place.translation - *at).xz();
            let near = 1. / (1. + away.length_squared());
            post.push += away.normalize_or(Vec2::X) * speed.min(6.) * near * 0.9;
            post.tall.y -= speed.min(6.) * near * 0.7;
        }
        let post = &mut *post;
        for _ in 0..4 {
            post.push += (-post.lean * 210. - post.push * 7.) * dt;
            post.lean += post.push * dt;
            post.tall.y += ((1. - post.tall.x) * 320. - post.tall.y * 10.) * dt;
            post.tall.x += post.tall.y * dt;
        }
        let wind = Vec2::new((t * 0.9 + post.phase).sin(), (t * 0.7 + post.phase).cos()) * 0.012;
        let lean = (post.lean + wind).clamp_length_max(0.24);
        let wide = post.tall.x.clamp(0.6, 1.4).powf(-0.5);
        place.rotation = Quat::from_rotation_x(lean.y)
            * Quat::from_rotation_z(-lean.x)
            * Quat::from_rotation_y(post.yaw);
        place.scale = Vec3::new(wide, post.tall.x.clamp(0.6, 1.4), wide);
    }
}

pub fn fly_about(
    time: Res<Time>,
    camera: Single<&Transform, (With<MainCamera>, Without<Firefly>)>,
    mut lights: Query<(&mut Transform, &Firefly)>,
) {
    let t = time.elapsed_secs();
    for (mut place, fly) in &mut lights {
        let a = t * 0.35 + fly.phase;
        let way = Vec3::new(
            0.42 * a.sin() + 0.16 * (a * 2.7).sin(),
            0.22 * (a * 1.3).sin() + 0.07 * (a * 3.9).cos(),
            0.26 * (a * 0.8).cos(),
        );
        place.translation = fly.middle + way;
        place.rotation = camera.rotation;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A colour that is missing in a file would be found only by a player.
    #[test]
    fn every_table_is_whole() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let content = neko_content::Content::read(&assets.join("content")).unwrap();
        let mut found = 0;
        for file in std::fs::read_dir(assets.join("tables")).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            found += 1;
            let island = path.file_stem().unwrap().to_string_lossy().into_owned();
            assert!(content.chapters.iter().any(|c| c.id == island), "{island}");
            let text = std::fs::read_to_string(&path).unwrap();
            let table: TableFile = serde_json::from_str(&text).unwrap();
            let (parts, marks) = parts(&assets.join("tables").join(&table.model)).unwrap();
            for part in &parts {
                let known = table.materials.contains_key(&part.material);
                assert!(known, "{island}: no colours for {}", part.material);
            }
            for start in table.lit.iter().chain(&table.wind).chain(&table.foliage) {
                let used = parts.iter().any(|p| p.name.starts_with(start.as_str()));
                assert!(used, "{island}: nothing is called {start}");
            }
            assert!(marks.contains_key("steam"), "{island}: the mug is cold");
        }
        assert!(found > 0);
        // whoever blocks cells needs something to put there
        let blocked = |l: &neko_content::LevelDef| l.puzzle.board().free_cells() < 16;
        assert!(content.levels.iter().any(blocked));
    }
}
