# The Style palette does not scroll sideways (style-palette-no-sideways-scroll)

A bug fix, found in the Safari / WebKit bug hunt. In "Your own values" of the Style palette three lists (Hydrogens on carbon, the numbering of a pathway, the diff lens) were wider than the room their row has: a list in a flex row keeps the width of its longest word. The palette was then wider inside than outside and scrolled sideways. Two things followed:
- every browser: a list brought into view (by Tab, by a tap) pulled the palette sideways and cut the names of the rows on the left (`docs/screenshots/style-palette-no-sideways-scroll-before.png`);
- WebKit (WebKitGTK 2.52, the engine of Safari): the scroll bar of that sideways scroll lies over the bottom edge of the palette, so with the palette scrolled to its end the last row (Save settings, Open settings) did not take a click on its lower half.

## What is built
- One CSS rule, `.pal.side .field select { min-width: 0; contain: paint; }`: a list in a row of a side palette may be narrower than its longest word (the closed list shortens what it shows; the open list has every word in full). `contain: paint` is for WebKit, which counts the words of a shortened list as content that sticks out of it and still scrolled the palette sideways by that much (11 pixels) with `min-width` alone. No script and no Rust changed; nothing is decided anywhere new.

## Proof
- e2e (Chromium), a step of its own: with "Your own values" open by mouse, by keyboard (Enter on the summary), by a finger and by a pen, no side palette is wider inside than outside, and the widest list brought into view leaves the palette where it was and ends inside it. Before the rule the Style palette was 30 pixels wider inside than outside at 1280 x 800.
- Screenshots at deviceScaleFactor 2: `docs/screenshots/style-palette-no-sideways-scroll.png` (after) and `-before.png`.
- In WebKitGTK 2.52 through its WebDriver (not in CI: the chain has no WebKit): with the palette scrolled to its end, a real mouse click in the middle of Save settings reaches the button, and the palette is as wide inside as outside (258 and 258; before 292 and 258, and the click reached the palette).

## Not built
- The other palettes had no row wider than themselves; the step holds them to it as well.
- No CLI route: a layout rule of the page, with no function of the editor behind it.
