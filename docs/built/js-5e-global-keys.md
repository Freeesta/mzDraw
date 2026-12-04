# The keys forwarded from anywhere on the page are a view of the shortcut table (js-5e, follow-up of js-5d)

js-5d left one constant of its own: `page::GLOBAL_KEYS` (the backslash), the key the page forwards to the module from a palette button or a handle, not only from the canvas. Since arch-std-06 the shortcuts are one command table with a key map in the settings (`shortcuts.rs`); a key map that moved the command `palettes.hide` to another chord did not move this key, and the page still tested "no Ctrl, no Alt" itself.

## What is built
- **`page::GLOBAL_COMMANDS`** (`["palettes.hide"]`) replaces `GLOBAL_KEYS`: the commands of `shortcuts::COMMANDS` whose keys are forwarded from anywhere on the page that is no text entry.
- **`Editor::global_chords()`**: the chords that reach those commands now, as `Shortcuts::chords` gives them (the default chords the map has not given away, then the chords the map gives).
- **`Editor::global_key(key, mods)`**: whether a key pressed outside the canvas is one of them, read through `Shortcuts::resolve` like every key: a chord the map gives the command is forwarded, a chord the map took away is not, and with the shortcuts of one key off a chord of one key is not. A sign says its own Shift (the backslash arrives with or without it).
- **`page/1`** is the page document of an editor now (`Editor::page_json`): `global_keys` are the chords as texts (`Backslash`, `Ctrl+Alt+H`), following the settings.
- **Bridge**: `global_key(key, mods)`; `page()` answers for the editor. One row in `docs/built/page-only.md`.
- **The page** (`web/mzdraw.js`): the document-level key handler asks `global_key` and forwards; the list of keys and the test of Ctrl, Meta and Alt are gone from the script.
- **CLI route**: `"out":"page"` with `--set shortcuts.map.<chord>=palettes.hide` shows the keys that follow. Golden `tests/data/log/page.json`: re-blessed (`global_keys` is `["Backslash"]`, the chord as the table names it, where it was the character) and one case added (a key map that gives the command `Ctrl+Alt+H` and takes the backslash away). The schema row of `out` `page` reworded (golden and docs table re-blessed for that row).
- Tests: `crates/mzdraw/tests/page.rs` (the global commands are commands of the table; the default; a moved chord is forwarded and does what the command does; a chord taken away is not; one-key shortcuts off). e2e (Chromium): the step of the input rules now also moves the command by a key map: the new chord hides and shows the palettes from a button, the backslash does nothing, the default brings it back.
- No new operation, no visible change.

## Not built
- Only `palettes.hide` is global. Whether other commands should act from a palette button (undo, redo) is a product question, not decided here.
- The handler still leaves a text entry its keys by the kind of element (`INPUT`, `TEXTAREA`, `SELECT`, editable content): that is where the page knows it is a text entry.
