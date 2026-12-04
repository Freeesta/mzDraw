//! Every item of every context menu is worded in the catalog of the page (`draw2.ctx.<id>` in `web/lang/mzdraw.js`), and the text
//! the module gives for the same item is that text, so a menu asked for by a request (which has no catalog) and the menu of the page
//! say the same. Synthetic structures only.

use mzdraw::values::Measured;
use mzdraw::Editor;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The English catalog as (key, text) pairs: the lines `"key": "text",`.
fn catalog() -> BTreeMap<String, String> {
    let lang = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/lang/mzdraw.js"),
    )
    .unwrap();
    lang.lines()
        .filter_map(|l| {
            let l = l.trim().trim_end_matches(',');
            let (k, v) = l.split_once("\": \"")?;
            Some((
                k.strip_prefix('"')?.to_string(),
                v.strip_suffix('"')?.to_string(),
            ))
        })
        .collect()
}

fn engine(_: &str, adducts: &[String]) -> Result<Measured, &'static str> {
    Ok(Measured {
        mass: 1.0,
        average: None,
        ion_mz: None,
        pct: Vec::new(),
        mz: adducts.iter().map(|_| Some(2.0)).collect(),
    })
}

/// Ethane to ethanol with an anchored arrow, and a text.
fn scheme() -> String {
    let atoms: Vec<Value> = [
        (1, "C", 0.0),
        (2, "C", 1.0),
        (11, "C", 6.0),
        (12, "C", 7.0),
        (13, "O", 8.0),
    ]
    .iter()
    .map(|(id, el, x)| json!({"id": id, "el": el, "x": x, "y": 0}))
    .collect();
    json!({"format": "mzdraw/1", "next": 9000, "atoms": atoms,
        "bonds": [{"id": 1001, "a": 1, "b": 2, "o": 1}, {"id": 1012, "a": 11, "b": 12, "o": 1}, {"id": 1013, "a": 12, "b": 13, "o": 1}],
        "objects": [{"id": 5000, "t": "arrow", "x": 3.0, "y": 0, "x2": 5.0, "y2": 0, "from": 1, "to": 11},
                    {"id": 5001, "t": "text", "x": 3.0, "y": 2.0, "x2": 0, "y2": 0, "text": "note"}]})
    .to_string()
}

/// Every menu the page can open, as (name, menu): the targets, with the options that add items (a scheme to derive from, the lens,
/// a stereocentre, an anchored arrow, a bond that has a display kind).
fn menus() -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let mut add = |name: &str, e: &mut Editor, at: (f64, f64)| {
        let m: Value = serde_json::from_str(&e.context_menu(at.0, at.1)).unwrap();
        out.push((name.to_string(), m));
    };
    let px = |e: &Editor, x: f64, y: f64| e.view.to_px(x, y);
    for derive in [false, true] {
        let mut e = Editor::default();
        e.import(&scheme()).unwrap();
        e.measurer = Some(engine);
        e.style.pathway_derive = derive;
        let tag = if derive { "derive" } else { "plain" };
        let at = px(&e, 0.0, 0.0);
        add(&format!("{tag} atom"), &mut e, at);
        let at = px(&e, 0.5, 0.0);
        add(&format!("{tag} bond"), &mut e, at);
        let at = px(&e, 4.0, 0.0);
        add(&format!("{tag} arrow"), &mut e, at);
        let at = px(&e, 3.0, 2.0);
        add(&format!("{tag} text"), &mut e, at);
        e.select_all();
        let at = px(&e, 1.0, 0.0);
        add(&format!("{tag} selection"), &mut e, at);
        e.over.sel_atoms.clear();
        e.over.sel_bonds.clear();
        e.over.sel_objs.clear();
        add(&format!("{tag} canvas"), &mut e, (900.0, 900.0));
        e.undo();
        add(
            &format!("{tag} canvas after an undo"),
            &mut e,
            (900.0, 900.0),
        );
    }
    // a stereocentre
    let mut e = Editor::default();
    e.import("C[C@H](N)C(=O)O").unwrap();
    let a = e.doc().atom(2).unwrap().clone();
    let at = e.view.to_px(a.x, a.y);
    add("stereocentre", &mut e, at);
    // a bond with a display kind and a side, and a double bond
    let mut e = Editor::default();
    e.import("C=CC").unwrap();
    for b in e.doc().bonds.clone() {
        let (p, q) = (
            e.doc().atom(b.a).unwrap().clone(),
            e.doc().atom(b.b).unwrap().clone(),
        );
        let at = e.view.to_px((p.x + q.x) / 2.0, (p.y + q.y) / 2.0);
        add("bond of a molecule", &mut e, at);
    }
    // an empty document and the lens
    let mut e = Editor::default();
    add("empty document", &mut e, (40.0, 40.0));
    out
}

fn walk<'a>(list: &'a Value, out: &mut Vec<&'a Value>) {
    for i in list.as_array().unwrap() {
        out.push(i);
        if let Some(k) = i.get("children") {
            walk(k, out);
        }
    }
}

/// An item whose text is a name or a number and not a word, or which is made on the spot from the drawing: the module words it and
/// the catalog has no line for it. (Chemical symbols, adducts and the numbered stereo groups.)
fn worded_by_the_module(id: &str) -> bool {
    id.starts_with("atom.el.") && id != "atom.el.more"
        || id.starts_with("labeladduct.") && id != "labeladduct.none"
        || id
            .strip_prefix("atom.stg.")
            .is_some_and(|g| g.starts_with("and") || g.starts_with("or"))
}

#[test]
fn every_menu_item_is_worded_in_the_catalog_as_the_module_words_it() {
    let catalog = catalog();
    let mut seen: Vec<String> = Vec::new();
    for (name, menu) in menus() {
        let mut all = Vec::new();
        walk(&menu["items"], &mut all);
        for i in all {
            let (id, label) = (i["id"].as_str().unwrap(), i["label"].as_str().unwrap());
            seen.push(id.to_string());
            if worded_by_the_module(id) {
                assert!(
                    !catalog.contains_key(&format!("draw2.ctx.{id}")),
                    "{id} is made on the spot"
                );
                continue;
            }
            assert_eq!(
                catalog.get(&format!("draw2.ctx.{id}")).map(String::as_str),
                Some(label),
                "{name}: draw2.ctx.{id}"
            );
        }
    }
    seen.sort();
    seen.dedup();
    // the scenes reach the menus of every target (a guard on the scenes, not on the number of items)
    for id in [
        "atom.chg.minus",
        "atom.stg",
        "atom.stg.abs",
        "atom.stg.none",
        "bond.o.2",
        "bond.k.bdash",
        "bond.pos.l",
        "colour.red",
        "sel.copyas.png",
        "obj.edit",
        "pathway.anchor",
        "labelmode.mass",
        "labeladduct.none",
        "edit.undo",
        "canvas.clear",
        "tp.derive",
        "tp.step",
        "hot.add",
        "hot.repeat",
        "edit.paste",
    ] {
        assert!(
            seen.iter().any(|s| s == id),
            "the scenes never open a menu with {id}"
        );
    }
}

/// The page words an item from the catalog when the catalog has its line, else with the label of the module (`worded_by_the_module`).
/// It asks the catalog whether it has the line (`has`) and does not ask for a line it does not hold: asking gives the warning
/// "i18n: missing key" in the console, once per symbol, adduct and stereo group, each time such a menu opens.
#[test]
fn the_page_asks_the_catalog_whether_it_has_a_line_before_asking_for_it() {
    let web = |name: &str| {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../web")
                .join(name),
        )
        .unwrap()
    };
    let (ctx, i18n, page) = (web("context.js"), web("i18n.js"), web("mzdraw.js"));
    assert!(
        ctx.contains("h.has(k) ? t(k) : item.label"),
        "web/context.js words an item without asking whether the catalog has it"
    );
    assert!(
        i18n.contains("function has(key) { return cat.en[key] !== undefined; }")
            && i18n.contains("const I18N = { add, t, has,"),
        "web/i18n.js has no quiet question"
    );
    assert!(
        page.contains("has: I.has"),
        "web/mzdraw.js does not hand the question to the menu"
    );
}
