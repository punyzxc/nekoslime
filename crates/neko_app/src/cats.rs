//! The cats on screen: their bodies, faces, bubbles, and the buffer the shaders read them from.
use crate::{
    collection::Gallery, folk::Folk, game::Game, look, materials::*, props, room::Pals,
    settings::Prefs, sky::Sky, sound::Sound, tables::Thud, view::View,
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::MeshTag,
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        renderer::RenderQueue,
        storage::{GpuShaderBuffer, ShaderBuffer},
    },
};
use neko_content::{CatDef, Content, LevelDef, MAX_CATS};
use neko_core::Turn;
use neko_slime::{Body, Bubble, Dice, Figure, Herd, MAX_BUBBLES, Piece, STEP};
use std::{collections::HashMap, sync::Arc};

pub use neko_slime::CLOTH;

/// One cat in all four orientations.
struct Kind {
    figures: Vec<Figure>,
    meshes: Vec<Handle<Mesh>>,
    eyes: [f32; 2],
    sleepy: bool,
}

#[derive(Resource)]
pub struct Cats {
    pub herd: Herd,
    pub buffer: Handle<ShaderBuffer>,
    kinds: Vec<Arc<Kind>>,
    /// Every cat met so far, by its number in the content: the next time it comes at once.
    known: HashMap<usize, Arc<Kind>>,
    /// Always as many as the shaders expect; the places without a cat stand far away.
    pieces: Vec<Piece>,
    bubbles: Vec<Vec<Bubble>>,
    /// How every cat is turned now.
    turns: Vec<u8>,
    /// Which mesh it wears: half way through a turn the old one is changed for the new one.
    worn: Vec<u8>,
    dice: Dice,
    /// What the light map was drawn from last time.
    baked: Vec<Piece>,
}

/// The renderer sorts see-through bodies by where they stand; the shader itself ignores this position.
#[derive(Component)]
pub struct Stand(usize);

/// The camera that draws the light under the cats.
#[derive(Component)]
pub struct LightCamera;

fn figure(cat: &CatDef, quarters: u8) -> Figure {
    let turn = Turn::new(quarters);
    let cells: Vec<_> = cat
        .shape
        .cells()
        .iter()
        .map(|c| turn.apply(*c))
        .map(|c| Vec2::new(f32::from(c.x), f32::from(c.y)))
        .collect();
    Figure::new(&cells, cat.shape.links())
}

pub fn dye(srgb: [f32; 3]) -> Vec4 {
    let c = LinearRgba::from(Srgba::rgb(srgb[0], srgb[1], srgb[2]))
        .to_vec4()
        .truncate();
    let grey = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    Vec3::splat(grey)
        .lerp(c, look::SATURATION)
        .max(Vec3::splat(0.03))
        .extend(look::DENSITY)
}

impl Cats {
    pub fn new(buffers: &mut Assets<ShaderBuffer>) -> Self {
        let pieces = vec![Piece::nobody(); MAX_CATS];
        Self {
            herd: Herd::new(vec![]),
            buffer: buffers.add(ShaderBuffer::from(
                bytemuck::cast_slice::<_, [f32; 4]>(&pieces).to_vec(),
            )),
            kinds: vec![],
            known: HashMap::new(),
            baked: pieces.clone(),
            pieces,
            bubbles: vec![],
            turns: vec![],
            worn: vec![],
            dice: Dice(0x51F1_5EED),
        }
    }

    /// Makes the bodies of cats that have not been here yet, each on its own thread.
    fn meet(&mut self, content: &Content, level: &LevelDef, meshes: &mut Assets<Mesh>) {
        let new: Vec<_> = level
            .guests
            .iter()
            .map(|g| g.cat)
            .filter(|c| !self.known.contains_key(c))
            .collect();
        let made: Vec<Vec<_>> = std::thread::scope(|s| {
            let work: Vec<_> = new
                .iter()
                .map(|c| {
                    let cat = &content.cats[*c];
                    s.spawn(move || {
                        let figures = (0..4).map(|q| figure(cat, q));
                        figures
                            .map(|f| (props::cat(f.mesh(look::VOXEL)), f))
                            .collect()
                    })
                })
                .collect();
            work.into_iter()
                .map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        for (id, bodies) in new.into_iter().zip(made) {
            let cat = &content.cats[id];
            let (skins, figures): (Vec<_>, Vec<_>) = bodies.into_iter().unzip();
            let kind = Kind {
                meshes: skins.into_iter().map(|m| meshes.add(m)).collect(),
                figures,
                eyes: cat.face.eyes.map(f32::from),
                sleepy: cat.sleepy,
            };
            self.known.insert(id, Arc::new(kind));
        }
    }

    /// Everybody of a level comes to the table. `spots`: where every guest starts and how it is turned.
    pub fn invite(
        &mut self,
        content: &Content,
        level: &LevelDef,
        spots: &[(Vec3, u8)],
        meshes: &mut Assets<Mesh>,
    ) {
        self.meet(content, level, meshes);
        self.pieces.fill(Piece::nobody());
        self.bubbles.clear();
        self.kinds.clear();
        let mut bodies = vec![];
        for (i, (guest, (home, turn))) in level.guests.iter().zip(spots).enumerate() {
            let kind = self.known[&guest.cat].clone();
            let cat = &content.cats[guest.cat];
            let seed = i as f32 * 1.7;
            let now = &kind.figures[usize::from(*turn)];
            let piece = &mut self.pieces[i];
            *piece = Piece::default();
            piece.set_figure(now, seed);
            piece.color = dye(cat.color);
            let f = &cat.face;
            piece.look = Vec4::new(
                kind.eyes[0],
                kind.eyes[1],
                f32::from(f.mouth),
                f32::from(f.mark),
            );
            piece.trim = Vec4::new(f.spacing, f.height, f.size, 1.);
            let (nodes, cells) = (now.nodes.len(), now.cells());
            self.bubbles.push(
                (0..(5 + 2 * cells).min(MAX_BUBBLES))
                    .map(|k| Bubble::new(nodes, k < 2 + cells / 2, &mut self.dice))
                    .collect(),
            );
            bodies.push(Body::new(now.clone(), *home, seed));
            self.kinds.push(kind);
        }
        self.herd = Herd::new(bodies);
        self.turns = spots.iter().map(|s| s.1).collect();
        self.worn.clone_from(&self.turns);
    }

    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    /// Everybody as the shaders see them.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    pub fn turn_of(&self, cat: usize) -> u8 {
        self.turns[cat]
    }

    pub fn figure_of(&self, cat: usize) -> &Figure {
        &self.kinds[cat].figures[usize::from(self.turns[cat])]
    }

    pub fn color_of(&self, cat: usize) -> Vec3 {
        self.pieces[cat].color.truncate()
    }

    /// Turns the body the short way round.
    pub fn turn_to(&mut self, cat: usize, quarters: u8) {
        let way = (i32::from(quarters) - i32::from(self.turns[cat]) + 1).rem_euclid(4) - 1;
        if way == 0 {
            return;
        }
        self.turns[cat] = quarters;
        let figure = self.kinds[cat].figures[usize::from(quarters)].clone();
        self.herd.turn(cat, figure, way);
    }

    /// The part of a cat closest to a point.
    pub fn node_near(&self, cat: usize, at: Vec3) -> usize {
        let far = |n: Vec3| n.xz().distance_squared(at.xz());
        let nodes = &self.herd.bodies[cat].nodes;
        (0..nodes.len())
            .min_by(|a, b| far(nodes[*a].p).total_cmp(&far(nodes[*b].p)))
            .unwrap_or(0)
    }

    pub fn at_rest(&self) -> bool {
        (0..self.len()).all(|i| !self.herd.busy(i))
            && self
                .herd
                .bodies
                .iter()
                .all(|b| b.nodes.iter().all(|n| n.live < 0.04))
    }
}

/// The jelly itself; `loaf` = the portrait cats of the first screen.
pub fn jelly(pieces: &Handle<ShaderBuffer>, loaf: bool) -> JellyMaterial {
    JellyMaterial {
        base: StandardMaterial {
            perceptual_roughness: look::ROUGHNESS,
            reflectance: look::REFLECTANCE,
            specular_transmission: 0.5,
            ..default()
        },
        extension: Jelly {
            pieces: pieces.clone(),
            loaf,
        },
    }
}

pub fn spawn(
    commands: &mut Commands,
    table: Entity,
    cats: &Cats,
    materials: &mut Assets<JellyMaterial>,
) {
    let material = materials.add(jelly(&cats.buffer, false));
    for i in 0..MAX_CATS {
        commands.spawn((
            Mesh3d(cats.kinds[0].meshes[0].clone()),
            Visibility::Hidden,
            MeshMaterial3d(material.clone()),
            MeshTag::new(i as u32),
            Stand(i),
            NoFrustumCulling,
            NotShadowCaster,
            ChildOf(table),
        ));
    }
}

/// Moves the bodies by the time of this frame.
pub fn advance(
    time: Res<Time>,
    mut cats: ResMut<Cats>,
    prefs: Res<Prefs>,
    view: Res<View>,
    game: Res<Game>,
    mut sounds: MessageWriter<Sound>,
    mut thuds: MessageWriter<Thud>,
) {
    let cats = &mut *cats;
    for hit in cats.herd.advance(time.delta_secs()) {
        thuds.write(Thud(cats.herd.place(hit.cat), hit.speed));
        sounds.write(Sound::Land {
            cells: cats.kinds[hit.cat].figures[0].cells(),
            speed: hit.speed,
        });
    }
    let t = cats.herd.time;
    let steps = ((time.delta_secs() / STEP).ceil() as u32).clamp(1, 12);
    let dt = time.delta_secs().min(0.05) / steps as f32;
    for i in 0..cats.len() {
        let piece = &mut cats.pieces[i];
        let worn = (i32::from(cats.turns[i]) + cats.herd.wears(i).0).rem_euclid(4) as u8;
        if cats.worn[i] != worn {
            cats.worn[i] = worn;
            piece.set_figure(&cats.kinds[i].figures[usize::from(worn)], i as f32 * 1.7);
        }
        piece.set_pose(&cats.herd, i);
        let body = &cats.herd.bodies[i];
        for (j, bubble) in cats.bubbles[i].iter_mut().enumerate() {
            for _ in 0..steps {
                piece.bubbles[j] = bubble.step(body, dt, t, &mut cats.dice);
            }
            if !prefs.video.bubbles {
                piece.bubbles[j].w = 0.;
            }
        }
        let kind = &cats.kinds[i];
        let home = game.session.layout()[i].is_some();
        // whoever sleeps on the table only half opens its eyes in the box; a finished puzzle makes everybody happy
        let eyes = match (game.happy, kind.sleepy && home) {
            (true, _) => [2.; 2],
            (false, true) => [4.; 2],
            (false, false) => kind.eyes,
        };
        (piece.look.x, piece.look.y) = (eyes[0], eyes[1]);
        let blink = (t + i as f32 * 1.37) % 4.1 < 0.13;
        piece.face.y = if game.held == Some(i) {
            3.
        } else if cats.herd.squeezed(i) {
            2.
        } else if blink {
            1.
        } else {
            0.
        };
        piece.face.z = t;
        piece.face.w = view.top();
    }
}

/// Every cat stands where its body is and wears the mesh of its orientation.
pub fn place(
    cats: Res<Cats>,
    mut stands: Query<(&mut Transform, &mut Mesh3d, &mut Visibility, &Stand)>,
) {
    for (mut t, mut mesh, mut seen, stand) in &mut stands {
        if stand.0 >= cats.len() {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        }
        seen.set_if_neq(Visibility::Inherited);
        t.translation = cats.herd.place(stand.0);
        let now = &cats.kinds[stand.0].meshes[usize::from(cats.worn[stand.0])];
        if mesh.0 != *now {
            mesh.0 = now.clone();
        }
    }
}

/// The light under the cats is drawn again only when somebody has moved enough to see it.
pub fn bake_when_needed(
    mut cats: ResMut<Cats>,
    mut camera: Single<&mut Camera, With<LightCamera>>,
) {
    let cats = &mut *cats;
    let moved = cats
        .pieces
        .iter()
        .zip(&cats.baked)
        .any(|(a, b)| a.moved_from(b, 0.012));
    if moved {
        cats.baked.clone_from(&cats.pieces);
    }
    if camera.is_active != moved {
        camera.is_active = moved;
    }
}

/// Nobody looks at the table: the last light map stays as it is.
pub fn stop_baking(mut camera: Single<&mut Camera, With<LightCamera>>) {
    if camera.is_active {
        camera.is_active = false;
    }
}

/// Bytes on their way to a buffer on the card.
#[derive(Default)]
struct Parcel {
    to: Option<AssetId<ShaderBuffer>>,
    bytes: Vec<u8>,
    /// Not delivered yet.
    fresh: bool,
}

/// The cats of the table, the cats of the room, the hour, the portraits, the cats of the islands.
#[derive(Resource, Default)]
struct Upload([Parcel; 5]);

fn extract(
    cats: Extract<Option<Res<Cats>>>,
    pals: Extract<Option<Res<Pals>>>,
    sky: Extract<Option<Res<Sky>>>,
    gallery: Extract<Option<Res<Gallery>>>,
    folk: Extract<Option<Res<Folk>>>,
    mut upload: ResMut<Upload>,
) {
    // whoever stands still, in a place where nobody looks, does not travel
    let mut fill = |i: usize, buffer: &Handle<ShaderBuffer>, bytes: &[u8]| {
        let parcel = &mut upload.0[i];
        (parcel.to, parcel.fresh) = (Some(buffer.id()), true);
        parcel.bytes.clear();
        parcel.bytes.extend_from_slice(bytes);
    };
    if let Some(cats) = cats.as_ref().filter(|r| r.is_changed()) {
        fill(0, &cats.buffer, bytemuck::cast_slice(&cats.pieces));
    }
    if let Some(pals) = pals.as_ref().filter(|r| r.is_changed()) {
        fill(1, &pals.buffer, bytemuck::cast_slice(&pals.pieces));
    }
    if let Some(sky) = sky.as_ref().filter(|r| r.is_changed()) {
        fill(2, &sky.buffer, bytemuck::cast_slice(&sky.for_shaders()));
    }
    if let Some(gallery) = gallery.as_ref().filter(|r| r.is_changed()) {
        fill(3, &gallery.buffer, bytemuck::cast_slice(&gallery.pieces));
    }
    if let Some(folk) = folk.as_ref().filter(|r| r.is_changed()) {
        fill(4, &folk.buffer, bytemuck::cast_slice(&folk.pieces));
    }
}

/// Writes straight into the buffer on the card: nothing is created again, so no material has to be prepared anew.
fn write(
    mut upload: ResMut<Upload>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
) {
    for parcel in upload.0.iter_mut().filter(|p| p.fresh) {
        if let Some(gpu) = parcel.to.and_then(|b| buffers.get(b)) {
            queue.write_buffer(&gpu.buffer, 0, &parcel.bytes);
            parcel.fresh = false;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.sub_app_mut(RenderApp)
        .init_resource::<Upload>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, write.in_set(RenderSystems::PrepareResources));
}
