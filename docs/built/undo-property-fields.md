# undo-property-fields: the apply-then-undo property reaches iso, rad, h and the wedge mark

Why: the audit said the undo property test (`undo_restores_the_identical_document_and_redo_the_identical_result`, crates/mzdraw/tests/ops.rs) never set the isotope, the radical or the explicit hydrogen count of `atom.set`, and that `bond.add` was always order 1. Re-checked first: `bond.add` was already drawn with order 1 to 3 in `random_step`; what it never set was the wedge mark `s` (always 0). The three atom fields were `None` in every random step. Tests only; no production code changed.

## What changed

- `random_step`, `atom.set`: `iso` in {none, 0, 13, 2000}, `rad` in {none, 0, 2, 5} (5 is clamped to 3 by the op), `h` in {none, 0, 3}.
- `random_step`, `bond.add`: order 1 to 3 as before, and `s` in {0, 1, 2, 3} (the op refuses a mark that does not fit the order; the refusal must change nothing, which the test already asserts).
- Coverage guard, as the test already has for lone pairs and curves: the test counts the steps after which the document has an isotope, a radical, an explicit `h`, a wedged bond, a bond of order above 1, and fails if any is 20 or fewer. Measured, 40 seeds of 60 steps (2400 steps): iso 796, rad 653, h 965, wedge 1123, order 1450 (lone pairs 504, as before in kind).
- The assertions of the property (every intermediate state restored by undo, redo equal, the log alone rebuilds the document) are unchanged.
