//! A portrait cat: one big bun for pictures outside of the puzzle. The same jelly and the same motion, only the outline differs.
use crate::{Surface, field::smin, round_cone, skin};
use glam::{Vec2, Vec3};

/// The widest place, as a part of the height. The same number is in `field.wesl`.
const LOW: f32 = 0.38;

#[derive(Clone, Copy, Debug)]
pub struct Loaf {
    /// Half width and half depth.
    pub half: Vec2,
    pub tall: f32,
    /// Right ear: foot, tip and their radii. The left one mirrors it.
    pub ear: (Vec3, Vec3, f32, f32),
    /// How many times the face is bigger than on a puzzle cat.
    pub face: f32,
}

impl Loaf {
    /// The same cat, bigger or smaller.
    pub fn scaled(&self, k: f32) -> Self {
        let (foot, tip, r1, r2) = self.ear;
        Self {
            half: self.half * k,
            tall: self.tall * k,
            ear: (foot * k, tip * k, r1 * k, r2 * k),
            face: self.face * k,
        }
    }

    fn bun(&self, q: Vec3) -> f32 {
        let r = self.half;
        let a = Vec2::new(q.x, q.z) / r;
        let (a2, g2) = (a.length_squared(), (a / r).length_squared());
        let v = q.y - self.tall * LOW;
        let h = self.tall * if v > 0. { 1. - LOW } else { LOW };
        let b2 = (v / h).powi(2);
        let (k, g) = if v > 0. {
            let k = (a2 + b2).sqrt();
            (k, (g2 + b2 / (h * h)).sqrt() / k.max(1e-3))
        } else {
            let k = (a2 * a2 + b2 * b2).sqrt().sqrt();
            let g = Vec2::new(a2 * g2.sqrt(), b2 * b2.sqrt() / h).length();
            (k, g / (k * k * k).max(1e-8))
        };
        ((k - 1.) / g.max(1e-3)).max((k - 1.) * self.tall * LOW - 0.02)
    }

    /// Signed distance to the skin of the resting cat, foot at the origin.
    pub fn distance(&self, p: Vec3) -> f32 {
        let f = self.bun(p);
        if p.y < self.tall * 0.35 {
            return f;
        }
        let (foot, tip, r1, r2) = self.ear;
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        smin(f, round_cone(q, foot, tip, r1, r2), 0.055 * self.face)
    }

    pub fn mesh(&self, voxel: f32) -> Surface {
        let side = Vec3::new(self.half.x + 0.1, 0.1, self.half.y + 0.1);
        let top = Vec3::new(
            side.x,
            self.ear.1.y.max(self.tall) + self.ear.3 + 0.1,
            side.z,
        );
        skin(|p| self.distance(p), -side, top, voxel)
    }
}
