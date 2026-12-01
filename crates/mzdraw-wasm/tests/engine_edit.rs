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
