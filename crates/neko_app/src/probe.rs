//! Measuring and testing: the speed overlay (F3) and a robot that plays with real mouse and key events.
use crate::{
    Screen,
    atlas::Atlas,
    cats::{Cats, LightCamera},
    collection::{Collection, Gallery},
    game::{Game, Library},
    scene::{MainCamera, Picture},
    settings::Prefs,
    sound::Night,
    start::{Options, Store},
    visitor::Visitor,
};
use bevy::{
    diagnostic::DiagnosticsStore,
    ecs::system::SystemParam,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel},
        touch::TouchPhase,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::RenderDiagnosticsPlugin,
        renderer::{RenderAdapterInfo, RenderDevice, RenderGraph, RenderGraphSystems},
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    window::{PrimaryWindow, WindowEvent},
    winit::WinitSettings,
};
use neko_slime::Dice;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Instant,
};

/// Length of the last frames and of the game's own work in them, milliseconds.
#[derive(Resource)]
pub struct Meter {
    frame: Instant,
    frames: VecDeque<f32>,
    work: VecDeque<f32>,
    keep: usize,
    bakes: usize,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            frame: Instant::now(),
            frames: VecDeque::new(),
            work: VecDeque::new(),
            keep: 240,
            bakes: 0,
        }
    }
}

struct Report {
    fps: f32,
    median: f32,
    p95: f32,
    low: f32,
    work: f32,
}

impl Meter {
    fn restart(&mut self, keep: usize) {
        self.frames.clear();
        self.work.clear();
        self.keep = keep;
        self.bakes = 0;
    }

    fn report(&self) -> Report {
        let mut f: Vec<f32> = self.frames.iter().copied().collect();
        f.sort_by(f32::total_cmp);
        let at = |part: f32| {
            f.get(((f.len() as f32 - 1.) * part) as usize)
                .copied()
                .unwrap_or(0.)
        };
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let slow = &f[(f.len() * 99 / 100).min(f.len())..];
        let work: Vec<f32> = self.work.iter().copied().collect();
        Report {
            fps: 1000. / mean(&f).max(0.001),
            median: at(0.5),
            p95: at(0.95),
            low: 1000. / mean(slow).max(0.001),
            work: mean(&work),
        }
    }
}

fn frame_starts(mut m: ResMut<Meter>, bake: Option<Single<&Camera, With<LightCamera>>>) {
    let ms = m.frame.elapsed().as_secs_f32() * 1000.;
    m.frame = Instant::now();
    m.frames.push_back(ms);
    m.bakes += usize::from(bake.is_some_and(|c| c.is_active));
    while m.frames.len() > m.keep {
        m.frames.pop_front();
    }
}

/// Work of the drawing thread: how long, in how many frames. Waiting for the screen does not count.
#[derive(Resource, Clone, Default)]
struct Drawing(Arc<Mutex<(f32, u32)>>);

impl Drawing {
    fn take(&self) -> f32 {
        let (all, frames) = self
            .0
            .lock()
            .map(|mut d| std::mem::take(&mut *d))
            .unwrap_or_default();
        all / frames.max(1) as f32
    }
}

#[derive(Resource)]
struct DrawingSince(Instant);

fn drawing_starts(mut since: ResMut<DrawingSince>) {
    since.0 = Instant::now();
}

fn drawing_ends(since: Res<DrawingSince>, drawing: Res<Drawing>) {
    if let Ok(mut d) = drawing.0.lock() {
        d.0 += since.0.elapsed().as_secs_f32() * 1000.;
        d.1 += 1;
    }
}

fn work_ends(mut m: ResMut<Meter>) {
    let ms = m.frame.elapsed().as_secs_f32() * 1000.;
    m.work.push_back(ms);
    while m.work.len() > m.keep {
        m.work.pop_front();
    }
}

/// How long the graphics card works on a frame.
#[derive(SystemParam)]
pub struct Card<'w> {
    diagnostics: Res<'w, DiagnosticsStore>,
    prefs: Res<'w, Prefs>,
}

impl Card<'_> {
    /// Milliseconds of the card for one frame.
    pub fn time(&self) -> f64 {
        self.sum("elapsed_gpu")
    }

    /// Everything of one kind that the engine has measured in the last second.
    fn sum(&self, what: &str) -> f64 {
        self.diagnostics
            .iter()
            .filter(|x| x.path().as_str().contains(what))
            .filter(|x| {
                x.measurement()
                    .is_some_and(|m| m.time.elapsed().as_secs_f32() < 1.)
            })
            .filter_map(|x| x.average())
            .sum()
    }
}

/// Once in a while the log says how fast the game is: whoever has a slow computer can send it.
fn diary(
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    picture: Res<Picture>,
    images: Res<Assets<Image>>,
    meter: Res<Meter>,
    card: Card,
    mut timer: Local<f32>,
) {
    if *screen.get() == Screen::Loading {
        return;
    }
    *timer -= time.delta_secs();
    if *timer > 0. && !screen.is_changed() {
        return;
    }
    // a new place shows how fast it is only after a few seconds
    if screen.is_changed() {
        *timer = 6.;
        return;
    }
    *timer = 60.;
    let size = images.get(&picture.target).map_or(UVec2::ZERO, Image::size);
    info!(
        "{:?}: {:.0} fps, {:.1} ms of the card for a picture of {}x{}",
        screen.get(),
        meter.report().fps,
        card.time(),
        size.x,
        size.y
    );
}

#[derive(Component)]
struct Overlay;

fn overlay(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    meter: Res<Meter>,
    card: Card,
    mut shown: Query<(Entity, &mut Text), With<Overlay>>,
    mut age: Local<f32>,
) {
    if keys.just_pressed(KeyCode::F3) {
        if let Ok((e, _)) = shown.single() {
            commands.entity(e).despawn();
        } else {
            commands.spawn((
                Overlay,
                Text::default(),
                TextFont::from_font_size(15.),
                TextColor(Color::srgba(1., 1., 1., 0.85)),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(24),
                    top: px(20),
                    ..default()
                },
                GlobalZIndex(90),
                Pickable::IGNORE,
            ));
        }
        *age = 1.;
    }
    *age += time.delta_secs();
    if *age < 0.25 {
        return;
    }
    *age = 0.;
    if let Ok((_, mut text)) = shown.single_mut() {
        let r = meter.report();
        text.0 = format!(
            "{:.0} FPS\nframe {:.2} ms, p95 {:.2}\n1% low {:.0}\nCPU {:.2} ms\nGPU {:.2} ms",
            r.fps,
            r.median,
            r.p95,
            r.low,
            r.work,
            card.time()
        );
        // only if the player wants everything to be measured
        let triangles = card.sum("clipper_primitives_out");
        if triangles > 0. {
            text.0 += &format!(
                "\n{:.0} thousand triangles\n{:.1} million pixels",
                triangles / 1e3,
                card.sum("fragment_shader_invocations") / 1e6
            );
        }
    }
}

// ---- the robot

/// The same way for every computer: the room, the cats, the islands, then the table from both sides and with a cat in the hand.
pub const BENCHMARK: &str = "wait:2; bench:6; click:Котики; wait:2; bench:6; key:Esc; wait:1.5; click:Острова; wait:2; bench:6; key:Enter; wait:2; \
    bench:6; key:Tab; wait:1.5; bench:6; key:Tab; wait:1.5; \
    over:1; down; at:0.5,0.5; bench:5; key:Esc; up; quit";

#[derive(Clone, Debug)]
enum Step {
    Wait(f32),
    /// Pointer over a part of a cat.
    Over(usize, usize),
    /// Pointer over a point of the scene.
    At(Vec3),
    Button(MouseButton, bool),
    Key(KeyCode, bool),
    /// One letter of a word.
    Letter(char),
    /// Pointer over the button with this name.
    Find(String),
    /// Pointer over a stone of the map, or over an island.
    Stone(usize),
    Isle(usize),
    /// Pointer to a place in the window, in parts of its size.
    Go(Vec2),
    /// So many clicks of the wheel, away from the player.
    Wheel(f32),
    Shot(String),
    Bench(f32),
    Expect(String, String),
    Size(u32, u32),
    /// Pictures without the interface.
    Bare,
    /// All portraits in one picture with a clear background.
    Portraits(String),
    /// The green cat comes by this way.
    Visit(usize),
    /// The game goes so many times faster; the robot itself does not.
    Pace(f32),
    /// The window is rolled up, or comes back.
    Roll(bool),
    /// The video card is gone; the game has to come back and go on with these steps.
    Lose(String),
    Quit,
}

#[derive(Resource)]
pub struct Robot {
    steps: VecDeque<Step>,
    age: f32,
    cursor: Vec2,
    from: Vec2,
    failed: bool,
}

const GLIDE: f32 = 0.30;

fn key(name: &str) -> Result<KeyCode, String> {
    Ok(match name {
        "R" => KeyCode::KeyR,
        "Z" => KeyCode::KeyZ,
        "Y" => KeyCode::KeyY,
        "H" => KeyCode::KeyH,
        "N" => KeyCode::KeyN,
        "Tab" => KeyCode::Tab,
        "Esc" => KeyCode::Escape,
        "Enter" => KeyCode::Enter,
        "Down" => KeyCode::ArrowDown,
        "Left" => KeyCode::ArrowLeft,
        "Right" => KeyCode::ArrowRight,
        "Up" => KeyCode::ArrowUp,
        "Back" => KeyCode::Backspace,
        "F" => KeyCode::KeyF,
        "F2" => KeyCode::F2,
        "End" => KeyCode::End,
        "F3" => KeyCode::F3,
        "F11" => KeyCode::F11,
        "Ctrl" => KeyCode::ControlLeft,
        "0" => KeyCode::Digit0,
        "1" => KeyCode::Digit1,
        "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3,
        "4" => KeyCode::Digit4,
        _ => return Err(format!("the robot does not know the key {name}")),
    })
}

/// What a real keyboard says about such a key besides its place: the field for names listens to it.
fn meaning(code: KeyCode) -> Key {
    match code {
        KeyCode::Tab => Key::Tab,
        KeyCode::Escape => Key::Escape,
        KeyCode::Enter => Key::Enter,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::End => Key::End,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ControlLeft => Key::Control,
        _ => Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
    }
}

/// A player without any sense: random keys, clicks, pulls and turns of the wheel. The same seed always does the same.
fn monkey(steps: &mut VecDeque<Step>, seed: u32, count: usize) -> Result<(), String> {
    const KEYS: [&str; 19] = [
        "Esc", "N", "Enter", "Left", "Right", "Up", "Down", "Tab", "R", "H", "Z", "1", "2", "3",
        "4", "0", "F", "F2", "F3",
    ];
    let mut dice = Dice(seed.max(1).wrapping_mul(0x9E37_79B9) | 1);
    for _ in 0..count {
        // the way out of the game is in the upper right corner, and it is no use to click there
        let mut spot = || {
            Step::Go(Vec2::new(
                0.03 + 0.85 * dice.roll(),
                0.12 + 0.85 * dice.roll(),
            ))
        };
        let (a, b) = (spot(), spot());
        let press = |down| Step::Button(MouseButton::Left, down);
        match dice.below(100) {
            0..42 => {
                let key = key(KEYS[dice.below(KEYS.len())])?;
                steps.extend([Step::Key(key, true), Step::Key(key, false)]);
            }
            42..62 => steps.extend([a, press(true), Step::Wait(0.04), press(false)]),
            62..78 => steps.extend([a, press(true), b, press(false)]),
            78..86 => steps.push_back(Step::Wheel([-2., -1., 1., 2.][dice.below(4)])),
            _ => steps.push_back(Step::Wait(0.05 + 0.6 * dice.roll())),
        }
    }
    Ok(())
}

impl Robot {
    /// `wait:1; over:3.0; down; at:0.5,-0.5; key:R; up; shot:name; expect:placed=1; quit`
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut steps = VecDeque::new();
        let mut rest = text;
        while !rest.is_empty() {
            let (part, after) = rest.split_once(';').unwrap_or((rest, ""));
            rest = after;
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (name, value) = part.split_once(':').unwrap_or((part, ""));
            let number = |s: &str| s.trim().parse::<f32>().map_err(|e| format!("{part}: {e}"));
            match name {
                "wait" => steps.push_back(Step::Wait(number(value)?)),
                // `gauge` is the same in a window that nobody sees: good for comparing, not for frames per second
                "bench" | "gauge" => steps.push_back(Step::Bench(number(value)?)),
                "over" => {
                    let (cat, node) = value.split_once('.').unwrap_or((value, "0"));
                    steps.push_back(Step::Over(number(cat)? as usize, number(node)? as usize));
                }
                "at" => {
                    let v = value
                        .split(',')
                        .map(number)
                        .collect::<Result<Vec<_>, _>>()?;
                    let get = |i: usize| v.get(i).copied();
                    let (x, z) = get(0).zip(get(1)).ok_or(format!("{part}: x,z"))?;
                    steps.push_back(Step::At(Vec3::new(x, get(2).unwrap_or(0.35), z)));
                }
                "down" => steps.push_back(Step::Button(MouseButton::Left, true)),
                "up" => steps.push_back(Step::Button(MouseButton::Left, false)),
                "right" => {
                    steps.push_back(Step::Button(MouseButton::Right, true));
                    steps.push_back(Step::Button(MouseButton::Right, false));
                }
                "key" => {
                    let keys = value.split('+').map(key).collect::<Result<Vec<_>, _>>()?;
                    steps.extend(keys.iter().map(|k| Step::Key(*k, true)));
                    steps.extend(keys.iter().rev().map(|k| Step::Key(*k, false)));
                }
                "type" => steps.extend(value.chars().map(Step::Letter)),
                "click" => {
                    steps.push_back(Step::Find(value.to_owned()));
                    steps.push_back(Step::Button(MouseButton::Left, true));
                    steps.push_back(Step::Wait(0.05));
                    steps.push_back(Step::Button(MouseButton::Left, false));
                }
                "point" => steps.push_back(Step::Find(value.to_owned())),
                "stone" => steps.push_back(Step::Stone(number(value)? as usize)),
                "isle" => steps.push_back(Step::Isle(number(value)? as usize)),
                "go" => {
                    let (x, y) = value.split_once(',').ok_or(format!("{part}: x,y"))?;
                    steps.push_back(Step::Go(Vec2::new(number(x)?, number(y)?)));
                }
                "wheel" => steps.push_back(Step::Wheel(number(value)?)),
                "shot" => steps.push_back(Step::Shot(value.to_owned())),
                "expect" => {
                    let (what, want) = value.split_once('=').ok_or(format!("{part}: a=b"))?;
                    steps.push_back(Step::Expect(what.to_owned(), want.to_owned()));
                }
                "size" => {
                    let (w, h) = value.split_once('x').ok_or(format!("{part}: WxH"))?;
                    steps.push_back(Step::Size(number(w)? as u32, number(h)? as u32));
                }
                "bare" => steps.push_back(Step::Bare),
                "portraits" => steps.push_back(Step::Portraits(value.to_owned())),
                "visit" => steps.push_back(Step::Visit(
                    value.parse().map_err(|e| format!("{value}: {e}"))?,
                )),
                "monkey" => {
                    let (seed, count) =
                        value.split_once('.').ok_or(format!("{part}: seed.count"))?;
                    monkey(&mut steps, number(seed)? as u32, number(count)? as usize)?;
                }
                "pace" => steps.push_back(Step::Pace(number(value)?)),
                "roll" => steps.push_back(Step::Roll(value == "up")),
                // whatever comes after it is played by the game that has come back
                "lose" => {
                    steps.extend([
                        Step::Lose(rest.to_owned()),
                        Step::Wait(20.),
                        Step::Expect("card".into(), "gone".into()),
                        Step::Quit,
                    ]);
                    break;
                }
                "quit" => steps.push_back(Step::Quit),
                _ => return Err(format!("the robot does not know `{part}`")),
            }
        }
        Ok(Self {
            steps,
            age: 0.,
            cursor: Vec2::new(20., 20.),
            from: Vec2::new(20., 20.),
            failed: false,
        })
    }
}

/// Adds a line to a report.
fn note(file: &std::path::Path, line: &str) {
    use std::io::Write;
    let open = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file);
    if let Err(e) = open.and_then(|mut f| writeln!(f, "{line}")) {
        error!("{}: {e}", file.display());
    }
}

/// One turn of the wheel as the window would tell it.
fn wheel_turn(y: f32, window: Entity) -> MouseWheel {
    MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.,
        y,
        window,
        phase: TouchPhase::Moved,
    }
}

fn robot(
    mut commands: Commands,
    (time, mut game_time, mut winit): (
        Res<Time<Real>>,
        ResMut<Time<Virtual>>,
        ResMut<WinitSettings>,
    ),
    screen: Res<State<Screen>>,
    options: Res<Options>,
    mut robot: ResMut<Robot>,
    mut window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    named: Query<(&Name, &UiGlobalTransform, &InheritedVisibility)>,
    (atlas, night, game, cats, library, collection, mut gallery, mut visitor): (
        Res<Atlas>,
        Res<Night>,
        Res<Game>,
        Res<Cats>,
        Res<Library>,
        Res<Collection>,
        ResMut<Gallery>,
        ResMut<Visitor>,
    ),
    (mut meter, drawing): (ResMut<Meter>, Res<Drawing>),
    card: Card,
    (adapter, device): (Res<RenderAdapterInfo>, Res<RenderDevice>),
    shots: Query<(), With<Screenshot>>,
    (mut all, mut moves, mut clicks, mut keys, mut wheels): (
        ResMut<Messages<WindowEvent>>,
        ResMut<Messages<CursorMoved>>,
        ResMut<Messages<MouseButtonInput>>,
        ResMut<Messages<KeyboardInput>>,
        ResMut<Messages<MouseWheel>>,
    ),
    store: Res<Store>,
    mut exit: MessageWriter<AppExit>,
) {
    // the real mouse and keys must not disturb the test
    all.clear();
    moves.clear();
    clicks.clear();
    keys.clear();
    wheels.clear();
    if *screen.get() == Screen::Loading {
        return;
    }
    let robot = &mut *robot;
    let (entity, window) = &mut *window;
    robot.age += time.delta_secs();
    let whole = window.size();
    let on_screen = |at: Vec3| {
        let (camera, place) = *camera;
        let size = camera.logical_viewport_size()?;
        Some(camera.world_to_viewport(place, at).ok()? / size * whole)
    };
    // several steps may fit into one frame, but every press and release gets a frame of its own
    while let Some(step) = robot.steps.front().cloned() {
        let mut goal = None;
        let done = match &step {
            Step::Wait(s) => robot.age >= *s,
            Step::Over(cat, node) => {
                let n = &cats.herd.bodies[*cat].nodes[*node];
                goal = on_screen(n.p + Vec3::Y * 0.45);
                robot.age >= GLIDE
            }
            Step::At(p) => {
                goal = on_screen(*p);
                robot.age >= GLIDE
            }
            Step::Find(label) => {
                let found = named
                    .iter()
                    .find(|(n, _, v)| n.as_str() == label && v.get())
                    .map(|(_, place, _)| place.translation / window.scale_factor());
                let lost = found.is_none() && robot.age > 2.;
                if lost {
                    error!("robot: there is no button `{label}`");
                    robot.failed = true;
                }
                goal = found;
                (found.is_some() && robot.age >= GLIDE) || lost
            }
            Step::Stone(stop) => {
                let stops = atlas.isle().map(|i| &i.stops);
                goal = stops.and_then(|s| on_screen(*s.get(*stop)?));
                robot.age >= GLIDE
            }
            Step::Isle(isle) => {
                let isle = atlas.isles.get(*isle);
                goal = isle.and_then(|i| on_screen((i.low + i.high) / 2.));
                robot.age >= GLIDE
            }
            Step::Go(at) => {
                goal = Some(*at * whole);
                robot.age >= GLIDE
            }
            Step::Wheel(y) => {
                all.write(WindowEvent::MouseWheel(wheel_turn(*y, *entity)));
                wheels.write(wheel_turn(*y, *entity));
                true
            }
            Step::Button(button, down) => {
                let press = MouseButtonInput {
                    button: *button,
                    state: if *down {
                        ButtonState::Pressed
                    } else {
                        ButtonState::Released
                    },
                    window: *entity,
                };
                clicks.write(press);
                all.write(WindowEvent::MouseButtonInput(press));
                true
            }
            Step::Key(code, down) => {
                keys.write(KeyboardInput {
                    key_code: *code,
                    logical_key: meaning(*code),
                    state: if *down {
                        ButtonState::Pressed
                    } else {
                        ButtonState::Released
                    },
                    text: None,
                    repeat: false,
                    window: *entity,
                });
                true
            }
            Step::Letter(letter) => {
                // the place of «т» is N: on the first screens this key changes day and night
                let word = letter.to_string();
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    keys.write(KeyboardInput {
                        key_code: KeyCode::KeyN,
                        logical_key: Key::Character(word.as_str().into()),
                        state,
                        text: state.is_pressed().then(|| word.as_str().into()),
                        repeat: false,
                        window: *entity,
                    });
                }
                true
            }
            Step::Shot(name) => {
                if let Some(dir) = &options.shots {
                    let _ = std::fs::create_dir_all(dir);
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(dir.join(format!("{name}.png"))));
                }
                true
            }
            Step::Bench(seconds) => {
                if robot.age == time.delta_secs() || meter.keep == 240 {
                    meter.restart(1_000_000);
                    drawing.take();
                    // a window without focus is held at 60 frames otherwise, and the card falls asleep
                    *winit = WinitSettings::continuous();
                }
                let done = robot.age >= *seconds;
                if done {
                    let r = meter.report();
                    let line = format!(
                        "bench {}x{} {:?} top={} focused={} fps={:.1} median={:.2} p95={:.2} low1={:.1} cpu={:.2} draw={:.2} gpu={:.2} bakes={}/{} card=\"{}\"",
                        window.physical_width(),
                        window.physical_height(),
                        screen.get(),
                        card.prefs.top_view,
                        window.focused,
                        r.fps,
                        r.median,
                        r.p95,
                        r.low,
                        r.work,
                        drawing.take(),
                        card.time(),
                        meter.bakes,
                        meter.frames.len(),
                        adapter.name,
                    );
                    println!("{line}");
                    if options.benchmark
                        && let Some(folder) = &store.folder
                    {
                        note(&folder.path().join("benchmark.txt"), &line);
                    }
                    for d in card
                        .diagnostics
                        .iter()
                        .filter(|d| d.path().as_str().contains("elapsed_gpu"))
                    {
                        debug!("{}: {:.3}", d.path(), d.average().unwrap_or(0.));
                    }
                    meter.restart(240);
                    *winit = WinitSettings::game();
                }
                done
            }
            Step::Expect(what, want) => {
                let layout = game.session.layout();
                let (name, index) = what.split_once('.').unwrap_or((what, ""));
                let cat = index.parse::<usize>().unwrap_or(0);
                let now = match name {
                    "placed" => layout.iter().flatten().count().to_string(),
                    "solved" => game.session.is_solved().to_string(),
                    "held" => game.held.map_or("none".into(), |c| c.to_string()),
                    "turn" => cats.turn_of(cat).to_string(),
                    "cell" => {
                        layout[cat].map_or("none".into(), |p| format!("{},{}", p.at.x, p.at.y))
                    }
                    "screen" => format!("{:?}", screen.get()),
                    "card" => crate::cards::short(&adapter.name),
                    "update" => crate::update::ready().unwrap_or("none").to_owned(),
                    "chosen" => library.cats[collection.chosen].id.clone(),
                    "favourite" => library.cats[game.profile.pair(&library).0].id.clone(),
                    "isle" => atlas.isle().map_or("none".into(), |i| i.id.clone()),
                    "stop" => (atlas.stop + 1).to_string(),
                    "heard" => night.heard().to_owned(),
                    "day" => crate::sky::is_day(card.prefs.time).to_string(),
                    "known" => (0..library.cats.len())
                        .filter(|c| game.profile.knows(&library, *c))
                        .count()
                        .to_string(),
                    "name" => library
                        .cats
                        .iter()
                        .find(|c| c.id == index)
                        .map_or("?".into(), |c| game.profile.name_of(c).to_owned()),
                    "rest" => cats.at_rest().to_string(),
                    "live" => format!(
                        "{:.3?}",
                        cats.herd
                            .bodies
                            .iter()
                            .map(|b| b.nodes.iter().map(|n| n.live).fold(0., f32::max))
                            .collect::<Vec<_>>()
                    ),
                    "flying" => (0..cats.len())
                        .filter(|c| cats.herd.busy(*c))
                        .count()
                        .to_string(),
                    _ => "?".into(),
                };
                if now == *want {
                    println!("ok {what}={now}");
                } else {
                    error!("robot: {what} is {now}, expected {want}");
                    println!("FAIL {what}={now}, expected {want}");
                    robot.failed = true;
                }
                true
            }
            Step::Size(w, h) => {
                window.resolution.set_physical_resolution(*w, *h);
                true
            }
            Step::Roll(up) => {
                window.set_minimized(*up);
                true
            }
            Step::Lose(rest) => {
                crate::trouble::robot_goes_on_with(rest);
                device.wgpu_device().destroy();
                true
            }
            Step::Bare => {
                commands.insert_resource(BareScene);
                true
            }
            Step::Visit(route) => {
                visitor.call(*route);
                true
            }
            Step::Portraits(name) => {
                if let Some(dir) = &options.shots {
                    gallery.again();
                    let file = dir.join(format!("{name}.png"));
                    commands
                        .spawn(Screenshot::image(gallery.picture.clone()))
                        .observe(move |shot: On<ScreenshotCaptured>| {
                            // the usual way to disk drops the clear background
                            match shot.image.clone().try_into_dynamic() {
                                Ok(picture) => {
                                    if let Err(e) = picture.to_rgba8().save(&file) {
                                        error!("{}: {e}", file.display());
                                    }
                                }
                                Err(e) => error!("portraits: {e}"),
                            }
                        });
                }
                true
            }
            Step::Pace(speed) => {
                game_time.set_relative_speed(*speed);
                true
            }
            Step::Quit => {
                // pictures are saved in the background
                if !shots.is_empty() || robot.age < 0.3 {
                    return;
                }
                let failed = robot.failed;
                exit.write(if failed {
                    AppExit::error()
                } else {
                    AppExit::Success
                });
                true
            }
        };
        if let Some(goal) = goal {
            let u = (robot.age / GLIDE).clamp(0., 1.);
            let position = robot.from.lerp(goal, u * u * (3. - 2. * u));
            let moved = CursorMoved {
                window: *entity,
                position,
                delta: Some(position - robot.cursor),
            };
            robot.cursor = position;
            all.write(WindowEvent::CursorMoved(moved.clone()));
            moves.write(moved);
        }
        if !done {
            return;
        }
        robot.steps.pop_front();
        robot.age = 0.;
        robot.from = robot.cursor;
        if matches!(step, Step::Button(..) | Step::Key(..) | Step::Letter(..)) {
            return;
        }
    }
}

/// Only the scene is drawn, for pictures.
#[derive(Resource)]
struct BareScene;

fn undress(
    mut roots: Query<(&mut Visibility, Option<&GlobalZIndex>), (With<Node>, Without<ChildOf>)>,
) {
    for (mut visible, z) in &mut roots {
        // the scene itself hangs behind everything else
        if z.is_none_or(|z| z.0 >= 0) {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}

pub fn plugin(app: &mut App) {
    let drawing = Drawing::default();
    app.sub_app_mut(RenderApp)
        .insert_resource(drawing.clone())
        .insert_resource(DrawingSince(Instant::now()))
        .add_systems(
            Render,
            drawing_starts.before(RenderSystems::ExtractCommands),
        )
        .add_systems(RenderGraph, drawing_ends.in_set(RenderGraphSystems::Finish));
    app.insert_resource(drawing)
        .init_resource::<Meter>()
        .add_plugins(RenderDiagnosticsPlugin)
        .add_systems(
            PostUpdate,
            undress
                .run_if(resource_exists::<BareScene>)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        )
        .add_systems(First, frame_starts)
        .add_systems(Last, work_ends)
        .add_systems(Update, (overlay, diary))
        .add_systems(
            First,
            robot
                .after(frame_starts)
                .after(bevy::ecs::message::MessageUpdateSystems)
                // otherwise a click of the real mouse may slip into the interface before it is thrown away
                .before(bevy::picking::PickingSystems::Input)
                .run_if(resource_exists::<Robot>),
        );
}
