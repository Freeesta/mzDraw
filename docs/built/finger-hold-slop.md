# A finger held in place may wander a little (finger-hold-slop)

A finding of the touch and pen check of the page, decided by the coordinator: the distance under which a press is "held in place" is wider for a finger and a pen than for a mouse.

## Before
A press became a drag after 4 px, whatever the pointer. A mouse is steady; a finger held "still" on glass is not: its contact patch rolls and the centre the system reports wanders by several pixels within the half second of a long press. So a finger held on an atom to open its menu (`context-menu.md`, `speed-05-touch-hot-menu.md`) was often read as a short drag: with the bond tool it drew a bond from the atom and no menu came. The probe: 5 px of wander during a hold of 700 ms drew a bond.

## What is built
- `Editor::slop(kind)` (`crates/mzdraw/src/editor.rs`, beside `reach`): 4 px for a mouse (as before), 10 px for a finger, 6 px for a pen. `pointer_move` reads it for the press in progress. The values: the systems themselves wait 8 dp (Android) and about 10 pt (iOS) before a touch is a move, and a finger already reaches 22 px here; a pen tip slips less than a finger and gets a value between the two. Nothing else changes: a press that goes further is the same drag as before, from the point where it began.
- No file of `web/` changed.
- Unit test `a_finger_that_wanders_a_little_is_held_in_place_and_one_that_goes_further_drags` (`crates/mzdraw/tests/touch.rs`), for a finger, a pen and the mouse: a hold that wanders one pixel less than the distance asks for the menu, selects the atom and draws nothing (the mouse: it is a click); a quick tap that wanders gives the same document as a still tap; one pixel past the distance a bond is being drawn and no menu is asked.
- **CLI route** (the `events` of a replay request are the pointer events of the page). Golden parity wasm == native, cases ADDED by the bless command: two in the `contexts` of `tests/data/log/context-menu.json` (a finger that wanders 8 px and a pen that wanders 5 px while held: the flag MENU, the atom selected) and two in `tests/data/log/view.json` (a finger with the bond tool: 8 px draws nothing, 12 px draws a bond). No recorded output moved.
- e2e (Chromium, tablet page), one step: a finger held on an atom that slides 7 px, and a pen that slips 5 px, open the menu of the atom and leave the document the same bytes; a finger that goes 40 px draws a bond and asks for no menu; undo by the keyboard.

## Not built
- No screenshot: nothing of the page's look changes.
- The values are not a setting, and were not measured on a real tablet (`touch-pen.md`): they are the systems' own distances.
- The secondary and middle buttons of the mouse keep their own 4 px (`AUX_SLOP`).
- Seen while testing, left as it is: after a menu a finger opened, the browser gives the keyboard focus back to the canvas, so Escape closes the menu and is also the canvas key that picks the select tool.
