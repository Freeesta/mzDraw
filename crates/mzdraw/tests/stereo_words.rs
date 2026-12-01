//! The style `display.stereo_labels` (arch-std-12): how the enhanced-stereo groups of a drawing are said. `words` (the default):
//! "and enantiomer" or "or enantiomer" under a structure whose drawn centres are all in one group, the group labels where the
//! words cannot say it; `groups`: the label at each centre; `off`: nothing drawn, nothing lost. Synthetic structures only.

use mzdraw::values::{stereo_words, AND_ENANTIOMER, OR_ENANTIOMER};
use mzdraw::Editor;
use serde_json::json;

fn drawn(smiles: &str) -> Editor {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    e
}

/// How many times the SVG writes `text` as a whole text element.
fn says(e: &Editor, text: &str) -> usize {
    e.save("svg").unwrap().matches(&format!(">{text}<")).count()
}

#[test]
fn words_is_the_default_and_says_a_whole_structure_under_it() {
    // every drawn centre of the structure in one `and` group: the words, and no label at the centres
    let e = drawn("C[C@H](N)C(=O)O |&1:1|");
    assert_eq!(e.get("display.stereo_labels").unwrap(), "words");
    assert_eq!((says(&e, AND_ENANTIOMER), says(&e, "and1")), (1, 0));
    // one `or` group
    let e = drawn("C[C@H](F)[C@H](Cl)CC |o1:1,3|");
    assert_eq!((says(&e, OR_ENANTIOMER), says(&e, "or1")), (1, 0));
    // all absolute, or no group at all: the wedges say it, no words
    for smiles in ["C[C@H](N)C(=O)O |a:1|", "C[C@H](N)C(=O)O", "CCO"] {
        let e = drawn(smiles);
        assert_eq!(
            (says(&e, AND_ENANTIOMER), says(&e, OR_ENANTIOMER)),
            (0, 0),
            "{smiles}"
        );
        assert!(stereo_words(e.doc()).is_empty(), "{smiles}");
    }
    // the words are under the structure: below its lowest atom (the SVG's y grows downwards)
    let e = drawn("C[C@H](N)C(=O)O |&1:1|");
    let svg = e.save("svg").unwrap();
    let at = svg.find(&format!(">{AND_ENANTIOMER}<")).unwrap();
    let tag = &svg[svg[..at].rfind("<text").unwrap()..at];
    let y: f64 = tag
        .split(" y=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let plain = drawn("C[C@H](N)C(=O)O");
    let height = |svg: &str| -> f64 {
        let h = svg.split("height=\"").nth(1).unwrap();
        h[..h.find("pt").unwrap()].parse().unwrap()
    };
    assert!(
        height(&svg) > height(&plain.save("svg").unwrap()),
        "the page grows for the line"
    );
    // under the structure: lower than every bond line and every other text of the picture (its lowest atom is one of them)
    let numbers = |key: &str| -> Vec<f64> {
        (svg.split(key).skip(1))
            .filter_map(|rest| rest.split('"').next()?.parse().ok())
            .collect()
    };
    let lines = [numbers(" y1=\""), numbers(" y2=\"")].concat();
    assert!(lines.len() >= 6, "the bonds are lines: {}", lines.len());
    let texts = numbers(" y=\"");
    assert!(texts.contains(&y));
    let lowest = (lines.iter())
        .chain(texts.iter().filter(|t| **t != y))
        .fold(f64::MIN, |m, v| m.max(*v));
    assert!(y > lowest, "the words at {y}, the drawing down to {lowest}");
}

#[test]
fn a_group_without_a_drawn_centre_is_not_said_in_words() {
    // a document as an older file or another program may hold it: a group on an atom of a structure with no wedge at all. No
    // centre is drawn, so "and enantiomer" would say more than the drawing does: no words, in the map or in the captions
    let text = r#"{"format":"mzdraw/1","next":8,"atoms":[{"id":1,"el":"C","x":0,"y":0},{"id":2,"el":"C","x":0.866,"y":0.5,"stg":"and1"},{"id":3,"el":"N","x":0.866,"y":1.5},{"id":4,"el":"O","x":1.732,"y":0}],"bonds":[{"id":5,"a":1,"b":2,"o":1},{"id":6,"a":2,"b":3,"o":1},{"id":7,"a":2,"b":4,"o":1}]}"#;
    let doc = mzdraw::Document::from_json(text).unwrap();
    assert_eq!(doc.atom(2).unwrap().stg(), "and1");
    assert!(stereo_words(&doc).is_empty());
    let says = mzdraw::values::Legend {
        titles: false,
        words: true,
    };
    let caps = mzdraw::values::captions_titled(&doc, mzdraw::values::Mode::Off, &[], &[], says);
    assert!(caps.iter().all(|c| c.lines.is_empty()), "{caps:?}");
    // the same structure with the wedge that draws the centre: the words
    let wedged = text.replace(
        r#"{"id":6,"a":2,"b":3,"o":1}"#,
        r#"{"id":6,"a":2,"b":3,"o":1,"s":1}"#,
    );
    let doc = mzdraw::Document::from_json(&wedged).unwrap();
    assert_eq!(stereo_words(&doc).len(), 4);
    let caps = mzdraw::values::captions_titled(&doc, mzdraw::values::Mode::Off, &[], &[], says);
    assert_eq!(caps.len(), 1);
    assert_eq!(caps[0].lines, [AND_ENANTIOMER.to_string()]);
}

#[test]
fn the_words_and_the_labels_never_both_go_missing() {
    // the caption and the label pass read one map (`stereo_words`): for drawings of several structures, with a label, charges
    // and an object between them, every atom with a group is said by the words under its structure or by the label at it, and
    // the captions with words are exactly the structures the map says
    let pool = [
        "C[C@H](N)C(=O)O |&1:1|",
        "C[C@H](F)[C@H](Cl)CC |o1:1,3|",
        "C[C@H](F)[C@H](Cl)CC |&1:1,o1:3|",
        "C[C@H](N)C(=O)O.C[C@H](F)[C@H](Cl)CC |&1:1,&2:7,o1:9|",
        "CCO.C[C@H](N)C(=O)[O-].[Na+].C[C@@H](O)c1ccccc1 |&1:4,o1:11|",
        "C[C@H](N)C(=O)O.C[C@H](N)C(=O)O.C[C@H](N)C(=O)O |&1:1,&2:7,a:13|",
    ];
    for smiles in pool {
        let mut e = drawn(smiles);
        e.session
            .replay(r#"[{"op":"atom.set","id":1,"lab":"Me"},{"op":"obj.add","t":"text","x":3,"y":4,"text":"note"}]"#)
            .unwrap();
        let said = stereo_words(e.doc());
        let caps = mzdraw::values::captions_titled(
            e.doc(),
            e.style.values,
            &e.style.adducts,
            &[],
            mzdraw::values::Legend::of(&e.style),
        );
        let with_words = (caps.iter())
            .filter(|c| (c.lines.iter()).any(|l| l == AND_ENANTIOMER || l == OR_ENANTIOMER))
            .count();
        let pieces = mzdraw::layout::pieces(e.doc());
        // a piece is in the map whole or not at all, and each piece in it has one caption with the words
        for p in &pieces {
            let n = p.iter().filter(|id| said.contains_key(id)).count();
            assert!(n == 0 || n == p.len(), "{smiles}: {p:?}");
        }
        let in_map = pieces.iter().filter(|p| said.contains_key(&p[0])).count();
        assert_eq!(with_words, in_map, "{smiles}");
        // every grouped atom is said: by the words of its structure or by its own label in the picture (`abs` alone says
        // nothing more than its wedges)
        let svg = e.save("svg").unwrap();
        let other_kind =
            (e.doc().atoms.iter()).any(|a| a.stg().starts_with("and") || a.stg().starts_with("or"));
        for a in e.doc().atoms.iter().filter(|a| !a.stg().is_empty()) {
            let label = svg.contains(&format!(">{}<", a.stg()));
            let quiet_abs = a.stg() == "abs" && !other_kind;
            assert!(
                said.contains_key(&a.id) || label || quiet_abs,
                "{smiles}: atom {} is unsaid",
                a.id
            );
        }
        // and a group whose atoms are all said in words has no label in the picture
        for a in e
            .doc()
            .atoms
            .iter()
            .filter(|a| said.contains_key(&a.id) && !a.stg().is_empty())
        {
            let elsewhere =
                (e.doc().atoms.iter()).any(|b| !said.contains_key(&b.id) && b.stg() == a.stg());
            assert!(
                elsewhere || !svg.contains(&format!(">{}<", a.stg())),
                "{smiles}: atom {} has the words and a label",
                a.id
            );
        }
    }
}

#[test]
fn a_structure_the_words_cannot_say_keeps_its_group_labels() {
    // two groups in one structure; an `abs` centre beside an `and` group; a wedged centre outside the group: no words would be
    // true of the whole structure, so each centre keeps its label and nothing is left unsaid
    for (smiles, labels) in [
        ("C[C@H](F)[C@H](Cl)CC |&1:1,o1:3|", vec!["and1", "or1"]),
        ("C[C@H](F)[C@H](Cl)CC |a:1,&1:3|", vec!["abs", "and1"]),
        ("C[C@H](F)[C@H](Cl)CC |&1:1|", vec!["and1"]),
        ("C[C@H](F)[C@H](Cl)CC |&1:1,&2:3|", vec!["and1", "and2"]),
    ] {
        let e = drawn(smiles);
        assert!(stereo_words(e.doc()).is_empty(), "{smiles}");
        assert_eq!(
            (says(&e, AND_ENANTIOMER), says(&e, OR_ENANTIOMER)),
            (0, 0),
            "{smiles}"
        );
        for l in labels {
            assert_eq!(says(&e, l), 1, "{smiles}: {l}");
        }
    }
    // each structure is judged on its own: one said in words, the other by its labels
    let e = drawn("C[C@H](N)C(=O)O.C[C@H](F)[C@H](Cl)CC |&1:1,&2:7,o1:9|");
    assert_eq!(says(&e, AND_ENANTIOMER), 1);
    assert_eq!(
        (says(&e, "and1"), says(&e, "and2"), says(&e, "or1")),
        (0, 1, 1)
    );
    let said = stereo_words(e.doc());
    assert!((1..=6).all(|id| said.get(&id) == Some(&AND_ENANTIOMER)));
    assert!((7..=13).all(|id| !said.contains_key(&id)));
}

#[test]
fn groups_labels_every_centre_and_off_draws_nothing_and_loses_nothing() {
    let mut e = drawn("C[C@H](N)C(=O)O |&1:1|");
    let smiles = e.save("smiles").unwrap();
    assert!(smiles.contains("&1:1"), "{smiles}");
    e.set("display.stereo_labels=groups").unwrap();
    assert_eq!((says(&e, AND_ENANTIOMER), says(&e, "and1")), (0, 1));
    e.set("display.stereo_labels=off").unwrap();
    assert_eq!((says(&e, AND_ENANTIOMER), says(&e, "and1")), (0, 0));
    // the group is in the document and in the files whatever the style says
    assert_eq!(e.doc().atom(2).unwrap().stg(), "and1");
    assert_eq!(e.save("smiles").unwrap(), smiles);
    assert!(e.save("molfile-v3000").unwrap().contains("STERAC1"));
    e.set("display.stereo_labels=words").unwrap();
    assert_eq!((says(&e, AND_ENANTIOMER), says(&e, "and1")), (1, 0));
    // a word that is none is refused and changes nothing
    assert_eq!(
        e.set("display.stereo_labels=rac"),
        Err("error.draw2.styleValue")
    );
    assert_eq!(e.get("display.stereo_labels").unwrap(), "words");
    // the settings file keeps a choice that is not the default, and reads it back
    assert!(!e.save("settings").unwrap().contains("stereo_labels"));
    e.set("display.stereo_labels=groups").unwrap();
    let file = e.save("settings").unwrap();
    assert!(file.contains("\"stereo_labels\":\"groups\""), "{file}");
    assert_eq!(
        mzdraw::Style::from_text(&file).unwrap().stereo,
        mzdraw::settings::StereoLabels::Groups
    );
}

#[test]
fn the_words_follow_the_edits_and_come_before_the_title_and_the_values() {
    let mut e = drawn("C[C@H](F)[C@H](Cl)CC |&1:1,3|");
    assert_eq!(says(&e, AND_ENANTIOMER), 1);
    // one centre moved to another group: the words are not true any more, the labels come
    e.session
        .replay(r#"[{"op":"stereo.group","atoms":[4],"g":"or1"}]"#)
        .unwrap();
    assert_eq!(
        (says(&e, AND_ENANTIOMER), says(&e, "and1"), says(&e, "or1")),
        (0, 1, 1)
    );
    e.undo();
    assert_eq!((says(&e, AND_ENANTIOMER), says(&e, "and1")), (1, 0));
    // the groups taken away: nothing is said
    e.session
        .replay(r#"[{"op":"stereo.group","atoms":[2,4],"g":"none"}]"#)
        .unwrap();
    assert_eq!((says(&e, AND_ENANTIOMER), says(&e, "and1")), (0, 0));
    e.undo();
    // with a title and the formula: the words first (nearest to the drawing), then the title, then the value
    e.session
        .replay(r#"[{"op":"atom.title","id":1,"title":"sample 7"}]"#)
        .unwrap();
    e.set("display.titles=on").unwrap();
    e.set("display.values=formula").unwrap();
    let lines: Vec<String> = mzdraw::values::captions_titled(
        e.doc(),
        e.style.values,
        &e.style.adducts,
        &[],
        mzdraw::values::Legend::of(&e.style),
    )
    .into_iter()
    .flat_map(|c| c.lines)
    .collect();
    assert_eq!(
        lines[..2],
        [AND_ENANTIOMER.to_string(), "sample 7".to_string()]
    );
    assert_eq!(lines.len(), 3);
    // in the PDF and the CDXML too (they draw the captions)
    assert!(e.save("cdxml").unwrap().contains(AND_ENANTIOMER));
}

#[test]
fn the_request_route_sets_the_style_and_gives_the_same_bytes_as_the_editor() {
    for word in ["words", "groups", "off"] {
        let set = format!("display.stereo_labels={word}");
        let req = json!({"import": "C[C@H](N)C(=O)O |&1:1|", "set": [set], "out": "svg"});
        let out = mzdraw::replay::replay(&req.to_string()).unwrap();
        let mut e = drawn("C[C@H](N)C(=O)O |&1:1|");
        e.set(&set).unwrap();
        assert_eq!(out, e.save("svg").unwrap(), "{word}");
    }
    let req =
        json!({"import": "CC", "set": ["display.stereo_labels=rel"], "out": "svg", "report": true});
    let err = mzdraw::replay::replay(&req.to_string());
    let text = match err {
        Ok(t) => t,
        Err(e) => e.key.to_string(),
    };
    assert!(text.contains("error.draw2.styleValue"), "{text}");
}

#[test]
fn the_room_kept_under_a_structure_counts_the_words_line() {
    // the default style: no value, no title, no line kept. The words are the only caption line, and the room the layouts keep
    // under the structure (`route::under`: the arrows and the pathway layout stay clear of it) has it
    let e = drawn("C[C@H](N)C(=O)O |&1:1|");
    assert_eq!(e.get("display.values").unwrap(), "off");
    let room = mzdraw::route::under(e.doc(), &e.style);
    assert_eq!(room.len(), 1, "{room:?}");
    let under = room[&1];
    let caps = mzdraw::values::captions_titled(
        e.doc(),
        e.style.values,
        &e.style.adducts,
        &[],
        mzdraw::values::Legend::of(&e.style),
    );
    assert_eq!(caps[0].lines, [AND_ENANTIOMER.to_string()]);
    assert!(under.depth > 0.3, "{under:?}");
    // as wide as the words (fourteen letters at the caption size are more than one bond length across)
    assert!(under.half > 0.5, "{under:?}");
    // one more line (the formula) makes the room deeper by one line, not by two: the words were counted before
    let mut with_formula = drawn("C[C@H](N)C(=O)O |&1:1|");
    with_formula.set("display.values=formula").unwrap();
    let two = mzdraw::route::under(with_formula.doc(), &with_formula.style)[&1];
    let mut formula_only = drawn("C[C@H](N)C(=O)O");
    formula_only.set("display.values=formula").unwrap();
    let one = mzdraw::route::under(formula_only.doc(), &formula_only.style)[&1];
    assert!(
        two.depth > under.depth && two.depth > one.depth,
        "{two:?} {under:?} {one:?}"
    );
    assert!(
        (two.depth - under.depth - (two.depth - one.depth)).abs() < 1e-9,
        "one line each way"
    );
    // no words, no room: the labels at the centres (`groups`), nothing drawn (`off`), no group, or a structure the words cannot
    // say (its labels are at its atoms, not under it)
    for style in ["display.stereo_labels=groups", "display.stereo_labels=off"] {
        let mut e = drawn("C[C@H](N)C(=O)O |&1:1|");
        e.set(style).unwrap();
        assert!(
            mzdraw::route::under(e.doc(), &e.style).is_empty(),
            "{style}"
        );
    }
    for smiles in ["C[C@H](N)C(=O)O", "C[C@H](F)[C@H](Cl)CC |&1:1,o1:3|"] {
        let e = drawn(smiles);
        assert!(
            mzdraw::route::under(e.doc(), &e.style).is_empty(),
            "{smiles}"
        );
    }
    // two structures: only the one said in words has room under it
    let e = drawn("C[C@H](N)C(=O)O.C[C@H](F)[C@H](Cl)CC |&1:1,&2:7,o1:9|");
    let room = mzdraw::route::under(e.doc(), &e.style);
    assert_eq!(room.keys().copied().collect::<Vec<u32>>(), [1]);
}
