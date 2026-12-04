# Hover keys on layouts with another digit row (arch-cd-03b)

Closes the limit named in `hover-keys.md` and `sprout.md`: the digit row of a keyboard is not the digit row of a US keyboard everywhere, and the hover keys `1 2 3`, `Shift+3` to `Shift+8` and `=` must follow the key the person means.

## What is built
- **One rule in Rust, `shortcuts::key_name(key, code, mods)`**: it takes what the layout typed (`key`) and the physical key (`code`, as `KeyboardEvent.code`) and returns the key and the modifiers that `Editor::key` reads. The page no longer decides anything: it sends `e.key`, `e.code` and the modifier bits (`ed.key(key, code, mods, t)`); a text field sends no code and keeps the typed character.
- **The layout is learned, not guessed**: a digit key pressed alone that types a symbol or a letter (`&`, `é`) shows a digit row of symbols; one that types its digit shows the other. The editor keeps that one flag (`Editor::layout_key`, default false). Only on a layout of symbols is a digit typed with Shift the plain digit; before any plain press shows it, a typed digit with Shift stays the Shift+digit ring key (a driver that sends `6` with Shift for `Shift+6` keeps working).
- **The rule**, for the digit keys `Digit0`-`Digit9` (the rest is unchanged):
  - With Alt: the physical digit (Alt types a symbol on some layouts).
  - With Shift: a typed digit stays that digit and the Shift is dropped, on a layout of symbols (AZERTY types `1` with Shift on the key of `&`); a typed sign of the key table (`=` with Shift+0 on Italian and German layouts) is kept; anything else becomes the physical digit with Shift (US: `Shift+6` types `^` and is the ring of six).
  - Alone: a typed digit or sign is kept; anything else (`&`, `é`, `"` on AZERTY) becomes the physical digit.
  - A letter key with Alt is the physical letter (as before); with Ctrl or Command the typed key is kept.
- **Effect**: on AZERTY the keys at the place of `1 2 3` set the bond order over a bond, and the digit typed with Shift does the same; on Italian and German layouts `Shift+0` (typed `=`) is the carbonyl key; the US layout and the Mac Alt keys behave as before.
- **CLI route**: no new operation. The replay request field `keys` takes an optional `code`; the same `key_name` runs before `Editor::key_over`, so an agent can send a key as a layout types it. Goldens: two cases added to `tests/data/log/hover-keys.json` (parity wasm == native); nothing else re-blessed.
- **Tests**: unit tests of `key_name` (AZERTY, US, Mac Alt, Italian `=`, Ctrl, field), the two golden cases, and an e2e step with keyboard events that carry a typed key and a physical code (mouse over a bond and an atom; the page is the same on a pen that hovers).

## Not built
- The ring keys `Shift+3` to `Shift+8` are not reachable on a layout that types a digit with Shift (AZERTY): that key press is the plain digit. They can be moved to another chord with the key map of the settings (`arch-std-06`).
- Touch has no hover, so the hover keys do nothing on a finger (unchanged).
- The tooltips of buttons still name the default keys.
