//! Bridges between the document and the `mol/1` record of `mzlab-mol`, whose readers and writers do all the format work: SMILES and
//! molfile in, molfile out. No source file is parsed here. The wedge marks cross the bridge through the molfile `mzlab-mol` writes:
//! on the way out the marks as drawn are set on its bond lines (the record's reader then derives the stereo by its own rules), on the
//! way in the marks are read from the molfile the record writes for its own stereo on our coordinates (`wedges_from_record`).

use crate::doc::{round4, Atom, Bond, Document, WEDGE_DOWN, WEDGE_UP, WEDGE_WAVY};
use crate::formats;
use crate::label;
use crate::layout;
use crate::m;
use mzlab_mol::{Coords, Mol};

/// The element that stands in for an R group in the record, which has no place for one; the molfile writer of this module
/// replaces it on the atom line.
pub(crate) const R_STAND_IN: &str = "He";

/// What an import read, and what it could not keep (the page says so: nothing is dropped in silence).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// `mzdraw`, `svg` or `png` (a picture carrying its document), `ket`, `cdxml`, `cdx` (binary CDX), `cml` (CML or a Marvin document), `rxn` (a reaction file or an RD file), `molfile` or `smiles`.
    pub format: &'static str,
    /// The positions are placeholders (the text had no coordinates).
    pub placeholder: bool,
    /// Records of a molfile or SDF that were read.
    pub records: usize,
    /// Records of an SDF beyond `MAX_RECORDS`, not read.
    pub skipped: usize,
    /// Query atoms (`A`, `Q`, `*`, atom lists ...), read as unnumbered R groups.
    pub query_atoms: usize,
    /// Query bonds (types 5 to 8), read as single bonds.
    pub query_bonds: usize,
    /// S-groups, not read.
    pub sgroups: usize,
    /// Data fields of an SDF a document cannot hold (too many, too long, a name with `<` or `>`), left out.
    pub data_left: usize,
    /// Things of a file mzDraw does not draw (shapes, images, R-group definitions ...), left out.
    pub other: usize,
    /// Enhanced-stereo groups "and" / "or": the centres are drawn with their wedges, the grouping is not kept.
    pub stereo_groups: usize,
    /// Atoms that a CXSMILES tail marks as radicals (`^1:0,2`): the tail's radicals are not read, the atoms are drawn without
    /// them (`draw2.import.cxRadicals`).
    pub cx_radicals: usize,
    /// Lines whose CXSMILES tail opens with `|` and is never closed: the rest of the line is read as the name of the record, not as a
    /// tail (`draw2.import.cxUnterminated`).
    pub cx_unterminated: usize,
    /// Other fields of a CXSMILES tail that are not read (coordinates, atom labels, anything but the stereo groups, the S-groups
    /// and the radicals, which have their own counts): the structure is drawn without them (`draw2.import.cxFields`).
    pub cx_fields: usize,
    /// Wedged stereocentres left without a group in molfile records whose chiral flag is on (the counts line of V2000, the last
    /// field of `COUNTS` of V3000): the flag says "absolute at every wedged centre", and no group is assumed from it (E20).
    pub chiral_on: usize,
    /// The same in records whose chiral flag is off ("the drawn isomer and its enantiomer"): no group is assumed either.
    pub chiral_off: usize,
    /// Fields that should hold an atom-to-atom map and hold no whole number 1..=999 (negative, above 999, not a number): read as no map.
    pub maps_left: usize,
    /// Structures with one map number on more than one atom: kept as read.
    pub maps_duplicate: usize,
    /// Binary CDX: text runs of a font whose code page is not decoded (read as Latin-1, so some characters may be wrong).
    pub code_page_runs: usize,
    /// Binary CDX: properties of tags the SDK pages read do not list (styles, colours, widths), skipped by their length. Counted,
    /// not said on the page: every file of ChemDraw has dozens and they are no content.
    pub props_skipped: usize,
    /// A TP table (tp-09) was read as a list: its computed columns (`tp_list::DERIVED`), not read; they are calculated again.
    pub table_ignored: usize,
    /// Text runs a file holds that a text cannot (a size outside 0.25 to 8 times the font, a colour or font name that is not one, a
    /// text too long): clamped or left out, counted.
    pub runs_adjusted: usize,
    /// Plain texts of a file longer than the 200 characters of a text line: cut, counted.
    pub text_cut: usize,
    /// SDF records that carry the name of a TP (`TP_ID`): an SDF has no arrows, so they were read without a pathway.
    pub no_pathway: usize,
    /// Lines of a SMILES file (counted from 1) that are no SMILES: said with their number, the other lines are read.
    pub smiles_lines: Vec<usize>,
    /// Names of a SMILES file longer than the 80 characters of a title line: cut, counted.
    pub names_cut: usize,
    /// Reaction SMILES lines whose CXSMILES tail (`|...|`) was not read: the reaction is drawn without it (`draw2.import.reactionTail`).
    pub reaction_tails: usize,
    /// CDXML: bonds that carried a display (`Dash`, `Hash`) or the side of a double bond, in a file where the reader refused a bond
    /// (so the bonds of the file and of the drawing cannot be paired): the display of every bond is left out, counted.
    pub bond_display_left: usize,
    /// The dative (type 9) and hydrogen (type 10) bonds of the record being read, as (donor atom, other atom, kind), atoms from 0:
    /// read as single bonds by the reader of `mzlab-mol`, which has no such bond; `labelled` gives them their kind and direction
    /// back. Empty between records.
    pub links: Vec<(usize, usize, &'static str)>,
    /// The atoms the import has counted so far, over every record of the file (`MAX_ATOMS`).
    pub atoms_read: Counted,
}

/// The atoms counted while reading and the most the read allows (`MAX_ATOMS`): bookkeeping, not a result, so two `Imported` are equal
/// whatever it holds, and a test that compares what an import said and could not keep is not touched by the size limit.
#[derive(Clone, Copy, Debug)]
pub struct Counted {
    read: usize,
    limit: usize,
}

impl Default for Counted {
    fn default() -> Counted {
        Counted {
            read: 0,
            limit: MAX_ATOMS,
        }
    }
}

impl PartialEq for Counted {
    fn eq(&self, _: &Counted) -> bool {
        true
    }
}

impl Eq for Counted {}

impl Imported {
    /// What the page says after the import, as (i18n key, count): only what is worth saying.
    pub fn notes(&self) -> Vec<(&'static str, usize)> {
        let more = self.smiles_lines.len().saturating_sub(MAX_SAID);
        let lines = self.smiles_lines.iter().take(MAX_SAID);
        [
            ("draw2.import.placeholder", usize::from(self.placeholder)),
            (
                "draw2.import.records",
                if self.records > 1 { self.records } else { 0 },
            ),
            ("draw2.import.skipped", self.skipped),
            ("draw2.import.queryAtoms", self.query_atoms),
            ("draw2.import.queryBonds", self.query_bonds),
            ("draw2.import.sgroups", self.sgroups),
            ("draw2.import.stereoGroups", self.stereo_groups),
            ("draw2.import.chiralFlagOn", self.chiral_on),
            ("draw2.import.chiralFlagOff", self.chiral_off),
            ("draw2.import.runsAdjusted", self.runs_adjusted),
            ("draw2.import.textCut", self.text_cut),
            ("draw2.import.other", self.other),
            ("draw2.import.dataLeft", self.data_left),
            ("draw2.import.mapsLeft", self.maps_left),
            ("draw2.import.mapsDuplicate", self.maps_duplicate),
            ("draw2.import.codePage", self.code_page_runs),
            ("draw2.import.tpTableIgnored", self.table_ignored),
            ("draw2.import.tpNoPathway", self.no_pathway),
            ("draw2.import.bondDisplay", self.bond_display_left),
        ]
        .into_iter()
        .chain(lines.map(|&n| ("draw2.import.smilesLine", n)))
        .chain([
            ("draw2.import.smilesMore", more),
            ("draw2.import.nameCut", self.names_cut),
            ("draw2.import.reactionTail", self.reaction_tails),
            ("draw2.import.cxRadicals", self.cx_radicals),
            ("draw2.import.cxFields", self.cx_fields),
            ("draw2.import.cxUnterminated", self.cx_unterminated),
        ])
        .filter(|n| n.1 > 0)
        .collect()
    }
}

/// The most lines of a SMILES file that are named one by one in the notes; the others are counted (`draw2.import.smilesMore`).
pub const MAX_SAID: usize = 10;

/// Records of one SDF that are read into a drawing.
pub const MAX_RECORDS: usize = 64;

/// The most atoms one import reads, counted over every record of the file and every format that is read as a structure text
/// (SMILES, molfile V2000 and V3000, SDF, RXN and RDF, KET, CDXML and CDX, CML): more is `IMPORT_SIZE`, with nothing drawn. It is
/// counted before the 2D layout of `mzlab-mol` runs, whose time grows with the square of the atoms of a record (measured: about
/// 1.4 s for 8,000 atoms of a chain, 6 s for 8,000 atoms of fused rings, 4 times that for twice the atoms); a document of the
/// page (`mzdraw/1`, or an SVG, PNG or PDF that carries one) is no structure text and has no such limit.
pub const MAX_ATOMS: usize = 8000;

/// The error of an import above `MAX_ATOMS`.
pub const IMPORT_SIZE: &str = "error.draw2.importSize";

thread_local! {
    /// The atoms counted when the last import was refused with `IMPORT_SIZE`.
    static REFUSED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What the last refusal with `IMPORT_SIZE` on this thread counted, as (atoms, max): the atoms of the records read up to and
/// including the one that crossed the limit (so above `max`), and the limit. The key is a text; this is its two numbers, for the
/// params of the refusal (`{"max", "atoms"}`) that the page and the CLI give.
pub fn size_refusal() -> (usize, usize) {
    (REFUSED_AT.with(std::cell::Cell::get), MAX_ATOMS)
}

/// `size_refusal` as the JSON object of the params: `{"max":8000,"atoms":8001}` (keys in that order).
pub fn size_params() -> String {
    let (atoms, max) = size_refusal();
    format!("{{\"max\":{max},\"atoms\":{atoms}}}")
}

/// Adds `n` atoms to the count of the import: the key `IMPORT_SIZE` when the file is above `MAX_ATOMS` in all.
pub(crate) fn admit(info: &mut Imported, n: usize) -> Result<(), &'static str> {
    info.atoms_read.read = info.atoms_read.read.saturating_add(n);
    if info.atoms_read.read > info.atoms_read.limit {
        REFUSED_AT.with(|c| c.set(info.atoms_read.read));
        Err(IMPORT_SIZE)
    } else {
        Ok(())
    }
}

/// The atoms a SMILES text writes, counted on its characters (no parse): a bracket atom, an organic-subset symbol (`Cl` and `Br` are
/// one) or an aromatic one, or `*`. A text the reader refuses may count differently; the count is the bound before the reader runs.
pub(crate) fn smiles_atoms(smiles: &str) -> usize {
    let (mut n, mut inside) = (0, false);
    for c in smiles.chars() {
        match c {
            '[' if !inside => {
                inside = true;
                n += 1;
            }
            ']' => inside = false,
            _ if inside => {}
            'A'..='Z' | 'b' | 'c' | 'n' | 'o' | 'p' | 's' | '*' => n += 1,
            _ => {}
        }
    }
    n
}

impl Document {
    /// The document as a `mol/1` record: atoms in pool order, hydrogens as the labels show them, the drawn coordinates as a layer.
    /// An abbreviation is expanded: its attachment atom takes the place of the labelled atom and its other atoms follow the pool,
    /// with placeholder positions next to it. An R group has no place in the record: a helium stands in (see `to_molfile`).
    pub fn to_mol(&self) -> Mol {
        let mut atoms: Vec<mzlab_mol::Atom> = Vec::new();
        let mut xy: Vec<Vec<f64>> = Vec::new();
        let mut extra: Vec<(usize, Mol, Document)> = Vec::new();
        let (sums, free) = (self.order_sums(), self.all_hydrogens());
        for (i, a) in self.atoms.iter().enumerate() {
            xy.push(vec![a.x, a.y]);
            let group = match label::kind(&a.lab) {
                Some(label::Kind::Group(smiles)) => Mol::from_smiles(smiles).ok(),
                _ => None,
            };
            if let Some(g) = group.filter(|g| !g.atoms.is_empty()) {
                // the bonds drawn on the label use the free valence of the attachment atom: its hydrogens, then the unpaired
                // electrons a bracket atom of the table stands with on its own
                let mut first = g.atoms[0].clone();
                let used = sums.get(&a.id).copied().unwrap_or(0).min(255) as u8;
                first.rad = first.rad.saturating_sub(used.saturating_sub(first.h));
                first.h = first.h.saturating_sub(used);
                atoms.push(first);
                let (placed, _) = Document::from_mol(&g);
                extra.push((i, g, placed));
                continue;
            }
            let r = !a.lab.is_empty();
            atoms.push(mzlab_mol::Atom {
                el: if r { R_STAND_IN.into() } else { a.el.clone() },
                iso: if r { 0 } else { a.iso },
                chg: if r { 0 } else { a.chg },
                rad: if r { 0 } else { a.rad },
                h: free[i] as u8,
            });
        }
        let index = self.index_map();
        let at = |id: u32| index.get(&id).copied().unwrap_or(0) as u32;
        let mut bonds: Vec<mzlab_mol::Bond> = self
            .bonds
            .iter()
            .map(|b| {
                let (i, j) = (at(b.a), at(b.b));
                mzlab_mol::Bond {
                    a: i.min(j),
                    b: i.max(j),
                    o: b.o,
                }
            })
            .collect();
        for (i, g, placed) in &extra {
            // atom 0 of the group is the labelled atom; the others are appended
            let base = atoms.len();
            let index = |k: u32| if k == 0 { *i } else { base + k as usize - 1 } as u32;
            let (ox, oy) = (
                self.atoms[*i].x - placed.atoms[0].x,
                self.atoms[*i].y - placed.atoms[0].y,
            );
            for (k, a) in g.atoms.iter().enumerate().skip(1) {
                atoms.push(a.clone());
                xy.push(vec![
                    round4(placed.atoms[k].x + ox),
                    round4(placed.atoms[k].y + oy),
                ]);
            }
            for b in &g.bonds {
                let (p, q) = (index(b.a), index(b.b));
                bonds.push(mzlab_mol::Bond {
                    a: p.min(q),
                    b: p.max(q),
                    o: b.o,
                });
            }
        }
        let mut m = Mol::new(atoms, bonds, Vec::new(), Vec::new());
        if !self.atoms.is_empty() {
            m.coords = Some(Coords {
                dim: 2,
                xy,
                from: crate::NAME.into(),
            });
        }
        m
    }

    /// A document from a record: ids 1.. in record order; coordinates scaled so that the median bond is 1. Returns whether the
    /// positions are placeholders.
    pub fn from_mol(m: &Mol) -> (Document, bool) {
        let n = m.atoms.len() as u32;
        let mut d = Document {
            next: n + m.bonds.len() as u32 + 1,
            ..Document::default()
        };
        for (i, a) in m.atoms.iter().enumerate() {
            let p = m.coords.as_ref().and_then(|c| c.xy.get(i));
            let (x, y) = p.map_or((0.0, 0.0), |p| (p[0], p[1]));
            d.atoms.push(Atom {
                id: i as u32 + 1,
                el: a.el.clone(),
                x,
                y,
                chg: a.chg,
                iso: a.iso,
                rad: a.rad,
                h: None,
                lab: String::new(),
                map: 0,
                more: Vec::new(),
            });
        }
        for (i, b) in m.bonds.iter().enumerate() {
            d.bonds.push(Bond {
                id: n + i as u32 + 1,
                a: b.a + 1,
                b: b.b + 1,
                o: b.o,
                s: 0,
                more: Vec::new(),
            });
        }
        // keep a hydrogen count only where the valence rules would show another one
        let shown = d.all_hydrogens();
        for (i, a) in m.atoms.iter().enumerate() {
            if shown[i] != a.h as u32 {
                d.atoms[i].h = Some(a.h);
            }
        }
        let placeholder = m.coords.is_none() && !m.atoms.is_empty();
        if placeholder {
            layout::computed(&mut d, m);
        } else {
            d.normalise();
        }
        d.wedges_from_record(m);
        // one atom alone has no layout to speak of: its position is not a placeholder worth a word
        (d, placeholder && m.atoms.len() > 1)
    }

    /// The stereo of a record as wedge marks on this drawing: the record, with the coordinates of the drawing, is written as a
    /// molfile by `mzlab-mol` (one wedge per defined centre, a wavy mark per unknown one, chosen by its own parity rule) and the
    /// marks of its bond lines are taken. A record without stereo, or too large for V2000, leaves the drawing unmarked.
    fn wedges_from_record(&mut self, m: &Mol) {
        let mut rec = with_unknown_double_bonds(m);
        if rec.stereo.is_empty() {
            return;
        }
        // the stereo groups would make the writer choose V3000; the marks are the same without them
        rec.groups.clear();
        rec.coords = Some(Coords {
            dim: 2,
            xy: self.atoms.iter().map(|a| vec![a.x, a.y]).collect(),
            from: crate::NAME.into(),
        });
        let text = rec.to_molfile(crate::NAME);
        // the first single bond between two atoms, by the pair; and the first double bond
        let mut pairs: std::collections::HashMap<(u32, u32), usize> =
            std::collections::HashMap::new();
        let mut doubles: std::collections::HashMap<(u32, u32), usize> =
            std::collections::HashMap::new();
        for (k, x) in self.bonds.iter().enumerate().rev() {
            match x.o {
                1 => pairs.insert((x.a.min(x.b), x.a.max(x.b)), k),
                2 => doubles.insert((x.a.min(x.b), x.a.max(x.b)), k),
                _ => None,
            };
        }
        for (i, j, order, mark) in bond_lines(&text, self.atoms.len(), self.bonds.len()) {
            let (Some(a), Some(b)) = (self.atoms.get(i), self.atoms.get(j)) else {
                continue;
            };
            let (a, b) = (a.id, b.id);
            // a double bond whose E/Z the record does not know: "either"
            if order == 2 && mark == 3 {
                if let Some(&k) = doubles.get(&(a.min(b), a.max(b))) {
                    crate::bonddisp::ez_put(&mut self.bonds[k].more, true);
                }
                continue;
            }
            let s = match mark {
                1 => WEDGE_UP,
                6 => WEDGE_DOWN,
                4 => WEDGE_WAVY,
                _ => continue,
            };
            if let Some(&k) = pairs.get(&(a.min(b), a.max(b))) {
                let bond = &mut self.bonds[k];
                (bond.a, bond.b, bond.s) = (a, b, s);
            }
        }
    }
}

/// The smallest ring a double bond can be in and still carry E/Z (as `mzlab-mol` counts it).
const MIN_EZ_RING: usize = 8;

/// The record with an `unknown` element on each double bond that can carry E/Z and has none (a SMILES `CC=CC`, a molfile double
/// bond marked "either"): drawn, its geometry would say E or Z, so the drawing marks it "either". Tetrahedral centres are left as
/// they are. A double bond can carry E/Z when it is in no ring smaller than `MIN_EZ_RING`, neither end has another double bond
/// (an allene), and each end has one other neighbour (or, with none, one hydrogen: the =NH of an imine), or two of different
/// constitution (`classes`). Two substituents that differ
/// only through stereo elsewhere are not seen (no mark: the drawing says what it said before). Linear in practice, unlike a full
/// search of the stereo sites, which can try every assignment of the other sites.
fn with_unknown_double_bonds(m: &Mol) -> Mol {
    use mzlab_mol::{Status, Stereo};
    // the double bonds that already carry a stereo mark, as a set: a scan of the list for each double bond is quadratic
    let marked: std::collections::HashSet<(u32, u32)> = (m.stereo.iter())
        .filter_map(|s| match s {
            Stereo::Db { a, b, .. } => Some((*a, *b)),
            _ => None,
        })
        .collect();
    let has = |a: u32, b: u32| marked.contains(&(a.min(b), a.max(b)));
    let n = m.atoms.len();
    let mut adj: Vec<Vec<(usize, u8)>> = vec![Vec::new(); n];
    for b in &m.bonds {
        let (a, c) = (b.a as usize, b.b as usize);
        if a < n && c < n {
            adj[a].push((c, b.o));
            adj[c].push((a, b.o));
        }
    }
    // an end has a substituent besides the other end: an atom, or a lone hydrogen facing a lone pair (the =NH of an imine)
    let lone_h = |at: usize| m.atoms.get(at).is_some_and(|x| x.h == 1);
    let bare = |at: usize, other: usize| adj[at].iter().any(|x| x.0 != other) || lone_h(at);
    let mut rec = m.clone();
    // the ring test is a search a few atoms deep, so it comes first: a double bond of a small ring (the ring of a benzene) never
    // needs the classes
    let open: Vec<(usize, usize)> = (m.bonds.iter())
        .filter(|b| b.o == 2 && (b.a as usize) < n && (b.b as usize) < n && !has(b.a, b.b))
        .map(|b| (b.a as usize, b.b as usize))
        .filter(|&(a, b)| bare(a, b) && bare(b, a) && !in_small_ring(&adj, a, b))
        .collect();
    if open.is_empty() {
        return rec;
    }
    // the substituents of an end other than the other end
    let subs_of = |at: usize, other: usize| -> Vec<usize> {
        (adj[at].iter())
            .filter(|x| x.0 != other)
            .map(|x| x.0)
            .collect()
    };
    // the classes only tell two substituents of one end apart: they are asked for those pairs
    let pairs: Vec<(usize, usize)> = (open.iter())
        .flat_map(|&(a, b)| [(a, b), (b, a)])
        .filter_map(|(at, other)| match subs_of(at, other)[..] {
            [x, y] => Some((x, y)),
            _ => None,
        })
        .collect();
    let cls = classes(m, &adj, &pairs);
    let end_fits = |at: usize, other: usize| {
        let subs = subs_of(at, other);
        let cumulated = adj[at].iter().any(|x| x.0 != other && x.1 == 2);
        !cumulated
            && match subs[..] {
                [] => lone_h(at),
                [_] => true,
                [x, y] => cls[x] != cls[y],
                _ => false,
            }
    };
    for (a, b) in open {
        if end_fits(a, b) && end_fits(b, a) {
            rec.stereo.push(Stereo::Db {
                a: a.min(b) as u32,
                b: a.max(b) as u32,
                refs: None,
                cfg: None,
                status: Status::Unknown,
            });
        }
    }
    rec
}

/// The constitution class of each atom: element, charge, mass number, hydrogens and bonds, refined by the classes of the
/// neighbours until no class splits (stereo is not looked at). Only the classes of the atoms of `pairs` are wanted: the
/// refinement stops as soon as every pair is told apart, and what it returns holds for those pairs (the partition is the
/// coarsest one that no class of its splits further, whatever the order of the refinement).
///
/// Each round looks only at the atoms next to an atom whose class changed in the round before (the others have the signature they
/// had), so a change that travels along a long chain costs a few atoms a round, not the whole molecule.
fn classes(m: &Mol, adj: &[Vec<(usize, u8)>], pairs: &[(usize, usize)]) -> Vec<usize> {
    use std::collections::BTreeMap;
    let n = adj.len();
    let keys: Vec<String> = (m.atoms.iter().zip(adj))
        .map(|(a, nb)| {
            format!(
                "{} {} {} {} {} {}",
                a.el,
                a.chg,
                a.iso,
                a.h,
                a.rad,
                nb.len()
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    sorted.dedup();
    let mut cls: Vec<usize> = (keys.iter())
        .map(|k| sorted.binary_search(k).unwrap_or(0))
        .collect();
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); sorted.len()];
    // where each atom stands in the list of its class, so that it leaves it in constant time
    let mut at = vec![0; n];
    for (v, &c) in cls.iter().enumerate() {
        at[v] = members[c].len();
        members[c].push(v);
    }
    let apart = |cls: &[usize]| pairs.iter().all(|&(x, y)| cls[x] != cls[y]);
    // the atoms whose signature may have changed: all of them at first
    let mut dirty: Vec<usize> = (0..n).collect();
    let mut flagged = vec![false; n];
    while !dirty.is_empty() && !apart(&cls) {
        for &v in &dirty {
            flagged[v] = true;
        }
        let signature = |v: usize| -> Vec<(u8, usize)> {
            let mut s: Vec<(u8, usize)> = adj[v].iter().map(|&(j, o)| (o, cls[j])).collect();
            s.sort_unstable();
            s
        };
        let mut by_class: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &v in &dirty {
            by_class.entry(cls[v]).or_default().push(v);
        }
        // the moves of the round, decided on the classes the round starts with and made after
        let mut moved: Vec<(usize, usize)> = Vec::new();
        let mut next_id = members.len();
        for (&c, ds) in &by_class {
            let mut groups: BTreeMap<Vec<(u8, usize)>, Vec<usize>> = BTreeMap::new();
            for &v in ds {
                groups.entry(signature(v)).or_default().push(v);
            }
            // the atoms of the class nobody touched keep the signature they all had: they stay in the class, with the touched
            // atoms that now have the same signature
            let stays = if members[c].len() > ds.len() {
                members[c]
                    .iter()
                    .find(|&&v| !flagged[v])
                    .map(|&v| signature(v))
            } else {
                None
            };
            let keep = match stays {
                Some(sig) => sig,
                // every atom of the class is touched: the largest group keeps the class
                None => (groups.iter())
                    .max_by_key(|(_, g)| g.len())
                    .map(|(s, _)| s.clone())
                    .unwrap_or_default(),
            };
            for (sig, group) in groups {
                if sig != keep {
                    for v in group {
                        moved.push((v, next_id));
                    }
                    next_id += 1;
                }
            }
        }
        for &v in &dirty {
            flagged[v] = false;
        }
        dirty.clear();
        members.resize(next_id, Vec::new());
        for &(v, to) in &moved {
            let from = cls[v];
            members[from].swap_remove(at[v]);
            if let Some(&w) = members[from].get(at[v]) {
                at[w] = at[v];
            }
            cls[v] = to;
            at[v] = members[to].len();
            members[to].push(v);
        }
        // the atoms next to a moved atom are the ones to look at next
        for &(v, _) in &moved {
            for &(j, _) in &adj[v] {
                if !flagged[j] {
                    flagged[j] = true;
                    dirty.push(j);
                }
            }
        }
        for &v in &dirty {
            flagged[v] = false;
        }
    }
    cls
}

/// Whether the bond `a`-`b` is in a ring of fewer than `MIN_EZ_RING` atoms: a path from `a` to `b` without the bond, shorter
/// than the ring (breadth first, cut at the depth that matters).
fn in_small_ring(adj: &[Vec<(usize, u8)>], a: usize, b: usize) -> bool {
    // the search stops a few atoms from `a`: its visited atoms are a small set, never a vector the size of the molecule (one per
    // double bond would make the import quadratic)
    let mut seen = std::collections::HashSet::from([a]);
    let mut front = vec![a];
    for _ in 1..MIN_EZ_RING - 1 {
        let mut next = Vec::new();
        for &x in &front {
            for &(y, _) in &adj[x] {
                if x == a && y == b {
                    continue;
                }
                if y == b {
                    return true;
                }
                if seen.insert(y) {
                    next.push(y);
                }
            }
        }
        front = next;
    }
    false
}

impl Document {
    /// Sets the wedge marks as drawn on the bond lines of a V2000 molfile of this document (bond lines in pool order): the first
    /// atom of a marked line is the narrow end.
    pub(crate) fn mark_wedges(&self, molfile: String, record_atoms: usize) -> String {
        if self.bonds.iter().all(|b| b.s == 0 && !b.either()) || !molfile.contains("V2000") {
            return molfile;
        }
        let first = 4 + record_atoms;
        let mut lines: Vec<String> = molfile.split('\n').map(str::to_string).collect();
        let index = self.index_map();
        for (k, b) in (self.bonds.iter().enumerate()).filter(|(_, b)| b.s != 0 || b.either()) {
            let (Some(&i), Some(&j)) = (index.get(&b.a), index.get(&b.b)) else {
                continue;
            };
            let Some(line) = lines.get_mut(first + k).filter(|l| l.len() >= 12) else {
                continue;
            };
            let mark = match b.s {
                // a double bond whose E/Z is unknown: "either" is 3 on a double bond
                0 => 3,
                WEDGE_UP => 1,
                WEDGE_DOWN => 6,
                _ => 4,
            };
            *line = format!(
                "{:>3}{:>3}{:>3}{:>3}{}",
                i + 1,
                j + 1,
                b.o,
                mark,
                &line[12..]
            );
        }
        lines.join("\n")
    }

    /// The document as a record with its stereo: the molfile as drawn, read back by `mzlab-mol` (its rules decide what the wedges
    /// mean). A drawing its reader refuses gives the record without stereo.
    /// The ids of the atoms the record calls stereocentres: the defined tetrahedral centres of `to_mol_stereo` (the wedges as
    /// drawn). An enhanced-stereo group (`stereo.group`) goes on these only.
    pub fn stereocentres(&self) -> std::collections::HashSet<u32> {
        (self.to_mol_stereo().stereo.iter())
            .filter_map(|s| match s {
                mzlab_mol::Stereo::Tetra {
                    c,
                    status: mzlab_mol::Status::Defined,
                    ..
                } => self.atoms.get(*c as usize).map(|a| a.id),
                _ => None,
            })
            .collect()
    }

    pub fn to_mol_stereo(&self) -> Mol {
        let m = self.to_mol();
        // without the R-group marks: the reader of the record refuses `R#`, the stand-in element carries the stereo through
        let text = self.mark_wedges(m.to_molfile(crate::NAME), m.atoms.len());
        Mol::from_molfile(&text).unwrap_or(m)
    }

    /// Scales the coordinates so that the median bond length is 1 (a drawing without bonds, or one whose median is 1 within
    /// `SCALE_NOISE`, is left alone).
    fn normalise(&mut self) {
        let index = self.index_map();
        let mut len: Vec<f64> = self
            .bonds
            .iter()
            .filter_map(|b| {
                Some((
                    self.atoms.get(*index.get(&b.a)?)?,
                    self.atoms.get(*index.get(&b.b)?)?,
                ))
            })
            .map(|(p, q)| m::hypot(p.x - q.x, p.y - q.y))
            .collect();
        m::sort_by(&mut len, |a, b| a.total_cmp(b).is_lt());
        // a median within the rounding of the coordinates (4 decimals) of 1 is 1: a drawing written at its own scale comes back at
        // that scale, where scaling by 1/0.99998 again at every save and open would move the atoms far from the origin a little each time
        let k = len
            .get(len.len() / 2)
            .copied()
            .filter(|&m| m > 1e-6 && (m - 1.0).abs() > SCALE_NOISE)
            .map_or(1.0, |m| 1.0 / m);
        for a in &mut self.atoms {
            a.x = round4(a.x * k);
            a.y = round4(a.y * k);
        }
    }

    /// The whole canvas as one molfile (V2000, or V3000 above 999 atoms or bonds: see `to_molfile_v3000`), written by `mzlab-mol`,
    /// with the wedge marks as drawn, abbreviations expanded and R groups as `R#` atoms with their `M  RGP` numbers.
    pub fn to_molfile(&self) -> String {
        self.molfile(false)
    }

    /// The molfile for the structure check: as `to_molfile`, but an R group is the query atom `A` (any atom), which the check reads.
    pub fn to_molfile_for_check(&self) -> String {
        self.molfile(true)
    }

    /// The title line of the files this drawing is written as: the title of its first structure that has one (the name of a SMILES
    /// line, say), else the name of the program.
    pub fn file_title(&self) -> String {
        Some(self.title())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| crate::NAME.into())
    }

    fn molfile(&self, r_as_query: bool) -> String {
        let m = self.to_mol();
        if m.atoms.len() > 999 || m.bonds.len() > 999 {
            return self.v3000(m, r_as_query);
        }
        let text = self.mark_wedges(m.to_molfile(&self.file_title()), m.atoms.len());
        self.mark_chiral(self.mark_maps(self.mark_r_groups(text, r_as_query)))
    }

    /// Sets the chiral flag of a V2000 molfile of this document (the fifth field of the counts line) when the drawing says its
    /// configuration is absolute: it has a stereocentre and every stereocentre is in the group `abs`. That is all a V2000 file can
    /// say of the groups (an `and` or an `or` group, or a centre outside the groups, leaves the flag off, and the groups are
    /// listed as lost by the loss manifest). A reader of this repository assumes no group from the flag.
    fn mark_chiral(&self, molfile: String) -> String {
        // (the version is read on the counts line alone, as `chiral_flag` reads it: a title or a data field that holds the
        // word must not be taken for it)
        let v2000 = molfile.lines().nth(3).is_some_and(|l| l.contains("V2000"));
        if !self.atoms.iter().any(|a| a.has_stg()) || !v2000 {
            return molfile;
        }
        let centres = self.stereocentres();
        let absolute = !centres.is_empty()
            && (self.atoms.iter())
                .filter(|a| centres.contains(&a.id))
                .all(|a| a.stg() == "abs");
        if !absolute {
            return molfile;
        }
        let mut lines: Vec<String> = molfile.split('\n').map(str::to_string).collect();
        if let Some(counts) = lines
            .get_mut(3)
            .filter(|l| l.len() >= 15 && l.is_char_boundary(15))
        {
            counts.replace_range(12..15, "  1");
        }
        lines.join("\n")
    }

    /// Writes the R groups on the atom lines of a V2000 molfile of this document (the stand-in element becomes `R#`, or `A` for
    /// the check) and their numbers as `M  RGP` lines.
    fn mark_r_groups(&self, molfile: String, r_as_query: bool) -> String {
        let groups: Vec<(usize, u8)> = self
            .atoms
            .iter()
            .enumerate()
            .filter_map(|(i, a)| match label::kind(&a.lab) {
                Some(label::Kind::R(n)) => Some((i, n)),
                _ => None,
            })
            .collect();
        if groups.is_empty() || !molfile.contains("V2000") {
            return molfile;
        }
        let mut lines: Vec<String> = molfile.split('\n').map(str::to_string).collect();
        for &(i, n) in &groups {
            let symbol = match (r_as_query, n) {
                (true, _) => "A  ",
                (false, 0) => "R  ",
                (false, _) => "R# ",
            };
            if let Some(line) = lines.get_mut(4 + i).filter(|l| l.len() >= 34) {
                line.replace_range(31..34, symbol);
            }
        }
        let numbered: Vec<String> = groups
            .iter()
            .filter(|g| g.1 > 0 && !r_as_query)
            .map(|&(i, n)| format!("M  RGP  1{:>4}{:>4}", i + 1, n))
            .collect();
        if let Some(end) = lines.iter().position(|l| l == "M  END") {
            lines.splice(end..end, numbered);
        }
        lines.join("\n")
    }
}

/// The bond lines of a V2000 molfile written by `mzlab-mol`, as (first atom, second atom, order, stereo mark), atoms from 0.
fn bond_lines(molfile: &str, atoms: usize, bonds: usize) -> Vec<(usize, usize, u8, u8)> {
    if !molfile.contains("V2000") {
        return Vec::new();
    }
    let field = |l: &str, k: usize| l.get(k..k + 3).and_then(|f| f.trim().parse::<usize>().ok());
    molfile
        .split('\n')
        .skip(4 + atoms)
        .take(bonds)
        .filter_map(|l| {
            Some((
                field(l, 0)?.checked_sub(1)?,
                field(l, 3)?.checked_sub(1)?,
                field(l, 6)? as u8,
                field(l, 9)? as u8,
            ))
        })
        .collect()
}

/// What a saved `mzdraw/1` document holds, as (atoms, bonds, objects), for the offer to restore it; `None` for a text that is
/// not a readable document or for an empty one (nothing worth offering).
pub fn saved_summary(text: &str) -> Option<(usize, usize, usize)> {
    let d = Document::from_json(text.trim()).ok()?;
    (!d.is_empty()).then_some((d.atoms.len(), d.bonds.len(), d.objects.len()))
}

/// `import` for the bytes of a file: a PNG or a PDF saved by mzDraw gives the document it carries, a binary CDX file (found by
/// its magic, `VjCD0100`) is read by `cdx`, anything else is read as text.
pub fn import_bytes(bytes: &[u8]) -> Result<(Document, Imported), &'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let d = crate::png::carried(bytes).ok_or("error.draw2.pngPlain")??;
        let info = Imported {
            format: "png",
            ..Imported::default()
        };
        return Ok((d, info));
    }
    if bytes.starts_with(b"%PDF-") {
        let d = crate::pdf::carried(bytes).ok_or("error.draw2.pdfPlain")??;
        let info = Imported {
            format: "pdf",
            ..Imported::default()
        };
        return Ok((d, info));
    }
    if crate::cdx::is_cdx(bytes) {
        let mut info = Imported {
            format: "cdx",
            ..Imported::default()
        };
        let tree = crate::cdx::tree(bytes).ok_or(crate::cdx::KEY)?;
        info.code_page_runs = tree.code_page_runs;
        info.props_skipped = tree.props_skipped;
        let d = crate::cdxml::from_tree(&tree.root, &mut info, crate::cdx::KEY)?;
        return checked(d, info, crate::cdx::KEY);
    }
    import(std::str::from_utf8(bytes).map_err(|_| "error.draw2.import")?)
}

/// Reads a structure text: an `mzdraw/1` document, a molfile or an SDF (V2000/V3000; every record, side by side) or SMILES (one
/// per line). The error is an i18n key.
pub fn import(text: &str) -> Result<(Document, Imported), &'static str> {
    read(text, MAX_ATOMS)
}

/// `import` without the limit of `MAX_ATOMS`, for a text the program wrote itself (the round trip of `loss`: written with its
/// coordinates, so no layout runs) and has its own bounds.
pub(crate) fn import_unbounded(text: &str) -> Result<(Document, Imported), &'static str> {
    read(text, usize::MAX)
}

/// How far from 1 the median bond of a file may be and still be taken for 1: coordinates are kept to 4 decimals, so a bond of length 1
/// drawn at an angle measures up to about 0.00015 off.
const SCALE_NOISE: f64 = 3e-4;

fn read(text: &str, limit: usize) -> Result<(Document, Imported), &'static str> {
    let t = text.trim();
    let mut info = Imported::default();
    info.atoms_read.limit = limit;
    // a transformation: the record `trasf/1` with its two records, one JSON text per line; the first line says it (`trasf/1`, or `mol/1`
    // when the records come first), so a KET file or a document that mentions the text is not taken for one
    let first = t.lines().next().unwrap_or("");
    if t.lines().count() > 1
        && first.starts_with('{')
        && serde_json::from_str::<serde_json::Value>(first)
            .is_ok_and(|v| v["format"] == "trasf/1" || v["format"] == "mol/1")
    {
        let d = crate::trasf::from_trasf(t, &mut info)?;
        return checked(d, info, crate::trasf::READ);
    }
    if t.starts_with('{') {
        // a JSON text with a `root` and no `format` is a KET file
        let ket = serde_json::from_str::<serde_json::Value>(t).ok();
        if let Some(v) = ket.filter(|v| v["root"].is_object() && v.get("format").is_none()) {
            info.format = "ket";
            let d = crate::ket::from_ket(&v, &mut info)?;
            return checked(d, info, "error.draw2.ket");
        }
        info.format = crate::brand::SLUG;
        return Ok((Document::from_json(t)?, info));
    }
    if t.contains("<CDXML") {
        info.format = "cdxml";
        let d = crate::cdxml::from_cdxml(t, &mut info)?;
        return checked(d, info, "error.draw2.cdxml");
    }
    if t.contains("<cml") || t.contains("<molecule") || t.contains(":cml") {
        info.format = "cml";
        let d = crate::cml::from_cml(t, &mut info)?;
        return checked(d, info, "error.draw2.cml");
    }
    if t.starts_with('<') {
        // an SVG written by mzDraw carries its document; a picture of another program has no structure to read
        info.format = "svg";
        let d = crate::svg::carried(t).ok_or("error.draw2.svgPlain")??;
        return Ok((d, info));
    }
    if t.starts_with("$RXN") || t.starts_with("$RDFILE") {
        info.format = "rxn";
        let d = crate::rxn::from_rxn(t, &mut info)?;
        return checked(d, info, "error.draw2.rxn");
    }
    if text.contains("M  END") {
        info.format = "molfile";
        let mut all = Document::default();
        for (k, record) in text.split("$$$$").enumerate() {
            // what is left of the `$$$$` line of the record before (the first record keeps its empty title line)
            let record = match k {
                0 => extra_blank_line(record),
                _ => (record.strip_prefix("\r\n"))
                    .or(record.strip_prefix('\n'))
                    .unwrap_or(record),
            };
            if !record.contains("M  END") {
                continue;
            }
            if info.records == MAX_RECORDS {
                info.skipped += 1;
                continue;
            }
            let (mut d, placeholder) = record_of(record, &mut info)?;
            info.placeholder |= placeholder;
            // the data fields of the record are kept on its first atom
            let (data, ann, left) = formats::sdf_data(record);
            info.data_left += left;
            info.no_pathway += usize::from(
                data.iter()
                    .any(|(k, _)| k.trim().eq_ignore_ascii_case("TP_ID")),
            );
            if let Some(a) = d.atoms.first_mut() {
                a.set_data(&data);
                if !ann.is_empty() {
                    a.set_ann(&ann);
                }
            }
            info.records += 1;
            all.append(d);
        }
        return checked(all, info, "error.draw2.molfile");
    }
    if t.is_empty() {
        return Err("error.draw2.import");
    }
    info.format = "smiles";
    let mut all = Document::default();
    // OpenSMILES, "SMILES Files": one SMILES per line, what follows the first space or tab is the name of the record, LF and CR/LF
    // end a line, a blank line and a line that starts with a space or a tab are ignored; nothing is stripped into the SMILES
    let mut broken: Vec<usize> = Vec::new();
    for (n, line) in text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .enumerate()
    {
        if line.is_empty() || line.starts_with([' ', '\t']) || line.trim().is_empty() {
            continue;
        }
        // at most MAX_RECORDS lines are parsed, good or broken: the work is bounded by that many lines of the input, whatever its size
        if info.records + broken.len() == MAX_RECORDS {
            info.skipped += 1;
            continue;
        }
        let (smiles, name, cut, open) = smiles_record(line);
        // the atoms are counted on the characters, before any reader runs
        admit(
            &mut info,
            smiles_atoms(smiles.split([' ', '\t']).next().unwrap_or(smiles)),
        )?;
        // a reaction SMILES (`reactants>agents>products`) is drawn as a reaction file is; a molecule may have dative bonds
        let core = smiles.split([' ', '\t']).next().unwrap_or(smiles);
        let read = match crate::rsmiles::reaction(core) {
            Ok(Some([r, a, p])) => {
                let side = |part: &str, info: &mut Imported| -> Option<Vec<Document>> {
                    (crate::rsmiles::molecules(part).into_iter())
                        .map(|m| smiles_molecule(m, info))
                        .collect()
                };
                match (side(r, &mut info), side(a, &mut info), side(p, &mut info)) {
                    (Some(r), Some(a), Some(p)) if !(r.is_empty() && p.is_empty()) => {
                        // the CXSMILES tail of a reaction line (stereo groups, coordinates of its molecules) is not read: said
                        info.reaction_tails += usize::from(smiles.len() > core.len());
                        Some(crate::rxn::reaction_of(r, p, a))
                    }
                    _ => None,
                }
            }
            Ok(None) => smiles_molecule(smiles, &mut info),
            Err(()) => None,
        };
        let Some(mut d) = read else {
            broken.push(n + 1);
            continue;
        };
        if let Some(a) = d.atoms.first_mut() {
            a.set_title(&name);
        }
        info.records += 1;
        info.names_cut += usize::from(cut);
        info.cx_unterminated += usize::from(open);
        all.append(d);
    }
    if info.records == 0 {
        return Err(if broken.is_empty() {
            "error.draw2.import"
        } else {
            "error.draw2.smiles"
        });
    }
    info.smiles_lines = broken;
    checked(all, info, "error.draw2.smiles")
}

/// What a CXSMILES tail (the text after the SMILES: blanks, then `|...|`) holds that is not read, as (atoms marked as radicals,
/// other fields, S-groups: `Sg:` and `SgD:`, counted as the S-groups of a molfile). The fields are separated by commas outside the brackets of the coordinates (`(x,y,z;...)`) and the dollars of
/// the labels (`$...$`); a field starts with `(`, `$` or a head that ends in `:` (`&1:`, `^1:`, `c:`), and a piece without one
/// goes on with the list of the field before it. The stereo groups (`a:`, `&n:`, `on:`) are read and are not counted.
fn cx_unread(tail: &str) -> (usize, usize, usize) {
    let Some(body) = tail.trim_start_matches([' ', '\t']).strip_prefix('|') else {
        return (0, 0, 0);
    };
    let body = body.find('|').map_or(body, |end| &body[..end]);
    let (mut pieces, mut from, mut round, mut dollar) = (Vec::new(), 0, 0usize, false);
    for (i, c) in body.char_indices() {
        match c {
            // a dollar inside the brackets of the coordinates opens no label
            '$' if round == 0 => dollar = !dollar,
            '(' if !dollar => round += 1,
            ')' if !dollar => round = round.saturating_sub(1),
            ',' if !dollar && round == 0 => {
                pieces.push(&body[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    pieces.push(&body[from..]);
    #[derive(PartialEq)]
    enum Field {
        Group,
        Radical,
        Sgroup,
        Other,
    }
    let number = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let (mut radicals, mut fields, mut groups, mut last) = (0, 0, 0, Field::Other);
    for piece in pieces.into_iter().filter(|p| !p.trim().is_empty()) {
        let head = match piece.chars().next() {
            Some('(' | '$') => None,
            // an atom of a list that goes on (`Sg:n:1,2,4::ht`: the `4::ht` is no head)
            Some(c) if c.is_ascii_digit() => None,
            _ => piece.split_once(':').map(|(head, _)| head),
        };
        let opens = piece.starts_with(['(', '$']) || head.is_some();
        if !opens {
            // one more atom of the list of the field before it
            radicals += usize::from(last == Field::Radical);
            continue;
        }
        last = match head {
            Some("a") => Field::Group,
            Some(h) if (h.starts_with('&') || h.starts_with('o')) && number(&h[1..]) => {
                Field::Group
            }
            Some(h) if h.starts_with('^') && number(&h[1..]) => Field::Radical,
            Some("Sg" | "SgD") => Field::Sgroup,
            _ => Field::Other,
        };
        radicals += usize::from(last == Field::Radical);
        groups += usize::from(last == Field::Sgroup);
        fields += usize::from(last == Field::Other);
    }
    (radicals, fields, groups)
}

/// One molecule of a SMILES (with its CXSMILES tail): its dative bonds (`->`, `<-`, `rsmiles::datives`) made bonds of the kind
/// `dative` from the donor to the acceptor, its R groups and its atom maps read. `None` when the reader refuses it.
fn smiles_molecule(smiles: &str, info: &mut Imported) -> Option<Document> {
    // the dative arrows of the SMILES itself: the CXSMILES tail after the first blank (labels may hold `->`) is kept as it is
    let at = smiles.find([' ', '\t']).unwrap_or(smiles.len());
    let (core, tail) = smiles.split_at(at);
    let (plain, pairs) = crate::rsmiles::datives(core).ok()?;
    let plain = plain + tail;
    let (clean, labels) = formats::r_atoms(&plain);
    let m = Mol::from_smiles(&clean).ok()?;
    let (mut d, placeholder) = labelled(&m, labels, info);
    d.set_maps(crate::maps::of_smiles(&plain), info);
    info.placeholder |= placeholder;
    // the `?` and the `return None` below are defensive: no text is known that reaches them (about forty were tried; `rsmiles::datives` and
    // the reader refused every dative bond that does not fit first), but that is not proved, and they stay so that an unforeseen one is a
    // broken line and never a panic of the `.wasm`
    for (donor, acceptor) in pairs {
        let (x, y) = (d.atoms.get(donor)?.id, d.atoms.get(acceptor)?.id);
        let b = (d.bonds.iter_mut()).find(|b| (b.a, b.b) == (x, y) || (b.a, b.b) == (y, x))?;
        if b.o != 1 {
            return None;
        }
        (b.a, b.b, b.s) = (x, y, 0);
        crate::bonddisp::k_put(&mut b.more, "dative");
    }
    // what the tail holds beyond the stereo groups is not read: said, never dropped without a word. Counted here, when the record is
    // kept, so a molecule refused above (a dative bond that does not fit) leaves no note for a record that is not in the drawing
    let (radicals, fields, groups) = cx_unread(tail);
    info.cx_radicals += radicals;
    info.cx_fields += fields;
    info.sgroups += groups;
    Some(d)
}

/// A line of a SMILES file: the SMILES (with its CXSMILES tail, `|...|`, when the first word after it opens one), the name of the
/// record (the rest of the line: a control character, a tab included, is a space; at most `MAX_TITLE` characters) and whether the
/// name was cut to that length, and whether the name opens like a tail (`|`) that is never closed: it is the name all the same, and the
/// import says so (`draw2.import.cxUnterminated`).
fn smiles_record(line: &str) -> (&str, String, bool, bool) {
    let at = line.find([' ', '\t']).unwrap_or(line.len());
    let (mut smiles, mut rest) = line.split_at(at);
    let tail = rest.trim_start_matches([' ', '\t']);
    let mut open = false;
    if let Some(body) = tail.strip_prefix('|') {
        match body.find('|') {
            Some(close) => {
                let end = line.len() - rest.len() + (rest.len() - tail.len()) + close + 2;
                (smiles, rest) = (&line[..end], &line[end..]);
            }
            None => open = true,
        }
    }
    let spaced: String = (rest.trim_matches([' ', '\t']).chars())
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let cut = spaced.chars().count() > crate::doc::MAX_TITLE;
    let name: String = spaced.chars().take(crate::doc::MAX_TITLE).collect();
    (smiles, name.trim_end().to_string(), cut, open)
}

/// The drawing of one molfile record (V2000 or V3000), and whether its positions are placeholders; what the drawing does not
/// keep is counted in `info`.
pub(crate) fn record_of(
    record: &str,
    info: &mut Imported,
) -> Result<(Document, bool), &'static str> {
    let (clean, labels) = formats::prepare(record, info);
    // the strict reader takes no V3000 record without atoms: the empty drawing this program writes as V3000 is an empty drawing
    if empty_v3000(&clean) {
        return Ok((Document::default(), false));
    }
    let m = Mol::from_molfile(&clean).map_err(|_| "error.draw2.molfile")?;
    admit(info, m.atoms.len())?;
    let (mut d, placeholder) = labelled(&m, labels, info);
    d.set_maps(crate::maps::of_molfile(&clean), info);
    // the chiral flag of the record says something about every wedged centre; no group is assumed from it (E20): the centres left
    // without a group are counted with the value of the flag, and the import says what the flag means
    if d.bonds.iter().any(|b| matches!(b.s, 1 | 2)) {
        let centres = d.stereocentres();
        let open = (d.atoms.iter())
            .filter(|a| centres.contains(&a.id) && a.stg().is_empty())
            .count();
        match chiral_flag(&clean) {
            Some(true) => info.chiral_on += open,
            Some(false) => info.chiral_off += open,
            None => {}
        }
    }
    Ok((d, placeholder))
}

/// A V3000 record whose counts say no atom and no bond, and which holds no atom line.
fn empty_v3000(molfile: &str) -> bool {
    let mut atoms = false;
    let mut lines = 0;
    let mut counts = None;
    for l in molfile.lines().filter_map(|l| l.strip_prefix("M  V30 ")) {
        let l = l.trim();
        match l {
            "BEGIN ATOM" => atoms = true,
            "END ATOM" => atoms = false,
            _ if atoms => lines += 1,
            _ => {}
        }
        if let Some(c) = l.strip_prefix("COUNTS ") {
            counts = Some(c.split_whitespace().take(2).all(|n| n == "0"));
        }
    }
    (molfile.lines().nth(3)).is_some_and(|l| l.contains("V3000"))
        && counts == Some(true)
        && lines == 0
}

/// The chiral flag of a molfile record: the fifth field of the counts line of V2000 (columns 13 to 15), the fifth number of
/// `M  V30 COUNTS` of V3000 (absent there: off). `None` for a text with no counts line.
pub(crate) fn chiral_flag(molfile: &str) -> Option<bool> {
    let counts = molfile.lines().nth(3)?;
    if counts.contains("V2000") {
        return Some(counts.get(12..15).is_some_and(|f| f.trim() == "1"));
    }
    if counts.contains("V3000") {
        let line = molfile
            .lines()
            .find_map(|l| l.strip_prefix("M  V30 COUNTS "))?;
        return Some(line.split_whitespace().nth(4) == Some("1"));
    }
    None
}

/// A molfile pasted with one blank line too many before its title: the counts line stands one line late (line 5 and not line 4),
/// and the blank line is dropped. A molfile with an empty title line has its counts on line 4 and is left as it is.
fn extra_blank_line(record: &str) -> &str {
    let counts = |l: Option<&str>| l.is_some_and(|l| l.contains("V2000") || l.contains("V3000"));
    let mut lines = record.lines();
    let blank = lines.next().is_some_and(|l| l.trim().is_empty());
    if blank && !counts(record.lines().nth(3)) && counts(record.lines().nth(4)) {
        let at = record.find('\n').map_or(0, |i| i + 1);
        return &record[at..];
    }
    record
}

/// A file may hold what a document does not (a coordinate far outside the bound): it is refused with `key`, not half kept.
fn checked(
    d: Document,
    info: Imported,
    key: &'static str,
) -> Result<(Document, Imported), &'static str> {
    if d.consistent() {
        Ok((d, info))
    } else {
        Err(key)
    }
}

/// The enhanced-stereo groups a reader put on the atoms, settled as at the end of a patch: a group only stands on a stereocentre
/// of the drawing (the wedges it has), so one on another atom is taken away and said as not kept (`draw2.import.stereoGroups`,
/// one per group name that lost an atom), and the numbers left are compacted (`and1` dropped and `and2` kept is read `and1`; a
/// file that numbers its groups 1 and 3 is read 1 and 2). Nothing is computed for a drawing without a group.
pub(crate) fn settle_read_groups(d: &mut Document, info: &mut Imported) {
    if d.atoms.iter().any(|a| !a.stg().is_empty()) {
        let centres = d.stereocentres();
        let mut dropped = std::collections::BTreeSet::new();
        for a in &mut d.atoms {
            if !a.stg().is_empty() && !centres.contains(&a.id) {
                dropped.insert(a.stg());
                a.set_stg("");
            }
        }
        info.stereo_groups += dropped.len();
        d.compact_groups();
    }
}

/// The drawing of a record whose atoms `labels` (index, label) are stand-ins of R groups: they get their label back. What the
/// drawing does not keep of the record is counted in `info`.
pub(crate) fn labelled(
    m: &Mol,
    labels: Vec<(usize, String)>,
    info: &mut Imported,
) -> (Document, bool) {
    let (mut d, placeholder) = Document::from_mol(m);
    // the enhanced-stereo groups are kept on their atoms (`stereo.group`): `abs`, and the `and` and `or` groups numbered in the order of
    // the record; a group with an atom the drawing does not have is said as not kept
    let (mut and, mut or) = (0, 0);
    for g in &m.groups {
        let sg = match g.kind {
            mzlab_mol::GroupKind::Abs => "abs".to_string(),
            mzlab_mol::GroupKind::And => {
                and += 1;
                format!("and{and}")
            }
            mzlab_mol::GroupKind::Or => {
                or += 1;
                format!("or{or}")
            }
        };
        let fits =
            crate::doc::stg_valid(&sg) && g.atoms.iter().all(|&i| (i as usize) < d.atoms.len());
        if !fits {
            info.stereo_groups += usize::from(g.kind != mzlab_mol::GroupKind::Abs);
            continue;
        }
        for &i in &g.atoms {
            d.atoms[i as usize].set_stg(&sg);
        }
    }
    settle_read_groups(&mut d, info);
    // the bonds the file drew from one atom to the other: dative and hydrogen bonds (the donor is the first atom of the line)
    for (from, to, kind) in std::mem::take(&mut info.links) {
        let ids = (
            d.atoms.get(from).map(|a| a.id),
            d.atoms.get(to).map(|a| a.id),
        );
        // the reader may order the bonds as it likes: the bond is found by its two atoms
        if let (Some(f), Some(t)) = ids
            && let Some(b) = d
                .bonds
                .iter_mut()
                .find(|b| (b.a, b.b) == (f, t) || (b.a, b.b) == (t, f))
        {
            b.o = 1;
            crate::bonddisp::k_put(&mut b.more, kind);
            (b.a, b.b) = (f, t);
        }
    }
    for (i, lab) in labels {
        if let Some(a) = d.atoms.get_mut(i) {
            (a.el, a.h, a.lab) = ("C".into(), None, lab);
        }
    }
    (d, placeholder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_dropped_on_read_for_not_being_a_centre_leaves_no_gap() {
        // a record whose first `and` group stands on atom 0, no stereocentre of the drawing (the file readers of `mzlab-mol` drop
        // such an atom themselves; a record built otherwise may hold it): the group is dropped and counted, the second is read and1
        let mut m = Mol::from_smiles("C[C@H](O)[C@@H](F)Cl").unwrap();
        m.groups = vec![
            mzlab_mol::StereoGroup {
                kind: mzlab_mol::GroupKind::And,
                atoms: vec![0],
            },
            mzlab_mol::StereoGroup {
                kind: mzlab_mol::GroupKind::And,
                atoms: vec![3],
            },
            mzlab_mol::StereoGroup {
                kind: mzlab_mol::GroupKind::Or,
                atoms: vec![1],
            },
        ];
        let mut info = Imported::default();
        let (d, _) = labelled(&m, Vec::new(), &mut info);
        let groups: Vec<(u32, String)> = (d.atoms.iter())
            .filter(|a| a.has_stg())
            .map(|a| (a.id, a.stg()))
            .collect();
        assert_eq!(groups, [(2, "or1".into()), (4, "and1".into())]);
        assert_eq!(info.stereo_groups, 1);
        // the ranks written are the ones read
        assert_eq!(d.to_smiles().unwrap(), "C[C@H](O)[C@@H](F)Cl |&1:3,o1:1|");
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    /// The class partition as it was before the incremental refinement: every round recomputes every atom, from text keys. Kept here
    /// as the reference the new one is held to.
    fn classes_reference(m: &Mol, adj: &[Vec<(usize, u8)>]) -> Vec<usize> {
        let rank = |keys: Vec<String>| -> Vec<usize> {
            let mut sorted = keys.clone();
            sorted.sort();
            sorted.dedup();
            keys.iter()
                .map(|k| sorted.binary_search(k).unwrap_or(0))
                .collect()
        };
        let mut cls = rank(
            (m.atoms.iter().zip(adj))
                .map(|(a, nb)| {
                    format!(
                        "{} {} {} {} {} {}",
                        a.el,
                        a.chg,
                        a.iso,
                        a.h,
                        a.rad,
                        nb.len()
                    )
                })
                .collect(),
        );
        let mut count = 0;
        loop {
            let distinct = cls.iter().collect::<std::collections::BTreeSet<_>>().len();
            if distinct == count {
                return cls;
            }
            count = distinct;
            cls = rank(
                (0..cls.len())
                    .map(|i| {
                        let mut nb: Vec<(u8, usize)> =
                            adj[i].iter().map(|&(j, o)| (o, cls[j])).collect();
                        nb.sort();
                        format!("{} {nb:?}", cls[i])
                    })
                    .collect(),
            );
        }
    }

    fn adjacency(m: &Mol) -> Vec<Vec<(usize, u8)>> {
        let mut adj = vec![Vec::new(); m.atoms.len()];
        for b in &m.bonds {
            adj[b.a as usize].push((b.b as usize, b.o));
            adj[b.b as usize].push((b.a as usize, b.o));
        }
        adj
    }

    /// A small deterministic generator of numbers (the tests have no random source and need none).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, below: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % below
        }
    }

    /// A synthetic tree-shaped molecule as SMILES: each carbon has at most two children and one double bond, so the valence holds;
    /// the same few substituents repeat, so classes of equal atoms are common.
    fn tree(rng: &mut Lcg, depth: u32, budget: &mut u32) -> String {
        *budget = budget.saturating_sub(1);
        let mut s = String::from("C");
        let children = if depth == 0 || *budget == 0 {
            0
        } else {
            rng.next(3)
        };
        let double_at = rng.next(4);
        for k in 0..children {
            let double = k == double_at && rng.next(2) == 0;
            let child = if depth == 1 || *budget == 0 || rng.next(3) == 0 {
                let pool: &[&str] = if double {
                    &["C", "O", "N"]
                } else {
                    &["C", "O", "N", "F", "Cl"]
                };
                pool[rng.next(pool.len() as u64) as usize].to_string()
            } else {
                tree(rng, depth - 1, budget)
            };
            let bond = if double { "=" } else { "" };
            if k + 1 < children {
                s += &format!("({bond}{child})");
            } else {
                s += &format!("{bond}{child}");
            }
        }
        s
    }

    #[test]
    fn the_classes_are_those_of_the_full_refinement_on_every_pair() {
        let mut rng = Lcg(7);
        let mut checked = 0;
        for _ in 0..400 {
            let mut budget = 40;
            let smiles = tree(&mut rng, 6, &mut budget);
            let Ok(m) = Mol::from_smiles(&smiles) else {
                continue;
            };
            let adj = adjacency(&m);
            let n = m.atoms.len();
            let all: Vec<(usize, usize)> = (0..n)
                .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
                .collect();
            let (new, old) = (classes(&m, &adj, &all), classes_reference(&m, &adj));
            for &(i, j) in &all {
                assert_eq!(new[i] == new[j], old[i] == old[j], "{smiles}: {i} {j}");
            }
            // asked for one pair only, the answer for that pair is the same
            if let Some(&(i, j)) = all.get(rng.next(all.len().max(1) as u64) as usize) {
                let one = classes(&m, &adj, &[(i, j)]);
                assert_eq!(
                    one[i] == one[j],
                    old[i] == old[j],
                    "{smiles}: {i} {j} alone"
                );
            }
            checked += 1;
        }
        assert!(checked > 300, "{checked}");
    }

    /// Ring systems with a slot after each atom for a substituent (`{}`): cyclohexane, naphthalene, adamantane, cubane, a spiro
    /// system and a bicycle with a bridge. They are symmetric, fused or caged: many atoms have the same class, and the classes
    /// split only through the substituents.
    const RING_TEMPLATES: [&str; 7] = [
        "C1{}C{}C{}C{}C{}C{}1",
        "c1{}c{}c{}c2{}c{}c{}c{}c{}c2{}c{}1",
        "C1{}C2{}C{}C3{}C{}C1{}C{}C{}2C{}3",
        "C12{}C3{}C4{}C1{}C5{}C2{}C3{}C45{}",
        "C1{}C{}C{}C2{}(C{}C{}C{}2)C{}1",
        "C1{}C{}C2{}C{}C{}C1{}C{}2",
        "C1{}C{}C{}C{}1.C1{}C{}C{}C{}1",
    ];

    #[test]
    fn the_classes_of_ring_systems_are_those_of_the_full_refinement_on_every_pair() {
        let mut rng = Lcg(11);
        let mut checked = 0;
        let mut read = [0; RING_TEMPLATES.len()];
        for round in 0..210 {
            let template = RING_TEMPLATES[round % RING_TEMPLATES.len()];
            // one mode puts the same substituent on every slot (the most symmetric case), the other chooses at random
            let uniform = (round / RING_TEMPLATES.len()).is_multiple_of(3);
            let mut budget = 6;
            let same = {
                let t = tree(&mut rng, 2, &mut budget);
                if rng.next(2) == 0 {
                    String::new()
                } else {
                    format!("({t})")
                }
            };
            let mut smiles = String::new();
            for (k, part) in template.split("{}").enumerate() {
                smiles += part;
                if k + 1 == template.split("{}").count() {
                    break;
                }
                smiles += &if uniform {
                    same.clone()
                } else if rng.next(3) == 0 {
                    let mut budget = 6;
                    format!("({})", tree(&mut rng, 2, &mut budget))
                } else {
                    String::new()
                };
            }
            let Ok(m) = Mol::from_smiles(&smiles) else {
                continue;
            };
            read[round % RING_TEMPLATES.len()] += 1;
            let adj = adjacency(&m);
            let n = m.atoms.len();
            let all: Vec<(usize, usize)> = (0..n)
                .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
                .collect();
            let (new, old) = (classes(&m, &adj, &all), classes_reference(&m, &adj));
            for &(i, j) in &all {
                assert_eq!(new[i] == new[j], old[i] == old[j], "{smiles}: {i} {j}");
                // asked for this pair alone the refinement stops as soon as the two are apart: the answer is the same
                let one = classes(&m, &adj, &[(i, j)]);
                assert_eq!(
                    one[i] == one[j],
                    old[i] == old[j],
                    "{smiles}: {i} {j} alone"
                );
            }
            checked += 1;
        }
        // every template is read at least a few times (a template the reader refuses would test nothing)
        assert!(read.iter().all(|&n| n >= 10), "{read:?}");
        assert!(checked > 150, "{checked}");
    }

    #[test]
    fn classes_of_a_long_chain_with_two_equal_ends_are_found() {
        // the two methyls of the end `=C(C)C` stand alone in the pair asked for: they are equal, and the refinement has to run to
        // the end of the chain to know it
        let m = Mol::from_smiles(&format!("CC(C)=C{}", "C".repeat(300))).unwrap();
        let adj = adjacency(&m);
        let cls = classes(&m, &adj, &[(0, 2)]);
        assert_eq!(cls[0], cls[2]);
        assert_ne!(cls[0], cls[1]);
    }

    #[test]
    fn the_atoms_of_a_smiles_are_counted_on_its_characters() {
        for (smiles, n) in [
            ("", 0),
            ("CCO", 3),
            ("ClCCBr", 4),
            ("c1ccccc1", 6),
            ("C[C@H](N)C(=O)[O-]", 6),
            ("[Na+].[Cl-]", 2),
            ("[*:1]C*", 3),
            ("C%12CC%12", 3),
            ("[nH]1cccc1", 5),
            ("CC>CO>CCO", 7),
            ("[13CH3][2H]", 2),
        ] {
            assert_eq!(smiles_atoms(smiles), n, "{smiles}");
        }
    }

    #[test]
    fn the_limit_is_added_over_the_records_of_one_import() {
        let mut info = Imported::default();
        assert_eq!(admit(&mut info, MAX_ATOMS - 1), Ok(()));
        assert_eq!(admit(&mut info, 1), Ok(()));
        assert_eq!(admit(&mut info, 1), Err(IMPORT_SIZE));
        // the count and the limit are bookkeeping: they are no part of what two imports are compared on
        assert_eq!(info, Imported::default());
        // an uncapped read (the round trip of `loss`) has no limit
        let mut free = Imported::default();
        free.atoms_read.limit = usize::MAX;
        assert_eq!(admit(&mut free, 10 * MAX_ATOMS), Ok(()));
    }

    #[test]
    fn what_a_cxsmiles_tail_holds_and_is_not_read_is_counted() {
        // (radicals, other fields, S-groups). Nothing but stereo groups: read, nothing to say
        assert_eq!(cx_unread(" |a:1,&1:3,5,o2:7|"), (0, 0, 0));
        assert_eq!(cx_unread(""), (0, 0, 0));
        assert_eq!(cx_unread(" a name, with: commas"), (0, 0, 0));
        // radicals: one per atom listed, over more than one field
        assert_eq!(cx_unread(" |^1:0|"), (1, 0, 0));
        assert_eq!(cx_unread("\t|^1:0,2,^2:4|"), (3, 0, 0));
        // coordinates and labels are one field each, whatever commas and colons they hold
        assert_eq!(cx_unread(" |(0,0,;1.5,0,;3,0,)|"), (0, 1, 0));
        assert_eq!(cx_unread(" |$;a,b:c;$|"), (0, 1, 0));
        assert_eq!(cx_unread(" |$_AV:;x;$,c:1,3,t:5|"), (0, 3, 0));
        // the positional variation `m:` and the hierarchy `SgH:` are fields the drawing has no place for
        assert_eq!(cx_unread(" |m:1:0.2,SgH:1:0|"), (0, 2, 0));
        // S-groups are counted as those of a molfile, a list of atoms going on after its head
        assert_eq!(cx_unread(" |Sg:n:1,2,4::ht,SgD:0:note:::::|"), (0, 0, 2));
        // all together, the groups not counted
        assert_eq!(
            cx_unread(" |&1:1,(0,0,;1,0,),^1:2,3,$;;R$,o1:0|"),
            (2, 2, 0)
        );
        // a tail that is not closed counts to the end of the line (the import does not call it a tail: see `smiles_record`)
        assert_eq!(cx_unread(" |^1:0"), (1, 0, 0));
        assert_eq!(cx_unread(" |^1:0,(0,0,;1,0,"), (1, 1, 0));
        // a dollar inside the brackets of the coordinates opens no label: the comma after it still ends the field
        assert_eq!(cx_unread(" |(1,$,2),^1:0|"), (1, 1, 0));
        assert_eq!(cx_unread(" |$a,(b$,^1:0|"), (1, 1, 0));
        // on a structure: drawn without them, said
        let (d, info) = import("C[CH2] |^1:1,(0,0,;1.5,0,)|").unwrap();
        assert_eq!((d.atoms.len(), info.cx_radicals, info.cx_fields), (2, 1, 1));
        let notes = info.notes();
        assert!(notes.contains(&("draw2.import.cxRadicals", 1)));
        assert!(notes.contains(&("draw2.import.cxFields", 1)));
        let (_, info) = import("C[C@H](O)F |&1:1|").unwrap();
        assert_eq!((info.cx_radicals, info.cx_fields, info.sgroups), (0, 0, 0));
        let (_, info) = import("*CC(*)C |$star_e;;;star_e;$,Sg:n:1,2,4::ht|").unwrap();
        assert_eq!((info.cx_fields, info.sgroups), (1, 1));
    }

    #[test]
    fn a_tail_that_is_never_closed_is_the_name_of_the_record_and_is_said() {
        let (smiles, name, _, open) = smiles_record("CC |^1:0");
        assert_eq!((smiles, name.as_str(), open), ("CC", "|^1:0", true));
        // a closed tail, a name with a bar inside and no tail are not
        assert!(!smiles_record("CC |^1:0| ethane").3);
        assert!(!smiles_record("CC ethane|x").3);
        assert!(!smiles_record("CC").3);
        let (d, info) = import("CC |^1:0\nCO methanol").unwrap();
        assert_eq!(d.atoms.len(), 4);
        assert_eq!((info.cx_unterminated, info.cx_radicals), (1, 0));
        assert!(info.notes().contains(&("draw2.import.cxUnterminated", 1)));
        // an unterminated line that is itself refused is not a record of the drawing: it says nothing (the other line is kept)
        let (d, info) = import("C(( |^1:0\nCC").unwrap();
        assert_eq!(
            (d.atoms.len(), info.cx_unterminated, info.smiles_lines.len()),
            (2, 0, 1)
        );
        assert!(!info
            .notes()
            .iter()
            .any(|n| n.0 == "draw2.import.cxUnterminated"));
    }

    #[test]
    fn a_line_that_is_refused_leaves_no_count_of_its_tail() {
        // the ring closure of a dative bond that does not fit (`rsmiles::datives` refuses it) with a tail that would count radicals,
        // fields and S-groups: the line is said as broken, and the counts are those of the line that was kept
        let (d, info) = import("CC |^1:0|\nC1->C1C |^1:0,(0,0,;1,0,),Sg:n:0,1::ht|").unwrap();
        assert_eq!((d.atoms.len(), info.smiles_lines.clone()), (2, vec![2]));
        assert_eq!((info.cx_radicals, info.cx_fields, info.sgroups), (1, 0, 0));
        // the same with the broken line first
        let (_, info) = import("C1->C1C |^1:0,(0,0,;1,0,),Sg:n:0,1::ht|\nCC |^1:0|").unwrap();
        assert_eq!((info.cx_radicals, info.cx_fields, info.sgroups), (1, 0, 0));
        // the molecules of a reaction carry no tail of their own (the tail of a reaction line is the generic `reactionTail`), so a refused
        // molecule of a reaction has none to count either: only the kept line's radical is counted
        let (_, info) = import("CC |^1:0|\nC1->C1C>>CC").unwrap();
        assert_eq!((info.cx_radicals, info.smiles_lines.len()), (1, 1));
    }
}
