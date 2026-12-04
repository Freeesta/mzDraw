# A TP table saved as JSON is read back, built (bug found by the Chromium check)

**The bug.** The Save list writes the TP table in two forms, "TP table (JSON)" (`tptable/1`, `drawing.tptable.json`) and "TP table (CSV)". The CSV was read back as a TP list (`docs/built/tp-09-tp-table.md`, "A table is a list"); the JSON, opened with the file button, dropped on the page or put in the Add field, was refused with "This is not a readable drawing document.", and so was the request field `import` of the CLI. No note said the JSON form was write-only. Found by saving a drawing in every format of the Save list and opening each file again.

**The fix (Rust; no JS changed).**
- `tptable::looks_like_json`: a JSON object whose `format` is `tptable/1`.
- `tptable::json_as_csv`: the file as the CSV of the same table: the header is the `columns` of the file in their order, a row has the cell of each column (a key the row does not have is an empty cell, so a file written before the column `reaction` existed is read), each cell written as the CSV writer writes it (`cell_csv`, shared with `csv_counted`: the quotes of RFC 4180 and the guard `'`, which the reader takes off again, so a name that starts with `=` or with `'` comes back as it is).
- `Editor::import` and `Editor::import_bytes` hand that text to the one reader of a table (`import_list`, the command `tp:import`): one undo step, the computed columns are not read but calculated again (the page says so, `draw2.import.tpTableIgnored`), failing rows are named by their line (the header is line 1, a row is its place in `rows` plus one).

Refused whole with `error.draw2.tpHeader`, nothing added: no `columns`, a column that is none of the table, `rows` that is no list of objects, a cell that is no string. What the columns must hold (`tp_id` and `smiles`, no name twice) is judged by the reader, as for the CSV.

**CLI (rules 10 and 15).** The same code: the request field `import` (and `import_base64`) of `draw_edit/1`. Golden cases in `tests/data/log/tp-table.json`, added by `MZDRAW_BLESS=1 cargo test -p mzdraw-wasm --test tptable` (no recorded case changed): section `values`, the recorded `tptable/1` of the 12-row list imported and written again as `tptable` and as `tptable-csv` (the same bytes as the two recorded tables), and a two-column table through the plain replay; a new section `refused` with two refused files. wasm == native in `tests/parity.mjs`.

**Tests.**
- `crates/mzdraw/tests/tptable.rs`, `a_table_as_json_is_read_back_like_the_csv`: JSON as CSV is the bytes of the CSV writer; text and bytes routes; the same JSON and CSV after the round trip; one undo step; names that start with `=`, `'=`, `'` and one with a comma and quotes; a file with three columns and a row without a key; the five refusals; the line of a failing row. It fails before the fix (`error.draw2.document`).
- `crates/mzdraw-wasm/tests/tptable.rs`: the goldens above, with the engine of the bridge.
- e2e (Chromium), one step: the JSON entry of the Save list clicked with the mouse and the file opened again with the file button; the text in the Add field by keyboard; the file button tapped with a finger; each time the table is the golden again, as JSON and as CSV, and the page says a table was read; a refused file says so in words. No change of the picture of the page, so no screenshot.

Not built: a note in the page for the `notes` of the file read (they are calculated again by the next save); reading the rows in a column order other than the one `columns` names.
