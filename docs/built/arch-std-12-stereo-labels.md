# How enhanced-stereo groups are said: `display.stereo_labels` (arch-std-12, the style), built

(`crates/mzdraw/src/settings.rs` `StereoLabels`, `values.rs` `stereo_words` / `Legend`, `scene.rs` the label pass, `prefs.rs`; the queue row arch-std-12 named this style as left after `docs/built/enhanced-stereo-groups.md`.)

**Setting.** `--set display.stereo_labels=words|groups|off` (the replay request `"set"`), key `stereo_labels` of the settings file (`mzdraw-settings/1`, written only when it is not the default), `Editor::get("display.stereo_labels")`, the word list in `settings::schema_json`, a schema row in the section `set` (`edit-schema.json` and the table of `docs/mzdraw.md`). A word that is none (`rac`, `rel`) is `error.draw2.styleValue` and changes nothing.

- `words` (the default; IUPAC 2006 ST-6): the words `and enantiomer`, or `or enantiomer`, under a structure whose drawn centres are all in one `and` or one `or` group. "Drawn centres" are the narrow ends of its solid and hashed wedges (read from the bonds, linear, no engine). The words are a caption line of the structure, the first one (nearest to the drawing, before the title of `display.titles` and the values), so everything that draws captions draws them: the canvas, the SVG, the PDF, the PNG and the captions of the CDXML. A structure the words cannot say (two groups, an `abs` beside an `and`, a wedged centre outside the group) keeps the group label next to each centre: nothing is left unsaid. Each structure is judged on its own. Never `rac` or `rel` (ST-6.5 does not accept them).
- `groups`: the label of its group next to each centre (`and1`, `or2`; `abs` only beside another kind), as before this slice.
- `off`: nothing is drawn.

The groups stay in the document and in the files (V3000, CXSMILES) whatever the word: the style is about the picture only, so `off` is no loss of a file (the loss manifest is unchanged).

**Changed default, changed golden.** Before this slice the labels were always drawn (`groups`). The default is `words` (the queue row and the prompt say so), so a drawing whose structure is one group now shows the words in place of `and1`. One recorded case moved for that, wanted: `tests/data/log/smiles-files.json` (the alanine line with `&1:1`: its SVG). The four cases of `stereo-groups.json` did not move (each holds two groups, or `abs` beside `and`, so the labels stay). `tests/prefs.rs`: the reset list of the group Display has the new row.

**Page.** A row of the Preferences (group Display, `prefs::WORDS`), texts `draw2.prefs.display.stereo_labels.*`; Reset of the group gives `words` back.

**Tests.** `crates/mzdraw/tests/stereo_words.rs`: the default and the words for an `and` and an `or` group, under the structure, the page taller; nothing for `abs` alone or no group; the four kinds of structure the words cannot say keeping their labels, two structures judged apart; `groups` and `off`, the group still in the document, the SMILES and the V3000; a refused word; the settings file; the words following `stereo.group` edits and undo, their place before the title and the formula, the CDXML; the request route giving the editor's bytes. Golden `tests/data/log/stereo-words.json` (six cases, one refused), wasm == native in `tests/parity.mjs`. e2e step "stereo words (arch-std-12)" (keyboard, touch, pen; the page equals the goldens; Reset). Screenshots at deviceScaleFactor 2: `docs/shots/arch-std-12-stereo-words.png` (the canvas) and `arch-std-12-stereo-words-prefs.png` (the panel), written by the e2e step.

**Not built.**
- The page's popover to set a group (the CLI route is `stereo.group`): the next slice of arch-std-12.
- The words are English and fixed (the IUPAC wording), as every caption text of a picture is; no translation.
- Ratios of a mixture ("and enantiomer (3:1)"), a diastereomer wording, and words for a structure with several groups: IUPAC gives none that this slice could write without guessing; such a structure keeps its labels.
- "Drawn centres" are the wedge starts, not the stereocentres the record perceives (`Document::stereocentres`, a molfile round trip per picture): a wedge on an atom that is no real centre still counts as a centre outside the group.
- KET flags, the V2000 chiral flag (arch-std-19); `docs/built/enhanced-stereo-groups.md` still lists this style under its Not built (its own note; not edited here).
