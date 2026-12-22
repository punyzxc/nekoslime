//! Cats and levels as data. A level that cannot be solved, or whose waiting cats lie on top of each other, never loads.
mod file;

use neko_core::{Board, Cell, Placement, Puzzle, Shape, Turn, count_solutions};
use std::{fmt, path::Path};

/// Most cats one level may have: the renderer keeps room for this many bodies.
pub const MAX_CATS: usize = 8;
/// Thickness of the wooden walls, in cells.
pub const WALL: f32 = 0.30;

/// How the face is drawn: kinds of the right and left eye, the mouth, and where they sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub eyes: [u8; 2],
    pub mouth: u8,
    pub spacing: f32,
    pub height: f32,
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatDef {
    pub id: String,
    pub name: String,
    pub shape: Shape,
    /// sRGB, 0..=1.
    pub color: [f32; 3],
    pub face: Face,
    /// Sleeps while it waits on the table.
    pub sleepy: bool,
}

/// A cat invited to a level and its place on the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    /// Index in [`Content::cats`].
    pub cat: usize,
    pub turn: Turn,
    /// World position of the head: x to the right, z towards the player, the box centre is (0, 0).
    pub wait: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct LevelDef {
    pub id: String,
    /// Grows when the puzzle itself changes, so that old saved positions are not applied to it.
    pub version: u32,
    pub name: String,
    pub world: String,
    pub guests: Vec<Guest>,
    pub puzzle: Puzzle,
}

impl LevelDef {
    /// World position of a cell centre.
    pub fn world(&self, c: Cell) -> [f32; 2] {
        let b = self.puzzle.board();
        [
            f32::from(c.x) - f32::from(b.width() - 1) / 2.,
            f32::from(c.y) - f32::from(b.height() - 1) / 2.,
        ]
    }

    /// The cell nearest to a world position; it may lie outside the box.
    pub fn cell(&self, at: [f32; 2]) -> Cell {
        let b = self.puzzle.board();
        let near = |v: f32, side: u8| (v + f32::from(side - 1) / 2.).round().clamp(-99., 99.) as i8;
        Cell::new(near(at[0], b.width()), near(at[1], b.height()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub cats: Vec<CatDef>,
    /// In the order they are played.
    pub levels: Vec<LevelDef>,
}

/// What is wrong and in which file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentError {
    pub file: String,
    pub what: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.what)
    }
}

impl std::error::Error for ContentError {}

impl Content {
    /// Reads `cats.json` and every `levels/*.json`; levels are ordered by file name.
    pub fn read(dir: &Path) -> Result<Self, ContentError> {
        let text = |path: &Path| {
            std::fs::read_to_string(path).map_err(|e| ContentError {
                file: file_name(path),
                what: e.to_string(),
            })
        };
        let folder = dir.join("levels");
        let mut paths: Vec<_> = std::fs::read_dir(&folder)
            .map_err(|e| ContentError {
                file: "levels".into(),
                what: e.to_string(),
            })?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        paths.sort();
        let levels = paths
            .iter()
            .map(|p| Ok((file_name(p), text(p)?)))
            .collect::<Result<Vec<_>, ContentError>>()?;
        Self::parse(&text(&dir.join("cats.json"))?, &levels)
    }

    /// Same as [`Content::read`] for texts already in memory: `levels` are pairs of file name and text.
    pub fn parse(cats: &str, levels: &[(String, String)]) -> Result<Self, ContentError> {
        let cats = file::cats(cats).map_err(|what| ContentError {
            file: "cats.json".into(),
            what,
        })?;
        let mut content = Self {
            cats,
            levels: vec![],
        };
        for (name, text) in levels {
            let level = file::level(text, &content.cats)
                .and_then(|l| check_level(&l, &content.cats).map(|()| l))
                .map_err(|what| ContentError {
                    file: name.clone(),
                    what,
                })?;
            if content.levels.iter().any(|l| l.id == level.id) {
                return Err(ContentError {
                    file: name.clone(),
                    what: format!("level id `{}` is already taken", level.id),
                });
            }
            content.levels.push(level);
        }
        if content.levels.is_empty() {
            return Err(ContentError {
                file: "levels".into(),
                what: "there are no levels".into(),
            });
        }
        Ok(content)
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn check_level(level: &LevelDef, cats: &[CatDef]) -> Result<(), String> {
    if count_solutions(&level.puzzle, 1) == 0 {
        return Err("the box cannot be filled with these cats".into());
    }
    let board = level.puzzle.board();
    let half = [
        f32::from(board.width()) / 2.,
        f32::from(board.height()) / 2.,
    ];
    let mut taken: Vec<(usize, [f32; 2])> = vec![];
    for (i, g) in level.guests.iter().enumerate() {
        let name = &cats[g.cat].id;
        for c in cats[g.cat].shape.footprint(Cell::ZERO, g.turn) {
            let at = [g.wait[0] + f32::from(c.x), g.wait[1] + f32::from(c.y)];
            if at[0].abs() < half[0] + WALL + 0.5 && at[1].abs() < half[1] + WALL + 0.5 {
                return Err(format!("`{name}` waits inside the box or on its wall"));
            }
            for (other, b) in &taken {
                if *other != i && (at[0] - b[0]).abs() < 0.98 && (at[1] - b[1]).abs() < 0.98 {
                    let other = &cats[level.guests[*other].cat].id;
                    return Err(format!("`{name}` and `{other}` wait on the same spot"));
                }
            }
            taken.push((i, at));
        }
    }
    Ok(())
}

/// Where a cat lies when its head is at a cell.
pub fn placement(x: i8, y: i8, quarters: u8) -> Placement {
    Placement {
        at: Cell::new(x, y),
        turn: Turn::new(quarters),
    }
}

pub(crate) fn board(width: u8, height: u8, blocked: &[[i8; 2]]) -> Result<Board, String> {
    let blocked: Vec<_> = blocked.iter().map(|c| Cell::new(c[0], c[1])).collect();
    Board::new(width, height, &blocked).map_err(|e| e.to_string())
}
