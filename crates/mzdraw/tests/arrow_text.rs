//! The text of a sloped arrow is set along its shaft (tp-arrow-text-along): the angle, the display list, the SVG and the PDF, the
//! check's box, and that a horizontal arrow and a drawing with no sloped arrow with a text are painted as before.

use mzdraw::replay::replay;
use mzdraw::scene::{self, arrow_text_angle};
use mzdraw::Editor;
use serde_json::{json, Value};

/// One arrow from the origin to (`x2`, `y2`) (document units, y up) with a text.
fn arrow(x2: f64, y2: f64, text: &str) -> String {
    json!({"format": "mzdraw/1", "next": 3, "atoms": [], "bonds": [],
        "objects": [{"id": 1, "t": "arrow", "x": 0, "y": 0, "x2": x2, "y2": y2, "text": text}]})
    .to_string()
}

fn svg_of(doc: &str) -> String {
    replay(&json!({"import": doc, "out": "svg"}).to_string()).unwrap()
}

/// The number after `key="` in the first tag of `s` that has it.
fn attr(s: &str, key: &str) -> f64 {
    let at = s.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
    s[at..at + s[at..].find('"').unwrap()].parse().unwrap()
}

#[test]
fn the_angle_reads_from_left_to_right_and_is_never_upside_down() {
    // the unit vector of the shaft on the screen (y down): right, down-right, down, down-left, left, up-left, up, up-right
    for (ux, uy, want) in [
        (1.0, 0.0, 0.0),
        (-1.0, 0.0, 0.0),
        (0.6, 0.8, 53.13),
        (-0.6, -0.8, 53.13),
        (0.6, -0.8, -53.13),
        (-0.6, 0.8, -53.13),
        (0.0, -1.0, -90.0),
        (0.0, 1.0, -90.0),
    ] {
        let a = arrow_text_angle(ux, uy);
        assert!((a - want).abs() < 0.01, "({ux}, {uy}): {a}, not {want}");
        assert!((-90.0..=90.0).contains(&a));
    }
    for k in 0..360 {
        let t = f64::from(k).to_radians();
        let a = arrow_text_angle(t.cos(), t.sin());
        assert!(a > -90.001 && a < 90.001, "{k}: {a}");
        // an arrow and the arrow the other way round have their text at the same angle
        let b = arrow_text_angle(-t.cos(), -t.sin());
        assert!(
            (a - b).abs() < 1e-6 || (a.abs() - 90.0).abs() < 1e-6,
            "{k}: {a} {b}"
        );
    }
}

#[test]
fn a_horizontal_arrow_is_painted_as_before_and_a_sloped_one_has_its_text_turned_about_its_place() {
    let flat = svg_of(&arrow(4.0, 0.0, "hydroxylation +O"));
    assert!(
        !flat.contains("<g") && !flat.contains("transform"),
        "no turn on a horizontal shaft"
    );
    assert!(!svg_of(&arrow(-4.0, 0.0, "+O")).contains("transform"));
    // 3 right and 2 down the page: the shaft falls by atan(2/3) = 33.69 degrees, clockwise on the screen
    let down = svg_of(&arrow(3.0, -2.0, "hydroxylation +O"));
    let g = &down[down.find("<g transform=\"rotate(").unwrap()..];
    let inside = &g[..g.find("</g>").unwrap()];
    assert!(
        inside.contains(">hydroxylation +O</text>"),
        "the text is what is turned"
    );
    let args: Vec<f64> = g["<g transform=\"rotate(".len()..g.find(')').unwrap()]
        .split(' ')
        .map(|v| v.parse().unwrap())
        .collect();
    assert!((args[0] - 33.69).abs() < 0.01, "{args:?}");
    // turned about the point where the text stands
    assert_eq!((args[1], args[2]), (attr(inside, "x"), attr(inside, "y")));
    // the other way up the page: the same angle with the other sign; and the reversed arrow reads the same way
    let up = svg_of(&arrow(3.0, 2.0, "x"));
    assert!(up.contains("rotate(-33.69 "), "{up}");
    assert!(svg_of(&arrow(-3.0, -2.0, "x")).contains("rotate(-33.69 "));
    // a vertical shaft reads from the bottom to the top
    assert!(svg_of(&arrow(0.0, 3.0, "x")).contains("rotate(-90 "));
    assert!(svg_of(&arrow(0.0, -3.0, "x")).contains("rotate(-90 "));
    // an arrow with no text has no turn
    assert!(!svg_of(&arrow(3.0, -2.0, "")).contains("transform"));
}

#[test]
fn the_text_stands_at_the_same_distance_from_the_shaft_whatever_the_slope() {
    // the centre of the text is 0.8 of the font from the middle of the shaft, on the normal: as on a horizontal arrow
    let dist = |x2: f64, y2: f64| -> f64 {
        let s = svg_of(&arrow(x2, y2, "+O"));
        let line = &s[s.find("<line").unwrap()..];
        let text = &s[s.find("<text").unwrap()..];
        // the shaft stops at the neck of the head: its direction is that of the arrow, and the text hangs on the whole arrow's middle
        let (x1, y1, lx, ly) = (
            attr(line, "x1"),
            attr(line, "y1"),
            attr(line, "x2"),
            attr(line, "y2"),
        );
        let (tx, ty) = (attr(text, "x"), attr(text, "y"));
        let len = (lx - x1).hypot(ly - y1);
        ((tx - x1) * (ly - y1) - (ty - y1) * (lx - x1)).abs() / len
    };
    let flat = dist(4.0, 0.0);
    for (x2, y2) in [
        (3.0, -2.0),
        (3.0, 2.0),
        (1.0, 4.0),
        (0.0, 4.0),
        (-2.0, -3.0),
        (4.0, 0.5),
    ] {
        assert!(
            (dist(x2, y2) - flat).abs() < 0.02,
            "({x2}, {y2}): {} not {flat}",
            dist(x2, y2)
        );
    }
}

#[test]
fn the_display_list_brackets_only_the_text_of_a_sloped_arrow() {
    let count = |doc: &str| -> (usize, usize) {
        let mut e = Editor::default();
        e.open(doc).unwrap();
        let sc = e.scene();
        // walk the list as the painters do
        let d = &sc.data;
        let (mut i, mut rot, mut unrot, mut open) = (0, 0, 0, false);
        while i < d.len() {
            let op = d[i];
            i += if op == scene::LINE || op == scene::TEXT {
                7
            } else if op == scene::TEXTX {
                assert!(d[i + 5] >= 0.0);
                13
            } else if op == scene::RECT {
                6
            } else if op == scene::TRI {
                8
            } else if op == scene::ROT {
                assert!(!open, "never nested");
                open = true;
                rot += 1;
                4
            } else if op == scene::UNROT {
                assert!(open);
                open = false;
                unrot += 1;
                1
            } else {
                5
            };
        }
        assert_eq!(i, d.len(), "the list is walked to its end");
        assert!(!open);
        (rot, unrot)
    };
    assert_eq!(count(&arrow(4.0, 0.0, "+O")), (0, 0));
    assert_eq!(count(&arrow(3.0, -2.0, "+O")), (1, 1));
    assert_eq!(count(&arrow(3.0, -2.0, "")), (0, 0));
    // a text with runs (a subscript) on a sloped arrow is turned as a whole
    let runs = json!({"format": "mzdraw/1", "next": 3, "atoms": [], "bonds": [],
        "objects": [{"id": 1, "t": "arrow", "x": 0, "y": 0, "x2": 3, "y2": 2,
            "runs": [{"t": "H"}, {"t": "2", "sub": true}, {"t": "O"}]}]})
    .to_string();
    assert_eq!(count(&runs), (1, 1));
    let svg = svg_of(&runs);
    let g = &svg[svg.find("<g transform").unwrap()..svg.find("</g>").unwrap()];
    assert_eq!(
        g.matches("<text").count(),
        3,
        "the three runs are inside the one turn"
    );
}

#[test]
fn the_pdf_turns_the_text_too_and_only_for_a_sloped_arrow() {
    let pdf = |doc: &str| -> String {
        let mut e = Editor::default();
        e.open(doc).unwrap();
        String::from_utf8_lossy(&e.pdf()).to_string()
    };
    let flat = pdf(&arrow(4.0, 0.0, "+O"));
    assert!(
        !flat.contains(" cm\n"),
        "no transform on a horizontal shaft"
    );
    let down = pdf(&arrow(3.0, -2.0, "+O"));
    // a shaft that falls on the page: in PDF (y up) the turn is by -33.69 degrees, cos 0.8321, sin -0.5547
    let at = down
        .find("q 0.8321 -0.5547 0.5547 0.8321 ")
        .expect("the turn of the graphics state");
    let rest = &down[at..];
    let end = rest.find("Q\n").unwrap();
    assert!(
        rest[..end].contains("(+O) Tj"),
        "the text is inside the turn"
    );
    assert_eq!(rest[..end].matches("BT").count(), 1);
}

#[test]
fn a_drawing_with_no_sloped_arrow_with_a_text_has_no_turn_anywhere() {
    // a scheme on one line, and a pathway whose arrows carry no text
    let row = replay(&json!({"import": "CCO>>CC=O", "out": "svg"}).to_string()).unwrap();
    assert!(!row.contains("transform"));
    let model = json!({"format": "pathway/1", "nodes": [
        {"id": "P", "smiles": "CC"}, {"id": "A", "smiles": "CCO"}, {"id": "B", "smiles": "CCN"}],
        "edges": [{"from": "P", "to": "A"}, {"from": "P", "to": "B"}]});
    let built = json!({"commands": [{"command": "pathway:build", "args": {"model": model}}], "out": "mzdraw"});
    let doc: Value = serde_json::from_str(&replay(&built.to_string()).unwrap()).unwrap();
    // the two arrows of the fan are sloped and labelled: they are turned; with their texts taken away nothing is
    let labelled = svg_of(&doc.to_string());
    assert_eq!(labelled.matches("<g transform=\"rotate(").count(), 2);
    let mut bare = doc.clone();
    for o in bare["objects"].as_array_mut().unwrap() {
        o.as_object_mut().unwrap().remove("text");
    }
    assert!(!svg_of(&bare.to_string()).contains("transform"));
}

#[test]
fn the_check_measures_the_text_where_it_is_painted() {
    // a fan of two with long texts: set along the shafts they meet nothing (they lay across their own shaft and reached the
    // neighbour's when they were horizontal and pushed aside)
    let model = json!({"format": "pathway/1", "nodes": [
        {"id": "P", "smiles": "Cc1ccccc1"}, {"id": "A", "smiles": "OCc1ccccc1"}, {"id": "B", "smiles": "Cc1ccccc1O"}],
        "edges": [{"from": "P", "to": "A", "label": "+O (hydroxylation of the methyl group)"},
                  {"from": "P", "to": "B", "label": "+O (hydroxylation of the ring)"}]});
    let c: Value = serde_json::from_str(
        &replay(&json!({"commands": [{"command": "pathway:build", "args": {"model": model}}], "out": "pathway-check"}).to_string())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(c["counts"]["label_box_overlaps"], 0, "{c}");
    // a structure dropped on the middle of a sloped, labelled arrow is found by the turned box
    let doc = replay(&json!({"commands": [{"command": "pathway:build", "args": {"model": model}}], "out": "mzdraw"}).to_string()).unwrap();
    let v: Value = serde_json::from_str(&doc).unwrap();
    let a = v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["t"] == "arrow")
        .unwrap();
    let f = |k: &str| a[k].as_f64().unwrap();
    let (mx, my) = ((f("x") + f("x2")) / 2.0, (f("y") + f("y2")) / 2.0);
    let add = json!({"op": "atom.add", "id": 900, "el": "S", "x": (mx * 1e4).round() / 1e4, "y": ((my + 0.5) * 1e4).round() / 1e4});
    let add2 = json!({"op": "atom.add", "id": 901, "el": "S", "x": ((mx + 0.3) * 1e4).round() / 1e4, "y": ((my + 0.7) * 1e4).round() / 1e4});
    let bond = json!({"op": "bond.add", "id": 902, "a": 900, "b": 901, "o": 1});
    // the new piece must be a structure of the pathway to be looked at: an anchored arrow from it
    let link = json!({"op": "obj.add", "id": 903, "t": "arrow", "x": 0, "y": 0, "x2": 1, "y2": 0, "from": 900, "to": a["to"]});
    let r = json!({"import": doc, "log": [add, add2, bond, link], "out": "pathway-check"});
    let c: Value = serde_json::from_str(&replay(&r.to_string()).unwrap()).unwrap();
    assert!(
        c["counts"]["label_box_overlaps"].as_u64().unwrap() > 0,
        "{c}"
    );
}

#[test]
fn a_near_vertical_arrow_reads_from_the_bottom_to_the_top_whatever_the_last_bits_say() {
    use mzdraw::scene::arrow_text_side;
    // the unit vector of a vertical shaft on the screen, with noise of either sign in its x part, pointing up and down
    for uy in [-1.0, 1.0] {
        for ux in [
            0.0, 1e-12, -1e-12, 1e-16, -1e-16, 5e-10, -5e-10, 1e-4, -1e-4, 9e-4, -9e-4,
        ] {
            assert_eq!(arrow_text_angle(ux, uy), -90.0, "({ux}, {uy})");
            // on the left of the shaft: the normal (uy, -ux) times the side has a negative x
            assert!(
                uy * arrow_text_side(ux, uy) < 0.0,
                "({ux}, {uy}): the left side"
            );
        }
    }
    // and a horizontal one with noise in its y part is not turned
    for uy in [0.0, 1e-12, -1e-12, 1e-4, -9e-4] {
        assert_eq!(arrow_text_angle(1.0, uy), 0.0);
        assert_eq!(arrow_text_angle(-1.0, uy), 0.0);
    }
    // in the pictures: x2 = x1 + 1e-12 and x2 = x1 - 1e-12, going up and going down, are the exactly vertical arrow to the byte
    let exact_up = svg_of(&arrow(0.0, 3.0, "+O"));
    let exact_down = svg_of(&arrow(0.0, -3.0, "+O"));
    assert!(exact_up.contains("rotate(-90 ") && exact_down.contains("rotate(-90 "));
    for dx in [1e-12, -1e-12] {
        let doc = |y2: f64| {
            json!({"format": "mzdraw/1", "next": 3, "atoms": [], "bonds": [],
                "objects": [{"id": 1, "t": "arrow", "x": 0, "y": 0, "x2": dx, "y2": y2, "text": "+O"}]})
        };
        // the document keeps 4 decimals, so the noise is put where the painter meets it: a scene of a document held in memory
        for (y2, exact) in [(3.0, &exact_up), (-3.0, &exact_down)] {
            let mut d = mzdraw::doc::Document::from_json(&doc(y2).to_string()).unwrap();
            d.objects[0].x2 = dx;
            let s = mzdraw::svg::to_svg(&d);
            let cut = |s: &str| s[s.find("<line").unwrap()..].to_string();
            assert!(cut(&s).contains("rotate(-90 "), "{dx} {y2}: {}", cut(&s));
            let text_x = |s: &str| attr(&s[s.find("<text").unwrap()..], "x");
            assert!(
                (text_x(&s) - text_x(exact)).abs() < 0.011,
                "{dx} {y2}: the same side as the exact one"
            );
        }
    }
}

#[test]
fn the_text_of_a_vertical_arrow_stands_on_its_left_going_up_or_down() {
    for y2 in [3.0, -3.0] {
        let s = svg_of(&arrow(0.0, y2, "hydroxylation"));
        let line = &s[s.find("<line").unwrap()..];
        let text = &s[s.find("<text").unwrap()..];
        assert!(
            attr(text, "x") < attr(line, "x1") - 3.0,
            "{y2}: the text is left of the shaft"
        );
    }
}

#[test]
fn the_last_decimal_of_the_document_does_not_turn_a_vertical_text_over() {
    // a document keeps four decimals: the two ends of an arrow a layout meant vertical can differ by 0.0001 either way. Going up
    // and going down, leaning by that decimal to the left or to the right, the text reads from the bottom to the top, on the left
    let exact = svg_of(&arrow(0.0, 1.5, "+O"));
    let text_x = |s: &str| attr(&s[s.find("<text").unwrap()..], "x");
    let line_x = |s: &str| attr(&s[s.find("<line").unwrap()..], "x1");
    for y2 in [1.5, -1.5, 3.0, -3.0] {
        for x2 in [0.0001, -0.0001, 0.0002, -0.0002] {
            let s = svg_of(&arrow(x2, y2, "+O"));
            assert!(
                s.contains("rotate(-90 "),
                "({x2}, {y2}): {}",
                &s[s.find("<line").unwrap()..]
            );
            assert!(text_x(&s) < line_x(&s) - 3.0, "({x2}, {y2}): on the left");
        }
    }
    assert!((text_x(&exact) - text_x(&svg_of(&arrow(0.0001, 1.5, "+O")))).abs() < 0.02);
    // and a level arrow that is off by the last decimal is not turned
    for y2 in [0.0001, -0.0001] {
        assert!(!svg_of(&arrow(4.0, y2, "+O")).contains("transform"), "{y2}");
    }
    // a real slope, small as it is, is still followed: one part in a hundred
    assert!(svg_of(&arrow(4.0, 0.04, "+O")).contains("rotate(-0.57 "));
}
