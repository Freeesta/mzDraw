//! The refusal of an import above the atom cap as the page gets it: a paste of one atom more than `MAX_ATOMS` is in `state().error`
//! with its two numbers in `state().errorParams`, and the text of the page, filled from them, says them. Synthetic text only.

use mzdraw::io::{IMPORT_SIZE, MAX_ATOMS};
use mzdraw_wasm::{paste, state};
use serde_json::{json, Value};

/// The text of the page for a key, filled the way `i18n.js` fills `{name}` from the params.
fn page_text(key: &str, params: &Value) -> String {
    let lang = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/lang/mzdraw.js"
    ))
    .unwrap();
    let line = lang
        .lines()
        .find(|l| l.contains(&format!("\"{key}\":")))
        .unwrap();
    let mut text = line
        .split_once("\": \"")
        .map(|(_, t)| t.trim_end_matches(',').trim_end_matches('"').to_string())
        .unwrap();
    for (name, value) in params.as_object().unwrap() {
        text = text.replace(&format!("{{{name}}}"), &value.to_string());
    }
    text
}

#[test]
fn a_paste_above_the_cap_gives_the_page_its_error_params_and_its_text() {
    // nothing refused: no params
    let st: Value = serde_json::from_str(&state()).unwrap();
    assert_eq!(st["error"], "");
    assert_eq!(st["errorParams"], json!({}));
    // one atom too many
    paste(&"C".repeat(MAX_ATOMS + 1));
    let st: Value = serde_json::from_str(&state()).unwrap();
    assert_eq!(st["error"], IMPORT_SIZE);
    assert_eq!(
        st["errorParams"],
        json!({"max": MAX_ATOMS, "atoms": MAX_ATOMS + 1})
    );
    // the text the page shows says both numbers and no other
    let text = page_text(IMPORT_SIZE, &st["errorParams"]);
    assert_eq!(
        text,
        format!(
            "This text holds {} atoms, more than the {} that one import reads: nothing was drawn.",
            MAX_ATOMS + 1,
            MAX_ATOMS
        )
    );
    // another refusal after it has none of them
    paste("C(C");
    let st: Value = serde_json::from_str(&state()).unwrap();
    // a refusal that is another one, not none
    assert!(st["error"].as_str().is_some_and(|e| !e.is_empty()), "{st}");
    assert_ne!(st["error"], IMPORT_SIZE);
    assert_eq!(st["errorParams"], json!({}));
}
