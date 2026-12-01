# The TP table drawn on the canvas: `tp:table` (tp-table-canvas), built

(`crates/mzdraw/src/tpcanvas.rs` (the command: `Opts`, `plan`), `tptable.rs` (`Table::anchors`: the structure of each row), `commands.rs`, `replay.rs` (the engine is attached for a request that runs `tp:table`), `schema.rs` (one request row), `web/lang/mzdraw.js` (one error text); tests `crates/mzdraw/tests/tp_canvas.rs` (11, a stand-in engine), `crates/mzdraw-wasm/tests/tp_canvas.rs` (4, the real engine); golden cases `tests/data/log/tp-table-canvas.json` (a new area: 2 cases, 4 refused, 2 results, 6 through the glue door); pictures of the golden SVG at deviceScaleFactor 2 `docs/shots/tp-table-canvas-svg.png`, `tp-table-canvas-all-columns-svg.png`.) No `draw_edit/1` operation or field is new: the command gives `remove`, `move` and `obj.add`, so no property test of inverses is added (undo returns the identical document: tested); a log replays to the same bytes natively and in the `.wasm`. No page change in this slice (no button yet), so no new e2e step, as tp-10 did; the page client is the next slice.

A TP paper has a scheme and a table. The table existed as data only (`tptable/1`, JSON and CSV, tp-09); it could not go into a figure. `tp:table` turns the pathway of a drawing into a table on the canvas, which every picture writer then carries (SVG, PDF, CDXML, KET).

**The command.** `{"command":"tp:table","args":{"columns":[NAME],"titles":{NAME:TEXT},"header":BOOL,"gap":N,"row_gap":N}}`, every argument optional.

| column | cell of the TP table | default header |
|---|---|---|
| `name` | `tp_id` | Name |
| `structure` | the drawing itself | Structure |
| `formula` | `formula` (digits as subscripts) | Formula |
| `mass` | `monoisotopic_mass` | Monoisotopic mass |
| `adduct` | `adduct` | Ion |
| `mz` | `mz_calc` | m/z calc. |
| `mz_obs` | `mz_obs` | m/z obs. |
| `ppm` | `ppm` | ppm |
| `rt` | `rt` | RT |
| `parent` | `parent_id` | Parent |
| `delta` | `form_diff` | Formula change |
| `shift` | `mass_diff` | Mass shift |
| `reaction` | `reaction` (tp-reaction-type) | Reaction |
| `level` | `level` | Level |

Default columns: `name`, `structure`, `formula`, `mass`, `mz`, `delta`, `shift`, `reaction`. `structure` must be among the columns. `titles` replaces a header (the defaults are English; the page will pass the words of its language). Nothing is computed here: the rows, their order (that of `tp:number`) and every cell are `tptable::build`'s, so the canvas table and the table file cannot disagree (tested with the real engine). Masses and m/z are the engine's.

**One row per structure.** The table file has a row per parent-TP pair; on the canvas a product with two parents has one row, and its `parent`, `delta`, `shift` and `reaction` cells join the pairs with `; `.

**What it does to the drawing (one undo step).** The anchored arrows between the structures of the table are removed (a table has no arrows; `parent`, `delta` and `reaction` say what they said), each structure is moved into its cell, and a text is added for each header (bold) and each cell that has something. The table starts at the left and the top of the drawing. A column is as wide as its widest cell or header, a row as tall as its structure with the name line under it; a structure is centred in its cell and the texts of a row stand on the line through the middle of its ink. The scheme is not kept beside the table: draw the scheme, export it, run `tp:table`, export the table (or undo). On the CLI these are two requests from the same model.

**Refused, nothing changing.** `error.draw2.schemeEmpty`: no anchored arrow (also a second `tp:table`: the arrows are gone). `error.draw2.tpCanvasEngine`: a column `mass`, `mz`, `ppm` or `shift` with no engine (the plain replay); a table with empty mass cells is never drawn in silence. `error.draw2.request`: a bad argument. The keys of the table and of the layout (`tpTableSize`, `schemeCycle`).

## The CLI route (rule 15)

| need | how |
|---|---|
| the table as a picture | `{"commands":[{"command":"pathway:build","args":{"model":{...}}},{"command":"tp:table"}],"out":"svg"}` (or `pdf`, `cdxml`, `ket`, `mzdraw`); with masses through the engine door (`replay_glue`, as the TP table and the mass labels) |
| without the engine | `"args":{"columns":["name","structure","formula","parent","delta","reaction"]}` in the plain replay |
| validate | `"dry_run":true,"report":true` (`draw-result/1`); a refused table is `failed.key`, exit 1 |
| deterministic bytes | the same request gives the same bytes (tested); wasm == native == recorded on `tests/data/log/tp-table-canvas.json` |
| replay | the log is plain operations with the numbers in the texts: it replays WITHOUT the engine to the same document (tested) |

## Proof

- `crates/mzdraw/tests/tp_canvas.rs` (11): the headers, the rows in the order of the table, the cells left-aligned under their header and on one line per row, the cells of two rows; a convergent product; no text box on a structure or on another text and no two rows meeting, for four argument sets (all 14 columns among them); one undo step, the log replay, the same bytes twice; the refusals without the engine and the columns the plain replay draws; no pathway and a second table; fifteen bad arguments; the headers in other words and no header; the runs of a formula; SVG, PDF, CDXML and KET (CDXML and KET read again keep the structures and the texts; the SVG opens again as the same document); the dry run. It **fails without the change**: `tp:table` is an unknown command on `main`.
- `crates/mzdraw-wasm/tests/tp_canvas.rs` (4; the real engine): the cells against hand sums (toluene 92.0626 / 93.0699, benzyl alcohol 108.0575 / 109.0648, the diol 124.0524 / `[M-H]-` 123.0452, `+O` +15.9949); every cell of the table file is on the canvas; the log replayed without the engine; the goldens.
- `tests/parity.mjs` has one changed line: its check that the engine was there in a glue case also knows a request that runs `tp:table` (a number with four decimals in the output), as tp-09 did for the table file. The byte comparison is unchanged.
- Independent proof: **none run.** The numbers are the engine's, hand-checked above; no other program read the pictures.

## Not built

- **No rules** (the lines of a table): `draw_edit/1` has no line object (objects are arrow, plus, text, curve); a new one needs the agreement of mzLab (COO 16). The table is aligned text until then.
- **No page button**: the command is reached by the CLI route only; the page client (with the headers in the page's language) is the next slice.
- The scheme and the table are not kept in one drawing (the command turns one into the other); copies of the structures would be counted twice by the table file.
- The name line the painter writes under a structure (`TP_ID`) is still drawn, so the name stands twice in a row with the column `name`; the captions of `display.values` are not counted in the row height (turn them off for a table: the table has the numbers). After the slice tp-scheme-captions is on `main`, the row height can use its `route::under`.
- A cell that joins two pairs ends in `; ` when the last pair has none (`hydroxylation; `).
- Free objects of the drawing (a typed text, a free arrow) are not moved and can lie under the table.
- No centred or right-aligned column, no column of numbers aligned on the decimal point, no fixed column width, no wrapping of a long cell.
