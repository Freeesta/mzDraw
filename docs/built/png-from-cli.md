# The PNG from the CLI route (QA, CLI bug hunt)

**The gap.** `png` is in the save list of the page (`save-plans/1`) and was no output of the request: a PNG could only be made by the page (rules 10 and 15: every function of the page is producible from the CLI). The page does it in three steps: it asks the module what to draw (`png_plan`: the SVG, the size in pixels, the paper colour), draws that on a canvas of the browser, and hands the bytes back to be finished (`png_finish`: the document inside, so that the file opens again as a drawing, and the resolution). Only the middle step is not Rust.

**What is built.** The request has the two Rust steps, with the bytes of the page:
- `"out":"png-plan"` answers `png-plan/1`: `{"format","svg","width","height","paper","density"}` (`png::Plan::json`), the plan of the page in the style of the request;
- `"out":"png"` with `"args":{"pixels":BASE64}` (the PNG a rasteriser drew from the plan) answers that PNG finished by `png::finish`, in base64, as `pdf` is answered. It opens again through `import_base64`.

A request for `png` without pixels is an invalid request (exit 4, `error.draw2.request`, field `out`); pixels that are no base64 text too; bytes that are not a PNG are refused (exit 1, `error.draw2.pngPlain`, the key the page gets).

**What is not built, and why.** The pixels themselves. The module holds no rasteriser: drawing the SVG needs curve and text rendering with font files, which is a heavy dependency (`resvg` and its font stack) the core must not take (rule 3: it depends on `mzlab-mol`, `libm`, `serde`, `serde_json`), and its pixels would not be those of a browser anyway, so no byte parity with the page could be tested. The plan of `docs/mzdraw.md` puts that rasteriser in the CLI of mzLab behind its `png` feature; with this slice that CLI, or an agent with any rasteriser (a headless browser, `rsvg-convert`, Inkscape), makes the file the page makes: plan, draw, finish. Checked by hand with headless Chromium as the rasteriser: the finished file is a PNG of the planned size and opens again as the same drawing.

The size of the pixels handed back is not checked against the plan (the page does not check it either): the resolution written is the one of the plan.

**Tests.** `crates/mzdraw/tests/png_cli.rs` (the plan of the request is the plan of the editor, key by key; synthetic pixels are finished to the bytes `png::finish` gives the page, the file opens again through the request, twice the same bytes, the envelope carries it; the refusals and their exit codes). Golden parity wasm == native: the new files `tests/data/log/png.json` (two plans) and `tests/data/log/png-file.json` (one finished PNG), blessed by command; `tests/data/log/edit-schema.json` and the table of `docs/mzdraw.md` gain the rows of `png-plan` and `png`, written by the same command. No other golden moved. No new dependency.

**The rename tool.** A finished PNG holds the name of the product inside base64 (the keyword of its `iTXt` chunk and the format of the document), as a PDF does, so a rename cannot rewrite it as text: `tools/rename_product.sh` now re-records a golden that holds a PNG (`iVBORw0KGgo`) as it already did one that holds a PDF. The finished PNG is in a golden file of its own so that the plans, which hold no such bytes, stay under the strict check (a rename may only reorder their keys).
