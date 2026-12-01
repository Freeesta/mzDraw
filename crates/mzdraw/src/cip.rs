//! CIP labels drawn in the picture (`display.cip`, rdkit-compare 6): R/S at a stereocentre, E/Z beside a double bond. The labels are
//! computed by the engine `cip` of mzLab, which this crate does not have: the editor is given a `Labeller` (a plain function pointer,
//! as the masses are given a `values::Measurer`) by the bridge crate (`mzdraw-wasm`, the glue). Without one, `display.cip=on` draws
//! nothing and a `draw-result/1` says so in `lost` (`draw2.export.cipEngine`): no label is ever made up here.

use crate::doc::Document;

/// One label: on an atom (`atom` its id, `bond` 0) or on a bond (`bond` its id, `atom` 0), `text` the descriptor as the engine
/// gives it (`R`, `S`, `r`, `s`, `E`, `Z`, ...). The picture writes it in brackets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CipLabel {
    pub atom: u32,
    pub bond: u32,
    pub text: String,
}

/// What the engine gives for one structure: its labels, and the centres it left without a label because the digraph of that label
/// passed its node cap (`capped` of `cip/1`), by document ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub labels: Vec<CipLabel>,
    pub capped: Vec<u32>,
}

impl From<Vec<CipLabel>> for Answer {
    fn from(labels: Vec<CipLabel>) -> Self {
        Answer {
            labels,
            capped: Vec::new(),
        }
    }
}

/// Why the engine gave no label for a structure: the key of the `lost` item (`TOO_COMPLEX`, `TOO_BIG`, `SKIPPED` or `FAILED`), the
/// stage of the engine that refused (`sites`, `labels`, `digraph`, or the reason of a skip; empty when it names none) and the atoms of the structure as the engine counted
/// them (0 when it gives no count).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Refusal {
    pub key: &'static str,
    pub stage: &'static str,
    pub atoms: usize,
}

impl From<&'static str> for Refusal {
    /// Any other error of the labeller: the structure is counted `FAILED`, whatever the key.
    fn from(_: &'static str) -> Self {
        Refusal {
            key: FAILED,
            stage: "",
            atoms: 0,
        }
    }
}

impl Refusal {
    /// The refusal for an error of the engine `cip/1`, read by its key, `stage` and `atoms` alone: the other params (`elements`,
    /// `work`, `limit`, `nodes`) are numbers that move with the engine and are not kept. `error.cip.tooComplex` (a structure past
    /// the work limit of a stage, `sites` or `labels`) is `TOO_COMPLEX`; `error.cip.digraphTooBig` (no label left under the node cap
    /// of a label digraph; the engine names no stage, it is said `digraph`) is `TOO_BIG`; any other key is `FAILED`.
    pub fn engine(key: &str, params: &[(String, String)]) -> Self {
        let get = |k: &str| params.iter().find(|p| p.0 == k).map(|p| p.1.as_str());
        let atoms = get("atoms").and_then(|a| a.parse().ok()).unwrap_or(0);
        let (key, stage) = match (key, get("stage")) {
            ("error.cip.tooComplex", Some("sites")) => (TOO_COMPLEX, "sites"),
            ("error.cip.tooComplex", Some("labels")) => (TOO_COMPLEX, "labels"),
            ("error.cip.tooComplex", _) => (TOO_COMPLEX, ""),
            ("error.cip.digraphTooBig", _) => (TOO_BIG, "digraph"),
            _ => return Refusal::from(FAILED),
        };
        Refusal { key, stage, atoms }
    }

    /// The refusal for an answer of `cip/1` that labels nothing and says why (`skip`), on a structure of `atoms` atoms.
    pub fn skipped(why: &str, atoms: usize) -> Self {
        let stage = match why {
            "tooBig" => "tooBig",
            "query" => "query",
            "kekule" => "kekule",
            _ => "",
        };
        Refusal {
            key: SKIPPED,
            stage,
            atoms,
        }
    }
}

/// The labels of a structure, by document ids, or why the engine gave none.
pub type Labeller = fn(&Document) -> Result<Answer, Refusal>;

/// The key of the `lost` item of a `draw-result/1` when `display.cip` is on and no labeller is attached (the plain core replay).
pub const NO_ENGINE: &str = "draw2.export.cipEngine";

/// The labels in a stable order: atoms by id, then bonds by id (the engine's order is the molfile's, which follows the pool).
pub fn sorted(mut labels: Vec<CipLabel>) -> Vec<CipLabel> {
    labels.sort_by_key(|a| (a.bond != 0, a.atom, a.bond));
    labels
}

/// The key of the `lost` item (and of the page's note) for the structures left without labels because they have more than
/// `MAX_ATOMS` atoms: such a structure is not given to the engine, which labels none that large (never in silence). There is no
/// cap on the open stereo sites any more: the engine tests only the elements the drawing defines, and limits its own work.
pub const CAPPED: &str = "draw2.export.cipCapped";

/// The key of the `lost` item (and of the page's note) for the structures the engine refused (its error): they have no labels.
pub const FAILED: &str = "draw2.export.cipFailed";

/// The key of the `lost` item for the structures the engine refused past the work limit of a stage (`error.cip.tooComplex`).
pub const TOO_COMPLEX: &str = "draw2.export.cipTooComplex";

/// The key of the `lost` item for the structures the engine refused because no label was left under the node cap of its label
/// digraphs, or a double bond passed it (`error.cip.digraphTooBig`).
pub const TOO_BIG: &str = "draw2.export.cipDigraphTooBig";

/// The key of the `lost` item for the structures the engine answered without any label and a reason (`skip` of `cip/1`): `tooBig`
/// (more atoms than it labels), `query` or `kekule` (a drawing it does not read as one structure), kept as the stage.
pub const SKIPPED: &str = "draw2.export.cipSkipped";

/// The key of the `lost` item for the centres the engine left without a label in a structure it did label (`capped` of `cip/1`:
/// the digraph of that one label passed the node cap); the count is of centres.
pub const CENTRES: &str = "draw2.export.cipCentresCapped";

/// The most atoms a structure given to the engine may have (the engine's own limit is lower and is said as `SKIPPED`; this one
/// saves writing and reading a very large structure for nothing).
pub const MAX_ATOMS: usize = 500;

/// The labels of a drawing and what was not labelled: the structures not given to the engine (`capped`, `CAPPED`), the ones it
/// refused with another error (`failed`, `FAILED`), the ones it refused by a limit of its own (`refused`: each refusal with the
/// number of structures it stands for, sorted) and the centres it left out of a structure it labelled (`centres`, `CENTRES`, ids
/// ascending).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Labelled {
    pub labels: Vec<CipLabel>,
    pub capped: usize,
    pub failed: usize,
    pub refused: Vec<(Refusal, usize)>,
    pub centres: Vec<u32>,
}

impl Labelled {
    /// The notes of what was not labelled, as (i18n key, count), the ones that are not zero: one per key (the refusals of one key
    /// together, whatever their stage and atoms).
    pub fn notes(&self) -> Vec<(&'static str, usize)> {
        let of = |key| {
            self.refused
                .iter()
                .filter(|r| r.0.key == key)
                .map(|r| r.1)
                .sum()
        };
        [
            (CAPPED, self.capped),
            (FAILED, self.failed),
            (TOO_COMPLEX, of(TOO_COMPLEX)),
            (TOO_BIG, of(TOO_BIG)),
            (SKIPPED, of(SKIPPED)),
            (CENTRES, self.centres.len()),
        ]
        .into_iter()
        .filter(|n| n.1 > 0)
        .collect()
    }
}

/// The labels of a drawing, structure by structure: the engine is given each connected structure on its own (a document of its atoms
/// and bonds, with their ids), so its work is the sum of the structures' and not that of their product; a structure over the caps
/// (`MAX_ATOMS`) is not given to it and is counted `capped`; one the engine refuses by a limit of its own is kept in
/// `refused` with its stage and atoms, one it refuses otherwise is counted `failed`. Labels in the order of `sorted`.
pub fn label(doc: &Document, engine: Labeller) -> Labelled {
    let pieces = crate::layout::pieces(doc);
    let of: std::collections::HashMap<u32, usize> = (pieces.iter().enumerate())
        .flat_map(|(k, p)| p.iter().map(move |&a| (a, k)))
        .collect();
    let mut subs: Vec<Document> = pieces
        .iter()
        .map(|_| Document {
            next: doc.next,
            ..Document::default()
        })
        .collect();
    for a in &doc.atoms {
        if let Some(&k) = of.get(&a.id) {
            subs[k].atoms.push(a.clone());
        }
    }
    for b in &doc.bonds {
        if let Some(&k) = of.get(&b.a) {
            subs[k].bonds.push(b.clone());
        }
    }
    let mut out = Labelled::default();
    for (piece, sub) in pieces.iter().zip(&subs) {
        if piece.len() > MAX_ATOMS {
            out.capped += 1;
            continue;
        }
        match engine(sub) {
            Ok(a) => {
                out.labels.extend(a.labels);
                out.centres.extend(a.capped);
            }
            Err(r) if r.key == FAILED => out.failed += 1,
            Err(r) => match out.refused.iter_mut().find(|x| x.0 == r) {
                Some(x) => x.1 += 1,
                None => out.refused.push((r, 1)),
            },
        }
    }
    out.labels = sorted(out.labels);
    out.refused.sort();
    out.centres.sort_unstable();
    out.centres.dedup();
    out
}
