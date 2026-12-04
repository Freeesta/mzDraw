# CDXML read: a drawing without bonds is read at the bond length of the file (QA, CLI bug hunt)

**The bug.** A file is scaled on reading so that its median bond is 1 (`Document::normalise`); a drawing with no bond is left alone. That is right for a molfile or a KET file, whose coordinates are already near bond lengths, but a CDXML file is in points: two ions, a few atoms alone or objects only were read 30 times too far apart (`[NH4+].[Cl-]` written by mzDraw and read back had its ions 60 bond lengths apart instead of 2), and each further save and open multiplied the distance by 30 again.

Seen from the CLI: `{"import":"[NH4+].[Cl-]","out":"cdxml"}`, then `{"import":<that text>}`.

**The fix.** `formats::assemble_unit` takes the bond length the file states (`unit`, in the units of its coordinates): when the drawing read has no bond, atoms and objects are scaled by it. `cdxml::from_tree` passes the attribute `BondLength` of the root (points); a file that states none, or a value that is not a positive number, is read at the 30 points this program writes. A drawing with at least one bond is scaled by its bonds, as before, whatever the file states. KET and CML are unchanged (`assemble`, `assemble_grouped` with no unit).

**Tests.** `crates/mzdraw/tests/cdxml_scale.rs` (ions written and read three times over keep their distance; another `BondLength`; none or nonsense; an atom and an arrow; a drawing with bonds is not affected; the test failed before the fix). Golden parity wasm == native: the new file `tests/data/log/cdxml-scale.json` (three cases, blessed by command; no other golden changed).

Not built: a binary CDX file is read at 30 points when it has no bond (the tree `cdx.rs` builds carries no `BondLength`); a molfile without bonds is still left alone (its coordinates are usually near bond lengths already).
