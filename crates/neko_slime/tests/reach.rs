//! The boxes around a cat hold all of it, whatever it does: the picture behind it is copied only there.
mod common;
use common::*;
use glam::{Quat, Vec2, Vec3};
use neko_slime::*;

fn inside(all: &[[Vec3; 2]], p: Vec3) -> bool {
    all.iter()
        .any(|[lo, hi]| p.cmpge(*lo).all() && p.cmple(*hi).all())
}

/// How deep the body reaches out of its boxes.
fn outside(body: &Body, boxes: &[[Vec3; 2]]) -> f32 {
    let (lo, hi) = boxes.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), b| {
        (lo.min(b[0]), hi.max(b[1]))
    });
    let (lo, hi) = (lo - 0.25, hi + 0.25);
    let pose = body.pose();
    let n = ((hi - lo) / 0.09).ceil().as_uvec3();
    let mut worst = 0f32;
    for x in 0..=n.x {
        for y in 0..=n.y {
            for z in 0..=n.z {
                let p = lo + Vec3::new(x as f32, y as f32, z as f32) * 0.09;
                if !inside(boxes, p) {
                    worst = worst.max(-pose.distance(p));
                }
            }
        }
    }
    worst
}

#[test]
fn boxes_hold_a_cat_that_is_dragged_turned_and_dropped() {
    let bodies = (0..CATS.len())
        .map(|i| Body::new(turned(i, 0), spot(TABLE[i], CLOTH), i as f32))
        .collect();
    let mut herd = Herd::new(bodies);
    let mut dice = Dice(0x5EED);
    let mut turns = [0; CATS.len()];
    for moment in 0..90 {
        let cat = dice.below(CATS.len());
        match moment % 6 {
            0 => herd.grab(cat, 0),
            1 => {
                turns[cat] += 1;
                herd.turn(cat, turned(cat, turns[cat]), 1);
            }
            2 => herd.press(cat, 0),
            3 => herd.send(cat, spot(TABLE[cat], CLOTH), 0.),
            _ => {}
        }
        for _ in 0..4 {
            let way = Vec3::new(dice.roll() * 8. - 4., HOVER, dice.roll() * 6. - 3.);
            herd.drag(cat, way);
            herd.advance(STEP * 5.);
        }
        for i in 0..CATS.len() {
            let mut piece = Piece::default();
            piece.set_figure(&herd.bodies[i].figure, 0.);
            piece.set_pose(&herd, i);
            let out = outside(&herd.bodies[i], &piece.reach());
            assert!(out < 0.01, "cat {i} is {out} out of its boxes at {moment}");
        }
    }
}

#[test]
fn a_box_holds_a_portrait_cat_that_leans_and_jumps() {
    let loaf = Loaf {
        half: Vec2::new(0.80, 0.66),
        tall: 1.10,
        ear: (
            Vec3::new(0.400, 0.850, -0.05),
            Vec3::new(0.475, 1.120, -0.08),
            0.215,
            0.090,
        ),
        face: 1.40,
    };
    let skin = loaf.mesh(0.08).positions;
    let mut dice = Dice(0xCA7);
    let mut any = |lo: f32, hi: f32| lo + (hi - lo) * dice.roll();
    for _ in 0..200 {
        let (size, tall, angle) = (any(0.2, 1.1), any(0.45, 1.4), any(-3., 3.));
        let (girth, foot) = (tall.powf(-0.5).min(1.42), Vec3::new(any(-2., 2.), 0.4, 0.));
        let lean = Vec2::new(any(-0.1, 0.1), any(-0.1, 0.1));
        let mut piece = Piece::default();
        piece.set_loaf(&loaf, size, 0.);
        piece.set_body(foot, tall, lean, girth, 0.);
        piece.tilt(angle);
        let boxes = piece.reach();
        for v in &skin {
            // `deform` of the shader
            let v = *v * size;
            let k = (v.y / (loaf.tall * size)).clamp(0., 1.3);
            let g = girth * (1. + (1. - tall) * 0.9 * (0.55 - k));
            let bend = lean * k * k;
            let u = Vec3::new(v.x * g + bend.x, v.y * tall, v.z * g + bend.y);
            let p = foot + Quat::from_rotation_z(angle) * u;
            assert!(inside(&boxes, p), "{p} is out of {boxes:?}");
        }
    }
}
