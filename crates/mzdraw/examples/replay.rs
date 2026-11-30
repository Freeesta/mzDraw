//! Native twin of the `.wasm` export `replay`, for the parity test: reads a request on stdin, writes the output on stdout; a refusal
//! goes to stderr as one line `{"error_key", "params": {"id", "stage"?, "index"?, "op"?, "command"?, "field"?}, "class", "exit"}` ending
//! in a newline. The exit code is the table `mzdraw::refusal::EXIT_CODES` (`docs/built/exit-codes.md`): 0 ok, 1 refused (or a verdict
//! whose log failed), 2 stdin unreadable, 3 `pathway-check` found an error, 4 invalid request, 5 a verdict whose `expect` is false. A
//! `draw-result/1` document with `ok` false is a verdict: it is written on stdout and the exit code says why. `MZDRAW_REQUEST_N` is
//! the index of the request in its batch (default 0).

use std::io::Read;

fn main() {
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
            std::process::exit(r.exit_code());
        }
        Err(e) => {
            eprintln!("{}", e.to_json());
            std::process::exit(e.exit_code());
        }
    }
}
