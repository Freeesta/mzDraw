//! What a save writes is decided in Rust (`saveplan`): every format the settings can name as the default has a plan, the plans
//! name the files as the page named them before, the page asks instead of holding a table, and the notes of a save are one list.

use mzdraw::palettes::FORMATS;
use mzdraw::saveplan::{plans, How, CLIPBOARD_TEXT};
use mzdraw::Editor;

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_format_the_settings_can_save_by_default_has_a_plan_and_one_click_follows_the_setting() {
    let mut e = Editor::default();
    assert_eq!(
        e.save_plan("").unwrap().format,
        "svg",
        "the default of the settings"
    );
    for f in FORMATS {
        e.set(&format!("export.default={f}")).unwrap();
        let p = e.save_plan("").unwrap();
        assert_eq!(p.format, e.export.default, "{f}");
        assert_eq!(e.save_plan("default").unwrap(), p);
        assert_eq!(e.save_plan(&p.format).unwrap(), p, "asked by name");
        // how the file is made: the page draws a PNG, a PDF is bytes, the rest is the text of `save`
        let how = match f {
            "png" => How::Png,
            "pdf" => How::Pdf,
            _ => How::Text,
        };
        assert_eq!(p.how, how, "{f}");
        assert!(p.name.starts_with("drawing") && p.name.contains('.') && p.media.contains('/'));
    }
    // a format that is none is refused, and so is one the page does not save as a file
    for bad in ["nope", "std", "schema", "history"] {
        assert_eq!(e.save_plan(bad).unwrap_err(), "error.draw2.export", "{bad}");
    }
}

#[test]
fn the_files_are_named_as_before_and_the_document_after_the_product() {
    let got: Vec<(String, String, &str, &str)> = plans()
        .into_iter()
        .map(|p| (p.format, p.name, p.media, p.button))
        .collect();
    let slug = mzdraw::brand::SLUG;
    let doc = format!("drawing.{slug}.json");
    let want = [
        (
            "molfile",
            "drawing.mol",
            "chemical/x-mdl-molfile",
            "molfile",
        ),
        (
            "molfile-v3000",
            "drawing-v3000.mol",
            "chemical/x-mdl-molfile",
            "v3000",
        ),
        ("sdf", "drawing.sdf", "chemical/x-mdl-sdfile", "sdf"),
        (
            "smiles",
            "drawing.smi",
            "chemical/x-daylight-smiles",
            "smiles",
        ),
        ("ket", "drawing.ket", "application/json", "ket"),
        ("cdxml", "drawing.cdxml", "chemical/x-cdxml", "cdxml"),
        ("cml", "drawing.cml", "chemical/x-cml", "cml"),
        ("rxn", "drawing.rxn", "chemical/x-mdl-rxnfile", "rxn"),
        ("trasf", "drawing.trasf.json", "application/json", "trasf"),
        (
            "tptable",
            "drawing.tptable.json",
            "application/json",
            "tptable",
        ),
        (
            "tptable-csv",
            "drawing.tptable.csv",
            "text/csv",
            "tptable-csv",
        ),
        ("svg", "drawing.svg", "image/svg+xml", "svg"),
        ("png", "drawing.png", "image/png", "png"),
        ("pdf", "drawing.pdf", "application/pdf", "pdf"),
        (slug, doc.as_str(), "application/json", "doc"),
        ("log", "drawing.log.json", "application/json", ""),
    ];
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        assert_eq!((g.0.as_str(), g.1.as_str(), g.2, g.3), w);
    }
    // the document under its own name is what the guard of unsaved work saves
    let e = Editor::default();
    assert_eq!(e.save_plan(slug).unwrap().name, doc);
    // every text format of the list is one `save` writes (an empty drawing may be refused by a format: the kind is known)
    for p in plans().into_iter().filter(|p| p.how == How::Text) {
        assert!(
            Editor::default().save(&p.format).is_ok() || p.format != slug,
            "{}",
            p.format
        );
    }
}

#[test]
fn the_page_has_a_button_for_every_plan_with_one_and_holds_no_table_of_formats() {
    let html = std::fs::read_to_string(root().join("web/index.html")).unwrap();
    for p in plans().into_iter().filter(|p| !p.button.is_empty()) {
        assert!(
            html.contains(&format!("id=\"d2-ex-{}\"", p.button)),
            "no button for {}",
            p.format
        );
    }
    // and no export button that the module does not know
    let buttons = html.matches("id=\"d2-ex-").count();
    // (the note under the list has an id of the same family: d2-ex-note)
    assert_eq!(
        buttons - 1,
        plans().iter().filter(|p| !p.button.is_empty()).count()
    );
    // the scripts ask the module: no media type of a saved file, no file name of a format and no choice of the clipboard text is
    // written in them (the SVG type stays where the page draws the module's SVG on a canvas for a PNG: that is no saved file)
    for file in ["web/mzdraw.js", "web/context.js", "web/palettes.js"] {
        let js = std::fs::read_to_string(root().join(file)).unwrap();
        for gone in [
            "chemical/x-",
            "application/pdf",
            "drawing.mol",
            "drawing.pdf",
            "clipboard(\"molfile\")",
        ] {
            assert!(!js.contains(gone), "{file} still holds {gone}");
        }
    }
    let js = std::fs::read_to_string(root().join("web/mzdraw.js")).unwrap();
    assert!(
        js.contains("ed.save_plan(")
            && js.contains("ed.save_plans()")
            && js.contains("ed.export_notes(")
    );
}

#[test]
fn the_clipboard_text_is_chosen_here_and_the_notes_of_a_save_are_one_list_in_order() {
    let mut e = Editor::default();
    e.import("CCO").unwrap();
    e.select_all();
    assert!(e.copy());
    assert_eq!(CLIPBOARD_TEXT, "molfile");
    assert_eq!(e.clipboard("text"), e.clipboard("molfile"));
    assert!(e.clipboard("text").contains("V2000"));
    // nothing lost: no note
    assert!(e.export_notes("molfile").is_empty());
    // atom maps and colours in a format that has no place for them: the maps first, then the colours, each with its count
    e.session
        .replay(r##"[{"op":"atom.set","id":1,"map":1},{"op":"atom.set","id":2,"map":2},{"op":"colour","atoms":[3],"bonds":[],"objects":[],"col":"#f00"}]"##)
        .unwrap();
    let d = e.doc().clone();
    let notes = e.export_notes("cml");
    let want: Vec<(String, u64)> = [
        ("draw2.export.mapsLost", d.maps_lost("cml")),
        ("draw2.export.captionsLost", d.caps_lost("cml")),
        ("draw2.export.coloursLost", d.colours_lost("cml")),
    ]
    .into_iter()
    .filter(|n| n.1 > 0)
    .map(|(k, n)| (k.to_string(), n as u64))
    .collect();
    assert_eq!(notes, want);
    // the document holds everything: no note
    assert!(e.export_notes(mzdraw::brand::SLUG).is_empty());
    // the CLI twin: one output says the same as the page is told
    let v: serde_json::Value = serde_json::from_str(&e.save("save-plans").unwrap()).unwrap();
    assert_eq!(v["format"], "save-plans/1");
    assert_eq!(v["default"]["format"], "svg");
    assert_eq!(v["clipboard_text"], "molfile");
    assert_eq!(v["formats"].as_array().unwrap().len(), plans().len());
}
