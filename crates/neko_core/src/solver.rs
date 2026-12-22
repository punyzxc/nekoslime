//! Exact cover by backtracking: the first empty cell must be covered by somebody, so try everybody who can.
use crate::{Board, Cell, Layout, Placement, Puzzle, Turn};

/// What to suggest to a player who is stuck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// This cat goes here.
    Put { cat: usize, to: Placement },
    /// With this cat where it lies the box cannot be filled.
    TakeBack { cat: usize },
}

/// Every distinct way each cat can lie in the empty box, sorted by its first cell.
struct Ways {
    by_cell: Vec<Vec<(usize, u64, Placement)>>,
}

impl Ways {
    fn new(puzzle: &Puzzle) -> Self {
        let mut by_cell = vec![vec![]; 64];
        let board = puzzle.board();
        for cat in 0..puzzle.shapes().len() {
            let mut seen = vec![];
            for turn in Turn::ALL {
                for y in 0..board.height() as i8 {
                    for x in 0..board.width() as i8 {
                        let p = Placement {
                            at: Cell::new(x, y),
                            turn,
                        };
                        if let Ok(mask) = puzzle.mask(cat, p)
                            && !seen.contains(&mask)
                        {
                            seen.push(mask);
                            by_cell[mask.trailing_zeros() as usize].push((cat, mask, p));
                        }
                    }
                }
            }
        }
        Self { by_cell }
    }
}

/// Walks all solutions that keep the cats already placed; `found` returns false to stop.
fn search(
    ways: &Ways,
    empty: u64,
    layout: &mut Layout,
    found: &mut dyn FnMut(&Layout) -> bool,
) -> bool {
    if empty == 0 {
        return found(layout);
    }
    for &(cat, mask, p) in &ways.by_cell[empty.trailing_zeros() as usize] {
        if layout[cat].is_none() && mask & !empty == 0 {
            layout[cat] = Some(p);
            let go_on = search(ways, empty & !mask, layout, found);
            layout[cat] = None;
            if !go_on {
                return false;
            }
        }
    }
    true
}

/// A full layout that keeps the cats already placed, if there is one.
pub fn solve(puzzle: &Puzzle, from: &Layout) -> Option<Layout> {
    solve_with(&Ways::new(puzzle), puzzle, from)
}

fn solve_with(ways: &Ways, puzzle: &Puzzle, from: &Layout) -> Option<Layout> {
    let empty = puzzle.board().free() & !puzzle.taken(from)?;
    let mut answer = None;
    search(ways, empty, &mut from.clone(), &mut |l| {
        answer = Some(l.clone());
        false
    });
    answer
}

/// Number of different solutions, counting no further than `limit`.
pub fn count_solutions(puzzle: &Puzzle, limit: usize) -> usize {
    let mut n = 0;
    let mut layout = vec![None; puzzle.shapes().len()];
    if limit > 0 {
        search(
            &Ways::new(puzzle),
            puzzle.board().free(),
            &mut layout,
            &mut |_| {
                n += 1;
                n < limit
            },
        );
    }
    n
}

/// One helpful step from the current layout. `None` when the puzzle is solved or has no solution at all.
pub fn hint(puzzle: &Puzzle, layout: &Layout) -> Option<Hint> {
    let ways = Ways::new(puzzle);
    if let Some(full) = solve_with(&ways, puzzle, layout) {
        // the biggest waiting cat helps the most
        let cat = (0..layout.len())
            .filter(|&i| layout[i].is_none())
            .max_by_key(|&i| (puzzle.shapes()[i].len(), std::cmp::Reverse(i)))?;
        return full[cat].map(|to| Hint::Put { cat, to });
    }
    // Somebody lies wrong. Prefer one cat whose removal is enough; otherwise free the box step by step.
    let placed: Vec<usize> = (0..layout.len()).filter(|&i| layout[i].is_some()).collect();
    let without = |cat: usize| {
        let mut l = layout.clone();
        l[cat] = None;
        l
    };
    let enough = placed
        .iter()
        .copied()
        .find(|&cat| solve_with(&ways, puzzle, &without(cat)).is_some());
    if let Some(cat) = enough {
        return Some(Hint::TakeBack { cat });
    }
    let answer = solve_with(&ways, puzzle, &vec![None; layout.len()])?;
    let wrong = placed.iter().copied().find(|&cat| {
        let mask = |p: Option<Placement>| p.and_then(|p| puzzle.mask(cat, p).ok());
        mask(layout[cat]) != mask(answer[cat])
    });
    wrong.map(|cat| Hint::TakeBack { cat })
}

impl Board {
    /// Cells of a mask, for drawing.
    pub fn cells_of(mask: u64) -> impl Iterator<Item = Cell> {
        (0..64).filter(move |i| mask >> i & 1 == 1).map(Board::cell)
    }
}
