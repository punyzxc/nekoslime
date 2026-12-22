use neko_content::*;
use std::path::PathBuf;

const CATS: &str = r#"{"schema":1,"cats":[
 {"id":"dot","name":"Dot","cells":[[0,0]],"color":"FFFFFF","face":{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1}},
 {"id":"dot-two","name":"Dot","cells":[[0,0]],"color":"FFFFFF","face":{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1}},
 {"id":"long","name":"Long","cells":[[0,0],[1,0],[2,0]],"links":[[0,1],[1,2]],"color":"FFFFFF","face":{"eyes":[0,0],"mouth":0,"spacing":0.15,"height":0.03,"size":1}}]}"#;

fn level(size: &str, cats: &str) -> Result<Content, ContentError> {
    let text = format!(
        r#"{{"schema":1,"id":"t","version":1,"name":"T","world":"w","size":{size},"cats":[{cats}]}}"#
    );
    Content::parse(CATS, &[("t.json".into(), text)])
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
fn solvable_level_loads_and_unsolvable_does_not() {
    let two = r#"{"cat":"dot","wait":[4,0]},{"cat":"long","wait":[4,2]}"#;
    assert!(level("[4,1]", two).is_ok());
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
            level("[3,1]", r#"{"cat":"dot","wait":[4,0]}"#),
            "cats cover 1 cells",
        ),
        (
            Content::parse(r#"{"schema":2,"cats":[]}"#, &[]),
            "schema 2 is not supported",
        ),
        (
            Content::parse(r#"{"schema":1,"cats":[],"extra":1}"#, &[]),
            "unknown field",
        ),
        (Content::parse(CATS, &[]), "no levels"),
    ];
    for (result, want) in cases {
        let e = result.expect_err(want).to_string();
        assert!(e.contains(want), "expected `{want}`, got `{e}`");
    }
}
