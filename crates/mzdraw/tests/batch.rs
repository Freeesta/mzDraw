//! Batch input and streaming (`mzdraw::batch`): one request per line, one result line per request, stable ids, deterministic bytes, a
//! document carried on request, an error per line that does not end the batch unless asked.

use mzdraw::batch::{run, Options, Summary, FORMAT};
use mzdraw::replay::{replay_at, Engines};
use serde_json::{json, Value};

fn batch(lines: &[&str], opts: Options) -> (Vec<Value>, Summary) {
    let input = lines.join("\n");
    let mut out = Vec::new();
    let summary = run(input.as_bytes(), &mut out, Engines::default(), opts).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.is_empty() || text.ends_with('\n'));
    let rows = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    (rows, summary)
}

const ETHANOL: &str = r#"{"id":"a","import":"CCO","out":"smiles"}"#;
const BAD_OP: &str = r#"{"log":[{"op":"nope"}]}"#;
const REPORT: &str = r#"{"import":"CC","report":true}"#;

#[test]
fn one_line_per_request_in_order_with_stable_ids_and_the_bytes_of_the_request_alone() {
    let (rows, s) = batch(
        &[ETHANOL, "", BAD_OP, REPORT, "not json"],
        Options::default(),
    );
    assert_eq!(rows.len(), 4, "a blank line is no request");
    assert_eq!(
        s,
        Summary {
            requests: 4,
            exit: 4
        }
    );
    let ids: Vec<Value> = rows.iter().map(|r| r["id"].clone()).collect();
    assert_eq!(ids, [json!("a"), json!(1), json!(2), json!(3)]);
    assert_eq!(rows[0]["index"], 0);
    // the 1-based line of the input, the blank one counted
    assert_eq!(
        rows.iter()
            .map(|r| r["line"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [1, 3, 4, 5]
    );
    for r in &rows {
        assert_eq!(r["format"], FORMAT);
    }
    // the keys are written in a fixed order (the parsed value sorts them, so the text is read)
    let mut text = Vec::new();
    run(
        ETHANOL.as_bytes(),
        &mut text,
        Engines::default(),
        Options::default(),
    )
    .unwrap();
    let text = String::from_utf8(text).unwrap();
    let at = |k: &str| text.find(&format!("\"{k}\":")).unwrap();
    assert!(at("format") < at("id") && at("id") < at("index") && at("index") < at("line"));
    assert!(at("line") < at("ok") && at("ok") < at("exit") && at("exit") < at("out"));
    // `out` is exactly what the request alone writes, its id the index of the batch when it has none
    assert_eq!(rows[0]["out"], replay_at(ETHANOL, 0).unwrap().text);
    assert_eq!(rows[2]["out"], replay_at(REPORT, 2).unwrap().text);
    assert_eq!(rows[2]["ok"], true);
}

#[test]
fn an_error_is_the_line_of_its_request_and_the_batch_goes_on() {
    let (rows, _) = batch(&[BAD_OP, ETHANOL, "{\"log\":"], Options::default());
    assert_eq!(
        (rows[0]["ok"].clone(), rows[0]["exit"].clone()),
        (json!(false), json!(4))
    );
    assert_eq!(rows[0]["error"]["error_key"], "error.draw2.request");
    assert_eq!(rows[0]["error"]["params"]["op"], "nope");
    assert!(rows[0].get("out").is_none());
    assert_eq!(rows[1]["ok"], true);
    assert_eq!(rows[2]["error"]["params"]["stage"], "json");
    // a refusal of the drawing is exit 1, a failed check 5
    let (rows, s) = batch(
        &[
            r#"{"import":"CC","log":[{"op":"remove","atoms":[99]}]}"#,
            r#"{"import":"CC","expect":[{"pieces":5}]}"#,
        ],
        Options::default(),
    );
    assert_eq!(
        (rows[0]["exit"].clone(), rows[1]["exit"].clone()),
        (json!(1), json!(5))
    );
    assert_eq!(rows[1]["ok"], false);
    assert_eq!(s.exit, 1, "the code of the first one that failed");
}

#[test]
fn stop_on_error_writes_the_failing_line_and_reads_no_more() {
    let (rows, s) = batch(
        &[ETHANOL, BAD_OP, ETHANOL],
        Options {
            stop_on_error: true,
            ..Options::default()
        },
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(
        s,
        Summary {
            requests: 2,
            exit: 4
        }
    );
    // a good batch ends with 0
    assert_eq!(
        batch(&[ETHANOL, ETHANOL], Options::default()).1,
        Summary {
            requests: 2,
            exit: 0
        }
    );
}

#[test]
fn the_same_input_gives_the_same_bytes() {
    let lines = [
        ETHANOL,
        BAD_OP,
        REPORT,
        r#"{"import":"c1ccccc1","out":"molfile"}"#,
    ];
    let a = batch(&lines, Options::default());
    let b = batch(&lines, Options::default());
    assert_eq!(a.0, b.0);
}

#[test]
fn the_document_is_carried_from_line_to_line_only_on_request() {
    let add_c = r#"{"log":[{"op":"atom.add","el":"C","x":0,"y":0}]}"#;
    let add_n = r#"{"log":[{"op":"atom.add","el":"N","x":1,"y":0}],"out":"smiles"}"#;
    // alone, each line starts from nothing
    let (rows, _) = batch(&[add_c, add_n], Options::default());
    assert_eq!(rows[1]["out"], "N");
    // carried, the second line starts from the first one's drawing
    let carry = Options {
        carry: true,
        ..Options::default()
    };
    let (rows, _) = batch(&[add_c, add_n], carry);
    assert_eq!(rows[1]["out"], "C.N");
    // a request with a start of its own keeps it, and a refused line or a dry run leaves the document as it was
    let own = r#"{"import":"O","out":"smiles"}"#;
    let (rows, _) = batch(
        &[
            add_c,
            own,
            BAD_OP,
            r#"{"log":[{"op":"atom.add","el":"S","x":9,"y":9}],"dry_run":true}"#,
            add_n,
        ],
        carry,
    );
    assert_eq!(rows[1]["out"], "O");
    // the own start `O` is the document from there on; neither the refused line nor the dry run (an S) changed it
    assert_eq!(rows[4]["out"], "O.N", "{}", rows[4]);
    // what is carried is the document, so a later line can address the ids of an earlier one
    let (rows, _) = batch(
        &[
            add_c,
            r#"{"log":[{"op":"remove","atoms":[1]}],"report":true}"#,
        ],
        carry,
    );
    assert_eq!(rows[1]["ok"], true, "{}", rows[1]);
}

/// A writer that counts its flushes: a streaming caller gets each line as it is made.
struct Counting {
    bytes: Vec<u8>,
    flushes: usize,
}
impl std::io::Write for Counting {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.bytes.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.flushes += 1;
        Ok(())
    }
}

#[test]
fn every_line_is_flushed_when_it_is_made() {
    let input = [ETHANOL, BAD_OP, REPORT].join("\n");
    let mut w = Counting {
        bytes: Vec::new(),
        flushes: 0,
    };
    run(
        input.as_bytes(),
        &mut w,
        Engines::default(),
        Options::default(),
    )
    .unwrap();
    assert_eq!(w.flushes, 3);
}

#[test]
fn input_that_cannot_be_read_is_exit_2_after_the_lines_before_it() {
    let mut input = format!("{ETHANOL}\n").into_bytes();
    input.extend_from_slice(&[0xff, 0xfe, b'\n']);
    let mut out = Vec::new();
    let s = run(&input[..], &mut out, Engines::default(), Options::default()).unwrap();
    assert_eq!(
        s,
        Summary {
            requests: 1,
            exit: 2
        }
    );
    assert_eq!(String::from_utf8(out).unwrap().lines().count(), 1);
}

#[test]
fn a_failed_verdict_does_not_hand_on_its_half_applied_document() {
    let carry = Options {
        carry: true,
        ..Options::default()
    };
    // the first op of the second line runs, the second is refused: the verdict has `failed`, and its drawing has one atom more
    let half = r#"{"log":[{"op":"atom.add","el":"S","x":9,"y":9},{"op":"remove","atoms":[99]}],"report":true}"#;
    let out = r#"{"out":"smiles"}"#;
    let (rows, _) = batch(&[r#"{"import":"CC"}"#, half, out], carry);
    assert_eq!(rows[1]["exit"], 1);
    assert_eq!(rows[2]["out"], "CC", "{}", rows[2]);
    // a failed expect (exit 5) does not carry either
    let (rows, _) = batch(
        &[
            r#"{"import":"CC"}"#,
            r#"{"log":[{"op":"atom.add","el":"S","x":9,"y":9}],"expect":[{"pieces":5}]}"#,
            out,
        ],
        carry,
    );
    assert_eq!(rows[1]["exit"], 5);
    assert_eq!(rows[2]["out"], "CC");
}

#[test]
fn unreadable_input_is_exit_2_even_after_a_request_that_failed() {
    let mut input = format!("{BAD_OP}\n").into_bytes();
    input.extend_from_slice(&[0xff, 0xfe, b'\n']);
    let mut out = Vec::new();
    let s = run(&input[..], &mut out, Engines::default(), Options::default()).unwrap();
    assert_eq!(
        s,
        Summary {
            requests: 1,
            exit: 2
        }
    );
}

#[test]
fn the_exit_of_a_batch_follows_its_summary_and_its_writer() {
    use mzdraw::batch::exit_of;
    use std::io::{Error, ErrorKind};
    assert_eq!(
        exit_of(Ok(Summary {
            requests: 3,
            exit: 4
        })),
        4
    );
    // a closed pipe: the reader has gone, it is no failure of the batch
    assert_eq!(exit_of(Err(Error::from(ErrorKind::BrokenPipe))), 0);
    // any other error of the writer loses answers: not 0
    assert_eq!(exit_of(Err(Error::from(ErrorKind::PermissionDenied))), 1);
    assert_eq!(exit_of(Err(Error::other("disk full"))), 1);
    // and `run` gives the writer's error back
    struct Broken(ErrorKind);
    impl std::io::Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(Error::from(self.0))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let r = run(
        ETHANOL.as_bytes(),
        Broken(ErrorKind::BrokenPipe),
        Engines::default(),
        Options::default(),
    );
    assert_eq!(exit_of(r), 0);
    let r = run(
        ETHANOL.as_bytes(),
        Broken(ErrorKind::Other),
        Engines::default(),
        Options::default(),
    );
    assert_eq!(exit_of(r), 1);
}

#[test]
fn what_the_import_did_not_keep_is_in_the_line_as_notes_and_a_clean_line_has_none() {
    let lossy = r#"{"import":"CC |^1:0|","out":"smiles"}"#;
    let (rows, _) = batch(
        &[lossy, ETHANOL, r#"{"import":"CC |^1:0|","report":true}"#],
        Options::default(),
    );
    // the same object the request alone writes on stderr
    let alone = replay_at(lossy, 0).unwrap().notes;
    assert_eq!(
        rows[0]["notes"],
        serde_json::from_str::<Value>(&alone).unwrap()
    );
    assert_eq!(
        rows[0]["notes"]["imported"][0]["key"],
        "draw2.import.cxRadicals"
    );
    assert!(rows[1].get("notes").is_none());
    // with `report` the notes are in the document
    assert!(rows[2].get("notes").is_none());
    assert!(rows[2]["out"].as_str().unwrap().contains("cxRadicals"));
}
