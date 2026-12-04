//! A count of hydrogens set by hand (`atom.set` with `h`) comes back from the files that state it: KET (`implicitHCount`) and
//! CDXML (`NumHydrogens`). Synthetic structures only.

use mzdraw::io::import;
use mzdraw::replay::replay;
use mzdraw::Document;

/// The drawing of `smiles` with the count of its first atom set to `h`.
fn with_count(smiles: &str, h: u8) -> Document {
    let request = format!(r#"{{"import":"{smiles}","log":[{{"op":"atom.set","id":1,"h":{h}}}]}}"#);
    Document::from_json(&replay(&request).unwrap()).unwrap()
}

#[test]
fn a_count_set_by_hand_comes_back_from_ket_and_cdxml() {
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
        let want = d.to_smiles().unwrap();
        for (format, text) in [("ket", d.to_ket()), ("cdxml", d.to_cdxml())] {
            let (back, info) = import(&text).unwrap();
            assert_eq!(back.to_smiles().unwrap(), want, "{smiles} {h} {format}");
            assert_eq!(back.atoms[0].h, Some(h), "{smiles} {h} {format}");
            assert!(
                info.notes().is_empty(),
                "{smiles} {h} {format}: {:?}",
                info.notes()
            );
            // the other atoms keep following the valence rules
            assert!(
                back.atoms[1..].iter().all(|a| a.h.is_none()),
                "{smiles} {h} {format}"
            );
            // and the file written again is the same file
            let again = match format {
                "ket" => back.to_ket(),
                _ => back.to_cdxml(),
            };
            assert_eq!(again, text, "{smiles} {h} {format}");
        }
    }
}

#[test]
fn a_count_the_rules_give_anyway_is_not_kept() {
    // a file that states the count of every atom (as CDXML does for every atom that is not a carbon) reads as before
    for smiles in [
        "CCO",
        "CN",
        "C[NH3+]",
        "[NH4+].[Cl-]",
        "CC(=O)[O-]",
        "c1ccncc1",
        "C[N+](C)(C)C",
        "CS(=O)(=O)O",
    ] {
        let request = format!(r#"{{"import":"{smiles}"}}"#);
        let d = Document::from_json(&replay(&request).unwrap()).unwrap();
        for text in [d.to_ket(), d.to_cdxml()] {
            let (back, _) = import(&text).unwrap();
            assert!(back.atoms.iter().all(|a| a.h.is_none()), "{smiles}: {text}");
            assert_eq!(
                back.to_smiles().unwrap(),
                d.to_smiles().unwrap(),
                "{smiles}"
            );
        }
    }
    // stated by hand in a foreign file: a carbon with one hydrogen less than the rules give, an oxygen with none
    let ket = r#"{"root":{"nodes":[{"$ref":"mol0"}]},"mol0":{"type":"molecule","atoms":[{"label":"C","implicitHCount":2,"location":[0,0,0]},{"label":"C","implicitHCount":2,"location":[1,0,0]},{"label":"O","implicitHCount":0,"location":[2,0,0]}],"bonds":[{"type":1,"atoms":[0,1]},{"type":1,"atoms":[1,2]}]}}"#;
    let (d, _) = import(ket).unwrap();
    let counts: Vec<Option<u8>> = d.atoms.iter().map(|a| a.h).collect();
    assert_eq!(counts, [Some(2), None, Some(0)]);
}
