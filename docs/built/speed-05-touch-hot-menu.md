# The hover-key commands in the menu of an atom and of a bond: the route of a finger and a pen (speed-05)

Slice of the drawing-speed plan ("Not built" of `hover-keys.md`, `sprout.md`, `speed-02-ring-keys.md`: "a long press that opens the hover keys"). A finger has no hover and no key; a pen often has no keyboard beside it. What they have is the menu: a finger or a pen held still on an atom or a bond opens it (`context-menu.md`). The commands of the hover keys are now items of that menu.

## What is built
- **One command set** (`hotkeys::menu_cmds`, `Editor::hot_menu`, `hot_menu_run`): the menu items are the commands of `hotkeys::Cmd`, run through the same `hot_check` and `hot_run` as the keys, so an item and its key give the same operation, the same log, the same undo step, the same line said and the same refusals.
- **Menu of an atom**, after the charges: a group **Add** with `Add C`, `N`, `O`, `S`, `F`, `Cl`, `Br` (a substituent: `sprout`), `Add =O`, `Ring of six here`, `Benzene ring here`, `Chain of 2 / 3 / 4 bonds`; then **Repeat the last key command**. Ids `hot.sprout.<El>`, `hot.sprout.O2`, `hot.six`, `hot.sixBenzene`, `hot.chain.<n>`, `hot.repeat`.
- **Menu of a bond**, before Delete: the group **Add** with `Fuse a benzene ring` and `Fuse a ring of 6 / 5 / 3 / 4 / 7 / 8` (`hot.fuseBenzene`, `hot.fuse.<n>`); then **Repeat**.
- Each item shows the key that does the same (`Alt+O`, `=`, `Shift+R`, `Alt+3`, `G`), read from `hotkeys::TABLE`, and is **enabled only when the key would act** (an atom with no valence left for the bond or the ring: disabled). `Repeat` is enabled when the last key command is one for this kind of object and would act on it.
- The menu opens as before: the secondary button, a finger or a pen held still, the barrel button of a pen, the Menu key or Shift+F10 on the focused atom. Nothing of the page changed: it paints the items the module answers (`web/context.js` shows the module's own text for an id it has no catalog text for).
- **CLI route**: the replay outputs `context:<x>,<y>` (the menu of a point) and the request `context` of the context-menu golden cases; the commands themselves are the operations of the keys. Golden files re-blessed for the new items: `tests/data/log/context-menu.json` and `stereo-popover.json` (the menus of atoms and bonds they record gained the group and Repeat; nothing else moved).
- Tests: `crates/mzdraw/tests/context.rs` (the items, their keys and order; an item gives the same document and log as its key; Repeat; disabled where the key would refuse; the bond menu). e2e (Chromium): one step (a finger held on an atom, Add, =O; Repeat from another atom; a disabled item; a pen held on a bond, Fuse a benzene ring; the Menu key and the keyboard). The existing step "context menu, mouse" pins the ids of the bond menu: the new ids are added to that list. Screenshot at deviceScaleFactor 2: `docs/shots/hot-menu-touch.png`.

## Not built
- The texts of the new items are the module's English texts; the page catalog has no entry for them yet (it has none for most menu items).
- Groups (Me, Et, CF3, OH) are not in Add: "Label or abbreviation..." of the same menu does them. Orders and wedges are items of the bond menu already. Charges are items of the atom menu already.
- A palette of these commands always in view on a tablet, and a tap-and-hold preview of where the new atom goes.
- The menu of a selection has no Add and no Repeat (the key `G` does a selection).
