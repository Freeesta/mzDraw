//! What the tools do with a press, a drag and a release, and the keyboard. Each completed gesture is one undo step.

use crate::build;
use crate::doc::ObjKind;
use crate::editor::{
    Editor, Hit, Press, Tool, ALT, ASK_LABEL, ASK_TEXT, CHANGED, CTRL, FOCUS, HANDLED, MENU,
    PALETTES, REPAINT, SHIFT, TOOL,
};
use crate::editor_nudge::{NUDGE_LARGE, NUDGE_SMALL, TURN_STEP};
use crate::m;
use crate::ops::Op;
use std::f64::consts::PI;

/// A press becomes a drag after this many pixels.
const SLOP: f64 = 4.0;

/// A chain the tool is about to draw (see `chain_plan`).
struct ChainPlan {
    atom: Option<u32>,
    x: f64,
    y: f64,
    deg: f64,
    n: u8,
}

impl ChainPlan {
    fn op(&self) -> Op {
        Op::Chain {
            n: self.n,
            atom: self.atom,
            x: self.x,
            y: self.y,
            deg: self.deg,
        }
    }
}

impl Editor {
    pub fn pointer_down(&mut self, px: f64, py: f64, kind: u32, mods: u32) -> u32 {
        // a text being edited: a press on it sets the caret, a press elsewhere ends the editing and goes on as any press
        self.text_sync();
        if let Some(f) = self.text_press(px, py, mods) {
            return f;
        }
        let hit = self.hit(px, py, kind);
        let shift = mods & SHIFT != 0;
        // the middle handle of a selected curve: the press bends it and leaves the selection alone
        if self.tool == Tool::Select && self.bend_press(px, py) {
            self.press = Some(Press {
                start: (px, py),
                now: (px, py),
                hit,
                moved: false,
                kind,
            });
            return REPAINT;
        }
        // a click on an empty spot in "move here" mode keeps the selection it is about to bring there
        if self.tool == Tool::Select && !(hit == Hit::None && self.move_here_ready()) {
            self.select_press(hit, shift);
        }
        self.press = Some(Press {
            start: (px, py),
            now: (px, py),
            hit,
            moved: false,
            kind,
        });
        REPAINT
    }

    /// Makes the thing hit the selection (a long press with a finger).
    pub(crate) fn select_hit(&mut self, hit: Hit) {
        self.over.sel_atoms.clear();
        self.over.sel_bonds.clear();
        self.over.sel_objs.clear();
        self.select_press(hit, false);
    }

    /// Selection on press: a thing not yet selected becomes the selection (added with Shift); an empty spot clears it.
    fn select_press(&mut self, hit: Hit, shift: bool) {
        let o = &mut self.over;
        let inside = match hit {
            Hit::Atom(a) => o.sel_atoms.contains(&a),
            Hit::Bond(b) => o.sel_bonds.contains(&b),
            Hit::Obj(i) => o.sel_objs.contains(&i),
            Hit::None => false,
        };
        if !inside && !shift {
            o.sel_atoms.clear();
            o.sel_bonds.clear();
            o.sel_objs.clear();
        }
        match hit {
            Hit::Obj(i) if !inside => o.sel_objs.push(i),
            Hit::Atom(a) if !inside => o.sel_atoms.push(a),
            Hit::Bond(b) if !inside => {
                o.sel_bonds.push(b);
                if let Some(x) = self.session.doc.bond(b) {
                    for e in [x.a, x.b] {
                        if !o.sel_atoms.contains(&e) {
                            o.sel_atoms.push(e);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn pointer_move(&mut self, px: f64, py: f64, kind: u32) -> u32 {
        if self.text_drag(px, py) {
            return REPAINT;
        }
        let Some(p) = self.press.as_mut() else {
            let hit = self.hit(px, py, kind);
            let (a, b, o) = match hit {
                Hit::Atom(a) => (Some(a), None, None),
                Hit::Bond(b) => (None, Some(b), None),
                Hit::Obj(o) => (None, None, Some(o)),
                Hit::None => (None, None, None),
            };
            let over = &mut self.over;
            let same = over.hover_atom == a && over.hover_bond == b && over.hover_obj == o;
            (over.hover_atom, over.hover_bond, over.hover_obj) = (a, b, o);
            return if same { 0 } else { REPAINT };
        };
        p.now = (px, py);
        if m::hypot(px - p.start.0, py - p.start.1) > SLOP {
            p.moved = true;
        }
        if !p.moved {
            return 0;
        }
        let (start, hit, kind) = (p.start, p.hit, p.kind);
        if self.bend_drag.is_some() {
            self.bend_move(px, py);
            return REPAINT;
        }
        match (&self.tool, hit) {
            (Tool::Curve(_), _) => {
                let (_, _, a) = self.curve_end_at(start.0, start.1, kind);
                let b = self.view.to_doc(px, py);
                self.over.preview = Some((a.0, a.1, b.0, b.1));
            }
            (Tool::Select, Hit::None) => {
                self.over.band = Some((
                    start.0.min(px),
                    start.1.min(py),
                    (px - start.0).abs(),
                    (py - start.1).abs(),
                ));
            }
            (Tool::Select, _) => {
                self.over.drag = (
                    (px - start.0) / self.view.scale,
                    (start.1 - py) / self.view.scale,
                );
            }
            (Tool::Arrow, _) => {
                let (from, to) = (
                    self.view.to_doc(start.0, start.1),
                    self.arrow_end(start, px, py),
                );
                self.over.preview = Some((from.0, from.1, to.0, to.1));
            }
            (Tool::Chain, _) => {
                let c = self.chain_plan(start, hit, true, px, py);
                let start = match c.atom.and_then(|a| self.session.doc.atom(a)) {
                    Some(a) => (a.x, a.y),
                    None => (c.x, c.y),
                };
                self.over.chain = Some(build::chain_points(start.0, start.1, c.deg, c.n as usize));
            }
            (Tool::Bond(..) | Tool::Atom(_), Hit::Atom(a)) => {
                let (to, _) = self.sprout_target(a, px, py, kind);
                if let Some(from) = self.session.doc.atom(a) {
                    self.over.preview = Some((from.x, from.y, to.0, to.1));
                }
            }
            _ => {}
        }
        REPAINT
    }

    /// The chain a press and the pointer now make: from the atom pressed, or from the point pressed; a click gives two bonds (the
    /// first at the sprout angle of an atom, else at 30 degrees); a drag gives the zigzag whose axis is the direction of the pointer
    /// snapped to 30 degrees, with as many bonds as the distance holds (one advances 0.866 along the axis), 1 to 50.
    fn chain_plan(&self, start: (f64, f64), hit: Hit, moved: bool, px: f64, py: f64) -> ChainPlan {
        let atom = match hit {
            Hit::Atom(a) => Some(a),
            _ => None,
        };
        let (x, y) = self.view.to_doc(start.0, start.1);
        let from = atom
            .and_then(|a| self.session.doc.atom(a))
            .map_or((x, y), |a| (a.x, a.y));
        if !moved {
            let deg = atom.map_or(30.0, |a| {
                build::sprout_angle(&self.session.doc, a) * 180.0 / PI
            });
            return ChainPlan {
                atom,
                x,
                y,
                deg,
                n: 2,
            };
        }
        let (tx, ty) = self.view.to_doc(px, py);
        let (dx, dy) = (tx - from.0, ty - from.1);
        let step = PI / 6.0;
        let axis = (m::atan2(dy, dx) / step).round() * step;
        let n = (m::hypot(dx, dy) / m::cos(PI / 6.0))
            .round()
            .clamp(1.0, f64::from(build::CHAIN_MAX));
        ChainPlan {
            atom,
            x,
            y,
            deg: axis * 180.0 / PI + 30.0,
            n: n as u8,
        }
    }

    /// Where an arrow dragged from `start` (pixels) to the pointer ends, in document units: level when it is within 10 degrees
    /// of the horizontal.
    fn arrow_end(&self, start: (f64, f64), px: f64, py: f64) -> (f64, f64) {
        let level = (py - start.1).abs() < (px - start.0).abs() * 0.176;
        self.view.to_doc(px, if level { start.1 } else { py })
    }

    /// Where a bond dragged from atom `a` ends: on the atom under the pointer, else one bond length away at a multiple of 30°.
    fn sprout_target(&self, a: u32, px: f64, py: f64, kind: u32) -> ((f64, f64), Option<u32>) {
        let d = &self.session.doc;
        if let Hit::Atom(b) = self.hit(px, py, kind)
            && b != a
            && let Some(t) = d.atom(b)
        {
            return ((t.x, t.y), Some(b));
        }
        let Some(from) = d.atom(a) else {
            return ((0.0, 0.0), None);
        };
        let (x, y) = self.view.to_doc(px, py);
        let step = PI / 6.0;
        let ang = (m::atan2(y - from.y, x - from.x) / step).round() * step;
        ((from.x + m::cos(ang), from.y + m::sin(ang)), None)
    }

    pub fn pointer_up(&mut self, px: f64, py: f64) -> u32 {
        if self.text_drag_end() {
            return REPAINT | CHANGED;
        }
        let Some(p) = self.press.take() else {
            return 0;
        };
        if self.bend_drag.is_some() {
            return self.bend_release() | REPAINT;
        }
        let drag = self.over.drag;
        let band = self.over.band.take();
        self.over.drag = (0.0, 0.0);
        self.over.preview = None;
        self.over.chain = None;
        let flags = match self.tool.clone() {
            Tool::Select => self.select_release(&p, drag, band),
            Tool::Atom(el) => self.atom_release(&p, &el, px, py),
            Tool::Bond(o, s) => self.bond_release(&p, (o, s), px, py),
            Tool::Erase => self.erase(p.hit),
            Tool::Chain => {
                let c = self.chain_plan(p.start, p.hit, p.moved, px, py);
                let n = c.n;
                self.run(&[c.op()], "draw2.say.chain", &n.to_string())
            }
            Tool::Ring(n, arom) => {
                let (x, y) = self.view.to_doc(px, py);
                let (atom, bond) = match p.hit {
                    Hit::Atom(a) => (Some(a), None),
                    Hit::Bond(b) => (None, Some(b)),
                    Hit::None | Hit::Obj(_) => (None, None),
                };
                self.run(
                    &[Op::Ring {
                        n,
                        arom,
                        atom,
                        bond,
                        x,
                        y,
                    }],
                    "draw2.say.ring",
                    &n.to_string(),
                )
            }
            Tool::Label(l) => self.label_release(&p, &l, px, py),
            Tool::LonePair => self.lonepair_click(p.hit),
            Tool::Curve(half) => self.curve_release(&p, half, px, py),
            Tool::Arrow => {
                let (x, y) = self.view.to_doc(p.start.0, p.start.1);
                // a click gives an arrow of two bond lengths to the right; a drag gives its own
                let (x2, y2) = if p.moved {
                    self.arrow_end(p.start, px, py)
                } else {
                    (x + 2.0, y)
                };
                // dragged from inside the box of one structure to inside the box of another, the arrow is anchored to both
                // (the smallest atom id of each) and routed, in the same step; anything else stays free as drawn
                let (mut from, mut to) = (0, 0);
                // (the structures and their boxes are computed once for the whole release)
                let st = p
                    .moved
                    .then(|| crate::route::Structures::new(&self.session.doc, &self.style));
                if let Some(st) = &st {
                    let end = self.view.to_doc(px, py);
                    if let (Some(a), Some(b)) = (st.at(x, y), st.at(end.0, end.1))
                        && !st.same(a, b)
                    {
                        (from, to) = (a, b);
                    }
                }
                let add = Op::ObjAdd {
                    id: None,
                    t: ObjKind::Arrow,
                    x,
                    y,
                    x2,
                    y2,
                    text: String::new(),
                    runs: Vec::new(),
                    from,
                    to,
                    cv: Default::default(),
                };
                let mut ops = vec![add];
                if let (true, Some(st)) = (from != 0, &st) {
                    // route needs the id the arrow will get: the one the operation gives on a copy of the document
                    let mut copy = self.session.doc.clone();
                    if let Ok((done, _)) = copy.apply(&ops)
                        && let Some(Op::ObjAdd { id: Some(id), .. }) = done.first()
                    {
                        ops = done.clone();
                        ops.extend(crate::route::route_in(&copy, *id, st, &self.style));
                    }
                }
                if from != 0 {
                    let what = format!(
                        "{} \u{2192} {}",
                        crate::route::formula_of(&self.session.doc, from),
                        crate::route::formula_of(&self.session.doc, to)
                    );
                    self.run(&ops, "draw2.say.anchored", &what)
                } else {
                    self.run(&ops, "draw2.say.arrow", "")
                }
            }
            Tool::Plus => {
                let (x, y) = self.view.to_doc(px, py);
                let add = Op::ObjAdd {
                    id: None,
                    t: ObjKind::Plus,
                    x,
                    y,
                    x2: 0.0,
                    y2: 0.0,
                    text: String::new(),
                    runs: Vec::new(),
                    from: 0,
                    to: 0,
                    cv: Default::default(),
                };
                self.run(&[add], "draw2.say.plus", "")
            }
            Tool::Text(text) => {
                // `_x`, `^x` and new lines of the field are read in Rust: the same runs on the page, in the replay and in the CLI
                let (plain, runs) = crate::runs::typed(&text);
                let op = match p.hit {
                    // on a text or an arrow the tool sets its text
                    Hit::Obj(id) if self.doc().object(id).is_some_and(|o| o.t != ObjKind::Plus) => {
                        Op::ObjSet {
                            id,
                            text: runs.is_empty().then(|| plain.clone()),
                            runs: (!runs.is_empty()).then(|| runs.clone()),
                            x2: None,
                            y2: None,
                            from: None,
                            to: None,
                            cv: Default::default(),
                            pt: [None, None],
                        }
                    }
                    _ => {
                        let (x, y) = self.view.to_doc(px, py);
                        let (plain, runs) = self.text_new(plain.clone(), runs.clone());
                        Op::ObjAdd {
                            id: None,
                            t: ObjKind::Text,
                            x,
                            y,
                            x2: 0.0,
                            y2: 0.0,
                            text: plain.clone(),
                            runs: runs.clone(),
                            from: 0,
                            to: 0,
                            cv: Default::default(),
                        }
                    }
                };
                self.run(&[op], "draw2.say.text", &text)
            }
            Tool::Charge(c) => match p.hit {
                Hit::Atom(a) => {
                    let now = self.session.doc.atom(a).map_or(0, |x| x.chg);
                    let set = Op::AtomSet {
                        map: None,
                        id: a,
                        el: None,
                        chg: Some(now + c),
                        iso: None,
                        rad: None,
                        h: None,
                        lab: None,
                        lp: None,
                    };
                    self.run(&[set], "draw2.say.charge", &(now + c).to_string())
                }
                _ => 0,
            },
        };
        flags | REPAINT
    }

    fn select_release(
        &mut self,
        p: &Press,
        drag: (f64, f64),
        band: Option<(f64, f64, f64, f64)>,
    ) -> u32 {
        if p.hit == Hit::None && !p.moved && self.move_here_ready() {
            let (x, y) = self.view.to_doc(p.now.0, p.now.1);
            return self.move_centre_to(x, y);
        }
        if let Some((x, y, w, h)) = band {
            let d = &self.session.doc;
            let inside = |id: u32| {
                d.atom(id).is_some_and(|a| {
                    let (ax, ay) = self.view.to_px(a.x, a.y);
                    ax >= x && ax <= x + w && ay >= y && ay <= y + h
                })
            };
            let atoms: Vec<u32> = d
                .atoms
                .iter()
                .map(|a| a.id)
                .filter(|&i| inside(i))
                .collect();
            let bonds: Vec<u32> = d
                .bonds
                .iter()
                .filter(|b| inside(b.a) && inside(b.b))
                .map(|b| b.id)
                .collect();
            for a in atoms {
                if !self.over.sel_atoms.contains(&a) {
                    self.over.sel_atoms.push(a);
                }
            }
            for b in bonds {
                if !self.over.sel_bonds.contains(&b) {
                    self.over.sel_bonds.push(b);
                }
            }
            let objects: Vec<u32> = (self.session.doc.objects.iter())
                .filter(|o| {
                    let (ox, oy) = self.view.to_px(o.x, o.y);
                    ox >= x && ox <= x + w && oy >= y && oy <= y + h
                })
                .map(|o| o.id)
                .collect();
            for o in objects {
                if !self.over.sel_objs.contains(&o) {
                    self.over.sel_objs.push(o);
                }
            }
            return REPAINT;
        }
        if p.moved && p.hit != Hit::None && drag != (0.0, 0.0) {
            let (atoms, objects) = (self.over.sel_atoms.clone(), self.over.sel_objs.clone());
            let n = (atoms.len() + objects.len()).to_string();
            return self.run(
                &[Op::Move {
                    atoms,
                    objects,
                    dx: drag.0,
                    dy: drag.1,
                }],
                "draw2.say.moved",
                &n,
            );
        }
        REPAINT
    }

    fn atom_release(&mut self, p: &Press, el: &str, px: f64, py: f64) -> u32 {
        match p.hit {
            Hit::Atom(a) if p.moved => self.sprout(a, el, (1, 0), px, py, p.kind),
            Hit::Atom(a) => {
                let set = Op::AtomSet {
                    map: None,
                    id: a,
                    el: Some(el.into()),
                    chg: None,
                    iso: None,
                    rad: None,
                    h: None,
                    lab: None,
                    lp: None,
                };
                self.run(&[set], "draw2.say.element", el)
            }
            Hit::Bond(_) => 0,
            Hit::None | Hit::Obj(_) => {
                let (x, y) = self.view.to_doc(px, py);
                self.run(
                    &[Op::AtomAdd {
                        map: None,
                        id: None,
                        el: el.into(),
                        x,
                        y,
                    }],
                    "draw2.say.atom",
                    el,
                )
            }
        }
    }

    /// The label tool: on an atom it sets the label, on an empty spot it adds a labelled atom.
    fn label_release(&mut self, p: &Press, label: &str, px: f64, py: f64) -> u32 {
        let set = |id| Op::AtomSet {
            map: None,
            id,
            el: None,
            chg: None,
            iso: None,
            rad: None,
            h: None,
            lab: Some(label.to_string()),
            lp: None,
        };
        match p.hit {
            Hit::Atom(a) => self.run(&[set(a)], "draw2.say.label", label),
            Hit::Bond(_) => 0,
            Hit::None | Hit::Obj(_) => {
                let (x, y) = self.view.to_doc(px, py);
                let id = self.session.doc.next;
                let add = Op::AtomAdd {
                    map: None,
                    id: Some(id),
                    el: "C".into(),
                    x,
                    y,
                };
                self.run(&[add, set(id)], "draw2.say.label", label)
            }
        }
    }

    /// A bond from atom `a` to the atom under the pointer or to a new atom `el`.
    fn sprout(&mut self, a: u32, el: &str, os: (u8, u8), px: f64, py: f64, kind: u32) -> u32 {
        let (to, onto) = self.sprout_target(a, px, py, kind);
        self.join(a, onto, to, el, os)
    }

    /// Bonds `a` to the existing atom `onto` (setting the order and mark of a bond already there) or to a new atom at `to`. A wedge
    /// mark has its narrow end at `a`.
    fn join(
        &mut self,
        a: u32,
        onto: Option<u32>,
        to: (f64, f64),
        el: &str,
        (o, s): (u8, u8),
    ) -> u32 {
        let d = &self.session.doc;
        // a display tool draws a plain single bond and sets the kind on it
        let kind = crate::editor::kind_of_tool(s);
        let s = if kind.is_empty() { s } else { 0 };
        let mut ops = match onto {
            Some(b) => match d.bond_between(a, b) {
                Some(x) if !kind.is_empty() => {
                    // on a bond that has the kind already it takes the kind away
                    let now = if x.kind() == kind { "" } else { kind };
                    // a bond with a wedge mark loses the mark (the click on a bond does the same); a dative or hydrogen bond is
                    // a single bond, and a dative one runs from the atom the tool started at
                    let link = !now.is_empty() && crate::bonddisp::single_only(now);
                    vec![Op::BondSet {
                        id: x.id,
                        o: (link && x.o != 1).then_some(1),
                        s: (x.s != 0).then_some(0),
                        pos: None,
                        k: Some(now.into()),
                        rev: now == "dative" && x.a != a,
                    }]
                }
                Some(x) => vec![Op::BondSet {
                    id: x.id,
                    o: Some(o),
                    s: (s != 0).then_some(s),
                    pos: None,
                    k: None,
                    rev: s != 0 && x.a != a,
                }],
                None => vec![Op::BondAdd {
                    id: None,
                    a,
                    b,
                    o,
                    s,
                }],
            },
            None => {
                let id = d.next;
                vec![
                    Op::AtomAdd {
                        map: None,
                        id: Some(id),
                        el: el.into(),
                        x: to.0,
                        y: to.1,
                    },
                    Op::BondAdd {
                        id: None,
                        a,
                        b: id,
                        o,
                        s,
                    },
                ]
            }
        };
        if !kind.is_empty() && !ops.iter().any(|x| matches!(x, Op::BondSet { .. })) {
            // the bond just added: the last id the operations take
            let id = d.next + u32::from(onto.is_none());
            ops.push(crate::context::bond_set(id, None, Some(kind.into())));
        }
        self.run(&ops, "draw2.say.bond", &o.to_string())
    }

    fn bond_release(&mut self, p: &Press, (o, s): (u8, u8), px: f64, py: f64) -> u32 {
        match p.hit {
            Hit::Atom(a) if p.moved => self.sprout(a, "C", (o, s), px, py, p.kind),
            Hit::Atom(a) => {
                let ang = build::sprout_angle(&self.session.doc, a);
                let to = self
                    .session
                    .doc
                    .atom(a)
                    .map_or((0.0, 0.0), |f| (f.x + m::cos(ang), f.y + m::sin(ang)));
                self.join(a, None, to, "C", (o, s))
            }
            Hit::Bond(b) if !crate::editor::kind_of_tool(s).is_empty() => {
                // a display tool on a bond sets its kind (wedge marks keep none), or takes it away when it has it
                let kind = crate::editor::kind_of_tool(s);
                let (mark, now) =
                    (self.session.doc.bond(b)).map_or((0, String::new()), |x| (x.s, x.kind()));
                let next = if now == kind { "" } else { kind };
                let order = self.session.doc.bond(b).map_or(1, |x| x.o);
                let set = Op::BondSet {
                    id: b,
                    // a dative or hydrogen bond is a single bond
                    o: (!next.is_empty() && crate::bonddisp::single_only(next) && order != 1)
                        .then_some(1),
                    s: (mark != 0).then_some(0),
                    pos: None,
                    k: Some(next.into()),
                    rev: false,
                };
                self.run(&[set], "draw2.say.kind", "")
            }
            Hit::Bond(b) if s != 0 => {
                // a wedge tool on a bond sets its mark; on a bond that has it already it turns the wedge around
                let same = self.session.doc.bond(b).is_some_and(|x| x.s == s);
                let set = Op::BondSet {
                    id: b,
                    o: Some(1),
                    s: Some(s),
                    pos: None,
                    k: None,
                    rev: same,
                };
                self.run(&[set], "draw2.say.wedge", "")
            }
            Hit::Bond(b) => {
                // the single-bond tool on a bond walks 1 -> 2 -> 3 -> 1 (a marked bond first loses its mark); the others set their order
                let (now, mark) = self.session.doc.bond(b).map_or((1, 0), |x| (x.o, x.s));
                if (o, now, mark) == (2, 2, 0) {
                    // the double-bond tool on a double bond walks the side of the second line: auto, left, centre, right
                    let side = self
                        .session
                        .doc
                        .bond(b)
                        .map_or_else(String::new, |x| x.pos());
                    let next = match side.as_str() {
                        "" => "l",
                        "l" => "c",
                        "c" => "r",
                        _ => "auto",
                    };
                    let set = crate::context::bond_set(b, Some(next.into()), None);
                    return self.run(&[set], "draw2.say.side", "");
                }
                let next = match (o, mark) {
                    (1, 0) => now % 3 + 1,
                    _ => o,
                };
                let set = Op::BondSet {
                    id: b,
                    o: Some(next),
                    s: Some(0),
                    pos: None,
                    k: None,
                    rev: false,
                };
                self.run(&[set], "draw2.say.order", &next.to_string())
            }
            Hit::None | Hit::Obj(_) => {
                let (x, y) = self.view.to_doc(px, py);
                let id = self.session.doc.next;
                let (cx, sy) = (m::cos(PI / 6.0), m::sin(PI / 6.0));
                let ops = [
                    Op::AtomAdd {
                        map: None,
                        id: Some(id),
                        el: "C".into(),
                        x,
                        y,
                    },
                    Op::AtomAdd {
                        map: None,
                        id: Some(id + 1),
                        el: "C".into(),
                        x: x + cx,
                        y: y + sy,
                    },
                    Op::BondAdd {
                        id: None,
                        a: id,
                        b: id + 1,
                        o,
                        s,
                    },
                ];
                self.run(&ops, "draw2.say.bond", &o.to_string())
            }
        }
    }

    /// Erases the thing hit, or the whole selection when the thing is part of it.
    fn erase(&mut self, hit: Hit) -> u32 {
        let o = &self.over;
        let selected = match hit {
            Hit::Atom(a) => o.sel_atoms.contains(&a),
            Hit::Obj(i) => o.sel_objs.contains(&i),
            _ => false,
        };
        let (mut atoms, mut bonds, mut objects) = (Vec::new(), Vec::new(), Vec::new());
        match hit {
            _ if selected => (atoms, objects) = (o.sel_atoms.clone(), o.sel_objs.clone()),
            Hit::Atom(a) => atoms.push(a),
            Hit::Bond(b) => bonds.push(b),
            Hit::Obj(i) => objects.push(i),
            Hit::None => return 0,
        }
        let op = Op::Remove {
            atoms,
            bonds,
            objects,
        };
        self.run(&[op], "draw2.say.erased", "")
    }

    pub fn delete_selection(&mut self) -> u32 {
        let (atoms, bonds) = (self.over.sel_atoms.clone(), self.over.sel_bonds.clone());
        let objects = self.over.sel_objs.clone();
        if atoms.is_empty() && bonds.is_empty() && objects.is_empty() {
            return 0;
        }
        // a selected bond goes with its atoms only when they are selected too
        let bonds = bonds
            .into_iter()
            .filter(|&b| {
                self.session
                    .doc
                    .bond(b)
                    .is_some_and(|x| !atoms.contains(&x.a) && !atoms.contains(&x.b))
            })
            .collect();
        let op = Op::Remove {
            atoms,
            bonds,
            objects,
        };
        self.run(&[op], "draw2.say.erased", "")
    }

    pub fn select_all(&mut self) -> u32 {
        self.over.sel_atoms = self.session.doc.atoms.iter().map(|a| a.id).collect();
        self.over.sel_bonds = self.session.doc.bonds.iter().map(|b| b.id).collect();
        self.over.sel_objs = self.session.doc.objects.iter().map(|o| o.id).collect();
        REPAINT
    }

    /// Selects what the findings of one check (`key`, as the report names it) are about: their atoms, bonds and objects together,
    /// as the select tool would. The selection is the user's view and no step of the history. A key with no finding changes nothing.
    pub fn select_check(&mut self, key: &str) -> u32 {
        let report = crate::conform::report_styled(
            &self.session.doc,
            self.style.hash_lines,
            self.style.either_crossed,
        );
        let found = report.checks.iter().filter(|f| f.key == key);
        let (mut atoms, mut bonds, mut objects) = (Vec::new(), Vec::new(), Vec::new());
        let mut any = false;
        for f in found {
            any = true;
            atoms.extend(&f.atoms);
            bonds.extend(&f.bonds);
            objects.extend(&f.objects);
        }
        if !any {
            return 0;
        }
        for ids in [&mut atoms, &mut bonds, &mut objects] {
            crate::m::sort(ids);
            ids.dedup();
        }
        (self.over.sel_atoms, self.over.sel_bonds, self.over.sel_objs) = (atoms, bonds, objects);
        REPAINT
    }

    /// A key press (`key` as the browser names it). Returns `HANDLED` when the page must not let the browser act on it.
    pub fn key(&mut self, key: &str, mods: u32) -> u32 {
        self.key_at(key, mods, 0.0)
    }

    /// `key` with the time stamp `t` of the press in milliseconds, which joins repeated nudges into one undo step.
    /// The key and the modifiers a press stands for, from the typed key and the physical code (`shortcuts::key_name`). It also learns
    /// the layout: a digit key pressed alone that types a symbol or a letter shows a digit row of symbols (AZERTY), one that types its
    /// digit shows the other; only on such a layout is a digit typed with Shift the plain digit.
    pub fn layout_key(&mut self, key: &str, code: &str, mods: u32) -> (String, u32) {
        if let Some(symbols) = crate::shortcuts::digit_row_symbols(key, code, mods) {
            self.digit_row_symbols = symbols;
        }
        crate::shortcuts::key_name(key, code, mods, self.digit_row_symbols)
    }

    pub fn key_at(&mut self, key: &str, mods: u32, t: f64) -> u32 {
        // the shortcuts of the settings first (`shortcuts.rs`): a key the map moved arrives as the default key of its command, a
        // key that is off does nothing. Not while the keys are text: a text being edited, the step field, the count of the chain tool
        let digits =
            self.tool == Tool::Chain && key.len() == 1 && key.as_bytes()[0].is_ascii_digit();
        let typing = self.text_editing() || self.step_field.is_some() || digits;
        let press = match typing {
            true => crate::shortcuts::Press::Same,
            false => (self.shortcuts).resolve(key, mods, self.over.focus.is_some()),
        };
        let (key, mods) = match press {
            crate::shortcuts::Press::Same => (key, mods),
            crate::shortcuts::Press::As(k, m) => (k, (mods & !(SHIFT | CTRL | ALT)) | m),
            crate::shortcuts::Press::Off => return 0,
        };
        let f = self.key_inner(key, mods, t);
        f | self.settle_proposal()
    }

    fn key_inner(&mut self, key: &str, mods: u32, t: f64) -> u32 {
        let ctrl = mods & CTRL != 0;
        let shift = mods & SHIFT != 0;
        let lower = key.to_ascii_lowercase();
        // a text being edited takes its keys first (typing, the caret, the style shortcuts)
        self.text_sync();
        if !(lower == "contextmenu" || (lower == "f10" && shift))
            && let Some(f) = self.text_key(key, mods)
        {
            return f;
        }
        // Enter or F2 on a selected text starts editing it
        if !ctrl
            && matches!(lower.as_str(), "enter" | "f2")
            && self.over.focus.is_none()
            && self.text_target().is_some_and(|t| !t.editing)
        {
            return self.text_open() | HANDLED;
        }
        // F2 on a selected arrow: the panel styles text objects only; the page says so (keyed) instead of doing nothing
        if !ctrl && lower == "f2" && self.text_target().is_none() && self.arrow_selected_alone() {
            self.error = "error.draw2.textArrow";
            return REPAINT | HANDLED;
        }
        // the Menu key and Shift+F10 open the context menu of what has the keyboard focus (`Editor::context_anchor`)
        if !ctrl && (lower == "contextmenu" || (lower == "f10" && shift)) {
            return MENU | HANDLED;
        }
        if mods & ALT != 0 && !ctrl {
            // Alt+Arrow moves the selection, Alt+[ and Alt+] turn it; the page must not let the browser go back or forward
            let f = match lower.as_str() {
                "arrowright" | "arrowleft" | "arrowup" | "arrowdown" => {
                    let s = if shift { NUDGE_LARGE } else { NUDGE_SMALL };
                    let (dx, dy) = match lower.as_str() {
                        "arrowright" => (s, 0.0),
                        "arrowleft" => (-s, 0.0),
                        "arrowup" => (0.0, s),
                        _ => (0.0, -s),
                    };
                    self.nudge(dx, dy, t)
                }
                // Alt+digit over an atom: a chain of that many bonds (the page sends the digit, not the character the layout types);
                // Alt+M, Alt+E, Alt+Shift+F, Alt+Shift+O: a group on the hovered or the focused atom
                d if d.len() == 1 && d.as_bytes()[0].is_ascii_alphanumeric() => {
                    match self.hot_key(d, shift, true) {
                        Some(f) => f,
                        None => return 0,
                    }
                }
                "[" | "{" => self.turn(TURN_STEP, t),
                "]" | "}" => self.turn(-TURN_STEP, t),
                _ => return 0,
            };
            return f | HANDLED;
        }
        // the step field open: its keys are its own, the rest is typed into it (the page lets the browser type)
        // (on a layout where `[` and `]` are typed with AltGr the page sends Ctrl and Alt together: those two keys are the field's too)
        let altgr = ctrl && mods & ALT != 0 && matches!(lower.as_str(), "[" | "]" | "{" | "}");
        // any other Ctrl+Alt key typed into the field is neither the field's nor the drawing's: the browser has it (it must not undo,
        // redo, select all or duplicate while a text is being typed)
        if self.step_field.is_some() && ctrl && mods & ALT != 0 && !altgr {
            return 0;
        }
        if self.step_field.is_some() && (!ctrl || altgr) {
            return self.step_key(&lower).map_or(0, |f| f | HANDLED);
        }
        if self.live_proposal().is_some()
            && let Some(f) = self.proposal_key(&lower, ctrl)
        {
            return f | HANDLED;
        }
        if !ctrl
            && self.tool == Tool::Chain
            && let Some(f) = self.chain_key(&lower, shift)
        {
            return f | HANDLED;
        }
        // hover keys: the object under the pointer (else the focused atom, the walked bond) takes the key before the tool keys
        if !ctrl && let Some(f) = self.hot_key(&lower, shift, false) {
            return f | HANDLED;
        }
        if !ctrl && let Some(f) = self.focus_key(&lower, shift) {
            return f | HANDLED;
        }
        let f = match (ctrl, lower.as_str()) {
            (true, "z") if shift => self.redo(),
            (true, "z") => self.undo(),
            (true, "y") => self.redo(),
            (true, "a") => self.select_all(),
            (true, "d") => self.duplicate(),
            (true, "l") => self.clean(),
            // copy, cut and paste arrive from the page as clipboard events
            (true, _) => return 0,
            (false, "delete" | "backspace") => self.delete_selection(),
            (false, "escape") => {
                if self.curve_from.take().is_some() {
                    self.said = ("draw2.say.curveCancel", String::new());
                }
                self.over.sel_atoms.clear();
                self.over.sel_bonds.clear();
                self.over.sel_objs.clear();
                // leaving the focus is said only when there was one
                let left = match self.over.focus {
                    Some(_) => self.focus_on(None, None),
                    None => 0,
                };
                left | self.set_tool("select")
            }
            (false, "1" | "2" | "3") => self.set_tool(&format!("bond:{lower}")),
            (false, "w") if shift => self.set_tool("bond:down"),
            (false, "w") => self.set_tool("bond:up"),
            (false, "y") => self.set_tool("bond:wavy"),
            (false, "+" | "-") => self.set_tool(&format!("charge:{lower}")),
            (false, "v") => self.set_tool("select"),
            (false, "u") if shift => self.place_lone_pairs(),
            (false, "u") => self.set_tool("lonepair"),
            (false, "k") => self.set_tool(if shift { "curve:half" } else { "curve:full" }),
            (false, "," | ".") => {
                let step = if lower == "." { 0.1 } else { -0.1 };
                match self.bend_key(step) {
                    Some(f) => f,
                    None => return 0,
                }
            }
            // the repeat key: the last hover-key command again (`Editor::repeat_key`)
            (false, "g") => self.repeat_key(),
            (false, "m") => self.set_move_here(!self.move_here),
            (false, "e") => self.set_tool("erase"),
            (false, "l") if shift => self.cycle_lens(),
            (false, "l") => ASK_LABEL,
            (false, "t") => ASK_TEXT,
            (false, "a") if shift => self.set_tool("arrow"),
            // the ring keys with nothing under the pointer and no focus: a ring of six is placed, benzene with Shift (`Editor::place_ring`)
            (false, "r") => self.place_ring(shift),
            (false, "d") if shift => self.tp_derive(None),
            // every palette of the page hidden, or shown again: the whole canvas in one key
            (false, "\\") => {
                self.layout.all_hidden = !self.layout.all_hidden;
                PALETTES
            }
            (false, k) => return self.element_key(k, shift),
        };
        f | HANDLED
    }

    /// A letter sets the element of the focused atom, else of the atom under the pointer, or picks the atom tool.
    fn element_key(&mut self, k: &str, shift: bool) -> u32 {
        let el = match (k, shift) {
            ("c", true) => "Cl",
            ("b", true) => "Br",
            ("s", true) => "Si",
            ("c", _) => "C",
            ("n", _) => "N",
            ("o", _) => "O",
            ("s", _) => "S",
            ("p", _) => "P",
            ("f", _) => "F",
            ("h", _) => "H",
            ("b", _) => "B",
            ("i", _) => "I",
            _ => return 0,
        };
        // the atom with the keyboard focus first, else the one under the pointer
        let said = if self.over.focus.is_some() { FOCUS } else { 0 };
        let f = match self.over.focus.or(self.over.hover_atom) {
            Some(a) => {
                let set = Op::AtomSet {
                    map: None,
                    id: a,
                    el: Some(el.into()),
                    chg: None,
                    iso: None,
                    rad: None,
                    h: None,
                    lab: None,
                    lp: None,
                };
                let f = self.run(&[set], "draw2.say.element", el);
                if f & CHANGED != 0 {
                    self.last_hot = Some(crate::hotkeys::Cmd::Element(el));
                }
                f | said
            }
            None => self.set_tool(&format!("atom:{el}")),
        };
        f | HANDLED | (f & (CHANGED | TOOL))
    }
}
