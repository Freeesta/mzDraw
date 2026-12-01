//! Edit operations: the command log language (the draft of the `mol draw --set edit=` patches). Every operation applied to a document
//! records an exact inverse, so undo restores the document byte for byte; a `Session` is a document with its undo and redo stacks.

use crate::build;
use crate::curve::{Curve, CurveSet};
use crate::doc::{round4, Atom, Bond, Document, Obj, ObjKind, Writer, MAX_ID};
use crate::m;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

/// The direction of a flip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    H,
    V,
}

/// One operation. Ids left out are taken from the document counter; `ring` is shorthand that expands to atoms and bonds.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    AtomAdd {
        id: Option<u32>,
        el: String,
        x: f64,
        y: f64,
        /// The atom-to-atom map number, 1..=999 (absent: none).
        map: Option<u16>,
    },
    BondAdd {
        id: Option<u32>,
        a: u32,
        b: u32,
        o: u8,
        /// Wedge mark of a single bond (1 solid, 2 hashed, 3 wavy), narrow end at `a`.
        s: u8,
    },
    AtomSet {
        id: u32,
        el: Option<String>,
        chg: Option<i8>,
        iso: Option<u16>,
        rad: Option<u8>,
        h: Option<u8>,
        /// A label (an abbreviation or an R group); the empty text takes the label away.
        lab: Option<String>,
        /// The atom-to-atom map number, 1..=999; 0 takes it away.
        map: Option<u16>,
        /// The lone pairs drawn on the atom, 0-4 (`curve`).
        lp: Option<u8>,
    },
    /// Replaces the data kept on an atom (the data fields of its structure: name and value pairs, `doc::data_valid`); an empty
    /// list takes them away.
    AtomData {
        id: u32,
        data: Vec<(String, String)>,
    },
    /// Replaces the annotation kept on an atom (the annotation of its structure: `ann` is the JSON text of a list of entries,
    /// `ann::canon`); the empty list takes it away.
    AtomAnn { id: u32, ann: String },
    /// Replaces the title kept on an atom (the name of its structure, the title line of the files it is written as: one line of at
    /// most `doc::MAX_TITLE` characters, no control character); the empty text takes it away.
    AtomTitle { id: u32, title: String },
    /// Puts the stereocentres `atoms` in one enhanced-stereo group (`g`: `abs`, `andN`, `orN`, `doc::stg_valid`), or takes them out
    /// of any group (`g` `none`); the inverse keeps the group each atom had.
    StereoGroup { atoms: Vec<u32>, g: String },
    /// Replaces the lines kept under the molecule this atom holds the choice of (`props`: line keys in the order they are written);
    /// the empty list takes the choice away (the molecule follows `display.values` again).
    AtomCap { id: u32, lines: Vec<String> },
    /// Sets the mass-label choice of the document (`labels` of `mzdraw/1`): `mode` is one of `steplabel::Mode` (`delta`, `mass`,
    /// `delta+mass`, `name+delta`) and `adduct` one of `display.adducts`, only with `mass` or `delta+mass` (empty: none). An empty `mode`
    /// takes the choice away: the style `pathway.label` and `pathway.adduct` apply again.
    DocLabels { mode: String, adduct: String },
    /// Sets the explicit colour of atoms and bonds (`col` is `#rgb` or `#rrggbb`; the empty text is automatic and takes the colour
    /// away: the element colour or the mono ink shows again). The inverse restores each atom and bond as it was.
    Colour {
        atoms: Vec<u32>,
        bonds: Vec<u32>,
        objects: Vec<u32>,
        col: String,
    },
    /// Sets the order, the wedge mark, the side of the second line (`pos`) and/or the display kind (`k`) of a bond; a new order
    /// other than 1 drops the mark, a new order other than 2 drops `pos`, a new mark drops `k`. `pos` is `auto`, `c`, `l` or `r`
    /// (double bonds only) and `k` is `solid`, `dash`, `bdash`, `hash`, `bold`, `dative` or `hbond` (see `bonddisp`; the last two only on a single bond). `rev` swaps the two ends (the narrow
    /// end of a wedge moves to the other atom).
    BondSet {
        id: u32,
        o: Option<u8>,
        s: Option<u8>,
        pos: Option<String>,
        k: Option<String>,
        rev: bool,
    },
    /// Turns the atoms by `deg` degrees counter-clockwise around (`x`, `y`).
    Rotate {
        atoms: Vec<u32>,
        deg: f64,
        x: f64,
        y: f64,
    },
    /// Mirrors the atoms: axis `h` left to right across the vertical line x = `at`, axis `v` top to bottom across y = `at`. The wedge
    /// marks stay as drawn, so the mirror image is the other enantiomer.
    Flip {
        atoms: Vec<u32>,
        axis: Axis,
        at: f64,
    },
    Move {
        atoms: Vec<u32>,
        objects: Vec<u32>,
        dx: f64,
        dy: f64,
    },
    /// Puts each atom of `atoms` at its place of `xy` (the same index), in bond lengths, rounded to the four decimals of the
    /// document: the absolute twin of `move`, for a layout computed elsewhere (`clean`). The two lists have the same length and
    /// name no atom twice; the inverse keeps the place each atom had.
    AtomsXy {
        atoms: Vec<u32>,
        xy: Vec<(f64, f64)>,
    },
    Remove {
        atoms: Vec<u32>,
        bonds: Vec<u32>,
        objects: Vec<u32>,
    },
    /// A reaction arrow (`t` "arrow", from `x`,`y` to `x2`,`y2`, optional `text` above), a plus sign (`t` "plus") or a text
    /// (`t` "text").
    ObjAdd {
        id: Option<u32>,
        t: ObjKind,
        x: f64,
        y: f64,
        x2: f64,
        y2: f64,
        text: String,
        /// The formatted text (`runs.rs`); when not empty it is the text and `text` is ignored.
        runs: Vec<crate::runs::Run>,
        /// Arrows: an atom of the structure the arrow leaves and of the one it reaches (0: a free end).
        from: u32,
        to: u32,
        /// Curves (`t` "curve"): the head, the bow and whether an end is the lone pair of its atom (`curve.rs`); the default
        /// for any other object.
        cv: Curve,
    },
    /// Sets the text, the end point and/or the anchors of an object (`from`, `to`: an atom id, or 0 to free the end).
    ObjSet {
        id: u32,
        text: Option<String>,
        /// Sets the formatted text; `text` is then the text of the runs, and both together are refused. An empty list leaves no text.
        runs: Option<Vec<crate::runs::Run>>,
        x2: Option<f64>,
        y2: Option<f64>,
        from: Option<u32>,
        to: Option<u32>,
        /// Curves only: the head, the bow, the lone-pair flags of the ends.
        cv: CurveSet,
        /// Curves only: the first point (`x`, `y`; the second is `x2`, `y2`), kept for an end that is a point.
        pt: [Option<f64>; 2],
    },
    /// A ring of `n` atoms (3-8), `arom` = alternating double bonds: fused on the bond `bond`, or with the atom `atom` as a corner, or
    /// centred on (`x`, `y`).
    Ring {
        n: u8,
        arom: bool,
        atom: Option<u32>,
        bond: Option<u32>,
        x: f64,
        y: f64,
    },
    /// A zigzag chain of `n` bonds (1-50, 120 degrees at every atom): from the atom `atom`, or from the point (`x`, `y`). The first
    /// bond leaves at `deg` degrees (0 = right, 90 = up), the next one turns by -60, the one after by +60, and so on.
    Chain {
        n: u8,
        atom: Option<u32>,
        x: f64,
        y: f64,
        deg: f64,
    },
    /// A substituent: a new atom `el` bonded to the atom `atom` by a bond of order `o` (1-3) and wedge mark `s` (narrow end at
    /// `atom`). The new atom goes to (`x`, `y`) when the operation carries them (one without the other is `error.draw2.sproutPlace`); without them it goes one bond length away
    /// at the sprout angle of `atom` (`build::sprout_angle`: 30 degrees on a bare atom, a zigzag after one bond, else the middle
    /// of the widest free angle). Shorthand for `atom.add` and `bond.add`.
    Sprout {
        atom: u32,
        el: String,
        o: u8,
        s: u8,
        x: Option<f64>,
        y: Option<f64>,
    },
    /// `atom.set` or `bond.set` with a list of targets: `set` (an `AtomSet` or a `BondSet`, its own id unused) applied to every atom
    /// of `ids`, or to every bond of `ids` and of `pairs` (a bond named by its two atoms, as mzLab names it). All or nothing; the
    /// log holds one single operation per target, which is also the exact inverse. `single` is the `id` the operation carried
    /// besides the list, if it did: both together are refused (`error.draw2.targets`), as an empty list is.
    Each {
        ids: Vec<u32>,
        pairs: Vec<(u32, u32)>,
        single: Option<u32>,
        set: Box<Op>,
    },
}

/// The operations as the JSON text of a command log. Written by hand (`Op::write`), as the reader is: the derived writer of the
/// enum costs a noticeable amount of `.wasm`.
pub fn log_text(ops: &[Op]) -> String {
    let mut out = String::from("[");
    for (i, op) in ops.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        op.write(&mut out);
    }
    out.push(']');
    out
}

impl Op {
    /// The operation as a JSON object (see `write`).
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    /// Appends the operation as a JSON object: `op` first, then the fields in the order of the enum, defaults left out.
    pub fn write(&self, out: &mut String) {
        if let Op::Each {
            ids,
            pairs,
            single,
            set,
        } = self
        {
            // the single operation as written, with the lists in the place of its `id`
            let one = set.to_json();
            let (head, tail) = one.split_once(",\"id\":").unwrap_or((&one, ""));
            let tail = tail.trim_start_matches(|c: char| c.is_ascii_digit());
            out.push_str(head);
            if let Some(id) = single {
                out.push_str(&format!(",\"id\":{id}"));
            }
            if !ids.is_empty() || pairs.is_empty() {
                let l: Vec<String> = ids.iter().map(u32::to_string).collect();
                out.push_str(&format!(",\"ids\":[{}]", l.join(",")));
            }
            if !pairs.is_empty() {
                let l: Vec<String> = pairs.iter().map(|(a, b)| format!("[{a},{b}]")).collect();
                out.push_str(&format!(",\"bonds\":[{}]", l.join(",")));
            }
            out.push_str(tail);
            return;
        }
        out.push('{');
        let mut w = Writer(std::mem::take(out));
        let ids = |w: &mut Writer, k: &str, v: &[u32], always: bool| {
            if always || !v.is_empty() {
                let list: Vec<String> = v.iter().map(u32::to_string).collect();
                w.raw(k, &format!("[{}]", list.join(",")));
            }
        };
        let int = |w: &mut Writer, k: &str, v: Option<i64>| {
            if let Some(v) = v {
                w.int(k, v);
            }
        };
        let flag = |w: &mut Writer, k: &str, v: bool| {
            if v {
                w.raw(k, "true");
            }
        };
        let id = |v: &Option<u32>| v.map(i64::from);
        match self {
            Op::AtomAdd {
                id: i,
                el,
                x,
                y,
                map,
            } => {
                w.text("op", "atom.add");
                int(&mut w, "id", id(i));
                w.text("el", el);
                w.num("x", *x);
                w.num("y", *y);
                int(&mut w, "map", map.map(i64::from));
            }
            Op::BondAdd { id: i, a, b, o, s } => {
                w.text("op", "bond.add");
                int(&mut w, "id", id(i));
                w.int("a", i64::from(*a));
                w.int("b", i64::from(*b));
                w.int("o", i64::from(*o));
                int(&mut w, "s", (*s != 0).then_some(i64::from(*s)));
            }
            Op::AtomSet {
                id: i,
                el,
                chg,
                iso,
                rad,
                h,
                lab,
                map,
                lp,
            } => {
                w.text("op", "atom.set");
                w.int("id", i64::from(*i));
                if let Some(el) = el {
                    w.text("el", el);
                }
                int(&mut w, "chg", chg.map(i64::from));
                int(&mut w, "iso", iso.map(i64::from));
                int(&mut w, "rad", rad.map(i64::from));
                int(&mut w, "h", h.map(i64::from));
                if let Some(lab) = lab {
                    w.text("lab", lab);
                }
                int(&mut w, "map", map.map(i64::from));
                int(&mut w, "lp", lp.map(i64::from));
            }
            Op::AtomData { id: i, data } => {
                w.text("op", "atom.data");
                w.int("id", i64::from(*i));
                let rows: Vec<String> = data
                    .iter()
                    .map(|(k, v)| {
                        format!(
                            "[{},{}]",
                            serde_json::Value::from(k.as_str()),
                            serde_json::Value::from(v.as_str())
                        )
                    })
                    .collect();
                w.raw("data", &format!("[{}]", rows.join(",")));
            }
            Op::AtomAnn { id: i, ann } => {
                w.text("op", "atom.ann");
                w.int("id", i64::from(*i));
                w.raw("ann", ann);
            }
            Op::AtomTitle { id: i, title } => {
                w.text("op", "atom.title");
                w.int("id", i64::from(*i));
                w.text("title", title);
            }
            Op::StereoGroup { atoms, g } => {
                w.text("op", "stereo.group");
                ids(&mut w, "atoms", atoms, true);
                w.text("g", g);
            }
            Op::AtomCap { id: i, lines } => {
                w.text("op", "atom.cap");
                w.int("id", i64::from(*i));
                w.raw("lines", &serde_json::json!(lines).to_string());
            }
            Op::DocLabels { mode, adduct } => {
                w.text("op", "doc.labels");
                w.text("mode", mode);
                if !adduct.is_empty() {
                    w.text("adduct", adduct);
                }
            }
            Op::Colour {
                atoms,
                bonds,
                objects,
                col,
            } => {
                w.text("op", "colour");
                ids(&mut w, "atoms", atoms, false);
                ids(&mut w, "bonds", bonds, false);
                ids(&mut w, "objects", objects, false);
                w.text("col", col);
            }
            Op::BondSet {
                id: i,
                o,
                s,
                pos,
                k,
                rev,
            } => {
                w.text("op", "bond.set");
                w.int("id", i64::from(*i));
                int(&mut w, "o", o.map(i64::from));
                int(&mut w, "s", s.map(i64::from));
                if let Some(v) = pos {
                    w.text("pos", v);
                }
                if let Some(v) = k {
                    w.text("k", v);
                }
                flag(&mut w, "rev", *rev);
            }
            Op::Rotate { atoms, deg, x, y } => {
                w.text("op", "rotate");
                ids(&mut w, "atoms", atoms, true);
                w.num("deg", *deg);
                w.num("x", *x);
                w.num("y", *y);
            }
            Op::Flip { atoms, axis, at } => {
                w.text("op", "flip");
                ids(&mut w, "atoms", atoms, true);
                w.text("axis", if *axis == Axis::H { "h" } else { "v" });
                w.num("at", *at);
            }
            Op::Move {
                atoms,
                objects,
                dx,
                dy,
            } => {
                w.text("op", "move");
                ids(&mut w, "atoms", atoms, false);
                ids(&mut w, "objects", objects, false);
                w.num("dx", *dx);
                w.num("dy", *dy);
            }
            Op::AtomsXy { atoms, xy } => {
                w.text("op", "atoms.xy");
                ids(&mut w, "atoms", atoms, true);
                let pairs: Vec<String> = (xy.iter())
                    .map(|(x, y)| {
                        format!(
                            "[{},{}]",
                            serde_json::Value::from(*x),
                            serde_json::Value::from(*y)
                        )
                    })
                    .collect();
                w.raw("xy", &format!("[{}]", pairs.join(",")));
            }
            Op::Remove {
                atoms,
                bonds,
                objects,
            } => {
                w.text("op", "remove");
                ids(&mut w, "atoms", atoms, false);
                ids(&mut w, "bonds", bonds, false);
                ids(&mut w, "objects", objects, false);
            }
            Op::ObjAdd {
                id: i,
                t,
                x,
                y,
                x2,
                y2,
                text,
                runs,
                from,
                to,
                cv,
            } => {
                w.text("op", "obj.add");
                int(&mut w, "id", id(i));
                w.text("t", t.name());
                w.num("x", *x);
                w.num("y", *y);
                for (k, v) in [("x2", *x2), ("y2", *y2)] {
                    if v != 0.0 {
                        w.num(k, v);
                    }
                }
                if !text.is_empty() {
                    w.text("text", text);
                }
                if !runs.is_empty() {
                    w.raw("runs", &crate::runs::to_json(runs));
                }
                for (k, v) in [("from", *from), ("to", *to)] {
                    if v != 0 {
                        w.int(k, i64::from(v));
                    }
                }
                if *t == ObjKind::Curve {
                    curve_write(&mut w, &CurveSet::from(*cv));
                }
            }
            Op::ObjSet {
                id: i,
                text,
                runs,
                x2,
                y2,
                from,
                to,
                cv,
                pt,
            } => {
                w.text("op", "obj.set");
                w.int("id", i64::from(*i));
                for (k, v) in [("x", pt[0]), ("y", pt[1])] {
                    if let Some(v) = v {
                        w.num(k, v);
                    }
                }
                if let Some(text) = text {
                    w.text("text", text);
                }
                if let Some(runs) = runs {
                    w.raw("runs", &crate::runs::to_json(runs));
                }
                for (k, v) in [("x2", x2), ("y2", y2)] {
                    if let Some(v) = v {
                        w.num(k, *v);
                    }
                }
                for (k, v) in [("from", from), ("to", to)] {
                    if let Some(v) = v {
                        w.int(k, i64::from(*v));
                    }
                }
                curve_write(&mut w, cv);
            }
            Op::Ring {
                n,
                arom,
                atom,
                bond,
                x,
                y,
            } => {
                w.text("op", "ring");
                w.int("n", i64::from(*n));
                flag(&mut w, "arom", *arom);
                int(&mut w, "atom", id(atom));
                int(&mut w, "bond", id(bond));
                w.num("x", *x);
                w.num("y", *y);
            }
            Op::Chain { n, atom, x, y, deg } => {
                w.text("op", "chain");
                w.int("n", i64::from(*n));
                int(&mut w, "atom", id(atom));
                w.num("x", *x);
                w.num("y", *y);
                w.num("deg", *deg);
            }
            Op::Sprout {
                atom,
                el,
                o,
                s,
                x,
                y,
            } => {
                w.text("op", "sprout");
                w.int("atom", i64::from(*atom));
                w.text("el", el);
                w.int("o", i64::from(*o));
                int(&mut w, "s", (*s != 0).then_some(i64::from(*s)));
                for (k, v) in [("x", x), ("y", y)] {
                    if let Some(v) = v {
                        w.num(k, *v);
                    }
                }
            }
            // written above, before the object was opened
            Op::Each { .. } => {}
        }
        *out = w.0;
        out.push('}');
    }
}

/// Read by hand from a JSON value (`Op::from_value`): the derived reader of a tagged enum costs a noticeable amount of `.wasm` per variant.
impl<'de> Deserialize<'de> for Op {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Op::from_value(&v).ok_or_else(|| serde::de::Error::custom("not an operation"))
    }
}

/// Field readers of `Op::from_value`: `None` when a field is absent, `Some(None)`-free by design: a field of the wrong type makes
/// the whole operation unreadable.
pub(crate) struct Fields<'a>(pub(crate) &'a serde_json::Value);

impl Fields<'_> {
    /// An optional field read by `f`: `Ok(None)` when absent or null, `Err` when present with another type.
    pub(crate) fn opt<T>(
        &self,
        k: &str,
        f: impl Fn(&serde_json::Value) -> Option<T>,
    ) -> Result<Option<T>, ()> {
        match self.0.get(k) {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(v) => f(v).map(Some).ok_or(()),
        }
    }
    pub(crate) fn f(&self, k: &str) -> Result<Option<f64>, ()> {
        self.opt(k, serde_json::Value::as_f64)
    }
    pub(crate) fn u<T: TryFrom<u64>>(&self, k: &str) -> Result<Option<T>, ()> {
        self.opt(k, |v| v.as_u64().and_then(|n| T::try_from(n).ok()))
    }
    pub(crate) fn i8(&self, k: &str) -> Result<Option<i8>, ()> {
        self.opt(k, |v| v.as_i64().and_then(|n| i8::try_from(n).ok()))
    }
    pub(crate) fn s(&self, k: &str) -> Result<Option<String>, ()> {
        self.opt(k, |v| v.as_str().map(str::to_string))
    }
    pub(crate) fn b(&self, k: &str) -> Result<bool, ()> {
        Ok(self.opt(k, serde_json::Value::as_bool)?.unwrap_or(false))
    }
    pub(crate) fn runs(&self, k: &str) -> Result<Option<Vec<crate::runs::Run>>, ()> {
        self.opt(k, |v| crate::runs::from_value(v).ok())
    }
    /// Whether the field is there with a value (`null` is an absent field, as for every other field).
    pub(crate) fn given(&self, k: &str) -> bool {
        self.0.get(k).is_some_and(|v| !v.is_null())
    }
    pub(crate) fn ids(&self, k: &str) -> Result<Vec<u32>, ()> {
        let list = self.opt(k, |v| {
            v.as_array()?
                .iter()
                .map(|x| x.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect::<Option<Vec<u32>>>()
        })?;
        Ok(list.unwrap_or_default())
    }
}

impl Op {
    /// An operation from its JSON object; `None` for an unknown `op`, a field the table of the operation does not list
    /// (`schema::OPS`), a missing required field or a field of the wrong type.
    pub fn from_value(v: &serde_json::Value) -> Option<Op> {
        Self::parse(v).ok()
    }

    /// `from_value` with the reason as an i18n key: `error.draw2.opField` for a field outside the table of the operation,
    /// `error.draw2.request` for anything else.
    pub fn parse(v: &serde_json::Value) -> Result<Op, &'static str> {
        const BAD: &str = "error.draw2.request";
        let name = v.get("op").and_then(|n| n.as_str()).ok_or(BAD)?;
        let spec = crate::schema::spec(name).filter(|s| s.mzdraw).ok_or(BAD)?;
        if let Some(obj) = v.as_object() {
            let known = |k: &str| k == "op" || spec.fields.iter().any(|f| f.key == k);
            if !obj.keys().all(|k| known(k)) {
                return Err("error.draw2.opField");
            }
        }
        Self::read(&Fields(v), name).map_err(|()| BAD)
    }

    /// The field of an operation object that `parse` refuses it for, to name it in a diagnostic: a key outside the table of the
    /// operation, else the first required field that is absent, else the first field whose JSON type is not the one the table says.
    /// `None` when no field is to blame (a value out of its bounds, a missing or unknown `op`).
    pub(crate) fn culprit_field(v: &serde_json::Value) -> Option<String> {
        use serde_json::Value;
        let name = v.get("op")?.as_str()?;
        let spec = crate::schema::spec(name).filter(|s| s.mzdraw)?;
        let obj = v.as_object()?;
        if let Some(k) = obj
            .keys()
            .find(|k| *k != "op" && !spec.fields.iter().any(|f| f.key == k.as_str()))
        {
            return Some(k.clone());
        }
        let fits = |ty: &str, x: &Value| match ty {
            "uint" => x.as_u64().is_some(),
            "int" => x.as_i64().is_some(),
            "number" => x.as_f64().is_some(),
            "string" | "enum" => x.is_string(),
            "bool" => x.is_boolean(),
            // a list of ids, and a list of pairs of ids (the bonds of `bond.set` by their two atoms)
            "uint[]" => (x.as_array()).is_some_and(|l| l.iter().all(|i| i.as_u64().is_some())),
            "uint[][2]" => x.as_array().is_some_and(|l| {
                (l.iter()).all(|p| {
                    (p.as_array())
                        .is_some_and(|p| p.len() == 2 && p.iter().all(|i| i.as_u64().is_some()))
                })
            }),
            "string[][2]" | "json[]" => x.is_array(),
            _ => true,
        };
        let absent = |k: &str| matches!(obj.get(k), None | Some(Value::Null));
        if let Some(f) = spec.fields.iter().find(|f| f.required && absent(f.key)) {
            return Some(f.key.to_string());
        }
        // `atom.set` and `bond.set` take one `id` or a list (`ids`, `bonds`): with neither, the `id` is what is missing; with a
        // list, the list is looked at below and a missing `id` is not to blame
        let lists =
            |k: &str| matches!(k, "ids" | "bonds") && spec.fields.iter().any(|f| f.key == k);
        // (only the rows that have an `id` to stand in for: `remove` and `colour` have a field `bonds` of their own and no `id`)
        if spec.fields.iter().any(|f| f.key == "id")
            && spec.fields.iter().any(|f| lists(f.key))
            && absent("id")
            && spec.fields.iter().all(|f| !lists(f.key) || absent(f.key))
        {
            return Some("id".into());
        }
        (spec.fields.iter())
            .find(|f| !absent(f.key) && !fits(f.ty, &obj[f.key]))
            .map(|f| f.key.to_string())
    }

    fn read(g: &Fields, name: &str) -> Result<Op, ()> {
        let need = |v: Option<f64>| v.ok_or(());
        Ok(match name {
            "atom.add" => Op::AtomAdd {
                id: g.u("id")?,
                el: g.s("el")?.ok_or(())?,
                x: need(g.f("x")?)?,
                y: need(g.f("y")?)?,
                map: g.u("map")?,
            },
            "bond.add" => Op::BondAdd {
                id: g.u("id")?,
                a: g.u("a")?.ok_or(())?,
                b: g.u("b")?.ok_or(())?,
                o: g.u("o")?.unwrap_or(1),
                s: g.u("s")?.unwrap_or(0),
            },
            "atom.set" if g.given("ids") => Op::Each {
                ids: g.ids("ids")?,
                pairs: Vec::new(),
                single: g.u("id")?,
                set: Box::new(Self::read(&Fields(&listless(g.0)), name)?),
            },
            "bond.set" if g.given("ids") || g.given("bonds") => Op::Each {
                ids: g.ids("ids")?,
                pairs: match g.0.get("bonds").filter(|l| !l.is_null()) {
                    None => Vec::new(),
                    Some(l) => (l.as_array().ok_or(())?.iter())
                        .map(|p| {
                            let id =
                                |i: usize| p.get(i)?.as_u64().and_then(|n| u32::try_from(n).ok());
                            if p.as_array().is_none_or(|a| a.len() != 2) {
                                return None;
                            }
                            Some((id(0)?, id(1)?))
                        })
                        .collect::<Option<Vec<(u32, u32)>>>()
                        .ok_or(())?,
                },
                single: g.u("id")?,
                set: Box::new(Self::read(&Fields(&listless(g.0)), name)?),
            },
            "atom.set" => Op::AtomSet {
                id: g.u("id")?.ok_or(())?,
                el: g.s("el")?,
                chg: g.i8("chg")?,
                iso: g.u("iso")?,
                rad: g.u("rad")?,
                h: g.u("h")?,
                lab: g.s("lab")?,
                map: g.u("map")?,
                lp: g.u("lp")?,
            },
            "atom.data" => Op::AtomData {
                id: g.u("id")?.ok_or(())?,
                data: (g.0.get("data").and_then(|d| d.as_array()).ok_or(())?.iter())
                    .map(|r| {
                        Some((
                            r.get(0)?.as_str()?.to_string(),
                            r.get(1)?.as_str()?.to_string(),
                        ))
                    })
                    .collect::<Option<Vec<(String, String)>>>()
                    .ok_or(())?,
            },
            "atom.ann" => Op::AtomAnn {
                id: g.u("id")?.ok_or(())?,
                ann: (g.0.get("ann").filter(|a| a.is_array()).ok_or(())?).to_string(),
            },
            "atom.title" => Op::AtomTitle {
                id: g.u("id")?.ok_or(())?,
                title: g.s("title")?.ok_or(())?,
            },
            "stereo.group" => Op::StereoGroup {
                // the list of atoms is required (an empty one is refused when the operation runs)
                atoms: if g.0.get("atoms").is_some() {
                    g.ids("atoms")?
                } else {
                    return Err(());
                },
                g: g.s("g")?.ok_or(())?,
            },
            "atom.cap" => Op::AtomCap {
                id: g.u("id")?.ok_or(())?,
                lines: (g.0.get("lines").and_then(|a| a.as_array()).ok_or(())?)
                    .iter()
                    .map(|x| x.as_str().map(str::to_string))
                    .collect::<Option<Vec<String>>>()
                    .ok_or(())?,
            },
            "doc.labels" => Op::DocLabels {
                mode: g.s("mode")?.ok_or(())?,
                adduct: g.s("adduct")?.unwrap_or_default(),
            },
            "colour" => Op::Colour {
                atoms: g.ids("atoms")?,
                bonds: g.ids("bonds")?,
                objects: g.ids("objects")?,
                col: g.s("col")?.ok_or(())?,
            },
            "bond.set" => Op::BondSet {
                id: g.u("id")?.ok_or(())?,
                o: g.u("o")?,
                s: g.u("s")?,
                // kept as written (`auto` stays `auto`): the value is judged here, canonical when it is applied
                pos: match g.s("pos")? {
                    Some(v) if crate::bonddisp::pos_canon(&v).is_some() => Some(v),
                    Some(_) => return Err(()),
                    None => None,
                },
                k: match g.s("k")? {
                    Some(v) if crate::bonddisp::k_canon(&v).is_some() => Some(v),
                    Some(_) => return Err(()),
                    None => None,
                },
                rev: g.b("rev")?,
            },
            "rotate" => Op::Rotate {
                atoms: g.ids("atoms")?,
                deg: need(g.f("deg")?)?,
                x: need(g.f("x")?)?,
                y: need(g.f("y")?)?,
            },
            "flip" => Op::Flip {
                atoms: g.ids("atoms")?,
                axis: match g.s("axis")?.as_deref() {
                    Some("h") => Axis::H,
                    Some("v") => Axis::V,
                    _ => return Err(()),
                },
                at: need(g.f("at")?)?,
            },
            "move" => Op::Move {
                atoms: g.ids("atoms")?,
                objects: g.ids("objects")?,
                dx: need(g.f("dx")?)?,
                dy: need(g.f("dy")?)?,
            },
            "atoms.xy" => Op::AtomsXy {
                // both lists are required (an empty one, or two of unequal length, is refused when the operation runs)
                atoms: if g.0.get("atoms").is_some() {
                    g.ids("atoms")?
                } else {
                    return Err(());
                },
                xy: (g.0.get("xy").and_then(|a| a.as_array()).ok_or(())?)
                    .iter()
                    .map(|p| match p.as_array().map(Vec::as_slice) {
                        Some([x, y]) => Some((x.as_f64()?, y.as_f64()?)),
                        _ => None,
                    })
                    .collect::<Option<Vec<(f64, f64)>>>()
                    .ok_or(())?,
            },
            "remove" => Op::Remove {
                atoms: g.ids("atoms")?,
                bonds: g.ids("bonds")?,
                objects: g.ids("objects")?,
            },
            "obj.add" => Op::ObjAdd {
                id: g.u("id")?,
                t: ObjKind::read(g)?,
                x: need(g.f("x")?)?,
                y: need(g.f("y")?)?,
                x2: g.f("x2")?.unwrap_or(0.0),
                y2: g.f("y2")?.unwrap_or(0.0),
                text: g.s("text")?.unwrap_or_default(),
                runs: g.runs("runs")?.unwrap_or_default(),
                from: g.u("from")?.unwrap_or(0),
                to: g.u("to")?.unwrap_or(0),
                cv: {
                    let c = curve_read(g)?;
                    Curve {
                        half: c.half.unwrap_or(false),
                        bend: c.bend.unwrap_or(0.0),
                        fl: c.fl.unwrap_or(false),
                        tl: c.tl.unwrap_or(false),
                    }
                },
            },
            "obj.set" => Op::ObjSet {
                id: g.u("id")?.ok_or(())?,
                text: g.s("text")?,
                runs: g.runs("runs")?,
                x2: g.f("x2")?,
                y2: g.f("y2")?,
                from: g.u("from")?,
                to: g.u("to")?,
                cv: curve_read(g)?,
                pt: [g.f("x")?, g.f("y")?],
            },
            "ring" => Op::Ring {
                n: g.u("n")?.ok_or(())?,
                arom: g.b("arom")?,
                atom: g.u("atom")?,
                bond: g.u("bond")?,
                x: g.f("x")?.unwrap_or(0.0),
                y: g.f("y")?.unwrap_or(0.0),
            },
            "chain" => Op::Chain {
                // a count above 255 is a count the operation refuses (`error.draw2.chain`), not an unreadable log
                n: g.u::<u32>("n")?.ok_or(())?.min(255) as u8,
                atom: g.u("atom")?,
                x: g.f("x")?.unwrap_or(0.0),
                y: g.f("y")?.unwrap_or(0.0),
                deg: g.f("deg")?.unwrap_or(0.0),
            },
            "sprout" => Op::Sprout {
                atom: g.u("atom")?.ok_or(())?,
                el: g.s("el")?.unwrap_or_else(|| "C".into()),
                o: g.u("o")?.unwrap_or(1),
                s: g.u("s")?.unwrap_or(0),
                x: g.f("x")?,
                y: g.f("y")?,
            },
            _ => return Err(()),
        })
    }
}

/// The most targets of one `atom.set` or `bond.set` with a list (`ids`, `bonds`): a longer list is refused whole
/// (`error.draw2.targets`), so one operation cannot ask for an unbounded step.
pub const MAX_TARGETS: usize = 10_000;

/// The object of a `set` operation with a list of targets, as the single operation it stands for: without `ids` and `bonds`,
/// with the id 0 when it carries none (the id of the single operation is not used by `Op::Each`).
fn listless(v: &serde_json::Value) -> serde_json::Value {
    let mut one = v.clone();
    if let Some(o) = one.as_object_mut() {
        o.remove("ids");
        o.remove("bonds");
        o.insert("id".into(), 0.into());
    }
    one
}

fn curve_write(w: &mut Writer, c: &CurveSet) {
    if let Some(h) = c.half {
        w.text("head", if h { "half" } else { "full" });
    }
    if let Some(b) = c.bend {
        w.num("bend", b);
    }
    for (k, v) in [("fl", c.fl), ("tl", c.tl)] {
        if let Some(v) = v {
            w.raw(k, if v { "true" } else { "false" });
        }
    }
}

fn curve_read(g: &Fields) -> Result<CurveSet, ()> {
    let flag = |k: &str| g.opt(k, serde_json::Value::as_bool);
    Ok(CurveSet {
        half: match g.s("head")?.as_deref() {
            None => None,
            Some("half") => Some(true),
            Some("full") => Some(false),
            Some(_) => return Err(()),
        },
        bend: g.f("bend")?,
        fl: flag("fl")?,
        tl: flag("tl")?,
    })
}

/// Why an operation was refused: an i18n key and the id it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpError {
    pub key: &'static str,
    pub id: u32,
}

fn err<T>(key: &'static str, id: u32) -> Result<T, OpError> {
    Err(OpError { key, id })
}

/// A wedge mark (1-3) sits on a single bond only.
fn wedge_fits(o: u8, s: u8) -> bool {
    s == 0 || (s <= 3 && o == 1)
}

/// What undoes one change; applied in reverse order of recording.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Inv {
    DropAtom(u32),
    DropBond(u32),
    PutAtom(usize, Atom),
    PutBond(usize, Bond),
    SetAtom(Atom),
    SetBond(Bond),
    DropObj(u32),
    PutObj(usize, Obj),
    SetObj(Obj),
    Next(u32),
    /// The unknown fields of the document as they were (the `labels` field lives there).
    SetMore(crate::doc::More),
}

impl Document {
    fn take_id(&mut self, id: Option<u32>, inv: &mut Vec<Inv>) -> Result<u32, OpError> {
        let id = id.unwrap_or(self.next);
        if id == 0
            || id >= MAX_ID
            || self.atom(id).is_some()
            || self.bond(id).is_some()
            || self.object(id).is_some()
        {
            return err("error.draw2.idTaken", id);
        }
        inv.push(Inv::Next(self.next));
        self.next = self.next.max(id + 1);
        Ok(id)
    }

    fn undo_one(&mut self, inv: Inv) {
        match inv {
            Inv::DropAtom(id) => self.atoms.retain(|a| a.id != id),
            Inv::DropBond(id) => self.bonds.retain(|b| b.id != id),
            Inv::PutAtom(i, a) => self.atoms.insert(i, a),
            Inv::PutBond(i, b) => self.bonds.insert(i, b),
            Inv::SetAtom(a) => {
                if let Some(i) = self.atom_index(a.id) {
                    self.atoms[i] = a;
                }
            }
            Inv::SetBond(b) => {
                if let Some(i) = self.bond_index(b.id) {
                    self.bonds[i] = b;
                }
            }
            Inv::DropObj(id) => self.objects.retain(|o| o.id != id),
            Inv::PutObj(i, o) => self.objects.insert(i, o),
            Inv::SetObj(o) => {
                if let Some(i) = self.objects.iter().position(|x| x.id == o.id) {
                    self.objects[i] = o;
                }
            }
            Inv::Next(n) => self.next = n,
            Inv::SetMore(m) => self.more = m,
        }
    }

    /// The pool position of atom `id`: through the index when the operation made one (a long list), else by search (a short list
    /// must not pay for an index of the whole pool).
    fn position(&self, index: &Option<HashMap<u32, usize>>, id: u32) -> Option<usize> {
        match index {
            Some(m) => m.get(&id).copied(),
            None => self.atom_index(id),
        }
    }

    /// The position of every atom in the pool, by id: for an operation that names a long list of atoms and does not change the pool.
    fn atom_positions(&self) -> HashMap<u32, usize> {
        (self.atoms.iter().enumerate())
            .map(|(i, a)| (a.id, i))
            .collect()
    }

    pub(crate) fn revert(&mut self, inv: Vec<Inv>) {
        // a step that only set things (a move, a turn, a mirror) leaves the pools as they are: one index each, not one search per entry
        if inv.len() > 32
            && inv.iter().all(|i| {
                matches!(
                    i,
                    Inv::SetAtom(_) | Inv::SetObj(_) | Inv::SetBond(_) | Inv::Next(_)
                )
            })
        {
            let atoms = self.atom_positions();
            let objects: HashMap<u32, usize> = (self.objects.iter().enumerate())
                .map(|(i, o)| (o.id, i))
                .collect();
            let bonds: HashMap<u32, usize> = (self.bonds.iter().enumerate())
                .map(|(i, b)| (b.id, i))
                .collect();
            for i in inv.into_iter().rev() {
                match i {
                    Inv::SetAtom(a) => {
                        if let Some(&k) = atoms.get(&a.id) {
                            self.atoms[k] = a;
                        }
                    }
                    Inv::SetObj(o) => {
                        if let Some(&k) = objects.get(&o.id) {
                            self.objects[k] = o;
                        }
                    }
                    Inv::SetBond(b) => {
                        if let Some(&k) = bonds.get(&b.id) {
                            self.bonds[k] = b;
                        }
                    }
                    other => self.undo_one(other),
                }
            }
            return;
        }
        for i in inv.into_iter().rev() {
            self.undo_one(i);
        }
    }

    fn add_atom(
        &mut self,
        id: Option<u32>,
        el: &str,
        (x, y): (f64, f64),
        map: Option<u16>,
        done: &mut Vec<Op>,
        inv: &mut Vec<Inv>,
    ) -> Result<(), OpError> {
        if !mzlab_mol::is_element(el) {
            return err("error.draw2.element", id.unwrap_or(0));
        }
        if map.is_some_and(|m| m > crate::doc::MAX_MAP) {
            return err("error.draw2.map", id.unwrap_or(0));
        }
        let id = self.take_id(id, inv)?;
        let (x, y, el) = (round4(x), round4(y), el.to_string());
        self.atoms.push(Atom {
            id,
            el: el.clone(),
            x,
            y,
            chg: 0,
            iso: 0,
            rad: 0,
            map: map.unwrap_or(0),
            h: None,
            lab: String::new(),
            more: Vec::new(),
        });
        inv.push(Inv::DropAtom(id));
        done.push(Op::AtomAdd {
            id: Some(id),
            el,
            x,
            y,
            map: map.filter(|&m| m != 0),
        });
        Ok(())
    }

    fn add_bond(
        &mut self,
        id: Option<u32>,
        a: u32,
        b: u32,
        (o, s): (u8, u8),
        done: &mut Vec<Op>,
        inv: &mut Vec<Inv>,
    ) -> Result<(), OpError> {
        if self.atom(a).is_none() || a == b {
            return err("error.draw2.noAtom", a);
        }
        if self.atom(b).is_none() {
            return err("error.draw2.noAtom", b);
        }
        if !(1..=3).contains(&o) || !wedge_fits(o, s) || self.bond_between(a, b).is_some() {
            return err("error.draw2.bond", a);
        }
        let id = self.take_id(id, inv)?;
        self.bonds.push(Bond {
            id,
            a,
            b,
            o,
            s,
            more: Vec::new(),
        });
        inv.push(Inv::DropBond(id));
        done.push(Op::BondAdd {
            id: Some(id),
            a,
            b,
            o,
            s,
        });
        Ok(())
    }

    /// Sets the given properties of an atom; a new element forgets the explicit hydrogen count and the label.
    fn set_atom(&mut self, op: &Op, inv: &mut Vec<Inv>) -> Result<(), OpError> {
        let Op::AtomSet {
            id,
            el,
            chg,
            iso,
            rad,
            h,
            lab,
            map,
            lp,
        } = op
        else {
            return Ok(());
        };
        let Some(i) = self.atom_index(*id) else {
            return err("error.draw2.noAtom", *id);
        };
        if el.as_ref().is_some_and(|e| !mzlab_mol::is_element(e)) {
            return err("error.draw2.element", *id);
        }
        if map.is_some_and(|m| m > crate::doc::MAX_MAP) {
            return err("error.draw2.map", *id);
        }
        if lp.is_some_and(|n| n > crate::curve::MAX_LP) {
            return err("error.draw2.lp", *id);
        }
        if lab
            .as_ref()
            .is_some_and(|l| !l.is_empty() && crate::label::kind(l).is_none())
        {
            return err("error.draw2.label", *id);
        }
        inv.push(Inv::SetAtom(self.atoms[i].clone()));
        let a = &mut self.atoms[i];
        if let Some(e) = el {
            a.el = e.clone();
            a.h = None;
            a.lab.clear();
        }
        if let Some(l) = lab {
            a.lab = l.clone();
        }
        a.chg = chg.unwrap_or(a.chg).clamp(-4, 4);
        a.iso = iso.unwrap_or(a.iso);
        a.rad = rad.unwrap_or(a.rad).min(3);
        a.h = h.or(a.h);
        a.map = map.unwrap_or(a.map);
        if let Some(n) = lp {
            a.set_lp(*n);
        }
        Ok(())
    }

    /// Applies one primitive operation, pushing its inverse and its resolved form (ids filled in, numbers rounded).
    fn apply_one(
        &mut self,
        op: &Op,
        done: &mut Vec<Op>,
        inv: &mut Vec<Inv>,
    ) -> Result<(), OpError> {
        match op {
            Op::AtomAdd { id, el, x, y, map } => {
                self.add_atom(*id, el, (*x, *y), *map, done, inv)?
            }
            Op::BondAdd { id, a, b, o, s } => self.add_bond(*id, *a, *b, (*o, *s), done, inv)?,
            Op::AtomSet { .. } => {
                self.set_atom(op, inv)?;
                done.push(op.clone());
            }
            Op::AtomData { id, data } => {
                let Some(i) = self.atom_index(*id) else {
                    return err("error.draw2.noAtom", *id);
                };
                if !crate::doc::data_valid(data) {
                    return err("error.draw2.data", *id);
                }
                inv.push(Inv::SetAtom(self.atoms[i].clone()));
                self.atoms[i].set_data(data);
                done.push(op.clone());
            }
            Op::AtomAnn { id, ann } => {
                let Some(i) = self.atom_index(*id) else {
                    return err("error.draw2.noAtom", *id);
                };
                let Some(text) = crate::ann::canon(ann) else {
                    return err("error.draw2.ann", *id);
                };
                inv.push(Inv::SetAtom(self.atoms[i].clone()));
                self.atoms[i].set_ann(&text);
                done.push(Op::AtomAnn { id: *id, ann: text });
            }
            Op::AtomTitle { id, title } => {
                let Some(i) = self.atom_index(*id) else {
                    return err("error.draw2.noAtom", *id);
                };
                if !crate::doc::title_valid(title) {
                    return err("error.draw2.title", *id);
                }
                inv.push(Inv::SetAtom(self.atoms[i].clone()));
                self.atoms[i].set_title(title);
                done.push(op.clone());
            }
            Op::StereoGroup { atoms, g } => {
                // `none` takes the atoms out of any group; a group is checked on the final record at the end of the patch
                // (`settle_groups`): its number is literal until then
                let clear = g == "none";
                if atoms.is_empty() || !(clear || (!g.is_empty() && crate::doc::stg_valid(g))) {
                    return err(
                        "error.draw2.stereoGroup",
                        atoms.first().copied().unwrap_or(0),
                    );
                }
                let mut index = Vec::with_capacity(atoms.len());
                for id in atoms {
                    let Some(i) = self.atom_index(*id) else {
                        return err("error.draw2.noAtom", *id);
                    };
                    index.push(i);
                }
                for i in index {
                    inv.push(Inv::SetAtom(self.atoms[i].clone()));
                    self.atoms[i].set_stg(if clear { "" } else { g });
                }
                done.push(op.clone());
            }
            Op::AtomCap { id, lines } => {
                let Some(i) = self.atom_index(*id) else {
                    return err("error.draw2.noAtom", *id);
                };
                let Some(lines) = crate::props::canon(lines) else {
                    return err("error.draw2.lines", *id);
                };
                inv.push(Inv::SetAtom(self.atoms[i].clone()));
                crate::props::put(&mut self.atoms[i].more, &lines);
                done.push(Op::AtomCap { id: *id, lines });
            }
            Op::DocLabels { mode, adduct } => {
                let Some((mode, adduct)) = crate::doc::labels_canon(mode, adduct) else {
                    return err("error.draw2.labels", 0);
                };
                inv.push(Inv::SetMore(self.more.clone()));
                self.set_labels(&mode, &adduct);
                done.push(Op::DocLabels { mode, adduct });
            }
            Op::Colour {
                atoms,
                bonds,
                objects,
                col,
            } => {
                let Some(col) = crate::ink::canon(col) else {
                    return err("error.draw2.colour", 0);
                };
                let index = (atoms.len() > 16).then(|| self.atom_positions());
                for id in atoms {
                    let Some(i) = Self::position(self, &index, *id) else {
                        return err("error.draw2.noAtom", *id);
                    };
                    inv.push(Inv::SetAtom(self.atoms[i].clone()));
                    crate::ink::put(&mut self.atoms[i].more, &col);
                }
                // a long list of bonds: one index of the pool, not one search per bond
                let by_id: Option<HashMap<u32, usize>> = (bonds.len() > 16).then(|| {
                    (self.bonds.iter().enumerate())
                        .map(|(i, b)| (b.id, i))
                        .collect()
                });
                for id in bonds {
                    let at = match &by_id {
                        Some(m) => m.get(id).copied(),
                        None => self.bond_index(*id),
                    };
                    let Some(i) = at else {
                        return err("error.draw2.noBond", *id);
                    };
                    inv.push(Inv::SetBond(self.bonds[i].clone()));
                    crate::ink::put(&mut self.bonds[i].more, &col);
                }
                for id in objects {
                    let Some(i) = self.objects.iter().position(|o| o.id == *id) else {
                        return err("error.draw2.noObject", *id);
                    };
                    inv.push(Inv::SetObj(self.objects[i].clone()));
                    crate::ink::put(&mut self.objects[i].more, &col);
                }
                done.push(Op::Colour {
                    atoms: atoms.clone(),
                    bonds: bonds.clone(),
                    objects: objects.clone(),
                    col,
                });
            }
            Op::BondSet {
                id,
                o,
                s,
                pos,
                k,
                rev,
            } => {
                let Some(i) = self.bond_index(*id) else {
                    return err("error.draw2.noBond", *id);
                };
                let now = &self.bonds[i];
                let order = o.unwrap_or(now.o);
                // a new order other than single drops the wedge mark; on a double bond the mark 3 is "either" (its E/Z is
                // unknown), kept as the field `ez`, and 0 takes it away; a new order other than double drops it
                let either = order == 2
                    && match s {
                        Some(3) => true,
                        Some(_) => false,
                        None => now.either(),
                    };
                let mark = match s {
                    Some(3) if order == 2 => 0,
                    _ => s.unwrap_or(if order == 1 { now.s } else { 0 }),
                };
                // a new order other than double drops the side; a new mark drops the display kind
                let side = match pos {
                    Some(v) => match crate::bonddisp::pos_canon(v) {
                        Some(v) => v,
                        None => return err("error.draw2.bond", *id),
                    },
                    None if order == 2 => now.pos(),
                    None => String::new(),
                };
                // (a dative or hydrogen bond is a single bond: another order takes the kind away, as a mark does)
                let kind = match k {
                    Some(v) => match crate::bonddisp::k_canon(v) {
                        Some(v) => v,
                        None => return err("error.draw2.bond", *id),
                    },
                    None if mark == 0
                        && (order == 1 || !crate::bonddisp::single_only(&now.kind())) =>
                    {
                        now.kind()
                    }
                    None => String::new(),
                };
                let fits = (1..=3).contains(&order)
                    && (order == 1 || !crate::bonddisp::single_only(&kind))
                    && wedge_fits(order, mark)
                    && (side.is_empty() || order == 2)
                    && (kind.is_empty() || mark == 0);
                if !fits {
                    return err("error.draw2.bond", *id);
                }
                inv.push(Inv::SetBond(now.clone()));
                let b = &mut self.bonds[i];
                (b.o, b.s) = (order, mark);
                crate::bonddisp::pos_put(&mut b.more, &side);
                crate::bonddisp::k_put(&mut b.more, &kind);
                crate::bonddisp::ez_put(&mut b.more, either);
                if *rev {
                    (b.a, b.b) = (b.b, b.a);
                }
                done.push(op.clone());
            }
            Op::Rotate { atoms, deg, x, y } => {
                let (deg, x, y) = (round4(*deg), round4(*x), round4(*y));
                let t = deg * std::f64::consts::PI / 180.0;
                let (c, s) = (m::cos(t), m::sin(t));
                // the pool does not change while atoms move: one index for the whole list
                let index = (atoms.len() > 16).then(|| self.atom_positions());
                for id in atoms {
                    let Some(i) = Self::position(self, &index, *id) else {
                        return err("error.draw2.noAtom", *id);
                    };
                    inv.push(Inv::SetAtom(self.atoms[i].clone()));
                    let a = &mut self.atoms[i];
                    let (dx, dy) = (a.x - x, a.y - y);
                    a.x = round4(x + dx * c - dy * s);
                    a.y = round4(y + dx * s + dy * c);
                }
                done.push(Op::Rotate {
                    atoms: atoms.clone(),
                    deg,
                    x,
                    y,
                });
            }
            Op::Flip { atoms, axis, at } => {
                let at = round4(*at);
                let index = (atoms.len() > 16).then(|| self.atom_positions());
                for id in atoms {
                    let Some(i) = Self::position(self, &index, *id) else {
                        return err("error.draw2.noAtom", *id);
                    };
                    inv.push(Inv::SetAtom(self.atoms[i].clone()));
                    let a = &mut self.atoms[i];
                    match axis {
                        Axis::H => a.x = round4(2.0 * at - a.x),
                        Axis::V => a.y = round4(2.0 * at - a.y),
                    }
                }
                done.push(Op::Flip {
                    atoms: atoms.clone(),
                    axis: *axis,
                    at,
                });
            }
            Op::ObjAdd { .. } | Op::ObjSet { .. } => self.object_op(op, done, inv)?,
            Op::Move {
                atoms,
                objects,
                dx,
                dy,
            } => {
                let (dx, dy) = (round4(*dx), round4(*dy));
                let positions: Option<HashMap<u32, usize>> = (objects.len() > 16).then(|| {
                    (self.objects.iter().enumerate())
                        .map(|(i, o)| (o.id, i))
                        .collect()
                });
                for id in objects {
                    let found = match &positions {
                        Some(m) => m.get(id).copied(),
                        None => self.objects.iter().position(|o| o.id == *id),
                    };
                    let Some(i) = found else {
                        return err("error.draw2.noObject", *id);
                    };
                    inv.push(Inv::SetObj(self.objects[i].clone()));
                    let o = &mut self.objects[i];
                    // an anchored end of a curve goes with its anchor, not with the object
                    if o.t != ObjKind::Curve || o.from == 0 {
                        (o.x, o.y) = (round4(o.x + dx), round4(o.y + dy));
                    }
                    if o.t == ObjKind::Arrow || (o.t == ObjKind::Curve && o.to == 0) {
                        (o.x2, o.y2) = (round4(o.x2 + dx), round4(o.y2 + dy));
                    }
                }
                let index = (atoms.len() > 16).then(|| self.atom_positions());
                for id in atoms {
                    let Some(i) = Self::position(self, &index, *id) else {
                        return err("error.draw2.noAtom", *id);
                    };
                    inv.push(Inv::SetAtom(self.atoms[i].clone()));
                    self.atoms[i].x = round4(self.atoms[i].x + dx);
                    self.atoms[i].y = round4(self.atoms[i].y + dy);
                }
                done.push(Op::Move {
                    atoms: atoms.clone(),
                    objects: objects.clone(),
                    dx,
                    dy,
                });
            }
            Op::AtomsXy { atoms, xy } => {
                // one place per atom, no atom twice: a list that says two places for one atom has no single meaning
                let mut seen = std::collections::HashSet::with_capacity(atoms.len());
                if atoms.is_empty() || atoms.len() != xy.len() {
                    return err("error.draw2.atomsXy", 0);
                }
                if let Some(twice) = atoms.iter().find(|id| !seen.insert(**id)) {
                    return err("error.draw2.atomsXy", *twice);
                }
                let index = (atoms.len() > 16).then(|| self.atom_positions());
                let mut placed = Vec::with_capacity(xy.len());
                for (id, (x, y)) in atoms.iter().zip(xy) {
                    let Some(i) = Self::position(self, &index, *id) else {
                        return err("error.draw2.noAtom", *id);
                    };
                    inv.push(Inv::SetAtom(self.atoms[i].clone()));
                    let at = (round4(*x), round4(*y));
                    (self.atoms[i].x, self.atoms[i].y) = at;
                    placed.push(at);
                }
                done.push(Op::AtomsXy {
                    atoms: atoms.clone(),
                    xy: placed,
                });
            }
            Op::Remove {
                atoms,
                bonds,
                objects,
            } => {
                let have: HashSet<u32> = self.objects.iter().map(|o| o.id).collect();
                if let Some(&id) = objects.iter().find(|id| !have.contains(id)) {
                    return err("error.draw2.noObject", id);
                }
                self.remove(atoms, bonds, done, inv)?;
                let gone: HashSet<u32> = objects.iter().copied().collect();
                for i in (0..self.objects.len()).rev() {
                    if gone.contains(&self.objects[i].id) {
                        inv.push(Inv::PutObj(i, self.objects.remove(i)));
                    }
                }
                if let Some(Op::Remove { objects: o, .. }) = done.last_mut() {
                    *o = objects.clone();
                }
            }
            Op::Ring { .. } => {
                for p in build::ring(self, op)? {
                    self.apply_one(&p, done, inv)?;
                }
            }
            Op::Chain { .. } => {
                for p in build::chain(self, op)? {
                    self.apply_one(&p, done, inv)?;
                }
            }
            Op::Sprout { .. } => {
                for p in build::sprout(self, op)? {
                    self.apply_one(&p, done, inv)?;
                }
            }
            Op::Each {
                ids,
                pairs,
                single,
                set,
            } => {
                // one target `id` or a list, never both; a list names at least one target and at most `MAX_TARGETS`
                let n = ids.len() + pairs.len();
                if single.is_some() || n == 0 || n > MAX_TARGETS {
                    return err("error.draw2.targets", single.unwrap_or(0));
                }
                let mut targets = ids.clone();
                for &(a, b) in pairs {
                    match self.bond_between(a, b) {
                        Some(bond) => targets.push(bond.id),
                        None => return err("error.draw2.noBond", a),
                    }
                }
                for id in targets {
                    let mut one = (**set).clone();
                    match &mut one {
                        Op::AtomSet { id: i, .. } | Op::BondSet { id: i, .. } => *i = id,
                        _ => return err("error.draw2.targets", id),
                    }
                    self.apply_one(&one, done, inv)?;
                }
            }
        }
        Ok(())
    }

    /// Adds an object or sets its text or end point; an object that would not be valid (`Obj::valid`) is refused.
    fn object_op(
        &mut self,
        op: &Op,
        done: &mut Vec<Op>,
        inv: &mut Vec<Inv>,
    ) -> Result<(), OpError> {
        match op {
            Op::ObjAdd {
                id,
                t,
                x,
                y,
                x2,
                y2,
                text,
                runs,
                from,
                to,
                cv,
            } => {
                let runs = crate::runs::canon(runs.clone());
                let mut o = Obj {
                    id: id.unwrap_or(self.next),
                    t: *t,
                    x: round4(*x),
                    y: round4(*y),
                    x2: round4(*x2),
                    y2: round4(*y2),
                    text: if runs.is_empty() {
                        text.clone()
                    } else {
                        crate::runs::plain(&runs)
                    },
                    runs,
                    from: *from,
                    to: *to,
                    more: Vec::new(),
                };
                if let Err(key) = crate::runs::check(&o.runs) {
                    return err(key, o.id);
                }
                if o.t == ObjKind::Curve {
                    o.set_curve(cv);
                    self.curve_anchor(&mut o)?;
                } else if *cv != Curve::default() {
                    return err("error.draw2.object", o.id);
                }
                if !o.valid() {
                    return err("error.draw2.object", o.id);
                }
                o.id = self.take_id(*id, inv)?;
                inv.push(Inv::DropObj(o.id));
                done.push(Op::ObjAdd {
                    id: Some(o.id),
                    t: o.t,
                    x: o.x,
                    y: o.y,
                    x2: o.x2,
                    y2: o.y2,
                    text: if o.runs.is_empty() {
                        o.text.clone()
                    } else {
                        String::new()
                    },
                    runs: o.runs.clone(),
                    from: o.from,
                    to: o.to,
                    cv: o.curve(),
                });
                self.objects.push(o);
            }
            Op::ObjSet {
                id,
                text,
                runs,
                x2,
                y2,
                from,
                to,
                cv,
                pt,
            } => {
                let Some(i) = self.objects.iter().position(|o| o.id == *id) else {
                    return err("error.draw2.noObject", *id);
                };
                let mut o = self.objects[i].clone();
                let runs = runs.clone().map(crate::runs::canon);
                if runs.is_some() && text.is_some() {
                    return err("error.draw2.object", *id);
                }
                if let Some(r) = &runs {
                    if let Err(key) = crate::runs::check(r) {
                        return err(key, *id);
                    }
                    o.text = crate::runs::plain(r);
                    o.runs = r.clone();
                } else if let Some(t) = text {
                    // a plain text takes the formatting away
                    o.text = t.clone();
                    o.runs = Vec::new();
                }
                let old = self.objects[i].clone();
                if o.t != ObjKind::Curve && (!cv.is_empty() || pt.iter().any(Option::is_some)) {
                    return err("error.draw2.object", *id);
                }
                // an end of a curve freed in place keeps where it stands
                if o.t == ObjKind::Curve {
                    let (p, q) = crate::curve::ends(self, &old, &|_| (0.0, 0.0), (0.0, 0.0));
                    if *from == Some(0) && old.from != 0 {
                        (o.x, o.y) = (round4(p.0), round4(p.1));
                    }
                    if *to == Some(0) && old.to != 0 {
                        (o.x2, o.y2) = (round4(q.0), round4(q.1));
                    }
                }
                o.x = pt[0].map_or(o.x, round4);
                o.y = pt[1].map_or(o.y, round4);
                o.x2 = x2.map_or(o.x2, round4);
                o.y2 = y2.map_or(o.y2, round4);
                o.from = from.unwrap_or(o.from);
                o.to = to.unwrap_or(o.to);
                if o.t == ObjKind::Curve {
                    let mut c = o.curve().apply(cv);
                    if *from == Some(0) {
                        c.fl = cv.fl.unwrap_or(false);
                    }
                    if *to == Some(0) {
                        c.tl = cv.tl.unwrap_or(false);
                    }
                    o.set_curve(&c);
                    self.curve_anchor(&mut o)?;
                }
                if !o.valid() {
                    return err("error.draw2.object", *id);
                }
                inv.push(Inv::SetObj(std::mem::replace(&mut self.objects[i], o)));
                done.push(Op::ObjSet {
                    id: *id,
                    text: text.clone(),
                    runs,
                    x2: x2.map(round4),
                    y2: y2.map(round4),
                    from: *from,
                    to: *to,
                    cv: CurveSet {
                        bend: cv.bend.map(round4),
                        ..*cv
                    },
                    pt: pt.map(|v| v.map(round4)),
                });
            }
            _ => {}
        }
        Ok(())
    }

    /// Checks the anchors of a curve (they exist, the two ends differ) and keeps the stored point of an anchored end at 0, 0 (what is
    /// drawn comes from the anchor). A lone-pair end on an atom with no pair is drawn at the atom: the pairs of an atom are said by
    /// `atom.set lp`, and a diff may say the curve first.
    fn curve_anchor(&self, o: &mut Obj) -> Result<(), OpError> {
        let c = o.curve();
        if !c.valid() {
            return err("error.draw2.object", o.id);
        }
        let flat = o.from == 0 && o.to == 0 && (o.x2 - o.x).abs() + (o.y2 - o.y).abs() <= 1e-3;
        if flat {
            return err("error.draw2.object", o.id);
        }
        let same = o.from != 0 && o.from == o.to && c.fl == c.tl;
        if !crate::curve::anchor_ok(self, o.from, c.fl)
            || !crate::curve::anchor_ok(self, o.to, c.tl)
            || same
        {
            return err("error.draw2.anchor", o.id);
        }
        if o.from != 0 {
            (o.x, o.y) = (0.0, 0.0);
        }
        if o.to != 0 {
            (o.x2, o.y2) = (0.0, 0.0);
        }
        Ok(())
    }

    /// Removes atoms (with every bond on them) and bonds; positions in the pools are recorded so that undo puts each one back in place.
    fn remove(
        &mut self,
        atoms: &[u32],
        bonds: &[u32],
        done: &mut Vec<Op>,
        inv: &mut Vec<Inv>,
    ) -> Result<(), OpError> {
        // sets, so that a long list costs its length and not its length times the pool
        let have: HashSet<u32> = self.atoms.iter().map(|a| a.id).collect();
        if let Some(&id) = atoms.iter().find(|id| !have.contains(id)) {
            return err("error.draw2.noAtom", id);
        }
        let have: HashSet<u32> = self.bonds.iter().map(|b| b.id).collect();
        if let Some(&id) = bonds.iter().find(|id| !have.contains(id)) {
            return err("error.draw2.noBond", id);
        }
        let (gone_atoms, gone_bonds): (HashSet<u32>, HashSet<u32>) = (
            atoms.iter().copied().collect(),
            bonds.iter().copied().collect(),
        );
        // a curve whose anchor goes keeps its end where it stood (the object as it was is the undo)
        for (i, o) in crate::curve::detach(self, &gone_atoms, &gone_bonds) {
            inv.push(Inv::SetObj(std::mem::replace(&mut self.objects[i], o)));
        }
        for i in (0..self.bonds.len()).rev() {
            let b = &self.bonds[i];
            if gone_bonds.contains(&b.id) || gone_atoms.contains(&b.a) || gone_atoms.contains(&b.b)
            {
                inv.push(Inv::PutBond(i, self.bonds.remove(i)));
            }
        }
        for i in (0..self.atoms.len()).rev() {
            if gone_atoms.contains(&self.atoms[i].id) {
                inv.push(Inv::PutAtom(i, self.atoms.remove(i)));
            }
        }
        done.push(Op::Remove {
            atoms: atoms.to_vec(),
            bonds: bonds.to_vec(),
            objects: Vec::new(),
        });
        Ok(())
    }

    /// Applies a group of operations as one step: all or nothing. Returns the resolved primitive operations and the inverse.
    pub(crate) fn apply(&mut self, ops: &[Op]) -> Result<(Vec<Op>, Vec<Inv>), OpError> {
        let (mut done, mut inv) = (Vec::new(), Vec::new());
        for op in ops {
            if let Err(e) = self.apply_one(op, &mut done, &mut inv) {
                self.revert(inv);
                return Err(e);
            }
        }
        // a step that would put anything out of the range of coordinates is refused whole
        if !self.coords_ok() {
            self.revert(inv);
            return err("error.draw2.coordinate", 0);
        }
        if let Err(e) = self.settle_groups(ops, &mut inv) {
            self.revert(inv);
            return Err(e);
        }
        Ok((done, inv))
    }

    /// The enhanced-stereo groups at the end of a patch, on the final record (the rules of `stereo.group` in `draw_edit/1`, shared
    /// with mzLab): a group a `stereo.group` of this patch put on an atom that is no defined tetrahedral centre fails the patch
    /// (`error.draw2.stereoGroup` with the atom); an atom that had its group before and is no centre any more (a bond changed) leaves
    /// it; then the groups of each kind are numbered 1, 2, ... in the order of their numbers (`and1` + `and3` becomes `and1` +
    /// `and2`). Every change is in the inverse. Nothing to do when no atom has a group.
    fn settle_groups(&mut self, ops: &[Op], inv: &mut Vec<Inv>) -> Result<(), OpError> {
        if !self.atoms.iter().any(Atom::has_stg) {
            return Ok(());
        }
        let set: std::collections::HashSet<u32> = (ops.iter())
            .filter_map(|o| match o {
                Op::StereoGroup { atoms, g } if g != "none" => Some(atoms.iter().copied()),
                _ => None,
            })
            .flatten()
            .collect();
        // only the pieces this patch touched can have changed their centres: those are read again, so that an edit of one structure
        // of a drawing of many stays as quick as without groups; an atom of another piece keeps its group, judged by the patch that
        // set it or changed its piece last
        let region = self.touched_pieces(&set, inv);
        let inside = |id: u32| region.as_ref().is_none_or(|r| r.contains(&id));
        let centres = match &region {
            // no group left in the pieces touched: no centre to read (the numbers are still compacted, a group may have gone)
            _ if !self.atoms.iter().any(|a| a.has_stg() && inside(a.id)) => Default::default(),
            None => self.stereocentres(),
            Some(r) => Document {
                format: self.format.clone(),
                next: self.next,
                atoms: (self.atoms.iter())
                    .filter(|a| r.contains(&a.id))
                    .cloned()
                    .collect(),
                bonds: (self.bonds.iter())
                    .filter(|b| r.contains(&b.a) && r.contains(&b.b))
                    .cloned()
                    .collect(),
                objects: Vec::new(),
                more: self.more.clone(),
            }
            .stereocentres(),
        };
        for i in 0..self.atoms.len() {
            let a = &self.atoms[i];
            if !a.has_stg() || !inside(a.id) || centres.contains(&a.id) {
                continue;
            }
            if set.contains(&a.id) {
                return err("error.draw2.stereoGroup", a.id);
            }
            inv.push(Inv::SetAtom(a.clone()));
            self.atoms[i].set_stg("");
        }
        for old in self.compact_groups() {
            inv.push(Inv::SetAtom(old));
        }
        Ok(())
    }

    /// The atoms of the pieces that hold an atom or a bond this patch changed (its inverse says which) or an atom it set a group on;
    /// `None` (all of them) when it changed the fields of the document itself.
    fn touched_pieces(
        &self,
        set: &std::collections::HashSet<u32>,
        inv: &[Inv],
    ) -> Option<std::collections::HashSet<u32>> {
        let mut seeds: std::collections::HashSet<u32> = set.clone();
        for i in inv {
            match i {
                Inv::DropAtom(id) => {
                    seeds.insert(*id);
                }
                Inv::PutAtom(_, a) | Inv::SetAtom(a) => {
                    seeds.insert(a.id);
                }
                Inv::DropBond(id) => {
                    if let Some(b) = self.bond(*id) {
                        seeds.extend([b.a, b.b]);
                    }
                }
                Inv::PutBond(_, b) | Inv::SetBond(b) => {
                    seeds.extend([b.a, b.b]);
                    if let Some(now) = self.bond(b.id) {
                        seeds.extend([now.a, now.b]);
                    }
                }
                Inv::SetMore(_) => return None,
                Inv::DropObj(_) | Inv::PutObj(..) | Inv::SetObj(_) | Inv::Next(_) => {}
            }
        }
        // the pieces by union-find over the atoms' places (no map of the whole drawing: an edit stays linear and light)
        let at = |id: u32| self.atoms.iter().position(|a| a.id == id);
        let mut place = vec![usize::MAX; self.next as usize + 1];
        for (i, a) in self.atoms.iter().enumerate() {
            if let Some(p) = place.get_mut(a.id as usize) {
                *p = i;
            }
        }
        let index = |id: u32| match place.get(id as usize) {
            Some(&i) if i != usize::MAX => Some(i),
            _ => at(id),
        };
        let mut up: Vec<usize> = (0..self.atoms.len()).collect();
        fn root(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        for b in &self.bonds {
            if let (Some(x), Some(y)) = (index(b.a), index(b.b)) {
                let (x, y) = (root(&mut up, x), root(&mut up, y));
                up[x] = y;
            }
        }
        let roots: std::collections::HashSet<usize> = (seeds.iter())
            .filter_map(|&id| index(id))
            .map(|i| root(&mut up, i))
            .collect();
        Some(
            (0..self.atoms.len())
                .filter(|&i| roots.contains(&root(&mut up, i)))
                .map(|i| self.atoms[i].id)
                .collect(),
        )
    }

    /// Numbers the groups of each kind (`and`, `or`) 1, 2, ... in their order, so that no number is left out; gives the atoms as
    /// they were before for each atom it renumbered. The end of a patch and the read of a file both call it.
    pub(crate) fn compact_groups(&mut self) -> Vec<Atom> {
        let mut used: [std::collections::BTreeSet<u32>; 2] = Default::default();
        let kind = |g: &str| -> Option<(usize, u32)> {
            if let Some(n) = g.strip_prefix("and").and_then(|n| n.parse().ok()) {
                Some((0, n))
            } else {
                g.strip_prefix("or")
                    .and_then(|n| n.parse().ok())
                    .map(|n| (1, n))
            }
        };
        // one read of each group: (place, kind, number)
        let found: Vec<(usize, usize, u32)> = (self.atoms.iter().enumerate())
            .filter(|(_, a)| a.has_stg())
            .filter_map(|(i, a)| kind(&a.stg()).map(|(k, n)| (i, k, n)))
            .collect();
        for &(_, k, n) in &found {
            used[k].insert(n);
        }
        let mut old = Vec::new();
        // already 1, 2, ... in each kind: nothing to renumber
        if used
            .iter()
            .all(|u| u.iter().enumerate().all(|(r, &n)| n == r as u32 + 1))
        {
            return old;
        }
        for (i, k, n) in found {
            let r = used[k]
                .iter()
                .position(|&m| m == n)
                .map_or(n, |r| r as u32 + 1);
            if r == n {
                continue;
            }
            old.push(self.atoms[i].clone());
            self.atoms[i].set_stg(&format!("{}{r}", ["and", "or"][k]));
        }
        old
    }
}

struct Step {
    ops: Vec<Op>,
    inv: Vec<Inv>,
    /// What the step says about itself in the history list: (i18n key, what); `None` until the editor names it.
    label: Option<Label>,
}

/// The words of one step in the history list: the i18n key and its parameter.
pub type Label = (&'static str, String);

/// A document with its history. `run` is one undo step.
pub struct Session {
    pub doc: Document,
    undo: Vec<Step>,
    redo: Vec<(Vec<Op>, Option<Label>)>,
    /// Counts every change of the history (a step, an undo, a redo): lets a caller know that nothing happened in between.
    generation: u64,
    /// Steps below this count were offered a name already (`name_new_steps`): the naming only looks at the steps above it.
    settled: usize,
    /// The saved point: how many steps were applied when the document was last saved, exported, opened or made new, or `None` when
    /// that state can no longer be reached (a new step was made from an earlier one, or the last step grew in place). The document
    /// is clean exactly when the applied steps are that many, so undoing back to the saved point makes it clean again.
    saved: Option<usize>,
}

impl Default for Session {
    fn default() -> Self {
        Session::new(Document::default())
    }
}

impl Session {
    /// A session whose document is clean: it is the saved point.
    pub fn new(doc: Document) -> Self {
        Session {
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            generation: 0,
            settled: 0,
            saved: Some(0),
        }
    }

    /// Whether the document differs from the saved point (see `saved`). Exact: it counts steps, not bytes.
    pub fn dirty(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    /// The document as it is now is the saved point (saved, exported, opened, made new).
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.undo.len());
    }

    /// Applies the operations as one step and forgets the redo stack. An empty group is not a step.
    pub fn run(&mut self, ops: &[Op]) -> Result<(), OpError> {
        let (done, inv) = self.doc.apply(ops)?;
        if !done.is_empty() {
            // a saved point among the steps this one forgets (the redo stack) can never be reached again
            if self.saved.is_some_and(|s| s > self.undo.len()) {
                self.saved = None;
            }
            self.undo.push(Step {
                ops: done,
                inv,
                label: None,
            });
            self.redo.clear();
            self.generation += 1;
        }
        Ok(())
    }

    /// Like `run`, but the operations join the last undo step (one undo reverts both) when there is one; the log keeps every
    /// operation. Used to coalesce repeated nudges the way one drag is one step.
    pub fn run_into_last(&mut self, ops: &[Op]) -> Result<(), OpError> {
        let (done, inv) = self.doc.apply(ops)?;
        if done.is_empty() {
            return Ok(());
        }
        // the last step changes under the saved point, or the redo stack the point lived in is forgotten
        if self.saved.is_some_and(|s| s >= self.undo.len().max(1)) {
            self.saved = None;
        }
        match self.undo.last_mut() {
            Some(last) => {
                last.ops.extend(done);
                last.inv.extend(inv);
            }
            None => self.undo.push(Step {
                ops: done,
                inv,
                label: None,
            }),
        }
        self.redo.clear();
        self.generation += 1;
        Ok(())
    }

    /// The count of changes of the history so far.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Number of steps that can be undone.
    pub fn steps(&self) -> usize {
        self.undo.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else {
            return false;
        };
        self.doc.revert(s.inv);
        self.redo.push((s.ops, s.label));
        self.settled = self.settled.min(self.undo.len());
        self.generation += 1;
        true
    }

    /// Redoes the next step. False, and nothing changes (the step stays waiting), when there is none or when its operations no longer
    /// apply: they are the resolved operations of a step that applied to this very document, so that cannot happen unless `doc` was
    /// changed directly after the undo.
    pub fn redo(&mut self) -> bool {
        let Some((ops, label)) = self.redo.pop() else {
            return false;
        };
        match self.doc.apply(&ops) {
            Ok((done, inv)) => {
                self.undo.push(Step {
                    ops: done,
                    inv,
                    label,
                });
                self.settled = self.undo.len();
                self.generation += 1;
                true
            }
            Err(_) => {
                self.redo.push((ops, label));
                false
            }
        }
    }

    /// Number of steps that can be redone.
    pub fn redo_steps(&self) -> usize {
        self.redo.len()
    }

    /// Names the steps no one has named yet (the tail of the undo stack): with one such step, `one`; with more, `many`.
    pub fn name_new_steps(&mut self, one: Label, many: &'static str) {
        let from = self.settled.min(self.undo.len());
        let tail = self.undo.len() - from;
        for s in &mut self.undo[from..] {
            if s.label.is_none() {
                s.label = Some(if tail == 1 {
                    one.clone()
                } else {
                    (many, String::new())
                });
            }
        }
        self.settled = self.undo.len();
    }

    /// The steps of the history in order of time, oldest first: the label of each and whether it is done (not undone).
    /// Step `i` of the list is number `i + 1`; the redo stack is read from its far end, which is the next step to redo.
    pub fn history(&self) -> Vec<(Label, bool)> {
        let name = |l: &Option<Label>| l.clone().unwrap_or(("", String::new()));
        let done = self.undo.iter().map(|s| (name(&s.label), true));
        let undone = self.redo.iter().rev().map(|(_, l)| (name(l), false));
        done.chain(undone).collect()
    }

    /// Undoes or redoes until exactly `n` steps are applied (0 is the start); false, and nothing changes, when there are fewer steps.
    pub fn jump(&mut self, n: usize) -> bool {
        if n > self.undo.len() + self.redo.len() {
            return false;
        }
        while self.undo.len() > n {
            self.undo();
        }
        while self.undo.len() < n {
            if !self.redo() {
                break;
            }
        }
        self.undo.len() == n
    }

    /// The command log: every operation still applied, in order, as primitive operations with their ids.
    pub fn log(&self) -> Vec<Op> {
        self.undo
            .iter()
            .flat_map(|s| s.ops.iter().cloned())
            .collect()
    }

    pub fn log_json(&self) -> String {
        log_text(&self.log())
    }

    /// Replays a JSON command log, one step per operation; stops at the first refused operation.
    pub fn replay(&mut self, log_json: &str) -> Result<(), OpError> {
        let ops: Vec<Op> = serde_json::from_str(log_json).map_err(|_| OpError {
            key: "error.draw2.log",
            id: 0,
        })?;
        for op in &ops {
            self.run(std::slice::from_ref(op))?;
        }
        Ok(())
    }
}
