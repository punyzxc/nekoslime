//! A small green cat that drops in on the first screen: now it flies by far behind the cushion, now it rolls past the camera, now it falls flat.
//!
//! It is the same jelly as everybody else. Its body follows springs: it crouches before a jump, stretches in the air, spreads when it lands and shivers after.
use crate::{
    Panel, Screen,
    cats::dye,
    hand::Pointer,
    look,
    room::{Pals, SMALL},
    sky::Sky,
    sound::{Little, Sound},
};
use bevy::prelude::*;
use neko_slime::{Dice, Loaf, Piece};
use std::{
    collections::VecDeque,
    f32::consts::{PI, TAU},
};

/// Its place among the cats of the room.
pub const SEAT: usize = 2;
/// The body on the stage.
#[derive(Component)]
pub struct Green;

/// Fresh green, lighter than Листик.
const COLOR: [f32; 3] = [0.58, 0.90, 0.40];
/// The point it turns about, as a part of its height.
const WAIST: f32 = 0.44;
/// How strongly it is pulled down in a jump.
const FALL: f32 = 8.5;
/// Seconds of peace before the first visit and between visits.
const FIRST: f32 = 7.;
const PAUSE: (f32, f32) = (22., 46.);

pub fn body() -> Loaf {
    Loaf {
        face: SMALL.face * 0.56,
        ..SMALL.scaled(0.48)
    }
}

/// Right eye, left eye, mouth; the numbers are those of `jelly.wesl`.
type Face = [f32; 3];
const GLAD: Face = [2., 2., 2.];
const WIDE: Face = [1., 1., 3.];
const DIZZY: Face = [6., 6., 3.];
/// What it shows to the player; every time another one until all have been seen.
const FACES: [Face; 9] = [
    [2., 1., 0.],
    [7., 7., 4.],
    [5., 5., 1.],
    [2., 2., 5.],
    [0., 0., 2.],
    [7., 1., 5.],
    [4., 4., 0.],
    [1., 2., 4.],
    [6., 1., 5.],
];

#[derive(Clone, Copy, Debug)]
enum Move {
    /// A jump; `high` above the straight way, `flips` whole turns in the air.
    Hop {
        to: Vec3,
        high: f32,
        flips: f32,
    },
    /// Rolls so many turns, to the right if positive.
    Roll {
        turns: f32,
        secs: f32,
    },
    /// Sits and shows a face.
    Look(f32),
    /// The jump before was too much: it lies flat, then pulls itself together.
    Flat,
    /// Comes up from behind the lower edge of the window, or goes down again.
    Rise {
        to: f32,
        secs: f32,
    },
    Mew,
}

/// Where it goes today.
const ROUTES: usize = 5;

#[derive(Resource)]
pub struct Visitor {
    moves: VecDeque<Move>,
    /// Seconds since the current move began.
    age: f32,
    from: Vec3,
    /// The jump has left the ground.
    flying: bool,
    foot: Vec3,
    /// Height of the body, 1 = at rest, and its speed.
    tall: Vec2,
    /// How far the top lags behind, and its speed.
    lean: Vec2,
    angle: f32,
    live: f32,
    face: Face,
    squeezed: bool,
    next: f32,
    here: bool,
    last: usize,
    deck: Vec<Face>,
    dice: Dice,
    time: f32,
}

impl Default for Visitor {
    fn default() -> Self {
        // every evening begins with another visit
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let seed = now.map_or(7, |t| t.subsec_nanos() | 1);
        Self {
            moves: VecDeque::new(),
            age: 0.,
            from: Vec3::ZERO,
            flying: false,
            foot: Vec3::ZERO,
            tall: Vec2::X,
            lean: Vec2::ZERO,
            angle: 0.,
            live: 0.,
            face: GLAD,
            squeezed: false,
            next: FIRST,
            here: false,
            last: ROUTES,
            deck: vec![],
            dice: Dice(seed),
            time: 0.,
        }
    }
}

fn ease(u: f32) -> f32 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

impl Visitor {
    /// Comes at once by this way; for tests.
    pub fn call(&mut self, route: usize) {
        self.set_out(route % ROUTES);
    }

    fn set_out(&mut self, route: usize) {
        use Move::*;
        let hop = |x: f32, y: f32, z: f32, high: f32, flips: f32| Hop {
            to: Vec3::new(x, y, z),
            high,
            flips,
        };
        // the same way may also be gone in the mirror
        let left = self.dice.roll() < 0.5;
        let (start, moves) = match route {
            // far away: out from behind the curtain, over the leaves, away behind the shelf
            0 => {
                let (a, b) = (Vec3::new(-3.5, 0.9, -2.05), Vec3::new(4.3, 1.3, -1.8));
                (a, vec![hop(b.x, b.y, b.z, 1.25, 2.), Mew])
            }
            // along the front of the cushion, with a stop in the middle
            1 => {
                let side = if left { -1. } else { 1. };
                let wide = TAU * body().tall * WAIST;
                let stop = Vec3::new(-0.35, 0., 1.62);
                let start = stop - Vec3::X * side * wide * 3.;
                let (turns, secs) = (3. * side, 1.9);
                let on = vec![
                    Roll { turns, secs },
                    Look(1.5),
                    Mew,
                    hop(stop.x, 0., stop.z, 0.26, 0.),
                    Look(0.5),
                    Roll {
                        turns: turns * 1.35,
                        secs: 1.9,
                    },
                ];
                (start, on)
            }
            // jumps in from the side, right past the camera, and does not land well
            2 => {
                let on = vec![
                    hop(-0.25, 0., 1.64, 0.62, 1.),
                    Flat,
                    Look(1.3),
                    Mew,
                    hop(0.45, 0., 1.62, 0.30, 0.),
                    hop(1.25, 0., 1.55, 0.34, 0.),
                    hop(2.10, 0., 1.45, 0.42, 1.),
                    hop(3.00, 0., 1.45, 0.36, 0.),
                ];
                (Vec3::new(1.55, 0.55, 3.3), on)
            }
            // looks in from below, close to the camera
            3 => {
                let x = [-0.55, 0.0][usize::from(left)];
                let on = vec![
                    Rise {
                        to: 0.43,
                        secs: 0.7,
                    },
                    Look(1.5),
                    Mew,
                    Look(0.9),
                    hop(x + 0.10, -0.35, 3., 0.34, 0.),
                ];
                (Vec3::new(x, -0.10, 3.), on)
            }
            // behind the console and up to the big cats: there it hides and looks out
            _ => {
                let on = vec![
                    hop(-2.75, 0., -0.55, 0.36, 0.),
                    hop(-2.05, 0., -0.55, 0.36, 0.),
                    hop(-1.07, 0.425, -0.42, 0.42, 0.),
                    Look(1.7),
                    Mew,
                    hop(-1.07, 0.425, -0.42, 0.30, 1.),
                    Look(0.6),
                    hop(-2.05, 0., -0.55, 0.40, 0.),
                    hop(-2.85, 0., -0.55, 0.36, 0.),
                    hop(-3.90, 0., -0.70, 0.40, 0.),
                ];
                (Vec3::new(-3.6, 0., -0.60), on)
            }
        };
        self.moves = moves.into();
        (self.foot, self.from) = (start, start);
        (self.age, self.flying, self.here) = (0., false, true);
        (self.tall, self.lean) = (Vec2::X, Vec2::ZERO);
        (self.angle, self.live, self.face) = (0., 0., GLAD);
        self.last = route;
    }

    /// Another face than all the last ones.
    fn another_face(&mut self) -> Face {
        if self.deck.is_empty() {
            self.deck = FACES.to_vec();
        }
        let i = self.dice.below(self.deck.len());
        self.deck.swap_remove(i)
    }

    fn finish(&mut self) {
        self.moves.pop_front();
        (self.age, self.flying, self.from) = (0., false, self.foot);
        if self.moves.is_empty() {
            self.here = false;
            self.next = PAUSE.0 + (PAUSE.1 - PAUSE.0) * self.dice.roll();
        }
    }

    /// One step of its life. Returns what is heard.
    fn step(&mut self, dt: f32) -> Option<Little> {
        self.time += dt;
        self.age += dt;
        self.live *= (-2.6 * dt).exp();
        let now = self.moves.front().copied()?;
        let age = self.age;
        let mut heard = None;
        let (mut goal, mut stiff, mut damp) = (1., 230., 11.);
        let mut speed = 0.;
        self.squeezed = false;
        match now {
            Move::Hop { to, high, flips } => {
                // from above the floor it starts in flight already
                let crouch = if self.from.y > 0.5 { 0. } else { 0.17 };
                let long = (8. * high / FALL).sqrt();
                let u = (age - crouch) / long;
                if u < 0. {
                    // gathers strength
                    goal = 1. - 0.42 * ease(age / crouch * 1.2);
                    (stiff, damp) = (900., 40.);
                    self.lean.y += (to.x - self.from.x).signum() * -4. * dt;
                    return self.spring(goal, stiff, damp, 0., dt, heard);
                }
                if !self.flying {
                    self.flying = true;
                    self.tall.y = 5.;
                    self.face = if flips == 0. { GLAD } else { WIDE };
                    heard = Some(Little::Hop);
                }
                if u >= 1. {
                    let deep = 4. * high / long;
                    self.foot = to;
                    self.angle = 0.;
                    self.tall = Vec2::new(0.94, -2.9 * deep);
                    self.live = 1.;
                    self.lean.y += (to.x - self.from.x) * 2.2;
                    let flat = self.moves.get(1).is_some_and(|m| matches!(m, Move::Flat));
                    self.finish();
                    return Some(if flat { Little::Splat } else { Little::Land });
                }
                let way = to - self.from;
                self.foot = self.from + way * u + Vec3::Y * 4. * high * u * (1. - u);
                let up = (4. * high * (1. - 2. * u) + way.y) / long;
                let along = way.x / long;
                // long along its way: up in the beginning, down at the end
                goal = 1. + 0.055 * up.abs().min(4.);
                (stiff, damp) = (500., 26.);
                let turn = -along.signum() * flips * TAU * ease(u);
                self.angle =
                    turn - (0.16 * along * up.signum() * up.abs().min(1.)).clamp(-0.4, 0.4);
                speed = along;
            }
            Move::Roll { turns, secs } => {
                let u = age / secs;
                // it starts and stops by itself, so the way is soft at both ends unless it goes on out of sight
                let last = self.moves.len() == 1;
                let part = if last {
                    u * u * (1.6 - 0.6 * u)
                } else {
                    ease(u)
                };
                let r = body().tall * WAIST;
                let before = self.angle;
                self.angle = -turns * TAU * part;
                self.foot = self.from + Vec3::X * turns * TAU * r * part;
                // the side that touches the floor is always a bit flat
                goal = 1. - 0.075 * (2. * self.angle).cos();
                (stiff, damp) = (1400., 60.);
                self.face = GLAD;
                let half = |a: f32| (a / PI).floor();
                if half(before) != half(self.angle) {
                    heard = Some(Little::Roll);
                }
                if u >= 1. {
                    self.angle = 0.;
                    self.lean.y += turns.signum() * 2.2;
                    self.live = 0.7;
                    self.finish();
                }
            }
            Move::Look(secs) => {
                if age <= dt * 1.5 {
                    self.squeezed = false;
                    self.face = self.another_face();
                    self.live = self.live.max(0.4);
                }
                // looks around, curious
                self.angle =
                    0.10 * (age * 3.4).sin() * (age * 3.).min(1.) * (secs - age).clamp(0., 0.3)
                        / 0.3;
                if age >= secs {
                    self.angle = 0.;
                    self.finish();
                }
            }
            Move::Flat => {
                if age < 0.85 {
                    self.face = DIZZY;
                    goal = 0.40 + 0.02 * (age * 21.).sin();
                    (stiff, damp) = (260., 13.);
                } else {
                    // up again, with a shake from side to side
                    let t = age - 0.85;
                    if t <= dt * 1.5 {
                        self.tall.y = 4.;
                        self.live = 1.;
                        heard = Some(Little::Hop);
                    }
                    self.squeezed = t < 0.55;
                    self.angle = 0.26 * (t * 34.).sin() * (1. - t / 0.6).max(0.);
                    if t > 0.75 {
                        self.angle = 0.;
                        self.finish();
                    }
                }
            }
            Move::Rise { to, secs } => {
                let u = age / secs;
                self.face = WIDE;
                self.foot.y = self.from.y + (to - self.from.y) * ease(u);
                goal = 1.12 - 0.12 * ease(u);
                if u >= 1. {
                    self.finish();
                }
            }
            Move::Mew => {
                heard = Some(Little::Mew);
                self.live = self.live.max(0.8);
                self.finish();
            }
        }
        self.spring(goal, stiff, damp, speed, dt, heard)
    }

    fn spring(
        &mut self,
        goal: f32,
        stiff: f32,
        damp: f32,
        speed: f32,
        dt: f32,
        heard: Option<Little>,
    ) -> Option<Little> {
        self.tall.y += ((goal - self.tall.x) * stiff - self.tall.y * damp) * dt;
        self.tall.x = (self.tall.x + self.tall.y * dt).clamp(0.36, 1.45);
        // the top stays behind when the foot runs away, and swings when it stops
        let lag = (-0.030 * speed).clamp(-0.08, 0.08);
        self.lean.y += ((lag - self.lean.x) * 160. - self.lean.y * 7.) * dt;
        self.lean.x = (self.lean.x + self.lean.y * dt).clamp(-0.16, 0.16);
        heard
    }

    /// How it looks now.
    fn pose(&self, piece: &mut Piece, day: f32, bubbles: bool) {
        let loaf = body();
        piece.set_loaf(&loaf, 1., 5.7);
        let (tall, girth) = (self.tall.x, self.tall.x.powf(-0.5).min(1.42));
        // it turns about its waist, not about its foot
        let waist = Vec3::Y * loaf.tall * WAIST * tall;
        let foot = self.foot + waist - Quat::from_rotation_z(self.angle) * waist;
        piece.set_body(foot, tall, Vec2::new(self.lean.x, 0.), girth, self.live);
        piece.tilt(self.angle);
        let (lamp, window) = (look::ROOM_LAMP, look::ROOM_WINDOW);
        piece.set_light(lamp.0.lerp(window.0, day), lamp.1.lerp(window.1, day));
        piece.color = dye_of();
        piece.look = Vec4::new(self.face[0], self.face[1], self.face[2], 0.);
        piece.trim = Vec4::new(0.150, 0.028, 1.12, 1.6);
        let blink = self.time % 2.7 < 0.11;
        piece.face.y = if self.squeezed {
            2.
        } else if blink {
            1.
        } else {
            0.
        };
        piece.face.z = self.time;
        let inside = [
            (Vec3::new(-0.13, 0.10, 0.08), 0.026),
            (Vec3::new(0.14, 0.09, 0.07), 0.018),
            (Vec3::new(0.05, 0.22, 0.05), 0.012),
        ];
        for (to, (at, r)) in piece.bubbles.iter_mut().zip(inside) {
            let at = Quat::from_rotation_z(self.angle) * (at * Vec3::new(girth, tall, girth));
            *to = (foot + at).extend(if bubbles { r } else { 0. });
        }
    }
}

fn dye_of() -> Vec4 {
    let mut color = dye(COLOR);
    // light goes a short way through such a small body
    color.w *= 1.05;
    color
}

/// Comes, goes, and moves in between.
pub fn visit(
    time: Res<Time>,
    screen: Res<State<Screen>>,
    sky: Res<Sky>,
    prefs: Res<crate::settings::Prefs>,
    mut it: ResMut<Visitor>,
    mut pals: ResMut<Pals>,
    green: Single<(&mut Transform, &mut Visibility), With<Green>>,
    mut sounds: MessageWriter<Sound>,
) {
    let (mut place, mut visible) = green.into_inner();
    let loading = *screen.get() == Screen::Loading;
    if *screen.get() != Screen::Home && !loading {
        // nobody is there when the player comes back
        if it.here || it.next < FIRST {
            it.moves.clear();
            (it.here, it.next) = (false, FIRST);
        }
    } else if !it.here && !loading {
        it.next -= time.delta_secs();
        if it.next <= 0. {
            // never the same way twice in a row
            let mut route = it.dice.below(ROUTES);
            if route == it.last {
                route = (route + 1) % ROUTES;
            }
            it.set_out(route);
        }
    }
    if it.here {
        let steps = 4;
        let dt = time.delta_secs().min(0.05) / steps as f32;
        for _ in 0..steps {
            if let Some(what) = it.step(dt) {
                // whoever is far away is hardly heard
                let far = (it.foot - Vec3::new(-0.7, 1.4, 5.6)).length();
                let near = (3.2 / far).min(1.2).powi(2);
                sounds.write(Sound::Little { what, near });
                // a landing on the cushion rocks those who sit there
                let on_cushion = it.foot.y > 0.3 && it.foot.xz().length() < 1.3;
                if what == Little::Land && on_cushion {
                    pals.herd.nudge(0, 0, 0.12);
                }
            }
        }
    }
    let shown = it.here || loading;
    visible.set_if_neq(if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if shown {
        it.pose(&mut pals.pieces[SEAT], sky.day(), prefs.video.bubbles);
        // cats are drawn from the farthest to the nearest one
        place.translation = Vec3::new(0., 0.5, it.foot.z);
    } else {
        pals.pieces[SEAT] = Piece::nobody();
    }
}

/// It can be caught: then it squeaks, turns over in the air and goes on.
pub fn tease(
    pointer: Pointer,
    buttons: Res<ButtonInput<MouseButton>>,
    panel: Res<State<Panel>>,
    mut it: ResMut<Visitor>,
    mut sounds: MessageWriter<Sound>,
) {
    let free = *panel.get() == Panel::None && !pointer.over_interface();
    if !it.here || !free || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(ray) = pointer.ray() else {
        return;
    };
    let middle = it.foot + Vec3::Y * 0.15;
    let along = (middle - ray.origin).dot(*ray.direction);
    if ray.get_point(along).distance(middle) > 0.27 {
        return;
    }
    let what = Little::Mew;
    sounds.write(Sound::Little { what, near: 1. });
    it.live = 1.;
    let sits = !matches!(it.moves.front(), Some(Move::Hop { .. } | Move::Roll { .. }));
    if sits && it.foot.y < 0.45 {
        it.angle = 0.;
        (it.age, it.flying, it.from) = (0., false, it.foot);
        let to = it.foot;
        it.moves.push_front(Move::Hop {
            to,
            high: 0.42,
            flips: 1.,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 240.;

    /// How far a point is inside of the cushion, looking at it from the side.
    fn in_cushion(at: Vec3) -> bool {
        // round, half as wide again as the cats on it; the rim is lower than the middle
        at.xz().length() < 1.30 && at.y < 0.33
    }

    #[test]
    fn every_way_leads_out_again() {
        for route in 0..ROUTES {
            for seed in 1..9 {
                let mut it = Visitor {
                    dice: Dice(seed * 7919),
                    ..default()
                };
                it.call(route);
                let mut heard = vec![];
                let mut age = 0.;
                while it.here {
                    heard.extend(it.step(DT));
                    age += DT;
                    assert!(age < 25., "way {route} never ends");
                    assert!(it.foot.is_finite() && it.angle.is_finite(), "way {route}");
                    assert!(
                        (0.3..1.5).contains(&it.tall.x),
                        "way {route}: {}",
                        it.tall.x
                    );
                    assert!(
                        !in_cushion(it.foot),
                        "way {route} goes through the cushion at {}",
                        it.foot
                    );
                }
                assert!(heard.contains(&Little::Hop), "way {route} is silent");
                assert!(it.next >= PAUSE.0, "way {route} comes back too soon");
            }
        }
    }

    #[test]
    fn faces_do_not_repeat_until_all_are_seen() {
        let mut it = Visitor::default();
        let mut seen: Vec<Face> = (0..FACES.len()).map(|_| it.another_face()).collect();
        seen.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        seen.dedup();
        assert_eq!(seen.len(), FACES.len());
    }
}
