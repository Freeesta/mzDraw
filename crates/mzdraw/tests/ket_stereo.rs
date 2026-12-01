//! Enhanced-stereo groups in KET (arch-std-19): the `stereoLabel` of an atom (`abs`, `&1`, `or1`, the pattern of the KET schema)
//! is read into the group of the atom and written back. No group is assumed for an atom without the label (E20); a label on an
//! atom that is no stereocentre of the drawing, or a text that is no group, is not kept and is said. Synthetic structures only.

use mzdraw::Editor;
use serde_json::{json, Value};

fn drawn(text: &str) -> Editor {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e
}

/// The `stereoLabel` of every atom of the first molecule of a KET text, in order (empty for none).
fn labels(ket: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(ket).unwrap();
    (v["mol0"]["atoms"].as_array().unwrap().iter())
        .map(|a| a["stereoLabel"].as_str().unwrap_or("").to_string())
        .collect()
}

fn groups(e: &Editor) -> Vec<String> {
    e.doc().atoms.iter().map(|a| a.stg()).collect()
}

/// A KET file written by hand: a carbon with four neighbours (N, O, F, C), a wedge from it to the nitrogen when `wedge`, and
/// the `stereoLabel` given for each atom (empty: none).
fn file(wedge: bool, label: [&str; 5]) -> String {
    let at = [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)];
    let atoms: Vec<Value> = (["C", "N", "O", "F", "C"].iter().zip(at).zip(label))
        .map(|((el, (x, y)), l)| {
            let mut a = json!({"label": el, "location": [x, y, 0.0]});
            if !l.is_empty() {
                a["stereoLabel"] = json!(l);
            }
            a
        })
        .collect();
    let bonds: Vec<Value> = (1..=4)
        .map(|k| {
            let mut b = json!({"type": 1, "atoms": [0, k]});
            if wedge && k == 1 {
                b["stereo"] = json!(1);
            }
            b
        })
        .collect();
    json!({"root": {"nodes": [{"$ref": "mol0"}]}, "mol0": {"type": "molecule", "atoms": atoms, "bonds": bonds}}).to_string()
}

fn note(e_text: &str) -> (Editor, Vec<(&'static str, usize)>) {
    let mut e = Editor::default();
    let info = e.import(e_text).unwrap();
    (e, info.notes())
}

#[test]
fn the_groups_are_written_as_stereo_labels_and_read_back_to_the_same_document() {
    // abs, an and group and an or group in one drawing (three centres)
    let e = drawn("C[C@H](F)[C@H](Cl)[C@H](Br)C |a:1,&1:3,o1:5|");
    assert_eq!(groups(&e), ["", "abs", "", "and1", "", "or1", "", ""]);
    let ket = e.save("ket").unwrap();
    assert_eq!(labels(&ket), ["", "abs", "", "&1", "", "or1", "", ""]);
    // read back: the same groups on the same atoms, no note; written again: the same bytes
    let (back, notes) = note(&ket);
    assert_eq!(groups(&back), groups(&e));
    assert!(
        !notes.iter().any(|n| n.0 == "draw2.import.stereoGroups"),
        "{notes:?}"
    );
    assert_eq!(back.save("ket").unwrap(), ket);
    assert_eq!(back.save("smiles").unwrap(), e.save("smiles").unwrap());
    // a drawing without a group writes no label at all
    let plain = drawn("C[C@H](N)C(=O)O").save("ket").unwrap();
    assert!(!plain.contains("stereoLabel"));
    // two and groups keep their numbers
    let e = drawn("C[C@H](F)[C@H](Cl)CC |&1:1,&2:3|");
    assert_eq!(labels(&e.save("ket").unwrap())[..4], ["", "&1", "", "&2"]);
}

#[test]
fn a_hand_written_file_is_read_with_its_labels_and_no_group_is_assumed() {
    // the label on the centre (a wedge starts at it): kept
    let (e, notes) = note(&file(true, ["&1", "", "", "", ""]));
    assert_eq!(groups(&e), ["and1", "", "", "", ""]);
    assert!(notes.iter().all(|n| n.0 != "draw2.import.stereoGroups"));
    for (label, group) in [
        ("abs", "abs"),
        ("or1", "or1"),
        ("&7", "and1"),
        ("or12", "or1"),
    ] {
        let (e, _) = note(&file(true, [label, "", "", "", ""]));
        assert_eq!(groups(&e)[0], group, "{label}: the numbers are compacted");
    }
    // no label, wedge or not: no group (E20: none is assumed, whatever the wedges say)
    for wedge in [true, false] {
        let (e, notes) = note(&file(wedge, ["", "", "", "", ""]));
        assert!(groups(&e).iter().all(String::is_empty));
        assert!(notes.iter().all(|n| n.0 != "draw2.import.stereoGroups"));
    }
}

#[test]
fn a_label_that_cannot_be_kept_is_said_never_dropped_in_silence() {
    let said = |notes: &[(&'static str, usize)]| {
        (notes.iter().find(|n| n.0 == "draw2.import.stereoGroups")).map_or(0, |n| n.1)
    };
    // on an atom that is no stereocentre of the drawing: the centre has no wedge, or the label is on a neighbour
    let (e, notes) = note(&file(false, ["&1", "", "", "", ""]));
    assert!(groups(&e).iter().all(String::is_empty));
    assert_eq!(said(&notes), 1);
    let (e, notes) = note(&file(true, ["&1", "or1", "", "", ""]));
    assert_eq!(groups(&e), ["and1", "", "", "", ""]);
    assert_eq!(said(&notes), 1);
    // a text that is no group of the document: zero, a word, a number over the limit, a sign
    for odd in ["&0", "rac1", "or2001", "&+1", "and1", "ABS"] {
        let (e, notes) = note(&file(true, [odd, "", "", "", ""]));
        assert!(groups(&e).iter().all(String::is_empty), "{odd}");
        assert_eq!(said(&notes), 1, "{odd}");
    }
    // the request route says it too (`imported` of the result)
    let req = json!({"import": file(false, ["&1", "", "", "", ""]), "out": "ket", "report": true});
    let r: Value =
        serde_json::from_str(&mzdraw::replay::replay(&req.to_string()).unwrap()).unwrap();
    assert_eq!(
        r["imported"],
        json!([{"key": "draw2.import.stereoGroups", "n": 1}]),
        "{r}"
    );
}

#[test]
fn ket_is_no_longer_a_format_that_loses_the_groups() {
    let e = drawn("C[C@H](F)[C@H](Cl)CC |&1:1,o1:3|");
    let loss: Value = serde_json::from_str(&e.save("loss:ket").unwrap()).unwrap();
    assert!(
        !loss.to_string().contains("atom.stereoGroup"),
        "KET holds the groups: {loss}"
    );
    // a format that has no place for them still says so
    let loss: Value = serde_json::from_str(&e.save("loss:cml").unwrap()).unwrap();
    assert!(loss.to_string().contains("atom.stereoGroup"), "{loss}");
}

#[test]
fn the_label_goes_on_its_own_atom_among_r_groups_and_several_molecules() {
    // the reader gives the groups by the index of the atom in the file: a first molecule (three atoms), then a molecule whose
    // first atom is an R group (a stand-in in the record), then the centre with the label, then its other neighbours. The group
    // must be on the centre, not on a neighbour, whatever stands before it
    let first = json!({"type": "molecule", "atoms": [
        {"label": "C", "location": [-6.0, 0.0, 0.0]},
        {"label": "C", "location": [-5.0, 0.0, 0.0]},
        {"label": "O", "location": [-4.0, 0.0, 0.0]},
    ], "bonds": [{"type": 1, "atoms": [0, 1]}, {"type": 1, "atoms": [1, 2]}]});
    let second = json!({"type": "molecule", "atoms": [
        {"type": "rg-label", "$refs": ["rg-1"], "location": [-1.0, 0.0, 0.0]},
        {"label": "C", "location": [0.0, 0.0, 0.0], "stereoLabel": "or1"},
        {"label": "N", "location": [0.0, 1.0, 0.0]},
        {"label": "O", "location": [1.0, 0.0, 0.0]},
        {"label": "F", "location": [0.0, -1.0, 0.0]},
    ], "bonds": [
        {"type": 1, "atoms": [1, 0]},
        {"type": 1, "atoms": [1, 2], "stereo": 1},
        {"type": 1, "atoms": [1, 3]},
        {"type": 1, "atoms": [1, 4]},
    ]});
    let file = json!({"root": {"nodes": [{"$ref": "mol0"}, {"$ref": "mol1"}]}, "mol0": first, "mol1": second}).to_string();
    let (e, notes) = note(&file);
    assert!(
        notes.iter().all(|n| n.0 != "draw2.import.stereoGroups"),
        "{notes:?}"
    );
    let d = e.doc();
    assert_eq!(d.atoms.len(), 8);
    // the fourth atom of the drawing is the R group, the fifth the centre: only the centre has the group
    assert_eq!(d.atoms[3].lab, "R1");
    assert_eq!(d.atoms[4].el, "C");
    assert_eq!(
        groups(&e),
        ["", "", "", "", "or1", "", "", ""],
        "the group is on the centre"
    );
    // and the wedge starts at that same atom
    let wedge = d.bonds.iter().find(|b| b.s != 0).unwrap();
    assert_eq!(wedge.a, d.atoms[4].id);
    // written back, the label is on the same atom of the file
    let ket: Value = serde_json::from_str(&e.save("ket").unwrap()).unwrap();
    let labelled: Vec<usize> = (ket["mol0"]["atoms"].as_array().unwrap().iter().enumerate())
        .filter(|(_, a)| a["stereoLabel"] == "or1")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(labelled, [4]);
}
