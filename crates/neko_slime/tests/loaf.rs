//! Portrait cats: the mesh is closed, and a pile stays a pile.
use glam::{Vec2, Vec3};
use neko_slime::*;

const BIG: Loaf = Loaf {
    half: Vec2::new(0.95, 0.70),
    tall: 0.80,
    ear: (
        Vec3::new(0.50, 0.60, -0.05),
        Vec3::new(0.62, 0.92, -0.08),
        0.20,
        0.07,
    ),
    face: 2.2,
};

fn dot() -> Figure {
    Figure::new(&[Vec2::ZERO], &[])
}

#[test]
fn a_bun_is_closed_and_smooth() {
    let m = BIG.mesh(0.06);
    let mut edges = std::collections::HashMap::new();
    for t in m.indices.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
        }
    }
    assert!(
        !edges.is_empty() && edges.values().all(|n| *n == 0),
        "it has holes"
    );
    let worst = m
        .positions
        .iter()
        .map(|p| BIG.distance(*p).abs())
        .fold(0., f32::max);
    assert!(worst < 0.004, "a vertex is {worst} off");
}

#[test]
fn steps_through_a_bun_never_jump_over_its_skin() {
    // what the shader relies on: inside, the field never promises more room than there is
    for (x, z) in [(0., 0.), (0.4, 0.1), (0.7, 0.2), (0.2, 0.5)] {
        for i in 1..16 {
            let p = Vec3::new(x, i as f32 * 0.05, z);
            let deep = -BIG.distance(p);
            for d in [
                Vec3::X,
                Vec3::NEG_X,
                Vec3::Y,
                Vec3::NEG_Y,
                Vec3::Z,
                Vec3::NEG_Z,
            ] {
                assert!(
                    deep <= 0. || BIG.distance(p + d * deep * 0.9) < 0.03,
                    "{p} promises {deep} along {d}"
                );
            }
        }
    }
}

#[test]
fn a_smaller_cat_is_the_same_cat() {
    let small = BIG.scaled(0.8);
    for p in [
        Vec3::new(0.3, 0.5, 0.2),
        Vec3::new(-0.6, 0.9, -0.1),
        Vec3::new(1.4, 0.2, 0.),
    ] {
        let (a, b) = (small.distance(p * 0.8), BIG.distance(p) * 0.8);
        assert!((a - b).abs() < 0.02, "{p}: {a} and {b}");
    }
    let tallest = |l: &Loaf| {
        let points = l.mesh(0.06).positions;
        points.iter().map(|p| p[1]).fold(0., f32::max)
    };
    assert!((tallest(&small) - tallest(&BIG) * 0.8).abs() < 0.02);
}

#[test]
fn a_pressed_pile_wobbles_and_calms_down() {
    let seat = Vec3::new(0.2, 0.70, 0.);
    let bodies = vec![Body::new(dot(), Vec3::ZERO, 0.), Body::new(dot(), seat, 1.)];
    let mut h = Herd::pile(bodies, vec![seat], 0.80);
    h.press(0, 0);
    let mut lowest = f32::MAX;
    for _ in 0..120 {
        h.advance(1. / 60.);
        lowest = lowest.min(h.bodies[1].nodes[0].p.y);
    }
    assert!(lowest < 0.66, "the rider did not feel the press: {lowest}");
    for _ in 0..400 {
        h.advance(1. / 60.);
    }
    let left = h.bodies[1].nodes[0].p.distance(seat);
    assert!(left < 0.04, "the rider ended {left} away from its seat");
    assert!(h.bodies.iter().all(|b| b.nodes[0].live < 0.1));
}
