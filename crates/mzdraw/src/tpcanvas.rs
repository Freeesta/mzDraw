//! The TP table drawn on the canvas (`tp:table`, tp-table-canvas): the pathway of a drawing becomes a table that every picture format
//! carries (SVG, PDF, CDXML, KET), one row per structure, the structure itself in a cell and the other cells as texts.
//!
//! The rows and the cells are those of the TP table (`tptable`, tp-09): nothing is computed here, and the masses and m/z come from the
//! engine of mzLab through `tptable::build`. No `draw_edit/1` operation or field is new. The command gives plain operations, run as
//! one undo step: a `remove` of the anchored arrows between the structures (a table has no arrows; the columns `parent`, `delta` and
//! `reaction` say what they said), a `move` of each structure into its cell, and an `obj.add` of a text for each header and each
//! cell that has something. A log of the result therefore replays to the same bytes natively and in the `.wasm`.
//!
//! **Layout** (bond lengths, y up). The table starts at the left and the top of the drawing as it stands. A column is as wide as its
//! widest cell or its header; `gap` lies between two columns. The header row is one line of bold text. A row is as tall as its
//! structure and the name line the painter writes under it, and at least one line of text; `row_gap` lies between two rows. A
//! structure is centred in its cell; the texts of a row stand on the line through the middle of the ink of its structure, each
//! starting at the left of its column. A formula has its digits as subscripts (`runs`); a formula delta is plain text, as on an arrow.
//!
//! **One row per structure.** The TP table has a row per parent-TP pair; here a convergent product has one row and its `parent`,
//! `delta`, `shift` and `reaction` cells join the pairs with `; ` in the order of the table.
//!
//! **Refusals** (nothing changes): `error.draw2.schemeEmpty` when the drawing has no anchored arrow (so a second `tp:table` on a
//! table is refused: its arrows are gone), `error.draw2.tpCanvasEngine` when a column of the engine is asked (`mass`, `mz`, `ppm`,
//! `shift`) and there is no engine (the plain replay): a table with empty mass cells is never drawn in silence; the keys of
//! `tptable::build` (size) and of the layout (a cycle); `error.draw2.tpCanvasStructure` when a row of the table has no structure in
//! the drawing (not reached: both are read from one document; a refusal, never a row dropped).

use crate::doc::{Document, ObjKind};
use crate::ops::Op;
use crate::runs::Run;
use crate::settings::Style;
use crate::values::Measurer;
use std::collections::{BTreeMap, HashMap};

/// The columns a table can have, by name, with the column of `tptable::COLUMNS` each one shows (`structure` shows the drawing) and
/// its default header.
pub const COLUMNS: [(&str, usize, &str); 14] = [
    ("name", 0, "Name"),
    ("structure", usize::MAX, "Structure"),
    ("formula", 4, "Formula"),
    ("mass", 5, "Monoisotopic mass"),
    ("adduct", 6, "Ion"),
    ("mz", 7, "m/z calc."),
    ("mz_obs", 8, "m/z obs."),
    ("ppm", 9, "ppm"),
    ("rt", 10, "RT"),
    ("parent", 1, "Parent"),
    ("delta", 11, "Formula change"),
    ("shift", 12, "Mass shift"),
    ("reaction", 15, "Reaction"),
    ("level", 13, "Level"),
];

/// The columns drawn when none is asked.
pub const DEFAULT: [&str; 8] = [
    "name",
    "structure",
    "formula",
    "mass",
    "mz",
    "delta",
    "shift",
    "reaction",
];

/// The columns whose numbers come from the engine.
const ENGINE: [&str; 4] = ["mass", "mz", "ppm", "shift"];

const KEY_ARGS: &str = "error.draw2.request";
const KEY_ENGINE: &str = "error.draw2.tpCanvasEngine";
const KEY_NONE: &str = "error.draw2.schemeEmpty";
/// A row of the TP table names a structure the drawing does not have (the table and the structures are read from one document, so
/// this is not reached; it is a refusal, not a silent drop, if it ever is).
const KEY_STRUCTURE: &str = "error.draw2.tpCanvasStructure";

/// The arguments of `tp:table`.
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    /// The columns, in order; each once.
    pub columns: Vec<String>,
    /// The headers that replace the default ones (the words of the caller's language), by column name.
    pub titles: BTreeMap<String, String>,
    /// Whether the header row is drawn.
    pub header: bool,
    /// Bond lengths between two columns, and between two rows.
    pub gap: f64,
    pub row_gap: f64,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            columns: DEFAULT.iter().map(|c| c.to_string()).collect(),
            titles: BTreeMap::new(),
            header: true,
            gap: 1.0,
            row_gap: 0.5,
        }
    }
}

impl Opts {
    /// `{"columns":[NAME],"titles":{NAME:TEXT},"header":BOOL,"gap":N,"row_gap":N}`, every key optional, no other key. `columns` is
    /// 1 to 14 names of `COLUMNS`, each once, `structure` among them; a title is one line of 1 to 40 characters for a column of
    /// `COLUMNS`; the gaps are above 0 and at most 20.
    pub fn parse(args: &serde_json::Value) -> Result<Opts, &'static str> {
        let obj = args.as_object().ok_or(KEY_ARGS)?;
        let mut o = Opts::default();
        let known = |c: &str| COLUMNS.iter().any(|k| k.0 == c);
        for (k, v) in obj {
            match k.as_str() {
                "columns" => {
                    let list = v.as_array().ok_or(KEY_ARGS)?;
                    let cols: Option<Vec<String>> = list
                        .iter()
                        .map(|c| c.as_str().map(str::to_string))
                        .collect();
                    let cols = cols.ok_or(KEY_ARGS)?;
                    let once = (cols.iter().enumerate()).all(|(i, c)| !cols[..i].contains(c));
                    if cols.is_empty()
                        || !once
                        || !cols.iter().all(|c| known(c))
                        || !cols.iter().any(|c| c == "structure")
                    {
                        return Err(KEY_ARGS);
                    }
                    o.columns = cols;
                }
                "titles" => {
                    for (c, t) in v.as_object().ok_or(KEY_ARGS)? {
                        let t = t.as_str().ok_or(KEY_ARGS)?;
                        let n = t.chars().count();
                        if !known(c)
                            || !(1..=40).contains(&n)
                            || t.trim() != t
                            || t.chars().any(char::is_control)
                        {
                            return Err(KEY_ARGS);
                        }
                        o.titles.insert(c.clone(), t.to_string());
                    }
                }
                "header" => o.header = v.as_bool().ok_or(KEY_ARGS)?,
                "gap" | "row_gap" => {
                    let x = v
                        .as_f64()
                        .filter(|x| *x > 0.0 && *x <= 20.0)
                        .ok_or(KEY_ARGS)?;
                    if k == "gap" {
                        o.gap = x;
                    } else {
                        o.row_gap = x;
                    }
                }
                _ => return Err(KEY_ARGS),
            }
        }
        Ok(o)
    }

    /// Whether a column of the engine is asked.
    pub fn wants_engine(&self) -> bool {
        self.columns.iter().any(|c| ENGINE.contains(&c.as_str()))
    }
}

/// A cell as runs: the digits after a letter or a closing bracket are subscripts when `formula` (`C7H8O`).
fn runs_of(text: &str, formula: bool, bold: bool) -> Vec<Run> {
    let plain = |t: &str, sub: bool| Run {
        b: bold,
        sub,
        ..Run::plain(t)
    };
    if !formula {
        return if bold {
            vec![plain(text, false)]
        } else {
            Vec::new()
        };
    }
    let mut out: Vec<Run> = Vec::new();
    let (mut piece, mut sub, mut after_letter) = (String::new(), false, false);
    for c in text.chars() {
        let s = c.is_ascii_digit() && after_letter;
        if s != sub && !piece.is_empty() {
            out.push(plain(&piece, sub));
            piece.clear();
        }
        sub = s;
        piece.push(c);
        after_letter = c.is_ascii_alphabetic() || c == ')' || c == ']' || s;
    }
    if !piece.is_empty() {
        out.push(plain(&piece, sub));
    }
    // a text with no subscript needs no runs
    if out.iter().all(|r| !r.sub) && !bold {
        return Vec::new();
    }
    out
}

/// The width of a cell as the painter sets it (bond lengths).
fn width(text: &str, runs: &[Run], style: &Style) -> f64 {
    let m = style.metrics(1.0, false);
    if runs.is_empty() {
        crate::scene::width(text, m.font)
    } else {
        crate::runs::layout(runs, m.font, m.small / m.font).width()
    }
}

/// The operations of `tp:table` (see the module text). `engine` gives the masses; the error is an i18n key.
pub fn plan(
    doc: &Document,
    style: &Style,
    engine: Option<Measurer>,
    opts: &Opts,
) -> Result<Vec<Op>, &'static str> {
    let order = crate::tp_list::table_order(doc, style).map_err(|e| e.0)?;
    if order.is_none() {
        return Err(KEY_NONE);
    }
    if engine.is_none() && opts.wants_engine() {
        return Err(KEY_ENGINE);
    }
    let table = crate::tptable::build_with(doc, order.as_ref(), engine)?;
    // one row per structure, in the order of the table: the cells of its pairs joined
    let mut rows: Vec<(u32, Vec<Vec<String>>)> = Vec::new();
    for (cells, &anchor) in table.rows.iter().zip(&table.anchors) {
        match rows.last_mut() {
            Some(r) if r.0 == anchor => r.1.push(cells.clone()),
            _ => rows.push((anchor, vec![cells.clone()])),
        }
    }
    let cols: Vec<(&str, usize, String)> = (opts.columns.iter())
        .filter_map(|c| COLUMNS.iter().find(|k| k.0 == c))
        .map(|k| {
            let title = opts.titles.get(k.0).cloned().unwrap_or(k.2.to_string());
            (k.0, k.1, title)
        })
        .collect();
    let per_pair = |name: &str| matches!(name, "parent" | "delta" | "shift" | "reaction");
    let cell = |pairs: &[Vec<String>], name: &str, col: usize| -> String {
        if per_pair(name) {
            let all: Vec<&str> = pairs.iter().map(|p| p[col].as_str()).collect();
            if all.iter().all(|c| c.is_empty()) {
                String::new()
            } else {
                all.join("; ")
            }
        } else {
            pairs[0][col].clone()
        }
    };
    // the structures and their ink
    let st = crate::route::Structures::new(doc, style);
    let piece_of: HashMap<u32, &Vec<u32>> = (st.pieces().iter())
        .flat_map(|p| p.iter().map(move |&a| (a, p)))
        .collect();
    let m = style.metrics(1.0, false);
    let line = m.font * 1.25;
    // the name line the painter writes under a structure (`TP_ID`, the status, the level) takes this much under its lowest atom
    let under = 0.3 + m.font * 0.8 * 1.2;
    struct Row {
        atoms: Vec<u32>,
        ink: [f64; 4],
        low: f64,
        named: bool,
        texts: Vec<(String, Vec<Run>)>,
    }
    let mut body: Vec<Row> = Vec::with_capacity(rows.len());
    for (anchor, pairs) in &rows {
        // a row of the table is a structure of the drawing: one that is not would be a row drawn without its structure, so it is a
        // refusal with its own key, never a row left out or a box made up
        let (Some(piece), Some(ink)) = (piece_of.get(anchor), st.box_of(*anchor)) else {
            return Err(KEY_STRUCTURE);
        };
        let atoms: Vec<&crate::doc::Atom> = piece.iter().filter_map(|&i| doc.atom(i)).collect();
        let low = atoms.iter().map(|a| a.y).fold(f64::MAX, f64::min);
        let named = atoms.iter().any(|a| {
            !a.ann().is_empty()
                || (a.data().iter()).any(|(k, v)| (k == "TP_ID" || k == "STATUS") && !v.is_empty())
        });
        let texts = (cols.iter())
            .map(|(name, col, _)| {
                if *col == usize::MAX {
                    return (String::new(), Vec::new());
                }
                let t = cell(pairs, name, *col);
                let runs = runs_of(&t, *name == "formula", false);
                (t, runs)
            })
            .collect();
        let mut ids = (*piece).clone();
        ids.sort_unstable();
        body.push(Row {
            atoms: ids,
            ink,
            low,
            named,
            texts,
        });
    }
    if body.is_empty() {
        return Err(KEY_NONE);
    }
    // the columns: as wide as the widest cell or the header
    let heads: Vec<(String, Vec<Run>)> = (cols.iter())
        .map(|c| (c.2.clone(), runs_of(&c.2, false, true)))
        .collect();
    let widths: Vec<f64> = (cols.iter().enumerate())
        .map(|(j, (_, col, _))| {
            let head = if opts.header {
                width(&heads[j].0, &heads[j].1, style)
            } else {
                0.0
            };
            let cells = (body.iter()).map(|r| {
                if *col == usize::MAX {
                    r.ink[2] - r.ink[0]
                } else {
                    width(&r.texts[j].0, &r.texts[j].1, style)
                }
            });
            cells.fold(head, f64::max)
        })
        .collect();
    let (left, top) = doc.bounds().map_or((0.0, 0.0), |b| (b.0, b.3));
    let mut xs = Vec::with_capacity(cols.len());
    let mut x = left;
    for w in &widths {
        xs.push(x);
        x += w + opts.gap;
    }
    let r4 = crate::doc::round4;
    let mut ops: Vec<Op> = Vec::new();
    // the anchored arrows between two structures of the table go: a table has no arrows
    let in_table: HashMap<u32, usize> = (body.iter().enumerate())
        .flat_map(|(k, r)| r.atoms.iter().map(move |&a| (a, k)))
        .collect();
    let gone: Vec<u32> = (doc.objects.iter())
        .filter(|o| o.t == ObjKind::Arrow && o.from != 0 && o.to != 0)
        .filter(|o| in_table.contains_key(&o.from) && in_table.contains_key(&o.to))
        .map(|o| o.id)
        .collect();
    if !gone.is_empty() {
        ops.push(Op::Remove {
            atoms: Vec::new(),
            bonds: Vec::new(),
            objects: gone,
        });
    }
    let text_at = |ops: &mut Vec<Op>, x: f64, y: f64, t: &(String, Vec<Run>)| {
        if t.0.is_empty() {
            return;
        }
        ops.push(Op::ObjAdd {
            id: None,
            t: ObjKind::Text,
            x: r4(x),
            y: r4(y),
            x2: 0.0,
            y2: 0.0,
            text: if t.1.is_empty() {
                t.0.clone()
            } else {
                String::new()
            },
            runs: t.1.clone(),
            from: 0,
            to: 0,
            cv: Default::default(),
        });
    };
    let mut moves: Vec<Op> = Vec::new();
    let mut texts: Vec<Op> = Vec::new();
    let mut y = top;
    if opts.header {
        for (j, h) in heads.iter().enumerate() {
            text_at(&mut texts, xs[j], y - line / 2.0, h);
        }
        y -= line + opts.row_gap;
    }
    let sj = cols.iter().position(|c| c.1 == usize::MAX).unwrap_or(0);
    for r in &body {
        let (w, h) = (r.ink[2] - r.ink[0], r.ink[3] - r.ink[1]);
        let below = if r.named {
            (r.ink[1] - r.low + under).max(0.0)
        } else {
            0.0
        };
        let tall = (h + below).max(line);
        // the ink centred in its cell, its top on the top of the row
        let (cx, cy) = (xs[sj] + widths[sj] / 2.0, y - h / 2.0);
        let (dx, dy) = (r4(cx - (r.ink[0] + w / 2.0)), r4(cy - (r.ink[1] + h / 2.0)));
        if dx != 0.0 || dy != 0.0 {
            moves.push(Op::Move {
                atoms: r.atoms.clone(),
                objects: Vec::new(),
                dx,
                dy,
            });
        }
        for (j, t) in r.texts.iter().enumerate() {
            text_at(&mut texts, xs[j], cy, t);
        }
        y -= tall + opts.row_gap;
    }
    ops.extend(moves);
    ops.extend(texts);
    Ok(ops)
}
