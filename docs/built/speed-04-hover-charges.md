# Charges by `+` and `-` over the atom under the pointer (speed-04)

Slice of the drawing-speed plan ("Not built" of `sprout.md`). Before: `+` and `-` changed the charge of the focused atom only; with the pointer over an atom they picked the charge tool, so a charge by the mouse was "pick the tool, click" (two actions and a toolbar trip, twice for a zwitterion).

## What is built
- **`+` / `-` over an atom** (`Editor::focus_key`, `hotkeys::Cmd::Charge`): the charge of the focused atom first, as before and with any tool; else of the atom under the pointer, one more or one less, one undo step, said with the new charge (`draw2.say.charge`). The order "focus, then pointer" is that of the letters of the elements.
- **Over the pointer's atom the keys act only with the select tool or the plain single-bond tool** (the tool the page starts with). With any other tool (a ring tool, a wedge tool, the charge tools themselves) they pick the charge tools, as they do over nothing: "pick the tool with the key, then click" is what it was.
- `+` typed with Shift (a layout where it is a shifted key) is the same key.
- The command goes through the same path as the hover keys, so **the repeat key `G`** does it again: on the atom under the pointer, or on every selected atom as one step.
- The charge by key no longer adds past what a charge can hold (the old code added 1 to an `i8` without a check): at the end of the range the key changes nothing and says so.
- No row in `hotkeys::TABLE` (the table test holds `+` and `-` as keys of the focus, unchanged): the help sentence `draw2.keys.set` says where they act.
- **CLI route**: no new operation (`atom.set chg`); the keys through the replay field `keys`. Golden file `tests/data/log/hover-charges.json` (3 cases; parity wasm == native).
- **Velocity** (a new row; nothing old touched): `glycine-zwitterion/keys-charges` 7 actions (the plain path is 13, the `keys` variant 9). The harness could not play the key `+` (its helper took it for the joiner of a chord): one line fixes that, no count or threshold changes.
- e2e (Chromium): two steps (mouse and keyboard; touch and pen). Screenshot at deviceScaleFactor 2: `docs/shots/hover-charges.png`.

## Not built
- A limit of the charge at what is chemically sensible (the context menu stops at 4; the keys and the operation go as far as the field holds).
- Radicals, isotopes and lone pairs by a key over the pointer's atom (`U` stays a key of the focus).
- Touch: no hover; a finger sets a charge with the charge tool or the menu of the atom, as before.
- (Built since, `arch-std-06-shortcut-settings.md`: rebinding.)
