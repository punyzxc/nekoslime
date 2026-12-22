use crate::Cell;
use std::{error::Error, fmt};

/// Boards fit into one 64-bit mask, eight cells to a row.
pub const MAX_SIDE: u8 = 8;

/// The wooden box: its size and the cells where nothing may lie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    width: u8,
    height: u8,
    free: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardError {
    WrongSize,
    BlockedOutside,
    NoFreeCells,
}

impl fmt::Display for BoardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongSize => "a board side must be from 1 to 8",
            Self::BlockedOutside => "a blocked cell lies outside the board",
            Self::NoFreeCells => "every cell of the board is blocked",
        })
    }
}

impl Error for BoardError {}

impl Board {
    pub fn new(width: u8, height: u8, blocked: &[Cell]) -> Result<Self, BoardError> {
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(BoardError::WrongSize);
        }
        let mut board = Self {
            width,
            height,
            free: 0,
        };
        for y in 0..height {
            board.free |= ((1u64 << width) - 1) << (y * MAX_SIDE);
        }
        for &c in blocked {
            board.free &= !board.inside(c).ok_or(BoardError::BlockedOutside)?;
        }
        if board.free == 0 {
            return Err(BoardError::NoFreeCells);
        }
        Ok(board)
    }

    pub fn width(&self) -> u8 {
        self.width
    }

    pub fn height(&self) -> u8 {
        self.height
    }

    /// All cells a cat may lie on.
    pub fn free(&self) -> u64 {
        self.free
    }

    pub fn free_cells(&self) -> usize {
        self.free.count_ones() as usize
    }

    pub fn is_blocked(&self, c: Cell) -> bool {
        self.inside(c).is_some_and(|bit| self.free & bit == 0)
    }

    /// The bit of a cell, or nothing when it is outside the box.
    pub fn inside(&self, c: Cell) -> Option<u64> {
        let (x, y) = (u8::try_from(c.x).ok()?, u8::try_from(c.y).ok()?);
        (x < self.width && y < self.height).then(|| 1 << (y * MAX_SIDE + x))
    }

    pub(crate) fn cell(bit_index: u32) -> Cell {
        let side = u32::from(MAX_SIDE);
        Cell::new((bit_index % side) as i8, (bit_index / side) as i8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largest_board_uses_every_bit() {
        assert_eq!(Board::new(8, 8, &[]).unwrap().free(), u64::MAX);
    }

    #[test]
    fn blocked_cells_are_not_free() {
        let b = Board::new(3, 2, &[Cell::new(1, 1)]).unwrap();
        assert_eq!(b.free_cells(), 5);
        assert!(b.is_blocked(Cell::new(1, 1)));
        assert!(!b.is_blocked(Cell::new(0, 0)));
        assert_eq!(
            Board::new(3, 2, &[Cell::new(3, 0)]),
            Err(BoardError::BlockedOutside)
        );
        assert_eq!(Board::new(0, 2, &[]), Err(BoardError::WrongSize));
        assert_eq!(Board::new(9, 2, &[]), Err(BoardError::WrongSize));
    }
}
