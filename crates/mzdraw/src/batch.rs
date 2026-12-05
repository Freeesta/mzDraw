//! Batch input and streaming for the CLI route: one request per line (NDJSON) in, one result line per request out, in the same order,
//! each flushed as soon as it is made so that a caller can stream. The same function answers every line as `replay_at` would answer the
//! request alone (`out` is the text a single request writes on stdout), so a batch is only a way to send many requests to one process.
//!
//! A line is a JSON object, `draw-batch/1`, keys in this order and nothing else: `format`, `id`, `index`, `line`, `ok`, `exit`, then `out`
//! (a string: exactly the stdout of the request alone) or `error` (the keyed error of `refusal::ReplayError::to_json`). `id` is the
//! `id` of the request when it has one, else its 0-based index among the requests of the batch (a blank line is no request); `line` is
//! the 1-based line of the input; `exit` is the code of `refusal::EXIT_CODES` the request alone would end with. The bytes are those of
//! the requests alone: nothing in a line depends on the time, the machine or the other lines, unless the document is carried.

use crate::refusal::{ReplayError, EXIT_INVALID, EXIT_UNREADABLE};
use crate::replay::{replay_carrying, Engines};
use serde_json::Value;
use std::io::{BufRead, Write};

/// The format field of a result line.
pub const FORMAT: &str = "draw-batch/1";

/// What a batch does besides answering each line.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// A request with no start of its own (`open`, `import`, `import_base64`) starts from the document the one before it left, opened
    /// as it is (`open`: the counter of the ids goes on, so an id is never given twice in a batch, as in one session); a request
    /// that is refused or is a `dry_run` leaves the document as it was.
    pub carry: bool,
    /// Stop after the first request that does not end with 0: its line is written, the lines after it are not read.
    pub stop_on_error: bool,
}

/// What a batch ended with: the number of requests answered and the exit code (0 when every request ended with 0, else the code of the
/// first one that did not; 2 when the input could not be read, whatever failed before).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub requests: usize,
    pub exit: i32,
}

/// The request with the carried document as its start, when it has none and carries one. A request that stands alone (`diff`) or is not
/// an object is left as it is.
fn with_start(line: &str, doc: &str) -> String {
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Object(mut o))
            if !o.contains_key("open")
                && !o.contains_key("import")
                && !o.contains_key("import_base64")
                && !o.contains_key("diff") =>
        {
            o.insert("open".into(), Value::from(doc));
            Value::Object(o).to_string()
        }
        _ => line.to_string(),
    }
}

/// The id of a result line: the request's own `id` (a string or an integer), else its index.
fn id_of(line: &str, index: usize) -> String {
    match serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|v| v.get("id").cloned())
    {
        Some(v) if v.is_string() || v.is_i64() || v.is_u64() => v.to_string(),
        _ => index.to_string(),
    }
}

/// Answers every request of `input`, one per line, on `out`. A line that is not a request is answered with its error and the batch goes
/// on (unless `stop_on_error`). The error of the writer (a closed pipe, a full disk) ends the batch and is returned: a CLI turns it
/// into its exit code with `exit_of` (0 for a closed pipe, 1 for any other error).
pub fn run(
    input: impl BufRead,
    mut out: impl Write,
    engines: Engines,
    opts: Options,
) -> std::io::Result<Summary> {
    let mut summary = Summary {
        requests: 0,
        exit: 0,
    };
    let mut doc: Option<String> = None;
    for (n, line) in input.lines().enumerate() {
        let Ok(line) = line else {
            // the input is incomplete whatever failed before: 2 wins over the code of an earlier request
            summary.exit = EXIT_UNREADABLE;
            break;
        };
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let index = summary.requests;
        summary.requests += 1;
        let id = id_of(line, index);
        let request = match (&doc, opts.carry) {
            (Some(d), true) => with_start(line, d),
            _ => line.to_string(),
        };
        let mut left = None;
        let answer = replay_carrying(&request, index as u64, engines, Some(&mut left));
        let head = format!(
            "{{\"format\":\"{FORMAT}\",\"id\":{id},\"index\":{index},\"line\":{}",
            n + 1
        );
        let (code, tail) = match &answer {
            Ok(r) => (
                r.exit_code(),
                format!(
                    ",\"ok\":{},\"exit\":{},\"out\":{}{}",
                    r.exit_code() == 0,
                    r.exit_code(),
                    Value::from(r.text.as_str()),
                    // what the import or the output did not keep (`draw-notes/1`, the line the request alone leaves on stderr)
                    if r.notes.is_empty() {
                        String::new()
                    } else {
                        format!(",\"notes\":{}", r.notes)
                    }
                ),
            ),
            Err(e) => error_tail(e),
        };
        // a request that does not end with 0 and a dry run leave the document as it was
        let dry = answer.as_ref().is_ok_and(|_| {
            serde_json::from_str::<Value>(&request)
                .is_ok_and(|v| v.get("dry_run") == Some(&Value::Bool(true)))
        });
        // only a request that ended with 0 hands its document on: a verdict that failed holds a half-applied one
        let clean = answer.as_ref().is_ok_and(|r| r.exit_code() == 0);
        if opts.carry && clean && !dry && left.is_some() {
            doc = left;
        }
        writeln!(out, "{head}{tail}}}")?;
        out.flush()?;
        if code != 0 {
            if summary.exit == 0 {
                summary.exit = code;
            }
            if opts.stop_on_error {
                break;
            }
        }
    }
    Ok(summary)
}

fn error_tail(e: &ReplayError) -> (i32, String) {
    let code = e.exit_code();
    debug_assert!(code == EXIT_INVALID || code == 1);
    (
        code,
        format!(",\"ok\":false,\"exit\":{code},\"error\":{}", e.to_json()),
    )
}

/// The exit code of a CLI for the end of a batch: the summary's, 0 for a closed pipe (the caller is gone and has what it read), and 1 for
/// any other error of the writer, which says so on stderr (a batch must not end 0 when its answers were lost).
pub fn exit_of(done: std::io::Result<Summary>) -> i32 {
    match done {
        Ok(s) => s.exit,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => 0,
        Err(_) => {
            eprintln!("{{\"error_key\":\"error.draw2.write\",\"params\":{{\"id\":0}},\"class\":\"refused\",\"exit\":1}}");
            crate::refusal::EXIT_REFUSED
        }
    }
}
