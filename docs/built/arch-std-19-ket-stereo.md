# Enhanced-stereo groups in KET (arch-std-19, the KET part), built

(`crates/mzdraw/src/ket.rs` `stereo_label` / `stereo_group`, `formats.rs` `assemble_grouped`, `io.rs` `settle_read_groups`, `loss.rs` the row `atom.stereoGroup`. The queue row arch-std-19 named KET as left after `docs/built/enhanced-stereo-groups.md`.)

**The field.** A KET atom has `stereoLabel`, a text of the pattern `abs`, or `&` or `or` and a number (read in the public schema of the format, `schema.json` of `ketcher-core`, on 2026-12-01: `"pattern": "(?:(?:^&|or)[0-9]+$)|(?:^abs$)"`). The document's group `abs` is `abs`, `andN` is `&N`, `orN` is `orN`.

**Writing.** `to_ket` writes `stereoLabel` on every drawn atom that has a group, with the number the document has (the numbers of a document are compacted, 1, 2, ...). A drawing without a group writes no such key: its bytes are what they were.

**Reading.** `from_ket` reads the label of each atom into its group and settles the groups as every reader does (`io::settle_read_groups`, the code the molfile reader had, now one function): a group only stands on a stereocentre of the drawing (the wedges it has); one on another atom is taken away and said (`draw2.import.stereoGroups`, the page's import note and `imported` of a `draw-result/1`); the numbers left are compacted (`or7` alone is read `or1`). A label that is none of the three forms (`&0`, `rac1`, `or2001`, `and1`, `ABS`) is not kept and is said the same way, one per text. No group is ever assumed (E20): an atom without the label has no group, wedge or not; `stereoFlagPosition` of a molecule (the place of a flag on the canvas of another editor) is not read as a statement about any centre.

**Loss manifest.** KET moves from "no" to "drawing" in the row `atom.stereoGroup` (`out loss:ket` no longer lists the groups; the table of `docs/mzdraw-formats.md` re-blessed): like V3000 and SMILES, a group on an atom that is no stereocentre there would be dropped by the reader, so the row is checked on the drawing.

**Changed goldens, wanted.** The KET outputs of the five recorded cases that hold a group now carry `stereoLabel`: four in `tests/data/log/stereo-groups.json`, one in `smiles-files.json`. `tests/stereo_groups.rs`: KET moved from the list of formats that lose the groups to the list of those that hold them.

**Tests.** `crates/mzdraw/tests/ket_stereo.rs`: abs, an and and an or group written as labels, read back to the same groups with no note, written again to the same bytes, the SMILES equal; no key for a drawing without a group; a hand-written file read with its label (the three forms, numbers compacted); no group without a label, wedge or not; a label on an atom that is no centre, on a centre without a wedge, and six texts that are no group: not kept and counted, also on the request route; the loss manifest of KET and of CML. Golden `tests/data/log/ket-stereo.json` (four cases, two results with `imported`), wasm == native in `tests/parity.mjs`. e2e step "KET stereo labels (arch-std-19)" (keyboard, touch, pen: the file in Add a structure; the document, the KET and the SMILES asserted, the import note for a label that is not kept). Screenshot at deviceScaleFactor 2: `docs/shots/arch-std-19-ket-stereo.png` (written by the e2e step).

**Not built.**
- The V2000 chiral flag (written when every centre is `abs`, its import notes) and a chiral-flag label in the picture: the rest of arch-std-19, its own slice.
- KET `stereoParity` of an atom and `cip` of a bond are not read or written (the wedges are the drawing; CIP labels are computed, `display.cip`).
- The e2e step asserts the group through the document and the files, not through the label in the picture, so it holds with either default of `display.stereo_labels`.
- The V3000 reader of `mzlab-mol` still takes an atom that is no defined centre out of its collection without a word (said in `enhanced-stereo-groups.md`); the KET path says every such drop because the labels are put on the atoms here.
