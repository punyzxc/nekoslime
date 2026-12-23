use crate::Document;
use neko_content::{CatDef, LevelDef, placement};
use neko_core::Layout;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Progress of the player. Levels and cats are named by their ids, never by their order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub levels: BTreeMap<String, LevelProgress>,
    /// The level left unfinished.
    pub game: Option<SavedGame>,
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
    const SCHEMA: u32 = 1;
    const UPGRADES: &'static [fn(Value) -> Value] = &[];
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
