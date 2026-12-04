# Moved keys are shown where a key is shown (the follow-up of arch-std-06), built

(`crates/mzdraw/src/shortcuts.rs` `Shortcuts::moved`, `Shortcuts::relabel`; `context.rs` (three lines where the menu is assembled); `hotkeys.rs` `help_json_with`; the bridge call `hotkeys()`. No file of the page changed.)

**The context menus.** Every item of a context menu that shows a key (the elements, the charges, the label, the bond orders and wedges, "Grow" with its substituents, rings and chains, "Repeat", Duplicate, Derive TP ...) now shows the key as the settings leave it. `Editor::context_menu_at` hands the items it assembled to `Shortcuts::relabel`: the `key` of an item is read as a chord; when it is the default chord of a command of the table (`shortcuts::COMMANDS`) and the map changed the chords of that command, the item shows the first chord that reaches the command now, or no key when the command has none.

- One place for every menu: the menus of an atom, a bond, the selection, an object and the canvas, and their sub-menus. The items made from the table of hover keys (`hotkeys::menu_cmds`, `key_text`) need no change of their own.
- Without a map nothing is rewritten: the menus are byte for byte what they were (the recorded menus of `tests/data/log/context-menu.json` did not move). With a map, an item the map does not touch stays as written.
- What is no key of the map stays as written: `Del`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` (clipboard events and interface keys).
- A command with more than one chord shows the first: its default chords that are left, then the chords the map gives it (the order of `Shortcuts::chords`).
- The page writes `aria-keyshortcuts` from the same text, so it follows.

**The help.** `hotkeys::help_json_with(&Shortcuts)` (the bridge call `hotkeys()` uses the settings of the editor): each row of the hover-key help also says `"keys"`, the chords that reach its command now (`["Alt+O"]` without a map, the moved chords with one, empty when the command has no key). `help_json()` is the same list for the default keys. The other fields of a row are unchanged.

**The help table of the page** ("Drawing with the keyboard"; added after the first PR of this slice, when `web/mzdraw.js` was free). A row whose command the map changed carries `"moved"`, the text to draw in place of the default key: its chords with a comma between them, the empty text when it has none; a row the map does not touch has no such field. The page draws that text when it is given and its default key otherwise (one line of `hotkeyHelp`; it decides nothing), and draws the table again after a change of the settings (a field of the Preferences, a settings file). Without a map the table is what it was.

**CLI route (rule 15).** A request with `set` `shortcuts.*` and `out: context:<x>,<y>` gives the menu with the moved keys, the same bytes natively and in the `.wasm`.

**Changed goldens.** None moved. Added to `tests/data/log/shortcuts.json`: two menus with moved keys (`contexts`).

**Tests.** `crates/mzdraw/tests/shortcuts.rs`, one more: the menu of an atom without a map; a map that touches no key of the menu leaves it byte for byte; a key moved, a key taken away, a second chord given; what is no key of the map unchanged, and nothing but the keys changed; the rows of the help with their chords, the other fields equal to the table's. Golden: the two menus, wasm == native in `tests/parity.mjs`. e2e: three steps (the help table: a key moved by keyboard, a second chord by mouse, a key taken away after a finger's tap, the rows the map does not touch unchanged, the defaults back; the menu of an atom with the mouse and with the Menu key: the moved key shown, a command without a key showing none, the shown chord being the one that works, the defaults back; tablet: the menu of a pen's barrel button and of a held finger). Screenshots at deviceScaleFactor 2: `docs/shots/shortcuts-shown-menu.png`, `shortcuts-shown-menu-touch.png`, `shortcuts-shown-help.png` (written by the e2e steps).

**Not built.**
- The tooltips of the buttons that name a key (the title texts of the page) are fixed texts and name the default key.
- A command with several chords shows one of them in a menu, not all.
