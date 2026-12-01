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
