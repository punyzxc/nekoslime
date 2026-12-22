use neko_core::*;

fn shape(cells: &[(i8, i8)], links: &[(usize, usize)]) -> Shape {
    Shape::new(
        cells.iter().map(|c| Cell::new(c.0, c.1)).collect(),
        links.to_vec(),
    )
    .unwrap()
}
fn one() -> Shape {
    shape(&[(0, 0)], &[])
}
fn i2() -> Shape {
    shape(&[(0, 0), (0, 1)], &[(0, 1)])
}
fn i3() -> Shape {
    shape(&[(0, 0), (1, 0), (2, 0)], &[(0, 1), (1, 2)])
}
fn l3() -> Shape {
    shape(&[(0, 0), (0, 1), (1, 0)], &[(0, 1), (0, 2)])
}
fn at(x: i8, y: i8, turn: u8) -> Placement {
    Placement {
        at: Cell::new(x, y),
        turn: Turn::new(turn),
    }
}
fn small() -> Puzzle {
    Puzzle::new(
        Board::new(4, 3, &[]).unwrap(),
        vec![l3(), l3(), i3(), i2(), one()],
    )
    .unwrap()
}
fn rnd(s: &mut u64) -> usize {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    (*s >> 20) as usize
}

#[test]
fn wrong_moves_change_nothing() {
    let mut s = Session::new(small());
    s.apply(Command::Place {
        cat: 0,
        to: at(0, 0, 0),
    })
    .unwrap();
    let before = s.layout().clone();
    let tries = [
        (
            Command::Place {
                cat: 2,
                to: at(2, 0, 0),
            },
            Refusal::OutsideBox,
        ),
        (
            Command::Place {
                cat: 2,
                to: at(-1, 1, 0),
            },
            Refusal::OutsideBox,
        ),
        (
            Command::Place {
                cat: 4,
                to: at(0, 1, 0),
            },
            Refusal::Occupied(0),
        ),
        (
            Command::Place {
                cat: 9,
                to: at(0, 0, 0),
            },
            Refusal::UnknownCat,
        ),
        (Command::Remove { cat: 3 }, Refusal::NothingToDo),
        (Command::Remove { cat: 9 }, Refusal::UnknownCat),
        (Command::Redo, Refusal::NothingToDo),
    ];
    for (command, why) in tries {
        assert_eq!(s.apply(command), Err(why), "{command:?}");
        assert_eq!(s.layout(), &before);
    }
    s.apply(Command::Undo).unwrap();
    assert!(!s.can_undo(), "refused moves must not enter the history");
}

#[test]
fn a_cat_may_shift_over_its_own_cells() {
    let mut s = Session::new(small());
    s.apply(Command::Place {
        cat: 2,
        to: at(0, 0, 0),
    })
    .unwrap();
    s.apply(Command::Place {
        cat: 2,
        to: at(1, 0, 0),
    })
    .unwrap();
    assert_eq!(s.layout()[2], Some(at(1, 0, 0)));
}

#[test]
fn blocked_cells_refuse_cats() {
    let p = Puzzle::new(
        Board::new(3, 1, &[Cell::new(1, 0)]).unwrap(),
        vec![one(), one()],
    )
    .unwrap();
    let mut s = Session::new(p);
    assert_eq!(
        s.apply(Command::Place {
            cat: 0,
            to: at(1, 0, 0)
        }),
        Err(Refusal::Blocked)
    );
}

#[test]
fn random_play_keeps_the_rules_and_undo_is_exact() {
    let mut seed = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..200 {
        let mut s = Session::new(small());
        let mut states = vec![s.layout().clone()];
        for _ in 0..60 {
            let cat = rnd(&mut seed) % 5;
            let command = match rnd(&mut seed) % 10 {
                0 => Command::Remove { cat },
                1 if rnd(&mut seed).is_multiple_of(8) => Command::Reset,
                _ => Command::Place {
                    cat,
                    to: at(
                        rnd(&mut seed) as i8 % 6,
                        rnd(&mut seed) as i8 % 5,
                        rnd(&mut seed) as u8 % 4,
                    ),
                },
            };
            if s.apply(command).is_ok() {
                states.push(s.layout().clone());
            }
            assert!(
                Session::restore(small(), s.layout().clone()).is_ok(),
                "cats overlap or stick out"
            );
        }
        for want in states.iter().rev().skip(1) {
            s.apply(Command::Undo).unwrap();
            assert_eq!(s.layout(), want);
        }
        for want in states.iter().skip(1) {
            s.apply(Command::Redo).unwrap();
            assert_eq!(s.layout(), want);
        }
    }
}

#[test]
fn a_broken_save_is_refused() {
    let mut l: Layout = vec![None; 5];
    l[0] = Some(at(0, 0, 0));
    l[4] = Some(at(1, 0, 0));
    assert_eq!(
        Session::restore(small(), l).unwrap_err(),
        PuzzleError::BadLayout
    );
    assert_eq!(
        Session::restore(small(), vec![None; 3]).unwrap_err(),
        PuzzleError::BadLayout
    );
}

#[test]
fn hints_lead_to_the_end_from_any_position() {
    let mut seed = 77;
    for _ in 0..60 {
        let mut s = Session::new(small());
        for _ in 0..12 {
            let _ = s.apply(Command::Place {
                cat: rnd(&mut seed) % 5,
                to: at(
                    rnd(&mut seed) as i8 % 4,
                    rnd(&mut seed) as i8 % 3,
                    rnd(&mut seed) as u8 % 4,
                ),
            });
        }
        let mut steps = 0;
        while !s.is_solved() {
            let command = match s.hint().expect("this puzzle always has a way out") {
                Hint::Put { cat, to } => Command::Place { cat, to },
                Hint::TakeBack { cat } => Command::Remove { cat },
            };
            s.apply(command).unwrap();
            steps += 1;
            assert!(steps <= 10, "hints go round in circles");
        }
        assert_eq!(s.hint(), None);
    }
}

#[test]
fn impossible_puzzles_are_recognised() {
    // two long cats cannot fill a 3x3 ring around a blocked centre together with a pair
    let ring = Board::new(3, 3, &[Cell::new(1, 1)]).unwrap();
    let p = Puzzle::new(ring, vec![i3(), i3(), i2()]).unwrap();
    assert_eq!(count_solutions(&p, 10), 0);
    assert_eq!(hint(&p, &vec![None; 3]), None);
    assert_eq!(
        Puzzle::new(Board::new(2, 2, &[]).unwrap(), vec![i3()]),
        Err(PuzzleError::AreaMismatch {
            cats: 3,
            box_cells: 4
        })
    );
}

#[test]
fn solutions_fill_the_box() {
    let p = small();
    let full = solve(&p, &vec![None; 5]).expect("solvable");
    assert!(Session::restore(p, full).unwrap().is_solved());
}
