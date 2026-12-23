//! The approved feel in numbers. Changing them means changing what the player has already accepted.
mod common;
use common::*;
use glam::Vec3;
use neko_slime::*;

struct Swing {
    hz: f32,
    calm: f32,
    peak: f32,
}

/// Frequency from zero crossings and the time until everything stays under 0.03.
fn read(y: &[f32]) -> Swing {
    let last = y.iter().rposition(|v| v.abs() > 0.03).unwrap_or(0);
    let cross: Vec<usize> = (1..=last.min(y.len() - 1))
        .filter(|&i| y[i - 1].signum() != y[i].signum())
        .collect();
    let hz = if cross.len() > 1 {
        (cross.len() - 1) as f32 / 2. / ((cross[cross.len() - 1] - cross[0]) as f32 * STEP)
    } else {
        0.
    };
    Swing {
        hz,
        calm: last as f32 * STEP,
        peak: y.iter().fold(0., |m, v| m.max(v.abs())),
    }
}

/// A press on the head, compared with an untouched twin to remove the breathing.
fn pressed(cat: usize) -> Swing {
    let (mut a, mut twin) = (body(cat, Vec3::ZERO), body(cat, Vec3::ZERO));
    let mut head = vec![];
    for k in 0..2400 {
        let t = k as f32 * STEP;
        if k == 240 {
            a.poke(0, 0.56);
        }
        a.step(STEP, t);
        twin.step(STEP, t);
        if k >= 240 {
            head.push(a.nodes[0].s - twin.nodes[0].s);
        }
    }
    read(&head)
}

/// The hand shoves a held cat by one cell and stops.
fn shoved(cat: usize) -> Swing {
    let mut b = body(cat, Vec3::ZERO);
    let mut lean = vec![];
    for k in 0..2400 {
        let t = k as f32 * STEP;
        let u = ((t - 1.) / 0.35).clamp(0., 1.);
        b.held = Some((0, Vec3::new(u * u * (3. - 2. * u), 0.6, 0.)));
        b.step(STEP, t);
        if t > 1.35 {
            lean.push(b.nodes[0].lean.x);
        }
    }
    read(&lean)
}

#[test]
fn bigger_cats_move_slower() {
    let squash = [(1.95, 2.20), (1.70, 1.90), (1.35, 1.60)];
    let sway = [(1.55, 1.80), (1.15, 1.32), (0.95, 1.15)];
    for (cat, (cells, _)) in CATS.iter().enumerate() {
        let i = cells.len() - 1;
        let (p, s) = (pressed(cat), shoved(cat));
        println!(
            "cat {cat}, {} cells: squash {:.2} Hz, calm {:.2} s, depth {:.2}; sway {:.2} Hz, calm {:.2} s, lean {:.2}",
            cells.len(),
            p.hz,
            p.calm,
            p.peak,
            s.hz,
            s.calm,
            s.peak
        );
        assert!(p.hz > squash[i].0 && p.hz < squash[i].1, "squash {}", p.hz);
        assert!(s.hz > sway[i].0 && s.hz < sway[i].1, "sway {}", s.hz);
        assert!((0.7..1.6).contains(&p.calm), "calm after {}", p.calm);
        assert!(p.peak > 0.15 && p.peak < 0.45, "depth {}", p.peak);
    }
}

/// How much every cat in a row shakes after the first one is pressed or dropped.
fn row(homes: &[f32], long: bool, drop: bool) -> Vec<f32> {
    let make = || {
        let bodies = homes
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let f = if long {
                    figure(&[(0, 0), (0, 1), (0, 2)], &[(0, 1), (1, 2)])
                } else {
                    figure(&[(0, 0)], &[])
                };
                Body::new(f, Vec3::new(*x, 0., -0.5), i as f32 * 1.7)
            })
            .collect();
        Herd::new(bodies)
    };
    let (mut a, mut twin) = (make(), make());
    if drop {
        for n in &mut a.bodies[0].nodes {
            n.p.y = 0.62;
        }
    }
    let mut peak = vec![(0f32, 0f32); homes.len()];
    for k in 0..1440 {
        if k == 24 && !drop {
            a.press(0, 0);
        }
        a.advance(STEP * 1.0001);
        twin.advance(STEP * 1.0001);
        for (i, p) in peak.iter_mut().enumerate() {
            for (x, y) in a.bodies[i].nodes.iter().zip(&twin.bodies[i].nodes) {
                p.0 = p.0.max((x.s - y.s).abs());
                p.1 = p.1.max(x.lean.distance(y.lean));
            }
        }
    }
    peak.iter().map(|p| p.0 + p.1).collect()
}

#[test]
fn every_next_cat_shakes_about_half_as_much() {
    let line = [-1.5, -0.5, 0.5, 1.5];
    for (long, drop) in [(false, false), (false, true), (true, false)] {
        let shake = row(&line, long, drop);
        println!("long {long}, drop {drop}: {shake:.3?}");
        for w in shake.windows(2) {
            assert!(w[1] < w[0] * 0.72 && w[1] > w[0] * 0.25, "{shake:?}");
        }
    }
}

#[test]
fn a_gap_stops_the_knock() {
    let shake = row(&[-1.5, -0.5, 1.5], false, false);
    println!("gap: {shake:.3?}");
    assert!(shake[1] > 0.05 && shake[2] < 0.001, "{shake:?}");
}
