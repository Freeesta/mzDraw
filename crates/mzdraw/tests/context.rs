//! The context menu: one menu per target (atom, bond, selection, object, empty canvas, empty document), every item runs as one undo
//! step that undoes exactly, an item that is not offered does nothing, and a menu older than the last change is refused.

use mzdraw::context::EMPTY_NOTICE;
use mzdraw::doc::ObjKind;
use mzdraw::editor::{
    ASK, CHANGED, CTRL, HANDLED, MENU, MIDDLE, MOUSE, PEN, SECONDARY, SHIFT, TOUCH,
};
use mzdraw::editor_touch::{ASK_MENU, DOWN, ERASER, MOVE, UP};
use mzdraw::{Editor, Op};
use serde_json::Value;

/// A benzene ring with a text next to it, the ring unselected.
fn drawing() -> Editor {
    let mut e = Editor::default();
    e.set_tool("ring:6a");
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, 0, 0.0);
    e.pointer_event(UP, 1, 300.0, 300.0, MOUSE, 0, 10.0);
    e.set_tool("select");
    let add = |t, x, text: &str| Op::ObjAdd {
        id: None,
        t,
        x,
        y: 0.0,
        x2: 0.0,
        y2: 0.0,
        text: text.into(),
        runs: Vec::new(),
        from: 0,
        to: 0,
        cv: Default::default(),
    };
    e.session.run(&[add(ObjKind::Text, 6.0, "note")]).unwrap();
    e.session.run(&[add(ObjKind::Plus, 8.0, "")]).unwrap();
    e
}

fn atom_px(e: &Editor, id: u32) -> (f64, f64) {
    let a = e.doc().atom(id).unwrap();
    e.view.to_px(a.x, a.y)
}

fn bond_px(e: &Editor, id: u32) -> (f64, f64) {
    let b = e.doc().bond(id).unwrap();
    let (p, q) = (atom_px(e, b.a), atom_px(e, b.b));
    ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0)
}

fn object_px(e: &Editor, id: u32) -> (f64, f64) {
    let o = e.doc().object(id).unwrap();
    e.view.to_px(o.x, o.y)
}

/// Each scenario puts an editor in a state and gives the pixel of the right-click.
fn scenario(name: &str) -> (Editor, (f64, f64)) {
    let mut e = drawing();
    let obj = e.doc().objects[0].id;
    let at = match name {
        "atom" => atom_px(&e, 1),
        "bond" => bond_px(&e, e.doc().bonds[0].id),
        "selection" => {
            e.select_all();
            atom_px(&e, 2)
        }
        "bond selection" => {
            let b = e.doc().bonds[0].id;
            e.over.sel_bonds = vec![b];
            bond_px(&e, b)
        }
        "text" => object_px(&e, obj),
        "plus" => object_px(&e, e.doc().objects[1].id),
        "canvas" => (40.0, 40.0),
        "canvas with history and clipboard" => {
            e.select_all();
            e.copy();
            e.undo();
            e.over.sel_atoms.clear();
            e.over.sel_bonds.clear();
            e.over.sel_objs.clear();
            (40.0, 40.0)
        }
        "empty document" => {
            e = Editor::default();
            (40.0, 40.0)
        }
        _ => unreachable!(),
    };
    (e, at)
}

const SCENARIOS: [&str; 9] = [
    "atom",
    "bond",
    "selection",
    "bond selection",
    "text",
    "plus",
    "canvas",
    "canvas with history and clipboard",
    "empty document",
];

fn parse(menu: &str) -> Value {
    serde_json::from_str(menu).unwrap()
}

/// Every item with an id, children included.
fn items(menu: &Value) -> Vec<&Value> {
    fn walk<'a>(list: &'a Value, out: &mut Vec<&'a Value>) {
        for i in list.as_array().unwrap() {
            out.push(i);
            if i.get("children").is_some() {
                walk(&i["children"], out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&menu["items"], &mut out);
    out
}

fn find<'a>(menu: &'a Value, id: &str) -> &'a Value {
    items(menu)
        .into_iter()
        .find(|i| i["id"] == id)
        .unwrap_or_else(|| panic!("no item {id}"))
}

fn ids(menu: &Value) -> Vec<String> {
    items(menu)
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_atom_menu_has_the_atom_items_and_the_keys_that_are_built() {
    let (mut e, at) = scenario("atom");
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "atom");
    assert_eq!(
        e.over.sel_atoms,
        [1],
        "the atom under the pointer is the selection"
    );
    for id in [
        "atom.element",
        "atom.el.C",
        "atom.el.Cl",
        "atom.el.I",
        "atom.el.more",
        "atom.chg.plus",
        "atom.chg.minus",
        "atom.label",
        "atom.data",
        "atom.ann",
        "edit.copy",
        "edit.cut",
        "edit.delete",
        "atom.connected",
    ] {
        find(&m, id);
    }
    assert_eq!(find(&m, "atom.el.C")["checked"], true);
    assert_eq!(find(&m, "atom.el.N")["checked"], false);
    assert_eq!(find(&m, "atom.el.Cl")["key"], "Shift+C");
    assert_eq!(find(&m, "edit.copy")["key"], "Ctrl+C");
    assert_eq!(find(&m, "edit.delete")["key"], "Del");
    assert_eq!(
        find(&m, "atom.element")["children"]
            .as_array()
            .unwrap()
            .len(),
        10
    );
}

#[test]
fn an_atom_item_changes_the_atom_in_one_undo_step() {
    let (mut e, at) = scenario("atom");
    e.context_menu(at.0, at.1);
    assert_eq!(e.context_run("atom.el.N") & CHANGED, CHANGED);
    assert_eq!(e.doc().atom(1).unwrap().el, "N");
    e.context_menu(at.0, at.1);
    e.context_run("atom.chg.plus");
    assert_eq!(e.doc().atom(1).unwrap().chg, 1);
    assert_eq!(
        e.session.steps(),
        3 + 2,
        "the ring and two objects came first"
    );
    e.undo();
    e.undo();
    assert_eq!(e.doc().atom(1).unwrap().el, "C");
}

#[test]
fn select_connected_selects_the_piece() {
    let (mut e, at) = scenario("atom");
    e.context_menu(at.0, at.1);
    assert_eq!(
        e.context_run("atom.connected") & CHANGED,
        0,
        "a selection is not a change of the document"
    );
    assert_eq!((e.over.sel_atoms.len(), e.over.sel_bonds.len()), (6, 6));
}

#[test]
fn a_bond_menu_marks_the_bond_it_has() {
    let (mut e, at) = scenario("bond");
    let b1 = e.doc().bonds[0].id;
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "bond");
    let b = e.doc().bond(b1).unwrap().o;
    assert_eq!(find(&m, &format!("bond.o.{b}"))["checked"], true);
    assert_eq!(
        find(&m, "bond.reverse")["enabled"],
        false,
        "nothing to reverse on a plain bond"
    );
    assert_eq!(find(&m, "bond.s.down")["key"], "Shift+W");
    e.context_run("bond.s.up");
    assert_eq!(e.doc().bond(b1).unwrap().s, 1);
    let (a0, b0) = (e.doc().bond(b1).unwrap().a, e.doc().bond(b1).unwrap().b);
    let at = bond_px(&e, b1);
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(find(&m, "bond.s.up")["checked"], true);
    assert_eq!(find(&m, "bond.reverse")["enabled"], true);
    e.context_run("bond.reverse");
    let now = e.doc().bond(b1).unwrap();
    assert_eq!(
        (now.a, now.b),
        (b0, a0),
        "the narrow end moved to the other atom"
    );
    // delete removes the bond and keeps its atoms
    let (atoms, bonds) = (e.doc().atoms.len(), e.doc().bonds.len());
    e.context_menu(at.0, at.1);
    e.context_run("bond.delete");
    assert_eq!(
        (e.doc().atoms.len(), e.doc().bonds.len()),
        (atoms, bonds - 1)
    );
}

#[test]
fn a_selection_menu_acts_on_the_whole_selection() {
    let (mut e, at) = scenario("selection");
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "selection");
    assert_eq!(
        (e.over.sel_atoms.len(), e.over.sel_objs.len()),
        (6, 2),
        "a click inside keeps the selection"
    );
    for id in [
        "edit.cut",
        "edit.copy",
        "edit.paste",
        "edit.duplicate",
        "sel.rotate.l",
        "sel.rotate.r",
        "sel.flip.h",
        "sel.flip.v",
        "edit.delete",
        "sel.copyas.molfile",
        "sel.copyas.smiles",
        "sel.copyas.svg",
        "sel.copyas.png",
    ] {
        find(&m, id);
    }
    assert_eq!(
        find(&m, "edit.paste")["enabled"],
        false,
        "nothing was copied"
    );
    let before = e.doc().to_json();
    assert_eq!(e.context_run("sel.rotate.l") & CHANGED, CHANGED);
    assert_ne!(e.doc().to_json(), before);
    e.context_menu(at.0, at.1);
    e.context_run("edit.duplicate");
    assert_eq!(e.doc().atoms.len(), 12);
}

#[test]
fn a_click_outside_the_selection_replaces_it_and_one_on_nothing_clears_it() {
    let (mut e, _) = scenario("selection");
    let far = object_px(&e, e.doc().objects[0].id);
    e.over.sel_atoms = vec![1, 2];
    e.over.sel_bonds.clear();
    e.over.sel_objs.clear();
    let m = parse(&e.context_menu(far.0, far.1));
    assert_eq!(m["target"], "object");
    assert_eq!((e.over.sel_atoms.len(), e.over.sel_objs.len()), (0, 1));
    let m = parse(&e.context_menu(40.0, 40.0));
    assert_eq!(m["target"], "canvas");
    assert_eq!((e.over.sel_atoms.len(), e.over.sel_objs.len()), (0, 0));
}

#[test]
fn copy_as_gives_the_selection_in_each_format() {
    let (mut e, at) = scenario("selection");
    e.context_menu(at.0, at.1);
    assert_eq!(e.context_run("sel.copyas.smiles") & ASK, ASK);
    assert_eq!(e.context_ask(), "copy-as:smiles");
    assert_eq!(e.context_ask(), "", "the ask is read once");
    assert!(e.context_copy_as("molfile").unwrap().contains("V2000"));
    assert!(!e.context_copy_as("smiles").unwrap().is_empty());
    assert!(e.context_copy_as("svg").unwrap().contains("<svg"));
    assert!(e.context_copy_as("pdf").is_err());
    assert!(e.context_png_plan().width > 0);
    assert_eq!(e.context_selection_doc().atoms.len(), 6);
}

#[test]
fn an_object_menu_edits_a_text_and_not_a_plus_sign() {
    let (mut e, at) = scenario("text");
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "object");
    assert_eq!(find(&m, "obj.edit")["enabled"], true);
    let id = e.doc().objects[0].id;
    assert_eq!(e.context_run("obj.edit") & ASK, ASK);
    assert_eq!(e.context_ask(), format!("text:{id}"));
    let (mut e, at) = scenario("plus");
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(find(&m, "obj.edit")["enabled"], false);
    e.context_menu(at.0, at.1);
    e.context_run("edit.delete");
    assert_eq!(e.doc().objects.len(), 1);
}

#[test]
fn the_canvas_menu_offers_the_view_and_the_history() {
    let (mut e, at) = scenario("canvas with history and clipboard");
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "canvas");
    assert!(m.get("notice").is_none());
    assert_eq!(find(&m, "edit.undo")["enabled"], true);
    assert_eq!(
        find(&m, "edit.redo")["enabled"],
        true,
        "the undone step can come back"
    );
    assert_eq!(find(&m, "edit.paste")["enabled"], true);
    assert_eq!(find(&m, "edit.undo")["key"], "Ctrl+Z");
    assert_eq!(find(&m, "edit.redo")["key"], "Ctrl+Shift+Z");
    assert_eq!(find(&m, "edit.all")["key"], "Ctrl+A");
    for id in [
        "canvas.add",
        "canvas.fit",
        "canvas.zoom.in",
        "canvas.zoom.out",
        "canvas.save",
        "canvas.clear",
    ] {
        assert_eq!(find(&m, id)["enabled"], true, "{id}");
    }
    // zoom keeps the point of the click still
    let (x, y) = e.view.to_doc(at.0, at.1);
    let scale = e.view.scale;
    e.context_run("canvas.zoom.in");
    assert!((e.view.scale / scale - 1.25).abs() < 1e-9);
    let back = e.view.to_px(x, y);
    assert!((back.0 - at.0).abs() < 1e-6 && (back.1 - at.1).abs() < 1e-6);
    e.context_menu(at.0, at.1);
    assert_eq!(e.context_run("canvas.save") & ASK, ASK);
    assert_eq!(e.context_ask(), "save-image");
    e.context_menu(at.0, at.1);
    assert_eq!(e.context_run("canvas.clear") & CHANGED, CHANGED);
    assert!(e.doc().is_empty());
}

#[test]
fn the_menu_of_an_empty_document_does_not_offer_to_export() {
    let (mut e, at) = scenario("empty document");
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "canvas");
    assert_eq!(m["notice"], EMPTY_NOTICE);
    assert!(!ids(&m).contains(&"canvas.save".to_string()));
    for id in [
        "edit.all",
        "canvas.clear",
        "edit.undo",
        "edit.redo",
        "edit.paste",
    ] {
        assert_eq!(find(&m, id)["enabled"], false, "{id}");
    }
    assert_eq!(
        e.context_run("canvas.save"),
        0,
        "an export that is not offered does nothing"
    );
    assert_eq!(e.context_ask(), "");
}

#[test]
fn a_menu_older_than_the_last_change_is_refused() {
    for name in SCENARIOS.iter().filter(|n| **n != "empty document") {
        let (mut e, at) = scenario(name);
        let m = parse(&e.context_menu(at.0, at.1));
        let id = (items(&m).into_iter())
            .find(|i| i["enabled"] == true && i.get("children").is_none())
            .map(|i| i["id"].as_str().unwrap().to_string())
            .unwrap();
        // the document changes under the open menu
        e.session
            .run(&[Op::AtomAdd {
                map: None,
                id: None,
                el: "N".into(),
                x: 9.0,
                y: 9.0,
            }])
            .unwrap();
        let doc = e.doc().to_json();
        e.context_run(&id);
        assert_eq!(e.error, "error.draw2.contextStale", "{name}");
        assert_eq!(e.doc().to_json(), doc, "{name}: nothing ran");
        // the selection, the view and a closed menu refuse too
        let (mut e, at) = scenario(name);
        e.context_menu(at.0, at.1);
        e.pan(5.0, 0.0);
        assert_eq!(e.context_run(&id) & CHANGED, 0, "{name}: the view moved");
        e.context_menu(at.0, at.1);
        e.context_close();
        assert_eq!(e.context_run(&id), 0, "{name}: closed");
    }
}

/// The property: every item a menu offers runs; a change of the document is one undo step that restores the identical document and
/// that redo brings back identically; an item that is offered disabled, or not at all, does nothing.
#[test]
fn every_item_runs_and_its_undo_restores_the_identical_document() {
    let mut ran = 0;
    for name in SCENARIOS {
        let (e, at) = scenario(name);
        let mut probe = e;
        let m = parse(&probe.context_menu(at.0, at.1));
        let all = items(&m);
        let leaves: Vec<_> = all.iter().filter(|i| i.get("children").is_none()).collect();
        assert!(!leaves.is_empty(), "{name}");
        let mut seen = ids(&m);
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), all.len(), "{name}: ids are unique");
        for item in leaves {
            let id = item["id"].as_str().unwrap();
            let (mut e, at) = scenario(name);
            e.context_menu(at.0, at.1);
            let (before, steps) = (e.doc().to_json(), e.session.steps());
            let f = e.context_run(id);
            if item["enabled"] != true {
                assert_eq!(f, 0, "{name}: {id} is disabled");
                assert_eq!(e.doc().to_json(), before, "{name}: {id}");
                continue;
            }
            ran += 1;
            assert_eq!(e.error, "", "{name}: {id} is refused");
            if f & ASK != 0 {
                assert_ne!(e.context_ask(), "", "{name}: {id} says what to ask");
            }
            if f & CHANGED == 0 {
                assert_eq!(e.doc().to_json(), before, "{name}: {id} changed nothing");
                continue;
            }
            let after = e.doc().to_json();
            // the history items move along the history: their own undo is the other one
            if id == "edit.undo" || id == "edit.redo" {
                assert_ne!(after, before, "{name}: {id}");
                if id == "edit.undo" {
                    e.redo()
                } else {
                    e.undo()
                };
                assert_eq!(e.doc().to_json(), before, "{name}: the way back of {id}");
                continue;
            }
            assert_eq!(
                e.session.steps(),
                steps + 1,
                "{name}: {id} is one undo step"
            );
            e.undo();
            assert_eq!(e.doc().to_json(), before, "{name}: undo of {id}");
            e.redo();
            assert_eq!(e.doc().to_json(), after, "{name}: redo of {id}");
        }
    }
    assert!(ran >= 60, "{ran} items ran");
}

#[test]
fn a_selection_of_a_bond_alone_has_nothing_to_copy_and_deletes_the_bond_only() {
    let (mut e, at) = scenario("bond selection");
    let b = e.doc().bonds[0].id;
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "selection");
    assert_eq!(
        (e.over.sel_atoms.len(), e.over.sel_bonds.clone()),
        (0, vec![b]),
        "the selection is kept as it was"
    );
    for id in [
        "edit.cut",
        "edit.copy",
        "edit.duplicate",
        "sel.rotate.l",
        "sel.flip.h",
        "sel.copyas.molfile",
        "sel.copyas.smiles",
    ] {
        assert_eq!(find(&m, id)["enabled"], false, "{id}");
    }
    assert_eq!(find(&m, "edit.delete")["enabled"], true);
    let (atoms, bonds) = (e.doc().atoms.len(), e.doc().bonds.len());
    assert_eq!(e.context_run("edit.delete") & CHANGED, CHANGED);
    assert_eq!(
        (e.doc().atoms.len(), e.doc().bonds.len()),
        (atoms, bonds - 1)
    );
}

#[test]
fn the_charge_items_are_disabled_at_the_limit_of_the_charge() {
    let (mut e, at) = scenario("atom");
    for (chg, plus, minus) in [(3, true, true), (4, false, true), (-4, true, false)] {
        let set = Op::AtomSet {
            map: None,
            id: 1,
            el: None,
            chg: Some(chg),
            iso: None,
            rad: None,
            h: None,
            lab: None,
            lp: None,
        };
        e.session.run(&[set]).unwrap();
        let m = parse(&e.context_menu(at.0, at.1));
        assert_eq!(find(&m, "atom.chg.plus")["enabled"], plus, "charge {chg}");
        assert_eq!(find(&m, "atom.chg.minus")["enabled"], minus, "charge {chg}");
    }
}

#[test]
fn a_coordinate_that_is_not_finite_never_reaches_the_view() {
    for (x, y) in [
        (f64::NAN, 10.0),
        (10.0, f64::INFINITY),
        (f64::NEG_INFINITY, f64::NAN),
    ] {
        let (mut e, _) = scenario("canvas");
        let m = parse(&e.context_menu(x, y));
        assert_eq!(m["target"], "canvas");
        for id in ["canvas.zoom.in", "canvas.zoom.out"] {
            e.context_menu(x, y);
            e.context_run(id);
            let v = e.view;
            assert!(
                v.scale.is_finite() && v.ox.is_finite() && v.oy.is_finite(),
                "{id} at ({x}, {y}): {v:?}"
            );
        }
    }
    // and the zoom of the editor itself ignores what it cannot use
    let (mut e, _) = scenario("canvas");
    let view = e.view;
    for (x, y, f) in [
        (f64::NAN, 1.0, 1.1),
        (1.0, 1.0, f64::INFINITY),
        (1.0, 1.0, 0.0),
        (1.0, 1.0, -2.0),
    ] {
        assert_eq!(e.zoom(x, y, f), 0);
    }
    assert_eq!(
        (e.view.scale, e.view.ox, e.view.oy),
        (view.scale, view.ox, view.oy)
    );
}

#[test]
fn a_finger_or_a_pen_held_still_asks_for_the_menu_and_a_mouse_does_not() {
    for kind in [TOUCH, PEN] {
        let (mut e, at) = scenario("atom");
        e.set_tool("atom:N");
        let doc = e.doc().to_json();
        // held half a second over an atom: the menu is asked for, the atom is selected, the tool does not act
        e.pointer_event(DOWN, 1, at.0, at.1, kind, 0, 1000.0);
        let f = e.pointer_event(UP, 1, at.0, at.1, kind, 0, 1600.0);
        assert_eq!(f & (MENU | HANDLED), MENU | HANDLED, "kind {kind}");
        assert_eq!(e.over.sel_atoms, [1]);
        assert_eq!(e.doc().to_json(), doc, "the tool did not act");
        // held over an empty spot with a tool that would draw: the menu, no atom
        e.pointer_event(DOWN, 1, 40.0, 40.0, kind, 0, 2000.0);
        let f = e.pointer_event(UP, 1, 40.0, 40.0, kind, 0, 2700.0);
        assert_ne!(f & MENU, 0, "kind {kind}: empty canvas");
        assert_eq!(e.doc().to_json(), doc, "kind {kind}: nothing was drawn");
        // a short press is the tool's, not the menu's
        e.pointer_event(DOWN, 1, 40.0, 40.0, kind, 0, 3000.0);
        let f = e.pointer_event(UP, 1, 40.0, 40.0, kind, 0, 3100.0);
        assert_eq!(f & MENU, 0, "kind {kind}: short");
        assert_ne!(e.doc().to_json(), doc, "kind {kind}: the tool drew");
    }
    // moved: a drag; a mouse held still: a click; the eraser end of a pen held still: no menu
    let (mut e, at) = scenario("atom");
    e.pointer_event(DOWN, 1, at.0, at.1, TOUCH, 0, 0.0);
    e.pointer_event(MOVE, 1, at.0 + 30.0, at.1, TOUCH, 0, 300.0);
    assert_eq!(
        e.pointer_event(UP, 1, at.0 + 30.0, at.1, TOUCH, 0, 900.0) & MENU,
        0
    );
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, 0, 2000.0);
    assert_eq!(
        e.pointer_event(UP, 1, at.0, at.1, MOUSE, 0, 3000.0) & MENU,
        0
    );
    e.pointer_event(DOWN, 1, at.0, at.1, PEN, ERASER, 4000.0);
    assert_eq!(
        e.pointer_event(UP, 1, at.0, at.1, PEN, ERASER, 4800.0) & MENU,
        0
    );
}

#[test]
fn control_with_the_main_button_is_the_secondary_click_when_the_system_asks_for_its_menu() {
    // a Mac: Control + click arrives as a press of the main button with Control held, then the system asks for its menu
    let (mut e, at) = scenario("atom");
    e.set_tool("atom:N");
    let doc = e.doc().to_json();
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, CTRL, 0.0);
    let f = e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, CTRL, 1.0);
    assert_eq!(f & (MENU | HANDLED), MENU | HANDLED);
    // the release that follows uses no tool and asks nothing more
    let f = e.pointer_event(UP, 1, at.0, at.1, MOUSE, CTRL, 90.0);
    assert_eq!(f & (MENU | CHANGED), 0);
    assert_eq!(e.doc().to_json(), doc, "the tool did not act");
    // asked twice for one press: answered once
    assert_eq!(
        e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, CTRL, 95.0),
        0
    );

    // the selection is what it was before the press, as after a click of the secondary button
    let (mut e, at) = scenario("atom");
    let other = atom_px(&e, 3);
    e.pointer_event(DOWN, 1, other.0, other.1, MOUSE, 0, 0.0);
    e.pointer_event(UP, 1, other.0, other.1, MOUSE, 0, 10.0);
    assert_eq!(e.over.sel_atoms, [3]);
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, CTRL, 100.0);
    assert_ne!(
        e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, CTRL, 101.0) & MENU,
        0
    );
    e.pointer_event(UP, 1, at.0, at.1, MOUSE, CTRL, 190.0);
    assert_eq!(e.over.sel_atoms, [3]);

    // without Control the press stays a press (a system that asks while the main button is down is not a secondary click)
    let (mut e, at) = scenario("atom");
    e.set_tool("atom:N");
    let doc = e.doc().to_json();
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, 0, 0.0);
    assert_eq!(e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, 0, 1.0), 0);
    e.pointer_event(UP, 1, at.0, at.1, MOUSE, 0, 90.0);
    assert_ne!(e.doc().to_json(), doc, "the tool drew");

    // Control + drag is a drag: once the press has moved the question is not answered
    let (mut e, at) = scenario("atom");
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, CTRL, 0.0);
    e.pointer_event(MOVE, 1, at.0 + 40.0, at.1, MOUSE, CTRL, 50.0);
    assert_eq!(
        e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, CTRL, 60.0),
        0
    );
    e.pointer_event(UP, 1, at.0 + 40.0, at.1, MOUSE, CTRL, 90.0);

    // the secondary button, a finger, a pen, the menu key and no press at all: they ask for the menu themselves, once
    let (mut e, at) = scenario("atom");
    assert_eq!(e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, 0, 0.0), 0);
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, SECONDARY | CTRL, 10.0);
    assert_eq!(
        e.pointer_event(ASK_MENU, 0, at.0, at.1, MOUSE, SECONDARY, 11.0),
        0
    );
    assert_ne!(e.pointer_event(UP, 1, at.0, at.1, MOUSE, 0, 90.0) & MENU, 0);
    for kind in [TOUCH, PEN] {
        e.pointer_event(DOWN, 1, at.0, at.1, kind, CTRL, 1000.0);
        for asked_as in [MOUSE, kind] {
            assert_eq!(
                e.pointer_event(ASK_MENU, 0, at.0, at.1, asked_as, 0, 1600.0),
                0
            );
        }
        assert_ne!(
            e.pointer_event(UP, 1, at.0, at.1, kind, 0, 1700.0) & MENU,
            0
        );
    }
}

#[test]
fn the_menu_key_and_shift_f10_ask_for_the_menu_at_the_focus() {
    let (mut e, _) = scenario("canvas");
    assert_eq!(e.key("ContextMenu", 0) & (MENU | HANDLED), MENU | HANDLED);
    assert_eq!(e.key("F10", SHIFT) & MENU, MENU);
    assert_eq!(e.key("F10", 0) & MENU, 0, "F10 alone is not the menu");
    // nothing focused or selected: the middle of the canvas; the focus: that atom; else the first selected object
    assert_eq!(e.context_anchor(800.0, 600.0), (400.0, 300.0));
    assert_eq!(e.context_anchor(f64::NAN, 600.0), (0.0, 300.0));
    e.key("Home", 0);
    let on = atom_px(&e, e.over.focus.unwrap());
    assert_eq!(e.context_anchor(800.0, 600.0), on);
    let m = parse(&e.context_menu(on.0, on.1));
    assert_eq!(
        m["target"], "atom",
        "the menu at the anchor is the menu of the focused atom"
    );
    e.over.focus = None;
    e.over.sel_atoms.clear();
    e.over.sel_bonds.clear();
    let obj = e.doc().objects[0].id;
    e.over.sel_objs = vec![obj];
    assert_eq!(e.context_anchor(800.0, 600.0), object_px(&e, obj));
    e.over.sel_objs.clear();
    e.over.sel_atoms = vec![3, 4];
    assert_eq!(e.context_anchor(800.0, 600.0), atom_px(&e, 3));
}

#[test]
fn the_menu_is_valid_until_the_state_it_was_built_from_changes() {
    let (mut e, at) = scenario("atom");
    assert!(!e.context_valid(), "no menu yet");
    e.context_menu(at.0, at.1);
    assert!(e.context_valid());
    e.pointer_move(1.0, 1.0, MOUSE);
    assert!(
        e.context_valid(),
        "a pointer over the canvas changes nothing the menu depends on"
    );
    e.zoom(at.0, at.1, 1.1);
    assert!(!e.context_valid(), "the view moved");
    e.context_menu(at.0, at.1);
    e.over.sel_atoms.push(2);
    assert!(!e.context_valid(), "the selection changed");
    e.context_menu(at.0, at.1);
    e.undo();
    assert!(!e.context_valid(), "the document changed");
    e.context_menu(at.0, at.1);
    e.context_close();
    assert!(!e.context_valid(), "closed");
}

#[test]
fn data_and_annotation_are_asked_for_the_structure_anchor() {
    let (mut e, _) = scenario("atom");
    let at = atom_px(&e, 3);
    for (id, what) in [("atom.data", "data"), ("atom.ann", "annotation")] {
        e.context_menu(at.0, at.1);
        assert_eq!(e.context_run(id) & ASK, ASK);
        assert_eq!(
            e.context_ask(),
            format!("{what}:1"),
            "the first atom of the ring, not the one clicked"
        );
    }
}

#[test]
fn the_secondary_button_asks_for_the_menu_and_its_drag_pans() {
    let (mut e, at) = scenario("atom");
    e.set_tool("atom:N");
    let doc = e.doc().to_json();
    // pressed and released in place: the menu is asked for on release, the tool does not act
    let f = e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, SECONDARY, 0.0);
    assert_eq!(
        f & (MENU | HANDLED),
        HANDLED,
        "nothing is asked before the release"
    );
    let f = e.pointer_event(UP, 1, at.0, at.1, MOUSE, 0, 50.0);
    assert_eq!(f & (MENU | HANDLED), MENU | HANDLED);
    assert_eq!(e.doc().to_json(), doc);
    // a small shake is still a click; a drag pans the view (the first move past the slop takes the whole way) and asks for nothing
    let view = (e.view.ox, e.view.oy);
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, SECONDARY, 100.0);
    e.pointer_event(MOVE, 1, at.0 + 2.0, at.1, MOUSE, SECONDARY, 110.0);
    assert_eq!(
        (e.view.ox, e.view.oy),
        view,
        "within the slop the view stays"
    );
    e.pointer_event(MOVE, 1, at.0 + 30.0, at.1 + 10.0, MOUSE, SECONDARY, 120.0);
    assert_eq!((e.view.ox - view.0, e.view.oy - view.1), (30.0, 10.0));
    e.pointer_event(MOVE, 1, at.0 + 40.0, at.1 + 10.0, MOUSE, SECONDARY, 130.0);
    assert_eq!(e.view.ox - view.0, 40.0);
    let f = e.pointer_event(UP, 1, at.0 + 40.0, at.1 + 10.0, MOUSE, 0, 140.0);
    assert_eq!(f & MENU, 0, "a drag is not a click");
    assert_eq!(e.doc().to_json(), doc);
    // the middle button pans and never asks for the menu, even in place
    let view = (e.view.ox, e.view.oy);
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, MIDDLE, 200.0);
    e.pointer_event(MOVE, 1, 310.0, 300.0, MOUSE, MIDDLE, 210.0);
    assert_eq!(e.view.ox - view.0, 10.0);
    assert_eq!(
        e.pointer_event(UP, 1, 310.0, 300.0, MOUSE, 0, 220.0) & MENU,
        0
    );
    e.pointer_event(DOWN, 1, 300.0, 300.0, MOUSE, MIDDLE, 300.0);
    assert_eq!(
        e.pointer_event(UP, 1, 300.0, 300.0, MOUSE, 0, 310.0) & MENU,
        0
    );
    // a cancelled press asks for nothing; the left button is a left button again after all of it
    e.pointer_event(DOWN, 1, at.0, at.1, MOUSE, SECONDARY, 400.0);
    assert_eq!(e.pointer_event(3, 1, at.0, at.1, MOUSE, 0, 410.0) & MENU, 0);
    e.pointer_event(DOWN, 1, 40.0, 40.0, MOUSE, 0, 500.0);
    e.pointer_event(UP, 1, 40.0, 40.0, MOUSE, 0, 510.0);
    assert_ne!(e.doc().to_json(), doc, "the tool draws again");
}

#[test]
fn the_barrel_button_of_a_pen_asks_for_the_menu_and_never_uses_the_tool() {
    let (mut e, at) = scenario("atom");
    e.set_tool("atom:N");
    let doc = e.doc().to_json();
    let f = e.pointer_event(DOWN, 1, at.0, at.1, PEN, SECONDARY, 0.0);
    assert_eq!(f & (MENU | HANDLED), MENU | HANDLED, "asked at the press");
    assert_eq!(
        e.pointer_event(UP, 1, at.0, at.1, PEN, 0, 30.0) & MENU,
        0,
        "once"
    );
    assert_eq!(e.doc().to_json(), doc, "no atom, no bond");
    // the tip alone draws, the eraser end (which also reports a button) erases
    e.pointer_event(DOWN, 1, 40.0, 40.0, PEN, 0, 100.0);
    e.pointer_event(UP, 1, 40.0, 40.0, PEN, 0, 130.0);
    assert_ne!(e.doc().to_json(), doc);
    let f = e.pointer_event(
        DOWN,
        1,
        40.0,
        40.0,
        PEN,
        SECONDARY | mzdraw::editor_touch::ERASER,
        200.0,
    );
    assert_eq!(f & MENU, 0);
}

/// A chain of three carbons drawn at the centre, with the select tool.
fn propane() -> Editor {
    let mut e = Editor::default();
    e.session
        .replay(r#"[{"op":"chain","n":2,"x":0,"y":0,"deg":30}]"#)
        .unwrap();
    e.set_tool("select");
    e
}

#[test]
fn the_menu_of_an_atom_offers_the_commands_of_the_hover_keys_and_runs_them_as_the_keys_do() {
    let mut e = propane();
    let end = e.doc().atoms[0].id;
    let at = atom_px(&e, end);
    let m = parse(&e.context_menu(at.0, at.1));
    // a group "Grow" after the colour and before Copy, with the substituents, the rings and the chains, each with the key that does the same
    let all = ids(&m);
    let place = |id: &str| {
        all.iter()
            .position(|i| i == id)
            .unwrap_or_else(|| panic!("no {id}"))
    };
    assert!(place("colour.custom") < place("hot.add") && place("hot.repeat") < place("edit.copy"));
    assert_eq!(find(&m, "hot.add")["label"], "Grow");
    let add = find(&m, "hot.add");
    let kids: Vec<&str> = (add["children"].as_array().unwrap().iter())
        .map(|k| k["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        kids,
        [
            "hot.sprout.C",
            "hot.sprout.N",
            "hot.sprout.O",
            "hot.sprout.S",
            "hot.sprout.F",
            "hot.sprout.Cl",
            "hot.sprout.Br",
            "hot.sprout.O2",
            "hot.six",
            "hot.sixBenzene",
            "hot.chain.2",
            "hot.chain.3",
            "hot.chain.4"
        ]
    );
    assert_eq!(find(&m, "hot.sprout.O")["key"], "Alt+O");
    assert_eq!(find(&m, "hot.sprout.Cl")["key"], "Alt+Shift+C");
    assert_eq!(find(&m, "hot.sprout.O2")["key"], "=");
    assert_eq!(find(&m, "hot.sixBenzene")["key"], "Shift+R");
    assert_eq!(find(&m, "hot.chain.3")["key"], "Alt+3");
    // nothing was done by a key yet: nothing to repeat
    assert_eq!(find(&m, "hot.repeat")["enabled"], false);
    assert_eq!(find(&m, "hot.repeat")["key"], "G");
    // an item runs the command of the key: one undo step, the same log as the key
    let before = e.doc().to_json();
    assert_ne!(e.context_run("hot.sprout.O2") & CHANGED, 0);
    let by_menu = (e.doc().to_json(), e.session.log_json());
    assert!(e.undo() > 0);
    assert_eq!(e.doc().to_json(), before);
    let mut k = propane();
    k.key_over("=", 0, Some((true, end)), None);
    assert_eq!((k.doc().to_json(), k.session.log_json()), by_menu);
    // after it, "Repeat" is offered on another atom and does the same there
    assert!(e.redo() > 0);
    let other = e.doc().atoms[2].id;
    let at = atom_px(&e, other);
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(find(&m, "hot.repeat")["enabled"], true);
    let n = e.doc().atoms.len();
    assert_ne!(e.context_run("hot.repeat") & CHANGED, 0);
    assert_eq!(e.doc().atoms.len(), n + 1);
    assert_eq!(e.doc().atoms.last().unwrap().el, "O");
    // an item the key would refuse is offered disabled and does nothing: a double bond on a carbon with one valence left
    let mid = e.doc().atoms[1].id;
    e.key_over("o", mzdraw::editor::ALT, Some((true, mid)), None);
    let at = atom_px(&e, mid);
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(find(&m, "hot.sprout.O2")["enabled"], false);
    assert_eq!(find(&m, "hot.six")["enabled"], false);
    assert_eq!(find(&m, "hot.sprout.F")["enabled"], true);
    let before = e.doc().to_json();
    assert_eq!(e.context_run("hot.sprout.O2"), 0);
    assert_eq!(e.doc().to_json(), before);
}

#[test]
fn the_menu_of_a_bond_offers_the_fused_rings_and_the_repeat_of_a_bond_command() {
    let mut e = propane();
    let b = e.doc().bonds[0].clone();
    let (p, q) = (atom_px(&e, b.a), atom_px(&e, b.b));
    let at = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
    let m = parse(&e.context_menu(at.0, at.1));
    assert_eq!(m["target"], "bond");
    let kids: Vec<&str> = (find(&m, "hot.add")["children"].as_array().unwrap().iter())
        .map(|k| k["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        kids,
        [
            "hot.fuseBenzene",
            "hot.fuse.6",
            "hot.fuse.5",
            "hot.fuse.3",
            "hot.fuse.4",
            "hot.fuse.7",
            "hot.fuse.8"
        ]
    );
    assert_eq!(find(&m, "hot.fuseBenzene")["key"], "Shift+R");
    assert_eq!(find(&m, "hot.fuse.6")["key"], "Shift+6");
    assert_eq!(find(&m, "hot.fuse.5")["key"], "Shift+5");
    // the last key command was none: after a command of atoms "Repeat" is still not offered on a bond
    assert_eq!(find(&m, "hot.repeat")["enabled"], false);
    let before = e.doc().to_json();
    assert_ne!(e.context_run("hot.fuseBenzene") & CHANGED, 0);
    assert_eq!(e.doc().atoms.len(), 7);
    assert_eq!(e.doc().bonds.iter().filter(|x| x.o == 2).count(), 3);
    assert!(e.undo() > 0);
    assert_eq!(e.doc().to_json(), before);
    // a command of bonds repeats from the menu of another bond; a command of atoms does not show there
    assert!(e.redo() > 0);
    let far = (e.doc().bonds.iter())
        .rev()
        .find(|x| x.a > 3 && x.b > 3)
        .unwrap()
        .clone();
    let (p, q) = (atom_px(&e, far.a), atom_px(&e, far.b));
    let m = parse(&e.context_menu((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
    assert_eq!(find(&m, "hot.repeat")["enabled"], true);
    assert_ne!(e.context_run("hot.repeat") & CHANGED, 0);
    assert_eq!(e.doc().atoms.len(), 11);
    e.key_over("n", 0, Some((true, 1)), None);
    let (p, q) = (atom_px(&e, far.a), atom_px(&e, far.b));
    let m = parse(&e.context_menu((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
    assert_eq!(
        find(&m, "hot.repeat")["enabled"],
        false,
        "the last command is one of atoms"
    );
}

#[test]
fn every_item_of_the_hover_key_commands_is_worded_in_the_catalog_of_the_page() {
    let lang = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/lang/mzdraw.js"),
    )
    .unwrap();
    // the English catalog as (key, text) pairs: the lines `"key": "text",`
    let catalog: std::collections::BTreeMap<String, String> = lang
        .lines()
        .filter_map(|l| {
            let l = l.trim().trim_end_matches(',');
            let (k, v) = l.split_once("\": \"")?;
            Some((
                k.strip_prefix('"')?.to_string(),
                v.strip_suffix('"')?.to_string(),
            ))
        })
        .collect();
    let texts = mzdraw::hotkeys::menu_texts();
    // the group, 13 items of an atom, 7 of a bond, Repeat; no id twice
    assert_eq!(texts.len(), 22);
    let mut ids: Vec<&str> = texts.iter().map(|t| t.0.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), texts.len());
    // the page words an item by `draw2.ctx.<id>`: the key is there, and its text is the text the module gives for the same item
    // (the menu of a request, which has no catalog, and the menu of the page say the same)
    for (id, text) in &texts {
        let key = format!("draw2.ctx.{id}");
        assert_eq!(catalog.get(&key), Some(text), "{key}");
    }
    // and the catalog holds no entry of this family for an item that is not in the menus
    let family: Vec<&String> = (catalog.keys())
        .filter(|k| k.starts_with("draw2.ctx.hot."))
        .collect();
    assert_eq!(family.len(), texts.len(), "{family:?}");
}

/// Where the menu stands (`context::place`): beside the point that opened it and never over it (the finger is still there when the
/// menu shows; its release would press the item under it), inside the window, cut to the room where a narrow window leaves no side.
#[test]
fn the_menu_stands_beside_the_point_and_never_over_it() {
    use mzdraw::context::place;
    // room on the right and below: right of the point, below it, whole
    assert_eq!(
        place(400.0, 300.0, 6.0, 252.0, 400.0, 1280.0, 800.0),
        (406.0, 306.0, 0.0)
    );
    // at the right and bottom edges: left of the point, above it
    assert_eq!(
        place(1270.0, 790.0, 12.0, 252.0, 400.0, 1280.0, 800.0),
        (1006.0, 378.0, 0.0)
    );
    // beside the point but taller than the room below and above: as high as the window allows (the point is beside it, not under)
    assert_eq!(
        place(400.0, 300.0, 6.0, 252.0, 700.0, 1280.0, 800.0),
        (406.0, 4.0, 0.0)
    );
    // a phone held upright (412 x 839), a finger in the middle: no side holds a menu of 252 px. A tall menu is cut to the room
    // below the finger; with the finger low on the page, to the room above it; a short menu stands whole below or above
    assert_eq!(
        place(206.0, 300.0, 12.0, 252.0, 582.0, 412.0, 839.0),
        (156.0, 312.0, 523.0)
    );
    assert_eq!(
        place(206.0, 500.0, 12.0, 252.0, 582.0, 412.0, 839.0),
        (156.0, 4.0, 484.0)
    );
    assert_eq!(
        place(206.0, 300.0, 12.0, 252.0, 200.0, 412.0, 839.0),
        (156.0, 312.0, 0.0)
    );
    assert_eq!(
        place(206.0, 700.0, 12.0, 252.0, 200.0, 412.0, 839.0),
        (156.0, 488.0, 0.0)
    );
    // every point of several windows, a mouse and a finger, several menus: the menu is inside the window and the point is not in it
    for (win_w, win_h) in [
        (320.0, 568.0),
        (412.0, 839.0),
        (768.0, 1024.0),
        (863.0, 360.0),
        (1280.0, 800.0),
    ] {
        for (w, h) in [
            (200.0, 120.0),
            (252.0, 582.0),
            (252.0, 1154.0),
            (312.0, 300.0),
        ] {
            for off in [6.0, 12.0] {
                let (mut x, mut n) = (0.0, 0);
                while x <= win_w {
                    let mut y = 0.0;
                    while y <= win_h {
                        let (left, top, max) = place(x, y, off, w, h, win_w, win_h);
                        let shown = if max > 0.0 {
                            max.min(h)
                        } else {
                            h.min(win_h - 8.0)
                        };
                        let what = format!(
                            "{x},{y} off {off} menu {w}x{h} in {win_w}x{win_h}: {left},{top},{max}"
                        );
                        assert!(left >= 4.0 && left + w <= win_w - 4.0, "{what}");
                        assert!(top >= 4.0 && top + shown <= win_h - 4.0 + 1e-9, "{what}");
                        let over = x >= left && x <= left + w && y >= top && y <= top + shown;
                        assert!(!over, "the menu is over the point: {what}");
                        y += 7.0;
                        n += 1;
                    }
                    x += 7.0;
                }
                assert!(n > 1000);
            }
        }
    }
    // numbers that are not finite poison nothing
    let (l, t, m) = place(f64::NAN, f64::INFINITY, 12.0, 252.0, 300.0, 412.0, 839.0);
    assert!(l.is_finite() && t.is_finite() && m.is_finite());
}

/// While the menu is open a press on the canvas only closes it: the tool takes neither the press nor its moves nor its release
/// (a tap meant to put the menu away drew a bond). The press after it is for the tool again. The secondary button and the barrel
/// button of a pen are not held back: they ask for the menu of the new point.
#[test]
fn a_press_on_the_canvas_while_the_menu_is_open_only_closes_it() {
    for (kind, id) in [(TOUCH, 7), (PEN, 1), (MOUSE, 1)] {
        let mut e = drawing();
        e.set_tool("bond:1");
        let (doc, steps) = (e.doc().to_json(), e.session.steps());
        // the menu of the empty canvas is open
        e.context_menu_at(500.0, 500.0, kind);
        assert!(e.context_open() && e.context_valid());
        // a press and a drag on the empty canvas, as long as a bond: nothing is drawn, no preview, the menu is closed
        let f = e.pointer_event(DOWN, id, 520.0, 100.0, kind, 0, 5000.0);
        assert_eq!(f & HANDLED, HANDLED, "the press is taken");
        assert!(!e.context_open() && !e.context_valid());
        assert_eq!(e.pointer_event(MOVE, id, 580.0, 100.0, kind, 0, 5050.0), 0);
        assert!(e.over.preview.is_none(), "no bond is being drawn");
        let f = e.pointer_event(UP, id, 580.0, 100.0, kind, 0, 5100.0);
        assert_eq!(
            f & (CHANGED | MENU),
            0,
            "the release draws nothing and asks for no menu"
        );
        assert_eq!((e.doc().to_json(), e.session.steps()), (doc.clone(), steps));
        // the next press is for the tool: a bond is drawn
        e.pointer_event(DOWN, id, 520.0, 100.0, kind, 0, 7000.0);
        e.pointer_event(UP, id, 520.0, 100.0, kind, 0, 7050.0);
        assert_eq!(e.session.steps(), steps + 1, "kind {kind}");
    }
    // a press held long while the menu is open is no long press either: it closed the menu, it asks for none
    let mut e = drawing();
    e.context_menu_at(500.0, 500.0, TOUCH);
    e.pointer_event(DOWN, 7, 300.0, 260.0, TOUCH, 0, 5000.0);
    let f = e.pointer_event(UP, 7, 300.0, 260.0, TOUCH, 0, 6000.0);
    assert_eq!(f & MENU, 0);
    // the secondary button goes through: its release asks for the menu of the new point; so does the barrel button of a pen
    let mut e = drawing();
    e.context_menu_at(500.0, 500.0, MOUSE);
    e.pointer_event(DOWN, 1, 100.0, 100.0, MOUSE, SECONDARY, 5000.0);
    let f = e.pointer_event(UP, 1, 100.0, 100.0, MOUSE, 0, 5050.0);
    assert_eq!(f & MENU, MENU);
    let mut e = drawing();
    e.context_menu_at(500.0, 500.0, PEN);
    let f = e.pointer_event(DOWN, 1, 100.0, 100.0, PEN, SECONDARY, 5000.0);
    assert_eq!(f & MENU, MENU);
    // the secondary click of a Mac (Control with the main button, then the system asks for its menu) goes through as well: the
    // press closes the menu, the question asks for the menu of the new point, once, and the tool draws nothing
    let mut e = drawing();
    e.set_tool("bond:1");
    let (doc, steps) = (e.doc().to_json(), e.session.steps());
    e.context_menu_at(500.0, 500.0, MOUSE);
    e.pointer_event(DOWN, 1, 100.0, 100.0, MOUSE, CTRL, 5000.0);
    assert!(!e.context_open());
    let f = e.pointer_event(ASK_MENU, 0, 100.0, 100.0, MOUSE, CTRL, 5001.0);
    assert_eq!(f & (MENU | HANDLED), MENU | HANDLED);
    assert_eq!(
        e.pointer_event(ASK_MENU, 0, 100.0, 100.0, MOUSE, CTRL, 5002.0),
        0
    );
    let f = e.pointer_event(UP, 1, 100.0, 100.0, MOUSE, CTRL, 5050.0);
    assert_eq!(f & (MENU | CHANGED), 0);
    assert_eq!((e.doc().to_json(), e.session.steps()), (doc, steps));
    // without Control the question is not answered: the press only closed the menu
    let mut e = drawing();
    e.context_menu_at(500.0, 500.0, MOUSE);
    e.pointer_event(DOWN, 1, 100.0, 100.0, MOUSE, 0, 5000.0);
    assert_eq!(
        e.pointer_event(ASK_MENU, 0, 100.0, 100.0, MOUSE, 0, 5001.0),
        0
    );
    // with no menu open a press is the tool's, as ever
    let mut e = drawing();
    e.set_tool("bond:1");
    let steps = e.session.steps();
    e.pointer_event(DOWN, 7, 520.0, 100.0, TOUCH, 0, 5000.0);
    e.pointer_event(UP, 7, 520.0, 100.0, TOUCH, 0, 5050.0);
    assert_eq!(e.session.steps(), steps + 1);
}
