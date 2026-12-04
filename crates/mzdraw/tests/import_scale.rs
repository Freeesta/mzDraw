//! A drawing written at its own scale is read back at that scale: saving and opening it again and again moves nothing. Synthetic
//! structures only.

use mzdraw::io::import;
use mzdraw::replay::replay;
use mzdraw::Document;

fn drawn(smiles: &str) -> Document {
    Document::from_json(&replay(&format!(r#"{{"import":"{smiles}"}}"#)).unwrap()).unwrap()
}

#[test]
fn a_file_written_and_read_ten_times_keeps_every_coordinate() {
    // an ion far from the molecule, a reaction: what is far from the origin shows a scale that drifts
    for smiles in [
        "[Na+].[O-]C(C)=O",
        "CCO>>CC=O",
        "c1ccccc1.CC(=O)O.[K+]",
        "C[C@H](N)C(=O)O",
    ] {
        let d = drawn(smiles);
        let place =
            |d: &Document| -> Vec<(f64, f64)> { d.atoms.iter().map(|a| (a.x, a.y)).collect() };
        type Write = fn(&Document) -> String;
        // (an SDF file is one record per structure, placed side by side on reading: not a place-for-place round trip)
        let formats: [(&str, Write); 4] = [
            ("molfile", |d| d.to_molfile()),
            ("molfile-v3000", |d| d.to_molfile_v3000()),
            ("ket", |d| d.to_ket()),
            ("cml", |d| d.to_cml()),
        ];
        for (name, write) in formats {
            let first = import(&write(&d)).unwrap().0;
            let mut now = first.clone();
            for round in 0..10 {
                now = import(&write(&now)).unwrap().0;
                assert_eq!(
                    place(&now),
                    place(&first),
                    "{smiles} as {name}, round {round}"
                );
            }
            // and the first reading is the drawing itself
            assert_eq!(place(&first), place(&d), "{smiles} as {name}");
        }
    }
}

#[test]
fn a_file_at_another_scale_is_still_scaled_to_its_median_bond() {
    // a molfile in angstrom (bonds of 1.5): the median bond becomes 1, as before
    let d = drawn("CCO");
    let text = d.to_molfile();
    let wide: String = (text.lines())
        .map(|l| {
            // the atom lines of the V2000 block: x and y times 1.5
            if l.len() > 34 && l.as_bytes()[31].is_ascii_alphabetic() {
                let n = |r: std::ops::Range<usize>| l[r].trim().parse::<f64>().unwrap() * 1.5;
                format!("{:>10.4}{:>10.4}{}", n(0..10), n(10..20), &l[20..])
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(wide, text);
    let back = import(&wide).unwrap().0;
    let len = |d: &Document| {
        let (p, q) = (&d.atoms[0], &d.atoms[1]);
        ((p.x - q.x).powi(2) + (p.y - q.y).powi(2)).sqrt()
    };
    assert!((len(&back) - 1.0).abs() < 1e-3, "{}", len(&back));
}
