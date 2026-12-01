# Setting an enhanced-stereo group on the page (arch-std-12, the popover), built

(`crates/mzdraw/src/context.rs` `stereo_group_items` / `run_choice`, `outline.rs` `Focus::group`, the bridge `state().focus.group`, `web/mzdraw.js` `focusText`, the texts. The queue row arch-std-12 named the popover as left after `docs/built/enhanced-stereo-groups.md`.)

**Where.** The popover is the menu of the canvas (`Editor::context_menu`: right-click, a long press of a finger, the Menu key or Shift+F10 on the atom with the keyboard focus), which Rust builds and the page only paints. The menu of a stereocentre has a group **Stereo group**; so has the menu of a selection that holds at least one stereocentre. No new surface, no new JavaScript logic.

**What it holds.** `Absolute (abs)`; each `and` group the drawing has by its number (`And 1 (and1)`, the six lowest) and `New and group (andN)` with the next free number; the same for `or`; `No group`. The item that every centre the menu is about has now is ticked (none when they differ).

**What an item does.** Exactly the operation `{"op":"stereo.group","atoms":[...],"g":"and1"}` (`"none"` for No group) on the centres among the atoms the menu is about (the atom, or the selected atoms that are centres; the other selected atoms are left alone), as one undo step, with its rules (the numbers compacted at the end of the patch). The live line says it (`draw2.say.stereoGroup`, `draw2.say.stereoGroupNone`). The group the centres have already changes nothing and adds no step. So the CLI route is the operation itself; the menu JSON is the request output `context:<x>,<y>`.

**Only on a stereocentre.** The group is in the menu only when a wedge starts at one of the atoms and the record calls the atom a defined tetrahedral centre (`Document::stereocentres`): an atom that is no centre has the menu it had (no golden of `context-menu.json` moved), and an id that is not in the menu does nothing (`context_run` runs offered items only).

**The outline says the group.** The focus line of an atom (`state().focus`, the sentence said when the keyboard focus lands on it) has `group`; the page adds the sentence `draw2.focus.atom.group` ("Stereo group and1.") after the first.

**Tests.** `crates/mzdraw/tests/stereo_popover.rs`: the items of a centre without and with a group, the ticks, the labels; no group in the menu of another atom or of a centre that lost its wedge; an item as `stereo.group` in the log, one step, said, undone to the identical document; an item that is not offered doing nothing; a selection setting every centre it holds and leaving the other atoms, no tick when the centres differ; the six lowest numbers and the next free one; the focus field. Golden `tests/data/log/stereo-popover.json` (section `contexts`: three menus), wasm == native in `tests/parity.mjs`. e2e: two steps (mouse and keyboard: right-click, the Menu key after walking the focus to the centre, arrows, Enter, the live line, the log, the focus line, undo; pen and touch on the tablet: with everything selected a pen held still opens the menu of the selection and sets the group of the centre alone, then a finger held still opens it again, sees the tick and takes the group away; the pen comes first because a finger that lands right after a pen is taken for a resting palm). Screenshots at deviceScaleFactor 2: `docs/shots/arch-std-12-stereo-menu.png`, `arch-std-12-stereo-menu-set.png`, `arch-std-12-stereo-menu-touch.png` (written by the e2e steps).

**Not built.**
- A field to type any group number (the menu offers the existing groups and one new one of each kind; the operation takes any number from 1 to 2000 from the CLI).
- A hover key for the group; a mark on the canvas for the centres of the same group while the menu is open.
- The labels of the menu are English texts written in Rust, as every label of this menu is.
- The style of the labels (`display.stereo_labels`) is its own slice (`docs/built/arch-std-12-stereo-labels.md`, another PR): the e2e steps here assert the group through the document and the SMILES, not through the picture, so they hold with either default.
