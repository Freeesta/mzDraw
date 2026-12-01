//! The rest of the "either" double bond (arch-std-11 after the import and the molfile, V3000, SMILES and CDXML marks): the crossed
//! drawing (`style.either_double=crossed`) and its check, the KET round trip, and the files that cannot hold a mark saying so.
//! Synthetic structures only.

use mzdraw::settings::Style;
use mzdraw::{Document, Editor, Op, Session};
use serde_json::{json, Value};

fn doc(text: &str) -> Document {
    let mut e = Editor::default();
    e.import(text).unwrap();
    e.doc().clone()
}

fn svg(import: &str, set: &[&str]) -> String {
    let r = json!({"import": import, "set": set, "out": "svg"});
    mzdraw::replay::replay(&r.to_string()).unwrap()
}

fn std_report(import: &str, log: Value, set: &[&str]) -> Value {
    let r = json!({"import": import, "log": log, "set": set, "out": "std"});
    serde_json::from_str(&mzdraw::replay::replay(&r.to_string()).unwrap()).unwrap()
}

fn attr(tag: &str, name: &str) -> f64 {
    let k = format!(" {name}=\"");
    let i = tag.find(&k).unwrap() + k.len();
    tag[i..i + tag[i..].find('"').unwrap()].parse().unwrap()
}

/// Every `<line>` of the SVG as (x1, y1, x2, y2).
fn lines(svg: &str) -> Vec<(f64, f64, f64, f64)> {
    svg.split("<line ")
        .skip(1)
        .map(|t| {
            let t = format!(" {}", &t[..t.find("/>").unwrap()]);
            (
                attr(&t, "x1"),
                attr(&t, "y1"),
                attr(&t, "x2"),
                attr(&t, "y2"),
            )
        })
        .collect()
}

/// Whether two segments cross properly (an interior point of both).
fn cross(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let (a1, a2, b1, b2) = ((a.0, a.1), (a.2, a.3), (b.0, b.1), (b.2, b.3));
    side(b1, b2, a1) * side(b1, b2, a2) < -1e-12 && side(a1, a2, b1) * side(a1, a2, b2) < -1e-12
}

/// How many pairs of lines of the drawing cross.
fn crossings(svg: &str) -> usize {
    let l = lines(svg);
    let mut n = 0;
    for i in 0..l.len() {
        for j in i + 1..l.len() {
            n += usize::from(cross(l[i], l[j]));
        }
    }
    n
}

fn keys(r: &Value, key: &str) -> usize {
    r["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["key"] == key)
        .count()
}

#[test]
fn the_style_word_is_plain_by_default_and_is_not_written_then() {
    let mut s = Style::default();
    assert_eq!(s.value("style.either_double").unwrap(), "plain");
    assert!(!s.to_json().contains("either_double"));
    s.apply("style.either_double", "crossed").unwrap();
    assert_eq!(s.choice("style.either_double"), Some("crossed"));
    assert!(s.to_json().contains("\"either_double\":\"crossed\""));
    assert_eq!(Style::from_text(&s.to_json()).unwrap(), s);
    // a word outside the schema is refused with its key and changes nothing
    assert_eq!(
        s.apply("style.either_double", "wavy"),
        Err("error.draw2.styleValue")
    );
    assert_eq!(s.choice("style.either_double"), Some("crossed"));
    let schema: Value = serde_json::from_str(&mzdraw::settings::schema_json()).unwrap();
    let c = schema["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "style.either_double")
        .unwrap();
    assert_eq!(
        (c["values"].clone(), c["default"].clone()),
        (json!(["plain", "crossed"]), json!("plain"))
    );
}

#[test]
fn a_crossed_double_bond_has_its_two_lines_across_and_only_when_marked_and_asked() {
    // but-2-ene from a SMILES without E/Z: the double bond is marked "either"
    let plain = svg("CC=CC", &[]);
    let crossed = svg("CC=CC", &["style.either_double=crossed"]);
    assert_eq!(lines(&plain).len(), lines(&crossed).len());
    assert_eq!(crossings(&plain), 0);
    assert_eq!(crossings(&crossed), 1, "{crossed}");
    // a defined double bond is never crossed, and neither is a double bond that is not marked
    assert_eq!(
        crossings(&svg("C/C=C/C", &["style.either_double=crossed"])),
        0
    );
    // the style is the drawing's, not the document's: the same document, the same bytes of every file
    let d = doc("CC=CC");
    assert!(d.to_json().contains("either"));
    assert_eq!(svg("CC=CC", &["style.either_double=plain"]), plain);
}

#[test]
fn the_check_says_the_crossed_form_and_no_other() {
    let log = json!([]);
    let off = std_report("CC=CC", log.clone(), &[]);
    let on = std_report("CC=CC", log, &["style.either_double=crossed"]);
    assert_eq!(keys(&off, "std.stereo.crossedDouble"), 0);
    assert_eq!(keys(&on, "std.stereo.crossedDouble"), 1);
    let f = on["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "std.stereo.crossedDouble")
        .unwrap();
    assert_eq!(f["grade"], "info");
    assert_eq!(f["bonds"].as_array().unwrap().len(), 1);
}

#[test]
fn a_marked_double_bond_is_not_called_undefined() {
    // an imine =NH has an end with nothing drawn on it and is reported; marked "either" it is a statement and is not
    let find = |r: &Value| keys(r, "std.stereo.undefined");
    assert_eq!(
        find(&std_report(
            "CC=N",
            json!([{"op": "bond.set", "id": 5, "s": 0}]),
            &[]
        )),
        1
    );
    let marked = json!([{"op": "bond.set", "id": 5, "s": 3}]);
    assert_eq!(find(&std_report("CC=N", marked, &[])), 0);
}

#[test]
fn ket_writes_stereo_3_on_the_double_bond_and_reads_it_back() {
    let d = doc("CC=CC");
    let ket = d.to_ket();
    assert!(
        ket.contains("\"type\":2,\"atoms\":[1,2],\"stereo\":3"),
        "{ket}"
    );
    // a defined double bond writes no stereo
    assert!(!doc("C/C=C/C").to_ket().contains("\"stereo\""));
    let back = doc(&ket);
    let marked: Vec<_> = back
        .bonds
        .iter()
        .filter(|b| b.either())
        .map(|b| b.o)
        .collect();
    assert_eq!(marked, vec![2]);
    // no loss is reported for a mark the file keeps
    let items = mzdraw::loss::loss(&d, "ket").unwrap();
    assert!(!items.iter().any(|l| l.what == "bond.either"), "{items:?}");
    // the same bytes twice
    assert_eq!(back.to_ket(), ket);
}

#[test]
fn a_mark_that_no_file_can_keep_is_reported_for_smiles_and_ket_and_never_silent() {
    // a ring double bond (cyclohexene) cannot carry E/Z; the operation sets the mark and every file that would drop it says so
    let mut s = Session::new(doc("C1CCCC=C1"));
    let id = s.doc.bonds.iter().find(|b| b.o == 2).unwrap().id;
    s.run(&[Op::BondSet {
        id,
        o: None,
        s: Some(3),
        pos: None,
        k: None,
        rev: false,
    }])
    .unwrap();
    assert!(s.doc.bonds.iter().any(|b| b.either()));
    for format in ["smiles", "ket", "molfile", "molfile-v3000", "cdxml"] {
        let items = mzdraw::loss::loss(&s.doc, format).unwrap();
        assert!(
            items.iter().any(|l| l.what == "bond.either"),
            "{format}: {items:?}"
        );
    }
    // and the mark is not lost from the document or the SVG
    assert!(!mzdraw::loss::loss(&s.doc, "svg")
        .unwrap()
        .iter()
        .any(|l| l.what == "bond.either"));
}

#[test]
fn the_page_and_the_replay_request_draw_the_same_bytes() {
    let mut e = Editor::default();
    e.import("CC=CC").unwrap();
    e.style.apply("style.either_double", "crossed").unwrap();
    let a = svg("CC=CC", &["style.either_double=crossed"]);
    let (i, j) = (
        a.find("<metadata").unwrap(),
        a.find("</metadata>\n").unwrap() + 12,
    );
    assert_eq!(
        format!("{}{}", &a[..i], &a[j..]),
        mzdraw::svg::to_svg_styled(e.doc(), &e.style)
    );
}
