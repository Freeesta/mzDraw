//! The exit codes of the CLI route and the diagnostics of a refusal (`mzdraw::refusal`): one table, invalid request and refusal and
//! failed `expect` told apart, the culprit named, the line one JSON object.

use mzdraw::refusal::{EXIT_CODES, EXIT_EXPECT, EXIT_INVALID, EXIT_REFUSED};
use mzdraw::replay::replay_at;
use serde_json::{json, Value};

fn refused(request: Value) -> (i32, Value) {
    let e = replay_at(&request.to_string(), 0).unwrap_err();
    (e.exit_code(), serde_json::from_str(&e.to_json()).unwrap())
}

#[test]
fn the_table_has_one_row_per_code_and_the_old_codes_stay() {
    let codes: Vec<i32> = EXIT_CODES.iter().map(|c| c.0).collect();
    assert_eq!(codes, [0, 1, 2, 3, 4, 5]);
    // 1 refused, 2 stdin unreadable, 3 pathway-check: used before the table, kept
    assert_eq!((EXIT_REFUSED, EXIT_INVALID, EXIT_EXPECT), (1, 4, 5));
    assert!(EXIT_CODES
        .iter()
        .all(|c| !c.1.is_empty() && !c.2.is_empty()));
}

#[test]
fn bad_json_an_unknown_field_and_an_unknown_op_are_an_invalid_request_that_names_its_culprit() {
    let e = replay_at("{\"log\":", 0).unwrap_err();
    assert_eq!((e.key, e.exit_code()), ("error.draw2.request", 4));
    assert!(e.to_json().contains("\"stage\":\"json\""));
    let (code, v) = refused(json!({"bogus": 1}));
    assert_eq!(
        (code, v["error_key"].as_str()),
        (4, Some("error.draw2.requestField"))
    );
    assert_eq!(v["params"]["field"], "bogus");
    let (code, v) = refused(json!({"log": [{"op": "nope"}]}));
    assert_eq!(code, 4);
    assert_eq!(
        v["params"],
        json!({"id": 0, "stage": "log", "index": 0, "op": "nope"})
    );
    // the field of an operation: a key it does not take, a missing one, a wrong type
    let field = |op: Value| refused(json!({"log": [op]})).1["params"]["field"].clone();
    assert_eq!(
        field(json!({"op": "atom.add", "el": "C", "x": 0, "y": 0, "zz": 1})),
        "zz"
    );
    assert_eq!(field(json!({"op": "atom.add", "x": 0, "y": 0})), "el");
    assert_eq!(
        field(json!({"op": "atom.add", "el": "C", "x": "a", "y": 0})),
        "x"
    );
    // the list forms of `atom.set` and `bond.set`: a malformed list is the field named, not a missing `id` (a list stands in
    // for it); with no target at all the `id` is what is missing
    assert_eq!(
        field(json!({"op": "atom.set", "ids": [1, "2"], "el": "N"})),
        "ids"
    );
    assert_eq!(field(json!({"op": "atom.set", "ids": 3, "el": "N"})), "ids");
    assert_eq!(
        field(json!({"op": "bond.set", "bonds": [1, 2], "o": 2})),
        "bonds"
    );
    assert_eq!(
        field(json!({"op": "bond.set", "bonds": [[1, 2, 3]], "o": 2})),
        "bonds"
    );
    assert_eq!(
        field(json!({"op": "bond.set", "ids": [4], "bonds": [[1, "x"]], "o": 2})),
        "bonds"
    );
    assert_eq!(field(json!({"op": "atom.set", "el": "N"})), "id");
    assert_eq!(field(json!({"op": "bond.set", "o": 2})), "id");
    // rows that have a field `bonds` of their own and no `id` (`remove`, `colour`) name their own field, never an `id`
    assert_eq!(field(json!({"op": "remove", "atoms": "x"})), "atoms");
    assert_eq!(field(json!({"op": "remove", "bonds": [1, "x"]})), "bonds");
    assert_eq!(field(json!({"op": "colour", "col": 5})), "col");
    assert_eq!(
        field(json!({"op": "colour", "atoms": [1], "bonds": 3, "col": "#f00"})),
        "bonds"
    );
    // a null list is an absent field, as every null field is: the operation then has no target
    assert_eq!(
        field(json!({"op": "atom.set", "ids": null, "el": "N"})),
        "id"
    );
    // the class and the code are in the line
    assert_eq!(
        (v["class"].as_str(), v["exit"].as_i64()),
        (Some("invalid_request"), Some(4))
    );
}

#[test]
fn a_refused_operation_or_command_is_a_refusal_with_its_place() {
    let (code, v) = refused(json!({"import": "CC", "log": [{"op": "remove", "atoms": [99]}]}));
    assert_eq!(code, 1);
    assert_eq!(
        v["params"],
        json!({"id": 99, "stage": "log", "index": 0, "op": "remove"})
    );
    assert_eq!(v["class"], "refused");
    let (code, v) = refused(
        json!({"import": "CC", "commands": [{"command": "lonepairs", "args": {"atoms": [99]}}]}),
    );
    assert_eq!(code, 1);
    assert_eq!(v["params"]["command"], "lonepairs");
    // an unknown command is the request's fault
    let (code, v) = refused(json!({"commands": ["nope"]}));
    assert_eq!((code, v["params"]["command"].as_str()), (4, Some("nope")));
    // an `out` nobody knows
    let (code, v) = refused(json!({"import": "CC", "out": "nope"}));
    assert_eq!((code, v["params"]["field"].as_str()), (4, Some("out")));
}

#[test]
fn a_failed_expect_is_exit_5_and_a_failed_log_is_exit_1() {
    let reply = |r: Value| replay_at(&r.to_string(), 0).unwrap();
    // the log ran; the check is false
    let r = reply(json!({"import": "CC", "expect": [{"pieces": 5}]}));
    assert!(!r.ok && r.expect_failed, "{}", r.text);
    assert_eq!(r.exit_code(), 5);
    // the log failed: a verdict, exit 1, and the checks are not run
    let r = reply(
        json!({"import": "CC", "log": [{"op": "remove", "atoms": [99]}], "expect": [{"pieces": 5}]}),
    );
    assert!(!r.ok && !r.expect_failed);
    assert_eq!(r.exit_code(), 1);
    // a good run is 0
    let r = reply(json!({"import": "CC", "expect": [{"pieces": 1}]}));
    assert!(r.ok);
    assert_eq!(r.exit_code(), 0);
}
