# browsers-smoke: the page is started and drawn on in Chromium, Firefox and WebKit

Why: `tests/e2e.mjs` walks every function of the page, in Chromium only. Nothing ran the page in an engine that is not Chromium, so a
break that only Firefox or Safari sees (a missing API, a CSP reading, a canvas or pointer difference) could reach the published site
unseen. Tests and workflows only: no file of `web/` or of the crates changes.

## What is built

`tests/browsers.mjs` (Playwright, the version the workflows pin) runs the same steps once per engine (`chromium`, `firefox`, `webkit`;
all three by default, or the ones named on the command line). `MZDRAW_URL=<URL>` tests a published site instead of `site/`.

| step | what it holds |
|---|---|
| the engine starts | an engine that is asked for and not installed is a failure, never a skip |
| cold load | the module starts, the state is the empty one, the bridge version and the title are the ones of `web/names.js`, no text is missing from the catalog |
| mouse | a ring with one click, undo, redo, an atom, five bonds, the live valence mistake of `check/1`, the eraser; some pixel of the canvas is painted |
| keyboard | select all, Delete, the undo key (`ControlOrMeta`, so the Mac chord in WebKit on macOS) |
| import and save | a SMILES added from the field; the module writes a molfile and an SVG |
| second load | the same context reloads (the cache of the engine) and starts as the first |
| offline | the network is cut after the load: the loop still works, the SVG is still written, and the page asks for no URL |
| touch | the same loop with a finger on a tablet viewport |
| module not fetched | the request of the `.wasm` is aborted: the page says "The editor could not be loaded." and marks itself not ready |

Through every step a page error, a console error, a response of 400 or more or a failed request fails the run (the aborted request
of the last step is the only one allowed, and only there). The number of steps run must be the number declared times the engines.

Where it runs: the `test` job of `ci.yml` and the `build` job of `pages.yml` (after the e2e of the built page), and the `live` job of
`pages.yml` against the published URL (after the e2e of the published page).

## Not built

- The whole of `tests/e2e.mjs` in Firefox and WebKit: it uses Chromium-only doors (CDP pen events, the clipboard permissions).
- Real Safari and real mobile browsers: Playwright's WebKit is the engine, not the Safari application.
- The `rename` job does not run this file.
