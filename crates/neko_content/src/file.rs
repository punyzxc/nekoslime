//! The JSON files exactly as they are written, and their way into checked types.
use crate::{CatDef, Chapter, Face, Guest, LevelDef, MAX_CATS, Sign, Thing, board};
use neko_core::{Cell, Puzzle, Shape, Turn};
use serde::Deserialize;
use std::collections::BTreeMap;

const SCHEMA: u32 = 1;
/// Kinds of eyes and mouths the shader can draw.
const EYES: u8 = 8;
const MOUTHS: u8 = 6;
const MARKS: u8 = 4;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatsFile {
    schema: u32,
    cats: Vec<CatFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatFile {
    id: String,
    name: String,
    about: String,
    cells: Vec<[i8; 2]>,
    #[serde(default)]
    links: Vec<[usize; 2]>,
    color: String,
    #[serde(default)]
    portrait: Option<String>,
    face: FaceFile,
    #[serde(default)]
    sleepy: bool,
    #[serde(default)]
    at_home: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FaceFile {
    eyes: [u8; 2],
    mouth: u8,
    spacing: f32,
    height: f32,
    size: f32,
    #[serde(default)]
    mark: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelFile {
    schema: u32,
    id: String,
    version: u32,
    name: String,
    world: String,
    size: [u8; 2],
    #[serde(default)]
    blocked: Vec<[i8; 2]>,
    cats: Vec<GuestFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuestFile {
    cat: String,
    #[serde(default)]
    turn: u8,
    wait: [f32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldFile {
    schema: u32,
    chapters: Vec<ChapterFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChapterFile {
    id: String,
    name: String,
    #[serde(default)]
    sign: Sign,
}

pub fn world(text: &str) -> Result<Vec<Chapter>, String> {
    let file: WorldFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    known_schema(file.schema)?;
    let mut out: Vec<Chapter> = vec![];
    for c in file.chapters {
        good_id(&c.id)?;
        if out.iter().any(|o| o.id == c.id) {
            return Err(format!("island `{}` is there twice", c.id));
        }
        out.push(Chapter {
            id: c.id,
            name: c.name,
            sign: c.sign,
        });
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    schema: u32,
    /// By islands.
    tables: BTreeMap<String, Vec<ThingFile>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThingFile {
    id: String,
    at: [f32; 2],
    size: [f32; 2],
    #[serde(default)]
    yaw: f32,
    #[serde(default)]
    round: f32,
}

pub fn table(text: &str) -> Result<BTreeMap<String, Vec<Thing>>, String> {
    let file: TableFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    known_schema(file.schema)?;
    let thing = |t: ThingFile| {
        good_id(&t.id)?;
        Ok(Thing {
            id: t.id,
            at: t.at,
            size: t.size,
            yaw: t.yaw,
            round: t.round,
        })
    };
    file.tables
        .into_iter()
        .map(|(island, things)| {
            good_id(&island)?;
            let things: Result<_, String> = things.into_iter().map(thing).collect();
            Ok((island, things?))
        })
        .collect()
}

fn known_schema(schema: u32) -> Result<(), String> {
    if schema == SCHEMA {
        Ok(())
    } else {
        Err(format!("schema {schema} is not supported, need {SCHEMA}"))
    }
}

fn good_id(id: &str) -> Result<(), String> {
    let ok = (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    ok.then_some(())
        .ok_or_else(|| format!("`{id}` is not a valid id: use a-z, 0-9 and `-`"))
}

fn color(hex: &str) -> Result<[f32; 3], String> {
    let bad = || format!("`{hex}` is not a colour like 9C88DC");
    let n = u32::from_str_radix(hex, 16).map_err(|_| bad())?;
    if hex.len() != 6 {
        return Err(bad());
    }
    Ok([16, 8, 0].map(|shift| (n >> shift & 255) as f32 / 255.))
}

pub fn cats(text: &str) -> Result<Vec<CatDef>, String> {
    let file: CatsFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    known_schema(file.schema)?;
    let mut out: Vec<CatDef> = vec![];
    for c in file.cats {
        good_id(&c.id)?;
        let fail = |what: String| format!("cat `{}`: {what}", c.id);
        if out.iter().any(|o| o.id == c.id) {
            return Err(fail("this id is already taken".into()));
        }
        if !(1..=16).contains(&c.name.chars().count()) || c.name.trim() != c.name {
            return Err(fail(
                "a name needs 1 to 16 letters without spaces around".into(),
            ));
        }
        if !(1..=40).contains(&c.about.chars().count()) {
            return Err(fail("a line about the cat needs 1 to 40 letters".into()));
        }
        let f = &c.face;
        let placed = (0.10..=0.20).contains(&f.spacing)
            && (0.0..=0.06).contains(&f.height)
            && (0.8..=1.2).contains(&f.size);
        if f.eyes.iter().any(|e| *e >= EYES) || f.mouth >= MOUTHS || f.mark >= MARKS || !placed {
            return Err(fail("the face is out of range".into()));
        }
        let cells = c.cells.iter().map(|c| Cell::new(c[0], c[1])).collect();
        let shape = Shape::new(cells, c.links.iter().map(|l| (l[0], l[1])).collect())
            .map_err(|e| fail(e.to_string()))?;
        let dye = color(&c.color).map_err(fail)?;
        out.push(CatDef {
            shape,
            color: dye,
            portrait: match &c.portrait {
                Some(hex) => color(hex).map_err(fail)?,
                // a big body is thicker, so it needs a little more light in its colour
                None => dye.map(|v| v + (1. - v) * 0.1),
            },
            face: Face {
                eyes: f.eyes,
                mouth: f.mouth,
                spacing: f.spacing,
                height: f.height,
                size: f.size,
                mark: f.mark,
            },
            sleepy: c.sleepy,
            at_home: c.at_home,
            id: c.id,
            name: c.name,
            about: c.about,
        });
    }
    if !out.iter().any(|c| c.at_home) {
        return Err("somebody has to be `at_home` from the start".into());
    }
    Ok(out)
}

pub fn level(text: &str, cats: &[CatDef]) -> Result<LevelDef, String> {
    let file: LevelFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    known_schema(file.schema)?;
    good_id(&file.id)?;
    if file.cats.len() > MAX_CATS {
        return Err(format!("no more than {MAX_CATS} cats fit on the table"));
    }
    let mut guests: Vec<Guest> = vec![];
    for g in file.cats {
        let cat = cats
            .iter()
            .position(|c| c.id == g.cat)
            .ok_or_else(|| format!("there is no cat `{}`", g.cat))?;
        if guests.iter().any(|o| o.cat == cat) {
            return Err(format!("`{}` is invited twice", g.cat));
        }
        if g.turn > 3 || !g.wait.iter().all(|v| v.is_finite() && v.abs() < 8.) {
            return Err(format!("`{}` waits at a wrong place", g.cat));
        }
        guests.push(Guest {
            cat,
            turn: Turn::new(g.turn),
            wait: g.wait,
        });
    }
    let shapes = guests.iter().map(|g| cats[g.cat].shape.clone()).collect();
    let puzzle = Puzzle::new(board(file.size[0], file.size[1], &file.blocked)?, shapes)
        .map_err(|e| e.to_string())?;
    Ok(LevelDef {
        id: file.id,
        version: file.version,
        name: file.name,
        world: file.world,
        guests,
        puzzle,
    })
}
