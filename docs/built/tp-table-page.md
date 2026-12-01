# The button TP table on the page (tp-table-page), built

(`crates/mzdraw/src/editor_edit.rs` (`Editor::tp_table_page`), `tool_groups.rs` (the member `tp-table` of the group of the objects), `crates/mzdraw-wasm/src/lib.rs` (the commands `tp-table` and `tp-table:<titles>`), page `web/mzdraw.js` (the press and the list of column names), `web/icons.js`, `web/lang/mzdraw.js` (the button, the line, the 14 headers); tests `crates/mzdraw/tests/tp_canvas.rs` (2 more); one e2e step in `tests/e2e.mjs`; screenshot at deviceScaleFactor 2 `docs/shots/tp-table-canvas.png`.) No `draw_edit/1` operation, no request row and no golden is new: the button runs the command `tp:table` of tp-table-canvas, so the log of a press replays natively to the bytes of the page.

**The button.** "TP table", in the group of the objects of the palette (next to Arrange pathway and Label arrows). A press runs `tp:table` with its default columns and the headers in the words of the page's language (the catalog keys `draw2.table.col.<column>`; the English words are the defaults of the command, held equal by a test). The live line says that the pathway is now a table and that undo brings the scheme back. One undo step. A refusal changes nothing and is said in words: a drawing with no pathway (also a second press: a table has no arrows), no mass engine.

**Rule 2.** The page forwards the press and the words of its language; the columns, the cells, the layout and every refusal are Rust's. The list of the 14 column names in `web/mzdraw.js` exists only to look the headers up in the catalog; a test holds it equal to `tpcanvas::COLUMNS`.

**Follow-ups of the review of tp-table-canvas, done here.** `tests/parity.mjs`: the check "the engine was there" asks a `tp:table` case for a number only when it is not a refusal. `tpcanvas::plan`: a row of the table with no structure in the drawing is the refusal `error.draw2.tpCanvasStructure` (it was skipped, and a missing box was a made-up one; neither is reached, both are read from one document). Undo, redo and the log replay are tested on four more argument sets. The queue rows of tp-scheme-captions, tp-reaction-type and tp-table-canvas say MERGED with their PR.

## Proof

- `crates/mzdraw/tests/tp_canvas.rs`: the button gives the drawing of the command with those titles, the line, one undo step, the refusal of a second press, titles that are not JSON, no engine; the catalog has the default header of every column and the page the same list.
- e2e (one step): a model added by keyboard; the button clicked with the mouse, tapped, pressed with a pen: each time the document and the SVG are the replay (in the page, through the engine door) of the golden request of `tests/data/log/tp-table-canvas.json` with the page's words, and Ctrl+Z brings the scheme back; the masses of the engine and the reaction are cells of the SVG; a second press is refused in words.

## Not built

- No choice of columns on the page (the button draws the default ones; the CLI route has `columns`).
- No entry in the context menu and no key.
- Fit (the zoom button) frames the atoms and the starts of the texts, not the width of a text: on a narrow canvas the last column of the table runs under the side panel (`docs/shots/tp-table-canvas.png` shows it); the pictures (SVG, PDF) hold the whole table.
- The command does not say at run time which free objects (a typed text, a free arrow) it left where they were, under the table; `grid` does (`grid.left`). Not cheap here: it is a new key of `draw-result/1` and of its key table. A row of `docs/plan/queue.md`.
- What tp-table-canvas lists: no rules, the scheme and the table not in one drawing.
