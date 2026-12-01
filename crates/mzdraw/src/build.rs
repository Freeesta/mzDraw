//! Geometry of what the tools build: where a new bond sprouts from an atom, and the atoms and bonds of a ring template placed on
//! the canvas, on an atom or fused on a bond. Lengths are in bond lengths (1.0 = one standard bond).

use crate::doc::Document;
use crate::m;
use crate::ops::{Op, OpError};
use std::f64::consts::{PI, TAU};

/// Atoms closer than this are the same atom when a template lands on existing ones.
const MERGE: f64 = 0.25;

/// Free angles as wide as the widest within this (radians, about 0.06 degrees: the noise of places kept to four decimals) are
/// equally wide.
const TIE: f64 = 1e-3;

/// The direction (radians, y up) a new bond takes from an atom: 30° on a bare atom, a zigzag after one bond, otherwise the middle of
/// the widest free angle. Of free angles that are equally wide (three bonds at 120 degrees), one that lies inside a ring (between
/// two bonds of one ring) gives way to one that does not: a substituent goes outside the ring. With no such difference the first
/// widest one is taken, counted from 0 degrees.
pub fn sprout_angle(doc: &Document, id: u32) -> f64 {
    let Some(a) = doc.atom(id) else {
        return PI / 6.0;
    };
    let mut ang: Vec<(f64, u32)> = doc
        .neighbours(id)
        .iter()
        .filter_map(|&n| doc.atom(n))
        .map(|n| (m::atan2(n.y - a.y, n.x - a.x).rem_euclid(TAU), n.id))
        .collect();
    m::sort_by(&mut ang, |a, b| a.0.total_cmp(&b.0).is_lt());
    match ang.len() {
        0 => PI / 6.0,
        1 => (ang[0].0 + TAU / 3.0).rem_euclid(TAU),
        n => {
            // each free angle: where it starts, how wide it is, the two neighbours it lies between
            let gaps: Vec<(f64, f64, u32, u32)> = (0..n)
                .map(|i| {
                    let next = ang[(i + 1) % n];
                    let to = if i + 1 < n { next.0 } else { next.0 + TAU };
                    (ang[i].0, to - ang[i].0, ang[i].1, next.1)
                })
                .collect();
            let (mut best, mut gap) = (0, -1.0);
            for (i, g) in gaps.iter().enumerate() {
                if g.1 > gap {
                    (best, gap) = (i, g.1);
                }
            }
            let tied: Vec<usize> = (0..n).filter(|&i| gaps[i].1 > gap - TIE).collect();
            if tied.len() > 1 {
                let inside: Vec<bool> = (tied.iter())
                    .map(|&i| same_ring(doc, id, gaps[i].2, gaps[i].3))
                    .collect();
                if inside.contains(&true) && inside.contains(&false) {
                    best = tied[inside.iter().position(|x| !x).unwrap_or(0)];
                }
            }
            (gaps[best].0 + gaps[best].1 / 2.0).rem_euclid(TAU)
        }
    }
}

/// Whether the bonds from `atom` to its neighbours `p` and `q` are two bonds of one ring: `q` is reached from `p` along the bonds
/// without passing through `atom`. Linear in the bonds; asked only on a tie of free angles.
fn same_ring(doc: &Document, atom: u32, p: u32, q: u32) -> bool {
    if p == q {
        return false;
    }
    let mut next: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for b in doc.bonds.iter().filter(|b| b.a != atom && b.b != atom) {
        next.entry(b.a).or_default().push(b.b);
        next.entry(b.b).or_default().push(b.a);
    }
    let mut seen = std::collections::HashSet::from([p]);
    let mut walk = vec![p];
    while let Some(k) = walk.pop() {
        if k == q {
            return true;
        }
        for &n in next.get(&k).map_or(&[][..], Vec::as_slice) {
            if seen.insert(n) {
                walk.push(n);
            }
        }
    }
    false
}

/// Corner positions of the ring, first to last, and whether the first corners are existing atoms (their ids).
struct Frame {
    pts: Vec<(f64, f64)>,
    fixed: Vec<u32>,
}

fn polygon(cx: f64, cy: f64, r: f64, start: f64, n: usize, turn: f64) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let t = start + turn * TAU * i as f64 / n as f64;
            (cx + r * m::cos(t), cy + r * m::sin(t))
        })
        .collect()
}

fn frame(
    doc: &Document,
    n: usize,
    atom: Option<u32>,
    bond: Option<u32>,
    x: f64,
    y: f64,
) -> Result<Frame, OpError> {
    let half = PI / n as f64;
    if let Some(id) = bond {
        let b = doc.bond(id).ok_or(OpError {
            key: "error.draw2.noBond",
            id,
        })?;
        let (p, q) = (doc.atom(b.a), doc.atom(b.b));
        let (Some(p), Some(q)) = (p, q) else {
            return Err(OpError {
                key: "error.draw2.noBond",
                id,
            });
        };
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let len = m::hypot(dx, dy).max(1e-6);
        // the side of the bond with fewer substituents takes the ring
        let side: f64 = [b.a, b.b]
            .iter()
            .flat_map(|&e| doc.neighbours(e))
            .filter(|&m| m != b.a && m != b.b)
            .filter_map(|m| doc.atom(m))
            .map(|m| (dx * (m.y - p.y) - dy * (m.x - p.x)).signum())
            .sum();
        let s = if side > 0.0 { -1.0 } else { 1.0 };
        let apothem = len / (2.0 * m::tan(half));
        let (cx, cy) = (
            (p.x + q.x) / 2.0 - s * dy / len * apothem,
            (p.y + q.y) / 2.0 + s * dx / len * apothem,
        );
        let start = m::atan2(p.y - cy, p.x - cx);
        // corners turn so that q is the corner after p
        let pts = polygon(cx, cy, len / (2.0 * m::sin(half)), start, n, s);
        return Ok(Frame {
            pts,
            fixed: vec![b.a, b.b],
        });
    }
    let r = 1.0 / (2.0 * m::sin(half));
    if let Some(id) = atom {
        let a = doc.atom(id).ok_or(OpError {
            key: "error.draw2.noAtom",
            id,
        })?;
        let dir = sprout_angle(doc, id);
        let (cx, cy) = (a.x + r * m::cos(dir), a.y + r * m::sin(dir));
        return Ok(Frame {
            pts: polygon(cx, cy, r, dir + PI, n, 1.0),
            fixed: vec![id],
        });
    }
    Ok(Frame {
        pts: polygon(x, y, r, PI / 2.0, n, 1.0),
        fixed: Vec::new(),
    })
}

/// The primitive operations of a `ring` operation. A corner that falls on an existing atom reuses it; a side that exists is kept.
pub(crate) fn ring(doc: &Document, op: &Op) -> Result<Vec<Op>, OpError> {
    let Op::Ring {
        n,
        arom,
        atom,
        bond,
        x,
        y,
    } = op
    else {
        return Ok(Vec::new());
    };
    if !(3..=8).contains(n) {
        return Err(OpError {
            key: "error.draw2.ring",
            id: *n as u32,
        });
    }
    let n = *n as usize;
    let f = frame(doc, n, *atom, *bond, *x, *y)?;
    let mut ops = Vec::new();
    let mut next = doc.next;
    let mut ids = Vec::with_capacity(n);
    for (i, &(px, py)) in f.pts.iter().enumerate() {
        let near = doc
            .atoms
            .iter()
            .find(|a| m::hypot(a.x - px, a.y - py) < MERGE)
            .map(|a| a.id);
        let id = f.fixed.get(i).copied().or(near).unwrap_or_else(|| {
            ops.push(Op::AtomAdd {
                map: None,
                id: Some(next),
                el: "C".into(),
                x: px,
                y: py,
            });
            next += 1;
            next - 1
        });
        ids.push(id);
    }
    // alternate double bonds only where both ends are still free of one, starting so that an existing double bond keeps its place
    let has_double = |id: u32| {
        doc.bonds
            .iter()
            .any(|b| (b.a == id || b.b == id) && b.o > 1)
    };
    let mut busy: Vec<u32> = ids.iter().copied().filter(|&id| has_double(id)).collect();
    for i in 0..n {
        let (a, b) = (ids[i], ids[(i + 1) % n]);
        if a == b || doc.bond_between(a, b).is_some() {
            continue;
        }
        let double = *arom && !busy.contains(&a) && !busy.contains(&b);
        if double {
            busy.extend([a, b]);
        }
        ops.push(Op::BondAdd {
            id: Some(next),
            a,
            b,
            o: if double { 2 } else { 1 },
            s: 0,
        });
        next += 1;
    }
    Ok(ops)
}

/// The most bonds of one `chain` operation.
pub const CHAIN_MAX: u8 = 50;

/// The points of a zigzag chain of `n` bonds from (`x`, `y`): the first bond leaves at `deg` degrees, then the direction turns by
/// -60 and +60 in turn (120 degrees at every atom). Bonds are one length long.
pub fn chain_points(x: f64, y: f64, deg: f64, n: usize) -> Vec<(f64, f64)> {
    let mut pts = vec![(x, y)];
    for k in 0..n {
        let t = (deg - if k % 2 == 1 { 60.0 } else { 0.0 }) * PI / 180.0;
        let (px, py) = pts[k];
        pts.push((px + m::cos(t), py + m::sin(t)));
    }
    pts
}

/// The primitive operations of a `chain` operation. A point that falls on an existing atom reuses it; a bond that exists is kept.
pub(crate) fn chain(doc: &Document, op: &Op) -> Result<Vec<Op>, OpError> {
    let Op::Chain { n, atom, x, y, deg } = op else {
        return Ok(Vec::new());
    };
    if !(1..=CHAIN_MAX).contains(n) {
        return Err(OpError {
            key: "error.draw2.chain",
            id: u32::from(*n),
        });
    }
    if !deg.is_finite() || !x.is_finite() || !y.is_finite() {
        return Err(OpError {
            key: "error.draw2.chainAngle",
            id: 0,
        });
    }
    let start = match atom {
        Some(id) => {
            let a = doc.atom(*id).ok_or(OpError {
                key: "error.draw2.noAtom",
                id: *id,
            })?;
            (a.x, a.y)
        }
        None => (*x, *y),
    };
    let pts = chain_points(start.0, start.1, *deg, *n as usize);
    let mut ops = Vec::new();
    let mut next = doc.next;
    let mut ids: Vec<u32> = Vec::with_capacity(pts.len());
    for (i, &(px, py)) in pts.iter().enumerate() {
        let near = || {
            doc.atoms
                .iter()
                .find(|a| m::hypot(a.x - px, a.y - py) < MERGE)
                .map(|a| a.id)
        };
        let id = match (i, atom) {
            (0, Some(id)) => *id,
            _ => near().unwrap_or_else(|| {
                ops.push(Op::AtomAdd {
                    map: None,
                    id: Some(next),
                    el: "C".into(),
                    x: px,
                    y: py,
                });
                next += 1;
                next - 1
            }),
        };
        ids.push(id);
    }
    for w in ids.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a == b || doc.bond_between(a, b).is_some() {
            continue;
        }
        ops.push(Op::BondAdd {
            id: Some(next),
            a,
            b,
            o: 1,
            s: 0,
        });
        next += 1;
    }
    Ok(ops)
}

/// Where a `sprout` without coordinates puts its new atom: one bond length from the atom at its sprout angle. `None`: no such atom.
pub fn sprout_point(doc: &Document, atom: u32) -> Option<(f64, f64)> {
    let a = doc.atom(atom)?;
    let ang = sprout_angle(doc, atom);
    Some((a.x + m::cos(ang), a.y + m::sin(ang)))
}

/// The primitive operations of a `sprout` operation: the new atom at the place the operation gives, else at `sprout_point`, then
/// the bond (narrow end of a wedge at `atom`). A place already taken by an atom is refused (`error.draw2.sproutTaken`, with the
/// id of the atom that is there): the element asked for would be lost if the bond went to it.
pub(crate) fn sprout(doc: &Document, op: &Op) -> Result<Vec<Op>, OpError> {
    let Op::Sprout {
        atom,
        el,
        o,
        s,
        x,
        y,
    } = op
    else {
        return Ok(Vec::new());
    };
    // the place: both coordinates or neither
    let at = match (x, y) {
        (Some(x), Some(y)) => Some((*x, *y)),
        (None, None) => None,
        _ => {
            return Err(OpError {
                key: "error.draw2.sproutPlace",
                id: *atom,
            })
        }
    };
    let auto = sprout_point(doc, *atom).ok_or(OpError {
        key: "error.draw2.noAtom",
        id: *atom,
    })?;
    let (x, y) = at.unwrap_or(auto);
    if !x.is_finite() || !y.is_finite() {
        return Err(OpError {
            key: "error.draw2.coordinate",
            id: 0,
        });
    }
    if let Some(there) = (doc.atoms.iter()).find(|b| m::hypot(b.x - x, b.y - y) < MERGE) {
        return Err(OpError {
            key: "error.draw2.sproutTaken",
            id: there.id,
        });
    }
    let next = doc.next;
    Ok(vec![
        Op::AtomAdd {
            map: None,
            id: Some(next),
            el: el.clone(),
            x,
            y,
        },
        Op::BondAdd {
            id: Some(next + 1),
            a: *atom,
            b: next,
            o: *o,
            s: *s,
        },
    ])
}
