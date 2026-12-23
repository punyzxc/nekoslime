//! Materials of the scene. All of them read the same buffer with the moving bodies.
use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::{render_resource::*, storage::ShaderBuffer},
    shader::ShaderRef,
};

pub type JellyMaterial = ExtendedMaterial<StandardMaterial, Jelly>;
pub type SurfaceMaterial = ExtendedMaterial<StandardMaterial, Surface>;
pub type DecorMaterial = ExtendedMaterial<StandardMaterial, Decor>;

/// The body of a cat. `loaf`: a portrait cat, the shaders know them under the name `LOAF`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[bind_group_data(JellyKey)]
pub struct Jelly {
    #[storage(100, read_only)]
    pub pieces: Handle<ShaderBuffer>,
    pub loaf: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct JellyKey(bool);

impl From<&Jelly> for JellyKey {
    fn from(jelly: &Jelly) -> Self {
        Self(jelly.loaf)
    }
}

fn as_loaf(descriptor: &mut RenderPipelineDescriptor) {
    descriptor.vertex.shader_defs.push("LOAF".into());
    if let Some(f) = &mut descriptor.fragment {
        f.shader_defs.push("LOAF".into());
    }
}

impl MaterialExtension for Jelly {
    fn vertex_shader() -> ShaderRef {
        "shaders/jelly.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/jelly.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.0 {
            as_loaf(descriptor);
        }
        Ok(())
    }
}

/// `kind.x` says what it is: 0 rim, 1 cells, 2 cloth, 3 desk, 4 plain, 5 leaf, 6 glowing.
#[derive(Clone, Copy, Default, ShaderType, Debug)]
pub struct SurfaceLook {
    pub kind: Vec4,
    pub a: Vec4,
    pub b: Vec4,
}

/// Everything opaque: it receives the coloured light that falls through the cats.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Surface {
    #[storage(100, read_only)]
    pub pieces: Handle<ShaderBuffer>,
    #[uniform(101)]
    pub look: SurfaceLook,
    #[texture(102)]
    #[sampler(103)]
    pub wood_color: Handle<Image>,
    #[texture(104)]
    pub wood_surface: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    pub noise: Handle<Image>,
    #[texture(107)]
    pub light: Handle<Image>,
    #[storage(108, read_only)]
    pub sky: Handle<ShaderBuffer>,
}

impl MaterialExtension for Surface {
    fn vertex_shader() -> ShaderRef {
        "shaders/edge.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/surface.wesl".into()
    }
}

/// See `decor.wesl`: `kind` what it is, its own number, -, how much of the cats' glow it takes; `b.w` roughness; `at` centre and size of a drawing.
#[derive(Clone, Copy, Default, ShaderType, Debug)]
pub struct DecorLook {
    pub kind: Vec4,
    pub a: Vec4,
    pub b: Vec4,
    pub at: Vec4,
    /// The main colour by day.
    pub day: Vec4,
    /// Light from above and from the floor, by night and by day.
    pub up: Vec4,
    pub low: Vec4,
    pub up_day: Vec4,
    pub low_day: Vec4,
}

/// Things that stand around in a place.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Decor {
    #[storage(100, read_only)]
    pub pieces: Handle<ShaderBuffer>,
    #[uniform(101)]
    pub look: DecorLook,
    #[texture(102)]
    #[sampler(103)]
    pub wood_color: Handle<Image>,
    #[texture(104)]
    pub wood_surface: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    pub noise: Handle<Image>,
    #[storage(108, read_only)]
    pub sky: Handle<ShaderBuffer>,
}

impl MaterialExtension for Decor {
    fn vertex_shader() -> ShaderRef {
        "shaders/edge.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/decor.wesl".into()
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        as_loaf(descriptor);
        Ok(())
    }
}

/// Draws the small map with the light that falls through the cats.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct LightBake {
    #[storage(100, read_only)]
    pub pieces: Handle<ShaderBuffer>,
}

impl Material for LightBake {
    fn fragment_shader() -> ShaderRef {
        "shaders/lightmap.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
    fn enable_prepass() -> bool {
        false
    }
}

/// What hangs in the air. `look`: 0 steam, 1 dust, 2 rays of the sun and the moon or 3 the glow of the garland, how strong, aspect of the picture.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Air {
    #[uniform(0)]
    pub look: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub noise: Handle<Image>,
    #[storage(3, read_only)]
    pub sky: Handle<ShaderBuffer>,
}

impl Material for Air {
    fn fragment_shader() -> ShaderRef {
        "shaders/air.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn enable_shadows() -> bool {
        false
    }
    fn enable_prepass() -> bool {
        false
    }
}

/// `place`: where the cat is in the picture; `form`: air around it, width of the edge, height by width.
#[derive(Clone, Copy, Default, ShaderType, Debug)]
pub struct StuckLook {
    pub place: Vec4,
    pub cut: Vec4,
    pub form: Vec4,
}

/// A cat cut out of the picture with all portraits, see `sticker.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Stuck {
    #[uniform(0)]
    pub look: StuckLook,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

impl UiMaterial for Stuck {
    fn fragment_shader() -> ShaderRef {
        "shaders/sticker.wesl".into()
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<JellyMaterial>::default(),
        MaterialPlugin::<SurfaceMaterial>::default(),
        MaterialPlugin::<DecorMaterial>::default(),
        MaterialPlugin::<LightBake>::default(),
        MaterialPlugin::<Air>::default(),
        UiMaterialPlugin::<Stuck>::default(),
    ));
}
