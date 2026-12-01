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
/// The keys the page forwards to `Editor::key` from anywhere on the page that is no text entry, not only from the canvas: the key
/// that hides every palette.
pub const GLOBAL_KEYS: [&str; 1] = ["\\"];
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

    /// One notch of the wheel at a point of the canvas: `delta` below 0 (the wheel pushed away) zooms in, anything else zooms out.
    pub fn wheel(&mut self, px: f64, py: f64, delta: f64) -> u32 {
        self.zoom(px, py, if delta < 0.0 { WHEEL } else { 1.0 / WHEEL })
    }

    /// Centres the drawing in the canvas as it is known: what follows an import and the restore of a kept drawing.
    pub fn fit_canvas(&mut self) -> u32 {
        let (w, h) = self.canvas;
        self.fit(w, h)
    }
}

/// `page/1`: `{"format","zoom":{"in","out","wheel"},"view_commands":[name],"autosave_ms","settings_ms","limits":{entry:characters},
/// "global_keys":[key],"arrange_fields":[entry]}`.
pub fn page_json() -> String {
    serde_json::json!({
        "format": "page/1",
        "zoom": {"in": ZOOM_IN, "out": ZOOM_OUT, "wheel": WHEEL},
        "view_commands": VIEW_COMMANDS,
        "autosave_ms": AUTOSAVE_MS,
        "settings_ms": SETTINGS_MS,
        "limits": LIMITS.iter().map(|(k, n)| (k.to_string(), serde_json::json!(n))).collect::<serde_json::Map<_, _>>(),
        "global_keys": GLOBAL_KEYS,
        "arrange_fields": ARRANGE_FIELDS,
    })
    .to_string()
}
