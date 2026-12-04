# The key `core` of `draw-result/1`: a request learns what `core:align` found, built

(`crates/mzdraw/src/outcome.rs` `Outcome::core`, `KEYS`, `CORE_KEYS`; `replay.rs`; `Editor::core_found`, set by `core_align.rs`; `docs/schemas/draw-result-1.json`; the table "Replay result" of `docs/mzdraw.md`. Follow-up of `docs/built/align-core.md`, which said under "Not built" that the result of a request does not carry the sentence about a core that occurs more than once.)

**What.** A request that holds the command `core:align` and asks for a verdict (`report`, `dry_run` or `expect`) gets one more key in its `draw-result/1`, after `grid` and before `expect`:

`"core":{"held":N,"turned":N,"several":N}`

- `held`: the structures, other than the one the core was named in, that hold the core (with a template: every structure that holds it).
- `turned`: how many of them were turned; the others lay that way already (`turned` 0: no operation, no undo step).
- `several`: in how many of them the core occurs more than once (on more than one set of atoms); the occurrence that fits best after its turn was used, the first of equal ones. This is what the live line of the page says in words (`draw2.say.coreAlignedSeveral`); a number with a stable key is the machine-readable form of that sentence (rule 15), so no text is put in the result.
- The numbers are those of the last `core:align` of the request. A dry run gives the same numbers and no `out`.
- The key is left out when no command was `core:align`, and when the run stopped (`failed` says why: a refused core, or a later command that was refused), so numbers of an earlier command are never read as those of the run.
- The bare answer of a request without `report`, `dry_run` or `expect` is unchanged, and so is every other key. No operation, no change of a document: nothing to undo.

**Tests.** `crates/mzdraw/tests/core_align_result.rs` (3): three acids give `held` 2, `turned` 2, `several` 0, the keys in their order and `core` in its place, a second run in the same request `turned` 0, a dry run the same numbers without `out` and the same bytes each time, `expect` after it; malonic acid gives `several` 1, as the live line of the editor says, and a template counts every structure; no key for another command, for a refused core, and for a good run followed by a refused command; the bare answer unchanged. `crates/mzdraw/tests/outcome.rs` holds the key table to `docs/schemas/draw-result-1.json` as before (unchanged). Golden `tests/data/log/result-envelope.json`: four results appended (several, none several, a dry run, a refusal without the key), blessed by the command, nothing recorded before changed; wasm == native in `tests/parity.mjs`. No change of the page: e2e unchanged.

**Not built.**
- Which structures hold the core more than once (their atoms), and the fit that was left after the turn: only the counts are given.
- The other sentences of the live line (`aligned`, `scaled`, the stereo guard's) have no key in the result; `changed`, `orient` and `grid` are the ones that do.
- Whether a structure was flipped by `mirror` (the slice `align-core-mirror.md`, in review when this was written) is not in `core` yet.
