//! The numbers of the page that are choices, not layout: how far a view button and a notch of the wheel zoom, when the view is
//! fitted again, how long the page waits before it keeps the drawing and the settings, how long a typed entry may be and what a
//! typed entry means before the module judges it (`page/1`). The page asks; it holds none of
//! them (rule 2).

use crate::editor::Editor;

/// The factor of the button Zoom in, and of Zoom out.
pub const ZOOM_IN: f64 = 1.25;
pub const ZOOM_OUT: f64 = 0.8;
/// The factor of one notch of the wheel towards the drawing; away from it is its inverse.
pub const WHEEL: f64 = 1.1;
/// The pixels of one line of a sideways scroll that is told in lines (the unit 1 of a wheel event); one told in pages (the unit
/// 2) is the width of the canvas a page.
pub const WHEEL_LINE: f64 = 16.0;
/// Milliseconds after the last change before the page keeps the drawing (the autosave), and the settings.
pub const AUTOSAVE_MS: u32 = 1000;
pub const SETTINGS_MS: u32 = 500;
/// The view commands: buttons of the view palette that change the view and nothing of the drawing.
pub const VIEW_COMMANDS: [&str; 3] = ["zoom-in", "zoom-out", "fit"];
/// The longest text each typed entry of the page takes, in characters: the fields that pick a tool or run a command (`atom`,
/// `label`, `text`, `rotate`, `scale`), the name of a data row (what an SDF holds, `doc::MAX_DATA`) and the identifier of an
/// annotation. The module judges what is typed all the same; the limit only stops the typing.
pub const LIMITS: [(&str, usize); 7] = [
    ("atom", 3),
    ("label", 200),
    ("text", 200),
    ("rotate", 200),
    ("scale", 200),
    ("data.name", crate::doc::MAX_DATA.1),
    ("ann.identifier", 200),
];
/// The commands of the shortcut table (`shortcuts::COMMANDS`) whose keys the page forwards to `Editor::key` from anywhere on the
/// page that is no text entry, not only from the canvas: hiding every palette. Their keys are those of the table as the settings
/// have it now (`Shortcuts::chords`): a key map that moves the command moves the key.
pub const GLOBAL_COMMANDS: [&str; 1] = ["palettes.hide"];
/// The typed entries that run a command on the selection (the module says what it did, or why not); the others pick a tool.
pub const ARRANGE_FIELDS: [&str; 2] = ["rotate", "scale"];

/// What a typed entry of the page means: a line of text is taken as typed, anything else without the blanks around it; `None`
/// when nothing but blanks was typed (nothing is asked then).
pub fn typed_value(kind: &str, raw: &str) -> Option<String> {
    let v = if kind == "text" { raw } else { raw.trim() };
    (!v.trim().is_empty()).then(|| v.to_string())
}

/// The rows of data as typed in the page, made ready for the module to judge: a name without the blanks around it, a value
/// without carriage returns and without the empty lines at its end; a row with no name is a row taken away.
pub fn data_rows(raw: Vec<(String, String)>) -> Vec<(String, String)> {
    raw.into_iter()
        .map(|(k, v)| {
            let v = v.replace('\r', "");
            (k.trim().to_string(), v.trim_end_matches('\n').to_string())
        })
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// Lines typed in a box of the page (the evidence and the note of an annotation), as the module reads them: without the carriage
/// returns a browser or a pasted text may put at the ends of lines.
pub fn typed_lines(raw: &str) -> String {
    raw.replace('\r', "")
}

/// The choices of a colour list of the page as JSON `[{"key","name","hex"}]`: the automatic colour first (key `auto`, the empty
/// hex), then the palette (`ink::PALETTE`).
pub fn colour_choices_json() -> String {
    let mut rows = vec![serde_json::json!({"key": "auto", "name": "", "hex": ""})];
    rows.extend(
        (crate::ink::PALETTE.iter())
            .map(|(k, n, h)| serde_json::json!({"key": k, "name": n, "hex": h})),
    );
    serde_json::Value::from(rows).to_string()
}

impl Editor {
    /// A view command of the page (`VIEW_COMMANDS`): Zoom in and Zoom out keep the centre of the canvas still, Fit centres the
    /// drawing in the canvas (the size `set_canvas` was told). `None`: `name` is no view command.
    pub fn view_command(&mut self, name: &str) -> Option<u32> {
        let (w, h) = self.canvas;
        Some(match name {
            "zoom-in" => self.zoom(w / 2.0, h / 2.0, ZOOM_IN),
            "zoom-out" => self.zoom(w / 2.0, h / 2.0, ZOOM_OUT),
            "fit" => self.fit(w, h),
            _ => return None,
        })
    }

    /// One event of the wheel (or of two fingers on a trackpad) at a point of the canvas. `delta` is the scroll up and down:
    /// below 0 (the wheel pushed away) zooms in, above 0 zooms out, about the point. With no `delta`, `side` (the scroll
    /// sideways, in the `unit` of the event: 0 pixels, 1 lines, 2 pages) moves the view sideways by that much, the drawing
    /// following the fingers as a page does (a `side` above 0 shows what is further right); it never zooms. An event of
    /// nothing, or a number that is not finite, changes nothing.
    pub fn wheel(&mut self, px: f64, py: f64, delta: f64, side: f64, unit: u32) -> u32 {
        if ![px, py, delta, side].iter().all(|v| v.is_finite()) {
            return 0;
        }
        if delta != 0.0 {
            return self.zoom(px, py, if delta < 0.0 { WHEEL } else { 1.0 / WHEEL });
        }
        let step = match unit {
            1 => WHEEL_LINE,
            2 => self.canvas.0,
            _ => 1.0,
        };
        match side * step {
            d if d != 0.0 && d.is_finite() => self.pan(-d, 0.0),
            _ => 0,
        }
    }

    /// Centres the drawing in the canvas as it is known: what follows an import and the restore of a kept drawing.
    pub fn fit_canvas(&mut self) -> u32 {
        let (w, h) = self.canvas;
        self.fit(w, h)
    }
}

impl Editor {
    /// The chords that reach a global command now, as texts (`Backslash`, `Ctrl+Alt+H`): a view of `Shortcuts::live`, the
    /// chords `global_key` answers for (a chord of one key is none of them while the shortcuts of one key are off).
    pub fn global_chords(&self) -> Vec<String> {
        (GLOBAL_COMMANDS.iter())
            .filter_map(|id| crate::shortcuts::command(id))
            .flat_map(|c| self.shortcuts.live(c))
            .collect()
    }

    /// Whether a key pressed outside the canvas (`key` as the page names it, the modifier bits) is one the page forwards to
    /// `Editor::key`: a chord that reaches a global command now. A chord the map took away from the command, and any key while
    /// the shortcuts of one key are off and the chord is one key, is not.
    pub fn global_key(&self, key: &str, mods: u32) -> bool {
        use crate::editor::{ALT, CTRL, SHIFT};
        use crate::shortcuts::Press;
        // the press as the settings read it: the default chord of the command the map gives it, itself, or nothing
        let (k, m) = match self.shortcuts.resolve(key, mods, false) {
            Press::Off => return false,
            Press::As(k, m) => (k.to_string(), m),
            Press::Same => (key.to_string(), mods & (CTRL | ALT | SHIFT)),
        };
        (GLOBAL_COMMANDS.iter())
            .filter_map(|id| crate::shortcuts::command(id))
            .flat_map(|c| std::iter::once((c.key, c.mods)).chain(c.also.iter().copied()))
            // a sign says its own Shift: the bit is not compared (the key arrives with it on the layouts that shift the sign)
            .any(|(dk, dm)| {
                let sign = !dk.chars().all(|c| c.is_ascii_alphanumeric());
                dk.eq_ignore_ascii_case(&k) && dm == if sign { m & !SHIFT } else { m }
            })
    }

    /// `global_key` for a press as the page has it: what the layout typed (`key`) and the physical key (`code`), read through
    /// the one layout rule of the canvas keys (`Editor::layout_key`) first. A chord the key map gives a global command is then
    /// forwarded from a palette button on the same presses that reach it on the canvas: Alt and a letter where Alt changes the
    /// character typed, a digit on a layout whose digit row types symbols.
    pub fn global_key_typed(&mut self, key: &str, code: &str, mods: u32) -> bool {
        let (name, mods) = self.layout_key(key, code, mods);
        self.global_key(&name, mods)
    }

    /// `page/1`: `{"format","zoom":{"in","out","wheel"},"view_commands":[name],"autosave_ms","settings_ms","limits":{entry:characters},
    /// "global_keys":[chord],"arrange_fields":[entry]}`. `global_keys` follows the shortcuts of the settings; the rest is the same
    /// for every editor.
    pub fn page_json(&self) -> String {
        let mut v: serde_json::Value = serde_json::from_str(&page_json()).unwrap_or_default();
        v["global_keys"] = serde_json::json!(self.global_chords());
        v.to_string()
    }
}

/// `page/1` with the keys of the global commands as they are without a key map (`Editor::page_json` is the one of an editor).
pub fn page_json() -> String {
    let global: Vec<String> = (GLOBAL_COMMANDS.iter())
        .filter_map(|id| crate::shortcuts::command(id))
        .map(|c| crate::shortcuts::chord_text(c.key, c.mods))
        .collect();
    serde_json::json!({
        "format": "page/1",
        "zoom": {"in": ZOOM_IN, "out": ZOOM_OUT, "wheel": WHEEL},
        "view_commands": VIEW_COMMANDS,
        "autosave_ms": AUTOSAVE_MS,
        "settings_ms": SETTINGS_MS,
        "limits": LIMITS.iter().map(|(k, n)| (k.to_string(), serde_json::json!(n))).collect::<serde_json::Map<_, _>>(),
        "global_keys": global,
        "arrange_fields": ARRANGE_FIELDS,
    })
    .to_string()
}
