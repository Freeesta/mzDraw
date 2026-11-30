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
    assert!(y > height(&plain.save("svg").unwrap()) - 30.0, "{y}");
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
