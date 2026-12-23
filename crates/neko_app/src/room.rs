//! The room of the first screen: two cats on a cushion, rain behind the window. The section «Котики» looks at the same cushion.
//!
//! One unit is the width of a cat; the table is at 0 and the camera looks along -Z.
use crate::{
    Screen,
    cats::{dye, jelly},
    collection::Collection,
    game::{Game, Library},
    look,
    materials::*,
    place::Boxes,
    props,
    scene::{AirLayer, Dust, Textures},
    settings::Prefs,
    sky::Sky,
    sound::Sound,
    visitor,
};
use bevy::{
    camera::visibility::NoFrustumCulling, light::NotShadowCaster, mesh::MeshTag, prelude::*,
    render::storage::ShaderBuffer,
};
use neko_content::CatDef;
use neko_slime::{Body, Dice, Figure, Herd, Loaf, MAX_BUBBLES, Piece};

/// The height where the cats lie on the cushion, the same as in `build_room.py`.
const BASE: f32 = 0.40;

/// Plump: about one and a half times as wide as tall, or the cat looks as if somebody sat on it.
pub const BIG: Loaf = Loaf {
    half: Vec2::new(0.80, 0.66),
    tall: 1.10,
    ear: (
        Vec3::new(0.400, 0.850, -0.05),
        Vec3::new(0.475, 1.120, -0.08),
        0.215,
        0.090,
    ),
    face: 1.40,
};
pub const SMALL: Loaf = Loaf {
    half: Vec2::new(0.47, 0.40),
    tall: 0.67,
    ear: (
        Vec3::new(0.235, 0.520, -0.03),
        Vec3::new(0.285, 0.690, -0.05),
        0.130,
        0.054,
    ),
    face: 0.84,
};
/// Where the small cat sits, measured from the foot of the big one, and how it leans.
const SEAT: Vec3 = Vec3::new(0.10, 0.985, 0.02);
const LEAN: f32 = -0.07;

/// How deep the colour of a big and of a small body is.
const DENSE: [f32; 2] = [0.50, 0.80];
/// Smaller than this it is not there at all.
const GONE: f32 = 0.03;

/// How big the portrait of a cat is: whoever takes more cells is bigger.
pub fn portrait_size(cat: &CatDef) -> f32 {
    [0.80, 0.88, 0.94, 1.][cat.shape.cells().len().clamp(1, 4) - 1]
}

/// A cat on the cushion. When another one comes, the jelly flows from one look into the other.
#[derive(Clone, Copy)]
struct Seat {
    /// Its number in the content.
    cat: usize,
    size: f32,
    size_goal: f32,
    color: Vec4,
    color_goal: Vec4,
    eyes: [f32; 2],
    mouth: f32,
    mark: f32,
    trim: Vec4,
}

impl Seat {
    /// `awake`: with its own eyes; otherwise it dozes with a smile.
    fn dress(&mut self, i: usize, id: usize, cat: &CatDef, size: f32, awake: bool) {
        self.cat = id;
        self.size_goal = size;
        self.color_goal = dye(cat.portrait);
        // light goes a shorter way through a small body
        self.color_goal.w *= DENSE[i] / size.max(0.5);
        let f = &cat.face;
        self.mark = f32::from(f.mark);
        self.eyes = if awake {
            f.eyes.map(f32::from)
        } else {
            [2.; 2]
        };
        (self.mouth, self.trim) = if i == 0 || awake {
            let trim = Vec4::new(f.spacing, f.height, f.size, 1.);
            (f32::from(f.mouth), trim)
        } else {
            (0., Vec4::new(0.158, 0.026, 1., 1.))
        };
    }
}

/// The cats of the room: the favourite one and a small one on top of it, or the one looked at in the collection.
#[derive(Resource)]
pub struct Pals {
    pub herd: Herd,
    pub buffer: Handle<ShaderBuffer>,
    pub pieces: Vec<Piece>,
    seats: [Seat; 2],
    awake: bool,
    /// 0 = the lamp is on, 1 = the window shines.
    day: f32,
    bubbles: Vec<Vec<Bubble>>,
    dice: Dice,
}

/// Which of the two cats it is.
#[derive(Component)]
pub struct Portrait(usize);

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

const LOAVES: [Loaf; 2] = [BIG, SMALL];

fn seed(i: usize) -> f32 {
    3.1 + i as f32 * 2.3
}

impl Pals {
    pub fn new(buffers: &mut Assets<ShaderBuffer>, cats: &[CatDef], pair: (usize, usize)) -> Self {
        let dot = Figure::new(&[Vec2::ZERO], &[]);
        let mut dice = Dice(0x2CA7_5EED);
        let low = Vec3::Y * BASE;
        let seats = [pair.0, pair.1].map(|id| Seat {
            cat: id,
            size: 1.,
            size_goal: 1.,
            color: Vec4::ONE,
            color_goal: Vec4::ONE,
            eyes: [2.; 2],
            mouth: 0.,
            mark: 0.,
            trim: Vec4::ONE,
        });
        let bodies = [low, low + SEAT].into_iter().enumerate();
        let mut pals = Self {
            herd: Herd::pile(
                bodies
                    .map(|(i, at)| Body::new(dot.clone(), at, seed(i)))
                    .collect(),
                vec![SEAT],
                BIG.tall,
            ),
            bubbles: LOAVES
                .iter()
                .map(|loaf| Bubble::several(loaf, &mut dice))
                .collect(),
            // the last place belongs to the green visitor
            pieces: vec![Piece::nobody(); visitor::SEAT + 1],
            buffer: Handle::default(),
            seats,
            awake: false,
            day: 0.,
            dice,
        };
        for (i, seat) in pals.seats.iter_mut().enumerate() {
            seat.dress(i, seat.cat, &cats[seat.cat], 1., false);
            seat.color = seat.color_goal;
        }
        pals.pose(true);
        pals.buffer = buffers.add(ShaderBuffer::from(
            bytemuck::cast_slice::<_, [f32; 4]>(&pals.pieces).to_vec(),
        ));
        pals
    }

    /// The cat of the content that sits in this place.
    pub fn who(&self, i: usize) -> usize {
        self.seats[i].cat
    }

    /// Everything the shaders need to know, from the bodies and the looks as they are now.
    fn pose(&mut self, with_bubbles: bool) {
        let t = self.herd.time;
        for (i, seat) in self.seats.iter().enumerate() {
            let piece = &mut self.pieces[i];
            if seat.size < GONE {
                *piece = Piece::nobody();
                continue;
            }
            piece.set_loaf(&LOAVES[i], seat.size, seed(i));
            piece.set_pose(&self.herd, i);
            let deep = 1f32.lerp(look::ROOM_DAY_DENSE, self.day);
            piece.color = seat.color * Vec4::new(1., 1., 1., deep);
            let (lamp, window) = (look::ROOM_LAMP, look::ROOM_WINDOW);
            piece.set_light(
                lamp.0.lerp(window.0, self.day),
                lamp.1.lerp(window.1 * look::ROOM_DAY_LIGHT, self.day),
            );
            piece.look = Vec4::new(seat.eyes[0], seat.eyes[1], seat.mouth, seat.mark);
            piece.trim = seat.trim.truncate().extend(piece.trim.w);
            let lean = if i == 0 { 0. } else { LEAN };
            piece.tilt(lean + 0.012 * (t * 0.7 + i as f32).sin());
            let node = &self.herd.bodies[i].nodes[0];
            for (to, bubble) in piece.bubbles.iter_mut().zip(&self.bubbles[i]) {
                let (at, r) = bubble.at(t);
                let at = Quat::from_rotation_z(lean) * (at * seat.size * Vec3::new(1., node.s, 1.));
                let r = if with_bubbles { r * seat.size } else { 0. };
                *to = (node.p + at).extend(r);
            }
            let blink = (t + i as f32 * 1.37) % 4.3 < 0.13;
            piece.face.y = if self.herd.squeezed(i) {
                2.
            } else if blink {
                1.
            } else {
                0.
            };
            piece.face.z = t;
        }
    }

    /// How far the nearest cat is and which one.
    pub fn distance(&self, p: Vec3) -> (f32, usize) {
        let (mut near, mut who) = (f32::MAX, 0);
        for (i, loaf) in LOAVES.iter().enumerate() {
            let size = self.seats[i].size;
            if size < GONE {
                continue;
            }
            let loaf = loaf.scaled(size);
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
        // softly, or the small cat is thrown into the air
        self.herd.nudge(cat, 0, 0.62);
        sounds.write(Sound::Press);
        if self.dice.roll() < 0.5 {
            sounds.write(Sound::Purr);
        }
    }
}

/// Decides who is on the cushion: on the first screen the favourite with a friend, in the collection the chosen one alone.
pub fn seat_cats(
    screen: Res<State<Screen>>,
    game: Res<Game>,
    library: Res<Library>,
    collection: Res<Collection>,
    mut pals: ResMut<Pals>,
) {
    let (big, small) = game.profile.pair(&library);
    let looking = *screen.get() == Screen::Cats;
    let cats = &library.cats;
    let wish = if looking {
        let cat = collection.chosen;
        [(cat, portrait_size(&cats[cat])), (small, 0.)]
    } else {
        [(big, 1.), (small, 1.)]
    };
    let same = |s: &Seat, w: &(usize, f32)| (s.cat, s.size_goal) == *w;
    if pals.awake == looking && pals.seats.iter().zip(&wish).all(|(s, w)| same(s, w)) {
        return;
    }
    let pals = &mut *pals;
    pals.awake = looking;
    let another = pals.seats[0].cat != wish[0].0;
    for (i, (id, size)) in wish.into_iter().enumerate() {
        pals.seats[i].dress(i, id, &cats[id], size, looking);
    }
    if another {
        pals.herd.press(0, 0);
    }
}

pub fn advance(
    time: Res<Time>,
    prefs: Res<Prefs>,
    sky: Res<Sky>,
    mut pals: ResMut<Pals>,
    mut portraits: Query<(&Portrait, &mut Visibility)>,
) {
    let pals = &mut *pals;
    pals.herd.advance(time.delta_secs());
    let ease = 1. - (-time.delta_secs() * 9.).exp();
    for seat in &mut pals.seats {
        seat.color = seat.color.lerp(seat.color_goal, ease);
        seat.size += (seat.size_goal - seat.size) * ease;
        if (seat.size - seat.size_goal).abs() < 0.002 {
            seat.size = seat.size_goal;
        }
    }
    pals.day = sky.day();
    let low = pals.seats[0].size;
    pals.herd.reseat(SEAT * low, BIG.tall * low);
    pals.pose(prefs.video.bubbles);
    for (portrait, mut visible) in &mut portraits {
        visible.set_if_neq(if pals.seats[portrait.0].size < GONE {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

pub fn build(
    commands: &mut Commands,
    root: Entity,
    things: &Boxes,
    textures: &Textures,
    sky: &Sky,
    pals: &Pals,
    meshes: &mut Assets<Mesh>,
    jellies: &mut Assets<JellyMaterial>,
    airs: &mut Assets<Air>,
) {
    let material = jellies.add(jelly(&pals.buffer, true));
    for (i, (loaf, voxel)) in LOAVES.iter().zip([0.040, 0.026]).enumerate() {
        // the small cat counts as the nearer one, so it is drawn over the big one
        let at = Vec3::new(0., 0.5, i as f32 * 0.4);
        commands.spawn((
            Portrait(i),
            Mesh3d(meshes.add(props::cat(loaf.mesh(voxel)))),
            MeshMaterial3d(material.clone()),
            MeshTag::new(i as u32),
            Transform::from_translation(at),
            NoFrustumCulling,
            NotShadowCaster,
            ChildOf(root),
        ));
    }
    commands.spawn((
        visitor::Green,
        Mesh3d(meshes.add(props::cat(visitor::body().mesh(0.016)))),
        MeshMaterial3d(material),
        MeshTag::new(visitor::SEAT as u32),
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        ChildOf(root),
    ));
    let quad = meshes.add(Rectangle::new(1., 1.));
    let mut air = |kind: f32, strength: f32| {
        MeshMaterial3d(airs.add(Air {
            look: Vec4::new(kind, strength, 16. / 9., 0.),
            noise: textures.noise.clone(),
            sky: sky.buffer.clone(),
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
