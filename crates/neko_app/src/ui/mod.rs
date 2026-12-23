//! The interface: small, at the edges, with the keys written on the buttons.
mod cats;
mod home;
mod hud;
mod map;
mod options;
mod panels;
mod tags;
pub mod toast;
mod widgets;

use crate::{Panel, Screen, hand, scene::Picture, sky::Sky, stage::Travel};
use bevy::{input_focus::tab_navigation::TabNavigationPlugin, prelude::*};
pub use widgets::Paint;

/// The curtain over everything: it is down while the card gets ready and while one place changes to another.
#[derive(Component)]
pub struct Curtain;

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
                home::live_logo.run_if(resource_exists::<Sky>),
                toast::show,
                options::switch_tab.run_if(in_state(Panel::Settings)),
                options::refresh.run_if(in_state(Panel::Settings)),
                widgets::arrows,
                widgets::walk
                    .run_if(in_state(Screen::Map).or_else(in_state(Screen::Cats)))
                    .run_if(widgets::not_typing),
                (map::hang_signs, map::describe)
                    .chain()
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
                widgets::paint_buttons,
                widgets::follow_sky.run_if(resource_exists::<Sky>),
            )
                .chain(),
        );
}

pub fn curtain(commands: &mut Commands) {
    commands.spawn((
        Curtain,
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        BackgroundColor(crate::look::DARK),
        GlobalZIndex(100),
    ));
}

pub fn veil(
    screen: Res<State<Screen>>,
    travel: Res<Travel>,
    sky: Res<Sky>,
    curtain: Single<(&mut BackgroundColor, &mut Visibility), With<Curtain>>,
) {
    let dark = if *screen.get() == Screen::Loading {
        1.
    } else {
        travel.dark()
    };
    let (mut color, mut visible) = curtain.into_inner();
    let hue = crate::look::DARK.mix(&crate::look::BRIGHT, sky.day());
    color.set_if_neq(BackgroundColor(hue.with_alpha(dark)));
    visible.set_if_neq(if dark > 0. {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

pub fn prepare(
    mut commands: Commands,
    assets: Res<AssetServer>,
    picture: Res<Picture>,
    mut glasses: ResMut<Assets<crate::materials::Glass>>,
    mut logos: ResMut<Assets<crate::materials::Logo>>,
) {
    commands.insert_resource(Paint::new(&assets, &picture, &mut glasses, &mut logos));
}
