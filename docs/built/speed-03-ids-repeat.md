# Lists of targets on `atom.set` / `bond.set`, and the repeat key (speed-03)

Third slice of the drawing-speed plan. Before: the editor refused a log with the list forms mzLab reads (`ids` on `atom.set`, `bonds` on `bond.set`) whole, with `error.draw2.opField` (`pin-bump-6.md`, `pin-bump-7.md` said so); and a key command had to be pressed again for every atom or bond.

## What is built
- **The list forms** (`ops.rs`, `Op::Each`; rows `atom.set` and `bond.set` of `schema.rs`):
  - `{"op":"atom.set","ids":[1,4],"el":"O"}`: the fields of `atom.set` on every atom of `ids`. The field is the one mzLab reads (`mzlab` true).
  - `{"op":"bond.set","bonds":[[1,2],[2,3]],"o":2}`: bonds named by their two atoms, either order, as mzLab names a bond (`mzlab` true).
  - `{"op":"bond.set","ids":[5,6],"o":2}`: this editor's own list of bond ids (`mzlab` false: the engine names bonds by their atoms). `ids` and `bonds` may stand together.
  - One target `id` or a list, never both; a list names at least one target and at most 10000 (`ops::MAX_TARGETS`): else `error.draw2.targets`. A list that is `null` is an absent field, as every null field is. An id named twice in a list is set twice: the result and the undo are those of naming it once. The first target that fails refuses the whole operation with the error of the single form (`error.draw2.noAtom`, `error.draw2.noBond`, `error.draw2.element`, `error.draw2.bond` ...); a pair of atoms with no bond is `error.draw2.noBond`. Nothing is half applied.
  - It expands to one single `atom.set` / `bond.set` per target (as `ring`, `chain` and `sprout` expand): the log of a session holds those, one list is one undo step, and the inverse is one set per target. The property test "apply then undo" has two arms for it (atoms; bonds by id and by pair).
  - In the schema table `id` is not marked required on these two rows (an agent that validates against the table must not reject a list operation); its text says "left out when a list is given". One of `id`, `ids`, `bonds` is needed all the same: the test of the table checks that no target at all is refused and that each list alone is read.
  - Diagnostics (`Op::culprit_field`, the `field` of a refused request): a malformed list is named (`ids`, `bonds`: an entry that is not an id, a pair that is not two ids), not a missing `id`; with no target at all the field named is `id`.
- **Both sides read the same operation, each with its own numbering** (`crates/mzdraw-wasm/tests/engine_edit.rs`, with the pinned engine; the engine counts atoms from 0, a document from 1, so the ids of the two patches differ by one): `ids` on `atom.set` and `bonds` on `bond.set` give the same elements and orders in the engine and here, a pair is a bond in either order on both sides, and both refuse an id with a list, an empty list, a pair that is no bond and an atom that is not there (each by its own key). The test that said "read by the engine only" is rewritten to this.
- **The repeat key `G`** (`hotkeys.rs`, `Editor::repeat_key`): the last command a hover key ran, or the last element a letter set on an atom (`Cmd::Element`), again:
  - on the atom or bond under the pointer;
  - else on every selected atom (or bond, for an order or a wedge) as **one undo step**: an element, a group or an order goes out as one `atom.set` / `bond.set` with `ids`; a wedge, a chain, a ring or a sprout as one operation per object in the same step. All or nothing: one object the command would lose something on refuses it for all, with the keyed note of that object; objects it changes nothing on are left out;
  - else on the focused atom or the bond just walked.
  - `G` picks no tool and acts with any tool. With nothing to repeat: `error.draw2.repeatNone`; with nothing to act on: `error.draw2.repeatTarget`. A finger has no hover: its route is "tap with the select tool, then `G`".
  - The memory of the last command is the editor's, not the document's: it is not saved and New does not forget it.
- **CLI route**: the list forms in a replay request; the key through the replay field `keys` (`{"key":"g","hover":{"atom":5}}`, and `{"key":"a","mods":2}` to select all). Golden file `tests/data/log/ids.json` (7 cases, 8 refused; parity wasm == native). `edit-schema.json` and the table of `docs/mzdraw.md` are re-blessed: three fields added, `id` no longer required and its text changed on the two rows.
- **Velocity**: the short agent patch of caffeine uses the lists (13 to 9 operations; the explicit patch is 18). No page path, baseline row or threshold changed.
- e2e (Chromium): three steps (mouse, keyboard alone, touch and pen). Screenshot at deviceScaleFactor 2: `docs/shots/repeat-key.png`.

## Not built
- Lists on other operations (`atom.data`, `colour` has its own lists already), a list of mixed atoms and bonds, the single form `a`,`b` of mzLab's `bond.set`.
- The log of a session does not keep the list form: it holds the single operations (as for the other shorthands), so a log written by the page is as long as before; the lists shorten what an agent writes.
- No new page path in `velocity/1` for the repeat key: on the fixed tasks it replaces a key by a key (the count is the same); its gain is the selection, which no task has.
- The repeat key does not repeat tool clicks, pointer drawing, charges set by `+` / `-` on the focus, or the commands of the context menu; a rebinding of `G` is possible since `arch-std-06-shortcut-settings.md`.
- `docs/built/pin-bump-6.md` and `pin-bump-7.md` still say the editor does not read the lists: they tell the state at their pins; this note is the current one.
