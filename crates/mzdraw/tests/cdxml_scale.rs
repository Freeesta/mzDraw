//! CDXML without bonds: the scale is the bond length the file states. Synthetic structures only.

use mzdraw::io::import;
use mzdraw::{Document, Editor};

fn drawn(text: &str) -> Document {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e.doc().clone()
}

#[test]
fn a_cdxml_without_bonds_is_read_at_the_bond_length_of_the_file() {
    // two ions, and a text beside an atom: no bond to measure, so the points of the file are scaled by its `BondLength`
    let dist = |d: &Document| {
        let (p, q) = (&d.atoms[0], &d.atoms[1]);
        ((p.x - q.x).powi(2) + (p.y - q.y).powi(2)).sqrt()
    };
    let d = drawn("[NH4+].[Cl-]");
    let was = dist(&d);
    let mut text = d.to_cdxml();
    // written and read three times over: the distance stays what it was
    for _ in 0..3 {
        let (back, _) = import(&text).unwrap();
        assert!((dist(&back) - was).abs() < 1e-3, "{} {was}", dist(&back));
        text = back.to_cdxml();
    }
    // another bond length in the file: the same drawing
    let half = d
        .to_cdxml()
        .replace("BondLength=\"30\"", "BondLength=\"60\"");
    let (back, _) = import(&half).unwrap();
    assert!((dist(&back) - was / 2.0).abs() < 1e-3);
    // a file that says none, or nonsense, is read at the bond length the program writes
    for bad in [
        "",
        "BondLength=\"0\"",
        "BondLength=\"x\"",
        "BondLength=\"-3\"",
    ] {
        let (back, _) = import(&d.to_cdxml().replace("BondLength=\"30\"", bad)).unwrap();
        assert!((dist(&back) - was).abs() < 1e-3, "{bad}");
    }
    // objects follow: an atom alone and an arrow keep their distance
    let mut e = Editor::default();
    e.import("O").unwrap();
    let request = format!(
        r#"{{"import":{},"log":[{{"op":"obj.add","t":"arrow","x":2,"y":0,"x2":4,"y2":0}}]}}"#,
        serde_json::Value::from(e.doc().to_json())
    );
    let d = Document::from_json(&mzdraw::replay::replay(&request).unwrap()).unwrap();
    let (back, _) = import(&d.to_cdxml()).unwrap();
    let (a, o) = (&back.atoms[0], &back.objects[0]);
    assert!(
        (o.x - a.x - 2.0).abs() < 1e-3 && (o.x2 - o.x - 2.0).abs() < 1e-3,
        "{o:?}"
    );
    // a drawing with a bond is scaled by its bonds, as before, whatever the file says
    let d = drawn("CCO");
    let (back, _) = import(
        &d.to_cdxml()
            .replace("BondLength=\"30\"", "BondLength=\"7\""),
    )
    .unwrap();
    assert_eq!(back.to_json(), import(&d.to_cdxml()).unwrap().0.to_json());
}
