# timing-e1-pathway: the 200-node pathway test asserts in debug and in release

Why: `two_hundred_nodes_in_time` (crates/mzdraw/tests/pathway.rs) guarded its bound with `if !cfg!(debug_assertions)`. CI runs the tests in debug, so the bound never asserted there; in release it was an absolute wall-clock bound that `timing_guard.rs` did not see. Tests only; no production code changed.

## What changed

- The test now compares the cost of layout and ops for a 50-node and a 200-node tree (4 times the nodes), taken in turns with `best_of_pair` of `tests/support/timing.rs` (thread CPU time, 1 warm-up, least of 5). It asserts in debug and in release.
- The bound is a ratio: large <= 32 x small. Quadratic growth gives 16, so 32 is a margin of 2 over quadratic and about 4 over what is measured. No absolute figure.
- `big200` (the fixture) is still laid out in the test and its op count is printed.

## Measured (this machine, one test thread)

| build | 50 nodes | 200 nodes | ratio |
|---|---|---|---|
| debug | 1.7 ms | 13.7 ms | 7.7 / 7.9 / 8.1 (min / median / max of 15 runs) |
| release | 0.33 ms | 2.2 ms | 6.8 (one run) |

Before: debug asserted nothing; release asserted `< 100 ms` on the wall clock.
