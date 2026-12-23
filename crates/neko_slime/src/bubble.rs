use crate::Body;
use glam::{Vec2, Vec3, Vec3Swizzles, Vec4};
use std::f32::consts::TAU;

/// Small and repeatable source of chance for things nobody needs to predict.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u32);

impl Dice {
    /// The next number in 0..1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n - 1)
    }
}

/// A trapped bubble: `at` is its place in the resting body, `p` follows with a lag, so the body drags it along.
#[derive(Clone, Copy, Debug)]
pub struct Bubble {
    node: usize,
    at: Vec3,
    r: f32,
    big: bool,
    age: f32,
    phase: f32,
    p: Option<Vec3>,
    v: Vec3,
}

impl Bubble {
    pub fn new(nodes: usize, big: bool, dice: &mut Dice) -> Self {
        let a = dice.roll() * TAU;
        let d = if big {
            0.17 + 0.12 * dice.roll()
        } else {
            0.10 + 0.20 * dice.roll()
        };
        let node = dice.below(nodes);
        let y = if big {
            0.15 + 0.12 * dice.roll()
        } else {
            0.10 + 0.42 * dice.roll()
        };
        let r = if big {
            0.066 + 0.034 * dice.roll()
        } else {
            0.015 + 0.015 * dice.roll() * dice.roll()
        };
        Self {
            node,
            at: Vec3::new(a.cos() * d, y, a.sin() * d),
            r,
            big,
            age: 0.,
            phase: a * 3.,
            p: None,
            v: Vec3::ZERO,
        }
    }

    /// Moves the bubble and returns its place and radius.
    pub fn step(&mut self, b: &Body, dt: f32, time: f32, dice: &mut Dice) -> Vec4 {
        self.age += dt;
        let stir = 1. + 6. * b.nodes[self.node].live.min(1.); // a touched cat fizzes
        if self.big {
            let drift = dt * 0.012 * stir * (time * 0.35 + self.phase).sin();
            self.at.y = (self.at.y + drift).clamp(0.12, 0.34);
        } else {
            self.at.y += dt * (0.020 + self.r * 1.6) * stir;
            if self.at.y > 0.60 {
                *self = Self {
                    at: Vec3::new(self.at.x, 0.07, self.at.z),
                    ..Self::new(b.nodes.len(), false, dice)
                };
            }
        }
        let n = &b.nodes[self.node];
        let y = self.at.y;
        // stays under the skin
        let room = 0.455 * (1. - ((y - 0.30) / 0.40).powi(2)).max(0.).sqrt() - self.r - 0.05;
        let sway = Vec2::new(
            (time * 0.9 + self.phase).sin(),
            (time * 0.7 + self.phase * 1.7).cos(),
        ) * if self.big { 0.022 } else { 0.014 };
        let q = (self.at.xz() + sway).clamp_length_max(room.max(0.02));
        let h = y / 0.70;
        let goal = n.p
            + Vec3::new(
                q.x * n.girth + n.lean.x * h * h,
                y * n.s,
                q.y * n.girth + n.lean.y * h * h,
            );
        let mut p = self.p.unwrap_or(goal);
        self.v += ((goal - p) * if self.big { 30. } else { 46. } - self.v * 5.) * dt;
        p += self.v * dt;
        p = goal + (p - goal).clamp_length_max(0.07);
        self.p = Some(p);
        let born = (self.age * 1.6).min(1.);
        let pop = if self.big {
            1.
        } else {
            ((0.60 - y) / 0.05).clamp(0., 1.)
        };
        p.extend(self.r * born * pop)
    }
}
