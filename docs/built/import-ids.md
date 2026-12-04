# Ids of an added drawing start at the next free id, built (bug found by the Chromium check)

**The bug.** A drawing added to the canvas (the Add field, a file, a dropped file, a paste of a text, the request fields `import` and `paste`) got, for every atom, bond and object, its own id added to the last id in use (`Editor::place`: `base + id` with `base = next - 1`). For a text with no ids of its own (SMILES, a molfile) the ids of the new part start at 1, so nothing was wrong. A saved `mzdraw/1` document keeps the ids of its session, and a session never gives an id twice, so its ids start high: saved, cleared and added again in the same session, the drawing doubled its ids each round, and after some thirty rounds every add was refused with `error.draw2.idTaken` ("That identifier is already in use, or too large."), although nothing was in use and the drawing had three atoms. Found by a round trip of twenty-four structures through every save format in one page session.

**The fix.** `Editor::place` (`crates/mzdraw/src/editor.rs`) puts the lowest id of the new part on the next free id: `base = next - lowest`, never below zero. So:
- a part whose ids start at 1 (every reader but the document's own) is placed exactly as before: no recorded golden changed;
- a document whose ids start high takes the next free ids, and the ids grow by the span of the drawing per round instead of doubling;
- a document whose ids start above the last id in use keeps its ids (a saved drawing added to an empty canvas comes back with the ids it was saved with);
- gaps between the ids of the new part stay (the ids are moved together, not renumbered), so what refers to an id inside the part (the ends of a bond, the anchors of an arrow or a curve, the atoms of a stereo group) is moved by the same amount as before.

The route of a TP list (`tp_list::import_ops`) builds its structures from SMILES, whose ids start at 1; it calls `place_ops` with its own base and is unchanged.

**CLI.** The same code serves `mzlab-cli mol draw`: the request fields `import` and `paste` of `draw_edit/1` (`replay.rs`). Golden cases in `tests/data/log/import-ids.json` (new file, three cases: a document with high ids added to an empty canvas keeps them; the same document pasted after itself takes the next free ids; ids with a gap keep the gap), wasm == native in `tests/parity.mjs`.

**Tests.** `crates/mzdraw/tests/editor.rs`, `a_document_added_again_and_again_keeps_its_ids_small` (forty rounds of save, clear, add: never refused, five new ids per round; small ids placed as before; high ids kept on an empty canvas; a paste after them and its undo). It fails on the code before the fix at round 28 with `error.draw2.idTaken`. e2e step "a saved document added again keeps its ids small" (Chromium: the Add button by the mouse and by the keyboard in turn, forty rounds, then the document next to itself and one undo). No UI change, so no screenshot.

Not built: the ids are not packed (a drawing with a wide gap in its ids keeps the gap each time it is added); the message of `error.draw2.idTaken` is the same text as before.
