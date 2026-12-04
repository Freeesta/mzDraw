# Ring keys: rings by a key, fused on a bond, and ring systems by the keyboard alone (speed-02)

Slice of the drawing-speed plan. Before: a ring needed the ring tool (a toolbar trip per ring size), the hover keys had rings on an atom only (`Shift+3` to `Shift+8`, a spiro or pendant ring), and no ring at all could be drawn without a pointer.

## What is built (all through the existing op `ring`; no new operation)
- **Over a bond** (`hotkeys::TABLE`, `Cmd::Fuse`): `Shift+3` to `Shift+8` fuse a ring of that size on the bond under the pointer (the bond is one side of it); `R` fuses a ring of six, `Shift+R` a benzene ring (alternating double bonds, `arom`). One undo step each, said in the live line. Refused with `error.draw2.hotValence` when an end of the bond has no valence left.
- **Over an atom** (`Cmd::Six`): `R` adds a ring of six that shares the atom (as `Shift+6` does), `Shift+R` a benzene ring that shares it.
- **Any tool**: `R` and `Shift+digit` pick no tool, so they act with a ring tool, a wedge tool or the eraser active, and the tool stays.
- **By the keyboard alone** (`Editor::place_ring`, `focus_far_side`):
  - with no pointer over the drawing and no focus, `R` / `Shift+R` place a ring of six: at the origin on an empty canvas, else below what is drawn; the focus goes to the far side of the ring, with a bond of it as the bond walked;
  - with a bond just walked, `R` / `Shift+R` fuse the ring on that bond and the focus moves to the far side of the new ring, so the same key again adds the next ring in a line: `Shift+R` three times is anthracene;
  - with a focus that came from nowhere (Home, a click), the ring shares the focused atom. `Shift+digit` on a focus keeps sharing the atom whatever was walked, as before.
- **The repeat key** `G` does a ring key again (a fused ring is a command of bonds).
- **CLI route**: the keys through the replay field `keys`; they emit `ring`, whose log is `atom.add` + `bond.add`. Golden file `tests/data/log/ring-keys.json` (6 cases; parity wasm == native).
- **Velocity** (new rows, nothing old touched): `benzene/keyboard` 2 actions and `anthracene/keyboard` 4 (focus, then `Shift+R`): before, neither could be drawn by the keyboard alone.
- e2e (Chromium): three steps (mouse, keyboard alone, touch and pen). Screenshot at deviceScaleFactor 2: `docs/shots/ring-keys.png`.
- The table test gets arms for the two new commands (a fused ring is `Shift` + its size or `R`; `R` on an atom is the ring of six there); no existing assertion changed.

## Not built
- By the keyboard alone only rings of six are placed and fused (`R`, `Shift+R`); a ring of another size is fused by the keyboard only through the pointer route (`Shift+digit` on a focus shares the atom). An angular fusion by keys needs the arrow keys to walk to the bond first.
- An undo takes the focus with the ring it was on: the next `R` then places a ring of its own (golden case 2 says so) instead of fusing.
- A ring placed by the keyboard goes below the drawing, not under the pointer: the editor does not keep the place of a pointer that is over nothing.
- No mouse path of `velocity/1` placed a ring by the key `R` (gonane by `R` and hover was tried and not finished: the place of a keyboard-placed ring on the screen is not known to the path file). (Built since, `speed-07-velocity-ring-keys.md`: paths that place the first ring with the ring tool and fuse the others with the keys.)
- Touch: no hover, so no fused ring by a key on a finger (the keys place a ring instead); (Built since, `speed-05-touch-hot-menu.md`: the menu a finger or a pen opens has the ring items.)
- (Built since, `arch-std-06-shortcut-settings.md`: the keys can be moved.) `R` then a digit (the wording of the old keyboard map) is not built: the sizes are `Shift+digit`.
