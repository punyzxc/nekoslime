use std::{error::Error, fmt};

/// One square of the grid. `x` grows to the right, `y` towards the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub x: i8,
    pub y: i8,
}

impl Cell {
    pub const ZERO: Cell = Cell::new(0, 0);

    pub const fn new(x: i8, y: i8) -> Self {
        Self { x, y }
    }

    pub fn offset(self, by: Cell) -> Self {
        Self::new(self.x.saturating_add(by.x), self.y.saturating_add(by.y))
    }
}

/// Quarter turns clockwise, seen from above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Turn(u8);

impl Turn {
    pub const ALL: [Turn; 4] = [Turn(0), Turn(1), Turn(2), Turn(3)];

    pub const fn new(quarters: u8) -> Self {
        Self(quarters % 4)
    }

    pub const fn quarters(self) -> u8 {
        self.0
    }

    pub const fn next(self) -> Self {
        Self::new(self.0 + 1)
    }

    pub fn apply(self, c: Cell) -> Cell {
        match self.0 {
            0 => c,
            1 => Cell::new(-c.y, c.x),
            2 => Cell::new(-c.x, -c.y),
            _ => Cell::new(c.y, -c.x),
        }
    }
}

/// The figure of a cat: the head is always the cell (0, 0), `links` say which cells share a body joint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    cells: Vec<Cell>,
    links: Vec<(usize, usize)>,
}

/// The slime body has room for nine nodes, that is five cells in a row.
pub const MAX_CELLS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    WrongSize,
    HeadNotAtOrigin,
    RepeatedCell,
    BadLink,
}

impl fmt::Display for ShapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongSize => "a shape needs from 1 to 5 cells",
            Self::HeadNotAtOrigin => "the first cell must be (0, 0)",
            Self::RepeatedCell => "a cell is listed twice",
            Self::BadLink => {
                "links must connect neighbouring cells into one body, starting from the head"
            }
        })
    }
}

impl Error for ShapeError {}

impl Shape {
    pub fn new(cells: Vec<Cell>, links: Vec<(usize, usize)>) -> Result<Self, ShapeError> {
        if cells.is_empty() || cells.len() > MAX_CELLS {
            return Err(ShapeError::WrongSize);
        }
        if cells[0] != Cell::ZERO {
            return Err(ShapeError::HeadNotAtOrigin);
        }
        if (1..cells.len()).any(|i| cells[..i].contains(&cells[i])) {
            return Err(ShapeError::RepeatedCell);
        }
        // A tree: every link brings exactly one new cell to those already reached.
        let mut reached = vec![false; cells.len()];
        reached[0] = true;
        if links.len() + 1 != cells.len() {
            return Err(ShapeError::BadLink);
        }
        for &(a, b) in &links {
            let (Some(p), Some(q)) = (cells.get(a), cells.get(b)) else {
                return Err(ShapeError::BadLink);
            };
            let near = p.x.abs_diff(q.x) + p.y.abs_diff(q.y) == 1;
            if !near || !reached[a] || reached[b] {
                return Err(ShapeError::BadLink);
            }
            reached[b] = true;
        }
        Ok(Self { cells, links })
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn links(&self) -> &[(usize, usize)] {
        &self.links
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// A shape always has at least one cell.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Cells taken by the figure when its head stands at `at`.
    pub fn footprint(&self, at: Cell, turn: Turn) -> impl Iterator<Item = Cell> + '_ {
        self.cells.iter().map(move |&c| at.offset(turn.apply(c)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_turns_bring_every_cell_back() {
        for x in -3..=3 {
            for y in -3..=3 {
                let c = Cell::new(x, y);
                let turned = (0..4).fold(c, |c, _| Turn::new(1).apply(c));
                assert_eq!(turned, c);
                assert_eq!(
                    Turn::new(1).apply(Turn::new(2).apply(c)),
                    Turn::new(3).apply(c)
                );
            }
        }
    }

    #[test]
    fn broken_shapes_are_rejected() {
        let c = Cell::new;
        assert_eq!(Shape::new(vec![], vec![]), Err(ShapeError::WrongSize));
        assert_eq!(
            Shape::new(vec![c(1, 0)], vec![]),
            Err(ShapeError::HeadNotAtOrigin)
        );
        assert_eq!(
            Shape::new(vec![c(0, 0), c(0, 0)], vec![(0, 1)]),
            Err(ShapeError::RepeatedCell)
        );
        assert_eq!(
            Shape::new(vec![c(0, 0), c(2, 0)], vec![(0, 1)]),
            Err(ShapeError::BadLink)
        );
        assert_eq!(
            Shape::new(vec![c(0, 0), c(1, 0)], vec![]),
            Err(ShapeError::BadLink)
        );
        assert_eq!(
            Shape::new(vec![c(0, 0), c(1, 0)], vec![(0, 7)]),
            Err(ShapeError::BadLink)
        );
    }
}
