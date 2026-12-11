//! The geometry checks of the report `std/1` (`std.geom.*`, docs/study/arch-std.md section 4): what collides in a drawing, said
//! with ids, so that a caller who cannot see the picture (an agent on the CLI route) reads the collision and moves the atoms.
//!
//! - `std.geom.atomClash`: two atoms closer than `CLASH` bond lengths, bonded or not;
//! - `std.geom.atomOnBond`: an atom within `ON_BOND` bond lengths of a bond it is not an end of (measured to the segment), unless
//!   it already clashes with an end of that bond;
//! - `std.geom.crossing`: two bonds without a shared atom that cross properly (`geom::crossing`, the test the painter uses);
//! - `std.geom.length`: a bond more than `LENGTH_OFF` of the median bond length of its structure away from that median.
//!
//! Coordinates are in bond lengths, so the thresholds are too. Atoms and bonds are put on a uniform grid of one bond length, so
//! the work is linear for a drawing of ordinary density; a bond that would cover more than `LONG_CELLS` cells is kept on a short
//! list and compared with everything instead.

use crate::conform::Finding;
use crate::doc::Document;
use crate::geom::{crossing, Seg};
use crate::m;
use std::collections::BTreeMap;

/// Two atoms closer than this (bond lengths) clash.
pub const CLASH: f64 = 0.3;
/// An atom closer than this (bond lengths) to a bond it is not on lies on that bond.
pub const ON_BOND: f64 = 0.15;
/// A bond further than this fraction of the median length of its structure from that median is off length.
pub const LENGTH_OFF: f64 = 0.15;
/// A bond whose box covers more grid cells than this is compared with everything instead of being put on the grid.
const LONG_CELLS: i64 = 64;

type Cell = (i32, i32);

fn cell(v: f64) -> i32 {
    libm::floor(v) as i32
}

/// The distance from a point to a segment.
fn to_segment(p: (f64, f64), s: Seg) -> f64 {
    let (dx, dy) = (s.2 - s.0, s.3 - s.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - s.0) * dx + (p.1 - s.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    m::hypot(p.0 - (s.0 + t * dx), p.1 - (s.1 + t * dy))
}

/// The geometry findings of a drawing, in no particular order (the report sorts them).
pub(crate) fn findings(doc: &Document) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let atoms = &doc.atoms;
    let finite = |i: usize| atoms[i].x.is_finite() && atoms[i].y.is_finite();

    // atoms by cell
    let mut grid: BTreeMap<Cell, Vec<usize>> = BTreeMap::new();
    for (i, a) in atoms.iter().enumerate() {
        if finite(i) {
            grid.entry((cell(a.x), cell(a.y))).or_default().push(i);
        }
    }

    // two atoms too close: the 3 x 3 cells around each atom hold every atom within one bond length
    for (i, a) in atoms.iter().enumerate().filter(|(i, _)| finite(*i)) {
        let (cx, cy) = (cell(a.x), cell(a.y));
        for gx in cx.saturating_sub(1)..=cx.saturating_add(1) {
            for gy in cy.saturating_sub(1)..=cy.saturating_add(1) {
                for &j in grid.get(&(gx, gy)).map_or(&[][..], |v| &v[..]) {
                    if j > i && m::hypot(a.x - atoms[j].x, a.y - atoms[j].y) < CLASH {
                        out.push(Finding::new(
                            "std.geom.atomClash",
                            &[a.id, atoms[j].id],
                            &[],
                        ));
                    }
                }
            }
        }
    }

    // the bonds as segments between their atoms (a bond with a missing or unplaced end has no segment)
    struct B {
        id: u32,
        a: usize,
        b: usize,
        seg: Seg,
    }
    let index: BTreeMap<u32, usize> = atoms.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let bonds: Vec<B> = (doc.bonds.iter())
        .filter_map(|b| {
            let (&a, &c) = (index.get(&b.a)?, index.get(&b.b)?);
            (finite(a) && finite(c)).then(|| B {
                id: b.id,
                a,
                b: c,
                seg: (atoms[a].x, atoms[a].y, atoms[c].x, atoms[c].y),
            })
        })
        .collect();

    // bonds by cell, their box widened by `ON_BOND` so that an atom beside a bond finds it in its own cell
    let mut bgrid: BTreeMap<Cell, Vec<usize>> = BTreeMap::new();
    let mut long: Vec<usize> = Vec::new();
    for (k, b) in bonds.iter().enumerate() {
        let s = b.seg;
        let (x0, x1) = (cell(s.0.min(s.2) - ON_BOND), cell(s.0.max(s.2) + ON_BOND));
        let (y0, y1) = (cell(s.1.min(s.3) - ON_BOND), cell(s.1.max(s.3) + ON_BOND));
        let cells = (i64::from(x1) - i64::from(x0) + 1) * (i64::from(y1) - i64::from(y0) + 1);
        if cells > LONG_CELLS {
            long.push(k);
            continue;
        }
        for gx in x0..=x1 {
            for gy in y0..=y1 {
                bgrid.entry((gx, gy)).or_default().push(k);
            }
        }
    }

    // an atom on a bond it is not an end of
    let near =
        |i: usize, j: usize| m::hypot(atoms[i].x - atoms[j].x, atoms[i].y - atoms[j].y) < CLASH;
    for (i, a) in atoms.iter().enumerate().filter(|(i, _)| finite(*i)) {
        let here = bgrid.get(&(cell(a.x), cell(a.y)));
        for &k in here.into_iter().flatten().chain(&long) {
            let b = &bonds[k];
            if b.a == i || b.b == i || near(i, b.a) || near(i, b.b) {
                continue;
            }
            if to_segment((a.x, a.y), b.seg) < ON_BOND {
                out.push(Finding::new("std.geom.atomOnBond", &[a.id], &[b.id]));
            }
        }
    }

    // two bonds without a shared atom that cross
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for list in bgrid.values() {
        for (n, &p) in list.iter().enumerate() {
            for &q in &list[n + 1..] {
                pairs.push((p.min(q), p.max(q)));
            }
        }
    }
    for &p in &long {
        for q in (0..bonds.len()).filter(|&q| q != p) {
            pairs.push((p.min(q), p.max(q)));
        }
    }
    m::sort(&mut pairs);
    pairs.dedup();
    for (p, q) in pairs {
        let (x, y) = (&bonds[p], &bonds[q]);
        let shared = x.a == y.a || x.a == y.b || x.b == y.a || x.b == y.b;
        if !shared && crossing(x.seg, y.seg).is_some() {
            out.push(Finding::new("std.geom.crossing", &[], &[x.id, y.id]));
        }
    }

    // a bond off the median length of its structure
    let mut root: Vec<usize> = (0..atoms.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for b in &bonds {
        let (ra, rb) = (find(&mut root, b.a), find(&mut root, b.b));
        root[ra.max(rb)] = ra.min(rb);
    }
    let length = |b: &B| m::hypot(b.seg.2 - b.seg.0, b.seg.3 - b.seg.1);
    let mut by_piece: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for b in &bonds {
        by_piece
            .entry(find(&mut root, b.a))
            .or_default()
            .push(length(b));
    }
    let medians: BTreeMap<usize, f64> = (by_piece.into_iter())
        .map(|(piece, mut l)| {
            m::sort(&mut l);
            let n = l.len();
            (piece, (l[(n - 1) / 2] + l[n / 2]) / 2.0)
        })
        .collect();
    for b in &bonds {
        let median = medians[&find(&mut root, b.a)];
        if (length(b) - median).abs() > LENGTH_OFF * median {
            out.push(Finding::new("std.geom.length", &[], &[b.id]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_to_a_segment_is_to_its_nearest_point() {
        let s = (0.0, 0.0, 2.0, 0.0);
        assert!((to_segment((1.0, 0.5), s) - 0.5).abs() < 1e-12);
        assert!((to_segment((3.0, 0.0), s) - 1.0).abs() < 1e-12);
        assert!((to_segment((-3.0, 4.0), s) - 5.0).abs() < 1e-12);
        assert!((to_segment((3.0, 4.0), (0.0, 0.0, 0.0, 0.0)) - 5.0).abs() < 1e-12);
    }
}
