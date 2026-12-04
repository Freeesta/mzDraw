# An empty drawing is read back from every file it is written as (QA, CLI bug hunt)

**The bug.** An empty canvas (or one with objects only, for the formats that hold atoms only) was written as three files that could not be opened again:

- `molfile-v3000`: the record with `COUNTS 0 0` was refused (`error.draw2.molfile`), because the strict reader of `mzlab-mol` takes no V3000 record without atoms;
- `sdf`: a text of no bytes, which no reader can take for an SDF (`error.draw2.import`);
- `svg`: the picture carried no document, so it was refused as the picture of another program (`error.draw2.svgPlain`).

Seen from the CLI: `{"out":"molfile-v3000"}`, then `{"import":<that text>}`; the same with `sdf` and `svg`.

**The fix.**
- `io::record_of`: a V3000 record whose counts say no atom and no bond and whose atom block is empty is an empty drawing (`io::empty_v3000`), of this program or of another; a record whose counts say none and whose block holds a line is still refused.
- `Document::to_sdf`: a canvas without atoms gives one record without atoms (the empty V2000 molfile, then `$$$$`).
- `svg::carrying`: the SVG of an empty drawing carries its empty document like every other (the counter `next` and the fields of the document come back with it).

A SMILES text of an empty drawing is still a text of no bytes (a SMILES file is its lines; there is nothing to write), and a text of no bytes is still refused on reading.

**Tests.** `crates/mzdraw/tests/empty_files.rs` (the empty drawing through `mzdraw`, `molfile`, `molfile-v3000`, `sdf`, `ket`, `cdxml`, `cml` and `svg`, read alone and added to a drawing; an empty V3000 record of another program, alone and inside an SDF; wrong counts still refused; a drawing with atoms written as before). Two lines of existing tests stated the old behaviour and now state the new one, each with the read back added: the line of `tests/sdf.rs` that said "nothing drawn gives an empty file" now says that it gives the one record without atoms, and the line of `tests/pictures.rs` that said "an empty drawing carries nothing" now says that it carries its empty document and opens again. Both are the behaviour wanted here, not a looser check. Golden parity wasm == native: the new file `tests/data/log/empty-files.json` (four cases, blessed by command); in `tests/data/log/arrow-text.json` the `sdf` of the six drawings that hold an arrow and no atom moved from the text of no bytes to the one record without atoms, and nothing else moved.
