# The items of the hover-key commands are worded in the catalog of the page (speed-06)

"Not built" of `speed-05-touch-hot-menu.md`: the group Grow, its items and Repeat had no entry in the catalog of the page (`web/lang/mzdraw.js`); the page fell back to the text the module sends with the item, and asked the catalog for a key it does not have each time it painted one.

## What is built
- **Catalog**: 22 entries `draw2.ctx.hot.*`: the group (`hot.add`), the 13 items of the menu of an atom (`hot.sprout.<El>` for C, N, O, S, F, Cl, Br; `hot.sprout.O2`; `hot.six`; `hot.sixBenzene`; `hot.chain.2`, `.3`, `.4`), the 7 of the menu of a bond (`hot.fuseBenzene`; `hot.fuse.6`, `.5`, `.3`, `.4`, `.7`, `.8`) and `hot.repeat`. The page already words an item by `draw2.ctx.<id>` (`web/context.js`); no script changed.
- **`hotkeys::menu_texts()`** (with `MENU_GROUP`, `MENU_REPEAT`): every item the hover-key commands add to the two menus, as (id, text). One list, so the menu of a request (no catalog) and the catalog of the page cannot drift apart.
- **Completeness test** (`crates/mzdraw/tests/context.rs`): every id of `menu_texts()` has its key in the catalog with the same text as the module's, no id twice, and the catalog holds no `draw2.ctx.hot.*` entry for an item that is not in the menus. A new item without a catalog text, or a text changed on one side only, fails here.
- e2e (Chromium): the step of the hover-key menu now also checks that the items are worded from the catalog: the group and Repeat in the menu a finger opens, the fused rings in the menu a pen opens, the items of an atom in the menu the keyboard opens.
- No new operation, no golden file touched (the texts the module sends are unchanged), no visible change (the texts are the same words).

## Not built
- The other items of the menus that have no catalog text (the page falls back to the module's text for them too) are not part of this slice; a completeness test over every item of every menu is the natural next step.
- Another language: the page loads the English catalog only.
