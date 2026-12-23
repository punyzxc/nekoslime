use super::{
    Paint,
    widgets::{First, SOFT, WARM, wide},
};
use crate::{
    Panel,
    game::{Act, Game, Library},
};
use bevy::{input_focus::tab_navigation::TabGroup, prelude::*};

/// Darkens the scene behind a panel and keeps clicks away from it.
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
        BackgroundColor(Color::srgba(0.07, 0.05, 0.11, dark)),
        GlobalZIndex(20),
    )
}

pub fn pause(mut commands: Commands, paint: Res<Paint>) {
    commands
        .spawn(backdrop(Panel::Pause, 0.26))
        .with_children(|p| {
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    padding: UiRect::all(px(26)),
                    width: px(380),
                    ..default()
                },
                paint.panel(),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        margin: UiRect::bottom(px(12)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    p.spawn(paint.text("Пауза", 30., 700, 1.));
                });
                wide(p, &paint, "Продолжить", "Esc", WARM, Act::Back).insert(First);
                wide(p, &paint, "Начать заново", "", SOFT, Act::Restart);
                wide(p, &paint, "Настройки", "", SOFT, Act::Settings);
                wide(p, &paint, "Острова", "", SOFT, Act::Map);
                wide(p, &paint, "В меню", "", SOFT, Act::Home);
            });
        });
}

/// The cats stay in sight: the panel takes the place of the bar.
pub fn win(mut commands: Commands, paint: Res<Paint>, game: Res<Game>, library: Res<Library>) {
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
                bottom: px(30),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
            GlobalZIndex(20),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    padding: UiRect::new(px(30), px(12), px(12), px(12)),
                    ..default()
                },
                paint.panel(),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        margin: UiRect::right(px(22)),
                        align_items: AlignItems::Center,
                        column_gap: px(18),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    paint.stars(p, game.stars(), 34.);
                    p.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(1),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|p| {
                        p.spawn(paint.text("Все котики улеглись", 24., 680, 1.));
                        if !new.is_empty() {
                            p.spawn(paint.text(&new, 18., 540, 0.90));
                        }
                    });
                });
                wide(p, &paint, "Дальше", "Enter", WARM, Act::Play).insert(First);
                wide(p, &paint, "Ещё раз", "", SOFT, Act::Restart);
                wide(p, &paint, "В меню", "", SOFT, Act::Home);
            });
        });
}
