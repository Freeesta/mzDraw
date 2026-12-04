//! Native twin of the `.wasm` export `replay`, for the parity test: reads a request on stdin, writes the output on stdout; a refusal
//! goes to stderr as one line `{"error_key", "params": {"id", "stage"?, "index"?, "op"?, "command"?, "field"?}, "class", "exit"}` ending
//! in a newline. The exit code is the table `mzdraw::refusal::EXIT_CODES` (`docs/built/exit-codes.md`): 0 ok, 1 refused (or a verdict
//! whose log failed), 2 stdin unreadable, 3 `pathway-check` found an error, 4 invalid request, 5 a verdict whose `expect` is false. A
//! `draw-result/1` document with `ok` false is a verdict: it is written on stdout and the exit code says why. `MZDRAW_REQUEST_N` is
//! the index of the request in its batch (default 0). What the import or the output did not keep goes to stderr as one `draw-notes/1`
//! JSON line (plain route only).

use std::io::Read;

/// `--batch`: NDJSON, one request per line on stdin, one `draw-batch/1` line per request on stdout, flushed as it is made
/// (`mzdraw::batch`); `--carry` starts each request that has no start of its own (`open`, `import`) from the document the one before it left, opened as it is; `--stop-on-error`
/// ends the batch at the first request whose code is not 0. The exit code is 0, or the code of the first request that did not end
/// with 0, or 2 when stdin could not be read, or 4 for a flag that is none.
fn batch(flags: &[String]) -> ! {
    let mut opts = mzdraw::batch::Options::default();
    for f in flags {
        match f.as_str() {
            "--batch" => {}
            "--carry" => opts.carry = true,
            "--stop-on-error" => opts.stop_on_error = true,
            other => {
                eprintln!(
                    "{{\"error_key\":\"error.draw2.request\",\"params\":{{\"id\":0,\"field\":{}}},\"class\":\"invalid_request\",\"exit\":4}}",
                    serde_json::Value::from(other)
                );
                std::process::exit(mzdraw::refusal::EXIT_INVALID);
            }
        }
    }
    let done = mzdraw::batch::run(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        mzdraw::replay::Engines::default(),
        opts,
    );
    std::process::exit(mzdraw::batch::exit_of(done));
}

fn main() {
    let flags: Vec<String> = std::env::args().skip(1).collect();
    if !flags.is_empty() {
        batch(&flags);
    }
    let mut request = String::new();
    if std::io::stdin().read_to_string(&mut request).is_err() {
        std::process::exit(mzdraw::refusal::EXIT_UNREADABLE);
    }
    let n = std::env::var("MZDRAW_REQUEST_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    match mzdraw::replay::replay_at(&request, n) {
        Ok(r) => {
            print!("{}", r.text);
            // what the import or the output did not keep, as one JSON line on stderr (the data stays on stdout)
            if !r.notes.is_empty() {
                eprintln!("{}", r.notes);
            }
            std::process::exit(r.exit_code());
        }
        Err(e) => {
            eprintln!("{}", e.to_json());
            std::process::exit(e.exit_code());
        }
    }
}
