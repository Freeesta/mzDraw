# The wheel zooms by how far it went (wheel-zoom-by-delta)

A bug fix. `Editor::wheel` zoomed by one whole notch (1.1) for every wheel event and read only the sign of the delta. A mouse wheel sends one event per notch, so that was right for it. A trackpad (every MacBook, in Safari and in the other browsers) sends dozens of small events for one swipe and goes on sending them while the swipe coasts: one swipe zoomed by dozens of notches and the drawing was gone or a dot. A sideways swipe arrives with a vertical delta of 0, which was read as "not below 0" and zoomed out, one notch per event.

## What is built
- **The rule, in Rust, `Editor::wheel_event(x, y, delta, mode)`** (`page.rs`): the zoom is `WHEEL` to the power of the part of a notch the event covers, at most one notch per event. A notch is 100 pixels, 3 lines or 1 page, by `WheelEvent.deltaMode` (`page::WHEEL_NOTCH`). So a wheel that sends 100 or more a notch zooms exactly as before (the same bits: the power of 1 and of -1 are exact), sixty events of 5 pixels are three notches, and an event with no vertical movement, or a delta that is no number, changes nothing and answers no flag. `Editor::wheel(x, y, delta)` is the same with the delta in pixels.
- **Bridge**: `wheel(x, y, delta, mode)`.
- **The page** forwards `e.deltaMode` with `e.deltaY`; it still decides nothing.
- **`m::pow`**: `libm::pow` behind the module of the maths that must give the same bits everywhere.
- **CLI route**: the step `{"wheel":[x,y,delta]}` of the request field `view` is unchanged in form (delta in pixels); a delta under 100 is now part of a notch and 0 is nothing. The row of `view` in the schema table says so.

## Proof
- `crates/mzdraw/tests/page.rs`: a whole notch both ways is what it was; no vertical movement changes nothing (this replaces the assertion that a delta of 0 zooms out, which recorded what the page used to do); sixty events of 5 pixels are three notches and the same distance back is the first view; an event of more than a notch is one notch; 3 lines and 1 page are a notch.
- Goldens (parity wasm == native), `tests/data/log/view.json`: two cases added (seventy events of 10 pixels put the atom where seven notches put it; seven events with a delta of 0 leave it where it was). `tests/data/log/edit-schema.json` re-blessed by the command for the reworded row of `view`. No other golden changed: the two wheel cases that were there replay to the same bytes.
- e2e (Chromium, the step "view from the module"): after the seven notches each way, seventy wheel events of 10 pixels are the same zoom, five sideways events change nothing, the swipe back is the first view, and seven events counted in lines (deltaMode 1) are seven notches.

## Not built
- A pinch on a trackpad: Safari sends its own gesture events for it (not forwarded; the browser magnifies the page), other browsers send wheel events with Ctrl, which zoom by the rule above.
- Panning with two fingers: a wheel event still only zooms.
