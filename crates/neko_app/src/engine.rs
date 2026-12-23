//! What the engine does for big worlds and this little one does not need. All of it is work of the processor in every frame.
use bevy::{
    app::PluginGroupBuilder,
    core_pipeline::schedule::{Core2d, Core3d},
    ecs::schedule::{InternedScheduleLabel, ScheduleLabel, SingleThreadedExecutor},
    pbr::{ExtractedPointLight, PbrPlugin, PointAndSpotLightViewEntities},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport},
        init_gpu_resource,
        renderer::RenderGraph,
    },
    sprite_render::{SpriteAssetEvents, SpriteRenderPlugin, extract_sprite_events},
};

/// Leaves out the parts of the engine that nothing here uses. Most of them are not even built, see `Cargo.toml`.
pub fn trim(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    plugins
        .set(PbrPlugin {
            // a few dozen things: the processor writes them down quicker than it explains them to the card
            use_gpu_instance_buffer_builder: false,
            add_default_deferred_lighting_plugin: false,
            gltf_enable_standard_materials: false,
            ..default()
        })
        .disable::<SpriteRenderPlugin>()
}

/// The other half of `use_gpu_instance_buffer_builder: false`: without it the engine still sorts things for the card.
fn by_hand(mut support: ResMut<GpuPreprocessingSupport>) {
    support.max_supported_mode = GpuPreprocessingMode::None;
}

/// A lamp that has gone out leaves the view of its shadows behind, and the engine walks through it in every frame:
/// after a visit to every place there were four views on the table instead of one.
fn forget_shadows(
    mut commands: Commands,
    mut lamps: Query<&mut PointAndSpotLightViewEntities, Without<ExtractedPointLight>>,
) {
    for mut views in &mut lamps {
        if !views.is_empty() {
            for view in std::mem::take(&mut **views) {
                commands.entity(view).despawn();
            }
        }
    }
}

/// Small steps one after another are done sooner than they are handed out to other threads.
/// The game and the drawing still run side by side.
fn in_one_go(world: &mut World, schedules: &[InternedScheduleLabel]) {
    let mut all = world.resource_mut::<Schedules>();
    for schedule in schedules {
        all.entry(*schedule)
            .set_executor(SingleThreadedExecutor::new());
    }
}

pub fn plugin(app: &mut App) {
    in_one_go(
        app.world_mut(),
        &[
            First.intern(),
            PreUpdate.intern(),
            StateTransition.intern(),
            Update.intern(),
            PostUpdate.intern(),
            Last.intern(),
        ],
    );
    let render = app.sub_app_mut(RenderApp);
    in_one_go(
        render.world_mut(),
        &[
            ExtractSchedule.intern(),
            Render.intern(),
            RenderGraph.intern(),
            Core2d.intern(),
            Core3d.intern(),
        ],
    );
    render
        .add_systems(
            RenderStartup,
            by_hand.after(init_gpu_resource::<GpuPreprocessingSupport>),
        )
        .add_systems(Render, forget_shadows.in_set(RenderSystems::PrepareAssets))
        // the interface asks the sprites which pictures have changed
        .init_resource::<SpriteAssetEvents>()
        .add_systems(ExtractSchedule, extract_sprite_events);
}
