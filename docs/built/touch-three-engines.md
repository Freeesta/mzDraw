# The finger gestures that were once broken, in the three engines (touch-three-engines)

Why: the touch and pen check found three bugs (`touch-pinch-reland.md`, `menu-beside-finger.md`, `view-follows-rotation.md`) and could prove their fixes in Chromium only: `tests/e2e.mjs` drives fingers through Chromium's own protocol, which Firefox and WebKit do not have. `tests/browsers.mjs` (`browsers-smoke.md`) already runs the page in the three engines; it now also runs these three gestures there, so that the iPad's engine holds them too.

## What is built (tests only: no file of `web/` or of the crates changes)
Three steps added to `tests/browsers.mjs`, run once per engine (Chromium, Firefox, WebKit):

| step | what it holds |
|---|---|
| two fingers, one lifts, the other moves on alone, a second lands again | the document is the same bytes and a finger with the eraser still takes the atom under the same pixel: the view did not jump |
| a phone held upright (412x839), a finger held 700 ms on an atom | the menu is open, beside the finger and never over its point, inside the window, also with the group Grow unfolded; `Add =O` adds the oxygen |
| a phone turned from its side upright and back (863x360, 360x863) | a ring at the right of the page is wholly in view after each turn (read from the display list), at the same zoom, the document the same bytes |

How a finger is made: Playwright's `touchscreen` taps with one finger and has no hold and no second finger outside Chromium. The helper `finger` dispatches on the canvas the pointer event the engine would give (type touch, its own id, position, buttons); the page reads exactly those fields and decides nothing, so the Rust module receives the same calls as from a real finger. The first tap of each step is Playwright's own.

## Not built
- The events of the helper are made in the page, not by the engine's touch input: what an engine itself does around a touch (its own click after a lift, its long-press callout, its scrolling) is not exercised. The destructive half of `menu-beside-finger.md` (the browser's click landing on the item under the finger) is therefore held by the place of the menu, not by a click; `tests/e2e.mjs` holds it with real touch points in Chromium.
- A real iPad or Android tablet: still not measured (`touch-pen.md`).
- The pen in the three engines.
