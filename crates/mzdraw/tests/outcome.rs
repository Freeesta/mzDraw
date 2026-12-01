//! The verdict of a replay request (`draw-result/1`): ids created and removed, the failing op, dry run, postconditions, the refusals
//! that are no document, the key table of the document and a property test of the id sets against the two documents.

mod common;

use common::{golden_files, section};
use mzdraw::outcome::{FAILED_KEYS, KEYS};
use mzdraw::replay::{replay, replay_at};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn run(request: Value) -> Value {
    serde_json::from_str(&replay(&request.to_string()).unwrap()).unwrap()
}

fn atom(el: &str, x: f64, y: f64) -> Value {
    json!({"op":"atom.add","el":el,"x":x,"y":y})
}

fn keys(v: &Value) -> Vec<&str> {
    v.as_object().unwrap().keys().map(String::as_str).collect()
}

#[test]
fn a_log_that_adds_three_atoms_and_removes_one_reports_exactly_those_ids() {
    let r = run(
        json!({"import":"CC","log":[atom("C",0.0,2.0),atom("O",1.0,2.0),atom("N",2.0,2.0),{"op":"remove","atoms":[1]}],"report":true}),
    );
    assert_eq!(r["ok"], true);
    assert_eq!(r["created"], json!({"atoms":[4,5,6]}));
    assert_eq!(r["removed"], json!({"atoms":[1],"bonds":[3]}));
    assert!(r.get("failed").is_none() && r["out"].is_string());
}

#[test]
fn a_log_failing_at_op_4_reports_it_and_writes_nothing() {
    let log = json!([atom("C",0.0,0.0),atom("C",1.0,0.0),atom("O",2.0,0.0),{"op":"bond.add","a":1,"b":2},{"op":"bond.add","a":1,"b":99}]);
    let reply = replay_at(&json!({"log":log,"report":true}).to_string(), 0).unwrap();
    assert!(!reply.ok);
    let r: Value = serde_json::from_str(&reply.text).unwrap();
    assert_eq!(r["ok"], false);
    assert_eq!(
        r["failed"],
        json!({"stage":"log","op":4,"key":"error.draw2.noAtom","id":99})
    );
    assert!(r.get("out").is_none());
    // the attempted run is described: what was created before the refusal
    assert_eq!(r["created"], json!({"atoms":[1,2,3],"bonds":[4]}));
}

#[test]
fn a_dry_run_is_the_real_run_without_out_and_the_fields_alone_make_the_document() {
    let log = json!([atom("C", 0.0, 0.0), atom("O", 1.0, 0.0)]);
    let real = run(json!({"log":log,"report":true}));
    let dry = run(json!({"log":log,"dry_run":true}));
    assert_eq!(dry["dry_run"], true);
    assert!(dry.get("out").is_none() && real["out"].is_string());
    assert_eq!(dry["created"], real["created"]);
    assert_eq!(dry["ok"], real["ok"]);
    // without any of the three fields the answer is the bare output
    let bare = replay(&json!({"log":log,"out":"smiles"}).to_string()).unwrap();
    assert_eq!(bare, "C.O");
    // `expect` alone, `dry_run: false` and `report: false` alone
    assert_eq!(
        run(json!({"log":log,"expect":[{"pieces":2}]}))["format"],
        "draw-result/1"
    );
    assert_eq!(
        replay(
            &json!({"log":log,"out":"smiles","dry_run":false,"report":false,"expect":[]})
                .to_string()
        )
        .unwrap(),
        "C.O"
    );
}

#[test]
fn a_refused_op_without_the_fields_stays_an_error_and_with_them_is_a_verdict() {
    let log = json!([{"op":"atom.set","id":9,"el":"N"}]);
    let e = replay(&json!({"log":log}).to_string()).unwrap_err();
    assert_eq!((e.key, e.id), ("error.draw2.noAtom", 9));
    let r = run(json!({"log":log,"report":true,"id":"x"}));
    assert_eq!(
        (r["ok"].clone(), r["id"].clone()),
        (json!(false), json!("x"))
    );
    assert_eq!(r["failed"]["stage"], "log");
    assert_eq!(r["failed"]["op"], 0);
}

#[test]
fn an_invalid_request_is_an_error_whatever_the_fields() {
    for bad in [
        json!({"log":[{"op":"teleport"}],"report":true}),
        json!({"log":[],"report":true,"goal":{}}),
        json!({"expect":[{"stereo":"lost"}]}),
        json!({"expect":[{"std":"some"}]}),
        json!({"expect":[{"pieces":1,"smiles":"C"}]}),
        json!({"expect":[{"pieces":-1}]}),
        json!({"expect":{"pieces":1}}),
        json!({"report":"yes"}),
        json!({"report":true,"id":1.5}),
        json!({"report":true,"id":null}),
        json!({"report":true,"out":"nonsense"}),
        json!({"expect":[{"pieces":0}],"out":"nonsense"}),
    ] {
        assert!(replay(&bad.to_string()).is_err(), "{bad}");
    }
    let e = replay(&json!({"expect":[{"stereo":"lost"}]}).to_string()).unwrap_err();
    assert_eq!(e.key, "error.draw2.expect");
    let e = replay(&json!({"flavour":1}).to_string()).unwrap_err();
    assert_eq!(e.key, "error.draw2.requestField");
    assert!(replay("not json").is_err());
}

#[test]
fn each_expect_arm_true_and_false() {
    let check = |import: &str, e: Value| {
        let r = run(json!({"import":import,"expect":[e]}));
        let x = &r["expect"][0];
        (
            r["ok"].as_bool().unwrap(),
            x["ok"].as_bool().unwrap(),
            x["detail"].as_str().unwrap().to_string(),
            r.get("out").is_some(),
        )
    };
    assert_eq!(
        check("CCO", json!({"std":"none"})),
        (true, true, String::new(), true)
    );
    assert_eq!(
        check("CCO", json!({"std_absent":["std.stereo.opposite"]})),
        (true, true, String::new(), true)
    );
    assert_eq!(
        check("CCO", json!({"pieces":1})),
        (true, true, String::new(), true)
    );
    assert_eq!(
        check("CCO", json!({"smiles":"CCO"})),
        (true, true, String::new(), true)
    );
    assert_eq!(
        check("CC.O", json!({"pieces":1})),
        (false, false, "the drawing has 2 pieces".into(), false)
    );
    assert_eq!(
        check("CC.O", json!({"smiles":"CCO"})),
        (
            false,
            false,
            "the SMILES of the drawing is CC.O".into(),
            false
        )
    );
    // a wedge on an atom that is no stereocentre is a finding
    let wedged =
        json!({"log":[atom("C",0.0,0.0),atom("C",1.0,0.0),{"op":"bond.add","a":1,"b":2,"s":1}]});
    for (e, ok) in [
        (json!({"std":"none"}), false),
        (json!({"std_absent":["std.stereo.notCentre"]}), false),
        (json!({"std_absent":["std.stereo.allene"]}), true),
    ] {
        let mut req = wedged.clone();
        req["expect"] = json!([e.clone()]);
        let r = run(req);
        assert_eq!(r["expect"][0]["ok"], ok, "{e}");
        assert_eq!(r["expect"][0]["check"], e);
        assert_eq!(r["expect"][0]["detail"].as_str().unwrap().is_empty(), ok);
    }
    // the first false expectation does not stop the others: all are answered, in request order
    let r = run(json!({"import":"CC.O","expect":[{"pieces":1},{"pieces":2}]}));
    assert_eq!(
        (r["expect"][0]["ok"].clone(), r["expect"][1]["ok"].clone()),
        (json!(false), json!(true))
    );
}

#[test]
fn the_id_is_the_request_id_or_the_index_in_the_batch() {
    let rq = |extra: Value| {
        let mut r = json!({"report":true});
        r.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        r.to_string()
    };
    let id = |text: &str, n| {
        serde_json::from_str::<Value>(&replay_at(text, n).unwrap().text).unwrap()["id"].clone()
    };
    assert_eq!(id(&rq(json!({})), 0), json!(0));
    assert_eq!(id(&rq(json!({})), 5), json!(5));
    assert_eq!(id(&rq(json!({"id":"a-1"})), 5), json!("a-1"));
    assert_eq!(id(&rq(json!({"id":42})), 5), json!(42));
}

/// The members of a JSON object text in the order written: `(key, text of the value)`. (`serde_json::Value` sorts the keys.)
fn members(text: &str) -> Vec<(String, String)> {
    let (b, mut out) = (text.as_bytes(), Vec::new());
    let (mut i, mut depth) = (0, 0);
    let (mut start, mut key): (usize, Option<String>) = (0, None);
    while i < b.len() {
        match b[i] {
            b'"' => {
                let from = i;
                i += 1;
                while b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                if depth == 1 && key.is_none() && b[from - 1] != b':' {
                    key = Some(text[from + 1..i].to_string());
                }
            }
            b'{' | b'[' => {
                depth += 1;
                if depth == 2 {
                    start = i;
                }
            }
            b'}' | b']' => {
                depth -= 1;
                if depth == 1 {
                    out.push((key.take().unwrap(), text[start..=i].to_string()));
                }
            }
            b':' if depth == 1 => start = i + 1,
            _ => {}
        }
        if depth == 1 && (b[i] == b',' || i + 1 == b.len() - 1) && key.is_some() {
            let v = text[start..i + usize::from(b[i] != b',')].trim();
            out.push((key.take().unwrap(), v.to_string()));
        }
        i += 1;
    }
    out
}

fn in_order(got: &[String], table: &[&str]) {
    let at: Vec<usize> = got
        .iter()
        .map(|k| {
            table
                .iter()
                .position(|x| x == k)
                .unwrap_or_else(|| panic!("key {k}"))
        })
        .collect();
    assert!(
        at.windows(2).all(|w| w[0] < w[1]),
        "keys out of order: {got:?}"
    );
}

/// The key table, order included, on a golden envelope given as text; the schema file lists the same keys.
fn check_document(text: &str, schema: &Value) {
    let v: Value = serde_json::from_str(text).unwrap();
    let order: Vec<&str> = schema["x-key-order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert_eq!(order, KEYS);
    let top = members(text);
    in_order(
        &top.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        &KEYS,
    );
    assert_eq!(top.len(), v.as_object().unwrap().len(), "{text}");
    for k in schema["required"].as_array().unwrap() {
        assert!(v.get(k.as_str().unwrap()).is_some(), "missing {k}");
    }
    assert_eq!(v["format"], "draw-result/1");
    assert!(v["id"].is_string() || v["id"].is_u64());
    assert!(v["ok"].is_boolean());
    assert_eq!(
        v.get("out").is_some(),
        v["ok"] == true && v.get("dry_run").is_none()
    );
    if v.get("dry_run").is_some() {
        assert_eq!(v["dry_run"], true);
    }
    for k in ["created", "removed"] {
        let text_of = &top.iter().find(|(key, _)| key == k).unwrap().1;
        in_order(
            &members(text_of)
                .into_iter()
                .map(|(k, _)| k)
                .collect::<Vec<_>>(),
            &["atoms", "bonds", "objects"],
        );
        for list in v[k].as_object().unwrap().values() {
            let ids: Vec<u64> = list
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i.as_u64().unwrap())
                .collect();
            assert!(
                !ids.is_empty() && ids.windows(2).all(|w| w[0] < w[1]),
                "ascending, not empty: {ids:?}"
            );
        }
    }
    if let Some(list) = v.get("imported") {
        // `{key, n}` and nothing else, in that order on the raw text; a key of the import notes; n from 1; one item per key but the
        // line numbers of draw2.import.smilesLine (the item schema: `docs/schemas/draw-result-1.json`)
        let text_of = &top.iter().find(|(key, _)| key == "imported").unwrap().1;
        let items = list.as_array().unwrap();
        assert!(!items.is_empty(), "an empty list is left out: {text}");
        assert_eq!(
            text_of.matches(r#"{"key":"#).count(),
            items.len(),
            "{text_of}"
        );
        let item_schema = &schema["properties"]["imported"]["items"];
        assert_eq!(item_schema["additionalProperties"], false);
        let mut seen = BTreeSet::new();
        for x in items {
            assert_eq!(keys(x), ["key", "n"], "{x}");
            let key = x["key"].as_str().unwrap();
            assert!(
                key.starts_with("draw2.import.") && key != "draw2.import.placeholder",
                "{key}"
            );
            assert!(x["n"].as_u64().unwrap() >= 1, "{x}");
            assert!(
                key == "draw2.import.smilesLine" || seen.insert(key.to_string()),
                "{key} twice"
            );
        }
        for item in text_of.split(r#"{"key":"#).skip(1) {
            assert!(
                item.contains(r#","n":"#)
                    && item.trim_end_matches([']', '}', ',']).matches(':').count() == 1,
                "{item}"
            );
        }
    }
    if let Some(f) = v.get("failed") {
        let text_of = &top.iter().find(|(key, _)| key == "failed").unwrap().1;
        let fk: Vec<String> = members(text_of).into_iter().map(|(k, _)| k).collect();
        in_order(&fk, &FAILED_KEYS);
        assert_eq!(fk[0], "stage");
        assert!(["log", "select", "plan", "grant", "command", "proposal"]
            .contains(&f["stage"].as_str().unwrap()));
        assert!(f["key"].is_string() && f["id"].is_u64());
        assert_eq!(v["ok"], false);
    }
    if let Some(list) = v.get("expect") {
        let text_of = &top.iter().find(|(key, _)| key == "expect").unwrap().1;
        assert!(
            text_of.contains(r#","ok":"#)
                && text_of.matches(r#"{"check":"#).count() == list.as_array().unwrap().len()
        );
        // the order of each item on the raw text: check, ok, detail
        for item in text_of.split(r#"{"check":"#).skip(1) {
            let (ok, detail) = (
                item.rfind(r#","ok":"#).unwrap(),
                item.rfind(r#","detail":"#).unwrap(),
            );
            assert!(ok < detail, "{item}");
        }
        for x in list.as_array().unwrap() {
            assert_eq!(keys(x), ["check", "detail", "ok"]);
            assert_eq!(x["check"].as_object().unwrap().len(), 1);
            assert!(!x["detail"].as_str().unwrap().is_empty() || x["ok"] == true);
        }
        let all = list.as_array().unwrap().iter().all(|x| x["ok"] == true);
        assert_eq!(v["ok"] == true, v.get("failed").is_none() && all);
    }
}

#[test]
fn every_golden_envelope_follows_the_key_table() {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/schemas/draw-result-1.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema["properties"]["failed"]["x-key-order"],
        json!(FAILED_KEYS)
    );
    let mut n = 0;
    for (_, fx) in golden_files() {
        for case in section(&fx, "results") {
            check_document(case["out"].as_str().unwrap(), &schema);
            n += 1;
        }
    }
    assert!(n >= 7);
}

/// A small deterministic generator (no dependency).
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn ids_of(doc_json: &str) -> [BTreeSet<u64>; 3] {
    let v: Value = serde_json::from_str(doc_json).unwrap();
    ["atoms", "bonds", "objects"].map(|k| {
        v.get(k)
            .and_then(Value::as_array)
            .map_or_else(BTreeSet::new, |l| {
                l.iter().map(|x| x["id"].as_u64().unwrap()).collect()
            })
    })
}

#[test]
fn created_and_removed_are_the_differences_of_the_two_documents() {
    let mut rng = Rng(7);
    for case in 0..200 {
        let mut log: Vec<Value> = Vec::new();
        for _ in 0..(1 + rng.next(10)) {
            let a = 1 + rng.next(12);
            let b = 1 + rng.next(12);
            log.push(match rng.next(6) {
                0 | 1 => atom(
                    ["C", "N", "O"][rng.next(3) as usize],
                    rng.next(8) as f64,
                    rng.next(8) as f64,
                ),
                2 => json!({"op":"bond.add","a":a,"b":b}),
                3 => json!({"op":"remove","atoms":[a],"bonds":[b]}),
                4 => json!({"op":"move","atoms":[a],"dx":1.0,"dy":0.0}),
                _ => json!({"op":"obj.add","t":"plus","x":rng.next(8) as f64,"y":9.0}),
            });
        }
        let import = if case % 2 == 0 {
            json!("CCO")
        } else {
            json!("c1ccccc1")
        };
        let r = run(json!({"import":import,"log":log,"report":true}));
        // the run that was attempted: the log up to the op that failed
        let done = r["failed"]["op"].as_u64().map_or(log.len(), |i| i as usize);
        let before = ids_of(&replay(&json!({"import":import}).to_string()).unwrap());
        let after =
            ids_of(&replay(&json!({"import":import,"log":&log[..done]}).to_string()).unwrap());
        for (i, k) in ["atoms", "bonds", "objects"].iter().enumerate() {
            let want = |a: &BTreeSet<u64>, b: &BTreeSet<u64>| -> Value {
                let d: Vec<u64> = a.difference(b).copied().collect();
                json!(d)
            };
            let got = |key: &str| r[key].get(k).cloned().unwrap_or(json!([]));
            assert_eq!(
                got("created"),
                want(&after[i], &before[i]),
                "case {case} created {k}"
            );
            assert_eq!(
                got("removed"),
                want(&before[i], &after[i]),
                "case {case} removed {k}"
            );
        }
        if r["ok"] == true {
            assert_eq!(
                r["out"].as_str().unwrap(),
                replay(&json!({"import":import,"log":log}).to_string()).unwrap()
            );
        }
    }
}

#[test]
fn the_order_check_sees_a_swapped_document() {
    let m = members(r#"{"ok":true,"format":"draw-result/1","created":{"atoms":[1]}}"#);
    let k: Vec<&str> = m.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(k, ["ok", "format", "created"]);
    assert_eq!(m[2].1, r#"{"atoms":[1]}"#);
    let at =
        std::panic::catch_unwind(|| in_order(&["ok".to_string(), "format".to_string()], &KEYS));
    assert!(at.is_err());
}

#[test]
fn an_out_the_drawing_cannot_give_is_the_keyed_error_dry_run_or_not() {
    // exit 2 (an error and no document): the `out` cannot be written for this drawing, so the request cannot be answered
    for extra in [
        json!({"dry_run":true}),
        json!({"report":true}),
        json!({"expect":[{"pieces":0}]}),
    ] {
        let mut r = json!({"out":"rxn"});
        r.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        assert_eq!(
            replay(&r.to_string()).unwrap_err().key,
            "error.draw2.rxnArrow"
        );
    }
    // a verdict that is not ok writes nothing, so the same `out` is not asked for
    let r = run(json!({"out":"rxn","expect":[{"pieces":1}]}));
    assert_eq!(r["ok"], false);
}

#[test]
fn the_smiles_arm_compares_byte_for_byte_and_says_what_it_found() {
    // not canonicalised: another writing of the same molecule is a false expectation, and `detail` gives the actual SMILES
    let r = run(json!({"import":"CCO","expect":[{"smiles":"OCC"}]}));
    assert_eq!(r["expect"][0]["ok"], false);
    assert_eq!(r["expect"][0]["detail"], "the SMILES of the drawing is CCO");
}

#[test]
fn what_the_import_does_not_keep_is_in_imported_as_the_page_says_it() {
    let notes = |v: &Value| -> Vec<(String, u64)> {
        (v["imported"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter())
        .map(|i| {
            (
                i["key"].as_str().unwrap().to_string(),
                i["n"].as_u64().unwrap(),
            )
        })
        .collect()
    };
    // (an enhanced-stereo group is kept since rdkit-compare 3 part 2: a name cut to 80 characters is the note of these cases)
    let long = "C[C@H](F)Cl ".to_string() + &"n".repeat(90);
    let group = ("draw2.import.nameCut".to_string(), 1);
    // a kept group says nothing
    let v = run(json!({"import": "C[C@H](F)Cl |&1:1|", "report": true, "out": "smiles"}));
    assert!(v.get("imported").is_none(), "{v}");
    assert_eq!(v["out"], "C[C@H](F)Cl |&1:1|", "{v}");
    // an "and" group of a CXSMILES: the drawing keeps the centre as drawn, the group is said
    let v = run(json!({"import": long, "report": true, "out": "smiles"}));
    assert_eq!(notes(&v), std::slice::from_ref(&group), "{v}");
    // two "or" groups, with a dry run (nothing written, the notes all the same)
    let v = run(json!({"import": format!("{long}\n{long}"), "dry_run": true}));
    assert_eq!(
        notes(&v),
        [
            ("draw2.import.records".to_string(), 2),
            ("draw2.import.nameCut".to_string(), 2)
        ],
        "{v}"
    );
    // the page's notes of the same import are the same items (`io::Imported::notes`, less the computed layout)
    let mut e = mzdraw::Editor::default();
    let page: Vec<(String, u64)> = (e.import(&long).unwrap().notes().into_iter())
        .filter(|(k, n)| *n > 0 && *k != "draw2.import.placeholder")
        .map(|(k, n)| (k.to_string(), n as u64))
        .collect();
    assert_eq!(page, [group]);
    // a plain SMILES says nothing: no key at all (a computed layout is no loss)
    let v = run(json!({"import": "C[C@H](F)Cl", "report": true, "out": "smiles"}));
    assert!(v.get("imported").is_none(), "{v}");
    // the key sits between removed and lost
    let text = replay_at(
        &json!({"import": long, "report": true, "out": "smiles"}).to_string(),
        0,
    )
    .unwrap()
    .text;
    assert!(
        text.contains(r#""removed":{},"imported":[{"key":"draw2.import.nameCut","n":1}],"dirty""#),
        "{text}"
    );
}

/// A synthetic molfile with a query atom list, query atoms, a query bond and two S-groups (the test of `formats.rs` reads the same).
const QUERY_V2000: &str = "synthetic\n  test\n\n  4  3  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    1.0000    0.0000    0.0000 A   0  0  0  0  0  0  0  0  0  0  0  0\n    2.0000    0.0000    0.0000 Q   0  0  0  0  0  0  0  0  0  0  0  0\n    3.0000    0.0000    0.0000 L   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0  0  0  0\n  2  3  6  0  0  0  0\n  3  4  8  0  0  0  0\nM  ALS   4  2 F N   O   \nM  STY  2   1 SUP   2 DAT\nM  END\n";

#[test]
fn every_kind_of_import_note_comes_through_and_one_key_is_one_item() {
    let items = |v: &Value| -> Vec<(String, u64)> {
        (v["imported"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter())
        .map(|i| {
            (
                i["key"].as_str().unwrap().to_string(),
                i["n"].as_u64().unwrap(),
            )
        })
        .collect()
    };
    let k = |key: &str, n: u64| (format!("draw2.import.{key}"), n);
    // query atoms and bonds and S-groups: opened, and said
    let v = run(json!({"import": QUERY_V2000, "report": true, "out": "smiles"}));
    assert_eq!(
        items(&v),
        [k("queryAtoms", 3), k("queryBonds", 2), k("sgroups", 2)],
        "{v}"
    );
    // an SDF longer than the bound: the records past it are skipped, and said
    let record = "\n  t\n\n  1  0  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\nM  END\n$$$$\n";
    let sdf = record.repeat(mzdraw::io::MAX_RECORDS + 4);
    let v = run(json!({"import": sdf, "dry_run": true}));
    assert!(items(&v).contains(&k("skipped", 4)), "{:?}", items(&v));
    // the start text and the file together: the notes of both, the text first
    let pdf = mzdraw::replay::replay(&json!({"import": "CCO", "out": "pdf"}).to_string()).unwrap();
    let v = run(
        json!({"import": "C[C@H](F)Cl ".to_string() + &"n".repeat(90), "import_base64": pdf, "report": true, "out": "smiles"}),
    );
    assert_eq!(items(&v), [k("nameCut", 1)], "{v}");
    // one key from the text and from the file is one item with the sum; smilesLine keeps one item per line; 0 and the layout go
    use mzdraw::outcome::import_notes;
    assert_eq!(
        import_notes(vec![
            ("draw2.import.placeholder", 1),
            ("draw2.import.queryAtoms", 3),
            ("draw2.import.smilesLine", 2),
            ("draw2.import.sgroups", 0),
            ("draw2.import.queryAtoms", 2),
            ("draw2.import.smilesLine", 5),
        ]),
        [
            ("draw2.import.queryAtoms", 5),
            ("draw2.import.smilesLine", 2),
            ("draw2.import.smilesLine", 5)
        ]
    );
    // lines of a SMILES file that cannot be read: one item per line, n the line number
    let v = run(json!({"import": "CCO\nnot a smiles\nCC\n((\n", "dry_run": true}));
    let lines: Vec<u64> = items(&v)
        .iter()
        .filter(|x| x.0 == "draw2.import.smilesLine")
        .map(|x| x.1)
        .collect();
    assert_eq!(lines, [2, 4], "{v}");
}

fn note_items(line: &str) -> Vec<(String, u64)> {
    let v: Value = serde_json::from_str(line).unwrap();
    assert_eq!(v["format"], "draw-notes/1", "{line}");
    (v["imported"].as_array().into_iter().flatten())
        .map(|x| {
            (
                x["key"].as_str().unwrap().to_string(),
                x["n"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_cxsmiles_polymer_group_and_atom_labels_are_said_in_the_import_notes() {
    let tail = "*CC(*)C |$star_e;;;star_e;$,Sg:n:1,2,4::ht|";
    let v = run(json!({"import": tail, "dry_run": true}));
    assert_eq!(
        v["imported"],
        json!([{"key":"draw2.import.sgroups","n":1},{"key":"draw2.import.cxFields","n":1}])
    );
    // a tail of stereo groups alone, and a plain SMILES (its atom map is in the SMILES, not in a tail), say nothing
    for plain in ["CCO", "CC[C@H](F)Cl |&1:2|", "[CH3:1]C"] {
        let v = run(json!({"import": plain, "dry_run": true}));
        assert!(v.get("imported").is_none(), "{plain}: {v}");
    }
    // everything else of a tail is said: radicals (the chemistry changes), coordinates, `m:` (a positional variation, not a map)
    let v = run(json!({"import": "CC |^1:0,(0,0,;1,0,),m:1:0|", "dry_run": true}));
    assert_eq!(
        v["imported"],
        json!([{"key":"draw2.import.cxRadicals","n":1},{"key":"draw2.import.cxFields","n":2}])
    );
}

#[test]
fn the_plain_route_says_what_the_import_did_not_keep_as_one_json_line() {
    // no `report`: the data is the bare output and the notes are a line of their own, for stderr
    let r = replay_at(
        &json!({"import": "*CC(*)C |$star_e;;;star_e;$,Sg:n:1,2,4::ht|", "out": "smiles"})
            .to_string(),
        7,
    )
    .unwrap();
    assert_eq!(r.text, "[*]CC([*])C");
    assert!(!r.notes.contains('\n'), "one line");
    assert_eq!(
        note_items(&r.notes),
        [
            ("draw2.import.sgroups".to_string(), 1),
            ("draw2.import.cxFields".to_string(), 1)
        ]
    );
    assert_eq!(serde_json::from_str::<Value>(&r.notes).unwrap()["id"], 7);
    // the `id` of the request wins over the index
    let r = replay_at(
        &json!({"id": "a", "import": "CC |Sg:n:0,1::ht|", "out": "smiles"}).to_string(),
        7,
    )
    .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&r.notes).unwrap()["id"], "a");
    // a clean run is silent
    assert!(
        replay_at(&json!({"import": "CCO", "out": "smiles"}).to_string(), 0)
            .unwrap()
            .notes
            .is_empty()
    );
    // the report route has its notes in the document, so no second line
    let r = replay_at(
        &json!({"import": "CC |Sg:n:0,1::ht|", "report": true}).to_string(),
        0,
    )
    .unwrap();
    assert!(r.notes.is_empty());
}

fn molfile_atoms(symbols: &[&str]) -> String {
    let mut s = format!(
        "$MOL\n\n  test\n\n{:>3}  0  0  0  0  0  0  0  0  0999 V2000\n",
        symbols.len()
    );
    for (i, sym) in symbols.iter().enumerate() {
        s += &format!(
            "{:>10.4}{:>10.4}{:>10.4} {sym:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n",
            i as f64, 0.0, 0.0
        );
    }
    s + "M  END\n"
}

#[test]
fn every_query_file_of_the_plain_route_is_said_on_the_notes_line() {
    // a V2000 file with query atoms, query bonds and an SRU group
    let mol = "q\n\n  test\n  5  4  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    1.0000    0.0000    0.0000 A   0  0  0  0  0  0  0  0  0  0  0  0\n    2.0000    0.0000    0.0000 Q   0  0  0  0  0  0  0  0  0  0  0  0\n    3.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    4.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  5  0\n  2  3  1  0\n  3  4  8  0\n  4  5  1  0\nM  STY  1   1 SRU\nM  END\n";
    let r = replay_at(&json!({"import": mol, "out": "smiles"}).to_string(), 0).unwrap();
    assert_eq!(
        note_items(&r.notes),
        [
            ("draw2.import.queryAtoms".to_string(), 2),
            ("draw2.import.queryBonds".to_string(), 2),
            ("draw2.import.sgroups".to_string(), 1)
        ]
    );
    // V3000: an atom list and a multiple group
    let v3 = "v3\n\n  test\n  0  0  0     0  0            999 V3000\nM  V30 BEGIN CTAB\nM  V30 COUNTS 3 2 1 0 0\nM  V30 BEGIN ATOM\nM  V30 1 C 0 0 0 0\nM  V30 2 [C,N] 1 0 0 0\nM  V30 3 C 2 0 0 0\nM  V30 END ATOM\nM  V30 BEGIN BOND\nM  V30 1 1 1 2\nM  V30 2 1 2 3\nM  V30 END BOND\nM  V30 BEGIN SGROUP\nM  V30 1 MUL 1 ATOMS=(1 2) XBONDS=(2 1 2) MULT=3\nM  V30 END SGROUP\nM  V30 END CTAB\nM  END\n";
    let r = replay_at(&json!({"import": v3, "out": "smiles"}).to_string(), 0).unwrap();
    assert_eq!(
        note_items(&r.notes),
        [
            ("draw2.import.queryAtoms".to_string(), 1),
            ("draw2.import.sgroups".to_string(), 1)
        ]
    );
    // KET: a monomer and an S-group
    let ket = json!({"root":{"nodes":[{"$ref":"mol0"},{"$ref":"monomer0"}]},
        "mol0":{"type":"molecule","atoms":[{"label":"C","location":[0,0,0]},{"label":"C","location":[1,0,0]}],"bonds":[{"type":1,"atoms":[0,1]}],
                "sgroups":[{"type":"SRU","atoms":[0,1],"connectivity":"ht","subscript":"n"}]},
        "monomer0":{"type":"monomer","id":"1","alias":"A","templateId":"A"}});
    let r = replay_at(
        &json!({"import": ket.to_string(), "out": "smiles"}).to_string(),
        0,
    )
    .unwrap();
    let keys: Vec<String> = note_items(&r.notes).into_iter().map(|x| x.0).collect();
    assert_eq!(keys, ["draw2.import.sgroups", "draw2.import.other"]);
    // CDXML: an element list and brackets
    let cdxml = "<?xml version=\"1.0\"?><CDXML><page><fragment><n id=\"1\" p=\"0 0\" Element=\"6\"/><n id=\"2\" p=\"30 0\" NodeType=\"ElementList\" ElementList=\"6 7\"/><n id=\"3\" p=\"60 0\" Element=\"6\"/><b id=\"4\" B=\"1\" E=\"2\"/><b id=\"5\" B=\"2\" E=\"3\"/><bracketedgroup id=\"9\" BracketUsage=\"SRU\" RepeatCount=\"n\"><bracketattachment id=\"10\"/></bracketedgroup><graphic id=\"11\" GraphicType=\"Bracket\" BracketType=\"SquareBrackets\" BoundingBox=\"0 0 10 10\"/></fragment></page></CDXML>";
    let r = replay_at(&json!({"import": cdxml, "out": "smiles"}).to_string(), 0).unwrap();
    let keys: Vec<String> = note_items(&r.notes).into_iter().map(|x| x.0).collect();
    assert_eq!(keys, ["draw2.import.queryAtoms", "draw2.import.other"]);
}

#[test]
fn an_rxn_agent_block_is_an_agent_above_the_arrow_not_a_reactant() {
    let rxn = format!(
        "$RXN\n\n  test\n\n  1  1  1\n{}{}{}",
        molfile_atoms(&["C"]),
        molfile_atoms(&["N"]),
        molfile_atoms(&["O"])
    );
    let d = run(json!({"import": rxn, "report": true, "out": "mzdraw"}));
    let doc: Value = serde_json::from_str(d["out"].as_str().unwrap()).unwrap();
    let arrow = doc["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["t"] == "arrow")
        .unwrap();
    let (x1, x2) = (arrow["x"].as_f64().unwrap(), arrow["x2"].as_f64().unwrap());
    let at = |el: &str| {
        doc["atoms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["el"] == el)
            .unwrap()
            .clone()
    };
    // reactant before the tail, product past the head, the agent between them and off the arrow's line
    assert!(at("C")["x"].as_f64().unwrap() < x1);
    assert!(at("N")["x"].as_f64().unwrap() > x2);
    let o = at("O");
    assert!(o["x"].as_f64().unwrap() > x1 && o["x"].as_f64().unwrap() < x2);
    assert!(o["y"].as_f64().unwrap() != arrow["y"].as_f64().unwrap());
    // and an RXN file written back gives the third count again: the agent kept its role
    let back = run(json!({"import": rxn, "report": true, "out": "rxn"}));
    let text = back["out"].as_str().unwrap();
    assert!(
        text.lines().nth(4).unwrap().starts_with("  1  1  1"),
        "{text}"
    );
}
