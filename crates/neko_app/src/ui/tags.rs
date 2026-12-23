//! A small label with the name of the cat under the pointer. It waits a moment, so it never flashes while the mouse passes by.
use super::paper::{Hue, Paint, Slap, shade, sheets};
use crate::{
    Panel, Screen,
    cats::Cats,
    game::{Game, Library},
    hand::Hand,
    room::Pals,
    scene::MainCamera,
    settings::Prefs,
    view::View,
};
use bevy::{prelude::*, ui::BoxShadow};

/// Seconds over a cat before it is introduced.
const PATIENCE: f32 = 0.40;

/// Whose name hangs there.
#[derive(Component, PartialEq, Clone, Copy)]
pub struct NameTag(Screen, usize);

pub fn introduce(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (screen, panel): (Res<State<Screen>>, Res<State<Panel>>),
    (hand, buttons): (Res<Hand>, Res<ButtonInput<MouseButton>>),
    (game, library, prefs): (Res<Game>, Res<Library>, Res<Prefs>),
    (cats, pals, view): (Res<Cats>, Res<Pals>, Res<View>),
    paint: Res<Paint>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut tags: Query<(Entity, &NameTag, &mut Node)>,
    mut waited: Local<(Option<usize>, f32)>,
) {
    let screen = *screen.get();
    let quiet = prefs.hide_names || *panel.get() != Panel::None || game.held.is_some();
    // a cat in the box shows its cells, and a name would hide them
    let speaks = |cat: &usize| match screen {
        Screen::Home => true,
        Screen::Play => game.session.layout()[*cat].is_none(),
        _ => false,
    };
    let cat = hand.hover.filter(|c| !quiet && speaks(c));
    if waited.0 != cat || buttons.pressed(MouseButton::Left) {
        *waited = (cat, 0.);
    }
    waited.1 += time.delta_secs();
    let now = cat
        .filter(|_| waited.1 >= PATIENCE)
        .map(|c| NameTag(screen, c));

    let place = now.and_then(|NameTag(_, cat)| {
        let (at, up) = if screen == Screen::Home {
            // the big cat has a friend on its head, so its name lies at its feet
            let up = [Vec3::new(0., 0.02, 0.86), Vec3::new(0.05, 0.86, 0.)];
            (pals.herd.bodies[cat].nodes[0].p, up[cat])
        } else {
            let top = view.top();
            let up = Vec3::new(0., 1.24 * (1. - top), -0.78 * top);
            (cats.herd.bodies[cat].nodes[0].p, up)
        };
        let (camera, eye) = *camera;
        let at = camera.world_to_ndc(eye, at + up)?;
        Some((percent(50. + 50. * at.x), percent(50. - 50. * at.y)))
    });
    let mut hangs = false;
    for (e, tag, mut node) in &mut tags {
        match place {
            Some((left, top)) if now == Some(*tag) => {
                hangs = true;
                if (node.left, node.top) != (left, top) {
                    (node.left, node.top) = (left, top);
                }
            }
            _ => commands.entity(e).despawn(),
        }
    }
    let (Some(tag), Some((left, top)), false) = (now, place, hangs) else {
        return;
    };
    let name = match screen {
        Screen::Home => game.profile.name_of(&library.cats[pals.who(tag.1)]),
        _ => game.name_of(&library, tag.1),
    };
    // hangs by its middle: the outer node is a point, the pane grows around it
    commands
        .spawn((
            tag,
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
            GlobalZIndex(4),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    height: px(48),
                    flex_shrink: 0.,
                    padding: UiRect::horizontal(px(18)),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(5)),
                    border_radius: BorderRadius::all(px(18)),
                    ..default()
                },
                BoxShadow::new(shade(0.30), px(0), px(5), px(0), px(8)),
                Slap::new(-1.5, 0., false),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                sheets(p, Hue::Paper, 18., 5.);
                p.spawn(paint.bold(name, 22., Hue::Word));
            });
        });
}
