//! What a save writes: for every format the page can save, the button that asks for it, how the file is made (a text the module
//! writes, the bytes of a PDF, a PNG the page draws from the module's plan), its download name and its media type; which format
//! one click on Save writes (the `export.default` of the settings); what a format leaves out, as one list of notes; and the
//! format the system clipboard takes as plain text. The page asks and does what it is told: it holds no table of formats.

use crate::brand;
use crate::editor::Editor;

/// How the file of a format is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// `Editor::save(format)`: a text.
    Text,
    /// `Editor::pdf()`: bytes.
    Pdf,
    /// The page draws the SVG of `png_plan` on a canvas and the module finishes the file (`png_finish`).
    Png,
}

impl How {
    pub fn name(self) -> &'static str {
        match self {
            How::Text => "text",
            How::Pdf => "pdf",
            How::Png => "png",
        }
    }
}

/// One format the page saves: the id of its button in the export list (`d2-ex-<button>`; empty: no button of its own), the
/// format as `save` names it, how it is made, the download name and the media type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub button: &'static str,
    pub format: &'static str,
    pub how: How,
    pub name: &'static str,
    pub media: &'static str,
}

const fn row(
    button: &'static str,
    format: &'static str,
    how: How,
    name: &'static str,
    media: &'static str,
) -> Row {
    Row {
        button,
        format,
        how,
        name,
        media,
    }
}

/// The document of the editor: the format is the slug of the product, the file `drawing.<slug>.json` (`rows` fills both in).
const DOC: &str = "doc";

/// The formats, in the order of the export list of the page.
const ROWS: [Row; 16] = [
    row(
        "molfile",
        "molfile",
        How::Text,
        "drawing.mol",
        "chemical/x-mdl-molfile",
    ),
    row(
        "v3000",
        "molfile-v3000",
        How::Text,
        "drawing-v3000.mol",
        "chemical/x-mdl-molfile",
    ),
    row(
        "sdf",
        "sdf",
        How::Text,
        "drawing.sdf",
        "chemical/x-mdl-sdfile",
    ),
    row(
        "smiles",
        "smiles",
        How::Text,
        "drawing.smi",
        "chemical/x-daylight-smiles",
    ),
    row("ket", "ket", How::Text, "drawing.ket", "application/json"),
    row(
        "cdxml",
        "cdxml",
        How::Text,
        "drawing.cdxml",
        "chemical/x-cdxml",
    ),
    row("cml", "cml", How::Text, "drawing.cml", "chemical/x-cml"),
    row(
        "rxn",
        "rxn",
        How::Text,
        "drawing.rxn",
        "chemical/x-mdl-rxnfile",
    ),
    row(
        "trasf",
        "trasf",
        How::Text,
        "drawing.trasf.json",
        "application/json",
    ),
    row(
        "tptable",
        "tptable",
        How::Text,
        "drawing.tptable.json",
        "application/json",
    ),
    row(
        "tptable-csv",
        "tptable-csv",
        How::Text,
        "drawing.tptable.csv",
        "text/csv",
    ),
    row("svg", "svg", How::Text, "drawing.svg", "image/svg+xml"),
    row("png", "png", How::Png, "drawing.png", "image/png"),
    row("pdf", "pdf", How::Pdf, "drawing.pdf", "application/pdf"),
    row("doc", DOC, How::Text, DOC, "application/json"),
    row("", "log", How::Text, "drawing.log.json", "application/json"),
];

/// One format as the page is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub button: &'static str,
    pub format: String,
    pub how: How,
    pub name: String,
    pub media: &'static str,
}

impl Plan {
    /// `{"button", "format", "how", "name", "type"}`.
    pub fn to_json(&self) -> String {
        serde_json::json!({"button": self.button, "format": self.format, "how": self.how.name(), "name": self.name,
            "type": self.media})
        .to_string()
    }
}

fn plan_of(r: &Row) -> Plan {
    let doc = r.format == DOC;
    Plan {
        button: r.button,
        format: if doc {
            brand::SLUG.into()
        } else {
            r.format.into()
        },
        how: r.how,
        name: if doc {
            format!("drawing.{}.json", brand::SLUG)
        } else {
            r.name.into()
        },
        media: r.media,
    }
}

/// Every format the page saves, in the order of its export list.
pub fn plans() -> Vec<Plan> {
    ROWS.iter().map(plan_of).collect()
}

/// The formats as JSON, a list of `Plan::to_json` (the page wires each button of its export list from it).
pub fn plans_json() -> String {
    let list: Vec<String> = plans().iter().map(Plan::to_json).collect();
    format!("[{}]", list.join(","))
}

/// The format the system clipboard takes as plain text: a molfile, the text other programs read (the document goes under the
/// editor's own type beside it).
pub const CLIPBOARD_TEXT: &str = "molfile";

impl Editor {
    /// How `what` is saved. The empty text, or `default`, is what one click on Save writes: the `export.default` of the
    /// settings. The document under the slug of an earlier name is the document. A format the page does not save is
    /// `error.draw2.export`.
    pub fn save_plan(&self, what: &str) -> Result<Plan, &'static str> {
        let what = match what.trim() {
            "" | "default" => self.export.default.as_str(),
            w => w,
        };
        let what = if brand::is_doc_kind(what) {
            brand::SLUG
        } else {
            what
        };
        plans()
            .into_iter()
            .find(|p| p.format == what)
            .ok_or("error.draw2.export")
    }

    /// `save-plans/1`: what the page saves and how, for a client that is not the page too: `{"format":"save-plans/1","default":
    /// <the plan of one click on Save>,"clipboard_text":<format>,"formats":[<plan>...]}` (`Plan::to_json`).
    pub fn save_plans_json(&self) -> String {
        let default = self
            .save_plan("")
            .map_or("null".to_string(), |p| p.to_json());
        format!(
            r#"{{"format":"save-plans/1","default":{default},"clipboard_text":"{CLIPBOARD_TEXT}","formats":{}}}"#,
            plans_json()
        )
    }

    /// What the file of `format`, as just saved, leaves out or left empty, as `(key of the text, count)` in the order the page
    /// says them: atom maps, lines under molecules and explicit colours the format has no place for; then, for the TP table,
    /// what the last save of it left empty; for the SVG, what the CIP labels leave out. Nothing is dropped in silence.
    pub fn export_notes(&self, format: &str) -> Vec<(String, u64)> {
        let d = self.doc();
        let mut out: Vec<(String, u64)> = [
            ("draw2.export.mapsLost", d.maps_lost(format)),
            ("draw2.export.captionsLost", d.caps_lost(format)),
            ("draw2.export.coloursLost", d.colours_lost(format)),
        ]
        .into_iter()
        .filter(|n| n.1 > 0)
        .map(|(k, n)| (k.to_string(), n as u64))
        .collect();
        if format.starts_with("tptable") {
            out.extend(
                self.table_notes
                    .borrow()
                    .iter()
                    .cloned()
                    .map(|(k, n)| (k.to_string(), n as u64)),
            );
        }
        if format == "svg" {
            out.extend(
                self.cip_notes()
                    .into_iter()
                    .map(|(k, n)| (k.to_string(), n as u64)),
            );
        }
        out
    }
}
