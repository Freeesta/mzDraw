//! The chiral flag of a molfile (arch-std-19): written on (V2000) when every stereocentre of the drawing is in the group `abs`,
//! which is all a V2000 file can say of the groups; on read no group is ever assumed from it (E20): the wedged centres left
//! without a group are counted with the value of the flag, and the import says what the flag means. Synthetic structures only.

use mzdraw::Editor;
use serde_json::{json, Value};

fn drawn(text: &str) -> Editor {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e
}

/// The chiral flag field of the counts line of a V2000 molfile (columns 13 to 15).
fn flag(molfile: &str) -> String {
    let counts = molfile.lines().nth(3).unwrap();
    assert!(counts.contains("V2000"), "{counts}");
    counts[12..15].to_string()
}

/// A V2000 molfile with its chiral flag set to `on`.
fn with_flag(molfile: &str, on: bool) -> String {
    let mut lines: Vec<String> = molfile.lines().map(str::to_string).collect();
    lines[3].replace_range(12..15, if on { "  1" } else { "  0" });
    lines.join("\n") + "\n"
}

fn read(text: &str) -> (Editor, Vec<(&'static str, usize)>) {
    let mut e = Editor::default();
    let info = e.import(text).unwrap();
    (e, info.notes())
}

fn said(notes: &[(&'static str, usize)], key: &str) -> usize {
    notes.iter().find(|n| n.0 == key).map_or(0, |n| n.1)
}

const ON: &str = "draw2.import.chiralFlagOn";
const OFF: &str = "draw2.import.chiralFlagOff";

#[test]
fn the_flag_is_written_on_only_when_every_centre_is_absolute() {
    // one centre, in `abs`; two centres, both in `abs`
    for smiles in ["C[C@H](N)C(=O)O |a:1|", "C[C@H](F)[C@H](Cl)CC |a:1,3|"] {
        let e = drawn(smiles);
        assert_eq!(flag(&e.save("molfile").unwrap()), "  1", "{smiles}");
        // the SDF record is the same molfile
        assert_eq!(flag(&e.save("sdf").unwrap()), "  1", "{smiles}");
    }
    // anything else leaves it off: no group at all (none is assumed on write either), an `and` or an `or` group, one centre of
    // two outside the group, `abs` beside `and`, no centre
    for smiles in [
        "C[C@H](N)C(=O)O",
        "C[C@H](N)C(=O)O |&1:1|",
        "C[C@H](N)C(=O)O |o1:1|",
        "C[C@H](F)[C@H](Cl)CC |a:1|",
        "C[C@H](F)[C@H](Cl)CC |a:1,&1:3|",
        "CCO",
    ] {
        let e = drawn(smiles);
        assert_eq!(flag(&e.save("molfile").unwrap()), "  0", "{smiles}");
    }
    // the flag follows the edits: the group taken away, the flag is off again; undone, on
    let mut e = drawn("C[C@H](N)C(=O)O |a:1|");
    e.session
        .replay(r#"[{"op":"stereo.group","atoms":[2],"g":"none"}]"#)
        .unwrap();
    assert_eq!(flag(&e.save("molfile").unwrap()), "  0");
    e.undo();
    assert_eq!(flag(&e.save("molfile").unwrap()), "  1");
    // a title that holds the word "V2000" changes nothing: the version is read on the counts line (here a drawing of 1000 atoms
    // is written as V3000, whose counts line has no flag field to set)
    let mut big = drawn(&format!("C[C@H](N)C(=O)O.{} |a:1|", "C".repeat(1000)));
    big.session
        .replay(r#"[{"op":"atom.title","id":1,"title":"batch V2000 of 2026"}]"#)
        .unwrap();
    let text = big.save("molfile").unwrap();
    assert!(text.lines().nth(3).unwrap().contains("V3000"));
    assert_eq!(
        text.lines().nth(3).unwrap(),
        "  0  0  0     0  0            999 V3000"
    );
    assert!(text.contains("batch V2000 of 2026"));
    // V2000 still cannot hold the group itself: the loss manifest says so, flag or not
    assert!(e.save("loss:molfile").unwrap().contains("atom.stereoGroup"));
}

#[test]
fn no_group_is_assumed_from_the_flag_and_the_import_says_what_it_means() {
    let alanine = drawn("C[C@H](N)C(=O)O").save("molfile").unwrap();
    // flag on: "absolute at every wedged centre". The centre has no group; the note counts it under the flag's value
    let (e, notes) = read(&with_flag(&alanine, true));
    assert!(e.doc().atoms.iter().all(|a| a.stg().is_empty()));
    assert_eq!((said(&notes, ON), said(&notes, OFF)), (1, 0));
    // flag off: "the drawn isomer and its enantiomer". No group either
    let (e, notes) = read(&with_flag(&alanine, false));
    assert!(e.doc().atoms.iter().all(|a| a.stg().is_empty()));
    assert_eq!((said(&notes, ON), said(&notes, OFF)), (0, 1));
    // two wedged centres are two
    let two = drawn("C[C@H](F)[C@H](Cl)CC").save("molfile").unwrap();
    assert_eq!(said(&read(&with_flag(&two, true)).1, ON), 2);
    assert_eq!(said(&read(&with_flag(&two, false)).1, OFF), 2);
    // a file without a wedged centre says nothing, whatever its flag
    let plain = drawn("CCO").save("molfile").unwrap();
    for on in [true, false] {
        let notes = read(&with_flag(&plain, on)).1;
        assert_eq!((said(&notes, ON), said(&notes, OFF)), (0, 0));
    }
    // what this repository writes for an absolute drawing reads back without the group, and says so: the flag is on
    let written = drawn("C[C@H](N)C(=O)O |a:1|").save("molfile").unwrap();
    let (e, notes) = read(&written);
    assert!(e.doc().atoms.iter().all(|a| a.stg().is_empty()));
    assert_eq!(said(&notes, ON), 1);
    // the wedge itself is kept: the same isomer
    assert_eq!(
        e.save("smiles").unwrap(),
        drawn("C[C@H](N)C(=O)O").save("smiles").unwrap()
    );
}

#[test]
fn a_v3000_centre_outside_every_collection_is_counted_and_one_inside_is_not() {
    // both centres in a collection: nothing to say
    let grouped = drawn("C[C@H](F)[C@H](Cl)CC |&1:1,o1:3|")
        .save("molfile-v3000")
        .unwrap();
    let (e, notes) = read(&grouped);
    assert_eq!(
        e.doc().atoms.iter().filter(|a| !a.stg().is_empty()).count(),
        2
    );
    assert_eq!((said(&notes, ON), said(&notes, OFF)), (0, 0));
    // one centre in a collection, the other outside: the one outside has no group and is counted (the flag of the file is off)
    let half = drawn("C[C@H](F)[C@H](Cl)CC |&1:1|")
        .save("molfile-v3000")
        .unwrap();
    let (e, notes) = read(&half);
    assert_eq!(
        e.doc().atoms.iter().filter(|a| !a.stg().is_empty()).count(),
        1
    );
    assert_eq!((said(&notes, ON), said(&notes, OFF)), (0, 1));
    // no collection at all: every wedged centre is outside
    let none = drawn("C[C@H](F)[C@H](Cl)CC").save("molfile-v3000").unwrap();
    assert_eq!(said(&read(&none).1, OFF), 2);
    // the flag of a V3000 file is the fifth number of its COUNTS line: on, the centres are counted under "on"
    let counts = none
        .lines()
        .find(|l| l.starts_with("M  V30 COUNTS "))
        .unwrap()
        .to_string();
    let fields: Vec<&str> = counts.split_whitespace().collect();
    assert_eq!(fields.len(), 8, "{counts}");
    let on = none.replace(
        &counts,
        &(fields[..7].join(" ").replace("M V30", "M  V30") + " 1"),
    );
    assert_ne!(on, none);
    let notes = read(&on).1;
    assert_eq!((said(&notes, ON), said(&notes, OFF)), (2, 0));
}

#[test]
fn the_request_route_says_it_in_imported_and_the_flag_reader_reads_both_versions() {
    let alanine = drawn("C[C@H](N)C(=O)O").save("molfile").unwrap();
    let req = json!({"import": with_flag(&alanine, true), "out": "molfile", "report": true});
    let r: Value =
        serde_json::from_str(&mzdraw::replay::replay(&req.to_string()).unwrap()).unwrap();
    assert_eq!(
        r["imported"],
        json!([{"key": "draw2.import.chiralFlagOn", "n": 1}]),
        "{r}"
    );
    // written back with no group, the flag is off: nothing was assumed on the way
    assert_eq!(flag(r["out"].as_str().unwrap()), "  0");
    // an SDF of three records: the centres of every record are summed by the value of their own flag
    let record =
        |text: &str, on: bool| with_flag(&drawn(text).save("molfile").unwrap(), on) + "$$$$\n";
    let sdf = record("C[C@H](N)C(=O)O", true)
        + &record("C[C@H](F)[C@H](Cl)CC", false)
        + &record("CCO", true);
    let notes = read(&sdf).1;
    assert_eq!((said(&notes, ON), said(&notes, OFF)), (1, 2));
}
