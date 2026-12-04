# The catalog words every menu item; tooltips name the moved keys, built

(`crates/mzdraw/tests/menu_catalog.rs`; `context.rs` (the words of the choices named after the document); `shortcuts.rs` `Shortcuts::retitle`; the request output `tooltip` of `replay.rs`; the bridge call `tooltip()`; `web/palettes.js` `tip`, `retitle`; `web/mzdraw.js` `hotkeyHelp`; `web/lang/mzdraw.js`.)

**The catalog test.** `tests/context.rs` held only the family `hot.*`. `tests/menu_catalog.rs` opens every menu the page can open (an atom, a bond, an arrow, a text, a selection, the canvas, a stereocentre, a bond of a molecule, an empty document; each with the derive menus off and on) and checks that every item, groups and sub-menus included, has its line `draw2.ctx.<id>` in `web/lang/mzdraw.js` and that the line is the label the module gives, so a menu asked for through a request (which has no catalog) and the menu of the page say the same. A guard in the test lists the ids the scenes must reach, so a scene that stops opening a menu fails.

- Made on the spot and worded by the module only: the chemical symbols of the element list, the adducts and the numbered stereo groups (`and1`, `or2`, "New and group (and1)"). The test says so, and that the catalog holds no line for them.
- Missing lines found and added: `atom.stg` (Stereo group), `atom.stg.abs`, `atom.stg.none`.
- The module worded some items with the id of the document ("bdash", "l", "delta+mass") and "Charge -" with a hyphen while the catalog says "Charge −": the module now words them as the catalog does (`kind_word`, `pos_word`, `mode_word`). A menu asked for through a request shows these words; the page was already showing the catalog's.

**Tooltips.** The title and the name (`aria-label`) of a tool button that names a key, as "Select and move (V)", now say the key as the settings leave it. `Shortcuts::retitle` reads each part in parentheses as a chord; one that is the default chord of a command the settings changed becomes the chords that reach it now (a comma between them), or is left out with its space when the command has no key. Anything else in parentheses stays, and without a map the text is untouched. The page (`tip`, `retitle`) asks the module for each tooltip and writes them again whenever the help table is drawn again (after every change of the settings).

**CLI route (rule 15).** The request output `tooltip` with `args` `{"text"}` gives the same text natively and in the `.wasm` (`tests/data/log/tooltips.json`, section `contexts`).

**Changed goldens.** The menus of an atom that carry "Charge −" now: `context-menu.json`, `shortcuts.json`, `stereo-popover.json` (the label of `atom.chg.minus`, nothing else); `edit-schema.json` (one new row for the output `tooltip` and the output list of `out`). Added: `tooltips.json`.

**Tests.** `menu_catalog.rs` (one); `shortcuts.rs` `a_tooltip_names_the_key_as_the_settings_leave_it`; four golden cases, wasm == native in `tests/parity.mjs`. e2e: one step (a key moved by keyboard, a second chord by mouse, a key taken away after a finger's tap, the defaults back). No screenshot: no change of the picture of the page without a changed setting.

**Not built.**
- Tooltips whose key is not in parentheses (written in a sentence) are not rewritten.
- A command with several chords is named with all of them in a tooltip and with the first in a menu.
