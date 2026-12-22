use neko_content::{Content, placement};
use neko_storage::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::atomic::AtomicU32, sync::atomic::Ordering::Relaxed};

/// A fresh folder with a space and Cyrillic letters in its name; removed at the end.
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "neko тест {} {}",
            std::process::id(),
            N.fetch_add(1, Relaxed)
        );
        let dir = std::env::temp_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn folder(&self) -> Folder {
        Folder::at(&self.0)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn solved(id: &str) -> Profile {
    Profile {
        levels: [(id.to_owned(), LevelProgress { solved: true })].into(),
        game: None,
    }
}

#[test]
fn first_launch_is_quiet() {
    let t = Temp::new();
    let l = Folder::at(t.0.join("not here yet")).load::<Profile>();
    assert_eq!((l.value, l.notice), (Profile::default(), None));
}

#[test]
fn what_was_saved_comes_back() {
    let t = Temp::new();
    let f = t.folder();
    f.save(&solved("a")).unwrap();
    f.save(&solved("b")).unwrap();
    let l = f.load::<Profile>();
    assert_eq!((l.value, l.notice), (solved("b"), None));
    assert!(!t.0.join("profile.tmp.json").exists());
}

#[test]
fn a_damaged_file_is_replaced_by_its_copy() {
    let t = Temp::new();
    let f = t.folder();
    f.save(&solved("a")).unwrap();
    f.save(&solved("b")).unwrap();
    // what a power cut in the middle of a write could leave
    fs::write(t.0.join("profile.json"), b"{\"schema\":1,\"da").unwrap();
    let l = f.load::<Profile>();
    assert_eq!(
        (&l.value, l.notice),
        (&solved("a"), Some(Notice::FromBackup))
    );
    assert!(l.may_save());
    // the next save must not push the damaged file over the good copy
    f.save(&solved("c")).unwrap();
    fs::write(t.0.join("profile.json"), b"garbage").unwrap();
    assert_eq!(f.load::<Profile>().value, solved("a"));
    assert_eq!(
        fs::read(t.0.join("profile.broken.json")).unwrap(),
        b"garbage"
    );
}

#[test]
fn both_damaged_starts_over_and_keeps_the_file() {
    let t = Temp::new();
    fs::write(t.0.join("profile.json"), b"garbage").unwrap();
    fs::write(t.0.join("profile.bak.json"), b"more garbage").unwrap();
    let l = t.folder().load::<Profile>();
    assert_eq!(
        (l.value, l.notice),
        (Profile::default(), Some(Notice::StartedOver))
    );
    assert!(t.0.join("profile.broken.json").exists());
}

#[test]
fn a_newer_file_is_never_touched() {
    let t = Temp::new();
    let text = br#"{"schema":99,"app":"9.0.0","data":{}}"#;
    fs::write(t.0.join("profile.json"), text).unwrap();
    let l = t.folder().load::<Profile>();
    assert_eq!(l.notice, Some(Notice::TooNew));
    assert!(!l.may_save());
}

#[test]
fn a_huge_file_is_not_read_whole() {
    let t = Temp::new();
    fs::write(t.0.join("profile.json"), vec![b' '; 3 << 20]).unwrap();
    assert_eq!(
        t.folder().load::<Profile>().notice,
        Some(Notice::StartedOver)
    );
}

#[test]
fn failed_writes_are_reported_and_leave_the_old_file() {
    let t = Temp::new();
    let f = t.folder();
    f.save(&solved("a")).unwrap();
    // the temporary file cannot be created: a folder stands in its place
    fs::create_dir(t.0.join("profile.tmp.json")).unwrap();
    assert!(f.save(&solved("b")).is_err());
    assert_eq!(f.load::<Profile>().value, solved("a"));
}

#[test]
fn settings_outside_their_range_are_corrected() {
    let t = Temp::new();
    let data = json!({"video": {"render_scale": 7, "jelly_layers": 900, "fps_limit": 3}, "audio": {"master": 4000}});
    let text = json!({"schema": 1, "app": "x", "data": data}).to_string();
    fs::write(t.0.join("settings.json"), text).unwrap();
    let s = t.folder().load::<Settings>().value;
    assert_eq!(
        (
            s.video.render_scale,
            s.video.jelly_layers,
            s.video.fps_limit
        ),
        (50, 8, 30)
    );
    assert_eq!(s.audio.master, 100);
    assert_eq!(
        s.audio.effects,
        Audio::default().effects,
        "missing fields take defaults"
    );
}

#[derive(Default, Debug, PartialEq, Serialize, Deserialize)]
struct Third {
    total: u32,
}
impl Document for Third {
    const FILE: &'static str = "third.json";
    const SCHEMA: u32 = 3;
    const UPGRADES: &'static [fn(Value) -> Value] = &[
        |v| json!({"count": v["n"]}),
        |v| json!({"total": v["count"].as_u64().unwrap_or(0) * 2}),
    ];
}

#[test]
fn old_versions_are_upgraded_step_by_step() {
    let t = Temp::new();
    for (schema, data) in [
        (1, json!({"n": 21})),
        (2, json!({"count": 21})),
        (3, json!({"total": 42})),
    ] {
        let text = json!({"schema": schema, "app": "x", "data": data}).to_string();
        fs::write(t.0.join("third.json"), text).unwrap();
        assert_eq!(
            t.folder().load::<Third>().value,
            Third { total: 42 },
            "schema {schema}"
        );
    }
}

#[test]
fn every_document_has_all_its_upgrades() {
    assert_eq!(Profile::UPGRADES.len() as u32 + 1, Profile::SCHEMA);
    assert_eq!(Settings::UPGRADES.len() as u32 + 1, Settings::SCHEMA);
}

#[test]
fn only_one_game_holds_the_lock() {
    let t = Temp::new();
    let first = t.folder().lock().unwrap();
    assert!(first.is_some());
    assert!(t.folder().lock().unwrap().is_none());
    drop(first);
    assert!(t.folder().lock().unwrap().is_some());
}

#[test]
fn the_writer_finishes_before_it_goes_away() {
    let t = Temp::new();
    let w = Writer::new(t.folder());
    for i in 0..50 {
        w.save(&solved(&i.to_string()));
    }
    drop(w);
    assert_eq!(t.folder().load::<Profile>().value, solved("49"));
}

#[test]
fn an_unfinished_game_survives_and_a_changed_level_does_not_accept_it() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
    let c = Content::read(&dir).unwrap();
    let mut level = c.levels[0].clone();
    let mut layout = vec![None; level.guests.len()];
    layout[0] = Some(placement(1, 1, 2));
    let saved = SavedGame::new(&level, &c.cats, &layout);
    assert_eq!(saved.layout(&level, &c.cats), Some(layout));
    level.version += 1;
    assert_eq!(saved.layout(&level, &c.cats), None);
}
