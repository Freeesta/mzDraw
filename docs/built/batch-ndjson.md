# Batch input and stdin streaming on the CLI route (audit follow-up 4)

Until now one process answered one request (rule 15: an agent that draws many canvases paid one process start for each). `examples/replay` now takes NDJSON: `replay --batch [--carry] [--stop-on-error] < requests.ndjson`. The code is `mzdraw::batch::run` (a library function, so the native test and any other CLI use the same one); the example is thirty lines around it. Without a flag the example is what it was: one request in, the bare output out.

**In.** One request per line, a JSON object exactly as `replay_at` takes it. A blank line is no request. `\r\n` is read as `\n`.

**Out.** One line per request, in the same order, written and flushed when it is made (a caller that reads line by line streams). The line is `draw-batch/1`, keys in this order and no others: `format`, `id`, `index`, `line`, `ok`, `exit`, then `out` or `error`.
- `id`: the request's own `id` (string or integer), else its 0-based `index` among the requests of the batch. The `draw-result/1` document of a request without an `id` is numbered by that index too (`replay_at(request, index)`), so the two agree.
- `line`: the 1-based line of the input.
- `ok` is `exit == 0`; `exit` is the code the request alone would end with (`docs/built/exit-codes.md`: 0, 1 refused, 3 check, 4 invalid request, 5 failed `expect`).
- `out`: a string, exactly the stdout of the request alone (a molfile, a SMILES, a `draw-result/1` document as text). It is a string so that a line is one JSON value whatever the output is. A verdict with exit 1 or 5 has its document in `out` as it does alone.
- `error`: the keyed diagnostic (its `params.id` is the id inside the request, 0 for most keys, never the id of the line) of the request alone (`ReplayError::to_json`, with `stage`, `index`, `op`, `command`, `field`), a JSON object, for a request that has no output: a line that is not JSON is `{"stage":"json"}`, exit 4.

**Errors.** A bad line is answered with its error and the batch goes on. `--stop-on-error` writes the failing line and reads no more. The exit code of the process is 0 when every request ended with 0, else the code of the first one that did not; 2 when stdin cannot be read (invalid UTF-8, an I/O error), after the lines before it were answered, and then 2 wins over the code of any earlier request (the input is incomplete; a test and `tests/parity.mjs`); a closed stdout (broken pipe) ends 0, any other write error ends 1 with one diagnostic line (`batch::exit_of`, a test); 4 for a flag that is none (one diagnostic line on stderr, nothing read).

**Deterministic bytes.** Nothing in a line depends on the time, the machine or the other lines: the same input gives the same output bytes (a test), and each `out` is what the page's `replay` gives for the same request (`tests/parity.mjs` checks every answered line of the golden batches against the wasm, and every error line against the page's refusal).

**A document carried between lines, on request.** `--carry`: a request that has no `import`, `import_base64` or `diff` of its own starts from the document the request before it left (`Document::to_json`, set by `replay::replay_carrying` after the log, the commands, the paste, the events and the keys). A request that does not end with 0 (refused, a failed verdict, a false `expect`), or is a `dry_run`, leaves the document as it was (a failed verdict holds a half-applied one: a test); one with a start of its own keeps it and its result is carried on. Only the document is carried: the undo history, the style and `set` of the line before are not (say them again, they are cheap), so each line stays a request that can be replayed alone from the document it started from. Ids are those of the document, so a later line can address an atom an earlier one created.

**Tests.** `crates/mzdraw/tests/batch.rs` (order, ids, line numbers, key order, bytes equal to `replay_at`, errors that do not stop the batch, `--stop-on-error`, determinism, carry and what does not carry, a flush per line, unreadable input); golden `tests/data/log/batch.json` (section `batches`: flags, input lines, output lines, exit code; three cases) held natively by `crates/mzdraw/tests/replay.rs` and by `tests/parity.mjs`, which runs the example over the input.

Not built: a batch in the `.wasm` (the page has no process boundary to save); the notes line of `draw-notes/1` (PR "Import losses said on every route") for the lines of a batch (their `report` route has `imported` in the document); parallel lines.

The flags are in `docs/mzdraw.md` beside the exit codes; the unknown-flag path (exit 4, one diagnostic line naming the flag) is held by `tests/parity.mjs`.
