//! Hover keys (arch-cd-03): a key acts on the atom or bond under the pointer (or in keyboard focus) without selecting it first, as one
//! undo step; over nothing the same keys pick their tools as ever; the table has no clash.

use mzdraw::editor::{ALT, CHANGED, FOCUS, SHIFT};
use mzdraw::hotkeys::{self, Cmd, Target, TABLE};
use mzdraw::Editor;

fn from(smiles: &str) -> Editor {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    e
}

fn saved(e: &Editor) -> String {
    e.doc().to_json()
}

/// One key over a bond or an atom: the document changes, and one undo gives back exactly what it was.
fn one_step(e: &mut Editor, key: &str, mods: u32, hover: (bool, u32)) -> (&'static str, String) {
    let before = saved(e);
    let f = e.key_over(key, mods, Some(hover), None);
    let said = e.said.clone();
    assert_ne!(f & CHANGED, 0, "{key} {mods}");
    assert_ne!(saved(e), before, "{key} {mods}");
    let after = saved(e);
    assert!(e.undo() > 0);
    assert_eq!(saved(e), before, "one undo step for {key}");
    assert!(e.redo() > 0);
    assert_eq!(saved(e), after);
    said
}

#[test]
fn the_digits_set_the_order_of_the_hovered_bond_in_one_step() {
    let mut e = from("CC");
    let b = e.doc().bonds[0].id;
    for (key, order) in [("2", 2), ("3", 3)] {
        let said = one_step(&mut e, key, 0, (false, b));
        assert_eq!(e.doc().bond(b).unwrap().o, order);
        assert_eq!(said, ("draw2.say.order", key.to_string()));
    }
    e.key_over("1", 0, Some((false, b)), None);
    assert_eq!(e.doc().bond(b).unwrap().o, 1);
    // the pointer stays where it was put by the page: the replay field takes it away again
    assert_eq!(e.over.hover_bond, None);
}

#[test]
fn the_wedge_keys_set_the_mark_and_the_same_key_turns_it_around() {
    let mut e = from("CC");
    let b = e.doc().bonds[0].id;
    let ends = |e: &Editor| {
        let x = e.doc().bond(b).unwrap();
        (x.a, x.b, x.s, x.o)
    };
    let (a0, b0, ..) = ends(&e);
    let said = one_step(&mut e, "w", 0, (false, b));
    assert_eq!(ends(&e), (a0, b0, 1, 1));
    assert_eq!(said.0, "draw2.say.wedge");
    // the second press: same mark, the narrow end on the other atom
    let said = one_step(&mut e, "w", 0, (false, b));
    assert_eq!(ends(&e), (b0, a0, 1, 1));
    assert_eq!(said.0, "draw2.say.wedgeTurn");
    // Shift+W hashed, Y wavy; another kind replaces the mark
    e.key_over("w", SHIFT, Some((false, b)), None);
    assert_eq!(ends(&e).2, 2);
    e.key_over("y", 0, Some((false, b)), None);
    assert_eq!(ends(&e).2, 3);
    e.key_over("y", 0, Some((false, b)), None);
    assert_eq!(ends(&e).2, 3, "a wavy bond is turned around, not changed");
}

#[test]
fn a_wedge_on_a_double_bond_makes_it_single_with_the_wedge_in_one_step() {
    let mut e = from("C=C");
    let b = e.doc().bonds[0].id;
    one_step(&mut e, "w", 0, (false, b));
    let x = e.doc().bond(b).unwrap();
    assert_eq!((x.o, x.s), (1, 1));
}

#[test]
fn the_group_keys_label_the_hovered_atom() {
    for (key, mods, label) in [
        ("m", 0, "Me"),
        ("e", 0, "Et"),
        ("f", SHIFT, "CF3"),
        ("o", SHIFT, "OH"),
    ] {
        let mut e = from("CC");
        let a = e.doc().atoms[0].id;
        let said = one_step(&mut e, key, mods, (true, a));
        assert_eq!(e.doc().atom(a).unwrap().lab, label);
        assert_eq!(said, ("draw2.say.label", label.to_string()));
    }
}

#[test]
fn alt_digit_sprouts_a_chain_and_shift_digit_fuses_a_ring() {
    let mut e = from("CC");
    let a = e.doc().atoms[0].id;
    for n in 1..=9usize {
        let mut c = from("CC");
        one_step(&mut c, &n.to_string(), ALT, (true, a));
        assert_eq!(c.doc().atoms.len(), 2 + n, "chain of {n}");
        assert_eq!(c.doc().bonds.len(), 1 + n);
    }
    for n in 3..=8usize {
        let mut r = from("CC");
        let said = one_step(&mut r, &n.to_string(), SHIFT, (true, a));
        assert_eq!(r.doc().atoms.len(), 1 + n, "ring of {n} on the atom");
        assert_eq!(r.doc().bonds.len(), 1 + n);
        assert_eq!(said, ("draw2.say.ring", n.to_string()));
    }
    // benzene: a corner has one valence left, a ring needs two
    let mut b = from("c1ccccc1");
    let corner = b.doc().atoms[0].id;
    refused(&mut b, "6", SHIFT, (true, corner), "error.draw2.hotValence");
    // a ring outside 3 to 8 is no key
    e.key_over("2", SHIFT, Some((true, a)), None);
    assert_eq!(e.doc().atoms.len(), 2);
}

#[test]
fn over_nothing_the_keys_keep_picking_their_tools() {
    for (key, mods, tool) in [
        ("1", 0, "bond:1"),
        ("2", 0, "bond:2"),
        ("3", 0, "bond:3"),
        ("w", 0, "bond:up"),
        ("w", SHIFT, "bond:down"),
        ("y", 0, "bond:wavy"),
        ("e", 0, "erase"),
        ("f", SHIFT, "atom:F"),
        ("o", SHIFT, "atom:O"),
    ] {
        let mut e = from("CC");
        let f = e.key_over(key, mods, None, None);
        assert_eq!(e.tool.name(), tool, "{key}");
        assert_eq!(f & CHANGED, 0, "{key} changes no drawing");
        assert_eq!(saved(&e), saved(&from("CC")), "{key}");
    }
    // M still toggles bringing a selection to a click; a digit with Alt or Shift over nothing does nothing
    let mut e = from("CC");
    e.key("m", 0);
    assert!(e.move_here);
    let before = saved(&e);
    assert_eq!(e.key("3", ALT) & CHANGED, 0);
    assert_eq!(e.key("6", SHIFT) & CHANGED, 0);
    assert_eq!(saved(&e), before);
}

#[test]
fn the_pointer_wins_over_the_focus() {
    let mut e = from("CCC");
    let (b1, b2) = (e.doc().bonds[0].id, e.doc().bonds[1].id);
    let (a1, a2) = (e.doc().atoms[0].id, e.doc().atoms[1].id);
    // focus walked a1 -> a2 is the bond b1; the pointer over b2 takes the key
    e.key_over("2", 0, Some((false, b2)), Some((a2, Some(a1))));
    assert_eq!(e.doc().bond(b2).unwrap().o, 2);
    assert_eq!(e.doc().bond(b1).unwrap().o, 1);
}

#[test]
fn the_keyboard_route_acts_on_the_walked_bond_and_the_focused_atom() {
    let mut e = from("CCC");
    let (b1, a1, a2, a3) = (
        e.doc().bonds[0].id,
        e.doc().atoms[0].id,
        e.doc().atoms[1].id,
        e.doc().atoms[2].id,
    );
    let f = e.key_over("2", 0, None, Some((a2, Some(a1))));
    assert_ne!(f & CHANGED, 0);
    assert_eq!(e.doc().bond(b1).unwrap().o, 2);
    // Alt+M, Alt+Shift+F on the focused atom (the plain letters keep their tools with the focus: E erases)
    e.key_over("m", ALT, None, Some((a3, None)));
    assert_eq!(e.doc().atom(a3).unwrap().lab, "Me");
    let f = e.key_over("f", ALT | SHIFT, None, Some((a3, None)));
    assert_ne!(f & FOCUS, 0, "the page says where the focus is");
    assert_eq!(e.doc().atom(a3).unwrap().lab, "CF3");
    e.key("e", 0);
    assert_eq!(e.tool.name(), "erase");
    assert_eq!(e.doc().atom(a3).unwrap().lab, "CF3");
}

#[test]
fn the_table_has_no_clash_and_every_row_is_valid() {
    let reserved = [
        "g",
        "arrowright",
        "arrowleft",
        "arrowup",
        "arrowdown",
        "home",
        "pageup",
        "pagedown",
        "enter",
        " ",
        "+",
        "-",
        "u",
        "delete",
        "backspace",
        "escape",
        "v",
        "k",
        "l",
        "t",
        "a",
        "d",
        "\\",
        ",",
        ".",
        "c",
        "n",
        "s",
        "p",
        "h",
        "b",
        "i",
    ];
    for (i, h) in TABLE.iter().enumerate() {
        assert!(
            TABLE[..i]
                .iter()
                .all(|p| (p.target, p.key, p.shift, p.alt) != (h.target, h.key, h.shift, h.alt)),
            "{} twice",
            h.key
        );
        // a plain key (with or without Shift) must not be one that another binding reads; with Alt the other bindings are the
        // arrows and the brackets only (`Editor::key`), so Alt + an element letter is free
        let taken: &[&str] = if h.alt {
            &[
                "arrowright",
                "arrowleft",
                "arrowup",
                "arrowdown",
                "[",
                "]",
                "{",
                "}",
            ]
        } else {
            &reserved
        };
        assert!(
            !taken.contains(&h.key),
            "{} is taken by another binding",
            h.key
        );
        match h.cmd {
            Cmd::Group(l) => assert!(mzdraw::label::kind(l).is_some(), "{l}"),
            Cmd::Chain(n) => assert!((1..=9).contains(&n) && h.alt && h.target == Target::Atom),
            Cmd::Ring(n) => assert!((3..=8).contains(&n) && h.shift && !h.alt),
            Cmd::Order(n) => assert!((1..=3).contains(&n) && h.target == Target::Bond),
            Cmd::Wedge(n) => assert!((1..=3).contains(&n) && h.target == Target::Bond),
            // a ring fused on a bond: Shift + its size, or R for six (Shift+R benzene); R on an atom is the ring of six there
            Cmd::Fuse(n, arom) => {
                assert!((3..=8).contains(&n) && h.target == Target::Bond && !h.alt);
                assert!(if h.key == "r" {
                    n == 6 && arom == h.shift
                } else {
                    h.shift && !arom
                });
            }
            Cmd::Six(arom) => {
                assert!(h.target == Target::Atom && h.key == "r" && arom == h.shift && !h.alt)
            }
            Cmd::Element(el) => {
                panic!("{el}: an element is set by its letter, not by a row of the table")
            }
            Cmd::Charge(d) => panic!("{d}: a charge is set by + and -, not by a row of the table"),
            Cmd::Sprout(el, o) => {
                assert!(mzlab_mol::is_element(el), "{el}");
                assert!((1..=3).contains(&o) && h.target == Target::Atom && h.focus);
                // a single bond to an element is Alt + its letter; the carbonyl is `=`
                assert_eq!(h.alt, o == 1);
            }
        }
        // a plain letter or Shift letter that picks a tool with the focus is pointer-only; its Alt twin takes the focus
        if matches!(h.cmd, Cmd::Group(_)) {
            assert_eq!(h.focus, h.alt);
            assert!(h.alt || hotkeys::find(Target::Atom, h.key, h.shift, true).is_some());
        }
    }
    // the table for the help is valid JSON with one row each
    let v: serde_json::Value = serde_json::from_str(&hotkeys::help_json()).unwrap();
    assert_eq!(v.as_array().unwrap().len(), TABLE.len());
}

#[test]
fn with_a_drawing_tool_active_the_keys_that_picked_tools_still_pick_them() {
    let mut e = from("CC");
    let b = e.doc().bonds[0].id;
    e.key("w", 0);
    assert_eq!(e.tool.name(), "bond:up");
    let before = saved(&e);
    for (key, mods) in [("w", 0), ("w", SHIFT), ("y", 0), ("2", 0)] {
        e.key_over(key, mods, Some((false, b)), None);
        assert_eq!(
            saved(&e),
            before,
            "{key} picks a tool, the pointer is over a bond"
        );
    }
    assert_eq!(e.tool.name(), "bond:2");
    // the Alt keys and the rings are new keys: they act with any tool
    let a = e.doc().atoms[0].id;
    e.key_over("3", ALT, Some((true, a)), None);
    assert_eq!(e.doc().atoms.len(), 5);
}

fn degree(e: &Editor, n: usize) -> u32 {
    let d = e.doc();
    d.atoms
        .iter()
        .find(|a| d.neighbours(a.id).len() == n)
        .map(|a| a.id)
        .unwrap()
}

fn set_kind(e: &mut Editor, bond: u32, kind: &str) {
    let op = mzdraw::ops::Op::BondSet {
        id: bond,
        o: None,
        s: None,
        pos: None,
        k: Some(kind.into()),
        rev: false,
    };
    e.session.run(&[op]).unwrap();
}

/// The key leaves the drawing and the history as they were; `error` or the say line tells why.
fn refused(e: &mut Editor, key: &str, mods: u32, hover: (bool, u32), error: &'static str) {
    let before = (saved(e), e.session.log_json());
    let f = e.key_over(key, mods, Some(hover), None);
    assert_eq!(f & CHANGED, 0, "{key}");
    assert_eq!(
        (saved(e), e.session.log_json()),
        before,
        "{key} changes nothing"
    );
    assert_eq!(e.error, error, "{key}");
}

#[test]
fn a_key_that_changes_nothing_takes_no_undo_step() {
    let mut e = from("CCC");
    let (b, a) = (e.doc().bonds[0].id, degree(&e, 1));
    // an edit that is real, then keys that change nothing: the undo after them undoes the real edit
    e.key_over("2", 0, Some((false, b)), None);
    let real = saved(&e);
    for (key, mods, hover) in [("2", 0, (false, b)), ("1", 0, (false, e.doc().bonds[1].id))] {
        let log = e.session.log_json();
        let f = e.key_over(key, mods, Some(hover), None);
        assert_eq!(f & CHANGED, 0, "{key} changes nothing");
        assert_eq!(e.said.0, "draw2.say.hotNoChange");
        assert_eq!((saved(&e), e.session.log_json()), (real.clone(), log));
    }
    e.key_over("m", 0, Some((true, a)), None);
    let log = e.session.log_json();
    assert_eq!(
        e.key_over("m", 0, Some((true, a)), None) & CHANGED,
        0,
        "Me twice"
    );
    assert_eq!(e.session.log_json(), log);
    assert!(e.undo() > 0);
    assert_eq!(
        saved(&e),
        real,
        "the undo takes back the label, not a phantom step"
    );
    assert!(e.undo() > 0);
    assert_ne!(saved(&e), real, "and the next one the order");
}

#[test]
fn the_pointer_over_an_atom_does_not_send_a_digit_to_a_walked_bond_far_away() {
    let mut e = from("CCC");
    let (a1, a2, a3) = (
        e.doc().atoms[0].id,
        e.doc().atoms[1].id,
        e.doc().atoms[2].id,
    );
    let before = saved(&e);
    // the focus walked a1 -> a2 (the bond between them), the pointer rests on a3
    e.key_over("2", 0, Some((true, a3)), Some((a2, Some(a1))));
    assert_eq!(saved(&e), before, "the walked bond is not edited from afar");
    assert_eq!(
        e.tool.name(),
        "bond:2",
        "the digit picks its tool as everywhere"
    );
    // an atom row does not use the focus when the pointer is over a bond
    let mut e = from("CCC");
    let (b, a1, a3) = (
        e.doc().bonds[0].id,
        e.doc().atoms[0].id,
        e.doc().atoms[2].id,
    );
    e.key_over("3", ALT, Some((false, b)), Some((a3, Some(a1))));
    assert_eq!(
        e.doc().atoms.len(),
        3,
        "the chain is not sprouted from the focused atom"
    );
}

#[test]
fn a_group_label_is_refused_where_it_would_lose_something() {
    // not a terminal atom
    let mut e = from("CCC");
    let mid = degree(&e, 2);
    refused(&mut e, "m", 0, (true, mid), "error.draw2.hotGroup");
    // charged, an isotope, a radical, not carbon
    for (what, op) in [
        (
            "charge",
            mzdraw::ops::Op::AtomSet {
                id: 0,
                el: None,
                chg: Some(1),
                iso: None,
                rad: None,
                h: None,
                lab: None,
                map: None,
                lp: None,
            },
        ),
        (
            "isotope",
            mzdraw::ops::Op::AtomSet {
                id: 0,
                el: None,
                chg: None,
                iso: Some(13),
                rad: None,
                h: None,
                lab: None,
                map: None,
                lp: None,
            },
        ),
        (
            "element",
            mzdraw::ops::Op::AtomSet {
                id: 0,
                el: Some("N".into()),
                chg: None,
                iso: None,
                rad: None,
                h: None,
                lab: None,
                map: None,
                lp: None,
            },
        ),
    ] {
        let mut e = from("CCC");
        let end = degree(&e, 1);
        let mut op = op;
        if let mzdraw::ops::Op::AtomSet { id, .. } = &mut op {
            *id = end;
        }
        e.session.run(&[op]).unwrap();
        for (key, mods) in [("o", SHIFT), ("f", SHIFT), ("e", 0)] {
            refused(&mut e, key, mods, (true, end), "error.draw2.hotAtom");
        }
        let _ = what;
    }
}

#[test]
fn a_chain_or_a_ring_is_refused_on_an_atom_with_no_free_valence() {
    let mut e = from("CC(C)(C)C");
    let quaternary = degree(&e, 4);
    refused(
        &mut e,
        "1",
        ALT,
        (true, quaternary),
        "error.draw2.hotValence",
    );
    refused(
        &mut e,
        "6",
        SHIFT,
        (true, quaternary),
        "error.draw2.hotValence",
    );
    // one valence left: a chain goes, a ring (two bonds on the atom) does not
    let mut e = from("CC(C)C");
    let branch = degree(&e, 3);
    refused(&mut e, "5", SHIFT, (true, branch), "error.draw2.hotValence");
    let n = e.doc().atoms.len();
    e.key_over("2", ALT, Some((true, branch)), None);
    assert_eq!(e.doc().atoms.len(), n + 2);
    // an end atom has room for both, a labelled one (a group) none
    let mut e = from("CC");
    let end = e.doc().atoms[0].id;
    e.key_over("m", 0, Some((true, end)), None);
    refused(&mut e, "1", ALT, (true, end), "error.draw2.hotValence");
    let mut e = from("CC");
    e.key_over("5", SHIFT, Some((true, end)), None);
    assert_eq!(e.doc().atoms.len(), 6);
}

#[test]
fn a_key_never_drops_the_kind_of_a_bond_silently() {
    for kind in ["dative", "hbond"] {
        let mut e = from("CC");
        let b = e.doc().bonds[0].id;
        set_kind(&mut e, b, kind);
        for (key, mods) in [("2", 0), ("3", 0), ("w", 0), ("w", SHIFT), ("y", 0)] {
            refused(&mut e, key, mods, (false, b), "error.draw2.hotKind");
        }
        // order 1 is what the bond is: nothing to change, and the kind stays
        assert_eq!(e.key_over("1", 0, Some((false, b)), None) & CHANGED, 0);
        assert_eq!(e.doc().bond(b).unwrap().kind(), kind);
    }
    // a bold or dashed line keeps its kind through an order key, and a wedge key refuses (a mark would replace the kind)
    let mut e = from("CC");
    let b = e.doc().bonds[0].id;
    set_kind(&mut e, b, "bold");
    refused(&mut e, "w", 0, (false, b), "error.draw2.hotKind");
    e.key_over("2", 0, Some((false, b)), None);
    assert_eq!(e.doc().bond(b).unwrap().kind(), "bold");
}

#[test]
fn alt_and_an_element_letter_sprouts_that_element_in_one_step() {
    for (key, mods, el) in [
        ("c", ALT, "C"),
        ("n", ALT, "N"),
        ("o", ALT, "O"),
        ("s", ALT, "S"),
        ("p", ALT, "P"),
        ("f", ALT, "F"),
        ("i", ALT, "I"),
        ("b", ALT, "B"),
        ("c", ALT | SHIFT, "Cl"),
        ("b", ALT | SHIFT, "Br"),
        ("s", ALT | SHIFT, "Si"),
    ] {
        let mut e = from("CC");
        let a = e.doc().atoms[1].id;
        let said = one_step(&mut e, key, mods, (true, a));
        assert_eq!(said, ("draw2.say.sprout", el.to_string()));
        let d = e.doc();
        let new = d.atoms.last().unwrap();
        assert_eq!((d.atoms.len(), d.bonds.len(), new.el.as_str()), (3, 2, el));
        let b = d.bond_between(a, new.id).unwrap();
        // the bond starts on the atom the key was pressed over, single, one bond length long, in a zigzag
        assert_eq!((b.a, b.b, b.o, b.s), (a, new.id, 1, 0));
        let at = d.atom(a).unwrap();
        assert!(((new.x - at.x).hypot(new.y - at.y) - 1.0).abs() < 1e-3);
        // the atom itself is what it was (the plain letter is the key that changes it)
        assert_eq!(at.el, "C");
    }
}

#[test]
fn the_equals_key_sprouts_a_carbonyl_oxygen_with_any_tool_and_on_any_layout() {
    // typed without Shift (US) and with it (layouts where `=` is a shifted key)
    for mods in [0, SHIFT] {
        let mut e = from("CC");
        let a = e.doc().atoms[1].id;
        let said = one_step(&mut e, "=", mods, (true, a));
        assert_eq!(said, ("draw2.say.sproutDouble", "O".to_string()));
        let d = e.doc();
        let o = d.atoms.last().unwrap();
        assert_eq!(
            (o.el.as_str(), d.bond_between(a, o.id).unwrap().o),
            ("O", 2)
        );
    }
    // `=` picks no tool, so it acts with a ring tool or a wedge tool active too
    for tool in ["ring:6", "bond:up", "atom:N", "erase"] {
        let mut e = from("CC");
        let a = e.doc().atoms[1].id;
        e.set_tool(tool);
        e.key_over("=", 0, Some((true, a)), None);
        assert_eq!(e.doc().atoms.len(), 3, "{tool}");
        assert_eq!(e.tool.name(), tool);
    }
    // acetic acid from ethane in two keys over the same atom: the second substituent takes the free corner
    let mut e = from("CC");
    let a = e.doc().atoms[1].id;
    e.key_over("=", 0, Some((true, a)), None);
    e.key_over("o", ALT, Some((true, a)), None);
    let d = e.doc();
    let (c, x) = (d.atom(a).unwrap(), &d.atoms);
    let ang = |i: usize| {
        (x[i].y - c.y)
            .atan2(x[i].x - c.x)
            .to_degrees()
            .rem_euclid(360.0)
    };
    let mut angles = [ang(0), ang(2), ang(3)];
    angles.sort_by(f64::total_cmp);
    assert!(
        (angles[1] - angles[0] - 120.0).abs() < 0.1 && (angles[2] - angles[1] - 120.0).abs() < 0.1
    );
    // over nothing, with no focus, the key is no key
    let mut e = from("CC");
    assert_eq!(e.key("=", 0), 0);
    assert_eq!(e.key_over("o", ALT, None, None), 0);
    assert_eq!(e.doc().atoms.len(), 2);
}

#[test]
fn the_sprout_keys_take_the_focused_atom_and_leave_the_focus_on_it() {
    let mut e = from("CC");
    let a = e.doc().atoms[1].id;
    let f = e.key_over("o", ALT, None, Some((a, None)));
    assert_eq!(f & (CHANGED | FOCUS), CHANGED | FOCUS);
    assert_eq!(
        e.over.focus,
        Some(a),
        "the focus stays: the next key decorates the same atom"
    );
    e.key_over("=", 0, None, Some((a, None)));
    assert_eq!(e.doc().atoms.len(), 4);
    // the pointer wins over the focus
    let other = e.doc().atoms[0].id;
    e.key_over("n", ALT, Some((true, other)), Some((a, None)));
    let n = e.doc().atoms.last().unwrap().id;
    assert!(e.doc().bond_between(other, n).is_some());
}

#[test]
fn a_sprout_is_refused_where_the_atom_has_no_valence_left_for_it() {
    // a carbon with three bonds: one valence left, a single bond goes, a double one does not
    let mut e = from("CC(C)C");
    let branch = degree(&e, 3);
    refused(&mut e, "=", 0, (true, branch), "error.draw2.hotValence");
    e.key_over("o", ALT, Some((true, branch)), None);
    assert_eq!(e.doc().atoms.len(), 5);
    refused(&mut e, "o", ALT, (true, branch), "error.draw2.hotValence");
    // a labelled atom is a group of its own
    let mut e = from("CC");
    let end = e.doc().atoms[0].id;
    e.key_over("m", 0, Some((true, end)), None);
    refused(&mut e, "=", 0, (true, end), "error.draw2.hotValence");
    // the oxygen of an alcohol has one valence left
    let mut e = from("CO");
    let o = e.doc().atoms.iter().find(|a| a.el == "O").unwrap().id;
    refused(&mut e, "=", 0, (true, o), "error.draw2.hotValence");
    e.key_over("c", ALT, Some((true, o)), None);
    assert_eq!(e.doc().atoms.len(), 3);
}

#[test]
fn what_a_mouse_click_draws_is_under_the_pointer_at_once() {
    use mzdraw::editor::{MOUSE, TOUCH};
    use mzdraw::editor_touch::{DOWN, UP};
    // a click of the bond tool on empty space draws a bond whose first atom is where the mouse is: a key acts on it with no move
    let mut e = Editor::default();
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, 0, 0.0);
    e.pointer_event(UP, 1, 300.0, 300.0, MOUSE, 0, 10.0);
    assert_eq!(e.doc().atoms.len(), 2);
    let first = e.doc().atoms[0].id;
    assert_eq!(e.over.hover_atom, Some(first));
    assert_ne!(e.key("o", ALT) & CHANGED, 0);
    let o = e.doc().atoms.last().unwrap();
    assert_eq!(o.el, "O");
    assert!(e.doc().bond_between(first, o.id).is_some());
    // a finger does not hover: after a tap nothing is under a pointer, the keys keep their other meanings
    let mut e = Editor::default();
    e.pointer_event(DOWN, 1, 300.0, 300.0, TOUCH, 0, 0.0);
    e.pointer_event(UP, 1, 300.0, 300.0, TOUCH, 0, 10.0);
    assert_eq!(e.doc().atoms.len(), 2);
    assert_eq!(e.over.hover_atom, None);
    assert_eq!(e.key("o", ALT), 0);
    assert_eq!(e.doc().atoms.len(), 2);
}

#[test]
fn a_mouse_that_leaves_the_canvas_is_over_nothing() {
    use mzdraw::editor::{MOUSE, PEN};
    use mzdraw::editor_touch::{DOWN, LEAVE, MOVE, UP};
    let mut e = Editor::default();
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, 0, 0.0);
    e.pointer_event(UP, 1, 300.0, 300.0, MOUSE, 0, 10.0);
    assert!(e.over.hover_atom.is_some());
    // off the canvas (to a palette, say): a key pressed later does not act on the atom the mouse was over
    assert_ne!(e.pointer_event(LEAVE, 1, -20.0, 300.0, MOUSE, 0, 20.0), 0);
    assert_eq!(e.over.hover_atom, None);
    assert_eq!(e.key("o", ALT), 0);
    assert_eq!(e.doc().atoms.len(), 2);
    // nothing under it: nothing to repaint; back over the atom, the hover is back
    assert_eq!(e.pointer_event(LEAVE, 1, -20.0, 300.0, MOUSE, 0, 30.0), 0);
    e.pointer_event(MOVE, 1, 300.0, 300.0, MOUSE, 0, 40.0);
    assert!(e.over.hover_atom.is_some());
    // a press in progress is not dropped by a leave, and the leave of a pen (its lift) changes nothing
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, 0, 50.0);
    assert_eq!(e.pointer_event(LEAVE, 1, -20.0, 300.0, MOUSE, 0, 60.0), 0);
    e.pointer_event(UP, 1, 300.0, 300.0, MOUSE, 0, 70.0);
    assert_eq!(e.doc().atoms.len(), 3, "the click still drew its bond");
    assert_eq!(e.pointer_event(LEAVE, 1, 300.0, 300.0, PEN, 0, 80.0), 0);
    assert!(e.over.hover_atom.is_some());
}

#[test]
fn the_hover_read_after_a_mouse_release_moves_nothing() {
    use mzdraw::editor::MOUSE;
    use mzdraw::editor_touch::{DOWN, MOVE, UP};
    // a bond drawn by a click (its first atom is at the click), then the select tool drags that atom and lets go
    let mut e = Editor::default();
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, 0, 0.0);
    e.pointer_event(UP, 1, 300.0, 300.0, MOUSE, 0, 10.0);
    let drawn = saved(&e);
    let first = e.doc().atoms[0].clone();
    e.set_tool("select");
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, 0, 20.0);
    e.pointer_event(MOVE, 1, 330.0, 300.0, MOUSE, 0, 30.0);
    e.pointer_event(MOVE, 1, 360.0, 320.0, MOUSE, 0, 40.0);
    let f = e.pointer_event(UP, 1, 360.0, 320.0, MOUSE, 0, 50.0);
    assert_ne!(f & CHANGED, 0);
    let (moved, log) = (saved(&e), e.session.log_json());
    let now = e.doc().atom(first.id).unwrap().clone();
    // the atom went where the drag went, once: 60 px right and 20 px down are 1.5 and -0.5 bond lengths
    assert!((now.x - first.x - 1.5).abs() < 1e-6 && (now.y - first.y + 0.5).abs() < 1e-6);
    // the release read the hover at its point: the dragged atom is under the pointer, and nothing else happened
    assert_eq!(e.over.hover_atom, Some(first.id));
    // a further move at the same point, as the release made, changes neither the drawing nor the log
    assert_eq!(
        e.pointer_event(MOVE, 1, 360.0, 320.0, MOUSE, 0, 60.0) & CHANGED,
        0
    );
    assert_eq!((saved(&e), e.session.log_json()), (moved, log));
    // the drag is one undo step back to the drawing as the click left it
    assert!(e.undo() > 0);
    assert_eq!(saved(&e), drawn);
}

#[test]
fn the_repeat_key_does_the_last_command_again_on_the_object_under_the_pointer() {
    let mut e = from("CCCC");
    let ids: Vec<u32> = e.doc().atoms.iter().map(|a| a.id).collect();
    // nothing done yet: the key says so and changes nothing
    refused(&mut e, "g", 0, (true, ids[0]), "error.draw2.repeatNone");
    // an element by its letter, then the same on another atom with one key
    e.key_over("n", 0, Some((true, ids[0])), None);
    let said = one_step(&mut e, "g", 0, (true, ids[3]));
    assert_eq!(said, ("draw2.say.element", "N".to_string()));
    assert_eq!(e.doc().atom(ids[3]).unwrap().el, "N");
    // again on an atom that is nitrogen already: nothing to change, no step
    let log = e.session.log_json();
    e.key_over("g", 0, Some((true, ids[3])), None);
    assert_eq!(e.said.0, "draw2.say.hotNoChange");
    assert_eq!(e.session.log_json(), log);
    // a hover key of the table: the carbonyl sprout, repeated on another carbon; refused where no valence is left
    e.key_over("=", 0, Some((true, ids[1])), None);
    one_step(&mut e, "g", 0, (true, ids[2]));
    assert_eq!(e.doc().atoms.iter().filter(|a| a.el == "O").count(), 2);
    refused(&mut e, "g", 0, (true, ids[2]), "error.draw2.hotValence");
    // a command of bonds repeats on the bond under the pointer; over an atom it has no object
    let bonds: Vec<u32> = e.doc().bonds.iter().map(|b| b.id).collect();
    let mut e = from("CCCC");
    e.key_over("2", 0, Some((false, bonds[0])), None);
    one_step(&mut e, "g", 0, (false, bonds[2]));
    assert_eq!(e.doc().bond(bonds[2]).unwrap().o, 2);
    refused(&mut e, "g", 0, (true, ids[0]), "error.draw2.repeatTarget");
    // the key picks no tool: it acts with any tool, and with nothing under the pointer and no selection it says where to go
    e.set_tool("ring:6");
    e.key_over("g", 0, Some((false, bonds[1])), None);
    assert_eq!(
        (e.doc().bond(bonds[1]).unwrap().o, e.tool.name()),
        (2, "ring:6".to_string())
    );
    let before = saved(&e);
    assert_ne!(e.key("g", 0), 0);
    assert_eq!((saved(&e), e.error), (before, "error.draw2.repeatTarget"));
}

#[test]
fn the_repeat_key_acts_on_the_whole_selection_as_one_step_through_one_list_operation() {
    let mut e = from("CCCCC");
    let ids: Vec<u32> = e.doc().atoms.iter().map(|a| a.id).collect();
    let bonds: Vec<u32> = e.doc().bonds.iter().map(|b| b.id).collect();
    let before = saved(&e);
    e.key_over("o", 0, Some((true, ids[0])), None);
    let one = saved(&e);
    // three atoms selected, one of them oxygen already: the two others change, in one undo step
    e.over.sel_atoms = vec![ids[0], ids[2], ids[4]];
    let f = e.key("g", 0);
    assert_ne!(f & CHANGED, 0);
    assert_eq!(e.said, ("draw2.say.repeat", "2".to_string()));
    let els: String = e.doc().atoms.iter().map(|a| a.el.as_str()).collect();
    assert_eq!(els, "OCOCO");
    // the log holds one atom.set per atom (the list operation is the shorthand that made them)
    assert!(e.session.log_json().ends_with(&format!(
        r#"{{"op":"atom.set","id":{},"el":"O"}},{{"op":"atom.set","id":{},"el":"O"}}]"#,
        ids[2], ids[4]
    )));
    assert!(e.undo() > 0);
    assert_eq!(saved(&e), one);
    assert!(e.undo() > 0);
    assert_eq!(saved(&e), before);
    // bonds: an order on two selected bonds; the pointer over a bond wins over the selection
    let mut e = from("CCCCC");
    e.key_over("2", 0, Some((false, bonds[0])), None);
    e.over.sel_bonds = vec![bonds[2], bonds[3]];
    e.key("g", 0);
    let orders: Vec<u8> = e.doc().bonds.iter().map(|b| b.o).collect();
    assert_eq!(orders, [2, 1, 2, 2]);
    assert!(e.undo() > 0);
    e.key_over("g", 0, Some((false, bonds[1])), None);
    let orders: Vec<u8> = e.doc().bonds.iter().map(|b| b.o).collect();
    assert_eq!(orders, [2, 2, 1, 1], "only the bond under the pointer");
    // all or nothing: one selected atom that would lose something refuses the command for all
    let mut e = from("CC(C)(C)C");
    let quaternary = degree(&e, 4);
    let end = e
        .doc()
        .atoms
        .iter()
        .find(|a| a.id != quaternary)
        .unwrap()
        .id;
    e.key_over("o", ALT, Some((true, end)), None);
    let before = (saved(&e), e.session.log_json());
    let other = (e.doc().atoms.iter())
        .find(|a| a.id != quaternary && a.id != end && a.el == "C")
        .unwrap()
        .id;
    e.over.sel_atoms = vec![other, quaternary];
    assert_eq!(e.key("g", 0) & CHANGED, 0);
    assert_eq!(e.error, "error.draw2.hotValence");
    assert_eq!((saved(&e), e.session.log_json()), before);
    // without the atom that cannot take it, the sprouts are drawn, one step
    e.over.sel_atoms = vec![other];
    let n = e.doc().atoms.len();
    e.key("g", 0);
    assert_eq!(e.doc().atoms.len(), n + 1);
}

#[test]
fn the_repeat_key_takes_the_focused_atom_when_nothing_is_pointed_at_or_selected() {
    let mut e = from("CCC");
    let ids: Vec<u32> = e.doc().atoms.iter().map(|a| a.id).collect();
    e.key_over("s", 0, None, Some((ids[0], None)));
    assert_eq!(e.doc().atom(ids[0]).unwrap().el, "S");
    let f = e.key_over("g", 0, None, Some((ids[2], None)));
    assert_eq!(f & (CHANGED | FOCUS), CHANGED | FOCUS);
    assert_eq!(e.doc().atom(ids[2]).unwrap().el, "S");
    assert_eq!(e.over.focus, Some(ids[2]));
}

/// The atoms and the bonds of the drawing.
fn counts(e: &Editor) -> (usize, usize) {
    (e.doc().atoms.len(), e.doc().bonds.len())
}

#[test]
fn shift_and_a_size_fuses_a_ring_on_the_hovered_bond_and_r_is_the_ring_of_six() {
    // on the bond of ethane: a ring of n atoms shares the bond, so it adds n - 2 atoms and n - 1 bonds, in one step
    for n in 3..=8usize {
        let mut e = from("CC");
        let b = e.doc().bonds[0].id;
        let said = one_step(&mut e, &n.to_string(), SHIFT, (false, b));
        assert_eq!(said, ("draw2.say.ring", n.to_string()));
        assert_eq!(counts(&e), (n, n), "a ring of {n} on the bond");
        assert!(e.doc().bonds.iter().all(|x| x.o == 1));
    }
    // R: six, single bonds; Shift+R: benzene (alternating double bonds); both with any tool, they pick none
    for (mods, doubles, tool) in [(0, 0, "select"), (SHIFT, 3, "ring:5"), (SHIFT, 3, "erase")] {
        let mut e = from("CC");
        e.set_tool(tool);
        let b = e.doc().bonds[0].id;
        one_step(&mut e, "r", mods, (false, b));
        assert_eq!(counts(&e), (6, 6));
        assert_eq!(e.doc().bonds.iter().filter(|x| x.o == 2).count(), doubles);
        assert_eq!(e.tool.name(), tool);
    }
    // naphthalene from benzene: Shift+R over a bond of the ring; the new ring has its own three double bonds where it can
    let mut e = from("c1ccccc1");
    let b = e.doc().bonds[0].id;
    one_step(&mut e, "r", SHIFT, (false, b));
    assert_eq!(counts(&e), (10, 11));
    assert_eq!(e.doc().bonds.iter().filter(|x| x.o == 2).count(), 5);
    // R over an atom: the ring of six that shares it (as Shift+6), Shift+R a benzene ring there
    let mut e = from("CC");
    let a = e.doc().atoms[0].id;
    one_step(&mut e, "r", 0, (true, a));
    assert_eq!(counts(&e), (7, 7));
    let mut e = from("CC");
    one_step(&mut e, "r", SHIFT, (true, a));
    assert_eq!(
        (
            counts(&e),
            e.doc().bonds.iter().filter(|x| x.o == 2).count()
        ),
        ((7, 7), 3)
    );
    // refused where an end of the bond has no valence left; nothing changes
    let mut e = from("CC(C)(C)C");
    let quaternary = degree(&e, 4);
    let b = (e.doc().bonds.iter())
        .find(|b| b.a == quaternary || b.b == quaternary)
        .unwrap()
        .id;
    refused(&mut e, "r", 0, (false, b), "error.draw2.hotValence");
    refused(&mut e, "5", SHIFT, (false, b), "error.draw2.hotValence");
}

#[test]
fn the_ring_keys_draw_ring_systems_by_the_keyboard_alone() {
    // nothing drawn, no pointer, no focus: Shift+R places benzene and the focus is on it with one of its bonds as the bond walked
    let mut e = Editor::default();
    let f = e.key("r", SHIFT);
    assert_eq!(f & (CHANGED | FOCUS), CHANGED | FOCUS);
    assert_eq!(counts(&e), (6, 6));
    assert!(e.over.focus.is_some());
    // the same key again fuses the next ring on the far side: naphthalene, then anthracene (a line of three rings)
    e.key("r", SHIFT);
    assert_eq!(counts(&e), (10, 11));
    e.key("r", SHIFT);
    assert_eq!(counts(&e), (14, 16));
    let smiles = mzdraw::replay::replay(
        &serde_json::json!({"log": serde_json::from_str::<serde_json::Value>(&e.session.log_json()).unwrap(), "out": "smiles"}).to_string(),
    )
    .unwrap();
    let can = |s: &str| mzlab_mol::Mol::from_smiles(s.trim()).unwrap().can();
    assert_eq!(can(&smiles), can("c1ccc2cc3ccccc3cc2c1"), "{smiles}");
    // each key is one undo step
    assert!(e.undo() > 0);
    assert_eq!(counts(&e), (10, 11));
    // R: the saturated ring of six, placed below what is drawn when the focus is left
    e.key("escape", 0);
    let n = counts(&e);
    e.key("r", 0);
    assert_eq!(counts(&e), (n.0 + 6, n.1 + 6));
    let lowest_before = 0.0_f64;
    let new_y: Vec<f64> = e.doc().atoms.iter().rev().take(6).map(|a| a.y).collect();
    assert!(
        new_y.iter().all(|&y| y < lowest_before - 1.0),
        "below the rings: {new_y:?}"
    );
    // the repeat key does a ring key again on the bond under the pointer (here a bond of the new ring, away from the first two atoms)
    let mut e = from("CC");
    let b0 = e.doc().bonds[0].id;
    e.key_over("r", SHIFT, Some((false, b0)), None);
    assert_eq!(counts(&e), (6, 6));
    let far = (e.doc().bonds.iter())
        .find(|b| b.a > b0 && b.b > b0)
        .unwrap()
        .id;
    e.key_over("g", 0, Some((false, far)), None);
    assert_eq!(counts(&e), (10, 11));
    // with a focus that came from nowhere the ring shares the focused atom; Shift+6 keeps doing so whatever was walked
    let mut e = from("CCC");
    let ids: Vec<u32> = e.doc().atoms.iter().map(|a| a.id).collect();
    e.key_over("r", 0, None, Some((ids[0], None)));
    assert_eq!(counts(&e), (8, 8), "a ring that shares the focused atom");
    let mut e = from("CCC");
    e.key_over("6", SHIFT, None, Some((ids[2], Some(ids[1]))));
    assert_eq!(counts(&e), (8, 8), "Shift+6 on the focused atom, as before");
    let mut e = from("CCC");
    e.key_over("r", 0, None, Some((ids[2], Some(ids[1]))));
    assert_eq!(
        counts(&e),
        (7, 7),
        "R on the bond just walked: fused (four new atoms, five new bonds)"
    );
}

#[test]
fn plus_and_minus_set_the_charge_of_the_atom_under_the_pointer() {
    let mut e = from("CCN");
    let n = e.doc().atoms.iter().find(|a| a.el == "N").unwrap().id;
    let c = e.doc().atoms[0].id;
    // over an atom, with the select tool: one more, one less, one undo step each, said with the new charge
    let said = one_step(&mut e, "+", 0, (true, n));
    assert_eq!(said, ("draw2.say.charge", "1".to_string()));
    assert_eq!(e.doc().atom(n).unwrap().chg, 1);
    one_step(&mut e, "-", 0, (true, c));
    one_step(&mut e, "-", 0, (true, c));
    assert_eq!(e.doc().atom(c).unwrap().chg, -2);
    // the key typed with Shift (a layout where + is a shifted key) is the same key
    e.key_over("+", SHIFT, Some((true, c)), None);
    assert_eq!(e.doc().atom(c).unwrap().chg, -1);
    // the plain single-bond tool, the tool the page starts with, takes them too
    e.set_tool("bond:1");
    e.key_over("+", 0, Some((true, c)), None);
    assert_eq!(
        (e.doc().atom(c).unwrap().chg, e.tool.name()),
        (0, "bond:1".to_string())
    );
    // with any other tool the keys pick the charge tools, over an atom as over nothing, and change nothing
    for tool in ["ring:6", "charge:+", "atom:N", "erase", "bond:2"] {
        e.set_tool(tool);
        let before = saved(&e);
        e.key_over("-", 0, Some((true, n)), None);
        assert_eq!(
            (saved(&e), e.tool.name()),
            (before, "charge:-".to_string()),
            "{tool}"
        );
    }
    e.set_tool("select");
    let before = saved(&e);
    e.key("+", 0);
    assert_eq!((saved(&e), e.tool.name()), (before, "charge:+".to_string()));
    // the focused atom comes first, as for the letters of the elements, with any tool, and the focus is said
    e.set_tool("ring:6");
    let f = e.key_over("+", 0, Some((true, c)), Some((n, None)));
    assert_eq!(f & (CHANGED | FOCUS), CHANGED | FOCUS);
    assert_eq!(
        (e.doc().atom(n).unwrap().chg, e.doc().atom(c).unwrap().chg),
        (2, 0)
    );
    // the repeat key does it again: on the atom under the pointer, and on a selection as one step
    e.set_tool("select");
    e.key("escape", 0);
    e.key_over("-", 0, Some((true, n)), None);
    e.key_over("g", 0, Some((true, c)), None);
    assert_eq!(
        (e.doc().atom(n).unwrap().chg, e.doc().atom(c).unwrap().chg),
        (1, -1)
    );
    let ids: Vec<u32> = e.doc().atoms.iter().map(|a| a.id).collect();
    e.over.sel_atoms = ids.clone();
    let log = e.session.log_json();
    e.key("g", 0);
    let charges: Vec<i8> = e.doc().atoms.iter().map(|a| a.chg).collect();
    assert_eq!(charges, [-2, -1, 0]);
    assert!(e.undo() > 0);
    assert_eq!(e.session.log_json(), log, "one step for the three atoms");
}
