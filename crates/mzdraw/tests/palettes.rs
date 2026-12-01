//! The palettes of the page and the export defaults (`mzdraw::palettes`): the presets, docking, snapping, the keyboard, the
//! settings file, and a property test that no sequence of moves takes a palette out of the viewport or loses the settings.

use mzdraw::editor::{Editor, HANDLED, PALETTES};
use mzdraw::palettes::{Dock, Layout, Rect};

/// The sizes the page would measure: a column item 44 px wide, a top-bar group 132 px, a side group 280 px.
fn sizes() -> Vec<(String, f64, f64)> {
    mzdraw::palettes::PALETTES
        .iter()
        .map(|&(id, dock, _, _)| {
            let (w, h) = match dock {
                Dock::Left => (44.0, 88.0),
                Dock::Top => (132.0, 44.0),
                _ => (280.0, 100.0),
            };
            (id.to_string(), w, h)
        })
        .collect()
}

fn rect<'a>(rects: &'a [Rect], id: &str) -> &'a Rect {
    rects.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn desktop_preset_docks_tools_left_actions_on_top_and_side_groups_right() {
    let mut l = Layout::default();
    let (r, area) = l.arrange(1280.0, 720.0, &sizes());
    // the top row: file, history, edit, view from the left
    let (file, view) = (rect(&r, "file"), rect(&r, "view"));
    assert_eq!(
        (file.x, file.y, file.dock, file.horizontal),
        (0.0, 0.0, Dock::Top, true)
    );
    assert_eq!(view.x, 3.0 * 132.0);
    // one general tools palette under the top row, a column (the groups of tools are its own: `tool_groups`)
    let left: Vec<(&str, f64)> = r
        .iter()
        .filter(|x| x.dock == Dock::Left)
        .map(|x| (x.id.as_str(), x.y))
        .collect();
    assert_eq!(left, vec![("tools", 44.0)]);
    assert!(r
        .iter()
        .filter(|x| x.dock == Dock::Left)
        .all(|x| x.x == 0.0 && !x.horizontal));
    // the side groups at the right edge, shown on a desktop
    let s = rect(&r, "structure");
    assert_eq!((s.x, s.y, s.hidden), (1000.0, 44.0, false));
    // the canvas gets what is left
    assert_eq!(area, [44.0, 44.0, 1280.0 - 44.0 - 280.0, 720.0 - 44.0]);
    assert!(rect(&r, "edit").collapsed && !rect(&r, "tools").collapsed);
    assert_eq!(
        l.to_text(),
        None,
        "the preset needs no layout in the settings file"
    );
}

#[test]
fn tablet_hides_the_side_groups_and_phone_docks_the_tools_on_top() {
    let mut l = Layout::default();
    let (r, area) = l.arrange(768.0, 1024.0, &sizes());
    assert!(r.iter().filter(|x| x.dock == Dock::Right).all(|x| x.hidden));
    assert_eq!(area[2], 768.0 - 44.0, "a hidden side group takes no room");
    let (r, _) = l.arrange(390.0, 800.0, &sizes());
    let tools = rect(&r, "tools");
    assert_eq!((tools.dock, tools.horizontal), (Dock::Top, true));
    assert!(tools.y > 0.0, "the tools wrap into a row under the actions");
    assert!(
        r.iter().filter(|x| !x.hidden).all(|x| x.x + x.w <= 390.0),
        "every row fits the width"
    );
}

#[test]
fn a_dragged_palette_floats_snaps_and_docks_on_the_edge_it_is_dropped_on() {
    let mut l = Layout::default();
    l.arrange(1280.0, 720.0, &sizes());
    // grab the tools palette 10 px inside its handle and drop it in the middle: it floats there, a column still
    assert!(l.press("tools", 10.0, 52.0));
    assert!(l.release(610.0, 600.0));
    let (r, area) = l.arrange(1280.0, 720.0, &[]);
    let b = rect(&r, "tools");
    assert_eq!(
        (b.dock, b.x, b.y, b.horizontal),
        (Dock::Float, 600.0, 592.0, false)
    );
    // nothing is left in the left column: the canvas takes its width
    assert_eq!(area[0], 0.0);
    // dragged next to the view palette, within 12 px of its right side: flush against it, top lined up
    l.press("tools", 605.0, 595.0);
    l.drag(3.0 * 132.0 + 132.0 + 5.0 + 7.0, 3.0 + 5.0);
    let (r, _) = l.arrange(1280.0, 720.0, &[]);
    assert_eq!(
        (rect(&r, "tools").x, rect(&r, "tools").y),
        (4.0 * 132.0, 0.0)
    );
    // dropped at the bottom edge: docked there, laid out as a row
    l.drag(600.0, 710.0);
    l.release(600.0, 715.0);
    let (r, area) = l.arrange(1280.0, 720.0, &[]);
    let b = rect(&r, "tools");
    assert_eq!(
        (b.dock, b.horizontal, b.y + b.h),
        (Dock::Bottom, true, 720.0)
    );
    assert_eq!(
        area[3],
        720.0 - 44.0 - b.h,
        "the bottom row takes its height from the canvas"
    );
    // dropped on the top edge at the far right: the last of the top row
    l.press("tools", b.x + 1.0, b.y + 1.0);
    l.release(1270.0, 2.0);
    let (r, _) = l.arrange(1280.0, 720.0, &[]);
    let top: Vec<&str> = {
        let mut t: Vec<&Rect> = r.iter().filter(|x| x.dock == Dock::Top).collect();
        t.sort_by(|a, b| a.x.total_cmp(&b.x));
        t.iter().map(|x| x.id.as_str()).collect()
    };
    assert_eq!(top, vec!["file", "history", "edit", "view", "tools"]);
    // a grab that is cancelled puts the palette back
    l.press("tools", 600.0, 10.0);
    l.drag(300.0, 300.0);
    assert!(l.cancel());
    assert_eq!(
        rect(&l.arrange(1280.0, 720.0, &[]).0, "tools").dock,
        Dock::Top
    );
}

#[test]
fn the_keyboard_moves_docks_and_puts_back_a_palette() {
    let mut l = Layout::default();
    l.arrange(1280.0, 720.0, &sizes());
    let at = |l: &mut Layout| {
        let r = l.arrange(1280.0, 720.0, &[]).0;
        let e = rect(&r, "edit");
        (e.dock, e.x, e.y)
    };
    let start = at(&mut l);
    assert!(l.key("edit", "arrowdown", false));
    assert_eq!(at(&mut l), (Dock::Float, 264.0, 8.0));
    l.key("edit", "arrowdown", true);
    l.key("edit", "arrowright", true);
    assert_eq!(at(&mut l), (Dock::Float, 296.0, 40.0));
    assert!(l.key("edit", "escape", false));
    assert_eq!(
        at(&mut l),
        start,
        "Escape: back where the keyboard move began"
    );
    // Enter floats a docked palette where it is and docks a floating one on the nearest edge
    l.key("edit", "enter", false);
    assert_eq!(at(&mut l), (Dock::Float, 264.0, 0.0));
    for _ in 0..40 {
        l.key("edit", "arrowdown", true);
    }
    assert_eq!(at(&mut l).2, 720.0 - 44.0, "kept inside the viewport");
    l.key("edit", "enter", false);
    assert_eq!(at(&mut l).0, Dock::Bottom);
    assert!(!l.key("edit", "x", false));
}

#[test]
fn layout_and_export_live_in_the_settings_file_with_unknown_keys_kept() {
    let mut e = Editor::default();
    let plain = e.settings_json();
    assert!(
        !plain.contains("layout") && !plain.contains("export"),
        "defaults write nothing new: {plain}"
    );
    let file = r#"{"format":"mzdraw-settings/1","style":{"preset":"acs-1996"},
      "layout":{"preset":"tablet","snap":16,"future":1,"palettes":[{"id":"edit","dock":"float","x":300,"y":200,"orient":"v"},
        {"id":"view","collapsed":true},{"id":"newer-panel","dock":"left"}]},
      "export":{"default":"png","background":"none","dpi":600}}"#;
    assert_eq!(e.set_style(file).unwrap() & PALETTES, PALETTES);
    assert_eq!(
        (e.export.default.as_str(), e.export.background.as_str()),
        ("png", "none")
    );
    let (r, _) = e.layout.arrange(1280.0, 720.0, &sizes());
    let edit = rect(&r, "edit");
    assert_eq!(
        (edit.dock, edit.x, edit.y, edit.horizontal),
        (Dock::Float, 300.0, 200.0, false)
    );
    assert!(
        rect(&r, "view").collapsed && rect(&r, "structure").hidden,
        "the tablet preset, with the change on top"
    );
    // written back: the same settings, the unknown key, palette and export field kept
    let out = e.settings_json();
    assert!(
        out.contains("\"future\":1") && out.contains("newer-panel") && out.contains("\"dpi\":600"),
        "{out}"
    );
    let mut again = Editor::default();
    again.set_style(&out).unwrap();
    assert_eq!(again.settings_json(), out);
    assert_eq!(again.layout, e.layout);
    // a preset name changes the style and keeps the layout
    e.set_style("mzlab").unwrap();
    assert_eq!(e.export.default, "png");
    // refused: a dock that is none, a format that is none; nothing changes
    let before = e.settings_json();
    for bad in [
        r#"{"format":"mzdraw-settings/1","layout":{"palettes":[{"id":"edit","dock":"middle"}]}}"#,
        r#"{"format":"mzdraw-settings/1","layout":{"snap":"far"}}"#,
        r#"{"format":"mzdraw-settings/1","export":{"default":"gif"}}"#,
    ] {
        assert!(e.set_style(bad).is_err(), "{bad}");
        assert_eq!(e.settings_json(), before);
    }
}

#[test]
fn settings_are_set_one_by_one_as_the_cli_does() {
    let mut e = Editor::default();
    assert_eq!(e.set("export.default=molfile"), Ok(0));
    assert_eq!(e.set("export.background=none"), Ok(0));
    assert_eq!(e.set("export.default=gif"), Err("error.draw2.export"));
    assert_eq!(e.set("layout.preset=phone"), Ok(PALETTES));
    assert_eq!(e.set("layout.snap=99"), Err("error.draw2.layout"));
    assert_eq!(
        e.set(r#"layout={"palettes":[{"id":"view","hidden":true}]}"#),
        Ok(PALETTES)
    );
    assert!(rect(&e.layout.arrange(1280.0, 720.0, &[]).0, "view").hidden);
    assert_eq!(e.set("layout.reset=1"), Ok(PALETTES));
    assert!(!rect(&e.layout.arrange(1280.0, 720.0, &[]).0, "view").hidden);
    assert_eq!(e.set("style.line_width=2"), Ok(mzdraw::editor::REPAINT));
    assert_eq!(e.set("colour.x=1"), Err("error.draw2.set"));
    assert_eq!(
        e.export.to_json(),
        r#"{"background":"none","default":"molfile"}"#
    );
}

#[test]
fn backslash_hides_and_shows_every_palette() {
    let mut e = Editor::default();
    let f = e.key("\\", 0);
    assert_eq!(f & (PALETTES | HANDLED), PALETTES | HANDLED);
    let (r, area) = e.layout.arrange(1280.0, 720.0, &sizes());
    assert!(r.iter().all(|x| x.hidden));
    assert_eq!(area, [0.0, 0.0, 1280.0, 720.0], "the whole canvas");
    e.key("\\", 0);
    assert!(!e
        .layout
        .arrange(1280.0, 720.0, &[])
        .0
        .iter()
        .all(|x| x.hidden));
}

/// xorshift: repeatable pseudo-random choices without a dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn f(&mut self, max: f64) -> f64 {
        self.below(10_000) as f64 / 10_000.0 * max
    }
}

#[test]
fn property_no_sequence_of_moves_takes_a_palette_out_of_view_or_loses_the_settings() {
    let ids: Vec<&str> = mzdraw::palettes::PALETTES.iter().map(|p| p.0).collect();
    let keys = [
        "arrowleft",
        "arrowright",
        "arrowup",
        "arrowdown",
        "enter",
        "escape",
    ];
    for seed in 1..=60u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut l = Layout::default();
        for step in 0..80 {
            let (w, h) = (320.0 + r.f(1600.0), 320.0 + r.f(900.0));
            let id = ids[r.below(ids.len() as u64) as usize];
            match r.below(7) {
                0 => {
                    l.press(id, r.f(w), r.f(h));
                    l.drag(r.f(w * 1.4) - w * 0.2, r.f(h * 1.4) - h * 0.2);
                    l.release(r.f(w * 1.4) - w * 0.2, r.f(h * 1.4) - h * 0.2);
                }
                1 => {
                    l.key(id, keys[r.below(6) as usize], r.below(2) == 0);
                }
                2 => {
                    l.toggle(id, ["hidden", "collapsed", "orient"][r.below(3) as usize]);
                }
                3 => {
                    l.press(id, r.f(w), r.f(h));
                    l.drag(r.f(w), r.f(h));
                    l.cancel();
                }
                _ => {}
            }
            let (rects, area) = l.arrange(w, h, &sizes());
            for x in rects.iter().filter(|x| !x.hidden) {
                assert!(
                    x.x >= 0.0 && x.y >= 0.0,
                    "seed {seed} step {step}: {x:?} starts outside"
                );
                assert!(
                    x.x + x.w <= w + 1e-9 && x.y + x.h <= h + 1e-9,
                    "seed {seed} step {step}: {x:?} past the viewport {w} x {h}"
                );
                assert_eq!(
                    x.horizontal,
                    x.dock.name() == "top"
                        || x.dock.name() == "bottom"
                        || (x.dock == Dock::Float && x.horizontal)
                );
            }
            assert!(area.iter().all(|v| v.is_finite() && *v >= 0.0));
            // the settings survive a round through their text
            let text = l.to_text().unwrap_or("{}".into());
            let back = Layout::read(&serde_json::from_str(&text).unwrap()).unwrap();
            assert_eq!(back, l, "seed {seed} step {step}: {text}");
        }
        l.reset();
        assert_eq!(
            l.to_text(),
            None,
            "seed {seed}: a reset is the preset again"
        );
    }
}

/// The sizes the page measures at 1280x720: the side groups as tall as they are drawn, the history group as a column.
fn page_sizes() -> Vec<(String, f64, f64)> {
    let side = [
        ("structure", 165.0),
        ("style", 162.0),
        ("data", 68.0),
        ("annotation", 68.0),
        ("check", 133.0),
        ("keys", 56.0),
    ];
    let mut s = sizes();
    for e in s.iter_mut() {
        if let Some(h) = side.iter().find(|x| x.0 == e.0) {
            (e.1, e.2) = (280.0, h.1);
        }
    }
    s
}

fn read_back(l: &Layout) -> Layout {
    let text = l.to_text().unwrap_or_else(|| "{}".into());
    Layout::read(&serde_json::from_str(&text).unwrap()).expect("the layout reads its own text")
}

#[test]
fn page_input_that_is_not_a_finite_number_is_refused_and_the_settings_read_back() {
    let mut l = Layout::default();
    l.arrange(1280.0, 720.0, &sizes());
    assert!(!l.press("edit", f64::NAN, 10.0));
    assert!(l.press("edit", 400.0, 10.0));
    assert!(!l.drag(f64::NAN, 300.0) && !l.drag(f64::INFINITY, 300.0));
    // a release at no point ends the grab where the palette was
    let before = l.palettes();
    assert!(l.release(f64::NAN, 0.0));
    assert_eq!(l.palettes(), before);
    // a viewport that is not a number keeps the last one; a huge one is kept within 100,000 px
    let (_, area) = l.arrange(f64::NAN, f64::INFINITY, &[]);
    assert!(area[2] + area[0] <= 1280.0);
    let json = l.arranged_json(1e300, 1e300, &[]);
    assert!(!json.contains("null") && !json.contains("e+"), "{json}");
    // a palette dragged far out is written at a place the reader takes
    assert!(l.press("edit", 400.0, 10.0) && l.release(1e9, 1e9));
    let read = read_back(&l);
    assert_eq!(read, l);
    let edit = l.palettes().into_iter().find(|p| p.id == "edit").unwrap();
    assert!(edit.x.is_finite() && edit.x <= 1e6 && edit.y <= 1e6);
}

#[test]
fn unknown_keys_inside_a_palette_entry_are_kept() {
    let text =
        r#"{"palettes":[{"id":"edit","dock":"float","x":10,"y":20,"tint":"red","pin":{"a":1}}]}"#;
    let mut l = Layout::read(&serde_json::from_str(text).unwrap()).unwrap();
    let out = l.to_text().unwrap();
    assert!(
        out.contains(r#""tint":"red""#) && out.contains(r#""pin":{"a":1}"#),
        "{out}"
    );
    // a change of the palette keeps them too
    l.arrange(1280.0, 720.0, &sizes());
    assert!(l.toggle("edit", "collapsed"));
    let out = l.to_text().unwrap();
    assert!(
        out.contains(r#""tint":"red""#) && out.contains(r#""collapsed":false"#),
        "{out}"
    );
    assert_eq!(read_back(&l), l);
}

#[test]
fn a_viewport_smaller_than_its_palettes_leaves_an_empty_area_inside_it() {
    let mut l = Layout::default();
    for (w, h) in [(10.0, 10.0), (1.0, 1.0), (50.0, 300.0), (300.0, 40.0)] {
        let (rects, [x, y, aw, ah]) = l.arrange(w, h, &sizes());
        assert!(
            x >= 0.0 && y >= 0.0 && x <= w && y <= h && aw >= 0.0 && ah >= 0.0,
            "{w}x{h}: {x} {y} {aw} {ah}"
        );
        assert!(x + aw <= w && y + ah <= h, "{w}x{h}: {x} {y} {aw} {ah}");
        for r in rects.iter().filter(|r| !r.hidden) {
            assert!(
                r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w + 1e-9 && r.y + r.h <= h + 1e-9,
                "{w}x{h}: {r:?}"
            );
        }
    }
}

#[test]
fn a_key_during_a_pointer_grab_is_ignored() {
    let mut l = Layout::default();
    let (r, _) = l.arrange(1280.0, 720.0, &sizes());
    let t = rect(&r, "tools").clone();
    assert!(l.press("tools", t.x + 10.0, t.y + 5.0));
    assert!(!l.key("tools", "arrowright", false) && !l.key("edit", "enter", false));
    assert!(l.drag(500.0, 300.0) && l.release(500.0, 300.0));
    let p = l.palettes().into_iter().find(|p| p.id == "tools").unwrap();
    // where the pointer let it go, give or take the snap to a neighbour
    assert!(
        p.dock == Dock::Float && (p.x - 490.0).abs() < 12.0 && (p.y - 295.0).abs() < 12.0,
        "{p:?}"
    );
    // once let go, the keyboard moves it again
    assert!(l.key("tools", "arrowright", false));
}

#[test]
fn docking_on_a_full_column_keeps_its_columns_apart_and_numbers_hidden_palettes_last() {
    let mut l = Layout::default();
    let sizes = page_sizes();
    l.arrange(1280.0, 720.0, &sizes);
    assert!(l.toggle("keys", "hidden"));
    let (r, _) = l.arrange(1280.0, 720.0, &[]);
    let h = rect(&r, "history").clone();
    assert!(l.press("history", h.x + 10.0, h.y + 10.0));
    assert!(l.drag(1279.0, 300.0) && l.release(1279.0, 300.0));
    let (r, _) = l.arrange(1280.0, 720.0, &[]);
    let right: Vec<&Rect> = r
        .iter()
        .filter(|r| r.dock == Dock::Right && !r.hidden)
        .collect();
    assert!(right.iter().any(|r| r.id == "history"));
    // the column at the edge is numbered first, from the top down, then the column beside it: never interleaved
    let order = |id: &str| l.palettes().into_iter().find(|p| p.id == id).unwrap().order;
    let mut by_order = right.clone();
    by_order.sort_by_key(|r| order(&r.id));
    for w in by_order.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (ca, cb) = (1280.0 - a.x - a.w, 1280.0 - b.x - b.w);
        assert!(
            ca < cb || (ca == cb && a.y < b.y),
            "{} before {}",
            a.id,
            b.id
        );
    }
    // the side groups keep their order among themselves
    let side = ["structure", "style", "data", "annotation", "check"].map(order);
    assert!(side.windows(2).all(|w| w[0] < w[1]), "{side:?}");
    // the hidden palette of the edge comes after the shown ones, and no two share a number
    let mut all: Vec<u32> = l
        .palettes()
        .into_iter()
        .filter(|p| p.dock == Dock::Right)
        .map(|p| p.order)
        .collect();
    assert!(order("keys") > *all.iter().filter(|&&o| o != order("keys")).max().unwrap());
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 7);
    for (i, a) in right.iter().enumerate() {
        for b in &right[i + 1..] {
            let apart =
                a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
            assert!(apart, "{} over {}", a.id, b.id);
        }
    }
}

#[test]
fn a_click_with_a_little_jitter_moves_nothing_and_a_drag_past_the_threshold_does() {
    let mut l = Layout::default();
    l.arrange(1280.0, 720.0, &sizes());
    let before = l.palettes();
    // the pointer lands, jitters by a pixel or two, lets go: a click, the layout is as it was and nothing says it changed
    assert!(l.press("edit", 400.0, 10.0));
    assert!(!l.drag(401.0, 11.0));
    assert_eq!(l.palettes(), before);
    assert!(!l.release(402.0, 10.0));
    assert_eq!(l.palettes(), before);
    // a cancel after a click is no change either
    assert!(l.press("edit", 400.0, 10.0));
    assert!(!l.cancel());
    assert_eq!(l.palettes(), before);
    // past the threshold the palette follows the pointer, and the release keeps it where it is let go
    assert!(l.press("edit", 400.0, 10.0));
    assert!(l.drag(400.0 + mzdraw::palettes::DRAG_START + 1.0, 200.0));
    assert!(l.release(500.0, 300.0));
    let edit = l.palettes().into_iter().find(|p| p.id == "edit").unwrap();
    assert_eq!(edit.dock, Dock::Float);
    // once the drag has begun, coming back near the start still moves it (the threshold is for the start only)
    assert!(l.press("edit", 500.0, 300.0));
    assert!(l.drag(510.0, 300.0));
    assert!(l.drag(500.0, 300.0));
    assert!(l.release(500.0, 300.0));
}

#[test]
fn the_module_says_the_held_palette_the_edge_it_docks_on_and_which_palettes_turn() {
    let mut l = Layout::default();
    let json = |l: &mut Layout| -> serde_json::Value {
        serde_json::from_str(&l.arranged_json(1280.0, 720.0, &sizes())).unwrap()
    };
    let first = json(&mut l);
    assert_eq!(
        (first["held"].as_str(), first["hint_edge"].as_str()),
        (Some(""), Some(""))
    );
    // only a floating palette turns
    let can = |v: &serde_json::Value, id: &str| {
        v["palettes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()["can_turn"]
            .as_bool()
            .unwrap()
    };
    assert!(!can(&first, "tools"));
    // held in the middle: held says which, no edge; flush with the bottom edge: the edge it docks on when let go
    let (r, _) = l.arrange(1280.0, 720.0, &sizes());
    let edit = rect(&r, "edit");
    assert!(l.press("edit", edit.x + 10.0, edit.y + 10.0));
    assert!(l.drag(640.0, 360.0));
    let mid = json(&mut l);
    assert_eq!(
        (mid["held"].as_str(), mid["hint_edge"].as_str()),
        (Some("edit"), Some(""))
    );
    assert!(can(&mid, "edit"));
    assert!(l.drag(640.0, 719.0));
    let low = json(&mut l);
    assert_eq!(low["hint_edge"].as_str(), Some("bottom"));
    assert!(l.release(640.0, 719.0));
    let after = json(&mut l);
    assert_eq!(
        (after["held"].as_str(), after["hint_edge"].as_str()),
        (Some(""), Some(""))
    );
    assert_eq!(
        rect(&l.arrange(1280.0, 720.0, &sizes()).0, "edit").dock,
        Dock::Bottom
    );
}

// ---- the general tools palette: groups, the face of each, and a stored layout of the palettes before it ----

fn slots(l: &Layout) -> Vec<serde_json::Value> {
    serde_json::from_str::<Vec<serde_json::Value>>(&l.slots_json()).unwrap()
}

fn face(l: &Layout, group: &str) -> String {
    slots(l)
        .iter()
        .find(|s| s["group"] == group)
        .map(|s| s["face"].as_str().unwrap().to_string())
        .unwrap()
}

#[test]
fn the_tools_palette_has_sixteen_places_in_a_fixed_order_and_one_button_per_group() {
    let l = Layout::default();
    let s = slots(&l);
    assert_eq!(s.len(), 16);
    let names: Vec<String> = s
        .iter()
        .map(|x| {
            x["cmd"]
                .as_str()
                .or(x["group"].as_str())
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        names,
        "select move-here erase bonds bond:2 rings ring:6 ring:5 atom:C atom:N atom:O atoms charges objects plus text"
            .split(' ')
            .collect::<Vec<_>>()
    );
    // the faces of a fresh layout: the single bond, benzene, the plus charge, the arrow
    assert_eq!(
        ["bonds", "rings", "charges", "objects"].map(|g| face(&l, g)),
        ["bond:1", "ring:6a", "charge:+", "arrow"]
    );
    // a group lists every member: the bonds are 13, in the order of their list, the kept double bond among them
    let bonds = s.iter().find(|x| x["group"] == "bonds").unwrap();
    let members: Vec<&str> = bonds["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap())
        .collect();
    assert_eq!(members.len(), 13);
    assert_eq!(&members[..4], ["bond:1", "bond:2", "bond:3", "bond:up"]);
    assert_eq!(bonds["keep"][0], "bond:2");
    // the same layout writes the same list, byte for byte
    assert_eq!(l.slots_json(), Layout::default().slots_json());
    // the answer for the page carries the list and the rows of a column
    let a: serde_json::Value =
        serde_json::from_str(&Layout::default().arranged_json(1280.0, 720.0, &[])).unwrap();
    assert_eq!(
        (a["rows"].clone(), a["slots"].as_array().unwrap().len()),
        (8.into(), 16)
    );
}

#[test]
fn a_tool_used_becomes_the_face_of_its_group_is_kept_and_forgotten_with_the_layout() {
    let mut e = Editor::default();
    assert_eq!(e.set_tool("bond:wavy") & PALETTES, PALETTES);
    assert_eq!(face(&e.layout, "bonds"), "bond:wavy");
    // the same tool again, a tool of no group, and a kind that is in view on its own change no face: no new layout
    for t in ["bond:wavy", "select", "bond:2", "ring:6", "atom:S", "arrow"] {
        assert_eq!(e.set_tool(t) & PALETTES, 0, "{t}");
    }
    assert_eq!(face(&e.layout, "bonds"), "bond:wavy");
    assert_eq!(e.set_tool("ring:3") & PALETTES, PALETTES);
    assert_eq!(e.set_tool("charge:-") & PALETTES, PALETTES);
    // the faces are in the settings file, in the order of the groups, and read back the same
    let out = e.settings_json();
    assert!(
        out.contains(r#""heads":{"bonds":"bond:wavy","rings":"ring:3","charges":"charge:-"}"#),
        "{out}"
    );
    let mut again = Editor::default();
    again.set_style(&out).unwrap();
    assert_eq!(again.settings_json(), out);
    assert_eq!(face(&again.layout, "rings"), "ring:3");
    // the first member is the default: using it again leaves nothing to write
    e.set_tool("bond:1");
    assert!(!e.settings_json().contains("bonds"));
    // reset forgets them all, as it forgets every move of a palette
    assert_eq!(e.set("layout.reset=1"), Ok(PALETTES));
    assert_eq!(face(&e.layout, "rings"), "ring:6a");
    assert_eq!(e.layout.to_text(), None);
}

#[test]
fn the_face_is_a_setting_with_its_cli_twin_and_a_wrong_one_is_refused() {
    let mut e = Editor::default();
    assert_eq!(e.set("layout.heads.bonds=bond:hash"), Ok(PALETTES));
    assert_eq!(face(&e.layout, "bonds"), "bond:hash");
    // not a member, in view on its own, a command that selects no tool, a group with a fixed face, a group that is none
    for bad in [
        "layout.heads.bonds=ring:3",
        "layout.heads.bonds=bond:2",
        "layout.heads.objects=scheme-row",
        "layout.heads.atoms=atom:S",
        "layout.heads.nope=bond:1",
    ] {
        assert_eq!(e.set(bad), Err("error.draw2.layout"), "{bad}");
    }
    assert_eq!(face(&e.layout, "bonds"), "bond:hash");
    // the whole object is read the same way, an unknown group is kept and written back
    let file =
        r#"{"format":"mzdraw-settings/1","layout":{"heads":{"rings":"ring:7","future":"x"}}}"#;
    let mut f = Editor::default();
    f.set_style(file).unwrap();
    assert_eq!(face(&f.layout, "rings"), "ring:7");
    assert!(f.settings_json().contains(r#""future":"x""#));
    // a face that is not one refuses the file and changes nothing
    let before = f.settings_json();
    assert!(f
        .set_style(r#"{"format":"mzdraw-settings/1","layout":{"heads":{"rings":"bond:1"}}}"#)
        .is_err());
    assert_eq!(f.settings_json(), before);
}

#[test]
fn the_general_tools_palette_cannot_be_collapsed_and_says_so() {
    let mut l = Layout::default();
    l.arrange(1280.0, 720.0, &sizes());
    assert!(!l.toggle("tools", "collapsed"));
    assert!(l.toggle("edit", "collapsed"));
    let a: serde_json::Value = serde_json::from_str(&l.arranged_json(1280.0, 720.0, &[])).unwrap();
    let can = |id: &str| {
        a["palettes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()["can_collapse"]
            .clone()
    };
    assert_eq!((can("tools"), can("edit")), (false.into(), true.into()));
}

#[test]
fn a_stored_layout_of_the_palettes_before_the_general_one_is_migrated_with_a_note() {
    // the old default had six tool palettes on the left; this one moved bonds, floated rings and collapsed the tools
    let old = r#"{"format":"mzdraw-settings/1","style":{"preset":"acs-1996"},
      "layout":{"snap":20,"palettes":[
        {"id":"tools","collapsed":true,"dock":"right"},
        {"id":"bonds","dock":"float","x":300,"y":200},{"id":"rings","dock":"bottom"},
        {"id":"atoms","collapsed":false},{"id":"charges","hidden":true},{"id":"objects","order":9},
        {"id":"view","hidden":true},{"id":"newer-panel","dock":"left"}]}}"#;
    let mut e = Editor::default();
    let (flags, note) = e.set_style_stored(old).unwrap();
    assert_eq!(flags & PALETTES, PALETTES);
    assert_eq!(note, "draw2.layout.migrated");
    let (r, _) = e.layout.arrange(1280.0, 720.0, &sizes());
    // the old tool palettes are gone, the tools keep the place the user gave them and are whole, what is not theirs is kept
    for id in mzdraw::palettes::LEGACY {
        assert!(r.iter().all(|x| x.id != id), "{id}");
    }
    let tools = rect(&r, "tools");
    assert_eq!((tools.dock, tools.collapsed), (Dock::Right, false));
    assert!(rect(&r, "view").hidden && e.layout.palettes().len() == 11);
    let out = e.settings_json();
    for gone in LEGACY_IDS {
        assert!(!out.contains(gone), "{gone} in {out}");
    }
    assert!(
        out.contains("newer-panel") && out.contains(r#""snap":20"#),
        "{out}"
    );
    // what is written reads back with no note: the migration happens once
    let mut again = Editor::default();
    assert_eq!(again.set_style_stored(&out).unwrap().1, "");
    assert_eq!(again.settings_json(), out);
    // a layout that never had the old palettes gives no note, and neither does one with no layout at all
    for plain in [
        r#"{"format":"mzdraw-settings/1","layout":{"palettes":[{"id":"edit","collapsed":false}]}}"#,
        r#"{"format":"mzdraw-settings/1","style":{"preset":"mzlab"}}"#,
    ] {
        assert_eq!(Editor::default().set_style_stored(plain).unwrap().1, "");
    }
    // a layout whose only change was an old palette is the default again
    let mut only = Editor::default();
    only.set_style_stored(
        r#"{"format":"mzdraw-settings/1","layout":{"palettes":[{"id":"rings","dock":"bottom"}]}}"#,
    )
    .unwrap();
    assert_eq!(only.layout.to_text(), None);
}

const LEGACY_IDS: [&str; 5] = [
    "\"bonds\"",
    "\"rings\"",
    "\"atoms\"",
    "\"charges\"",
    "\"objects\"",
];

#[test]
fn a_stale_face_in_a_stored_file_is_dropped_with_a_note_and_never_refuses_the_file() {
    // a member that is in view on its own now, a group with a fixed face, a value that is no text: dropped; a good face and an unknown group stay
    let stored = r#"{"format":"mzdraw-settings/1","style":{"preset":"mzlab"},
      "layout":{"snap":20,"heads":{"bonds":"bond:2","atoms":"atom:S","charges":5,"rings":"ring:7","future":"x"}}}"#;
    let mut e = Editor::default();
    let (flags, notes) = e.set_style_stored_notes(stored).unwrap();
    assert_eq!(flags & PALETTES, PALETTES);
    assert_eq!(notes, vec!["draw2.layout.heads"]);
    assert_eq!(face(&e.layout, "rings"), "ring:7");
    assert_eq!(face(&e.layout, "bonds"), "bond:1");
    assert!(
        e.settings_json().contains(r#""future":"x""#) && e.settings_json().contains(r#""snap":20"#)
    );
    // heads that are not an object at all: dropped too
    let mut f = Editor::default();
    assert_eq!(
        f.set_style_stored_notes(r#"{"format":"mzdraw-settings/1","layout":{"heads":"bonds"}}"#)
            .unwrap()
            .1,
        vec!["draw2.layout.heads"]
    );
    // the same file by `set_style` (an explicit file) or `--set` is still refused
    assert!(Editor::default().set_style(stored).is_err());
    assert_eq!(
        Editor::default().set("layout.heads.bonds=bond:2"),
        Err("error.draw2.layout")
    );
    // a good file says nothing
    let mut g = Editor::default();
    assert!(g
        .set_style_stored_notes(
            r#"{"format":"mzdraw-settings/1","layout":{"heads":{"bonds":"bond:hash"}}}"#
        )
        .unwrap()
        .1
        .is_empty());
    assert_eq!(face(&g.layout, "bonds"), "bond:hash");
}

#[test]
fn notes_add_up_one_never_hides_another() {
    let both = r#"{"format":"mzdraw-settings/1","ui":{"theme":"purple"},
      "layout":{"heads":{"bonds":"bond:2"},"palettes":[{"id":"bonds","dock":"bottom"}]}}"#;
    let mut e = Editor::default();
    let (_, notes) = e.set_style_stored_notes(both).unwrap();
    assert_eq!(
        notes,
        vec![
            "error.draw2.ui",
            "draw2.layout.heads",
            "draw2.layout.migrated"
        ]
    );
    // the first of them is what `set_style_stored` answers
    let mut f = Editor::default();
    assert_eq!(f.set_style_stored(both).unwrap().1, "error.draw2.ui");
}

#[test]
fn what_the_page_paints_is_decided_here_pressed_grid_the_click_and_the_keys() {
    let mut e = Editor::default();
    // a click on a group selects the face unless it is the tool already; a face of an icon selects nothing
    e.set_tool("select");
    assert_eq!(
        e.group_click("bonds") & mzdraw::editor::TOOL,
        mzdraw::editor::TOOL
    );
    assert_eq!(e.tool.name(), "bond:1");
    assert_eq!(e.group_click("bonds"), 0);
    assert_eq!(e.group_click("atoms"), 0);
    assert_eq!(e.tool.name(), "bond:1");
    e.set_tool("bond:wavy");
    e.set_tool("select");
    e.group_click("bonds");
    assert_eq!(e.tool.name(), "bond:wavy");
    // pressed: a member not in view on its own, or a tool the group owns
    assert_eq!(e.layout.pressed("bond:wavy"), ["bonds"]);
    assert!(e.layout.pressed("bond:2").is_empty() && e.layout.pressed("atom:N").is_empty());
    assert_eq!(e.layout.pressed("atom:Se"), ["atoms"]);
    // the grid lists and the keys of each palette
    let mut l = Layout::default();
    let a: serde_json::Value = serde_json::from_str(&l.arranged_json(1280.0, 720.0, &[])).unwrap();
    let grid: Vec<(String, bool)> = a["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["group"].is_string())
        .map(|s| {
            (
                s["group"].as_str().unwrap().to_string(),
                s["grid"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        grid,
        [
            ("bonds".into(), true),
            ("rings".into(), true),
            ("atoms".into(), true),
            ("charges".into(), false),
            ("objects".into(), false),
            ("text".into(), false)
        ]
    );
    let keys = |id: &str| {
        let p = a["palettes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap();
        [p["next"].clone(), p["prev"].clone(), p["across"].clone()]
    };
    assert_eq!(keys("tools"), ["ArrowDown", "ArrowUp", "ArrowRight"]);
    assert_eq!(keys("file"), ["ArrowRight", "ArrowLeft", "ArrowDown"]);
    assert_eq!(keys("structure"), ["ArrowDown", "ArrowUp", "ArrowLeft"]);
    // the list of slots from the cache is the one a fresh build writes, and a face that changes is not served from it
    let fresh: serde_json::Value = serde_json::from_str(&l.slots_json()).unwrap();
    assert_eq!(fresh, a["slots"]);
    l.note_tool("bond:hash");
    let b: serde_json::Value = serde_json::from_str(&l.arranged_json(1280.0, 720.0, &[])).unwrap();
    assert_eq!(b["slots"][3]["face"], "bond:hash");
}

/// The sizes of a page where every side group is open and tall (a list that grows, a section opened), as the page measures them.
fn tall_sizes(open: bool) -> Vec<(String, f64, f64)> {
    let mut s = sizes();
    for e in s.iter_mut().filter(|e| e.1 == 280.0) {
        e.2 = if open { 400.0 } else { 40.0 };
    }
    s
}

/// Shows the six side groups the viewport hides (a tablet or a phone keeps them in a drawer).
fn show_sides(l: &mut Layout, w: f64, h: f64) {
    for id in ["structure", "style", "data", "annotation", "check", "keys"] {
        if rect(&l.arrange(w, h, &[]).0, id).hidden {
            assert!(l.toggle(id, "hidden"));
        }
    }
}

#[test]
fn side_groups_never_overlap_at_the_supported_viewports_open_or_collapsed() {
    for (w, h) in [
        (390.0, 844.0),
        (768.0, 1024.0),
        (1280.0, 800.0),
        (2000.0, 1130.0),
    ] {
        for open in [true, false] {
            let mut l = Layout::default();
            show_sides(&mut l, w, h);
            let (r, area) = l.arrange(w, h, &tall_sizes(open));
            let shown: Vec<&Rect> = r.iter().filter(|r| !r.hidden).collect();
            assert_eq!(shown.len(), mzdraw::palettes::PALETTES.len());
            for (i, a) in shown.iter().enumerate() {
                assert!(
                    a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= w && a.y + a.h <= h,
                    "{} inside {w}x{h}",
                    a.id
                );
                for b in &shown[i + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(
                        apart,
                        "{w}x{h} open={open}: {} over {} {:?}",
                        a.id,
                        b.id,
                        shown
                            .iter()
                            .filter(|r| r.dock == Dock::Right)
                            .map(|r| (r.id.clone(), r.x, r.y, r.w, r.h, r.capped))
                            .collect::<Vec<_>>()
                    );
                }
            }
            // the canvas keeps a free area (the panels are cut, not the canvas)
            assert!(area[2] > 0.0 && area[3] > 0.0, "{w}x{h}: {area:?}");
            // a cut panel is a side group, keeps its title's height at least, and says so
            for r in shown.iter().filter(|r| r.capped) {
                assert!(
                    ["structure", "style", "data", "annotation", "check", "keys"]
                        .contains(&r.id.as_str())
                );
                assert!(r.h >= 24.0);
            }
        }
    }
    // a phone cuts the tall panels; a wide page wraps them into a second column instead, uncut
    let mut l = Layout::default();
    show_sides(&mut l, 390.0, 844.0);
    assert!(l
        .arrange(390.0, 844.0, &tall_sizes(true))
        .0
        .iter()
        .any(|r| r.capped));
    assert!(l
        .arrange(2000.0, 1130.0, &tall_sizes(true))
        .0
        .iter()
        .all(|r| !r.capped));
}

#[test]
fn a_cut_panel_grows_back_when_the_room_comes_back() {
    let mut l = Layout::default();
    show_sides(&mut l, 390.0, 844.0);
    let cut = l.arrange(390.0, 844.0, &tall_sizes(true)).0;
    assert!(cut.iter().any(|r| r.capped));
    let back = l.arrange(390.0, 844.0, &tall_sizes(false)).0;
    assert!(back.iter().all(|r| !r.capped), "40 px panels need no cut");
}

/// Sizes as the page measures them with the side groups of `side_h` pixels: the general tools palette is 98 x 362 (two columns of eight
/// places of 44 px and its frame; it is never cut), the groups of the top bar 132 x 44, the side groups 280 wide.
fn sized(side_h: f64) -> Vec<(String, f64, f64)> {
    let mut s = sizes();
    for e in s.iter_mut() {
        if e.0 == "tools" {
            (e.1, e.2) = (98.0, 362.0);
        } else if e.1 == 280.0 {
            e.2 = side_h;
        }
    }
    s
}

/// Every pair of shown palettes apart, every one inside the viewport; the failing pair is named.
fn check_apart(r: &[Rect], w: f64, h: f64, what: &str) {
    let shown: Vec<&Rect> = r.iter().filter(|r| !r.hidden).collect();
    for (i, a) in shown.iter().enumerate() {
        assert!(
            a.x >= -0.001 && a.y >= -0.001 && a.x + a.w <= w + 0.001 && a.y + a.h <= h + 0.001,
            "{what} {w}x{h}: {} leaves the viewport ({},{} {}x{})",
            a.id,
            a.x,
            a.y,
            a.w,
            a.h
        );
        for b in &shown[i + 1..] {
            let apart = a.x + a.w <= b.x + 0.001
                || b.x + b.w <= a.x + 0.001
                || a.y + a.h <= b.y + 0.001
                || b.y + b.h <= a.y + 0.001;
            assert!(
                apart,
                "{what} {w}x{h}: {} ({},{} {}x{}) over {} ({},{} {}x{})",
                a.id, a.x, a.y, a.w, a.h, b.id, b.x, b.y, b.w, b.h
            );
        }
    }
}

const SIDES: [&str; 6] = ["structure", "style", "data", "annotation", "check", "keys"];

/// A layout with the palettes of `set` put as that set says, at a viewport.
fn laid(set: &str, w: f64, h: f64) -> Layout {
    let mut l = Layout::default();
    let (r, _) = l.arrange(w, h, &[]);
    let hidden = |id: &str| r.iter().find(|x| x.id == id).unwrap().hidden;
    match set {
        "default" => {}
        "all" | "collapsed" | "float" | "redocked" => {
            for id in SIDES {
                if hidden(id) {
                    l.toggle(id, "hidden");
                }
            }
            if set == "collapsed" {
                for id in SIDES {
                    l.toggle(id, "collapsed");
                }
            }
        }
        _ => unreachable!(),
    }
    l
}

#[test]
fn property_no_two_palettes_overlap_and_all_stay_inside_for_any_viewport_and_set() {
    let ws = [
        320.0, 390.0, 480.0, 568.0, 700.0, 768.0, 844.0, 1024.0, 1280.0, 1600.0, 2000.0, 2400.0,
    ];
    let hs = [
        320.0, 390.0, 480.0, 600.0, 700.0, 800.0, 844.0, 1024.0, 1130.0, 1400.0,
    ];
    let (mut checked, mut skipped) = (0, Vec::<String>::new());
    for &w in &ws {
        for &h in &hs {
            for set in ["default", "all", "collapsed", "float", "redocked"] {
                for side_h in [40.0f64, 120.0, 400.0] {
                    let mut l = laid(set, w, h);
                    // the page's own cap on an open side group (mzdraw.css): max(120 px, a third of what is left of the height)
                    let mut sz = sized(side_h.min(120.0f64.max((h - 280.0) / 3.0)));
                    let (r, _) = l.arrange(w, h, &sz);
                    // docked on a row (a phone) the tools palette is measured as a row: 370 x 106
                    if rect(&r, "tools").horizontal {
                        for e in sz.iter_mut().filter(|e| e.0 == "tools") {
                            (e.1, e.2) = (370.0, 106.0);
                        }
                    }
                    let (r, _) = l.arrange(w, h, &sz);
                    if set == "float" || set == "redocked" {
                        // drag some palettes: onto the middle of the page, or to the right edge
                        let ids: Vec<(String, f64, f64)> = r
                            .iter()
                            .filter(|x| !x.hidden)
                            .map(|x| (x.id.clone(), x.x + 3.0, x.y + 3.0))
                            .collect();
                        for (id, px, py) in ids.iter().step_by(3) {
                            if l.press(id, *px, *py) {
                                let (tx, ty) = if set == "float" {
                                    (w * 0.5, h * 0.5)
                                } else {
                                    (w - 1.0, h * 0.4)
                                };
                                l.drag(tx, ty);
                                l.release(tx, ty);
                            }
                        }
                    }
                    let (r, _) = l.arrange(w, h, &sz);
                    let what = format!("{set} side_h={side_h}");
                    // the cases with nothing to assert, listed by the test: the page is too short for the general tools palette (362 px, never cut) under the
                    // rows of the top bar, or for the palettes of an edge even with the side groups cut to their title line (see `infeasible`)
                    let top = r
                        .iter()
                        .filter(|x| !x.hidden && x.dock == Dock::Top)
                        .map(|x| x.y + x.h)
                        .fold(0.0, f64::max);
                    if (!rect(&r, "tools").horizontal && h - top < 362.0) || infeasible(&r, w, h) {
                        skipped.push(format!("{w}x{h} {what}"));
                        continue;
                    }
                    check_apart(&r, w, h, &what);
                    checked += 1;
                }
            }
        }
    }
    eprintln!("checked {checked}, skipped {}: {skipped:?}", skipped.len());
    assert_eq!(checked + skipped.len(), ws.len() * hs.len() * 5 * 3);
    // only a page shorter than the top rows and the tools palette (about 424 px) is skipped: every case that is at least 430 px high is checked
    assert!(
        skipped.iter().all(|c| {
            let h: f64 = c
                .split(' ')
                .next()
                .unwrap()
                .split('x')
                .nth(1)
                .unwrap()
                .parse()
                .unwrap();
            h < 430.0
        }),
        "{skipped:?}"
    );
}

#[test]
fn a_keyboard_move_is_let_go_when_the_focus_leaves_and_then_lies_beside_what_it_overlapped() {
    let mut l = Layout::default();
    l.arrange(1280.0, 720.0, &sizes());
    l.key("edit", "enter", false);
    let (r, _) = l.arrange(1280.0, 720.0, &[]);
    assert_eq!(
        (rect(&r, "edit").x, rect(&r, "edit").y),
        (264.0, 0.0),
        "kept where it is while held"
    );
    assert!(l.settle());
    assert!(!l.settle(), "nothing left to let go");
    let (r, _) = l.arrange(1280.0, 720.0, &[]);
    check_apart(&r, 1280.0, 720.0, "after the settle");
    assert_eq!(rect(&r, "edit").dock, Dock::Float);
}

#[test]
fn a_floating_palette_with_no_free_place_is_laid_out_in_the_right_column_and_floats_again_when_there_is_room(
) {
    // short pages: the side groups fill the right columns, the strip beside them is narrower than a group, and the groups dropped on the
    // middle of the page find no place of their own
    let mut forced_somewhere = false;
    for (w, h) in [(844.0, 320.0), (700.0, 480.0), (844.0, 480.0)] {
        let mut l = laid("float", w, h);
        // the tools palette as a small one (44 x 88): the page is short, the case is about the side groups
        let mut sz = sized(120.0);
        for e in sz.iter_mut().filter(|e| e.0 == "tools") {
            (e.1, e.2) = (44.0, 88.0);
        }
        let ids: Vec<(String, f64, f64)> = l
            .arrange(w, h, &sz)
            .0
            .iter()
            .filter(|x| !x.hidden)
            .map(|x| (x.id.clone(), x.x + 3.0, x.y + 3.0))
            .collect();
        // every third palette is dropped on the middle of the page
        for (id, px, py) in ids.iter().step_by(3) {
            if l.press(id, *px, *py) {
                l.drag(w * 0.5, h * 0.5);
                l.release(w * 0.5, h * 0.5);
            }
        }
        let (r, _) = l.arrange(w, h, &sz);
        check_apart(&r, w, h, "no free place");
        // the same layout, twice: deterministic
        assert_eq!(l.arrange(w, h, &sz).0, r);
        for p in l.palettes().iter().filter(|p| p.dock == Dock::Float) {
            // the stored place is untouched; a palette laid out in the right column says so
            let shown = rect(&r, &p.id);
            forced_somewhere |= shown.dock == Dock::Right;
            // on a page with room it floats again
            let (big, _) = l.arrange(2400.0, 1400.0, &sz);
            assert_eq!(rect(&big, &p.id).dock, Dock::Float);
            check_apart(&big, 2400.0, 1400.0, "with room");
            l.arrange(w, h, &sz);
        }
    }
    assert!(
        forced_somewhere,
        "a case where a floating palette has no place of its own"
    );
}

#[test]
fn many_floating_palettes_dropped_on_one_spot_of_a_big_page_are_placed_apart() {
    // every palette dropped on the same spot of a 2400 x 1400 page: they are put beside each other (flush against their neighbours); the 8 px grid scan
    // is only the fallback when no such place is free, so a drag does not pay for it
    let (w, h) = (2400.0, 1400.0);
    let mut l = Layout::default();
    show_sides(&mut l, w, h);
    let sz = sized(373.0);
    let ids: Vec<(String, f64, f64)> = l
        .arrange(w, h, &sz)
        .0
        .iter()
        .filter(|x| !x.hidden)
        .map(|x| (x.id.clone(), x.x + 3.0, x.y + 3.0))
        .collect();
    for (id, px, py) in &ids {
        if l.press(id, *px, *py) {
            l.drag(w * 0.5, h * 0.5);
            l.release(w * 0.5, h * 0.5);
        }
    }
    // twenty layouts of the worst crowd: apart every time (no wall-clock bound: the cost is the candidates of the neighbours, not the grid)
    for _ in 0..20 {
        let (r, _) = l.arrange(w, h, &[]);
        check_apart(&r, w, h, "worst case");
    }
}

/// A layout no arrangement can keep apart: the rows of the top and bottom fill the height, or the palettes of an edge, the side groups cut
/// to 24 px, need more height than the columns that fit beside 240 px of canvas give.
fn infeasible(r: &[Rect], w: f64, h: f64) -> bool {
    let rows = |d: Dock| -> f64 {
        r.iter()
            .filter(|x| !x.hidden && x.dock == d)
            .map(|x| if d == Dock::Top { x.y + x.h } else { h - x.y })
            .fold(0.0, f64::max)
    };
    let room = h - rows(Dock::Top) - rows(Dock::Bottom);
    let width = |d: Dock| -> f64 {
        r.iter()
            .filter(|x| !x.hidden && x.dock == d)
            .map(|x| x.w)
            .fold(0.0, f64::max)
    };
    let need = |d: Dock| -> f64 {
        r.iter()
            .filter(|x| !x.hidden && x.dock == d)
            .map(|x| {
                if SIDES.contains(&x.id.as_str()) {
                    24.0f64.min(x.h)
                } else {
                    x.h
                }
            })
            .sum()
    };
    let cols = |d: Dock, other: f64| ((w - other - 240.0) / width(d).max(1.0)).floor().max(1.0);
    room <= 0.0
        || need(Dock::Left) > room * cols(Dock::Left, 0.0)
        || need(Dock::Right) > room * cols(Dock::Right, width(Dock::Left))
}

#[test]
fn the_places_along_the_tools_palette_follow_the_room() {
    use mzdraw::tool_groups::{rows_for, ROWS, SLOTS};
    // a tall room keeps the two columns of eight; a shorter one gets the fewest columns that fit, evened out
    for (room, rows) in [
        (2000.0, 8),
        (372.0, 8),
        (371.0, 6),
        (336.0, 6),
        (328.0, 6),
        (284.0, 6),
        (283.0, 4),
        (258.0, 4),
        (196.0, 4),
        (195.0, 3),
        (152.0, 3),
        (151.0, 2),
        (10.0, 2),
        (0.0, 2),
        (-5.0, 2),
        (f64::NAN, 2),
        (f64::INFINITY, 2),
    ] {
        assert_eq!(rows_for(room), rows, "room {room}");
    }
    for room in 0..2000 {
        let rows = rows_for(f64::from(room));
        assert!((2..=ROWS).contains(&rows));
        // the column fits the room wherever more than the least fits, with the frame of the palette
        if rows > 2 {
            assert!(rows as f64 * 44.0 + 20.0 <= f64::from(room), "room {room}");
        }
        // no column more than the fewest that hold every place
        let columns = SLOTS.len().div_ceil(rows);
        assert!((columns - 1) * rows < SLOTS.len());
    }
    // the answer for the page: a phone in landscape (844x390, 700x320) with the palettes as the page measures them on a finger
    let rows_at = |l: &mut Layout, w: f64, h: f64, sizes: &[(String, f64, f64)]| {
        let a: serde_json::Value = serde_json::from_str(&l.arranged_json(w, h, sizes)).unwrap();
        a["rows"].as_u64().unwrap()
    };
    let measured = |tools: (f64, f64)| -> Vec<(String, f64, f64)> {
        vec![
            ("tools".into(), tools.0, tools.1),
            ("file".into(), 282.0, 62.0),
            ("history".into(), 106.0, 62.0),
            ("edit".into(), 62.0, 62.0),
            ("view".into(), 150.0, 62.0),
        ]
    };
    let mut l = Layout::default();
    assert_eq!(rows_at(&mut l, 1280.0, 800.0, &measured((106.0, 370.0))), 8);
    assert_eq!(rows_at(&mut l, 844.0, 390.0, &measured((106.0, 370.0))), 6);
    // the page measures the palette again with the new rows: the answer does not move (it depends on the room, not on the palette)
    assert_eq!(rows_at(&mut l, 844.0, 390.0, &measured((150.0, 282.0))), 6);
    assert_eq!(rows_at(&mut l, 700.0, 320.0, &measured((150.0, 282.0))), 4);
    assert_eq!(rows_at(&mut l, 700.0, 320.0, &measured((194.0, 194.0))), 4);
    // the band where the fixed column of eight (370 px on a finger, under a top row of 62) left the page: page heights up to 433
    // get three columns of six, from 434 the eight fit again (62 + 20 + 8 x 44 = 434)
    for (w, h, rows) in [
        (900.0, 400.0, 6),
        (900.0, 420.0, 6),
        (1024.0, 433.0, 6),
        (1024.0, 434.0, 8),
        (900.0, 450.0, 8),
        (1024.0, 500.0, 8),
    ] {
        assert_eq!(
            rows_at(&mut l, w, h, &measured((106.0, 370.0))),
            rows,
            "{w}x{h}"
        );
        // the palette of that many rows (44 px a place, 18 px around on a finger) ends inside the page
        assert!(62.0 + rows as f64 * 44.0 + 18.0 <= h, "{w}x{h}");
    }
    // a palette that lies (a page narrower than 600 px puts it along the top; so does a floating row palette) follows the width
    assert_eq!(rows_for(360.0), 6);
    let mut narrow = Layout::default();
    let a: serde_json::Value =
        serde_json::from_str(&narrow.arranged_json(360.0, 640.0, &measured((282.0, 150.0))))
            .unwrap();
    let tools = a["palettes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "tools")
        .unwrap();
    assert_eq!(
        (tools["horizontal"].clone(), a["rows"].clone()),
        (true.into(), 6.into())
    );
    assert_eq!(
        rows_at(&mut narrow, 568.0, 320.0, &measured((370.0, 106.0))),
        8
    );
    // a floating palette that stands has the whole height of the page, whatever the rows of palettes at the top
    let float = |orient: &str| {
        Layout::read(&serde_json::json!({"palettes": [{"id": "tools", "dock": "float", "x": 200, "y": 0, "orient": orient}]})).unwrap()
    };
    let mut f = float("v");
    assert_eq!(
        rows_at(&mut f, 844.0, 390.0, &measured((106.0, 370.0))),
        8,
        "390 px hold the eight places (372 needed)"
    );
    assert_eq!(rows_at(&mut f, 844.0, 371.0, &measured((106.0, 370.0))), 6);
    assert_eq!(rows_at(&mut f, 844.0, 250.0, &measured((106.0, 370.0))), 4);
    // a floating palette that lies follows the width of the page
    let mut f = float("h");
    assert_eq!(rows_at(&mut f, 844.0, 250.0, &measured((370.0, 106.0))), 8);
    assert_eq!(rows_at(&mut f, 300.0, 600.0, &measured((370.0, 106.0))), 6);
    // and the palette of that many rows stands clear of the top row and inside the page
    let (rects, area) = l.arrange(700.0, 320.0, &measured((194.0, 194.0)));
    let tools = rects.iter().find(|r| r.id == "tools").unwrap();
    assert!(tools.y >= 62.0 && tools.y + tools.h <= 320.0 && area[2] >= 240.0);
    // back on a tall page the two columns of eight are back
    assert_eq!(rows_at(&mut l, 1280.0, 800.0, &measured((194.0, 194.0))), 8);
}
