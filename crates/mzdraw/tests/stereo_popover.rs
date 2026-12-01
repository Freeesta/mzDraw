//! Setting an enhanced-stereo group from the page (arch-std-12, the popover): the group "Stereo group" of the menu of a
//! stereocentre, and of a selection that holds one. Every item is the operation `stereo.group`, one undo step; an atom that is no
//! stereocentre has no such group in its menu. The focus line says the group. Synthetic structures only.

use mzdraw::editor::CHANGED;
use mzdraw::Editor;
use serde_json::Value;

fn drawn(smiles: &str) -> Editor {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    e.set_tool("select");
    e
}

fn menu_at(e: &mut Editor, atom: u32) -> Value {
    let a = e.doc().atom(atom).unwrap();
    let (x, y) = e.view.to_px(a.x, a.y);
    serde_json::from_str(&e.context_menu(x, y)).unwrap()
}

/// The children of the group "Stereo group" of a menu, as (id, label, checked).
fn group(menu: &Value) -> Option<Vec<(String, String, bool)>> {
    let g = (menu["items"].as_array().unwrap().iter()).find(|i| i["id"] == "atom.stg")?;
    assert_eq!(g["label"], "Stereo group");
    Some(
        (g["children"].as_array().unwrap().iter())
            .map(|c| {
                assert_eq!(c["enabled"], true);
                (
                    c["id"].as_str().unwrap().to_string(),
                    c["label"].as_str().unwrap().to_string(),
                    c["checked"] == true,
                )
            })
            .collect(),
    )
}

fn ids(items: &[(String, String, bool)]) -> Vec<&str> {
    items.iter().map(|i| i.0.as_str()).collect()
}

fn ticked(items: &[(String, String, bool)]) -> Vec<&str> {
    (items.iter().filter(|i| i.2))
        .map(|i| i.0.as_str())
        .collect()
}

#[test]
fn the_menu_of_a_stereocentre_sets_its_group_and_no_other_atom_has_it() {
    // (S)-alanine: atom 2 is the centre
    let mut e = drawn("C[C@H](N)C(=O)O");
    let items = group(&menu_at(&mut e, 2)).unwrap();
    assert_eq!(
        ids(&items),
        [
            "atom.stg.abs",
            "atom.stg.and1",
            "atom.stg.or1",
            "atom.stg.none"
        ]
    );
    assert_eq!(items[1].1, "New and group (and1)");
    assert_eq!(ticked(&items), ["atom.stg.none"]);
    // an atom that is no stereocentre: the menu has no such group (the methyl, the carboxyl carbon)
    for atom in [1, 4] {
        assert!(group(&menu_at(&mut e, atom)).is_none(), "atom {atom}");
    }
    // the item is the operation `stereo.group`, one undo step
    let (before, steps) = (e.doc().to_json(), e.session.steps());
    let menu = menu_at(&mut e, 2);
    assert!(group(&menu).is_some());
    let f = e.context_run("atom.stg.and1");
    assert_eq!(f & CHANGED, CHANGED);
    assert_eq!(e.doc().atom(2).unwrap().stg(), "and1");
    assert_eq!(e.session.steps(), steps + 1);
    assert_eq!(e.said, ("draw2.say.stereoGroup", "and1".to_string()));
    assert!(
        e.session
            .log_json()
            .ends_with(r#"{"op":"stereo.group","atoms":[2],"g":"and1"}]"#),
        "{}",
        e.session.log_json()
    );
    // the menu now lists the group it has, ticked, and offers a new one
    let items = group(&menu_at(&mut e, 2)).unwrap();
    assert_eq!(
        ids(&items),
        [
            "atom.stg.abs",
            "atom.stg.and1",
            "atom.stg.and2",
            "atom.stg.or1",
            "atom.stg.none"
        ]
    );
    assert_eq!(items[1].1, "And 1 (and1)");
    assert_eq!(ticked(&items), ["atom.stg.and1"]);
    // the group it has already: nothing changes, no step
    assert_eq!(e.context_run("atom.stg.and1") & CHANGED, 0);
    assert_eq!(e.session.steps(), steps + 1);
    // no group: taken out, said, one more step; undo twice gives the start back
    menu_at(&mut e, 2);
    e.context_run("atom.stg.none");
    assert_eq!(e.doc().atom(2).unwrap().stg(), "");
    assert_eq!(e.said.0, "draw2.say.stereoGroupNone");
    e.undo();
    assert_eq!(e.doc().atom(2).unwrap().stg(), "and1");
    e.undo();
    assert_eq!(e.doc().to_json(), before);
}

#[test]
fn an_item_that_is_not_in_the_menu_does_nothing() {
    let mut e = drawn("C[C@H](N)C(=O)O");
    let before = e.doc().to_json();
    // the menu of the methyl has no stereo group: the id is not runnable
    menu_at(&mut e, 1);
    e.context_run("atom.stg.and1");
    assert_eq!(e.doc().to_json(), before);
    // a word that is no group is not in the menu of the centre either
    menu_at(&mut e, 2);
    e.context_run("atom.stg.rac1");
    assert_eq!(e.doc().to_json(), before);
    // a centre that loses its wedge is no centre: no group in its menu
    let wedge = e.doc().bonds.iter().find(|b| b.s != 0).unwrap().id;
    e.session
        .replay(&format!(r#"[{{"op":"bond.set","id":{wedge},"s":0}}]"#))
        .unwrap();
    assert!(group(&menu_at(&mut e, 2)).is_none());
}

#[test]
fn a_selection_sets_the_group_of_every_centre_it_holds() {
    // two centres (atoms 2 and 4) and atoms that are none
    let mut e = drawn("C[C@H](F)[C@H](Cl)CC");
    e.select_all();
    let menu = menu_at(&mut e, 2);
    assert_eq!(menu["target"], "selection");
    let items = group(&menu).unwrap();
    assert_eq!(ticked(&items), ["atom.stg.none"]);
    let steps = e.session.steps();
    e.context_run("atom.stg.or1");
    // the centres get the group, the other selected atoms are left alone; one operation, one step
    assert_eq!(
        (
            e.doc().atom(2).unwrap().stg(),
            e.doc().atom(4).unwrap().stg()
        ),
        ("or1".to_string(), "or1".to_string())
    );
    assert!(e
        .doc()
        .atoms
        .iter()
        .filter(|a| a.id != 2 && a.id != 4)
        .all(|a| a.stg().is_empty()));
    assert_eq!(e.session.steps(), steps + 1);
    assert!(
        e.session
            .log_json()
            .ends_with(r#"{"op":"stereo.group","atoms":[2,4],"g":"or1"}]"#),
        "{}",
        e.session.log_json()
    );
    // one centre moved to a group of its own: the selection has two groups, so none is ticked
    e.over.sel_atoms.clear();
    e.over.sel_bonds.clear();
    menu_at(&mut e, 4);
    e.context_run("atom.stg.and1");
    e.select_all();
    let items = group(&menu_at(&mut e, 2)).unwrap();
    assert!(ticked(&items).is_empty(), "{items:?}");
    assert!(ids(&items).contains(&"atom.stg.and2") && ids(&items).contains(&"atom.stg.or2"));
    // a selection without a centre has no such group
    let mut e = drawn("CCO");
    e.select_all();
    assert!(group(&menu_at(&mut e, 1)).is_none());
}

#[test]
fn the_menu_lists_the_lowest_groups_and_always_a_new_one() {
    // eight centres, each in an `and` group of its own: the six lowest are listed, and the next free number
    let mut e = drawn(&format!("C{}C", "[C@H](F)".repeat(8)));
    let centres: Vec<u32> = e.doc().stereocentres().into_iter().collect();
    assert_eq!(centres.len(), 8);
    let mut sorted = centres.clone();
    sorted.sort_unstable();
    for (k, id) in sorted.iter().enumerate() {
        e.session
            .replay(&format!(
                r#"[{{"op":"stereo.group","atoms":[{id}],"g":"and{}"}}]"#,
                k + 1
            ))
            .unwrap();
    }
    let items = group(&menu_at(&mut e, sorted[0])).unwrap();
    let and: Vec<&str> = ids(&items)
        .into_iter()
        .filter(|i| i.starts_with("atom.stg.and"))
        .collect();
    assert_eq!(
        and,
        [
            "atom.stg.and1",
            "atom.stg.and2",
            "atom.stg.and3",
            "atom.stg.and4",
            "atom.stg.and5",
            "atom.stg.and6",
            "atom.stg.and9"
        ]
    );
    assert_eq!(ticked(&items), ["atom.stg.and1"]);
}

#[test]
fn the_focus_line_has_the_group_of_the_atom() {
    let e = drawn("C[C@H](N)C(=O)O |&1:1|");
    assert_eq!(mzdraw::outline::focus(e.doc(), 2).unwrap().group, "and1");
    assert_eq!(mzdraw::outline::focus(e.doc(), 1).unwrap().group, "");
}
