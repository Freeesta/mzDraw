//! The helper `timing::best_of_set` of `support/timing.rs`, on closures that only count (no wall clock, no bound on a time): how many
//! times each one runs, when the rounds stop, and that what comes back is the least of each side over the rounds that ran.

use std::cell::Cell;
use std::time::Duration;

#[path = "support/timing.rs"]
mod timing;

#[test]
fn a_bound_that_never_holds_runs_exactly_max_runs_rounds_and_returns_the_least_of_each_side() {
    let (a, b, c) = (Cell::new(0), Cell::new(0), Cell::new(0));
    let seen: std::cell::RefCell<Vec<[Duration; 3]>> = Default::default();
    let best = timing::best_of_set(
        2,
        3,
        7,
        &mut [
            &mut || a.set(a.get() + 1),
            &mut || b.set(b.get() + 1),
            &mut || c.set(c.get() + 1),
        ],
        |t| {
            seen.borrow_mut().push(*t);
            false
        },
    );
    // 2 runs that are not timed and 7 rounds of each side: `ok` is asked only from the 3rd round on (5 times), never stops it
    for n in [&a, &b, &c] {
        assert_eq!(n.get(), 2 + 7);
    }
    let seen = seen.into_inner();
    assert_eq!(seen.len(), 7 - 3 + 1);
    // the least of each side: what `ok` is shown never goes up from one round to the next, and what comes back is the last of them
    for w in seen.windows(2) {
        for k in 0..3 {
            assert!(
                w[1][k] <= w[0][k],
                "side {k} went up: {:?} then {:?}",
                w[0],
                w[1]
            );
        }
    }
    assert_eq!(&best, seen.last().unwrap());
    assert!(
        best.iter().all(|d| *d != Duration::MAX),
        "every side was timed"
    );
}

#[test]
fn a_bound_that_holds_stops_at_min_runs() {
    let (a, b) = (Cell::new(0), Cell::new(0));
    let asked = Cell::new(0);
    let best = timing::best_of_set(
        1,
        4,
        50,
        &mut [&mut || a.set(a.get() + 1), &mut || b.set(b.get() + 1)],
        |_| {
            asked.set(asked.get() + 1);
            true
        },
    );
    // 1 run that is not timed and 4 rounds, the first time `ok` is asked (at the 4th round) it holds: not asked before, no round after
    assert_eq!((a.get(), b.get()), (1 + 4, 1 + 4));
    assert_eq!(asked.get(), 1);
    assert!(best.iter().all(|d| *d != Duration::MAX));
}

#[test]
fn a_bound_that_holds_after_min_runs_stops_at_that_round() {
    let n = Cell::new(0);
    let asked = Cell::new(0);
    timing::best_of_set(0, 2, 20, &mut [&mut || n.set(n.get() + 1)], |_| {
        asked.set(asked.get() + 1);
        asked.get() == 3 // the 2nd, 3rd and 4th rounds are asked: it holds at the third question, the 4th round
    });
    assert_eq!((n.get(), asked.get()), (4, 3));
}

#[test]
fn max_runs_below_min_runs_still_runs_min_runs_rounds() {
    let n = Cell::new(0);
    timing::best_of_set(0, 5, 2, &mut [&mut || n.set(n.get() + 1)], |_| false);
    assert_eq!(n.get(), 5);
}
