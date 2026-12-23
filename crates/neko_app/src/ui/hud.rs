//! What is on screen while the player lays the cats: labels that stick out from behind the edges of the window.
use super::{
    paper::{Hue, Icon, Ink, Paint, TOMATO, button, page, printed},
    widgets::{Does, corner, small},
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
    let mates = library.levels_of(&level.world);
    let place = mates.take_while(|l| *l < game.level).count() + 1;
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
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(30),
                top: px(24),
                width: px(68),
                ..default()
            };
            let pause = (Icon::Pause, "Пауза");
            small(p, &paint, pause, node, Hue::Paper, Act::Pause, 0.);
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(120),
                    top: px(0),
                    height: px(76),
                    padding: UiRect::horizontal(px(28)),
                    align_items: AlignItems::Center,
                    column_gap: px(18),
                    border_radius: BorderRadius::bottom(px(24)),
                    ..default()
                },
                page(),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn(paint.bold(&place.to_string(), 38., TOMATO));
                p.spawn(paint.bold(&level.name, 26., Hue::Word));
                paint.paws(p, best, 20., TOMATO, Hue::Word);
            });
            corner(p, &paint);
            bar(p, &paint);
        });
}

fn bar(parent: &mut ChildSpawnerCommands, paint: &Paint) {
    let items = [
        ("Повернуть", "R", Icon::Turn, Act::Turn),
        ("Отменить", "Z", Icon::Undo, Act::Undo),
        ("Подсказка", "H", Icon::Hint, Act::Hint),
        ("Сверху", "Tab", Icon::Top, Act::TopView),
    ];
    parent
        .spawn((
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
                    height: px(72),
                    padding: UiRect::axes(px(14), px(9)),
                    column_gap: px(4),
                    align_items: AlignItems::Stretch,
                    border_radius: BorderRadius::top(px(26)),
                    ..default()
                },
                page(),
            ))
            .with_children(|p| {
                for (label, key, icon, act) in items {
                    let node = Node {
                        align_items: AlignItems::Center,
                        column_gap: px(11),
                        padding: UiRect::horizontal(px(16)),
                        ..default()
                    };
                    let mut item = button(p, node, printed(18.), label, 0., |p| {
                        p.spawn(paint.icon(icon, 28., Hue::Word));
                        p.spawn(paint.bold(label, 23., Hue::Word));
                        paint.key(p, key);
                    });
                    item.insert(Does(act));
                    if act == Act::Undo {
                        item.insert(UndoButton);
                    }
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
    mut words: Query<&mut Ink>,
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
            if let Ok(mut ink) = words.get_mut(child) {
                ink.1 = if off { 0.38 } else { 1. };
            }
        }
    }
}
