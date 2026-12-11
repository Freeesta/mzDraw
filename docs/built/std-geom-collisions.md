# Geometry checks of the report `std/1` (collisions), built

(part of arch-std-02; `crates/mzdraw/src/geomcheck.rs`, joined to the report in `conform.rs`; section "Drawing checks" of docs/mzdraw.md; tests `crates/mzdraw/tests/conform.rs`; golden cases `tests/data/log/std-geom.json`; texts `draw2.std.geom.*` in `web/lang/mzdraw.js`. Screenshot at deviceScaleFactor 2: `docs/shots/std-geom-clash.png`.)

Four checks say, with ids, what collides in a drawing, so a caller that cannot see the picture (an agent on the CLI route) reads the collision and moves the atoms:

- `std.geom.atomClash` (error): two atoms closer than 0.3 bond length, bonded or not.
- `std.geom.atomOnBond` (error): an atom within 0.15 bond length of a bond it is not an end of, measured to the segment; not said when the atom already clashes with an end of that bond.
- `std.geom.crossing` (warn): two bonds without a shared atom that cross (`geom::crossing`, the test the painter uses for `style.crossing_gap`).
- `std.geom.length` (info): a bond more than 15 % away from the median bond length of its own structure.

No `draw_edit/1` op, request field or setting is new. The CLI route is the one of the report: `"out":"std"`, the `expect` arms `std` and `std_absent`, the counts of the digest; the page shows the lines in its panel "Drawing checks" (the text for "nothing found" no longer says "stereo"). Atoms and bonds are put on a grid of one bond length (a bond whose box covers more than 64 cells is compared with everything instead); the numbers are in docs/mzdraw.md.

**Goldens that moved** (the field `std` only, nothing else): 13 files, where a synthetic drawing really has a crossing, an atom on a bond, two atoms on one spot or bonds of uneven length (`arrange`, `atom-maps`, `bond-kinds`, `clean-up`, `core`, `crossing-gap`, `labels`, `pathway-label`, `proposal`, `scheme-orient`, `struct-props`, `style`, `tp-steps`).

**Found by the check.** The named step `hydrolysis` of `tp:derive` on an ester bond puts the new OH of the acid on the spot of the oxygen of the alcohol (golden case of `tp-steps.json`, atoms 38 and 57, 0.0001 apart). Not fixed here: a row of docs/plan/queue.md.

The flaw sheet (`tests/data/flaw_sheet.smi`, laid out by `mzlab-mol`) gives no geometry finding of any kind, and a test pins that, so a layout regression shows up as a finding.

Not built:
- `std.geom.labelClash` (two label boxes overlapping, a label crossed by a bond) and `std.label.chargeHidden`: they need the label boxes of `scene.rs` shared with the report. `atomOnBond` covers the centre of a label, not its width.
- A crossing is said also when `style.crossing_gap` draws the gap (the study exempts a gapped crossing).
- The e2e drags no atom onto another: it opens a drawing with a clash, reads the panel with the keyboard and the mouse, deletes the atoms and undoes that.
- The stereo checks of the same report are still far from linear (a lattice of 500 four-bonded atoms takes 0.4 s in a release build, all of it outside this module); the digest keeps its cap of 1000 atoms for that reason.
