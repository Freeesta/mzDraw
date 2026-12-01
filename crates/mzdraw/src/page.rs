//! The numbers of the page that are choices, not layout: how far a view button and a notch of the wheel zoom, when the view is
//! fitted again, how long the page waits before it keeps the drawing and the settings (`page/1`). The page asks; it holds none of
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

/// `page/1`: `{"format","zoom":{"in","out","wheel"},"view_commands":[name],"autosave_ms","settings_ms"}`.
pub fn page_json() -> String {
    serde_json::json!({
        "format": "page/1",
        "zoom": {"in": ZOOM_IN, "out": ZOOM_OUT, "wheel": WHEEL},
        "view_commands": VIEW_COMMANDS,
        "autosave_ms": AUTOSAVE_MS,
        "settings_ms": SETTINGS_MS,
    })
    .to_string()
}
