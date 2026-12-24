#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// systems of Bevy ask for everything they need in their arguments
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
//! NekoSlime: a cosy puzzle about jelly cats and a wooden box.
mod atlas;
mod cards;
mod cats;
mod check;
mod collection;
mod engine;
mod folk;
mod game;
mod hand;
mod isles;
mod layers;
mod look;
mod materials;
mod place;
mod probe;
mod props;
mod room;
mod scene;
mod settings;
mod sky;
mod sound;
mod stage;
mod start;
mod tables;
mod trouble;
mod ui;
mod update;
mod view;
mod visitor;

use bevy::{
    asset::AssetPlugin,
    log::{DEFAULT_FILTER, LogPlugin},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems, pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::PipelineCache, storage::ShaderBuffer,
    },
    window::WindowResolution,
};
use game::{Game, Library};
use neko_content::Content;
use neko_storage::{Notice, Profile, Settings, Video};
use settings::Prefs;
use stage::Place;
use start::{Opened, Options, Store, say};
use std::{
    num::NonZero,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

#[derive(States, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    Loading,
    Home,
    /// The collection: every cat with its name.
    Cats,
    /// The islands with their levels.
    Map,
    Play,
}

/// What lies over the screen.
#[derive(States, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    #[default]
    None,
    Pause,
    Settings,
    Win,
}

#[derive(Resource)]
struct AssetFolder(PathBuf);

/// How many shaders the card is still getting ready.
#[derive(Resource, Clone, Default)]
struct ShadersLeft(Arc<AtomicUsize>);

/// Something to tell the player as soon as the game is on screen.
#[derive(Resource)]
struct Greeting(String);

fn main() -> ExitCode {
    let born = Instant::now();
    update::hello();
    let options = match Options::read(std::env::args().skip(1)) {
        Ok(o) => o,
        Err(e) => return refuse(&format!("Не понимаю параметры запуска: {e}.")),
    };
    let robot = match options.play.as_deref().map(probe::Robot::parse).transpose() {
        Ok(r) => r,
        Err(e) => return refuse(&e),
    };
    let mut store = match Store::open(&options) {
        Opened::Ready(store) => store,
        Opened::AlreadyRunning => return refuse("NekoSlime уже открыта, вторая копия не нужна."),
    };
    update::let_it_finish();
    start::open_log(store.folder.as_ref());
    let Some(assets) = start::assets() else {
        return refuse(
            "Рядом с игрой нет папки assets, без неё котиков не нарисовать.\n\nРаспакуй архив целиком и запусти NekoSlime.exe из распакованной папки.",
        );
    };
    let content = match Content::read(&assets.join("content")) {
        Ok(c) => c,
        Err(e) => {
            return refuse(&format!(
                "Не получилось прочитать файлы с котиками и уровнями. Поможет распаковать игру заново.\n\n{e}"
            ));
        }
    };
    let first_time = store.is_new::<Settings>() && !options.benchmark;
    let mut settings = store.load::<Settings>();
    update::catch_up(!settings.value.stay_as_is, &options);
    let given_up = cards::give_up(&mut settings.value, &store);
    let profile = store.load::<Profile>();
    if options.benchmark {
        store.close();
        settings.value.top_view = false;
        let video = &mut settings.value.video;
        (video.vsync, video.fps_limit, video.rest_when_idle) = (false, 0, false);
    }
    let greeting = profile.notice.map(|n| match n {
        Notice::FromBackup => "Сохранение было повреждено, взяли предыдущую копию",
        Notice::StartedOver => {
            "Сохранение не прочиталось, начинаем сначала. Старый файл остался рядом"
        }
        Notice::TooNew => {
            "Сохранение от более новой версии игры: оно не изменится, ходы сейчас не запоминаются"
        }
        Notice::Unreadable => "Сохранение сейчас не открыть, ходы не запоминаются",
    });
    let greeting = greeting.or(given_up
        .then_some("С выбранной видеокартой игра не открылась, поэтому всё рисуется как раньше"));
    let greeting = greeting.or(options
        .again
        .then_some("Видеокарта ненадолго пропала, поэтому игра открылась заново"));
    let again = options.again;
    let parallel = settings.value.video.parallel;

    let mut app = App::new();
    let mut plugins = DefaultPlugins
        .set(AssetPlugin {
            file_path: assets.to_string_lossy().into_owned(),
            ..default()
        })
        .set(LogPlugin {
            custom_layer: start::log_layer,
            // while the puzzle is open, Tab changes the view and has nothing to walk through
            filter: format!("{DEFAULT_FILTER},bevy_input_focus::tab_navigation=error"),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(window(&options, &settings.value.video)),
            ..default()
        })
        .set(cards::renderer(&settings.value.video));
    if !parallel {
        plugins = plugins.disable::<PipelinedRenderingPlugin>();
    }
    app.add_plugins(engine::trim(plugins));
    app.add_plugins((
        bevy_framepace::FramepacePlugin,
        materials::plugin,
        cats::plugin,
        probe::plugin,
        ui::plugin,
        engine::plugin,
        layers::plugin,
        cards::plugin,
        check::plugin,
        trouble::plugin,
    ));
    let left = ShadersLeft::default();
    app.sub_app_mut(RenderApp)
        .insert_resource(left.clone())
        .add_systems(Render, count_shaders.in_set(RenderSystems::Cleanup));

    if first_time {
        app.insert_resource(settings::FirstTime);
    }
    if let Some(robot) = robot {
        app.insert_resource(robot);
    }
    if let Some(text) = greeting {
        app.insert_resource(Greeting(text.to_owned()));
    }
    app.insert_resource(left)
        .insert_resource(ClearColor(look::DARK))
        .insert_resource(Game::open(&content, profile.value))
        .insert_resource(Library(content))
        .insert_resource(Prefs(settings.value))
        .insert_resource(sound::Records::read(&assets.join("sounds")))
        .insert_resource(sound::Ear::open())
        .insert_resource(AssetFolder(assets))
        .insert_resource(store)
        .insert_resource(options)
        .init_resource::<hand::Hand>()
        .init_resource::<hand::Attention>()
        .init_resource::<hand::Mouse>()
        .init_resource::<scene::Landing>()
        .init_resource::<settings::Idle>()
        .init_resource::<settings::Sizes>()
        .init_resource::<settings::Warming>()
        .init_resource::<view::View>()
        .init_resource::<stage::Travel>()
        .init_resource::<collection::Collection>()
        .init_resource::<visitor::Visitor>()
        .init_resource::<sound::Night>()
        .init_state::<Screen>()
        .init_state::<Panel>()
        .add_message::<game::Act>()
        .add_message::<sound::Sound>()
        .add_message::<tables::Thud>()
        .add_systems(
            Startup,
            (
                cards::nobody_draws,
                settings::wear_icon,
                settings::few_lamps,
                ui::prepare,
                build,
            )
                .chain(),
        )
        .add_systems(
            StateTransition,
            stage::show_place.after(bevy::state::state::StateTransitionSystems::EnterSchedules),
        )
        .add_systems(OnEnter(Screen::Map), folk::gather)
        .add_systems(OnExit(Panel::Settings), hand::release_focus)
        .add_systems(OnExit(Panel::Pause), hand::release_focus)
        .add_systems(OnExit(Panel::Win), hand::release_focus)
        .add_systems(OnExit(Screen::Home), hand::release_focus)
        .add_systems(OnExit(Screen::Map), hand::release_focus)
        .add_systems(OnExit(Screen::Cats), hand::release_focus)
        .add_systems(
            Update,
            (
                open_curtain.run_if(in_state(Screen::Loading)),
                settings::apply_to_window.run_if(settings::window_has_to_change),
                settings::apply_to_picture.run_if(resource_changed::<Prefs>),
                settings::save.run_if(resource_changed::<Prefs>),
                settings::fit_picture,
                settings::list_sizes,
                settings::focus,
                settings::pace,
                report_failed_saves,
                update::look_around,
                settings::fit_to_computer.run_if(resource_exists::<settings::FirstTime>),
            ),
        )
        .add_systems(
            Update,
            (
                hand::attend,
                hand::keys,
                hand::grab_and_carry.run_if(in_state(Screen::Play)),
                hand::pet
                    .run_if(stage::on(Place::Room))
                    .run_if(not(in_state(Screen::Loading))),
                game::obey,
                collection::obey,
                game::navigate,
                (
                    atlas::keys,
                    atlas::touch,
                    atlas::obey,
                    folk::greet,
                    atlas::fly,
                )
                    .chain()
                    .run_if(in_state(Screen::Map)),
                hand::forget_held,
                game::celebrate,
                stage::travel,
                tables::change,
                view::move_camera,
                (
                    (
                        tables::plant,
                        cats::advance,
                        cats::place,
                        cats::bake_when_needed,
                        tables::sway_posts,
                        tables::fly_about,
                    )
                        .chain()
                        .run_if(stage::on(Place::Table)),
                    cats::stop_baking.run_if(not(stage::on(Place::Table))),
                    (
                        room::seat_cats,
                        room::advance,
                        visitor::tease,
                        visitor::visit,
                        place::sway,
                    )
                        .chain()
                        .run_if(stage::on(Place::Room)),
                    (isles::raise, place::float, isles::flutter, folk::live)
                        .chain()
                        .run_if(stage::on(Place::Isles)),
                )
                    .chain(),
                scene::breathe,
                scene::show_landing,
                hand::cursor,
                (sound::listen, sound::play, sound::evening).chain(),
                (sky::switch, sky::pass_time, collection::paint).chain(),
                ui::veil,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                scene::keep_reflections,
                scene::hang_mirrors.run_if(resource_exists::<scene::Mirrors>),
                settings::save_light,
            ),
        );
    match trouble::run(&mut app) {
        AppExit::Success => {
            cards::settle();
            update::put_on(None);
            ExitCode::SUCCESS
        }
        AppExit::Error(_) if trouble::come_back(again, born.elapsed()) => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}

fn refuse(text: &str) -> ExitCode {
    say(text);
    ExitCode::FAILURE
}

fn window(options: &Options, video: &Video) -> Window {
    let size = options.size.unwrap_or(UVec2::new(1600, 900));
    let mut resolution = WindowResolution::new(size.x, size.y);
    if options.size.is_some() {
        resolution = resolution.with_scale_factor_override(look::num("dpi", 1.));
    }
    Window {
        title: "NekoSlime".into(),
        resolution,
        // Windows gives the keyboard to a window in the moment it is shown, so this one never is
        visible: !options.quiet,
        focused: !options.quiet,
        skip_taskbar: options.quiet,
        position: if options.play.is_some() {
            WindowPosition::At(IVec2::ZERO)
        } else {
            WindowPosition::Centered(MonitorSelection::Primary)
        },
        decorations: options.size.is_none(),
        // the engine keeps two pictures ready, and each of them shows where the mouse was before
        desired_maximum_frame_latency: video.quick.then_some(NonZero::<u32>::MIN),
        resize_constraints: WindowResizeConstraints {
            min_width: 960.,
            min_height: 540.,
            ..default()
        },
        ..default()
    }
}

fn build(
    mut commands: Commands,
    folder: Res<AssetFolder>,
    library: Res<Library>,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut jelly: ResMut<Assets<materials::JellyMaterial>>,
    mut surfaces: ResMut<Assets<materials::SurfaceMaterial>>,
    mut airs: ResMut<Assets<materials::Air>>,
    mut bakes: ResMut<Assets<materials::LightBake>>,
    mut decor: ResMut<Assets<materials::DecorMaterial>>,
) {
    let mut cats = cats::Cats::new(&mut buffers);
    cats.invite(
        &library,
        &library.levels[game.level],
        &game.spots(&library),
        &mut meshes,
    );
    // a broken folder is the only thing that can go wrong here, and nothing can be shown without it
    let or_stop = |e: String| -> ! {
        say(&format!(
            "Не получилось открыть файлы с миром игры. Поможет распаковать её заново.\n\n{e}"
        ));
        std::process::exit(1);
    };
    let textures = scene::Textures::load(&folder.0, &mut images).unwrap_or_else(|e| or_stop(e));
    let sky = sky::Sky::new(&mut buffers);
    let picture = scene::cameras(&mut commands, &mut images);

    let table = Place::Table.root(&mut commands);
    cats::spawn(&mut commands, table, &cats, &mut jelly);
    let first = &library.chapters[0].id;
    let (cells, surface) = scene::build(
        &mut commands,
        table,
        &textures,
        &sky,
        &cats,
        (first, library.things_of(first)),
        &mut meshes,
        &mut images,
        &mut surfaces,
        &mut airs,
        &mut bakes,
    );
    let posts = tables::build(
        &mut commands,
        table,
        &folder.0,
        &library,
        &surface,
        &sky,
        &mut meshes,
        &mut surfaces,
        &mut airs,
    )
    .unwrap_or_else(|e| or_stop(e));
    commands.insert_resource(posts);
    let pals = room::Pals::new(&mut buffers, &library.cats, game.profile.pair(&library));
    let room = Place::Room.root(&mut commands);
    let file = place::PlaceFile::read(&folder.0, "room").unwrap_or_else(|e| or_stop(e));
    let (things, _) = file
        .build(
            &mut commands,
            room,
            &folder.0,
            &textures,
            &sky,
            &pals.buffer,
            &|p| pals.distance(p).0,
            &mut meshes,
            &mut decor,
        )
        .unwrap_or_else(|e| or_stop(e));
    room::build(
        &mut commands,
        room,
        &things,
        &textures,
        &sky,
        &pals,
        &mut meshes,
        &mut jelly,
        &mut airs,
    );
    let map = place::PlaceFile::read(&folder.0, "isles").unwrap_or_else(|e| or_stop(e));
    let root = Place::Isles.root(&mut commands);
    let (islands, marks) = map
        .build(
            &mut commands,
            root,
            &folder.0,
            &textures,
            &sky,
            &pals.buffer,
            &|_| f32::MAX,
            &mut meshes,
            &mut decor,
        )
        .unwrap_or_else(|e| or_stop(e));
    isles::build(
        &mut commands,
        root,
        &map,
        &marks,
        &textures,
        &sky,
        &mut meshes,
        &mut airs,
    );
    let atlas = atlas::Atlas::new(&map, &islands, &marks, &library);
    let folk = folk::Folk::new(&mut buffers, &library, &game, &atlas);
    folk.spawn(&mut commands, root, &mut meshes, &mut jelly);
    commands.insert_resource(atlas);
    commands.insert_resource(folk);
    let gallery = collection::Gallery::new(
        &mut commands,
        &library.cats,
        &mut meshes,
        &mut images,
        &mut buffers,
        &mut jelly,
    );
    commands.insert_resource(gallery);
    commands.insert_resource(view::Shots {
        room: file.camera,
        cats: *file.shots.get("cats").unwrap_or(&file.camera),
    });
    commands.insert_resource(cats);
    commands.insert_resource(pals);
    commands.insert_resource(cells);
    commands.insert_resource(picture);
    commands.insert_resource(sky);
}

fn count_shaders(cache: Res<PipelineCache>, left: Res<ShadersLeft>) {
    left.0
        .store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

/// Quiet frames in a row after which the picture is considered complete.
const STEADY: u32 = 20;

/// Holds the curtain until the card has everything it needs.
fn open_curtain(
    time: Res<Time<Real>>,
    left: Res<ShadersLeft>,
    options: Res<Options>,
    greeting: Option<Res<Greeting>>,
    mut travel: ResMut<stage::Travel>,
    mut next: ResMut<NextState<Screen>>,
    mut toasts: MessageWriter<ui::toast::Toast>,
    mut warming: ResMut<settings::Warming>,
    mut steady: Local<u32>,
) {
    *steady = if left.0.load(Ordering::Relaxed) == 0 {
        *steady + 1
    } else {
        0
    };
    if *steady <= STEADY {
        return;
    }
    if !warming.0 {
        (warming.0, *steady) = (true, 0);
        return;
    }
    info!("ready after {:.1} s", time.elapsed_secs());
    cards::settle();
    travel.arrive();
    next.set(if options.straight {
        Screen::Play
    } else {
        Screen::Home
    });
    if let Some(text) = greeting {
        toasts.write(ui::toast::Toast::new(text.0.clone()));
    }
}

/// A full disk or a locked folder must not be a surprise at the next launch.
fn report_failed_saves(
    store: Res<Store>,
    greeting: Option<Res<Greeting>>,
    mut toasts: MessageWriter<ui::toast::Toast>,
    mut told: Local<bool>,
) {
    if let Some(e) = store.error() {
        error!("save failed: {e}");
        // the greeting has already explained why the old file is left alone
        if !*told && greeting.is_none() {
            *told = true;
            toasts.write(ui::toast::Toast::new(
                "Не получается записать сохранение: проверь место на диске",
            ));
        }
    }
}
