//! Cats and levels as data. A level that cannot be solved, or whose waiting cats lie on top of each other, never loads.
mod file;

use neko_core::{Board, Cell, Placement, Puzzle, Shape, Turn, count_solutions};
use std::{collections::BTreeMap, fmt, path::Path};

/// Most cats one level may have: the renderer keeps room for this many bodies.
pub const MAX_CATS: usize = 8;
/// The only box the scene can draw so far.
pub const SCENE_BOX: (u8, u8) = (4, 4);
/// Most mushrooms that may grow in it.
pub const MAX_POSTS: usize = 4;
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
    /// Its coat: 0 plain, 1 stripes, 2 a patch, 3 glitter.
    pub mark: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatDef {
    pub id: String,
    /// The name it came with; the player may give another one.
    pub name: String,
    /// A line about its character.
    pub about: String,
    pub shape: Shape,
    /// sRGB, 0..=1.
    pub color: [f32; 3],
    /// Colour of its big portrait on the cushion.
    pub portrait: [f32; 3],
    pub face: Face,
    /// Sleeps while it waits on the table.
    pub sleepy: bool,
    /// Has always lived here: nobody needs to win a level to meet it.
    pub at_home: bool,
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

/// Something that stands on the table: a rectangle with round corners. Cats never wait there.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub id: String,
    /// The middle, x to the right and z towards the player.
    pub at: [f32; 2],
    pub size: [f32; 2],
    /// How it is turned, radians.
    pub yaw: f32,
    /// How far it goes beyond the rectangle.
    pub round: f32,
}

impl Thing {
    /// Distance from a point of the table to the thing.
    pub fn distance(&self, p: [f32; 2]) -> f32 {
        let (s, c) = self.yaw.sin_cos();
        let (x, z) = (p[0] - self.at[0], p[1] - self.at[1]);
        let out = |v: f32, size: f32| (v.abs() - size / 2.).max(0.);
        out(x * c - z * s, self.size[0]).hypot(out(x * s + z * c, self.size[1])) - self.round
    }

    /// Would a cat with one cell here touch it?
    fn meets(&self, cell: [f32; 2]) -> bool {
        self.distance(cell) < 0.5
    }
}

/// The camera sees the table so far from the middle: to both sides, away from the player and towards them.
const SEEN: (f32, f32, f32) = (5.25, -3.2, 3.6);

impl LevelDef {
    /// Is this point of the table over the box, its walls or `margin` around them?
    pub fn over_box(&self, at: [f32; 2], margin: f32) -> bool {
        let b = self.puzzle.board();
        at[0].abs() < f32::from(b.width()) / 2. + WALL + margin
            && at[1].abs() < f32::from(b.height()) / 2. + WALL + margin
    }

    /// In which orientations every cat may wait. Whatever they choose, nobody lies on anybody or on the `things`.
    pub fn table_turns(&self, things: &[Thing]) -> Vec<[bool; 4]> {
        let cells = |guest: usize, turn: Turn| -> Vec<[f32; 2]> {
            let wait = self.guests[guest].wait;
            self.puzzle.shapes()[guest]
                .footprint(Cell::ZERO, turn)
                .map(|c| [wait[0] + f32::from(c.x), wait[1] + f32::from(c.y)])
                .collect()
        };
        let mut free: Vec<[bool; 4]> = self
            .guests
            .iter()
            .map(|g| Turn::ALL.map(|t| t == g.turn))
            .collect();
        for guest in 0..free.len() {
            for turn in Turn::ALL {
                let mine = cells(guest, turn);
                let open = mine.iter().all(|c| {
                    !self.over_box(*c, 0.5)
                        && !things.iter().any(|t| t.meets(*c))
                        && c[0].abs() <= SEEN.0
                        && (SEEN.1..=SEEN.2).contains(&c[1])
                }) && (0..free.len()).filter(|o| *o != guest).all(|other| {
                    Turn::ALL
                        .iter()
                        .filter(|t| free[other][usize::from(t.quarters())])
                        .all(|t| {
                            cells(other, *t)
                                .iter()
                                .all(|b| mine.iter().all(|a| !meet(*a, *b)))
                        })
                });
                free[guest][usize::from(turn.quarters())] |= open;
            }
        }
        free
    }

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

/// Signs an island can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    #[default]
    Island,
    House,
    Pine,
    Beacon,
    Flower,
}

/// An island of the map. One without levels is still asleep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub id: String,
    pub name: String,
    /// Its sign in the interface.
    pub sign: Sign,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    /// In the order they are visited.
    pub chapters: Vec<Chapter>,
    pub cats: Vec<CatDef>,
    /// What stands on the table of every island.
    pub tables: BTreeMap<String, Vec<Thing>>,
    /// In the order they are played.
    pub levels: Vec<LevelDef>,
}

/// Do two unit cells anywhere on the table share some place?
fn meet(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.98 && (a[1] - b[1]).abs() < 0.98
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
    /// Numbers of the levels of a chapter, in the order they are played.
    pub fn levels_of(&self, chapter: &str) -> impl Iterator<Item = usize> {
        (0..self.levels.len()).filter(move |l| self.levels[*l].world == chapter)
    }

    /// Which one it is on its own island, counted from 1: this is the number the player sees.
    pub fn number_of(&self, level: usize) -> usize {
        let mates = self.levels_of(&self.levels[level].world);
        mates.take_while(|l| *l <= level).count()
    }

    /// What stands on the table of an island.
    pub fn things_of(&self, chapter: &str) -> &[Thing] {
        self.tables.get(chapter).map_or(&[], Vec::as_slice)
    }

    /// Reads `world.json`, `cats.json` and every `levels/*.json`; levels are ordered by island and file name.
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
        Self::parse(
            &text(&dir.join("world.json"))?,
            &text(&dir.join("cats.json"))?,
            &text(&dir.join("table.json"))?,
            &levels,
        )
    }

    /// Same as [`Content::read`] for texts already in memory: `levels` are pairs of file name and text.
    pub fn parse(
        world: &str,
        cats: &str,
        table: &str,
        levels: &[(String, String)],
    ) -> Result<Self, ContentError> {
        let chapters = file::world(world).map_err(|what| ContentError {
            file: "world.json".into(),
            what,
        })?;
        let cats = file::cats(cats).map_err(|what| ContentError {
            file: "cats.json".into(),
            what,
        })?;
        let tables = file::table(table).map_err(|what| ContentError {
            file: "table.json".into(),
            what,
        })?;
        let mut content = Self {
            chapters,
            cats,
            tables,
            levels: vec![],
        };
        for (name, text) in levels {
            let level = file::level(text, &content.cats)
                .and_then(|l| {
                    check_level(&l, &content.cats, content.things_of(&l.world)).map(|()| l)
                })
                .map_err(|what| ContentError {
                    file: name.clone(),
                    what,
                })?;
            if !content.chapters.iter().any(|c| c.id == level.world) {
                return Err(ContentError {
                    file: name.clone(),
                    what: format!("there is no island `{}` in world.json", level.world),
                });
            }
            if content.levels.iter().any(|l| l.id == level.id) {
                return Err(ContentError {
                    file: name.clone(),
                    what: format!("level id `{}` is already taken", level.id),
                });
            }
            content.levels.push(level);
        }
        // islands are visited in the order of the world, whatever their files are called
        let place = |world: &str| content.chapters.iter().position(|c| c.id == world);
        let mut levels = std::mem::take(&mut content.levels);
        levels.sort_by_key(|l| place(&l.world));
        content.levels = levels;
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

fn check_level(level: &LevelDef, cats: &[CatDef], things: &[Thing]) -> Result<(), String> {
    if count_solutions(&level.puzzle, 1) == 0 {
        return Err("the box cannot be filled with these cats".into());
    }
    let board = level.puzzle.board();
    let mut taken: Vec<(usize, [f32; 2])> = vec![];
    for (i, g) in level.guests.iter().enumerate() {
        let name = &cats[g.cat].id;
        for c in cats[g.cat].shape.footprint(Cell::ZERO, g.turn) {
            let at = [g.wait[0] + f32::from(c.x), g.wait[1] + f32::from(c.y)];
            if level.over_box(at, 0.5) {
                return Err(format!("`{name}` waits inside the box or on its wall"));
            }
            if let Some(thing) = things.iter().find(|t| t.meets(at)) {
                return Err(format!("`{name}` waits inside `{}`", thing.id));
            }
            for (other, b) in &taken {
                if *other != i && meet(at, *b) {
                    let other = &cats[level.guests[*other].cat].id;
                    return Err(format!("`{name}` and `{other}` wait on the same spot"));
                }
            }
            taken.push((i, at));
        }
    }
    if (board.width(), board.height()) != SCENE_BOX {
        return Err("the scene has only a 4x4 box so far".into());
    }
    if board.free_cells() + MAX_POSTS < 16 {
        return Err(format!("more than {MAX_POSTS} cells are blocked"));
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
