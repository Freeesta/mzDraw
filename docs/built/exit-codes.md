# Exit codes and diagnostics of the CLI route (audit follow-up 2)

The audit found that a bad JSON, an unknown field, a refused op and a failed `expect` all ended with exit 1, and that an error named neither the op nor the field (`{"log":[{"op":"nope"}]}` was `error.draw2.request` with `id` 0). Re-checked: true.

**The table** (`mzdraw::refusal::EXIT_CODES`, used by `examples/replay`; the `replay_glue` example keeps its own code 2 for `error.draw2.engineMissing`):

| code | name | meaning |
|---|---|---|
| 0 | ok | the request ran; the output is on stdout |
| 1 | refused | a well formed request was refused (an op, a command, a proposal, an output, the text to import), or a verdict whose log or command failed (`failed` in the document) |
| 2 | unreadable | stdin could not be read (existing code, kept) |
| 3 | check | `pathway-check` found an error (existing code, kept) |
| 4 | invalid_request | not JSON, an unknown or ill-typed field, an unknown op or command, a bad argument, an unknown `out` |
| 5 | expect_failed | every op ran and an `expect` check is false; the verdict is on stdout |

1, 2 and 3 are unchanged. What moved: invalid requests left 1 for 4 and a false `expect` left 1 for 5. (`docs/mzdraw.md` quoted the table of mzLab with 2 for an invalid request; the example never did that, and 2 was already the unreadable stdin, so the table above is the one that holds here.) The classification is by origin: whatever `Request::read` refuses is invalid (it runs before anything), and a run-time refusal is invalid only for the keys of `refusal::INVALID` (a bad `out`, a key entry).

**The diagnostic line.** One JSON line on stderr, ending in a newline (it had none): `{"error_key","params":{"id","stage"?,"index"?,"op"?,"command"?,"field"?},"class","exit"}`. `stage` is `json`, `log`, `propose`, `commands`, `set` or `keys`; `index` is 0-based in that list; `op` or `command` names the one refused; `field` the key of the request or of the op that is to blame (a key outside the table, a missing required one, one of the wrong type; `out` for an unknown output). `class` is `invalid_request` or `refused`, `exit` the code. Only the known parts are written; `id` stays first, as before. The `.wasm` export `replay` throws the same line without the newline (`ReplayError::to_json`), so the page and the CLI say the same thing.

Examples: `{"log":[{"op":"nope"}]}` gives `{"error_key":"error.draw2.request","params":{"id":0,"stage":"log","index":0,"op":"nope"},"class":"invalid_request","exit":4}`; `{"bogus":1}` gives `error.draw2.requestField` with `"field":"bogus"`.

**Code.** `crates/mzdraw/src/refusal.rs` (table, `ReplayError`, `diagnose`, which looks at the request again in the order it is read), `Op::culprit_field`, `Reply::exit_code` and `Reply::expect_failed` (replay.rs), the example and the `.wasm` export. `replay_at` and `replay_engines` return a `ReplayError`, which reads as an `OpError` (`.key`, `.id`); `replay` still returns an `OpError`.

**Tests.** `crates/mzdraw/tests/exit_codes.rs`; golden `tests/data/log/exit-codes.json` (13 refused requests with their exact line and code), wasm == native in `tests/parity.mjs`, which now also holds the CLI to the code the line says, to the newline, and a verdict to 0, 1 or 5.

Not built: the codes of `mzlab-cli mol draw` (another repository: it should take this table); a code for a verdict that a dry run reports as `ok` false by an unreadable import (it stays 1).

## Added with the batch (follow-ups of the batch review)

- `error.draw2.write`: the line `examples/replay --batch` writes on stderr, `{"error_key":"error.draw2.write","params":{"id":0},"class":"refused","exit":1}`, when stdout cannot be written to (a full disk, `/dev/full`) and the batch ends with exit 1; a closed stdout (broken pipe) ends with 0 and no line. `params.id` is always 0: it is the line's placeholder for the id of an operation, never the id of a request or of a line of the batch. It is a CLI key: the page has no text for it. Held through the process by `tests/parity.mjs`.
- 2 (stdin unreadable) wins over the code of an earlier request of a batch (`batch::run`, `batch::exit_of`).
