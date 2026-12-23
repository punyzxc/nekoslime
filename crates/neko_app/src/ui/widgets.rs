//! What the buttons of all screens have in common: what they do, how the keys walk over them, the corners of the window.
use super::paper::{Cut, Hue, Icon, Paint, button, sticker};
use crate::{Panel, Screen, game::Act, sky::Sky, sound::Sound};
use bevy::{
    input_focus::{
        FocusCause, InputFocus, InputFocusVisible,
        tab_navigation::{NavAction, TabNavigation},
    },
    prelude::*,
    ui::InteractionDisabled,
    ui_widgets::{Activate, TextInput},
};

/// The button that is ready for Enter as soon as it appears.
#[derive(Component)]
pub struct First;

pub fn focus_first(first: Query<Entity, Added<First>>, mut focus: ResMut<InputFocus>) {
    if let Some(first) = first.iter().next() {
        focus.set(first, FocusCause::Navigated);
    }
}

/// What a button asks the game for.
#[derive(Component, Clone, Copy)]
pub struct Does(pub Act);

/// A wide sticker with a word on it and, if there is one, its key.
pub fn wide<'a>(
    p: &'a mut ChildSpawnerCommands,
    paint: &Paint,
    (label, key): (&str, &str),
    fill: Hue,
    act: Act,
    wait: f32,
) -> EntityCommands<'a> {
    let node = Node {
        height: px(66),
        min_width: px(150),
        padding: UiRect::horizontal(px(24)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: px(14),
        ..default()
    };
    let mut it = button(p, node, sticker(fill, 24., 0.), label, wait, |p| {
        p.spawn(paint.bold(label, 25., fill.ink()));
        if !key.is_empty() {
            // on paint the key is a darker patch of it
            let (hue, solid) = match fill {
                Hue::Is(_) => (Hue::Is("4A2F2B"), 0.30),
                _ => (Hue::Deep, 1.),
            };
            paint.key_on(p, key, hue, solid);
        }
    });
    it.insert(Does(act));
    it
}

/// A square sticker with one sign.
pub fn small(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    (icon, name): (Icon, &str),
    node: Node,
    fill: Hue,
    act: Act,
    wait: f32,
) {
    let size = match node.width {
        Val::Px(w) => w,
        _ => 64.,
    };
    let node = Node {
        height: node.width,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..node
    };
    button(p, node, sticker(fill, size * 0.34, 0.), name, wait, |p| {
        p.spawn(paint.icon(icon, size * 0.50, fill.ink()));
    })
    .insert(Does(act));
}

/// How far from the left edge the pages begin.
pub const LEFT: f32 = 96.;

/// The way back to the first screen in the upper left corner.
pub fn back(p: &mut ChildSpawnerCommands, paint: &Paint) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(LEFT),
        top: px(30),
        height: px(64),
        padding: UiRect::new(px(16), px(20), px(0), px(0)),
        align_items: AlignItems::Center,
        column_gap: px(12),
        ..default()
    };
    button(
        p,
        node,
        sticker(Hue::Paper, 24., 0.),
        "В меню",
        0.,
        |p| {
            p.spawn(paint.icon(Icon::Left, 28., Hue::Word));
            p.spawn(paint.bold("В меню", 23., Hue::Word));
            paint.key(p, "Esc");
        },
    )
    .insert(Does(Act::Home));
}

/// The knob of the switch between day and night.
#[derive(Component)]
pub struct Knob;
#[derive(Component)]
pub struct KnobSign;

const KNOB: f32 = 50.;

/// Day and night in the upper right corner.
pub fn corner(p: &mut ChildSpawnerCommands, paint: &Paint) {
    let node = Node {
        position_type: PositionType::Absolute,
        right: px(34),
        top: px(30),
        width: px(122),
        height: px(62),
        ..default()
    };
    let cut = Cut {
        fill: Hue::Deep,
        ..sticker(Hue::Deep, 31., 0.)
    };
    button(p, node, cut, "День и ночь", 0., |p| {
        p.spawn((
            Knob,
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                width: px(KNOB),
                height: px(KNOB),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((KnobSign, paint.icon(Icon::Moon, 32., Hue::Word)));
        });
    })
    .insert(Does(Act::Daytime));
}

/// The knob rolls to the other side with the sun or the moon on it.
pub fn roll_knob(
    sky: Res<Sky>,
    mut knobs: Query<(&mut Node, &mut BackgroundColor), With<Knob>>,
    mut signs: Query<&mut Text, With<KnobSign>>,
) {
    let light = sky.switch();
    for (mut node, mut color) in &mut knobs {
        let left = px((110. - KNOB) * light);
        if node.left != left {
            node.left = left;
        }
        let moon = Color::srgb(0.36, 0.475, 0.72);
        color.set_if_neq(BackgroundColor(
            moon.mix(&super::paper::CUSTARD.now(1.), light),
        ));
    }
    let sign = if light > 0.5 { Icon::Sun } else { Icon::Moon };
    for mut text in &mut signs {
        let letter = sign.letter();
        if text.0 != letter {
            text.0 = letter;
        }
    }
}

pub fn activate(
    press: On<Activate>,
    does: Query<&Does, Without<InteractionDisabled>>,
    mut acts: MessageWriter<Act>,
    mut sounds: MessageWriter<Sound>,
) {
    if let Ok(does) = does.get(press.entity) {
        acts.write(does.0);
        let leaves = matches!(does.0, Act::Back | Act::Home);
        sounds.write(if leaves { Sound::Back } else { Sound::Click });
    }
}

/// While a name is being written, letters are only letters.
pub fn not_typing(fields: Query<(), With<TextInput>>) -> bool {
    fields.is_empty()
}

/// A button that lies in rows with others, and its place among them.
#[derive(Component)]
pub struct Tile(pub usize);

/// The tile from which the arrow keys go when no tile has the focus.
#[derive(Component)]
pub struct Start;

/// Buttons in one such row.
pub const COLUMNS: usize = 4;

/// The arrow keys walk over the rows.
pub fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    tiles: Query<(Entity, &Tile, Has<Start>)>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    let step = [
        (KeyCode::ArrowLeft, -1),
        (KeyCode::ArrowRight, 1),
        (KeyCode::ArrowUp, -(COLUMNS as isize)),
        (KeyCode::ArrowDown, COLUMNS as isize),
    ]
    .iter()
    .find_map(|(key, step)| keys.just_pressed(*key).then_some(*step));
    let Some(step) = step else {
        return;
    };
    let here = focus.get().and_then(|e| tiles.get(e).ok());
    let here = here.or_else(|| tiles.iter().find(|(_, _, start)| *start));
    let goal = here.map_or(Some(0), |(_, tile, _)| tile.0.checked_add_signed(step));
    if let Some((e, ..)) = tiles.iter().find(|(_, t, _)| Some(t.0) == goal) {
        focus.set(e, FocusCause::Navigated);
    }
    visible.0 = true;
}

/// Up and down walk through the buttons of a menu, the same way Tab does.
pub fn arrows(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    panel: Res<State<Panel>>,
    nav: TabNavigation,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    // levels and cats lie in rows, `walk` knows the way there
    let rows = matches!(*screen.get(), Screen::Map | Screen::Cats);
    if (rows || *screen.get() == Screen::Play) && *panel.get() == Panel::None
        || *panel.get() == Panel::Settings
    {
        return;
    }
    let way = if keys.just_pressed(KeyCode::ArrowDown) {
        NavAction::Next
    } else if keys.just_pressed(KeyCode::ArrowUp) {
        NavAction::Previous
    } else {
        return;
    };
    if let Ok(next) = nav.navigate(&focus, way) {
        focus.set(next, FocusCause::Navigated);
        visible.0 = true;
    }
}
