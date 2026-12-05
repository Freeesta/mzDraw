//! An empty drawing is read back from every file it is written as (QA, CLI bug hunt): the V3000 molfile, the SDF and the SVG of an
//! empty canvas could not be opened again. Synthetic data only.

use mzdraw::io::import;
use mzdraw::{Document, Editor};

const KINDS: [&str; 8] = [
    "mzdraw",
    "molfile",
    "molfile-v3000",
    "sdf",
    "ket",
    "cdxml",
    "cml",
    "svg",
];

#[test]
fn an_empty_drawing_is_read_back_from_every_file_it_is_written_as() {
    let e = Editor::default();
    for kind in KINDS {
        let file = e.save(kind).unwrap();
        assert!(!file.trim().is_empty(), "{kind}: a file of no bytes");
        let (back, _) = import(&file).unwrap_or_else(|key| panic!("{kind}: {key}"));
        assert_eq!(back.to_json(), Document::default().to_json(), "{kind}");
        // and it is added to a drawing as nothing
        let mut other = Editor::default();
        other.import("CCO").unwrap();
        let before = other.doc().to_json();
        other
            .import(&file)
            .unwrap_or_else(|key| panic!("{kind}: {key}"));
        assert_eq!(other.doc().to_json(), before, "{kind}");
    }
}

#[test]
fn an_empty_v3000_record_of_another_program_is_an_empty_drawing() {
    let with_bond_block = "\n  other\n\n  0  0  0     0  0            999 V3000\nM  V30 BEGIN CTAB\nM  V30 COUNTS 0 0 0 0 0\nM  V30 BEGIN ATOM\nM  V30 END ATOM\nM  V30 BEGIN BOND\nM  V30 END BOND\nM  V30 END CTAB\nM  END\n";
    assert!(import(with_bond_block).unwrap().0.is_empty());
    // in an SDF, between two records with atoms: the two structures are read
    let one = Editor::default();
    let mut two = Editor::default();
    two.import("CCO").unwrap();
    let sdf = format!(
        "{}{}$$$$\n{}",
        two.save("sdf").unwrap(),
        one.save("molfile-v3000").unwrap(),
        two.save("sdf").unwrap()
    );
    assert_eq!(import(&sdf).unwrap().0.atoms.len(), 6);
}

#[test]
fn a_v3000_record_whose_counts_are_wrong_is_still_refused() {
    // the counts say no atom, the block holds one: not an empty drawing, a damaged file
    let lying = "\n  other\n\n  0  0  0     0  0            999 V3000\nM  V30 BEGIN CTAB\nM  V30 COUNTS 0 0 0 0 0\nM  V30 BEGIN ATOM\nM  V30 1 C 0 0 0 0\nM  V30 END ATOM\nM  V30 END CTAB\nM  END\n";
    assert_eq!(import(lying).unwrap_err(), "error.draw2.molfile");
    // no text at all is no file
    assert_eq!(import("").unwrap_err(), "error.draw2.import");
}

#[test]
fn a_drawing_with_atoms_is_written_as_before() {
    let mut e = Editor::default();
    e.import("CCO.CN").unwrap();
    let sdf = e.save("sdf").unwrap();
    assert_eq!(sdf.matches("$$$$").count(), 2);
    assert_eq!(import(&sdf).unwrap().0.atoms.len(), 5);
}
