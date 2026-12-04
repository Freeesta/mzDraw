# wheel-sideways: a scroll sideways moves the view sideways

A wheel event that only went sideways (two fingers across a trackpad, a tilting wheel, Shift and the wheel where the browser turns
it sideways) once zoomed out; the slice wheel-zoom-by-delta made it change nothing (`Editor::wheel_event`: no vertical movement,
no zoom). The owner of the project decided what it should do: it is a move of the view sideways. This slice is built on
`wheel_event` and leaves it as it is: every event with a part up and down zooms exactly as that slice says.

- **`crates/mzdraw/src/page.rs`**: `Editor::wheel_scroll(px, py, delta, side, mode)` is the wheel event with both its parts. A
  `delta` that zooms is `wheel_event` and nothing more (the view does not slide while it zooms). With a `delta` of 0,
  `Editor::wheel_side(side, mode)` moves the view sideways by as far as the fingers went (`Editor::pan`), what is further right
  coming into view when `side` is above 0, as any page scrolls; it never zooms. The unit rule is that of the zoom: a notch of
  `WHEEL_NOTCH` in the `mode` of the event (3 lines, 1 page) is the pixels of a notch in pixels. A `side` of nothing, or a number
  that is not finite, changes nothing and asks for no repaint.
- **Bridge**: `wheel(x, y, delta, mode, side)`.
- **The page**: forwards `deltaX` of the event too, as it is; it decides nothing (rule 2).
- **CLI route** (rule 15): the step `wheel` of the request field `view` takes a fourth number that may be left out,
  `{"wheel":[x,y,delta,side]}` (pixels); the three-number form means what it meant. A number too many is `error.draw2.request`.
  The row of `view` in the schema says it.
- **A wanted change of an old assertion**: the e2e step "view from the module" asserted that a sideways swipe leaves the view
  where it is. That is the behaviour this slice replaces by the owner's decision, so the step now asserts the new rule: the swipe
  moves both atoms sideways by its distance at the same zoom, nothing is left where they were, and the swipe back brings the
  view back. Nothing else is loosened: the unit tests and the golden case of wheel-zoom-by-delta for an event with no vertical
  movement and no part sideways stand as they were.
- **Tests**: `a_scroll_sideways_moves_the_view_sideways_and_never_zooms` (pixels, lines, pages, small events adding up, there and
  back, an event that goes both ways is the zoom alone, numbers that are none, the drawing not touched); golden
  `tests/data/log/view.json`: four cases added (one event, a swipe of twenty small events, there and back, an event that goes both
  ways; each proved by where a click lands) and one refused; e2e in Chromium as said above, in the step that also holds the
  keyboard, the finger and the pen.
- No visible control changed, so there is no screenshot.
