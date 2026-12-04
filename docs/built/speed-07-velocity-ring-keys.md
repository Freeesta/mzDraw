# Mouse paths of `velocity/1` that use the ring keys (speed-07; tests only, no editor change)

"Not built" of `speed-02-ring-keys.md`: no mouse path of the benchmark used the ring keys. The attempt of that slice placed the first ring by a key, whose place on the screen a path file does not know. These paths place the first ring with the ring tool (its place is the click) and fuse the others with the keys over a bond, which act with any tool.

## What is built
- **Two paths added** to `tests/data/velocity/mzdraw.json` (nothing that was there is changed; the note of the file gains one sentence):
  - `gonane` / `keys`: the ring tool, a click, then `r`, `r` and `Shift+5` over the bonds to fuse on: **5 actions** (the plain path is 6: it goes back to the toolbar for the ring of five).
  - `caffeine` / `keys-rings`: the path of the variant `keys` with the ring of five fused by `Shift+5` over the bond instead of the second ring tool and a click: **15 actions** (the variant `keys` is 16, the plain path 21).
- **Two rows added** to `tests/data/velocity/baseline.json` with those counts, so the regression guard holds them: a change that makes a ring key need one more action, or stops it from reaching the target, fails `node tests/velocity.mjs --check`. No existing row, count or threshold is touched; `tests/velocity.mjs` is not touched.
- As for the other `keys` variants, the moves that bring the pointer over a bond are not actions (the note of the baseline says how to compare the two kinds of row).
- Checked: `node tests/velocity.mjs --check` (every path reaches its target, the identity of `Mol::can`) and `--guard-test`.
- No page change, no Rust change: no e2e step, no golden file, no screenshot.

## Not built
- A path that places the first ring by a key and goes on with the mouse: the editor puts a keyboard-placed ring below the drawing (at the origin on an empty canvas), not under the pointer; "R over empty canvas places the ring under the pointer" would be an editor change of its own, and would make benzene one action by the mouse.
- Anthracene by the mouse with the ring keys is not shorter than its plain path (a click on a bond fuses the tool's ring: one action; a move and a key: one action).
