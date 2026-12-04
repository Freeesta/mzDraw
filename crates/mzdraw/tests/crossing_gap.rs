//! `style.crossing_gap`: where two bonds without a shared atom cross, the rear bond (the lower id) is cut on each side of the
//! crossing point. The words and bounds of the key, and what the SVG (the display list the screen paints) draws. Synthetic
//! structures only.

use mzdraw::settings::Style;
use serde_json::{json, Value};

/// A molfile of carbons (x, y in bond lengths of 1.0 Å) joined by (a, b, order), 1-based.
fn molfile(atoms: &[(f64, f64)], bonds: &[(usize, usize, u8)]) -> String {
    let mut s = format!(
        "\n  synthetic\n\n{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n",
        atoms.len(),
        bonds.len()
    );
    for (x, y) in atoms {
        s += &format!(
            "{x:>10.4}{y:>10.4}{:>10.4} C   0  0  0  0  0  0  0  0  0  0  0  0\n",
            0.0
        );
    }
    for (a, b, o) in bonds {
        s += &format!("{a:>3}{b:>3}{o:>3}  0\n");
    }
    s + "M  END\n"
}

fn svg(mol: &str, set: &[&str]) -> String {
    let r = json!({"import": mol, "set": set, "out": "svg"});
    mzdraw::replay::replay(&r.to_string()).unwrap()
}

fn attr(tag: &str, name: &str) -> f64 {
    let k = format!(" {name}=\"");
    let i = tag.find(&k).unwrap() + k.len();
    tag[i..i + tag[i..].find('"').unwrap()].parse().unwrap()
}

/// Every `<line>` of the SVG as (x1, y1, x2, y2).
fn lines(svg: &str) -> Vec<[f64; 4]> {
    svg.split("<line ")
        .skip(1)
        .map(|t| {
            let t = format!(" {}", &t[..t.find("/>").unwrap()]);
            ["x1", "y1", "x2", "y2"].map(|n| attr(&t, n))
        })
        .collect()
}

/// The length of a line.
fn len(l: &[f64; 4]) -> f64 {
    (l[2] - l[0]).hypot(l[3] - l[1])
}

/// Two single bonds that cross at the origin: bond 1 from (-1,-1) to (1,1), bond 2 from (-1,1) to (1,-1).
fn x() -> String {
    molfile(
        &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)],
        &[(1, 2, 1), (3, 4, 1)],
    )
}

#[test]
fn the_key_is_off_by_default_and_bounded() {
    assert_eq!(Style::default().crossing_gap, 0.0);
    let mut s = Style::default();
    assert_eq!(s.set("crossing_gap", "11"), Err("error.draw2.styleValue"));
    assert_eq!(s.set("crossing_gap", "-1"), Err("error.draw2.styleValue"));
    // under twice the line width (1.35 pt): refused, nothing changes
    assert_eq!(s.set("crossing_gap", "2.6"), Err("error.draw2.styleValue"));
    assert_eq!(s.crossing_gap, 0.0);
    s.set("crossing_gap", "2.7").unwrap();
    s.set("crossing_gap", "0").unwrap();
    // a file that names it is read back,
    s.set("crossing_gap", "3").unwrap();
    let back = Style::from_text(&s.to_json()).unwrap();
    assert_eq!(back.crossing_gap, 3.0);
    // like every number of the schema it is written, at 0 when off
    assert!(Style::default().to_json().contains("\"crossing_gap\":0.0"));
    // a thicker line makes the same gap too small
    assert_eq!(s.set("line_width", "2"), Err("error.draw2.styleValue"));
}

#[test]
fn two_crossing_single_bonds_cut_the_rear_one() {
    let off = svg(&x(), &[]);
    let on = svg(&x(), &["style.crossing_gap=3"]);
    assert_eq!(lines(&off).len(), 2);
    let l = lines(&on);
    // the front bond (id 2) is whole; the rear one (id 1) is two pieces that leave 2 x 3 pt between them
    assert_eq!(l.len(), 3, "{on}");
    let whole = lines(&off);
    let total: f64 = whole.iter().map(len).sum();
    let got: f64 = l.iter().map(len).sum();
    // the SVG is in points: 2 x 3 pt are gone
    assert!((total - got - 6.0).abs() < 0.05, "{total} {got}");
}

#[test]
fn bonds_that_share_an_atom_are_not_cut() {
    let m = molfile(
        &[(0.0, 0.0), (1.0, 1.0), (1.0, -1.0)],
        &[(1, 2, 1), (1, 3, 1)],
    );
    assert_eq!(lines(&svg(&m, &["style.crossing_gap=3"])).len(), 2);
    // a bond that ends on another bond is a touch, not a crossing
    let t = molfile(
        &[(-1.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 1.0)],
        &[(1, 2, 1), (3, 4, 1)],
    );
    assert_eq!(lines(&svg(&t, &["style.crossing_gap=3"])).len(), 2);
}

#[test]
fn a_single_over_a_double_cuts_every_line_of_the_double() {
    // the double bond is the rear one (id 1), the single the front one (id 2)
    let m = molfile(
        &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)],
        &[(1, 2, 2), (3, 4, 1)],
    );
    let on = lines(&svg(&m, &["style.crossing_gap=3"]));
    let off = lines(&svg(&m, &[]));
    assert_eq!(off.len(), 3);
    // both lines of the double bond are in two pieces, the single is whole
    assert_eq!(on.len(), 5, "{on:?}");
    // the other way round the single is the rear one
    let m = molfile(
        &[(-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (1.0, 1.0)],
        &[(1, 2, 1), (3, 4, 2)],
    );
    assert_eq!(lines(&svg(&m, &["style.crossing_gap=3"])).len(), 4);
}

#[test]
fn three_bonds_through_one_point_cut_the_lower_ones() {
    let m = molfile(
        &[
            (-1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
            (1.0, -1.0),
            (-1.5, 0.0),
            (1.5, 0.0),
        ],
        &[(1, 2, 1), (3, 4, 1), (5, 6, 1)],
    );
    // bond 1 is crossed by bonds 2 and 3 at the same point: one hole (two pieces); bond 2 by bond 3: two pieces; bond 3 whole
    let l = lines(&svg(&m, &["style.crossing_gap=3"]));
    assert_eq!(l.len(), 5, "{l:?}");
}

#[test]
fn the_default_and_a_zero_gap_draw_the_same_bytes() {
    assert_eq!(svg(&x(), &[]), svg(&x(), &["style.crossing_gap=0"]));
}

#[test]
fn the_gap_is_the_same_through_the_replay_request_and_the_editor() {
    let r: Value = json!({"import": x(), "set": ["style.crossing_gap=3"], "out": "svg"});
    let a = mzdraw::replay::replay(&r.to_string()).unwrap();
    let mut e = mzdraw::Editor::default();
    e.import(&x()).unwrap();
    e.style.set("crossing_gap", "3").unwrap();
    // the page's file carries its document as metadata; the drawing itself is the same bytes
    let (i, j) = (
        a.find("<metadata").unwrap(),
        a.find("</metadata>\n").unwrap() + 12,
    );
    assert_eq!(
        format!("{}{}", &a[..i], &a[j..]),
        mzdraw::svg::to_svg_styled(e.doc(), &e.style)
    );
}

/// The lines of the display list as (x1, y1, x2, y2, width); a `LINE` primitive is `[1, x1, y1, x2, y2, width, colour]`.
fn scene_lines(doc: &mzdraw::Document, over: &mzdraw::scene::Overlay, gap: &str) -> Vec<[f32; 5]> {
    let mut style = Style::default();
    style.set("crossing_gap", gap).unwrap();
    let m = style.metrics(40.0, true);
    let view = mzdraw::scene::View {
        scale: 40.0,
        ox: 0.0,
        oy: 0.0,
    };
    let list = mzdraw::scene::build(doc, view, over, m).data;
    let mut out = Vec::new();
    let mut i = 0;
    while i < list.len() {
        let n = match list[i] as u32 {
            1 | 2 => 7,
            3 => 6,
            4 | 5 => 5,
            6 => 8,
            7 => 13,
            _ => panic!("unknown primitive {}", list[i]),
        };
        if list[i] as u32 == 1 {
            out.push([
                list[i + 1],
                list[i + 2],
                list[i + 3],
                list[i + 4],
                list[i + 5],
            ]);
        }
        i += n;
    }
    out
}

#[test]
fn the_halo_of_a_selected_or_hovered_bond_is_never_cut() {
    // bond 1 is crossed by bond 2 and so has cuts; bond 2 is painted next, and its halo must not take bond 1's cuts
    let mut e = mzdraw::Editor::default();
    e.import(&x()).unwrap();
    let doc = e.doc().clone();
    let ids: Vec<u32> = doc.bonds.iter().map(|b| b.id).collect();
    for (sel, hover) in [
        (vec![ids[1]], None),
        (vec![], Some(ids[1])),
        (vec![ids[0]], None),
    ] {
        let over = mzdraw::scene::Overlay {
            sel_bonds: sel.clone(),
            hover_bond: hover,
            ..Default::default()
        };
        let line = Style::default().metrics(40.0, true).line as f32;
        let halos = |gap: &str| -> Vec<[f32; 5]> {
            scene_lines(&doc, &over, gap)
                .into_iter()
                .filter(|l| (l[4] - line * 5.0).abs() < 1e-3)
                .collect()
        };
        // one halo, whole, with the gap on exactly as with it off
        assert_eq!(halos("3").len(), 1, "{sel:?} {hover:?}");
        assert_eq!(halos("3"), halos("0"), "{sel:?} {hover:?}");
    }
}
