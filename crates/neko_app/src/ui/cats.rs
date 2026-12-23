//! The section «Котики»: a card with everybody on the left, the chosen cat lives on the cushion, its name below.
use super::{
    Paint,
    home::{EDGE, corner},
    widgets::{COLUMNS, Does, Icon, SOFT, Start, Tile, Tone, back, button},
};
use crate::{
    Screen,
    collection::{Collection, Gallery},
    game::{Act, Game, Library},
    room::Pals,
    sky::Sky,
    sound::Sound,
    start::Store,
};
use bevy::{
    input_focus::{
        FocusCause, InputFocus,
        tab_navigation::{TabGroup, TabIndex},
    },
    picking::hover::Hovered,
    prelude::*,
    text::{EditableText, EditableTextFilter, TextCursorStyle},
    ui_widgets::{SelectAllOnFocus, TextInput},
};
use neko_content::CatDef;
use neko_storage::{NAME_LENGTH, fits_a_name};

/// The card of a cat in the table: the player may look at it.
#[derive(Component)]
pub struct Known(usize);
/// A cat that has not come yet.
#[derive(Component)]
pub struct Unknown(usize);
/// Tells about the cat under the pointer.
#[derive(Component)]
pub struct Caption;
/// The heart in the corner of a card.
#[derive(Component)]
pub struct Badge(usize);
/// Where the chosen cat is described.
#[derive(Component)]
pub struct About;
/// The field with the name of this cat.
#[derive(Component)]
pub struct NameField(usize);

const TILE: Vec2 = Vec2::new(116., 88.);
const GAP: f32 = 8.;
/// The card of the cat on the cushion.
const CHOSEN: Tone = Tone {
    color: Color::srgb(1., 0.72, 0.80),
    rest: 0.40,
};
/// The cushion is a little to the right from the middle of the window; so is everything that belongs to it.
const MIDDLE: f32 = 65.;

pub fn open(
    mut commands: Commands,
    paint: Res<Paint>,
    library: Res<Library>,
    game: Res<Game>,
    gallery: Res<Gallery>,
) {
    let cats = &library.cats;
    let (known, unknown): (Vec<usize>, Vec<usize>) =
        (0..cats.len()).partition(|c| game.profile.knows(&library, *c));
    let count = format!("{} из {}", known.len(), cats.len());
    let everybody: Vec<_> = known
        .iter()
        .map(|c| (*c, true))
        .chain(unknown.iter().map(|c| (*c, false)))
        .collect();
    commands
        .spawn((
            DespawnOnExit(Screen::Cats),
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
            back(p, &paint);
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
                    title(p, &paint, &count);
                    p.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(GAP),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|p| {
                        for (r, line) in everybody.chunks(COLUMNS).enumerate() {
                            p.spawn((
                                Node {
                                    column_gap: px(GAP),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_children(|p| {
                                for (c, (cat, met)) in line.iter().enumerate() {
                                    let place = r * COLUMNS + c;
                                    tile(
                                        p,
                                        &paint,
                                        &gallery,
                                        *cat,
                                        &cats[*cat],
                                        met.then_some(place),
                                    );
                                }
                            });
                        }
                    });
                    footer(p, &paint);
                });
            });
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(MIDDLE),
                    bottom: px(34),
                    width: px(0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn((
                    About,
                    Node {
                        flex_shrink: 0.,
                        padding: UiRect::new(px(20), px(12), px(12), px(12)),
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        ..default()
                    },
                    paint.panel(),
                ));
            });
        });
}

fn title(p: &mut ChildSpawnerCommands, paint: &Paint, count: &str) {
    p.spawn((
        Node {
            width: percent(100),
            padding: UiRect::new(px(8), px(8), px(4), px(0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn(paint.text("Котики", 29., 700, 1.));
        p.spawn(paint.text(count, 19., 600, 0.92));
    });
}

/// `place`: where the card is in the rows; nothing = this cat has not come yet.
fn tile(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    gallery: &Gallery,
    id: usize,
    cat: &CatDef,
    place: Option<usize>,
) {
    let node = Node {
        width: px(TILE.x),
        height: px(TILE.y),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border_radius: BorderRadius::all(px(18)),
        ..default()
    };
    let Some(place) = place else {
        p.spawn((node, Unknown(id), Hovered::default(), paint.hollow()))
            .with_children(|p| {
                p.spawn(paint.icon(Icon::Lock, 26.));
            });
        return;
    };
    p.spawn((
        node,
        button(SOFT, 18.),
        Tile(place),
        Known(id),
        Name::new(format!("Котик {}", cat.id)),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                width: percent(100),
                height: percent(100),
                border_radius: BorderRadius::all(px(18)),
                ..default()
            },
            ImageNode::new(gallery.picture.clone()).with_rect(Gallery::place(id)),
            Pickable::IGNORE,
        ));
        p.spawn((
            Badge(id),
            Node {
                position_type: PositionType::Absolute,
                right: px(7),
                top: px(7),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn(paint.icon(Icon::Heart, 19.));
        });
    });
}

fn footer(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(2)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((paint.text("", 19., 620, 1.), Caption));
        paint.key(p, "← ↑ ↓ →");
    });
}

/// Which cells of the box the cat takes.
fn figure(p: &mut ChildSpawnerCommands, paint: &Paint, cat: &CatDef) {
    const CELL: f32 = 15.;
    const STEP: f32 = 18.;
    let cells = cat.shape.cells();
    let low = |of: fn(&neko_core::Cell) -> i8| cells.iter().map(of).min().unwrap_or(0);
    let high = |of: fn(&neko_core::Cell) -> i8| cells.iter().map(of).max().unwrap_or(0);
    let (x, y) = (low(|c| c.x), low(|c| c.y));
    let across = |a: i8, b: i8| px(f32::from(b - a) * STEP + CELL);
    p.spawn((
        Node {
            width: px(4. * STEP),
            margin: UiRect::right(px(8)),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                width: across(x, high(|c| c.x)),
                height: across(y, high(|c| c.y)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            for c in cells {
                p.spawn(paint.dot(
                    Vec2::new(f32::from(c.x - x), f32::from(c.y - y)) * STEP,
                    CELL,
                ));
            }
        });
    });
}

/// Writes the card of the chosen cat anew when another one is chosen or something about it changes.
pub fn describe(
    mut commands: Commands,
    collection: Res<Collection>,
    library: Res<Library>,
    game: Res<Game>,
    paint: Res<Paint>,
    sky: Res<Sky>,
    about: Query<(Entity, Ref<About>)>,
    mut badges: Query<(&Badge, &mut Visibility)>,
    mut cards: Query<(Entity, &Known, &mut Tone)>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok((about, is_new)) = about.single().map(|(e, a)| (e, a.is_added())) else {
        return;
    };
    if !collection.is_changed() && !is_new {
        return;
    }
    let id = collection.chosen;
    let cat = &library.cats[id];
    let favourite = game.profile.pair(&library).0;
    for (badge, mut visible) in &mut badges {
        visible.set_if_neq(if badge.0 == favourite {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let mut card = None;
    for (e, known, mut tone) in &mut cards {
        *tone = if known.0 == id { CHOSEN } else { SOFT };
        if known.0 == id {
            card = Some(e);
            commands.entity(e).insert(Start);
        } else {
            commands.entity(e).remove::<Start>();
        }
    }
    let name = game.profile.name_of(cat);
    let mut field = None;
    commands
        .entity(about)
        .despawn_related::<Children>()
        .with_children(|p| {
            figure(p, &paint, cat);
            p.spawn((
                Node {
                    width: px(292),
                    margin: UiRect::right(px(6)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(1),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                if collection.naming {
                    field = Some(name_field(p, &paint, &sky, id, name));
                    p.spawn(paint.text("Пусто — вернётся прежнее имя", 17., 500, 0.80));
                } else {
                    p.spawn(paint.text(name, 28., 700, 1.));
                    p.spawn(paint.text(&cat.about, 18., 500, 0.88));
                }
            });
            if collection.naming {
                keep_or_not(p, &paint);
                return;
            }
            action(p, &paint, Icon::Pencil, "Имя", "F2", Act::Rename);
            if id == favourite {
                p.spawn((
                    Node {
                        height: px(54),
                        padding: UiRect::horizontal(px(18)),
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    p.spawn(paint.icon(Icon::Heart, 24.));
                    p.spawn(paint.text("Любимчик", 20., 650, 1.));
                });
            } else {
                action(
                    p,
                    &paint,
                    Icon::HollowHeart,
                    "Любимчик",
                    "F",
                    Act::Favourite,
                );
            }
        });
    // the buttons of the old card are gone, and the arrow keys go on from the cat itself
    if let Some(next) = field.or(card) {
        focus.set(next, FocusCause::Navigated);
    }
}

/// The keys that end the writing.
fn keep_or_not(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            height: px(54),
            padding: UiRect::horizontal(px(12)),
            align_items: AlignItems::Center,
            column_gap: px(9),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        for (key, label, gap) in [("Enter", "сохранить", 12.), ("Esc", "не менять", 0.)]
        {
            paint.key(p, key);
            p.spawn((
                Node {
                    margin: UiRect::right(px(gap)),
                    ..default()
                },
                paint.text(label, 18., 560, 0.92),
            ));
        }
    });
}

fn action(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    icon: Icon,
    label: &str,
    key: &str,
    act: Act,
) {
    p.spawn((
        Node {
            height: px(54),
            padding: UiRect::horizontal(px(18)),
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        },
        button(SOFT, 14.),
        Does(act),
        Name::new(label.to_owned()),
    ))
    .with_children(|p| {
        p.spawn(paint.icon(icon, 24.));
        p.spawn(paint.text(label, 20., 650, 1.));
        paint.key(p, key);
    });
}

fn name_field(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    sky: &Sky,
    cat: usize,
    name: &str,
) -> Entity {
    let ink = Color::from(LinearRgba::from_vec3(sky.ink()));
    let mut field = Entity::PLACEHOLDER;
    p.spawn((
        Node {
            width: percent(100),
            border: UiRect::bottom(px(2)),
            ..default()
        },
        paint.underline(),
    ))
    .with_children(|p| {
        field = p
            .spawn((
                NameField(cat),
                TextInput,
                // without it a click inside would count as a click elsewhere
                TabIndex(0),
                SelectAllOnFocus,
                EditableText {
                    max_characters: Some(NAME_LENGTH),
                    cursor_width: 0.07,
                    ..EditableText::new(name)
                },
                EditableTextFilter::new(fits_a_name),
                TextCursorStyle {
                    color: Color::srgb(1., 0.72, 0.42),
                    selection_color: ink.with_alpha(0.22),
                    unfocused_selection_color: Color::NONE,
                    selection_radius: 0.25,
                    ..default()
                },
                Node {
                    width: percent(100),
                    ..default()
                },
                paint.writing(28., 700),
                Name::new("Поле имени"),
            ))
            .id();
    });
    field
}

/// Enter, the mouse elsewhere or another cat keep the name; Esc leaves the old one.
pub fn write_name(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    fields: Query<(Entity, &EditableText, Ref<NameField>)>,
    library: Res<Library>,
    store: Res<Store>,
    mut collection: ResMut<Collection>,
    mut game: ResMut<Game>,
    mut pals: ResMut<Pals>,
    mut sounds: MessageWriter<Sound>,
) {
    let Ok((e, text, field)) = fields.single() else {
        return;
    };
    // the key that opened the field must not close it
    if field.is_added() || !collection.naming || text.is_composing() {
        return;
    }
    let escape = keys.just_pressed(KeyCode::Escape);
    // with Alt it changes the window
    let enter = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if !escape && !enter && focus.get() == Some(e) {
        return;
    }
    collection.naming = false;
    if escape {
        return;
    }
    let cat = &library.cats[field.0];
    if game.profile.rename(cat, &text.value().to_string()) {
        store.save(&game.profile);
        // the cat likes it
        pals.herd.press(0, 0);
        sounds.write(Sound::Purr);
    }
}

/// The card with the focus is the chosen one, both for the mouse and for the arrow keys.
pub fn choose(
    mut focus: ResMut<InputFocus>,
    cards: Query<(Entity, &Known)>,
    mut collection: ResMut<Collection>,
    mut sounds: MessageWriter<Sound>,
) {
    let Some(at) = focus.get() else {
        // after a click beside the cards the arrow keys still go on from the chosen one
        if let Some((e, _)) = cards.iter().find(|(_, c)| c.0 == collection.chosen) {
            focus.set(e, FocusCause::Auto);
        }
        return;
    };
    if let Ok((_, card)) = cards.get(at)
        && card.0 != collection.chosen
    {
        collection.chosen = card.0;
        sounds.write(Sound::Press);
    }
}

/// Speaks about the cat under the pointer; otherwise tells how to go through the cards.
pub fn whisper(
    library: Res<Library>,
    game: Res<Game>,
    known: Query<(&Known, &Hovered)>,
    unknown: Query<(&Unknown, &Hovered)>,
    mut caption: Query<&mut Text, With<Caption>>,
) {
    let line = if let Some((card, _)) = known.iter().find(|(_, h)| h.0) {
        game.profile.name_of(&library.cats[card.0]).to_owned()
    } else if let Some((card, _)) = unknown.iter().find(|(_, h)| h.0) {
        let mut levels = library.levels.iter();
        let home = levels.find(|l| l.guests.iter().any(|g| g.cat == card.0));
        home.map_or(String::new(), |l| format!("Ждёт на уровне «{}»", l.name))
    } else {
        "Выбери котика".to_owned()
    };
    for mut text in &mut caption {
        if text.0 != line {
            text.0.clone_from(&line);
        }
    }
}
