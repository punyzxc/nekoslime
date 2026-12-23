use crate::{Figure, Herd, Loaf, MAX_NODES, body::tangents, field::EAR};
use bytemuck::{Pod, Zeroable};
use glam::{FloatExt, Quat, Vec2, Vec3, Vec4};

/// Direction to the lamp. The shaders keep the same numbers; a test compares them.
pub const KEY_DIR: Vec3 = Vec3::new(-0.5150, 0.7070, -0.4845);
pub const MAX_BUBBLES: usize = 10;

/// One cat as `field.wesl` reads it. Order and sizes are the same as in the shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Piece {
    /// World position, vertical squash.
    nodes: [Vec4; MAX_NODES],
    /// Lean of the top, girth, liveliness of the surface.
    aux: [Vec4; MAX_NODES],
    /// Resting position; how much a squashed foot may spread.
    rest: [Vec4; MAX_NODES],
    /// Of a portrait cat: the direction and the colour of its light.
    links: [Vec4; MAX_NODES - 1],
    tangents: [Vec4; 2 * (MAX_NODES - 1)],
    /// Linear colour and density of the dye.
    pub color: Vec4,
    /// Angle left to turn, mood, time, top view 0..1.
    pub face: Vec4,
    /// Nodes, links (portrait cats: size against their mesh), bound radius, seed.
    info: Vec4,
    ears: [Vec4; 3],
    /// Right eye, left eye, mouth, coat marking.
    pub look: Vec4,
    /// Eye spacing, height and size; pace of the body.
    pub trim: Vec4,
    pub bubbles: [Vec4; MAX_BUBBLES],
    /// Portrait cats only: half width, half depth, height, size of the face.
    form: Vec4,
}

impl Piece {
    /// An empty place in the buffer: so far away that no light and no shadow of it reaches the table.
    pub fn nobody() -> Self {
        Self {
            nodes: [Vec4::new(1000., -50., 1000., 1.); MAX_NODES],
            ..Self::default()
        }
    }

    /// Takes the shape of one orientation. Colour and face stay as they are.
    pub fn set_figure(&mut self, figure: &Figure, seed: f32) {
        for (to, n) in self.rest.iter_mut().zip(&figure.nodes) {
            *to = n.extend(to.w);
        }
        for (to, l) in self.links.iter_mut().zip(&figure.links) {
            *to = Vec4::new(l.a as f32, l.b as f32, l.corner, 0.);
        }
        self.info = Vec4::new(
            figure.nodes.len() as f32,
            figure.links.len() as f32,
            figure.bound(),
            seed,
        );
        let (foot, tip, r1, r2) = EAR;
        self.ears = [
            Vec4::new(foot.x, r1, 0., 0.),
            tip.extend(r2),
            tip.extend(r2),
        ];
    }

    /// Takes the shape of a portrait cat, `size` times bigger than its mesh.
    pub fn set_loaf(&mut self, loaf: &Loaf, size: f32, seed: f32) {
        let loaf = loaf.scaled(size);
        let (foot, tip, r1, r2) = loaf.ear;
        self.rest[0] = Vec4::ZERO;
        self.info = Vec4::new(1., size, loaf.half.max_element() + 0.1, seed);
        self.ears = [
            Vec4::new(foot.x, r1, foot.y, foot.z),
            tip.extend(r2),
            Vec4::ZERO,
        ];
        self.form = Vec4::new(loaf.half.x, loaf.half.y, loaf.tall, loaf.face);
    }

    /// Where the main light of a portrait cat comes from and what colour it is.
    pub fn set_light(&mut self, from: Vec3, color: Vec3) {
        self.links[0] = from.normalize_or(KEY_DIR).extend(0.);
        self.links[1] = color.extend(0.);
    }

    /// The moving part of a portrait cat that has no body in a herd. `lean`: how far its top is from its foot.
    pub fn set_body(&mut self, foot: Vec3, tall: f32, lean: Vec2, girth: f32, live: f32) {
        self.nodes[0] = foot.extend(tall);
        self.aux[0] = Vec4::new(lean.x, lean.y, girth, live);
        self.rest[0].w = 0.9;
    }

    /// Leans a portrait cat to the side, radians.
    pub fn tilt(&mut self, angle: f32) {
        self.face.x = angle;
    }

    /// Copies the moving part of a body, smoothed between two steps of the simulation.
    pub fn set_pose(&mut self, herd: &Herd, cat: usize) {
        let (a, b, k) = herd.frames(cat);
        for (i, (x, y)) in a.nodes.iter().zip(&b.nodes).enumerate() {
            self.nodes[i] = x.p.lerp(y.p, k).extend(x.s.lerp(y.s, k));
            let lean = x.lean.lerp(y.lean, k);
            self.aux[i] = Vec4::new(
                lean.x,
                lean.y,
                x.girth.lerp(y.girth, k),
                x.live.lerp(y.live, k),
            );
            self.rest[i].w = x.spread.lerp(y.spread, k);
        }
        let mut t = [Vec3::ZERO; 2 * MAX_NODES];
        tangents(&b.figure, |i| self.nodes[i].truncate(), &mut t);
        for (to, t) in self.tangents.iter_mut().zip(t) {
            *to = t.extend(0.);
        }
        self.face.x = herd.wears(cat).1;
        self.trim.w = b.tempo();
    }

    /// Boxes in the world, the lowest and the highest corner of each, that hold the whole cat together: skin, ears and shivers.
    pub fn reach(&self) -> Vec<[Vec3; 2]> {
        let live = self.aux[0].w.abs().min(2.);
        let spare = Vec3::splat(0.05 + 0.03 * live);
        // how wide the body gets at some height when it is squashed or stretched, and how far its top leans
        let wide = |i: usize| {
            let (tall, x) = (self.nodes[i].w, self.aux[i]);
            let foot = 1. + (1. - tall) * self.rest[i].w * 0.55;
            let top = 1. - (1. - tall) * self.rest[i].w * 0.75;
            (
                x.z * foot.max(top).max(1.),
                Vec3::new(x.x.abs(), 0., x.y.abs()) * 1.69,
            )
        };
        let (foot, right, left) = (self.ears[0], self.ears[1], self.ears[2]);
        if self.form.z > 0. {
            let (girth, lean) = wide(0);
            let at = self.nodes[0];
            let side = Vec3::new(
                self.form.x.max(foot.x + foot.y).max(right.x + right.w) * girth,
                0.,
                self.form.y * girth,
            ) + lean;
            let high = self.form.z.max(right.y + right.w) * at.w;
            let turn = Quat::from_rotation_z(self.face.x);
            let mut all = [Vec3::MAX, Vec3::MIN];
            for x in [-side.x, side.x] {
                for y in [0., high] {
                    let p = turn * Vec3::new(x, y, 0.);
                    all = [all[0].min(p), all[1].max(p)];
                }
            }
            let (at, deep) = (at.truncate(), Vec3::Z * side.z);
            return vec![[at + all[0] - deep - spare, at + all[1] + deep + spare]];
        }
        // the outline of one cell and its height, see `profile` in the shader
        let (round, tall) = (0.455, 0.70);
        let part = |a: usize, b: usize, bow: Vec3| {
            let (p, q) = (self.nodes[a], self.nodes[b]);
            let ((ga, la), (gb, lb)) = (wide(a), wide(b));
            let side = Vec3::new(1., 0., 1.) * round * ga.max(gb) + la.max(lb) + bow + spare;
            let up = Vec3::Y * tall * p.w.max(q.w);
            let (p, q) = (p.truncate(), q.truncate());
            [p.min(q) - side, p.max(q) + side + up]
        };
        let mut all = vec![];
        for i in 0..self.info.y as usize {
            // a curve never leaves its chord by more than this part of its tangents
            let bow = self.tangents[2 * i].abs() + self.tangents[2 * i + 1].abs();
            let link = self.links[i];
            all.push(part(
                link.x as usize,
                link.y as usize,
                bow.truncate() * 0.149,
            ));
        }
        if all.is_empty() {
            all.push(part(0, 0, Vec3::ZERO));
        }
        // ears stand on the head, lie back in the top view and go round while the cat turns
        let (girth, lean) = wide(0);
        let at = self.nodes[0];
        let ear = |t: Vec4| Vec2::new(t.x.abs() + 0.045, t.z.abs() + 0.14).length() + t.w;
        let side = Vec3::new(1., 0., 1.) * ear(right).max(ear(left)) * girth + lean + spare;
        let up = Vec3::Y * (right.y + right.w).max(left.y + left.w) * at.w;
        let at = at.truncate();
        all.push([at - side, at + side + up]);
        all
    }

    /// Has the body moved by more than `far` since the other picture of it? Bubbles and faces do not count.
    pub fn moved_from(&self, other: &Self, far: f32) -> bool {
        let differ = |a: &[Vec4], b: &[Vec4]| {
            a.iter()
                .zip(b)
                .any(|(a, b)| (*a - *b).abs().max_element() > far)
        };
        differ(&self.nodes, &other.nodes)
            || differ(&self.aux, &other.aux)
            || (self.face.x - other.face.x).abs() > far
            || self.links != other.links
    }
}
