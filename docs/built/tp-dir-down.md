# `pathway.dir=down` lays a pathway out down the page (tp-dir-down), built

(`crates/mzdraw/src/pathway.rs` (`flip`, `unflip`: the frame of `dir=down`); tests `crates/mzdraw/tests/pathway.rs` (one more, and the frame of the property tests); moved golden cases in `tests/data/log/pathway.json`, `pathway-page.json`, `pathway-captions.json`; one e2e step in `tests/e2e.mjs`; screenshot at deviceScaleFactor 2 `docs/shots/tp-dir-down.png`.) No `draw_edit/1` operation, field, setting or request row is new: the layout still writes `move` and `obj.set`, so no property test of inverses is added; a log replays to the same bytes natively and in the `.wasm`.

**What was wrong.** With `pathway.dir=down` the pathway grew UP the page: the parent at the bottom, its products above it. tp-05 defined `down` as "swaps x and y on the way in and on the way out, and nothing else"; the document's y is up (as in a molfile), so a transposed layout that grows along +x became one that grows along +y. Found by tp-scheme-captions (its picture `docs/shots/tp-scheme-captions-down.png` shows the parent at the bottom).

**The fix.** The frame of `dir=down` is no longer a transposition: the layers go along the frame's x, which is MINUS the document's y, and the rows along the frame's y, which is the document's x (`flip` for a box, `unflip` for a point on the way out). Everything between the two (the tree, the gaps, the rules `slope`, `length`, `label` and `crossing`, the lines under a structure of tp-scheme-captions) works in the frame and is unchanged. So a product now stands below the structure it comes from, the rows of a layer run from left to right as before, and the first root of the first component keeps its place.

**The lines under a structure.** A caption hangs under its structure, which with the layers going down is the side of the NEXT layer: the gap between two layers is clear of the caption of the upper one, and an arrow that leaves downwards starts under it (the clip of tp-scheme-captions, unchanged). Before, the caption faced the layer the arrow came from.

**`dir=right` is untouched**: no golden without `dir=down` moved.

**Moved goldens** (re-blessed with `MZDRAW_BLESS=1` only, wanted; every one has `pathway.dir=down` in its request): `pathway.json` (1: the DAG laid out down, ordered by m/z, its recorded `boxes` output too), `pathway-page.json` (1: the binary tree, direction down), `pathway-captions.json` (2: the example pathway laid out down, its document and its SVG with the engine). When tp-arrow-text-along is on `main`, its one case with `dir=down` moves the same way.

**A gap of the golden test, closed.** The pathway cases of tp-05 record an output `boxes` next to the eleven the native test replays; only `tests/parity.mjs` (the `.wasm`) compared it, and `MZDRAW_BLESS=1` did not rewrite it, so after the bless parity failed on that one key. `crates/mzdraw/tests/replay.rs` now checks, and re-blesses, every output a case records, natively too. It found nothing else stale.

## The CLI route (rule 15)

Unchanged: `{"set":["pathway.dir=down"],"commands":[{"command":"pathway:tree"}],"out":"svg"}` (or after `pathway:build`, `tp:import`). The setting, its two values and their names are what they were; only where `down` puts the structures changed.

## Proof

- `crates/mzdraw/tests/pathway.rs`: `down_lays_the_layers_down_the_page` (new): on the 13 synthetic pathways every product has a smaller y than the structure it comes from with `dir=down` and a larger x with `dir=right`, a layer is one line across the page (one column with `right`), and in the saved document the arrows of a chain point straight down. The properties P5 to P13 of tp-05 hold with `dir=down` as before; the test reads positions in the frame, so its frame is the new one (the document's y negated instead of transposed): the properties are the same, none was loosened. It **fails without the change** (the new test: on `main` a product has a larger y than its parent).
- `crates/mzdraw/tests/pathway_captions.rs` and `crates/mzdraw-wasm/tests/pathway_captions.rs` (tp-scheme-captions, unchanged): with `dir=down` no line under a structure meets a structure, other lines or an arrow, a second layout changes nothing, and the layout is the same bytes with and without the engine.
- e2e (one step): the direction chosen by keyboard on its select, Arrange pathway pressed by keyboard, tapped and pressed with a pen: the drawing and the SVG are the golden, every anchored arrow of the document points to a smaller y, on the canvas the head of every arrow is below its tail, and each press is one undo step.
- Goldens wasm == native == recorded (`tests/parity.mjs`).
- Independent proof: **none run.** `tools/fidelity/pathway_props.py` (the Graphviz check of layers and crossings of tp-06) was not run again; it compares layers and crossings, which a mirror of one axis does not change.

## Not built

- A drawing laid out with the old `down` is not turned over by itself: it stays as it is until `pathway:tree` is run on it again.
- No direction `up` or `left` (the old `down` was an `up`; nobody asked to keep it).
- `docs/prompts/tp-05-pathway-layout.md` still says "`down` swaps x and y, and nothing else": a prompt file is the record of what was asked then and is not edited here; this note and the code say what `down` is now.
