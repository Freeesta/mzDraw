# The sprout point on a tie: outside the ring (sprout-tie-outside), built

(`crates/mzdraw/src/build.rs` `sprout_angle`, `same_ring`. Found at pin bump 7, when the placement of the engine of mzLab was compared with the editor's.)

**What changed.** A new bond from an atom goes to the middle of its widest free angle. When two or three free angles are equally wide (three bonds at 120 degrees), the editor took the first one counted from 0 degrees; on a ring atom that carries a substituent that could be the angle INSIDE the ring, and the new atom landed on the centre of the ring. Now, of free angles that are equally wide, one that lies between two bonds of one ring gives way to one that does not: the new atom goes outside the ring.

- "Equally wide" is within 0.001 radian (about 0.06 degrees, the noise of places kept to four decimals).
- "Inside a ring": the two neighbours the angle lies between are joined by a path of bonds that does not pass through the atom. So a substituent whose branch comes back to the same ring system (a bridge) is a ring bond, and the angles next to it count as inside: at a bridgehead every angle is inside and the plain rule holds. Asked only on a tie, linear in the bonds; with no tie nothing is computed and nothing changes.
- With no such difference (a branch point of a chain: no angle is in a ring; an atom shared by two rings: every angle is) the first widest angle is taken, as before.
- Everything that sprouts uses the one function: the operation `sprout` without `x`, `y`, the sprout keys, a click on an atom with a bond tool, the chain and the preview of the pointer. The log is unchanged in shape (a sprout is written as the `atom.add` with its place and the `bond.add`), so an old log replays to the same bytes: only a NEW sprout on such an atom lands elsewhere.

**Goldens moved.** None: no recorded case sprouted from a substituted ring atom without a place. Three cases appended to `tests/data/log/sprout.json` (an oxygen and a default carbon from the ring carbon of methylcyclohexane, outside the ring; a branch point of a chain, the first widest angle as before).

**Tests.** `crates/mzdraw/tests/sprout_tie.rs`: five substituted ring atoms (a six ring, an aromatic ring, a five ring, the substituent written last, a hetero substituent): the new atom one bond length away and far from the centre of the ring, one undo step, undo and redo exact; a branch point without a ring and an atom shared by two rings unchanged and the same every time; a ring atom with two bonds outside as before. Golden: the three cases above, wasm == native in `tests/parity.mjs`. e2e: one step (Alt+O with the mouse over the atom, with a pen hovering over it, a finger tap with the bond tool; the place of the command, one undo step each). Screenshot at deviceScaleFactor 2: `docs/shots/sprout-tie-outside.png` (written by the e2e step).

**The engine of mzLab.** On methylcyclohexane the new place is the one the engine of mzLab chooses at the commit of pin bump 7 (measured there: the engine `(0, 1)`, the editor before this change the centre of the ring). That is one case, not a rule: the two sides still order equal angles differently (a branch point of a chain differs), and an atom with no bond differs (30 degrees here, east there). The engine test of pin bump 7 (`crates/mzdraw-wasm/tests/engine_edit.rs`) said that the two sides differ on methylcyclohexane: with this change they agree there, so that case moved from its list of differences to its list of equal places (a wanted change of that test, made after merging `main`, which holds it). `docs/built/pin-bump-7.md` describes the state at that pin and is left as written.

**Not built.**
- One rule for both sides on every tie and on a bare atom.
- A preference among angles that are all inside rings (an atom shared by two rings), or by the size of the ring.
