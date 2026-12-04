# CML: a count of hydrogens set by hand comes back (QA, CLI bug hunt)

**The bug.** A count of hydrogens set by hand (`atom.set` with `h`) was written to a CML file as `hydrogenCount` and not read back: the atom came back following the valence rules, so `[CH2]C` saved as CML and opened again was ethane. And the number written was the count of the hydrogens that are not drawn, where CML means every hydrogen on the atom, those drawn as atoms too: a carbon with one hydrogen drawn and one more set by hand said 1 where another program reads 2.

Seen from the CLI: `{"import":"CC","log":[{"op":"atom.set","id":1,"h":2}],"out":"cml"}`, then `{"import":<that text>}`: no `"h":2`.

**The fix** (`crates/mzdraw/src/cml.rs`).
- Read: `hydrogenCount` of an `atom` element, and of the array form of `atomArray`, is taken as every hydrogen on the atom; each bond to an atom of the file that is a hydrogen takes one out (never below zero), and what is left goes through `formats::settle_hydrogens` like the counts of KET and CDXML: kept on the atom only where the valence rules would show another number, so a file that states what the rules give anyway reads as before. A count that is no number from 0 to 255 is not read.
- Write: the count set by hand plus the hydrogens drawn as atoms on that atom. An atom with no hydrogen drawn is written as before (no recorded file moved).

**Tests.** `crates/mzdraw/tests/cml_hydrogen.rs` (ten structures out and back, the file written again is the same file; a hydrogen drawn as an atom is in the count of the file and not in the count of the atom; foreign files that state what the rules give, with the hydrogens drawn or not, and the array form; a count the rules do not give is kept; nonsense is not read). The first two tests failed before the fix. Golden parity wasm == native: the new file `tests/data/log/cml-hydrogen.json` (four cases, blessed by command; no other golden changed).

Not built: `hydrogenCount` on an atom shown as a label or an R group is not read (such an atom has no count of its own).
