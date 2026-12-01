//! The edit language on the engine side (pin bump 5): `draw_edit/1` of the pinned `mzlab-feat` reads the operations `atoms.xy`
//! and `stereo.group` in the shape this repository writes them. The same patch is given to the engine (`chem::draw::draw_json`,
//! the route of `mzlab-cli mol draw`) and to the editor: the atoms end at the same places. Synthetic structures only.

// (the engine is there only with the feature `mzlab`, as in `tests/cip.rs` and `tests/glue.rs`)
#![cfg(feature = "mzlab")]

use mzdraw::Editor;
use mzlab_feat::chem::draw::draw_json;
use serde_json::{json, Value};

/// The scene of the engine for a SMILES and a patch (JSON text).
fn scene(spec: &str, edit: &str) -> Result<Value, (String, String)> {
    let request = json!({"spec": spec, "format": "scene", "edit": edit}).to_string();
    match draw_json(&request) {
        Ok(text) => Ok(serde_json::from_str(&text).unwrap()),
        Err(e) => {
            let reason = (e.params.iter())
                .find(|p| p.0 == "reason")
                .map_or(String::new(), |p| p.1.clone());
            Err((e.key.to_string(), reason))
        }
    }
}

/// The places of the atoms of an engine scene, in bond lengths (the scene is in angstrom, 1.5 to the bond length).
fn engine_xy(s: &Value) -> Vec<(f64, f64)> {
    (s["atoms"].as_array().unwrap().iter())
        .map(|a| {
            (
                a["x_a"].as_f64().unwrap() / 1.5,
                a["y_a"].as_f64().unwrap() / 1.5,
            )
        })
        .collect()
}

#[test]
fn the_engine_reads_atoms_xy_as_this_repository_writes_it() {
    // the editor: two atoms of ethanol placed (document ids from 1); its log is the patch
    let mut e = Editor::default();
    e.import("CCO").unwrap();
    e.session
        .replay(r#"[{"op":"atoms.xy","atoms":[1,3],"xy":[[1.25,-2],[3,4.5]]}]"#)
        .unwrap();
    let ours: Vec<(f64, f64)> = e.doc().atoms.iter().map(|a| (a.x, a.y)).collect();
    assert_eq!((ours[0], ours[2]), ((1.25, -2.0), (3.0, 4.5)));
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    let written = log.as_array().unwrap().last().unwrap().clone();
    assert_eq!(written["op"], "atoms.xy");
    assert_eq!(written["xy"], json!([[1.25, -2.0], [3.0, 4.5]]));
    // the engine: the same operation as written, its atoms named by the engine's own numbers (from 0)
    let mut patch = written.clone();
    patch["atoms"] = json!([0, 2]);
    let s = scene("CCO", &json!([patch]).to_string()).unwrap();
    let theirs = engine_xy(&s);
    for k in [0, 2] {
        assert!(
            (theirs[k].0 - ours[k].0).abs() < 1e-4 && (theirs[k].1 - ours[k].1).abs() < 1e-4,
            "atom {k}: the engine {:?}, the editor {:?}",
            theirs[k],
            ours[k]
        );
    }
    // the atom that was not named stays where the engine had it
    let plain = engine_xy(&scene("CCO", "[]").unwrap());
    assert_eq!(theirs[1], plain[1]);
    // the bare `xy` is bond lengths on both sides: the same places given in angstrom (`xy_a`, the engine's other key)
    let in_angstrom =
        json!([{"op": "atoms.xy", "atoms": [0, 2], "xy_a": [[1.875, -3.0], [4.5, 6.75]]}]);
    assert_eq!(
        engine_xy(&scene("CCO", &in_angstrom.to_string()).unwrap()),
        theirs
    );
}

#[test]
fn both_sides_refuse_lists_of_another_length_and_an_unknown_atom() {
    let ours = |patch: &str| {
        let mut e = Editor::default();
        e.import("CCO").unwrap();
        e.session.replay(patch).unwrap_err().key
    };
    // lists of another length: `xy_length` there, `error.draw2.atomsXy` here
    let patch = r#"[{"op":"atoms.xy","atoms":[1,2],"xy":[[0,0]]}]"#;
    assert_eq!(ours(patch), "error.draw2.atomsXy");
    let (key, reason) = scene("CCO", &patch.replace("[1,2]", "[0,1]")).unwrap_err();
    assert_eq!(
        (key.as_str(), reason.as_str()),
        ("err.mol.draw.edit", "xy_length")
    );
    // an atom that is not there: `unknown_atom` there, `error.draw2.noAtom` here
    let patch = r#"[{"op":"atoms.xy","atoms":[99],"xy":[[0,0]]}]"#;
    assert_eq!(ours(patch), "error.draw2.noAtom");
    let (key, reason) = scene("CCO", patch).unwrap_err();
    assert_eq!(
        (key.as_str(), reason.as_str()),
        ("err.mol.draw.edit", "unknown_atom")
    );
}

#[test]
fn the_engine_reads_stereo_group_as_this_repository_writes_it() {
    // (S)-alanine, the centre put in `and1`: the operation as the editor logs it is taken by the engine (its atom 1)
    let mut e = Editor::default();
    e.import("C[C@H](N)C(=O)O").unwrap();
    e.session
        .replay(r#"[{"op":"stereo.group","atoms":[2],"g":"and1"}]"#)
        .unwrap();
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    let mut patch = log.as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        patch,
        json!({"op": "stereo.group", "atoms": [2], "g": "and1"})
    );
    patch["atoms"] = json!([1]);
    assert!(scene("C[C@H](N)C(=O)O", &json!([patch]).to_string()).is_ok());
    // and refuses, as the editor does, a group on an atom that is no stereocentre
    patch["atoms"] = json!([0]);
    let (key, reason) = scene("C[C@H](N)C(=O)O", &json!([patch]).to_string()).unwrap_err();
    assert_eq!(
        (key.as_str(), reason.as_str()),
        ("err.mol.draw.edit", "not_stereocentre")
    );
}

/// The atoms of an engine scene as (element, place in bond lengths).
fn engine_atoms(s: &Value) -> Vec<(String, (f64, f64))> {
    (s["atoms"].as_array().unwrap().iter().zip(engine_xy(s)))
        .map(|(a, p)| (a["el"].as_str().unwrap_or_default().to_string(), p))
        .collect()
}

#[test]
fn the_engine_reads_sprout_with_a_place_as_this_repository_reads_it() {
    // the editor: an oxygen sprouted from the second carbon of propane, with no place given (the editor chooses it)
    let mut e = Editor::default();
    e.import("CCC").unwrap();
    let before = e.doc().to_json();
    e.session
        .replay(r#"[{"op":"sprout","atom":2,"el":"O","o":1}]"#)
        .unwrap();
    // the log of the editor writes the sprout as what it stands for, an `atom.add` with the place the editor chose and a
    // `bond.add`: a reader needs no sprout rule of its own to replay it
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    let tail: Vec<Value> = log
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .take(2)
        .rev()
        .cloned()
        .collect();
    assert_eq!(
        (&tail[0]["op"], &tail[1]["op"]),
        (&json!("atom.add"), &json!("bond.add"))
    );
    let new = e.doc().atoms.last().unwrap().clone();
    assert_eq!(new.el, "O");
    assert_eq!(
        (
            tail[0]["x"].as_f64().unwrap(),
            tail[0]["y"].as_f64().unwrap()
        ),
        (new.x, new.y)
    );
    // the same sprout said as one operation with that place: read by the editor to the same document
    let logged = json!({"op": "sprout", "atom": 2, "el": "O", "o": 1, "x": new.x, "y": new.y});
    let mut again = Editor::default();
    again.import("CCC").unwrap();
    again.session.replay(&json!([logged]).to_string()).unwrap();
    assert_eq!(again.doc().to_json(), e.doc().to_json());
    // the engine: the same operation, the atom named by the engine's number (from 0)
    let mut patch = logged.clone();
    patch["atom"] = json!(1);
    let s = scene("CCC", &json!([patch]).to_string()).unwrap();
    let atoms = engine_atoms(&s);
    // the same atom: one more, an oxygen, the next free number (3), bonded to the atom it sprouts from
    assert_eq!(atoms.len(), 4);
    assert_eq!(atoms[3].0, "O");
    let bonded = (s["bonds"].as_array().unwrap().iter()).any(|b| {
        let ends = (b["a"].as_u64(), b["b"].as_u64());
        ends == (Some(1), Some(3)) || ends == (Some(3), Some(1))
    });
    assert!(bonded, "{}", s["bonds"]);
    // the same place (bond lengths on both sides)
    assert!(
        (atoms[3].1 .0 - new.x).abs() < 1e-4 && (atoms[3].1 .1 - new.y).abs() < 1e-4,
        "the engine {:?}, the editor {:?}",
        atoms[3].1,
        (new.x, new.y)
    );
    // the same inverse: the removal of the new atom gives the start back, there and here
    let undone = json!([patch, {"op": "remove", "atoms": [3]}]).to_string();
    let plain = scene("CCC", "[]").unwrap();
    let back = scene("CCC", &undone).unwrap();
    assert_eq!(engine_atoms(&back).len(), 3);
    assert_eq!(back["bonds"], plain["bonds"]);
    assert!(e.session.undo());
    assert_eq!(e.doc().to_json(), before);
    // a double bond sprouts the same way
    let double =
        json!([{"op": "sprout", "atom": 1, "el": "O", "o": 2, "x": 0.5, "y": 2.0}]).to_string();
    let s = scene("CCC", &double).unwrap();
    let order = (s["bonds"].as_array().unwrap().iter())
        .find(|b| b["a"] == 3 || b["b"] == 3)
        .map(|b| b["o"].clone())
        .unwrap();
    assert_eq!(order, json!(2), "{}", s["bonds"]);
}

/// A sprout without a place, from the atom numbered `atom` here (from 1): where the editor puts it and where the engine does.
fn sprouted(smiles: &str, atom: u32) -> ((f64, f64), (f64, f64)) {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    let id = e.doc().atoms[atom as usize - 1].id;
    e.session
        .replay(&json!([{"op": "sprout", "atom": id, "el": "O", "o": 1}]).to_string())
        .unwrap();
    let ours = e.doc().atoms.last().map(|a| (a.x, a.y)).unwrap();
    let patch = json!([{"op": "sprout", "atom": atom - 1, "el": "O", "o": 1}]).to_string();
    let s = scene(smiles, &patch).unwrap();
    let theirs = engine_atoms(&s).last().unwrap().1;
    // both sides laid the start out alike, so the places compare: the atom sprouted from stands at the same place
    let from = (
        e.doc().atoms[atom as usize - 1].x,
        e.doc().atoms[atom as usize - 1].y,
    );
    let from_engine = engine_xy(&s)[atom as usize - 1];
    assert!(
        (from.0 - from_engine.0).abs() < 1e-4 && (from.1 - from_engine.1).abs() < 1e-4,
        "{smiles} {atom}: {from:?} {from_engine:?}"
    );
    (ours, theirs)
}

#[test]
fn a_sprout_without_a_place_goes_where_the_engine_puts_it_from_a_bonded_atom() {
    // pin bump 7: the engine places a sprout without `x`, `y` one bond length from the atom in its free direction
    // (`mzlab_mol::free_xy`): 120 degrees from the one neighbour, else the middle of the widest free angle. That is the rule
    // of `build::sprout_angle`, so where one direction is the free one both sides agree: the ends and the middle of a chain,
    // an atom of a double bond, a ring atom
    let same = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < 2e-4 && (p.1 - q.1).abs() < 2e-4;
    for (smiles, atom) in [
        ("CCC", 1),
        ("CCC", 2),
        ("CCC", 3),
        ("C=CC", 2),
        ("C1CCCCC1", 1),
        // a ring atom that carries a substituent: three free angles equally wide; the editor leaves the one inside the ring
        // to one outside it (sprout-tie-outside), which here is the engine's choice too
        ("CC1CCCCC1", 2),
    ] {
        let (ours, theirs) = sprouted(smiles, atom);
        assert!(
            same(ours, theirs),
            "{smiles} atom {atom}: the editor {ours:?}, the engine {theirs:?}"
        );
    }
    // where two or three free angles are equally wide (three bonds at 120 degrees) each side takes the first of them in its
    // own order of the angles (the editor counts them from 0 to 360 degrees, the engine from -180 to 180 and starts at the
    // gap that wraps round): both places are the middle of a widest angle, one bond length away, but not the same one (a branch
    // point of a chain; on a ring atom the editor first leaves the angle inside the ring, see above)
    for (smiles, atom) in [("CC(C)C", 2)] {
        let (ours, theirs) = sprouted(smiles, atom);
        assert!(
            !same(ours, theirs),
            "{smiles} atom {atom}: {ours:?} {theirs:?}"
        );
        let mut e = Editor::default();
        e.import(smiles).unwrap();
        let c = (
            e.doc().atoms[atom as usize - 1].x,
            e.doc().atoms[atom as usize - 1].y,
        );
        for p in [ours, theirs] {
            assert!(((p.0 - c.0).hypot(p.1 - c.1) - 1.0).abs() < 1e-3, "{p:?}");
        }
    }
    // an atom with no bond: the editor sprouts at 30 degrees, the engine to the east; both one bond length away
    let (ours, theirs) = sprouted("C", 1);
    let far = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).hypot(p.1 - q.1);
    assert!(far(ours, theirs) > 0.4, "{ours:?} {theirs:?}");
    let mut e = Editor::default();
    e.import("C").unwrap();
    let c = (e.doc().atoms[0].x, e.doc().atoms[0].y);
    assert!((far(ours, c) - 1.0).abs() < 1e-3 && (far(theirs, c) - 1.0).abs() < 1e-3);
    assert!(
        (theirs.1 - c.1).abs() < 1e-4 && theirs.0 > c.0,
        "east: {theirs:?} from {c:?}"
    );
}

#[test]
fn both_sides_refuse_a_sprout_they_cannot_place_and_differ_where_the_note_says() {
    let ours = |patch: &str| {
        let mut e = Editor::default();
        e.import("CCC").unwrap();
        e.session.replay(patch).map_err(|x| x.key)
    };
    let theirs = |patch: &str| scene("CCC", patch).map(|_| ()).map_err(|e| e.1);
    // an atom that is not there
    let patch = r#"[{"op":"sprout","atom":99,"el":"O","o":1,"x":0,"y":0}]"#;
    assert_eq!(ours(patch), Err("error.draw2.noAtom"));
    assert_eq!(theirs(patch), Err("unknown_atom".to_string()));
    // half a place: x without y
    let patch = r#"[{"op":"sprout","atom":1,"el":"O","o":1,"x":0.5}]"#;
    assert_eq!(ours(patch), Err("error.draw2.sproutPlace"));
    assert!(theirs(patch).is_err(), "the engine refuses half a place");
    // an order that is none
    let patch = r#"[{"op":"sprout","atom":1,"el":"O","o":4,"x":0,"y":0}]"#;
    assert!(ours(patch).is_err());
    assert!(theirs(patch).is_err());
    // where the two differ (docs/built/pin-bump-6.md): the element may be left out here (a carbon), the engine requires it;
    // a wedge mark `s` is the editor's own field, which the engine does not read
    let patch = r#"[{"op":"sprout","atom":1,"o":1,"x":0,"y":2}]"#;
    assert_eq!(ours(patch), Ok(()));
    assert_eq!(theirs(patch), Err("missing_field".to_string()));
    let patch = r#"[{"op":"sprout","atom":1,"el":"O","o":1,"s":1,"x":0,"y":2}]"#;
    assert_eq!(ours(patch), Ok(()));
    assert!(
        theirs(patch).is_err(),
        "the engine has no wedge field on sprout"
    );
}

#[test]
fn the_list_forms_of_atom_set_and_bond_set_are_read_on_both_sides() {
    // mzLab reads `ids` on `atom.set` and `bonds` (pairs of atoms) on `bond.set`: one operation for several targets. This editor
    // reads the same two fields (speed-03): the same patch, with each side's own numbers (the engine counts atoms from 0, a
    // document from 1), gives the same elements and the same orders
    let s = scene("CCC", r#"[{"op":"atom.set","ids":[0,2],"el":"N"}]"#).unwrap();
    let theirs: Vec<String> = engine_atoms(&s).into_iter().map(|a| a.0).collect();
    assert_eq!(theirs, ["N", "C", "N"]);
    let ours = |patch: &str| {
        let mut e = Editor::default();
        e.import("CCC").unwrap();
        let steps = e.session.replay(patch).map(|_| e.session.log_json());
        (e, steps)
    };
    let (e, log) = ours(r#"[{"op":"atom.set","ids":[1,3],"el":"N"}]"#);
    let els: Vec<&str> = e.doc().atoms.iter().map(|a| a.el.as_str()).collect();
    assert_eq!(els, theirs);
    // the log holds one single operation per target (what the engine's own inverse is made of too)
    let log: Value = serde_json::from_str(&log.unwrap()).unwrap();
    let sets: Vec<&Value> = (log.as_array().unwrap().iter())
        .filter(|o| o["op"] == "atom.set")
        .collect();
    assert_eq!(sets.len(), 2);
    assert!(sets
        .iter()
        .all(|o| o.get("ids").is_none() && o["el"] == "N"));

    let s = scene("CCC", r#"[{"op":"bond.set","bonds":[[0,1],[1,2]],"o":2}]"#).unwrap();
    assert!(
        s["bonds"].as_array().unwrap().iter().all(|b| b["o"] == 2),
        "{}",
        s["bonds"]
    );
    let (e, log) = ours(r#"[{"op":"bond.set","bonds":[[1,2],[2,3]],"o":2}]"#);
    assert!(log.is_ok());
    assert!(e.doc().bonds.iter().all(|b| b.o == 2));
    // a pair is a bond whichever atom is named first, on both sides
    let (e, _) = ours(r#"[{"op":"bond.set","bonds":[[2,1]],"o":3}]"#);
    assert_eq!(e.doc().bond_between(1, 2).unwrap().o, 3);
    assert!(scene("CCC", r#"[{"op":"bond.set","bonds":[[1,0]],"o":3}]"#).is_ok());

    // refused whole on both sides, nothing applied here: a target with a list, an empty list, a pair that is no bond, an atom
    // that is not there (each side by its own key: the keys are not shared, as for the other operations)
    for (theirs, patch, key) in [
        (
            r#"[{"op":"atom.set","id":0,"ids":[1],"el":"N"}]"#,
            r#"[{"op":"atom.set","id":1,"ids":[2],"el":"N"}]"#,
            "error.draw2.targets",
        ),
        (
            r#"[{"op":"atom.set","ids":[],"el":"N"}]"#,
            r#"[{"op":"atom.set","ids":[],"el":"N"}]"#,
            "error.draw2.targets",
        ),
        (
            r#"[{"op":"bond.set","bonds":[[0,2]],"o":2}]"#,
            r#"[{"op":"bond.set","bonds":[[1,3]],"o":2}]"#,
            "error.draw2.noBond",
        ),
        (
            r#"[{"op":"atom.set","ids":[0,9],"el":"N"}]"#,
            r#"[{"op":"atom.set","ids":[1,9],"el":"N"}]"#,
            "error.draw2.noAtom",
        ),
    ] {
        assert!(scene("CCC", theirs).is_err(), "the engine refuses {theirs}");
        let (e, steps) = ours(patch);
        assert_eq!(steps.unwrap_err().key, key, "{patch}");
        let mut plain = Editor::default();
        plain.import("CCC").unwrap();
        assert_eq!(
            e.doc().to_json(),
            plain.doc().to_json(),
            "{patch} left nothing"
        );
    }
    // this editor's own list on `bond.set`, the ids of the bonds, is not the engine's (it names bonds by their atoms)
    assert!(scene("CCC", r#"[{"op":"bond.set","ids":[0],"o":2}]"#).is_err());
}
