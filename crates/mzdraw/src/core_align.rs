//! `core:align`: the structures that hold a core are turned so that the core lies as it does in the structure it was named in.
//! A series of compounds then stands in one orientation. The core is found by the substructure search of `mzlab-mol`
//! (`SubQuery::matches`); each structure is turned as a whole (a rotation, never a mirror, no layout), so its bonds, angles and
//! configuration are the drawn ones. One `atoms.xy`.

use crate::doc::{round4, Document};
use crate::editor::{Editor, CHANGED, REPAINT};
use crate::ops::Op;
use mzlab_mol::{BondTest, Mol, SubOptions, SubQuery};
use std::collections::{HashMap, HashSet};

/// What `core:align` does: the operations of its one undo step, how many other structures hold the core, how many of them turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aligned {
    pub ops: Vec<Op>,
    pub held: usize,
    pub turned: usize,
}

/// How far (bond lengths, along x or y) a new place may be from the old one and still be the old one (as in a clean-up).
const STILL: f64 = 1.5e-4;

/// The plan of `core:align` for the core `core` (atom ids): at least two atoms of one structure, joined by bonds among
/// themselves (`error.draw2.coreAtoms` otherwise, with the first atom that is not joined; `error.draw2.noAtom` for an atom that is
/// not there). Every other structure in which the core occurs (the same elements, charges and isotopes where the core has them,
/// the same bonds: single, double, triple, or part of an aromatic ring) is turned about the centre of its matched atoms by the
/// angle that brings them nearest to the core as drawn (least squares), and stays where it is. When the core occurs more than
/// once in a structure the occurrence that fits best is taken (the first of equal ones). No structure that holds the core:
/// `error.draw2.coreNone`. A drawing the search cannot read atom for atom, or a search that reaches its step limit:
/// `error.draw2.coreSearch`. Labels count as one atom. Deterministic.
pub fn plan(doc: &Document, core: &[u32]) -> Result<Aligned, (&'static str, u32)> {
    let place: HashMap<u32, usize> = (doc.atoms.iter().enumerate())
        .map(|(i, a)| (a.id, i))
        .collect();
    if let Some(&id) = core.iter().find(|id| !place.contains_key(id)) {
        return Err(("error.draw2.noAtom", id));
    }
    let mut core: Vec<usize> = core.iter().map(|id| place[id]).collect();
    core.sort_unstable();
    core.dedup();
    if core.len() < 2 {
        return Err(("error.draw2.coreAtoms", 0));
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
        return Err(("error.draw2.coreSearch", 0));
    }
    // the core as a query of its own: its atoms in the order of the drawing, the bonds among them; a bond that is part of an
    // aromatic ring of its structure asks for an aromatic bond (the piece of a ring is not aromatic by itself)
    let column: HashMap<usize, u32> = (core.iter().enumerate())
        .map(|(k, &i)| (i, k as u32))
        .collect();
    let aromatic = m.aromatic_bonds();
    let (mut bonds, mut tests) = (Vec::new(), Vec::new());
    for (b, &ar) in m.bonds.iter().zip(&aromatic) {
        if let (Some(&a), Some(&c)) = (column.get(&(b.a as usize)), column.get(&(b.b as usize))) {
            bonds.push(mzlab_mol::Bond { a, b: c, o: b.o });
            tests.push(if ar {
                BondTest::Aromatic
            } else {
                BondTest::Order
            });
        }
    }
    // joined by its own bonds: a walk from the first atom reaches every atom of the core
    let mut seen = vec![false; core.len()];
    let mut walk = vec![0usize];
    seen[0] = true;
    while let Some(k) = walk.pop() {
        for b in &bonds {
            for (x, y) in [(b.a as usize, b.b as usize), (b.b as usize, b.a as usize)] {
                if x == k && !seen[y] {
                    seen[y] = true;
                    walk.push(y);
                }
            }
        }
    }
    if let Some(k) = seen.iter().position(|s| !s) {
        return Err(("error.draw2.coreAtoms", doc.atoms[core[k]].id));
    }
    let mut query = SubQuery::exact(Mol::new(
        core.iter().map(|&i| m.atoms[i].clone()).collect(),
        bonds,
        Vec::new(),
        Vec::new(),
    ));
    query.bonds = tests;
    // a hydrogen drawn as an atom is folded into its neighbour by the search and has no column: such a core is not one
    if query.mapped_atoms() != core.len() {
        return Err(("error.draw2.coreAtoms", 0));
    }
    let found = query
        .matches(&m, &SubOptions::default())
        .map_err(|_| ("error.draw2.coreSearch", 0))?;
    // the structures, and the one the core was named in
    let pieces = crate::layout::pieces(doc);
    let mut piece_of = vec![0usize; doc.atoms.len()];
    for (p, piece) in pieces.iter().enumerate() {
        for id in piece {
            piece_of[place[id]] = p;
        }
    }
    let home = piece_of[core[0]];
    let centre = |idx: &mut dyn Iterator<Item = usize>| {
        let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
        for i in idx {
            (x, y, n) = (x + doc.atoms[i].x, y + doc.atoms[i].y, n + 1.0);
        }
        (x / n, y / n)
    };
    let c0 = centre(&mut core.iter().copied());
    // for each structure the occurrence that fits best: (what is left of the distances after the best turn, the turn, its centre)
    let mut best: HashMap<usize, (f64, f64, (f64, f64))> = HashMap::new();
    for row in &found {
        let row: Vec<usize> = row.iter().map(|&t| t as usize).collect();
        let (Some(&first), true) = (row.first(), row.len() == core.len()) else {
            continue;
        };
        let p = piece_of[first];
        if p == home {
            continue;
        }
        let c1 = centre(&mut row.iter().copied());
        let (mut c, mut s, mut size) = (0.0, 0.0, 0.0);
        for (&t, &q) in row.iter().zip(&core) {
            let a = (doc.atoms[t].x - c1.0, doc.atoms[t].y - c1.1);
            let b = (doc.atoms[q].x - c0.0, doc.atoms[q].y - c0.1);
            c += a.0 * b.0 + a.1 * b.1;
            s += a.0 * b.1 - a.1 * b.0;
            size += a.0 * a.0 + a.1 * a.1 + b.0 * b.0 + b.1 * b.1;
        }
        let fit = crate::m::hypot(c, s);
        // matched atoms on one point say nothing about a direction: no turn
        let turn = if fit < 1e-9 {
            0.0
        } else {
            crate::m::atan2(s, c)
        };
        let left = size - 2.0 * fit;
        if best.get(&p).is_none_or(|b| left < b.0 - 1e-9) {
            best.insert(p, (left, turn, c1));
        }
    }
    if best.is_empty() {
        return Err(("error.draw2.coreNone", 0));
    }
    let mut out = Aligned {
        held: best.len(),
        ..Aligned::default()
    };
    let (mut ids, mut xy) = (Vec::new(), Vec::new());
    let mut turned: HashSet<usize> = HashSet::new();
    for (i, a) in doc.atoms.iter().enumerate() {
        let Some(&(_, turn, c)) = best.get(&piece_of[i]) else {
            continue;
        };
        let (cos, sin) = (crate::m::cos(turn), crate::m::sin(turn));
        let (dx, dy) = (a.x - c.0, a.y - c.1);
        let p = (
            round4(c.0 + dx * cos - dy * sin),
            round4(c.1 + dx * sin + dy * cos),
        );
        if (p.0 - a.x).abs() > STILL || (p.1 - a.y).abs() > STILL {
            ids.push(a.id);
            xy.push(p);
            turned.insert(piece_of[i]);
        }
    }
    out.turned = turned.len();
    if !ids.is_empty() {
        out.ops.push(Op::AtomsXy { atoms: ids, xy });
    }
    Ok(out)
}

impl Editor {
    /// `core:align` on the selected atoms (the button "Turn the others to the selection"). A refusal is in `state().error`.
    pub fn core_align(&mut self) -> u32 {
        let atoms = self.over.sel_atoms.clone();
        match self.core_align_on(&atoms) {
            Ok(()) => REPAINT | CHANGED,
            Err(e) => {
                self.error = e.key;
                REPAINT
            }
        }
    }

    /// `core:align` on named atoms (the command of a request; the page gives the selection): `plan` as one undo step, the arrows
    /// anchored to a structure that turns following it. The live line says how many structures turned; when every structure that
    /// holds the core lies that way already, that nothing changed, with no undo step.
    pub(crate) fn core_align_on(&mut self, atoms: &[u32]) -> Result<(), crate::ops::OpError> {
        let plan = plan(self.doc(), atoms).map_err(|(key, id)| crate::ops::OpError { key, id })?;
        self.error = "";
        if plan.ops.is_empty() {
            self.said = ("draw2.say.arrangedSame", String::new());
            return Ok(());
        }
        let guard = crate::stereo_guard::before(self.doc(), &plan.ops);
        let ops = self.following(&plan.ops);
        self.session.run(&ops)?;
        self.said = ("draw2.say.coreAligned", plan.turned.to_string());
        self.say_stereo(guard);
        self.prune();
        Ok(())
    }
}
