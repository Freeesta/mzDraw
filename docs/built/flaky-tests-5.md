# flaky-tests-5: four ratio tests that failed under load now take more rounds, not a looser bound

Why: four CPU-time ratio tests failed at random in full runs on a loaded runner and passed on a rerun. Tests only; no production code changed, no bound changed (6, 10, 8 and about 8 as before).

## What was wrong

A bound on a ratio of two least CPU times is only as good as the least: noise only adds time, but a loaded machine can add it to every run of one side for a few seconds (a neighbour, a frequency step, SMT), and a fixed 5 to 15 rounds may not have one clean run of that side. Two of the tests also measured a small figure (the difference of two times; a plain edit of 60 microseconds), where the same noise is a large share.

## What changed

- `tests/support/timing.rs`: `best_of_set(warm, min_runs, max_runs, [closures], ok)`. The closures are run in turns (any number of them), the least of each is kept, and rounds go on past `min_runs`, up to `max_runs`, while the caller's `ok` is still false. The bound is the caller's and is not touched. A code that keeps the bound passes as soon as one round of each side was clean; a code that breaks it breaks it in every round and fails after the last one, so a real regression (quadratic is 16 against 4 to 8) is still caught.
- `display_ids.rs`, `the_work_grows_with_the_drawing_not_with_its_square`: the four series (small and large, with and without ids) in turns, at 30 and 120 structures (were 40 and 160, one pair of series at a time, best of 5), bound 6, 10 to 200 rounds. Larger sizes (80 and 320) were tried first and were worse under load (one failure of 12 runs, ratio 7.29): a run of a second is rarely clean, a run of 50 ms often is, so shorter runs and more rounds.
- `stereo_groups.rs`, `the_check_at_the_end_of_a_patch_costs_a_bounded_multiple_of_a_plain_edit`: each sample is 20 edits (the plain edit alone is some 60 microseconds, near what the clock tells from noise), in turns, bound 10, 15 to 60 rounds.
- `proposal.rs`, `one_remove_naming_every_atom_...`: `best_pair_until` (the `best_pair_with` of the file that goes on while the bound of 8 is not held), 9 to 40 rounds. `best_pair_with` is the same function with no extra rounds.
- `import_size.rs`, `the_import_of_a_drawing_with_coordinates_grows_with_its_size_up_to_the_cap`: was the small import, then the large one, best of 3 each (one after the other); now both in turns, bound `8 x small + 5 ms` as before, 5 to 30 rounds.

## Measured (this machine, 4 cores; the load is busy loops on all cores, `LOOPS` of them)

| test | old code | new code |
|---|---|---|
| display_ids | 2 failures in 25 runs, 12 loops (ratios 6.3 and 6.03, bound 6) | 0 in 25 at 6 loops, 0 in 25 at 12 loops; ratio min / median / max 2.76 / 4.74 / 5.64 and 2.46 / 4.94 / 5.94 (idle: 4.35) |
| stereo_groups | 2 failures in 60 runs, 16 loops | 0 in 120 runs (two batches of 60), 16 loops; ratio 7.5 to 8.7 (idle 7.5; bound 10) |
| proposal, one remove | 0 in 30 runs, 6 loops (the failure of the rename job, 8.25, did not reproduce here) | 0 in 29 runs, 6 loops; ratio 3.98 / 4.59 / 5.79 (bound 8; idle 5.47) |
| import_size, rings | 0 in 25 runs, 12 loops (did not reproduce here) | 0 in 25 runs, 12 loops; ratio of the rings case 5.56 / 5.87 / 6.85 (bound about 8; idle 5.65) |

The ratio a run prints is the one at the moment the rounds stop (the first round at which the bound holds), so it is at most the bound by construction when more rounds were needed; the failures counted above are the verdict.

## Not done

- `proposal` and `import_size` did not fail in the old code on this machine, so for those two the table shows no before and after, only that the new code holds under the same load and by how much. The rest of the file of `import_size` (`the_refusal_does_not_read_the_file`) and the other `best_of` callers have the same shape and were not changed here.
- The numbers are of this machine and of busy-loop load, not of the CI runner.

## Test of the helper

`crates/mzdraw/tests/timing_set.rs` tests `best_of_set` itself on closures that only count, no wall clock and no bound on a time: a bound that never holds runs exactly `max_runs` rounds (and the warm-up runs), `ok` is asked only from `min_runs` on, what `ok` is shown never goes up from round to round and what comes back is the last of it (the least of each side); a bound that holds stops at `min_runs`; one that holds later stops at that round; `max_runs` below `min_runs` still runs `min_runs`.
