//! A count of hydrogens set by hand (`atom.set` with `h`) comes back from a CML file (QA, CLI bug hunt): `hydrogenCount` was
//! written and not read. In CML the count is every hydrogen on the atom, those drawn as atoms too: the writer adds them and the
//! reader takes them out. Synthetic structures only.

use mzdraw::io::import;
use mzdraw::replay::replay;
use mzdraw::Document;

/// The drawing of `smiles` with the count of its first atom set to `h`.
fn with_count(smiles: &str, h: u8) -> Document {
    let request = format!(r#"{{"import":"{smiles}","log":[{{"op":"atom.set","id":1,"h":{h}}}]}}"#);
    Document::from_json(&replay(&request).unwrap()).unwrap()
}

#[test]
fn a_count_set_by_hand_comes_back_from_cml() {
    for (smiles, h) in [
        ("CC", 2),
        ("CO", 0),
        ("CN", 1),
        ("C=C", 1),
        ("C", 3),
        ("C", 2),
        ("N", 2),
        ("O", 0),
        ("NC", 3),
        ("c1ccccc1", 0),
    ] {
        let d = with_count(smiles, h);
        assert_eq!(d.atoms[0].h, Some(h));
        let text = d.to_cml();
        assert!(
            text.contains(&format!("hydrogenCount=\"{h}\"")),
            "{smiles} {h}: {text}"
        );
        let (back, info) = import(&text).unwrap();
        assert_eq!(
            back.to_smiles().unwrap(),
            d.to_smiles().unwrap(),
            "{smiles} {h}"
        );
        assert_eq!(back.atoms[0].h, Some(h), "{smiles} {h}");
        assert!(info.notes().is_empty(), "{smiles} {h}: {:?}", info.notes());
        // the other atoms keep following the valence rules, and the file written again is the same file
        assert!(
            back.atoms[1..].iter().all(|a| a.h.is_none()),
            "{smiles} {h}"
        );
        assert_eq!(back.to_cml(), text, "{smiles} {h}");
    }
}

#[test]
fn the_hydrogens_drawn_as_atoms_are_in_the_count_of_the_file_and_not_in_the_count_of_the_atom() {
    // a carbon with one hydrogen drawn and one more set by hand: the file says 2, the atom keeps 1
    let d = with_count("C([H])C", 1);
    assert_eq!(
        d.atoms.iter().filter(|a| a.el == "H").count(),
        1,
        "the hydrogen is an atom of the drawing"
    );
    let text = d.to_cml();
    assert!(text.contains("hydrogenCount=\"2\""), "{text}");
    let (back, _) = import(&text).unwrap();
    assert_eq!(back.atoms[0].h, Some(1));
    assert_eq!(back.to_smiles().unwrap(), d.to_smiles().unwrap());
    assert_eq!(back.to_cml(), text);
}

fn cml(atoms: &str, bonds: &str) -> String {
    format!("<cml xmlns=\"http://www.xml-cml.org/schema\"><molecule id=\"m1\"><atomArray>{atoms}</atomArray><bondArray>{bonds}</bondArray></molecule></cml>")
}

#[test]
fn a_foreign_file_that_states_what_the_rules_give_reads_as_before() {
    // methane with its count; methane with its four hydrogens drawn and counted; ethanol with every count
    let methane = cml(
        r#"<atom id="a1" elementType="C" x2="0" y2="0" hydrogenCount="4"/>"#,
        "",
    );
    let drawn = cml(
        r#"<atom id="a1" elementType="C" x2="0" y2="0" hydrogenCount="4"/><atom id="a2" elementType="H" x2="1" y2="0"/><atom id="a3" elementType="H" x2="-1" y2="0"/><atom id="a4" elementType="H" x2="0" y2="1"/><atom id="a5" elementType="H" x2="0" y2="-1"/>"#,
        r#"<bond atomRefs2="a1 a2" order="S"/><bond atomRefs2="a3 a1" order="S"/><bond atomRefs2="a1 a4" order="S"/><bond atomRefs2="a5 a1" order="S"/>"#,
    );
    let ethanol = cml(
        r#"<atom id="a1" elementType="C" x2="0" y2="0" hydrogenCount="3"/><atom id="a2" elementType="C" x2="1" y2="0" hydrogenCount="2"/><atom id="a3" elementType="O" x2="2" y2="0" hydrogenCount="1"/>"#,
        r#"<bond atomRefs2="a1 a2" order="S"/><bond atomRefs2="a2 a3" order="S"/>"#,
    );
    for text in [methane, drawn, ethanol] {
        let (d, _) = import(&text).unwrap();
        assert!(d.atoms.iter().all(|a| a.h.is_none()), "{text}");
    }
    // the array form of the atoms states its counts in a list
    let array = "<cml xmlns=\"http://www.xml-cml.org/schema\"><molecule id=\"m1\"><atomArray atomID=\"a1 a2\" elementType=\"C O\" x2=\"0 1\" y2=\"0 0\" hydrogenCount=\"2 0\"/><bondArray><bond atomRefs2=\"a1 a2\" order=\"S\"/></bondArray></molecule></cml>";
    let (d, _) = import(array).unwrap();
    assert_eq!((d.atoms[0].h, d.atoms[1].h), (Some(2), Some(0)));
}

#[test]
fn a_count_that_is_not_what_the_rules_give_is_kept_and_nonsense_is_not_read() {
    // a carbon alone with two hydrogens (the rules give four); an oxygen with none
    let carbene = cml(
        r#"<atom id="a1" elementType="C" x2="0" y2="0" hydrogenCount="2"/>"#,
        "",
    );
    assert_eq!(import(&carbene).unwrap().0.atoms[0].h, Some(2));
    let oxide = cml(
        r#"<atom id="a1" elementType="C" x2="0" y2="0"/><atom id="a2" elementType="O" x2="1" y2="0" hydrogenCount="0"/>"#,
        r#"<bond atomRefs2="a1 a2" order="S"/>"#,
    );
    assert_eq!(import(&oxide).unwrap().0.atoms[1].h, Some(0));
    // a count that is no number, or below zero, or too large for the field: the atom follows the rules
    for bad in ["many", "-1", "999", ""] {
        let text = cml(
            &format!(r#"<atom id="a1" elementType="C" x2="0" y2="0" hydrogenCount="{bad}"/>"#),
            "",
        );
        assert_eq!(import(&text).unwrap().0.atoms[0].h, None, "{bad}");
    }
    // fewer stated than drawn: nothing below zero
    let short = cml(
        r#"<atom id="a1" elementType="O" x2="0" y2="0" hydrogenCount="0"/><atom id="a2" elementType="H" x2="1" y2="0"/>"#,
        r#"<bond atomRefs2="a1 a2" order="S"/>"#,
    );
    assert_eq!(import(&short).unwrap().0.atoms[0].h, Some(0));
}
