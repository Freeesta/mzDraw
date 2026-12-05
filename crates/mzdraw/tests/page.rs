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
    // a point that is no number changes nothing
    let view = a.view;
    assert_eq!(a.wheel(f64::NAN, 1.0, -1.0), 0);
    assert_eq!(a.view, view);
}

#[test]
fn a_wheel_event_with_no_vertical_movement_changes_nothing() {
    // a sideways swipe on a trackpad arrives with a vertical delta of 0: before this rule it zoomed out, one step per event
    let mut a = drawn();
    let view = a.view;
    for mode in [0, 1, 2] {
        assert_eq!(a.wheel_event(120.0, 80.0, 0.0, mode), 0);
        assert_eq!(a.wheel_event(120.0, 80.0, -0.0, mode), 0);
        assert_eq!(a.wheel_event(120.0, 80.0, f64::NAN, mode), 0);
    }
    assert_eq!(a.wheel(120.0, 80.0, 0.0), 0);
    assert_eq!(a.view, view);
}

#[test]
fn a_scroll_sideways_moves_the_view_sideways_and_never_zooms() {
    use mzdraw::page::WHEEL_NOTCH;
    let (mut a, mut b) = (drawn(), drawn());
    // two fingers to the left on a trackpad (a side above 0): what is further right comes into view, the drawing goes left
    assert_ne!(a.wheel_scroll(120.0, 80.0, 0.0, 30.0, 0), 0);
    b.pan(-30.0, 0.0);
    assert_eq!(a.view, b.view);
    assert_eq!(a.view.scale, drawn().view.scale, "no zoom");
    // and back, wherever the pointer is; many small events add up to their distance
    for _ in 0..6 {
        a.wheel_scroll(5.0, 300.0, -0.0, -5.0, 0);
    }
    assert_eq!(a.view, drawn().view);
    // the unit rule of the zoom: a notch in lines (3) or in pages (1) is the pixels of a notch in pixels
    for (mode, notch) in [(1, 3.0), (2, 1.0)] {
        let (mut a, mut b) = (drawn(), drawn());
        a.wheel_scroll(120.0, 80.0, 0.0, notch, mode);
        b.pan(-WHEEL_NOTCH[0], 0.0);
        assert_eq!(a.view, b.view, "mode {mode}");
    }
    // an event that goes both ways is the zoom of its part up and down, exactly: the view does not slide while it zooms
    let (mut a, mut b) = (drawn(), drawn());
    a.wheel_scroll(120.0, 80.0, -5.0, 40.0, 0);
    b.wheel_event(120.0, 80.0, -5.0, 0);
    assert_eq!(a.view, b.view);
    // nothing, or a number that is none, changes nothing; the drawing is never touched
    let view = a.view;
    assert_eq!(a.wheel_scroll(1.0, 1.0, 0.0, 0.0, 0), 0);
    assert_eq!(a.wheel_scroll(1.0, 1.0, 0.0, f64::NAN, 0), 0);
    assert_eq!(a.wheel_scroll(1.0, 1.0, 0.0, f64::INFINITY, 1), 0);
    assert_eq!(a.wheel_scroll(1.0, 1.0, f64::NAN, 30.0, 0), 0);
    assert_eq!(a.wheel_scroll(f64::NAN, 1.0, 0.0, 30.0, 0), 0);
    assert_eq!(a.wheel_side(0.0, 2), 0);
    assert_eq!(a.view, view);
    assert_eq!(a.doc().to_json(), drawn().doc().to_json());
}

#[test]
fn the_small_events_of_a_trackpad_add_up_to_the_notches_of_a_wheel() {
    let close = |a: &Editor, b: &Editor| {
        let (v, w) = (a.view, b.view);
        (v.scale / w.scale - 1.0).abs() < 1e-9
            && (v.ox - w.ox).abs() < 1e-6
            && (v.oy - w.oy).abs() < 1e-6
    };
    // one swipe of 300 pixels, as sixty events of 5: three notches, not sixty
    let (mut pad, mut wheel) = (drawn(), drawn());
    for _ in 0..60 {
        assert_ne!(pad.wheel(120.0, 80.0, -5.0), 0);
    }
    for _ in 0..3 {
        wheel.wheel(120.0, 80.0, -100.0);
    }
    assert!(
        close(&pad, &wheel),
        "sixty events of 5 pixels are three notches"
    );
    // and back: the same distance the other way is the first view again
    for _ in 0..40 {
        pad.wheel(120.0, 80.0, 7.5);
    }
    assert!(
        close(&pad, &drawn()),
        "the same distance back is the first view"
    );
    // an event of more than a notch is one notch (a wheel that reports 120 or 300 a notch zooms as before)
    for big in [-120.0, -300.0, -1e9, f64::NEG_INFINITY] {
        let (mut a, mut b) = (drawn(), drawn());
        a.wheel(120.0, 80.0, big);
        b.zoom(120.0, 80.0, WHEEL);
        assert_eq!(a.view, b.view, "{big}");
    }
}

#[test]
fn a_notch_is_three_lines_or_one_page() {
    // a browser that counts the wheel in lines sends 3 a notch, one that counts in pages sends 1
    for (delta, mode) in [(-3.0, 1), (-1.0, 2), (-100.0, 0), (-100.0, 7)] {
        let (mut a, mut b) = (drawn(), drawn());
        a.wheel_event(120.0, 80.0, delta, mode);
        b.zoom(120.0, 80.0, WHEEL);
        assert_eq!(a.view, b.view, "{delta} in mode {mode}");
        a.wheel_event(120.0, 80.0, -delta, mode);
        b.zoom(120.0, 80.0, 1.0 / WHEEL);
        assert_eq!(a.view, b.view, "{delta} in mode {mode}, back");
    }
    // one line of three is a third of a notch
    let (mut a, mut b) = (drawn(), drawn());
    for _ in 0..3 {
        a.wheel_event(120.0, 80.0, -1.0, 1);
        b.wheel(120.0, 80.0, -100.0 / 3.0);
    }
    assert_eq!(a.view, b.view);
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

#[test]
fn a_typed_entry_is_read_by_the_module() {
    use mzdraw::page::{typed_value, ARRANGE_FIELDS, LIMITS};
    // a line of text is taken as typed; anything else loses the blanks around it; blanks alone are nothing
    assert_eq!(
        typed_value("text", " two words "),
        Some(" two words ".into())
    );
    assert_eq!(typed_value("atom", " Cl "), Some("Cl".into()));
    assert_eq!(typed_value("rotate", "\t30 "), Some("30".into()));
    for kind in ["atom", "label", "text", "rotate", "scale"] {
        assert_eq!(typed_value(kind, ""), None, "{kind}");
        assert_eq!(typed_value(kind, " \t "), None, "{kind}");
    }
    // the limits the page had: 3 characters for an element, 200 for the other entries, the name of a data row as an SDF holds it
    let limit = |k: &str| LIMITS.iter().find(|(n, _)| *n == k).unwrap().1;
    assert_eq!(limit("atom"), 3);
    for k in ["label", "text", "rotate", "scale", "ann.identifier"] {
        assert_eq!(limit(k), 200, "{k}");
    }
    assert_eq!(limit("data.name"), 80);
    assert_eq!(limit("data.name"), mzdraw::doc::MAX_DATA.1);
    assert_eq!(ARRANGE_FIELDS, ["rotate", "scale"]);
    let v: serde_json::Value = serde_json::from_str(&page_json()).unwrap();
    assert_eq!(v["limits"]["atom"], 3);
    assert_eq!(v["limits"]["data.name"], 80);
    assert_eq!(v["global_keys"][0], "Backslash");
    // every symbol the module takes as an element fits the limit of its entry
    for el in ["C", "Cl", "Uue", "Og"] {
        assert!(el.chars().count() <= limit("atom"));
    }
}

#[test]
fn the_rows_of_data_are_made_ready_by_the_module() {
    use mzdraw::page::data_rows;
    let row = |k: &str, v: &str| (k.to_string(), v.to_string());
    assert_eq!(
        data_rows(vec![
            row("  name ", "a\r\nb\n\n"),
            row("", "dropped"),
            row("   ", "dropped too"),
            row("kept", "  spaces stay  "),
            row("empty value", ""),
        ]),
        vec![
            row("name", "a\nb"),
            row("kept", "  spaces stay  "),
            row("empty value", "")
        ]
    );
    assert!(data_rows(Vec::new()).is_empty());
    // the lines of a box lose their carriage returns and nothing else
    assert_eq!(
        mzdraw::page::typed_lines("ms2: a\r\nnmr: b \r\n"),
        "ms2: a\nnmr: b \n"
    );
    // what is made ready is what the editor then takes: one undo step, the data on the structure
    let mut e = Editor::default();
    e.import("CCO").unwrap();
    let anchor = e.doc().atoms[0].id;
    let before = e.save("mzdraw").unwrap();
    e.set_data(anchor, data_rows(vec![row(" id ", "7\n"), row("", "x")]));
    assert_eq!(e.doc().atoms[0].data(), [row("id", "7")]);
    e.undo();
    assert_eq!(e.save("mzdraw").unwrap(), before);
}

#[test]
fn the_colour_choices_start_with_the_automatic_colour() {
    let v: serde_json::Value = serde_json::from_str(&mzdraw::page::colour_choices_json()).unwrap();
    let rows = v.as_array().unwrap();
    assert_eq!(
        rows[0],
        serde_json::json!({"key": "auto", "name": "", "hex": ""})
    );
    assert_eq!(rows.len(), 1 + mzdraw::ink::PALETTE.len());
    for (r, (k, n, h)) in rows[1..].iter().zip(mzdraw::ink::PALETTE.iter()) {
        assert_eq!(
            (r["key"].as_str(), r["name"].as_str(), r["hex"].as_str()),
            (Some(*k), Some(*n), Some(*h))
        );
        assert!(!h.is_empty());
    }
}

#[test]
fn the_script_of_the_theme_knows_the_words_the_module_knows() {
    // web/theme.js runs before the module is loaded and cannot ask it: the words it accepts are the module's, checked here
    let js = std::fs::read_to_string(root().join("web/theme.js")).unwrap();
    let line = js
        .lines()
        .find(|l| l.trim_start().starts_with("if (v !=="))
        .expect("the line that checks the stored word");
    let mut words: Vec<&str> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|w| !w.is_empty())
        .collect();
    let mut known: Vec<&str> = mzdraw::prefs::THEMES.to_vec();
    words.sort_unstable();
    known.sort_unstable();
    assert_eq!(words, known, "web/theme.js and prefs::THEMES");
}

#[test]
fn the_page_holds_no_input_rule() {
    let page = std::fs::read_to_string(root().join("web/mzdraw.js")).unwrap();
    for gone in [
        "maxLength = 80",
        "maxLength = 200",
        "? 3 : 200",
        "key: \"auto\", hex: \"\"",
        "e.key !== \"\\\\\"",
        ".value.trim(), /**",
        "replace(/\\r/g",
        "kind === \"rotate\" || kind === \"scale\"",
        "kind === \"text\" ? input.value",
    ] {
        assert!(!page.contains(gone), "web/mzdraw.js still holds {gone}");
    }
    for asked in ["ed.typed(", "LIMITS[kind]", "ed.global_key("] {
        assert!(page.contains(asked), "web/mzdraw.js does not ask {asked}");
    }
}

#[test]
fn the_global_keys_are_a_view_of_the_shortcut_table() {
    use mzdraw::editor::{ALT, CTRL, SHIFT};
    use mzdraw::page::GLOBAL_COMMANDS;
    assert_eq!(GLOBAL_COMMANDS, ["palettes.hide"]);
    for id in GLOBAL_COMMANDS {
        assert!(
            mzdraw::shortcuts::command(id).is_some(),
            "{id} is a command of the table"
        );
    }
    let mut e = Editor::default();
    let keys = |e: &Editor| -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&e.page_json()).unwrap();
        (v["global_keys"].as_array().unwrap().iter())
            .map(|k| k.as_str().unwrap().to_string())
            .collect()
    };
    // without a key map: the backslash, with or without Shift (a layout that shifts the sign), and nothing else
    assert_eq!(keys(&e), ["Backslash"]);
    assert_eq!(keys(&e), e.global_chords());
    assert!(e.global_key("\\", 0) && e.global_key("\\", SHIFT));
    for (k, m) in [
        ("\\", CTRL),
        ("\\", ALT),
        ("a", 0),
        ("h", CTRL | ALT),
        ("Enter", 0),
        ("", 0),
    ] {
        assert!(!e.global_key(k, m), "{k:?} {m}");
    }
    // the key map gives the command another chord: that chord is forwarded too, as the page names it (the letter in either case)
    e.set("shortcuts.map.Ctrl+Alt+H=palettes.hide").unwrap();
    assert_eq!(keys(&e), ["Backslash", "Ctrl+Alt+H"]);
    assert!(
        e.global_key("h", CTRL | ALT) && e.global_key("H", CTRL | ALT) && e.global_key("\\", 0)
    );
    assert!(!e.global_key("h", CTRL) && !e.global_key("h", 0));
    // the forwarded key does what the command does: every palette is hidden, by the moved chord as by the default one
    assert!(!e.layout.all_hidden);
    e.key("h", CTRL | ALT);
    assert!(e.layout.all_hidden);
    e.key("\\", 0);
    assert!(!e.layout.all_hidden);
    // the map takes the backslash away from the command: it is no longer forwarded, the other chord still is
    e.set("shortcuts.map.Backslash=").unwrap();
    assert_eq!(keys(&e), ["Ctrl+Alt+H"]);
    assert!(!e.global_key("\\", 0) && e.global_key("h", CTRL | ALT));
    // back to the default
    e.set("shortcuts.map.Backslash=default").unwrap();
    e.set("shortcuts.map.Ctrl+Alt+H=default").unwrap();
    assert_eq!(keys(&e), ["Backslash"]);
    // the shortcuts of one key off: the backslash is one key, it is not forwarded; a chord with Ctrl or Alt would be
    e.set("shortcuts.single_keys=false").unwrap();
    assert!(!e.global_key("\\", 0));
    e.set("shortcuts.map.Ctrl+Alt+H=palettes.hide").unwrap();
    assert!(e.global_key("h", CTRL | ALT));
}

/// A canvas that changes size (a tablet turned from its side upright, a window made smaller): a drawing that was wholly in view
/// stays wholly in view, moved by the least that does it and never zoomed; a drawing that still is inside does not move, nor does
/// one the person was looking at a part of; the first size the page tells moves nothing.
#[test]
fn a_drawing_wholly_in_view_stays_in_view_when_the_canvas_changes_size() {
    use mzdraw::editor::MOUSE;
    use mzdraw::editor_touch::{DOWN, UP};
    let ring_at = |e: &mut Editor, x: f64, y: f64| {
        e.set_tool("ring:6a");
        e.pointer_event(DOWN, 1, x, y, MOUSE, 0, 0.0);
        e.pointer_event(UP, 1, x, y, MOUSE, 0, 10.0);
    };
    // the box of the drawing in pixels: left, top, right, bottom
    let boxed = |e: &Editor| {
        let (x0, y0, x1, y1) = e.doc().bounds().unwrap();
        let ((l, b), (r, t)) = (e.view.to_px(x0, y0), e.view.to_px(x1, y1));
        (l, t, r, b)
    };
    let inside = |e: &Editor, w: f64, h: f64| {
        let (l, t, r, b) = boxed(e);
        l >= 0.0 && t >= 0.0 && r <= w && b <= h
    };
    // a phone on its side (713 x 298 of canvas): a ring on the right, wholly in view
    let mut e = Editor::default();
    assert_eq!(
        e.resize_canvas(713.0, 298.0),
        0,
        "the first size is where the page starts"
    );
    ring_at(&mut e, 600.0, 149.0);
    assert!(inside(&e, 713.0, 298.0));
    let (view, doc) = (e.view, e.doc().to_json());
    // turned upright (412 x 609): the ring would be off the page on the right; it is brought back, 20 px from the edge, the zoom kept
    assert!(!inside(&e, 412.0, 609.0));
    assert_ne!(e.resize_canvas(412.0, 609.0), 0);
    assert!(inside(&e, 412.0, 609.0));
    let (_, _, right, _) = boxed(&e);
    assert!((right - 392.0).abs() < 1e-9, "{right}");
    assert_eq!(e.view.scale, view.scale);
    assert_eq!(
        e.view.oy, view.oy,
        "it was inside from top to bottom: no move there"
    );
    assert_eq!(e.doc().to_json(), doc, "a change of size never edits");
    assert!(!e.session.can_redo() && e.session.steps() == 1);
    // the same size again, and a larger canvas: it is inside, nothing moves
    let v = e.view;
    assert_eq!(e.resize_canvas(412.0, 609.0), 0);
    assert_eq!(e.resize_canvas(1280.0, 800.0), 0);
    assert_eq!((e.view.ox, e.view.oy, e.view.scale), (v.ox, v.oy, v.scale));
    // a canvas narrower than the drawing: centred along that side
    e.resize_canvas(60.0, 800.0);
    let (l, _, r, _) = boxed(&e);
    assert!(
        ((l + r) / 2.0 - 30.0).abs() < 1e-9 && r - l > 60.0,
        "{l} {r}"
    );
    // a drawing the person looks at a part of (it was not wholly in view) is left where it is
    let mut e = Editor::default();
    e.resize_canvas(713.0, 298.0);
    ring_at(&mut e, 356.0, 149.0);
    e.zoom(356.0, 149.0, 6.0);
    assert!(!inside(&e, 713.0, 298.0));
    let v = e.view;
    assert_eq!(e.resize_canvas(412.0, 609.0), 0);
    assert_eq!((e.view.ox, e.view.oy, e.view.scale), (v.ox, v.oy, v.scale));
    // nothing drawn, and sizes that are not sizes: nothing moves, nothing is poisoned
    let mut e = Editor::default();
    e.resize_canvas(713.0, 298.0);
    assert_eq!(e.resize_canvas(412.0, 609.0), 0);
    ring_at(&mut e, 200.0, 200.0);
    let v = e.view;
    for (w, h) in [
        (f64::NAN, 100.0),
        (0.0, 100.0),
        (-5.0, 100.0),
        (100.0, f64::INFINITY),
    ] {
        assert_eq!(e.resize_canvas(w, h), 0);
    }
    assert_eq!((e.view.ox, e.view.oy, e.view.scale), (v.ox, v.oy, v.scale));
}

#[test]
fn a_moved_global_key_is_forwarded_as_the_layout_types_it() {
    use mzdraw::editor::{ALT, SHIFT};
    // a key map gives the command that hides the palettes Alt+H and the digit 9: from a palette button the press is read by the
    // layout rule of the canvas keys (the typed key and the physical key), so the same presses reach the command in both places
    let mut e = Editor::default();
    e.set("shortcuts.map.Alt+H=palettes.hide").unwrap();
    e.set("shortcuts.map.9=palettes.hide").unwrap();
    // where Alt changes the character typed (a Mac types a dot above for Option+H), the physical key says the letter
    assert!(e.global_key_typed("\u{2d9}", "KeyH", ALT));
    assert!(e.global_key_typed("h", "KeyH", ALT));
    assert!(!e.global_key_typed("\u{2d9}", "KeyJ", ALT));
    // a layout whose digit row types symbols (AZERTY): the key of 9 types a letter alone and the digit with Shift
    assert!(e.global_key_typed("\u{e7}", "Digit9", 0));
    assert!(e.global_key_typed("9", "Digit9", SHIFT));
    assert!(
        e.global_key_typed("9", "Digit9", 0),
        "a layout that types the digit"
    );
    assert!(!e.global_key_typed("\u{e7}", "KeyC", 0));
    // a press that carries no physical key is read as typed, as before; the default key is what it was
    assert!(e.global_key_typed("9", "", 0) && e.global_key_typed("\\", "Backslash", 0));
    assert!(!e.global_key_typed("\u{2d9}", "", ALT) && !e.global_key_typed("a", "KeyA", 0));
    // the forwarded press does what the command does, by the same two readings as the canvas
    let (k, m) = e.layout_key("\u{2d9}", "KeyH", ALT);
    assert!(!e.layout.all_hidden);
    e.key(&k, m);
    assert!(e.layout.all_hidden);
    // the page sends the typed key and the physical key to both calls
    let page = std::fs::read_to_string(root().join("web/mzdraw.js")).unwrap();
    for asked in [
        "ed.global_key(e.key, e.code, mods(e))",
        "ed.key(e.key, e.code, mods(e), e.timeStamp)",
    ] {
        assert!(page.contains(asked), "web/mzdraw.js does not ask {asked}");
    }
}

/// The heights of the page follow the height in view. On a phone `100vh` is the page with the browser's bar hidden: with the bar in
/// view, a menu or a list cut to `vh` went under it. Every declaration of the stylesheet that uses `vh` is followed by the same
/// declaration in `dvh` (the height in view now); a browser that does not know `dvh` keeps the line before it.
#[test]
fn every_height_of_the_stylesheet_in_vh_is_followed_by_the_same_in_dvh() {
    let css = std::fs::read_to_string(root().join("web/mzdraw.css")).unwrap();
    let bytes = css.as_bytes();
    let mut found = 0;
    for (i, _) in css.match_indices("vh") {
        // `100vh`, not `100dvh` (its own second line) and not a word that holds the letters
        if i == 0 || !bytes[i - 1].is_ascii_digit() {
            continue;
        }
        let start = css[..i].rfind([';', '{']).unwrap() + 1;
        let end = i + css[i..].find([';', '}']).unwrap();
        let decl = css[start..end].trim();
        assert_eq!(
            bytes[end], b';',
            "`{decl}` ends its rule: no room for the dvh line"
        );
        let twin = format!(" {};", decl.replace("vh", "dvh"));
        assert!(
            css[end + 1..].starts_with(&twin),
            "`{decl}` is not followed by `{}`",
            twin.trim()
        );
        found += 1;
    }
    // the stage, the side palettes (twice), the lists (twice) and the context menu
    assert!(
        found >= 6,
        "{found} heights in vh found: the scan is broken"
    );
    assert!(css.contains("#d2-stage { position: fixed; left: 0; top: 0; width: 100vw; height: 100vh; height: 100dvh; }"));
}

#[test]
fn the_backslash_typed_with_altgr_hides_the_palettes_on_the_canvas_and_from_a_button() {
    use mzdraw::editor::{ALT, CTRL};
    // German, French and Spanish keyboards type the backslash with AltGr, which Windows reports as Ctrl with Alt: the press is
    // the plain backslash, the default key of the command, in both places a key is read
    let mut e = Editor::default();
    for code in ["Minus", "Digit8", "Backquote"] {
        assert!(e.global_key_typed("\\", code, CTRL | ALT), "{code}");
        let (k, m) = e.layout_key("\\", code, CTRL | ALT);
        let was = e.layout.all_hidden;
        e.key(&k, m);
        assert_eq!(e.layout.all_hidden, !was, "{code}");
    }
    // on the key of the backslash itself Ctrl with Alt is a chord, and no key of the command
    assert!(!e.global_key_typed("\\", "Backslash", CTRL | ALT));
    let (k, m) = e.layout_key("\\", "Backslash", CTRL | ALT);
    let was = e.layout.all_hidden;
    e.key(&k, m);
    assert_eq!(e.layout.all_hidden, was);
    // that chord can still be given to a command by the key map
    e.set("shortcuts.map.Ctrl+Alt+Backslash=tool.erase")
        .unwrap();
    let (k, m) = e.layout_key("\\", "Backslash", CTRL | ALT);
    e.key(&k, m);
    assert_eq!(e.tool.name(), "erase");
    // the settings are followed: the backslash taken away from the command, and the shortcuts of one key off
    e.set("shortcuts.map.Backslash=").unwrap();
    assert!(!e.global_key_typed("\\", "Minus", CTRL | ALT));
    e.set("shortcuts.map.Backslash=default").unwrap();
    assert!(e.global_key_typed("\\", "Minus", CTRL | ALT));
    e.set("shortcuts.single_keys=false").unwrap();
    assert!(!e.global_key_typed("\\", "Minus", CTRL | ALT));
}
