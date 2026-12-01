//! The reaction type with the real engine (`sel` of mzLab through the glue): the TP table has the reaction of each pair next to the
//! masses of the engine, the check reads it, and the golden requests of `tests/data/log/tp-reaction.json` (section `values`: through
//! the glue door, or the plain replay with `"plain": true`). Synthetic structures only.

use mzdraw_wasm::glue;
use serde_json::{json, Value};

fn cases() -> (std::path::PathBuf, Value) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/log/tp-reaction.json");
    let file = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    (path, file)
}

#[test]
fn the_goldens_are_what_the_glue_door_writes() {
    let (path, mut file) = cases();
    let bless = std::env::var("MZDRAW_BLESS").is_ok();
    let cases = file["values"].as_array_mut().unwrap();
    assert!(cases.len() >= 7);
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

#[test]
fn the_table_has_the_reaction_next_to_the_masses_of_the_engine() {
    let (_, file) = cases();
    let csv = glue::replay(&file["values"][0]["request"].to_string()).unwrap();
    let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    let col = |name: &str| rows[0].iter().position(|c| *c == name).unwrap();
    let row = |id: &str| rows.iter().find(|r| r[0] == id).unwrap().clone();
    // hand sums (u): toluene C7H8 92.0626, benzyl alcohol C7H8O 108.0575, benzaldehyde C7H6O 106.0419
    let a = row("Benzyl alcohol");
    assert_eq!(
        (a[col("form_diff")], a[col("mass_diff")], a[col("reaction")]),
        ("+O", "+15.9949", "hydroxylation")
    );
    assert_eq!(a[col("monoisotopic_mass")], "108.0575");
    let b = row("Benzaldehyde");
    assert_eq!(
        (b[col("form_diff")], b[col("mass_diff")], b[col("reaction")]),
        ("-H2", "-2.0157", "alcohol oxidation")
    );
    assert_eq!(row("Toluene")[col("reaction")], "");
    assert_eq!(col("reaction"), rows[0].len() - 1);
}

#[test]
fn the_check_with_the_engine_reads_the_reactions_and_fails_a_wrong_step() {
    let (_, file) = cases();
    let good: Value =
        serde_json::from_str(&glue::replay(&file["values"][2]["request"].to_string()).unwrap())
            .unwrap();
    assert_eq!(
        (good["engine"].clone(), good["ok"].clone()),
        (json!(true), json!(true)),
        "{good}"
    );
    let reactions: Vec<&str> = good["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["reaction"].as_str().unwrap())
        .collect();
    assert_eq!(
        reactions.iter().filter(|r| **r == "hydroxylation").count(),
        2
    );
    assert!(reactions.contains(&"alcohol oxidation"));
    let wrong: Value =
        serde_json::from_str(&glue::replay(&file["values"][3]["request"].to_string()).unwrap())
            .unwrap();
    assert_eq!(wrong["ok"], false);
    assert!(wrong["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["key"] == "pathway.reactionMismatch" && f["severity"] == "error"));
}

#[test]
fn a_table_with_reactions_written_and_read_again_is_the_same_bytes() {
    let (_, file) = cases();
    let first = glue::replay(&file["values"][5]["request"].to_string()).unwrap();
    let again = glue::replay(
        &json!({"commands": [{"command": "tp:import", "args": {"csv": first}}], "out": "tptable-csv"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(again, first);
    assert!(first.contains(",alcohol oxidation\n") && first.contains(",hydroxylation\n"));
}

#[test]
fn a_table_written_before_the_reaction_column_is_written_again_as_the_old_bytes_plus_an_empty_cell()
{
    // the recorded CSV of tp-09 before the column existed (15 columns), with the masses of the engine
    let before = include_str!("../../../tests/data/tp-table/tptable-1-before-reaction.csv");
    assert!(before
        .lines()
        .next()
        .unwrap()
        .ends_with(",level,identifier"));
    let again = glue::replay(
        &json!({"commands": [{"command": "tp:import", "args": {"csv": before}}], "out": "tptable-csv"})
            .to_string(),
    )
    .unwrap();
    let want: String = before
        .lines()
        .enumerate()
        .map(|(i, l)| format!("{l},{}\n", if i == 0 { "reaction" } else { "" }))
        .collect();
    assert_eq!(again, want);
}
