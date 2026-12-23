//! The section «Котики»: whom the player looks at, their choices, and the pictures of all cats for the cards.
use crate::{
    Screen,
    cats::{dye, jelly},
    game::{Act, Game, Library},
    look,
    materials::JellyMaterial,
    props,
    room::{BIG, Pals, portrait_size},
    scene::Mirrors,
    sound::Sound,
    start::Store,
};
use bevy::{
    camera::{
        Hdr, RenderTarget,
        visibility::{NoFrustumCulling, RenderLayers},
    },
    core_pipeline::tonemapping::Tonemapping,
    light::{EnvironmentMapLight, GeneratedEnvironmentMapLight, NotShadowCaster},
    mesh::MeshTag,
    pbr::ScreenSpaceTransmission,
    prelude::*,
    render::{render_resource::TextureFormat, storage::ShaderBuffer, view::NoIndirectDrawing},
};
use neko_content::CatDef;
use neko_slime::{Body, Figure, Herd, Piece};

/// What the player does in the collection.
#[derive(Resource, Default)]
pub struct Collection {
    /// The cat on the cushion.
    pub chosen: usize,
    /// It is being given a name.
    pub naming: bool,
}

/// Carries out what is asked for in the collection.
pub fn obey(
    mut acts: MessageReader<Act>,
    screen: Res<State<Screen>>,
    library: Res<Library>,
    store: Res<Store>,
    mut game: ResMut<Game>,
    mut collection: ResMut<Collection>,
    mut pals: ResMut<Pals>,
    mut sounds: MessageWriter<Sound>,
) {
    let here = *screen.get() == Screen::Cats;
    for act in acts.read() {
        match act {
            Act::Cats => {
                *collection = Collection {
                    chosen: game.profile.pair(&library).0,
                    naming: false,
                };
            }
            Act::Rename if here && !collection.naming => collection.naming = true,
            Act::Favourite if here && game.profile.pair(&library).0 != collection.chosen => {
                game.profile.favourite = Some(library.cats[collection.chosen].id.clone());
                store.save(&game.profile);
                pals.herd.press(0, 0);
                sounds.write(Sound::Purr);
                // the card tells about it
                collection.set_changed();
            }
            _ => {}
        }
    }
}

const COLUMNS: usize = 4;
/// Size of one picture in pixels.
const CELL: UVec2 = UVec2::new(208, 176);
/// So much of the world is seen in one picture, from side to side.
const WIDE: f32 = 1.80;
/// A long lens far away: every cat is seen from the front, not only the one in the middle.
const AWAY: f32 = 60.;
const PITCH: f32 = 0.13;
const LAYER: usize = 2;
/// Frames to draw after a change: the first one may still wait for its shaders.
const FRAMES: u8 = 3;

/// Portraits of all cats in one picture. They are real cats, drawn again only when something about them changes.
#[derive(Resource)]
pub struct Gallery {
    pub picture: Handle<Image>,
    /// Size of the whole picture in units of `place`.
    pub size: Vec2,
    pub buffer: Handle<ShaderBuffer>,
    pub pieces: Vec<Piece>,
    left: u8,
    /// Who was drawn last.
    drawn: Option<Vec<bool>>,
}

/// The body of a portrait: which cat it is.
#[derive(Component)]
pub struct Sitter(usize);

/// The camera that draws the portraits.
#[derive(Component)]
pub struct Painter;

impl Gallery {
    /// Draws everybody once more.
    pub fn again(&mut self) {
        self.left = FRAMES;
    }

    /// Where the portrait of a cat is in the picture.
    pub fn place(cat: usize) -> Rect {
        let cell = CELL.as_vec2();
        let at = Vec2::new((cat % COLUMNS) as f32, (cat / COLUMNS) as f32) * cell;
        Rect::from_corners(at, at + cell)
    }

    pub fn new(
        commands: &mut Commands,
        cats: &[CatDef],
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
        buffers: &mut Assets<ShaderBuffer>,
        jellies: &mut Assets<JellyMaterial>,
    ) -> Self {
        let rows = cats.len().div_ceil(COLUMNS);
        let sharp = look::num("portraits", 1.5);
        let whole = CELL * UVec2::new(COLUMNS as u32, rows as u32);
        let size = (whole.as_vec2() * sharp).as_uvec2();
        let picture = images.add(Image::new_target_texture(
            size.x,
            size.y,
            TextureFormat::Rgba8Unorm,
            Some(TextureFormat::Rgba8UnormSrgb),
        ));
        let layer = RenderLayers::layer(LAYER);
        let one = Vec2::new(WIDE, WIDE * CELL.y as f32 / CELL.x as f32);
        let whole = one * Vec2::new(COLUMNS as f32, rows as f32);
        let eye = Transform::from_translation(Vec3::new(0., PITCH.sin(), PITCH.cos()) * AWAY)
            .looking_at(Vec3::ZERO, Vec3::Y);
        commands.spawn((
            Camera3d::default(),
            NoIndirectDrawing,
            Painter,
            Camera {
                order: -3,
                // seen through the jelly, but not around it
                clear_color: ClearColorConfig::Custom(Color::srgba(0.80, 0.70, 0.76, 0.)),
                ..default()
            },
            RenderTarget::Image(picture.clone().into()),
            // the reflections of the room are filtered here, the main camera filters those of the table
            GeneratedEnvironmentMapLight {
                environment_map: images.add(props::studio(props::Studio::Room)),
                intensity: look::REFLECTIONS,
                ..default()
            },
            Hdr,
            Tonemapping::AcesFitted,
            ScreenSpaceTransmission {
                steps: 1,
                ..default()
            },
            Projection::Perspective(PerspectiveProjection {
                fov: 2. * (whole.y / 2. / AWAY).atan(),
                aspect_ratio: whole.x / whole.y,
                ..default()
            }),
            eye,
            layer.clone(),
        ));
        // stickers are printed once and look the same by day and by night
        for (color, strength, from) in [
            ("F0E4FF", 2600., Vec3::new(-0.7, 0.7, 1.)),
            ("C4D4FF", 1300., Vec3::new(0.4, 0.9, -0.5)),
        ] {
            commands.spawn((
                DirectionalLight {
                    shadow_maps_enabled: false,
                    color: look::light("", color),
                    illuminance: strength,
                    ..default()
                },
                Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
                layer.clone(),
            ));
        }

        let dot = Figure::new(&[Vec2::ZERO], &[]);
        let mesh = meshes.add(props::cat(BIG.mesh(0.045)));
        let mut all = vec![];
        for (i, cat) in cats.iter().enumerate() {
            let cell = Vec2::new((i % COLUMNS) as f32, (i / COLUMNS) as f32) + 0.5;
            let at = (cell * one - whole / 2.) * Vec2::new(1., -1.);
            let foot = eye.right() * at.x + eye.up() * (at.y - 0.62);
            // the picture is a stamp, so everybody fills it a little more than on the cushion
            let size = 0.5 + 0.5 * portrait_size(cat);
            let seed = i as f32 * 1.7;
            let herd = Herd::new(vec![Body::new(dot.clone(), foot, seed)]);
            let mut piece = Piece::default();
            piece.set_loaf(&BIG, size, seed);
            piece.set_pose(&herd, 0);
            piece.set_light(look::STICKER.0, look::STICKER.1);
            piece.color = dye(cat.portrait);
            piece.color.w *= 0.95;
            let f = &cat.face;
            let [right, left] = f.eyes.map(f32::from);
            piece.look = Vec4::new(right, left, f32::from(f.mouth), f32::from(f.mark));
            piece.trim = Vec4::new(f.spacing, f.height, f.size, 1.);
            for (to, (at, r)) in piece.bubbles.iter_mut().zip([
                (Vec3::new(-0.62, 0.22, 0.30), 0.075),
                (Vec3::new(0.66, 0.20, 0.26), 0.052),
                (Vec3::new(0.52, 0.42, 0.20), 0.030),
            ]) {
                *to = (foot + at * size).extend(r * size);
            }
            all.push(piece);
        }
        let buffer = buffers.add(ShaderBuffer::from(
            bytemuck::cast_slice::<_, [f32; 4]>(&all).to_vec(),
        ));
        let material = jellies.add(jelly(&buffer, true));
        for i in 0..cats.len() {
            commands.spawn((
                Sitter(i),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                MeshTag::new(i as u32),
                Transform::default(),
                NoFrustumCulling,
                NotShadowCaster,
                layer.clone(),
            ));
        }
        Self {
            picture,
            size: (CELL * UVec2::new(COLUMNS as u32, rows as u32)).as_vec2(),
            buffer,
            pieces: all,
            left: FRAMES,
            drawn: None,
        }
    }
}

/// Prints the stickers when somebody new has been met.
pub fn paint(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    game: Res<Game>,
    library: Res<Library>,
    mut gallery: ResMut<Gallery>,
    painter: Single<(Entity, &mut Camera), With<Painter>>,
    mut sitters: Query<(&Sitter, &mut Visibility)>,
    mirrors: Option<Res<Mirrors>>,
) {
    let (entity, mut camera) = painter.into_inner();
    // while the game is loading everybody is drawn, so that the shaders are ready later
    let loading = *screen.get() == Screen::Loading;
    if let Some(mirrors) = mirrors.filter(|_| !loading) {
        let known = (0..library.cats.len()).map(|c| game.profile.knows(&library, c));
        let known: Vec<_> = known.collect();
        if gallery.drawn.as_ref() != Some(&known) {
            // whoever has not been met yet is not painted
            for (sitter, mut visible) in &mut sitters {
                visible.set_if_neq(if known[sitter.0] {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            gallery.drawn = Some(known);
            gallery.left = FRAMES;
            // stickers reflect the same lamp as the cats on the table
            commands.entity(entity).insert(EnvironmentMapLight {
                intensity: look::REFLECTIONS_STICKER,
                ..mirrors.table.clone()
            });
        }
    }
    let on = loading || gallery.left > 0;
    if on && !loading {
        gallery.left -= 1;
    }
    if camera.is_active != on {
        camera.is_active = on;
    }
}
