#![allow(dead_code)]
use glam::{Vec2, Vec3};
use neko_slime::*;

pub fn figure(cells: &[(i32, i32)], joints: &[(usize, usize)]) -> Figure {
    let cells: Vec<_> = cells
        .iter()
        .map(|c| Vec2::new(c.0 as f32, c.1 as f32))
        .collect();
    Figure::new(&cells, joints)
}

type Cells = &'static [(i32, i32)];
pub const CATS: [(Cells, &[(usize, usize)]); 8] = [
    (&[(0, 0), (0, 1), (1, 0)], &[(0, 1), (0, 2)]),
    (&[(0, 0)], &[]),
    (&[(0, 0), (0, 1)], &[(0, 1)]),
    (&[(0, 0), (0, 1), (-1, 1)], &[(0, 1), (1, 2)]),
    (&[(0, 0)], &[]),
    (&[(0, 0), (1, 0), (2, 0)], &[(0, 1), (1, 2)]),
    (&[(0, 0), (0, 1)], &[(0, 1)]),
    (&[(0, 0)], &[]),
];
/// A finished puzzle made of these cats, all in their first orientation.
pub const FULL: [(f32, f32); 8] = [
    (-1.5, -1.5),
    (1.5, -1.5),
    (-0.5, 0.5),
    (1.5, 0.5),
    (-1.5, 1.5),
    (-0.5, -0.5),
    (9., 9.),
    (0.5, -1.5),
];
/// Places on the table.
pub const TABLE: [(f32, f32); 8] = [
    (-4.45, 0.55),
    (-3.60, 2.85),
    (3.35, -1.75),
    (4.45, -0.45),
    (-3.35, 1.75),
    (2.98, 1.75),
    (-3.35, -1.60),
    (3.60, 2.85),
];
pub const CLOTH: f32 = -0.14;

/// The orientation `quarters` turns clockwise from the first one.
pub fn turned(cat: usize, quarters: i32) -> Figure {
    let (cells, joints) = CATS[cat];
    let cells: Vec<_> = cells
        .iter()
        .map(|c| (0..quarters.rem_euclid(4)).fold(*c, |(x, y), _| (-y, x)))
        .collect();
    figure(&cells, joints)
}

pub fn spot(at: (f32, f32), y: f32) -> Vec3 {
    Vec3::new(at.0, y, at.1)
}

pub fn body(cat: usize, home: Vec3) -> Body {
    Body::new(turned(cat, 0), home, cat as f32 * 1.7)
}

/// Deepest overlap between any two cats, and of any cat with the walls.
pub fn deepest(h: &Herd) -> (f32, f32, (usize, usize)) {
    let b = &h.bodies;
    let mut cats = (0f32, (0, 0));
    for i in 0..b.len() {
        for j in i + 1..b.len() {
            let d = overlap(&b[i], &b[j]);
            if d > cats.0 {
                cats = (d, (i, j));
            }
        }
    }
    (cats.0, b.iter().map(into_walls).fold(0., f32::max), cats.1)
}
