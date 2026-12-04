# A field under a finger does not enlarge the page on an iPhone (ios-no-focus-zoom)

A fix made ahead of a report, from the Safari / WebKit bug hunt. Safari on an iPhone enlarges the whole page when a field whose text is smaller than 16 px takes the focus, and does not go back when the field is left: the palettes and the canvas stay enlarged and cut until the reader pinches the page back. Every field of the page had text of 12 to 14 px (the fields of the palettes inherit the 14 px of the page, a text area has 12 px, the lists the size of the browser).

## What is built
- One CSS rule: `@media (pointer: coarse) { input, select, textarea { font-size: 16px !important; } }`. Where the main pointer is a finger (a phone, a tablet) every field has text of 16 px, the size from which Safari leaves the page alone. With a mouse nothing changes. `!important` because the font of a field is set through its palette by several rules (`font: inherit`, the 12 px of a text area) and one rule has to hold for all of them, the fields made later by the page included.
- The hidden field that takes the typed text of a text on the canvas is a field like the others and is covered too (it takes the focus when a text is edited).
- The viewport is not touched: the reader can still pinch the page (no `maximum-scale`, no `user-scalable=no`).
- No script and no Rust changed; nothing is decided anywhere new.

## Proof
- e2e (Chromium), a step of its own: with a mouse every field keeps its size (14 px in the Style palette); with a finger as the main pointer every field of the page has 16 px or more, at 1280 x 800 and on a phone of 390 x 844; a field is reached by a tap, by the keyboard (Tab) and by a pen and has 16 px each time; no row with a field is wider than its palette and the page is not wider than the window.
- Screenshots at deviceScaleFactor 2 (Style palette, finger as the main pointer): `docs/screenshots/ios-no-focus-zoom.png` (after) and `-before.png`.

## Not built / not checked
- Not run on an iPhone: no engine of the chain enlarges the page at a focus, so the step holds the cause (the size of the text), not the enlargement itself. To be confirmed on a real iPhone.
- No CLI route: a layout rule of the page, with no function of the editor behind it.
