//! `scale:<f>` (the arrange command that waited for `atoms.xy`): the atoms named, or every structure, scaled by a factor about
//! the centre of their box, as one `atoms.xy`, one undo step. Synthetic structures only.

use mzdraw::Editor;
use serde_json::{json, Value};

fn drawn(text: &str) -> Editor {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e
}

fn places(e: &Editor) -> Vec<(f64, f64)> {
    e.doc().atoms.iter().map(|a| (a.x, a.y)).collect()
}

fn bbox(p: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    p.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
        })
}

fn centre(p: &[(f64, f64)]) -> (f64, f64) {
    let b = bbox(p);
    ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0)
}

fn bond_lengths(e: &Editor) -> Vec<f64> {
    let d = e.doc();
    (d.bonds.iter())
        .map(|b| {
            let (p, q) = (d.atom(b.a).unwrap(), d.atom(b.b).unwrap());
            (p.x - q.x).hypot(p.y - q.y)
        })
        .collect()
}

#[test]
fn everything_is_scaled_about_the_centre_of_its_box_in_one_undo_step() {
    let mut e = drawn("c1ccccc1CC(=O)O");
    let (before, was, steps) = (e.doc().to_json(), places(&e), e.session.steps());
    e.run_command("scale:2", &json!({})).unwrap();
    let now = places(&e);
    // the centre of the box stays, every distance from it doubles, every bond is two bond lengths
    let (c0, c1) = (centre(&was), centre(&now));
    assert!(
        (c0.0 - c1.0).abs() < 1e-3 && (c0.1 - c1.1).abs() < 1e-3,
        "{c0:?} {c1:?}"
    );
    for (p, q) in was.iter().zip(&now) {
        assert!(
            (q.0 - (c0.0 + (p.0 - c0.0) * 2.0)).abs() < 1e-3,
            "{p:?} {q:?}"
        );
        assert!(
            (q.1 - (c0.1 + (p.1 - c0.1) * 2.0)).abs() < 1e-3,
            "{p:?} {q:?}"
        );
    }
    for l in bond_lengths(&e) {
        assert!((l - 2.0).abs() < 1e-3, "a bond of {l}");
    }
    assert_eq!(e.said, ("draw2.say.scaled", "2".to_string()));
    // one operation, `atoms.xy`, with the atoms that moved; one undo step, exact
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    let last = log.as_array().unwrap().last().unwrap();
    assert_eq!(last["op"], "atoms.xy");
    assert_eq!(e.session.steps(), steps + 1);
    let scaled = e.doc().to_json();
    e.undo();
    assert_eq!(e.doc().to_json(), before);
    e.redo();
    assert_eq!(e.doc().to_json(), scaled);
    // the log replays to the same bytes
    let mut again = mzdraw::Session::default();
    again.replay(&e.session.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), scaled);
    // half as large again: the bonds are back to one bond length (within the rounding of the document)
    e.run_command("scale:0.5", &json!({})).unwrap();
    for l in bond_lengths(&e) {
        assert!((l - 1.0).abs() < 1e-3, "a bond of {l}");
    }
}

#[test]
fn only_the_named_atoms_are_scaled_and_the_configuration_is_kept() {
    // two structures: the first is named, the second does not move
    let mut e = drawn("C[C@H](N)C(=O)O.c1ccccc1");
    let smiles = e.save("smiles").unwrap();
    let was = places(&e);
    e.run_command("scale:1.5", &json!({"atoms": [1, 2, 3, 4, 5, 6]}))
        .unwrap();
    let now = places(&e);
    assert!(was[..6].iter().zip(&now[..6]).any(|(p, q)| p != q));
    assert_eq!(
        was[6..],
        now[6..],
        "the atoms that are not named stay exactly in place"
    );
    // a scale of a whole structure is no change of its configuration: the same SMILES, and the guard says nothing
    assert_eq!(e.save("smiles").unwrap(), smiles);
    assert_ne!(e.said.0, "draw2.say.stereoChanged");
    // the order of the names and a name given twice change nothing
    let mut other = drawn("C[C@H](N)C(=O)O.c1ccccc1");
    other
        .run_command("scale:1.5", &json!({"atoms": [6, 2, 1, 5, 4, 3, 2]}))
        .unwrap();
    assert_eq!(other.doc().to_json(), e.doc().to_json());
    // the page: the selection is what is scaled
    let mut page = drawn("C[C@H](N)C(=O)O.c1ccccc1");
    page.over.sel_atoms = vec![1, 2, 3, 4, 5, 6];
    page.arrange("scale:1.5");
    assert_eq!(page.doc().to_json(), e.doc().to_json());
    assert_eq!(page.session.log_json(), e.session.log_json());
}

#[test]
fn a_scale_that_changes_nothing_adds_no_step_and_a_bad_factor_is_refused() {
    let mut e = drawn("CCO");
    let (before, steps) = (e.doc().to_json(), e.session.steps());
    // a factor of one, and one atom alone (its box is a point)
    e.run_command("scale:1", &json!({})).unwrap();
    assert_eq!(e.said.0, "draw2.say.arrangedSame");
    e.run_command("scale:3", &json!({"atoms": [2]})).unwrap();
    assert_eq!(e.said.0, "draw2.say.arrangedSame");
    assert_eq!(
        (e.doc().to_json(), e.session.steps()),
        (before.clone(), steps)
    );
    // no factor: zero, a negative number, a word, nothing, a number out of the range, not finite
    for bad in [
        "scale:0",
        "scale:-2",
        "scale:big",
        "scale:",
        "scale:0.001",
        "scale:1000",
        "scale:inf",
        "scale:NaN",
    ] {
        let err = e.run_command(bad, &json!({})).unwrap_err();
        assert_eq!(err.key, "error.draw2.arrangeScale", "{bad}");
    }
    // only objects named: there is no atom to scale; an empty drawing: nothing to arrange
    e.session
        .replay(r#"[{"op":"obj.add","t":"text","x":5,"y":5,"text":"note"}]"#)
        .unwrap();
    let text = e.doc().objects[0].id;
    let after_text = e.doc().to_json();
    let err = e
        .run_command("scale:2", &json!({"objects": [text]}))
        .unwrap_err();
    assert_eq!(err.key, "error.draw2.arrangeAtoms");
    assert_eq!(
        Editor::default()
            .run_command("scale:2", &json!({}))
            .unwrap_err()
            .key,
        "error.draw2.arrangeNone"
    );
    // a scale that would put an atom out of the range of coordinates is refused whole
    let mut far = drawn("CCO");
    far.session
        .replay(r#"[{"op":"atoms.xy","atoms":[1],"xy":[[900000,0]]}]"#)
        .unwrap();
    let was = far.doc().to_json();
    let err = far.run_command("scale:100", &json!({})).unwrap_err();
    assert_eq!(err.key, "error.draw2.coordinate");
    assert_eq!(far.doc().to_json(), was);
    // an unknown atom is refused, nothing changes; objects never move with a scale
    let err = e
        .run_command("scale:2", &json!({"atoms": [99]}))
        .unwrap_err();
    assert_eq!(err.key, "error.draw2.noAtom");
    assert_eq!(e.doc().to_json(), after_text);
    e.run_command("scale:2", &json!({})).unwrap();
    let o = &e.doc().objects[0];
    assert_eq!((o.x, o.y), (5.0, 5.0), "a text is no part of a scale");
}

#[test]
fn the_request_route_gives_the_bytes_of_the_editor_and_a_dry_run_writes_nothing() {
    let req = json!({"import": "c1ccccc1CC(=O)O", "commands": ["scale:1.25"], "out": "mzdraw"});
    let out = mzdraw::replay::replay(&req.to_string()).unwrap();
    let mut e = drawn("c1ccccc1CC(=O)O");
    e.run_command("scale:1.25", &json!({})).unwrap();
    assert_eq!(out, e.save("mzdraw").unwrap());
    let dry = json!({"import": "CCO", "commands": [{"command": "scale:2", "args": {"atoms": [1, 2]}}], "dry_run": true});
    let r: Value =
        serde_json::from_str(&mzdraw::replay::replay(&dry.to_string()).unwrap()).unwrap();
    assert_eq!(
        (r["ok"].clone(), r["out"].clone()),
        (json!(true), Value::Null)
    );
}
