# Short pages: the tools palette follows the height (touch-landscape-panels)

Follow-up of `ui-declutter-1.md` ("Not built": pages shorter than about 430 px) and of its row in `docs/plan/queue.md`. A phone in landscape (844x390, 700x320) could not keep the general tools palette clear of the top bar: the palette was a fixed column of eight places (two columns, about 362 px, 370 px on a finger).

## What is built
- **The rule is Rust** (`tool_groups::rows_for`): the places along the palette are `ROWS` (8) where they fit the room; else the fewest columns that hold the sixteen places within the room, evened out: three columns of 6, four of 4, six of 3, eight of 2 (never fewer than 2 along). A place is 44 px and the palette adds at most 20 px around them.
- **The room** (`Layout::arranged_json`, field `rows` of the answer): the height between the top and the bottom rows of palettes when the tools palette stands on a side; the height of the page when it floats; the width of the page when it lies (a row palette). It does not depend on the size of the tools palette itself, so the page settles in one pass.
- **The page** (`web/palettes.js`, `layout`) puts `rows` on the palette (`--rows`) before it measures the sizes and again with the answer; it decides nothing. Before, `--rows` was set once when the palette was made.
- Expected values, with a top row of 62 px (a finger; 54 px with a mouse): the eight places need a page of 434 px (62 + 20 + 8 x 44). So 900x400, 900x420 and 1024x433 give 6; 1024x434, 900x450 and 1024x500 give 8, and there the column of eight (370 px) ends inside the page (62 + 370 = 432). Before, every height got 8, which left the page under 432 px.
- Result in the real page: 844x390 gives 6 rows in three columns (the palette ends above the bottom of the page, with a finger and with a mouse), 700x320 gives 4 rows in four columns; 1280x800 and taller keep two columns of eight. At 568x320 the layout already lays the palette along the top (as on every page narrower than 600 px): unchanged.
- Tests: `crates/mzdraw/tests/palettes.rs` (`the_places_along_the_tools_palette_follow_the_room`: the thresholds, every room from 0 to 2000 px, the answers at the measured sizes of a phone in landscape, the way back to a tall page); e2e step "panels on a short page" at 844x390 (finger and mouse), 700x320 and 568x320 (finger): no overlap, every palette inside the page, sixteen places of 44 px in view, the keyboard walked to the last place (focus on it, in view), a tool of the last column picked by a tap or a click, another by the keyboard, `rows` 8 at 1280x800, a bond drawn on the canvas left. Screenshots at deviceScaleFactor 2: `docs/shots/panels-short-844x390.png`, `panels-short-700x320.png`, `panels-short-568x320.png`.

## Not built
- No CLI route: the arrangement of the palettes is the page's own (the settings `layout.*` keep their `--set` twins); nothing of the drawing or of the command log changes.
- At 568x320 the canvas keeps about 150 px of height under two rows of palettes; a drawer or a single scrolling strip of tools for such pages is not built (row in `docs/plan/queue.md`).
- The side panels on a short page are cut and scroll inside themselves, as before (`ui-declutter-1.md`); nothing new there.
- The lists (flyouts) of the groups were not changed: on a short page a long list scrolls inside itself.
- The rule is not a setting (no `layout.rows`).
