//! The moving body as a distance field: the same formula as `field.wesl`. The game finds the cat under the pointer with it,
//! tests measure how far bodies sink into each other, and the resting mesh is cut from it.
use crate::{Body, MAX_NODES, WALL_INNER};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles};

/// Height of a resting body and its radius.
const TALL: f32 = 0.70;
const RADIUS: f32 = 0.455;
/// Right ear: foot, tip and their radii. The left one mirrors it.
pub(crate) const EAR: (Vec3, Vec3, f32, f32) = (
    Vec3::new(0.225, 0.46, -0.205),
    Vec3::new(0.266, 0.65, -0.335),
    0.142,
    0.066,
);

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-4 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.) / k;
    a.min(b) - h * h * k * 0.25
}

/// Half way between a circle and a squircle: the ends fill their cells like dough in a tin.
fn across(v: Vec2) -> f32 {
    let q = v * v;
    0.5 * (v.length() + q.length().sqrt())
}

/// Cross-section of the body: a dome on a softly flattened foot.
fn profile(d: f32, y: f32) -> f32 {
    let (a, v) = (d / RADIUS, y - 0.30);
    if v > 0. {
        let b = v / 0.40;
        ((a * a + b * b).sqrt() - 1.) * 0.34
    } else {
        let b = v / 0.30;
        ((a.powi(4) + b.powi(4)).sqrt().sqrt() - 1.) * 0.34
    }
}

pub fn round_cone(p: Vec3, a: Vec3, b: Vec3, r1: f32, r2: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.length_squared();
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    let il2 = 1. / l2;
    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let x2 = (pa * l2 - ba * y).length_squared();
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - r2;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - r1;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - r1
}

fn fall(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

/// A distance and the nearest point of the axis.
#[derive(Clone, Copy)]
struct Near(f32, Vec2);

const FAR: Near = Near(1e5, Vec2::ZERO);

/// Arms meet with a fillet on the inner side only: no blend where both see the same nearest point.
fn join(f: Near, a: Near, k: f32, corner: Vec2) -> Near {
    let u = (f.1.distance(corner).min(a.1.distance(corner)) / 0.22).clamp(0., 1.);
    Near(
        smin(f.0, a.0, k * fall(u)),
        if a.0 < f.0 { a.1 } else { f.1 },
    )
}

/// A body at one moment, ready to answer how far a point is from its skin.
pub struct Pose<'a> {
    body: &'a Body,
    tangents: [Vec3; 2 * MAX_NODES],
}

impl<'a> Pose<'a> {
    pub(crate) fn new(body: &'a Body) -> Self {
        let mut tangents = [Vec3::ZERO; 2 * MAX_NODES];
        body.tangents(&mut tangents);
        Self { body, tangents }
    }

    fn link(&self, p: Vec3, i: usize, j: usize, ta: Vec3, tb: Vec3) -> Near {
        let (a, b) = (&self.body.nodes[i], &self.body.nodes[j]);
        let ab = b.p.xz() - a.p.xz();
        let il = 1. / ab.length_squared().max(1e-5);
        let t = ((p.xz() - a.p.xz()).dot(ab) * il).clamp(0., 1.);
        let s = fall(t);
        let h = ((p.y - a.p.y.lerp(b.p.y, s)) / (TALL * a.s.lerp(b.s, s))).clamp(0., 1.3);
        let q = p.xz() - a.lean.lerp(b.lean, s) * h * h;
        let t = ((q - a.p.xz()).dot(ab) * il).clamp(0., 1.);
        let (t2, t3) = (t * t, t * t * t);
        let s = 3. * t2 - 2. * t3;
        let c = a.p * (1. - s) + b.p * s + ta * (t3 - 2. * t2 + t) + tb * (t3 - t2);
        let sq = a.s.lerp(b.s, s);
        let g =
            a.girth.lerp(b.girth, s) * (1. + (1. - sq) * a.spread.lerp(b.spread, s) * (0.55 - h));
        Near(profile(across(q - c.xz()) / g, (p.y - c.y) / sq), c.xz())
    }

    /// Signed distance to the skin: negative inside. Close to exact near the surface, a safe step anywhere.
    pub fn distance(&self, p: Vec3) -> f32 {
        let links = &self.body.figure.links;
        let f = if links.is_empty() {
            self.link(p, 0, 0, Vec3::ZERO, Vec3::ZERO).0
        } else {
            let (mut f, mut arm, mut k, mut corner) = (FAR, FAR, 0., Vec2::ZERO);
            for (i, l) in links.iter().enumerate() {
                if l.corner > 0. {
                    f = join(f, arm, k, corner);
                    arm = FAR;
                    k = l.corner;
                    corner = self.body.nodes[l.a].p.xz();
                }
                let near = self.link(p, l.a, l.b, self.tangents[2 * i], self.tangents[2 * i + 1]);
                if near.0 < arm.0 {
                    arm = near;
                }
            }
            join(f, arm, k, corner).0
        };
        let h = &self.body.nodes[0];
        let mut q = p - h.p;
        q.y /= h.s;
        if q.length_squared() > 1.2 || q.y < 0.12 {
            return f;
        }
        let k = q.y / TALL;
        q.x = ((q.x - h.lean.x * k * k) / h.girth).abs();
        q.z = (q.z - h.lean.y * k * k) / h.girth;
        smin(f, round_cone(q, EAR.0, EAR.1, EAR.2, EAR.3), 0.07)
    }

    /// Where a ray first meets the skin, as a distance along it.
    pub fn hit(&self, from: Vec3, dir: Vec3) -> Option<f32> {
        let n = &self.body.nodes;
        let mid = n[n.len() / 2].p + Vec3::Y * 0.33;
        let r = self.body.figure.bound() + 0.3;
        let along = (mid - from).dot(dir);
        if (mid - from).length_squared() - along * along > r * r {
            return None;
        }
        let mut t = (along - r).max(0.);
        for _ in 0..96 {
            let d = self.distance(from + dir * t);
            if d < 0.003 {
                return Some(t);
            }
            t += d * 0.8;
            if t > along + r {
                break;
            }
        }
        None
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        self.body
            .nodes
            .iter()
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), n| {
                let side = Vec3::new(0.75, 0., 0.75);
                (lo.min(n.p - side), hi.max(n.p + side + Vec3::Y * 0.8 * n.s))
            })
    }
}

/// How far a body reaches into the wooden walls of the box.
pub fn into_walls(b: &Body) -> f32 {
    let pose = b.pose();
    let mut deep = 0f32;
    for n in &b.nodes {
        if n.p.x.abs().max(n.p.z.abs()) > WALL_INNER || n.p.y > 0.34 {
            continue;
        }
        for i in 0..4 {
            let w = if i % 2 == 0 { WALL_INNER } else { -WALL_INNER };
            for u in -12..=12 {
                for y in 0..=8 {
                    let (y, u) = (y as f32 * 0.0425, u as f32 * 0.05);
                    let p = if i < 2 {
                        Vec3::new(w, y, n.p.z + u)
                    } else {
                        Vec3::new(n.p.x + u, y, w)
                    };
                    deep = deep.max(-pose.distance(p));
                }
            }
        }
    }
    deep
}

/// Deepest overlap of two bodies, sampled on a grid: 0 when they do not touch.
pub fn overlap(a: &Body, b: &Body) -> f32 {
    const GRID: f32 = 0.045;
    let (a, b) = (a.pose(), b.pose());
    let ((l1, h1), (l2, h2)) = (a.bounds(), b.bounds());
    let (lo, hi) = (l1.max(l2), h1.min(h2));
    if (hi - lo).min_element() <= 0. {
        return 0.;
    }
    let n = ((hi - lo) / GRID).ceil().as_uvec3();
    let mut deep = 0f32;
    for z in 0..=n.z {
        for y in 0..=n.y {
            for x in 0..=n.x {
                let p = lo + Vec3::new(x as f32, y as f32, z as f32) * GRID;
                let d = -a.distance(p);
                if d > deep {
                    deep = deep.max(d.min(-b.distance(p)));
                }
            }
        }
    }
    deep
}
