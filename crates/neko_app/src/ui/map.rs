//! The map: a card with the levels of the island in front, and signs over the islands that are still asleep.
use super::{
    Paint,
    home::{EDGE, corner},
    widgets::{Does, First, Icon, QUIET, SOFT, WARM, button},
};
use crate::{
    game::{Act, Game, Library},
    isles::Signs,
    scene::MainCamera,
};
use bevy::{
    input_focus::{
        FocusCause, InputFocus, InputFocusVisible,
        tab_navigation::{TabGroup, TabIndex},
    },
    picking::hover::Hovered,
    prelude::*,
};

#[derive(Component)]
pub struct Map;
/// A level that may be opened: its place in the rows and its number.
#[derive(Component)]
pub struct Cell {
    place: usize,
    level: usize,
}
/// Tells which level the player is looking at.
#[derive(Component)]
pub struct Caption;
#[derive(Component)]
pub struct Sign(String);

const COLUMNS: usize = 4;
const TILE: Vec2 = Vec2::new(98., 84.);
const GAP: f32 = 8.;

pub fn open(
    mut commands: Commands,
    paint: Res<Paint>,
    library: Res<Library>,
    game: Res<Game>,
    signs: Res<Signs>,
) {
    let world = &library.levels[game.level].world;
    let Some(chapter) = library.chapters.iter().find(|c| c.id == *world) else {
        return;
    };
    let levels: Vec<_> = library.levels_of(world).collect();
    let now = game.upcoming(&library);
    commands
        .spawn((
            Map,
            TabGroup::new(0),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            for sleeper in &library.chapters {
                if signs.0.contains_key(&sleeper.id)
                    && library.levels_of(&sleeper.id).next().is_none()
                {
                    sign(p, &paint, &sleeper.id, &sleeper.name);
                }
            }
            corner(p, &paint);
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(EDGE),
                    height: percent(100),
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        padding: UiRect::all(px(18)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(14),
                        ..default()
                    },
                    paint.panel(),
                ))
                .with_children(|p| {
                    let stars: u32 = levels
                        .iter()
                        .map(|l| u32::from(game.progress(&library, *l).stars))
                        .sum();
                    let all = levels.len() * 3;
                    title(p, &paint, &chapter.name, &format!("{stars} из {all}"));
                    grid(p, &paint, &library, &game, &levels, now);
                    footer(p, &paint);
                });
            });
            back(p, &paint);
        });
}

fn row(gap: f32) -> impl Bundle {
    (
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            column_gap: px(gap),
            ..default()
        },
        Pickable::IGNORE,
    )
}

fn space() -> impl Bundle {
    (
        Node {
            flex_grow: 1.,
            ..default()
        },
        Pickable::IGNORE,
    )
}

fn title(p: &mut ChildSpawnerCommands, paint: &Paint, name: &str, stars: &str) {
    p.spawn((
        Node {
            width: percent(100),
            padding: UiRect::new(px(8), px(8), px(4), px(0)),
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn(paint.text(name, 29., 700, 1.));
        p.spawn(space());
        p.spawn(paint.icon(Icon::Star, 22.));
        p.spawn(paint.text(stars, 19., 600, 0.92));
    });
}

fn grid(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    library: &Library,
    game: &Game,
    levels: &[usize],
    now: usize,
) {
    p.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(GAP),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        for (r, line) in levels.chunks(COLUMNS).enumerate() {
            p.spawn(row(GAP)).with_children(|p| {
                for (c, level) in line.iter().enumerate() {
                    let place = r * COLUMNS + c;
                    tile(p, paint, library, game, place, *level, *level == now);
                }
            });
        }
    });
}

fn tile(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    library: &Library,
    game: &Game,
    place: usize,
    level: usize,
    now: bool,
) {
    let node = Node {
        width: px(TILE.x),
        height: px(TILE.y),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: px(5),
        border_radius: BorderRadius::all(px(18)),
        ..default()
    };
    let number = (place + 1).to_string();
    if !game.is_open(library, level) {
        p.spawn((node, Pickable::IGNORE)).with_children(|p| {
            p.spawn(paint.icon(Icon::Lock, 24.));
            p.spawn(paint.text(&number, 16., 600, 0.55));
        });
        return;
    }
    let mut tile = p.spawn((
        node,
        button(if now { WARM } else { SOFT }, 18.),
        Does(Act::Level(level as u8)),
        Cell { place, level },
        Name::new(format!("Уровень {number}")),
    ));
    if now {
        tile.insert(First);
    }
    tile.with_children(|p| {
        p.spawn(paint.text(&number, 27., 700, 1.));
        paint.stars(p, game.progress(library, level).stars, 17.);
    });
}

fn footer(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(2)),
            align_items: AlignItems::Center,
            column_gap: px(9),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((paint.text("", 19., 620, 1.), Caption));
        p.spawn(space());
        paint.key(p, "← ↑ ↓ →");
        paint.key(p, "Enter");
    });
}

fn back(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(EDGE),
            top: px(28),
            height: px(48),
            ..default()
        },
        paint.small(),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                height: percent(100),
                padding: UiRect::new(px(12), px(16), px(0), px(0)),
                align_items: AlignItems::Center,
                column_gap: px(9),
                ..default()
            },
            button(QUIET, 16.),
            Does(Act::Home),
            Name::new("В меню"),
        ))
        .with_children(|p| {
            p.spawn(paint.icon(Icon::Left, 22.));
            p.spawn(paint.text("В меню", 19., 620, 1.));
            paint.key(p, "Esc");
        });
    });
}

/// Hangs by its middle: the outer node is a point, the pane grows around it.
fn sign(p: &mut ChildSpawnerCommands, paint: &Paint, id: &str, name: &str) {
    p.spawn((
        Sign(id.to_owned()),
        Node {
            position_type: PositionType::Absolute,
            width: px(0),
            height: px(0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        Visibility::Hidden,
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                height: px(40),
                flex_shrink: 0.,
                padding: UiRect::new(px(11), px(15), px(0), px(0)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            paint.small(),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn(paint.icon(Icon::Lock, 19.));
            p.spawn(paint.text(name, 17., 640, 1.));
            p.spawn(paint.text("скоро", 16., 500, 0.75));
        });
    });
}

/// Keeps the signs over their islands in any window.
pub fn hang_signs(
    marks: Res<Signs>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut signs: Query<(&Sign, &mut Node, &mut Visibility)>,
) {
    let (camera, eye) = *camera;
    for (sign, mut node, mut visible) in &mut signs {
        let spot = marks
            .0
            .get(&sign.0)
            .and_then(|at| camera.world_to_ndc(eye, *at));
        if let Some(at) = spot {
            let (left, top) = (percent(50. + 50. * at.x), percent(50. - 50. * at.y));
            if (node.left, node.top) != (left, top) {
                (node.left, node.top) = (left, top);
            }
        }
        visible.set_if_neq(if spot.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// The arrow keys walk over the rows of levels.
pub fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    cells: Query<(Entity, &Cell), With<TabIndex>>,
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
    let here = focus
        .get()
        .and_then(|e| cells.get(e).ok())
        .map(|(_, c)| c.place);
    let goal = match here {
        Some(place) => place.checked_add_signed(step),
        None => Some(0),
    };
    if let Some((e, _)) = cells.iter().find(|(_, c)| Some(c.place) == goal) {
        focus.set(e, FocusCause::Navigated);
    }
    visible.0 = true;
}

/// Writes the name of the level under the pointer, or of the one chosen with the keys.
pub fn describe(
    library: Res<Library>,
    focus: Res<InputFocus>,
    cells: Query<(Entity, &Cell, &Hovered)>,
    mut caption: Query<&mut Text, With<Caption>>,
) {
    let level = cells
        .iter()
        .find(|(_, _, h)| h.0)
        .or_else(|| cells.iter().find(|(e, ..)| focus.get() == Some(*e)))
        .map(|(_, c, _)| c.level);
    let Some(level) = level else {
        return;
    };
    for mut text in &mut caption {
        if text.0 != library.levels[level].name {
            text.0.clone_from(&library.levels[level].name);
        }
    }
}

pub fn close(mut commands: Commands, maps: Query<Entity, With<Map>>) {
    for e in &maps {
        commands.entity(e).despawn();
    }
}
