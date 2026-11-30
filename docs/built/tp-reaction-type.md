# The reaction type of a transformation step: on the arrow, in the check, in the TP table (tp-reaction-type), built

(`crates/mzdraw/src/pathcheck.rs` (`reaction_of`, `reaction_ok`, the key `reaction` of an edge, `pathway.reactionMismatch`), `pathmodel.rs` (the edge key `reaction`, `pathEdgeReaction`), `tptable.rs` (the column `reaction`), `tp_list.rs` (a TP table read back: `Row::reactions`, `tpRowReaction`), `schema.rs` (four request rows), `docs/schemas/tptable-1.json`, `web/lang/mzdraw.js` (three texts); tests `crates/mzdraw/tests/tp_reaction.rs` (11), `crates/mzdraw-wasm/tests/tp_reaction.rs` (4, the real engine); golden cases `tests/data/log/tp-reaction.json` (a new area: 1 case, 3 results, 7 through the glue door); one e2e step in `tests/e2e.mjs`; screenshot at deviceScaleFactor 2 `docs/shots/tp-reaction-type.png`.) No `draw_edit/1` operation or field is new: the reaction is part of the text of the arrow (`obj.set` of `text`), so no property test of inverses is added; a log replays to the same bytes natively and in the `.wasm`.

A table of transformation products has a column for the reaction type (hydroxylation, N-dealkylation, glucuronidation). Before this slice a `pathway/1` edge had a `label` only, and the TP table had `form_diff` and `mass_diff` and no reaction.

**Where the reaction lives.** In the text of the arrow, before its label: `hydroxylation +O`. This is the form `pathway:label` already writes in the mode `name+delta` (tp-10) and the form `pathway-check` already read (a free word before the first term). No new field, so every format that keeps the text of an arrow keeps the reaction (the document, the SVG, the PDF, CDXML, KET), and a person can type it with the text tool. `pathcheck::reaction_of` reads it: the words before the first signed term (`alcohol oxidation -2H`), or before the isomer word (`ring walk isomer`), else the one comment in parentheses after the terms (`+O (hydroxylation)`); empty when the text names none.

**The model.** An edge of `pathway/1` takes `"reaction": TEXT`. `pathway:build` writes it before the `label` of the edge, or before the delta the import computed when the edge has no `label`. A word must be read back as it is (`pathcheck::reaction_ok`): 1 to 64 characters, one line, no parenthesis, no `;`, not the isomer word, and no sign before a capital or a digit (`O-Dealkylation` would read as a term: write `O-dealkylation`). Otherwise the edge fails with `error.draw2.pathEdgeReaction` on its line, and nothing is drawn (all or nothing, as every problem of a model).

**The check.** Each edge of `pathway-check/1` has the key `reaction`. When the reaction is the name of a step of `tp:derive` (the thirteen of tp-10, compared without case) and the delta of the two structures is not that step's, the finding is `pathway.reactionMismatch` (error; the detail names the step, its delta and the delta found), so `hydroxylation` on a pair that differs by `-H2` fails the check with exit 3. A word that is no named step is not judged. The isomer word after a reaction (`ring walk isomer`) now reads as an isomer (it was unreadable).

**The table.** `tptable/1` has a sixteenth column, `reaction`, appended after `identifier`: the reaction the text of the arrow from that parent names; empty for a root and when the text names none. It is never guessed from the structures: a drawing with plain deltas has an empty column, and `pathway:label` in the mode `name+delta` fills it where a delta has exactly one named step (`-H2` is dehydrogenation; `+O` is hydroxylation and n-oxidation, so it names none). In the CSV it is a text cell (guarded against spreadsheets as the other text cells). The format name stays `tptable/1`: the column is appended and no column moved (a reader by name is not affected; a reader by position sees one more cell at the end of each line).

**Read back.** A CSV of the table is still read as a list; `reaction` is read (one parent a row, so the reaction is that pair's) and written before the label of the arrow from that parent, then the layout runs again for the longer texts. A word that cannot stand there is the row failure `error.draw2.tpRowReaction`. Export, import and export again gives the same CSV bytes, with a convergent product and a reaction that needs the guard and the quotes (tested natively and with the engine). The plain list of `tp:import` (`smiles,name,parent,...`) has no such column.

## The CLI route (rule 15)

| need | how |
|---|---|
| draw with reactions | `{"commands":[{"command":"pathway:build","args":{"model":{..., "edges":[{"from":"P","to":"A","reaction":"hydroxylation"}]}}}],"out":"svg"}` |
| the table | `"out":"tptable"` or `"tptable-csv"` (masses with the engine, `replay_glue`; the reaction column also in the plain replay) |
| validate | `"out":"pathway-check"` (`edges[].reaction`, `pathway.reactionMismatch`, exit 3 on an error); `"dry_run":true` with `"report":true` validates the model and writes nothing |
| a refused model | `failed.rows` `[{"line","key":"error.draw2.pathEdgeReaction"}]`, exit 1 |

## Proof

- `crates/mzdraw/tests/tp_reaction.rs` (11): the reader on fifteen texts; the words that are and are not a reaction; the texts of the arrows of a built model; one undo step and the log replay; the refusals; the check (reaction per edge, a named step on the wrong pair and on an isomer pair, a free word not judged, another letter case); the table (root, pairs, isomer, the CSV header and lines); never guessed, and the step names of the label mode; the round trip of a table with reactions (three times); a failing table row; a plain list still refuses the column. It **fails without the change**: on `main` the key `reaction` of an edge is `pathEdgeShape` and the table has 15 columns.
- `crates/mzdraw-wasm/tests/tp_reaction.rs` (4; the real engine): the reaction next to hand-checked numbers (benzyl alcohol 108.0575, `+O` +15.9949, `-H2` -2.0157); the check with the engine; the round trip through the glue door; the goldens.
- Goldens wasm == native == recorded: `tests/data/log/tp-reaction.json`.
- e2e (one step): the model in the Add field by keyboard, the arrows say the reaction; the CSV entry of the Save list by keyboard and by a tap, the JSON entry by a pen: each download is the golden; the check reads the reactions; a refused reaction adds nothing and names its line.
- Independent proof: **none run.** `tools/fidelity/tptable.py` (RDKit) reads the columns by name and was not run again here.

**Moved goldens** (re-blessed with `MZDRAW_BLESS=1` only, wanted): `tp-table.json` (every table output: the appended column), `pathway-draw.json` (the cases of `out` `pathway-check`: the key `reaction` of each edge), `edit-schema.json` (four rows) and `docs/mzdraw.md` from them. Two existing assertions that pin the column list moved from 15 to 16 (`crates/mzdraw/tests/tptable.rs`, one line of `tests/e2e.mjs`): the contract changed, no test was loosened.

## Not built

- The horizontal text of a sloped arrow lies on its own shaft when it is long (`hydroxylation +O` on an arrow of a fan of two; `docs/shots/tp-reaction-type.png` shows it). The text is centred above the middle of the shaft whatever the slope; `pathway:build` makes room between arrows only for fans of three or more. A row of `docs/plan/queue.md`.
- The reaction is not a field of the arrow: it cannot hold a parenthesis, a `;` or a sign before a capital, and a text that is words alone (no delta) is still unreadable for the check.
- `tp:import` of a plain list has no `reaction` column; the JSON rows neither.
- The TP table drawn on the canvas (the next slices).
- No table of reaction types beyond the thirteen steps of tp-10: a free word is kept, not classified.
