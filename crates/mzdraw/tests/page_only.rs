//! The functions of the page and how a request reaches them: the view (`view`), what the pointer and key events reach (text editing in
//! place, select all and delete, undo and redo, the tools), the palettes (`set`) and the step field (`tp:derive`, `out sites`). The
//! classification of every call of the bridge is `docs/built/page-only.md`; its guard is `crates/mzdraw-wasm/tests/page_only_doc.rs`.

use mzdraw::replay::replay;
use serde_json::{json, Value};

fn run(request: Value) -> String {
    replay(&request.to_string()).unwrap()
}

fn target(request: Value) -> String {
    let v: Value = serde_json::from_str(&run(request)).unwrap();
    v["target"].as_str().unwrap().to_string()
}

fn click(x: f64, y: f64, t: f64) -> Vec<Value> {
    vec![
        json!(["pointer", 0, 1, x, y, 0, 0, t]),
        json!(["pointer", 2, 1, x, y, 0, 0, t + 10.0]),
    ]
}

#[test]
fn the_view_decides_where_a_pixel_lands_in_the_drawing() {
    // CC: the atoms at x 0 and 1, which the default view puts at pixels 200 and 240 on the line y = 200
    let at = |view: Value, point: &str| {
        target(json!({"import": "CC", "view": view, "out": format!("context:{point}")}))
    };
    assert_eq!(at(json!([]), "200,200"), "atom");
    assert_eq!(
        at(json!([{"pan": [100, 0]}]), "200,200"),
        "canvas",
        "the atom moved away"
    );
    assert_eq!(at(json!([{"pan": [100, 0]}]), "300,200"), "atom");
    // a zoom keeps the point under it still: the atom at 200,200 stays, the other one goes from 240 to 280
    assert_eq!(at(json!([{"zoom": [200, 200, 2]}]), "200,200"), "atom");
    assert_eq!(at(json!([{"zoom": [200, 200, 2]}]), "280,200"), "atom");
    assert_eq!(at(json!([{"zoom": [200, 200, 2]}]), "240,200"), "bond");
    // a fit puts the middle of the drawing at the middle of the canvas
    assert_eq!(at(json!([{"fit": [800, 600]}]), "400,300"), "bond");
    // events land by the view: the erase tool takes the second atom at its panned place
    let mut events = vec![json!(["key", "e", 0, 0])];
    events.extend(click(340.0, 200.0, 5.0));
    let smiles =
        |view: Value| run(json!({"import": "CC", "view": view, "events": events, "out": "smiles"}));
    assert_eq!(smiles(json!([])), "CC");
    assert_eq!(smiles(json!([{"pan": [100, 0]}])), "C");
}

#[test]
fn a_view_that_is_none_is_an_invalid_request() {
    for bad in [
        json!([{"zoom": [1, 2]}]),
        json!([{"zoom": [1, 2, 0]}]),
        json!([{"zoom": [1, 2, -1]}]),
        json!([{"pan": [1]}]),
        json!([{"pan": [1, "a"]}]),
        json!([{"fit": [0, 600]}]),
        json!([{"fit": [800, 600], "pan": [1, 1]}]),
        json!([{"scroll": [1, 1]}]),
        json!([{"pan": [1e12, 0]}]),
        json!("pan"),
    ] {
        let r = json!({"import": "CC", "view": bad, "out": "smiles"});
        assert_eq!(
            mzdraw::replay::replay(&r.to_string()).unwrap_err().key,
            "error.draw2.request",
            "{bad}"
        );
    }
}

#[test]
fn text_editing_in_place_is_reached_by_keys() {
    // select all, Enter opens the text, the characters type into it, Escape leaves it: the `text_edit` and `text_input` of the page
    let r = json!({
        "log": [{"op": "obj.add", "t": "text", "x": 0, "y": 0, "text": "ab"}],
        "events": [["key", "a", 2, 0], ["key", "Enter", 0, 1], ["key", "x", 0, 2], ["key", "y", 0, 3], ["key", "Escape", 0, 4]],
        "out": "mzdraw"
    });
    let doc: Value = serde_json::from_str(&run(r)).unwrap();
    assert_eq!(doc["objects"][0]["text"], "abxy");
}

#[test]
fn select_all_delete_undo_and_redo_are_reached_by_keys() {
    let log = json!([{"op": "atom.add", "el": "C", "x": 0, "y": 0}]);
    let atoms = |events: Value| -> usize {
        let doc: Value =
            serde_json::from_str(&run(json!({"log": log, "events": events, "out": "mzdraw"})))
                .unwrap();
        doc["atoms"].as_array().unwrap().len()
    };
    assert_eq!(atoms(json!([])), 1);
    // `command("all")` and `command("delete")`
    assert_eq!(
        atoms(json!([["key", "a", 2, 0], ["key", "Delete", 0, 1]])),
        0
    );
    // `command("undo")` and `command("redo")`
    assert_eq!(atoms(json!([["key", "z", 2, 0]])), 0);
    assert_eq!(atoms(json!([["key", "z", 2, 0], ["key", "y", 2, 1]])), 1);
}

#[test]
fn the_palettes_and_their_faces_are_settings() {
    // `palette(...)` drags and docks on the page; what stays is the layout, which `set` writes and the settings file keeps
    let out = run(
        json!({"set": ["layout.preset=phone", "layout.heads.bonds=bond:wavy"], "out": "settings"}),
    );
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["layout"]["preset"], "phone", "{out}");
    assert_eq!(v["layout"]["heads"]["bonds"], "bond:wavy", "{out}");
}

#[test]
fn the_step_field_is_a_list_of_sites_and_one_command() {
    // the rows and the sites the field lists are `out sites`; its Derive button is `tp:derive` with that step and site
    let sites = run(
        json!({"import": "CN(C)C", "out": "sites", "args": {"of": 2, "step": "hydroxylation"}}),
    );
    let v: Value = serde_json::from_str(&sites).unwrap();
    assert!(v["ids"].as_array().unwrap().contains(&json!(4)), "{sites}");
    let doc: Value = serde_json::from_str(&run(json!({
        "import": "CN(C)C",
        "commands": [{"command": "tp:derive", "args": {"of": 2, "step": "hydroxylation", "site": 4}}],
        "out": "mzdraw"
    })))
    .unwrap();
    assert!(doc["atoms"].as_array().unwrap().len() > 4);
    let steps: Value = serde_json::from_str(&run(json!({"out": "steps"}))).unwrap();
    assert!(steps.to_string().contains("hydroxylation"));
}

#[test]
fn a_bad_view_names_the_field() {
    for bad in [
        json!([{"zoom": [1, 2, 0]}]),
        json!([{"scroll": [1, 1]}]),
        json!("pan"),
    ] {
        let e = mzdraw::replay::replay_at(&json!({"import": "CC", "view": bad}).to_string(), 0)
            .unwrap_err();
        assert_eq!(e.culprit.field.as_deref(), Some("view"), "{bad}");
        assert_eq!(e.exit_code(), 4);
    }
}

#[test]
fn a_null_view_is_no_view_as_the_request_reader_takes_it() {
    let r = json!({"import": "CC", "view": null, "out": "smiles"});
    assert_eq!(replay(&r.to_string()).unwrap(), "CC");
}
