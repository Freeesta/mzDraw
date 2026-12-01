//! The TP table drawn on the canvas with the real engine (`sel` of mzLab through the glue): the cells of the table are the masses
//! and m/z of the engine, to hand sums, and the golden requests of `tests/data/log/tp-table-canvas.json` (section `values`: through
//! the glue door, or the plain replay with `"plain": true`). Synthetic structures only.

use mzdraw_wasm::glue;
use serde_json::{json, Value};

fn cases() -> (std::path::PathBuf, Value) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/log/tp-table-canvas.json");
    let file = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    (path, file)
}

#[test]
fn the_goldens_are_what_the_glue_door_writes() {
    let (path, mut file) = cases();
    let bless = std::env::var("MZDRAW_BLESS").is_ok();
    let cases = file["values"].as_array_mut().unwrap();
    assert!(cases.len() >= 6);
    for case in cases.iter_mut() {
        let request = case["request"].to_string();
        let got = if case["plain"] == true {
            mzdraw::replay::replay(&request).unwrap()
        } else {
            glue::replay(&request).unwrap()
        };
        if bless {
            case["out"] = json!(got);
        }
        assert_eq!(case["out"], json!(got), "{}", case["name"]);
    }
    if bless {
        std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap() + "\n").unwrap();
    }
}

/// The texts of a document, as (x, y, plain text).
fn texts(doc: &str) -> Vec<(f64, f64, String)> {
    let v: Value = serde_json::from_str(doc).unwrap();
    v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["t"] == "text")
        .map(|o| {
            let text = match o["runs"].as_array() {
                Some(r) => r.iter().map(|x| x["t"].as_str().unwrap_or("")).collect(),
                None => o["text"].as_str().unwrap().to_string(),
            };
            (o["x"].as_f64().unwrap(), o["y"].as_f64().unwrap(), text)
        })
        .collect()
}

#[test]
fn the_cells_are_the_numbers_of_the_engine_to_hand_sums() {
    let (_, file) = cases();
    let doc = glue::replay(&file["values"][1]["request"].to_string()).unwrap();
    let t = texts(&doc);
    let row = |name: &str| -> Vec<String> {
        let y = t.iter().find(|c| c.2 == name).unwrap().1;
        let mut cells: Vec<&(f64, f64, String)> = t.iter().filter(|c| c.1 == y).collect();
        cells.sort_by(|a, b| a.0.total_cmp(&b.0));
        cells.iter().map(|c| c.2.clone()).collect()
    };
    // hand sums (u): H 1.00782503207, C 12, O 15.99491461956, electron 0.00054857991
    // toluene C7H8 92.0626, [M+H]+ 93.0699; benzyl alcohol C7H8O 108.0575, [M+H]+ 109.0648; the diol C7H8O2 124.0524, [M-H]- 123.0452
    assert_eq!(row("Toluene"), ["Toluene", "C7H8", "92.0626", "93.0699"]);
    assert_eq!(
        row("Benzyl alcohol"),
        [
            "Benzyl alcohol",
            "C7H8O",
            "108.0575",
            "109.0648",
            "+O",
            "+15.9949",
            "hydroxylation"
        ]
    );
    // no adduct typed for o-cresol: no m/z cell
    assert_eq!(
        row("o-Cresol"),
        [
            "o-Cresol",
            "C7H8O",
            "108.0575",
            "+O",
            "+15.9949",
            "hydroxylation"
        ]
    );
    // two parents: one row, the pairs joined
    assert_eq!(
        row("Diol"),
        [
            "Diol",
            "C7H8O2",
            "124.0524",
            "123.0452",
            "+O; +O",
            "+15.9949; +15.9949",
            "hydroxylation; "
        ]
    );
}

#[test]
fn the_table_on_the_canvas_says_what_the_table_file_says() {
    let (_, file) = cases();
    let mut r = file["values"][1]["request"].clone();
    r["commands"].as_array_mut().unwrap().pop();
    r["out"] = json!("tptable");
    let table: Value = serde_json::from_str(&glue::replay(&r.to_string()).unwrap()).unwrap();
    let doc = glue::replay(&file["values"][1]["request"].to_string()).unwrap();
    let words: Vec<String> = texts(&doc).into_iter().map(|c| c.2).collect();
    for row in table["rows"].as_array().unwrap() {
        for col in ["tp_id", "formula", "monoisotopic_mass", "mz_calc"] {
            let cell = row[col].as_str().unwrap();
            assert!(
                cell.is_empty() || words.iter().any(|w| w == cell),
                "{col} {cell}"
            );
        }
    }
}

#[test]
fn the_log_of_the_table_replays_without_the_engine_to_the_same_document() {
    let (_, file) = cases();
    let doc = glue::replay(&file["values"][1]["request"].to_string()).unwrap();
    let log: Value =
        serde_json::from_str(&glue::replay(&file["values"][4]["request"].to_string()).unwrap())
            .unwrap();
    // the numbers are in the texts the operations add: the plain replay needs no engine for them
    let again = mzdraw::replay::replay(&json!({"log": log, "out": "mzdraw"}).to_string()).unwrap();
    assert_eq!(again, doc);
}
