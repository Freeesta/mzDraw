# A gap in the rear bond where two bonds cross (arch-std-13), built

(`crates/mzdraw/src/geom.rs`, `settings.rs` `FIELDS`, `scene.rs` `Painter::line` / `cuts_of`, the field label in `web/lang/mzdraw.js`.)

**The key.** `style.crossing_gap`, in points: `--set style.crossing_gap=3`, the replay request `"set": ["style.crossing_gap=3"]`, a field of the page under "Your own values" (built from the schema like every number). Range 0 to 10; `0` is off and is the default of every preset (`mzlab`, `acs-1996`, `slides`), so no drawing moves. When on it must be at least twice the line width (IUPAC ST-3.1): a smaller non-zero value is refused with `error.draw2.styleValue` and nothing changes; so is a later `line_width` that would make the gap too small. Like every number of the schema it is written to a settings file (`0` when off), so the settings files and their goldens (`prefs`, `settings`, `text-panel`) gain one key; drawings and their SVG do not move.

**What is drawn.** Where two bonds that share no atom cross (a proper crossing of the segments between their atoms), the bond with the higher id (drawn later) is the front one; the other is cut by `crossing_gap` on each side of the crossing point, measured along the rear bond. Every line of the rear bond is cut: both lines of a double bond, the three of a triple bond, the dashes, the ticks of a hash. The canvas, the SVG and every export that paints use the same display list, so they agree. The selection and hover halo of a bond is never cut (it is painted before the bond's own cuts are set, with `raw_line`; test `the_halo_of_a_selected_or_hovered_bond_is_never_cut`). Three bonds through one point: each is cut by the ones with a higher id. Bonds that share an atom, or one that only ends on another, are not a crossing.

**One crossing function.** `geom::crossing(a, b)` gives the parameters of a proper crossing; `geom::segments_cross` is the test the pathway check used (moved from `pathcheck.rs` with no change of behaviour: the goldens are byte-identical). The queue rows of arch-std-13 and arch-std-02 say arch-std-02 reuses it for its crossing findings.

**CLI route.** Nothing new is needed beyond the setting: `mzlab-cli mol draw` replays a request with `"set": ["style.crossing_gap=3"]` to the same bytes as the page. No edit operation is new (a setting is not in the undo history), so the property test "apply then undo" has nothing to add.

**Tests.** `crates/mzdraw/src/geom.rs` (unit: parameters, touching, parallel, collinear); `crates/mzdraw/tests/crossing_gap.rs` (bounds and refusals, file round trip, two crossing singles, a single over a double and the other way round, three bonds at one point, no cut at a shared atom or at a touch, default equals gap 0, replay equals editor); golden `tests/data/log/crossing-gap.json` (new area; parity wasm == native); e2e steps by mouse and keyboard, by touch and by pen with screenshots at deviceScaleFactor 2.

**Not built.**
- The front bond is always the one with the higher id; no choice by depth or by wedges.
- No atom is moved to remove a crossing.
- The solid wedge (a filled triangle) and the arrowhead of a dative bond are not cut when they are the rear bond; their lines (hash, dashes, shaft) are.
- Bonds are tested by the segment between their atoms (the axis), not by their drawn lines: the cut is centred where the axes cross, so a double or triple front bond crossed at a small angle has its outer lines cross the rear bond outside the gap.
- The clearance is `crossing_gap` along the rear bond, so across the front bond it is `crossing_gap` x sin(angle between the bonds): a very oblique crossing shows less gap than the setting (a crossing at 30 degrees shows half of it).
- Curves, arrows and other objects are not cut.
