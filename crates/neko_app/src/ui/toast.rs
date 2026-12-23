//! Short messages above the bar. They leave by themselves.
use super::paper::{Hue, Paint, Slap, page};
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
                bottom: px(112),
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
                    height: px(56),
                    padding: UiRect::horizontal(px(26)),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(px(20)),
                    ..default()
                },
                page(),
                Slap::new(0., 0., false),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn(paint.bold(&toast.0, 22., Hue::Word));
            });
        });
}
