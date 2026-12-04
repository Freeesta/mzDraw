# A drawing in view stays in view when the canvas changes size (view-follows-rotation)

A bug found by the touch and pen check of the page (Chromium, phone and tablet emulation).

## The bug
The view (zoom and origin) is in pixels of the canvas and did not change when the canvas changed size. A phone or a tablet turned from its side upright keeps the left part of the canvas: a drawing at the right of the page was cut by the edge or wholly off the page after the turn, with nothing on the screen to say where it had gone (Fit brought it back, for who knew). The same happened to a window made narrower.

## What is built
- `Editor::resize_canvas` (`crates/mzdraw/src/editor.rs`): when the size the page tells changes, a drawing that was wholly in view is kept wholly in view. The view moves by the least that brings the box of the drawing back inside the new canvas, 20 px from the edge where there is room; along a side the drawing is longer than, it is centred. The zoom is kept. Nothing moves when the drawing is still inside, when it was not wholly in view before (the person was looking at a part of it), when nothing is drawn, at the first size the page tells, or for a size that is not finite and positive.
- The bridge call `canvas` (the one the page already makes on every change of size) now runs it; the page (`web/`) is unchanged and decides nothing.
- **CLI route**: a new step of the request field `view`, `{"canvas": [w, h]}` (the request field `canvas` stays the first size). The schema row of `view` says so.
- Unit test `a_drawing_wholly_in_view_stays_in_view_when_the_canvas_changes_size` (`crates/mzdraw/tests/page.rs`): a ring at the right of a canvas of 713 x 298 is inside 412 x 609 after the turn, 20 px from the edge, same zoom, no move from top to bottom, nothing edited; the same size and a larger canvas move nothing; a canvas narrower than the drawing centres it; a zoomed-in view, an empty drawing, the first size and bad sizes move nothing.
- Golden parity wasm == native: one case ADDED to `tests/data/log/view.json` (a canvas of 713 x 298 turned to 412 x 609, then a click with the eraser where the atom now is). Re-blessed by command because the text of the schema row `view` gained the new step: the one row of `tests/data/log/edit-schema.json` and the same row of the section "Edit language" of `docs/mzdraw.md` (`MZDRAW_BLESS=1 cargo test -p mzdraw --test replay` and `--test schema`). No other recorded output moved.
- e2e (Chromium, a phone with touch), one step: a ring drawn by a finger at the right of an 863x360 page is wholly in view at 360x863 and back at 863x360 (read from the display list), the bond length on the screen is the same, the document is the same bytes, a finger with the eraser takes the ring where it is seen, undo by the keyboard. Screenshot at deviceScaleFactor 2: `docs/shots/view-follows-rotation.png`.

## Not built
- A drawing that was only partly in view is not followed (which part to keep is the person's choice; Fit is one tap away).
- The box is that of the atoms and of the anchor points of the objects (`Document::bounds`), as for Fit: a long label at the very edge may still be cut by a few pixels inside the 20 px.
- The canvas also changes size when a palette docks beside it: the same rule applies there (a drawing in view stays in view).
- The same check in WebKit: the engine could not be installed where this was built (see the PR).
