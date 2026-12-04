# The start document keeps its mass-label choice (QA, CLI bug hunt)

**The bug.** The request field `import` (and `import_base64`, and the Add field and the file button of the page) adds the structures of a text to the drawing with operations (`place_ops`): atoms, bonds, objects and everything they carry. The mass-label choice of a scheme (`doc.labels`, the document field `labels`) belongs to the document, not to an atom, and was not carried: a saved `mzdraw/1` document used as the start of a request came out without it, and `--batch --carry`, which hands the document of one line to the next as its `import`, dropped the choice between two lines. Nothing said so.

Seen from the CLI: `{"import":"CCO>>CC=O","log":[{"op":"doc.labels","mode":"delta"}]}` then `{"log":[]}` under `--batch --carry`: the second line had no `labels`.

**The fix.** `Editor::add_read` (every import route): when the drawing is empty (no atom, no object) and has no choice of its own, the choice of the document read is set by one `doc.labels` operation joined to the undo step of the placement (`Session::run_into_last`); a document that places nothing sets nothing. So it is in the log, it replays, and undo takes it away with the rest (the inverse is the `SetMore` of `doc.labels`). A drawing that already holds something keeps its own choice, or none: adding structures to it does not change what `pathway:label` writes.

**Tests.** `crates/mzdraw/tests/import_labels.rs` (the request, the editor with undo, redo and log replay; a drawing that is not empty; the batch carried over three lines; all three failed before the fix). Golden parity wasm == native: the new file `tests/data/log/import-labels.json` (one case, one carried batch; blessed by command, no other golden changed).

Not built: the document counter `next` and document fields this version does not know are still not carried by an import (they have no operation, so a log could not say them); `open` (the command, the page's Open) keeps the whole document, as before. A paste is unchanged (`Editor::place`).
