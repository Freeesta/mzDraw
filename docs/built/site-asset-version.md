# site-asset-version: every file the page asks for carries the version of the build in its address

Why: GitHub Pages serves every file with `max-age=600` and the files of the site had fixed addresses. For ten minutes after a
deploy a browser could pair the new page with scripts or a module it had kept: a reload asks the server again for the page, not for
what the page loads. The editor then said it could not be loaded (a script calling something the old module does not have), or ran
old code under a new page. Decided by the coordinator: a light version in the addresses, written by the build, no dependency.

## What is built

- `tools/site_version.sh <site dir>`, run by `tools/build_site.sh` once the module is final: one version for the build, the first
  16 hex digits of a SHA-256 over the digests of all the files of the site, appended as `?v=<version>` to
  - the `src` / `href` of the local scripts and of the stylesheet in `index.html`;
  - the address of every static import (`from "./x.js"`) and dynamic import (`import("./x.js")`, quoted or template) in the scripts;
  - the `new URL('<module>.wasm', import.meta.url)` of the wasm-bindgen glue.
  One version for all, because one module must have one address in the whole page. No file name is written in the script. It
  fails when a local address is left without the version, when nothing was versioned, and on a site that is versioned already.
- The files keep their names: only the addresses change, so the list of published files is the same and `web/` is untouched (the
  sources stay plain; the version exists only in `site/`).
- `tests/site_version.mjs` (in the `test` job of `ci.yml` and the `build` job of `pages.yml`, before the e2e): in Chromium, on
  `site/` served by a server that answers 404 to any file asked for without the version, the page starts, every request but the
  page itself carries the one version `index.html` names, and every script, stylesheet and module of the site was asked for; the
  same content gives the same version and the same `index.html`, one byte more in one script gives another; a second run on the
  same site is refused.

## What it does and does not close

- Closed: a page fetched after a deploy never runs with files kept from before it; its addresses are new to every cache.
- Not closed: `index.html` itself has a fixed address and the same ten minutes, so a visitor can still get the whole previous page
  for that long (whole, not mixed, as long as the browser kept its files too).
- Not built: nothing in the page shows the version; it is printed by the build (`site version: ...`) and readable in the source of
  the published `index.html`.
