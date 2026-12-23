//! Short messages above the bar. They leave by themselves.
use super::Paint;
use bevy::prelude::*;

#[derive(Message, Clone)]
pub struct Toast(String);

impl Toast {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}

#[derive(Component)]
pub struct Pill(f32);

pub fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    paint: Option<Res<Paint>>,
    mut toasts: MessageReader<Toast>,
    mut pills: Query<(Entity, &mut Pill)>,
) {
    for (e, mut pill) in &mut pills {
        pill.0 -= time.delta_secs();
        if pill.0 <= 0. {
            commands.entity(e).despawn();
        }
    }
    let (Some(paint), Some(toast)) = (paint, toasts.read().last()) else {
        return;
    };
    for (e, _) in &pills {
        commands.entity(e).try_despawn();
    }
    let long = 1.8 + toast.0.chars().count() as f32 * 0.045;
    commands
        .spawn((
            Pill(long),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(100),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
            GlobalZIndex(5),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    height: px(46),
                    padding: UiRect::horizontal(px(20)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                paint.bar(),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn(paint.text(&toast.0, 19., 580, 1.));
            });
        });
}
