# Pin bump 7 of `mzlab-mol` and `mzlab-feat` (pin-bump-7), built

(root `Cargo.toml` and `Cargo.lock`; `crates/mzdraw/src/schema.rs` (the meaning text of the field `x` of `sprout`), `tests/data/mzlab_ops.txt`, `crates/mzdraw-wasm/tests/engine_edit.rs`, and this note. No code of the editor changed.)

## What moved

Both git dependencies moved together (rule 9; the test of `tests/schema.rs` holds them to one commit) from `3e3c47789961b690bdaed0f9ab9b6297bc1b7a80` to `bd80103b180f682f7101599fe6e421bfd53eb0cc` (mzLab `main`, the merge of #3886, "Place a sprout without a position in the free direction"; the old pin is an ancestor). Between the two pins the crates this repository builds changed in one thing only: `mzlab-mol` gained `free_xy` (`layout/free.rs`) and the `sprout` of `mzlab-feat` (`chem/edit_sprout.rs`) uses it when no place is given. In `Cargo.lock` only the git sources of the mzLab packages changed. `wasm-bindgen` is untouched.

## Goldens

The pin moved no golden output (`cargo test`, `tests/parity.mjs`, the cip golden: unchanged bytes). One golden changed by the schema text below, wanted: `tests/data/log/edit-schema.json`, the meaning of the field `x` of the row `sprout`; the same row in the table of `docs/mzdraw.md`. No flag of the schema moved: `sprout` already says `mzlab: true` (pin bump 6), and the list of operations the engine reads (`tests/data/mzlab_ops.txt`, re-read at the new pin: the same ten) is unchanged.

## A sprout without a place, on both sides

Until this pin the engine laid a sprout without `x`, `y` out at the end, as an `atom.add` without a place, so only a sprout with a place meant the same on both sides. Now the engine puts it one bond length from the atom in its free direction: 120 degrees counter-clockwise from the one placed neighbour, else the middle of the widest free angle. That is the rule of this editor (`build::sprout_angle`). Shown on the real engine (`crates/mzdraw-wasm/tests/engine_edit.rs`, `a_sprout_without_a_place_goes_where_the_engine_puts_it_from_a_bonded_atom`: the same operation without a place given to `chem::draw::draw_json` and to the editor):

- **Same place** (within the rounding of the two sides) from the ends and the middle of a chain, an atom of a double bond, a ring atom: wherever one direction is the free one.

## Where the two sides still differ (said, not hidden)

- **An atom with no bond.** The editor sprouts at 30 degrees, the engine to the east. Both one bond length away.
- **A tie of equally wide free angles** (three bonds at 120 degrees). Each side takes the first widest angle in its own order: the editor counts the angles from 0 to 360 degrees, the engine from -180 to 180 and starts from the angle that wraps round. Both places are the middle of a widest angle, one bond length away, but not always the same one: a branch point of a chain (`CC(C)C`) differs. Since the slice sprout-tie-outside (`docs/built/sprout-tie-outside.md`) the editor leaves an angle inside a ring to one outside it, so a substituted ring atom (methylcyclohexane), where the editor used to take the angle inside the ring, now gets the engine's place; the engine test says so.
- So a log for another reader still carries `x` and `y` to be sure; the log of this editor never depends on the rule: it writes a sprout as the `atom.add` (with the place it chose) and the `bond.add` it stands for.
- As in pin bump 6, unchanged: `el` required by the engine, `s` the editor's own field, `x_a` / `y_a` read by the engine only, the list forms `ids` / `bonds` read by the engine only, the ids and the keys of the refusals.

## About "all four engine items"

The four items of the mzLab side are: `ids` on `atom.set`, `bonds` on `bond.set` (#3884), the operation `sprout` (#3885), all three already at pin bump 6, and the placement of a sprout without a place (#3886), this pin. The first two are fields the engine reads and this editor does not: the rows `atom.set` and `bond.set` of the schema have no such field, so there is no flag to flip until the editor reads them (its own slice).

## Proof

fmt, clippy (`-D warnings`), `cargo test --locked`, `tools/build_site.sh` (build_site ok, under the cap), the `replay` example and `tests/parity.mjs`, `tests/e2e.mjs`, `tests/velocity.mjs --check`, `tools/queue_check.sh`.

## Not built

- Making the two rules agree on a bare atom and on a tie (one side has to move: a decision for the coordinator and the mzLab chat; the editor's 30 degrees and its order of the angles are in golden outputs).
- Reading `ids` / `bonds` in the editor, `x_a` / `y_a`, a converter of a page log to the engine's numbers.
- No e2e step: nothing of the page changed.
