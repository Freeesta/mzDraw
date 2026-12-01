//! The lines under the structures of a pathway with the real engine (`sel` of mzLab through the glue): the captions the engine fills
//! are never larger than the room the layout keeps for them (`values::captions_room`, tp-scheme-captions), the layout is the same
//! with and without the engine, and the golden requests of `tests/data/log/pathway-captions.json` (section `values`: through the glue
//! door, or the plain replay with `"plain": true`). Synthetic structures only.

use mzdraw::Editor;
use mzdraw_wasm::glue;
use serde_json::{json, Value};

const MODEL: &str = include_str!("../../../tests/data/pathway-draw/oxidation.json");

fn request(sets: &[&str], out: &str) -> String {
    let model: Value = serde_json::from_str(MODEL).unwrap();
    json!({"commands": [{"command": "pathway:build", "args": {"model": model}}, {"command": "pathway:tree"}],
        "set": sets, "out": out})
    .to_string()
}

#[test]
fn the_layout_is_the_same_bytes_with_and_without_the_engine() {
    for sets in [
        &["display.values=mz"][..],
        &["display.values=mass"][..],
        &["pathway.dir=down", "display.values=mz"][..],
    ] {
        let with = glue::replay(&request(sets, "mzdraw")).unwrap();
        let without = mzdraw::replay::replay(&request(sets, "mzdraw")).unwrap();
        assert_eq!(with, without, "{sets:?}");
    }
}

#[test]
fn the_captions_of_the_engine_fit_the_room_kept_for_them() {
    for adducts in ["[M+H]+,[M-H]-", "[M+H]+,[M+Na]+,[M+K]+,[M-H]-"] {
        let mut e = Editor::default();
        e.set("display.values=mz").unwrap();
        e.set(&format!("display.adducts={adducts}")).unwrap();
        e.measurer = Some(glue::measure);
        let model: Value = serde_json::from_str(MODEL).unwrap();
        e.run_command("pathway:build", &json!({"model": model}))
            .unwrap();
        e.refresh_values();
        let shown = mzdraw::values::captions_titled(
            e.doc(),
            e.style.values,
            &e.style.adducts,
            e.measured_entries(),
            mzdraw::values::Legend::of(&e.style),
        );
        let room = mzdraw::values::captions_room(
            e.doc(),
            e.style.values,
            &e.style.adducts,
            mzdraw::values::Legend::of(&e.style),
        );
        assert_eq!(shown.len(), 4);
        let n = adducts.split(',').count();
        for (s, r) in shown.iter().zip(&room) {
            assert_eq!(s.anchor, r.anchor);
            // the engine gave every m/z: as many lines as the room has, none wider
            assert_eq!((s.lines.len(), r.lines.len()), (n, n), "{s:?}");
            assert!(s.lines.iter().any(|l| l.contains('.')), "{s:?}");
            for (a, b) in s.lines.iter().zip(&r.lines) {
                assert!(
                    mzdraw::scene::width(a, 1.0) <= mzdraw::scene::width(b, 1.0) + 1e-9,
                    "{a} is wider than its room {b}"
                );
            }
        }
    }
}

#[test]
fn the_check_with_the_engine_counts_no_line_on_anything() {
    for sets in [
        &["display.values=mz"][..],
        &["pathway.dir=down", "display.values=mz"][..],
    ] {
        let c: Value =
            serde_json::from_str(&glue::replay(&request(sets, "pathway-check")).unwrap()).unwrap();
        assert_eq!(c["engine"], true);
        assert_eq!(c["counts"]["under_box_overlaps"], 0, "{sets:?}: {c}");
        assert_eq!(c["counts"]["arrow_box_crossings"], 0, "{sets:?}");
    }
}

#[test]
fn the_goldens_are_what_the_glue_door_writes() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/log/pathway-captions.json");
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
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
    // the pictures carry the numbers of the engine, the checks say the engine was there, the plain one that it was not
    let out = |i: usize| cases[i]["out"].as_str().unwrap().to_string();
    assert!(out(0).contains("[M+H]+ 93.0699") && out(1).contains("[M-H]- 121.0295"));
    let check = |i: usize| serde_json::from_str::<Value>(&out(i)).unwrap();
    assert_eq!(
        (check(2)["engine"].clone(), check(5)["engine"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(
        check(2)["counts"]["under_box_overlaps"],
        check(5)["counts"]["under_box_overlaps"]
    );
    assert!(check(4)["counts"]["under_box_overlaps"].as_u64().unwrap() > 0);
    if bless {
        std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap() + "\n").unwrap();
    }
}
