//! Looks for the puzzles of an island: which cells are taken by mushrooms, who comes, and where everybody waits.
//!
//! cargo run --release -p neko_content --example find_levels -- <recipes.json> <folder for levels>
//!
//! A recipe says how hard a level is (how many ways there are to fill the box) and who must be there; the rest is found here.
//! The same recipes always give the same levels.
use neko_content::{CatDef, Content, Guest, LevelDef, SCENE_BOX};
use neko_core::{Board, Cell, Puzzle, Turn, count_solutions};
use serde::Deserialize;
use std::{error::Error, fmt::Write, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipes {
    world: String,
    seed: u64,
    levels: Vec<Recipe>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    name: String,
    /// Cells where nobody can lie.
    blocked: usize,
    /// These very cells, if the place matters.
    #[serde(default)]
    cells: Vec<[i8; 2]>,
    /// How many cats come.
    cats: usize,
    /// How many ways there may be, from and to.
    ways: [usize; 2],
    /// Who must be there.
    #[serde(default)]
    with: Vec<String>,
    /// Who comes only later.
    #[serde(default)]
    without: Vec<String>,
}

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }
}

/// Puzzles tried for one level; the best of them is taken.
const TRIES: usize = 60;
/// Tables tried for one level.
const TABLES: usize = 60_000;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(recipes), Some(out)) = (args.next(), args.next()) else {
        return Err("needs the recipes and a folder".into());
    };
    let recipes: Recipes = serde_json::from_str(&std::fs::read_to_string(recipes)?)?;
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
    let read = |name: &str| std::fs::read_to_string(assets.join(name));
    // the old levels of this island are in nobody's way: they are written anew
    let mut others = vec![];
    for file in std::fs::read_dir(assets.join("levels"))? {
        let name = file?.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&recipes.world) {
            others.push((name.clone(), read(&format!("levels/{name}"))?));
        }
    }
    let content = Content::parse(
        &read("world.json")?,
        &read("cats.json")?,
        &read("table.json")?,
        &others,
    )?;
    let things = content.things_of(&recipes.world);
    let mut dice = Dice(recipes.seed);
    // how often everybody has already come, and which boxes were there
    let mut seen = vec![0usize; content.cats.len()];
    let mut boxes: Vec<Vec<Cell>> = vec![];
    for (n, recipe) in recipes.levels.iter().enumerate() {
        let id = format!("{}-{:02}", recipes.world, n + 1);
        let (blocked, guests, ways) = puzzle(recipe, &content.cats, &seen, &boxes, &mut dice)
            .ok_or_else(|| format!("{id}: nothing fits this recipe"))?;
        let level = seat(
            &id,
            recipe,
            &recipes.world,
            &blocked,
            &guests,
            &content,
            &mut dice,
        )
        .ok_or_else(|| format!("{id}: there is no room on the table"))?;
        for g in &guests {
            seen[*g] += 1;
        }
        let free = level.table_turns(things);
        let turns: usize = free.iter().flatten().filter(|f| **f).count();
        let names: Vec<_> = guests.iter().map(|g| &*content.cats[*g].id).collect();
        println!(
            "{id} ways {ways:4}  turns {turns:2} of {:2}  {}",
            guests.len() * 4,
            names.join(" ")
        );
        std::fs::write(
            Path::new(&out).join(format!("{id}.json")),
            write(&level, &blocked, &content.cats)?,
        )?;
        boxes.push(blocked);
    }
    println!(
        "came: {}",
        content
            .cats
            .iter()
            .zip(&seen)
            .map(|(c, n)| format!("{} {n}", c.id))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

fn board(blocked: &[Cell]) -> Option<Board> {
    Board::new(SCENE_BOX.0, SCENE_BOX.1, blocked).ok()
}

/// The cells and the cats. Whoever has come often waits for another evening.
fn puzzle(
    recipe: &Recipe,
    cats: &[CatDef],
    seen: &[usize],
    boxes: &[Vec<Cell>],
    dice: &mut Dice,
) -> Option<(Vec<Cell>, Vec<usize>, usize)> {
    let must: Vec<usize> = recipe
        .with
        .iter()
        .map(|id| cats.iter().position(|c| c.id == *id))
        .collect::<Option<_>>()?;
    let need = 16 - recipe.blocked;
    let mut best: Option<(usize, _)> = None;
    let (mut good, mut tries) = (0, 0);
    while good < TRIES && tries < 4_000_000 {
        tries += 1;
        let fixed = recipe.cells.iter().map(|c| Cell::new(c[0], c[1]));
        let mut blocked: Vec<Cell> = fixed.collect();
        while blocked.len() < recipe.blocked {
            let c = Cell::new(dice.below(4) as i8, dice.below(4) as i8);
            if !blocked.contains(&c) {
                blocked.push(c);
            }
        }
        blocked.sort_by_key(|c| (c.y, c.x));
        if boxes.contains(&blocked) {
            continue;
        }
        let mut guests = must.clone();
        while guests.len() < recipe.cats {
            let c = dice.below(cats.len());
            if !guests.contains(&c) && !recipe.without.contains(&cats[c].id) {
                guests.push(c);
            }
        }
        if guests.iter().map(|g| cats[*g].shape.len()).sum::<usize>() != need {
            continue;
        }
        let shapes = guests.iter().map(|g| cats[*g].shape.clone()).collect();
        let Ok(puzzle) = Puzzle::new(board(&blocked)?, shapes) else {
            continue;
        };
        let ways = count_solutions(&puzzle, recipe.ways[1] + 1);
        if !(recipe.ways[0]..=recipe.ways[1]).contains(&ways) {
            continue;
        }
        good += 1;
        let often: usize = guests.iter().map(|g| seen[*g] * seen[*g]).sum();
        if best.as_ref().is_none_or(|(o, _)| often < *o) {
            best = Some((often, (blocked, guests, ways)));
        }
    }
    best.map(|(_, b)| b)
}

/// Finds a place on the table for everybody: far from each other, and with room to turn.
fn seat(
    id: &str,
    recipe: &Recipe,
    world: &str,
    blocked: &[Cell],
    guests: &[usize],
    content: &Content,
    dice: &mut Dice,
) -> Option<LevelDef> {
    let things = content.things_of(world);
    let shapes: Vec<_> = guests
        .iter()
        .map(|g| content.cats[*g].shape.clone())
        .collect();
    let mut level = LevelDef {
        id: id.into(),
        version: 1,
        name: recipe.name.clone(),
        world: world.into(),
        guests: vec![],
        puzzle: Puzzle::new(board(blocked)?, shapes.clone()).ok()?,
    };
    // the biggest ones choose first
    let mut order: Vec<usize> = (0..guests.len()).collect();
    order.sort_by_key(|g| std::cmp::Reverse(shapes[*g].len()));
    let mut best: Option<(f32, Vec<Guest>)> = None;
    for _ in 0..TABLES {
        let mut taken: Vec<(usize, [f32; 2])> = vec![];
        let mut places = vec![None; guests.len()];
        let mut left = 0i32;
        for &g in &order {
            let found = (0..14).find_map(|_| {
                let turn = Turn::new(dice.below(4) as u8);
                let side = if dice.below(2) == 0 { -1. } else { 1. };
                let wait = [side * dice.between(2.84, 5.0), dice.between(-2.35, 2.95)];
                let cells: Vec<[f32; 2]> = shapes[g]
                    .footprint(Cell::ZERO, turn)
                    .map(|c| [wait[0] + f32::from(c.x), wait[1] + f32::from(c.y)])
                    .collect();
                // with its own body behind the head a cat hides its ears
                let hides = shapes[g]
                    .footprint(Cell::ZERO, turn)
                    .any(|c| c == Cell::new(0, -1));
                let fits = !hides
                    && cells.iter().all(|c| {
                        // the picture is narrower close to the player
                        let wide = (5.12 - 0.25 * c[1]).min(4.95);
                        c[0].abs() <= wide
                            && c[0].abs() >= 2.84
                            && (-2.35..=2.95).contains(&c[1])
                            && things.iter().all(|t| t.distance(*c) > 0.52)
                            && taken.iter().all(|(_, b)| {
                                (c[0] - b[0]).abs() > 1.02 || (c[1] - b[1]).abs() > 1.02
                            })
                    });
                fits.then_some((turn, wait, cells))
            });
            let Some((turn, wait, cells)) = found else {
                break;
            };
            left += if wait[0] < 0. {
                cells.len() as i32
            } else {
                -(cells.len() as i32)
            };
            taken.extend(cells.into_iter().map(|c| (g, c)));
            places[g] = Some((turn, wait));
        }
        let Some(places) = places.into_iter().collect::<Option<Vec<_>>>() else {
            continue;
        };
        let mut air = 9f32;
        for (i, (g, a)) in taken.iter().enumerate() {
            for (_, b) in taken[..i].iter().filter(|(o, _)| o != g) {
                air = air.min((a[0] - b[0]).abs().max((a[1] - b[1]).abs()));
            }
        }
        // evenly on both sides, with as much air as there is
        let quick = air.min(1.35) * 6. - left.abs() as f32 * 0.35;
        if best
            .as_ref()
            .is_some_and(|(s, _)| quick + guests.len() as f32 * 0.9 < *s)
        {
            continue;
        }
        level.guests = guests
            .iter()
            .zip(places)
            .map(|(cat, (turn, wait))| Guest {
                cat: *cat,
                turn,
                wait: wait.map(|v| (v * 100.).round() / 100.),
            })
            .collect();
        let free = level
            .table_turns(things)
            .iter()
            .flatten()
            .filter(|f| **f)
            .count();
        let score = quick + free as f32 * 0.30;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, level.guests.clone()));
        }
    }
    level.guests = best?.1;
    Some(level)
}

fn write(level: &LevelDef, blocked: &[Cell], cats: &[CatDef]) -> Result<String, std::fmt::Error> {
    let mut s = String::new();
    let cells: Vec<_> = blocked
        .iter()
        .map(|c| format!("[{}, {}]", c.x, c.y))
        .collect();
    writeln!(
        s,
        "{{\n  \"schema\": 1,\n  \"id\": \"{}\",\n  \"version\": 1,",
        level.id
    )?;
    writeln!(
        s,
        "  \"name\": \"{}\",\n  \"world\": \"{}\",",
        level.name, level.world
    )?;
    writeln!(
        s,
        "  \"size\": [4, 4],\n  \"blocked\": [{}],\n  \"cats\": [",
        cells.join(", ")
    )?;
    for (i, g) in level.guests.iter().enumerate() {
        let end = if i + 1 < level.guests.len() { "," } else { "" };
        let (cat, turn, [x, z]) = (&cats[g.cat].id, g.turn.quarters(), g.wait);
        writeln!(
            s,
            "    {{ \"cat\": \"{cat}\", \"turn\": {turn}, \"wait\": [{x:.2}, {z:.2}] }}{end}"
        )?;
    }
    writeln!(s, "  ]\n}}")?;
    Ok(s)
}
