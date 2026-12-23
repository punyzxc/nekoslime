//! Slime body: a chain of nodes. The figure keeps its shape; squash, lean of the top and girth live on top of it.
//! `flex` = 0 keeps the figure exactly in shape, 1 lets long cats bend and trail behind the hand.
use crate::{Figure, MAX_NODES, Pose};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

/// Box walls: inner face, outer face, top.
pub const WALL_INNER: f32 = 2.02;
pub const WALL_OUTER: f32 = 2.32;
pub const WALL_TOP: f32 = 0.36;

const RADIUS: f32 = 0.455;
/// How much a squashed foot may spread when nobody is near.
const SPREAD: f32 = 0.60;

/// Swings per second of a one-cell cat; bigger ones are slower.
const SQUASH_HZ: f32 = 2.0;
const SWAY_HZ: f32 = 1.6;
/// Share of the stiffness that belongs to the slow slime part: firm at once, soft a moment later.
const SLIME: f32 = 0.45;
const LOSS: f32 = 0.13;
/// Share of a knock that gets through one contact.
const PASS: f32 = 0.55;
/// Speed of a knock through jelly, cells per second, and the time a finger takes to sink in.
const KNOCK: f32 = 7.;
const PRESS: f32 = 0.07;
/// Swings per second and damping of a quarter turn in the hand.
const SPIN: (f32, f32) = (2.6, 0.80);

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub p: Vec3,
    pub v: Vec3,
    /// Height, 1 = at rest.
    pub s: f32,
    sv: f32,
    /// How far the top is pushed aside.
    pub lean: Vec2,
    lv: Vec2,
    pub girth: f32,
    /// How lively the surface ripples.
    pub live: f32,
    pub spread: f32,
    set: f32,
    lset: Vec2,
    felt: Vec2,
    press: f32,
}

/// How this cat's jelly moves. Real gels wobble slower the bigger they are, so size sets the pace; the seed adds a little character.
#[derive(Clone, Copy, Debug)]
struct Feel {
    tempo: f32,
    /// Stiffness of the squash and of the side sway, (rad/s)^2.
    squash: f32,
    sway: f32,
    /// Seconds the slime part needs to give in and to recover.
    memory: f32,
    /// How strongly neighbouring parts pull each other: the speed of a wave along the body.
    wave: f32,
}

impl Feel {
    fn new(cells: usize, seed: f32) -> Self {
        let tempo = (cells as f32).powf(-0.42) * (1. + 0.04 * (seed * 2.7).sin());
        let k = |hz: f32| (TAU * hz * tempo).powi(2);
        Self {
            tempo,
            squash: k(SQUASH_HZ),
            sway: k(SWAY_HZ),
            memory: 0.32 / tempo,
            wave: 80. * tempo * tempo,
        }
    }
}

/// A knock on its way through the body.
#[derive(Clone, Copy, Debug)]
struct Wave {
    from: Vec3,
    strength: f32,
    /// Negative while it has not arrived yet.
    age: f32,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub nodes: Vec<Node>,
    pub figure: Figure,
    /// Where the head stands when nobody holds the cat.
    pub home: Vec3,
    /// The node between the fingers and where they are.
    pub held: Option<(usize, Vec3)>,
    pub flex: f32,
    pub seed: f32,
    /// Angle still left to turn, clockwise from above.
    pub spin: f32,
    spin_v: f32,
    feel: Feel,
    waves: Vec<Wave>,
    /// Seconds until this body may start another knock, so one landing is one wave.
    rang: f32,
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Body {
    pub fn new(figure: Figure, home: Vec3, seed: f32) -> Self {
        let nodes = figure
            .nodes
            .iter()
            .map(|r| Node {
                p: *r + home,
                v: Vec3::ZERO,
                s: 1.,
                sv: 0.,
                lean: Vec2::ZERO,
                lv: Vec2::ZERO,
                girth: 1.,
                live: 0.,
                spread: SPREAD,
                set: 0.,
                lset: Vec2::ZERO,
                felt: Vec2::ZERO,
                press: 0.,
            })
            .collect();
        Self {
            nodes,
            home,
            held: None,
            flex: 0.,
            seed,
            spin: 0.,
            spin_v: 0.,
            feel: Feel::new(figure.cells(), seed),
            waves: vec![],
            rang: 0.,
            figure,
        }
    }

    /// Pace of this body, 1 = a one-cell cat.
    pub fn tempo(&self) -> f32 {
        self.feel.tempo
    }

    pub fn pose(&self) -> Pose<'_> {
        Pose::new(self)
    }

    pub fn middle(&self) -> Vec3 {
        self.nodes.iter().map(|n| n.p).sum::<Vec3>() / self.nodes.len() as f32
    }

    pub fn lowest(&self) -> f32 {
        self.nodes.iter().map(|n| n.p.y).fold(f32::MAX, f32::min)
    }

    /// Has it stopped turning?
    pub(crate) fn still(&self) -> bool {
        self.spin_v.abs() < 1.5
    }

    /// Takes the same cat in another orientation. The body stays where it is and turns there with a swing.
    pub fn turn(&mut self, figure: Figure, quarters: i32) {
        assert_eq!(
            figure.nodes.len(),
            self.nodes.len(),
            "it must be the same cat"
        );
        self.figure = figure;
        self.spin -= quarters as f32 * TAU / 4.;
    }

    /// Resting offset between two nodes, as the body is turned now.
    fn offset(&self, from: Option<usize>, to: usize) -> Vec3 {
        let r = self.figure.nodes[to] - from.map_or(Vec3::ZERO, |i| self.figure.nodes[i]);
        let flat = Vec2::from_angle(self.spin).rotate(r.xz());
        Vec3::new(flat.x, r.y, flat.y)
    }

    /// Advances the body and returns the strength of a landing in this step (0 when nothing landed).
    pub fn step(&mut self, dt: f32, time: f32) -> f32 {
        if self.spin != 0. || self.spin_v != 0. {
            // no turning between the walls: first up, then round
            // but whoever has been let go finishes its turn anyway
            let free = if self.spin.abs() < 0.15 || self.held.is_none() {
                1.
            } else {
                ease(0.40, 0.75, self.lowest())
            };
            let w = TAU * SPIN.0;
            self.spin_v += (-w * w * self.spin * free - 2. * SPIN.1 * w * self.spin_v) * dt;
            self.spin += self.spin_v * dt;
            if self.spin.abs() < 1e-4 && self.spin_v.abs() < 1e-3 {
                (self.spin, self.spin_v) = (0., 0.);
            }
        }
        let count = self.nodes.len();
        let mut force = [Vec3::ZERO; MAX_NODES];
        let force = &mut force[..count];
        let tempo = self.feel.tempo;
        for (i, f) in force.iter_mut().enumerate() {
            let nd = &self.nodes[i];
            match self.held {
                Some((g, t)) if i == g => {
                    let k = 520. * tempo;
                    *f += (t - nd.p) * k - nd.v * 1.8 * k.sqrt();
                }
                Some((g, _)) => {
                    let off = self.offset(Some(g), i);
                    let r2 = off.length_squared();
                    let k = 900f32.lerp(150. / (1. + 0.9 * r2), self.flex);
                    let goal = self.nodes[g].p + off - Vec3::Y * 0.13 * r2.min(4.) * self.flex;
                    // the hand turns the cat, so the goal itself moves
                    let swing = Vec3::new(-off.z, 0., off.x) * self.spin_v;
                    *f += (goal - nd.p) * k
                        + (self.nodes[g].v * (1. - self.flex) + swing - nd.v)
                            * 2.
                            * 0.75f32.lerp(0.20, self.flex)
                            * k.sqrt();
                }
                None => {
                    let goal = self.home + self.offset(None, i);
                    let (k, c) = if nd.p.y < self.home.y + 0.03 {
                        (90. * tempo, 14.)
                    } else {
                        (60., 9.)
                    };
                    let d = (goal - nd.p) * k - nd.v * c;
                    *f += Vec3::new(d.x, -16., d.z);
                }
            }
        }
        for l in &self.figure.links {
            let len = self.figure.nodes[l.a].distance(self.figure.nodes[l.b]);
            let d = self.nodes[l.b].p - self.nodes[l.a].p;
            let now = d.length().max(1e-3);
            let u = d / now;
            let dv = self.nodes[l.b].v - self.nodes[l.a].v;
            let q = u * ((now - len) * 380. + dv.dot(u) * 5.) + dv * 9f32.lerp(2.2, self.flex);
            force[l.a] += q;
            force[l.b] -= q;
        }
        self.rang -= dt;
        self.ring(dt);
        self.flow(dt);
        let hit = self.relax(force, dt, time);
        self.keep_volume();
        hit
    }

    /// A knock enters where the bodies touch and reaches every part in its own time.
    fn ring(&mut self, dt: f32) {
        let (ws, wl) = (self.feel.squash.sqrt(), self.feel.sway.sqrt());
        for w in &mut self.waves {
            let (r0, r1) = (w.age * KNOCK, (w.age + dt) * KNOCK);
            w.age += dt;
            for nd in &mut self.nodes {
                let d = nd.p - w.from;
                let r = d.length();
                if r >= r0 && r < r1 {
                    let e = (-r * 0.6).exp() * w.strength;
                    nd.lv += d.xz().normalize_or_zero() * e * 0.11 * wl;
                    nd.sv -= e * 0.07 * ws;
                }
            }
        }
        self.waves.retain(|w| w.age * KNOCK < 9.);
    }

    /// Neighbouring parts pull each other along, so a press on the head arrives at the tail later and softer.
    fn flow(&mut self, dt: f32) {
        let wave = self.feel.wave;
        for l in &self.figure.links {
            let (x, y) = (self.nodes[l.a], self.nodes[l.b]);
            let q = ((y.s - x.s) * wave + (y.sv - x.sv) * 0.8) * dt;
            let r = ((y.lean - x.lean) * wave * 0.7 + (y.lv - x.lv) * 0.8) * dt;
            self.nodes[l.a].sv += q;
            self.nodes[l.b].sv -= q;
            self.nodes[l.a].lv += r;
            self.nodes[l.b].lv -= r;
        }
    }

    /// Moves every node and lets its jelly settle.
    fn relax(&mut self, force: &[Vec3], dt: f32, time: f32) -> f32 {
        let Feel {
            tempo,
            squash,
            sway,
            memory,
            ..
        } = self.feel;
        let (ws, wl) = (squash.sqrt(), sway.sqrt());
        let grip = self.held.map(|h| self.figure.nodes[h.0]);
        let breathe = 1. + 0.014 * (time * 1.6 * tempo + self.seed).sin();
        let floor = self.home.y;
        let mut hit = 0f32;
        for ((nd, f), rest) in self.nodes.iter_mut().zip(force).zip(&self.figure.nodes) {
            let before = nd.v;
            nd.v += *f * dt;
            nd.p += nd.v * dt;
            if nd.p.y < floor {
                nd.p.y = floor;
                let e = -nd.v.y;
                if e > 0.6 {
                    nd.sv -= e * 0.098 * ws;
                    hit = hit.max(e);
                }
                nd.v.y = if e > 1.2 { e * 0.07 } else { 0. };
            }
            let push = ((nd.v - before) / dt).xz().clamp_length_max(45.);
            // parts far from the fingers learn about the movement later: overlapping action
            let late = 0.035 + grip.map_or(0., |g| 0.075 * rest.distance(g));
            nd.felt += (push - nd.felt) * (dt / late).min(1.);
            // Zener solid: a spring that never tires plus one that slowly gives in. Quick to resist, unhurried to come back.
            nd.lset += (nd.lean - nd.lset) * dt / memory;
            nd.lv += (-sway * ((1. - SLIME) * nd.lean + SLIME * (nd.lean - nd.lset))
                - sway * 9. * nd.lean * nd.lean.length_squared()
                - 2. * LOSS * wl * nd.lv
                - nd.felt * 0.0095 * sway / tempo.sqrt())
                * dt;
            nd.lean = (nd.lean + nd.lv * dt).clamp_length_max(0.45);
            let stir = (nd.sv.abs() * 0.24 + nd.lv.length() * 0.15).min(1.);
            nd.live += (stir - nd.live) * dt * if stir > nd.live { 9. } else { 1.7 };
            let goal =
                breathe + (0.055 * nd.v.y.abs()).min(0.22) + if grip.is_some() { 0.05 } else { 0. };
            let x = nd.s - goal;
            nd.set += (x - nd.set) * dt / memory;
            // a finger sinks in, it does not strike
            let bite = nd.press * dt / PRESS;
            nd.press -= bite;
            nd.sv += -squash * ((1. - SLIME) * x + SLIME * (x - nd.set)) * dt
                - 2. * LOSS * ws * nd.sv * dt
                - bite;
            nd.s = (nd.s + nd.sv * dt).clamp(0.55, 1.5);
        }
        hit
    }

    /// A stretched part gets thinner, a squashed one gets wider.
    fn keep_volume(&mut self) {
        let mut stretch = [(0f32, 0f32); MAX_NODES];
        for l in &self.figure.links {
            let len = self.figure.nodes[l.a].distance(self.figure.nodes[l.b]);
            let k = self.nodes[l.a].p.distance(self.nodes[l.b].p) / len;
            for i in [l.a, l.b] {
                stretch[i].0 += k;
                stretch[i].1 += 1.;
            }
        }
        for (nd, s) in self.nodes.iter_mut().zip(stretch) {
            let k = if s.1 > 0. { s.0 / s.1 } else { 1. };
            nd.girth = (1. / (nd.s * k).max(0.3).sqrt()).clamp(0.76, 1.15);
        }
    }

    /// Curve tangents for both ends of every link; links of one arm share them, so the axis stays smooth.
    pub(crate) fn tangents(&self, out: &mut [Vec3; 2 * MAX_NODES]) {
        tangents(&self.figure, |i| self.nodes[i].p, out);
    }

    /// This body carries another one on its back: the seat moves with the jelly, and the two pull each other along.
    pub(crate) fn carry(&mut self, rider: &mut Self, seat: Vec3, tall: f32, dt: f32) {
        let k = seat.y / tall;
        let low = &mut self.nodes[0];
        let push = low.lean * k * k;
        rider.home = low.p + Vec3::new(seat.x + push.x, seat.y * low.s, seat.z + push.y);
        let up = &mut rider.nodes[0];
        up.p.y = up.p.y.max(rider.home.y);
        let wave = self.feel.wave * 0.5;
        let (q, r) = ((low.s - up.s) * wave * dt, (low.lean - up.lean) * wave * dt);
        up.sv += q;
        up.lv += r;
        low.sv -= q * 0.4;
        low.lv -= r * 0.4;
        low.girth = low.girth.clamp(0.9, 1.1);
        up.girth = up.girth.clamp(0.9, 1.1);
    }

    /// A finger presses into the body at a node; `e` is about how deep, 1 = to the floor.
    pub fn poke(&mut self, node: usize, e: f32) {
        let c = self.nodes[node].p;
        let ws = self.feel.squash.sqrt();
        for nd in &mut self.nodes {
            nd.press += e * ws * (-nd.p.distance_squared(c) * 3.).exp();
        }
    }
}

pub(crate) fn tangents(
    figure: &Figure,
    p: impl Fn(usize) -> Vec3,
    out: &mut [Vec3; 2 * MAX_NODES],
) {
    let links = &figure.links;
    for (i, l) in links.iter().enumerate() {
        let own = p(l.b) - p(l.a);
        let smooth_start = i > 0 && figure.straight(i - 1, i);
        let smooth_end = i + 1 < links.len() && figure.straight(i, i + 1);
        out[2 * i] = if smooth_start {
            (p(l.b) - p(links[i - 1].a)) / 2.
        } else {
            own
        };
        out[2 * i + 1] = if smooth_end {
            (p(links[i + 1].b) - p(l.a)) / 2.
        } else {
            own
        };
    }
}

/// Bodies press against each other and against the box instead of passing through.
/// Every pair shares the distance between them: sides flatten, tops push each other over, and only then the bodies move apart.
pub(crate) fn contacts(bodies: &mut [Body], dt: f32) {
    let mut room = vec![[1.6f32; MAX_NODES]; bodies.len()];
    for (b, room) in bodies.iter_mut().zip(&mut room) {
        for (nd, room) in b.nodes.iter_mut().zip(room) {
            against_walls(nd, room, dt);
        }
    }
    for i in 0..bodies.len() {
        for j in i + 1..bodies.len() {
            let reach = bodies[i].figure.bound() + bodies[j].figure.bound() + 0.6;
            let (mi, mj) = (bodies[i].nodes.len() / 2, bodies[j].nodes.len() / 2);
            if bodies[i].nodes[mi].p.distance(bodies[j].nodes[mj].p) > reach {
                continue;
            }
            let (l, r) = bodies.split_at_mut(j);
            let (a, b) = (&mut l[i], &mut r[0]);
            // the hand is stronger than a neighbour, but two carried cats make way for each other
            let both = a.held.is_some() && b.held.is_some();
            let firm = (a.held.is_some() && !both, b.held.is_some() && !both);
            for (ia, na) in a.nodes.iter_mut().enumerate() {
                for (ib, nb) in b.nodes.iter_mut().enumerate() {
                    if let Some((ra, rb)) = against_neighbour(na, nb, firm, dt) {
                        room[i][ia] = room[i][ia].min(ra);
                        room[j][ib] = room[j][ib].min(rb);
                    }
                }
            }
        }
    }
    for (b, room) in bodies.iter_mut().zip(&room) {
        for (nd, &r) in b.nodes.iter_mut().zip(room) {
            nd.girth = nd.girth.min(r.max(0.60));
            nd.spread = if nd.s < 0.995 {
                ((r / nd.girth - 1.) / ((1. - nd.s) * 0.55)).clamp(0., SPREAD)
            } else {
                SPREAD
            };
        }
    }
}

fn against_walls(nd: &mut Node, room: &mut f32, dt: f32) {
    let inside = nd.p.x.abs().max(nd.p.z.abs()) < (WALL_INNER + WALL_OUTER) / 2.;
    let w = 1. - ease(WALL_TOP - 0.14, WALL_TOP, nd.p.y);
    if w <= 0. {
        return;
    }
    for n in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        let at = nd.p.xz();
        let gap = if inside {
            WALL_INNER - at.dot(n)
        } else if at.dot(-n) > WALL_OUTER - 0.1 && at.dot(n.perp()).abs() < WALL_OUTER {
            at.dot(-n) - WALL_OUTER
        } else {
            continue;
        };
        if gap > 0.9 {
            continue;
        }
        *room = room.min(1.6f32.lerp((gap - 0.012 - 0.025 * nd.live) / RADIUS, w));
        if inside {
            let over = nd.lean.dot(n) - ((gap - RADIUS * nd.girth) / 0.26).max(0.);
            if over > 0. {
                nd.lean -= n * over * w;
                let v = nd.lv.dot(n);
                if v > 0. {
                    nd.lv -= n * v * 1.3 * w;
                }
            }
        }
        let deep = 0.43 - gap;
        if deep > 0. {
            let v = Vec3::new(n.x, 0., n.y);
            nd.v -= v * (deep * 900. * dt + nd.v.dot(v).max(0.) * (30. * dt).min(1.)) * w;
        }
    }
}

/// Returns how wide each of the two may be, or nothing when they are far apart.
fn against_neighbour(
    na: &mut Node,
    nb: &mut Node,
    firm: (bool, bool),
    dt: f32,
) -> Option<(f32, f32)> {
    let d = nb.p.xz() - na.p.xz();
    let len = d.length();
    if len > 1.5 {
        return None;
    }
    // how much the two overlap in height: the lower one's top against the higher one's foot
    let (lo, hi) = if na.p.y < nb.p.y {
        (&*na, &*nb)
    } else {
        (&*nb, &*na)
    };
    let w = ease(-0.04, 0.10, lo.p.y + 0.74 * lo.s - hi.p.y);
    if w <= 0. {
        return None;
    }
    let n = if len > 1e-3 { d / len } else { Vec2::X };
    let half = (len / 2. - 0.010) / RADIUS;
    let shiver = 0.022 / RADIUS;
    let room = (
        1.6f32.lerp(half - shiver * na.live, w),
        1.6f32.lerp(half - shiver * nb.live, w),
    );
    let g = (na.girth.min(half) + nb.girth.min(half)) * RADIUS;
    let free = ((len - 0.866 * g) / 0.51)
        .min((len - 0.993 * g) / 0.25)
        .max(0.);
    let over = (na.lean - nb.lean).dot(n) - free;
    if over > 0. {
        na.lean -= n * over * 0.5 * w;
        nb.lean += n * over * 0.5 * w;
        let v = (na.lv - nb.lv).dot(n);
        if v > 0. {
            // the push travels on to the neighbour
            na.lv -= n * v * 0.62 * w;
            nb.lv += n * v * 0.62 * w;
        }
    }
    let deep = 0.90 - len;
    if deep > 0. {
        let n3 = Vec3::new(n.x, 0., n.y);
        let v = (na.v - nb.v).dot(n3).max(0.);
        let q = n3 * (deep * 1400. * dt + v * (40. * dt).min(1.)) * w;
        if !firm.0 {
            na.v -= q;
        }
        if !firm.1 {
            nb.v += q;
        }
        let q = n * (deep * 60. * dt * w); // and the tops give way
        na.lv -= q;
        nb.lv += q;
    }
    Some(room)
}

/// Where two resting bodies touch: the middle between their closest parts.
fn touch(a: &Body, b: &Body) -> Option<Vec3> {
    let mut best = (1.12f32, None);
    for x in &a.nodes {
        for y in &b.nodes {
            let d = x.p.xz().distance(y.p.xz());
            if d < best.0 && (x.p.y - y.p.y).abs() < 0.35 {
                best = (d, Some((x.p + y.p) / 2.));
            }
        }
    }
    best.1
}

/// A press or a landing shakes the bodies that touch this one, then those that touch them, and so on.
/// Jelly swallows part of the knock at every contact, so each next body shakes less. Bodies outside the chain stay calm.
pub(crate) fn knock(bodies: &mut [Body], source: usize, at: Vec3, strength: f32) {
    if bodies[source].rang > 0. {
        return;
    }
    bodies[source].rang = 0.15;
    let mut seen = vec![false; bodies.len()];
    seen[source] = true;
    let mut ring = vec![(source, at, strength, 0f32)];
    while !ring.is_empty() {
        let mut next = vec![];
        for &(i, from, e, t) in &ring {
            for j in 0..bodies.len() {
                if seen[j] {
                    continue;
                }
                let Some(p) = touch(&bodies[i], &bodies[j]) else {
                    continue;
                };
                let way = p.distance(from);
                let e = e * PASS * (-way * 0.12).exp();
                let t = t + way / KNOCK + 0.03;
                if e < 0.05 {
                    continue;
                }
                seen[j] = true;
                bodies[j].waves.push(Wave {
                    from: p,
                    strength: e,
                    age: -t,
                });
                next.push((j, p, e, t));
            }
        }
        ring = next;
    }
}
