//! What moves in the air around the islands. What stands there is in `assets/places/isles.json`, who looks at it is in `atlas.rs`.
use crate::{
    materials::Air,
    place::{Marks, PlaceFile},
    scene::{AirLayer, Dust, Rays, Textures},
    sky::Sky,
};
use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;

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

const RISE: f32 = 0.16;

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

/// A part of a paper crane. The model calls them `crane<number>_<body, left or right>`.
#[derive(Component)]
pub struct Crane {
    who: usize,
    /// The body, or a wing on this side.
    side: f32,
}

/// Where a crane goes round: the middle, how wide, seconds for one round.
const ROUNDS: [(Vec3, Vec3, f32); 3] = [
    (Vec3::new(0.2, 1.75, -0.3), Vec3::new(3.3, 0.35, 2.7), 31.),
    (Vec3::new(0.6, 3.15, -4.6), Vec3::new(8.8, 0.45, 5.4), -74.),
    (Vec3::new(-1.2, 2.65, -5.6), Vec3::new(4.6, 0.45, 3.6), 47.),
];

impl Crane {
    pub fn part(name: &str) -> Option<Self> {
        let (who, part) = name.strip_prefix("crane")?.split_once('_')?;
        let side = match part {
            "left" => -1.,
            "right" => 1.,
            _ => 0.,
        };
        let who = who.parse().ok()?;
        Some(Self { who, side })
    }
}

/// Every crane begins at another place of its way.
fn own(who: usize) -> f32 {
    who as f32 * 2.3
}

/// Where a crane is after so many seconds.
fn on_way(who: usize, t: f32) -> Vec3 {
    let (middle, wide, long) = ROUNDS[who % ROUNDS.len()];
    let a = t / long * TAU + own(who);
    middle + wide * Vec3::new(a.cos(), (a * 2. + own(who)).sin(), a.sin())
}

/// Cranes glide in wide circles, and now and then they beat their wings.
pub fn flutter(time: Res<Time>, mut cranes: Query<(&mut Transform, &Crane)>) {
    let t = time.elapsed_secs();
    for (mut place, crane) in &mut cranes {
        let (.., long) = ROUNDS[crane.who % ROUNDS.len()];
        let own = own(crane.who);
        let (here, soon) = (on_way(crane.who, t), on_way(crane.who, t + 0.4));
        let way = (soon - here).normalize_or(Vec3::X);
        // the head of the model looks along +x
        let head = Quat::from_rotation_y((-way.z).atan2(way.x)) * Quat::from_rotation_z(way.y);
        let beats = (((t * 0.31 + own).sin() - 0.25) * 2.2).clamp(0., 1.);
        let beat = (t * 8.5 + own * 3.).sin();
        let lean = Quat::from_rotation_x(-0.30 * long.signum());
        let wing = -crane.side * (0.16 + beats * 0.55 * beat);
        place.translation = here - Vec3::Y * beats * beat * 0.035;
        place.rotation = head * lean * Quat::from_rotation_x(wing);
    }
}

pub fn build(
    commands: &mut Commands,
    root: Entity,
    file: &PlaceFile,
    marks: &Marks,
    textures: &Textures,
    sky: &Sky,
    meshes: &mut Assets<Mesh>,
    airs: &mut Assets<Air>,
) {
    let quad = meshes.add(Rectangle::new(1., 1.));
    let mut air = |kind: f32, strength: f32| {
        MeshMaterial3d(airs.add(Air {
            look: Vec4::new(kind, strength, 16. / 9., 0.),
            noise: textures.noise.clone(),
            sky: sky.buffer.clone(),
        }))
    };
    for (name, chimney) in marks.iter().filter(|(name, _)| name.ends_with("_smoke")) {
        let at = *chimney + Vec3::Y * 0.40;
        commands.spawn((
            Mesh3d(quad.clone()),
            air(0., 1.0),
            Transform::from_translation(at).with_scale(Vec3::new(0.50, 0.86, 1.)),
            file.float(name, at),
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
    commands.insert_resource(Raised {
        who: None,
        all: vec![Vec2::ZERO; file.float.len()],
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the tip of a wing is from the middle of a crane.
    const WING: f32 = 0.40;

    #[test]
    fn cranes_fly_around_things_and_not_through_them() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let things = crate::place::boxes(&assets.join("places/isles.glb")).unwrap();
        for (who, (.., long)) in ROUNDS.iter().enumerate() {
            for step in 0..600 {
                let at = on_way(who, long.abs() * step as f32 / 600.);
                for (name, (low, high)) in &things {
                    if ["crane", "cloud", "sky", "trail"]
                        .iter()
                        .any(|p| name.starts_with(p))
                    {
                        continue;
                    }
                    let away = (*low - at).max(at - *high).max(Vec3::ZERO).length();
                    assert!(away > WING, "crane {who} hits {name} at {at}: {away:.2}");
                }
            }
        }
    }
}
