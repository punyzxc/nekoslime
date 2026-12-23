//! Applies the settings to the running game. Every switch in the menu ends up here.
use crate::{
    hand::{Attention, Mouse},
    look,
    materials::Glass,
    scene::{AirLayer, KeyLight, Leaf, MainCamera, Picture},
    start::Store,
};
use bevy::{
    core_pipeline::prepass::DepthPrepass,
    light::DirectionalLightShadowMap,
    pbr::ScreenSpaceTransmission,
    post_process::{
        bloom::Bloom,
        dof::{DepthOfField, DepthOfFieldMode},
    },
    prelude::*,
    window::{PresentMode, PrimaryWindow, WindowMode},
};
use bevy_framepace::{FramepaceSettings, Limiter};
use neko_storage::{self as storage, ScreenMode, Settings, Shadows};
use std::time::Duration;

/// Current settings. Whoever changes them does nothing else: applying and saving happen by themselves.
#[derive(Resource, Deref, DerefMut, Clone)]
pub struct Prefs(pub Settings);

/// How long nobody has touched anything.
#[derive(Resource, Default)]
pub struct Idle(pub f32);

const REST_AFTER: f32 = 20.;
const REST_FPS: u32 = 60;
const BACKGROUND_FPS: u32 = 30;

pub fn apply_to_window(prefs: Res<Prefs>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    let v = &prefs.video;
    let mode = match v.mode {
        ScreenMode::Windowed => WindowMode::Windowed,
        ScreenMode::Borderless => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
    };
    if window.mode != mode {
        window.mode = mode;
    }
    let present = if v.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    if window.present_mode != present {
        window.present_mode = present;
    }
}

pub fn apply_to_picture(
    mut commands: Commands,
    prefs: Res<Prefs>,
    camera: Single<Entity, With<MainCamera>>,
    mut lamps: Query<&mut SpotLight, With<KeyLight>>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut extras: Query<(&mut Visibility, Has<AirLayer>), Or<(With<AirLayer>, With<Leaf>)>>,
) {
    let v = &prefs.video;
    let mut camera = commands.entity(*camera);
    camera.insert((
        match v.msaa {
            storage::Msaa::Off => Msaa::Off,
            storage::Msaa::X4 => Msaa::Sample4,
        },
        ScreenSpaceTransmission {
            steps: v.jelly_layers as usize,
            ..default()
        },
    ));
    if v.bloom {
        camera.insert(Bloom {
            intensity: look::BLOOM,
            ..Bloom::NATURAL
        });
    } else {
        camera.remove::<Bloom>();
    }
    if v.depth_of_field {
        camera.insert(DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: 12.,
            aperture_f_stops: look::APERTURE,
            ..default()
        });
    } else {
        camera.remove::<(DepthOfField, DepthPrepass)>();
    }
    for mut lamp in &mut lamps {
        lamp.shadow_maps_enabled = v.shadows != Shadows::Off;
    }
    let size = if v.shadows == Shadows::High {
        2048
    } else {
        1024
    };
    if shadow_map.size != size {
        shadow_map.size = size;
    }
    for (mut visible, air) in &mut extras {
        let on = if air { v.air } else { v.foliage };
        *visible = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// The 3D picture follows the size of the window; the interface is always drawn at full size.
pub fn fit_picture(
    prefs: Res<Prefs>,
    window: Single<&Window, With<PrimaryWindow>>,
    picture: Res<Picture>,
    mut images: ResMut<Assets<Image>>,
    mut glasses: ResMut<Assets<Glass>>,
    mut ui: ResMut<UiScale>,
    mut last: Local<(UVec2, u32, bool, usize)>,
) {
    let full = window.physical_size();
    if full.x < 16 || full.y < 16 {
        return; // minimised
    }
    let now = (
        full,
        prefs.video.render_scale,
        prefs.video.glass_blur,
        glasses.len(),
    );
    if *last == now {
        return;
    }
    *last = now;
    let size = (full.as_vec2() * prefs.video.render_scale as f32 / 100.)
        .round()
        .as_uvec2();
    if let Some(mut im) = images.get_mut(&picture.target)
        && im.size() != size
    {
        im.resize(bevy::render::render_resource::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        });
    }
    ui.0 = (window.height() / 1080.).clamp(0.84, 2.5);
    let pixel = ui.0 * window.scale_factor();
    for (_, glass) in glasses.iter_mut() {
        glass.look.screen = Vec4::new(
            full.x as f32,
            full.y as f32,
            pixel,
            f32::from(u8::from(prefs.video.glass_blur)),
        );
    }
}

/// Fewer frames when nobody plays or the window is behind another one.
pub fn pace(
    time: Res<Time<Real>>,
    prefs: Res<Prefs>,
    (mouse, attention): (Res<Mouse>, Res<Attention>),
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut last_cursor: Local<Option<Vec2>>,
    mut idle: ResMut<Idle>,
    mut pace: ResMut<FramepaceSettings>,
    mut now: Local<Option<u32>>,
) {
    let cursor = mouse.0;
    let touched = cursor != *last_cursor
        || keys.get_pressed().next().is_some()
        || buttons.get_pressed().next().is_some();
    *last_cursor = cursor;
    idle.0 = if touched {
        0.
    } else {
        idle.0 + time.delta_secs()
    };
    let v = &prefs.video;
    let mut limit = v.fps_limit;
    let mut at_most = |fps: u32| limit = if limit == 0 { fps } else { limit.min(fps) };
    if v.rest_when_idle && idle.0 > REST_AFTER {
        at_most(REST_FPS);
    }
    if v.rest_when_idle && !attention.0 {
        at_most(BACKGROUND_FPS);
    }
    if *now != Some(limit) {
        *now = Some(limit);
        pace.limiter = if limit == 0 {
            Limiter::Off
        } else {
            Limiter::Manual(Duration::from_secs_f64(1. / f64::from(limit)))
        };
    }
}

pub fn save(prefs: Res<Prefs>, store: Res<Store>) {
    if !prefs.is_added() {
        store.save(&prefs.0);
    }
}
