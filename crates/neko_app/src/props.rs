//! Shapes and pictures of the room that are made by code instead of being loaded.
use bevy::{
    asset::RenderAssetUsages,
    image::{
        CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
        ImageSamplerDescriptor, ImageType,
    },
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::*,
};
use neko_slime::{Dice, KEY_DIR};
use std::path::Path;

/// Mesh of a cat from its resting surface.
pub fn cat(s: neko_slime::Surface) -> Mesh {
    let uv = vec![[0f32; 2]; s.positions.len()];
    let white = vec![[1f32; 4]; uv.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, s.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, white)
    .with_inserted_indices(Indices::U32(s.indices))
}

/// Box with rounded edges.
pub fn rbox(size: Vec3, r: f32) -> Mesh {
    let n = 10u32;
    let h = size / 2.;
    let (mut p, mut nn, mut ix) = (vec![], vec![], vec![]);
    for (f, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::Y, Vec3::X),
    ] {
        let b = p.len() as u32;
        let k = n / 2;
        let cut = |i: u32, half: f32| {
            if i <= k {
                -half + r * (i as f32 / k as f32)
            } else {
                half - r * ((n + 1 - i) as f32 / k as f32)
            }
        };
        for i in 0..=n + 1 {
            for j in 0..=n + 1 {
                let q = f * h + u * cut(i, (u * h).length()) + v * cut(j, (v * h).length());
                let c = q.clamp(-h + r, h - r);
                let d = (q - c).normalize();
                p.push(c + d * r);
                nn.push(d);
            }
        }
        let w = n + 2;
        for i in 0..=n {
            for j in 0..=n {
                let a = b + i * w + j;
                ix.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
            }
        }
    }
    finish(p, nn, ix)
}
/// Surface of revolution from (radius, height) points.
pub fn lathe(prof: &[(f32, f32)]) -> Mesh {
    let seg = 64u32;
    let m = prof.len() as u32;
    let (mut p, mut nn, mut ix) = (vec![], vec![], vec![]);
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        for j in 0..prof.len() {
            let (a0, b0) = (prof[j.saturating_sub(1)], prof[(j + 1).min(prof.len() - 1)]);
            let t = Vec2::new(b0.0 - a0.0, b0.1 - a0.1).normalize_or_zero();
            p.push(Vec3::new(
                prof[j].0 * a.cos(),
                prof[j].1,
                prof[j].0 * a.sin(),
            ));
            nn.push(Vec3::new(t.y * a.cos(), -t.x, t.y * a.sin()).normalize_or(Vec3::Y));
        }
    }
    for i in 0..seg {
        for j in 0..m - 1 {
            let a = i * m + j;
            ix.extend([a, a + 1, a + m, a + m, a + 1, a + m + 1]);
        }
    }
    finish(p, nn, ix)
}
/// A round wire that goes through all the points.
pub fn wire(points: &[Vec3], r: f32) -> Mesh {
    const SIDES: u32 = 7;
    let (mut p, mut nn, mut ix) = (vec![], vec![], vec![]);
    for (i, at) in points.iter().enumerate() {
        let (a, b) = (
            points[i.saturating_sub(1)],
            points[(i + 1).min(points.len() - 1)],
        );
        let along = (b - a).normalize_or(Vec3::X);
        let side = along.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = side.cross(along);
        for k in 0..SIDES {
            let t = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            let out = side * t.cos() + up * t.sin();
            p.push(*at + out * r);
            nn.push(out);
        }
    }
    for i in 0..points.len() as u32 - 1 {
        for k in 0..SIDES {
            let (a, b) = (i * SIDES + k, i * SIDES + (k + 1) % SIDES);
            ix.extend([a, a + SIDES, b, b, a + SIDES, b + SIDES]);
        }
    }
    finish(p, nn, ix)
}

/// A flat square for a soft glow. UV: 0..1 across it, and the number of the glow is added to the first one.
pub fn halo(size: f32, own: f32) -> Mesh {
    let half = size / 2.;
    let corner = |x: f32, y: f32| Vec3::new(x * half, y * half, 0.);
    let p = vec![
        corner(-1., -1.),
        corner(1., -1.),
        corner(1., 1.),
        corner(-1., 1.),
    ];
    // whole parts tell which glow it is, the rest is the place in it
    let k = (own * 100.).round() * 2.;
    let uv = vec![[k, 0.], [k + 1., 0.], [k + 1., 1.], [k, 1.]];
    finish(p, vec![Vec3::Z; 4], vec![0, 1, 2, 0, 2, 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

pub fn merged(things: impl IntoIterator<Item = (Mesh, Transform)>) -> Option<Mesh> {
    things
        .into_iter()
        .map(|(mesh, at)| mesh.transformed_by(at))
        .reduce(|mut all, one| {
            // all of them have the same attributes, so nothing can go wrong here
            let _ = all.merge(&one);
            all
        })
}

/// Many small things with the same paint as one mesh. `mark` goes to all points of a thing, the shader reads it as UV.
pub fn together(things: impl IntoIterator<Item = (Mesh, Transform, Vec2)>) -> Option<Mesh> {
    merged(things.into_iter().map(|(mesh, at, mark)| {
        let n = mesh.count_vertices();
        let marks = vec![mark.to_array(); n];
        let mesh = mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, marks);
        (mesh, at)
    }))
}

fn finish(p: Vec<Vec3>, nn: Vec<Vec3>, ix: Vec<u32>) -> Mesh {
    let uv = vec![[0f32; 2]; p.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nn)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(ix))
}

/// What the cats reflect.
#[derive(Clone, Copy, PartialEq)]
pub enum Studio {
    /// A broad amber lamp behind left, a cool paned window behind right.
    Table,
    /// The same window, but the lamp stands on the right at the height of the cats.
    Room,
}

/// Reflection environment: a lamp and a window in a dark room.
pub fn studio(which: Studio) -> Image {
    let s = 256usize;
    let mut data = Vec::with_capacity(s * s * 6 * 8);
    let room = which == Studio::Room;
    let key = if room {
        Vec3::new(0.95, 0.10, -0.16).normalize()
    } else {
        KEY_DIR
    };
    let win = Vec3::new(0.6623, 0.5298, -0.5298);
    let r = win.cross(Vec3::Y).normalize();
    let u = r.cross(win);
    for face in 0..6 {
        for y in 0..s {
            for x in 0..s {
                let (a, b) = (
                    (x as f32 + 0.5) / s as f32 * 2. - 1.,
                    (y as f32 + 0.5) / s as f32 * 2. - 1.,
                );
                let d = match face {
                    0 => Vec3::new(1., -b, -a),
                    1 => Vec3::new(-1., -b, a),
                    2 => Vec3::new(a, 1., b),
                    3 => Vec3::new(a, -1., -b),
                    4 => Vec3::new(a, -b, 1.),
                    _ => Vec3::new(-a, -b, -1.),
                }
                .normalize()
                    * Vec3::new(1., 1., -1.); // cubemaps are sampled with z mirrored
                let mut c = Vec3::new(0.090, 0.056, 0.090)
                    .lerp(Vec3::new(0.150, 0.118, 0.230), d.y * 0.5 + 0.5);
                let k = d.dot(key);
                c += Vec3::new(1., 0.70, 0.50)
                    * (if room { 15. } else { 26. } * (-(1. - k) / 0.035).exp()
                        + 1.6 * k.max(0.).powf(5.));
                let z = d.dot(win);
                if z > 0. {
                    let (px, py) = (d.dot(r) / z, d.dot(u) / z);
                    let inside = |v: f32, h: f32| ((h - v.abs()) / 0.10).clamp(0., 1.);
                    let bar = |v: f32| ((v.abs() - 0.022) / 0.03).clamp(0., 1.);
                    c += Vec3::new(0.76, 0.80, 1.0)
                        * (7. * inside(px, 0.36) * inside(py, 0.46) * bar(px) * bar(py - 0.12)
                            + 0.5 * z.powf(5.));
                }
                for v in [c.x, c.y, c.z, 1.] {
                    data.extend_from_slice(&half::f16::from_f32(v).to_le_bytes());
                }
            }
        }
    }
    let mut im = Image::new(
        Extent3d {
            width: s as u32,
            height: s as u32,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    im.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    im
}

/// The wall of the box in one piece: `inner` and `outer` are half sizes, `round` the corner radii inside and outside.
pub fn frame(inner: f32, outer: f32, round: (f32, f32), y: (f32, f32), bevel: f32) -> Mesh {
    const CORNER: usize = 10;
    const ARC: usize = 6;
    let wide = outer - inner;
    // the section from the inner foot over the top to the outer foot: offset, height, normal
    let mut section = vec![(0., y.0, Vec2::new(-1., 0.))];
    for (from, x) in [(0., bevel), (1., wide - bevel)] {
        for i in 0..=ARC {
            let a = (i as f32 / ARC as f32 + from) * std::f32::consts::FRAC_PI_2;
            let n = Vec2::new(-a.cos(), a.sin());
            section.push((x + n.x * bevel, y.1 - bevel + n.y * bevel, n));
        }
    }
    section.push((wide, y.0, Vec2::new(1., 0.)));
    let mut path = vec![];
    for q in 0..4 {
        for i in 0..=CORNER {
            let a = (q as f32 + i as f32 / CORNER as f32) * std::f32::consts::FRAC_PI_2;
            let mid = (q as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
            let corner = Vec2::new(mid.cos().signum(), mid.sin().signum());
            path.push((Vec2::new(a.cos(), a.sin()), corner));
        }
    }
    let (mut positions, mut normals, mut indices) = (vec![], vec![], vec![]);
    for (dir, corner) in &path {
        for (off, h, n) in &section {
            let k = off / wide;
            let r = round.0 + (round.1 - round.0) * k;
            let at = *corner * (inner + off - r) + *dir * r;
            positions.push(Vec3::new(at.x, *h, at.y));
            normals.push(Vec3::new(dir.x * n.x, n.y, dir.y * n.x));
        }
    }
    let (rows, cols) = (path.len() as u32, section.len() as u32);
    for i in 0..rows {
        for j in 0..cols - 1 {
            let (a, b) = (i * cols + j, (i + 1) % rows * cols + j);
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    finish(positions, normals, indices)
}

/// A cloth over a table with round corners. `half` is the size of the table; the hem hangs in soft waves. UV: the flat pattern.
pub fn cloth(half: Vec2, corner: f32, hang: f32) -> Mesh {
    const STEP: f32 = 0.16;
    const BEND: f32 = 0.30;
    let full = half + Vec2::splat(hang);
    let (nx, ny) = ((full.x * 2. / STEP) as u32, (full.y * 2. / STEP) as u32);
    let place = |u: Vec2| {
        let q = u.abs() - half + Vec2::splat(corner);
        let d = q.max(Vec2::ZERO).length() + q.max_element().min(0.) - corner;
        if d <= 0. {
            return Vec3::new(u.x, 0., u.y);
        }
        let out = if q.min_element() > 0. {
            q.normalize() * u.signum()
        } else if q.x > q.y {
            Vec2::new(u.x.signum(), 0.)
        } else {
            Vec2::new(0., u.y.signum())
        };
        let a = (d / BEND).min(std::f32::consts::FRAC_PI_2);
        let down = (d - BEND * std::f32::consts::FRAC_PI_2).max(0.);
        let along = u.x * 1.7 - u.y * 2.1;
        let wave = (along.sin() + 0.5 * (along * 2.3 + 1.).sin()) * 0.16 * (d / 1.2).min(1.);
        let at = u - out * d + out * (BEND * a.sin() + wave + down * 0.18);
        Vec3::new(at.x, -BEND * (1. - a.cos()) - down, at.y)
    };
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for j in 0..=ny {
        for i in 0..=nx {
            let u = Vec2::new(i as f32 / nx as f32, j as f32 / ny as f32) * 2. * full - full;
            let e = 0.02;
            let dx = place(u + Vec2::X * e) - place(u - Vec2::X * e);
            let dy = place(u + Vec2::Y * e) - place(u - Vec2::Y * e);
            positions.push(place(u));
            normals.push(dy.cross(dx).normalize_or(Vec3::Y));
            uvs.push(u.to_array());
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            let b = a + nx + 1;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    finish(positions, normals, indices).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// A pointed leaf along +Z: `l` long, `w` wide, drooping by `droop` and folded along the midrib. UV: across -1..1, along 0..1.
pub fn leaf(l: f32, w: f32, droop: f32) -> Mesh {
    let (nu, nv) = (10u32, 28u32);
    let at = |u: f32, v: f32| {
        let half = w
            * 0.5
            * (std::f32::consts::PI * v.powf(0.78))
                .sin()
                .max(0.)
                .powf(0.85);
        let x = u * half;
        Vec3::new(
            x,
            -droop * v * v + x.abs() * 0.35 + 0.01 * l * (v * 21. + u * 3.).sin() * u * u,
            v * l,
        )
    };
    let (mut p, mut n, mut uv, mut ix) = (vec![], vec![], vec![], vec![]);
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (
                i as f32 / nu as f32 * 2. - 1.,
                (j as f32 / nv as f32).clamp(0.002, 0.998),
            );
            let du = at(u + 0.02, v) - at(u - 0.02, v);
            let dv = at(u, (v + 0.01).min(1.)) - at(u, v - 0.002);
            p.push(at(u, v));
            n.push(dv.cross(du).normalize_or(Vec3::Y));
            uv.push([u, v]);
        }
    }
    let w = nu + 1;
    for j in 0..nv {
        for i in 0..nu {
            let a = j * w + i;
            ix.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(ix))
}

/// Small tiling noise that the shaders read instead of computing hashes.
pub fn noise() -> Image {
    let mut dice = Dice(0x9E37_79B9);
    let bytes = (0..256 * 256).map(|_| (dice.roll() * 256.) as u8).collect();
    let mut im = Image::new(
        Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    im
}

/// PNG from disk with a box-filtered mip chain; atlas rows are 256 px, so 5 mips never mix two planks.
pub fn texture(path: &Path, srgb: bool) -> Result<Image, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    let mut im = Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        srgb,
        sampler,
        RenderAssetUsages::RENDER_WORLD,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let (mut w, mut h) = (im.width() as usize, im.height() as usize);
    let mut all = im.data.take().unwrap_or_default();
    let mut prev = all.clone();
    let levels = 6;
    for _ in 1..levels {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |x: usize, y: usize| prev[(y * w + x) * 4 + c] as u32;
                    next[(y * nw + x) * 4 + c] = ((at(2 * x, 2 * y)
                        + at(2 * x + 1, 2 * y)
                        + at(2 * x, 2 * y + 1)
                        + at(2 * x + 1, 2 * y + 1)
                        + 2)
                        / 4) as u8;
                }
            }
        }
        all.extend_from_slice(&next);
        prev = next;
        (w, h) = (nw, nh);
    }
    im.data = Some(all);
    im.texture_descriptor.mip_level_count = levels;
    Ok(im)
}
