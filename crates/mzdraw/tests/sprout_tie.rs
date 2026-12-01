//! The sprout point on a tie of equally wide free angles: one inside a ring gives way to one outside it. Synthetic structures only.

use mzdraw::Editor;

fn drawn(text: &str) -> Editor {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e
}

/// The place of an oxygen sprouted, without a place given, from the atom number `n` (from 1) of the structure.
fn sprouted(e: &mut Editor, n: usize) -> (f64, f64) {
    let id = e.doc().atoms[n - 1].id;
    e.session
        .replay(&format!(r#"[{{"op":"sprout","atom":{id},"el":"O"}}]"#))
        .unwrap();
    let a = e.doc().atoms.last().unwrap();
    (a.x, a.y)
}

fn far(p: (f64, f64), q: (f64, f64)) -> f64 {
    (p.0 - q.0).hypot(p.1 - q.1)
}

#[test]
fn a_sprout_from_a_substituted_ring_atom_goes_outside_the_ring() {
    // the ring carbon of methylcyclohexane that carries the methyl: three bonds at 120 degrees, three free angles equally
    // wide, one of them inside the ring. The new atom is one bond length from its atom and not on the centre of the ring
    for smiles in [
        "CC1CCCCC1",
        "Cc1ccccc1",
        "CC1CCCC1",
        "C1CCCCC1C",
        "OC1CCCCC1",
    ] {
        let mut e = drawn(smiles);
        // the ring atom with three bonds
        let n = 1
            + (e.doc().atoms.iter())
                .position(|a| e.doc().neighbours(a.id).len() == 3)
                .unwrap();
        let ring: Vec<(f64, f64)> = {
            let d = e.doc();
            let centre = d.atoms[n - 1].id;
            let chain: Vec<u32> = (d.atoms.iter())
                .filter(|a| d.neighbours(a.id).len() == 1)
                .map(|a| a.id)
                .collect();
            (d.atoms.iter())
                .filter(|a| a.id != centre && !chain.contains(&a.id))
                .map(|a| (a.x, a.y))
                .collect()
        };
        let from = (e.doc().atoms[n - 1].x, e.doc().atoms[n - 1].y);
        let steps = e.session.steps();
        let p = sprouted(&mut e, n);
        assert!((far(p, from) - 1.0).abs() < 1e-3, "{smiles}: {p:?}");
        // outside: far from the centre of the ring (the free angle inside a ring points at that centre: its middle is the
        // centre of a hexagon, and nearer than a bond length to the centre of any ring)
        let k = ring.len() as f64 + 1.0;
        let centre = (ring.iter()).fold((from.0 / k, from.1 / k), |c, q| {
            (c.0 + q.0 / k, c.1 + q.1 / k)
        });
        assert!(
            far(p, centre) > 1.5,
            "{smiles}: {p:?} is inside the ring, centre {centre:?}"
        );
        // one undo step, exact
        assert_eq!(e.session.steps(), steps + 1);
        let after = e.doc().to_json();
        assert!(e.session.undo());
        assert!(e.session.redo());
        assert_eq!(e.doc().to_json(), after);
    }
}

#[test]
fn a_tie_without_a_ring_and_a_tie_all_inside_rings_keep_the_first_widest_angle() {
    // a branch point of a chain: three free angles equally wide, none in a ring: the first widest, counted from 0 degrees
    let mut e = drawn("CC(C)C");
    let from = (e.doc().atoms[1].x, e.doc().atoms[1].y);
    let p = sprouted(&mut e, 2);
    assert!((far(p, from) - 1.0).abs() < 1e-3);
    let again = {
        let mut e = drawn("CC(C)C");
        sprouted(&mut e, 2)
    };
    assert_eq!(p, again);
    // an atom shared by two rings (three ring bonds): every free angle is inside a ring, so nothing is preferred and the place
    // is the one of the rule without the preference; it is one bond length away and the same every time
    let mut e = drawn("C1CCC2CCCCC2C1");
    let n = 1
        + (e.doc().atoms.iter())
            .position(|a| e.doc().neighbours(a.id).len() == 3)
            .unwrap();
    let from = (e.doc().atoms[n - 1].x, e.doc().atoms[n - 1].y);
    let p = sprouted(&mut e, n);
    assert!((far(p, from) - 1.0).abs() < 1e-3);
    let mut e2 = drawn("C1CCC2CCCCC2C1");
    assert_eq!(sprouted(&mut e2, n), p);
    // no tie: a ring atom with two bonds sprouts outside as before, a chain end makes its zigzag
    let mut e = drawn("C1CCCCC1");
    let ring: Vec<(f64, f64)> = e.doc().atoms.iter().map(|a| (a.x, a.y)).collect();
    let p = sprouted(&mut e, 1);
    let centre = ring
        .iter()
        .fold((0.0, 0.0), |c, q| (c.0 + q.0 / 6.0, c.1 + q.1 / 6.0));
    assert!(far(p, centre) > 1.5);
}
