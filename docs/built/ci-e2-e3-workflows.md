# ci-e2-e3-workflows: velocity guard in CI, and pages.yml runs the checks it says it runs

Why: a read-only audit of main at b0c3c94 found that (E2) `node tests/velocity.mjs --check` and `--guard-test`, listed in CLAUDE.md, ran in no workflow, and (E3) the build job of `pages.yml` said "same checks as ci.yml" but had no format, lints, prompt-queue check or PDF checks. Workflows only; no code, test or threshold changed, and the deploy (upload, deploy-pages) is unchanged.

## E2: velocity guard in ci.yml

New last step of the `test` job, after the e2e and PDF-viewer steps (it needs the Playwright the job already installs, and the site the job already built): `cargo build --locked -p mzdraw --example replay --example canon`, then `node tests/velocity.mjs --check` (stdout, the report, goes to a file in `$RUNNER_TEMP`) and `node tests/velocity.mjs --guard-test`. Nothing is installed. Thresholds and `tests/data/velocity/baseline.json` are untouched. Measured here: `--check` 62 s, `--guard-test` 2 s, both exit 0.

## E3: pages.yml build job

Added, in the order of the `test` job of ci.yml: prompt queue (`tools/test_queue_check.sh`, `tools/queue_check.sh`), `cargo fmt --check` and clippy, the PDF check by qpdf and poppler (`tools/check_pdf.sh`), the full Chromium (`playwright install chromium`, needed by the viewer), `tools/check_pdf_viewer.mjs` and the velocity guard of E2. The header comment lists them; the build timeout goes from 20 to 30 minutes for the added steps. The `rename` job of ci.yml is not repeated (it checks the rename tool, not the page that goes out).

## E3: the live job no longer retries the test

Before: `node tests/e2e.mjs "$URL" || { sleep 30; node tests/e2e.mjs "$URL"; }`. The reason was CDN lag, but a retry cannot tell lag from a real, intermittent failure of the page: the second run passes and the first failure is lost. So the retry is gone and what is waited for is the cause. The build job writes the SHA-256 of `site/index.html` and `site/pkg/mzdraw_wasm_bg.wasm` as job outputs; the live job (`needs: [build, deploy]`) polls the published page and module (10 s apart, up to 5 minutes) until both digests equal the built ones, and fails there, saying so, if they never do. Then the e2e test runs once; a failure of it fails the job. The deploy itself is unchanged (the digest step only reads `site/`). Checked here: the loop matches against a local server for the true digests and does not for a wrong one; the YAML of both files parses.

## Not done

The workflows themselves cannot run before they are on a branch of the repository: the first run is this PR's own CI (E2) and the first push to main after the merge (E3). The two jobs repeat steps instead of sharing a reusable workflow, so they can drift; a later slice could make ci.yml reusable.
