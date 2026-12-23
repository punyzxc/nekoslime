//! The jelly: shape, movement and the data the video card draws it from. No engine here, so everything can be tested alone.
//!
//! One cell is one unit; x goes right, y up, z towards the player. A body is a chain of nodes twice as dense as its cells.
mod body;
mod bubble;
mod field;
mod figure;
mod gpu;
mod herd;
mod loaf;
mod surface;

pub use body::{Body, Node, WALL_INNER, WALL_OUTER, WALL_TOP};
pub use bubble::{Bubble, Dice};
pub use field::{Pose, into_walls, overlap, round_cone, smin};
pub use figure::{Figure, Link, MAX_NODES};
pub use gpu::{KEY_DIR, MAX_BUBBLES, Piece};
pub use herd::{CLOTH, HOVER, Herd, Landing, STEP};
pub use loaf::Loaf;
pub use surface::{Surface, skin};
