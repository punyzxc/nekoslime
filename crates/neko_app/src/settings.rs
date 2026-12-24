//! Applies the settings to the running game. Every switch in the menu ends up here.
use crate::{
    Screen,
    check::Check,
    hand::{Attention, Mouse},
    look,
    scene::{AirLayer, KeyLight, Leaf, MainCamera, Picture, Rays},
    stage::Travel,
    start::{Options, Store},
    ui::toast::Toast,
};
use bevy::{
    core_pipeline::prepass::DepthPrepass,
    ecs::system::NonSendMarker,
    light::{DirectionalLightShadowMap, cluster::GlobalClusterSettings},
    pbr::ScreenSpaceTransmission,
    post_process::{
        bloom::Bloom,
        dof::{DepthOfField, DepthOfFieldMode},
    },
    prelude::*,
    window::{
        Monitor, OnMonitor, PresentMode, PrimaryMonitor, PrimaryWindow, VideoModeSelection,
        WindowMode,
    },
    winit::WINIT_WINDOWS,
};
use bevy_framepace::{FramepaceSettings, Limiter};
use neko_storage::{self as storage, Quality, ScreenMode, Settings, Shadows};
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
/// The window is rolled up: just enough to notice when it comes back.
const HIDDEN_FPS: u32 = 5;

/// The monitor that the game is on, or at least the main one.
fn monitor<'a>(
    window: Option<&OnMonitor>,
    monitors: &'a Query<(Entity, &Monitor, Has<PrimaryMonitor>)>,
) -> Option<&'a Monitor> {
    let here = window.and_then(|w| monitors.iter().find(|(e, ..)| *e == w.0));
    here.or_else(|| monitors.iter().find(|(.., main)| *main))
        .or_else(|| monitors.iter().next())
        .map(|(_, m, _)| m)
}

/// Resolutions that make sense on this monitor, the biggest first.
#[derive(Resource, Default, PartialEq)]
pub struct Sizes(pub Vec<UVec2>);

pub fn list_sizes(
    window: Single<Option<&OnMonitor>, With<PrimaryWindow>>,
    monitors: Query<(Entity, &Monitor, Has<PrimaryMonitor>)>,
    mut sizes: ResMut<Sizes>,
) {
    let Some(monitor) = monitor(*window, &monitors) else {
        return;
    };
    let whole = monitor.physical_size();
    let wide = whole.x as f32 / whole.y.max(1) as f32;
    let modes = monitor.video_modes.iter().map(|m| m.physical_size);
    let common = [720, 900, 1080, 1440, 2160].map(|h| UVec2::new((h as f32 * wide) as u32, h));
    let mut all: Vec<_> = modes
        .chain(common)
        .filter(|s| s.y >= 720 && s.cmple(whole).all())
        // the others would stretch the picture
        .filter(|s| (s.x as f32 / s.y as f32 - wide).abs() < 0.02)
        .collect();
    all.sort_unstable_by_key(|s| std::cmp::Reverse((s.y, s.x)));
    all.dedup_by_key(|s| s.y);
    sizes.set_if_neq(Sizes(all));
}

/// The window shows the same cat as the program file. Its number in the file is 1.
pub fn wear_icon(window: Single<Entity, With<PrimaryWindow>>, _main_thread: NonSendMarker) {
    #[cfg(windows)]
    WINIT_WINDOWS.with_borrow(|all| {
        use winit::{platform::windows::IconExtWindows, window::Icon};
        if let Some(window) = all.get_window(*window) {
            window.set_window_icon(Icon::from_resource(1, None).ok());
        }
    });
}

pub fn window_has_to_change(prefs: Res<Prefs>, check: Res<Check>) -> bool {
    prefs.is_changed() || check.is_changed()
}

pub fn apply_to_window(
    prefs: Res<Prefs>,
    check: Res<Check>,
    options: Res<Options>,
    window: Single<(&mut Window, Option<&OnMonitor>), With<PrimaryWindow>>,
    monitors: Query<(Entity, &Monitor, Has<PrimaryMonitor>)>,
    mut last: Local<Option<(ScreenMode, Option<[u32; 2]>)>>,
) {
    let v = &prefs.video;
    let (mut window, on) = window.into_inner();
    // a check wants to see everything the card can do
    let present = if v.vsync && !check.running() {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    if window.present_mode != present {
        window.present_mode = present;
    }
    let Some(monitor) = monitor(on, &monitors) else {
        return;
    };
    let whole = monitor.physical_size();
    if last.replace((v.mode, v.size)) == Some((v.mode, v.size)) {
        return;
    }
    let mode = match v.mode {
        ScreenMode::Windowed => WindowMode::Windowed,
        ScreenMode::Borderless => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        ScreenMode::Fullscreen => {
            let size = v.size.map_or(whole, UVec2::from);
            let best = monitor
                .video_modes
                .iter()
                .filter(|m| m.physical_size == size)
                .max_by_key(|m| (m.bit_depth, m.refresh_rate_millihertz));
            let mode = best.map_or(VideoModeSelection::Current, |m| {
                VideoModeSelection::Specific(*m)
            });
            WindowMode::Fullscreen(MonitorSelection::Current, mode)
        }
    };
    if window.mode != mode {
        window.mode = mode;
    }
    // a test sets the size of its window itself
    if v.mode == ScreenMode::Windowed && options.size.is_none() {
        let comfortable = (whole.as_vec2() * 0.80).as_uvec2();
        let size = v.size.map_or(comfortable, UVec2::from).min(whole);
        window.resolution.set_physical_resolution(size.x, size.y);
        window.position = WindowPosition::Centered(MonitorSelection::Current);
    }
}

/// Things far away are soft in the rooms where one looks around. Over the table everything is sharp: there one plays.
pub fn focus(
    mut commands: Commands,
    prefs: Res<Prefs>,
    screen: Res<State<Screen>>,
    warming: Res<Warming>,
    camera: Single<(Entity, Has<DepthOfField>, Has<DepthPrepass>), With<MainCamera>>,
) {
    let here = match screen.get() {
        Screen::Loading => warming.0,
        Screen::Play => false,
        Screen::Home | Screen::Cats | Screen::Map => true,
    };
    let want = here && prefs.video.depth_of_field;
    // the rays over the islands need to know what stands in their way
    let rays = prefs.video.rays
        && (*screen.get() == Screen::Map || here && *screen.get() == Screen::Loading);
    let (camera, has, depth) = *camera;
    if want && !has {
        commands.entity(camera).insert(DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: 12.,
            aperture_f_stops: look::APERTURE,
            ..default()
        });
    } else if !want && has {
        commands.entity(camera).remove::<DepthOfField>();
    }
    // whoever knows the depth of the picture does not draw what is hidden
    let want_depth = here || rays;
    if want_depth != depth {
        if depth {
            commands.entity(camera).remove::<DepthPrepass>();
        } else {
            commands.entity(camera).insert(DepthPrepass);
        }
    }
}

/// While the game loads, the card gets shaders for both ways to look: first the sharp one, then the soft one.
#[derive(Resource, Default)]
pub struct Warming(pub bool);

pub fn apply_to_picture(
    mut commands: Commands,
    prefs: Res<Prefs>,
    camera: Single<Entity, With<MainCamera>>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut extras: Query<
        (&mut Visibility, Has<AirLayer>, Has<Rays>),
        Or<(With<AirLayer>, With<Leaf>, With<Rays>)>,
    >,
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
    let size = if v.shadows == Shadows::High {
        2048
    } else {
        1024
    };
    if shadow_map.size != size {
        shadow_map.size = size;
    }
    for (mut visible, air, rays) in &mut extras {
        let on = match (air, rays) {
            (true, _) => v.air,
            (_, true) => v.rays,
            _ => v.foliage,
        };
        *visible = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// A lamp that is switched off throws no shadows and is not there for the card at all.
pub fn save_light(
    prefs: Res<Prefs>,
    mut spots: Query<(&mut SpotLight, &mut Visibility, Has<KeyLight>)>,
    mut points: Query<(&PointLight, &mut Visibility), Without<SpotLight>>,
) {
    let seen = |on: bool| {
        if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (mut lamp, mut visible, key) in &mut spots {
        let on = lamp.intensity > 1.;
        visible.set_if_neq(seen(on));
        let shadows = key && on && prefs.video.shadows != Shadows::Off;
        if lamp.shadow_maps_enabled != shadows {
            lamp.shadow_maps_enabled = shadows;
        }
    }
    for (lamp, mut visible) in &mut points {
        visible.set_if_neq(seen(lamp.intensity > 1.));
    }
}

/// There are only a few lamps: the processor sorts them faster than the card does.
pub fn few_lamps(mut clusters: ResMut<GlobalClusterSettings>) {
    if look::num("cluster", 0.) == 0. {
        clusters.gpu_clustering = None;
    }
}

/// The 3D picture follows the size of the window; the interface is always drawn at full size.
pub fn fit_picture(
    prefs: Res<Prefs>,
    window: Single<&Window, With<PrimaryWindow>>,
    picture: Res<Picture>,
    mut images: ResMut<Assets<Image>>,
    mut ui: ResMut<UiScale>,
    mut last: Local<(UVec2, u32, Option<[u32; 2]>)>,
) {
    let full = window.physical_size();
    if full.x < 16 || full.y < 16 {
        return; // minimised
    }
    let now = (
        full,
        prefs.video.render_scale,
        prefs
            .video
            .size
            .filter(|_| prefs.video.mode == ScreenMode::Borderless),
    );
    if *last == now {
        return;
    }
    *last = now;
    // over the whole monitor a smaller resolution belongs to the scene alone, the interface stays sharp
    let part = match (prefs.video.mode, prefs.video.size) {
        (ScreenMode::Borderless, Some([_, h])) => (h as f32 / full.y as f32).min(1.),
        _ => 1.,
    };
    let size = (full.as_vec2() * part * prefs.video.render_scale as f32 / 100.)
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
    ui.0 = (window.height() / 1080.).clamp(0.5, 2.5);
}

/// The very first evening on this computer: nobody has chosen the settings yet.
#[derive(Resource)]
pub struct FirstTime;

/// So many seconds of the first screen are enough to judge.
const TRIAL: f32 = 2.5;
/// A longer frame than this, in milliseconds, and the movement is not smooth any more.
const TOO_LONG: f32 = 22.;

/// On a computer that is too slow for the whole beauty the game itself takes a lighter set, only once.
pub fn fit_to_computer(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    attention: Res<Attention>,
    travel: Res<Travel>,
    mut prefs: ResMut<Prefs>,
    mut toasts: MessageWriter<Toast>,
    mut trial: Local<(f32, u32)>,
) {
    // without attention, or while the light comes up, frames tell nothing about the computer
    if *screen.get() != Screen::Home || !attention.0 || travel.dark() > 0. {
        *trial = (0., 0);
        return;
    }
    trial.0 += time.delta_secs();
    trial.1 += 1;
    if trial.0 < TRIAL {
        return;
    }
    let frame = trial.0 * 1000. / trial.1 as f32;
    *trial = (0., 0);
    let mut lighter = prefs.video.clone();
    let lighter = match lighter.quality() {
        Some(Quality::High) => {
            lighter.set_quality(Quality::Medium);
            Some(lighter)
        }
        Some(Quality::Medium) => {
            lighter.set_quality(Quality::Low);
            Some(lighter)
        }
        Some(Quality::Low) => {
            lighter.render_scale = 50;
            Some(lighter)
        }
        // the player was here first, or there is nothing lighter
        None => None,
    };
    let Some(lighter) = lighter.filter(|_| frame > look::num("long", TOO_LONG)) else {
        // written down, so nobody asks again
        prefs.set_changed();
        commands.remove_resource::<FirstTime>();
        return;
    };
    info!("{frame:.1} ms for a frame is too long, the picture becomes lighter");
    prefs.video = lighter;
    toasts.write(Toast::new(
        "Картинка стала легче, чтобы всё двигалось плавно. Вернуть можно в настройках",
    ));
}

/// Fewer frames when nobody plays or the window is behind another one.
pub fn pace(
    time: Res<Time<Real>>,
    prefs: Res<Prefs>,
    (mouse, attention, check): (Res<Mouse>, Res<Attention>, Res<Check>),
    window: Single<&Window, With<PrimaryWindow>>,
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
    // Windows says nothing about it, but no other window is that small
    if window.physical_width() < 200 {
        at_most(HIDDEN_FPS);
    }
    if check.running() {
        limit = 0;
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
