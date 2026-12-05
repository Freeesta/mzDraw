# A sign typed with AltGr is the plain sign (fix), built

(`crates/mzdraw/src/shortcuts.rs` `key_name`, `own_key`. No file of the page changed. Built on `global-keys-layout.md`, which gives the keys pressed on a palette button the same layout rule.)

**The fault.** German, French and Spanish keyboards type the backslash with AltGr (AltGr and the key right of `0`; AltGr+8; AltGr and the key left of `1`). Windows reports AltGr to a page as Ctrl with Alt, and the layout rule kept every press with Ctrl as typed: the backslash arrived as `Ctrl+Alt+Backslash`, a chord of no command. The default key of `palettes.hide` (hide every palette, show them again) did nothing on those keyboards, on the canvas and from a palette button.

**The fix.** One more line of the one rule (`shortcuts::key_name`): a press with Ctrl and Alt whose typed key is a sign of the key table (`+ - = , . \`) on a physical key that is not the sign's own key was typed with AltGr; it is the plain sign and the two modifiers are dropped (Shift stays: a sign says its own). The own keys (`own_key`) are those that type the sign without AltGr on a US layout: `Backslash`, `Equal` (for `=` and `+`), `Minus`, `Comma`, `Period` and their numpad keys. On those, Ctrl with Alt stays a chord, so `Ctrl+Alt+Backslash` can still be given to a command by the key map.

- What follows the press is unchanged: the key map and the switch of the one-key shortcuts read the plain sign (`Backslash` taken away from the command, or the one-key shortcuts off: nothing happens).
- Unchanged: a character that is no sign of the table (`@`, `[`), a press that carries no physical key (a text field, the step field: their own AltGr rules stand), Ctrl alone, a letter with Ctrl and Alt.

**CLI route (rule 15).** No new operation: the request field `keys` takes the typed key, the `code` and the `mods`, and the same rule runs. Golden: one case added to `tests/data/log/hover-keys.json` (`=` typed with Ctrl and Alt on another key is a carbonyl over an atom; on its own key it is a chord and adds nothing), by `MZDRAW_BLESS=1 cargo test -p mzdraw --test replay`; nothing else moved.

**Tests.** Unit tests of `key_name` (`a_sign_typed_with_altgr_is_the_plain_sign`: the backslash on four physical keys, `=`, `+` with Shift, the own keys, what is no sign, no physical key, Ctrl alone); `crates/mzdraw/tests/page.rs` `the_backslash_typed_with_altgr_hides_the_palettes_on_the_canvas_and_from_a_button` (both places, the chord on the own key, the key map, the switch); the golden case, wasm == native in `tests/parity.mjs`; e2e, in the step of the input rules: the backslash with Ctrl and Alt on the key right of `0` from a palette button hides the palettes, on the key of `8` on the canvas shows them, on the key of the backslash itself does nothing. No visible change of the page (no screenshot).

**Not built.**
- A Mac types the backslash of those keyboards with Option and Shift (no Ctrl): on a digit key that press is still read as the physical digit with Alt.
- A layout that types a sign with AltGr on the sign's own US key cannot be told from the chord and stays a chord.
