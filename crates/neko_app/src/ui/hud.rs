//! What is on screen while the player lays the cats.
use super::{
    Paint,
    widgets::{Does, Icon, QUIET, SOFT, button},
};
use crate::{
    Panel,
    game::{Act, Game, Library},
};
use bevy::{prelude::*, ui::InteractionDisabled};

#[derive(Component)]
pub struct Hud;
/// The button that has nothing to undo at times.
#[derive(Component)]
pub struct UndoButton;

pub fn open(mut commands: Commands, paint: Res<Paint>, library: Res<Library>, game: Res<Game>) {
    let level = &library.levels[game.level];
    let mates = library.levels.iter().filter(|l| l.world == level.world);
    let place = library.levels[..=game.level]
        .iter()
        .filter(|l| l.world == level.world)
        .count();
    let place = format!("{place} из {}", mates.count());
    let best = game.progress(&library, game.level).stars;
    commands
        .spawn((
            Hud,
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(28),
                    top: px(24),
                    height: px(58),
                    padding: UiRect::new(px(6), px(24), px(6), px(6)),
                    align_items: AlignItems::Center,
                    column_gap: px(14),
                    ..default()
                },
                paint.bar(),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        height: percent(100),
                        padding: UiRect::horizontal(px(11)),
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    button(SOFT, 15.),
                    Does(Act::Pause),
                    Name::new("Пауза"),
                ))
                .with_children(|p| {
                    p.spawn(paint.icon(Icon::Pause, 20.));
                    paint.key(p, "Esc");
                });
                p.spawn(paint.text(&level.name, 21., 670, 1.));
                p.spawn(paint.text(&place, 18., 500, 0.78));
                if best > 0 {
                    paint.stars(p, best, 20.);
                }
            });
            bar(p, &paint);
        });
}

fn bar(parent: &mut ChildSpawnerCommands, paint: &Paint) {
    let items = [
        ("Повернуть", "R", Icon::Turn, Act::Turn),
        ("Отменить", "Z", Icon::Undo, Act::Undo),
        ("Подсказка", "H", Icon::Hint, Act::Hint),
        ("Вид сверху", "Tab", Icon::Top, Act::TopView),
    ];
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(26),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    height: px(58),
                    padding: UiRect::all(px(5)),
                    column_gap: px(3),
                    align_items: AlignItems::Center,
                    ..default()
                },
                paint.bar(),
            ))
            .with_children(|p| {
                for (label, key, icon, act) in items {
                    let mut item = p.spawn((
                        Node {
                            height: percent(100),
                            align_items: AlignItems::Center,
                            column_gap: px(9),
                            padding: UiRect::horizontal(px(17)),
                            ..default()
                        },
                        button(QUIET, 15.),
                        Does(act),
                        Name::new(label),
                    ));
                    if act == Act::Undo {
                        item.insert(UndoButton);
                    }
                    item.with_children(|p| {
                        p.spawn(paint.icon(icon, 22.));
                        p.spawn(paint.text(label, 19., 600, 1.));
                        paint.key(p, key);
                    });
                }
            });
        });
}

pub fn close(mut commands: Commands, huds: Query<Entity, With<Hud>>) {
    for e in &huds {
        commands.entity(e).despawn();
    }
}

/// The bar steps aside for panels.
pub fn show(panel: Res<State<Panel>>, mut huds: Query<&mut Visibility, With<Hud>>) {
    let want = if *panel.get() == Panel::None {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut huds {
        v.set_if_neq(want);
    }
}

pub fn dim(
    mut commands: Commands,
    game: Res<Game>,
    buttons: Query<(Entity, Has<InteractionDisabled>), With<UndoButton>>,
    children: Query<&Children>,
    mut texts: Query<&mut TextColor>,
) {
    let off = !game.session.can_undo();
    for (e, now) in &buttons {
        if now == off {
            continue;
        }
        if off {
            commands.entity(e).insert(InteractionDisabled);
        } else {
            commands.entity(e).remove::<InteractionDisabled>();
        }
        for child in children.iter_descendants(e) {
            if let Ok(mut c) = texts.get_mut(child) {
                c.0.set_alpha(if off { 0.45 } else { 1. });
            }
        }
    }
}
