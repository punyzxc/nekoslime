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
        levels: [(
            id.to_owned(),
            LevelProgress {
                solved: true,
                stars: 2,
            },
        )]
        .into(),
        ..Profile::default()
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
    let f = t.folder();
    f.save(&solved("a")).unwrap();
    f.save(&solved("b")).unwrap();
    let main = t.0.join("profile.json");
    let copy = t.0.join("profile.bak.json");
    let newer = br#"{"schema":99,"app":"9.0.0","data":{}}"#;
    let kept = fs::read(&copy).unwrap();
    fs::write(&main, newer).unwrap();
    let l = f.load::<Profile>();
    assert_eq!(l.notice, Some(Notice::TooNew));
    assert!(!l.may_save());
    // even if somebody forgets to ask, both ways of saving refuse
    assert!(matches!(f.save(&solved("c")), Err(SaveError::Protected)));
    let w = Writer::new(f);
    w.save(&solved("d"));
    drop(w);
    assert_eq!(fs::read(&main).unwrap(), newer);
    assert_eq!(fs::read(&copy).unwrap(), kept);
}

#[test]
fn the_writer_keeps_the_good_copy_when_the_file_is_foreign() {
    let t = Temp::new();
    let f = t.folder();
    f.save(&solved("a")).unwrap();
    f.save(&solved("b")).unwrap();
    // valid JSON, but not a profile
    fs::write(
        t.0.join("profile.json"),
        br#"{"schema":1,"app":"x","data":[1,2]}"#,
    )
    .unwrap();
    let w = Writer::new(f.clone());
    w.save(&solved("c"));
    drop(w);
    assert_eq!(f.load::<Profile>().value, solved("c"));
    fs::write(t.0.join("profile.json"), b"garbage").unwrap();
    assert_eq!(f.load::<Profile>().value, solved("a"));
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
    let saved = SavedGame::new(&level, &c.cats, &layout, 1);
    assert_eq!(saved.layout(&level, &c.cats), Some(layout));
    level.version += 1;
    assert_eq!(saved.layout(&level, &c.cats), None);
}

fn shipped() -> Content {
    Content::read(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/content")).unwrap()
}

#[test]
fn a_cat_answers_to_the_name_it_was_given() {
    let c = shipped();
    let (cat, own) = (&c.cats[0], c.cats[0].name.as_str());
    let mut p = Profile::default();
    for (typed, name) in [
        ("  Мурзик ", "Мурзик"),
        ("Ночная   Тень", "Ночная Тень"),
        ("Ёжик", "Ёжик"),
        ("Tom & Co.", "Tom & Co."),
        ("Кот\u{202e}ик\n♥", "Котик"),
        ("Самый длинный котик в доме", "Самый длинный ко"),
        ("Пятнадцать букв и", "Пятнадцать букв"),
        ("   ", own),
        ("Снова", "Снова"),
        ("", own),
    ] {
        p.rename(cat, typed);
        assert_eq!(p.name_of(cat), name, "{typed:?}");
        assert_eq!(p.name_of(&c.cats[1]), c.cats[1].name);
    }
    assert!(!p.rename(cat, own), "its own name is not a new one");
    assert!(p.rename(cat, "Мурзик") && !p.rename(cat, " Мурзик"));
}

#[test]
fn names_survive_and_strange_ones_from_a_file_are_tidied() {
    let t = Temp::new();
    let f = t.folder();
    let c = shipped();
    let mut p = solved("a");
    p.rename(&c.cats[2], "Мурзик");
    p.favourite = Some(c.cats[2].id.clone());
    // a cat from another version of the game keeps its name as well
    let stranger = CatProfile {
        name: Some("Гость".into()),
    };
    p.cats.insert("stranger".into(), stranger);
    f.save(&p).unwrap();
    assert_eq!(f.load::<Profile>().value, p);

    let data = json!({"cats": {c.cats[0].id.clone(): {"name": " \n♥ "}, "x": {"name": "1234567890123456789"}}});
    let text = json!({"schema": 2, "app": "x", "data": data}).to_string();
    fs::write(t.0.join("profile.json"), text).unwrap();
    let p = f.load::<Profile>().value;
    assert_eq!(p.name_of(&c.cats[0]), c.cats[0].name);
    assert_eq!(p.cats["x"].name.as_deref(), Some("1234567890123456"));
}

#[test]
fn progress_from_before_the_names_is_kept() {
    let t = Temp::new();
    let data = json!({"levels": {"a": {"solved": true, "stars": 2}}, "game": null});
    let text = json!({"schema": 1, "app": "x", "data": data}).to_string();
    fs::write(t.0.join("profile.json"), text).unwrap();
    let l = t.folder().load::<Profile>();
    assert_eq!((l.value, l.notice), (solved("a"), None));
}

#[test]
fn cats_are_met_level_by_level() {
    let c = shipped();
    let known = |p: &Profile| (0..c.cats.len()).filter(|i| p.knows(&c, *i)).count();
    let mut p = Profile::default();
    let mut last = known(&p);
    assert!((1..c.cats.len()).contains(&last), "somebody is at home");
    for l in &c.levels {
        let progress = LevelProgress {
            solved: true,
            stars: 1,
        };
        p.levels.insert(l.id.clone(), progress);
        assert!(l.guests.iter().all(|g| p.knows(&c, g.cat)), "{}", l.id);
        assert!(known(&p) >= last);
        last = known(&p);
    }
    assert_eq!(last, c.cats.len(), "everybody can be met");
}

#[test]
fn two_different_cats_lie_on_the_cushion() {
    let c = shipped();
    let all = Profile {
        levels: c
            .levels
            .iter()
            .map(|l| {
                let progress = LevelProgress {
                    solved: true,
                    stars: 3,
                };
                (l.id.clone(), progress)
            })
            .collect(),
        ..Profile::default()
    };
    for (i, cat) in c.cats.iter().enumerate() {
        let choose = |p: &Profile| Profile {
            favourite: Some(cat.id.clone()),
            ..p.clone()
        };
        let (big, small) = choose(&all).pair(&c);
        assert!(big == i && small != i);
        // nobody who has not been met yet can sit there
        let (big, small) = choose(&Profile::default()).pair(&c);
        assert!(c.cats[big].at_home && c.cats[small].at_home && big != small);
    }
    let gone = Profile {
        favourite: Some("gone".into()),
        ..Profile::default()
    };
    assert_eq!(gone.pair(&c), Profile::default().pair(&c));
}

#[test]
fn a_mix_of_settings_is_not_a_preset() {
    let mut v = Video::default();
    assert_eq!(v.quality(), Some(Quality::High));
    for q in [Quality::Low, Quality::Medium, Quality::High] {
        v.set_quality(q);
        assert_eq!(v.quality(), Some(q));
    }
    v.fps_limit = 60;
    assert_eq!(v.quality(), Some(Quality::High), "speed is not quality");
    v.bubbles = false;
    assert_eq!(v.quality(), None);
}
