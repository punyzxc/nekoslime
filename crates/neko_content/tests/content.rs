use neko_content::*;
use std::path::PathBuf;

const WORLD: &str = r#"{"schema":1,"chapters":[{"id":"w","name":"W"},{"id":"later","name":"L"}]}"#;
const TABLE: &str =
    r#"{"schema":1,"tables":{"w":[{"id":"mug","at":[-4,0],"size":[0,0],"round":0.5}]}}"#;
const CATS: &str = r#"{"schema":1,"cats":[
 {"id":"dot","at_home":true,"name":"Dot","about":"round","cells":[[0,0]],"color":"FFFFFF","face":{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1}},
 {"id":"dot-two","name":"Dot","about":"round","cells":[[0,0]],"color":"FFFFFF","face":{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1}},
 {"id":"long","name":"Long","about":"long","cells":[[0,0],[1,0],[2,0]],"links":[[0,1],[1,2]],"color":"FFFFFF","face":{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1}}]}"#;

const TWICE: &str = r#"{"schema":1,"chapters":[{"id":"w","name":"W"},{"id":"w","name":"W"}]}"#;

/// A file of the game itself.
fn shipped(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

#[test]
fn every_level_belongs_to_an_island() {
    let (cats, table) = (shipped("cats.json"), shipped("table.json"));
    let level = [("home-01.json".into(), shipped("levels/home-01.json"))];
    let world = |ids: &str| format!(r#"{{"schema":1,"chapters":[{ids}]}}"#);
    let (home, later) = (
        r#"{"id":"home","name":"H"}"#,
        r#"{"id":"later","name":"L"}"#,
    );

    let c = Content::parse(&world(&format!("{home},{later}")), &cats, &table, &level).unwrap();
    assert_eq!(c.levels_of("home").collect::<Vec<_>>(), [0]);
    assert_eq!(
        c.levels_of("later").count(),
        0,
        "this island is still asleep"
    );

    let e = Content::parse(&world(later), &cats, &table, &level).unwrap_err();
    assert!(e.to_string().contains("no island `home`"), "{e}");
}

fn level(size: &str, cats: &str) -> Result<Content, ContentError> {
    let text = format!(
        r#"{{"schema":1,"id":"t","version":1,"name":"T","world":"w","size":{size},"cats":[{cats}]}}"#
    );
    Content::parse(WORLD, CATS, TABLE, &[("t.json".into(), text)])
}

#[test]
fn everything_shipped_is_valid() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
    let c = Content::read(&dir).unwrap();
    assert!(!c.levels.is_empty());
    for l in &c.levels {
        for x in -2..9 {
            let cell = neko_core::Cell::new(x, 1);
            assert_eq!(
                l.cell(l.world(cell)),
                cell,
                "cells and world positions must agree"
            );
        }
    }
}

#[test]
fn a_box_that_cannot_be_filled_is_refused() {
    let two = r#"{"cat":"dot","wait":[4,0]},{"cat":"long","wait":[4,2]}"#;
    // it can be solved, only the scene has no such box yet
    let e = level("[4,1]", two).unwrap_err();
    assert!(e.what.contains("only a 4x4 box"), "{e}");
    let e = level("[2,2]", two).unwrap_err();
    assert!(e.what.contains("cannot be filled"), "{e}");
}

#[test]
fn mistakes_are_named() {
    let cases = [
        (
            level("[4,1]", r#"{"cat":"nobody","wait":[4,0]}"#),
            "no cat `nobody`",
        ),
        (
            level(
                "[2,1]",
                r#"{"cat":"dot","wait":[4,0]},{"cat":"dot","wait":[5,0]}"#,
            ),
            "invited twice",
        ),
        (
            level(
                "[2,1]",
                r#"{"cat":"dot","wait":[4,0]},{"cat":"dot-two","wait":[4.5,0]}"#,
            ),
            "same spot",
        ),
        (
            level(
                "[2,1]",
                r#"{"cat":"dot","wait":[0,0]},{"cat":"dot-two","wait":[4.5,0]}"#,
            ),
            "inside the box",
        ),
        (
            level(
                "[2,1]",
                r#"{"cat":"dot","wait":[-4.6,0.5]},{"cat":"dot-two","wait":[4.5,0]}"#,
            ),
            "waits inside `mug`",
        ),
        (
            level("[3,1]", r#"{"cat":"dot","wait":[4,0]}"#),
            "cats cover 1 cells",
        ),
        (
            Content::parse(WORLD, r#"{"schema":2,"cats":[]}"#, TABLE, &[]),
            "schema 2 is not supported",
        ),
        (
            Content::parse(WORLD, r#"{"schema":1,"cats":[],"extra":1}"#, TABLE, &[]),
            "unknown field",
        ),
        (Content::parse(WORLD, CATS, TABLE, &[]), "no levels"),
        (
            Content::parse(WORLD, r#"{"schema":1,"cats":[]}"#, TABLE, &[]),
            "`at_home` from the start",
        ),
        (
            Content::parse(TWICE, CATS, TABLE, &[]),
            "island `w` is there twice",
        ),
    ];
    for (result, want) in cases {
        let e = result.expect_err(want).to_string();
        assert!(e.contains(want), "expected `{want}`, got `{e}`");
    }
}

#[test]
fn turned_neighbours_never_lie_on_each_other() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
    let content = Content::read(&dir).unwrap();
    for level in &content.levels {
        let turns = level.table_turns(content.things_of(&level.world));
        println!("{}: {turns:?}", level.id);
        for (g, free) in level.guests.iter().zip(&turns) {
            assert!(free[usize::from(g.turn.quarters())]);
        }
    }
}

#[test]
fn a_turned_thing_takes_exactly_its_place() {
    let book = Thing {
        id: "book".into(),
        at: [1., 2.],
        size: [4., 1.],
        yaw: std::f32::consts::FRAC_PI_2,
        round: 0.25,
    };
    // turned by a quarter it is long towards the player
    assert!((book.distance([1., 5.]) - 0.75).abs() < 1e-5);
    assert!((book.distance([3., 2.]) - 1.25).abs() < 1e-5);
    // positive turns are the same as `Quat::from_rotation_y`: the right end goes away from the player
    let tilted = Thing { yaw: 0.5, ..book };
    let (s, c) = 0.5f32.sin_cos();
    assert!(tilted.distance([1. + 1.9 * c, 2. - 1.9 * s]) < -0.2);
    assert!(tilted.distance([1. + 1.9 * c, 2. + 1.9 * s]) > 0.2);
}

#[test]
fn islands_come_in_the_order_of_the_world() {
    let level = |id: &str, world: &str| {
        let text = format!(
            r#"{{"schema":1,"id":"{id}","version":1,"name":"T","world":"{world}","size":[4,4],
            "blocked":[[0,0],[1,0],[2,0],[3,0]],"cats":[{}]}}"#,
            (0..4)
                .map(|i| format!(r#"{{"cat":"long-{i}","wait":[{},{}]}}"#, 3 - 8 * (i % 2), i))
                .collect::<Vec<_>>()
                .join(",")
        );
        (format!("{id}.json"), text)
    };
    let cat = |i: usize| {
        format!(
            r#"{{"id":"long-{i}","at_home":true,"name":"L","about":"long","cells":[[0,0],[1,0],[2,0]],"links":[[0,1],[1,2]],
            "color":"FFFFFF","face":{{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1,"mark":3}}}}"#
        )
    };
    let cats = (0..4).map(cat).collect::<Vec<_>>().join(",");
    let cats = format!(r#"{{"schema":1,"cats":[{cats}]}}"#);
    let empty = r#"{"schema":1,"tables":{}}"#;
    // by file names the second island would come first
    let files = [level("a", "later"), level("b", "w")];
    let content = Content::parse(WORLD, &cats, empty, &files).unwrap();
    let order: Vec<_> = content.levels.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(order, ["b", "a"]);
    // every island counts its own levels
    assert_eq!([0, 1].map(|l| content.number_of(l)), [1, 1]);
    assert_eq!(content.levels[0].puzzle.board().free_cells(), 12);
}
