//! The TP table drawn on the canvas (`tp:table`, tp-table-canvas): the rows and cells of the TP table as structures and texts, from
//! plain operations. A stand-in engine with made-up fixed masses is used here, so these test the table, never a mass (the real
//! engine is in `crates/mzdraw-wasm/tests/tp_canvas.rs`). Synthetic structures only.

use mzdraw::replay::replay;
use mzdraw::route;
use mzdraw::values::Measured;
use mzdraw::Editor;
use serde_json::{json, Value};

fn engine(_molfile: &str, adducts: &[String]) -> Result<Measured, &'static str> {
    Ok(Measured {
        mass: 100.0,
        average: None,
        ion_mz: None,
        pct: Vec::new(),
        mz: adducts.iter().map(|_| Some(101.0)).collect(),
    })
}

/// Toluene, two products of it, and a convergent product of both (two parents).
fn model() -> Value {
    json!({"format": "pathway/1", "nodes": [
        {"id": "P", "smiles": "Cc1ccccc1", "label": "Toluene", "ion": "[M+H]+", "mz": 93.0699},
        {"id": "A", "smiles": "OCc1ccccc1", "label": "Benzyl alcohol", "ion": "[M+H]+"},
        {"id": "C", "smiles": "Cc1ccccc1O", "label": "o-Cresol", "status": "tentative"},
        {"id": "D", "smiles": "OCc1ccccc1O", "label": "Diol"}],
        "edges": [
        {"from": "P", "to": "A", "reaction": "hydroxylation"},
        {"from": "P", "to": "C", "reaction": "hydroxylation"},
        {"from": "A", "to": "D", "reaction": "hydroxylation"},
        {"from": "C", "to": "D"}]})
}

fn built() -> Editor {
    let mut e = Editor::default();
    e.run_command("pathway:build", &json!({"model": model()}))
        .unwrap();
    e.measurer = Some(engine);
    e
}

fn doc(e: &Editor) -> Value {
    serde_json::from_str(&e.save("mzdraw").unwrap()).unwrap()
}

/// The texts of the drawing: (x, y, the plain text, whether it is bold).
fn texts(e: &Editor) -> Vec<(f64, f64, String, bool)> {
    doc(e)["objects"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|o| o["t"] == "text")
                .map(|o| {
                    let runs = o["runs"].as_array();
                    let text = match runs {
                        Some(r) => r.iter().map(|x| x["t"].as_str().unwrap_or("")).collect(),
                        None => o["text"].as_str().unwrap().to_string(),
                    };
                    let bold = runs.is_some_and(|r| r.iter().all(|x| x["b"] == true));
                    (
                        o["x"].as_f64().unwrap(),
                        o["y"].as_f64().unwrap(),
                        text,
                        bold,
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn arrows(e: &Editor) -> usize {
    doc(e)["objects"]
        .as_array()
        .map_or(0, |a| a.iter().filter(|o| o["t"] == "arrow").count())
}

fn refused(e: &mut Editor, args: Value) -> &'static str {
    let before = e.save("mzdraw").unwrap();
    let err = e.run_command("tp:table", &args).unwrap_err();
    assert_eq!(e.save("mzdraw").unwrap(), before, "nothing changes");
    err.key
}

#[test]
fn the_pathway_becomes_a_table_with_a_header_a_row_per_structure_and_no_arrow() {
    let mut e = built();
    assert_eq!(arrows(&e), 4);
    let table: Value = serde_json::from_str(&e.save("tptable").unwrap()).unwrap();
    e.run_command("tp:table", &json!({})).unwrap();
    assert_eq!(arrows(&e), 0, "a table has no arrows");
    assert_eq!(
        e.doc().atoms.len(),
        8 + 8 + 9 + 7,
        "every structure is kept"
    );
    let t = texts(&e);
    let heads: Vec<&str> = (t.iter().filter(|x| x.3)).map(|x| x.2.as_str()).collect();
    assert_eq!(
        heads,
        [
            "Name",
            "Structure",
            "Formula",
            "Monoisotopic mass",
            "m/z calc.",
            "Formula change",
            "Mass shift",
            "Reaction"
        ]
    );
    // the header on one line, the columns from left to right
    let hy: Vec<f64> = t.iter().filter(|x| x.3).map(|x| x.1).collect();
    assert!(hy.windows(2).all(|w| w[0] == w[1]));
    let hx: Vec<f64> = t.iter().filter(|x| x.3).map(|x| x.0).collect();
    assert!(hx.windows(2).all(|w| w[0] < w[1]), "{hx:?}");
    // every cell starts at the left of its column, and the rows go down the page in the order of the TP table
    let body: Vec<&(f64, f64, String, bool)> = t.iter().filter(|x| !x.3).collect();
    assert!(
        body.iter().all(|c| hx.contains(&c.0)),
        "left-aligned under a header"
    );
    let names: Vec<&str> = (body.iter().filter(|c| c.0 == hx[0]))
        .map(|c| c.2.as_str())
        .collect();
    let ids: Vec<&str> = {
        let mut seen: Vec<&str> = Vec::new();
        for r in table["rows"].as_array().unwrap() {
            let id = r["tp_id"].as_str().unwrap();
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
        seen
    };
    assert_eq!(names, ids);
    assert_eq!(names, ["Toluene", "Benzyl alcohol", "o-Cresol", "Diol"]);
    let ys: Vec<f64> = (body.iter().filter(|c| c.0 == hx[0]))
        .map(|c| c.1)
        .collect();
    assert!(
        ys.windows(2).all(|w| w[0] > w[1]) && hy[0] > ys[0],
        "{ys:?}"
    );
    // the cells of a row stand on one line
    for &y in &ys {
        let row: Vec<&str> = (body.iter().filter(|c| c.1 == y))
            .map(|c| c.2.as_str())
            .collect();
        assert!(row.len() >= 3, "{row:?}");
    }
    // the cells are those of the TP table
    let row = |y: f64| -> Vec<String> {
        hx.iter()
            .map(|x| {
                (body.iter().find(|c| c.0 == *x && c.1 == y)).map_or(String::new(), |c| c.2.clone())
            })
            .collect()
    };
    assert_eq!(
        row(ys[0]),
        ["Toluene", "", "C7H8", "100.0000", "101.0000", "", "", ""]
    );
    assert_eq!(
        row(ys[1]),
        [
            "Benzyl alcohol",
            "",
            "C7H8O",
            "100.0000",
            "101.0000",
            "+O",
            "0.0000",
            "hydroxylation"
        ]
    );
    // no adduct typed: no m/z, the cell is left out, never 0
    assert_eq!(row(ys[2])[4], "");
}

#[test]
fn a_product_with_two_parents_has_one_row_and_its_pairs_joined() {
    let mut e = built();
    e.run_command(
        "tp:table",
        &json!({"columns": ["name", "structure", "parent", "delta", "reaction"]}),
    )
    .unwrap();
    let t = texts(&e);
    let diol = t.iter().find(|c| c.2 == "Diol").unwrap();
    let row: Vec<&str> = (t.iter().filter(|c| c.1 == diol.1))
        .map(|c| c.2.as_str())
        .collect();
    assert_eq!(
        row,
        [
            "Diol",
            "Benzyl alcohol; o-Cresol",
            "+O; +O",
            "hydroxylation; "
        ]
    );
    assert_eq!(t.iter().filter(|c| c.2 == "Diol").count(), 1);
}

#[test]
fn nothing_of_one_cell_reaches_another() {
    for args in [
        json!({}),
        json!({"gap": 0.4, "row_gap": 0.2}),
        json!({"columns": ["structure", "name", "reaction", "formula", "level", "rt", "mz_obs", "adduct", "ppm", "parent", "mass", "mz", "delta", "shift"]}),
        json!({"header": false, "columns": ["structure", "name"]}),
    ] {
        let mut e = built();
        e.run_command("tp:table", &args).unwrap();
        let st = route::Structures::new(e.doc(), &e.style);
        let boxes: Vec<[f64; 4]> = (st.pieces().iter())
            .map(|p| st.box_of(p[0]).unwrap())
            .collect();
        // the structures: one column, no two rows meet (the name line under each included: 0.3 + 1.2 lines of the small font)
        let font = e.style.metrics(1.0, false).font;
        let mut by_y = boxes.clone();
        by_y.sort_by(|a, b| b[3].total_cmp(&a[3]));
        for w in by_y.windows(2) {
            assert!(w[1][3] < w[0][1] - (0.3 + font * 0.8), "{args}: {w:?}");
        }
        // the texts: the box of each (as wide as the painter sets it) meets no structure and no other text
        let t = texts(&e);
        let v = doc(&e);
        let widths: Vec<f64> = v["objects"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["t"] == "text")
            .map(|o| {
                route::Structures::new(e.doc(), &e.style);
                mzdraw::scheme::text_box(e.doc(), o["id"].as_u64().unwrap() as u32, &e.style)
                    .map(|b| b[2] - b[0])
                    .unwrap()
            })
            .collect();
        let tb: Vec<[f64; 4]> = (t.iter().zip(&widths))
            .map(|(c, w)| [c.0, c.1 - font * 0.5, c.0 + w, c.1 + font * 0.5])
            .collect();
        let meet = |a: &[f64; 4], b: &[f64; 4]| {
            a[0] < b[2] - 1e-6 && b[0] < a[2] - 1e-6 && a[1] < b[3] - 1e-6 && b[1] < a[3] - 1e-6
        };
        for (i, a) in tb.iter().enumerate() {
            assert!(
                boxes.iter().all(|b| !meet(a, b)),
                "{args}: the text {:?} on a structure",
                t[i].2
            );
            assert!(
                tb[i + 1..].iter().all(|b| !meet(a, b)),
                "{args}: the text {:?} on another text",
                t[i].2
            );
        }
    }
}

#[test]
fn it_is_one_undo_step_and_its_log_replays_to_the_same_bytes() {
    let mut e = built();
    let before = e.save("mzdraw").unwrap();
    e.run_command("tp:table", &json!({})).unwrap();
    let after = e.save("mzdraw").unwrap();
    let log: Value = serde_json::from_str(&e.save("log").unwrap()).unwrap();
    assert_eq!(
        replay(&json!({"log": log, "out": "mzdraw"}).to_string()).unwrap(),
        after
    );
    // the operations are the plain ones: no new operation
    let kinds: std::collections::BTreeSet<&str> = (log.as_array().unwrap().iter())
        .map(|o| o["op"].as_str().unwrap())
        .collect();
    assert!(
        kinds.contains("remove") && kinds.contains("move") && kinds.contains("obj.add"),
        "{kinds:?}"
    );
    e.undo();
    assert_eq!(
        e.save("mzdraw").unwrap(),
        before,
        "undo returns the identical document"
    );
    e.redo();
    assert_eq!(e.save("mzdraw").unwrap(), after);
    // the same for the other argument sets: undo returns the identical document, redo the identical table, the log replays
    for args in [
        json!({"gap": 0.4, "row_gap": 0.2}),
        json!({"columns": ["structure", "name", "reaction", "formula", "level", "rt", "mz_obs", "adduct", "ppm", "parent", "mass", "mz", "delta", "shift"]}),
        json!({"header": false, "columns": ["structure", "name"]}),
        json!({"columns": ["name", "structure", "mass"], "titles": {"name": "Nome", "mass": "Massa monoisotopica"}}),
    ] {
        let mut x = built();
        let start = x.save("mzdraw").unwrap();
        x.run_command("tp:table", &args).unwrap();
        let made = x.save("mzdraw").unwrap();
        assert_ne!(made, start, "{args}");
        let log: Value = serde_json::from_str(&x.save("log").unwrap()).unwrap();
        assert_eq!(
            replay(&json!({"log": log, "out": "mzdraw"}).to_string()).unwrap(),
            made,
            "{args}: the log"
        );
        x.undo();
        assert_eq!(x.save("mzdraw").unwrap(), start, "{args}: undo");
        x.redo();
        assert_eq!(x.save("mzdraw").unwrap(), made, "{args}: redo");
    }
    // and the same request gives the same bytes every time
    let twice: Vec<String> = (0..2)
        .map(|_| {
            let mut x = built();
            x.run_command("tp:table", &json!({})).unwrap();
            x.save("mzdraw").unwrap()
        })
        .collect();
    assert_eq!(twice[0], twice[1]);
    assert_eq!(twice[0], after);
}

#[test]
fn without_the_engine_the_mass_columns_are_refused_and_the_others_are_drawn() {
    let mut e = built();
    e.measurer = None;
    assert_eq!(refused(&mut e, json!({})), "error.draw2.tpCanvasEngine");
    for col in ["mass", "mz", "ppm", "shift"] {
        assert_eq!(
            refused(&mut e, json!({"columns": ["structure", col]})),
            "error.draw2.tpCanvasEngine",
            "{col}"
        );
    }
    // the plain replay (the CLI without the engine) draws the columns that need none
    let r = json!({"commands": [
        {"command": "pathway:build", "args": {"model": model()}},
        {"command": "tp:table", "args": {"columns": ["name", "structure", "formula", "delta", "reaction"]}}],
        "out": "svg"});
    let svg = replay(&r.to_string()).unwrap();
    for word in [
        ">Name<",
        ">Formula change<",
        ">Benzyl alcohol<",
        ">hydroxylation<",
        ">+O<",
    ] {
        assert!(svg.contains(word), "{word}");
    }
    assert!(
        svg.contains("baseline-shift") || svg.contains("font-size"),
        "the formula has runs"
    );
    // and the default columns are a refusal there, with the key, exit 1 under `report`
    let r = json!({"commands": [
        {"command": "pathway:build", "args": {"model": model()}},
        {"command": "tp:table", "args": {}}], "report": true});
    let v: Value = serde_json::from_str(&replay(&r.to_string()).unwrap()).unwrap();
    assert_eq!(
        (v["ok"].clone(), v["failed"]["key"].clone()),
        (json!(false), json!("error.draw2.tpCanvasEngine"))
    );
}

#[test]
fn a_drawing_with_no_pathway_and_a_second_table_are_refused() {
    let mut e = built();
    e.run_command("tp:table", &json!({})).unwrap();
    assert_eq!(refused(&mut e, json!({})), "error.draw2.schemeEmpty");
    let mut plain = Editor::default();
    plain.import("CCO").unwrap();
    plain.measurer = Some(engine);
    assert_eq!(refused(&mut plain, json!({})), "error.draw2.schemeEmpty");
}

#[test]
fn the_arguments_are_checked() {
    let mut e = built();
    for bad in [
        json!({"columns": []}),
        json!({"columns": ["name"]}),
        json!({"columns": ["structure", "structure"]}),
        json!({"columns": ["structure", "smiles"]}),
        json!({"columns": "structure"}),
        json!({"titles": {"smiles": "x"}}),
        json!({"titles": {"name": ""}}),
        json!({"titles": {"name": " x"}}),
        json!({"titles": {"name": "a\nb"}}),
        json!({"titles": {"name": "x".repeat(41)}}),
        json!({"gap": 0}),
        json!({"row_gap": 21}),
        json!({"header": "no"}),
        json!({"cols": 2}),
        json!([]),
    ] {
        assert_eq!(refused(&mut e, bad.clone()), "error.draw2.request", "{bad}");
    }
}

#[test]
fn the_headers_take_the_words_of_the_caller_and_can_be_left_out() {
    let mut e = built();
    e.run_command(
        "tp:table",
        &json!({"columns": ["name", "structure", "mass"], "titles": {"name": "Nome", "mass": "Massa monoisotopica"}}),
    )
    .unwrap();
    let heads: Vec<String> = texts(&e).into_iter().filter(|x| x.3).map(|x| x.2).collect();
    assert_eq!(heads, ["Nome", "Structure", "Massa monoisotopica"]);
    let mut e = built();
    e.run_command("tp:table", &json!({"header": false}))
        .unwrap();
    assert!(texts(&e).iter().all(|x| !x.3));
}

#[test]
fn a_formula_has_its_digits_as_subscripts_and_a_delta_is_plain() {
    let mut e = built();
    e.run_command(
        "tp:table",
        &json!({"columns": ["structure", "formula", "delta"]}),
    )
    .unwrap();
    let v = doc(&e);
    let objs = v["objects"].as_array().unwrap();
    let formula = objs
        .iter()
        .find(|o| {
            o["runs"].as_array().is_some_and(|r| {
                r.iter()
                    .map(|x| x["t"].as_str().unwrap())
                    .collect::<String>()
                    == "C7H8O2"
            })
        })
        .expect("the formula of the diol, as runs");
    let runs: Vec<(String, bool)> = formula["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["t"].as_str().unwrap().to_string(), r["sub"] == true))
        .collect();
    assert_eq!(
        runs,
        [
            ("C".into(), false),
            ("7".into(), true),
            ("H".into(), false),
            ("8".into(), true),
            ("O".into(), false),
            ("2".into(), true)
        ]
    );
    assert!(
        objs.iter().any(|o| o["text"] == "+O"),
        "a delta is a plain text"
    );
}

#[test]
fn the_pictures_carry_the_table() {
    let mut e = built();
    e.run_command("tp:table", &json!({})).unwrap();
    let svg = e.save("svg").unwrap();
    for word in [
        "Monoisotopic mass",
        "Benzyl alcohol",
        "100.0000",
        "hydroxylation",
    ] {
        assert!(svg.contains(word), "svg: {word}");
    }
    assert!(!e.pdf().is_empty());
    // CDXML and KET keep the texts and the structures: read again, the same number of each
    let n_texts = texts(&e).len();
    for kind in ["cdxml", "ket"] {
        let mut back = Editor::default();
        back.import(&e.save(kind).unwrap()).unwrap();
        assert_eq!(back.doc().atoms.len(), e.doc().atoms.len(), "{kind}");
        assert_eq!(texts(&back).len(), n_texts, "{kind}: the texts");
        let words: Vec<String> = texts(&back).into_iter().map(|t| t.2).collect();
        assert!(
            words.iter().any(|w| w == "hydroxylation") && words.iter().any(|w| w == "C7H8O"),
            "{kind}: {words:?}"
        );
    }
    // the SVG of mzDraw opens again as the same document
    let mut back = Editor::default();
    back.import(&svg).unwrap();
    assert_eq!(back.save("mzdraw").unwrap(), e.save("mzdraw").unwrap());
}

#[test]
fn a_dry_run_validates_and_writes_nothing() {
    // without the engine (the plain replay): the columns that need none
    let cmds = json!([
        {"command": "pathway:build", "args": {"model": model()}},
        {"command": "tp:table", "args": {"columns": ["name", "structure", "reaction"]}}]);
    let v: Value = serde_json::from_str(
        &replay(&json!({"commands": cmds, "dry_run": true, "report": true}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(v["ok"], true, "{v}");
    let bad = json!([
        {"command": "pathway:build", "args": {"model": model()}},
        {"command": "tp:table", "args": {"columns": ["name"]}}]);
    // a bad argument is a bad request: refused before anything runs
    let err =
        replay(&json!({"commands": bad, "dry_run": true, "report": true}).to_string()).unwrap_err();
    assert_eq!(err.key, "error.draw2.request");
}

#[test]
fn the_button_of_the_page_runs_the_command_with_the_words_of_the_page() {
    let mut e = built();
    let before = e.save("mzdraw").unwrap();
    let flags = e.tp_table_page(r#"{"name":"Nome","reaction":"Reazione"}"#);
    assert_ne!(flags & mzdraw::editor::CHANGED, 0);
    assert_eq!(e.said.0, "draw2.say.tpTable");
    let heads: Vec<String> = texts(&e).into_iter().filter(|x| x.3).map(|x| x.2).collect();
    assert_eq!(heads.first().unwrap(), "Nome");
    assert_eq!(heads.last().unwrap(), "Reazione");
    // the same drawing as the command with those titles
    let mut c = built();
    c.run_command(
        "tp:table",
        &json!({"titles": {"name": "Nome", "reaction": "Reazione"}}),
    )
    .unwrap();
    assert_eq!(e.save("mzdraw").unwrap(), c.save("mzdraw").unwrap());
    // one undo step; a second press is refused in words and changes nothing
    e.undo();
    assert_eq!(e.save("mzdraw").unwrap(), before);
    e.redo();
    let table = e.save("mzdraw").unwrap();
    assert_eq!(e.tp_table_page("") & mzdraw::editor::CHANGED, 0);
    assert_eq!(e.error, "error.draw2.schemeEmpty");
    assert_eq!(e.save("mzdraw").unwrap(), table);
    // titles that are not JSON, and no engine
    assert_eq!(built().tp_table_page("{") & mzdraw::editor::CHANGED, 0);
    let mut none = built();
    none.measurer = None;
    none.tp_table_page("");
    assert_eq!(none.error, "error.draw2.tpCanvasEngine");
}

#[test]
fn the_page_has_a_header_word_for_every_column_and_the_same_list() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let lang = std::fs::read_to_string(root.join("lang/mzdraw.js")).unwrap();
    let page = std::fs::read_to_string(root.join("mzdraw.js")).unwrap();
    let names: Vec<&str> = mzdraw::tpcanvas::COLUMNS.iter().map(|c| c.0).collect();
    for (name, _, title) in mzdraw::tpcanvas::COLUMNS {
        assert!(
            lang.contains(&format!("\"draw2.table.col.{name}\": \"{title}\"")),
            "{name}: the English word of the page is the default header"
        );
    }
    let list = format!(
        "const TABLE_COLUMNS = [{}];",
        names
            .iter()
            .map(|n| format!("\"{n}\""))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(page.contains(&list), "{list}");
}
