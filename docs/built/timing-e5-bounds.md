# timing-e5-bounds: the "refused at once" bounds are CPU-time ratios

Why: four tests asserted a refusal with an absolute wall-clock bound (`< 1 s`, `Instant::now`) that can flake on a slow runner and that says nothing in a fast one (a refusal that took 900 ms would pass), and `proposal.rs` compared two CPU times with no margin (`refused <= held`). The property each guards is kept: a refusal comes before the work it saves. Tests only; no production code changed, no threshold of any other test touched.

## What changed

All on `tests/support/timing.rs` (thread CPU time, the two sides taken in turns), in debug and release, with a margin:

- `tptable.rs`, `a_big_drawing_is_refused_before_any_work`: the refusal of a drawing one atom over `MAX_ATOMS` against the table of a drawing a tenth of the cap (bonded pairs, so it is under the cap of structures); the refusal must cost at most a tenth of it. The two refusal keys are asserted as before; the table of the small drawing is asserted to succeed.
- `loss.rs`, both "refused at once" loops (the 25,002-atom chain with wedges, the 25,000 abbreviations with wedges): the refusal against listing a smaller drawing, in each format (a quarter of the chain, 6,250 atoms; a twentieth of the 25,000 abbreviations, 1,250 labelled atoms); the refusal must cost at most a quarter of it (helper `refused_before_the_work`). A format that answers at once with no per-atom work (the listing of a quarter under 100 microseconds: `sdf`, `rxn`) has nothing to come before and is not compared; the tests count the formats compared (at least 6 of 10 in the first loop, all 5 in the second), so the skip cannot grow unnoticed.
- `proposal.rs`, `refused <= held` twice (operations over the cap, ids over the cap): `best_pair_with` (in turns) and `refused * 4 <= held`. What each run does (refused with its key, held) is asserted outside the clock first.
- `timing_guard.rs`: `tptable.rs` no longer reads `Instant::now` and is taken off the list (a listed file that no longer does must be: the guard said so); the reason of `loss.rs` no longer says "refusals at once".

## Measured, before and after (this machine, one test thread)

| test | before | after, debug | after, release |
|---|---|---|---|
| tptable refusal | wall clock < 1 s (the refusal took microseconds) | refusal 8 us, table of a tenth 52 ms (bound: refusal x 10 <= table) | 1.4 us, 11.6 ms |
| loss, chain, molfile / ket / cdxml / cml | < 1 s | refusal 2-3 us, quarter listed 176-254 ms | 0.6-1.0 us, 45-68 ms |
| loss, abbreviations, molfile / ket / cdxml / cml | < 1 s | refusal 22-24 ms, 1/20 listed 374-461 ms (ratio 16-19, bound 4) | 6.2-6.3 ms, 91-126 ms (ratio 14-20) |
| proposal, operations | refused <= held, no margin | refusing 0.055 ms, holding 14.9 ms (270 times) | 0.037 ms, 3.7 ms |
| proposal, ids | refused <= held, no margin | refusing 1.7 ms, holding 297 ms | 0.70 ms, 38.9 ms |

The tightest margin is the abbreviation refusal (it counts the atoms its labels expand to, so it does a linear scan): 14 to 20 times under the listing against a bound of 4.
