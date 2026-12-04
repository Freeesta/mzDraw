# pages-live-all-files: the live job waits for every published file, not only the page and the module

Why: after a deploy the `live` job of `pages.yml` waits until the published files are the built ones, then tests the published page.
It compared two files, `index.html` and the wasm module. A deploy that changes only a script, the stylesheet or the catalog leaves
both as they were, so the wait ended at once and the tests could run against a mix of new and old files from a CDN edge that had not
caught up: a red run for a healthy site, or a green one that tested the old script. Workflows and tools only.

## What is built

- `tools/published_check.sh manifest <dir>` prints `<sha256>  <path>` for every file of the built site, sorted.
- `tools/published_check.sh wait <URL> <manifest>` fetches every file of the manifest (a fresh copy each time) until all have the
  bytes of the manifest: 30 tries, 10 s apart (`PUBLISHED_TRIES`, `PUBLISHED_SLEEP`). A file that cannot be fetched counts as
  different, never as the digest of an error page. On failure the last line names the files that still differ.
- `pages.yml`: the `build` job passes the manifest of `site/` to the `live` job as one output; the `live` job runs `wait` before the
  e2e of the published page. The two digests it passed before are gone.
- `tools/test_published_check.sh` (in the `test` job of `ci.yml` and the `build` job of `pages.yml`) serves a small synthetic site
  on a local port: the built files pass; a stale script fails and is named though the page and the module are the built ones (the
  case the old check could not see); a file that is not served fails and is named; files that become the built ones during the wait
  pass; an empty manifest is refused.

## Not built

- The page itself still loads its files with no version in their address: a browser that kept some of them (GitHub Pages serves
  every file with `max-age=600`) can, for up to ten minutes after a deploy, pair an old script with a new module. The page then says
  that the editor could not be loaded, or works with the old files, and a reload after those minutes is whole again.
- Nothing published says which commit it was built from.
