# A press beside the open menu only closes it (menu-outside-tap)

A finding of the touch and pen check of the page, decided by the coordinator: a tap outside the menu puts the menu away and nothing else.

## Before
A press on the canvas while the context menu was open closed the menu (the page did that) and was also taken by the tool: with the bond tool, the tap meant to put the menu away drew a bond. With a finger the menu is the main route to many commands (`speed-05-touch-hot-menu.md`), so every menu that was opened and not used left a bond to undo. The mouse did the same.

## What is built
- **The rule is Rust** (`Editor::menu_press` in `crates/mzdraw/src/editor_touch.rs`, asked first by `pointer_event`): while a menu is open (`Editor::context_open`), a press on the canvas closes it and is kept from the tool, with its moves and its release (no preview, no drawing, no long press, one pointer: kind and id). The press after it is the tool's. A press with the secondary or the middle button, and the barrel button of a pen, are not held back: they ask for the menu of the new point, or pan, as before. The secondary click of a Mac (Control with the main button, then the system's question, phase 5 of `secondary-click-mac`) goes through the same way: the press closes the menu and the question asks for the menu of the new point.
- **The page** (`web/context.js`): its listener that closes the menu on a press elsewhere leaves a press on the canvas to the module; `sync` (already called after every event) takes the menu away when the module has closed it. No decision in JS.
- **CLI route**: a new event of the request field `events`, `["menu", x, y, kind]`: the page opening the menu at a point (`Editor::context_menu_at`), which is what the page does when an event answers the flag MENU. With it a replay holds the whole gesture. The schema row of `events` says so.
- Unit test `a_press_on_the_canvas_while_the_menu_is_open_only_closes_it` (`crates/mzdraw/tests/context.rs`): a finger, a pen and the mouse; press, drag and release draw nothing and leave no undo step, the next press draws; a long hold asks for no menu; the secondary button and the barrel button go through; Control with the main button and the system's question open the menu of the new point, once, and draw nothing; with no menu open nothing changes.
- Golden parity wasm == native, cases ADDED by the bless command: one in the `contexts` of `tests/data/log/context-menu.json` (a finger held on an atom, the menu, a tap beside it: flags 9 and 8, nothing drawn) and two in `tests/data/log/view.json` (the eraser: the click that closes the menu erases nothing, the click after it erases). Re-blessed because the text of the schema row `events` gained the new event: that one row of `tests/data/log/edit-schema.json` and the same row of "Edit language" in `docs/mzdraw.md`. No other recorded output moved.
- e2e (Chromium), one step: a finger (menu by a hold), a pen (menu by the barrel button) and the mouse (menu by the secondary button): the press beside the menu closes it and draws nothing, the next press draws; the secondary button beside an open menu opens the menu of the new point; undo by the keyboard.
- **One existing e2e step changed, on purpose**: "context menu, touch and pen: a long press opens it..." held the old behaviour in one line ("a press elsewhere closes it and still draws": one atom more after the tap). It now holds the new one: the tap that closes the menu leaves the document the same bytes, and the tap after it adds the atom. Nothing else of that step changed; no check was removed.
- `docs/built/context-menu.md` ("A press outside ... close it too") stays true; that the press is no longer the tool's is said here.

## Not built
- No screenshot: nothing of the page's look changes.
- A press on a palette or a panel while the menu is open closes the menu and is also that button's press, as before (only the canvas holds the press back).
