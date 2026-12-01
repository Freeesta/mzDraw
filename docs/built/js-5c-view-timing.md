# The view factors, the refit and the delays of the page are decided in Rust (js-5c, rule 2)

Third slice of the rule-2 audit of `web/*.js` (after js-5a and js-5b). Before this slice the page decided: how far the buttons Zoom in and Zoom out zoom (1.25, 0.8) and about which point (the centre of the canvas), how far one notch of the wheel zooms and in which direction (1.1 or its inverse by the sign of the delta), that the view is fitted again after an import and after the restore of a kept drawing, and how long it waits before it keeps the drawing (1000 ms) and the settings (500 ms).

## What is built
- **`crates/mzdraw/src/page.rs`**: the constants `ZOOM_IN`, `ZOOM_OUT`, `WHEEL`, `AUTOSAVE_MS`, `SETTINGS_MS`, `VIEW_COMMANDS`; `Editor::view_command(name)` (Zoom in and Zoom out about the centre of the canvas the module knows, Fit to it; `None` for a name that is no view command), `Editor::wheel(x, y, delta)`, `Editor::fit_canvas()`, `page_json()` (`page/1`).
- **Bridge**: `view_command(name)` (flags, or -1), `wheel(x, y, delta)`, `page()`; `add` / `add_bytes` fit the view themselves and answer `flags` (what the page does next); `open_drawing` fits the view itself. Rows in `docs/built/page-only.md` (its guard test asks).
- **The page**: `run(c)` asks `view_command` (no list of view commands in the page); the wheel forwards its point and delta; the import and the restore no longer fit; the two timers ask `page()` for their delay. The numbers 1.25, 0.8, 1.1, 1000 and 500 and every call of `fit` and `zoom` are gone from `web/mzdraw.js` and `web/context.js` (the item Fit of the canvas menu is the same view command).
- **CLI route** (rule 15): the request field `view` takes two more steps, `{"wheel":[x,y,delta]}` and `{"command":[NAME]}` (`zoom-in`, `zoom-out`, `fit`, about the canvas of the field `canvas`), so a recorded page session replays natively with the module's own factors; the output `"out":"page"` answers `page/1`. Schema table: the row of `view` reworded and one row added to `out` (golden and docs table re-blessed: those two rows).
- **Golden**: `tests/data/log/view.json`: five cases added (the three commands, the wheel both ways; each proved by where a click lands) and a section `refused` (a command that is none, a wheel step with no delta: `error.draw2.request`). The four cases that were there are unchanged. New file `tests/data/log/page.json` (one case: `out` `page`).
- Tests: `crates/mzdraw/tests/page.rs` (the numbers are those the page had; a view command is the zoom about the centre and changes no drawing; the wheel; the scripts hold none of the numbers). e2e (Chromium): one step: the import is fitted by the module, then the mouse (Zoom in five times), the keyboard (Fit by Enter), the wheel (seven notches each way), a finger (Zoom in) and a pen (Fit), each proved by where the eraser finds an atom.
- No visible change of the page (no screenshot). No new operation (no new inverse): the view is not part of the drawing.

## Not built
- The bridge still has `zoom`, `pan` and `fit` (the request field `view` and the tests use them); the page calls none of them for a button.
- The pinch of two fingers and the pan by a drag were already the module's (`editor_touch.rs`); untouched.
- The fade timings of the theme and the placement of flyouts are borderline items of the audit, left as they are.
- 5d (input rules, the equality test of `web/theme.js`).
