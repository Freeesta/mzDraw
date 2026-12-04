# A hydrogen count set by hand comes back from KET and CDXML (QA, CLI bug hunt)

**The bug.** `atom.set` with `h` puts a count of hydrogens on an atom where the valence rules would show another number (`[CH2]C`, an oxygen with none). KET wrote it (`implicitHCount`) and CDXML wrote it for every atom that is not a carbon (`NumHydrogens`), but neither reader took it: the drawing came back with the count of the rules, so the molecule had changed (`[CH2]C` came back as ethane, with another formula and mass), and the loss manifest (`loss:ket`, `loss:cdxml`) listed nothing. A carbon had no `NumHydrogens` in the CDXML at all.

Seen from the CLI: `{"import":"CC","log":[{"op":"atom.set","id":1,"h":2}],"out":"ket"}`, then `{"import":<that text>,"out":"smiles"}` gave `CC`, not `[CH2]C`.

**The fix.**
- `formats::settle_hydrogens`: the counts a file states atom by atom are put on the drawing read from it, each kept only where the valence rules would show another number (the rule `Document::from_mol` already follows for a molfile). A file that states what the rules give anyway, as every CDXML does for its hetero atoms, reads to the same bytes as before.
- KET in: `implicitHCount` of a plain atom. CDXML and CDX in: `NumHydrogens` of an element node.
- CDXML out: a carbon whose count was set by hand says `NumHydrogens`; the other carbons leave it to the rules, as before (no change of any other file written).

**Tests.** `crates/mzdraw/tests/hydrogen_count.rs` (ten structures out and back through both formats, the file written again is the same file; counts the rules give are not kept; a foreign KET; both tests failed before the fix). Golden parity wasm == native: the new file `tests/data/log/hydrogen-count.json` (three cases, blessed by command; no other golden changed).

Not built: CML. Its `hydrogenCount` is written but not read back: in that format the count includes the hydrogens drawn as atoms, so the reader has to subtract them, and the writer has to add them; a slice of its own. Until then a count set by hand does not survive a CML file and the manifest does not list it.
