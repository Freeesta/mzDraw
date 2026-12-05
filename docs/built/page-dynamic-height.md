# The heights of the page follow the height in view on a phone (page-dynamic-height)

A finding of the touch and pen check of the page, decided by the coordinator.

## Before
The stylesheet cut the context menu, the lists of the tool groups and the open side palettes to a share of `100vh`. On a phone `100vh` is the height of the page with the browser's own bar hidden; while the bar is in view the page is shorter than that by the height of the bar. A menu or a list as tall as its cut then ended under the bar: its last items could not be scrolled into view.

The canvas and the palettes themselves were not concerned: the module's layout places them with the size of the window in view (`innerWidth`, `innerHeight`), and the page lays out again on every `resize`, which the bar's coming and going raises.

## What is built
- `web/mzdraw.css`: every declaration in `vh` (six: the stage's first height, the cut of the side palettes twice, of the lists twice, of the context menu) is followed by the same declaration in `dvh`, the height in view now. A browser that does not know `dvh` keeps the line before it. Stylesheet only: no script and no Rust changes.
- Test `every_height_of_the_stylesheet_in_vh_is_followed_by_the_same_in_dvh` (`crates/mzdraw/tests/page.rs`): scans the stylesheet, so that a height added later in `vh` alone fails.
- e2e (Chromium, a phone of 412x839 with a finger), one step: the rules of the stage, the menu, the lists and the side palettes say `dvh` in the stylesheet the browser read; the stage ends inside the window; the menu a finger opens on an atom, with its longest group unfolded, ends inside the window.

## Not built
- **Not shown on a real phone**: the emulation of Chromium has no browser bar, so there `dvh` and `vh` are the same number. The tests hold that the page asks for the height in view; that the last items are reachable under a real bar is by the meaning of the unit, not by a measurement.
- `env(safe-area-inset-*)`: the page does not ask to be laid under the notch or the home bar (no `viewport-fit=cover` in its viewport), so the browser already keeps it inside the safe area and the insets are 0. Nothing to add until the page asks for the whole screen.
- No CLI route and no golden parity case: a stylesheet change, nothing of the drawing or of the command log moves.
- No screenshot: in the emulation the page looks the same before and after.
