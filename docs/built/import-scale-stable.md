# A file at its own scale is read at that scale (QA, CLI bug hunt)

**The bug.** A file is scaled on reading so that its median bond is 1 (`Document::normalise`). Coordinates are kept to 4 decimals, so a bond of length 1 drawn at 60 degrees measures 0.99997 in a file this program wrote; when that bond was the median, every coordinate was multiplied by 1.00003. Near the origin the rounding hides it; an atom or a structure far from it moved by one unit of the last decimal at every save and open (`[Na+].[O-]C(C)=O` as a molfile, a KET or a CML file: the sodium at 3.5, then 3.5001, 3.5002, ...). The written file was never the same twice, so a drawing kept in such a file changed under version control without an edit.

Seen from the CLI: `{"import":"[Na+].[O-]C(C)=O","out":"molfile"}`, then `{"import":<that text>,"out":"molfile"}`, and again.

**The fix.** A median within `SCALE_NOISE` (0.0003: twice what the rounding of 4 decimals can do to a bond of 1) of 1 is taken for 1 and nothing is scaled. A file at any other scale (a molfile in angstrom, a CDXML in points) is scaled as before.

**Tests.** `crates/mzdraw/tests/import_scale.rs` (four drawings through molfile, V3000, KET and CML ten times: every coordinate stays; a molfile with bonds of 1.5 is still scaled; the first test failed before the fix). Golden parity wasm == native: the new file `tests/data/log/import-scale.json` (two cases, blessed by command; no other golden changed). The fidelity reference `tests/data/fidelity/maps.json` is rerun by its tool (`tools/fidelity/maps.py`, RDKit): the RXN text of one reaction of the 20 changes in a coordinate, so its hash changes; the maps RDKit reads are the same for all 20.

Not built: an SDF file is one record per structure, placed side by side on reading, so it is not a place-for-place round trip (by design).
