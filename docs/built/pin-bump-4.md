# Pin bump 4 of `mzlab-mol` and `mzlab-feat` (pin-bump-4), built

(root `Cargo.toml` and `Cargo.lock`; `crates/mzdraw/src/cip.rs`, `outcome.rs`, `replay.rs`, `schema.rs`; `crates/mzdraw-wasm/src/glue.rs`; the texts of `web/lang/mzdraw.js`; tests and this note. No other code of the editor changed, except the doc comment of `Atom::stg` in `doc.rs`, which sat above `has_stg` and is back on `stg`.)

## What moved

Both git dependencies moved together (rule 9), from `8bcfdc3658b7abea31c135f7b0c0327b0175d1e9` to `5c74fbfb72e91c21b03269671b660fa72911290f` (mzLab `main`, merge of #3861). It holds mzLab #3697 (`cip/1`: the refusals `error.cip.tooComplex` and `error.cip.digraphTooBig`, the centres left out in `capped`) and #3700 (`stereo.group` in `draw_edit/1`, `b468b69f7c8c62e71e3f25f956be3e18aa330172`). In `Cargo.lock` only the git sources of the mzLab packages changed. `wasm-bindgen` is untouched.

## Goldens

The pin alone moved no golden: with only `Cargo.toml` and `Cargo.lock` changed, `cargo test --locked` passed and no file of `tests/data/` was touched. Two golden files changed afterwards, by the code of this slice, both wanted: `tests/data/log/cip.json` got four new cases (section `values`, appended; no existing line moved) and `tests/data/log/edit-schema.json` one row (`set` `display.cip`, its meaning; the same row of the table of `docs/mzdraw.md`).

## What the engine says now, and where it goes

`cip/1` at this pin answers in five ways that leave something without a label (the rows of the table: two refusals by a limit, the skip, the capped centres, any other error). None is silent in mzDraw; each is an item of `lost` of a `draw-result/1` for a picture (`svg`, `pdf`, `png`) and a note of the page (`cip_notes`, the live line and the export note).

| engine | mzDraw `lost` key | `stage` | counted |
|---|---|---|---|
| `error.cip.tooComplex` (a structure past the work limit of a stage) | `draw2.export.cipTooComplex` | `sites` or `labels`, as the engine says | structures |
| `error.cip.digraphTooBig` (no label left under the node cap, or a double bond past it) | `draw2.export.cipDigraphTooBig` | `digraph` (the engine names none) | structures |
| an answer with `skip` (`tooBig`: more atoms than it labels; `query`; `kekule`) | `draw2.export.cipSkipped` | the reason | structures |
| an answer with `capped` (centres whose own digraph passed the cap; the others are labelled) | `draw2.export.cipCentresCapped` | none | centres |
| any other error | `draw2.export.cipFailed` (as before) | none | structures |

A refusal is read by its key, `stage` and `atoms` alone (`cip::Refusal::engine`): the item is `{"key","n","stage","atoms"}`, one per key, stage and atoms, `n` the structures it stands for. The other params of the engine (`elements`, `work`, `limit`, `nodes`) are numbers that move with the engine: they are not kept, not compared and not written. A stage this version does not know is written empty, never made up. The page's note is one per key (`{n}` structures). A centre of `capped` that is no atom of the drawing (an atom of an expanded abbreviation, which is not drawn) is left out of the count, as the label of such an atom is left out of the picture: the note counts drawn centres. `docs/schemas/draw-result-1.json` has the two optional fields of the item.

Found on the way: the `skip` of an answer was read as "no stereo" before. A structure of 401 to 500 atoms (over the engine's own limit, under the editor's cap) with drawn centres was drawn without labels and without a word. It is `draw2.export.cipSkipped` now.

The labeller type changed for that (`cip::Labeller` gives `Result<cip::Answer, cip::Refusal>`; it gave `Result<Vec<CipLabel>, &'static str>`): the answer carries the centres left out, the error the stage and atoms.

## The caps of `cip.rs`

**The cap on open stereo sites (16) is gone**, with tests on the real engine (`crates/mzdraw-wasm/tests/cip.rs`):

- `the_engine_alone_is_cheap_on_open_sites_and_the_cap_on_them_is_gone`: 40 separate copies of an all-open structure cost at most 10 times 8 (CPU-time ratio); one drawn centre among 60 open ones, and five among thirty, are labelled (they were capped, without a label).
- `open_sites_beside_defined_ones_cost_no_more_than_the_work_limit_of_the_engine`: the case the cap guarded, a joined piece with defined and 101 open sites, is refused by the engine at its work limit (`cipTooComplex`, stage `sites`), at no more than 4 times the CPU time of a piece of defined sites alone that the old cap already let through (eight joined copies, 8 open sites). So the cap protected nothing the engine's own limit does not bound, and it hid labels the engine gives in milliseconds.

`cip::open_sites` and `MAX_OPEN` are removed with it. **The cap on atoms (500) stays**: the engine labels nothing over 400 atoms (said as `cipSkipped`), and the cap saves writing and reading a very large structure for that answer.

Tests changed because the behaviour they pinned changed (stated here, rule 5): the joined piece of four all-open copies was asserted capped; it is now asserted given to the engine, with no label, nothing lost and no note (it has no defined element). The core test of the capped structure uses a chain one atom past `MAX_ATOMS` in place of a chain of 17 open centres.

## `stereo.group`

`draw_edit/1` of the pinned `mzlab-feat` has `stereo.group`: checked in the source of mzLab at `5c74fbfb72e91c21b03269671b660fa72911290f`, `crates/mzlab-feat/src/chem/edit.rs`, the arm `"stereo.group" => ed.stereo_group(&op)` of the dispatch of the operations (its rules in `chem/edit_group.rs`, its tests in `chem/edit_group_tests.rs`; with `atom.add`, `atom.set`, `bond.add`, `bond.set`, `remove`, `move`, `merge`): the CLI parity of the shape of the operation is engine-side too. `docs/built/enhanced-stereo-groups.md` and its queue row say so.

## Tests

`crates/mzdraw/tests/display_cip.rs`: a refusal read by key, stage and atoms alone (other numbers, the same refusal; an unknown stage, an unknown key, a skip); with a labeller that answers as the engine does past each limit, the refusals grouped and sorted, the page's notes, the items of `lost` byte for byte, nothing for a format that is no picture. `crates/mzdraw-wasm/tests/cip.rs` (the real engine): the three tests named above and `the_refusals_of_the_real_engine_are_lost_items_by_key_stage_and_atoms` (both stages of the work limit beside a structure that keeps its label; the node cap, two structures in one item; a centre left out beside a labelled one; the skip at 404 atoms, and 150 centres labelled whole). Golden `tests/data/log/cip.json`, section `values`, wasm == native in `tests/parity.mjs`: the four new cases.

## Proof

fmt, clippy (`-D warnings`), `cargo test --locked`, `tools/build_site.sh` (build_site ok, under the cap), the `replay` example and `tests/parity.mjs`, `tests/e2e.mjs`, `tests/velocity.mjs --check`, `tools/queue_check.sh`.

## Not built

- No budget across the structures of a drawing: the cost of a refusal is the engine's work limit, per structure, each time the drawing changes while `display.cip` is on, and a drawing of many structures that are each refused pays it once per structure. More structures reach that limit than before this slice: a piece with defined sites and more than 16 open sites used to be stopped by the cap on open sites at no cost (and without a label); it is now given to the engine, which labels it when it can and otherwise refuses it at its work limit (about the cost of the pieces of defined sites alone that the old cap already let through, as the test measures).
- Found by that e2e step and fixed in the editor (`Editor::open`): the labels and notes are kept per change of the drawing, and the count of changes starts again when another document is opened in place, so the page took the labels and notes of the drawing that was there for those of the new one (old labels drawn on a new drawing, no note for a refused structure). `open` now drops the kept labels; test `a_drawing_opened_in_place_of_another_gets_its_own_labels_and_notes`.
- Found by that e2e step and fixed in `web/mzdraw.js` (`cipNote`): the note was written to the live line during the paint and the Preferences then wrote "CIP labels set." over it, so turning the labels on never showed what was left without them (the old notes `cipCapped` and `cipFailed` too). The note is now written after the handler's own line.
- The page says one note per key, with the count; the stage and the atoms are in `draw-result/1` only. One e2e step ("cip refused (pin-bump-4)", keyboard) shows the live note `draw2.export.cipTooComplex` of a refused structure; the other three new keys are covered natively and by the golden cases, not in the browser.
- The engine's `query` and `kekule` skips are mapped and unit-tested by their reason; no drawing of the editor was found that makes the engine answer them, so no test on the real engine shows one.
- The V3000 reader of `mzlab-mol` still takes an atom that is no defined centre out of its collection without a word (said in `enhanced-stereo-groups.md`); not looked at here.
