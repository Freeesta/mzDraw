# Two fingers: a finger that lands again does not make the view jump (touch-pinch-reland)

A bug found by the touch and pen check of the page (Chromium, tablet and phone emulation).

## The bug
Two fingers pan and zoom the view (`touch-pen.md`). When one of them lifts, the view gesture stays on until the last finger lifts (the finger left over never starts to draw). While it moved on alone its position was not kept: `editor_touch.rs` returned before it stored where the finger was. A second finger that landed again then formed a pair with the place the first finger had when the other lifted, and the first move of the pair panned and zoomed the view by the whole way the lone finger had gone. On a tablet this is the common "lift one finger, put it back" of a long pan: the drawing leapt away, often off the page and down to the smallest zoom.

## What is built
- `Editor::touch` (`crates/mzdraw/src/editor_touch.rs`): the lone finger of a view gesture moves nothing, as before, and its position is stored. A second finger that lands goes on from where both fingers are.
- Unit test `a_finger_that_lands_again_takes_the_view_gesture_up_without_a_jump` (`crates/mzdraw/tests/touch.rs`): the view is the same after the lone finger wanders and after the second finger lands; the pair then pans by exactly what the fingers move; nothing is edited.
- Golden parity, wasm == native: one new case in `tests/data/log/view.json` (the CLI route: the `events` of a replay request are the pointer events of the page): after the gesture a finger with the eraser at 240,200 still takes the second atom. Only this case was added by the bless command; no recorded output moved.
- e2e (Chromium, tablet page with touch), one step: the same gesture with real touch points, then a finger with the eraser takes the atom that is still under the same pixel; undo by the keyboard.

## Not built
- No screenshot: nothing of the page's look changes.
- The same check in WebKit: the engine could not be installed where this was built (see the PR).
