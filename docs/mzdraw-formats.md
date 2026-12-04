# mzDraw: formats, own document format, settings file (study)

A study: no code depends on this file. What is built is in §1a and in `mzdraw.md` ("Built state"). It is the full format conformity matrix of mzDraw and `mol draw` (`mzdraw.md` holds the short version and the build slices), the proposal of the document format `mzdraw/1`, of the settings file `mzdraw-settings/1` and of the per-structure annotation slot. Competitors: `mzdraw-competitors.md`; priorities, decisions and ready prompts: `mzdraw-plan.md`.
Sources: the specifications linked in §1, the Ketcher and RDKit repositories (licence files read), the W3C Clipboard API draft. `*` = not confirmed on a primary source. Legal notes are a reading of the published terms, not legal advice.

## 1. Format conformity matrix
R/W: P0-P3 = priority in `mzdraw-plan.md` §1; "-" = never. Everything is in `mzlab-mol` or `mzdraw` (Rust), the same code in the page `.wasm`, the app and `mzlab-cli`; "lost" is what an exact round trip cannot keep, and every reader lists it in the import report (§6).
| format | R | W | lost on read (shown in the report) | lost on write | spec, owner, terms | public golden files (licence) |
|---|---|---|---|---|---|---|
| `mzdraw/1` | P0 | P0 | nothing | nothing | ours, this file; open | synthetic, `crates/mzdraw/tests/data/` |
| MOL V2000 | P0 | P0 | query atoms/bonds and S-groups other than SUP/DAT listed; `M  CHG/ISO/RAD` read | arrows, text, styles, annotations, enhanced stereo (chiral flag only); > 999 atoms switches to V3000 (`mol.md`) | BIOVIA "CTfile Formats" (free PDF, all rights reserved: implement, never copy text or examples) | Ketcher `ketcher-autotests/tests/test-data/Molfiles-V2000` (Apache-2.0, 326 files); RDKit `FileParsers/test_data` (BSD-3, check each file's origin) |
| MOL V3000 | P0 | P0 | as V2000; enhanced stereo groups kept; haptic and SCSR blocks listed | arrows, text, styles | same | Ketcher `Molfiles-V3000` (587); RDKit as above |
| SDF | P1 | P1 | as MOL; data fields to `meta.fields` of each object | one record per structure; arrows, text | CTfile ch. 10 | Ketcher `SDF` (84 + 25) |
| RXN V2000/V3000 | P1 | P1 | reactant/agent/product roles and atom maps kept; agent positions | arrow shape (one straight arrow), conditions text, plus signs placement, multi-step schemes | CTfile ch. 5 and 8 | Ketcher `Rxn-V2000` (106), `Rxn-V3000` (37) |
| RDF | P2 | P2 | as RXN; data fields | as RXN | CTfile ch. 11 | Ketcher `RDF-V2000/V3000` (149 + 81) |
| SMILES | P0 | P0 | coordinates (laid out by D1), wedge choice, arrows, text | everything graphic; `unknown` stereo not writable (`mol.md`) | Daylight Theory Manual (reproduction only in full) and OpenSMILES 1.0 (GNU FDL 1.2: implement freely, do not copy text or its `.smi` examples) | synthetic; Ketcher `SMILES` (50) |
| CXSMILES | P0 | P0 | coordinates, enhanced stereo, radicals, atom labels kept; S-group attachments partly | arrows, text, styles | Chemaxon documentation page (no licence statement*, implemented by RDKit and Indigo) | Ketcher `Extended-SMILES` (10); synthetic |
| SMARTS | P2 | P2 | query graph only, into the query layer of `SubQuery` (`mol.md`) | coordinates, graphics | Daylight Theory Manual ch. 4 | Ketcher `SMARTS` (24) |
| KET | P1 | P1 | macromolecule entities and unknown properties listed; text, arrows, plus, shapes kept | annotations (kept in a KET-allowed custom property, round trip with us only) | `schema.json` in `ketcher-core` (Apache-2.0, JSON Schema draft-07, `ket_version` + `root`) | Ketcher `KET` (2,500 files: the largest open corpus) |
| CDXML | P1 | P2 | structure, arrows, text, basic style; templates, TLC plates, spectra, OLE, nicknames and most attributes listed | everything ChemDraw has and we do not (no fidelity claim, `drawing-menu.md`) | public CDX SDK docs (IUPAC archive copy); `Glysade/chemdraw`, a BSD-3 copy of ChemDraw parser code, has an unconfirmed upstream licence and spec terms*: idea only, own reader from the spec | Ketcher `CDXML` (110); RDKit `test_data/CDXML` (76) and `External/ChemDraw/test_data` (117) |
| CDX (binary) | P2 | P3 | same subset as CDXML (one object table: CDX and CDXML map one to one per the SDK) | as CDXML | same SDK (`AllCDXObjects.htm`, `CDXConstants.h`) | Ketcher `CDX` (81) |
| MRV (Marvin) | P2 | P3 | structure, arrows, text, basic `MDocument` graphics | styles beyond colour and font | Chemaxon docs and XSD (no licence stated*) | RDKit `MarvinParse/test_data` (BSD-3, 644 files) |
| CML | P2 | P3 | structure, 2D/3D coordinates; dialects differ (CML, Ketcher CML) | graphics, styles | xml-cml.org, schema `BlueObelisk/cml-schema` (Artistic-2.0) | Ketcher `CML` (47) |
| XYZ | P3 | P3 | 3D projected to 2D, bonds perceived by distance, no charges or stereo (report says "bonds guessed") | bonds, charges, 2D layout | none (de facto 3-part layout) | generated from COD CIF files (CC0) or synthetic |
| PDB (HETATM/ATOM + CONECT) | P3 | - | bond orders guessed (CONECT is connectivity only), small molecules only; polymers refused with a reason | - | wwPDB "Legacy PDB File Format Guide 3.30" | wwPDB archive (CC0 1.0) |
| InChI, InChIKey | - (only through the molecule database, `mol.md`) | - (app/CLI later, decision 5 in `mzdraw-plan.md`) | - | - | IUPAC-InChI, MIT since 1.07 | `INCHI-1-TEST/` (MIT), for database tests only |
| HELM, FASTA, sequences | - | - | refused with a reason (out of scope, `mzdraw.md`) | - | Pistoia Alliance | - |
| SVG | P0 (own SVG with the embedded document only) | P0 | only an SVG written by us re-opens (§2) | not editable by others as chemistry | W3C | ours |
| PNG | P1 (own PNG with the embedded document only) | P1 | as SVG | raster | W3C PNG, `iTXt` chunks | ours |
| PDF | - | P2 | - | vector, base-14 fonts or embedded subset (decision 4) | ISO 32000 | ours |
| EMF / OLE | - | - | Windows desktop only, outside the browser; not planned | - | - | - |

The matrix is generated, not hand-kept, once the formats exist: `mzlab-cli mol formats --json` (catalog `formats/1`: per format `read`, `write`, `lost_on_read`, `lost_on_write`, `detect` rule, `mime`, `ext`), checked against the conformity tests (ready prompt P1 in `mzdraw-plan.md`); this table then points to it.

### 1a. Built status (kept true with the code; the matrix above is the study)
Built in `crates/mzdraw` unless said; R = read, W = write. "Listed" = said in words under the Add field (`Imported::notes`), never dropped in silence.
| format | R | W | as built, and what differs from the study |
|---|---|---|---|
| `mzdraw/1` | yes | yes | arrow anchors `from` and `to` (atom ids, tp-01) are kept only in `mzdraw/1`: no other format carries them; unknown fields of the document, atoms, bonds and objects are kept on read and write; a higher version is refused with its key |
| MOL V2000 / V3000 | yes | yes | read and written by `mzlab-mol`; the drawing adds wedge marks as drawn (stereo column / `CFG`) and R groups (`R#` + `M  RGP` / `RGROUPS`), both ways. Query atoms are read as unnumbered R groups, query bonds as single bonds, S-groups are left out, enhanced-stereo "and"/"or" groups keep their wedges and lose the grouping: all listed. Abbreviations are written expanded and not recognised on read. Atom aliases and atom lists are not read |
| SDF | yes (64 records at a time, the rest listed) | yes (one record per structure) | every record side by side; the data fields are read, edited and written (kept on the first atom of the structure as `data`, not in `meta.fields` as the study drew it); the annotation of a structure goes out and comes back as four `MZLAB_` fields (`mzdraw-annotations.md`); arrows and text are not written |
| RXN V2000 / V3000 | yes | V2000 | read: reactants, arrow, products on one line with plus signs, agents above the arrow; written from a drawing with exactly one arrow, roles by position along it, agents as a third count. Atom maps are not read or written; conditions text has no place in the file |
| RDF | yes (64 records at a time, the rest listed) | no | reactions and molecules one under the other; data fields are not read |
| SMILES, CXSMILES | yes | yes | a file read as the OpenSMILES "SMILES Files" rules say (one per line; the name after the first space or tab is the title of the structure and the first line of the molfile and SDF record written; blank and indented lines ignored; a line that is no SMILES is said with its number, the others open; 64 records at a time); R groups as `[*:n]` both ways; of the CXSMILES tail the enhanced-stereo groups (`a:`, `&n:`, `on:`) are read into the atoms and written back (a group's number is its rank among the groups of its kind; `docs/built/enhanced-stereo-groups.md`); every other field of the tail is not read and is said on import: the atoms it marks as radicals (`^n:`, `draw2.import.cxRadicals`) and the other fields (coordinates, atom labels and the rest, `draw2.import.cxFields`); only the group fields of a tail are written (no coordinates, by mzDraw or by the SMILES writer of `mzlab-mol`), so positions are laid out by `mzlab-mol` on read; a reaction SMILES (`reactants>agents>products`) is drawn as a reaction file is (plus signs, the arrow, the agents above it) and a dative bond (`->`, `<-`) is a bond of the kind `dative` from the donor (`rsmiles`, read before `mzlab-mol`); neither is written: a SMILES of a reaction is its molecules joined by `.`, a dative bond a single one (both are `loss` items) |
| SMARTS | no | no | query features are out of scope of the editor |
| KET | yes | yes | from the schema. Out: one molecule node, R sites, wedges, arrows, plus, text (the text of an arrow as a text node above it). In: molecules through the molfile door (same lists), arrows, plus, text; shapes, images, multi-tailed arrows and R-group definitions are counted and listed. The enhanced-stereo group of an atom is its `stereoLabel` (`abs`, `&N`, `orN`), read and written; no group is assumed without it, and a label that cannot be kept is listed. Not read: `implicitHCount`, aliases, `stereoParity`; `D`/`T` labels are read as query atoms. Annotations are not written into KET yet |
| CDXML | yes | yes | from the public CDX SDK pages. In: fragments through the molfile door (same lists), R groups and the abbreviations of our table as labels, wedges, captions, arrows, plus symbols; other objects counted and listed. Out: one fragment, R groups as generic nicknames, wedges, arrows, plus, text. Not read: `NumHydrogens`, fonts, text faces, bold bonds (`Dash`, `Hash` and `DoublePosition` are read; a file with a refused bond keeps none of them and says so). Colours: the colour of atoms and bonds is written (a `colortable` that lists white and black as entries 0 and 1, then the colours used) and read back by entry index; the colour of an object is not written and is listed as left out (`colour.object`). Not verified against a ChemDraw file. No fidelity claim towards ChemDraw |
| CML | yes | yes | molecular convention. In: element and array forms, with or without namespace prefix; R, dummy and list atoms; wedges and hatches. Out: one molecule, R groups as the element `R` with a label, wedges; no arrows or texts (the format has none). Names, formulas, properties, `atomParity` are not read |
| MRV (Marvin) | yes | no | read by the CML reader: molecules in documents and reactions, the reaction arrow and signs, text boxes, polyline arrows; S-groups, R-group definitions and other graphics counted and listed |
| CDX (binary) | yes | no | from the public CDX SDK pages (`crates/mzdraw/src/cdx.rs`): the tagged records become the element tree the CDXML reader works on, so everything CDXML reads is read the same way and the rest is counted and listed. Bounded: every length checked against the file, depth and object count bounded, a cut or damaged file refused with a message, never a panic. Opened from a file only (the browser clipboard carries no CDX); sniffed by `VjCD0100`. Text is Latin-1, or UTF-8 when its font has code page 65001. Not read: arrowhead properties, colours, fonts, `NumHydrogens`. Writing CDX is not built. No fidelity claim towards ChemDraw |
| XYZ, PDB | no | no | not built |
| SVG | own only | yes | the saved SVG carries the document in a `metadata` element and a text alternative (`role="img"`, `title`, `desc`, `xml:lang="en"`; SVG 1.1 elements only); an SVG of another program is refused in words |
| PNG | own only | yes | 300 dpi on white, drawn by the page from the module's SVG, finished by the module (`iTXt` document, `pHYs`); a PNG of another program is refused in words |
| PDF | own only | yes | one page of the drawing's size in points, white ground, paths for lines and polygons, text as text in Helvetica (WinAnsi, a character outside it is `?`), RGB colours, stored streams, no date, `/ID` a hash of the content; the document (`mzdraw.json`) and its V3000 molfile (`mzdraw.mol`) are embedded files; a PDF of another program is refused in words (`error.draw2.pdfPlain`); `out: pdf` gives it as base64 |

### 1b. Fidelity checked by RDKit, Open Babel and InChI (plan-03, 2026-11-21)
Programs that are not ours read the files our writers give for 200 synthetic structures (`tests/data/fidelity/set.smi`: rings, fused and bridged rings, charges, isotopes, radicals, tetrahedral centres with wedges, E/Z double bonds, R groups, two-piece salts, written-out protecting groups), and the standard InChIKey of what they read is compared with the key of the input. The reference is `tests/data/fidelity/reference.json`; `tools/fidelity/run.py` makes it (`python3 tools/fidelity/run.py --replay target/debug/examples/replay > tests/data/fidelity/reference.json`) and `crates/mzdraw/tests/fidelity.rs` checks, without those programs, that our files are still byte-identical to the ones it was made from. Versions: RDKit 2026.09.2 with its bundled InChI 1.07.3 (the key of a read structure is made by RDKit's InChI for RDKit and for the input; Open Babel's InChI is its own, from Open Babel 3.1.1); `inchi-1` 1.07.5 was **not measured** (`"inchi-1": "not measured"` in the reference) (not on the machine, not fetched). A structure with an R group has no InChI of its own: the R group is replaced by one element with its label as isotope for RDKit; Open Babel makes no InChI of it, so those 14 are left out of its counts.

Our file read by the program (match of the InChIKey, with the Wilson 95% interval of the rate):
| format | RDKit | Open Babel 3.1.1 |
|---|---|---|
| molfile V2000 | 200/200 (98.1 to 100%) | 186/186 (98.0 to 100%) |
| molfile V3000 | 200/200 (98.1 to 100%) | 186/186 (98.0 to 100%) |
| SDF (the pieces of a salt are records) | 200/200 (98.1 to 100%) | 186/186 (98.0 to 100%) |
| SMILES | 200/200 (98.1 to 100%) | 186/186 (98.0 to 100%) |
| CDXML | 194/200 (93.6 to 98.6%); 6 differ (radicals 5, an isotope 1): difference found, cause not analysed | 6/200 (1.4 to 6.4%): the hydrogen layer differs; difference found, cause not analysed (our writer emits `NumHydrogens`, so it may be a limit of that reader) |
| CML | no reader | 175/186 (89.7 to 96.7%); 11 differ (radicals 10, an isotope 1): difference found, cause not analysed |
| KET | no reader | no reader |
| RXN V2000 (20 drawn reactions) | 20/20 | 20/20 (reaction SMILES, then its InChI) |

The program writes, we read (`Editor::open`, then our SMILES, then the InChIKey by RDKit):
| written by | molfile | SDF | SMILES |
|---|---|---|---|
| RDKit | 0/200 (refused: empty title line); 186/200 with a one-character title | same | 200/200 |
| Open Babel | 0/200 (refused: empty title line); 200/200 with a one-character title | same | 186/200 |
The 14 that fail in the last column and in the RDKit "with a title" columns are the R-group structures: only the isotope layer, which carries the R label in this check, differs. RDKit writes the label as an atom-map number on a dummy atom; where the label is lost (our reader or the program's file) was not analysed.

`lost` in the reference names the InChI layers that differ (`f` formula, `h` hydrogens, `c` connectivity, `q`/`p` charge, `b`/`t`/`m`/`s` stereo, `i`/`r` isotopes). The numbered list of what to fix is in the PR of the slice; nothing here changed a reader or a writer. Optional run on public structures: `python3 tools/fidelity/run.py --replay ... --corpus` fetches a fixed list of PubChem ids at run time and prints rates only; It was run once by hand on 20 ids to see that it works; its rates are not committed (E19 asked for them: a deviation, to be decided).

### 1c. What a format loses, listed before the file is written (plan-22)
`loss(doc, format)` (`crates/mzdraw/src/loss.rs`; `"out":"loss:FORMAT"`, the arm `{"lossless":"FORMAT"}` of `expect`) names, with their ids, the things of one drawing that a format drops or changes: one item `{what, atoms, bonds, objects}` per thing, ordered by `what` then smallest id, as the document `loss/1`. The table below says per feature whether the writer carries it. `pdf` is asked for as `svg` is (an alias of its column): a PDF written by the editor embeds the document, so the document it opens again is the drawn one (a test writes a PDF and reads it back); the visible page is lossier (Helvetica, WinAnsi, a character outside it is `?`), which is a picture and not a loss of the document. The table is generated from the code and compared with it by `crates/mzdraw/tests/loss.rs`, which also writes random drawings in every format, reads them back and holds `loss` to the differences it finds (every difference is listed, nothing listed is invented).

Cells:
- `yes`: written and read back as it was.
- `no`: dropped or changed (an abbreviation is written as its atoms, the text of an arrow as a text of its own).
- `drawing`: depends on the drawing, so the file is written and read back and the answer is per kind, not per id (when some of a kind do not come back, every occurrence is listed). These are the wedge marks (derived again from the stereo of the record), the radical in a SMILES (kept for some atoms and not for others), the plus signs of a reaction file (it makes its own), and the shape (a SMILES has no coordinates, an SDF puts its records side by side, a reaction file places the structures about its arrow).

What `geometry` means:
- It is the shape of the drawing in bond lengths (the median bond length is the unit), for the atoms drawn: what a reader adds, such as the atoms of an abbreviation, is not a loss.
- It is compared only where its cell says `drawing` (`smiles`, `sdf`, `rxn`).
- For the other formats the positions are written. The readers of a molfile, V3000, KET and CDXML rescale to a bond length of 1 and CDXML rounds to a hundredth of a point (about 0.0005 of a bond): the scale is not checked and not a loss.
- Not in the table and not checked: the element, the order of a bond, and the explicit hydrogen count `h` of an atom.

Limits, all `error.draw2.lossSize` (also a false `lossless`, which says "too large to check"):
- more than 50,000 things in the drawing;
- for `smiles`: a connected piece above 500 atoms (the writer of `mzlab-mol` recurses along a chain and overflows a 1 MiB stack between 2,000 and 4,000 atoms; many small pieces are safe);
- for `smiles`, `sdf` and `rxn` (the shape is compared, all distances, quadratic): more than 600 atoms in the drawing;
- where a round trip is needed: a drawing a writer would make more than 40,000 atoms of (an abbreviation counts as the atoms it stands for, seven for `Boc`), a file that reads back as more than 3,000 atoms (shape formats), or a file its reader refuses. The key is `lossSize`, not the reader's.

Apart from `loss`, a SMILES of a drawing with a connected piece above 500 atoms is `error.draw2.smilesSize` everywhere (`out`, `expect`, the copy of the page); the stereo guard leaves such a piece out.
<!-- loss-table:begin -->
| feature | molfile | molfile-v3000 | smiles | sdf | ket | cdxml | cml | rxn | svg | mzdraw |
|---|---|---|---|---|---|---|---|---|---|---|
| `abbreviation` | no | no | no | no | no | no | no | no | yes | yes |
| `annotation` | no | no | no | yes | no | no | no | no | yes | yes |
| `arrow.anchor` | no | no | no | no | no | no | no | no | yes | yes |
| `arrow.text` | no | no | no | no | no | no | no | no | yes | yes |
| `atom.charge` | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes |
| `atom.isotope` | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes |
| `atom.lp` | no | no | no | no | no | no | no | no | yes | yes |
| `atom.map` | yes | yes | yes | yes | yes | no | no | yes | yes | yes |
| `atom.radical` | yes | yes | drawing | yes | yes | yes | yes | yes | yes | yes |
| `atom.stereoGroup` | no | drawing | drawing | no | drawing | no | no | no | yes | yes |
| `bond.bdash` | no | no | no | no | no | no | no | no | yes | yes |
| `bond.bold` | no | no | no | no | no | yes | no | no | yes | yes |
| `bond.dash` | no | no | no | no | no | yes | no | no | yes | yes |
| `bond.dative` | no | yes | no | no | yes | yes | no | no | yes | yes |
| `bond.either` | drawing | drawing | drawing | drawing | drawing | drawing | no | drawing | yes | yes |
| `bond.hbond` | no | yes | no | no | yes | yes | no | no | yes | yes |
| `bond.hash` | no | no | no | no | no | yes | no | no | yes | yes |
| `bond.pos` | no | no | no | no | no | yes | no | no | yes | yes |
| `caption` | no | no | no | no | no | drawing | no | no | yes | yes |
| `colour` | no | no | no | no | no | yes | no | no | yes | yes |
| `colour.object` | no | no | no | no | no | no | no | no | yes | yes |
| `data` | no | no | no | yes | no | no | no | no | yes | yes |
| `geometry` | yes | yes | drawing | drawing | yes | yes | yes | drawing | yes | yes |
| `labels` | no | no | no | no | no | no | no | no | yes | yes |
| `object.arrow` | no | no | no | no | yes | yes | no | yes | yes | yes |
| `object.curve` | no | no | no | no | no | no | no | no | yes | yes |
| `object.plus` | no | no | no | no | yes | yes | no | drawing | yes | yes |
| `object.text` | no | no | no | no | yes | yes | no | no | yes | yes |
| `rlabel` | yes | yes | yes | yes | yes | yes | yes | yes | yes | yes |
| `text.colour` | no | no | no | no | no | yes | no | no | yes | yes |
| `text.font` | no | no | no | no | no | yes | no | no | yes | yes |
| `text.lines` | no | no | no | no | yes | yes | no | no | yes | yes |
| `text.script` | no | no | no | no | yes | yes | no | no | yes | yes |
| `text.style` | no | no | no | no | yes | yes | no | no | yes | yes |
| `text.underline` | no | no | no | no | no | yes | no | no | yes | yes |
| `unknown` | no | no | no | no | no | no | no | no | yes | yes |
| `wedge.hashed` | drawing | drawing | drawing | drawing | drawing | drawing | drawing | drawing | yes | yes |
| `wedge.solid` | drawing | drawing | drawing | drawing | drawing | drawing | drawing | drawing | yes | yes |
| `wedge.wavy` | drawing | drawing | drawing | drawing | drawing | drawing | drawing | drawing | yes | yes |
<!-- loss-table:end -->

What "no" means for the three bond kinds of arch-web-20 (`bond.bold`, `bond.dative`, `bond.hbond`): the kind is lost, AND the file is written from the record, where a dative and a hydrogen bond are single bonds. The file therefore holds (1) a covalent single bond between two things that are two species (one connected SMILES, `[NH3][BH3]`, `[OH2][NH3]`, in place of a complex or two molecules held by a hydrogen bond); (2) the hydrogens of the drawing on atoms that now have one more bond than their usual valence, so the V2000 and SDF atom lines carry the valence column (N 4, B 4, O 3 in the two fixtures of `crates/mzdraw/tests/bond_kinds.rs`) and a reader that derives hydrogens from bonds reads other hydrogens than the ones drawn; (3) in an SDF or a layout, one record for what is two species. Only V3000 (types 9 and 10), KET (types 9 and 10) and CDXML (`Order="dative"` / `"hydrogen"`, `Display="Bold"`) keep the kind. The convention differs from RDKit's (a dative bond counts for the acceptor there): see `docs/built/arch-web-20-bond-kinds.md`.

## 2. Images that carry their molecule, clipboard
- **SVG**: `<metadata>` holds `<mzdraw:doc xmlns:mzdraw="https://freeesta.github.io/mzlab/ns/mzdraw/1">` with the `mzdraw/1` JSON in CDATA, plus `<mzdraw:molfile>` with the V3000 molfile of each molecule for other programs. Opening an SVG reads the document; an SVG without it is refused ("not a structure file"), never traced. Idea from RDKit (`<rdkit:mol>` in metadata) and Open Babel (`-e`, CML in the SVG).
- **PNG**: `iTXt` chunks, keyword `mzdraw` (the document, zlib-compressed, UTF-8) and `molfile` (V3000 text); idea from RDKit's PNG metadata (`tEXt`/`zTXt`, its key prefix*). Writing an RDKit-readable chunk as well is cheap and is decision-free (one extra chunk), done when the prefix is confirmed by a test against RDKit in `tools/`.
- **PDF** (P2): the document as an embedded file (`/EmbeddedFiles`, `mzdraw.json`) so a figure in a report can be reopened.
- **Web clipboard** (W3C Async Clipboard API): `text/plain`, `text/html` and `image/png` are the only mandatory types; custom `web <mime>` types exist in Chromium only (since 104), up to about 100 per write, and native programs never see them.
  Copy therefore writes `text/plain` (molfile V2000 by default, SMILES by setting), `image/png` (with the embedded document), `text/html` (an `<img>` of the SVG), and in Chromium `web application/x-mzdraw+json`, `web chemical/x-mdl-molfile` and `web chemical/x-indigo-ket` (the last one so a paste into the Ketcher Drawing page keeps arrows and text: Ketcher reads `chemical/x-indigo-ket`, `chemical/x-mdl-molfile`, `chemical/x-mdl-rxnfile`, then `text/plain`, in that order).
  Paste reads the same, plus SMILES, CXSMILES, KET, CDXML, MRV and CML text sniffed by content (§6).
- **Desktop app** (Tauri, P3): the native clipboard can add Windows "ChemDraw Interchange Format" (raw CDX) once a CDX writer exists; ChemDraw also hides a second CDX in the comment records of the WMF/EMF picture it pastes (SDK `Clipboard.htm`), which the app could read. Stated limit: the page cannot do either.
- **mzLab links**: a document small enough (≤ 2 KB compressed) can travel in a URL fragment as base64url (idea from OpenChemLib's IDCode), opened by `draw2/#d=...`; nothing is sent to a server.

## 3. Golden files: sources and rules
- Allowed to copy, with a `SOURCE.md` (URL, commit, licence, file list) next to them in `crates/mzdraw/tests/data/third_party/<source>/`: Ketcher test data (Apache-2.0, keep the NOTICE text), RDKit test data (BSD-3, only files whose origin is RDKit's own or public domain; files taken from patents, ChEMBL or PubChem are left out), InChI tests (MIT), wwPDB and COD files (CC0), ChEBI structures (CC BY 4.0, attribution in `SOURCE.md`).
- Never copied: CDK (LGPL-2.1), Open Babel (GPL-2.0), OpenSMILES examples (GNU FDL), BIOVIA spec examples (all rights reserved), Daylight manual examples, PubChem bulk files (depositor terms; NCBI says PubChem content "may be protected"). For those cases a synthetic file is written by hand or by `tools/dati_sintetici.py`.
- No lab data ever (CLAUDE.md); a public structure file is not lab data, but the third-party folder is capped (decision 3 in `mzdraw-plan.md`: recommendation ≤ 2 MB, ≤ 300 files, chosen to cover each "lost" row of the matrix).
- Each golden file has an expected outcome in one JSON (`conformity.json`: file, format, expected `mol/1` core hash or `error` key, expected `lost` list); RDKit 2026.09 regenerates the chemistry expectations in `tools/` only (`mol.md` "Golden data from RDKit").

## 4. Settings file `mzdraw-settings/1`
One JSON file shared by the editor, the page and the CLI (`mol draw --set style=FILE|NAME`, `mzdraw.md`). Serde types in `mzdraw`, JSON schema generated from them (never by hand), unknown keys kept on write. Units are physical (pt) so a preset prints at its true size; the screen scales by zoom.
`{format, style, templates, abbreviations, shortcuts, editor}`:
- `style` (all optional, defaults = preset `mzlab`): `bond_length` pt, `line_width` pt, `bold_width` pt, `hash_spacing` pt, `bond_spacing` (fraction of the bond length), `margin` pt (gap between a label and its bonds), `chain_angle` degrees, `font` {family list, size pt, weight}, `subscript_scale`.
  Display: `colour` {mode `element|mono`, palette name or map element to colour, `background`, `highlight`}, `labels` {`carbon` none|terminal|all, `hydrogens` minimal|hetero|all (CDK's modes as idea), `placement` auto|left|right}, `aromatic` kekule|circle, `wedge` {`style` solid|fancy, `hash_style` lines|wedge}, `annotation` {font scale, colour, `level_badge` on|off} (§5), `arrow` {head length, width}.
- `templates`: named `mzdraw/1` fragments with an attachment atom or bond (rings 3-8, benzene, chair, steroid core; the lab adds its own).
- `abbreviations`: lines `"LABEL SMILES"` with the attachment atom first (format idea from CDK's list, own content): `Me C`, `Et CC`, `Ph c1ccccc1`, `Boc C(=O)OC(C)(C)C`, ...; rule `contract` never|on-hetero|auto (auto = only when more atoms are inside than outside).
- `shortcuts`: `{"single_keys": bool, "map": {"<chord>": "<command id>"}}`, written only when it differs from the defaults. `map` goes over the default map (the keyboard map of `mzdraw.md`): a chord is written `Ctrl+Alt+Shift+K` (a letter, a digit, or `Plus`, `Minus`, `Equal`, `Comma`, `Period`, `Backslash`), a command is an id of `out: shortcuts`, the empty id takes the chord away. `single_keys: false` turns the shortcuts without Ctrl or Alt off. A conflict (a chord taken from a command that is left with none, one chord written twice), a chord the browser keeps, a command that is none: the file is refused with `error.draw2.shortcut`, never silently resolved; a file kept in the browser drops the section with a note and keeps the rest. Unknown keys of the section are kept.
- `editor`: snap angle, autosave delay, pointer radii, pen/finger behaviour.
- Built-in presets (each is a settings file like any other, in `crates/mzdraw/presets/`):
| preset | bond length | line | bold | hash | bond spacing | margin | font | source |
|---|---|---|---|---|---|---|---|---|
| `mzlab` | screen default (to tune in slice 2) | | | | | | system sans | ours |
| `acs-1996` | 14.4 pt (0.508 cm) | 0.6 pt | 2.0 pt | 2.5 pt | 18 % | 1.6 pt | Arial/Helvetica 10 pt, chain angle 120° | ACS "Document 1996" journal settings: 14.4 pt, 0.6 pt, 18 % and 10 pt confirmed in RDKit `setACS1996Options`; bold, hash and margin from the ChemDraw help and style guides* |
| `slides` | 1.5x `acs-1996` | 1.5 pt | 4 pt | 4 pt | 18 % | 2.5 pt | 16 pt | ours |
| `dark` | as `mzlab` | | | | | | | ours, `colour.background` dark, palette for contrast ≥ 4.5:1 |
- Other journals (RSC, Wiley, Elsevier, Nature): no preset is shipped until its numbers are read from the journal's current author guidelines; a user can always save their own.

## 5. Document format `mzdraw/1`
JSON, UTF-8, `mol/1` conventions (fixed key order, empty fields omitted, numbers rounded to 4 decimals, same document = same bytes; `mol.md`). Extends the outline in `mzdraw.md`.
```
{"format":"mzdraw/1","app":{"name":"mzDraw","version":"…"},"style":"acs-1996"|{…},
 "objects":[ {"kind":"mol","id":1,"mol":{<mol/1 core: atoms, bonds, stereo, groups>},
              "aid":[…],"bid":[…], "xy":[[x,y],…], "marks":{"<bond id>":"wedge|hash|wavy|bold"},
              "groups":[{"kind":"abbr","label":"Boc","atoms":[…],"contracted":true}],
              "rlabels":{"<atom id>":"R1"}, "query":{…}, "style":{…}, "ann":[…], "meta":{…}},
             {"kind":"arrow","id":2,"type":"forward|equilibrium|retro|resonance|failed|curved-full|curved-half",
              "pts":[[x,y],…],"from":[…],"to":[…],"above":<text>,"below":<text>},
             {"kind":"plus","id":3,"xy":[x,y]}, {"kind":"text","id":4,"xy":[x,y],"runs":[{"t":"H","sub":"2"},…]},
             {"kind":"shape","id":5,"type":"rect|ellipse|bracket|line","pts":[…]} ],
 "reactions":[{"reactants":[1],"agents":[],"products":[6],"arrow":2}],
 "unknown":{…}, "meta":{"title":…,"fields":{…}}}
```
- **Ids**: integers stable for the life of the document (never reused after a delete); `aid`/`bid` map the record's atom and bond indices to them, so per-atom marks survive a re-canonicalisation. Coordinates are in bond lengths (1.0 = one standard bond); the style turns them into pt.
- **Chemistry vs drawing**: the `mol/1` core is the chemistry; `xy`, `marks`, `groups` are the drawing. The rule of `mol.md` holds: wedges are drawn, `stereo` elements are derived at export, never the reverse.
- **Versioning**: `format` carries the major version. A reader of `mzdraw/N` reads every earlier version (one fixture per version kept forever); a new optional field does not bump the version; a change of meaning does. Unknown keys of any object go to that object's `unknown` and are written back unchanged, so an older editor never loses a newer file's data.
- **Round-trip guarantees**, each a test: (1) read then write gives identical bytes for every fixture; (2) any random command sequence then all its undos gives identical bytes (`mzdraw.md`); (3) `mzdraw/1` → SVG/PNG/PDF with the embedded document → `mzdraw/1` is identical; (4) `mzdraw/1` → MOL V3000 → `mzdraw/1` keeps the `mol/1` core hash and the coordinates (4 decimals), drops only the rows listed in §1; (5) wasm, app and CLI write the same bytes (parity test).
- **Annotations** `ann` (per structure, designed now, filled by the identification features later): `[{"level":"2b","scale":"schymanski-2014","evidence":[{"kind":"ms2-library|ms2-insilico|rt-standard|diagnostic-fragment|formula|exact-mass|context","ref":"…","note":"…"}],"scores":[{"name":"cosine","v":0.91,"from":"msn lib search"}],"source":{"tool":"mzlab-cli flow …","run":"<flow record id>"},"by":"chemist|auto","note":"…"}]`.
  **Decided by the owner**: `level` is a string of the Schymanski 2014 set `"1"`, `"2a"`, `"2b"`, `"3"`, `"4"`, `"5"`; any other string (the `3a`, `3b`, `0` of the proposal below included) is not refused but kept as read and written back unchanged. The proposal as written:
  `level` takes the strings of `levels.md` (`1`, `2a`, `2b`, `3a`, `3b`, `4`, `5`; `0` = detected, not annotated), not bare integers 1-5, so the sub-levels mzLab already uses fit; `by` keeps "the chemist decides" visible (an automatic level is marked, `levels.md` "auto-2b"). Several entries = history, the last one is current.
Rendering: a badge "L2b" at the lower right of the structure's box and an optional caption line (evidence kinds, best score) under it, both from `style.annotation`; written into SVG/PNG/PDF and into SDF as data fields (`MZLAB_LEVEL`, `MZLAB_EVIDENCE`); KET and CDXML carry it as plain text only.
- **Autosave**: OPFS `mzdraw/autosave.json` debounced (1 s) plus the last 10 versions in `mzdraw/history/` (ring buffer), offered on the next visit; page only, a stated limit (`mzdraw.md`).

## 6. Import: detection and report
- Detection by content, never by extension alone: `{` + `"format":"mzdraw/` / `"root"` (KET) / `M  V30` / `$RXN` / `$RDFILE` / `$$$$` / `<CDXML` / `VjCD0100` (CDX magic) / `<cml` / `<MDocument` / XYZ count line / `HETATM` / SVG and PNG with our metadata; a SMILES is the fallback for one line of SMILES characters. Ambiguity is reported with the candidates, never guessed silently.
- The import report `import/1` (shown after opening, returned by `mol draw --json`): `{format, version, read:{mols, arrows, texts}, lost:[{what, count, where}], warnings:[{key, params}], layout:"kept|computed"}`; `what` uses the stable keys of the `lost_on_read` lists of `formats/1`. A file with lost parts still opens: the user decides (CLAUDE.md).
- Size limit: one import reads at most 8,000 atoms (`io::MAX_ATOMS`), counted over all the records of the text, for SMILES (also a reaction SMILES: both sides), molfile V2000 and V3000, SDF, RXN and RDF, KET, CDXML, CDX and CML. A text above it is refused whole with `error.draw2.importSize` (`io::IMPORT_SIZE`, params `{max, atoms}`: the limit and the atoms counted when it was crossed), before the layout of `mzlab-mol` runs: nothing is drawn and nothing is dropped in silence. A V2000 record holds at most 999 atoms, so only a file of several records reaches the cap. SMILES atoms are counted on the characters of the text (a bracket atom, an organic-subset symbol, an aromatic symbol or `*`), the other formats on the atoms the file holds. Why 8,000: the layout of a record without coordinates grows with the square of its atoms (a pinned `mzlab-mol` step, measured about 1.4 s for a chain of 8,000 atoms and 6 s for 8,000 atoms of fused rings, in a release build, and four times that for twice the atoms); the limit keeps the worst import to some seconds (the floor is set by what existing tests and goldens import: 5,001 atoms in `props.rs`, 6,001 separate atoms in the golden `tp-lens.json`). A document of the page (`mzdraw/1`, or an SVG, PNG or PDF that carries one) is no structure text and has no such limit; `loss` reads back its own files without it (it has the limits of `loss.rs`). The same limit is in `docs/built/import-cap.md`; the CLI route (`mol draw`, `"import"`) gives the same key.
