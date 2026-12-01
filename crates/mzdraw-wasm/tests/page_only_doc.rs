//! Every call of the bridge is named in `docs/built/page-only.md`, with the route a request has to it (or why it has none): a new
//! `#[wasm_bindgen]` function fails here until it is classified.

#[test]
fn every_call_of_the_bridge_is_classified() {
    let lib = include_str!("../src/lib.rs");
    let doc = include_str!("../../../docs/built/page-only.md");
    let lines: Vec<&str> = lib.lines().collect();
    let mut calls = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let Some(rest) = l.trim_start().strip_prefix("pub fn ") else {
            continue;
        };
        // a function under `#[wasm_bindgen]` (the attribute is within the few lines above, past its doc comment)
        if lines[i.saturating_sub(40)..i]
            .iter()
            .rev()
            .take_while(|p| p.trim_start().starts_with("///") || p.trim_start().starts_with("#["))
            .any(|p| p.contains("#[wasm_bindgen"))
        {
            calls.push(rest.split('(').next().unwrap().to_string());
        }
    }
    assert!(
        calls.len() >= 80,
        "{} calls found: the scan is broken",
        calls.len()
    );
    for name in &calls {
        assert!(
            doc.contains(&format!("`{name}`")),
            "`{name}` is not in docs/built/page-only.md"
        );
    }
}
