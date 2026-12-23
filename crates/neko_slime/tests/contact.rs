//! Nobody passes through anybody, whatever the player does.
mod common;
use common::*;
use glam::{Vec2, Vec3};
use neko_slime::*;

/// A tenth of a cell is visible, a fiftieth is not.
const ALLOWED: f32 = 0.02;

struct Watch {
    herd: Herd,
    worst: (f32, f32, (usize, usize)),
    name: &'static str,
}

impl Watch {
    fn new(name: &'static str, places: impl Fn(usize) -> Vec3) -> Self {
        let bodies = (0..8).map(|i| body(i, places(i))).collect();
        Self {
            herd: Herd::new(bodies),
            worst: (0., 0., (0, 0)),
            name,
        }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 30.) as u32 {
            self.herd.advance(1. / 30.);
            let d = deepest(&self.herd);
            if d.0 > self.worst.0 {
                (self.worst.0, self.worst.2) = (d.0, d.2);
            }
            self.worst.1 = self.worst.1.max(d.1);
        }
    }

    fn done(self) {
        let (cats, wall, pair) = self.worst;
        println!(
            "{}: cats {cats:.3} ({} and {}), walls {wall:.3}",
            self.name, pair.0, pair.1
        );
        assert!(cats < ALLOWED && wall < ALLOWED, "too deep");
    }
}

fn full(i: usize) -> Vec3 {
    if i == 6 { table(6) } else { spot(FULL[i], 0.) }
}
fn table(i: usize) -> Vec3 {
    spot(TABLE[i], CLOTH)
}

#[test]
fn random_presses_in_a_full_box() {
    let mut w = Watch::new("presses", full);
    let mut dice = Dice(0x1234_5678);
    for _ in 0..32 {
        let cat = dice.below(8);
        let node = dice.below(w.herd.bodies[cat].nodes.len());
        w.herd.press(cat, node);
        w.run(0.25);
    }
    w.done();
}

#[test]
fn everybody_flies_to_the_table_at_once() {
    let mut w = Watch::new("reset", full);
    for i in 0..8 {
        if i != 6 {
            w.herd.send(i, table(i), i as f32 * 0.08);
        }
    }
    w.run(5.);
    for i in 0..8 {
        assert!(!w.herd.busy(i), "cat {i} is still flying");
        let left = w.herd.bodies[i].nodes[0].p.distance(table(i));
        assert!(left < 0.05, "cat {i} stopped {left} away from its place");
    }
    w.done();
}

#[test]
fn everybody_flies_into_the_box_at_once() {
    let mut w = Watch::new("fill", table);
    for i in 0..8 {
        w.herd.send(i, full(i), i as f32 * 0.08);
    }
    w.run(5.);
    for (i, b) in w.herd.bodies.iter().enumerate() {
        let left = b.nodes[0].p.distance(full(i));
        assert!(left < 0.05, "cat {i} stopped {left} away from its place");
    }
    w.done();
}

#[test]
fn a_careless_hand_with_turns() {
    let mut w = Watch::new(
        "hand",
        |i| if i == 5 || i == 7 { table(i) } else { full(i) },
    );
    let mut dice = Dice(0x0BAD_CA75);
    let mut turn = [0i32; 8];
    for round in 0..10 {
        let cat = [5, 7, 3, 0, 2][round % 5];
        let start = w.herd.bodies[cat].home;
        let node = dice.below(w.herd.bodies[cat].nodes.len());
        w.herd.grab(cat, node);
        let first = turn[cat];
        for _ in 0..5 {
            let to = Vec2::new(dice.roll() * 8. - 4., dice.roll() * 6. - 3.);
            w.herd.drag(cat, Vec3::new(to.x, HOVER, to.y));
            if dice.roll() > 0.5 {
                turn[cat] += 1;
                w.herd.turn(cat, turned(cat, turn[cat]), 1);
            }
            w.run(0.2);
        }
        // the drop is refused: back to where it was, the way it was
        w.herd.turn(cat, turned(cat, first), first - turn[cat]);
        turn[cat] = first;
        w.herd.send(cat, start, 0.);
        w.run(1.3);
        assert!(!w.herd.busy(cat), "cat {cat} did not come back");
    }
    w.done();
}

#[test]
fn a_turned_cat_ends_exactly_in_its_new_shape() {
    let far = Vec3::X * 20.; // away from the box
    for cat in 0..8 {
        let mut h = Herd::new(vec![body(cat, far)]);
        h.grab(0, 0);
        h.drag(0, far + Vec3::Y * HOVER);
        h.advance(0.1);
        for q in 1..=3 {
            h.turn(0, turned(cat, q), 1);
            h.advance(0.05);
        }
        h.send(0, far, 0.);
        for _ in 0..180 {
            h.advance(1. / 60.);
        }
        for (n, r) in h.bodies[0].nodes.iter().zip(&turned(cat, 3).nodes) {
            assert!(n.p.distance(far + *r) < 0.01, "cat {cat}: {} vs {r}", n.p);
        }
    }
}
