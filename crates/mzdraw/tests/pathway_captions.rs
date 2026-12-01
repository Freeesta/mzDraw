//! The lines under a structure (its name, its caption: `display.titles`, `display.values`, `atom.cap`) in a pathway: the layout keeps
//! them clear of the other structures, and an arrow is clipped where it leaves them (tp-scheme-captions). Synthetic structures only.

use mzdraw::pathway;
use mzdraw::route::{self, Rect};
use mzdraw::Editor;
use serde_json::{json, Value};

const MODEL: &str = include_str!("../../../tests/data/pathway-draw/oxidation.json");

/// A parent and `k` products, each with a name; every second product has a long name and a status.
fn fan(k: usize) -> Value {
    let mut nodes = vec![json!({"id": "P", "smiles": "Cc1ccccc1", "label": "Parent compound"})];
    let mut edges = Vec::new();
    for i in 1..=k {
        let smiles = format!("Cc1ccccc1{}", "O".repeat(i));
        let mut n = json!({"id": format!("T{i}"), "smiles": smiles, "label": format!("TP{i}")});
        if i % 2 == 0 {
            n["label"] = json!(format!("Transformation product number {i}"));
            n["status"] = json!("tentative");
        }
        nodes.push(n);
        edges.push(json!({"from": "P", "to": format!("T{i}")}));
    }
    json!({"format": "pathway/1", "nodes": nodes, "edges": edges})
}

fn built(model: &Value, sets: &[&str]) -> Editor {
    let mut e = Editor::default();
    for s in sets {
        e.set(s).unwrap();
    }
    e.run_command("pathway:build", &json!({"model": model}))
        .unwrap();
    e.run_command("pathway:tree", &json!({})).unwrap();
    e
}

/// The ink box and the box of the lines under each structure of the pathway, in the order of the layout's nodes.
fn boxes(e: &Editor) -> Vec<(Rect, Rect)> {
    let room = route::under(e.doc(), &e.style);
    pathway::layout(e.doc(), &e.style)
        .unwrap()
        .nodes
        .iter()
        .map(|n| {
            let ink = route::piece_box(e.doc(), &n.atoms, &e.style);
            (ink, route::under_box(e.doc(), &n.atoms, ink, &room))
        })
        .collect()
}

fn meet(a: Rect, b: Rect) -> bool {
    a[0] < b[2] - 1e-6 && b[0] < a[2] - 1e-6 && a[1] < b[3] - 1e-6 && b[1] < a[3] - 1e-6
}

/// Whether the segment meets the box (sampled: the boxes here are far larger than the step).
fn crosses(p: (f64, f64), q: (f64, f64), b: Rect) -> bool {
    (0..=400).any(|i| {
        let t = f64::from(i) / 400.0;
        let (x, y) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
        x > b[0] + 1e-6 && x < b[2] - 1e-6 && y > b[1] + 1e-6 && y < b[3] - 1e-6
    })
}

fn arrows(e: &Editor) -> Vec<((f64, f64), (f64, f64))> {
    let v: Value = serde_json::from_str(&e.save("mzdraw").unwrap()).unwrap();
    let f = |o: &Value, k: &str| o[k].as_f64().unwrap();
    v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["t"] == "arrow")
        .map(|o| ((f(o, "x"), f(o, "y")), (f(o, "x2"), f(o, "y2"))))
        .collect()
}

const SETTINGS: [&[&str]; 6] = [
    &[],
    &["display.values=mz"],
    &["display.values=mass"],
    &[
        "display.values=mz",
        "display.adducts=[M+H]+,[M+Na]+,[M+K]+,[M-H]-",
    ],
    &["pathway.dir=down"],
    &["pathway.dir=down", "display.values=mz"],
];

#[test]
fn every_structure_has_lines_under_it_and_they_take_room() {
    let e = built(&fan(3), &["display.values=mz"]);
    for (ink, under) in boxes(&e) {
        assert_ne!(ink, under, "a name and a caption under every structure");
        // the name line and the two default adducts: three lines, hung under the lowest atom
        assert!(
            ink[1] - under[1] > 1.2,
            "three lines deep: {ink:?} {under:?}"
        );
        assert!(under[3] <= ink[3]);
    }
    // names alone: one line
    let e = built(&fan(3), &[]);
    for (ink, under) in boxes(&e) {
        let depth = ink[1] - under[1];
        assert!(depth > 0.5 && depth < 1.2, "one line deep: {depth}");
    }
}

#[test]
fn the_lines_under_a_structure_meet_no_other_structure_no_other_lines_and_no_arrow() {
    for sets in SETTINGS {
        for k in 1..=7 {
            let e = built(&fan(k), sets);
            let b = boxes(&e);
            for (i, (ink, under)) in b.iter().enumerate() {
                for (j, (other, other_under)) in b.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    assert!(!meet(*ink, *other), "{sets:?} k={k}: two structures");
                    assert!(
                        !meet(*under, *other),
                        "{sets:?} k={k}: the lines of {i} on the structure {j}"
                    );
                    assert!(
                        !meet(*under, *other_under),
                        "{sets:?} k={k}: the lines of {i} on those of {j}"
                    );
                }
                for (p, q) in arrows(&e) {
                    assert!(
                        !crosses(p, q, *under),
                        "{sets:?} k={k}: an arrow through the lines of {i}"
                    );
                }
            }
            // and the check says the same
            let c: Value = serde_json::from_str(&e.save("pathway-check").unwrap()).unwrap();
            assert_eq!(c["counts"]["under_box_overlaps"], 0, "{sets:?} k={k}: {c}");
        }
    }
}

#[test]
fn the_pathway_of_the_example_is_clear_with_names_and_values() {
    let model: Value = serde_json::from_str(MODEL).unwrap();
    for sets in SETTINGS {
        let e = built(&model, sets);
        let c: Value = serde_json::from_str(&e.save("pathway-check").unwrap()).unwrap();
        assert_eq!(c["counts"]["under_box_overlaps"], 0, "{sets:?}");
        assert_eq!(c["counts"]["arrow_box_crossings"], 0, "{sets:?}");
    }
}

#[test]
fn a_fan_stays_symmetric_about_the_structure_of_its_parent() {
    // the parent has one line under it, the products one or three: the tree is still that of the centres of the structures
    for sets in [&[][..], &["display.values=mz"][..]] {
        for k in 2..=6 {
            let e = built(&fan(k), sets);
            let b = boxes(&e);
            let mid = |r: &Rect| (r[1] + r[3]) / 2.0;
            let parent = mid(&b[0].0);
            let kids: Vec<f64> = b[1..].iter().map(|x| mid(&x.0)).collect();
            let (lo, hi) = (
                kids.iter().copied().fold(f64::MAX, f64::min),
                kids.iter().copied().fold(f64::MIN, f64::max),
            );
            assert!(
                ((lo + hi) / 2.0 - parent).abs() < 3e-4,
                "{sets:?} k={k}: {lo} {hi} {parent}"
            );
        }
    }
}

#[test]
fn a_second_layout_and_a_route_of_the_arrows_change_nothing() {
    for sets in SETTINGS {
        let mut e = built(&fan(5), sets);
        let once = e.save("mzdraw").unwrap();
        e.run_command("pathway:tree", &json!({})).unwrap();
        assert_eq!(e.save("mzdraw").unwrap(), once, "{sets:?}: a second layout");
        e.run_command("pathway:route", &json!({})).unwrap();
        assert_eq!(e.save("mzdraw").unwrap(), once, "{sets:?}: a route");
    }
}

#[test]
fn the_room_does_not_depend_on_the_engine() {
    // no engine here: the caption the picture draws is the formula alone, and the room kept is that of the m/z lines all the same,
    // so the page (with the engine) and the plain replay (without) lay a pathway out to the same bytes
    let e = built(
        &fan(2),
        &["display.values=mz", "display.adducts=[M+H]+,[M+Na]+,[M-H]-"],
    );
    let shown = mzdraw::values::captions_titled(
        e.doc(),
        e.style.values,
        &e.style.adducts,
        &[],
        mzdraw::values::Legend::of(&e.style),
    );
    assert!(shown.iter().all(|c| c.lines.len() == 1));
    let room = mzdraw::values::captions_room(
        e.doc(),
        e.style.values,
        &e.style.adducts,
        mzdraw::values::Legend::of(&e.style),
    );
    assert!(room.iter().all(|c| c.lines.len() == 3), "{room:?}");
    assert!(room[0].lines[0].starts_with("[M+H]+ 8888.8888"));
}

#[test]
fn an_arrow_is_clipped_at_the_lines_only_when_it_passes_through_them() {
    let ink = [0.0, 0.0, 2.0, 2.0];
    // a wide caption under the structure
    let under = [-2.0, -1.5, 4.0, 0.0];
    let right = ([10.0, 0.0, 12.0, 2.0], [10.0, 0.0, 12.0, 2.0]);
    // sideways: the caption below is not in the way, the arrow leaves the ink as it did
    assert_eq!(
        route::clip_boxed((ink, under), right, 0.35),
        route::clip(ink, right.0, 0.35)
    );
    // downwards: the arrow starts under the caption, on the line of the two centres
    let below = ([0.0, -10.0, 2.0, -8.0], [0.0, -10.0, 2.0, -8.0]);
    let (tail, head) = route::clip_boxed((ink, under), below, 0.35).unwrap();
    assert!(
        (tail.0 - 1.0).abs() < 1e-9 && (tail.1 - (-1.5 - 0.35)).abs() < 1e-9,
        "{tail:?}"
    );
    assert!((head.1 - (-8.0 + 0.35)).abs() < 1e-9);
    // upwards into a structure with a caption: the head stops under the caption
    let (_, head) = route::clip_boxed(below, (ink, under), 0.35).unwrap();
    assert!((head.1 - (-1.5 - 0.35)).abs() < 1e-9, "{head:?}");
    // no lines under either: the bits of `clip`
    assert_eq!(
        route::clip_boxed((ink, ink), right, 0.35),
        route::clip(ink, right.0, 0.35)
    );
}

#[test]
fn a_structure_moved_onto_the_lines_of_another_is_reported_by_the_check() {
    let e = built(&fan(2), &["display.values=mz"]);
    let lay = pathway::layout(e.doc(), &e.style).unwrap();
    // the first product is put right under the parent, on its lines
    let (p, t) = (boxes(&e)[0].0, boxes(&e)[1].0);
    let op = json!({"op": "move", "atoms": lay.nodes[1].atoms, "objects": [],
        "dx": ((p[0] - t[0]) * 1e4).round() / 1e4, "dy": ((p[1] - 0.5 - t[3]) * 1e4).round() / 1e4});
    let request = json!({"import": e.save("mzdraw").unwrap(), "set": ["display.values=mz"],
        "log": [op], "out": "pathway-check"});
    let c: Value =
        serde_json::from_str(&mzdraw::replay::replay(&request.to_string()).unwrap()).unwrap();
    assert!(
        c["counts"]["under_box_overlaps"].as_u64().unwrap() > 0,
        "{c}"
    );
    assert!(c["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["key"] == "pathway.underOverlap" && f["severity"] == "warn"));
    assert_eq!(c["ok"], true, "a warning, not an error");
}
