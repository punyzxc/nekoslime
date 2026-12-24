//! The interface: small, at the edges, with the keys written on the buttons.
mod cats;
mod home;
mod hud;
mod map;
mod options;
mod panels;
mod paper;
mod tags;
pub mod toast;
mod widgets;

use crate::{Panel, Screen, hand, sky::Sky, stage::Travel};
use bevy::{input_focus::tab_navigation::TabNavigationPlugin, prelude::*, ui::UiTransform};
use paper::{Hue, Icon, Paint};

/// The sheet of paper over everything: it lies there while the card gets ready and while one place changes to another.
#[derive(Component)]
pub struct Curtain;
/// One of the paws that walk over it.
#[derive(Component)]
pub struct Step(usize);

pub fn plugin(app: &mut App) {
    app.add_plugins(TabNavigationPlugin)
        .add_message::<toast::Toast>()
        .add_observer(widgets::activate)
        .add_observer(options::activate)
        .add_observer(options::slide)
        .init_resource::<options::Tab>()
        .add_systems(OnEnter(Screen::Home), home::open)
        .add_systems(OnExit(Screen::Home), home::close)
        .add_systems(OnEnter(Screen::Map), map::open)
        .add_systems(OnExit(Screen::Map), map::close)
        .add_systems(OnEnter(Screen::Cats), cats::open)
        .add_systems(OnEnter(Screen::Play), hud::open)
        .add_systems(OnExit(Screen::Play), hud::close)
        .add_systems(OnEnter(Panel::Pause), panels::pause)
        .add_systems(OnEnter(Panel::Win), panels::win)
        .add_systems(OnEnter(Panel::Settings), options::open)
        .add_systems(
            Update,
            (
                hud::show,
                hud::dim,
                home::show,
                widgets::focus_first,
                home::live_logo.run_if(resource_exists::<Paint>),
                toast::show,
                (
                    options::steer,
                    options::switch_tab,
                    options::refresh,
                    options::tell,
                    options::judge,
                )
                    .chain()
                    .run_if(in_state(Panel::Settings)),
                widgets::arrows,
                widgets::walk
                    .run_if(in_state(Screen::Cats))
                    .run_if(widgets::not_typing),
                (map::show, map::tell, map::pin, map::name_isles)
                    .chain()
                    .after(crate::view::move_camera)
                    .run_if(in_state(Screen::Map)),
                tags::introduce.run_if(resource_exists::<crate::view::Shots>),
                (
                    cats::write_name,
                    cats::choose,
                    cats::describe,
                    cats::whisper,
                )
                    .chain()
                    .after(hand::keys)
                    .run_if(in_state(Screen::Cats)),
                (
                    widgets::roll_knob,
                    paper::live,
                    paper::slap,
                    paper::slide_in,
                )
                    .chain()
                    .run_if(resource_exists::<Sky>),
                paper::follow_sky.run_if(resource_exists::<Sky>),
            )
                .chain(),
        );
}

/// Higher than the window, so its torn edge is never seen while it covers everything.
const SHEET: f32 = 112.;
const STEPS: usize = 4;

pub fn prepare(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    let paint = Paint::new(&assets, &mut images);
    commands
        .spawn((
            Curtain,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(SHEET),
                top: percent((100. - SHEET) / 2.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(26),
                ..default()
            },
            BackgroundColor(Hue::Paper.now(0.)),
            paper::Skin(Hue::Paper, 1.),
            GlobalZIndex(100),
        ))
        .with_children(|p| {
            p.spawn(paint.dots());
            for i in 0..STEPS {
                p.spawn((
                    Step(i),
                    paint.icon(Icon::Paw, 54., paper::TOMATO),
                    UiTransform::from_rotation(Rot2::degrees(90. + [-12., 12.][i % 2])),
                ));
            }
        });
    commands.insert_resource(home::Lettering::read());
    commands.insert_resource(paint);
}

/// The sheet comes from below, covers the change and leaves upwards. Paws walk over it while the player has to wait.
pub fn veil(
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    travel: Res<Travel>,
    sheet: Single<(&mut Node, &mut Visibility), With<Curtain>>,
    mut steps: Query<(&Step, &mut paper::Ink, &mut Node), Without<Curtain>>,
) {
    let (part, leaves) = if *screen.get() == Screen::Loading {
        (1., false)
    } else {
        (travel.dark(), !travel.busy())
    };
    let (mut node, mut visible) = sheet.into_inner();
    let rest = (100. - SHEET) / 2.;
    let away = (1. - part) * SHEET;
    let top = percent(rest + if leaves { -away } else { away });
    if node.top != top {
        node.top = top;
    }
    visible.set_if_neq(if part > 0. {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if part == 0. {
        return;
    }
    let walk = time.elapsed_secs() * 1.6;
    for (step, mut ink, mut node) in &mut steps {
        let age = (walk - step.0 as f32 / STEPS as f32).rem_euclid(1.);
        ink.1 = ((1. - age) * 1.3).min(1.) * (age * 9.).min(1.) * 0.9;
        let up = px([-14., 14.][step.0 % 2] * 2.);
        if node.top != up {
            node.top = up;
        }
    }
}
