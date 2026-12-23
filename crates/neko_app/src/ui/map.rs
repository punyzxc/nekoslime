//! The map: a card with the chosen level at the lower edge, islands to fly to at the right one, and numbers on the cushions that still wait for a cat.
use super::{
    paper::{
        CUSTARD, Chosen, Hue, Icon, Ink, Paint, Slap, TOMATO, button, cat_sticker, column, page,
        printed, row, shade, sheets, space, sticker,
    },
    widgets::{Does, First, LEFT, corner, wide},
};
use crate::{
    Panel,
    atlas::{Atlas, Eye, Over},
    collection::Gallery,
    folk::{Folk, mascots},
    game::{Act, Game, Library},
    materials::Stuck,
    scene::MainCamera,
    stage::Travel,
};
use bevy::{
    input_focus::{FocusCause, InputFocus, tab_navigation::TabGroup},
    prelude::*,
    ui::{BoxShadow, InteractionDisabled},
};
use neko_content::Sign as Mark;

#[derive(Component)]
pub struct Map;
/// The words on the button that leads back.
#[derive(Component)]
pub struct BackWord;
/// The label at the upper edge: where the player is.
#[derive(Component)]
pub struct Title;
/// What the card tells.
#[derive(Component)]
pub struct Story;
/// The big button of the card: it opens a level, or flies to an island.
#[derive(Component)]
pub struct Main {
    flies: bool,
}
/// A line of the list of islands; nobody's = the whole world.
#[derive(Component)]
pub struct Way(Option<usize>);
/// The numbers on the cushions lie under everything else.
#[derive(Component)]
pub struct Pins;
#[derive(Component)]
pub struct Pin(usize);
/// The label of an island. It is there only while the island is pointed at or chosen.
#[derive(Component)]
pub struct Label(usize);

fn icon_of(mark: Mark) -> Icon {
    match mark {
        Mark::Island => Icon::Island,
        Mark::House => Icon::House,
        Mark::Pine => Icon::Pine,
        Mark::Beacon => Icon::Beacon,
        Mark::Flower => Icon::Flower,
    }
}

fn over_all() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

pub fn open(mut commands: Commands, paint: Res<Paint>, library: Res<Library>) {
    commands
        .spawn((Map, TabGroup::new(0), over_all(), Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((Pins, over_all(), Pickable::IGNORE));
            corner(p, &paint);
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
                "Назад",
                0.,
                |p| {
                    p.spawn(paint.icon(Icon::Left, 28., Hue::Word));
                    p.spawn((BackWord, paint.bold("В меню", 23., Hue::Word)));
                    paint.key(p, "Esc");
                },
            )
            .insert(Does(Act::Back));
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn((
                    Title,
                    Node {
                        height: px(76),
                        padding: UiRect::horizontal(px(30)),
                        align_items: AlignItems::Center,
                        column_gap: px(16),
                        border_radius: BorderRadius::bottom(px(24)),
                        ..default()
                    },
                    page(),
                ));
            });
            ways(p, &paint, &library);
            card(p, &paint);
        });
}

/// All islands at the right edge of the window.
fn ways(p: &mut ChildSpawnerCommands, paint: &Paint, library: &Library) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(0),
            height: percent(100),
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                padding: UiRect::axes(px(10), px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                border_radius: BorderRadius::left(px(28)),
                ..default()
            },
            page(),
        ))
        .with_children(|p| {
            let world = (None, Icon::World, "Все острова", Act::World);
            let isles = library.chapters.iter().enumerate();
            let isles = isles.map(|(i, c)| {
                let icon = icon_of(c.sign);
                (Some(i), icon, c.name.as_str(), Act::Fly(i as u8))
            });
            for (i, (to, icon, name, act)) in std::iter::once(world).chain(isles).enumerate() {
                let node = Node {
                    height: px(62),
                    padding: UiRect::horizontal(px(12)),
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    ..default()
                };
                let wait = 0.10 + 0.04 * i as f32;
                button(p, node, printed(18.), name, wait, |p| {
                    p.spawn(paint.icon(icon, 36., Hue::Word));
                    paint.key(p, &i.to_string());
                })
                .insert((Does(act), Way(to), Chosen(None)));
            }
        });
    });
}

/// The card with the chosen level.
fn card(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(0),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                height: px(128),
                padding: UiRect::axes(px(16), px(14)),
                column_gap: px(12),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::top(px(34)),
                ..default()
            },
            page(),
        ))
        .with_children(|p| {
            p.spawn(paint.dots());
            let step = |p: &mut ChildSpawnerCommands, icon, name: &str, key: &str, by| {
                let node = Node {
                    width: px(70),
                    height: px(92),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    row_gap: px(8),
                    ..default()
                };
                button(p, node, printed(22.), name, 0.1, |p| {
                    p.spawn(paint.icon(icon, 32., Hue::Word));
                    paint.key(p, key);
                })
                .insert(Does(Act::Step(by)));
            };
            step(p, Icon::Left, "Предыдущий", "←", -1);
            p.spawn((
                Story,
                Node {
                    width: px(470),
                    height: px(100),
                    align_items: AlignItems::Center,
                    column_gap: px(18),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            // the place of the big button stays, so the arrows never run away from the pointer
            p.spawn((
                Node {
                    width: px(232),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                for (flies, name) in [(false, "Играть"), (true, "Лететь")] {
                    let mut it = wide(p, paint, (name, "Enter"), TOMATO, Act::World, 0.15);
                    it.insert(Main { flies });
                    if !flies {
                        it.insert(First);
                    }
                }
            });
            step(p, Icon::Right, "Следующий", "→", 1);
        });
    });
}

/// What the card and the label were written for.
#[derive(PartialEq, Clone)]
pub struct Written {
    at: Option<usize>,
    near: usize,
    stop: usize,
    solved: usize,
}

/// Writes the card anew whenever something else is chosen.
pub fn tell(
    mut commands: Commands,
    (paint, library, game): (Res<Paint>, Res<Library>, Res<Game>),
    (atlas, gallery, folk): (Res<Atlas>, Res<Gallery>, Res<Folk>),
    mut stuck: ResMut<Assets<Stuck>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    title: Single<Entity, With<Title>>,
    story: Single<(Entity, Ref<Story>)>,
    mut back: Query<&mut Text, With<BackWord>>,
    mut mains: Query<(Entity, &Main, &mut Does, &mut Node)>,
    mut ways: Query<(&Way, &mut Chosen)>,
    mut written: Local<Option<Written>>,
) {
    let levels = 0..library.levels.len();
    let now = Written {
        at: atlas.at,
        near: atlas.near,
        stop: atlas.stop,
        solved: levels
            .filter(|l| game.progress(&library, *l).solved)
            .count(),
    };
    let arrows = [KeyCode::ArrowLeft, KeyCode::ArrowRight];
    let same = written.as_ref() == Some(&now) && !story.1.is_added();
    if same && !keys.any_just_pressed(arrows) {
        return;
    }
    let isle = &atlas.isles[atlas.near];
    let open = |l: usize| game.is_open(&library, l);
    let awake = atlas.awake(atlas.near, open);
    let level = atlas.level().filter(|_| awake);
    // Enter always means the big button of the card, and where there is none it means nothing
    focus.clear();
    for (e, main, mut does, mut node) in &mut mains {
        let act = match (atlas.at, level) {
            (None, _) => main.flies.then_some(Act::Fly(atlas.near as u8)),
            (Some(_), Some(level)) => (!main.flies).then_some(Act::Level(level as u8)),
            _ => None,
        };
        let show = if act.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != show {
            node.display = show;
        }
        if let Some(act) = act {
            does.0 = act;
            focus.set(e, FocusCause::Navigated);
            commands.entity(e).remove::<InteractionDisabled>();
        } else {
            commands.entity(e).insert(InteractionDisabled);
        }
    }
    if same {
        return;
    }
    for mut word in &mut back {
        word.0 = if atlas.at.is_some() {
            "Все острова"
        } else {
            "В меню"
        }
        .to_owned();
    }
    for (way, mut chosen) in &mut ways {
        chosen.set_if_neq(Chosen((way.0 == atlas.at).then_some(Hue::Chosen)));
    }

    let chapter = library.chapters.iter().find(|c| c.id == isle.id);
    let (name, sign) = chapter.map_or(("", Mark::Island), |c| (c.name.as_str(), c.sign));
    let paws = |levels: &[usize]| -> u32 {
        let stars = levels.iter().map(|l| game.progress(&library, *l).stars);
        stars.map(u32::from).sum()
    };
    let all: Vec<_> = atlas.isles.iter().flat_map(|i| i.levels.clone()).collect();
    let (head, count) = if atlas.at.is_some() {
        (name, if awake { isle.levels.clone() } else { vec![] })
    } else {
        ("Все острова", all)
    };
    commands
        .entity(*title)
        .despawn_related::<Children>()
        .with_children(|p| {
            p.spawn(paint.bold(head, 28., Hue::Word));
            if count.is_empty() {
                p.spawn(paint.text("ещё спит", 23., Hue::Soft));
            } else {
                p.spawn(paint.icon(Icon::Paw, 24., TOMATO));
                p.spawn(paint.bold(&paws(&count).to_string(), 23., Hue::Word));
                let whole = format!("из {}", count.len() * 3);
                p.spawn(paint.text(&whole, 23., Hue::Soft));
            }
        });

    let place = |p: &mut ChildSpawnerCommands,
                 inside: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        p.spawn((
            Node {
                width: px(112),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| inside(p));
    };
    let mut story = commands.entity(story.0);
    story.despawn_related::<Children>();
    story
        .with_children(|p| match (atlas.at, level) {
            (Some(_), Some(level)) => {
                let progress = game.progress(&library, level);
                let number = (atlas.stop + 1).to_string();
                place(p, &mut |p| {
                    if progress.solved {
                        let cat = mascots(&library, &isle.levels, game.profile.pair(&library).0)
                            [atlas.stop];
                        let sticker = cat_sticker(&gallery, &mut stuck, cat, 96.);
                        p.spawn((sticker, Slap::new(-4., 0., false)));
                    } else {
                        p.spawn(big(Slap::new(-4., 0., false))).with_children(|p| {
                            sheets(p, CUSTARD, 26., 6.);
                            p.spawn(paint.bold(&number, 42., CUSTARD.ink()));
                        });
                    }
                });
                p.spawn(column(5.)).with_children(|p| {
                    let head = format!("Уровень {number}");
                    p.spawn(paint.text(&head, 20., Hue::Soft));
                    p.spawn(paint.bold(&library.levels[level].name, 30., Hue::Word));
                    // tells what the cats on the cushions mean
                    let lives = folk
                        .who(level)
                        .map(|c| game.profile.name_of(&library.cats[c]));
                    let who = match lives {
                        Some(name) => format!("живёт {name}"),
                        None => "ждёт котика".to_owned(),
                    };
                    p.spawn(row(14.)).with_children(|p| {
                        paint.paws(p, progress.stars, 21., TOMATO, Hue::Word);
                        p.spawn(paint.text(&who, 18., Hue::Soft));
                    });
                });
            }
            (at, _) => {
                place(p, &mut |p| {
                    p.spawn(paint.icon(icon_of(sign), 68., Hue::Word));
                });
                let words = match (isle.levels.first(), at) {
                    (None, None) => "ещё спит".to_owned(),
                    (None, _) => "Котики приедут сюда позже".to_owned(),
                    (Some(_), _) if awake => levels_in_words(isle.levels.len()),
                    (Some(first), _) => {
                        // two levels are always open, so the first one here opens a little earlier
                        let left = (first - 1).saturating_sub(now.solved);
                        format!("Проснётся через {}", levels_in_words(left))
                    }
                };
                p.spawn(column(6.)).with_children(|p| {
                    p.spawn(paint.bold(name, 30., Hue::Word));
                    p.spawn(row(8.)).with_children(|p| {
                        if !awake {
                            p.spawn(paint.icon(Icon::Moon, 20., Hue::Soft));
                        }
                        p.spawn(paint.text(&words, 21., Hue::Soft));
                    });
                });
            }
        })
        .with_children(|p| {
            p.spawn(space());
        });
    *written = Some(now);
}

/// «1 уровень», «3 уровня», «12 уровней».
fn levels_in_words(n: usize) -> String {
    let word = match (n % 10, n % 100) {
        (_, 11..=14) => "уровней",
        (1, _) => "уровень",
        (2..=4, _) => "уровня",
        _ => "уровней",
    };
    format!("{n} {word}")
}

/// The square under a big number.
fn big(slap: (Slap, UiTransform)) -> impl Bundle {
    (
        Node {
            width: px(86),
            height: px(86),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(6)),
            border_radius: BorderRadius::all(px(26)),
            ..default()
        },
        BoxShadow::new(shade(0.28), px(0), px(4), px(0), px(7)),
        slap,
        Pickable::IGNORE,
    )
}

/// Numbers stand on the cushions of open levels where nobody lives yet.
pub fn pin(
    mut commands: Commands,
    (paint, library, game): (Res<Paint>, Res<Library>, Res<Game>),
    (atlas, panel, travel): (Res<Atlas>, Res<State<Panel>>, Res<Travel>),
    camera: Single<(&Camera, &Transform), With<MainCamera>>,
    root: Single<Entity, With<Pins>>,
    mut pins: Query<(Entity, &Pin, &mut Node, &mut Does)>,
    mut shown: Local<bool>,
) {
    // while the camera is far away they would only be a heap
    let isle = atlas.isle();
    let isle = isle.filter(|_| *panel.get() == Panel::None && !travel.to_level());
    let on = isle.is_some() && (atlas.arrived() || *shown);
    *shown = on;
    let Some(isle) = isle.filter(|_| on) else {
        for (e, ..) in &pins {
            commands.entity(e).despawn();
        }
        return;
    };
    let eye = Eye(camera.0, GlobalTransform::from(*camera.1));
    let place = |stop: usize| {
        let at = eye.see(*isle.seats.get(stop)? + Vec3::Y * 0.10)?;
        Some((percent(50. + 50. * at.x), percent(50. - 50. * at.y)))
    };
    let act = |stop: usize| {
        if atlas.stop == stop {
            Act::Level(isle.levels[stop] as u8)
        } else {
            Act::Stop(stop as u8)
        }
    };
    let waits = |stop: usize| {
        let level = isle.levels[stop];
        game.is_open(&library, level) && !game.progress(&library, level).solved
    };
    for (e, pin, mut node, mut does) in &mut pins {
        let at = Some(pin.0).filter(|s| *s < isle.levels.len() && waits(*s));
        let Some((left, top)) = at.and_then(place) else {
            commands.entity(e).despawn();
            continue;
        };
        if (node.left, node.top) != (left, top) {
            (node.left, node.top) = (left, top);
        }
        does.0 = act(pin.0);
    }
    for stop in (0..isle.levels.len()).filter(|s| waits(*s)) {
        if pins.iter().any(|(_, pin, ..)| pin.0 == stop) {
            continue;
        }
        let Some((left, top)) = place(stop) else {
            continue;
        };
        let now = game.upcoming(&library) == isle.levels[stop];
        let (size, hue) = if now {
            (54., CUSTARD)
        } else {
            (48., Hue::Paper)
        };
        let node = Node {
            position_type: PositionType::Absolute,
            left,
            top,
            width: px(size),
            height: px(size),
            // hangs by its middle
            margin: UiRect::new(px(-size / 2.), px(0), px(-size / 2.), px(0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let number = (stop + 1).to_string();
        let mut cut = sticker(hue, size / 2., 0.);
        cut.edge = 5.;
        commands.entity(*root).with_children(|p| {
            let name = format!("Уровень {number}");
            button(p, node, cut, name, 0.05 * stop as f32, |p| {
                p.spawn(paint.bold(&number, size * 0.46, hue.ink()));
            })
            .insert((Pin(stop), Does(act(stop))));
        });
    }
}

/// An island that is pointed at or chosen from above tells its name.
pub fn name_isles(
    mut commands: Commands,
    (paint, library, atlas, game): (Res<Paint>, Res<Library>, Res<Atlas>, Res<Game>),
    panel: Res<State<Panel>>,
    camera: Single<(&Camera, &Transform), With<MainCamera>>,
    root: Single<Entity, With<Pins>>,
    mut labels: Query<(Entity, &Label, &mut Node)>,
) {
    let who = match (atlas.at, atlas.over) {
        // on the way they would only flash by
        _ if !atlas.arrived() => None,
        (Some(here), Some(Over::Isle(i))) if i != here => Some(i),
        (None, _) => Some(atlas.near),
        _ => None,
    };
    let who = who.filter(|_| *panel.get() == Panel::None && !atlas.turning());
    let eye = Eye(camera.0, GlobalTransform::from(*camera.1));
    let place = who.and_then(|i| {
        let isle = &atlas.isles[i];
        let middle = (isle.low + isle.high) / 2.;
        let part = |up: f32| {
            let at = middle + Vec3::Y * (isle.high.y - isle.low.y) * up;
            eye.see(at)
        };
        // over the island, or right on it when it touches the edge of the window
        let at = part(0.62).filter(|at| at.y < 0.76).or(part(0.0))?;
        let at = at.clamp(Vec2::new(-0.82, -0.6), Vec2::new(0.80, 0.76));
        Some((i, percent(50. + 50. * at.x), percent(50. - 50. * at.y)))
    });
    let mut hangs = false;
    for (e, label, mut node) in &mut labels {
        match place {
            Some((i, left, top)) if i == label.0 => {
                hangs = true;
                if (node.left, node.top) != (left, top) {
                    (node.left, node.top) = (left, top);
                }
            }
            _ => commands.entity(e).despawn(),
        }
    }
    let (Some((i, left, top)), false) = (place, hangs) else {
        return;
    };
    let isle = &atlas.isles[i];
    let name = library.chapters.iter().find(|c| c.id == isle.id);
    let name = name.map_or("", |c| c.name.as_str());
    // hangs by its middle: the outer node is a point, the label grows around it
    commands.entity(*root).with_children(|p| {
        p.spawn((
            Label(i),
            Node {
                position_type: PositionType::Absolute,
                left,
                top,
                width: px(0),
                height: px(0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    flex_shrink: 0.,
                    padding: UiRect::axes(px(22), px(10)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(6)),
                    border_radius: BorderRadius::all(px(24)),
                    ..default()
                },
                BoxShadow::new(shade(0.30), px(0), px(6), px(0), px(10)),
                Slap::new(-2., 0., false),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                sheets(p, Hue::Paper, 24., 6.);
                p.spawn(paint.bold(name, 28., Hue::Word));
                if !atlas.awake(i, |l| game.is_open(&library, l)) {
                    let mut words = p.spawn(paint.text("ещё спит", 20., Hue::Soft));
                    words.insert(Ink(Hue::Soft, 1.));
                }
            });
        });
    });
}

/// The map makes room for panels.
pub fn show(panel: Res<State<Panel>>, mut maps: Query<&mut Visibility, With<Map>>) {
    let want = if *panel.get() == Panel::None {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut maps {
        v.set_if_neq(want);
    }
}

pub fn close(mut commands: Commands, maps: Query<Entity, With<Map>>) {
    for e in &maps {
        commands.entity(e).despawn();
    }
}
