//! All the cats of a scene together: who is in the hand, who is flying home, and what happens when they touch.
use crate::{
    Body, Figure,
    body::{contacts, knock},
};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

/// Length of one step of the simulation, seconds. The feel was tuned at this pace.
pub const STEP: f32 = 1. / 240.;
/// Height at which a carried cat clears the walls and its neighbours.
pub const HOVER: f32 = 0.92;
/// After a long pause the simulation does not try to catch up with more than this.
const MOST_STEPS: u32 = 24;
/// Cats that travel at once do it on different floors.
const FLOORS: usize = 3;
const FLOOR: f32 = 0.86;
/// The fastest a cat follows the pointer, cells per second: a flick of the mouse must not turn it into a hammer.
const QUICK: f32 = 20.;
/// How much of a landing the neighbours get to feel, and a finger press.
const LANDING: f32 = 0.68;
const FINGER: (f32, f32) = (0.56, 3.6);

/// Height of the table cloth; the floor of the box is 0. The shaders keep the same number, a test compares them.
pub const CLOTH: f32 = -0.42;
/// A cat goes down to this height above its place, and there it is let go.
const LET_GO: f32 = 0.55;
/// Nothing in the air may take longer than this, seconds. Whatever holds a cat back, it lies down then.
const PATIENCE: f32 = 2.5;

/// Further than this from its place a resting cat is lost and flies home.
const LOST: f32 = 0.30;

/// A cat has touched the ground.
#[derive(Clone, Copy, Debug)]
pub struct Landing {
    pub cat: usize,
    pub speed: f32,
}

#[derive(Clone, Copy, Debug)]
enum Hand {
    Free,
    /// Between the player's fingers: the aim of the grabbed node.
    Player {
        node: usize,
        from: Vec2,
        path: Vec2,
        aim: Vec3,
        lifted: bool,
    },
    /// On its way home by itself.
    Flight(Flight),
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    home: Vec3,
    delay: f32,
    /// Travelling floor, chosen when the flight begins.
    floor: Option<usize>,
    path: Vec2,
    landing: bool,
    /// Seconds since it left.
    age: f32,
}

#[derive(Debug)]
pub struct Herd {
    pub bodies: Vec<Body>,
    pub(crate) before: Vec<Body>,
    hands: Vec<Hand>,
    /// For how long each one has been resting away from its place, seconds.
    lost: Vec<f32>,
    /// How many times a flight had to be cut short; a healthy herd never needs it.
    pub forced: u32,
    pub time: f32,
    left: f32,
    /// Seats of a pile: where every next body sits on the first one at rest, and how tall the first one is.
    pile: Option<(Vec<Vec3>, f32)>,
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Herd {
    pub fn new(bodies: Vec<Body>) -> Self {
        Self {
            before: bodies.clone(),
            hands: vec![Hand::Free; bodies.len()],
            lost: vec![0.; bodies.len()],
            forced: 0,
            bodies,
            time: 0.,
            left: 0.,
            pile: None,
        }
    }

    /// Bodies that sit on top of the first one instead of lying side by side.
    pub fn pile(bodies: Vec<Body>, seats: Vec<Vec3>, tall: f32) -> Self {
        assert_eq!(bodies.len(), seats.len() + 1, "everybody needs a seat");
        Self {
            pile: Some((seats, tall)),
            ..Self::new(bodies)
        }
    }

    /// The first one of a pile has become bigger or smaller: the one on top sits elsewhere.
    pub fn reseat(&mut self, seat: Vec3, tall: f32) {
        self.pile = Some((vec![seat], tall));
    }

    /// Whoever sits on a jelly moves with it, a little later and a little softer, and the jelly feels them too.
    fn ride(&mut self) {
        let Some((seats, tall)) = &self.pile else {
            return;
        };
        let (low, riders) = self.bodies.split_at_mut(1);
        for (body, seat) in riders.iter_mut().zip(seats) {
            low[0].carry(body, *seat, *tall, STEP);
        }
    }

    /// The player takes a cat by a node.
    pub fn grab(&mut self, cat: usize, node: usize) {
        let from = self.bodies[cat].nodes[node].p;
        self.hands[cat] = Hand::Player {
            node,
            from: from.xz(),
            path: from.xz(),
            aim: from,
            lifted: self.bodies[cat].lowest() > HOVER - 0.1,
        };
    }

    /// Where the fingers want the grabbed node to be.
    pub fn drag(&mut self, cat: usize, to: Vec3) {
        if let Hand::Player { aim, .. } = &mut self.hands[cat] {
            *aim = to;
        }
    }

    pub fn turn(&mut self, cat: usize, figure: Figure, quarters: i32) {
        self.before[cat].turn(figure.clone(), quarters);
        self.bodies[cat].turn(figure, quarters);
    }

    /// The cat goes to a new home by itself: up, over the others, down.
    pub fn send(&mut self, cat: usize, home: Vec3, delay: f32) {
        // whoever is in the air already keeps its floor. If it waited for a free way up instead,
        // it and a cat above it could wait for each other forever
        let (floor, delay) = match self.hands[cat] {
            Hand::Player { lifted: true, .. } => {
                // the hand carries on the lowest floor, and somebody may be crossing it
                self.hands[cat] = Hand::Free;
                (self.free_floor().or(Some(0)), 0.)
            }
            Hand::Flight(Flight {
                floor: Some(floor), ..
            }) => (Some(floor), 0.),
            _ => (None, delay),
        };
        self.hands[cat] = Hand::Flight(Flight {
            home,
            delay,
            floor,
            path: self.bodies[cat].nodes[0].p.xz(),
            landing: false,
            age: 0.,
        });
    }

    /// Is anybody between the ground and the hand?
    pub fn busy(&self, cat: usize) -> bool {
        !matches!(self.hands[cat], Hand::Free)
    }

    /// A finger presses a cat: it sinks in, and the neighbours feel it.
    pub fn press(&mut self, cat: usize, node: usize) {
        self.nudge(cat, node, 1.);
    }

    /// Something light bumps into a cat; `part` of the strength of a finger.
    pub fn nudge(&mut self, cat: usize, node: usize, part: f32) {
        self.bodies[cat].poke(node, FINGER.0 * part);
        let at = self.bodies[cat].nodes[node].p;
        knock(&mut self.bodies, cat, at, FINGER.1 * part);
    }

    /// The cat under a ray and the distance to it.
    pub fn pick(&self, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        self.bodies
            .iter()
            .enumerate()
            .filter_map(|(i, b)| Some((i, b.pose().hit(from, dir)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Moves everything by the time that has passed since the last frame, in steps of fixed length.
    pub fn advance(&mut self, passed: f32) -> Vec<Landing> {
        self.left += passed;
        let mut landings = vec![];
        let steps = (self.left / STEP) as u32;
        self.left -= steps as f32 * STEP;
        for k in 0..steps.min(MOST_STEPS) {
            if k + 1 == steps.min(MOST_STEPS) {
                self.before.clone_from(&self.bodies);
            }
            self.step(&mut landings);
        }
        landings
    }

    /// How far the picture is between the last two steps, 0..1.
    pub fn between(&self) -> f32 {
        (self.left / STEP).clamp(0., 1.)
    }

    fn step(&mut self, landings: &mut Vec<Landing>) {
        self.time += STEP;
        for cat in 0..self.bodies.len() {
            self.guide(cat);
        }
        for cat in 0..self.bodies.len() {
            let speed = self.bodies[cat].step(STEP, self.time);
            if speed > 1.2 {
                let at = self.bodies[cat].middle();
                knock(&mut self.bodies, cat, at, speed * LANDING);
                landings.push(Landing { cat, speed });
            }
        }
        if self.pile.is_some() {
            self.ride();
        } else {
            contacts(&mut self.bodies, STEP);
        }
    }

    /// Moves the hand that holds this cat.
    fn guide(&mut self, cat: usize) {
        let body = &self.bodies[cat];
        // nobody moves sideways before the walls and the neighbours are below
        let clear = ease(0.40, 0.75, body.lowest());
        match self.hands[cat] {
            Hand::Free => {
                let off = body.nodes[0].p.xz().distance(body.home.xz());
                let home = body.home;
                self.bodies[cat].held = None;
                self.lost[cat] = if off > LOST {
                    self.lost[cat] + STEP
                } else {
                    0.
                };
                // it was pushed away and something stands between it and its place: over the top then
                if self.lost[cat] > 0.4 && self.pile.is_none() {
                    self.lost[cat] = 0.;
                    self.send(cat, home, 0.);
                }
            }
            Hand::Player {
                node,
                from,
                mut path,
                aim,
                mut lifted,
            } => {
                lifted |= clear >= 1.;
                let goal = from.lerp(aim.xz(), if lifted { 1. } else { clear });
                path += (goal - path).clamp_length_max(QUICK * STEP);
                self.hands[cat] = Hand::Player {
                    node,
                    from,
                    path,
                    aim,
                    lifted,
                };
                self.bodies[cat].held = Some((node, Vec3::new(path.x, aim.y, path.y)));
            }
            Hand::Flight(mut f) => {
                f.delay -= STEP;
                f.age += if f.delay <= 0. { STEP } else { 0. };
                let tired = f.age > PATIENCE;
                if f.floor.is_none() && f.delay <= 0. && (tired || self.open(cat, body, true)) {
                    f.floor = self.free_floor().or(tired.then_some(0));
                    f.path = body.nodes[0].p.xz();
                }
                let arrived = f.floor.is_some()
                    && body.nodes[0].p.xz().distance(f.home.xz()) < 0.06
                    && body.spin.abs() < 0.12
                    && body.still();
                f.landing |= arrived && (tired || self.open(cat, body, false));
                self.forced += u32::from(tired && f.age - STEP <= PATIENCE);
                let body = &mut self.bodies[cat];
                let Some(floor) = f.floor else {
                    // waits for its turn lying down: in the air it would stand in somebody's way
                    body.held = None;
                    self.hands[cat] = Hand::Flight(f);
                    return;
                };
                let way = f.home.xz() - f.path;
                if clear > 0. {
                    let speed = (way.length() * 11.).clamp(1.2, 11.) * clear;
                    f.path += way.clamp_length_max(speed * STEP);
                }
                // over the walls while it travels, straight down to its own place at the end
                let y = if f.landing {
                    f.home.y + LET_GO
                } else {
                    f.home.y.max(body.home.y).max(0.) + HOVER + floor as f32 * FLOOR
                };
                if f.landing && body.nodes[0].p.y < f.home.y + LET_GO + 0.15 {
                    body.home = f.home;
                    body.held = None;
                    self.hands[cat] = Hand::Free;
                } else {
                    body.held = Some((0, Vec3::new(f.path.x, y, f.path.y)));
                    self.hands[cat] = Hand::Flight(f);
                }
            }
        }
    }

    /// Is the column of air above (or below) this cat free of others in flight?
    fn open(&self, cat: usize, body: &Body, above: bool) -> bool {
        self.bodies.iter().enumerate().all(|(i, other)| {
            i == cat
                || other.held.is_none()
                || (other.lowest() > body.lowest()) != above
                || !other.nodes.iter().any(|n| {
                    body.nodes
                        .iter()
                        .any(|m| m.p.xz().distance(n.p.xz()) < 1.25)
                })
        })
    }

    fn free_floor(&self) -> Option<usize> {
        let taken = |floor: usize| {
            self.hands.iter().any(|h| match h {
                Hand::Player { .. } => floor == 0,
                Hand::Flight(f) => f.floor == Some(floor),
                Hand::Free => false,
            })
        };
        (0..FLOORS).find(|&f| !taken(f))
    }

    /// The body one step ago, the body now, and how far the picture is between them.
    pub(crate) fn frames(&self, cat: usize) -> (&Body, &Body, f32) {
        (&self.before[cat], &self.bodies[cat], self.between())
    }

    /// Which mesh a turning cat wears: so many quarters further than its figure, and the angle left between the two.
    /// The angle never exceeds an eighth of a turn, so the skin is never torn.
    pub fn wears(&self, cat: usize) -> (i32, f32) {
        let (a, b, k) = self.frames(cat);
        let spin = a.spin.lerp(b.spin, k);
        let quarters = (spin / FRAC_PI_2).round();
        (quarters as i32, spin - quarters * FRAC_PI_2)
    }

    /// Smoothed position of the whole cat, for sorting.
    pub fn place(&self, cat: usize) -> Vec3 {
        let (a, b, k) = self.frames(cat);
        a.middle().lerp(b.middle(), k)
    }

    /// Is the head pressed down? Then the cat screws up its eyes.
    pub fn squeezed(&self, cat: usize) -> bool {
        let (a, b, k) = self.frames(cat);
        a.nodes[0].s.lerp(b.nodes[0].s, k) < 0.88
    }
}
