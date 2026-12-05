# The context menu no longer warns for the items the module words itself, built (bug found by the Chromium check)

**The bug.** Every time a context menu with an element list, a numbered stereo group or the adducts of the arrow labels opened, the console of the browser got one warning per item: `i18n: missing key draw2.ctx.atom.el.C` (and `N`, `O`, `S`, `P`, `F`, `Cl`, `Br`, `I`), `draw2.ctx.atom.stg.and1`, `draw2.ctx.labeladduct.[M+H]+` and so on. These items are worded by the module alone, by design (`docs/built/menu-catalog.md`: chemical symbols, adducts, numbered stereo groups; `tests/menu_catalog.rs` holds that the catalog has no line for them). The page (`web/context.js`, `label`) found that out by asking the catalog for the line and comparing the answer with the key, and `I18N.t` warns for every key it does not hold. The menu showed the right text; the console filled with warnings that hid real ones, and nothing counted them: the e2e looked at console errors only.

**The fix (interface only, no decision moved into JS).**
- `web/i18n.js`: `I18N.has(key)`, whether the catalog holds a text for the key, with no warning.
- `web/context.js`: `label` asks `has` first: the catalog's line when it has one, else the label of the module, as before.
- `web/mzdraw.js` hands `has` to the menu.

Which items the module words, their texts and everything else of a menu are still decided in Rust (`context.rs`); the texts shown are the same as before for every item.

**Tests.**
- e2e: the harness (`context()` of `tests/e2e.mjs`) now counts the warning `i18n: missing key` as a page error, in every context of the run (mouse, keyboard, touch, pen), next to console errors. On the page before the fix the run ends with 78 page errors, all of the three families above (the steps of the context menu, the stereo group menu and the arrow labels open those menus with the mouse, the keyboard, a finger and a pen); with the fix it ends with none. Any text the page asks for and the catalog does not hold now fails the run.
- `crates/mzdraw/tests/menu_catalog.rs`, `the_page_asks_the_catalog_whether_it_has_a_line_before_asking_for_it` (the three files of the page).

No module code changed, so there is no new operation, no golden case and no CLI route to add: a menu asked for through a request (`context_menu`) never had a catalog and gives the same bytes. No change of the picture of the page, so no screenshot.

Not built: other callers that ask `I18N.t` for a key and compare the answer with the key (none warns in the e2e run).
