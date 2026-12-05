# Control + click opens the context menu on a Mac (mac-ctrl-click-menu)

A fix made ahead of a report, from the Safari / WebKit bug hunt. On a Mac the secondary click is also Control with a click of the main button. The browser sends it as a press of the main button with Control held, and then the menu event of the system (`contextmenu`). The page cancelled that event and forwarded nothing, so the module saw an ordinary Control + click: the tool acted and no menu opened. A mouse with one button, or a trackpad with the secondary click turned off, had no way to the menu but the keyboard.

## What is built
- A sixth pointer phase, `ASK_MENU` (5): "the system asks for its context menu at the pointer". The page forwards its `contextmenu` event of the canvas as that phase and still cancels it; it decides nothing.
- `Editor::menu_asked` (Rust) answers it in one case only: the main button of the mouse is pressed, has not moved, and Control was held at the press. The press is dropped with nothing committed, the selection is put back as it was before the press (a click of the secondary button leaves the selection alone) and the flag `MENU` is returned, the same flag as for the secondary button. The release that follows finds no press and uses no tool.
- Every other case returns 0, because it already asks for the menu by itself and must not ask twice: a press of the secondary button (the event comes at the press on a Mac and on Linux, after the release on Windows), a finger or a pen held still, the barrel button of a pen, the Menu key and Shift+F10. A press without Control stays a press. Control + drag stays a drag.

## CLI route
The phase is an event like the others of `events` in a request of the replay (`["pointer", 5, id, x, y, kind, mods, t]`), so the sequence of a Mac is replayed natively with no browser: two cases in `tests/data/log/context-menu.json` (with Control: the flag of the menu, the selection unchanged; without: nothing).

## Proof
- Unit test `control_with_the_main_button_is_the_secondary_click_when_the_system_asks_for_its_menu` (`crates/mzdraw/tests/context.rs`): the menu once per press, no tool at the release, the selection as before, and the cases that are not answered (no Control, a drag, the secondary button, a finger, a pen, no press).
- Golden parity wasm == native on the two new cases.
- e2e (Chromium), a step of its own: the sequence of a Mac with the mouse and two tools, then without Control, with a finger, with a pen and from the keyboard (Shift+F10). Chromium on Linux sends no menu event for Control + click, so the step sends that one event itself between the real press and the real release.

## Not built / not checked
- Not run in Safari on a Mac (no such machine in the chain); the order of the events there (press, menu event, release) is the documented one and the same in WebKit, Chromium and Firefox on macOS. Firefox on macOS reports the press as the secondary button, which was already handled.
- No visible change: no screenshot.
