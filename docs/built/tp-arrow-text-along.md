# The text of a sloped arrow is set along its shaft (tp-arrow-text-along), built

(`crates/mzdraw/src/scene.rs` (`arrow_text_angle`, the display-list primitives `ROT` and `UNROT`, the arrow painter), `svg.rs`, `pdf.rs` (the two writers follow the turn), `pathcheck.rs` (`TextBox`: the check measures the text where it is painted), page `web/mzdraw.js` (two paint lines); tests `crates/mzdraw/tests/arrow_text.rs` (7), one more allowed element and attribute in `tests/svg_access.rs`; golden cases `tests/data/log/arrow-text.json` (a new area: 7 cases, 2 PDF, 1 result); one e2e step in `tests/e2e.mjs`; screenshots at deviceScaleFactor 2 `docs/shots/tp-arrow-text-along.png`, `tp-arrow-text-along-tablet.png`, and the golden SVG `tp-arrow-text-along-svg.png`, `tp-arrow-text-along-down-svg.png`.) No `draw_edit/1` operation or field is new and the document does not change: the turn is the painter's, computed from the two ends of the arrow. So there is no property test of inverses, and a log replays to the same bytes natively and in the `.wasm`.

**What was wrong.** The text of an arrow was always horizontal, centred 0.8 of the font above the middle of the shaft. On a sloped arrow a text longer than a few characters lay across its own shaft (`hydroxylation +O` on an arrow of a fan, tp-reaction-type; the text of a vertical arrow lay on the shaft, tp-scheme-captions). Decided by the coordinator: the text is set ALONG the shaft (the usual look of pathway figures), not pushed aside horizontally (that needs about twice the room between two arrows of a fan).

**The rule.** `scene::arrow_text_angle`: 0 for a horizontal shaft; else the slope of the shaft read from left to right, between -90 and 90 degrees, so a text is never upside down (an arrow and the same arrow the other way round have the same text angle; a vertical shaft reads from the bottom to the top). The text stays where it stood: its centre 0.8 of the font from the middle of the shaft on its up side, and it is turned about that point. So it is as far from a sloped shaft as from a horizontal one, and needs the same room between two arrows.

**What does not change (to the same bytes).** A horizontal arrow, and every drawing with no sloped arrow that has a text: nothing is added to their display list (the turn is written only when the angle is not 0), so their SVG, PDF and canvas are what they were. The layout is not changed: the fan room of `pathway:build` is as it was, and its test (`a_fan_of_arrows_with_descriptive_labels_has_no_label_overlap`) passes unchanged.

**The display list.** Two primitives: `[ROT, x, y, degrees]` (what follows is turned about that point, clockwise on the screen) and `[UNROT]`. They bracket the text of a sloped arrow, a plain one or one with runs (the runs are turned as a whole), and are never nested. The three painters follow: the SVG writes `<g transform="rotate(a x y)">` (SVG 1.1; the allow-list of `tests/svg_access.rs` has `g` and `transform` now), the PDF a `q ... cm` and `Q` (the angle the other way round: PDF counts y upwards), the canvas `save`, `translate`, `rotate`, `restore`. **Rule 2:** the angle is Rust's; the page only applies it.

**The check.** `pathway-check/1` measured the text as a horizontal box. `pathcheck::TextBox` is the box where the painter puts it, turned by the same angle: a text against a structure box or another text by the separating-axis test of two quadrilaterals, against a shaft by turning the shaft into the frame of the box. A text that is not turned takes the old code, so the counts of a drawing with horizontal arrows are what they were.

**Other formats.** CDXML and KET have no text on an arrow: the two writers put it as a free text above the middle of the arrow, unrotated, as before. That was already a listed loss: `loss/1` names each such arrow under `arrow.text` for those formats, so the turn is not lost in silence; no new loss key is added. CML, molfile, SDF and SMILES carry no arrow text (listed the same way). The PNG of the page is the SVG rasterised, so it is turned.

**Editing.** The text of an arrow has no caret on the canvas: the in-place editor takes text objects only (`Editor::text_object`), so nothing of the editing changes and no caret has to follow a turned text. The hit test of an arrow is its shaft, as before.

**Moved goldens** (re-blessed with `MZDRAW_BLESS=1` only, wanted: each has a sloped arrow with a text; every moved output is an SVG or a PDF and holds a turn): `tp-import.json` (4 cases, the SVG), `pathway-captions.json` (6, the SVG), `pathway-draw.json` (2: the SVG and the PDF of the built pathway), `tp-reaction.json` (2, the SVG). No document, log, check, table or other format moved.

## The CLI route (rule 15)

Nothing to ask for: `"out":"svg"` and `"out":"pdf"` of any drawing with a sloped, labelled arrow hold the turn; `"out":"pathway-check"` measures it. Golden requests: `tests/data/log/arrow-text.json`.

## Proof

- `crates/mzdraw/tests/arrow_text.rs` (7): the angle for eight directions and every degree of the circle (never outside -90..90, the same for an arrow and its reverse); a horizontal arrow has no turn, a sloped one has its text inside one `rotate` about the point where the text stands, at atan(2/3) = 33.69 degrees, the sign with the slope, -90 for a vertical one, none without a text; the text is at the same distance from the shaft for six slopes as on a horizontal arrow; the display list is walked to its end with the turn opened and closed once, runs inside one turn; the PDF has the matrix of -33.69 degrees around the one text and none for a horizontal arrow; a drawing with no sloped labelled arrow has no turn; the check counts no overlap for a fan of two with long texts and finds a structure put on a turned text.
- e2e (one step): the pathway by keyboard, by touch (a tablet, Open a file) and by a pen: the SVG is the golden, the display list of the page turns the three sloped texts (each alone) and not the horizontal one, and the ink the canvas really painted for the two steep ones lies along the shaft (the principal axis of the dark pixels around the text, within 8 degrees of the angle).
- Goldens wasm == native == recorded: `tests/data/log/arrow-text.json`.
- It **fails without the change**: `scene::arrow_text_angle` and the primitives do not exist on `main`.
- Independent proof: **none run.** No other program read the pictures; the ink check of the e2e step is this repository's own.

## Not built

- CDXML and KET write the text unrotated (a free text above the middle of the arrow), as before; listed by `loss/1` under `arrow.text`.
- The room `pathway:build` keeps for texts (a column gap of the widest text, a row gap for fans of three or more) was made for horizontal texts and is now more than a turned text needs: the drawings are not made smaller here (no retuning was asked; the fan test is untouched).
- A text longer than the visible shaft runs past its two ends (the layout's rule `label` makes an arrow as long as its text; a hand-drawn short arrow is not lengthened).
- A nearly horizontal arrow has its text turned by its small angle (the middle arrow of a fan of three whose two structures are not exactly level): correct, and visible as a hair of a slope.
- The estimate of the check is still the painter's box, not measured pixels.
