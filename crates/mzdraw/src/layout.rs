//! The single door to 2D layout. The layout is `Mol::layout_2d` of `mzlab-mol`: structures that arrive without coordinates (a
//! SMILES, a molfile without them) are placed by it (`computed`), and the import says so. `clean_up` lays a drawing out again with
//! the same engine (`Mol::layout_2d_fixed`): no layout code is written here, only where the result is put back.

use crate::doc::{round4, Document};
use crate::ops::Op;
use std::collections::{HashMap, HashSet};

/// What a clean-up does: the operations of its one undo step (`atoms.xy` for the atoms that move, then `bond.set` for the wedges
/// turned over so that a centre keeps its configuration), how many atoms move, how many wedges were turned over, and whether the
/// overlap pass of the layout stopped at its work budget (`cut`: the layout it had by then is used, some overlaps may be left).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CleanUp {
    pub ops: Vec<Op>,
    pub moved: usize,
    pub wedges: usize,
    pub cut: bool,
}

/// The step of the grid of angles a cleaned structure is turned back on (degrees): the layout draws rings and zigzags on it, so a
/// structure turned by a multiple of it keeps its vertical and horizontal bonds.
const TURN_STEP: f64 = 30.0;

/// How far (bond lengths, along x or y) a new place may be from the old one and still be the old one: one and a half steps of
/// the four decimals of the document.
const STILL: f64 = 1.5e-4;

/// A clean-up of the atoms `atoms` (all the atoms when the list is empty): the 2D layout of `mzlab-mol` on the drawing as a
/// record with its stereo, every other atom held where it is. A structure cleaned whole is put back on the centre of its old
/// atoms, turned by the multiple of `TURN_STEP` (and mirrored or not) that leaves its atoms nearest to where they were; a
/// structure cleaned in part keeps its other atoms in place and the layout puts the cleaned ones around them. Objects never
/// move. A centre whose neighbours come out the other way round has the wedges that start at it turned over (solid to hashed
/// and back), so its configuration is the one drawn; what still differs after that (a double bond the layout draws the other
/// way) is left to the stereo guard to say. Labels count as one atom (an abbreviation is not expanded). Deterministic: the same
/// drawing and atoms give the same operations. An atom that is not in the drawing is `error.draw2.noAtom`; a drawing the record
/// cannot hold atom for atom is `error.draw2.cleanUp`.
pub fn clean_up(doc: &Document, atoms: &[u32]) -> Result<CleanUp, (&'static str, u32)> {
    let place: HashMap<u32, usize> = (doc.atoms.iter().enumerate())
        .map(|(i, a)| (a.id, i))
        .collect();
    if let Some(&id) = atoms.iter().find(|id| !place.contains_key(id)) {
        return Err(("error.draw2.noAtom", id));
    }
    let wanted: HashSet<u32> = if atoms.is_empty() {
        place.keys().copied().collect()
    } else {
        atoms.iter().copied().collect()
    };
    if doc.atoms.is_empty() {
        return Ok(CleanUp::default());
    }
    // the record of the structures alone, a label as its one atom: atom `i` of the record is atom `i` of the drawing
    let mut plain = Document {
        atoms: doc.atoms.clone(),
        bonds: doc.bonds.clone(),
        next: doc.next,
        ..Document::default()
    };
    for a in &mut plain.atoms {
        a.lab.clear();
    }
    let m = plain.to_mol_stereo();
    if m.atoms.len() != doc.atoms.len() {
        return Err(("error.draw2.cleanUp", 0));
    }
    let fixed: Vec<Option<[f64; 2]>> = (doc.atoms.iter())
        .map(|a| (!wanted.contains(&a.id)).then_some([a.x * LAYOUT_BOND, a.y * LAYOUT_BOND]))
        .collect();
    let (coords, cut) = if fixed.iter().all(Option::is_none) {
        m.layout_2d_checked()
    } else {
        (m.layout_2d_fixed(&fixed), false)
    };
    let mut at: Vec<(f64, f64)> = doc.atoms.iter().map(|a| (a.x, a.y)).collect();
    for (i, p) in coords.xy.iter().enumerate().take(at.len()) {
        if let ([x, y, ..], true) = (&p[..], wanted.contains(&doc.atoms[i].id)) {
            at[i] = (x / LAYOUT_BOND, y / LAYOUT_BOND);
        }
    }
    // a structure cleaned whole has no atom that says where it is: back on its old centre, turned as it was drawn
    for piece in pieces(doc) {
        if piece.iter().all(|id| wanted.contains(id)) {
            let idx: Vec<usize> = piece.iter().map(|id| place[id]).collect();
            put_back(doc, &idx, &mut at);
        }
    }
    let mut moved = (Vec::new(), Vec::new());
    for (a, p) in doc.atoms.iter().zip(&at) {
        let p = (round4(p.0), round4(p.1));
        // a place within the rounding of the document of the old one is the old one: a clean drawing stays as it is, byte for
        // byte (the centre a structure is put back on is a mean, which rounds)
        if (p.0 - a.x).abs() > STILL || (p.1 - a.y).abs() > STILL {
            moved.0.push(a.id);
            moved.1.push(p);
        }
    }
    let mut out = CleanUp {
        moved: moved.0.len(),
        cut,
        ..CleanUp::default()
    };
    if out.moved == 0 {
        return Ok(out);
    }
    out.ops.push(Op::AtomsXy {
        atoms: moved.0,
        xy: moved.1,
    });
    // the wedges of a centre whose neighbours now go round the other way are turned over: the configuration stays the drawn one
    if let Some(then) = crate::stereo_guard::Snapshot::all(doc) {
        let mut after = doc.clone();
        if after.apply(&out.ops).is_ok() {
            let changed: HashSet<u32> = (crate::stereo_guard::changed(&after, &then, false))
                .into_iter()
                .collect();
            for b in (doc.bonds.iter()).filter(|b| matches!(b.s, 1 | 2) && changed.contains(&b.a)) {
                out.ops.push(Op::BondSet {
                    id: b.id,
                    o: None,
                    s: Some(3 - b.s),
                    pos: None,
                    k: None,
                    rev: false,
                });
                out.wedges += 1;
            }
        }
    }
    Ok(out)
}

/// Puts the new places of one structure (`idx`: its atoms, as indices) back where the structure was: on the centre of its old
/// atoms, turned by the multiple of `TURN_STEP`, mirrored or not, that leaves the atoms nearest to their old places (the least
/// sum of squared distances; of two equal fits the one that is not mirrored, then the smaller turn).
fn put_back(doc: &Document, idx: &[usize], at: &mut [(f64, f64)]) {
    let n = idx.len() as f64;
    let mean = |f: &dyn Fn(usize) -> (f64, f64)| {
        let s = idx.iter().fold((0.0, 0.0), |s, &i| {
            let p = f(i);
            (s.0 + p.0, s.1 + p.1)
        });
        (s.0 / n, s.1 / n)
    };
    let old = mean(&|i| (doc.atoms[i].x, doc.atoms[i].y));
    let new = mean(&|i| at[i]);
    // the fit of a turn by `t` is `c cos t + s sin t` (the sum of the products of old and turned new places): the larger the nearer
    let sums = |mirror: bool| {
        idx.iter().fold((0.0, 0.0), |(c, s), &i| {
            let a = (
                at[i].0 - new.0,
                if mirror {
                    new.1 - at[i].1
                } else {
                    at[i].1 - new.1
                },
            );
            let b = (doc.atoms[i].x - old.0, doc.atoms[i].y - old.1);
            (c + a.0 * b.0 + a.1 * b.1, s + a.0 * b.1 - a.1 * b.0)
        })
    };
    let steps = (360.0 / TURN_STEP) as i32;
    let mut best: Option<(f64, bool, i32)> = None;
    for mirror in [false, true] {
        let (c, s) = sums(mirror);
        for k in 0..steps {
            let t = f64::from(k) * TURN_STEP * std::f64::consts::PI / 180.0;
            let fit = c * crate::m::cos(t) + s * crate::m::sin(t);
            // a fit must be better by more than the noise of the sums to replace an earlier one (not mirrored, a smaller turn)
            if best.is_none_or(|b| fit > b.0 + 1e-9 * n) {
                best = Some((fit, mirror, k));
            }
        }
    }
    let Some((_, mirror, k)) = best else {
        return;
    };
    let t = f64::from(k) * TURN_STEP * std::f64::consts::PI / 180.0;
    let (c, s) = (crate::m::cos(t), crate::m::sin(t));
    for &i in idx {
        let a = (
            at[i].0 - new.0,
            if mirror {
                new.1 - at[i].1
            } else {
                at[i].1 - new.1
            },
        );
        at[i] = (old.0 + a.0 * c - a.1 * s, old.1 + a.0 * s + a.1 * c);
    }
}

/// The connected pieces of a document, as lists of atom ids in pool order (each piece in the order a walk along the bonds, in bond
/// order, meets its atoms). Linear in the atoms and bonds.
pub fn pieces(doc: &Document) -> Vec<Vec<u32>> {
    let mut next: HashMap<u32, Vec<u32>> = HashMap::with_capacity(doc.atoms.len());
    for b in &doc.bonds {
        next.entry(b.a).or_default().push(b.b);
        if b.b != b.a {
            next.entry(b.b).or_default().push(b.a);
        }
    }
    let mut seen: HashSet<u32> = HashSet::with_capacity(doc.atoms.len());
    let mut out = Vec::new();
    for a in &doc.atoms {
        if !seen.insert(a.id) {
            continue;
        }
        let mut piece = vec![a.id];
        let mut k = 0;
        while k < piece.len() {
            for &n in next.get(&piece[k]).map_or(&[][..], Vec::as_slice) {
                if seen.insert(n) {
                    piece.push(n);
                }
            }
            k += 1;
        }
        out.push(piece);
    }
    out
}

/// The bond length of `Mol::layout_2d`, in angstrom (its documentation: "bond length 1.5").
const LAYOUT_BOND: f64 = 1.5;

/// Positions for a document made from a record without coordinates (atom `i` of the document is atom `i` of the record): the 2D
/// layout of `mzlab-mol` (rings as regular polygons fused along their shared bonds, chains as a zigzag, pieces left to right), in
/// bond lengths of the drawing.
pub fn computed(doc: &mut Document, m: &mzlab_mol::Mol) {
    let xy = m.layout_2d().xy;
    for (a, p) in doc.atoms.iter_mut().zip(&xy) {
        if let [x, y, ..] = p[..] {
            (a.x, a.y) = (round4(x / LAYOUT_BOND), round4(y / LAYOUT_BOND));
        }
    }
}
