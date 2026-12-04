# A moved global key is read by the layout rule from a palette button too (fix), built

(`crates/mzdraw/src/page.rs` `Editor::global_key_typed`; the bridge call `global_key(key, code, mods)`; `web/mzdraw.js`, the document-level key handler: two arguments.)

**The fault.** A key pressed on the canvas reaches the module as the typed key and the physical key, and one rule in Rust (`shortcuts::key_name`, `Editor::layout_key`) says which key it stands for. A key pressed on a palette button or a handle (the keys of the global commands, `js-5e-global-keys.md`) reached the module as the typed key alone. A chord the key map gives the command `palettes.hide` therefore worked on the canvas and not from a button on the presses where the layout types something else than the chord's key:

- Alt and a letter where Alt changes the character typed (Option+H on a Mac types a dot above): `Alt+H` hid the palettes from the canvas and did nothing from a button.
- A digit on a layout whose digit row types symbols (AZERTY: the key of `9` types `ç`, and `9` with Shift): the chord `9` hid the palettes from the canvas and did nothing from a button.

**The fix.** `Editor::global_key_typed(key, code, mods)` reads the press with `Editor::layout_key` and asks `Editor::global_key` with the result. The bridge call `global_key` takes the physical key and uses it; the page sends `e.key`, `e.code` and the modifier bits to `global_key` and to `key`, as the canvas handler does. The page still decides nothing.

- The default key (the backslash) and a press that carries no physical key are read as before.
- `Editor::global_key(key, mods)` is unchanged: it answers for a key already named.

**CLI route (rule 15).** No new operation and no new output: a key with its physical code already goes through the request field `keys` (`code`), and the chords of the global commands are `global_keys` of `out: page`. No golden moved.

**Tests.** `crates/mzdraw/tests/page.rs` `a_moved_global_key_is_forwarded_as_the_layout_types_it` (Alt and a letter typed as another character, the AZERTY key of 9 alone and with Shift, a letter key that types the same character refused, a press without a physical key, the default key; the press does what the command does; the page sends the physical key to both calls). e2e, in the step of the input rules: from a palette button, the chord `Alt+H` typed as a dot above and the chord `9` typed as `ç` and as `9` with Shift hide and show the palettes; the same letter from a letter key does nothing; the defaults come back. No visible change of the page (no screenshot).

**Not built.**
- A sign typed with AltGr (the backslash on German, French and Spanish keyboards under Windows) arrives with Ctrl and Alt and is not the plain sign: unchanged here, on the canvas and from a button alike.
