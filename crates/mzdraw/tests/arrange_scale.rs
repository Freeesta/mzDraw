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
    // an unknown atom or object is refused, nothing changes
    let err = e
        .run_command("scale:2", &json!({"atoms": [99]}))
        .unwrap_err();
    assert_eq!(err.key, "error.draw2.noAtom");
    let err = e
        .run_command("scale:2", &json!({"atoms": [1, 2], "objects": [99]}))
        .unwrap_err();
    assert_eq!(err.key, "error.draw2.noObject");
    assert_eq!(e.doc().to_json(), after_text);
}

/// A scheme: two structures, an arrow anchored to both, a free arrow, a text, a plus sign and a curve with one end on a point.
fn scheme() -> Editor {
    let mut e = drawn("CCO.CC=O");
    let (a, b) = (e.doc().atoms[0].id, e.doc().atoms[3].id);
    e.session
        .replay(&format!(
            r#"[{{"op":"obj.add","t":"arrow","x":0,"y":0,"x2":1,"y2":0,"from":{a},"to":{b}}},
                {{"op":"obj.add","t":"arrow","x":1,"y":4,"x2":3,"y2":5}},
                {{"op":"obj.add","t":"text","x":2,"y":-3,"text":"heat"}},
                {{"op":"obj.add","t":"plus","x":-2,"y":1}},
                {{"op":"obj.add","t":"curve","x":0,"y":0,"x2":4,"y2":3,"from":{a}}}]"#
        ))
        .unwrap();
    e
}

#[test]
fn the_whole_drawing_scales_its_free_objects_about_the_same_centre_and_undoes_exactly() {
    let mut e = scheme();
    let (before, steps) = (e.doc().to_json(), e.session.steps());
    let c = centre(&places(&e));
    let was = e.doc().objects.clone();
    e.run_command("scale:2", &json!({})).unwrap();
    assert_eq!(
        e.session.steps(),
        steps + 1,
        "one undo step for atoms and objects"
    );
    let at = |p: (f64, f64)| (c.0 + (p.0 - c.0) * 2.0, c.1 + (p.1 - c.1) * 2.0);
    let near = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < 2e-4 && (p.1 - q.1).abs() < 2e-4;
    let now = e.doc().objects.clone();
    // the free arrow: both ends; the text and the plus sign: their place; the curve: its free end
    assert!(
        near((now[1].x, now[1].y), at((was[1].x, was[1].y))),
        "{:?}",
        now[1]
    );
    assert!(
        near((now[1].x2, now[1].y2), at((was[1].x2, was[1].y2))),
        "{:?}",
        now[1]
    );
    assert!(
        near((now[2].x, now[2].y), at((was[2].x, was[2].y))),
        "{:?}",
        now[2]
    );
    assert!(
        near((now[3].x, now[3].y), at((was[3].x, was[3].y))),
        "{:?}",
        now[3]
    );
    assert!(
        near((now[4].x2, now[4].y2), at((was[4].x2, was[4].y2))),
        "{:?}",
        now[4]
    );
    assert_eq!(
        (now[4].from, now[4].x, now[4].y),
        (was[4].from, was[4].x, was[4].y)
    );
    // the anchored arrow follows its structures: it is routed between their new boxes, as after a move of a structure by hand
    assert_eq!((now[0].from, now[0].to), (was[0].from, was[0].to));
    assert_ne!(
        (now[0].x, now[0].y, now[0].x2, now[0].y2),
        (was[0].x, was[0].y, was[0].x2, was[0].y2)
    );
    let mut by_hand = scheme();
    let moved = mzdraw::Op::AtomsXy {
        atoms: by_hand.doc().atoms.iter().map(|a| a.id).collect(),
        xy: e.doc().atoms.iter().map(|a| (a.x, a.y)).collect(),
    };
    let route = mzdraw::route::follow(by_hand.doc(), std::slice::from_ref(&moved), &by_hand.style);
    assert!(!route.is_empty(), "the anchored arrow is routed again");
    let all: Vec<String> = (std::iter::once(&moved).chain(&route))
        .map(mzdraw::Op::to_json)
        .collect();
    by_hand
        .session
        .replay(&format!("[{}]", all.join(",")))
        .unwrap();
    assert_eq!(by_hand.doc().objects[0], e.doc().objects[0]);
    // exact undo and redo; the log replays to the same bytes
    let scaled = e.doc().to_json();
    e.undo();
    assert_eq!(e.doc().to_json(), before);
    e.redo();
    assert_eq!(e.doc().to_json(), scaled);
    let mut again = mzdraw::Session::default();
    again.replay(&e.session.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), scaled);
}

#[test]
fn objects_that_are_not_named_stay_and_named_ones_go_with_the_atoms() {
    // atoms alone named: no object moves but the anchored arrow, which follows its structure
    let mut e = scheme();
    let was = e.doc().objects.clone();
    let first: Vec<u32> = e.doc().atoms[..3].iter().map(|a| a.id).collect();
    e.run_command("scale:1.5", &json!({"atoms": first}))
        .unwrap();
    assert_eq!(e.doc().objects[1..], was[1..]);
    // the text named with them: it is scaled about the centre of the box of the atoms named, the others stay
    let mut e = scheme();
    let c = centre(&places(&e)[..3]);
    let text = was[2].id;
    e.run_command("scale:1.5", &json!({"atoms": first, "objects": [text]}))
        .unwrap();
    let now = e.doc().objects.clone();
    assert!((now[2].x - (c.0 + (was[2].x - c.0) * 1.5)).abs() < 2e-4);
    assert!((now[2].y - (c.1 + (was[2].y - c.1) * 1.5)).abs() < 2e-4);
    assert_eq!((&now[1], &now[3], &now[4]), (&was[1], &was[3], &was[4]));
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

#[test]
fn a_scale_along_one_axis_leaves_the_other_axis_and_undoes_exactly() {
    for (cmd, along_x) in [("scale:x:2", true), ("scale:y:0.5", false)] {
        let mut e = drawn("c1ccccc1CC(=O)O");
        let (before, was, steps) = (e.doc().to_json(), places(&e), e.session.steps());
        e.run_command(cmd, &json!({})).unwrap();
        let now = places(&e);
        let c = centre(&was);
        let f = if along_x { 2.0 } else { 0.5 };
        for (p, q) in was.iter().zip(&now) {
            // the factor on its axis about the centre of the box, the other coordinate untouched
            let want = if along_x {
                (c.0 + (p.0 - c.0) * f, p.1)
            } else {
                (p.0, c.1 + (p.1 - c.1) * f)
            };
            assert!((q.0 - want.0).abs() < 1e-3 && (q.1 - want.1).abs() < 1e-3);
        }
        assert_eq!(e.said.0, "draw2.say.scaled");
        assert_eq!(e.said.1, cmd.split_once(':').unwrap().1);
        // one `atoms.xy`, one undo step, exact; the log replays to the same bytes
        let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
        assert_eq!(log.as_array().unwrap().last().unwrap()["op"], "atoms.xy");
        assert_eq!(e.session.steps(), steps + 1);
        let scaled = e.doc().to_json();
        e.undo();
        assert_eq!(e.doc().to_json(), before);
        e.redo();
        assert_eq!(e.doc().to_json(), scaled);
        let mut again = mzdraw::Session::default();
        again.replay(&e.session.log_json()).unwrap();
        assert_eq!(again.doc.to_json(), scaled);
    }
    // a factor of 1 on an axis changes nothing and adds no step; a flat structure (one row of atoms) does not move across its flat axis
    let mut e = drawn("CCO");
    let (before, steps) = (e.doc().to_json(), e.session.steps());
    e.run_command("scale:x:1", &json!({})).unwrap();
    assert_eq!(e.said.0, "draw2.say.arrangedSame");
    assert_eq!((e.doc().to_json(), e.session.steps()), (before, steps));
    // the same factor on both axes is the uniform scale, byte for byte
    let (mut one, mut two) = (drawn("c1ccccc1CC"), drawn("c1ccccc1CC"));
    one.run_command("scale:1.5", &json!({})).unwrap();
    two.run_command("scale:x:1.5", &json!({})).unwrap();
    two.run_command("scale:y:1.5", &json!({})).unwrap();
    for (p, q) in places(&one).iter().zip(places(&two)) {
        assert!((p.0 - q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3);
    }
    // an axis that is not x or y, a missing or bad factor: refused, nothing changes
    let was = one.doc().to_json();
    for bad in [
        "scale:z:2",
        "scale:x:",
        "scale:x:0",
        "scale:y:-1",
        "scale:x:1000",
        "scale:x:y:2",
        "scale:X:2",
    ] {
        let err = one.run_command(bad, &json!({})).unwrap_err();
        assert_eq!(err.key, "error.draw2.arrangeScale", "{bad}");
    }
    assert_eq!(one.doc().to_json(), was);
}

#[test]
fn a_scale_along_one_axis_takes_the_free_objects_of_a_scheme_along() {
    let mut e = scheme();
    let (before, was) = (e.doc().to_json(), places(&e));
    let c = centre(&was);
    // the free objects only: an arrow anchored to a structure is routed again between the new boxes
    let obj = |e: &Editor| {
        e.doc()
            .objects
            .iter()
            .filter(|o| o.from == 0 && o.to == 0)
            .map(|o| (o.x, o.y, o.x2, o.y2))
            .collect::<Vec<_>>()
    };
    let objs = obj(&e);
    e.run_command("scale:x:2", &json!({})).unwrap();
    // every free point moves along x only, about the same centre as the atoms
    for (o, n) in objs.iter().zip(obj(&e)) {
        assert!(
            (n.0 - (c.0 + (o.0 - c.0) * 2.0)).abs() < 1e-3,
            "{o:?} {n:?}"
        );
        assert!((n.1 - o.1).abs() < 1e-3, "{o:?} {n:?}");
    }
    e.undo();
    assert_eq!(e.doc().to_json(), before);
}
