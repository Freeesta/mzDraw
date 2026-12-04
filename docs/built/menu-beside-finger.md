# The context menu never opens under the finger (menu-beside-finger)

A bug found by the touch and pen check of the page (Chromium, phone emulation).

## The bug
A finger held still on an atom opens its menu when it lifts (`context-menu.md`, `speed-05-touch-hot-menu.md`). The page put the menu right of the point, else left of it, "beside the point, not under it". On a phone held upright neither side holds the menu (412 px of page, a menu of about 250 px, a finger in the middle), and the old rule then laid it over the point. The lift that opened the menu is followed by the browser's click at the same place: the click pressed the item that had just appeared under the finger. With the finger in the middle of a 412x839 page that item was **Delete**: holding a finger on an atom to see its menu deleted the atom. At 320x568 the menu closed at once instead.

## What is built
- **The rule is Rust** (`context::place`, exported as `context_place`): `(left, top, max height)` for a menu of a given size opened at a point of a window. Right of the point where it fits, else left; below where it fits, else above (or as high as the window allows), as before. New: where no side holds it, the menu goes below or above the point, whichever holds it whole; where neither does, it is cut to the larger of the two rooms and scrolls inside (the menu already scrolled when it was taller than the window). It is never over the point. With less than 88 px above and below (two rows a finger can press) it is not cut and stands as low as it fits, as before.
- **The page** (`web/context.js`, `place`) measures the menu uncut and the window, asks the module and sets `left`, `top` and the cut height; it decides nothing. It is asked again when a group unfolds.
- **CLI route**: the replay output `context-place:<x>,<y>,<off>,<w>,<h>,<win w>,<win h>` answers `[left, top, max height]`. Golden parity wasm == native: six new cases in the `contexts` of `tests/data/log/context-menu.json` (a wide window on each side; a phone with a tall and a short menu, the finger high and low). Only these were added by the bless command; no recorded output moved. `crates/mzdraw/tests/replay.rs` and `tests/parity.mjs` learnt the shape of the new answer (an array of three numbers); the checks of the other answers are unchanged.
- Unit test `the_menu_stands_beside_the_point_and_never_over_it` (`crates/mzdraw/tests/context.rs`): the expected places, then every point (a grid of 7 px) of five windows with four menu sizes and both distances (mouse 6 px, finger 12 px): the menu is inside the window and the point is not in it; numbers that are not finite poison nothing.
- e2e (Chromium), one step at 412x839, 320x568 and 863x360 with a finger: the menu opens beside the point, the lift presses nothing (two atoms still, the atom selected, the menu open), Grow unfolds with the menu still clear of the point and inside the window, `Add =O` adds the oxygen, undo by the keyboard. Screenshot at deviceScaleFactor 2: `docs/shots/menu-beside-finger-phone.png`.
- `docs/built/page-only.md` gained the row of the new bridge call `context_place` (the test `every_call_of_the_bridge_is_classified` asks for it).

## Not built
- A tap outside the menu closes it and is also taken by the tool (with the bond tool it draws), with a finger as with the mouse: left as it is, noted for a decision.
- The menu still opens when the finger lifts, not while it is held.
- The same check in WebKit: the engine could not be installed where this was built (see the PR).
