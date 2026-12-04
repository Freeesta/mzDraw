//! The request field `open` (QA, CLI bug hunt): a saved document opened in place, as the page opens one, so that the counter of the
//! ids and the fields this version does not know come back; `import` of the same text adds the drawing through operations and
//! starts the counter again. A carried batch opens the document the request before left. Synthetic data only.

use mzdraw::batch::{run, Options};
use mzdraw::replay::{replay, Engines};
use serde_json::{json, Value};

/// Two atoms and a bond whose session went on to id 49, with a field of an atom and a field of the document from a later version.
const SAVED: &str = r#"{"format":"mzdraw/1","next":50,"atoms":[{"id":1,"el":"C","x":0.0,"y":0.0,"later":7},{"id":2,"el":"O","x":1.0,"y":0.0}],"bonds":[{"id":3,"a":1,"b":2,"o":1}],"future":{"a":1}}"#;

fn ask(request: Value) -> Result<String, &'static str> {
    replay(&request.to_string()).map_err(|e| e.key)
}

#[test]
fn a_document_opened_comes_back_byte_for_byte() {
    assert_eq!(ask(json!({ "open": SAVED })).unwrap(), SAVED);
    // nothing was done: the log is empty and the drawing is not changed
    assert_eq!(ask(json!({ "open": SAVED, "out": "log" })).unwrap(), "[]");
    let report: Value =
        serde_json::from_str(&ask(json!({ "open": SAVED, "report": true })).unwrap()).unwrap();
    assert_eq!(report["dirty"], false, "{report}");
    // `import` of the same text is the route that failed: the counter starts again and the unknown fields are left out
    let imported = ask(json!({ "import": SAVED })).unwrap();
    assert!(
        imported.contains("\"next\":4") && !imported.contains("later"),
        "{imported}"
    );
}

#[test]
fn the_counter_of_an_opened_document_goes_on() {
    // the next atom takes id 50, never an id the session had given before
    let add = json!([{ "op": "atom.add", "el": "N", "x": 2, "y": 0 }]);
    let d: Value =
        serde_json::from_str(&ask(json!({ "open": SAVED, "log": add })).unwrap()).unwrap();
    assert_eq!(
        (d["next"].as_u64(), d["atoms"][2]["id"].as_u64()),
        (Some(51), Some(50))
    );
    assert_eq!(d["future"], json!({ "a": 1 }));
    // the log holds the one operation, and it replays on the opened document to the same bytes
    let log = ask(json!({ "open": SAVED, "log": add, "out": "log" })).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&log)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // `import` after `open` is added to it with the ids that follow
    let both: Value =
        serde_json::from_str(&ask(json!({ "open": SAVED, "import": "CC" })).unwrap()).unwrap();
    let ids: Vec<u64> = (both["atoms"].as_array().unwrap().iter())
        .map(|a| a["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [1, 2, 50, 51]);
}

#[test]
fn what_is_not_a_document_is_refused_and_named() {
    assert_eq!(
        ask(json!({ "open": "CCO" })).unwrap_err(),
        "error.draw2.document"
    );
    assert_eq!(
        ask(json!({ "open": "{\"format\":\"other/1\"}" })).is_err(),
        true
    );
    assert_eq!(
        ask(json!({ "open": 7 })).unwrap_err(),
        "error.draw2.request"
    );
    // a null is no field, as for the other texts of a request
    assert_eq!(
        ask(json!({ "open": null, "import": "C", "out": "smiles" })).unwrap(),
        "C"
    );
}

fn batch(lines: &[&str]) -> Vec<Value> {
    let mut out = Vec::new();
    let opts = Options {
        carry: true,
        ..Options::default()
    };
    run(
        lines.join("\n").as_bytes(),
        &mut out,
        Engines::default(),
        opts,
    )
    .unwrap();
    (String::from_utf8(out).unwrap().lines())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn a_carried_batch_never_gives_an_id_twice() {
    // one session: ethanol, the oxygen (id 3) and its bond removed, a nitrogen added: it takes id 6
    let remove = r#"{"op":"remove","atoms":[3]}"#;
    let add = r#"{"op":"atom.add","el":"N","x":3,"y":0}"#;
    let one = ask(json!({ "import": "CCO", "log": [
        serde_json::from_str::<Value>(remove).unwrap(), serde_json::from_str::<Value>(add).unwrap()] }))
    .unwrap();
    // the same in three lines of a carried batch: the same bytes (the line that removed left the counter where it was)
    let rows = batch(&[
        r#"{"import":"CCO"}"#,
        &format!("{{\"log\":[{remove}]}}"),
        &format!("{{\"log\":[{add}]}}"),
    ]);
    assert_eq!(rows[2]["out"].as_str().unwrap(), one);
    // the unknown fields of a document are carried too, and the log of a line holds the operations of that line only
    let rows = batch(&[
        &json!({ "open": SAVED }).to_string(),
        &format!("{{\"log\":[{add}],\"out\":\"log\"}}"),
        r#"{}"#,
    ]);
    let log: Value = serde_json::from_str(rows[1]["out"].as_str().unwrap()).unwrap();
    assert_eq!(log.as_array().unwrap().len(), 1, "{log}");
    let last = rows[2]["out"].as_str().unwrap();
    assert!(
        last.contains("\"later\":7") && last.contains("\"future\":{\"a\":1}"),
        "{last}"
    );
    // a line with a start of its own starts from it
    let rows = batch(&[
        &json!({ "open": SAVED }).to_string(),
        r#"{"import":"C","out":"smiles"}"#,
    ]);
    assert_eq!(rows[1]["out"], "C");
}
