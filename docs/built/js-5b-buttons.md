# What the command palettes hold, and which buttons are pressed or disabled, is decided in Rust (js-5b, rule 2)

Second slice of the rule-2 audit of `web/*.js` (after js-5a). Before this slice the page decided: what the file, history, edit and view palettes hold and in which order (`SPEC` in `web/palettes.js`), which buttons open a list of their own and their icons (`OPENERS`), what the list of Arrange holds (`ARRANGE` and two typed entries), the columns of the Palettes menu and the action each tick runs, which buttons carry a pressed state (a command with a colon, or one of six names) and when (the tool, "move here"), and when undo, redo, cut, copy, duplicate and paste are disabled.

## What is built
- **`crates/mzdraw/src/buttons.rs`**: `PALETTES` (the five palettes in the order the page builds them; `tools` is the general palette, whose places are `tool_groups`), `OPENERS`, `ARRANGE`, `MENU`, `GATED`, `toggles()` (the buttons that stay pressed while in use: every tool of the tools palette, found with `Tool::parse`, and `move-here`), `Editor::pressed_buttons()`, `Editor::disabled_buttons()`, `Editor::buttons_json()` (`buttons/1`).
- **Bridge**: `buttons()` (one row in `docs/built/page-only.md`, as its guard test asks).
- **The page**: `web/palettes.js` builds the palettes, the openers, the list of Arrange and the Palettes menu from `buttons()`; `web/mzdraw.js` paints `pressed` and `disabled` after every change. `SPEC`, `OPENERS`, `ARRANGE`, the two lists of the menu, the test "a colon or one of six names" and the six enable rules are gone.
- **Dead code removed** from `web/palettes.js`: the palettes of commands still carried the code of the old tool palettes (a head that shows and runs the kind last used, `keep`, `owns`, `fields`, `more`, `grid`); no palette used it since the general tools palette. The head of a palette of commands keeps `aria-pressed="false"` as before.
- **One change a reader of the DOM can see**: a command of Arrange (`align:*`, `distribute:*`, `core:align`) had `aria-pressed="false"` only because its name has a colon; it is a command, not a switch, and carries no pressed state now. Nothing visible changes (no screenshot).
- **CLI route** (rule 15): the output `"out":"buttons"` answers `buttons/1`; one row added to the `out` section of the schema table (golden and docs table re-blessed: that row only). Golden file `tests/data/log/buttons.json` (4 cases: empty, a ring drawn, the ring undone, the key of the eraser; parity wasm == native).
- Tests: `crates/mzdraw/tests/buttons.rs` (the lists are those the page had; the toggles are the tools and `move-here`, not the commands of a group or of Arrange; pressed and disabled follow the editor; the scripts hold no table of their own). e2e (Chromium): one step: the palettes of the page hold what the module lists in its order; every button agrees with the module at the start, after the mouse (a tool, a ring), the keyboard (select all, copy, undo), a finger (the eraser) and a pen ("move here").
- No new operation (no new inverse).

## Not built
- The tick of the Palettes menu is still disabled by the page from two flags the module gives (`can_turn`, `can_collapse`) matched to the action by name.
- 5c (view and timing constants) and 5d (input rules, the equality test of `web/theme.js`).
- The borderline items of the audit stay as they are.
