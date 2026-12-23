//! The map as a place to look around in: the whole world, one island, one stone on its way.
//!
//! Here is what the player looks at, how the camera gets there, and what the mouse and the keys do on the map.
//! A new island needs nothing here: it comes from `assets/places/isles.json`, its model and `assets/content/world.json`.
use crate::{
    Panel,
    game::{Act, Game, Library},
    hand::Pointer,
    isles::Raised,
    place::{Boxes, Float, Marks, PlaceFile, Shot},
    scene::MainCamera,
    sound::Sound,
    stage::Travel,
};
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    window::PrimaryWindow,
};

/// An island as the player knows it.
pub struct Isle {
    pub id: String,
    /// The lowest and the highest corner of everything on it.
    pub low: Vec3,
    pub high: Vec3,
    /// How it floats.
    pub float: Float,
    /// Its number among the things that float.
    pub island: usize,
    shot: Shot,
    /// Levels of the game along its way.
    pub levels: Vec<usize>,
    /// A stone for every level, and the seat behind it.
    pub stops: Vec<Vec3>,
    pub seats: Vec<Vec3>,
}

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Over {
    Isle(usize),
    /// A level on the island where the player is.
    Stop(usize),
}

/// The camera as numbers that move without jerks.
#[derive(Clone, Copy)]
struct Rig {
    now: [f32; N],
    speed: [f32; N],
}

/// x, y, z of what it looks at; yaw; pitch; logarithms of the distance and of the lens; aperture.
const N: usize = 8;
const YAW: usize = 3;
const PITCH: usize = 4;
const FAR: usize = 5;

fn numbers(shot: &Shot) -> [f32; N] {
    let [x, y, z] = shot.at;
    let (far, lens) = (shot.distance.ln(), shot.lens.ln());
    [x, y, z, shot.yaw, shot.pitch, far, lens, shot.aperture]
}

impl Rig {
    fn still(now: [f32; N]) -> Self {
        Self {
            now,
            speed: [0.; N],
        }
    }

    /// Goes to its goal as fast as it can without swinging past it. Exact for any length of a frame.
    fn follow(&mut self, goal: &[f32; N], pace: f32, dt: f32) {
        let fade = (-pace * dt).exp();
        for ((x, v), goal) in self.now.iter_mut().zip(&mut self.speed).zip(goal) {
            let away = *x - goal;
            let push = (*v + pace * away) * dt;
            *v = (*v - pace * push) * fade;
            *x = goal + (away + push) * fade;
        }
    }

    fn at(&self) -> Vec3 {
        Vec3::new(self.now[0], self.now[1], self.now[2])
    }
}

/// The mouse button is down over the map.
struct Press {
    from: Vec2,
    last: Vec2,
    /// It has moved far enough to be a turn and not a click.
    turns: bool,
    over: Option<Over>,
}

#[derive(Resource)]
pub struct Atlas {
    /// In the order of the chapters.
    pub isles: Vec<Isle>,
    world: Shot,
    /// The island where the player is, or nobody's: then the whole world is seen.
    pub at: Option<usize>,
    /// The island chosen in the world.
    pub near: usize,
    /// The chosen stone of the island.
    pub stop: usize,
    pub over: Option<Over>,
    /// How far the player has turned the picture, radians: to the side and down.
    orbit: Vec2,
    spin: Vec2,
    /// The picture turns back by itself.
    back: bool,
    /// How close the player looks, a logarithm.
    zoom: f32,
    press: Option<Press>,
    /// Where the mouse was in the last frame.
    hand: Option<Vec2>,
    /// The first follows the wish, the second follows the first: the way begins and ends softly.
    lead: Rig,
    rig: Rig,
    bank: f32,
    time: f32,
}

/// The pointer must travel this far before a click becomes a turn.
const TRAVEL: f32 = 6.;
/// Radians for a pull over the whole height of the window.
const PULL: f32 = 2.1;
/// How far the picture can be turned: to both sides, up, down.
const ROUND: [[f32; 3]; 2] = [[0.42, 0.12, 0.20], [0.80, 0.15, 0.38]];
/// How much farther it gives way under the hand.
const GIVE: f32 = 0.16;
/// The closest and the farthest look at an island.
const ZOOM: (f32, f32) = (-0.78, 0.10);
/// How much one click of the wheel is.
const NOTCH: f32 = 0.13;
/// The bank of a turn, radians.
const BANK: f32 = 0.075;

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

impl Atlas {
    pub fn new(file: &PlaceFile, things: &Boxes, marks: &Marks, library: &Library) -> Self {
        let points = |start: String| -> Vec<Vec3> {
            let all = marks.iter().filter(|(name, _)| name.starts_with(&start));
            all.map(|(_, at)| *at).collect()
        };
        let isles: Vec<_> = library
            .chapters
            .iter()
            .filter_map(|chapter| {
                let start = format!("{}_", chapter.id);
                let parts = things.iter().filter(|(name, _)| name.starts_with(&start));
                let (low, high) = parts
                    .map(|(_, reach)| *reach)
                    .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))?;
                let shot = file.shots.get(&chapter.id).copied().unwrap_or(Shot {
                    at: ((low + high) / 2.).to_array(),
                    ..file.camera
                });
                let stops = points(format!("{start}stop_"));
                let levels = library.levels_of(&chapter.id).take(stops.len());
                Some(Isle {
                    low,
                    high,
                    float: file.float(&start, Vec3::ZERO),
                    island: file.float.keys().position(|k| *k == start)?,
                    shot,
                    levels: levels.collect(),
                    seats: points(format!("{start}seat_")),
                    stops,
                    id: chapter.id.clone(),
                })
            })
            .collect();
        let rig = Rig::still(numbers(&file.camera));
        Self {
            isles,
            world: file.camera,
            at: None,
            near: 0,
            stop: 0,
            over: None,
            orbit: Vec2::ZERO,
            spin: Vec2::ZERO,
            back: false,
            zoom: 0.,
            press: None,
            hand: None,
            lead: rig,
            rig,
            bank: 0.,
            time: 0.,
        }
    }

    /// The island where the player is.
    pub fn isle(&self) -> Option<&Isle> {
        self.at.and_then(|i| self.isles.get(i))
    }

    /// The level under the chosen stone.
    pub fn level(&self) -> Option<usize> {
        self.isle()?.levels.get(self.stop).copied()
    }

    /// Does anybody live on this island already? A closed one looks asleep.
    pub fn awake(&self, isle: usize, open: impl Fn(usize) -> bool) -> bool {
        self.isles[isle].levels.first().is_some_and(|l| open(*l))
    }

    /// The camera has almost come where it was going.
    pub fn arrived(&self) -> bool {
        let goal = self.goal();
        let far = self.rig.at().distance(Vec3::new(goal[0], goal[1], goal[2]));
        far < 1.1 && (self.rig.now[FAR] - goal[FAR]).abs() < 0.22
    }

    pub fn turning(&self) -> bool {
        self.press.as_ref().is_some_and(|p| p.turns)
    }

    pub fn bank(&self) -> f32 {
        self.bank
    }

    /// Where the camera would like to be.
    fn goal(&self) -> [f32; N] {
        let Some(isle) = self.isle() else {
            return numbers(&self.world);
        };
        let mut goal = numbers(&isle.shot);
        if !isle.levels.is_empty()
            && let Some(stop) = isle.stops.get(self.stop)
        {
            // the closer the look, the more it belongs to the chosen stone
            let close = smooth(self.zoom / ZOOM.0);
            let part = 0.12 + 0.80 * close;
            for (x, to) in goal.iter_mut().zip(stop.to_array()) {
                *x += (to - *x) * part;
            }
        }
        goal[FAR] += self.zoom;
        goal
    }

    pub fn shot(&self) -> Shot {
        let v = &self.rig.now;
        let t = self.time;
        // nobody holds a camera perfectly still
        let sway = Vec2::new(1.3 * (t * 0.13).sin(), 0.5 * (t * 0.19 + 1.).sin());
        let model = self.isle().map_or(&self.world, |i| &i.shot);
        Shot {
            at: self.rig.at().to_array(),
            yaw: v[YAW] + self.orbit.x.to_degrees() + sway.x,
            pitch: (v[PITCH] + self.orbit.y.to_degrees() + sway.y).clamp(3., 62.),
            lens: v[6].exp(),
            distance: v[FAR].exp(),
            aperture: v[7],
            ..*model
        }
    }

    /// Somebody comes to the map: the chosen level is the one that waits. `near`: from the table, so the way begins at its stone.
    pub fn arrive(&mut self, level: usize, near: bool) {
        let place = self.isles.iter().enumerate().find_map(|(i, isle)| {
            let stop = isle.levels.iter().position(|l| *l == level)?;
            Some((i, stop))
        });
        let (isle, stop) = place.unwrap_or((0, 0));
        (self.at, self.near, self.stop) = (Some(isle), isle, stop);
        (self.orbit, self.spin, self.zoom) = (Vec2::ZERO, Vec2::ZERO, 0.);
        (self.back, self.press, self.over, self.bank) = (false, None, None, 0.);
        let mut from = if near {
            self.zoom = ZOOM.0;
            let goal = self.goal();
            self.zoom = 0.;
            goal
        } else {
            // from high above the clouds
            let mut from = numbers(&self.world);
            from[YAW] += 24.;
            from[PITCH] += 9.;
            from[FAR] += 0.10;
            from
        };
        if near {
            from[FAR] -= 0.25;
        }
        (self.lead, self.rig) = (Rig::still(from), Rig::still(from));
    }

    pub fn fly(&mut self, to: usize) {
        if to >= self.isles.len() || self.at == Some(to) {
            return;
        }
        (self.at, self.near, self.zoom, self.back) = (Some(to), to, 0., true);
    }

    /// Up to where the whole world is seen; false if the player is there already.
    pub fn leave(&mut self) -> bool {
        self.zoom = 0.;
        self.back = true;
        self.at.take().is_some()
    }

    /// The camera goes on for one frame. `dives`: down to the chosen stone, the table is waiting there.
    fn advance(&mut self, dives: bool, dt: f32) {
        self.time += dt;
        let mut goal = self.goal();
        let mut pace = (4.4, 6.2);
        if dives && let Some(stop) = self.isle().and_then(|i| i.stops.get(self.stop)) {
            goal[..3].copy_from_slice(&(*stop + Vec3::Y * 0.12).to_array());
            goal[FAR] = 1.5f32.ln();
            pace = (7.5, 10.);
        }
        // a long way goes in an arc: up at first, down at the end
        let left = self
            .lead
            .at()
            .distance(Vec3::new(goal[0], goal[1], goal[2]));
        goal[FAR] += 0.050 * left.min(9.);
        self.lead.follow(&goal, pace.0, dt);
        self.rig.follow(&self.lead.now, pace.1, dt);

        // leans into the way like a bird
        let turn = (self.rig.now[YAW] + self.orbit.x.to_degrees()).to_radians();
        let right = Quat::from_rotation_y(turn) * Vec3::X;
        let speed = Vec3::new(self.rig.speed[0], self.rig.speed[1], self.rig.speed[2]);
        let across = speed.dot(right) / self.rig.now[FAR].exp();
        let bank = (-0.20 * across).clamp(-BANK, BANK);
        self.bank += (bank - self.bank) * (1. - (-6. * dt).exp());

        let [side, up, down] = ROUND[usize::from(self.at.is_some())];
        let (low, high) = (Vec2::new(-side, -up), Vec2::new(side, down));
        let held = self.orbit.clamp(low, high);
        if !self.turning() {
            // it goes on by itself for a while, and comes back softly if it was pulled too far
            self.orbit += self.spin * dt;
            self.spin *= (-3.4 * dt).exp();
            let out = self.orbit - held;
            if out != Vec2::ZERO {
                self.orbit -= out * (1. - (-9. * dt).exp());
                self.spin *= (-14. * dt).exp();
            }
            if self.back {
                self.spin = Vec2::ZERO;
                self.orbit *= (-2.4 * dt).exp();
                self.back = self.orbit.length() > 0.002;
            }
        }
    }

    /// The player pulls the picture by `by` parts of the height of the window.
    fn pull(&mut self, by: Vec2, dt: f32) {
        let [side, up, down] = ROUND[usize::from(self.at.is_some())];
        let held = self
            .orbit
            .clamp(Vec2::new(-side, -up), Vec2::new(side, down));
        // farther than it goes it only gives way a little
        let out = (self.orbit - held).abs();
        let soft = (Vec2::ONE - out / GIVE).max(Vec2::ZERO);
        let wish = Vec2::new(-by.x, by.y) * PULL;
        // back it goes as easily as ever
        let back = wish * (self.orbit - held);
        let turn = wish * Vec2::select(back.cmplt(Vec2::ZERO), Vec2::ONE, soft);
        self.orbit += turn;
        self.back = false;
        let speed = turn / dt.max(0.001);
        self.spin = self
            .spin
            .lerp(speed, 1. - (-18. * dt).exp())
            .clamp_length_max(2.4);
    }

    /// The next open level in this direction.
    fn step(&self, by: i8, open: impl Fn(usize) -> bool) -> Option<usize> {
        let isle = self.isle()?;
        let mut stop = self.stop;
        loop {
            stop = stop.checked_add_signed(isize::from(by))?;
            if open(*isle.levels.get(stop)?) {
                return Some(stop);
            }
        }
    }
}

/// Carries out what is asked for on the map.
pub fn obey(
    mut acts: MessageReader<Act>,
    library: Res<Library>,
    game: Res<Game>,
    mut atlas: ResMut<Atlas>,
    mut sounds: MessageWriter<Sound>,
) {
    for act in acts.read() {
        let atlas = &mut *atlas;
        let open = |level: usize| game.is_open(&library, level);
        // the first level that waits, or simply the first one
        let waits = |isle: &Isle| {
            let mut all = isle.levels.iter();
            let next = all.position(|l| open(*l) && !game.progress(&library, *l).solved);
            next.unwrap_or(0)
        };
        match *act {
            Act::Fly(isle) if atlas.at != Some(usize::from(isle)) => {
                atlas.fly(usize::from(isle));
                atlas.stop = atlas.isle().map_or(0, waits);
                sounds.write(Sound::Lift);
            }
            Act::World if atlas.leave() => {
                sounds.write(Sound::Lift);
            }
            Act::Stop(stop) => {
                let stop = usize::from(stop);
                let level = atlas.isle().and_then(|i| i.levels.get(stop));
                if level.is_some_and(|l| open(*l)) {
                    atlas.stop = stop;
                }
            }
            Act::Step(by) if atlas.at.is_none_or(|i| !atlas.awake(i, open)) => {
                // from island to island, round and round
                let all = atlas.isles.len() as isize;
                let next = (atlas.near as isize + isize::from(by)).rem_euclid(all) as usize;
                if atlas.at.is_some() {
                    atlas.fly(next);
                    atlas.stop = atlas.isle().map_or(0, waits);
                    sounds.write(Sound::Lift);
                } else {
                    atlas.near = next;
                }
            }
            Act::Step(by) => match atlas.step(by, open) {
                Some(stop) => atlas.stop = stop,
                None => {
                    sounds.write(Sound::Press);
                }
            },
            _ => {}
        }
    }
}

/// The keys of the map become acts.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    panel: Res<State<Panel>>,
    travel: Res<Travel>,
    atlas: Res<Atlas>,
    mut acts: MessageWriter<Act>,
) {
    if *panel.get() != Panel::None || travel.busy() {
        return;
    }
    let pressed = |all: &[KeyCode]| all.iter().any(|k| keys.just_pressed(*k));
    if pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]) {
        acts.write(Act::Step(-1));
    }
    if pressed(&[KeyCode::ArrowRight, KeyCode::KeyD]) {
        acts.write(Act::Step(1));
    }
    if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
        acts.write(if atlas.at.is_some() {
            Act::World
        } else {
            Act::Step(1)
        });
    }
    if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) && atlas.at.is_none() {
        acts.write(Act::Fly(atlas.near as u8));
    }
    if pressed(&[KeyCode::Digit0, KeyCode::Numpad0]) {
        acts.write(Act::World);
    }
    let digits = [
        [KeyCode::Digit1, KeyCode::Numpad1],
        [KeyCode::Digit2, KeyCode::Numpad2],
        [KeyCode::Digit3, KeyCode::Numpad3],
        [KeyCode::Digit4, KeyCode::Numpad4],
        [KeyCode::Digit5, KeyCode::Numpad5],
        [KeyCode::Digit6, KeyCode::Numpad6],
    ];
    for (i, digit) in digits.iter().enumerate().take(atlas.isles.len()) {
        if pressed(digit) {
            acts.write(Act::Fly(i as u8));
        }
    }
}

/// How the points of the scene lie on the screen: -1..1, up is up.
pub struct Eye<'a>(pub &'a Camera, pub GlobalTransform);

impl Eye<'_> {
    pub fn see(&self, at: Vec3) -> Option<Vec2> {
        let p = self.0.world_to_ndc(&self.1, at)?;
        (p.z > 0. && p.z < 1.).then(|| p.truncate())
    }

    /// The middle and the half size of a box.
    fn spot(&self, low: Vec3, high: Vec3) -> Option<(Vec2, Vec2)> {
        let (mut a, mut b) = (Vec2::MAX, Vec2::MIN);
        for i in 0..8 {
            let pick = |bit: usize| (i >> bit & 1) as f32;
            let part = Vec3::new(pick(0), pick(1), pick(2));
            let corner = self.see(low + (high - low) * part)?;
            (a, b) = (a.min(corner), b.max(corner));
        }
        Some(((a + b) / 2., (b - a) / 2.))
    }
}

/// How far from a stone or its seat a click still counts, in the scene.
const REACH: f32 = 0.24;

impl Atlas {
    /// What is under the pointer.
    fn find(&self, hand: Vec2, eye: &Eye, wide: f32) -> Option<Over> {
        if let Some(isle) = self.isle().filter(|_| self.arrived()) {
            let square = Vec2::new(wide, 1.);
            let right = eye.1.right() * REACH;
            let near = |stop: &usize| {
                let foot = eye.see(isle.stops[*stop])?;
                let head = eye.see(isle.seats.get(*stop)? + Vec3::Y * 0.12)?;
                let edge = eye.see(isle.stops[*stop] + right)?;
                let reach = ((edge - foot) * square).length();
                let (a, b, p) = (foot * square, head * square, hand * square);
                let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0., 1.);
                Some(a.lerp(b, along).distance(p) / reach).filter(|far| *far < 1.)
            };
            let all = (0..isle.levels.len()).filter_map(|i| Some((i, near(&i)?)));
            if let Some((stop, _)) = all.min_by(|a, b| a.1.total_cmp(&b.1)) {
                return Some(Over::Stop(stop));
            }
        }
        // where two islands overlap, the one whose middle is closer is meant
        let away = |isle: &Isle| {
            let (middle, half) = eye.spot(isle.low, isle.high)?;
            let far = ((hand - middle) / half).abs().max_element();
            (far < 1.).then_some(far)
        };
        let all = self.isles.iter().enumerate();
        all.filter_map(|(i, isle)| Some((i, away(isle)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| Over::Isle(i))
    }
}

/// The mouse on the map: a pull turns the picture, the wheel comes closer, a click chooses.
pub fn touch(
    time: Res<Time<Real>>,
    pointer: Pointer,
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<crate::hand::Mouse>,
    buttons: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    (panel, travel): (Res<State<Panel>>, Res<Travel>),
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    (library, game): (Res<Library>, Res<Game>),
    mut atlas: ResMut<Atlas>,
    mut raised: ResMut<Raised>,
    mut acts: MessageWriter<Act>,
) {
    let atlas = &mut *atlas;
    let free = *panel.get() == Panel::None && !travel.busy();
    if !free {
        (atlas.press, atlas.over, raised.who) = (None, None, None);
        return;
    }
    let clear = !pointer.over_interface();
    let size = window.size().max(Vec2::ONE);
    let eye = Eye(camera.0, *camera.1);
    atlas.over = pointer
        .ndc()
        .filter(|_| clear || atlas.press.is_some())
        .and_then(|hand| atlas.find(hand, &eye, size.x / size.y))
        // a closed level does not promise anything
        .filter(|over| match over {
            Over::Stop(stop) => {
                let level = atlas.isle().and_then(|i| i.levels.get(*stop));
                level.is_some_and(|l| game.is_open(&library, *l))
            }
            Over::Isle(_) => true,
        });
    // a mouse that lies still does not argue with the arrow keys
    let moved = mouse.0 != atlas.hand;
    atlas.hand = mouse.0;
    if let (None, Some(Over::Isle(i)), true) = (atlas.at, atlas.over, moved) {
        atlas.near = i;
    }
    // the island where the player stands does not jump under their feet
    let who = match atlas.over {
        _ if atlas.at.is_none() => Some(atlas.near),
        Some(Over::Isle(i)) if atlas.at != Some(i) => Some(i),
        _ => None,
    };
    raised.who = who.map(|i| atlas.isles[i].island);

    let down = [MouseButton::Left, MouseButton::Right];
    if clear
        && buttons.any_just_pressed(down)
        && let Some(at) = mouse.0
    {
        atlas.press = Some(Press {
            from: at,
            last: at,
            turns: false,
            over: atlas.over,
        });
        atlas.spin = Vec2::ZERO;
    }
    if let Some(mut press) = atlas.press.take() {
        let at = mouse.0.unwrap_or(press.last);
        press.turns |= at.distance(press.from) > TRAVEL;
        if buttons.any_pressed(down) {
            if press.turns {
                atlas.pull((at - press.last) / size.y, time.delta_secs());
            }
            press.last = at;
            atlas.press = Some(press);
        } else if !press.turns && press.over == atlas.over {
            match press.over {
                Some(Over::Isle(i)) => {
                    raised.push(atlas.isles[i].island);
                    acts.write(Act::Fly(i as u8));
                }
                Some(Over::Stop(stop)) => {
                    let level = atlas.isles[atlas.near].levels[stop];
                    if atlas.stop == stop {
                        acts.write(Act::Level(level as u8));
                    } else {
                        acts.write(Act::Stop(stop as u8));
                    }
                }
                None => {}
            }
        }
    }

    if clear && wheel.delta.y != 0. {
        let notches = match wheel.unit {
            MouseScrollUnit::Line => wheel.delta.y,
            MouseScrollUnit::Pixel => wheel.delta.y / 100.,
        };
        if atlas.at.is_none() {
            if notches > 0. {
                acts.write(Act::Fly(atlas.near as u8));
            }
        } else if notches < 0. && atlas.zoom >= ZOOM.1 {
            acts.write(Act::World);
        } else {
            atlas.zoom = (atlas.zoom - notches * NOTCH).clamp(ZOOM.0, ZOOM.1);
        }
    }
}

pub fn fly(time: Res<Time<Real>>, travel: Res<Travel>, mut atlas: ResMut<Atlas>) {
    atlas.advance(travel.to_level(), time.delta_secs().min(0.05));
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 144.;

    fn shot(at: [f32; 3], distance: f32) -> Shot {
        Shot {
            at,
            pitch: 20.,
            yaw: 0.,
            lens: 30.,
            distance,
            aspect: 1.7,
            near: 0.2,
            aperture: 2.,
        }
    }

    fn atlas() -> Atlas {
        let file: PlaceFile = serde_json::from_str(
            r#"{"model":"","camera":{"at":[0,0,-4],"pitch":27,"lens":32,"distance":19,"aspect":1.7,"near":0.2,"aperture":2},
            "materials":{},"air":{"night":[["000000",0],["000000",0]],"day":[["000000",0],["000000",0]]},"lights":[],"float":{"a_":0.03,"b_":0.05}}"#,
        )
        .unwrap();
        let world = file.camera;
        let isle = |i: usize, at: [f32; 3]| Isle {
            id: i.to_string(),
            low: Vec3::from(at) - 1.,
            high: Vec3::from(at) + 1.,
            float: file.float("a_", Vec3::ZERO),
            island: i,
            shot: shot(at, 9.),
            levels: (0..4).collect(),
            stops: (0..4)
                .map(|k| Vec3::from(at) + Vec3::X * k as f32 * 0.5)
                .collect(),
            seats: vec![Vec3::ZERO; 4],
        };
        let rig = Rig::still(numbers(&world));
        Atlas {
            isles: vec![isle(0, [0., 0., 0.]), isle(1, [6.5, -0.2, -3.5])],
            world,
            at: Some(0),
            near: 0,
            stop: 0,
            over: None,
            orbit: Vec2::ZERO,
            spin: Vec2::ZERO,
            back: false,
            zoom: 0.,
            press: None,
            hand: None,
            lead: rig,
            rig,
            bank: 0.,
            time: 0.,
        }
    }

    fn run(atlas: &mut Atlas, seconds: f32) -> Vec<Shot> {
        let steps = (seconds / DT) as usize;
        (0..steps)
            .map(|_| {
                atlas.advance(false, DT);
                atlas.shot()
            })
            .collect()
    }

    #[test]
    fn a_flight_rises_and_comes_down_without_jerks() {
        let mut atlas = atlas();
        run(&mut atlas, 6.);
        atlas.fly(1);
        assert!(!atlas.arrived());
        let way = run(&mut atlas, 3.);
        let highest = way.iter().map(|s| s.distance).fold(0., f32::max);
        assert!(highest > 10., "it flies flat: {highest}");
        assert!((way[way.len() - 1].distance - 9.).abs() < 0.1);
        assert!(atlas.arrived());
        // neither the speed nor its change jumps
        let at = |i: usize| Vec3::from(way[i].at);
        let speed: Vec<_> = (1..way.len()).map(|i| (at(i) - at(i - 1)) / DT).collect();
        for pair in speed.windows(2) {
            let push = (pair[1] - pair[0]).length() / DT;
            assert!(push < 60., "a jerk of {push}");
        }
    }

    #[test]
    fn another_wish_on_the_way_does_not_break_it() {
        let mut atlas = atlas();
        run(&mut atlas, 6.);
        atlas.fly(1);
        let a = run(&mut atlas, 0.5);
        atlas.fly(0);
        let b = run(&mut atlas, 0.5);
        let (last, first) = (Vec3::from(a[a.len() - 1].at), Vec3::from(b[0].at));
        assert!(last.distance(first) < 0.1);
        run(&mut atlas, 4.);
        assert!(atlas.arrived());
    }

    #[test]
    fn a_pulled_picture_comes_back_to_where_it_may_be() {
        let mut atlas = atlas();
        atlas.press = Some(Press {
            from: Vec2::ZERO,
            last: Vec2::ZERO,
            turns: true,
            over: None,
        });
        for _ in 0..200 {
            atlas.pull(Vec2::new(-0.02, 0.02), DT);
            atlas.advance(false, DT);
        }
        let far = atlas.orbit;
        atlas.press = None;
        run(&mut atlas, 3.);
        let [side, _, down] = ROUND[1];
        let give = Vec2::new(side, down) + GIVE + 0.05;
        assert!(far.cmplt(give).all(), "{far}");
        assert!(atlas.orbit.x <= side + 0.01 && atlas.orbit.y <= down + 0.01);
        assert!(atlas.orbit.x > side - 0.1, "it lost what was chosen");
        // on another island the picture is straight again
        atlas.fly(1);
        run(&mut atlas, 4.);
        assert!(atlas.orbit.length() < 0.01);
    }

    #[test]
    fn arrows_jump_over_closed_levels() {
        let mut atlas = atlas();
        let open = |level: usize| level != 1;
        assert_eq!(atlas.step(1, open), Some(2));
        assert_eq!(atlas.step(-1, open), None);
        atlas.stop = 3;
        assert_eq!(atlas.step(1, open), None);
    }

    /// Every level of the game must have a stone on its island, or nobody would find it on the map.
    #[test]
    fn every_level_has_its_stone() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let content = neko_content::Content::read(&assets.join("content")).unwrap();
        let marks = crate::place::marks(&assets.join("places/isles.glb")).unwrap();
        let file = PlaceFile::read(&assets, "isles").unwrap();
        for chapter in &content.chapters {
            let id = &chapter.id;
            let count = |what: &str| {
                let start = format!("{id}_{what}_");
                marks.keys().filter(|k| k.starts_with(&start)).count()
            };
            let levels = content.levels_of(id).count();
            assert!(count("stop") >= levels, "{id}: {levels} levels");
            assert_eq!(count("stop"), count("seat"), "{id}");
            assert!(file.shots.contains_key(id), "{id} has no shot");
            assert!(
                file.float.contains_key(&format!("{id}_")),
                "{id} does not float"
            );
        }
    }
}
