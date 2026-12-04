//! The key `core` of `draw-result/1`: what the last `core:align` of a request found (the structures that hold the core, how
//! many were turned, in how many the core occurs more than once). Synthetic structures only.

use mzdraw::outcome::{CORE_KEYS, KEYS};
use mzdraw::Editor;
use serde_json::{json, Value};

fn start(text: &str, turns: &[(usize, f64)]) -> (String, Vec<Vec<u32>>) {
    let mut e = Editor::default();
    e.import(text).unwrap();
    let pieces = mzdraw::layout::pieces(e.doc());
    for &(p, deg) in turns {
        e.run_command(&format!("rotate:{deg}"), &json!({"atoms": pieces[p]}))
            .unwrap();
    }
    (e.doc().to_json(), pieces)
}

fn answer(request: &Value) -> (String, Value) {
    let text = mzdraw::replay::replay(&request.to_string()).unwrap();
    let v = serde_json::from_str(&text).unwrap();
    (text, v)
}

#[test]
fn the_result_says_what_the_core_align_found() {
    // three acids, two turned away: both hold the carboxyl group once and are turned
    let (doc, pieces) = start("CC(=O)O.CCC(=O)O.ClCC(=O)O", &[(1, 70.0), (2, -135.0)]);
    let core = pieces[0][1..].to_vec();
    let command = json!({"command": "core:align", "args": {"atoms": core}});
    let (text, r) = answer(&json!({"import": doc, "commands": [command], "report": true}));
    assert_eq!(r["ok"], true);
    assert_eq!(r["core"], json!({"held": 2, "turned": 2, "several": 0}));
    // the keys of `core` in their order, and `core` in its place among the keys of the document
    let tail = &text[text.rfind("\"core\":").unwrap()..];
    let at = |k: &str| tail.find(&format!("\"{k}\":")).unwrap();
    assert!(CORE_KEYS.windows(2).all(|w| at(w[0]) < at(w[1])), "{text}");
    assert!(text.ends_with(r#","core":{"held":2,"turned":2,"several":0}}"#));
    let place = |k: &str| KEYS.iter().position(|x| *x == k).unwrap();
    assert!(place("grid") < place("core") && place("core") < place("expect"));
    // run twice in one request: the numbers are those of the last run, which found them lying that way
    let twice = json!({"import": doc, "commands": [command, command], "report": true});
    assert_eq!(
        answer(&twice).1["core"],
        json!({"held": 2, "turned": 0, "several": 0})
    );
    // a dry run says the same numbers and writes no output; the same request gives the same bytes
    let dry = json!({"import": doc, "commands": [command], "dry_run": true});
    let (dry_text, d) = answer(&dry);
    assert_eq!(
        (d["core"].clone(), d["out"].clone()),
        (r["core"].clone(), Value::Null)
    );
    assert_eq!(answer(&dry).0, dry_text);
    // with `expect` the key stands before it
    let checked = json!({"import": doc, "commands": [command], "expect": [{"stereo": "kept"}]});
    let (text, c) = answer(&checked);
    assert_eq!(c["core"]["turned"], 2);
    assert!(text.find("\"core\":").unwrap() < text.find("\"expect\":").unwrap());
}

#[test]
fn a_core_that_occurs_more_than_once_is_counted_and_a_template_is_counted_too() {
    // malonic acid holds the carboxyl group twice: `several` says so, as the live line of the page does
    let (doc, pieces) = start("CC(=O)O.OC(=O)CC(=O)O", &[(1, 100.0)]);
    let core = pieces[0][1..].to_vec();
    let command = json!({"command": "core:align", "args": {"atoms": core}});
    let r = answer(&json!({"import": doc, "commands": [command], "report": true})).1;
    assert_eq!(r["core"], json!({"held": 1, "turned": 1, "several": 1}));
    // the editor says the same in words
    let mut e = Editor::default();
    e.import(&doc).unwrap();
    e.run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAlignedSeveral", "1, 1".to_string()));
    // a template has no reference structure: both structures hold it
    let command = json!({"command": "core:align", "args": {"template": "CC(=O)O"}});
    let r = answer(&json!({"import": doc, "commands": [command], "report": true})).1;
    assert_eq!(r["core"]["held"], 2);
    assert_eq!(r["core"]["several"], 1);
}

#[test]
fn no_core_key_without_the_command_or_after_a_run_that_stopped() {
    let (doc, pieces) = start("CC(=O)O.CCC(=O)O", &[(1, 70.0)]);
    // another command: no key
    let r = answer(&json!({"import": doc, "commands": ["rotate:30"], "report": true})).1;
    assert_eq!(r.get("core"), None);
    // a refused core: the run stopped, `failed` says why, no numbers
    let one = json!({"command": "core:align", "args": {"atoms": [pieces[0][0]]}});
    let r = answer(&json!({"import": doc, "commands": [one], "report": true})).1;
    assert_eq!(r["failed"]["key"], "error.draw2.coreAtoms");
    assert_eq!(r.get("core"), None);
    // a good run followed by a command that is refused: the run stopped, no numbers of the earlier command
    let good = json!({"command": "core:align", "args": {"atoms": pieces[0][1..].to_vec()}});
    let r = answer(&json!({"import": doc, "commands": [good, one], "report": true})).1;
    assert_eq!(r["ok"], false);
    assert_eq!(r.get("core"), None);
    // without `report`, `dry_run` or `expect` the answer is the bare output, as before
    let bare = mzdraw::replay::replay(
        &json!({"import": doc, "commands": [good], "out": "smiles"}).to_string(),
    )
    .unwrap();
    assert!(!bare.contains("draw-result"), "{bare}");
}
