//! The shortcuts as a setting (arch-std-06): one table of commands, the shortcuts of one key turned off, a key moved to another
//! chord, conflicts refused, the settings file written back with the same bytes. Synthetic structures only.

use mzdraw::editor::{ALT, CTRL, SHIFT};
use mzdraw::shortcuts::{chord_text, parse_chord, Shortcuts, COMMANDS, RESERVED};
use mzdraw::Editor;
use serde_json::{json, Value};

/// An editor with a drawing, the pointer over an atom, over a bond or over nothing: the three places a key is read in.
fn scene(over: &str) -> Editor {
    let mut e = Editor::default();
    e.import("CCC(C)O").unwrap();
    e.set_tool("select");
    match over {
        "atom" => e.over.hover_atom = Some(e.doc().atoms[0].id),
        "bond" => e.over.hover_bond = Some(e.doc().bonds[0].id),
        _ => {}
    }
    e
}

/// What an editor shows after a key: the document, the tool, the live line, the error, the selection.
fn after(e: &Editor) -> (String, String, String, &'static str, usize) {
    (
        e.doc().to_json(),
        e.tool.name(),
        e.said.0.to_string(),
        e.error,
        e.over.sel_atoms.len(),
    )
}

#[test]
fn the_table_has_one_command_per_chord_and_holds_every_hover_key() {
    // no chord twice, no id twice, none of them a chord the browser keeps
    let mut chords: Vec<String> = Vec::new();
    for c in COMMANDS {
        chords.push(chord_text(c.key, c.mods));
        chords.extend(c.also.iter().map(|a| chord_text(a.0, a.1)));
    }
    let mut once = chords.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), chords.len(), "a chord is in the table twice");
    let mut ids: Vec<&str> = COMMANDS.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), COMMANDS.len());
    assert!(chords.iter().all(|c| !RESERVED.contains(&c.as_str())));
    // every key of the table of hover keys is the chord of a command (the sign `=` is one chord with or without Shift)
    for h in mzdraw::hotkeys::TABLE {
        let mods = if h.shift { SHIFT } else { 0 } | if h.alt { ALT } else { 0 };
        let (key, mods) = parse_chord(&chord_text(h.key, mods)).unwrap();
        assert!(
            chords.contains(&chord_text(&key, mods)),
            "the hover key {} has no command",
            chord_text(&key, mods)
        );
    }
    // a chord is read back as it is written, in any order and case of its modifiers
    for c in &chords {
        let (k, m) = parse_chord(c).unwrap_or_else(|| panic!("{c}"));
        assert_eq!(&chord_text(&k, m), c);
    }
    assert_eq!(parse_chord("shift+ctrl+k"), parse_chord("Ctrl+Shift+K"));
    assert_eq!(parse_chord("Cmd+Z"), parse_chord("Ctrl+Z"));
    assert_eq!(parse_chord("+"), parse_chord("Plus"));
    assert_eq!(parse_chord("Alt++"), parse_chord("Alt+Plus"));
    assert_eq!(parse_chord("Shift+="), parse_chord("Equal"));
    for bad in [
        "",
        "Ctrl+",
        "Hyper+K",
        "Enter",
        "Ctrl+Enter",
        "KK",
        "Ctrl+Alt",
    ] {
        assert!(parse_chord(bad).is_none(), "{bad}");
    }
}

#[test]
fn the_default_map_changes_nothing_and_a_moved_key_does_what_the_default_key_does() {
    // every command of the table, in the three places a key is read: its default chord with the settings untouched, and a
    // fresh chord the map gives it, end in the same state (the document, the tool, the live line, the error, the selection)
    let fresh = ("j", CTRL | ALT);
    for c in COMMANDS {
        for over in ["atom", "bond", "none"] {
            let mut plain = scene(over);
            plain.key(c.key, c.mods);
            let mut moved = scene(over);
            moved
                .set(&format!(
                    "shortcuts.map.{}={}",
                    chord_text(fresh.0, fresh.1),
                    c.id
                ))
                .unwrap();
            moved.key(fresh.0, fresh.1);
            assert_eq!(after(&moved), after(&plain), "{} over {over}", c.id);
            // the default chord still works beside the new one
            let mut both = scene(over);
            both.set(&format!(
                "shortcuts.map.{}={}",
                chord_text(fresh.0, fresh.1),
                c.id
            ))
            .unwrap();
            both.key(c.key, c.mods);
            assert_eq!(after(&both), after(&plain), "{} over {over}", c.id);
        }
    }
    // the fresh chord does nothing without the map
    let mut e = scene("atom");
    let before = after(&e);
    assert_eq!(e.key(fresh.0, fresh.1), 0);
    assert_eq!(after(&e), before);
}

#[test]
fn single_keys_off_turns_every_shortcut_of_one_key_off_and_leaves_the_others() {
    let mut e = scene("none");
    e.set("shortcuts.single_keys=false").unwrap();
    assert_eq!(e.get("shortcuts.single_keys").as_deref(), Some("false"));
    let start = after(&e);
    // c, 1, w, Shift+W, a ring key, the carbonyl key: nothing, and the browser keeps the key (no flag)
    for (key, mods) in [
        ("c", 0),
        ("1", 0),
        ("w", 0),
        ("W", SHIFT),
        ("r", 0),
        ("=", 0),
        ("e", 0),
        ("+", SHIFT),
    ] {
        assert_eq!(e.key(key, mods), 0, "{key}");
        assert_eq!(after(&e), start, "{key}");
    }
    // over an atom too: the hover keys of one key are off
    let mut over = scene("atom");
    over.set("shortcuts.single_keys=false").unwrap();
    let start = after(&over);
    for key in ["n", "m", "r", "="] {
        over.key(key, 0);
        assert_eq!(after(&over), start, "{key}");
    }
    // Ctrl+Z, Ctrl+A, the Alt keys and the keys of the interface stay
    let mut e = scene("atom");
    e.key("n", 0);
    let changed = e.doc().to_json();
    e.set("shortcuts.single_keys=false").unwrap();
    e.key("z", CTRL);
    assert_ne!(e.doc().to_json(), changed, "Ctrl+Z still undoes");
    e.key("o", ALT);
    assert_eq!(e.doc().atoms.len(), 6, "Alt+O still sprouts an oxygen");
    e.key("a", CTRL);
    assert!(!e.over.sel_atoms.is_empty());
    e.key("Escape", 0);
    assert!(
        e.over.sel_atoms.is_empty(),
        "Escape is no shortcut of one key"
    );
    // the letter of an element typed into the atom that has the keyboard focus stays: it is the text of that atom
    let mut e = scene("none");
    e.set("shortcuts.single_keys=false").unwrap();
    let a = e.doc().atoms[0].id;
    e.over.focus = Some(a);
    e.key("n", 0);
    assert_eq!(e.doc().atom(a).unwrap().el, "N");
    // any other key of one key does nothing on the focused atom
    let now = e.doc().to_json();
    e.key("+", 0);
    assert_eq!(e.doc().to_json(), now);
    // back on
    e.set("shortcuts.single_keys=true").unwrap();
    e.key("+", 0);
    assert_ne!(e.doc().to_json(), now);
    // a text being edited takes its letters whatever the setting
    let mut e = Editor::default();
    e.set("shortcuts.single_keys=false").unwrap();
    e.set("shortcuts.map.N=").unwrap();
    e.session
        .replay(r#"[{"op":"obj.add","t":"text","x":0,"y":0,"text":"a"}]"#)
        .unwrap();
    e.over.sel_objs = vec![e.doc().objects[0].id];
    e.text_open();
    assert!(e.text_editing());
    e.key("n", 0);
    e.key("Enter", CTRL);
    e.text_close();
    assert!(
        e.doc().objects[0].text.contains('n'),
        "{}",
        e.doc().objects[0].text
    );
}

#[test]
fn a_key_is_moved_taken_away_and_given_back() {
    // Ctrl+Alt+N picks the nitrogen (the remap of the prompt): over nothing the atom tool, over an atom its element
    let mut e = scene("none");
    e.set("shortcuts.map.Ctrl+Alt+N=element.N").unwrap();
    assert_eq!(
        e.get("shortcuts.map.ctrl+alt+n").as_deref(),
        Some("element.N")
    );
    e.key("n", CTRL | ALT);
    assert_eq!(e.tool.name(), "atom:N");
    let mut e = scene("atom");
    e.set("shortcuts.map.Ctrl+Alt+N=element.N").unwrap();
    e.key("n", CTRL | ALT);
    assert_eq!(e.doc().atoms[0].el, "N");
    // N given to the erase tool: nitrogen keeps Ctrl+Alt+N, so nothing is lost and the map is taken
    e.set("shortcuts.map.N=tool.erase").unwrap();
    e.over.hover_atom = None;
    e.key("n", 0);
    assert_eq!(e.tool.name(), "erase");
    // a key taken away by name does nothing
    e.set("shortcuts.map.E=").unwrap();
    e.set_tool("select");
    assert_eq!(e.key("e", 0), 0);
    assert_eq!(e.tool.name(), "select");
    // `default` gives a chord back
    e.set("shortcuts.map.E=default").unwrap();
    e.key("e", 0);
    assert_eq!(e.tool.name(), "erase");
    assert_eq!(e.get("shortcuts.map.E"), None);
    // the list for the page says the chords that reach each command now
    let list: Value = serde_json::from_str(&e.shortcuts.json()).unwrap();
    let row = |id: &str| {
        (list["commands"].as_array().unwrap().iter())
            .find(|r| r["id"] == id)
            .cloned()
            .unwrap()
    };
    assert_eq!(row("element.N")["default"], json!(["N"]));
    assert_eq!(row("element.N")["keys"], json!(["Ctrl+Alt+N"]));
    assert_eq!(row("tool.erase")["keys"], json!(["E", "N"]));
    assert_eq!(row("redo")["default"], json!(["Ctrl+Shift+Z", "Ctrl+Y"]));
}

#[test]
fn conflicts_reserved_chords_and_what_is_no_command_are_refused_with_the_chord() {
    let mut e = scene("none");
    let before = e.settings_json();
    let refused = |e: &mut Editor, setting: &str, chord: &str| {
        assert_eq!(e.set(setting), Err("error.draw2.shortcut"), "{setting}");
        assert_eq!(e.shortcut_refused, chord, "{setting}");
    };
    // two commands on one chord: N to the erase tool would leave nitrogen with no key at all
    refused(&mut e, "shortcuts.map.N=tool.erase", "N");
    // a chord the browser keeps, a chord that is none, a command that is none, a word that is no switch
    refused(&mut e, "shortcuts.map.Ctrl+W=undo", "Ctrl+W");
    refused(&mut e, "shortcuts.map.Ctrl+C=undo", "Ctrl+C");
    refused(&mut e, "shortcuts.map.Enter=undo", "Enter");
    refused(&mut e, "shortcuts.map.Ctrl+Alt+K=fly", "Ctrl+Alt+K");
    refused(&mut e, "shortcuts.single_keys=maybe", "maybe");
    assert_eq!(e.set("shortcuts.speed=3"), Err("error.draw2.set"));
    assert_eq!(e.settings_json(), before, "a refusal changes nothing");
    // on load: the same refusals; the same chord in two spellings is two commands on one chord
    for (file, chord) in [
        (json!({"map": {"N": "tool.erase"}}), "N"),
        (
            json!({"map": {"Ctrl+K": "undo", "ctrl+k": "redo"}}),
            "ctrl+k",
        ),
        (json!({"map": {"Ctrl+T": "undo"}}), "Ctrl+T"),
        (json!({"map": {"Ctrl+Alt+K": 5}}), "Ctrl+Alt+K"),
        (json!({"single_keys": "no"}), "single_keys"),
    ] {
        let text = json!({"format": "mzdraw-settings/1", "shortcuts": file}).to_string();
        let mut e = Editor::default();
        assert_eq!(e.set_style(&text), Err("error.draw2.shortcut"), "{text}");
        assert_eq!(e.shortcut_refused, chord, "{text}");
        assert_eq!(e.shortcuts, Shortcuts::default());
        // a file kept in the browser: the section is dropped with its note, the rest is taken
        let (_, notes) = e.set_style_stored_notes(&text).unwrap();
        assert_eq!(notes, vec!["error.draw2.shortcut"]);
        assert_eq!(e.shortcuts, Shortcuts::default());
    }
    // a map that settles it is taken whole, in any order of its keys
    let ok = json!({"format": "mzdraw-settings/1", "shortcuts": {"map": {"N": "tool.erase", "Ctrl+Alt+N": "element.N"}}});
    let mut e = Editor::default();
    e.set_style(&ok.to_string()).unwrap();
    e.key("n", 0);
    assert_eq!(e.tool.name(), "erase");
}

#[test]
fn the_settings_file_keeps_the_section_with_the_same_bytes_and_its_unknown_keys() {
    // nothing set: the file has no section
    let e = Editor::default();
    assert!(!e.settings_json().contains("shortcuts"));
    // set key by key, the file written, read by another editor, written again: the same bytes; the map in the order of the chords
    let mut e = Editor::default();
    for s in [
        "shortcuts.map.N=",
        "shortcuts.single_keys=off",
        "shortcuts.map.ctrl+alt+k=tool.arrow",
        "shortcuts.map.Alt+Shift+J=undo",
    ] {
        e.set(s).unwrap();
    }
    let file = e.settings_json();
    let v: Value = serde_json::from_str(&file).unwrap();
    assert_eq!(
        v["shortcuts"],
        json!({"single_keys": false, "map": {"Alt+Shift+J": "undo", "Ctrl+Alt+K": "tool.arrow", "N": ""}})
    );
    let mut other = Editor::default();
    other.set_style(&file).unwrap();
    assert_eq!(other.settings_json(), file);
    assert_eq!(other.shortcuts, e.shortcuts);
    // a key of the section that this version does not know is kept and written back
    let newer = json!({"format": "mzdraw-settings/1", "shortcuts": {"profile": "left-hand", "single_keys": false}});
    let mut e = Editor::default();
    e.set_style(&newer.to_string()).unwrap();
    let back: Value = serde_json::from_str(&e.settings_json()).unwrap();
    assert_eq!(back["shortcuts"], newer["shortcuts"]);
    // a file without the section puts the keys back to their defaults
    e.set_style(r#"{"format":"mzdraw-settings/1"}"#).unwrap();
    assert_eq!(e.shortcuts, Shortcuts::default());
    // the schema lists the commands with their default chords
    let schema: Value = serde_json::from_str(&mzdraw::settings::schema_json()).unwrap();
    let rows = schema["shortcuts"]["commands"].as_array().unwrap();
    assert_eq!(rows.len(), COMMANDS.len());
    assert_eq!(
        rows[0],
        json!({"id": "undo", "default": ["Ctrl+Z"], "keys": ["Ctrl+Z"]})
    );
    assert!(schema["shortcuts"]["reserved"]
        .as_array()
        .unwrap()
        .contains(&json!("Ctrl+W")));
}

#[test]
fn the_chords_of_one_command_are_set_at_once() {
    // the field of the page: all the chords of a command as one text
    let mut e = scene("none");
    assert_eq!(e.get("shortcuts.keys.element.N").as_deref(), Some("N"));
    assert_eq!(
        e.get("shortcuts.keys.redo").as_deref(),
        Some("Ctrl+Shift+Z Ctrl+Y")
    );
    // another chord in place of the default one: the default is taken away, the new one given
    e.set("shortcuts.keys.element.N=ctrl+alt+n").unwrap();
    assert_eq!(
        e.get("shortcuts.keys.element.N").as_deref(),
        Some("Ctrl+Alt+N")
    );
    assert_eq!(
        e.shortcuts.map(),
        [
            ("Ctrl+Alt+N".to_string(), "element.N".to_string()),
            ("N".to_string(), String::new())
        ]
    );
    assert_eq!(e.key("n", 0), 0);
    e.key("n", CTRL | ALT);
    assert_eq!(e.tool.name(), "atom:N");
    // both, with a comma between them; then the default alone: the map is empty again
    e.set("shortcuts.keys.element.N=N, Ctrl+Alt+N").unwrap();
    assert_eq!(
        e.get("shortcuts.keys.element.N").as_deref(),
        Some("N Ctrl+Alt+N")
    );
    e.set("shortcuts.keys.element.N=N").unwrap();
    assert!(e.shortcuts.map().is_empty());
    // no chord at all: the command has no key, said by name in the map
    e.set("shortcuts.keys.tool.erase=").unwrap();
    assert_eq!(e.get("shortcuts.keys.tool.erase").as_deref(), Some(""));
    e.set_tool("select");
    e.key("e", 0);
    assert_eq!(e.tool.name(), "select");
    // the freed key cannot go to another command while the erase tool has no key at all (two commands on one chord are never
    // settled silently): the erase tool gets another chord first, then E is free to give
    assert_eq!(
        e.set("shortcuts.keys.tool.arrow=Shift+A E"),
        Err("error.draw2.shortcut")
    );
    assert_eq!(e.shortcut_refused, "E");
    e.set("shortcuts.keys.tool.erase=Ctrl+Alt+E").unwrap();
    e.set("shortcuts.keys.tool.arrow=Shift+A E").unwrap();
    e.key("e", 0);
    assert_eq!(e.tool.name(), "arrow");
    e.key("e", CTRL | ALT);
    assert_eq!(e.tool.name(), "erase");
    // refused, nothing changed: the default chord of another command that would be left without a key, a chord the map gave to
    // another command, a chord the browser keeps, a text that is no chord, a command that is none
    let before = e.settings_json();
    for (setting, chord) in [
        ("shortcuts.keys.tool.select=V C", "C"),
        ("shortcuts.keys.undo=Ctrl+Z E", "E"),
        ("shortcuts.keys.undo=Ctrl+T", "Ctrl+T"),
        ("shortcuts.keys.undo=Ctrl+Z please", "please"),
        ("shortcuts.keys.fly=F", "fly"),
    ] {
        assert_eq!(e.set(setting), Err("error.draw2.shortcut"), "{setting}");
        assert_eq!(e.shortcut_refused, chord, "{setting}");
        assert_eq!(e.settings_json(), before, "{setting}");
    }
    // the erase tool takes its default back: E is the arrow's now, so that is two commands on one chord
    assert_eq!(
        e.set("shortcuts.keys.tool.erase=E"),
        Err("error.draw2.shortcut")
    );
    e.set("shortcuts.keys.tool.arrow=Shift+A").unwrap();
    e.set("shortcuts.keys.tool.erase=E").unwrap();
    assert!(e.shortcuts.map().is_empty(), "{:?}", e.shortcuts.map());
}

#[test]
fn the_menus_and_the_help_show_a_moved_key_as_it_is_now() {
    // the menu of an atom, without a map: the keys as the menu writes them
    let menu = |e: &mut Editor| -> Value {
        let a = e.doc().atoms[0].clone();
        let (x, y) = e.view.to_px(a.x, a.y);
        serde_json::from_str(&e.context_menu(x, y)).unwrap()
    };
    fn find<'a>(items: &'a Value, id: &str) -> Option<&'a Value> {
        for i in items.as_array()? {
            if i["id"] == id {
                return Some(i);
            }
            if let Some(hit) = find(&i["children"], id) {
                return Some(hit);
            }
        }
        None
    }
    let key = |m: &Value, id: &str| find(&m["items"], id).map(|i| i["key"].clone()).unwrap();
    let mut e = scene("none");
    let plain = menu(&mut e);
    assert_eq!(key(&plain, "atom.chg.plus"), json!("+"));
    assert_eq!(key(&plain, "atom.el.N"), json!("N"));
    assert_eq!(key(&plain, "hot.sprout.O"), json!("Alt+O"));
    assert_eq!(key(&plain, "hot.repeat"), json!("G"));
    // a map that touches none of the keys of the menu leaves the menu byte for byte
    e.set("shortcuts.keys.tool.arrow=Ctrl+Alt+J").unwrap();
    assert_eq!(menu(&mut e), plain);
    // moved, taken away, given a second chord: the first chord that reaches the command now, or no key
    for s in [
        "shortcuts.keys.tool.charge.plus=Ctrl+Alt+P",
        "shortcuts.keys.element.N=Ctrl+Alt+N N",
        "shortcuts.keys.sprout.O=",
        "shortcuts.keys.repeat=G Ctrl+Alt+G",
    ] {
        e.set(s).unwrap();
    }
    let moved = menu(&mut e);
    assert_eq!(key(&moved, "atom.chg.plus"), json!("Ctrl+Alt+P"));
    assert_eq!(
        key(&moved, "atom.el.N"),
        json!("N"),
        "its default chord is still the first"
    );
    assert_eq!(
        key(&moved, "hot.sprout.O"),
        Value::Null,
        "a command without a key shows none"
    );
    assert_eq!(key(&moved, "hot.repeat"), json!("G"));
    // what is no key of the map stays as written, and nothing else of the menu changes
    for id in [
        "edit.copy",
        "edit.cut",
        "edit.delete",
        "atom.chg.minus",
        "hot.sprout.N",
    ] {
        assert_eq!(key(&moved, id), key(&plain, id), "{id}");
    }
    let strip = |m: &Value| {
        let mut t = m.to_string();
        for k in [
            "\"key\":\"Ctrl+Alt+P\",",
            "\"key\":\"+\",",
            "\"key\":\"Alt+O\",",
        ] {
            t = t.replace(k, "");
        }
        t
    };
    assert_eq!(strip(&moved), strip(&plain));
    // the help: each row says the chords that reach its command now
    let rows = |text: String| -> Vec<Value> { serde_json::from_str(&text).unwrap() };
    let row = |v: &[Value], target: &str, k: &str, alt: bool| {
        (v.iter())
            .find(|r| {
                r["target"] == target && r["key"] == k && r["alt"] == alt && r["shift"] == false
            })
            .cloned()
            .unwrap()
    };
    let help = rows(mzdraw::hotkeys::help_json());
    assert_eq!(row(&help, "atom", "o", true)["keys"], json!(["Alt+O"]));
    assert_eq!(row(&help, "atom", "=", false)["keys"], json!(["Equal"]));
    assert_eq!(row(&help, "bond", "1", false)["keys"], json!(["1"]));
    let now = rows(mzdraw::hotkeys::help_json_with(&e.shortcuts));
    assert_eq!(row(&now, "atom", "o", true)["keys"], json!([]));
    assert_eq!(row(&now, "bond", "1", false)["keys"], json!(["1"]));
    e.set("shortcuts.keys.tool.bond.1=1 Ctrl+Alt+B").unwrap();
    let now = rows(mzdraw::hotkeys::help_json_with(&e.shortcuts));
    assert_eq!(
        row(&now, "bond", "1", false)["keys"],
        json!(["1", "Ctrl+Alt+B"])
    );
    // `moved`, the text the page draws in place of the default key: only on the rows of a command the map changed
    assert!(
        help.iter().all(|r| r.get("moved").is_none()),
        "no map, no such field"
    );
    assert_eq!(
        row(&now, "bond", "1", false)["moved"],
        json!("1, Ctrl+Alt+B")
    );
    assert_eq!(
        row(&now, "atom", "o", true)["moved"],
        json!(""),
        "no key at all"
    );
    assert!(row(&now, "bond", "2", false).get("moved").is_none());
    // apart from `keys` and `moved`, the rows are the rows of the table
    for (a, b) in help.iter().zip(&now) {
        let (mut a, mut b) = (a.clone(), b.clone());
        for k in ["keys", "moved"] {
            a.as_object_mut().unwrap().remove(k);
            b.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(a, b);
    }
}

#[test]
fn a_tooltip_names_the_key_as_the_settings_leave_it() {
    let mut e = scene("none");
    let tips = [
        "Select and move (V)",
        "Single bond (1)",
        "Reaction arrow: click, or drag for another length and direction (Shift+A)",
        "Abbreviation (Ph, Boc, ...) or R group (R1): choose or type",
        "Move here (M): a click on an empty spot brings the selection there",
        "Cyclopropane ring",
        "Delete (Del)",
    ];
    // without a map every text is as written
    for t in tips {
        assert_eq!(e.shortcuts.retitle(t), t);
    }
    // a key moved, a second chord given, a key taken away; the parentheses that are no key stay
    e.set("shortcuts.keys.tool.select=Ctrl+Alt+V").unwrap();
    e.set("shortcuts.keys.tool.bond.1=1 Ctrl+Alt+B").unwrap();
    e.set("shortcuts.keys.tool.arrow=").unwrap();
    assert_eq!(e.shortcuts.retitle(tips[0]), "Select and move (Ctrl+Alt+V)");
    assert_eq!(e.shortcuts.retitle(tips[1]), "Single bond (1, Ctrl+Alt+B)");
    assert_eq!(
        e.shortcuts.retitle(tips[2]),
        "Reaction arrow: click, or drag for another length and direction"
    );
    for t in &tips[3..] {
        assert_eq!(e.shortcuts.retitle(t), *t);
    }
}
