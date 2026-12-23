//! The map: islands that float over clouds. What stands there is in `assets/places/isles.json`, here is what moves in the air.
use crate::{
    materials::Air,
    place::PlaceFile,
    scene::{AirLayer, Dust, Textures},
};
use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};
use std::collections::BTreeMap;

/// Where the signs of the islands hang, by the name of the chapter.
#[derive(Resource)]
pub struct Signs(pub BTreeMap<String, Vec3>);

pub fn build(
    commands: &mut Commands,
    root: Entity,
    file: &PlaceFile,
    textures: &Textures,
    meshes: &mut Assets<Mesh>,
    airs: &mut Assets<Air>,
) {
    let mut marks: BTreeMap<String, Vec3> = file
        .marks
        .iter()
        .map(|(name, at)| (name.clone(), Vec3::from(*at)))
        .collect();
    let quad = meshes.add(Rectangle::new(1., 1.));
    let mut air = |kind: f32, strength: f32| {
        MeshMaterial3d(airs.add(Air {
            look: Vec4::new(kind, strength, 16. / 9., 0.),
            noise: textures.noise.clone(),
        }))
    };
    if let Some(chimney) = marks.remove("smoke") {
        let at = chimney + Vec3::Y * 0.40;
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
        Mesh3d(quad),
        air(1., 0.22),
        NotShadowCaster,
        NoFrustumCulling,
        AirLayer,
        Dust(2.4),
        ChildOf(root),
    ));
    commands.insert_resource(Signs(marks));
}
