# Hydrolysis draws its two pieces apart (follow-up of tp-10), built

(`crates/mzdraw/src/tp/steps.rs` (`hydrolysis`, `View::leaving`, `APART`); test `crates/mzdraw/tests/tp_steps.rs`; golden case `tests/data/log/tp-steps.json` "hydrolysis of an ester bond".)

The named step `hydrolysis` of `tp:derive` cut the acyl bond and put the new O of the acid one bond length from the carbonyl C along the cut bond, which is where the O or N of the leaving piece stands: two atoms on one spot (`std.geom.atomClash`, found by the geometry checks of built/std-geom-collisions.md).

Now the patch of the step holds one more operation of `draw_edit/1`, a `move`: the atoms still joined to the leaving O or N once the bond is cut go `APART` = 2 bond lengths (the median bond length of the structure) further along the cut bond, so the acid and the alcohol or amine stand two bond lengths apart. Where the bond is in a ring (a lactone, a lactam) nothing leaves: no move, and the new O goes to the widest free angle of the carbonyl C with the old neighbour still counted. No op, request field or setting is new; the chemistry of the step (its delta, its sites) is unchanged, so `tests/data/fidelity/steps.json` does not move.

Golden that moved: the one hydrolysis case of `tp-steps.json` (the coordinates of the leaving piece, in every format of the case, and its `std`, now empty).

Test: an ester, an amide, an ester in a larger molecule, a lactone and a lactam give no `std.geom.atomClash` and no `std.geom.atomOnBond`, the right number of pieces and a clearance above 0; with `APART` set to 0 the test fails.

Not built: the move looks at nothing else of the drawing, so in a crowded molecule the leaving piece can land on another branch (the geometry checks say so); other named steps were not reviewed for the same fault beyond the golden cases, which have no clash.
