//! `core:align`: the structures that hold a core are turned so that the core lies as it does in the structure it was named in.
//! A series of compounds then stands in one orientation. The core is found by the substructure search of `mzlab-mol`
//! (`SubQuery::matches`); each structure is turned as a whole (a rotation, no layout), so its bonds, angles and configuration
//! are the drawn ones. One `atoms.xy`. With `mirror` a structure whose core is drawn as the mirror image is flipped as well
//! (when the flipped fit is the better one), and the wedges of its centres are turned over (`bond.set`) so that every
//! configuration stays the drawn one.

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
    /// The structures in which the core occurs more than once (on more than one set of atoms): the occurrence that fits best
    /// after its turn was used, the first of equal ones.
    pub several: usize,
    /// The structures that were flipped (only with `mirror`), and the wedges turned over to keep their configurations.
    pub mirrored: usize,
    pub wedges: usize,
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
pub fn plan(doc: &Document, core: &[u32], mirror: bool) -> Result<Aligned, (&'static str, u32)> {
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
    let (mut bonds, mut tests, mut kinds) = (Vec::new(), Vec::new(), Vec::new());
    for (b, &ar) in m.bonds.iter().zip(&aromatic) {
        if let (Some(&a), Some(&c)) = (column.get(&(b.a as usize)), column.get(&(b.b as usize))) {
            bonds.push(mzlab_mol::Bond { a, b: c, o: b.o });
            tests.push(if ar {
                BondTest::Aromatic
            } else {
                BondTest::Order
            });
            kinds.push((a as usize, c as usize, if ar { 0 } else { b.o }));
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
    let drawn: Vec<(f64, f64)> = core
        .iter()
        .map(|&i| (doc.atoms[i].x, doc.atoms[i].y))
        .collect();
    let same = symmetries(&query.mol.atoms, &kinds);
    turn(
        doc,
        &m,
        &query,
        &drawn,
        &same,
        Some(core[0]),
        "error.draw2.coreAtoms",
        mirror,
    )
}

/// The plan of `core:align` for a template given as a text (a SMILES, whose places are the 2D layout of `mzlab-mol`, or a
/// molfile or a document with its own places): one structure of at least two atoms, read as any structure text is
/// (`error.draw2.coreTemplate` for a text that is none, that holds more than one structure, objects, or fewer than two atoms).
/// Every structure of the drawing in which the template occurs is turned so that the matched atoms lie as the template is
/// drawn; none is a reference, and nothing of the template is added to the drawing. The rest is as in `plan`.
pub fn plan_template(
    doc: &Document,
    template: &str,
    mirror: bool,
) -> Result<Aligned, (&'static str, u32)> {
    const BAD: (&str, u32) = ("error.draw2.coreTemplate", 0);
    let (mut t, _) = crate::io::import(template).map_err(|_| BAD)?;
    if t.atoms.len() < 2 || !t.objects.is_empty() || crate::layout::pieces(&t).len() != 1 {
        return Err(BAD);
    }
    for a in &mut t.atoms {
        a.lab.clear();
    }
    let q = t.to_mol_stereo();
    if q.atoms.len() != t.atoms.len() {
        return Err(BAD);
    }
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
    let drawn: Vec<(f64, f64)> = t.atoms.iter().map(|a| (a.x, a.y)).collect();
    // the stereo of the template is no part of the search: a core is a skeleton
    let kinds: Vec<(usize, usize, u8)> = (q.bonds.iter().zip(q.aromatic_bonds()))
        .map(|(b, ar)| (b.a as usize, b.b as usize, if ar { 0 } else { b.o }))
        .collect();
    let query = SubQuery::exact(Mol::new(q.atoms, q.bonds, Vec::new(), Vec::new()));
    let same = symmetries(&query.mol.atoms, &kinds);
    turn(
        doc,
        &m,
        &query,
        &drawn,
        &same,
        None,
        "error.draw2.coreTemplate",
        mirror,
    )
}

/// The most ways of laying a core on itself that are tried, and the most steps of the walk that finds them (a core with more,
/// a fullerene, is fitted with the ones found by then; the first is always the core as named).
const MAX_SYMMETRIES: usize = 1024;
const MAX_SYMMETRY_STEPS: usize = 200_000;

/// The ways of laying a core on itself: every renumbering of its atoms that keeps the elements (with charge, isotope and radical)
/// and the bonds (`kinds`: the two atoms and the order, 0 for a bond of an aromatic ring). `out[s][k]` is the atom that takes the
/// place of atom `k`. The first is the core as it is; a benzene ring has twelve. The search of `mzlab-mol` gives one way of
/// laying the core on each set of atoms of a structure: the others are that way after one of these.
fn symmetries(atoms: &[mzlab_mol::Atom], kinds: &[(usize, usize, u8)]) -> Vec<Vec<usize>> {
    let n = atoms.len();
    let mut bond: HashMap<(usize, usize), u8> = HashMap::new();
    let mut degree = vec![0usize; n];
    for &(a, b, k) in kinds {
        bond.insert((a.min(b), a.max(b)), k);
        degree[a] += 1;
        degree[b] += 1;
    }
    let alike = |a: usize, b: usize| {
        let (p, q) = (&atoms[a], &atoms[b]);
        (&p.el, p.chg, p.iso, p.rad, degree[a]) == (&q.el, q.chg, q.iso, q.rad, degree[b])
    };
    let between = |a: usize, b: usize| bond.get(&(a.min(b), a.max(b))).copied();
    let (mut out, mut steps) = (Vec::new(), 0usize);
    let mut image: Vec<usize> = Vec::with_capacity(n);
    let mut used = vec![false; n];
    // a walk in the order of the atoms, the candidates in ascending order: the first way found is the core as it is
    let mut next = vec![0usize];
    while let Some(&from) = next.last() {
        let k = image.len();
        if k == n {
            out.push(image.clone());
            if out.len() >= MAX_SYMMETRIES {
                break;
            }
        }
        steps += 1;
        let found = (k < n && steps < MAX_SYMMETRY_STEPS)
            .then(|| {
                (from..n).find(|&c| {
                    !used[c] && alike(k, c) && (0..k).all(|j| between(k, j) == between(c, image[j]))
                })
            })
            .flatten();
        match found {
            Some(c) => {
                if let Some(last) = next.last_mut() {
                    *last = c + 1;
                }
                used[c] = true;
                image.push(c);
                next.push(0);
            }
            None => {
                next.pop();
                if let Some(c) = image.pop() {
                    used[c] = false;
                }
            }
        }
    }
    if out.is_empty() {
        out.push((0..n).collect());
    }
    out
}

/// The turns: `query` (its atom `k` drawn at `drawn[k]`) searched in the record `m` of the drawing (atom `i` of the record is atom
/// `i` of `doc`); the structure that holds the atom `home` of the drawing is the reference and does not move. Each occurrence is
/// tried in every way the core lies on itself (`same`), and the way that fits best is the one used: a ring is not turned by the
/// wrong one of its own symmetries. `no_core` is the refusal for a core that holds a hydrogen drawn as an atom. With `mirror`
/// each way is also fitted flipped (the structure mirrored top to bottom about the centre of its matched atoms, then turned); a
/// flip is used only when it fits better than every way that is not one, so a core that is its own mirror image (a ring) never
/// flips a structure.
#[allow(clippy::too_many_arguments)]
fn turn(
    doc: &Document,
    m: &Mol,
    query: &SubQuery,
    drawn: &[(f64, f64)],
    same: &[Vec<usize>],
    home: Option<usize>,
    no_core: &'static str,
    mirror: bool,
) -> Result<Aligned, (&'static str, u32)> {
    let place: HashMap<u32, usize> = (doc.atoms.iter().enumerate())
        .map(|(i, a)| (a.id, i))
        .collect();
    // a hydrogen drawn as an atom is folded into its neighbour by the search and has no column: such a core is not one
    if query.mapped_atoms() != drawn.len() {
        return Err((no_core, 0));
    }
    let found = query
        .matches(m, &SubOptions::default())
        .map_err(|_| ("error.draw2.coreSearch", 0))?;
    // the structures, and the one the core was named in
    let pieces = crate::layout::pieces(doc);
    let mut piece_of = vec![0usize; doc.atoms.len()];
    for (p, piece) in pieces.iter().enumerate() {
        for id in piece {
            piece_of[place[id]] = p;
        }
    }
    let home = home.map(|i| piece_of[i]);
    let centre = |idx: &mut dyn Iterator<Item = usize>| {
        let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
        for i in idx {
            (x, y, n) = (x + doc.atoms[i].x, y + doc.atoms[i].y, n + 1.0);
        }
        (x / n, y / n)
    };
    let n = drawn.len() as f64;
    let c0 = drawn
        .iter()
        .fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
    // for each structure the occurrence that fits best: (what is left of the distances after the best turn, the turn, its centre,
    // whether the structure is flipped before the turn)
    let mut best: HashMap<usize, (f64, f64, (f64, f64), bool)> = HashMap::new();
    let mut times: HashMap<usize, usize> = HashMap::new();
    for row in &found {
        let row: Vec<usize> = row.iter().map(|&t| t as usize).collect();
        let (Some(&first), true) = (row.first(), row.len() == drawn.len()) else {
            continue;
        };
        let p = piece_of[first];
        if Some(p) == home {
            continue;
        }
        *times.entry(p).or_insert(0usize) += 1;
        let c1 = centre(&mut row.iter().copied());
        for (way, flip) in same
            .iter()
            .flat_map(|w| [(w, false), (w, true)])
            .filter(|&(_, flip)| mirror || !flip)
        {
            let (mut c, mut s, mut size) = (0.0, 0.0, 0.0);
            for (k, q) in drawn.iter().enumerate() {
                let t = row[way[k]];
                let a = (doc.atoms[t].x - c1.0, doc.atoms[t].y - c1.1);
                let a = if flip { (a.0, -a.1) } else { a };
                let b = (q.0 - c0.0, q.1 - c0.1);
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
            // the best fit; of fits that are equally good (a ring lies on itself in more than one way) the one that is no flip,
            // then the smallest turn, then the first
            // (equally good: within what places kept to four decimals can differ by, summed over the atoms)
            let noise = 1e-6 * drawn.len() as f64;
            let better = |b: &(f64, f64, (f64, f64), bool)| {
                left < b.0 - noise
                    || (left <= b.0 + noise
                        && ((!flip && b.3) || (flip == b.3 && turn.abs() < b.1.abs() - 1e-6)))
            };
            if best.get(&p).is_none_or(better) {
                best.insert(p, (left, turn, c1, flip));
            }
        }
    }
    if best.is_empty() {
        return Err(("error.draw2.coreNone", 0));
    }
    let mut out = Aligned {
        held: best.len(),
        several: times.values().filter(|&&n| n > 1).count(),
        ..Aligned::default()
    };
    let (mut ids, mut xy) = (Vec::new(), Vec::new());
    let mut turned: HashSet<usize> = HashSet::new();
    for (i, a) in doc.atoms.iter().enumerate() {
        let Some(&(_, turn, c, flip)) = best.get(&piece_of[i]) else {
            continue;
        };
        let (cos, sin) = (crate::m::cos(turn), crate::m::sin(turn));
        let (dx, dy) = (a.x - c.0, a.y - c.1);
        let dy = if flip { -dy } else { dy };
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
    if ids.is_empty() {
        return Ok(out);
    }
    out.ops.push(Op::AtomsXy { atoms: ids, xy });
    // a flipped structure: the wedges that start at a centre whose neighbours now go round the other way are turned over (solid
    // to hashed and back), so that the configuration stays the drawn one (as a clean-up does)
    let flipped: HashSet<usize> = (best.iter())
        .filter(|(p, b)| b.3 && turned.contains(p))
        .map(|(&p, _)| p)
        .collect();
    out.mirrored = flipped.len();
    let then = (!flipped.is_empty())
        .then(|| crate::stereo_guard::Snapshot::all(doc))
        .flatten();
    if let Some(then) = then {
        let mut after = doc.clone();
        let changed: HashSet<u32> = if after.apply(&out.ops).is_ok() {
            (crate::stereo_guard::changed(&after, &then, false))
                .into_iter()
                .collect()
        } else {
            HashSet::new()
        };
        for b in (doc.bonds.iter()).filter(|b| {
            matches!(b.s, 1 | 2)
                && changed.contains(&b.a)
                && flipped.contains(&piece_of[place[&b.a]])
        }) {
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
    Ok(out)
}

impl Editor {
    /// `core:align` on the selected atoms (the button "Turn the others to the selection"). A refusal is in `state().error`.
    pub fn core_align(&mut self) -> u32 {
        let atoms = self.over.sel_atoms.clone();
        match self.core_align_on(&atoms, false) {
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
    pub(crate) fn core_align_on(
        &mut self,
        atoms: &[u32],
        mirror: bool,
    ) -> Result<(), crate::ops::OpError> {
        let plan =
            plan(self.doc(), atoms, mirror).map_err(|(key, id)| crate::ops::OpError { key, id })?;
        self.core_aligned(plan)
    }

    /// `core:align` with a template text (`plan_template`), as `core_align_on`.
    pub(crate) fn core_align_to(
        &mut self,
        template: &str,
        mirror: bool,
    ) -> Result<(), crate::ops::OpError> {
        let plan = plan_template(self.doc(), template, mirror)
            .map_err(|(key, id)| crate::ops::OpError { key, id })?;
        self.core_aligned(plan)
    }

    fn core_aligned(&mut self, plan: Aligned) -> Result<(), crate::ops::OpError> {
        self.error = "";
        self.core_found = (plan.held, plan.turned, plan.several);
        if plan.ops.is_empty() {
            self.said = ("draw2.say.arrangedSame", String::new());
            return Ok(());
        }
        let guard = crate::stereo_guard::before(self.doc(), &plan.ops);
        let ops = self.following(&plan.ops);
        self.session.run(&ops)?;
        self.said = match (plan.mirrored, plan.several) {
            (0, 0) => ("draw2.say.coreAligned", plan.turned.to_string()),
            (0, n) => (
                "draw2.say.coreAlignedSeveral",
                format!("{}, {n}", plan.turned),
            ),
            // flipped structures are the news (a core that occurred more than once is not said then)
            (f, _) => (
                "draw2.say.coreAlignedMirrored",
                format!("{}, {f}", plan.turned),
            ),
        };
        self.say_stereo(guard);
        self.prune();
        Ok(())
    }
}
