//! Places of the little world and the way between them. Every place is built once and waits hidden until somebody goes there.
use crate::{
    Screen,
    cats::Cats,
    game::{Game, Library},
};
use bevy::prelude::*;

/// The root of everything that belongs to one place.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The evening room of the first screen.
    Room,
    /// The table with the box.
    Table,
    /// The map of the islands.
    Isles,
}

impl Place {
    pub fn of(screen: Screen) -> Option<Self> {
        match screen {
            // everybody is on stage while the card gets its shaders ready
            Screen::Loading => None,
            // the collection looks at the same cushion
            Screen::Home | Screen::Cats => Some(Self::Room),
            Screen::Play => Some(Self::Table),
            Screen::Map => Some(Self::Isles),
        }
    }

    /// The parent for everything in this place.
    pub fn root(self, commands: &mut Commands) -> Entity {
        commands
            .spawn((self, Transform::default(), Visibility::Inherited))
            .id()
    }
}

/// A condition for systems that bring one place to life. While the game is loading, all of them are awake.
pub fn on(place: Place) -> impl Fn(Res<State<Screen>>) -> bool + Clone {
    move |screen| Place::of(*screen.get()).is_none_or(|p| p == place)
}

/// Only the current place is drawn and lit.
pub fn show_place(screen: Res<State<Screen>>, mut roots: Query<(&Place, &mut Visibility)>) {
    let now = Place::of(*screen.get());
    for (place, mut visible) in &mut roots {
        visible.set_if_neq(if now.is_none_or(|n| n == *place) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Going from one place to another: the light goes down, the scene changes, the light comes back.
#[derive(Resource, Default)]
pub struct Travel {
    to: Option<Screen>,
    level: Option<usize>,
    /// 0 = open, 1 = dark.
    dark: f32,
    wait: u8,
    /// Where the player was before.
    pub from: Option<Screen>,
    /// Seconds since somebody wished to go.
    age: f32,
}

const DOWN: f32 = 0.26;
const UP: f32 = 0.55;
/// On the map the camera first dives to the stone of the level.
const DIVE: f32 = 0.42;

impl Travel {
    pub fn go(&mut self, to: Screen) {
        self.to = Some(to);
    }

    /// The same way leads to another level, even from the table to the same table.
    pub fn level(&mut self, level: usize) {
        (self.to, self.level) = (Some(Screen::Play), Some(level));
    }

    /// The first arrival: the curtain is already down.
    pub fn arrive(&mut self) {
        // long enough for the reflections to be ready as well
        (self.dark, self.wait) = (1., 18);
    }

    /// A level is about to open.
    pub fn to_level(&self) -> bool {
        self.level.is_some()
    }

    /// Nobody touches anything while the scene changes.
    pub fn busy(&self) -> bool {
        self.to.is_some()
    }

    pub fn dark(&self) -> f32 {
        self.dark * self.dark * (3. - 2. * self.dark)
    }
}

pub fn travel(
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    mut travel: ResMut<Travel>,
    library: Res<Library>,
    mut game: ResMut<Game>,
    mut cats: ResMut<Cats>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let dt = time.delta_secs().min(0.05);
    if travel.to.is_none() {
        travel.age = 0.;
        if travel.wait > 0 {
            travel.wait -= 1;
        } else if travel.dark > 0. {
            travel.dark = (travel.dark - dt / UP).max(0.);
        }
        return;
    }
    if travel.to == Some(*screen.get()) && travel.level.is_none() {
        travel.to = None;
        return;
    }
    if let Some(to) = travel.to
        && travel.level.is_none()
        && Place::of(to) == Place::of(*screen.get())
    {
        // the same place from another side: only the camera moves
        travel.to = None;
        next.set(to);
        return;
    }
    travel.age += dt;
    if travel.to_level() && *screen.get() == Screen::Map && travel.age < DIVE {
        return;
    }
    travel.dark = (travel.dark + dt / DOWN).min(1.);
    if travel.dark >= 1.
        && let Some(to) = travel.to.take()
    {
        if let Some(level) = travel.level.take() {
            game.enter(&library, level);
            cats.invite(
                &library,
                &library.levels[level],
                &game.spots(&library),
                &mut meshes,
            );
        }
        travel.from = Some(*screen.get());
        next.set(to);
        // two frames for the new place to appear behind the curtain
        travel.wait = 2;
    }
}
