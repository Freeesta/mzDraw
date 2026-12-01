# Pin bump 6 of `mzlab-mol` and `mzlab-feat` (pin-bump-6), built

(root `Cargo.toml` and `Cargo.lock`; `crates/mzdraw/src/schema.rs` (the row `sprout`), `tests/data/mzlab_ops.txt`, `crates/mzdraw-wasm/tests/engine_edit.rs`, and this note. No code of the editor changed.)

## What moved

Both git dependencies moved together (rule 9; the test of `tests/schema.rs` holds them to one commit) from `27e501fd0869b278f4cf2a39d537b332e04651ad` to `3e3c47789961b690bdaed0f9ab9b6297bc1b7a80` (mzLab `main`, the merge of #3885, "Add the sprout op to the draw_edit/1 patch language"; it holds #3884, the `ids` lists of `atom.set` and `bond.set`; the old pin is an ancestor). In `Cargo.lock` only the git sources of the mzLab packages changed. `wasm-bindgen` is untouched.

## Goldens

The pin moved no golden output. One golden changed by the schema row below, wanted: `tests/data/log/edit-schema.json`, the row `sprout` (its `mzlab` flag, the flag of its field `s`, two meaning texts); the same row in the table of `docs/mzdraw.md`.

## `sprout` is engine-side

`draw_edit/1` of the pinned `mzlab-feat` reads ten operations (`tests/data/mzlab_ops.txt`, the list at the pin): the nine of pin bump 5 and `sprout` (`chem/edit_sprout.rs`). Shown on the real engine (`crates/mzdraw-wasm/tests/engine_edit.rs`, through `chem::draw::draw_json`, the route of `mzlab-cli mol draw`):

- `{"op":"sprout","atom":A,"el":"O","o":1,"x":X,"y":Y}`, the place in bond lengths, gives **the same atom** (one more atom of that element, the next free number, bonded to `atom` with that order), at **the same place** as in the editor, and has **the same inverse** (the removal of the new atom gives the start back on both sides; here it is one undo step).
- Refused on both sides: an atom that is not there (`unknown_atom` / `error.draw2.noAtom`), half a place (`x` without `y`; `error.draw2.sproutPlace` here), an order that is none.
- The schema row of `sprout` says `mzlab: true`; its field `s` (the wedge mark) says false.

## Where the two sides still differ (said, not hidden)

- **The place when none is given.** The editor computes the sprout point (`build::sprout_angle`); the engine lays such an atom out at the end, as an `atom.add` without a place (a placement rule in `mzlab-mol` is still to come). So only a sprout WITH `x` and `y` means the same on both sides. The log of the editor never depends on it: it writes a sprout as the `atom.add` (with the place it chose) and the `bond.add` it stands for.
- **`el`**: may be left out here (a carbon); the engine requires it (`missing_field`).
- **`s`** (wedge mark): the editor's own field; the engine does not read it and refuses an operation that carries it.
- **`x_a`, `y_a`** (angstrom): read by the engine only.
- **The list forms** of #3884: `ids` on `atom.set` and `bonds` (pairs of atoms) on `bond.set` are read by the engine; this editor does not read them (its own slice, not built here): a log that holds them is refused whole (`error.draw2.opField`), never half applied. The rows `atom.set` and `bond.set` of the schema have no such field, so there was no flag to move for them.
- Ids (the engine's atoms are numbered from 0, bonds are named by their atoms) and the keys of the refusals, as in pin bump 5.

## Proof

fmt, clippy (`-D warnings`), `cargo test --locked`, `tools/build_site.sh` (build_site ok, under the cap), the `replay` example and `tests/parity.mjs`, `tests/e2e.mjs`, `tests/velocity.mjs --check`, `tools/queue_check.sh`.

## Not built

- Reading `ids` / `bonds` in the editor (the slice named speed-03), `x_a` / `y_a`, and a converter of a page log to the engine's numbers.
- No e2e step: nothing of the page changed.
