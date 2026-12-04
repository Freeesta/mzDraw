# The turn keys on a Mac (mac-option-brackets)

A bug fix. `Alt+[` and `Alt+]` turn the selection by 15 degrees (`drag-free-editing.md`). On macOS, Option with a bracket key types a curly quote (`Option+[` a left double quote, `Option+]` a right single quote, with Shift the closing ones), so the typed key the page sent was never `[` or `]` and the two keys did nothing in Safari and in every other browser on a Mac.

## What is built
- **The rule, in Rust, `shortcuts::key_name`**: with Alt held (and no Ctrl or Command) the physical keys `BracketLeft` and `BracketRight` are `[` and `]`, as the letter keys and the digit keys already are their physical key with Alt. A bracket or a brace the layout did type is kept as typed. Without Alt nothing changes: the step field and the proposal still read the typed `[` and `]`, and Ctrl with Alt (AltGr) keeps the typed key.
- **The page is unchanged**: it already sends the typed key, the physical code and the modifiers of every key of the canvas (`ed.key(key, code, mods, t)`).
- **Side effect, wanted**: on a layout that has another character on those two keys (Italian `è` and `+`), Alt with the key at that place turns the selection too.
- **CLI route**: no new operation. The replay field `keys` already takes `code`; the turn is the operation `rotate` of the log, as before.

## Proof
- Unit test of `key_name` (`the_bracket_keys_with_alt_are_the_physical_keys`): the curly quotes with Alt, with Shift, a typed bracket kept, no Alt, Ctrl with Alt.
- `crates/mzdraw/tests/nudge.rs` (`option_and_a_bracket_key_on_a_mac_turn_the_selection`): the keys as a Mac types them leave the same document and the same `rotate` operations as the US keys; without Alt they change nothing. It fails without the rule.
- Golden, added to `tests/data/log/hover-keys.json` (parity wasm == native): one case, select all then the three key presses with their codes. Nothing else re-blessed.
- e2e (Chromium, keyboard): a step that presses the US keys, then sends the key events as macOS reports them and compares the positions and the announcement, with Shift and without Option.

## Not built
- A key event of a text field carries no code (the step field): there the typed character decides, as before.
- The tooltips and the help still write `Alt`; they do not say `Option` on a Mac.
