//! The map: islands that float over clouds. What stands there is in `assets/places/isles.json`, here is what moves in the air.
use crate::{
    materials::Air,
    place::{Boxes, PlaceFile},
    scene::{AirLayer, Dust, Rays, Textures},
    sky::Sky,
};
use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};
use std::collections::BTreeMap;

/// One island: its lowest and highest corner and its number among those that float.
pub struct Spot {
    pub low: Vec3,
    pub high: Vec3,
    pub island: usize,
}

/// The islands by the names of their chapters.
#[derive(Resource)]
pub struct Spots(pub BTreeMap<String, Spot>);

/// How high the islands are above their places: the one under the pointer comes up a little.
#[derive(Resource)]
pub struct Raised {
    pub who: Option<usize>,
    /// Height and speed.
    all: Vec<Vec2>,
}

impl Raised {
    pub fn high(&self, island: usize) -> f32 {
        self.all.get(island).map_or(0., |v| v.x)
    }

    /// Somebody touched it.
    pub fn push(&mut self, island: usize) {
        if let Some(v) = self.all.get_mut(island) {
            v.y -= 1.1;
        }
    }
}

const RISE: f32 = 0.10;

pub fn raise(time: Res<Time>, mut raised: ResMut<Raised>) {
    let dt = time.delta_secs().min(0.05) / 2.;
    let who = raised.who;
    for (i, v) in raised.all.iter_mut().enumerate() {
        let goal = if who == Some(i) { RISE } else { 0. };
        for _ in 0..2 {
            v.y += ((goal - v.x) * 60. - v.y * 7.) * dt;
            v.x += v.y * dt;
        }
    }
}

pub fn build(
    commands: &mut Commands,
    root: Entity,
    file: &PlaceFile,
    things: &Boxes,
    textures: &Textures,
    sky: &Sky,
    meshes: &mut Assets<Mesh>,
    airs: &mut Assets<Air>,
) {
    let mut spots = BTreeMap::new();
    for (island, prefix) in file.float.keys().enumerate() {
        let parts = things.iter().filter(|(name, _)| name.starts_with(prefix));
        let reach = parts
            .map(|(_, reach)| *reach)
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
        if let (Some((low, high)), Some(id)) = (reach, prefix.strip_suffix('_')) {
            spots.insert(id.to_owned(), Spot { low, high, island });
        }
    }
    let quad = meshes.add(Rectangle::new(1., 1.));
    let mut air = |kind: f32, strength: f32| {
        MeshMaterial3d(airs.add(Air {
            look: Vec4::new(kind, strength, 16. / 9., 0.),
            noise: textures.noise.clone(),
            sky: sky.buffer.clone(),
        }))
    };
    if let Some(chimney) = file.marks.get("smoke") {
        let at = Vec3::from(*chimney) + Vec3::Y * 0.40;
        commands.spawn((
            Mesh3d(quad.clone()),
            air(0., 1.0),
            Transform::from_translation(at).with_scale(Vec3::new(0.50, 0.86, 1.)),
            file.float("home_", at),
            NotShadowCaster,
            AirLayer,
            ChildOf(root),
        ));
    }
    commands.spawn((
        Mesh3d(quad.clone()),
        air(2., 1.),
        NotShadowCaster,
        NoFrustumCulling,
        Rays,
        Dust(3.4),
        ChildOf(root),
    ));
    commands.spawn((
        Mesh3d(quad),
        air(1., 0.22),
        NotShadowCaster,
        NoFrustumCulling,
        AirLayer,
        Dust(2.4),
        ChildOf(root),
    ));
    commands.insert_resource(Spots(spots));
    commands.insert_resource(Raised {
        who: None,
        all: vec![Vec2::ZERO; file.float.len()],
    });
}
