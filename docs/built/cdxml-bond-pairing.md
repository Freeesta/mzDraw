# CDXML read: the display of a bond comes back on that bond (QA, CLI bug hunt)

**The bug.** `cdxml.rs` kept the colour, the display (`Dash`, `Hash`, `Bold`) and the side of the second line (`DoublePosition`) of every bond line of a CDXML or CDX file in file order, and put them on the bonds of the drawing by position. The reader of the record (`mzlab-mol`) sorts the bonds by their atoms, so the two orders agree only when the file lists its bonds that way. A drawing of mzDraw whose bonds were not drawn in the order of their atoms (a ring closed last, a bond drawn before the chain it joins) came back from its own CDXML with the dash, the bold line or the colour on another bond; a side on what had become a single bond made the whole file refused (`error.draw2.bond` from a file the program wrote itself). The loss manifest (`loss:cdxml`) said nothing, since the file does hold them.

Seen from the CLI: `{"log":[...four atoms, the bond 3-4 first, then 1-2 and 2-3, {"op":"bond.set","id":5,"k":"dash"}],"out":"cdxml"}`, then `{"import":<that text>}` gave the dash on the bond 1-2.

**The fix.** `cdxml::from_tree` pairs each bond of the drawing with the bond line that joins the same two atoms (the atoms of the drawing are in file order), and takes the colour, the display and the side from that line. The side is turned if the reader turned the bond. The pairing is used when the reader kept every bond line and no two lines join the same atoms; otherwise nothing is paired and the import note `draw2.import.bondDisplay` says so, as before.

**Tests.** `crates/mzdraw/tests/cdxml.rs` (`the_display_and_the_colour_of_a_bond_come_back_on_that_bond_whatever_the_order_of_the_bonds`: dash, bold, colour and side, each on a chain whose bonds are out of order; it failed before the fix). Golden parity wasm == native: a new case in `tests/data/log/bond-display.json` (a CDXML with its bond lines out of order).

**Goldens re-blessed** (`MZDRAW_BLESS=1 cargo test -p mzdraw --test replay`):
- `tests/data/log/bond-display.json`: the new case only.
- `tests/data/log/cdx.json`, case "a CDX file with fragments, a nickname, wedges, an arrow, a plus and captions": the bold line of the fixture `tests/data/foreign.cdxml` (`<b B="3" E="9" Display="Bold"/>`) is now on that bond in every output; the recorded outputs had it on the bond 5-6, which is this bug.

No change of the page, of the operations or of the written CDXML.

Not built: the same pairing for a file in which the reader refuses a bond (none is known to exist: a bad bond refuses the whole file).
