//! A player in a hurry: takes a cat before the last one has landed, taps, turns in the air, lets go at once.
//! Whatever happens, everybody ends up lying at home and in shape.
mod common;
use common::*;
use glam::Vec3;
use neko_slime::*;

struct Table {
    herd: Herd,
    home: Vec<Vec3>,
    turn: Vec<i32>,
}

impl Table {
    /// `boxed`: these cats live in the box, the others on the table.
    fn new(boxed: impl Fn(usize) -> bool) -> Self {
        let home: Vec<_> = (0..8)
            .map(|i| {
                if boxed(i) && i != 6 {
                    spot(FULL[i], 0.)
                } else {
                    spot(TABLE[i], CLOTH)
                }
            })
            .collect();
        Self {
            herd: Herd::new((0..8).map(|i| body(i, home[i])).collect()),
            home,
            turn: vec![0; 8],
        }
    }

    fn run(&mut self, seconds: f32, fps: f32) {
        for _ in 0..(seconds * fps).ceil() as u32 {
            self.herd.advance(1. / fps);
        }
    }

    fn check(&self, what: &str) {
        for i in 0..8 {
            let b = &self.herd.bodies[i];
            assert!(
                !self.herd.busy(i),
                "{what}: cat {i} hangs in the air at {}",
                b.lowest()
            );
            assert!(
                b.spin.abs() < 0.01,
                "{what}: cat {i} is stuck half way round, {}",
                b.spin
            );
            for (n, r) in b.nodes.iter().zip(&b.figure.nodes) {
                let off = n.p.distance(self.home[i] + *r);
                assert!(off < 0.06, "{what}: cat {i} lies {off} away");
            }
        }
    }
}

#[test]
fn everybody_lands_after_a_hurry() {
    for seed in 1..400u32 {
        let mut dice = Dice(0x1000_0001u32.wrapping_mul(seed) | 1);
        let inside = dice.below(256);
        let mut t = Table::new(|i| inside >> i & 1 == 1);
        let fps = [30., 60., 144., 240.][dice.below(4)];
        for _ in 0..14 {
            let cat = dice.below(8);
            let node = dice.below(t.herd.bodies[cat].nodes.len());
            t.herd.press(cat, node);
            t.herd.grab(cat, node);
            let from = t.herd.bodies[cat].nodes[node].p;
            for _ in 0..dice.below(4) {
                let to = from.lerp(
                    Vec3::new(dice.roll() * 6. - 3., 0., dice.roll() * 5. - 2.5),
                    dice.roll(),
                );
                t.herd.drag(cat, Vec3::new(to.x, HOVER, to.z));
                if dice.roll() > 0.6 {
                    t.turn[cat] += 1;
                    t.herd.turn(cat, turned(cat, t.turn[cat]), 1);
                }
                t.run(dice.roll() * 0.25, fps);
            }
            // the way it may lie there
            let back = t.turn[cat].rem_euclid(4);
            t.turn[cat] = 0;
            if back != 0 {
                let way = (-back + 1).rem_euclid(4) - 1;
                t.herd.turn(cat, turned(cat, 0), way);
            }
            t.herd.send(cat, t.home[cat], 0.);
            t.run(dice.roll() * 0.5, fps);
        }
        t.run(3., fps);
        assert_eq!(
            t.herd.forced, 0,
            "seed {seed}, {fps} fps: somebody could not land by itself"
        );
        t.run(3., fps);
        t.check(&format!("seed {seed}, {fps} fps"));
    }
}
