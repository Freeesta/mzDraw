//! `core:align`: the structures that hold the named core are turned so that the core lies as in the structure it was named in.
//! Synthetic structures only.

use mzdraw::Editor;
use serde_json::{json, Value};

fn drawn(text: &str) -> Editor {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e
}

/// The ids of the atoms of the structure number `n` (from 0, in pool order).
fn piece(e: &Editor, n: usize) -> Vec<u32> {
    mzdraw::layout::pieces(e.doc())[n].clone()
}

/// The direction (degrees, 0 to 360) from the atom `a` to the atom `b`.
fn direction(e: &Editor, a: u32, b: u32) -> f64 {
    let (p, q) = (e.doc().atom(a).unwrap(), e.doc().atom(b).unwrap());
    (q.y - p.y).atan2(q.x - p.x).to_degrees().rem_euclid(360.0)
}

/// The places of the atoms, in pool order.
fn places(text: &str) -> Vec<(f64, f64)> {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e.doc().atoms.iter().map(|a| (a.x, a.y)).collect()
}

fn lengths(e: &Editor) -> Vec<f64> {
    let d = e.doc();
    (d.bonds.iter())
        .map(|b| {
            let (p, q) = (d.atom(b.a).unwrap(), d.atom(b.b).unwrap());
            (p.x - q.x).hypot(p.y - q.y)
        })
        .collect()
}

fn same_angle(a: f64, b: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    !(0.05..=359.95).contains(&d)
}

/// Three acids, the second and the third turned away by hand: acetic, propanoic and chloroacetic acid.
fn series() -> Editor {
    let mut e = drawn("CC(=O)O.CCC(=O)O.ClCC(=O)O");
    let (second, third) = (piece(&e, 1), piece(&e, 2));
    e.run_command("rotate:70", &json!({"atoms": second}))
        .unwrap();
    e.run_command("rotate:-135", &json!({"atoms": third}))
        .unwrap();
    e
}

#[test]
fn the_structures_that_hold_the_core_are_turned_to_it_in_one_undo_step() {
    let mut e = series();
    let (before, steps) = (e.doc().to_json(), e.session.steps());
    let (first, second, third) = (piece(&e, 0), piece(&e, 1), piece(&e, 2));
    let was = (lengths(&e), e.save("smiles").unwrap());
    let centre = |e: &Editor, ids: &[u32]| {
        let n = ids.len() as f64;
        ids.iter().fold((0.0, 0.0), |s, &i| {
            let a = e.doc().atom(i).unwrap();
            (s.0 + a.x / n, s.1 + a.y / n)
        })
    };
    // the core: the carboxyl group of the first acid, C(=O)O (its atoms 2, 3, 4 in the pool)
    let core = first[1..].to_vec();
    let (c2, c3) = (centre(&e, &second[2..]), centre(&e, &third[2..]));
    e.run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAligned", "2".to_string()));
    assert_eq!(e.session.steps(), steps + 1);
    // the carboxyl carbon to each oxygen points the same way in the three structures
    for k in [1, 2] {
        let want = direction(&e, first[1], first[1 + k]);
        assert!(same_angle(direction(&e, second[2], second[2 + k]), want));
        assert!(same_angle(direction(&e, third[2], third[2 + k]), want));
    }
    // a turn only: every bond as long as it was, the same structures, the first one where it was, the matched atoms of the
    // others about the centre they had
    for (l, w) in lengths(&e).iter().zip(&was.0) {
        assert!((l - w).abs() < 3e-4, "{l} {w}");
    }
    assert_eq!(e.save("smiles").unwrap(), was.1);
    let then = places(&before);
    let now = places(&e.doc().to_json());
    assert_eq!(now[..4], then[..4]);
    let (n2, n3) = (centre(&e, &second[2..]), centre(&e, &third[2..]));
    assert!((n2.0 - c2.0).abs() < 3e-4 && (n2.1 - c2.1).abs() < 3e-4);
    assert!((n3.0 - c3.0).abs() < 3e-4 && (n3.1 - c3.1).abs() < 3e-4);
    // one operation, `atoms.xy`; exact undo and redo; the log replays to the same bytes
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    assert_eq!(log.as_array().unwrap().last().unwrap()["op"], "atoms.xy");
    let turned = e.doc().to_json();
    e.undo();
    assert_eq!(e.doc().to_json(), before);
    e.redo();
    assert_eq!(e.doc().to_json(), turned);
    let mut again = mzdraw::Session::default();
    again.replay(&e.session.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), turned);
    // once more: every structure lies that way already, no undo step
    let steps = e.session.steps();
    e.run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert_eq!(e.said.0, "draw2.say.arrangedSame");
    assert_eq!((e.doc().to_json(), e.session.steps()), (turned, steps));
}

#[test]
fn a_structure_without_the_core_stays_and_the_page_uses_the_selection() {
    // ethanol has no carboxyl group: it does not move; the order of the names and a name given twice change nothing
    let mut e = drawn("CC(=O)O.CCO.CCC(=O)O");
    let (first, second, third) = (piece(&e, 0), piece(&e, 1), piece(&e, 2));
    e.run_command("rotate:40", &json!({"atoms": second}))
        .unwrap();
    e.run_command("rotate:100", &json!({"atoms": third}))
        .unwrap();
    let start = e.doc().to_json();
    let was = places(&start);
    let core = first[1..].to_vec();
    e.run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAligned", "1".to_string()));
    let now = places(&e.doc().to_json());
    assert_eq!(now[..7], was[..7], "the first and ethanol");
    assert_ne!(now[7..], was[7..]);
    let mut other = Editor::default();
    other.import(&start).unwrap();
    let mut mixed: Vec<u32> = core.iter().rev().copied().collect();
    mixed.push(core[0]);
    other
        .run_command("core:align", &json!({"atoms": mixed}))
        .unwrap();
    assert_eq!(other.doc().to_json(), e.doc().to_json());
    // the page: the selection is the core
    let mut page = Editor::default();
    page.import(&start).unwrap();
    page.over.sel_atoms = core.clone();
    page.core_align();
    assert_eq!(page.doc().to_json(), e.doc().to_json());
    assert_eq!(page.session.log_json(), other.session.log_json());
}

#[test]
fn a_piece_of_an_aromatic_ring_is_found_in_aromatic_rings_only_and_the_configuration_is_kept() {
    // the core: the ring carbon that carries the chain, its two ring neighbours and the first chain atom of toluene; found in
    // ethylbenzene, not in methylcyclohexane (its ring bonds are single)
    let mut e = drawn("Cc1ccccc1.CCc1ccccc1.CC1CCCCC1");
    let (first, second, third) = (piece(&e, 0), piece(&e, 1), piece(&e, 2));
    e.run_command("rotate:50", &json!({"atoms": second}))
        .unwrap();
    e.run_command("rotate:50", &json!({"atoms": third}))
        .unwrap();
    let was = places(&e.doc().to_json());
    let ring_next: Vec<u32> = (e.doc().bonds.iter())
        .filter(|b| b.a == first[1] || b.b == first[1])
        .map(|b| if b.a == first[1] { b.b } else { b.a })
        .collect();
    let mut core = vec![first[1]];
    core.extend(ring_next);
    e.run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAligned", "1".to_string()));
    let now = places(&e.doc().to_json());
    let n = first.len() + second.len();
    assert_eq!(now[n..], was[n..], "the cyclohexane stays");
    assert!(same_angle(
        direction(&e, second[2], second[1]),
        direction(&e, first[1], first[0])
    ));
    // a chiral structure turned to the core keeps its configuration (a turn is no mirror): the same SMILES, the guard silent
    let mut e = drawn("CC(=O)O.C[C@H](N)C(=O)O");
    let (first, second) = (piece(&e, 0), piece(&e, 1));
    e.run_command("rotate:95", &json!({"atoms": second}))
        .unwrap();
    let smiles = e.save("smiles").unwrap();
    e.run_command("core:align", &json!({"atoms": first[1..].to_vec()}))
        .unwrap();
    assert_eq!(e.said.0, "draw2.say.coreAligned");
    assert_eq!(e.save("smiles").unwrap(), smiles);
}

#[test]
fn what_is_no_core_is_refused_and_nothing_changes() {
    let mut e = series();
    let before = e.doc().to_json();
    let first = piece(&e, 0);
    let second = piece(&e, 1);
    let key = |e: &mut Editor, args: Value| e.run_command("core:align", &args).unwrap_err().key;
    // one atom, no atom (and nothing selected), atoms that are not joined, atoms of two structures, an atom that is not there
    assert_eq!(
        key(&mut e, json!({"atoms": [first[0]]})),
        "error.draw2.coreAtoms"
    );
    assert_eq!(key(&mut e, json!({})), "error.draw2.coreAtoms");
    assert_eq!(
        key(&mut e, json!({"atoms": [first[0], first[2]]})),
        "error.draw2.coreAtoms"
    );
    assert_eq!(
        key(&mut e, json!({"atoms": [first[0], second[0]]})),
        "error.draw2.coreAtoms"
    );
    assert_eq!(
        key(&mut e, json!({"atoms": [first[0], 999]})),
        "error.draw2.noAtom"
    );
    // a core no other structure holds: the C-Cl bond of the third acid
    let third = piece(&e, 2);
    assert_eq!(
        key(&mut e, json!({"atoms": third[..2].to_vec()})),
        "error.draw2.coreNone"
    );
    // objects are no part of a core: an invalid request
    assert_eq!(
        key(&mut e, json!({"atoms": first, "objects": [1]})),
        "error.draw2.request"
    );
    assert_eq!(e.doc().to_json(), before);
}

#[test]
fn the_request_route_gives_the_bytes_of_the_editor_and_a_dry_run_writes_nothing() {
    let e = series();
    let start = e.doc().to_json();
    let core = piece(&e, 0)[1..].to_vec();
    let command = json!({"command": "core:align", "args": {"atoms": core}});
    let req = json!({"import": start, "commands": [command], "out": "mzdraw"});
    let out = mzdraw::replay::replay(&req.to_string()).unwrap();
    let mut by_hand = Editor::default();
    by_hand.import(&start).unwrap();
    by_hand
        .run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert_eq!(out, by_hand.save("mzdraw").unwrap());
    let dry = json!({"import": start, "commands": [command], "dry_run": true});
    let r: Value =
        serde_json::from_str(&mzdraw::replay::replay(&dry.to_string()).unwrap()).unwrap();
    assert_eq!(
        (r["ok"].clone(), r["out"].clone()),
        (json!(true), Value::Null)
    );
}

#[test]
fn a_template_given_as_a_text_turns_every_structure_that_holds_it() {
    // a molfile of the carboxyl group with its own places: the acid carbon at the origin, the hydroxyl up, the carbonyl oxygen
    // to the right. No structure is the reference: the three acids are turned to it
    let template = "\n  template\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    1.0000    0.0000 O   0  0  0  0  0  0  0  0  0  0  0  0\n    1.0000    0.0000    0.0000 O   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0  0  0  0\n  1  3  2  0  0  0  0\nM  END\n";
    let mut e = series();
    let (before, steps) = (e.doc().to_json(), e.session.steps());
    let (atoms, smiles) = (e.doc().atoms.len(), e.save("smiles").unwrap());
    e.run_command("core:align", &json!({"template": template}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAligned", "3".to_string()));
    assert_eq!(e.session.steps(), steps + 1);
    // nothing of the template is added; the three carboxyl groups point the same way: the drawn angle between the two C-O
    // bonds is 120 degrees and the template's is 90, so each lies 15 degrees inside the template's
    assert_eq!(
        (e.doc().atoms.len(), e.save("smiles").unwrap()),
        (atoms, smiles)
    );
    for p in 0..3 {
        let ids = piece(&e, p);
        let n = ids.len();
        let (c, o_double, o_single) = (ids[n - 3], ids[n - 2], ids[n - 1]);
        assert!(
            same_angle(direction(&e, c, o_single), 105.0),
            "{}",
            direction(&e, c, o_single)
        );
        assert!(
            same_angle(direction(&e, c, o_double), 345.0),
            "{}",
            direction(&e, c, o_double)
        );
    }
    let turned = e.doc().to_json();
    e.undo();
    assert_eq!(e.doc().to_json(), before);
    // a SMILES as the template: its places are the layout of the library; deterministic, and a second run changes nothing
    let mut a = series();
    a.run_command("core:align", &json!({"template": "CC(=O)O"}))
        .unwrap();
    let mut b = series();
    b.run_command("core:align", &json!({"template": "CC(=O)O"}))
        .unwrap();
    assert_eq!(a.doc().to_json(), b.doc().to_json());
    assert_ne!(a.doc().to_json(), before);
    let steps = a.session.steps();
    a.run_command("core:align", &json!({"template": "CC(=O)O"}))
        .unwrap();
    assert_eq!(
        (a.said.0, a.session.steps()),
        ("draw2.say.arrangedSame", steps)
    );
    // the request route gives the same bytes
    let req = json!({"import": before, "commands": [{"command": "core:align", "args": {"template": template}}], "out": "mzdraw"});
    assert_eq!(mzdraw::replay::replay(&req.to_string()).unwrap(), {
        let mut again = Editor::default();
        again.import(&turned).unwrap();
        again.save("mzdraw").unwrap()
    });
    // what is no template, and a template no structure holds
    let key = |e: &mut Editor, args: Value| e.run_command("core:align", &args).unwrap_err().key;
    let mut e = series();
    for bad in ["not a structure )(", "C", "CCO.CC", "CC>>CO"] {
        assert_eq!(
            key(&mut e, json!({"template": bad})),
            "error.draw2.coreTemplate",
            "{bad}"
        );
    }
    assert_eq!(
        key(&mut e, json!({"template": "c1ccccc1"})),
        "error.draw2.coreNone"
    );
    assert_eq!(
        key(&mut e, json!({"template": "CC", "atoms": [1, 2]})),
        "error.draw2.request"
    );
    assert_eq!(key(&mut e, json!({"template": ""})), "error.draw2.request");
    assert_eq!(key(&mut e, json!({"template": 5})), "error.draw2.request");
    assert_eq!(e.doc().to_json(), before);
}

#[test]
fn a_core_that_occurs_more_than_once_uses_the_occurrence_that_fits_best_and_says_so() {
    // malonic acid has two carboxyl groups: the one that fits best after its turn is used, and the answer says that one
    // structure held the core more than once
    let mut e = drawn("CC(=O)O.OC(=O)CC(=O)O");
    let (first, second) = (piece(&e, 0), piece(&e, 1));
    e.run_command("rotate:80", &json!({"atoms": second}))
        .unwrap();
    let start = e.doc().to_json();
    e.run_command("core:align", &json!({"atoms": first[1..].to_vec()}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAlignedSeveral", "1, 1".to_string()));
    // one of the two groups points as the reference does
    let want = [
        direction(&e, first[1], first[2]),
        direction(&e, first[1], first[3]),
    ];
    let groups = [
        [second[1], second[2], second[0]],
        [second[4], second[5], second[6]],
    ];
    let lies = groups.iter().any(|g| {
        same_angle(direction(&e, g[0], g[1]), want[0])
            && same_angle(direction(&e, g[0], g[2]), want[1])
    });
    assert!(lies);
    // deterministic: the same choice every time
    let mut again = Editor::default();
    again.import(&start).unwrap();
    again
        .run_command("core:align", &json!({"atoms": first[1..].to_vec()}))
        .unwrap();
    assert_eq!(again.doc().to_json(), e.doc().to_json());
}

#[test]
fn a_ring_core_is_laid_on_the_reference_ring_whatever_way_the_search_numbered_it() {
    // two toluenes, the second turned by 77 degrees. The core is the whole first one: a ring with its methyl lies on itself in
    // two ways (the mirror), and the search gives only one of them for the second structure. Every way is tried, so the second
    // comes back to the way it lay before it was turned (a perfect fit), not to a mirror's poor fit
    let mut e = drawn("Cc1ccccc1.Cc1ccccc1");
    let (first, second) = (piece(&e, 0), piece(&e, 1));
    let home = places(&e.doc().to_json());
    e.run_command("rotate:77", &json!({"atoms": second}))
        .unwrap();
    e.run_command("core:align", &json!({"atoms": first}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAligned", "1".to_string()));
    // (it turns about the centre of its matched atoms, `rotate` about the centre of its box: the places are compared about
    // the centre of the structure, atom by atom)
    let about = |pts: &[(f64, f64)]| {
        let n = pts.len() as f64;
        let c = pts
            .iter()
            .fold((0.0, 0.0), |c, p| (c.0 + p.0 / n, c.1 + p.1 / n));
        pts.iter()
            .map(|p| (p.0 - c.0, p.1 - c.1))
            .collect::<Vec<_>>()
    };
    let now = places(&e.doc().to_json());
    assert_eq!(now[..7], home[..7], "the reference does not move");
    for (p, q) in about(&now[7..]).iter().zip(&about(&home[7..])) {
        assert!(
            (p.0 - q.0).abs() < 5e-4 && (p.1 - q.1).abs() < 5e-4,
            "{p:?} {q:?}"
        );
    }
    // the ring alone as the core (twelve ways to lay it on itself), on structures with other substituents: toluene the
    // reference, ethylbenzene and chlorobenzene turned away. Each ring ends exactly on the shape of the reference ring: the
    // same places about its centre, whichever atom took which place
    let mut e = drawn("Cc1ccccc1.CCc1ccccc1.Clc1ccccc1");
    let (first, second, third) = (piece(&e, 0), piece(&e, 1), piece(&e, 2));
    e.run_command("rotate:47", &json!({"atoms": second}))
        .unwrap();
    e.run_command("rotate:-161", &json!({"atoms": third}))
        .unwrap();
    let was = lengths(&e);
    e.run_command("core:align", &json!({"atoms": first[1..].to_vec()}))
        .unwrap();
    assert_eq!(e.said, ("draw2.say.coreAligned", "2".to_string()));
    let shape = |ids: &[u32]| {
        let pts: Vec<(f64, f64)> = (ids.iter())
            .map(|&i| e.doc().atom(i).map(|a| (a.x, a.y)).unwrap())
            .collect();
        let n = pts.len() as f64;
        let c = pts
            .iter()
            .fold((0.0, 0.0), |c, p| (c.0 + p.0 / n, c.1 + p.1 / n));
        pts.iter()
            .map(|p| (p.0 - c.0, p.1 - c.1))
            .collect::<Vec<_>>()
    };
    let want = shape(&first[1..]);
    for ring in [&second[2..], &third[1..]] {
        for p in shape(ring) {
            let near = want
                .iter()
                .any(|q| (p.0 - q.0).abs() < 6e-4 && (p.1 - q.1).abs() < 6e-4);
            assert!(near, "{p:?} is on no corner of the reference ring {want:?}");
        }
    }
    for (l, w) in lengths(&e).iter().zip(&was) {
        assert!((l - w).abs() < 3e-4);
    }
    // the least turn of the equally good ones: a ring that already lies on the reference's is not turned at all
    let mut e = drawn("Cc1ccccc1.Cc1ccccc1");
    let first = piece(&e, 0);
    let steps = e.session.steps();
    e.run_command("core:align", &json!({"atoms": first[1..].to_vec()}))
        .unwrap();
    assert_eq!(
        (e.said.0, e.session.steps()),
        ("draw2.say.arrangedSame", steps)
    );
}

#[test]
fn a_request_never_uses_the_selection_and_a_template_with_a_drawn_hydrogen_is_no_template() {
    // atoms selected in the session: the page's button uses them, a request with no atoms named does not
    let mut e = series();
    let before = e.doc().to_json();
    e.over.sel_atoms = piece(&e, 0)[1..].to_vec();
    for args in [json!({}), json!({"atoms": []})] {
        let err = e.run_command("core:align", &args).unwrap_err();
        assert_eq!(err.key, "error.draw2.coreAtoms", "{args}");
        assert_eq!(e.doc().to_json(), before);
    }
    let req = json!({"import": before, "commands": ["core:align"], "out": "mzdraw"});
    let err = mzdraw::replay::replay(&req.to_string()).unwrap_err();
    assert_eq!(err.key, "error.draw2.coreAtoms");
    e.core_align();
    assert_ne!(
        e.doc().to_json(),
        before,
        "the page's button turns to the selection"
    );
    // a template that holds a hydrogen drawn as an atom: the search folds it into its neighbour, so it is no template
    let mut e = series();
    let err = e
        .run_command("core:align", &json!({"template": "[H]C(=O)O"}))
        .unwrap_err();
    assert_eq!(err.key, "error.draw2.coreTemplate");
}

/// Two copies of one structure, the second drawn as the mirror image of the first (flipped left to right about its centre)
/// and turned by 40 degrees.
fn mirrored_pair(smiles: &str) -> Editor {
    let mut e = drawn(&format!("{smiles}.{smiles}"));
    let second = piece(&e, 1);
    e.run_command("flip", &json!({"atoms": second, "axis": "h"}))
        .unwrap();
    e.run_command("rotate:40", &json!({"atoms": second}))
        .unwrap();
    e
}

/// The largest distance between an atom of the second structure and the atom of the first it stands for, after the second is
/// shifted so that the centres of the two agree (0 when the second is drawn exactly as the first).
fn misfit(e: &Editor) -> f64 {
    let (a, b) = (piece(e, 0), piece(e, 1));
    let at = |ids: &[u32]| -> Vec<(f64, f64)> {
        ids.iter()
            .map(|&i| e.doc().atom(i).map(|a| (a.x, a.y)).unwrap())
            .collect()
    };
    let (p, q) = (at(&a), at(&b));
    let n = p.len() as f64;
    let mid = |v: &[(f64, f64)]| {
        v.iter()
            .fold((0.0, 0.0), |s, t| (s.0 + t.0 / n, s.1 + t.1 / n))
    };
    let (cp, cq) = (mid(&p), mid(&q));
    p.iter()
        .zip(&q)
        .map(|(s, t)| ((s.0 - cp.0) - (t.0 - cq.0)).hypot((s.1 - cp.1) - (t.1 - cq.1)))
        .fold(0.0, f64::max)
}

#[test]
fn a_mirror_image_is_flipped_to_the_core_only_when_asked() {
    // no centre with wedges: 2-chloropropan-1-ol twice, the second as the mirror image
    let start = mirrored_pair("CC(Cl)CO");
    let core = piece(&start, 0);
    // without `mirror` (and with `mirror` false) the second is only turned: it cannot be laid on the first
    let mut turned = mirrored_pair("CC(Cl)CO");
    turned
        .run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    assert!(misfit(&turned) > 0.1, "{}", misfit(&turned));
    let mut off = mirrored_pair("CC(Cl)CO");
    off.run_command("core:align", &json!({"atoms": core, "mirror": false}))
        .unwrap();
    assert_eq!(off.doc().to_json(), turned.doc().to_json());
    // with `mirror` it is flipped and turned: drawn exactly as the first, where it stood, every bond as long as before
    let mut e = mirrored_pair("CC(Cl)CO");
    let (before, steps, was) = (e.doc().to_json(), e.session.steps(), lengths(&e));
    e.run_command("core:align", &json!({"atoms": core, "mirror": true}))
        .unwrap();
    assert!(misfit(&e) < 1e-3, "{}", misfit(&e));
    assert_eq!(
        e.said,
        ("draw2.say.coreAlignedMirrored", "1, 1".to_string())
    );
    for (l, w) in lengths(&e).iter().zip(&was) {
        assert!((l - w).abs() < 1e-3);
    }
    // the reference did not move; one undo step with one `atoms.xy`, undone and redone exactly, the log replaying
    for &id in &core {
        let (a, b) = (e.doc().atom(id).unwrap(), start.doc().atom(id).unwrap());
        assert_eq!((a.x, a.y), (b.x, b.y));
    }
    assert_eq!(e.session.steps(), steps + 1);
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    assert_eq!(log.as_array().unwrap().last().unwrap()["op"], "atoms.xy");
    let done = e.doc().to_json();
    e.undo();
    assert_eq!(e.doc().to_json(), before);
    e.redo();
    assert_eq!(e.doc().to_json(), done);
    let mut again = mzdraw::Session::default();
    again.replay(&e.session.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), done);
    // a second run finds it lying that way: no step
    e.run_command("core:align", &json!({"atoms": core, "mirror": true}))
        .unwrap();
    assert_eq!(e.said.0, "draw2.say.arrangedSame");
    assert_eq!(e.session.steps(), steps + 1);
}

#[test]
fn a_flip_turns_the_wedges_over_and_keeps_every_configuration() {
    // alanine twice; the flip by hand of the second makes it the other enantiomer, drawn as the mirror image
    let mut e = mirrored_pair("C[C@H](N)C(=O)O");
    let (before, steps, smiles) = (
        e.doc().to_json(),
        e.session.steps(),
        e.save("smiles").unwrap(),
    );
    let second = piece(&e, 1);
    let wedges = |e: &Editor| -> Vec<u8> {
        (e.doc().bonds.iter())
            .filter(|b| second.contains(&b.a))
            .map(|b| b.s)
            .collect()
    };
    let was = wedges(&e);
    assert!(was.iter().any(|&s| s == 1 || s == 2), "a wedge is drawn");
    // the skeleton without its hydrogen and wedges is the core: the second is flipped onto the first
    let core = piece(&e, 0);
    e.run_command("core:align", &json!({"atoms": core, "mirror": true}))
        .unwrap();
    assert!(misfit(&e) < 1e-3, "{}", misfit(&e));
    // each wedge of the flipped structure is turned over, so both structures are the compounds they were
    let now = wedges(&e);
    for (w, n) in was.iter().zip(&now) {
        assert_eq!(*n, if matches!(w, 1 | 2) { 3 - w } else { *w });
    }
    assert_eq!(e.save("smiles").unwrap(), smiles);
    // one undo step (the places and the wedges together), exact; the log replays
    assert_eq!(e.session.steps(), steps + 1);
    let done = e.doc().to_json();
    let mut again = mzdraw::Session::default();
    again.replay(&e.session.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), done);
    e.undo();
    assert_eq!(e.doc().to_json(), before);
}

#[test]
fn a_core_that_is_its_own_mirror_image_never_flips_and_a_bad_mirror_is_refused() {
    // the carboxyl group fits as well flipped as not: `mirror` changes nothing of the turn of the three acids
    let core = piece(&series(), 0)[1..].to_vec();
    let (mut plain, mut asked) = (series(), series());
    plain
        .run_command("core:align", &json!({"atoms": core}))
        .unwrap();
    asked
        .run_command("core:align", &json!({"atoms": core, "mirror": true}))
        .unwrap();
    assert_eq!(asked.doc().to_json(), plain.doc().to_json());
    assert_eq!(asked.said, plain.said);
    // a template takes `mirror` too; the request route gives the editor's bytes
    let e = mirrored_pair("CC(Cl)CO");
    let start = e.doc().to_json();
    let command = json!({"command": "core:align", "args": {"atoms": piece(&e, 0), "mirror": true}});
    let req = json!({"import": start, "commands": [command], "out": "mzdraw"});
    let mut by_hand = mirrored_pair("CC(Cl)CO");
    by_hand
        .run_command(
            "core:align",
            &json!({"atoms": piece(&e, 0), "mirror": true}),
        )
        .unwrap();
    assert_eq!(
        mzdraw::replay::replay(&req.to_string()).unwrap(),
        by_hand.save("mzdraw").unwrap()
    );
    let mut t = mirrored_pair("CC(Cl)CO");
    t.run_command(
        "core:align",
        &json!({"template": "CC(Cl)CO", "mirror": true}),
    )
    .unwrap();
    assert!(misfit(&t) < 1e-3, "{}", misfit(&t));
    // `mirror` that is no boolean is no request, with atoms or with a template; nothing changes
    let mut bad = mirrored_pair("CC(Cl)CO");
    let was = bad.doc().to_json();
    for args in [
        json!({"atoms": piece(&e, 0), "mirror": "yes"}),
        json!({"atoms": piece(&e, 0), "mirror": 1}),
        json!({"template": "CC(Cl)CO", "mirror": null}),
    ] {
        let err = bad.run_command("core:align", &args).unwrap_err();
        assert_eq!(err.key, "error.draw2.request", "{args}");
    }
    assert_eq!(bad.doc().to_json(), was);
}
