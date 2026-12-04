# wheel-sideways: a scroll sideways moves the view sideways

A wheel event that only went sideways (two fingers across a trackpad, a tilting wheel, Shift and the wheel where the browser turns
it sideways) zoomed out: the page forwarded `deltaY` alone, it was 0, and `Editor::wheel` zoomed out on anything that was not below
0. The owner of the project decided what it should do: it is a move of the view sideways.

- **`crates/mzdraw/src/page.rs`**: `Editor::wheel(px, py, delta, side, unit)`. A `delta` (up and down) that is not 0 zooms about the
  point as before: in below 0, out above 0, and nothing slides while it zooms. With a `delta` of 0, `side` moves the view sideways
  by that much (`Editor::pan`), what is further right coming into view when it is above 0, as any page scrolls; it never zooms.
  `unit` is the unit the event is told in: 0 pixels, 1 lines (`WHEEL_LINE` pixels each), 2 pages (the width of the canvas each).
  An event of nothing, or a number that is not finite, changes nothing and asks for no repaint.
- **Bridge**: `wheel(x, y, delta, side, unit)`.
- **The page**: forwards `deltaY`, `deltaX` and `deltaMode` of the event as they are; it decides nothing (rule 2).
- **CLI route** (rule 15): the step `wheel` of the request field `view` takes two more numbers that may be left out,
  `{"wheel":[x,y,delta,side,unit]}`; the three-number form means what it meant unless its `delta` is 0. A unit that is none and a
  number too many are `error.draw2.request`. The row of `view` in the schema says it.
- **A wanted change of an old test**: `crates/mzdraw/tests/page.rs` asserted "a delta of nothing zooms out, as the page did". That
  was the behaviour reported as wrong, so the assertion now says the new rule (an event of nothing changes nothing) and the test
  is renamed `the_wheel_zooms_in_when_pushed_away_and_out_when_pulled_about_the_pointer`. Nothing else is loosened: the zoom in,
  the zoom out and the refusal of a number that is none are asserted as before.
- **Tests**: `a_scroll_sideways_moves_the_view_sideways_and_never_zooms` (pixels, lines, pages, there and back, the drawing not
  touched); golden `tests/data/log/view.json`: four cases added (a scroll sideways in pixels and in lines, there and back, seven
  events of nothing; each proved by where a click lands) and two refused; e2e in Chromium: the step "view from the module" scrolls
  sideways and back between its wheel and its finger and pen parts and proves the atoms moved and the zoom did not change.
- No visible control changed, so there is no screenshot.
