# A character typed with AltGr is the character, not the digit key (bug fix)

Found by the Firefox check of the page. On a layout that types characters with AltGr on the digit row (German: `²` `³` `{` `[` `]` `}` on the keys of `2 3 7 8 9 0`; French: `~ # { [ | \` ...; Italian: the euro sign on the key of `5`), the hover keys read such a press as the digit key.

## The fault
`shortcuts::key_name` turns a digit key that typed something other than a digit or a sign of the key table into the physical digit (the AZERTY rule of `arch-cd-03b`), unless Ctrl is held. A browser that reports AltGr as Ctrl and Alt together was therefore safe by accident; a browser that reports AltGr on its own was not. Firefox reports a character typed with AltGr without Ctrl and Alt, and so does every browser on Linux. There, AltGr+2 over a bond (typed `²`) made the bond double, AltGr+8 (typed `[`) was the digit `8` instead of the bracket that walks the hunks of a proposal, and a plain AltGr press on a digit key also set the "digit row of symbols" flag of `Editor::layout_key`, as if the layout were AZERTY.

## What is built
- **The page forwards one more modifier bit** (`mods` bit 64, `editor::ALTGR`): `getModifierState("AltGraph")` of a key event. It decides nothing.
- **The rule, in Rust** (`shortcuts::key_name`): with AltGr and a typed character that is no ASCII letter or digit, the key is that character, with AltGr, Ctrl and Alt removed (Shift kept), whatever the physical key. So every browser gives the same key: `[` typed with AltGr is the plain `[` (the hunk keys of a proposal, the sites of the step field, text), never a digit key. AltGr with an ASCII letter or digit, or with a named key, is read as if AltGr were not held (unchanged for every browser).
- `shortcuts::digit_row_symbols` learns nothing from a press with AltGr.
- It agrees with the rule for a browser that says only Ctrl and Alt (a sign of the key table typed on a key that is not its own is the plain sign): the AltGr bit is read first and gives the same plain character, for every character and not only the signs.
- **CLI route**: no new operation. The `mods` of a `keys` entry of a replay request takes the bit 64, and the same `key_name` runs.

## Tests
- Unit: `key_name_tests::a_character_typed_with_altgr_is_the_character_and_not_the_digit_key` (AltGr alone and with Ctrl+Alt; digit keys, a letter key, a bracket key with Shift, a field without code, a named key, the layout flag).
- Golden parity wasm == native: one case added to `tests/data/log/hover-keys.json` (it fails without the fix: the bond became double). Nothing else re-blessed.
- e2e (Chromium): one step added, keyboard events on the canvas that carry `modifierAltGraph`, the mouse over a bond.

## Not checked, not built
- No real keyboard with AltGr was pressed: the shape of the events (which modifiers each browser reports) is taken from the browsers' documented behaviour, and the tests build the events.
- On a Mac the same characters are typed with Option, which is Alt: Alt+digit stays the chain key of `hover-keys.md` (unchanged).
- A key outside the canvas (`Editor::global_key`) is not changed: no global command uses such a character.
