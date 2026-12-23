//! The table: the box, the things around it, the lamp and the lights. And the one camera of the whole game.
use crate::{
    Screen,
    cats::{CLOTH, Cats, LightCamera},
    collection::Painter,
    look::{self, srgb},
    materials::*,
    props,
    sky::{Shine, Sky},
    tables::Setting,
    view::View,
};
use bevy::{
    camera::{
        Hdr, RenderTarget, ScalingMode,
        visibility::{NoFrustumCulling, RenderLayers},
    },
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    light::{
        EnvironmentMapLight, GeneratedEnvironmentMapLight, NotShadowCaster,
        cluster::{ClusterConfig, ClusterZConfig},
    },
    prelude::*,
    render::render_resource::TextureFormat,
};
use neko_content::Thing;
use neko_slime::KEY_DIR;
use std::{f32::consts::FRAC_PI_2, path::Path};

#[derive(Component)]
pub struct MainCamera;
/// The lamp that throws shadows.
#[derive(Component)]
pub struct KeyLight;
/// Steam and dust.
#[derive(Component)]
pub struct AirLayer;
#[derive(Component)]
pub struct Foliage {
    rotation: Quat,
    phase: f32,
    at: Vec3,
}

impl Foliage {
    pub fn new(at: Transform, phase: f32) -> Self {
        Self {
            rotation: at.rotation,
            phase,
            at: at.translation,
        }
    }
}
/// Rays of the sun and the moon over the islands; the player may switch them off.
#[derive(Component)]
pub struct Rays;
/// Leaves close to the lens; the player may switch them off.
#[derive(Component)]
pub struct Leaf;
/// The sky: a sheet behind everything, wherever the player looks. Its shader paints by directions.
#[derive(Component)]
pub struct Backdrop;

/// How far away the sky is.
const SKY_FAR: f32 = 75.;

/// Dust in the air, this much nearer than what the camera looks at.
#[derive(Component)]
pub struct Dust(pub f32);

/// Pictures that several places share.
pub struct Textures {
    pub wood_color: Handle<Image>,
    pub wood_surface: Handle<Image>,
    pub noise: Handle<Image>,
}

impl Textures {
    pub fn load(assets: &Path, images: &mut Assets<Image>) -> Result<Self, String> {
        let mut wood = |name: &str, srgb: bool| {
            props::texture(&assets.join("textures").join(name), srgb).map(|im| images.add(im))
        };
        Ok(Self {
            wood_color: wood("wood_albedo.png", true)?,
            wood_surface: wood("wood_surface.png", false)?,
            noise: images.add(props::noise()),
        })
    }
}

/// The 3D picture, drawn aside so that the glass of the interface can bend it.
#[derive(Resource)]
pub struct Picture {
    pub target: Handle<Image>,
}

/// The material of the cells: the landing place glows on it.
#[derive(Resource)]
pub struct Cells(Handle<SurfaceMaterial>);

/// The cells where the carried cat would land and the colour they glow with.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct Landing {
    pub cells: u16,
    pub color: Vec3,
}

/// Size of the map with coloured light.
const LIGHT_MAP: (u32, u32) = (560, 800);

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    surfaces: &'a mut Assets<SurfaceMaterial>,
    base: Surface,
    root: Entity,
}

impl Builder<'_, '_, '_> {
    fn surface(&mut self, kind: Vec4, a: Vec4, b: Vec4) -> Handle<SurfaceMaterial> {
        self.surface_on(
            StandardMaterial {
                reflectance: 0.22,
                ..default()
            },
            kind,
            a,
            b,
        )
    }

    fn surface_on(
        &mut self,
        base: StandardMaterial,
        kind: Vec4,
        a: Vec4,
        b: Vec4,
    ) -> Handle<SurfaceMaterial> {
        self.surfaces.add(SurfaceMaterial {
            base,
            extension: Surface {
                look: SurfaceLook { kind, a, b },
                ..self.base.clone()
            },
        })
    }

    fn plain(&mut self, hex: &str, roughness: f32) -> Handle<SurfaceMaterial> {
        self.surface(
            Vec4::new(4., 0., 0., 0.),
            srgb(hex),
            Vec4::new(0., 0., 0., roughness),
        )
    }

    /// A lamp; by day it is switched off and shows its own colour.
    fn glowing(&mut self, color: Vec3, strength: f32) -> Handle<SurfaceMaterial> {
        self.surface(
            Vec4::new(6., strength, 1.05, 0.38),
            color.extend(0.),
            Vec4::new(1.0, 0.72, 0.50, 0.8),
        )
    }

    fn put(&mut self, mesh: Mesh, material: &Handle<SurfaceMaterial>, at: Transform) -> Entity {
        let mesh = self.meshes.add(mesh);
        self.commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                at,
                ChildOf(self.root),
            ))
            .id()
    }

    fn put_without_shadow(
        &mut self,
        mesh: Mesh,
        material: &Handle<SurfaceMaterial>,
        at: Transform,
    ) -> Entity {
        let e = self.put(mesh, material, at);
        self.commands.entity(e).insert(NotShadowCaster).id()
    }
}

pub fn build(
    commands: &mut Commands,
    root: Entity,
    textures: &Textures,
    sky: &Sky,
    cats: &Cats,
    (home, things): (&str, &[Thing]),
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    surfaces: &mut Assets<SurfaceMaterial>,
    airs: &mut Assets<Air>,
    bakes: &mut Assets<LightBake>,
) -> (Cells, Surface) {
    let noise = &textures.noise;
    let mut light =
        Image::new_target_texture(LIGHT_MAP.0, LIGHT_MAP.1, TextureFormat::Rgba16Float, None);
    light.sampler = ImageSampler::linear();
    let light = images.add(light);
    light_camera(commands, meshes, bakes, cats, &light);

    let base = Surface {
        pieces: cats.buffer.clone(),
        look: SurfaceLook::default(),
        wood_color: textures.wood_color.clone(),
        wood_surface: textures.wood_surface.clone(),
        noise: noise.clone(),
        light,
        sky: sky.buffer.clone(),
    };
    let home = Setting {
        island: home.to_owned(),
        leaves: false,
    };
    let stage = (home, Transform::default(), Visibility::Inherited);
    let home = commands.spawn((stage, ChildOf(root))).id();
    let mut b = Builder {
        commands,
        meshes,
        surfaces,
        base: base.clone(),
        root,
    };
    let floor = wooden_box(&mut b);
    // from here on everything belongs to the first island
    b.root = home;
    cloth(&mut b);
    let mug = desk_things(&mut b, things);
    lamp(&mut b);
    let bulbs = garland(&mut b);
    foliage(&mut b);

    let quad = meshes.add(Rectangle::new(1., 1.));
    let air = |kind: f32| Air {
        look: Vec4::new(kind, 1., 16. / 9., 0.),
        noise: noise.clone(),
        sky: sky.buffer.clone(),
    };
    commands.spawn((
        Mesh3d(quad.clone()),
        MeshMaterial3d(airs.add(air(0.))),
        steam(mug),
        ChildOf(home),
    ));
    commands.spawn((
        Mesh3d(quad),
        MeshMaterial3d(airs.add(air(1.))),
        NotShadowCaster,
        NoFrustumCulling,
        AirLayer,
        Dust(3.2),
        ChildOf(root),
    ));
    // the glow around the bulbs, turned to the player
    let look_up = Quat::from_rotation_x(-52f32.to_radians());
    let halos = bulbs.iter().enumerate().map(|(i, p)| {
        let own = (i as f32 * 0.618).fract();
        let halo = props::halo(1.05, own);
        (halo, Transform::from_translation(*p).with_rotation(look_up))
    });
    if let Some(mesh) = props::merged(halos) {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(airs.add(air(3.))),
            NotShadowCaster,
            AirLayer,
            ChildOf(home),
        ));
    }
    lights(commands, root);
    (Cells(floor), base)
}

/// Where the steam over a mug hangs.
pub fn steam(mug: Vec3) -> impl Bundle {
    (
        Transform::from_translation(mug + Vec3::new(0.05, 1.75, -0.35))
            .with_rotation(Quat::from_rotation_x(-0.55))
            .with_scale(Vec3::new(1.5, 2.1, 1.)),
        NotShadowCaster,
        AirLayer,
    )
}

/// The engine sorts lamps into a grid over the picture. For a handful of them a coarse one is enough.
fn coarse_grid() -> ClusterConfig {
    ClusterConfig::FixedZ {
        total: 256,
        z_slices: 4,
        z_config: ClusterZConfig::default(),
        dynamic_resizing: false,
    }
}

/// The camera that visits every place, and the picture it draws.
pub fn cameras(commands: &mut Commands, images: &mut Assets<Image>) -> Picture {
    let target = images.add(Image::new_target_texture(
        1280,
        720,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    ));
    commands.spawn((
        Camera3d::default(),
        coarse_grid(),
        MainCamera,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(look::DARK),
            ..default()
        },
        RenderTarget::Image(target.clone().into()),
        Hdr,
        Projection::Perspective(PerspectiveProjection::default()),
        Tonemapping::AcesFitted,
        GeneratedEnvironmentMapLight {
            environment_map: images.add(props::studio(props::Studio::Table)),
            intensity: look::num("env", look::REFLECTIONS),
            ..default()
        },
    ));
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
        IsDefaultUiCamera,
    ));
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        ImageNode::new(target.clone()),
        GlobalZIndex(-1),
        Pickable::IGNORE,
    ));
    Picture { target }
}

fn light_camera(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    bakes: &mut Assets<LightBake>,
    cats: &Cats,
    light: &Handle<Image>,
) {
    let layer = RenderLayers::layer(1);
    commands.spawn((
        Camera3d::default(),
        LightCamera,
        DebandDither::Disabled,
        Camera {
            order: -2,
            clear_color: ClearColorConfig::Custom(Color::WHITE),
            ..default()
        },
        RenderTarget::Image(light.clone().into()),
        Hdr,
        Msaa::Off,
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: 1.,
                height: 1.,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0., 0., 5.),
        layer.clone(),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(1., 1.))),
        MeshMaterial3d(bakes.add(LightBake {
            pieces: cats.buffer.clone(),
        })),
        layer,
        NotShadowCaster,
    ));
}

/// The box. Returns the material of the cells.
fn wooden_box(b: &mut Builder) -> Handle<SurfaceMaterial> {
    let floor = b.surface(
        Vec4::new(1., 2., 2., 0.),
        look::hue("tiles", look::TILES),
        Vec4::ZERO,
    );
    b.put(
        props::rbox(Vec3::new(4.05, 0.14, 4.05), 0.02),
        &floor,
        Transform::from_xyz(0., -0.07, 0.),
    );
    let rim = b.surface(Vec4::ZERO, look::hue("rim", look::RIM), Vec4::ZERO);
    b.put(
        props::frame(2.02, 2.32, (0.05, 0.20), (CLOTH, 0.36), 0.085),
        &rim,
        Transform::IDENTITY,
    );
    floor
}

/// The plaid on the table and the dark room behind it.
fn cloth(b: &mut Builder) {
    let cloth = b.surface(
        Vec4::new(2., 0., 0., 0.),
        look::hue("cloth", look::CLOTH_BASE),
        look::hue("lines", look::CLOTH_LINES),
    );
    b.put(
        props::cloth(Vec2::new(6.15, 5.05), 0.7, 2.4),
        &cloth,
        Transform::from_xyz(0., CLOTH, 1.3),
    );
    let room = b.surface(
        Vec4::new(6., look::num("dusk", 1.3), 1000., 1.),
        look::hue("room", look::ROOM),
        look::hue("room_day", look::ROOM_DAY),
    );
    b.put_without_shadow(
        Plane3d::default().mesh().size(60., 60.).build(),
        &room,
        Transform::from_xyz(0., -5., 0.),
    );
}

/// A mug of cocoa and two books, where `table.json` puts them. Returns where the mug stands.
fn desk_things(b: &mut Builder, things: &[Thing]) -> Vec3 {
    let place = |id: &str| {
        let thing = things.iter().find(|t| t.id == id);
        thing.map_or((Vec3::new(9., CLOTH, -6.), 0.), |t| {
            (Vec3::new(t.at[0], CLOTH, t.at[1]), t.yaw)
        })
    };
    let (at, _) = place("mug");
    let (pile, yaw) = place("books");
    let china = b.plain("E9D9C2", 0.35);
    let cup = [
        (0.0, 0.0),
        (0.50, 0.0),
        (0.56, 0.05),
        (0.60, 0.3),
        (0.61, 0.95),
        (0.595, 1.0),
        (0.565, 0.97),
        (0.55, 0.3),
        (0.5, 0.12),
        (0.0, 0.10),
    ];
    b.put(props::lathe(&cup), &china, Transform::from_translation(at));
    let handle = Torus {
        minor_radius: 0.075,
        major_radius: 0.25,
    };
    b.put(
        handle
            .mesh()
            .minor_resolution(20)
            .major_resolution(48)
            .build(),
        &china,
        Transform::from_translation(at + Vec3::new(-0.86, 0.52, 0.17))
            .with_rotation(Quat::from_rotation_y(0.2) * Quat::from_rotation_x(FRAC_PI_2)),
    );
    let cocoa = b.plain("3B1D11", 0.14);
    b.put(
        props::lathe(&[(0.555, 0.0), (0.4, 0.004), (0.0, 0.006)]),
        &cocoa,
        Transform::from_translation(at + Vec3::Y * 0.80),
    );

    let books = [
        ("8C5A54", yaw, Vec3::new(2.3, 0.26, 1.6)),
        ("C9A06B", yaw - 0.17, Vec3::new(2.0, 0.22, 1.45)),
    ];
    for (i, (color, yaw, s)) in books.into_iter().enumerate() {
        let cover = b.plain(color, 0.75);
        let pages = b.plain("EAD9BD", 0.95);
        let base = Transform::from_translation(pile + Vec3::Y * (0.15 + i as f32 * 0.25))
            .with_rotation(Quat::from_rotation_y(yaw));
        let lid = Vec3::new(s.x, 0.035, s.z);
        let parts = [
            (lid, Vec3::Y * (s.y / 2.), &cover),
            (lid, Vec3::Y * (-s.y / 2.), &cover),
            (
                Vec3::new(0.06, s.y, s.z),
                Vec3::X * (-s.x / 2. + 0.03),
                &cover,
            ),
            (
                Vec3::new(s.x - 0.10, s.y - 0.02, s.z - 0.10),
                Vec3::X * 0.02,
                &pages,
            ),
        ];
        for (size, at, material) in parts {
            b.put(
                props::rbox(size, 0.015),
                material,
                base * Transform::from_translation(at),
            );
        }
    }
    at
}

fn lamp(b: &mut Builder) {
    let at = Vec3::new(-3.15, CLOTH, -3.20);
    b.commands.spawn((
        PointLight {
            range: 5.,
            shadow_maps_enabled: false,
            ..default()
        },
        Shine::new(
            (look::POOL_COLOR, look::POOL),
            (look::POOL_COLOR, look::POOL * 0.06),
        ),
        Transform::from_translation(at + Vec3::Y),
        ChildOf(b.root),
    ));
    let place = Transform::from_translation(at).with_scale(Vec3::splat(0.85));
    let ceramic = b.plain("C98F6B", 0.35);
    let foot = [
        (0.0, 0.0),
        (0.42, 0.0),
        (0.46, 0.05),
        (0.40, 0.12),
        (0.30, 0.22),
        (0.34, 0.42),
        (0.30, 0.64),
        (0.12, 0.78),
        (0.07, 0.95),
        (0.07, 1.25),
    ];
    b.put_without_shadow(props::lathe(&foot), &ceramic, place);
    let shade = b.glowing(Vec3::new(1.0, 0.42, 0.13), look::SHADE_GLOW);
    let cone = [
        (0.86, 1.02),
        (0.87, 1.04),
        (0.50, 1.92),
        (0.48, 1.93),
        (0.0, 1.94),
    ];
    b.put_without_shadow(props::lathe(&cone), &shade, place);
}

/// Where the garland is fastened behind the table; between two hooks it hangs down in a soft arc.
const HOOKS: [Vec3; 4] = [
    Vec3::new(-6.6, 0.34, -4.7),
    Vec3::new(-0.75, 0.24, -4.9),
    Vec3::new(3.55, 0.28, -4.8),
    Vec3::new(8.1, 0.36, -4.6),
];
const SAG: f32 = 0.60;
/// Bulbs in one arc.
const BULBS: usize = 6;

/// A wire with small sockets and glass drops, and a warm glow around every one of them. Returns the middles of the bulbs.
fn garland(b: &mut Builder) -> Vec<Vec3> {
    let point = |arc: usize, u: f32| {
        let straight = HOOKS[arc].lerp(HOOKS[arc + 1], u);
        straight - Vec3::Y * SAG * 4. * u * (1. - u)
    };
    let mut way = vec![];
    let mut hang = vec![];
    for arc in 0..HOOKS.len() - 1 {
        way.extend((0..24).map(|i| point(arc, i as f32 / 24.)));
        hang.extend((0..BULBS).map(|i| point(arc, (i as f32 + 0.5) / BULBS as f32)));
    }
    way.push(HOOKS[HOOKS.len() - 1]);
    let dark = b.plain("4A3A30", 0.6);
    let socket = [
        (0.0, 0.02),
        (0.030, 0.015),
        (0.034, 0.0),
        (0.036, -0.085),
        (0.030, -0.10),
        (0.0, -0.10),
    ];
    // a drop of glass: narrow in the socket, round below
    let drop = [
        (0.026, -0.085),
        (0.036, -0.115),
        (0.062, -0.165),
        (0.084, -0.215),
        (0.093, -0.265),
        (0.086, -0.315),
        (0.064, -0.355),
        (0.032, -0.380),
        (0.0, -0.388),
    ];
    let at = |p: &Vec3, i: usize| {
        // nothing hangs quite straight
        let lean = 0.10 * (i as f32 * 2.7).sin();
        Transform::from_translation(*p).with_rotation(Quat::from_rotation_z(lean))
    };
    let sockets = hang.iter().enumerate();
    let sockets = sockets.map(|(i, p)| (props::lathe(&socket), at(p, i), Vec2::ZERO));
    let string = (props::wire(&way, 0.013), Transform::IDENTITY, Vec2::ZERO);
    if let Some(mesh) = props::together(std::iter::once(string).chain(sockets)) {
        b.put_without_shadow(mesh, &dark, Transform::IDENTITY);
    }
    let bulbs = hang.iter().enumerate();
    let bulbs = bulbs.map(|(i, p)| {
        let own = Vec2::new((i as f32 * 0.618).fract(), 0.);
        (props::lathe(&drop), at(p, i), own)
    });
    if let Some(mesh) = props::together(bulbs) {
        let glass = b.surface_on(
            StandardMaterial {
                reflectance: 0.5,
                ..default()
            },
            Vec4::new(7., look::BULB_GLOW, 0., 0.),
            Vec4::ONE,
            Vec4::new(0., 0., 0., 0.12),
        );
        b.put_without_shadow(mesh, &glass, Transform::IDENTITY);
    }
    // what the bulbs give to the cloth and to the wire
    for x in [0.9, 5.2] {
        b.commands.spawn((
            PointLight {
                range: 3.6,
                shadow_maps_enabled: false,
                ..default()
            },
            Shine::new(("FFA04E", 9000.), ("FFA04E", 0.)),
            Transform::from_xyz(x, -0.05, -4.35),
            ChildOf(b.root),
        ));
    }
    hang.iter()
        .enumerate()
        .map(|(i, p)| at(p, i).transform_point(Vec3::Y * -0.25))
        .collect()
}

/// Leaves close to the lens.
fn foliage(b: &mut Builder) {
    let greens = ["4E6B3A", "6C8245", "3F5A38", "7F8B4A"];
    // stem, yaw, pitch, roll, length, width
    let leaves: [([f32; 3], [f32; 3], f32, f32); 11] = [
        ([-6.9, 2.0, 3.7], [1.95, -0.10, 0.2], 2.3, 0.95),
        ([-6.7, 2.5, 3.9], [2.45, 0.05, -0.3], 2.2, 0.90),
        ([-6.8, 1.6, 2.6], [1.55, 0.10, 0.4], 1.9, 0.80),
        ([-6.3, 2.2, 4.4], [2.75, 0.0, 0.1], 2.0, 0.85),
        ([-6.9, 2.8, 2.9], [2.15, 0.25, -0.1], 1.7, 0.56),
        ([6.9, 1.9, 3.6], [-2.05, 0.0, -0.2], 2.2, 0.92),
        ([6.6, 2.4, 4.1], [-2.55, 0.05, 0.3], 2.1, 0.88),
        ([6.8, 1.5, 2.5], [-1.60, 0.10, -0.4], 1.7, 0.75),
        ([-6.6, 1.2, -2.6], [1.20, 0.05, 0.3], 1.6, 0.66),
        ([-6.4, 1.6, -3.4], [0.95, -0.1, -0.2], 1.7, 0.70),
        ([6.9, 2.1, 1.6], [-1.25, 0.2, 0.2], 1.5, 0.66),
    ];
    for (i, (at, turn, length, width)) in leaves.into_iter().enumerate() {
        let base = StandardMaterial {
            reflectance: 0.3,
            double_sided: true,
            cull_mode: None,
            ..default()
        };
        let m = b.surface_on(
            base,
            Vec4::new(5., 0., 0., 0.),
            srgb(greens[i % 4]).truncate().extend(0.),
            Vec4::new(0., 0., 0., 0.42),
        );
        let at = Vec3::from(at);
        let rotation = Quat::from_euler(EulerRot::YXZ, turn[0], turn[1], turn[2]);
        let leaf = b.put_without_shadow(
            props::leaf(length, width, 0.45),
            &m,
            Transform::from_translation(at).with_rotation(rotation),
        );
        b.commands.entity(leaf).insert((
            Foliage::new(
                Transform::from_translation(at).with_rotation(rotation),
                i as f32 * 1.9,
            ),
            Leaf,
        ));
    }
}

fn lights(commands: &mut Commands, root: Entity) {
    let far = look::LAMP_FAR;
    let angle = |a: f32| (a.tan() * 9. / far).atan();
    let away = (far / 9.) * (far / 9.);
    commands.spawn((
        SpotLight {
            range: 2. * far,
            radius: 0.35 * far / 9.,
            shadow_maps_enabled: true,
            inner_angle: angle(look::LAMP_ANGLES.0),
            outer_angle: angle(look::LAMP_ANGLES.1),
            ..default()
        },
        Shine::new(
            (look::LAMP_COLOR, look::LAMP * away),
            (look::SUN_COLOR, look::SUN * away),
        ),
        Transform::from_translation(look::LAMP_AIM + KEY_DIR * far)
            .looking_at(look::LAMP_AIM, Vec3::Y),
        KeyLight,
        ChildOf(root),
    ));
    for (shine, from) in [
        (
            Shine::new(
                (look::WINDOW_COLOR, look::WINDOW),
                (look::WINDOW_COLOR_DAY, look::WINDOW_DAY),
            ),
            Vec3::new(0.6623, 0.5298, -0.5298),
        ),
        (
            Shine::new(
                (look::SKY_COLOR, look::SKY),
                (look::SKY_COLOR_DAY, look::SKY_DAY),
            ),
            Vec3::new(-0.5, 0.75, 1.),
        ),
    ] {
        commands.spawn((
            DirectionalLight {
                shadow_maps_enabled: false,
                ..default()
            },
            shine,
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
            ChildOf(root),
        ));
    }
}

/// Ready reflections: of the table, where the lamp stands on the left, and of the room, where it stands on the right.
#[derive(Resource)]
pub struct Mirrors {
    pub table: EnvironmentMapLight,
    pub room: EnvironmentMapLight,
}

/// Frames in which the reflections are filtered after the card has got all its shaders.
const FILTERING: u32 = 12;

/// What the cats reflect never changes, so both sets are filtered once at the start and only read after that.
/// Whoever takes them too early gets black pictures and a dark game, so the card has to be ready first.
pub fn keep_reflections(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    mut frames: Local<u32>,
    mirrors: Option<Res<Mirrors>>,
    main: Single<
        (Entity, &EnvironmentMapLight),
        (With<MainCamera>, With<GeneratedEnvironmentMapLight>),
    >,
    painter: Single<
        (Entity, &EnvironmentMapLight),
        (With<Painter>, With<GeneratedEnvironmentMapLight>),
    >,
) {
    if *screen.get() == Screen::Loading || mirrors.is_some() {
        return;
    }
    *frames += 1;
    if *frames < FILTERING {
        return;
    }
    commands.insert_resource(Mirrors {
        table: main.1.clone(),
        room: painter.1.clone(),
    });
    for e in [main.0, painter.0] {
        commands.entity(e).remove::<GeneratedEnvironmentMapLight>();
    }
}

/// Every place has reflections of its own light.
pub fn hang_mirrors(
    screen: Res<State<Screen>>,
    mirrors: Res<Mirrors>,
    mut light: Single<&mut EnvironmentMapLight, With<MainCamera>>,
) {
    let here = if *screen.get() == Screen::Play {
        &mirrors.table
    } else {
        &mirrors.room
    };
    if light.specular_map != here.specular_map {
        light.specular_map = here.specular_map.clone();
        light.diffuse_map = here.diffuse_map.clone();
    }
}

/// Leaves sway, the layer of dust stays in front of the camera.
pub fn breathe(
    time: Res<Time>,
    view: Res<View>,
    camera: Single<(&Transform, &Projection), With<MainCamera>>,
    mut dust: Query<
        (&mut Transform, AnyOf<(&Dust, &Backdrop)>),
        (Without<MainCamera>, Without<Foliage>),
    >,
    mut leaves: Query<(&mut Transform, &Foliage), Without<MainCamera>>,
) {
    let (eye, projection) = *camera;
    let Projection::Perspective(p) = projection else {
        return;
    };
    for (mut layer, (dust, _)) in &mut dust {
        let away = dust.map_or(SKY_FAR, |dust| (view.distance - dust.0).max(0.5));
        let height = 2. * away * (p.fov / 2.).tan();
        *layer = Transform {
            translation: eye.translation + eye.forward() * away,
            rotation: eye.rotation,
            scale: Vec3::new(height * p.aspect_ratio, height, 1.),
        };
    }
    let t = time.elapsed_secs();
    let low = 1. - view.top(); // the slanted view sees less of the near corners, so the leaves lean in
    for (mut place, leaf) in &mut leaves {
        place.translation = leaf.at
            + if leaf.at.z > 1.5 {
                Vec3::new(-0.35 * leaf.at.x.signum(), -0.95, 0.75) * low
            } else {
                Vec3::ZERO
            };
        place.rotation = leaf.rotation
            * Quat::from_euler(
                EulerRot::XYZ,
                0.035 * (t * 0.7 + leaf.phase).sin(),
                0.02 * (t * 0.5 + leaf.phase * 2.).cos(),
                0.03 * (t * 0.9 + leaf.phase).sin(),
            );
    }
}

/// Lights up the cells under the carried cat and lets them fade when it is gone.
pub fn show_landing(
    time: Res<Time>,
    landing: Res<Landing>,
    floor: Res<Cells>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
    mut shown: Local<(Landing, f32)>,
) {
    let on = landing.cells != 0;
    if on {
        shown.0 = *landing;
    }
    let goal = f32::from(u8::from(on));
    let strength = shown.1 + (goal - shown.1) * (time.delta_secs() * 14.).min(1.);
    let strength = if (goal - strength).abs() < 0.01 {
        goal
    } else {
        strength
    };
    if strength == shown.1 && !landing.is_changed() {
        return;
    }
    shown.1 = strength;
    if let Some(mut m) = surfaces.get_mut(&floor.0) {
        let cells = if strength > 0. { shown.0.cells } else { 0 };
        m.extension.look.b = (shown.0.color * strength).extend(f32::from(cells));
    }
}
