//! Rules of NekoSlime. Everything here is discrete: cells, quarter turns, moves.
//! The renderer shows this state but never decides it.
mod board;
mod session;
mod shape;
mod solver;

pub use board::{Board, BoardError, MAX_SIDE};
pub use session::{Change, Command, Layout, Placement, Puzzle, PuzzleError, Refusal, Session};
pub use shape::{Cell, MAX_CELLS, Shape, ShapeError, Turn};
pub use solver::{Hint, count_solutions, hint, solve};
