use crate::{Board, Cell, Shape, Turn, solver};
use std::{error::Error, fmt};

/// Where a cat lies: the cell of its head and its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placement {
    pub at: Cell,
    pub turn: Turn,
}

/// For every cat of the puzzle: its place in the box, or nothing while it waits on the table.
pub type Layout = Vec<Option<Placement>>;

/// A level as the rules see it: fill the whole box with all the cats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    board: Board,
    shapes: Vec<Shape>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PuzzleError {
    NoCats,
    /// The cats cover this many cells, the box has that many.
    AreaMismatch {
        cats: usize,
        box_cells: usize,
    },
    BadLayout,
}

impl fmt::Display for PuzzleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCats => f.write_str("the puzzle has no cats"),
            Self::AreaMismatch { cats, box_cells } => {
                write!(f, "cats cover {cats} cells, the box has {box_cells}")
            }
            Self::BadLayout => f.write_str("the saved layout does not fit this puzzle"),
        }
    }
}

impl Error for PuzzleError {}

impl Puzzle {
    pub fn new(board: Board, shapes: Vec<Shape>) -> Result<Self, PuzzleError> {
        if shapes.is_empty() {
            return Err(PuzzleError::NoCats);
        }
        let cats = shapes.iter().map(Shape::len).sum();
        if cats != board.free_cells() {
            return Err(PuzzleError::AreaMismatch {
                cats,
                box_cells: board.free_cells(),
            });
        }
        Ok(Self { board, shapes })
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    /// Cells the cat would take, or the reason it cannot lie there. Other cats are not considered.
    pub(crate) fn mask(&self, cat: usize, p: Placement) -> Result<u64, Refusal> {
        let shape = self.shapes.get(cat).ok_or(Refusal::UnknownCat)?;
        let mut mask = 0;
        for c in shape.footprint(p.at, p.turn) {
            mask |= self.board.inside(c).ok_or(Refusal::OutsideBox)?;
        }
        if mask & !self.board.free() != 0 {
            return Err(Refusal::Blocked);
        }
        Ok(mask)
    }

    /// Cells taken by a whole layout; `None` when it breaks the rules.
    pub(crate) fn taken(&self, layout: &Layout) -> Option<u64> {
        if layout.len() != self.shapes.len() {
            return None;
        }
        let mut taken = 0;
        for (cat, p) in layout.iter().enumerate() {
            if let Some(p) = p {
                let mask = self.mask(cat, *p).ok()?;
                if taken & mask != 0 {
                    return None;
                }
                taken |= mask;
            }
        }
        Some(taken)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Place { cat: usize, to: Placement },
    Remove { cat: usize },
    Reset,
    Undo,
    Redo,
}

/// Why a command was not carried out. The state stays exactly as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    UnknownCat,
    OutsideBox,
    Blocked,
    /// Another cat already lies there.
    Occupied(usize),
    NothingToDo,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCat => f.write_str("no such cat in this puzzle"),
            Self::OutsideBox => f.write_str("the cat does not fit into the box"),
            Self::Blocked => f.write_str("a cell under the cat is blocked"),
            Self::Occupied(by) => write!(f, "cat {by} already lies there"),
            Self::NothingToDo => f.write_str("nothing to change"),
        }
    }
}

impl Error for Refusal {}

/// What a successful command did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Cats that lie differently now.
    pub cats: Vec<usize>,
    pub solved: bool,
}

/// Longer histories forget their oldest moves.
const HISTORY: usize = 256;

/// The only place that knows how the cats lie. It changes through [`Session::apply`] alone.
#[derive(Clone, Debug)]
pub struct Session {
    puzzle: Puzzle,
    layout: Layout,
    past: Vec<Layout>,
    future: Vec<Layout>,
}

impl Session {
    pub fn new(puzzle: Puzzle) -> Self {
        let layout = vec![None; puzzle.shapes.len()];
        Self {
            puzzle,
            layout,
            past: vec![],
            future: vec![],
        }
    }

    /// Continues a saved game. A layout that breaks the rules is refused as a whole.
    pub fn restore(puzzle: Puzzle, layout: Layout) -> Result<Self, PuzzleError> {
        puzzle.taken(&layout).ok_or(PuzzleError::BadLayout)?;
        Ok(Self {
            puzzle,
            layout,
            past: vec![],
            future: vec![],
        })
    }

    pub fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn is_solved(&self) -> bool {
        self.puzzle.taken(&self.layout) == Some(self.puzzle.board.free())
    }

    /// Would the cat fit there? Changes nothing: the preview under a carried cat asks this every frame.
    pub fn check(&self, cat: usize, to: Placement) -> Result<(), Refusal> {
        let mask = self.puzzle.mask(cat, to)?;
        for (other, p) in self.layout.iter().enumerate() {
            if let (true, Some(p)) = (other != cat, p)
                && self.puzzle.mask(other, *p)? & mask != 0
            {
                return Err(Refusal::Occupied(other));
            }
        }
        Ok(())
    }

    pub fn apply(&mut self, command: Command) -> Result<Change, Refusal> {
        let before = self.layout.clone();
        match command {
            Command::Place { cat, to } => {
                self.check(cat, to)?;
                self.commit(|layout| layout[cat] = Some(to))?;
            }
            Command::Remove { cat } => {
                if cat >= self.layout.len() {
                    return Err(Refusal::UnknownCat);
                }
                self.commit(|layout| layout[cat] = None)?;
            }
            Command::Reset => self.commit(|layout| layout.fill(None))?,
            Command::Undo => {
                let last = self.past.pop().ok_or(Refusal::NothingToDo)?;
                self.future.push(std::mem::replace(&mut self.layout, last));
            }
            Command::Redo => {
                let next = self.future.pop().ok_or(Refusal::NothingToDo)?;
                self.past.push(std::mem::replace(&mut self.layout, next));
            }
        }
        let cats = (0..before.len())
            .filter(|&i| before[i] != self.layout[i])
            .collect();
        Ok(Change {
            cats,
            solved: self.is_solved(),
        })
    }

    pub fn hint(&self) -> Option<solver::Hint> {
        solver::hint(&self.puzzle, &self.layout)
    }

    fn commit(&mut self, change: impl FnOnce(&mut Layout)) -> Result<(), Refusal> {
        let mut next = self.layout.clone();
        change(&mut next);
        if next == self.layout {
            return Err(Refusal::NothingToDo);
        }
        if self.past.len() == HISTORY {
            self.past.remove(0);
        }
        self.past.push(std::mem::replace(&mut self.layout, next));
        self.future.clear();
        Ok(())
    }
}
