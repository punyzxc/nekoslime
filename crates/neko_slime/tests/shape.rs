mod common;
use common::*;
use glam::Vec3;
use neko_slime::*;

#[test]
fn meshes_are_closed_and_lie_on_the_surface() {
    for cat in [0, 1, 2, 3, 5] {
        for q in 0..4 {
            let f = turned(cat, q);
            let m = f.mesh(0.05);
            let b = Body::new(f, Vec3::ZERO, 0.);
            let pose = b.pose();
            let worst = m
                .positions
                .iter()
                .map(|p| pose.distance(*p).abs())
                .fold(0., f32::max);
            assert!(worst < 0.004, "cat {cat}: a vertex is {worst} off");
            let mut edges = std::collections::HashMap::new();
            for t in m.indices.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
                }
            }
            assert!(edges.values().all(|n| *n == 0), "cat {cat} has holes");
            let triangles = m.indices.len() / 3;
            assert!(
                triangles <= 8000,
                "cat {cat}: {triangles} triangles are too many"
            );
        }
    }
}

#[test]
fn the_pointer_finds_the_nearest_cat() {
    let h = Herd::new(vec![body(1, Vec3::ZERO), body(1, Vec3::new(0., 0., 1.))]);
    let dir = Vec3::new(0., -1., -1.).normalize();
    let from = Vec3::new(0., 0.4, 1.) - dir * 10.;
    let (cat, t) = h.pick(from, dir).unwrap();
    assert_eq!(cat, 1);
    assert!((from + dir * t).y > 0.3);
    assert!(h.pick(from + Vec3::X * 3., dir).is_none());
}

#[test]
fn shaders_and_code_agree() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/shaders/field.wesl"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let k = KEY_DIR;
    let key = format!(
        "KEY_DIR: vec3<f32> = vec3({:.4}, {:.4}, {:.4})",
        k.x, k.y, k.z
    );
    assert!(text.contains(&key), "the lamp stands elsewhere: {key}");
    let wall = format!("WALL: vec3<f32> = vec3({WALL_INNER:.2}, {WALL_OUTER:.2}, {WALL_TOP:.2})");
    assert!(text.contains(&wall), "the box has other walls: {wall}");
    for part in ["vec3(e.x, 0.46, -0.205)", "ear.r1, ear.r2), 0.070)"] {
        assert!(text.contains(part), "the ears differ: {part}");
    }
    // every field of the shader struct is made of vec4, so its size is easy to count
    let start = text.find("struct Piece {").unwrap();
    let body = &text[start..start + text[start..].find('}').unwrap()];
    let vectors: usize = body
        .lines()
        .filter_map(|l| l.split("//").next())
        .filter(|l| l.contains("vec4<f32>"))
        .map(|l| match l.split_once("array<vec4<f32>, ") {
            Some((_, n)) => n.split('>').next().unwrap().parse().unwrap(),
            None => 1,
        })
        .sum();
    assert_eq!(vectors * 16, size_of::<Piece>());
}
