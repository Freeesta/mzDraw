# A key that is off is shown nowhere (fix of arch-std-06 with its follow-ups), built

(`crates/mzdraw/src/shortcuts.rs` `Shortcuts::live`, `moved`, `relabel`, `retitle`; `context.rs` (the call of `relabel`); `page.rs` `Editor::global_chords`. No file of the page changed.)

**The fault.** With "Single-key shortcuts" off (`shortcuts.single_keys=false`, WCAG 2.2 SC 2.1.4) a shortcut of one key (a letter, a digit or a sign, with or without Shift: no Ctrl, no Alt) does nothing in the drawing. The places that show a key did not follow: the context menus still showed `W`, `2`, `+`, `G`, `Shift+6` (and named them in `aria-keyshortcuts`), the help table still drew them, the tooltips and the names of the buttons still said "Select and move (V)", and `global_keys` of `out: page` still listed the backslash that `global_key` refuses. Only a key the map had moved was shown as it is.

**The fix.** One view, `Shortcuts::live(command)`: the chords that reach a command now and act, which is `chords` less the shortcuts of one key while they are off. The places that show a key read it:

- **The context menus** (`Shortcuts::relabel`): an item shows the first chord that acts, or no key. With the switch off the orders, the wedges, the charges, the label, the ring keys, "Repeat" and the element letters show none; `Alt+O`, `Ctrl+Z`, `Ctrl+D` stay; a command that also has a chord with Ctrl or Alt shows that one. `Del`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` are no keys of the table and stay as written. The page writes `aria-keyshortcuts` from the same text, so it follows.
- **The letter of an element** stays shown in the menu of the atom that has the keyboard focus: there the letter is the text typed into that atom and stays on with the switch off (`Shortcuts::resolve`).
- **The help table** (`hotkeys::help_json_with`): a row of one key has empty `keys` and the empty `moved`, so the page draws no key; a row with Alt is as it was.
- **The tooltips** (`Shortcuts::retitle`): the part in parentheses of a key of one key is left out with its space, as for a command without a key.
- **`global_keys`** of `out: page` (`Editor::global_chords`): the chords `Editor::global_key` answers for.

With the switch on and no map nothing is rewritten: every menu, the help and the tooltips are byte for byte what they were.

Unchanged on purpose: the fields of the Keys part (`get shortcuts.keys.<id>`) and the list `out: shortcuts` keep the chords as they are set (`Shortcuts::chords`), with `single_keys` beside them: the switch does not unset a key.

**CLI route (rule 15).** A request with `set` `shortcuts.single_keys=false` and `out: context:<x>,<y>` or `out: tooltip` gives the menu or the text without the keys that are off, the same bytes natively and in the `.wasm`.

**Changed goldens.** None moved. Added: two menus to `tests/data/log/shortcuts.json` (`contexts`: an atom and a bond with the switch off), two tooltips to `tests/data/log/tooltips.json`.

**Tests.** `crates/mzdraw/tests/shortcuts.rs` `a_key_that_is_off_is_shown_nowhere` (the menus of an atom, a bond and the canvas; nothing but the keys changed; the keys no longer shown do nothing; the focused atom keeps its element letters and the letter shown is typed; a command with a second chord with Ctrl shows that one; the tooltips; the help rows; `global_keys`; the fields and the list unchanged; on again, byte for byte as before). Four golden cases, wasm == native in `tests/parity.mjs`. e2e: one step (the switch off by keyboard; the tooltips, the names of the buttons and the help table; the menu of an atom with the mouse and with the Menu key, `aria-keyshortcuts`; the key no longer shown does nothing; the switch on again by a finger's tap; the keys back as they were). Screenshot at deviceScaleFactor 2: `docs/shots/keys-off-shown-menu.png` (written by the e2e step).

**Not built.**
- The sentences of the keyboard help that name keys in running text (`draw2.keys.*`) are not rewritten, with the switch off or with a map.
- The letter of an element is shown in the menu of the focused atom only; the menu of another atom opened with the pointer while a focus is elsewhere shows none (the letter would be typed into the focused atom, not into that one).
