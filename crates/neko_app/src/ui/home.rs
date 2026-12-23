//! The first screen: the living name and one card of glass with the menu, made for the mouse and for the arrow keys.
use super::{
    Paint,
    widgets::{Does, First, Icon, QUIET, button},
};
use crate::{
    Panel,
    game::{Act, Game, Library},
    hand::Mouse,
    materials::Logo,
    sky::Sky,
};
use bevy::{
    input_focus::{FocusCause, InputFocus, tab_navigation::TabGroup},
    prelude::*,
    ui::{ComputedNode, UiGlobalTransform},
    window::PrimaryWindow,
};

#[derive(Component)]
pub struct Home;
#[derive(Component)]
pub struct LogoPlace;

pub const EDGE: f32 = 5.4;
const CARD: f32 = 430.;

pub fn open(mut commands: Commands, paint: Res<Paint>, game: Res<Game>, library: Res<Library>) {
    let going_on = game.started() && !game.session.is_solved();
    let play = if going_on {
        "Продолжить"
    } else {
        "Играть"
    };
    let level = &library.levels[game.upcoming(&library)].name;
    let all = library.cats.len();
    let met = (0..all).filter(|c| game.profile.knows(&library, *c));
    let met = format!("{} из {all}", met.count());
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
            brand(p, &paint);
            corner(p, &paint);
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(EDGE),
                    top: percent(11.),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn((
                    LogoPlace,
                    Node {
                        width: px(740),
                        height: px(270),
                        // the picture has soft edges around the letters
                        margin: UiRect::new(px(-34), px(0), px(0), px(4)),
                        ..default()
                    },
                    paint.logo(),
                    Pickable::IGNORE,
                ));
                card(p, &paint, play, level, &met);
            });
        });
}

fn card(p: &mut ChildSpawnerCommands, paint: &Paint, play: &str, level: &str, met: &str) {
    p.spawn((
        Node {
            width: px(CARD),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        paint.bar(),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                margin: UiRect::new(px(14), px(14), px(6), px(12)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn(paint.text("Уютный пазл с котиками-слаймами", 20., 560, 0.95));
        });
        p.spawn((
            Node {
                width: percent(100),
                margin: UiRect::bottom(px(4)),
                ..default()
            },
            paint.pill(),
        ))
        .with_children(|p| {
            line(p, paint, Icon::Go, (play, 24.), level, Act::Play, true);
        });
        let rows = [
            (Icon::Island, "Острова", "", Act::Map),
            (Icon::Cat, "Котики", met, Act::Cats),
            (Icon::Gear, "Настройки", "", Act::Settings),
            (Icon::Door, "Выйти", "", Act::Quit),
        ];
        for (icon, label, note, act) in rows {
            line(p, paint, icon, (label, 21.), note, act, false);
        }
        p.spawn((
            Node {
                margin: UiRect::new(px(14), px(14), px(10), px(4)),
                align_items: AlignItems::Center,
                column_gap: px(9),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            paint.key(p, "↑ ↓");
            p.spawn(paint.text("выбрать", 17., 500, 0.80));
            p.spawn(Node {
                width: px(8),
                ..default()
            });
            paint.key(p, "Enter");
            p.spawn(paint.text("открыть", 17., 500, 0.80));
        });
    });
}

fn line(
    p: &mut ChildSpawnerCommands,
    paint: &Paint,
    icon: Icon,
    (label, size): (&str, f32),
    note: &str,
    act: Act,
    first: bool,
) {
    let mut line = p.spawn((
        Node {
            height: px(if first { 62. } else { 50. }),
            width: percent(100),
            padding: UiRect::horizontal(px(18)),
            align_items: AlignItems::Center,
            column_gap: px(16),
            ..default()
        },
        button(QUIET, if first { 27. } else { 16. }),
        Does(act),
        Name::new(label.to_owned()),
    ));
    if first {
        line.insert(First);
    }
    line.with_children(|p| {
        p.spawn(paint.icon(icon, 24.));
        p.spawn(paint.text(label, size, 650, 1.));
        p.spawn((
            Node {
                flex_grow: 1.,
                ..default()
            },
            Pickable::IGNORE,
        ));
        if !note.is_empty() {
            p.spawn(paint.text(note, 18., 560, 0.88));
        }
    });
}

fn brand(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(EDGE),
            top: px(28),
            height: px(48),
            padding: UiRect::horizontal(px(18)),
            align_items: AlignItems::Center,
            column_gap: px(11),
            ..default()
        },
        paint.small(),
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn(paint.icon(Icon::Petals, 26.));
        p.spawn(paint.text("Caliginous", 19., 680, 1.));
        p.spawn(paint.text("Mini Game", 19., 480, 0.85));
    });
}

/// Day and night in the upper right corner.
pub fn corner(p: &mut ChildSpawnerCommands, paint: &Paint) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(30),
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
                padding: UiRect::horizontal(px(16)),
                align_items: AlignItems::Center,
                column_gap: px(11),
                ..default()
            },
            button(QUIET, 16.),
            Does(Act::Daytime),
            Name::new("День и ночь"),
        ))
        .with_children(|p| {
            p.spawn(paint.icon(Icon::Moon, 22.));
            p.spawn(paint.icon(Icon::Sun, 22.));
            paint.key(p, "N");
        });
    });
}

/// The letters breathe, and they give way under the pointer.
pub fn live_logo(
    time: Res<Time>,
    sky: Res<Sky>,
    mouse: Res<Mouse>,
    window: Single<&Window, With<PrimaryWindow>>,
    place: Query<(&ComputedNode, &UiGlobalTransform, &MaterialNode<Logo>), With<LogoPlace>>,
    mut logos: ResMut<Assets<Logo>>,
) {
    let Ok((node, at, material)) = place.single() else {
        return;
    };
    let Some(mut logo) = logos.get_mut(&material.0) else {
        return;
    };
    let inside = mouse.0.and_then(|m| {
        let p = (m * window.scale_factor() - at.translation) / node.size() + 0.5;
        // only the letters themselves are soft
        (p.cmpge(Vec2::new(0., 0.36)).all() && p.cmple(Vec2::new(1., 0.82)).all()).then_some(p)
    });
    let look = &mut logo.look;
    look.now = Vec4::new(time.elapsed_secs(), sky.day(), 0., 0.);
    let press = f32::from(u8::from(inside.is_some()));
    if let Some(p) = inside {
        let follow = if look.hand.z < 0.05 { 1. } else { 0.25 };
        look.hand.x += (p.x - look.hand.x) * follow;
    }
    look.hand.z += (press - look.hand.z) * (time.delta_secs() * 9.).min(1.);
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
