use crate::Document;
use neko_content::{CatDef, Content, LevelDef, placement};
use neko_core::Layout;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Progress of the player. Levels and cats are named by their ids, never by their order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub levels: BTreeMap<String, LevelProgress>,
    /// What the player has chosen for the cats. Cats this game does not know keep their place.
    pub cats: BTreeMap<String, CatProfile>,
    /// The cat that lies on the cushion of the first screen.
    pub favourite: Option<String>,
    /// The level left unfinished.
    pub game: Option<SavedGame>,
}

/// The choice of the player for one cat. It changes only how the cat looks and sounds, never the puzzle.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CatProfile {
    /// A name of its own; without it the cat keeps the one it came with.
    pub name: Option<String>,
}

/// Longest name of a cat, in letters.
pub const NAME_LENGTH: usize = 16;

/// Letters that the font of the game can draw, and the few signs a name may need.
pub fn fits_a_name(c: char) -> bool {
    match c {
        ' ' | '-' | '\'' | '.' | '!' | '?' | '&' => true,
        '0'..='9' | 'A'..='Z' | 'a'..='z' => true,
        // Latin with marks
        '\u{c0}'..='\u{17e}' => !matches!(c, '×' | '÷'),
        // Cyrillic of the languages that Onest speaks
        '\u{401}'..='\u{40c}' | '\u{40e}'..='\u{44f}' | '\u{451}'..='\u{45c}' => true,
        '\u{45e}' | '\u{45f}' | '\u{490}'..='\u{49d}' | '\u{4a0}'..='\u{4a5}' => true,
        '\u{4aa}' | '\u{4ab}' | '\u{4ae}'..='\u{4b3}' | '\u{4b6}'..='\u{4bb}' => true,
        '\u{4d0}'..='\u{4d9}' | '\u{4e2}'..='\u{4eb}' | '\u{4ee}'..='\u{4f5}' => true,
        _ => false,
    }
}

/// A name as it will be kept: only letters that can be drawn, single spaces, not too long. Nothing left = no name.
fn tidy_name(name: &str) -> Option<String> {
    let words: String = name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| fits_a_name(*c))
        .collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = words.chars().take(NAME_LENGTH).collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_owned())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelProgress {
    pub solved: bool,
    /// The best result so far, up to three.
    pub stars: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGame {
    pub level: String,
    pub version: u32,
    /// Only the cats that lie in the box.
    pub cats: BTreeMap<String, SavedCat>,
    /// How many hints were asked for.
    #[serde(default)]
    pub hints: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCat {
    pub x: i8,
    pub y: i8,
    pub turn: u8,
}

impl Document for Profile {
    const FILE: &'static str = "profile.json";
    const SCHEMA: u32 = 2;
    // 2: names of the cats and the favourite one; an older game would have thrown them away
    const UPGRADES: &'static [fn(Value) -> Value] = &[|v| v];

    fn tidy(&mut self) {
        for cat in self.cats.values_mut() {
            cat.name = cat.name.as_deref().and_then(tidy_name);
        }
    }
}

impl Profile {
    /// The name of a cat. Everybody who speaks about a cat asks here.
    pub fn name_of<'a>(&'a self, cat: &'a CatDef) -> &'a str {
        let own = self.cats.get(&cat.id).and_then(|c| c.name.as_deref());
        own.unwrap_or(&cat.name)
    }

    /// Gives a cat a name. An empty one brings back the name it came with. False when nothing has changed.
    pub fn rename(&mut self, cat: &CatDef, name: &str) -> bool {
        let name = tidy_name(name).filter(|n| *n != cat.name);
        let now = self.cats.get(&cat.id).and_then(|c| c.name.as_ref());
        if now == name.as_ref() {
            return false;
        }
        self.cats.entry(cat.id.clone()).or_default().name = name;
        true
    }

    /// Has the player met this cat? Those who live at home from the start, and everybody from a finished level.
    pub fn knows(&self, content: &Content, cat: usize) -> bool {
        content.cats[cat].at_home
            || content.levels.iter().any(|l| {
                self.levels.get(&l.id).is_some_and(|p| p.solved)
                    && l.guests.iter().any(|g| g.cat == cat)
            })
    }

    /// The big cat of the first screen, and the small one on top of it.
    pub fn pair(&self, content: &Content) -> (usize, usize) {
        let chosen = self.favourite.as_ref();
        let chosen = content.cats.iter().position(|c| Some(&c.id) == chosen);
        let at_home = |not: Option<usize>| {
            (0..content.cats.len()).find(|c| content.cats[*c].at_home && Some(*c) != not)
        };
        let big = chosen
            .filter(|c| self.knows(content, *c))
            .or(at_home(None))
            .unwrap_or(0);
        (big, at_home(Some(big)).unwrap_or(big))
    }
}

impl SavedGame {
    pub fn new(level: &LevelDef, cats: &[CatDef], layout: &Layout, hints: u8) -> Self {
        let cats = level
            .guests
            .iter()
            .zip(layout)
            .filter_map(|(g, p)| {
                let p = (*p)?;
                let saved = SavedCat {
                    x: p.at.x,
                    y: p.at.y,
                    turn: p.turn.quarters(),
                };
                Some((cats[g.cat].id.clone(), saved))
            })
            .collect();
        Self {
            level: level.id.clone(),
            version: level.version,
            cats,
            hints,
        }
    }

    /// The layout for this level, or nothing when the level has changed since or a cat is unknown.
    pub fn layout(&self, level: &LevelDef, cats: &[CatDef]) -> Option<Layout> {
        if self.level != level.id || self.version != level.version {
            return None;
        }
        let mut layout = vec![None; level.guests.len()];
        for (id, c) in &self.cats {
            let i = level.guests.iter().position(|g| cats[g.cat].id == *id)?;
            if c.turn > 3 {
                return None;
            }
            layout[i] = Some(placement(c.x, c.y, c.turn));
        }
        Some(layout)
    }
}
