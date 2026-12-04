//! The mass-label choice of a scheme (`doc.labels`, the document field `labels`) comes along when a native document is the start of
//! an empty drawing: the `import` of a request, and so the document a batch carries from line to line. Synthetic structures only.

use mzdraw::batch::{run, Options};
use mzdraw::replay::{replay, Engines};
use mzdraw::{Document, Editor};
use serde_json::{json, Value};

/// A scheme with a choice (`delta+mass`, `[M+H]+`) as its saved text.
fn saved() -> String {
    replay(
        r#"{"import":"CCO>>CC=O","log":[{"op":"doc.labels","mode":"delta+mass","adduct":"[M+H]+"}]}"#,
    )
    .unwrap()
}

#[test]
fn the_import_of_a_saved_document_into_an_empty_drawing_keeps_its_label_choice() {
    let text = saved();
    let want = ("delta+mass".to_string(), "[M+H]+".to_string());
    assert_eq!(Document::from_json(&text).unwrap().labels(), want);
    // the request field `import`: the document that comes out is the one that went in
    let request = json!({ "import": text }).to_string();
    assert_eq!(replay(&request).unwrap(), text);
    // one undo step, with its exact inverse, and in the log
    let mut e = Editor::default();
    e.import(&text).unwrap();
    assert_eq!(e.doc().labels(), want);
    assert_eq!(e.doc().to_json(), text);
    let log = e.save("log").unwrap();
    assert!(log.contains(r#"{"op":"doc.labels","mode":"delta+mass","adduct":"[M+H]+"}"#));
    let replayed = replay(&format!(r#"{{"log":{log}}}"#)).unwrap();
    assert_eq!(replayed, text);
    assert_ne!(e.undo(), 0);
    assert_eq!(e.doc().to_json(), Document::default().to_json());
    assert_eq!(e.undo(), 0, "the import is one step");
    assert_ne!(e.redo(), 0);
    assert_eq!(e.doc().to_json(), text);
}

#[test]
fn a_document_added_to_a_drawing_that_is_not_empty_leaves_the_choice_of_that_drawing_alone() {
    let text = saved();
    // a drawing with no choice stays without one: the structures are added, the choice is the drawing's own
    let mut e = Editor::default();
    e.import("CC").unwrap();
    e.import(&text).unwrap();
    assert_eq!(e.doc().labels(), (String::new(), String::new()));
    // a drawing with a choice keeps it
    let mut e = Editor::default();
    e.import(&text).unwrap();
    let other = replay(r#"{"import":"CN","log":[{"op":"doc.labels","mode":"delta"}]}"#).unwrap();
    e.import(&other).unwrap();
    assert_eq!(
        e.doc().labels(),
        ("delta+mass".to_string(), "[M+H]+".to_string())
    );
    // a document without a choice adds no operation
    let mut e = Editor::default();
    e.import(&replay(r#"{"import":"CCO"}"#).unwrap()).unwrap();
    assert!(!e.save("log").unwrap().contains("doc.labels"));
}

#[test]
fn a_batch_carries_the_label_choice_from_line_to_line() {
    let lines = [
        r#"{"import":"CCO>>CC=O","log":[{"op":"doc.labels","mode":"delta"}]}"#,
        r#"{"log":[{"op":"atom.set","id":1,"el":"N"}]}"#,
        r#"{"log":[]}"#,
    ]
    .join("\n");
    let mut out = Vec::new();
    let opts = Options {
        carry: true,
        ..Options::default()
    };
    run(lines.as_bytes(), &mut out, Engines::default(), opts).unwrap();
    let rows: Vec<Value> = (String::from_utf8(out).unwrap().lines())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    for row in &rows {
        let d = Document::from_json(row["out"].as_str().unwrap()).unwrap();
        assert_eq!(d.labels().0, "delta", "{row}");
    }
    // the last line changed nothing: its document is the one the line before left, byte for byte
    assert_eq!(rows[2]["out"], rows[1]["out"]);
}
