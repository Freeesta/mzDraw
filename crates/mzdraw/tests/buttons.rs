//! What the command palettes hold and which buttons are pressed or disabled is decided in Rust (`buttons`): the lists are those
//! the page had, the two state lists follow the editor, and the scripts of the page hold no table of their own.

use mzdraw::buttons::{toggles, ARRANGE, GATED, MENU, OPENERS, PALETTES};
use mzdraw::Editor;
use serde_json::Value;

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn list(v: &Value, key: &str) -> Vec<String> {
    (v[key].as_array().unwrap().iter())
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn buttons(e: &Editor) -> Value {
    serde_json::from_str(&e.buttons_json()).unwrap()
}

#[test]
fn the_palettes_hold_what_the_page_held() {
    let ids: Vec<&str> = PALETTES.iter().map(|p| p.id).collect();
    assert_eq!(ids, ["tools", "file", "history", "edit", "view"]);
    assert!(PALETTES[0].general && PALETTES[1..].iter().all(|p| !p.general));
    assert_eq!(
        PALETTES[1].items,
        ["open", "save", "saveas", "clear", "prefs", "palettes"]
    );
    assert_eq!(PALETTES[2].items, ["undo", "redo"]);
    assert_eq!(PALETTES[4].items, ["zoom-out", "zoom-in", "fit"]);
    assert_eq!(PALETTES[3].items.len(), 12);
    // every opener is a button of a palette, once; the list of Arrange belongs to the palette that holds its opener
    for (b, icon) in OPENERS {
        let n = (PALETTES.iter().flat_map(|p| p.items))
            .filter(|i| **i == b)
            .count();
        assert_eq!(n, 1, "{b}");
        assert!(!icon.is_empty());
    }
    let home = PALETTES.iter().find(|p| p.id == ARRANGE.0).unwrap();
    assert!(home.items.contains(&"arrange"));
    assert_eq!(ARRANGE.1.len(), 10);
    assert_eq!(ARRANGE.2, ["rotate", "scale"]);
    // the columns of the Palettes menu, and the action of the layout a tick of each runs (`palettes::Layout::toggle`)
    assert_eq!(
        MENU,
        [
            ("shown", "hidden"),
            ("collapsed", "collapsed"),
            ("row", "orient")
        ]
    );
    let mut e = Editor::default();
    assert!(e.layout.toggle("view", "hidden") && e.layout.toggle("view", "collapsed"));
    // no button twice in a palette, and a gated command is a button
    for p in &PALETTES {
        let mut seen = p.items.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), p.items.len(), "{}", p.id);
    }
    for g in GATED {
        assert!(PALETTES.iter().any(|p| p.items.contains(&g)), "{g}");
    }
}

#[test]
fn the_buttons_that_stay_pressed_are_the_tools_and_move_here() {
    let t = toggles();
    // what the page pressed before: a command with a colon that is a tool, the six plain tool names, and move-here
    for c in [
        "select",
        "erase",
        "arrow",
        "plus",
        "chain",
        "lonepair",
        "move-here",
        "bond:1",
        "bond:2",
        "bond:up",
        "ring:6",
        "ring:6a",
        "atom:C",
        "atom:N",
        "atom:Cl",
        "charge:+",
        "charge:-",
        "curve:full",
        "curve:half",
    ] {
        assert!(t.contains(&c), "{c}");
    }
    // a command of a group that picks no tool is not pressed, and neither is a command of Arrange
    for c in [
        "scheme-row",
        "tp-table",
        "pathway-label",
        "align:left",
        "core:align",
        "undo",
    ] {
        assert!(!t.contains(&c), "{c}");
    }
    let mut once = t.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), t.len(), "no button twice");
}

#[test]
fn pressed_and_disabled_follow_the_editor() {
    let mut e = Editor::default();
    let b = buttons(&e);
    assert_eq!(b["format"], "buttons/1");
    assert_eq!(list(&b, "pressed"), [e.tool.name()]);
    // an empty drawing: nothing to undo, redo, cut, copy, duplicate or paste
    assert_eq!(list(&b, "disabled"), GATED);
    e.set_tool("ring:6");
    assert_eq!(list(&buttons(&e), "pressed"), ["ring:6"]);
    // "move here" brings the select tool, and both are pressed
    e.set_move_here(true);
    assert_eq!(list(&buttons(&e), "pressed"), ["select", "move-here"]);
    e.set_move_here(false);
    // a ring drawn: undo is free; selected: cut, copy, duplicate are; copied: paste is; undone: redo is
    e.import("C1CCCCC1").unwrap();
    assert_eq!(
        list(&buttons(&e), "disabled"),
        ["redo", "cut", "copy", "duplicate", "paste"]
    );
    e.select_all();
    assert_eq!(list(&buttons(&e), "disabled"), ["redo", "paste"]);
    e.copy();
    assert_eq!(list(&buttons(&e), "disabled"), ["redo"]);
    e.undo();
    assert_eq!(
        list(&buttons(&e), "disabled"),
        ["undo", "cut", "copy", "duplicate"]
    );
    // a typed element has no button of its own: it is pressed by name all the same, the page finds no button for it
    e.set_tool("atom:Se");
    assert_eq!(list(&buttons(&e), "pressed"), ["atom:Se"]);
}

#[test]
fn the_page_holds_no_table_of_buttons() {
    let pal = std::fs::read_to_string(root().join("web/palettes.js")).unwrap();
    let page = std::fs::read_to_string(root().join("web/mzdraw.js")).unwrap();
    for gone in [
        "const SPEC",
        "const OPENERS",
        "const ARRANGE",
        "\"scheme-orient\"",
        "\"align:left\"",
        "\"hidden\", \"collapsed\"",
    ] {
        assert!(!pal.contains(gone), "web/palettes.js still holds {gone}");
    }
    for gone in [
        "\"lonepair\"].includes",
        "st.moveHere",
        "!st.undo",
        "!st.redo",
        "!st.clip",
        "c === \"paste\"",
    ] {
        assert!(!page.contains(gone), "web/mzdraw.js still decides {gone}");
    }
    assert!(pal.contains("ed().buttons()") && page.contains("ed.buttons()"));
}
