//! The reaction type of a transformation step (tp-reaction-type): the `reaction` of a `pathway/1` edge is written before the label of
//! its arrow, `pathway-check/1` reads it back and holds a named step to its delta, and the TP table has it as a column that the
//! import of a table reads again. No engine here (the masses are not part of it). Synthetic structures only.

use mzdraw::pathcheck::{reaction_of, reaction_ok};
use mzdraw::replay::replay;
use mzdraw::Editor;
use serde_json::{json, Value};

/// Toluene, benzyl alcohol (+O), benzaldehyde (+O-H2 from toluene, -H2 from the alcohol), o-cresol (an isomer of the alcohol).
fn model(edges: Value) -> Value {
    json!({"format": "pathway/1", "nodes": [
        {"id": "P", "smiles": "Cc1ccccc1"},
        {"id": "A", "smiles": "OCc1ccccc1"},
        {"id": "B", "smiles": "O=Cc1ccccc1"},
        {"id": "C", "smiles": "Cc1ccccc1O"}],
        "edges": edges})
}

fn edges() -> Value {
    json!([
        {"from": "P", "to": "A", "reaction": "hydroxylation"},
        {"from": "A", "to": "B", "reaction": "alcohol oxidation", "label": "-2H"},
        {"from": "A", "to": "C", "reaction": "ring walk"}])
}

fn built(m: &Value) -> Editor {
    let mut e = Editor::default();
    e.run_command("pathway:build", &json!({"model": m}))
        .unwrap();
    e
}

fn texts(e: &Editor) -> Vec<String> {
    let v: Value = serde_json::from_str(&e.save("mzdraw").unwrap()).unwrap();
    v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["t"] == "arrow")
        .map(|o| o["text"].as_str().unwrap_or("").to_string())
        .collect()
}

fn check(e: &Editor) -> Value {
    serde_json::from_str(&e.save("pathway-check").unwrap()).unwrap()
}

fn table(e: &Editor) -> Value {
    serde_json::from_str(&e.save("tptable").unwrap()).unwrap()
}

fn refusal(m: &Value) -> Vec<(u64, String)> {
    let r =
        json!({"commands": [{"command": "pathway:build", "args": {"model": m}}], "report": true});
    let v: Value = serde_json::from_str(&replay(&r.to_string()).unwrap()).unwrap();
    assert_eq!(v["ok"], false, "{v}");
    v["failed"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["line"].as_u64().unwrap(),
                x["key"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn the_reaction_is_the_words_before_the_first_term_or_the_comment_after() {
    for (text, want) in [
        ("hydroxylation +O", "hydroxylation"),
        ("n-demethylation -CH2", "n-demethylation"),
        ("alcohol oxidation -2H", "alcohol oxidation"),
        ("glucuronidation +C6H8O6", "glucuronidation"),
        ("hydroxylation +15.9949", "hydroxylation"),
        ("hydroxylation +O +15.9949 [M+H]+ 109.0648", "hydroxylation"),
        ("hydroxylation \u{2212}CH2", "hydroxylation"),
        ("+O (hydroxylation)", "hydroxylation"),
        ("ring walk isomer", "ring walk"),
        ("+O", ""),
        ("-CH2", ""),
        ("isomer", ""),
        ("", ""),
        ("just words", ""),
        ("+O +15.9949", ""),
    ] {
        assert_eq!(reaction_of(text), want, "{text:?}");
    }
}

#[test]
fn a_reaction_is_a_word_that_is_read_back_as_it_is() {
    for ok in [
        "hydroxylation",
        "n-demethylation",
        "N-dealkylation",
        "alcohol oxidation",
        "phase II: glucuronidation",
        "β-oxidation",
        &"x".repeat(64),
    ] {
        assert!(reaction_ok(ok), "{ok}");
        assert_eq!(reaction_of(&format!("{ok} -CH2")), ok);
    }
    for bad in [
        "",
        " hydroxylation",
        "hydroxylation ",
        "O-Demethylation", // a sign before a capital reads as a term
        "loss of -2H",
        "step +1",
        "(tentative)",
        "a;b",
        "isomer",
        "two\nlines",
        &"x".repeat(65),
    ] {
        assert!(!reaction_ok(bad), "{bad:?}");
    }
}

#[test]
fn the_reaction_of_an_edge_is_written_before_the_label_or_the_computed_delta() {
    let e = built(&model(edges()));
    let mut t = texts(&e);
    t.sort();
    assert_eq!(
        t,
        [
            "alcohol oxidation -2H",
            "hydroxylation +O",
            "ring walk isomer"
        ]
    );
    // an edge with neither keeps the delta the import wrote
    let plain = built(&model(json!([{"from": "P", "to": "A"}])));
    assert_eq!(texts(&plain), ["+O"]);
}

#[test]
fn the_build_is_one_undo_step_and_its_log_replays_to_the_same_bytes() {
    let mut e = built(&model(edges()));
    let doc = e.save("mzdraw").unwrap();
    let log = e.save("log").unwrap();
    let again = replay(
        &json!({"log": serde_json::from_str::<Value>(&log).unwrap(), "out": "mzdraw"}).to_string(),
    );
    assert_eq!(again.unwrap(), doc);
    e.undo();
    assert_eq!(e.doc().atoms.len(), 0);
    e.redo();
    assert_eq!(e.save("mzdraw").unwrap(), doc);
}

#[test]
fn a_reaction_that_cannot_stand_before_a_label_is_refused_with_its_own_key() {
    for bad in [json!("O-Demethylation"), json!(""), json!("(x)"), json!(7)] {
        let m = model(json!([{"from": "P", "to": "A", "reaction": bad}]));
        assert_eq!(
            refusal(&m),
            [(5, "error.draw2.pathEdgeReaction".to_string())],
            "{bad}"
        );
    }
}

#[test]
fn the_check_reads_the_reaction_and_holds_a_named_step_to_its_delta() {
    let c = check(&built(&model(edges())));
    let edge = |from: &str, to: &str| -> Value {
        c["edges"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["from"] == from && e["to"] == to)
            .unwrap()
            .clone()
    };
    assert_eq!(edge("P", "A")["reaction"], "hydroxylation");
    assert_eq!(edge("P", "A")["result"], "ok");
    assert_eq!(edge("A", "B")["reaction"], "alcohol oxidation");
    assert_eq!(edge("A", "B")["result"], "ok", "`-2H` is `-H2`");
    assert_eq!(edge("A", "C")["reaction"], "ring walk");
    assert_eq!(
        edge("A", "C")["result"],
        "ok",
        "an isomer with its reaction"
    );
    assert_eq!(c["ok"], true, "{c}");
    assert_eq!(c["counts"]["error"], 0);
}

#[test]
fn a_named_step_on_the_wrong_pair_is_an_error_and_a_free_word_is_not() {
    // hydroxylation is +O; the alcohol to the aldehyde is -H2. The label `-2H` itself is right, the step name is not
    let wrong = model(json!([
        {"from": "P", "to": "A", "reaction": "Hydroxylation"},
        {"from": "A", "to": "B", "reaction": "hydroxylation", "label": "-2H"}]));
    let c = check(&built(&wrong));
    assert_eq!(c["ok"], false);
    let found: Vec<&Value> = c["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["key"] == "pathway.reactionMismatch")
        .collect();
    assert_eq!(found.len(), 1, "{c}");
    assert_eq!(found[0]["severity"], "error");
    assert_eq!(found[0]["item"], "A>B");
    assert_eq!(
        found[0]["detail"],
        "hydroxylation is +O, the formulas differ by -H2"
    );
    // a word that is no named step is not judged
    let free = model(
        json!([{"from": "A", "to": "B", "reaction": "whatever happens here", "label": "-2H"}]),
    );
    assert_eq!(check(&built(&free))["ok"], true);
    // a named step on an isomer pair is wrong too
    let iso = model(json!([{"from": "A", "to": "C", "reaction": "hydroxylation"}]));
    let c = check(&built(&iso));
    assert_eq!(c["ok"], false);
    assert!(
        c.to_string().contains("the formulas differ by nothing"),
        "{c}"
    );
}

#[test]
fn the_table_has_the_reaction_of_each_pair_as_its_last_column() {
    let e = built(&model(edges()));
    let t = table(&e);
    assert_eq!(t["columns"].as_array().unwrap().last().unwrap(), "reaction");
    let row = |id: &str| -> Value {
        (t["rows"].as_array().unwrap().iter())
            .find(|r| r["tp_id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(row("P")["reaction"], "", "a root has none");
    assert_eq!(
        (
            row("A")["parent_id"].clone(),
            row("A")["form_diff"].clone(),
            row("A")["reaction"].clone()
        ),
        (json!("P"), json!("+O"), json!("hydroxylation"))
    );
    assert_eq!(row("B")["reaction"], "alcohol oxidation");
    assert_eq!(row("B")["form_diff"], "-H2");
    assert_eq!(row("C")["reaction"], "ring walk");
    assert_eq!(row("C")["form_diff"], "", "an isomer");
    // the CSV: the last cell of the header and of each line
    let csv = e.save("tptable-csv").unwrap();
    let mut lines = csv.lines();
    assert!(lines
        .next()
        .unwrap()
        .ends_with(",level,identifier,reaction"));
    assert!(csv
        .lines()
        .any(|l| l.starts_with("A,P,") && l.ends_with(",hydroxylation")));
    assert!(csv
        .lines()
        .any(|l| l.starts_with("B,A,") && l.ends_with(",alcohol oxidation")));
}

#[test]
fn a_drawing_with_plain_deltas_has_an_empty_reaction_and_the_step_names_of_the_label_mode_fill_it()
{
    let mut e = built(&model(
        json!([{"from": "P", "to": "A"}, {"from": "A", "to": "B"}]),
    ));
    let t = table(&e);
    assert!(
        t["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["reaction"] == ""),
        "never guessed"
    );
    // `pathway:label` in the mode `name+delta` writes the name of the one step a delta has: `-H2` is dehydrogenation alone;
    // `+O` is hydroxylation and n-oxidation, so it names none and the cell stays empty
    e.set("pathway.label=name+delta").unwrap();
    e.run_command("pathway:label", &json!({})).unwrap();
    let t = table(&e);
    let of = |id: &str| -> String {
        (t["rows"].as_array().unwrap().iter())
            .find(|r| r["tp_id"] == id)
            .unwrap()["reaction"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        (of("A"), of("B")),
        (String::new(), "dehydrogenation".to_string())
    );
    assert_eq!(check(&e)["ok"], true);
}

#[test]
fn a_table_with_reactions_is_read_back_as_the_same_table() {
    // a convergent product: B from A (a reaction) and from P (none)
    let m = model(json!([
        {"from": "P", "to": "A", "reaction": "hydroxylation"},
        {"from": "A", "to": "B", "reaction": "alcohol oxidation"},
        {"from": "P", "to": "B"},
        {"from": "A", "to": "C", "reaction": "=odd, \"quoted\""},
        {"from": "P", "to": "C", "reaction": "β-oxidation"}]));
    let e = built(&m);
    let csv = e.save("tptable-csv").unwrap();
    assert!(
        csv.contains("\"'=odd, \"\"quoted\"\"\""),
        "guarded and quoted: {csv}"
    );
    let mut back = Editor::default();
    back.import(&csv).unwrap();
    assert_eq!(back.save("tptable-csv").unwrap(), csv);
    let mut t = texts(&back);
    t.sort();
    assert_eq!(
        t,
        [
            "+O-H2",
            "=odd, \"quoted\" isomer",
            "alcohol oxidation -H2",
            "hydroxylation +O",
            "β-oxidation +O"
        ]
    );
    // and a third time
    let mut third = Editor::default();
    third.import(&back.save("tptable-csv").unwrap()).unwrap();
    assert_eq!(third.save("tptable-csv").unwrap(), csv);
}

#[test]
fn a_table_row_with_a_reaction_that_cannot_stand_before_a_label_fails_as_a_row() {
    let csv = "tp_id,parent_id,smiles,reaction\nP,,Cc1ccccc1,\nA,P,OCc1ccccc1,O-Dealkylation\n";
    let r = json!({"commands": [{"command": "tp:import", "args": {"csv": csv}}], "report": true});
    let v: Value = serde_json::from_str(&replay(&r.to_string()).unwrap()).unwrap();
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(
        v["failed"]["rows"],
        json!([{"line": 3, "key": "error.draw2.tpRowReaction"}])
    );
    // a plain list has no such column: the header is refused as before
    let list = "smiles,name,parent,reaction\nCc1ccccc1,P,,\n";
    assert!(replay(
        &json!({"commands": [{"command": "tp:import", "args": {"csv": list}}], "out": "mzdraw"})
            .to_string()
    )
    .is_err());
}

#[test]
fn the_isomer_word_after_a_term_is_not_an_isomer_label() {
    // `ring walk isomer` is an isomer with its reaction; a text with a signed term before the word is not (it stays unreadable)
    let m = model(json!([{"from": "A", "to": "C", "label": "ring walk isomer"}]));
    assert_eq!(check(&built(&m))["edges"][0]["result"], "ok");
    for bad in ["loss of -CH2 isomer", "x \u{2212}H2 isomer", "+O isomer"] {
        let m = model(json!([{"from": "A", "to": "C", "label": bad}]));
        let c = check(&built(&m));
        assert_eq!(c["edges"][0]["result"], "unreadable", "{bad}: {c}");
    }
}

/// A TP table written before the column `reaction` existed (15 columns, the header ends in `identifier`): the recorded golden of
/// tp-09 at that time.
const BEFORE: &str = include_str!("../../../tests/data/tp-table/tptable-1-before-reaction.csv");

#[test]
fn a_table_written_before_the_reaction_column_is_read_as_before_and_every_reaction_is_empty() {
    assert!(BEFORE
        .lines()
        .next()
        .unwrap()
        .ends_with(",level,identifier"));
    let mut old = Editor::default();
    old.import(BEFORE).unwrap();
    // the same file with the column, every cell of it empty, is the same drawing
    let with: String = BEFORE
        .lines()
        .enumerate()
        .map(|(i, l)| format!("{l},{}\n", if i == 0 { "reaction" } else { "" }))
        .collect();
    let mut new = Editor::default();
    new.import(&with).unwrap();
    assert_eq!(old.save("mzdraw").unwrap(), new.save("mzdraw").unwrap());
    // 12 structures, 12 parent links (one product has two parents), a formula delta on each arrow and no reaction anywhere
    let arrows = texts(&old);
    assert_eq!(arrows.len(), 12);
    assert!(
        arrows.iter().all(|t| reaction_of(t).is_empty()),
        "{arrows:?}"
    );
    let t = table(&old);
    assert_eq!(t["rows"].as_array().unwrap().len(), 13);
    assert!(t["rows"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["reaction"] == ""));
    // written again (no engine here, so the mass cells are empty): the old header and one more name, one more empty cell a line
    let csv = old.save("tptable-csv").unwrap();
    assert_eq!(
        csv.lines().next().unwrap(),
        format!("{},reaction", BEFORE.lines().next().unwrap())
    );
    assert!(csv.lines().skip(1).all(|l| l.ends_with(',')));
    assert_eq!(csv.lines().count(), BEFORE.lines().count());
}
