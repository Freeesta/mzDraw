//! The numbers of the page that are choices live in Rust (`page`): the zoom factors, the view commands, the delays; the scripts of
//! the page hold none of them.

use mzdraw::page::{page_json, AUTOSAVE_MS, SETTINGS_MS, VIEW_COMMANDS, WHEEL, ZOOM_IN, ZOOM_OUT};
use mzdraw::Editor;

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn drawn() -> Editor {
    let mut e = Editor::default();
    e.import("CCO").unwrap();
    e.fit(800.0, 600.0);
    e
}

#[test]
fn the_numbers_are_those_the_page_had() {
    assert_eq!((ZOOM_IN, ZOOM_OUT, WHEEL), (1.25, 0.8, 1.1));
    assert_eq!((AUTOSAVE_MS, SETTINGS_MS), (1000, 500));
    let v: serde_json::Value = serde_json::from_str(&page_json()).unwrap();
    assert_eq!(v["format"], "page/1");
    assert_eq!(v["zoom"]["in"], 1.25);
    assert_eq!(v["autosave_ms"], 1000);
    assert_eq!(v["settings_ms"], 500);
    assert_eq!(v["view_commands"], serde_json::json!(VIEW_COMMANDS));
}

#[test]
fn a_view_command_is_the_zoom_about_the_centre_of_the_canvas_and_changes_no_drawing() {
    for (name, factor) in [("zoom-in", ZOOM_IN), ("zoom-out", ZOOM_OUT)] {
        let (mut a, mut b) = (drawn(), drawn());
        let before = a.save("mzdraw").unwrap();
        assert!(a.view_command(name).is_some());
        b.zoom(400.0, 300.0, factor);
        assert_eq!(a.view, b.view, "{name}");
        assert_eq!(a.save("mzdraw").unwrap(), before, "{name}: the drawing");
    }
    // fit is the fit to the canvas as it is known
    let (mut a, mut b) = (drawn(), drawn());
    a.zoom(10.0, 10.0, 3.0);
    b.zoom(10.0, 10.0, 3.0);
    assert!(a.view_command("fit").is_some());
    b.fit(800.0, 600.0);
    assert_eq!(a.view, b.view);
    assert_eq!(a.fit_canvas(), b.fit(800.0, 600.0));
    assert_eq!(a.view, b.view);
    // a name that is no view command is none, and changes nothing
    let mut c = drawn();
    let view = c.view;
    for other in ["undo", "clear", "zoom", "", "fit "] {
        assert_eq!(c.view_command(other), None, "{other:?}");
    }
    assert_eq!(c.view, view);
}

#[test]
fn the_wheel_zooms_in_when_pushed_away_and_out_otherwise_about_the_pointer() {
    let (mut a, mut b) = (drawn(), drawn());
    a.wheel(120.0, 80.0, -100.0);
    b.zoom(120.0, 80.0, WHEEL);
    assert_eq!(a.view, b.view);
    a.wheel(120.0, 80.0, 100.0);
    b.zoom(120.0, 80.0, 1.0 / WHEEL);
    assert_eq!(a.view, b.view);
    // a delta of nothing zooms out, as the page did; a point that is no number changes nothing
    let (mut a, mut b) = (drawn(), drawn());
    a.wheel(1.0, 1.0, 0.0);
    b.zoom(1.0, 1.0, 1.0 / WHEEL);
    assert_eq!(a.view, b.view);
    let view = a.view;
    assert_eq!(a.wheel(f64::NAN, 1.0, -1.0), 0);
    assert_eq!(a.view, view);
}

#[test]
fn the_page_holds_none_of_the_numbers() {
    let page = std::fs::read_to_string(root().join("web/mzdraw.js")).unwrap();
    let ctx = std::fs::read_to_string(root().join("web/context.js")).unwrap();
    for gone in [
        "1.25", "0.8)", "1.1", ", 1000)", "}, 500)", "ed.fit(", "ed.zoom(",
    ] {
        assert!(!page.contains(gone), "web/mzdraw.js still holds {gone}");
    }
    assert!(!ctx.contains("ed.fit("), "web/context.js fits by itself");
    for asked in [
        "ed.view_command(",
        "ed.wheel(",
        "autosave_ms",
        "settings_ms",
        "info.flags",
    ] {
        assert!(page.contains(asked), "web/mzdraw.js does not ask {asked}");
    }
}
