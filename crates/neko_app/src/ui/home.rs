//! The first screen: the living name and four stickers, made for the mouse and for the arrow keys.
use super::{
    paper::{CUSTARD, Hue, Icon, LEAF, Paint, RAMUNE, TOMATO, button, column, page, row, sticker},
    widgets::{Does, First, corner, small},
};
use crate::{
    Panel,
    game::{Act, Game, Library},
    hand::Mouse,
    sound::Sound,
};
use bevy::{
    input_focus::{FocusCause, InputFocus, tab_navigation::TabGroup},
    prelude::*,
    ui::{ComputedNode, UiGlobalTransform, UiTransform, Val2},
    window::PrimaryWindow,
};
use serde::Deserialize;

#[derive(Component)]
pub struct Home;

const LEFT: f32 = 104.;

/// Where every letter of the name lies, see `make_logo.py`.
#[derive(Resource, Deserialize)]
pub struct Lettering {
    cell: [f32; 2],
    letters: Vec<LetterPlace>,
}

#[derive(Deserialize)]
struct LetterPlace {
    x: f32,
    y: f32,
    turn: f32,
}

impl Lettering {
    pub fn read() -> Self {
        // a part of the program: without it there is nothing to show
        serde_json::from_str(include_str!("../../../../assets/ui/logo.json")).unwrap_or(Self {
            cell: [1., 1.],
            letters: vec![],
        })
    }
}

/// One of the three pictures of a letter: its shadow, its white edge, its paint.
#[derive(Component)]
pub struct Letter(usize, f32);
#[derive(Component)]
pub struct LogoPlace;

pub fn open(
    mut commands: Commands,
    paint: Res<Paint>,
    game: Res<Game>,
    library: Res<Library>,
    name: Res<Lettering>,
) {
    let going_on = game.started() && !game.session.is_solved();
    let play = if going_on {
        "Продолжить"
    } else {
        "Играть"
    };
    let level = game.upcoming(&library);
    let level = format!(
        "{}. {}",
        library.number_of(level),
        library.levels[level].name
    );
    commands
        .spawn((
            Home,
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
            logo(p, &paint, &name);
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(LEFT),
                    top: px(468),
                    width: px(480),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(14),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                let node = Node {
                    height: px(126),
                    padding: UiRect::horizontal(px(30)),
                    align_items: AlignItems::Center,
                    column_gap: px(24),
                    ..default()
                };
                button(p, node, sticker(TOMATO, 34., -1.), play, 0.05, |p| {
                    p.spawn((
                        Node {
                            width: px(70),
                            height: px(70),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Hue::Cut.now(1.)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|p| {
                        p.spawn(paint.icon(Icon::Go, 40., TOMATO));
                    });
                    p.spawn(column(0.)).with_children(|p| {
                        p.spawn(paint.bold(play, 44., TOMATO.ink()));
                        p.spawn(paint.bold(&level, 23., TOMATO.ink()));
                    });
                })
                .insert((Does(Act::Play), First));
                p.spawn(row(14.)).with_children(|p| {
                    let tiles = [
                        (Icon::Island, "Острова", RAMUNE, 1.2, Act::Map),
                        (Icon::Cat, "Котики", CUSTARD, -1.4, Act::Cats),
                        (Icon::Gear, "Настройки", LEAF, 1., Act::Settings),
                    ];
                    for (i, (icon, label, fill, tilt, act)) in tiles.into_iter().enumerate() {
                        let node = Node {
                            width: px(150),
                            height: px(140),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: px(10),
                            ..default()
                        };
                        let wait = 0.12 + i as f32 * 0.06;
                        button(p, node, sticker(fill, 32., tilt), label, wait, |p| {
                            p.spawn(paint.icon(icon, 58., fill.ink()));
                            p.spawn(paint.bold(label, 21.5, fill.ink()));
                        })
                        .insert(Does(act));
                    }
                });
            });
            let node = Node {
                position_type: PositionType::Absolute,
                right: px(176),
                top: px(30),
                width: px(62),
                ..default()
            };
            small(
                p,
                &paint,
                (Icon::Door, "Выйти"),
                node,
                Hue::Paper,
                Act::Quit,
                0.,
            );
            corner(p, &paint);
            brand(p, &paint);
        });
}

fn brand(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(0),
            bottom: px(0),
            height: px(46),
            padding: UiRect::horizontal(px(24)),
            align_items: AlignItems::Center,
            column_gap: px(14),
            border_radius: BorderRadius::top_left(px(20)),
            ..default()
        },
        page(),
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn(paint.bold("Caliginous", 20., Hue::Word));
        p.spawn(paint.text("Mini Game", 20., Hue::Soft));
    });
}

fn logo(p: &mut ChildSpawnerCommands, paint: &Paint, name: &Lettering) {
    let cell = Vec2::from(name.cell);
    p.spawn((
        LogoPlace,
        Node {
            position_type: PositionType::Absolute,
            left: px(58),
            top: px(26),
            width: px(700),
            height: px(430),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        for layer in 0..3 {
            for (i, letter) in name.letters.iter().enumerate() {
                // the picture is one and a half times as sharp as the interface
                let at = Vec2::new(i as f32, f32::from(u8::from(layer == 2))) * cell * 1.5;
                let color = match (layer, i < 4) {
                    (0, _) => super::paper::shade(0.34),
                    (1, _) => Hue::Cut.now(1.),
                    (_, true) => TOMATO.now(1.),
                    (_, false) => RAMUNE.now(1.),
                };
                p.spawn((
                    Letter(i, if layer == 0 { 7. } else { 0. }),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(letter.x),
                        top: px(letter.y),
                        width: px(cell.x),
                        height: px(cell.y),
                        ..default()
                    },
                    ImageNode {
                        image: paint.logo.clone(),
                        color,
                        rect: Some(Rect::from_corners(at, at + cell * 1.5)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
        }
    });
}

/// How a letter moves: height and its speed, squash and its speed.
#[derive(Clone, Copy, Default)]
pub struct Hop {
    up: Vec2,
    flat: Vec2,
}

const WORD: usize = 9;

/// Now and then a wave runs through the letters; they step aside under the pointer and squeak when pressed.
pub fn live_logo(
    time: Res<Time>,
    mouse: Res<Mouse>,
    buttons: Res<ButtonInput<MouseButton>>,
    name: Res<Lettering>,
    window: Single<&Window, With<PrimaryWindow>>,
    place: Query<(&ComputedNode, &UiGlobalTransform), With<LogoPlace>>,
    mut letters: Query<(&Letter, &mut UiTransform)>,
    mut hops: Local<([Hop; WORD], f32)>,
    mut sounds: MessageWriter<Sound>,
) {
    let Ok((node, at)) = place.single() else {
        // on the next visit they jump again one after another
        *hops = ([Hop::default(); WORD], 0.);
        return;
    };
    let (dt, cell) = (time.delta_secs().min(0.05), Vec2::from(name.cell));
    let (hops, age) = &mut *hops;
    let before = *age;
    *age += dt;
    // the pointer in pixels of the interface, from the corner of the name
    let scale = node.inverse_scale_factor();
    let hand = mouse
        .0
        .map(|m| (m * window.scale_factor() - at.translation + node.size() / 2.) * scale);
    let nearest = hand.and_then(|h| {
        let far = |l: &LetterPlace| {
            let middle = Vec2::new(l.x + cell.x / 2., l.y + cell.y * 0.53);
            ((h - middle) / Vec2::new(62., 82.)).length()
        };
        let all = name.letters.iter().map(far).enumerate();
        all.min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, far)| *far < 1.)
    });
    for (i, hop) in hops.iter_mut().enumerate() {
        let start = 0.10 + i as f32 * 0.075;
        let begins = |t: f32| (before - t).rem_euclid(9.) > (*age - t).rem_euclid(9.);
        if begins(start) || before == 0. && i == 0 && start <= *age {
            hop.up.y -= 330.;
        }
        let near = nearest.is_some_and(|(n, _)| n == i);
        if near && buttons.just_pressed(MouseButton::Left) {
            hop.flat.y += 9.;
            sounds.write(Sound::Press);
        }
        let goal = if near { -9. } else { 0. };
        for _ in 0..4 {
            let dt = dt / 4.;
            hop.up.y += ((goal - hop.up.x) * 300. - hop.up.y * 15.) * dt;
            hop.up.x += hop.up.y * dt;
            hop.flat.y += (-hop.flat.x * 420. - hop.flat.y * 14.) * dt;
            hop.flat.x += hop.flat.y * dt;
        }
    }
    for (letter, mut to) in &mut letters {
        let Some(place) = name.letters.get(letter.0) else {
            continue;
        };
        let hop = &hops[letter.0];
        let tall = 1. - 0.0022 * hop.up.y.abs().min(40.) * hop.up.y.signum() - hop.flat.x;
        let up = hop.up.x + hop.flat.x * cell.y * 0.3;
        // a shadow lies on the wall: the higher the letter, the further away it falls
        let low = letter.1 * (1. - hop.up.x * 0.05);
        to.set_if_neq(UiTransform {
            translation: Val2::px(0., up + low),
            scale: Vec2::new(2. - tall, tall),
            rotation: Rot2::degrees(place.turn + hop.up.x * 0.12),
        });
    }
}

pub fn close(mut commands: Commands, homes: Query<Entity, With<Home>>) {
    for e in &homes {
        commands.entity(e).despawn();
    }
}

/// The menu steps aside for the settings; when it comes back, Enter works again right away.
pub fn show(
    panel: Res<State<Panel>>,
    mut homes: Query<&mut Visibility, With<Home>>,
    first: Query<Entity, With<First>>,
    mut focus: ResMut<InputFocus>,
) {
    let want = if *panel.get() == Panel::None {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut homes {
        if v.set_if_neq(want)
            && want == Visibility::Inherited
            && let Some(first) = first.iter().next()
        {
            focus.set(first, FocusCause::Navigated);
        }
    }
}
