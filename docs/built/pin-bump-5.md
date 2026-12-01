# Pin bump 5 of `mzlab-mol` and `mzlab-feat` (pin-bump-5), built

(root `Cargo.toml` and `Cargo.lock`; `crates/mzdraw/src/schema.rs` (two rows), `tests/data/mzlab_ops.txt`, one test file, and this note. No code of the editor changed.)

## What moved

Both git dependencies moved together (rule 9), from `5c74fbfb72e91c21b03269671b660fa72911290f` to `27e501fd0869b278f4cf2a39d537b332e04651ad` (mzLab `main`, the merge of #3880, "Add the atoms.xy op to the draw_edit/1 patch language"; the old pin is an ancestor). In `Cargo.lock` only the git sources of the mzLab packages changed. `wasm-bindgen` is untouched.

## Goldens

The pin moved no golden output: `cargo test --locked` and the parity run pass with the files of `tests/data/log/` as they were. One golden changed by the schema rows below, wanted: `tests/data/log/edit-schema.json`, the rows `stereo.group`, `atoms.xy` (their `mzlab` flags) and the command `clean` (its meaning text); the same rows in the table of `docs/mzdraw.md`.

## The edit language is engine-side for `atoms.xy` and `stereo.group`

`draw_edit/1` of the pinned `mzlab-feat` (`crates/mzlab-feat/src/chem/edit.rs`, the `match name` of `apply`) reads nine operations: `atom.add`, `atom.set`, `bond.add`, `bond.set`, `remove`, `move`, `merge`, `stereo.group` and `atoms.xy` (`chem/edit_xy.rs`). `tests/data/mzlab_ops.txt` is that list at the pin, and `tests/schema.rs` now reads the pin from the root `Cargo.toml` and fails when the list is not the one of the pinned commit (it named an older commit by hand before). The same test asserts that the two `rev` of the root `Cargo.toml` are one commit (rule 9, both together). `engine_edit.rs` is compiled only with the feature `mzlab` (the engine).

- `atoms.xy`: the engine reads the operation as this repository writes it, `{"op":"atoms.xy","atoms":[...],"xy":[[x,y],...]}`, the bare `xy` in bond lengths (1 bond length is 1.5 angstrom in its scene). Shown by a test on the real engine, not only read in its source: `crates/mzdraw-wasm/tests/engine_edit.rs` gives the operation the editor logs to `chem::draw::draw_json` (the route of `mzlab-cli mol draw`) and the atoms end at the same places as in the editor; the same places given as `xy_a` (angstrom) give the same scene; lists of another length and an unknown atom are refused on both sides.
- `stereo.group`: the same test file gives the operation the editor logs to the engine, which takes it, and refuses, as the editor does, a group on an atom that is no stereocentre.
- The schema rows of both operations say `mzlab: true` (the row of `stereo.group` still said false after pin bump 4, which documented the parity without moving the flag).

## Where the two sides still differ (said, not hidden)

- Ids: the engine names atoms by its own numbers from 0 in the order of its record, the editor by document ids from 1; a log of the page replays in the engine only after that renaming (so for every operation, not new here).
- `xy_a` (angstrom) is read by the engine only; the editor reads and writes the bare `xy`. The engine writes its inverse in `xy_a`.
- Rounding: the engine rounds a place to 4 decimals in angstrom, the editor in bond lengths, so two places may differ by less than 0.0001 of a bond length.
- An atom named twice in one `atoms.xy`: refused here (`error.draw2.atomsXy`), taken by the engine (the last place stands).
- Keys of the refusals: `err.mol.draw.edit` with a reason (`unknown_atom`, `xy_length`, `xy_not_finite`, `not_stereocentre`) there; `error.draw2.noAtom`, `error.draw2.atomsXy`, `error.draw2.coordinate`, `error.draw2.stereoGroup` here.

## Proof

fmt, clippy (`-D warnings`), `cargo test --locked`, `tools/build_site.sh` (build_site ok, under the cap), the `replay` example and `tests/parity.mjs`, `tests/e2e.mjs`, `tests/velocity.mjs --check`, `tools/queue_check.sh`.

## Not built

- The command `clean` is an editor command of the replay request; `mzlab-cli mol draw` has no `clean` of its own (it has `atoms.xy`, which is what a clean-up writes).
- Reading `xy_a` in the editor; a converter of a page log to the engine's atom numbers.
- No e2e step: nothing of the page changed.
