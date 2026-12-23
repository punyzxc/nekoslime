//! The map: a page of the album where every finished level leaves a cat, and labels of the islands that are still asleep.
use super::{
    paper::{
        CUSTARD, Hue, Icon, Ink, Paint, Slap, TOMATO, button, cat_sticker, ghost, page, printed,
        row, shade, sheets, space, sticker,
    },
    widgets::{COLUMNS, Does, First, LEFT, Start, Tile, back, corner},
};
use crate::{
    collection::Gallery,
    game::{Act, Game, Library},
    hand::Pointer,
    isles::{Raised, Spot, Spots},
    materials::Stuck,
    scene::MainCamera,
    sound::Sound,
};
use bevy::{
    input_focus::{InputFocus, tab_navigation::TabGroup},
    picking::hover::Hovered,
    prelude::*,
    ui::BoxShadow,
};

#[derive(Component)]
pub struct Map;
/// The number of a level that may be opened.
#[derive(Component)]
pub struct Cell(usize);
/// Tells which level the player is looking at.
#[derive(Component)]
pub struct Caption;
/// The label of a sleeping island. It is there only while the pointer is over it.
#[derive(Component)]
pub struct Sign(String);

const TILE: f32 = 116.;
const GAP: f32 = 14.;

/// Who is stuck on the page for every level: one of its guests, everybody only once if it is possible.
fn mascots(library: &Library, levels: &[usize]) -> Vec<usize> {
    let mut used = vec![];
    for (i, level) in levels.iter().enumerate() {
        let guests: Vec<_> = library.levels[*level]
            .guests
            .iter()
            .map(|g| g.cat)
            .collect();
        let fresh = guests.iter().find(|c| !used.contains(*c));
        used.push(*fresh.unwrap_or(&guests[i % guests.len()]));
    }
    used
}

pub fn open(
    mut commands: Commands,
    paint: Res<Paint>,
    library: Res<Library>,
    game: Res<Game>,
    gallery: Res<Gallery>,
    mut stuck: ResMut<Assets<Stuck>>,
    mut images: ResMut<Assets<Image>>,
) {
    let world = &library.levels[game.level].world;
    let Some(chapter) = library.chapters.iter().find(|c| c.id == *world) else {
        return;
    };
    let levels: Vec<_> = library.levels_of(world).collect();
    let cats = mascots(&library, &levels);
    let now = game.upcoming(&library);
    let paws: u32 = levels
        .iter()
        .map(|l| u32::from(game.progress(&library, *l).stars))
        .sum();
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
            corner(p, &paint);
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(LEFT),
                    top: px(276),
                    padding: UiRect::new(px(30), px(30), px(24), px(22)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(16),
                    border_radius: BorderRadius::all(px(36)),
                    ..default()
                },
                page(),
            ))
            .with_children(|p| {
                p.spawn(paint.dots());
                p.spawn(row(10.)).with_children(|p| {
                    p.spawn(paint.bold(&chapter.name, 38., Hue::Word));
                    p.spawn(space());
                    p.spawn(paint.icon(Icon::Paw, 26., TOMATO));
                    p.spawn(paint.bold(&paws.to_string(), 24., Hue::Word));
                    let all = format!("из {}", levels.len() * 3);
                    p.spawn(paint.text(&all, 24., Hue::Soft));
                });
                for (r, line) in levels.chunks(COLUMNS).enumerate() {
                    p.spawn(row(GAP)).with_children(|p| {
                        for (c, level) in line.iter().enumerate() {
                            let place = r * COLUMNS + c;
                            let number = (place + 1).to_string();
                            let progress = game.progress(&library, *level);
                            let wait = 0.05 + 0.025 * place as f32;
                            if !game.is_open(&library, *level) {
                                p.spawn((tile(), Pickable::IGNORE)).with_children(|p| {
                                    let mut n = p.spawn(paint.bold(&number, 34., Hue::Word));
                                    n.insert(Ink(Hue::Word, 0.26));
                                });
                                continue;
                            }
                            let is_now = *level == now;
                            let cut = if is_now {
                                sticker(CUSTARD, 28., -2.)
                            } else {
                                printed(28.)
                            };
                            let name = format!("Уровень {number}");
                            let mut it = button(p, tile(), cut, name, wait, |p| {
                                if is_now {
                                    p.spawn(paint.bold(&number, 48., CUSTARD.ink()));
                                } else if progress.solved {
                                    let tilt = [-4., 3., -2., 4.][place % 4];
                                    let cat = cats[place];
                                    p.spawn((
                                        cat_sticker(&gallery, &mut stuck, cat, 100.),
                                        Slap::new(tilt, wait, false),
                                    ));
                                    paint.paws(p, progress.stars, 18., TOMATO, Hue::Word);
                                } else {
                                    let size = Vec2::splat(TILE - 6.);
                                    let empty = ghost(&mut images, size, 26.);
                                    p.spawn((empty, Pickable::IGNORE)).with_children(|p| {
                                        let mut n = p.spawn(paint.bold(&number, 40., Hue::Word));
                                        n.insert(Ink(Hue::Word, 0.60));
                                    });
                                }
                            });
                            it.insert((Does(Act::Level(*level as u8)), Cell(*level), Tile(place)));
                            if is_now {
                                it.insert((First, Start));
                            }
                        }
                    });
                }
                p.spawn(row(9.)).with_children(|p| {
                    p.spawn((paint.bold("", 23., Hue::Word), Caption));
                    p.spawn(space());
                    paint.key(p, "← ↑ ↓ →");
                    paint.key(p, "Enter");
                });
            });
            back(p, &paint);
        });
}

fn tile() -> Node {
    Node {
        width: px(TILE),
        height: px(TILE),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: px(2),
        ..default()
    }
}

/// The island under the pointer rises to meet it, and a sleeping one tells its name.
pub fn point_out(
    mut commands: Commands,
    pointer: Pointer,
    buttons: Res<ButtonInput<MouseButton>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    (spots, mut raised): (Res<Spots>, ResMut<Raised>),
    library: Res<Library>,
    paint: Res<Paint>,
    mut signs: Query<(Entity, &Sign, &mut Node)>,
    maps: Query<Entity, With<Map>>,
    mut sounds: MessageWriter<Sound>,
) {
    let (camera, eye) = *camera;
    let on_screen = |at: Vec3| camera.world_to_ndc(eye, at).map(Vec3::truncate);
    let hand = pointer.ndc().filter(|_| !pointer.over_interface());
    let under = hand.and_then(|hand| {
        // where two of them overlap, the one whose middle is closer is meant
        let away = |spot: &Spot| {
            let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
            for i in 0..8 {
                let pick = |bit: usize| (i >> bit & 1) as f32;
                let part = Vec3::new(pick(0), pick(1), pick(2));
                let corner = on_screen(spot.low + (spot.high - spot.low) * part)?;
                (low, high) = (low.min(corner), high.max(corner));
            }
            let far = (hand - (low + high) / 2.) / ((high - low) / 2.);
            Some(far.abs().max_element()).filter(|far| *far < 1.)
        };
        let all = spots.0.iter().filter_map(|it| Some((it, away(it.1)?)));
        all.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(it, _)| it)
    });
    let island = under.map(|(_, spot)| spot.island);
    if raised.who != island {
        raised.who = island;
    }
    if let Some(island) = island
        && buttons.just_pressed(MouseButton::Left)
    {
        raised.push(island);
        sounds.write(Sound::Press);
    }
    let asleep = under.filter(|(id, _)| library.levels_of(id).next().is_none());
    let place = asleep.and_then(|(id, spot)| {
        let part = |up: f32| {
            let middle = (spot.low + spot.high) / 2.;
            on_screen(middle + Vec3::Y * (spot.high.y - spot.low.y) * up)
        };
        // over the island, or right on it when it touches the edge of the window
        let at = part(0.62).filter(|at| at.y < 0.76).or(part(0.0))?;
        let y = 50. - 50. * at.y;
        Some((id, percent(50. + 50. * at.x), percent(y)))
    });
    let mut hangs = false;
    for (e, sign, mut node) in &mut signs {
        match place {
            Some((id, left, top)) if *id == sign.0 => {
                hangs = true;
                if (node.left, node.top) != (left, top) {
                    (node.left, node.top) = (left, top);
                }
            }
            _ => commands.entity(e).despawn(),
        }
    }
    let (Some((id, left, top)), false, Ok(map)) = (place, hangs, maps.single()) else {
        return;
    };
    let name = library.chapters.iter().find(|c| c.id == *id);
    let name = name.map_or("", |c| c.name.as_str());
    // hangs by its middle: the outer node is a point, the label grows around it
    commands.entity(map).with_children(|p| {
        p.spawn((
            Sign(id.clone()),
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
                p.spawn(paint.text("ещё спит", 20., Hue::Soft));
            });
        });
    });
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
        .map(|(_, c, _)| c.0);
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
