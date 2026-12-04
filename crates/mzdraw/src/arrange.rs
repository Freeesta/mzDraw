//! Arranging the selection: align on an edge, distribute with equal gaps, turn by a typed angle, nudge, scale by a factor. Each command is
//! planned here as existing operations only (`move`, `rotate`, `atoms.xy`), so the log of a page replays natively
//! to the same bytes and every step has the exact inverse of its operations. The commands are `align:left|centre|right|top|middle|
//! bottom`, `distribute:h|v`, `rotate:<deg>`, `nudge:<dx>,<dy>` and `scale:<f>` (or `scale:x:<f>`, `scale:y:<f>` along one axis); the arguments `atoms` and `objects` of a command
//! name what it acts on (the page leaves them out: it acts on the selection, or on everything when nothing is selected).
//!
//! The unit that moves is an *item*: a connected piece (an atom of the selection stands for its whole structure), or one selected object. An item's box is the box of
//! its anchor points (atoms; the ends of an arrow, the anchor of a plus or a text), in document axes (y up): `top` is the largest y.
//! Everything is deterministic: items are ordered by position, then by their lowest id, and every shift is rounded to the document grid.

use crate::doc::{round4, Document, ObjKind, MAX_COORD};
use crate::ops::Op;
use std::collections::HashMap;

/// Why a command cannot run (an i18n key).
pub type Refusal = &'static str;

/// The edge an `align` command lines the items up on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
}

/// A parsed arrange command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Align(Edge),
    /// Equal gaps along x (`true`) or along y (`false`).
    Distribute(bool),
    Rotate(f64),
    Nudge(f64, f64),
    /// The factors the atoms are scaled by about the centre of their box, along x and along y (equal for `scale:<f>`; `scale:x:<f>`
    /// and `scale:y:<f>` scale along one axis only and leave the other factor at 1).
    Scale(f64, f64),
}

/// The smallest and the largest factor `scale:<f>` takes.
pub const SCALE_MIN: f64 = 0.01;
pub const SCALE_MAX: f64 = 100.0;

/// The largest angle (degrees) or shift (bond lengths) a command takes; a larger one is refused. An angle is taken modulo 360, so
/// `rotate:360` changes nothing and `rotate:1e6` is a turn by 280 degrees.
const LIMIT: f64 = MAX_COORD;

/// Whether `name` is written as an arrange command (it may still be refused by `parse`).
pub fn is_arrange(name: &str) -> bool {
    HEADS.iter().any(|p| name.starts_with(p))
}

/// The heads of the arrange commands (`align:left`, `scale:1.5`): the schema has a row for each (`commands::TABLE`; a test holds the two
/// together).
pub const HEADS: [&str; 5] = ["align:", "distribute:", "rotate:", "nudge:", "scale:"];

/// Parses `align:left`, `distribute:h`, `rotate:45`, `nudge:0.5,-1`. An edge or axis that is not known is `error.draw2.command`; an
/// angle that is not a finite number within the limit is `error.draw2.arrangeAngle`; a shift that is not two such numbers
/// `error.draw2.arrangeShift`.
pub fn parse(name: &str) -> Result<Cmd, Refusal> {
    let (head, rest) = name.split_once(':').ok_or("error.draw2.command")?;
    let num = |s: &str| {
        s.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && v.abs() <= LIMIT)
    };
    match head {
        "align" => Ok(Cmd::Align(match rest {
            "left" => Edge::Left,
            "centre" => Edge::Centre,
            "right" => Edge::Right,
            "top" => Edge::Top,
            "middle" => Edge::Middle,
            "bottom" => Edge::Bottom,
            _ => return Err("error.draw2.command"),
        })),
        "distribute" => match rest {
            "h" => Ok(Cmd::Distribute(true)),
            "v" => Ok(Cmd::Distribute(false)),
            _ => Err("error.draw2.command"),
        },
        "rotate" => num(rest).map(Cmd::Rotate).ok_or("error.draw2.arrangeAngle"),
        // a factor: a finite number from `SCALE_MIN` to `SCALE_MAX` (zero, a negative number and a word are none)
        "scale" => {
            // `<f>`, `x:<f>` or `y:<f>`: the axis, when there is one, comes first
            let (axis, value) = match rest.split_once(':') {
                Some((a @ ("x" | "y"), v)) => (a, v),
                Some(_) => return Err("error.draw2.arrangeScale"),
                None => ("", rest),
            };
            let f = num(value)
                .filter(|f| (SCALE_MIN..=SCALE_MAX).contains(f))
                .ok_or("error.draw2.arrangeScale")?;
            Ok(match axis {
                "x" => Cmd::Scale(f, 1.0),
                "y" => Cmd::Scale(1.0, f),
                _ => Cmd::Scale(f, f),
            })
        }
        "nudge" => {
            let both = rest
                .split_once(',')
                .and_then(|(dx, dy)| Some((num(dx)?, num(dy)?)));
            both.map(|(dx, dy)| Cmd::Nudge(dx, dy))
                .ok_or("error.draw2.arrangeShift")
        }
        _ => Err("error.draw2.command"),
    }
}

/// One thing that moves as a whole.
struct Item {
    atoms: Vec<u32>,
    objects: Vec<u32>,
    /// x0, y0, x1, y1 of the anchor points.
    b: (f64, f64, f64, f64),
    /// The lowest id, to order items that stand alike.
    key: (u8, u32),
}

fn grow(b: &mut Option<(f64, f64, f64, f64)>, x: f64, y: f64) {
    *b = Some(match *b {
        None => (x, y, x, y),
        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
    });
}

/// The items of a selection: a structure is moved whole, so an atom of the selection stands for the connected piece it is in; an
/// object is an item of its own. An atom or object that is not in the document is `error.draw2.noAtom` / `error.draw2.noObject`.
fn items(doc: &Document, atoms: &[u32], objects: &[u32]) -> Result<Vec<Item>, Refusal> {
    let pieces = crate::layout::pieces(doc);
    let mut piece: HashMap<u32, usize> = HashMap::new();
    for (k, p) in pieces.iter().enumerate() {
        for &a in p {
            piece.insert(a, k);
        }
    }
    let mut taken = std::collections::HashSet::new();
    let mut by_piece: Vec<Item> = Vec::new();
    for &id in atoms {
        doc.atom(id).ok_or("error.draw2.noAtom")?;
        let k = piece[&id];
        if !taken.insert(k) {
            continue;
        }
        let mut ids = pieces[k].clone();
        ids.sort_unstable();
        let mut b = None;
        for &i in &ids {
            let a = doc.atom(i).ok_or("error.draw2.noAtom")?;
            grow(&mut b, a.x, a.y);
        }
        by_piece.push(Item {
            b: b.unwrap_or((0.0, 0.0, 0.0, 0.0)),
            key: (0, ids[0]),
            atoms: ids,
            objects: Vec::new(),
        });
    }
    let mut out = by_piece;
    let mut seen = std::collections::HashSet::new();
    for &id in objects {
        let o = doc.object(id).ok_or("error.draw2.noObject")?;
        if !seen.insert(id) {
            continue;
        }
        let mut b = None;
        grow(&mut b, o.x, o.y);
        if o.t == crate::doc::ObjKind::Arrow {
            grow(&mut b, o.x2, o.y2);
        }
        out.push(Item {
            atoms: Vec::new(),
            objects: vec![id],
            b: b.unwrap_or((o.x, o.y, o.x, o.y)),
            key: (1, id),
        });
    }
    out.sort_by_key(|i| i.key);
    Ok(out)
}

fn mv(it: &Item, dx: f64, dy: f64) -> Option<Op> {
    let (dx, dy) = (round4(dx), round4(dy));
    (dx != 0.0 || dy != 0.0).then(|| Op::Move {
        atoms: it.atoms.clone(),
        objects: it.objects.clone(),
        dx,
        dy,
    })
}

/// The operations of a command on the given atoms and objects (the whole drawing when both are empty). An empty list is not a
/// refusal: the drawing is arranged that way already.
pub fn plan(doc: &Document, cmd: Cmd, atoms: &[u32], objects: &[u32]) -> Result<Vec<Op>, Refusal> {
    let whole = atoms.is_empty() && objects.is_empty();
    let all_atoms: Vec<u32>;
    let all_objs: Vec<u32>;
    let (atoms, objects) = if whole {
        all_atoms = doc.atoms.iter().map(|a| a.id).collect();
        all_objs = doc.objects.iter().map(|o| o.id).collect();
        (&all_atoms[..], &all_objs[..])
    } else {
        (atoms, objects)
    };
    if atoms.is_empty() && objects.is_empty() {
        return Err("error.draw2.arrangeNone");
    }
    // each id once, in id order: the ops do not depend on the order or the repeats of the selection
    let norm = |l: &[u32]| {
        let mut v = l.to_vec();
        v.sort_unstable();
        v.dedup();
        v
    };
    let (atoms, objects) = (&norm(atoms)[..], &norm(objects)[..]);
    match cmd {
        // acts on exactly the atoms and objects named (a part of a structure is moved as given); a shift of nothing changes nothing
        Cmd::Nudge(dx, dy) => {
            let (dx, dy) = (round4(dx), round4(dy));
            Ok(if dx == 0.0 && dy == 0.0 {
                Vec::new()
            } else {
                vec![Op::Move {
                    atoms: atoms.to_vec(),
                    objects: objects.to_vec(),
                    dx,
                    dy,
                }]
            })
        }
        Cmd::Rotate(deg) => {
            if atoms.is_empty() {
                return Err("error.draw2.arrangeAtoms");
            }
            // acts on exactly the atoms named, about the centre of their box; a whole number of turns, or one atom, changes nothing
            let (x, y) = centre(doc, atoms)?;
            let deg = round4(deg % 360.0);
            // 359.99996 rounds to 360: a whole turn
            let deg = if deg.abs() >= 360.0 { 0.0 } else { deg };
            let one_point = atoms.iter().all(|&i| {
                doc.atom(i)
                    .zip(doc.atom(atoms[0]))
                    .is_some_and(|(a, b)| (a.x, a.y) == (b.x, b.y))
            });
            Ok(if deg == 0.0 || one_point {
                Vec::new()
            } else {
                vec![Op::Rotate {
                    atoms: atoms.to_vec(),
                    deg,
                    x,
                    y,
                }]
            })
        }
        Cmd::Scale(fx, fy) => {
            if atoms.is_empty() {
                return Err("error.draw2.arrangeAtoms");
            }
            // acts on exactly the atoms named, about the centre of their box: each atom goes to the centre plus `f` times its
            // distance from it, one `atoms.xy` with the atoms whose place changes (rounded to the document); a factor of 1, or
            // atoms on one point, changes nothing
            let (x, y) = centre(doc, atoms)?;
            let (mut ids, mut xy) = (Vec::new(), Vec::new());
            for a in atoms.iter().filter_map(|&i| doc.atom(i)) {
                let to = (round4(x + (a.x - x) * fx), round4(y + (a.y - y) * fy));
                if to != (a.x, a.y) {
                    ids.push(a.id);
                    xy.push(to);
                }
            }
            let mut ops = Vec::new();
            if !ids.is_empty() {
                ops.push(Op::AtomsXy { atoms: ids, xy });
            }
            // the objects named with them (every object, for the whole drawing) keep their place among the atoms: their free
            // points are scaled about the same centre (a text and a plus sign keep their size). An end anchored to a structure
            // is left to the routing that follows the structures (`route::follow`), an end of a curve on an atom to its atom.
            let to = |px: f64, py: f64| (round4(x + (px - x) * fx), round4(y + (py - y) * fy));
            let set = |id, pt: [Option<f64>; 2], end: Option<(f64, f64)>| Op::ObjSet {
                id,
                text: None,
                runs: None,
                x2: end.map(|e| e.0),
                y2: end.map(|e| e.1),
                from: None,
                to: None,
                cv: Default::default(),
                pt,
            };
            for &id in objects {
                let o = doc.object(id).ok_or("error.draw2.noObject")?;
                let (first, second) = (to(o.x, o.y), to(o.x2, o.y2));
                match o.t {
                    ObjKind::Arrow if o.from != 0 || o.to != 0 => {}
                    ObjKind::Curve => {
                        let pt = (o.from == 0 && first != (o.x, o.y)).then_some(first);
                        let end = (o.to == 0 && second != (o.x2, o.y2)).then_some(second);
                        if pt.is_some() || end.is_some() {
                            ops.push(set(id, [pt.map(|p| p.0), pt.map(|p| p.1)], end));
                        }
                    }
                    _ => {
                        // the whole object goes with its first point; the head of an arrow then goes to its own place
                        let (dx, dy) = (round4(first.0 - o.x), round4(first.1 - o.y));
                        if dx != 0.0 || dy != 0.0 {
                            ops.push(Op::Move {
                                atoms: Vec::new(),
                                objects: vec![id],
                                dx,
                                dy,
                            });
                        }
                        if o.t == ObjKind::Arrow && second != (round4(o.x2 + dx), round4(o.y2 + dy))
                        {
                            ops.push(set(id, [None, None], Some(second)));
                        }
                    }
                }
            }
            Ok(ops)
        }
        Cmd::Align(edge) => {
            let its = items(doc, atoms, objects)?;
            if its.len() < 2 {
                return Err("error.draw2.arrangeTwo");
            }
            let u = union(&its);
            Ok(its
                .iter()
                .filter_map(|it| {
                    let (b, w) = (it.b, ((it.b.0 + it.b.2) / 2.0, (it.b.1 + it.b.3) / 2.0));
                    match edge {
                        Edge::Left => mv(it, u.0 - b.0, 0.0),
                        Edge::Right => mv(it, u.2 - b.2, 0.0),
                        Edge::Centre => mv(it, (u.0 + u.2) / 2.0 - w.0, 0.0),
                        Edge::Bottom => mv(it, 0.0, u.1 - b.1),
                        Edge::Top => mv(it, 0.0, u.3 - b.3),
                        Edge::Middle => mv(it, 0.0, (u.1 + u.3) / 2.0 - w.1),
                    }
                })
                .collect())
        }
        Cmd::Distribute(h) => {
            let mut its = items(doc, atoms, objects)?;
            if its.len() < 3 {
                return Err("error.draw2.arrangeThree");
            }
            // by the centre along the axis, then by id: the first and the last of that order are the ends and stay where they are, so a
            // box nested in another is not an end; the same drawing always gives the same order
            let lo = |it: &Item| if h { it.b.0 } else { it.b.1 };
            let hi = |it: &Item| if h { it.b.2 } else { it.b.3 };
            its.sort_by(|a, b| {
                (lo(a) + hi(a))
                    .partial_cmp(&(lo(b) + hi(b)))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.key.cmp(&b.key))
            });
            let n = its.len();
            let span = hi(&its[n - 1]) - lo(&its[0]);
            let size: f64 = its.iter().map(|it| hi(it) - lo(it)).sum();
            let gap = (span - size) / (n - 1) as f64;
            // the items are wider together than the room between the ends: equal gaps would overlap them
            // (boxes that touch exactly may come out a rounding error short: up to 1e-9 of a bond length is no overlap)
            if gap < -1e-9 {
                return Err("error.draw2.arrangeFit");
            }
            let gap = gap.max(0.0);
            // the first item stays; each next one starts a gap after the end of the one before it
            let mut at = lo(&its[0]);
            let mut ops = Vec::new();
            for it in &its {
                let d = at - lo(it);
                ops.extend(if h { mv(it, d, 0.0) } else { mv(it, 0.0, d) });
                at += hi(it) - lo(it) + gap;
            }
            Ok(ops)
        }
    }
}

/// The union of the boxes of some items.
fn union(its: &[Item]) -> (f64, f64, f64, f64) {
    its.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |u, it| {
            (
                u.0.min(it.b.0),
                u.1.min(it.b.1),
                u.2.max(it.b.2),
                u.3.max(it.b.3),
            )
        })
}

/// The centre of the box of some atoms, on the document grid (the point a turn leaves where it is).
fn centre(doc: &Document, atoms: &[u32]) -> Result<(f64, f64), Refusal> {
    let mut b = None;
    for &i in atoms {
        let a = doc.atom(i).ok_or("error.draw2.noAtom")?;
        grow(&mut b, a.x, a.y);
    }
    let (x0, y0, x1, y1) = b.ok_or("error.draw2.arrangeNone")?;
    Ok((round4((x0 + x1) / 2.0), round4((y0 + y1) / 2.0)))
}

use crate::editor::{Editor, CHANGED, REPAINT};

impl Editor {
    /// Runs the arrange command `name` (`align:left`, `rotate:45`, ...) on the selection, or on everything when nothing is selected,
    /// as one undo step (the arrows anchored to what moves follow). A refusal is in `state().error`; a drawing that is arranged
    /// already is not changed and says so.
    pub fn arrange(&mut self, name: &str) -> u32 {
        let (a, o) = (self.over.sel_atoms.clone(), self.over.sel_objs.clone());
        match self.arrange_on(name, &a, &o) {
            Ok(()) => REPAINT | CHANGED,
            Err(e) => {
                self.error = e.key;
                REPAINT
            }
        }
    }

    /// `arrange` on named atoms and objects (the command of a request). Nothing is selected and nothing named: everything.
    pub(crate) fn arrange_on(
        &mut self,
        name: &str,
        atoms: &[u32],
        objects: &[u32],
    ) -> Result<(), crate::ops::OpError> {
        let bad = |key| crate::ops::OpError { key, id: 0 };
        let cmd = parse(name).map_err(bad)?;
        let ops = plan(self.doc(), cmd, atoms, objects).map_err(bad)?;
        if ops.is_empty() {
            self.said = ("draw2.say.arrangedSame", String::new());
            self.error = "";
            return Ok(());
        }
        let say = match cmd {
            Cmd::Align(_) => "draw2.say.aligned",
            Cmd::Distribute(_) => "draw2.say.distributed",
            Cmd::Rotate(_) => "draw2.say.rotated",
            Cmd::Nudge(..) => "draw2.say.nudged",
            Cmd::Scale(..) => "draw2.say.scaled",
        };
        let what = name.split_once(':').map_or("", |p| p.1).to_string();
        let guard = crate::stereo_guard::before(self.doc(), &ops);
        let ops = self.following(&ops);
        self.session.run(&ops)?;
        self.said = (say, what);
        self.say_stereo(guard);
        self.error = "";
        self.prune();
        Ok(())
    }

    /// Cleans the selected atoms up, or every structure when no atom is selected (the button "Clean up", Ctrl+L): `clean_up`. A
    /// refusal is in `state().error`.
    pub fn clean(&mut self) -> u32 {
        let atoms = self.over.sel_atoms.clone();
        match self.clean_up(&atoms) {
            Ok(()) => REPAINT | CHANGED,
            Err(e) => {
                self.error = e.key;
                REPAINT
            }
        }
    }

    /// `clean` on named atoms (the command of a request; the page gives the selection): the clean-up of `layout::clean_up` as one
    /// undo step, the arrows anchored to a structure that changes following it. Nothing named: every atom. The live line says how
    /// many atoms moved (and the wedges turned over, and a layout that stopped at its budget); when nothing moves, that it was
    /// clean already, with no undo step. The stereo guard speaks after it as after any geometry step.
    pub(crate) fn clean_up(&mut self, atoms: &[u32]) -> Result<(), crate::ops::OpError> {
        let plan = crate::layout::clean_up(self.doc(), atoms)
            .map_err(|(key, id)| crate::ops::OpError { key, id })?;
        self.error = "";
        if plan.ops.is_empty() {
            self.said = ("draw2.say.cleanSame", String::new());
            return Ok(());
        }
        let guard = crate::stereo_guard::before(self.doc(), &plan.ops);
        let ops = self.following(&plan.ops);
        self.session.run(&ops)?;
        self.said = match (plan.cut, plan.wedges) {
            (true, _) => ("draw2.say.cleanedCut", plan.moved.to_string()),
            (false, 0) => ("draw2.say.cleaned", plan.moved.to_string()),
            (false, w) => ("draw2.say.cleanedWedges", format!("{}, {w}", plan.moved)),
        };
        self.say_stereo(guard);
        self.prune();
        Ok(())
    }
}
