//! The section «Котики»: a page with stickers of everybody, the chosen cat lives on the cushion, and its name is on a label below.
use super::{
    paper::{
        CUSTARD, Chosen, Hue, Icon, Ink, Paint, RAMUNE, SAKURA, Skin, Slap, TOMATO, button,
        cat_sticker, column, ghost, page, printed, row, space,
    },
    widgets::{COLUMNS, LEFT, Start, Tile, back, corner, small},
};
use crate::{
    Screen,
    collection::{Collection, Gallery},
    game::{Act, Game, Library},
    materials::Stuck,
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

/// The sticker of a cat in the table: the player may look at it.
#[derive(Component)]
pub struct Known(usize);
/// A cat that has not come yet.
#[derive(Component)]
pub struct Unknown(usize);
/// Tells about the cat under the pointer.
#[derive(Component)]
pub struct Caption;
/// The heart in the corner of a sticker.
#[derive(Component)]
pub struct Badge(usize);
/// Where the chosen cat is described.
#[derive(Component)]
pub struct About;
/// The field with the name of this cat.
#[derive(Component)]
pub struct NameField(usize);

const TILE: Vec2 = Vec2::new(140., 118.);
const GAP: Vec2 = Vec2::new(8., 8.);
/// The cushion is a little to the right from the middle of the window; so is everything that belongs to it.
const MIDDLE: f32 = 65.;
/// Width of the label with the name.
const LABEL: f32 = 700.;

pub fn open(
    mut commands: Commands,
    paint: Res<Paint>,
    library: Res<Library>,
    game: Res<Game>,
    gallery: Res<Gallery>,
    mut stuck: ResMut<Assets<Stuck>>,
    mut images: ResMut<Assets<Image>>,
) {
    let cats = &library.cats;
    let (known, unknown): (Vec<usize>, Vec<usize>) =
        (0..cats.len()).partition(|c| game.profile.knows(&library, *c));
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
                    left: px(LEFT),
                    top: px(186),
                    padding: UiRect::new(px(26), px(26), px(24), px(20)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(GAP.y),
                    border_radius: BorderRadius::all(px(36)),
                    ..default()
                },
                page(),
            ))
            .with_children(|p| {
                p.spawn(paint.dots());
                p.spawn(row(8.)).with_children(|p| {
                    p.spawn(paint.bold("Котики", 38., Hue::Word));
                    p.spawn(space());
                    p.spawn(paint.bold(&known.len().to_string(), 24., Hue::Word));
                    let all = format!("из {}", cats.len());
                    p.spawn(paint.text(&all, 24., Hue::Soft));
                });
                for (r, line) in everybody.chunks(COLUMNS).enumerate() {
                    p.spawn(row(GAP.x)).with_children(|p| {
                        for (c, (cat, met)) in line.iter().enumerate() {
                            let place = r * COLUMNS + c;
                            if !met {
                                p.spawn((
                                    Node {
                                        width: px(TILE.x),
                                        height: px(TILE.y),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    Unknown(*cat),
                                    Hovered::default(),
                                ))
                                .with_children(|p| {
                                    let size = Vec2::new(116., 92.);
                                    p.spawn((ghost(&mut images, size, 42.), Pickable::IGNORE));
                                });
                                continue;
                            }
                            tile(p, &paint, &gallery, &mut stuck, &cats[*cat], *cat, place);
                        }
                    });
                }
                p.spawn(row(9.)).with_children(|p| {
                    p.spawn((paint.bold("", 22., Hue::Word), Caption));
                    p.spawn(space());
                    paint.key(p, "← ↑ ↓ →");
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
                        width: px(LABEL),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(px(28)),
                        ..default()
                    },
                    page(),
                    Slap::new(0., 0.15, false),
                ));
            });
        });
}

fn tile(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    gallery: &Gallery,
    stuck: &mut Assets<Stuck>,
    cat: &CatDef,
    id: usize,
    place: usize,
) {
    let node = Node {
        width: px(TILE.x),
        height: px(TILE.y),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let wait = 0.04 + 0.03 * place as f32;
    let name = format!("Котик {}", cat.id);
    button(p, node, printed(26.), name, 0., |p| {
        let tilt = [-3., 3., -2., 4., 2., -4., 3., -3.][place % 8];
        p.spawn((
            cat_sticker(gallery, stuck, id, 122.),
            Slap::new(tilt, wait, false),
        ));
        p.spawn((
            Badge(id),
            Node {
                position_type: PositionType::Absolute,
                right: px(6),
                top: px(6),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn(paint.icon(Icon::Heart, 30., TOMATO));
        });
    })
    .insert((Tile(place), Known(id), Chosen(None)));
}

/// Which cells of the box the cat takes.
fn figure(p: &mut ChildSpawnerCommands, cat: &CatDef) {
    const CELL: f32 = 18.;
    const STEP: f32 = 21.;
    let cells = cat.shape.cells();
    let low = |of: fn(&neko_core::Cell) -> i8| cells.iter().map(of).min().unwrap_or(0);
    let high = |of: fn(&neko_core::Cell) -> i8| cells.iter().map(of).max().unwrap_or(0);
    let (x, y) = (low(|c| c.x), low(|c| c.y));
    let across = |a: i8, b: i8| px(f32::from(b - a) * STEP + CELL);
    p.spawn((
        Node {
            width: px(4. * STEP),
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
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
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(f32::from(c.x - x) * STEP),
                        top: px(f32::from(c.y - y) * STEP),
                        width: px(CELL),
                        height: px(CELL),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    Skin(Hue::Word, 0.80),
                    BackgroundColor(Color::NONE),
                    Pickable::IGNORE,
                ));
            }
        });
    });
}

/// Writes the label of the chosen cat anew when another one is chosen or something about it changes.
pub fn describe(
    mut commands: Commands,
    collection: Res<Collection>,
    library: Res<Library>,
    game: Res<Game>,
    paint: Res<Paint>,
    sky: Res<Sky>,
    about: Query<(Entity, Ref<About>)>,
    mut badges: Query<(&Badge, &mut Visibility)>,
    mut cards: Query<(Entity, &Known, &mut Chosen)>,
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
    for (e, known, mut chosen) in &mut cards {
        chosen.set_if_neq(Chosen((known.0 == id).then_some(CUSTARD)));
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
            p.spawn((
                Node {
                    height: px(40),
                    padding: UiRect::horizontal(px(28)),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::top(px(28)),
                    ..default()
                },
                BackgroundColor(TOMATO.now(1.)),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn(paint.bold("Меня зовут", 21., TOMATO.ink()));
            });
            p.spawn((
                Node {
                    padding: UiRect::new(px(28), px(24), px(14), px(16)),
                    align_items: AlignItems::Center,
                    column_gap: px(16),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    if collection.naming {
                        field = Some(name_field(p, &paint, &sky, id, name));
                        p.spawn(paint.text("Пусто — вернётся прежнее имя", 21., Hue::Soft));
                    } else {
                        p.spawn(paint.bold(name, 46., Hue::Word));
                        p.spawn(paint.text(&cat.about, 22., Hue::Soft));
                    }
                });
                if collection.naming {
                    keep_or_not(p, &paint);
                    return;
                }
                figure(p, cat);
                let node = || Node {
                    width: px(76),
                    ..default()
                };
                p.spawn(column(5.)).with_children(|p| {
                    let pencil = (Icon::Pencil, "Имя");
                    small(p, &paint, pencil, node(), RAMUNE, Act::Rename, 0.);
                    label(p, &paint, "Имя", "F2");
                });
                p.spawn(column(5.)).with_children(|p| {
                    let icon = if id == favourite {
                        Icon::Heart
                    } else {
                        Icon::HollowHeart
                    };
                    let heart = (icon, "Любимчик");
                    small(p, &paint, heart, node(), SAKURA, Act::Favourite, 0.);
                    label(p, &paint, "Люблю", "F");
                });
            });
        });
    // the buttons of the old card are gone, and the arrow keys go on from the cat itself
    if let Some(next) = field.or(card) {
        focus.set(next, FocusCause::Navigated);
    }
}

/// What a square sticker does and its key, under it.
fn label(p: &mut ChildSpawnerCommands, paint: &Paint, text: &str, key: &str) {
    p.spawn((
        Node {
            width: px(76),
            justify_content: JustifyContent::Center,
            column_gap: px(6),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn(paint.bold(text, 17., Hue::Word));
        let mut key = p.spawn(paint.bold(key, 17., Hue::Word));
        key.insert(Ink(Hue::Soft, 1.));
    });
}

/// The keys that end the writing.
fn keep_or_not(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn(column(8.)).with_children(|p| {
        for (key, label) in [("Enter", "сохранить"), ("Esc", "не менять")] {
            p.spawn(row(10.)).with_children(|p| {
                paint.key(p, key);
                p.spawn(paint.text(label, 20., Hue::Word));
            });
        }
    });
}

fn name_field(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    sky: &Sky,
    cat: usize,
    name: &str,
) -> Entity {
    let ink = Hue::Word.now(sky.paper());
    let mut field = Entity::PLACEHOLDER;
    p.spawn((
        Node {
            width: px(400),
            padding: UiRect::axes(px(14), px(2)),
            margin: UiRect::left(px(-14)),
            border_radius: BorderRadius::all(px(16)),
            ..default()
        },
        Skin(Hue::Deep, 1.),
        BackgroundColor(Color::NONE),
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
                    color: TOMATO.now(1.),
                    selection_color: ink.with_alpha(0.22),
                    unfocused_selection_color: Color::NONE,
                    selection_radius: 0.25,
                    ..default()
                },
                Node {
                    width: percent(100),
                    ..default()
                },
                paint.writing(true, 46., Hue::Word),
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
