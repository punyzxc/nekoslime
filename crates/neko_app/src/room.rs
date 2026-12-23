//! The evening room of the first screen: two cats on a cushion, rain behind the window, a paw lamp.
//!
//! One unit is the width of a cat; the table is at 0 and the camera looks along -Z.
use crate::{
    cats::{dye, jelly},
    materials::*,
    place::Boxes,
    props,
    scene::{AirLayer, Dust, Textures},
    settings::Prefs,
    sound::Sound,
};
use bevy::{
    camera::visibility::NoFrustumCulling, light::NotShadowCaster, mesh::MeshTag, prelude::*,
    render::storage::ShaderBuffer,
};
use neko_slime::{Body, Dice, Figure, Herd, Loaf, MAX_BUBBLES, Piece};

/// The height where the cats lie on the cushion, the same as in `build_room.py`.
const BASE: f32 = 0.40;

const BIG: Loaf = Loaf {
    half: Vec2::new(0.95, 0.68),
    tall: 0.80,
    ear: (
        Vec3::new(0.500, 0.560, -0.05),
        Vec3::new(0.560, 0.795, -0.08),
        0.225,
        0.095,
    ),
    face: 1.38,
};
const SMALL: Loaf = Loaf {
    half: Vec2::new(0.545, 0.42),
    tall: 0.56,
    ear: (
        Vec3::new(0.290, 0.395, -0.03),
        Vec3::new(0.330, 0.565, -0.05),
        0.140,
        0.055,
    ),
    face: 0.86,
};
/// Where the small cat sits, measured from the foot of the big one, and how it leans.
const SEAT: Vec3 = Vec3::new(0.27, 0.655, 0.02);
const LEAN: f32 = -0.15;

/// The two cats of the first screen.
#[derive(Resource)]
pub struct Pals {
    pub herd: Herd,
    pub buffer: Handle<ShaderBuffer>,
    pub pieces: Vec<Piece>,
    bubbles: Vec<Vec<Bubble>>,
    dice: Dice,
}

/// A bubble in a portrait cat: a few big ones hang near the cheeks, small ones rise slowly.
struct Bubble {
    at: Vec3,
    r: f32,
    rise: f32,
    phase: f32,
}

impl Bubble {
    fn several(loaf: &Loaf, dice: &mut Dice) -> Vec<Self> {
        let size = Vec3::new(loaf.half.x, loaf.tall, loaf.half.y);
        let big = [
            (Vec3::new(-0.66, 0.27, 0.42), 0.095),
            (Vec3::new(0.70, 0.23, 0.38), 0.064),
            (Vec3::new(0.80, 0.40, 0.18), 0.042),
        ]
        .map(|(at, r)| (at, r, 0.));
        let small = (big.len()..MAX_BUBBLES).map(|_| {
            let x = dice.roll() * 1.3 - 0.65;
            let z = 0.05 + 0.40 * dice.roll();
            (Vec3::new(x, 0.12, z), 0.012 + 0.018 * dice.roll(), 0.55)
        });
        big.into_iter()
            .chain(small.collect::<Vec<_>>())
            .map(|(at, r, rise)| Self {
                at: at * size,
                r: r * loaf.tall,
                rise: rise * loaf.tall,
                phase: dice.roll(),
            })
            .collect()
    }

    /// Where it is, measured from the foot of the cat, and how big.
    fn at(&self, t: f32) -> (Vec3, f32) {
        let a = t * 0.5 + self.phase * 40.;
        let drift = Vec3::new(a.sin(), 0.8 * (a * 0.7).cos(), 0.) * 0.010;
        if self.rise == 0. {
            return (self.at + drift, self.r);
        }
        let way = (t * 0.045 + self.phase).fract();
        let size = (way * 6.).min(1.) * ((1. - way) * 6.).min(1.);
        (self.at + drift + Vec3::Y * self.rise * way, self.r * size)
    }
}

impl Pals {
    pub fn new(buffers: &mut Assets<ShaderBuffer>) -> Self {
        let dot = Figure::new(&[Vec2::ZERO], &[]);
        let mut dice = Dice(0x2CA7_5EED);
        let low = Vec3::Y * BASE;
        let (mut pieces, mut bodies, mut bubbles) = (vec![], vec![], vec![]);
        for (i, (loaf, at, color, dense)) in [
            (BIG, low, [0.690, 0.610, 0.985], 0.50),
            (SMALL, low + SEAT, [0.985, 0.640, 0.800], 0.80),
        ]
        .into_iter()
        .enumerate()
        {
            let seed = 3.1 + i as f32 * 2.3;
            let mut piece = Piece::default();
            piece.set_loaf(&loaf, seed);
            piece.color = dye(color);
            piece.color.w *= dense;
            piece.look = Vec4::new(2., 2., 0., 0.);
            piece.trim = Vec4::new(0.158, 0.026, 1., 1.);
            bubbles.push(Bubble::several(&loaf, &mut dice));
            bodies.push(Body::new(dot.clone(), at, seed));
            pieces.push(piece);
        }
        Self {
            herd: Herd::pile(bodies, vec![SEAT], BIG.tall),
            buffer: buffers.add(ShaderBuffer::from(
                bytemuck::cast_slice::<_, [f32; 4]>(&pieces).to_vec(),
            )),
            pieces,
            bubbles,
            dice,
        }
    }

    /// How far the nearest cat is and which one.
    pub fn distance(&self, p: Vec3) -> (f32, usize) {
        let (mut near, mut who) = (f32::MAX, 0);
        for (i, loaf) in [BIG, SMALL].iter().enumerate() {
            let q = p - self.herd.bodies[i].nodes[0].p;
            let q = Quat::from_rotation_z(if i == 0 { 0. } else { -LEAN }) * q;
            let d = loaf.distance(q);
            if d < near {
                (near, who) = (d, i);
            }
        }
        (near, who)
    }

    /// The cat under a ray.
    pub fn pick(&self, ray: &Ray3d) -> Option<usize> {
        let mut far = 0.;
        for _ in 0..64 {
            let (near, who) = self.distance(ray.get_point(far));
            if near < 0.01 {
                return Some(who);
            }
            far += near;
            if far > 12. {
                break;
            }
        }
        None
    }

    pub fn press(&mut self, cat: usize, sounds: &mut MessageWriter<Sound>) {
        self.herd.press(cat, 0);
        sounds.write(Sound::Press);
        if self.dice.roll() < 0.5 {
            sounds.write(Sound::Purr);
        }
    }
}

pub fn advance(time: Res<Time>, prefs: Res<Prefs>, mut pals: ResMut<Pals>) {
    let pals = &mut *pals;
    pals.herd.advance(time.delta_secs());
    let t = pals.herd.time;
    for i in 0..pals.pieces.len() {
        let piece = &mut pals.pieces[i];
        piece.set_pose(&pals.herd, i);
        let lean = if i == 0 { 0. } else { LEAN };
        piece.tilt(lean + 0.012 * (t * 0.7 + i as f32).sin());
        let body = &pals.herd.bodies[i];
        let node = &body.nodes[0];
        for (to, bubble) in piece.bubbles.iter_mut().zip(&pals.bubbles[i]) {
            let (at, r) = bubble.at(t);
            let at = Quat::from_rotation_z(lean) * (at * Vec3::new(1., node.s, 1.));
            *to = (node.p + at).extend(if prefs.video.bubbles { r } else { 0. });
        }
        piece.face.y = if pals.herd.squeezed(i) { 2. } else { 0. };
        piece.face.z = t;
    }
}

pub fn build(
    commands: &mut Commands,
    root: Entity,
    things: &Boxes,
    textures: &Textures,
    pals: &Pals,
    meshes: &mut Assets<Mesh>,
    jellies: &mut Assets<JellyMaterial>,
    airs: &mut Assets<Air>,
) {
    let material = jellies.add(jelly(&pals.buffer, true));
    for (i, (loaf, voxel)) in [(BIG, 0.040), (SMALL, 0.026)].iter().enumerate() {
        // the small cat counts as the nearer one, so it is drawn over the big one
        let at = Vec3::new(0., 0.5, i as f32 * 0.4);
        commands.spawn((
            Mesh3d(meshes.add(props::cat(loaf.mesh(*voxel)))),
            MeshMaterial3d(material.clone()),
            MeshTag::new(i as u32),
            Transform::from_translation(at),
            NoFrustumCulling,
            NotShadowCaster,
            ChildOf(root),
        ));
    }
    let quad = meshes.add(Rectangle::new(1., 1.));
    let mut air = |kind: f32, strength: f32| {
        MeshMaterial3d(airs.add(Air {
            look: Vec4::new(kind, strength, 16. / 9., 0.),
            noise: textures.noise.clone(),
        }))
    };
    if let Some((low, high)) = things.get("mug_cup") {
        let steam = Vec3::new((low.x + high.x) / 2., high.y + 0.33, (low.z + high.z) / 2.);
        commands.spawn((
            Mesh3d(quad.clone()),
            air(0., 0.40),
            Transform::from_translation(steam).with_scale(Vec3::new(0.46, 0.72, 1.)),
            NotShadowCaster,
            AirLayer,
            ChildOf(root),
        ));
    }
    commands.spawn((
        Mesh3d(quad),
        air(1., 0.30),
        NotShadowCaster,
        NoFrustumCulling,
        AirLayer,
        Dust(1.2),
        ChildOf(root),
    ));
}
