//! The mouse and the keys: taking a cat, carrying it, turning it, letting it go.
use crate::{
    Panel, Screen,
    atlas::Atlas,
    cats::Cats,
    game::{Act, Game, Library},
    probe::Robot,
    room::Pals,
    scene::{Landing, MainCamera},
    settings::Prefs,
    sound::Sound,
    stage::Travel,
    start::Store,
};
use bevy::{
    ecs::system::SystemParam,
    input_focus::InputFocus,
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    ui_widgets::TextInput,
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon},
};
use neko_content::LevelDef;
use neko_core::{Cell, Command, Placement, Session, Turn};
use neko_slime::HOVER;
use neko_storage::ScreenMode;

/// The pointer must travel this far, or the button must be held this long, before a touch becomes a lift.
const TRAVEL: f32 = 6.;
const PATIENCE: f32 = 0.16;
/// A cat lies down in the nearest free place not further than this.
const PULL: f32 = 0.80;

#[derive(Resource, Default)]
pub struct Hand {
    grip: Option<Grip>,
    pub hover: Option<usize>,
}

struct Grip {
    cat: usize,
    node: usize,
    /// From the node to the point under the pointer.
    offset: Vec3,
    start: Vec2,
    age: f32,
    lifted: bool,
    /// How the cat was turned before.
    turn: u8,
}

/// Where the pointer is, in logical pixels. It follows the same events as the interface.
#[derive(Resource, Default)]
pub struct Mouse(pub Option<Vec2>);

/// Is the player looking at the game? A robot always is.
#[derive(Resource, Default)]
pub struct Attention(pub bool);

pub fn attend(
    window: Single<&Window, With<PrimaryWindow>>,
    robot: Option<Res<Robot>>,
    mut moves: MessageReader<CursorMoved>,
    mut leaves: MessageReader<CursorLeft>,
    mut mouse: ResMut<Mouse>,
    mut attention: ResMut<Attention>,
) {
    if leaves.read().last().is_some() && robot.is_none() {
        mouse.0 = None;
    }
    if let Some(m) = moves.read().last() {
        mouse.0 = Some(m.position);
    }
    attention.0 = window.focused || robot.is_some();
}

/// The pointer as a ray into the scene.
#[derive(SystemParam)]
pub struct Pointer<'w, 's> {
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    mouse: Res<'w, Mouse>,
    attention: Res<'w, Attention>,
    camera: Single<'w, 's, (&'static Camera, &'static GlobalTransform), With<MainCamera>>,
    over: Res<'w, HoverMap>,
    nodes: Query<'w, 's, (), With<ComputedNode>>,
}

impl Pointer<'_, '_> {
    pub fn ray(&self) -> Option<Ray3d> {
        let at = self.mouse.0? / self.window.size();
        let (camera, place) = *self.camera;
        // the picture may be smaller than the window
        let size = camera.logical_viewport_size()?;
        camera.viewport_to_world(place, at * size).ok()
    }

    /// Where it is on the screen: -1..1, up is up.
    pub fn ndc(&self) -> Option<Vec2> {
        let at = self.mouse.0? / self.window.size();
        Some(Vec2::new(at.x * 2. - 1., 1. - at.y * 2.))
    }

    pub fn over_interface(&self) -> bool {
        self.over
            .get(&PointerId::Mouse)
            .is_some_and(|hits| hits.keys().any(|e| self.nodes.contains(*e)))
    }
}

/// Where the ray crosses a horizontal plane.
fn at_height(ray: &Ray3d, y: f32) -> Option<Vec3> {
    let t = (y - ray.origin.y) / ray.direction.y;
    (t > 0. && t.is_finite()).then(|| ray.get_point(t))
}

/// The free place nearest to the head; with nothing free nearby, the nearest place of all and `false`.
fn aim(level: &LevelDef, session: &Session, cat: usize, head: Vec2, turn: u8) -> (Placement, bool) {
    let near = level.cell(head.to_array());
    let turn = Turn::new(turn);
    let away = |c: Cell| Vec2::from(level.world(c)).distance(head);
    let free = (-1..=1)
        .flat_map(|y| (-1..=1).map(move |x| near.offset(Cell::new(x, y))))
        .filter(|c| *c == near || away(*c) < PULL)
        .filter(|c| session.check(cat, Placement { at: *c, turn }).is_ok())
        .min_by(|a, b| away(*a).total_cmp(&away(*b)));
    let to = Placement {
        at: free.unwrap_or(near),
        turn,
    };
    (to, free.is_some())
}

pub fn grab_and_carry(
    time: Res<Time<Real>>,
    pointer: Pointer,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    panel: Res<State<Panel>>,
    library: Res<Library>,
    store: Res<Store>,
    mut hand: ResMut<Hand>,
    mut game: ResMut<Game>,
    mut cats: ResMut<Cats>,
    mut landing: ResMut<Landing>,
    mut acts: MessageReader<Act>,
    mut sounds: MessageWriter<Sound>,
) {
    let (hand, cats) = (&mut *hand, &mut *cats);
    let playing = *screen.get() == Screen::Play && *panel.get() == Panel::None;
    let turns = acts.read().filter(|a| **a == Act::Turn).count();
    let ray = pointer.ray();
    let mut glow = Landing::default();

    let gone = !playing || !pointer.attention.0 || keys.just_pressed(KeyCode::Escape);
    if hand.grip.is_some() && gone {
        drop_back(hand, &mut game, &library, cats);
    }

    hand.hover = None;
    if hand.grip.is_none()
        && playing
        && !pointer.over_interface()
        && let Some(ray) = &ray
        && let Some((cat, far)) = cats.herd.pick(ray.origin, *ray.direction)
    {
        hand.hover = Some(cat);
        if buttons.just_pressed(MouseButton::Left) {
            let hit = ray.get_point(far);
            let node = cats.node_near(cat, hit);
            cats.herd.press(cat, node);
            sounds.write(Sound::Press);
            game.chosen = Some(cat);
            hand.grip = Some(Grip {
                cat,
                node,
                offset: hit - cats.herd.bodies[cat].nodes[node].p,
                start: pointer.mouse.0.unwrap_or_default(),
                age: 0.,
                lifted: false,
                turn: cats.turn_of(cat),
            });
        }
    }

    if let Some(grip) = &mut hand.grip {
        grip.age += time.delta_secs();
        let moved = pointer
            .mouse
            .0
            .is_some_and(|p| p.distance(grip.start) > TRAVEL);
        let down = buttons.pressed(MouseButton::Left);
        let cat = grip.cat;
        if !grip.lifted && down && (moved || grip.age > PATIENCE) {
            grip.lifted = true;
            game.held = Some(cat);
            cats.herd.grab(cat, grip.node);
            sounds.write(Sound::Lift);
        }
        if grip.lifted {
            // a cat of one cell is the same from all sides, it only shivers
            if turns > 0 && cats.figure_of(cat).cells() == 1 {
                cats.herd.press(cat, 0);
                sounds.write(Sound::Press);
            }
            for _ in 0..if cats.figure_of(cat).cells() == 1 {
                0
            } else {
                turns
            } {
                cats.turn_to(cat, (cats.turn_of(cat) + 1) % 4);
                sounds.write(Sound::Turn);
            }
            // the pointer keeps the same spot of the cat, both in the air and where it would lie
            let height = grip.offset.y.max(0.05);
            let flat = Vec3::new(grip.offset.x, 0., grip.offset.z);
            if let Some(ray) = &ray
                && let Some(air) = at_height(ray, HOVER + height)
                && let Some(ground) = at_height(ray, height)
            {
                let to = (air - flat).clamp(Vec3::splat(-6.5), Vec3::splat(6.5));
                cats.herd.drag(cat, Vec3::new(to.x, HOVER, to.z));
                let level = &library.levels[game.level];
                let nodes = &cats.figure_of(cat).nodes;
                let head = (ground - flat - nodes[grip.node]).xz();
                let middle = nodes.iter().map(|n| n.xz()).sum::<Vec2>() / nodes.len() as f32;
                let over = level.over_box((head + middle).to_array(), 0.);
                let (to, free) = aim(level, &game.session, cat, head, cats.turn_of(cat));
                if over {
                    let shape = &level.puzzle.shapes()[cat];
                    for c in shape.footprint(to.at, to.turn) {
                        if let Some(bit) = level.puzzle.board().inside(c) {
                            let cell = bit.trailing_zeros();
                            glow.cells |= 1 << (cell / 8 * 4 + cell % 8);
                        }
                    }
                    glow.color = if free {
                        Vec3::ONE.lerp(cats.color_of(cat), 0.55) * 0.62
                    } else {
                        Vec3::new(0.30, 0.035, 0.02)
                    };
                }
                if !down {
                    let back = grip.turn;
                    hand.grip = None;
                    game.held = None;
                    glow = Landing::default();
                    let lies = game.session.layout()[cat].is_some();
                    let content = &library.0;
                    let command = match (over, lies) {
                        (true, _) => free.then_some(Command::Place { cat, to }),
                        (false, true) => Some(Command::Remove { cat }),
                        (false, false) => None,
                    };
                    let done = command.is_some_and(|c| game.command(content, cats, &store, c));
                    if !done {
                        // the same place again, a place that is taken, or the table
                        let turn = if over { back } else { cats.turn_of(cat) };
                        game.send(content, cats, cat, turn, 0.);
                        if over && !free {
                            sounds.write(Sound::Refuse);
                        }
                    }
                }
            }
        } else if !down {
            hand.grip = None;
        }
    }
    landing.set_if_neq(glow);
}

/// The cats of the first screen like to be touched.
pub fn pet(
    pointer: Pointer,
    buttons: Res<ButtonInput<MouseButton>>,
    panel: Res<State<Panel>>,
    mut pals: ResMut<Pals>,
    mut hand: ResMut<Hand>,
    mut sounds: MessageWriter<Sound>,
) {
    let free = *panel.get() == Panel::None && !pointer.over_interface();
    let over = pointer
        .ray()
        .filter(|_| free)
        .and_then(|ray| pals.pick(&ray));
    if hand.hover != over {
        hand.hover = over;
    }
    if let Some(cat) = over
        && buttons.just_pressed(MouseButton::Left)
    {
        pals.press(cat, &mut sounds);
    }
}

/// Esc, a lost window or an opened panel: the cat returns as if it had never been taken.
fn drop_back(hand: &mut Hand, game: &mut Game, library: &Library, cats: &mut Cats) {
    if let Some(grip) = hand.grip.take()
        && grip.lifted
    {
        game.send(library, cats, grip.cat, grip.turn, 0.);
    }
    // the key that let the cat go must not open the pause in the same frame
    // so `held` is cleared by `forget_held` at the end of the frame
}

pub fn forget_held(hand: Res<Hand>, mut game: ResMut<Game>) {
    if hand.grip.is_none() && game.held.is_some() {
        game.held = None;
    }
}

/// Keys and the right button become acts.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    screen: Res<State<Screen>>,
    panel: Res<State<Panel>>,
    pointer: Pointer,
    hand: Res<Hand>,
    mut game: ResMut<Game>,
    mut prefs: ResMut<Prefs>,
    travel: Res<Travel>,
    fields: Query<(), With<TextInput>>,
    mut acts: MessageWriter<Act>,
) {
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if keys.just_pressed(KeyCode::F11) || (alt && keys.just_pressed(KeyCode::Enter)) {
        prefs.video.mode = match prefs.video.mode {
            ScreenMode::Windowed => ScreenMode::Borderless,
            ScreenMode::Borderless | ScreenMode::Fullscreen => ScreenMode::Windowed,
        };
    }
    // while a name is written, all other keys belong to it
    if *screen.get() == Screen::Loading || alt || travel.busy() || !fields.is_empty() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        acts.write(Act::Back);
    }
    if keys.just_pressed(KeyCode::KeyN) {
        acts.write(Act::Daytime);
    }
    if *screen.get() == Screen::Cats {
        if keys.just_pressed(KeyCode::F2) {
            acts.write(Act::Rename);
        }
        if keys.just_pressed(KeyCode::KeyF) {
            acts.write(Act::Favourite);
        }
    }
    if *screen.get() != Screen::Play || *panel.get() != Panel::None {
        return;
    }
    let right = buttons.just_pressed(MouseButton::Right) && !pointer.over_interface();
    if keys.just_pressed(KeyCode::KeyR) || right {
        if game.held.is_none()
            && let Some(cat) = hand.hover
        {
            game.chosen = Some(cat);
        }
        if !right || game.held.is_some() || hand.hover.is_some() {
            acts.write(Act::Turn);
        }
    }
    if keys.just_pressed(KeyCode::KeyZ) {
        acts.write(if ctrl && shift { Act::Redo } else { Act::Undo });
    }
    if ctrl && keys.just_pressed(KeyCode::KeyY) {
        acts.write(Act::Redo);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        acts.write(Act::Hint);
    }
    if keys.just_pressed(KeyCode::Tab) {
        acts.write(Act::TopView);
    }
}

/// The pointer itself says what can be done.
pub fn cursor(
    mut commands: Commands,
    window: Single<(Entity, Option<&CursorIcon>), With<PrimaryWindow>>,
    hand: Res<Hand>,
    game: Res<Game>,
    screen: Res<State<Screen>>,
    atlas: Res<Atlas>,
    hovered: Query<&bevy::picking::hover::Hovered, With<bevy::ui_widgets::Button>>,
) {
    let map = *screen.get() == Screen::Map;
    let icon = if game.held.is_some() || map && atlas.turning() {
        SystemCursorIcon::Grabbing
    } else if hovered.iter().any(|h| h.0) || map && atlas.over.is_some() {
        SystemCursorIcon::Pointer
    } else if hand.hover.is_some() {
        if *screen.get() == Screen::Play {
            SystemCursorIcon::Grab
        } else {
            SystemCursorIcon::Pointer
        }
    } else {
        SystemCursorIcon::Default
    };
    let icon = CursorIcon::System(icon);
    if window.1 != Some(&icon) {
        commands.entity(window.0).insert(icon);
    }
}

/// Leaving a panel or a place gives the keys back to the game.
pub fn release_focus(mut focus: ResMut<InputFocus>, mut hand: ResMut<Hand>) {
    focus.clear();
    hand.hover = None;
}
