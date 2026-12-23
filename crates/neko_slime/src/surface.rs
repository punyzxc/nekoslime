use glam::{UVec3, Vec3};

/// A closed triangle mesh.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
}

/// Cuts the zero surface of a distance field out of a grid (surface nets) and pulls every vertex exactly onto it.
pub fn skin(field: impl Fn(Vec3) -> f32, lo: Vec3, hi: Vec3, voxel: f32) -> Surface {
    let slope = |p: Vec3| {
        let e = 0.004;
        let d = |a: Vec3| field(p + a * e) - field(p - a * e);
        Vec3::new(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)) / (2. * e)
    };
    let n: UVec3 = ((hi - lo) / voxel).ceil().as_uvec3() + 1;
    let at = |c: UVec3| lo + c.as_vec3() * voxel;
    let id = |c: UVec3| (c.x + n.x * (c.y + n.y * c.z)) as usize;
    let cells = |to: UVec3, from: u32| {
        (from..to.z).flat_map(move |z| {
            (from..to.y).flat_map(move |y| (from..to.x).map(move |x| UVec3::new(x, y, z)))
        })
    };
    let value: Vec<f32> = cells(n, 0).map(|c| field(at(c))).collect();
    let mut out = Surface::default();
    let mut vertex = vec![u32::MAX; value.len()];
    for c in cells(n - 1, 0) {
        let corner = |i: u32| c + UVec3::new(i & 1, i >> 1 & 1, i >> 2 & 1);
        let (mut sum, mut count) = (Vec3::ZERO, 0.);
        for a in 0..8u32 {
            for axis in (0..3).filter(|axis| a >> axis & 1 == 0) {
                let (p, q) = (corner(a), corner(a | 1 << axis));
                let (vp, vq) = (value[id(p)], value[id(q)]);
                if (vp < 0.) != (vq < 0.) {
                    sum += at(p).lerp(at(q), vp / (vp - vq));
                    count += 1.;
                }
            }
        }
        if count > 0. {
            let mut p = sum / count;
            for _ in 0..4 {
                let g = slope(p);
                p -= g * field(p) / g.length_squared().max(1e-3);
            }
            vertex[id(c)] = out.positions.len() as u32;
            out.normals.push(slope(p).normalize());
            out.positions.push(p);
        }
    }
    const QUADS: [(UVec3, [UVec3; 4]); 3] = {
        const fn v(x: u32, y: u32, z: u32) -> UVec3 {
            UVec3::new(x, y, z)
        }
        [
            (v(1, 0, 0), [v(0, 1, 1), v(0, 0, 1), v(0, 0, 0), v(0, 1, 0)]),
            (v(0, 1, 0), [v(1, 0, 1), v(1, 0, 0), v(0, 0, 0), v(0, 0, 1)]),
            (v(0, 0, 1), [v(1, 1, 0), v(0, 1, 0), v(0, 0, 0), v(1, 0, 0)]),
        ]
    };
    for c in cells(n - 1, 1) {
        for (step, quad) in QUADS {
            let inside = value[id(c)] < 0.;
            if inside != (value[id(c + step)] < 0.) {
                // the quad looks along `step`; the skin must look from the inside out
                let i = quad.map(|o| vertex[id(c - o)]);
                out.indices.extend(if inside {
                    [i[0], i[1], i[2], i[0], i[2], i[3]]
                } else {
                    [i[0], i[2], i[1], i[0], i[3], i[2]]
                });
            }
        }
    }
    out
}
