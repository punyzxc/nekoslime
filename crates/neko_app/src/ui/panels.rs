//! Pages that lie over a place: the pause and the end of a level.
use super::{
    paper::{CUSTARD, Hue, Paint, Slap, TOMATO, cat_sticker, column, page, shade, sheets},
    widgets::{First, wide},
};
use crate::{
    Panel,
    collection::Gallery,
    game::{Act, Game, Library},
    materials::Stuck,
};
use bevy::{input_focus::tab_navigation::TabGroup, prelude::*, ui::BoxShadow};

/// Darkens the scene behind a page a little and keeps clicks away from it.
pub fn backdrop(panel: Panel, dark: f32) -> impl Bundle {
    (
        DespawnOnExit(panel),
        TabGroup::modal(),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(shade(dark)),
        GlobalZIndex(20),
    )
}

pub fn pause(mut commands: Commands, paint: Res<Paint>) {
    commands
        .spawn(backdrop(Panel::Pause, 0.30))
        .with_children(|p| {
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    padding: UiRect::new(px(34), px(34), px(28), px(34)),
                    width: px(440),
                    border_radius: BorderRadius::all(px(36)),
                    ..default()
                },
                page(),
                Slap::new(0., 0., false),
            ))
            .with_children(|p| {
                p.spawn(paint.dots());
                p.spawn((
                    Node {
                        margin: UiRect::bottom(px(8)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    p.spawn(paint.bold("Пауза", 44., Hue::Word));
                });
                let go_on = ("Продолжить", "Esc");
                wide(p, &paint, go_on, TOMATO, Act::Back, 0.06).insert(First);
                let others = [
                    ("Начать заново", Act::Restart),
                    ("Настройки", Act::Settings),
                    ("Острова", Act::Map),
                    ("В меню", Act::Home),
                ];
                for (i, (label, act)) in others.into_iter().enumerate() {
                    let wait = 0.10 + i as f32 * 0.04;
                    wide(p, &paint, (label, ""), Hue::Deep, act, wait);
                }
            });
        });
}

/// The cats stay in sight: a round sticker is slapped beside the box, and a page takes the place of the bar.
pub fn win(
    mut commands: Commands,
    paint: Res<Paint>,
    game: Res<Game>,
    library: Res<Library>,
    gallery: Res<Gallery>,
    mut stuck: ResMut<Assets<Stuck>>,
) {
    let new = match game.newcomers[..] {
        [] => String::new(),
        [cat] => format!("Новый котик: {}", game.profile.name_of(&library.cats[cat])),
        [a, b] => format!(
            "Новые котики: {} и {}",
            game.profile.name_of(&library.cats[a]),
            game.profile.name_of(&library.cats[b])
        ),
        _ => format!("Новых котиков: {}", game.newcomers.len()),
    };
    commands
        .spawn((
            DespawnOnExit(Panel::Win),
            TabGroup::modal(),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::End,
                ..default()
            },
            Pickable::IGNORE,
            GlobalZIndex(20),
        ))
        .with_children(|p| {
            badge(p, &paint, game.stars());
            p.spawn((
                Node {
                    height: px(108),
                    align_items: AlignItems::Center,
                    column_gap: px(20),
                    padding: UiRect::horizontal(px(32)),
                    border_radius: BorderRadius::top(px(34)),
                    ..default()
                },
                page(),
            ))
            .with_children(|p| {
                p.spawn(column(2.)).with_children(|p| {
                    p.spawn(paint.bold("Все котики улеглись", 28., Hue::Word));
                    if !new.is_empty() {
                        p.spawn(paint.text(&new, 21., Hue::Soft));
                    }
                });
                for (i, cat) in game.newcomers.iter().take(3).enumerate() {
                    let tilt = [-4., 3., -2.][i];
                    p.spawn((
                        cat_sticker(&gallery, &mut stuck, *cat, 100.),
                        Slap::new(tilt, 0.55 + 0.22 * i as f32, true),
                    ));
                }
                wide(p, &paint, ("Дальше", "Enter"), TOMATO, Act::Play, 0.15).insert(First);
                wide(p, &paint, ("Ещё раз", ""), Hue::Deep, Act::Restart, 0.20);
                wide(p, &paint, ("Острова", ""), Hue::Deep, Act::Map, 0.25);
            });
        });
}

/// «Отлично!»: how the evening went.
fn badge(p: &mut ChildSpawnerCommands, paint: &Paint, paws: u8) {
    const WIDE: f32 = 320.;
    let round = BorderRadius::MAX;
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: percent(6.5),
            top: percent(42.),
            width: px(WIDE),
            height: px(WIDE),
            border: UiRect::all(px(14)),
            border_radius: round,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(14),
            ..default()
        },
        BoxShadow::new(shade(0.34), px(0), px(9), px(0), px(12)),
        Slap::new(-6., 0.25, true),
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        sheets(p, TOMATO, WIDE / 2., 14.);
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(10),
                top: px(10),
                right: px(10),
                bottom: px(10),
                ..default()
            },
            ImageNode {
                image: paint.ring.clone(),
                color: Hue::Cut.now(1.),
                ..default()
            },
            Pickable::IGNORE,
        ));
        p.spawn(paint.bold("Отлично!", 47., TOMATO.ink()));
        paint.paws(p, paws, 48., CUSTARD, Hue::Is("4A2F2B"));
    });
}
