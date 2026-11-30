//! Clean-up of a drawing (arch-std-15): the operation `atoms.xy` (places given atom by atom, exact undo) and the command `clean`
//! (the 2D layout of `mzlab-mol` on the selected atoms or on every structure, the rest held in place, one undo step, the
//! configuration kept). Synthetic structures only.

use mzdraw::editor::{CHANGED, CTRL, HANDLED};
use mzdraw::{Document, Editor, Op, Session};
use serde_json::{json, Value};

fn drawn(smiles: &str) -> Editor {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    e
}

fn at(e: &Editor, id: u32) -> (f64, f64) {
    let a = e.doc().atom(id).unwrap();
    (a.x, a.y)
}

fn bond_lengths(d: &Document) -> Vec<f64> {
    (d.bonds.iter())
        .map(|b| {
            let (p, q) = (d.atom(b.a).unwrap(), d.atom(b.b).unwrap());
            (p.x - q.x).hypot(p.y - q.y)
        })
        .collect()
}

fn least_distance(d: &Document) -> f64 {
    let mut least = f64::INFINITY;
    for (i, p) in d.atoms.iter().enumerate() {
        for q in &d.atoms[i + 1..] {
            least = least.min((p.x - q.x).hypot(p.y - q.y));
        }
    }
    least
}

fn centre(d: &Document) -> (f64, f64) {
    let n = d.atoms.len() as f64;
    let s = (d.atoms.iter()).fold((0.0, 0.0), |s, a| (s.0 + a.x, s.1 + a.y));
    (s.0 / n, s.1 / n)
}

fn clean(e: &mut Editor, args: Value) {
    e.run_command("clean", &args).unwrap();
}

/// A drawing pulled out of shape with existing commands: turned as a whole, then some atoms pushed aside.
fn distorted(smiles: &str, pushed: &[u32]) -> Editor {
    let mut e = drawn(smiles);
    e.run_command("rotate:17", &json!({})).unwrap();
    for (k, id) in pushed.iter().enumerate() {
        let shift = format!("nudge:{},{}", 0.35 + 0.1 * k as f64, -0.3);
        e.run_command(&shift, &json!({"atoms": [id]})).unwrap();
    }
    e
}

#[test]
fn atoms_xy_puts_each_atom_at_its_place_and_undo_gives_the_identical_document() {
    let mut s = Session::default();
    s.replay(r#"[{"op":"chain","n":4,"x":0,"y":0}]"#).unwrap();
    let before = s.doc.to_json();
    let ids: Vec<u32> = s.doc.atoms.iter().map(|a| a.id).collect();
    // more digits than the document keeps: rounded to four decimals, in the document and in the log
    let op = Op::AtomsXy {
        atoms: vec![ids[2], ids[0]],
        xy: vec![(1.234_56, -2.000_04), (7.0, 0.5)],
    };
    s.run(&[op]).unwrap();
    let place = |s: &Session, id: u32| {
        let a = s.doc.atom(id).unwrap();
        (a.x, a.y)
    };
    assert_eq!(place(&s, ids[2]), (1.2346, -2.0));
    assert_eq!(place(&s, ids[0]), (7.0, 0.5));
    assert!(
        s.log_json().ends_with(&format!(
            r#"{{"op":"atoms.xy","atoms":[{},{}],"xy":[[1.2346,-2.0],[7.0,0.5]]}}]"#,
            ids[2], ids[0]
        )),
        "{}",
        s.log_json()
    );
    let after = s.doc.to_json();
    // the log replays to the same bytes
    let mut again = Session::default();
    again.replay(&s.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), after);
    // exact undo, exact redo
    assert!(s.undo());
    assert_eq!(s.doc.to_json(), before);
    assert!(s.redo());
    assert_eq!(s.doc.to_json(), after);
    // the text form reads back to the same operation
    let text = r#"{"op":"atoms.xy","atoms":[1,2],"xy":[[0.5,1],[2,-3.25]]}"#;
    let op = Op::parse(&serde_json::from_str(text).unwrap()).unwrap();
    assert_eq!(
        op,
        Op::AtomsXy {
            atoms: vec![1, 2],
            xy: vec![(0.5, 1.0), (2.0, -3.25)]
        }
    );
}

#[test]
fn atoms_xy_places_a_long_list_of_atoms_as_it_places_a_short_one() {
    // more than 16 atoms: the operation looks the atoms up through an index of the pool, not one by one. Forty atoms placed in
    // an order that is not the pool's, each at its own place; the same places given one atom per operation give the same bytes
    let mut s = Session::default();
    s.replay(r#"[{"op":"chain","n":39,"x":0,"y":0}]"#).unwrap();
    let before = s.doc.to_json();
    let mut ids: Vec<u32> = s.doc.atoms.iter().map(|a| a.id).collect();
    assert_eq!(ids.len(), 40);
    ids.reverse();
    ids.swap(3, 29);
    let xy: Vec<(f64, f64)> = (ids.iter())
        .map(|id| (f64::from(*id) * 0.37 - 5.0, 12.5 - f64::from(*id) * 1.01))
        .collect();
    let mut one_by_one = Session::default();
    one_by_one
        .replay(r#"[{"op":"chain","n":39,"x":0,"y":0}]"#)
        .unwrap();
    for (id, p) in ids.iter().zip(&xy) {
        one_by_one
            .run(&[Op::AtomsXy {
                atoms: vec![*id],
                xy: vec![*p],
            }])
            .unwrap();
    }
    s.run(&[Op::AtomsXy {
        atoms: ids.clone(),
        xy: xy.clone(),
    }])
    .unwrap();
    assert_eq!(s.doc.to_json(), one_by_one.doc.to_json());
    for (id, p) in ids.iter().zip(&xy) {
        let a = s.doc.atom(*id).unwrap();
        let r = |v: f64| (v * 1e4).round() / 1e4;
        assert_eq!((a.x, a.y), (r(p.0), r(p.1)), "atom {id}");
    }
    // one undo step for the forty, exact; in a long list too an atom twice or an unknown atom refuses the whole and changes nothing
    assert!(s.undo());
    assert_eq!(s.doc.to_json(), before);
    let mut twice = ids.clone();
    twice[20] = twice[5];
    let e = s
        .run(&[Op::AtomsXy {
            atoms: twice.clone(),
            xy: xy.clone(),
        }])
        .unwrap_err();
    assert_eq!((e.key, e.id), ("error.draw2.atomsXy", twice[5]));
    let mut unknown = ids.clone();
    unknown[33] = 9999;
    let e = s.run(&[Op::AtomsXy { atoms: unknown, xy }]).unwrap_err();
    assert_eq!((e.key, e.id), ("error.draw2.noAtom", 9999));
    assert_eq!(s.doc.to_json(), before);
}

#[test]
fn atoms_xy_refuses_what_has_no_single_meaning_and_changes_nothing() {
    let mut s = Session::default();
    s.replay(r#"[{"op":"chain","n":3,"x":0,"y":0}]"#).unwrap();
    let before = s.doc.to_json();
    let ids: Vec<u32> = s.doc.atoms.iter().map(|a| a.id).collect();
    let run = |s: &mut Session, atoms: Vec<u32>, xy: Vec<(f64, f64)>| {
        let e = s.run(&[Op::AtomsXy { atoms, xy }]).unwrap_err();
        (e.key, e.id)
    };
    let p = (1.0, 1.0);
    // no atom, lists of another length, an atom twice, an atom that is not there, a place out of range
    assert_eq!(run(&mut s, vec![], vec![]), ("error.draw2.atomsXy", 0));
    assert_eq!(
        run(&mut s, vec![ids[0], ids[1]], vec![p]),
        ("error.draw2.atomsXy", 0)
    );
    assert_eq!(
        run(&mut s, vec![ids[0]], vec![p, p]),
        ("error.draw2.atomsXy", 0)
    );
    assert_eq!(
        run(&mut s, vec![ids[1], ids[0], ids[1]], vec![p, p, p]),
        ("error.draw2.atomsXy", ids[1])
    );
    assert_eq!(
        run(&mut s, vec![ids[0], 999], vec![p, p]),
        ("error.draw2.noAtom", 999)
    );
    assert_eq!(
        run(&mut s, vec![ids[0]], vec![(2e6, 0.0)]),
        ("error.draw2.coordinate", 0)
    );
    // a place that is no number (the text form cannot write one, an operation built in code can): refused as out of range
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            run(&mut s, vec![ids[0]], vec![(bad, 0.0)]),
            ("error.draw2.coordinate", 0)
        );
        assert_eq!(
            run(&mut s, vec![ids[1], ids[0]], vec![(0.0, 1.0), (1.0, bad)]),
            ("error.draw2.coordinate", 0)
        );
    }
    assert_eq!(s.doc.to_json(), before);
    // the text form: a pair that is not two numbers, or a missing list, is no operation
    for bad in [
        r#"{"op":"atoms.xy","atoms":[1],"xy":[[1]]}"#,
        r#"{"op":"atoms.xy","atoms":[1],"xy":[[1,2,3]]}"#,
        r#"{"op":"atoms.xy","atoms":[1],"xy":[["1",2]]}"#,
        r#"{"op":"atoms.xy","atoms":[1],"xy":[1,2]}"#,
        r#"{"op":"atoms.xy","atoms":[1]}"#,
        r#"{"op":"atoms.xy","xy":[[1,2]]}"#,
    ] {
        assert!(
            Op::parse(&serde_json::from_str(bad).unwrap()).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_drawing_out_of_shape_is_cleaned_in_one_undo_step_where_it_was() {
    for (smiles, pushed) in [
        ("c1ccccc1CC(=O)O", vec![2, 8]),
        ("CCO.c1ccccc1", vec![1, 5]),
        ("CC(C)CC1CCCCC1", vec![3]),
    ] {
        let mut e = distorted(smiles, &pushed);
        let before = e.doc().to_json();
        let (was, steps) = (centre(e.doc()), e.session.steps());
        assert!(
            bond_lengths(e.doc()).iter().any(|l| (l - 1.0).abs() > 0.05),
            "{smiles}: out of shape"
        );
        clean(&mut e, json!({}));
        // every bond one bond length, no two atoms on each other
        for l in bond_lengths(e.doc()) {
            assert!((l - 1.0).abs() < 1e-3, "{smiles}: a bond of {l}");
        }
        assert!(least_distance(e.doc()) > 0.5, "{smiles}");
        // one undo step, which gives the identical document back
        assert_eq!(e.session.steps(), steps + 1, "{smiles}");
        let cleaned = e.doc().to_json();
        e.undo();
        assert_eq!(e.doc().to_json(), before, "{smiles}");
        e.redo();
        assert_eq!(e.doc().to_json(), cleaned, "{smiles}");
        // where it was: the centre of the atoms has not left (the pushed atoms moved it a little)
        let now = centre(e.doc());
        assert!(
            (now.0 - was.0).hypot(now.1 - was.1) < 0.5,
            "{smiles}: {was:?} to {now:?}"
        );
        // clean already: nothing changes, no undo step, and the line says so
        clean(&mut e, json!({}));
        assert_eq!(e.doc().to_json(), cleaned, "{smiles}");
        assert_eq!(e.session.steps(), steps + 1, "{smiles}");
        assert_eq!(e.said.0, "draw2.say.cleanSame");
    }
}

#[test]
fn two_atoms_on_each_other_are_apart_after_a_clean_up() {
    let mut e = drawn("CC(C)CC(C)C");
    let (x, y) = at(&e, 2);
    // atom 6 put exactly on atom 2
    e.session
        .run(&[Op::AtomsXy {
            atoms: vec![6],
            xy: vec![(x, y)],
        }])
        .unwrap();
    assert_eq!(least_distance(e.doc()), 0.0);
    clean(&mut e, json!({}));
    assert!(least_distance(e.doc()) > 0.8, "{}", least_distance(e.doc()));
}

#[test]
fn the_named_atoms_are_cleaned_and_every_other_atom_stays_exactly_in_place() {
    // a ring with a chain: the chain is pulled out of shape, the ring is not named
    let mut e = drawn("c1ccccc1CCCC");
    for id in [8, 9, 10] {
        e.run_command("nudge:0.3,0.45", &json!({"atoms": [id]}))
            .unwrap();
    }
    let ring: Vec<(u32, (f64, f64))> = (1..=7).map(|id| (id, at(&e, id))).collect();
    let chain = [8, 9, 10];
    clean(&mut e, json!({"atoms": chain}));
    for (id, p) in &ring {
        assert_eq!(at(&e, *id), *p, "atom {id} was not named");
    }
    for l in bond_lengths(e.doc()) {
        assert!((l - 1.0).abs() < 1e-3, "a bond of {l}");
    }
    assert_eq!(e.said, ("draw2.say.cleaned", "3".to_string()));
    // the log has one `atoms.xy` with the atoms that moved, and no other atom
    let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
    let last = log.as_array().unwrap().last().unwrap();
    assert_eq!(last["op"], "atoms.xy");
    assert_eq!(last["atoms"], json!(chain));
    // the order of the names and a name given twice change nothing
    let mut other = drawn("c1ccccc1CCCC");
    for id in [8, 9, 10] {
        other
            .run_command("nudge:0.3,0.45", &json!({"atoms": [id]}))
            .unwrap();
    }
    clean(&mut other, json!({"atoms": [10, 8, 9, 8]}));
    assert_eq!(other.doc().to_json(), e.doc().to_json());
    // the page: the selection is what is cleaned (Ctrl+L), and with nothing selected every structure
    let mut page = drawn("c1ccccc1CCCC");
    for id in [8, 9, 10] {
        page.run_command("nudge:0.3,0.45", &json!({"atoms": [id]}))
            .unwrap();
    }
    page.over.sel_atoms = chain.to_vec();
    let f = page.key("l", CTRL);
    assert_eq!(f & (HANDLED | CHANGED), HANDLED | CHANGED);
    assert_eq!(page.doc().to_json(), e.doc().to_json());
    assert_eq!(page.session.log_json(), e.session.log_json());
}

#[test]
fn the_configuration_drawn_is_the_configuration_after_a_clean_up() {
    // centres, double bonds, ring centres, both together; a turn and a push first, then a mirror of part of the drawing (which
    // changes the drawn configuration: the clean-up keeps the one it finds, it does not restore an older one)
    for smiles in [
        "C[C@H](N)C(=O)O",
        "C[C@@H](N)C(=O)O",
        "C/C=C/C[C@H](N)C(=O)O",
        r"C/C=C\C[C@H](N)C(=O)O",
        "O[C@H]1CC[C@@H](N)CC1C",
        "C[C@H](F)[C@H](Cl)[C@@H](Br)CC",
        "CC(C)/C=C/C(=O)N[C@H]1CC[C@H](CC1)/C=C/C",
    ] {
        let mut e = distorted(smiles, &[2, 4]);
        let drawn_as = e.save("smiles").unwrap();
        clean(&mut e, json!({}));
        assert_eq!(e.save("smiles").unwrap(), drawn_as, "{smiles}");
        assert_ne!(e.said.0, "draw2.say.stereoChanged", "{smiles}");
        for l in bond_lengths(e.doc()) {
            assert!((l - 1.0).abs() < 1e-3, "{smiles}: a bond of {l}");
        }
        // the request arm says the same
        let req = json!({
            "import": distorted(smiles, &[2, 4]).doc().to_json(),
            "commands": ["clean"],
            "expect": [{"stereo": "kept"}],
        });
        let r: Value =
            serde_json::from_str(&mzdraw::replay::replay(&req.to_string()).unwrap()).unwrap();
        assert_eq!(r["ok"], json!(true), "{smiles}: {r}");
    }
}

#[test]
fn a_centre_laid_out_the_other_way_round_has_its_wedges_turned_over() {
    // two centres; the two end neighbours of the first (atoms 1 and 3) change places by hand: that centre is drawn the other way
    // round (its other configuration), the second is not. The layout puts the neighbours of both back in one order, so no turn
    // or mirror of the whole fits both: a wedge is turned over in the same step and the configuration stays the drawn one
    let mut found = 0;
    for smiles in [
        "C[C@H](F)[C@H](Cl)CC",
        "C[C@@H](F)[C@H](Cl)CC",
        "C[C@H](F)[C@@H](Cl)CC",
        "C[C@H](N)C[C@H](O)CC",
    ] {
        let mut e = drawn(smiles);
        let (p, q) = (at(&e, 1), at(&e, 3));
        e.session
            .run(&[Op::AtomsXy {
                atoms: vec![1, 3],
                xy: vec![q, p],
            }])
            .unwrap();
        e.run_command("nudge:0.3,0.2", &json!({"atoms": [6]}))
            .unwrap();
        let drawn_as = e.save("smiles").unwrap();
        assert_ne!(drawn_as, drawn(smiles).save("smiles").unwrap(), "{smiles}");
        let wedges = |e: &Editor| -> Vec<u8> { e.doc().bonds.iter().map(|b| b.s).collect() };
        let (before, undo_to) = (wedges(&e), e.doc().to_json());
        clean(&mut e, json!({}));
        assert_eq!(e.save("smiles").unwrap(), drawn_as, "{smiles}");
        for l in bond_lengths(e.doc()) {
            assert!((l - 1.0).abs() < 1e-3, "{smiles}: a bond of {l}");
        }
        if wedges(&e) != before {
            found += 1;
            assert_eq!(e.said.0, "draw2.say.cleanedWedges", "{smiles}");
            let log: Value = serde_json::from_str(&e.session.log_json()).unwrap();
            let last = log.as_array().unwrap().last().unwrap();
            assert_eq!(last["op"], "bond.set", "{smiles}");
            // one undo step for the places and the wedge together
            e.undo();
            assert_eq!(e.doc().to_json(), undo_to, "{smiles}");
        }
    }
    assert_eq!(found, 4, "every one of these needs a wedge turned over");
}

#[test]
fn objects_never_move_and_an_anchored_arrow_follows_its_structure() {
    let mut e = drawn("CCO.CC=O");
    let ops = r#"[{"op":"obj.add","t":"text","x":9,"y":9,"text":"note"},{"op":"obj.add","t":"arrow","x":2.6,"y":0,"x2":3.6,"y2":0}]"#;
    e.session.replay(ops).unwrap();
    let arrow = e.doc().objects.last().unwrap().id;
    e.run_command("pathway:anchor", &json!({"arrow": arrow}))
        .unwrap();
    assert!(e.doc().object(arrow).unwrap().from != 0);
    e.run_command("nudge:0.4,0.9", &json!({"atoms": [3]}))
        .unwrap();
    let text = e.doc().objects[0].clone();
    clean(&mut e, json!({}));
    assert_eq!(e.doc().objects[0], text, "a text is no part of a clean-up");
    // `objects` in the arguments is an invalid request, an unknown atom a keyed refusal; neither changes the drawing
    let before = e.doc().to_json();
    let err = e
        .run_command("clean", &json!({"objects": [arrow]}))
        .unwrap_err();
    assert_eq!(err.key, "error.draw2.request");
    let err = e
        .run_command("clean", &json!({"atoms": [999]}))
        .unwrap_err();
    assert_eq!((err.key, err.id), ("error.draw2.noAtom", 999));
    assert_eq!(e.doc().to_json(), before);
    // the replay of the log gives the same bytes (the route operations of the arrow are in the log)
    let mut again = Session::default();
    again.replay(&e.session.log_json()).unwrap();
    assert_eq!(again.doc.to_json(), e.doc().to_json());
}

#[test]
fn a_label_is_one_atom_of_the_clean_up_and_an_empty_drawing_is_clean() {
    let mut e = Editor::default();
    clean(&mut e, json!({}));
    assert_eq!(e.said.0, "draw2.say.cleanSame");
    // an abbreviation is not expanded: the labelled atom is placed as one atom and keeps its label
    let mut e = drawn("c1ccccc1CC");
    e.session
        .replay(r#"[{"op":"atom.set","id":8,"lab":"OMe"}]"#)
        .unwrap();
    e.run_command("nudge:0.4,0.4", &json!({"atoms": [8]}))
        .unwrap();
    clean(&mut e, json!({}));
    assert_eq!(e.doc().atom(8).unwrap().lab, "OMe");
    assert_eq!(e.doc().atoms.len(), 8);
    for l in bond_lengths(e.doc()) {
        assert!((l - 1.0).abs() < 1e-3, "a bond of {l}");
    }
}

#[test]
fn the_clean_up_of_random_drawings_is_one_exact_undo_step_and_the_same_bytes_twice() {
    // random pushes on a set of drawings, each cleaned whole or in part: undo gives the identical document, the same request
    // gives the same bytes, the log replays to them, and a second clean-up of everything finds nothing to do
    let pool = [
        "c1ccccc1CC(=O)O",
        "C[C@H](N)C(=O)O",
        "CC(C)CC1CCC(O)CC1",
        "C/C=C/C(=O)OC",
        "CCO.CCN.c1ccncc1",
        "C1CC2CCC1CC2",
    ];
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    let (mut whole, mut part, mut moved) = (0, 0, 0);
    for round in 0..120 {
        let mut e = drawn(pool[round % pool.len()]);
        let ids: Vec<u32> = e.doc().atoms.iter().map(|a| a.id).collect();
        for _ in 0..1 + next(4) {
            let id = ids[next(ids.len())];
            let shift = format!(
                "nudge:{},{}",
                next(160) as f64 / 100.0 - 0.8,
                next(160) as f64 / 100.0 - 0.8
            );
            e.run_command(&shift, &json!({"atoms": [id]})).unwrap();
        }
        let named: Vec<u32> = if next(2) == 0 {
            whole += 1;
            Vec::new()
        } else {
            part += 1;
            (0..1 + next(ids.len()))
                .map(|_| ids[next(ids.len())])
                .collect()
        };
        let (before, steps) = (e.doc().to_json(), e.session.steps());
        let mut twin = Editor::default();
        twin.import(&before).unwrap();
        clean(&mut e, json!({"atoms": named}));
        clean(&mut twin, json!({"atoms": named}));
        let after = e.doc().to_json();
        assert_eq!(twin.doc().to_json(), after, "round {round}: the same bytes");
        if after != before {
            moved += 1;
            assert_eq!(e.session.steps(), steps + 1, "round {round}");
            let mut again = Session::default();
            again.replay(&e.session.log_json()).unwrap();
            assert_eq!(again.doc.to_json(), after, "round {round}: the log replays");
            e.undo();
            assert_eq!(e.doc().to_json(), before, "round {round}: exact undo");
            e.redo();
            assert_eq!(e.doc().to_json(), after, "round {round}: exact redo");
        } else {
            assert_eq!(
                e.session.steps(),
                steps,
                "round {round}: no step for nothing"
            );
        }
        // unnamed atoms never move
        if !named.is_empty() {
            let then = Document::from_json(&before).unwrap();
            for a in then.atoms.iter().filter(|a| !named.contains(&a.id)) {
                assert_eq!(at(&e, a.id), (a.x, a.y), "round {round}: atom {}", a.id);
            }
        }
        // everything cleaned: nothing left to do
        clean(&mut e, json!({}));
        let done = e.doc().to_json();
        clean(&mut e, json!({}));
        assert_eq!(e.doc().to_json(), done, "round {round}: clean is clean");
    }
    assert!(
        whole > 30 && part > 30 && moved > 60,
        "{whole} {part} {moved}"
    );
}

#[test]
fn the_request_route_gives_the_bytes_of_the_page_route() {
    let start = distorted("c1ccccc1C[C@H](N)C(=O)O", &[7, 9])
        .doc()
        .to_json();
    // the page: Ctrl+L with nothing selected
    let mut page = Editor::default();
    page.import(&start).unwrap();
    page.key("l", CTRL);
    // the request: the command, then the log of the page replayed from the same start
    let by_command = json!({"import": start, "commands": ["clean"], "out": "mzdraw"});
    let out = mzdraw::replay::replay(&by_command.to_string()).unwrap();
    assert_eq!(out, page.save("mzdraw").unwrap());
    let log: Value = serde_json::from_str(&page.session.log_json()).unwrap();
    let by_log = json!({"log": log, "out": "mzdraw"});
    assert_eq!(mzdraw::replay::replay(&by_log.to_string()).unwrap(), out);
    // a dry run validates and writes nothing
    let dry = json!({"import": start, "commands": [{"command": "clean", "args": {"atoms": [1, 2]}}], "dry_run": true});
    let r: Value =
        serde_json::from_str(&mzdraw::replay::replay(&dry.to_string()).unwrap()).unwrap();
    assert_eq!(
        (r["ok"].clone(), r["out"].clone()),
        (json!(true), Value::Null)
    );
}
