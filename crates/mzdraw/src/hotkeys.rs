//! Hover keys: with the pointer over an atom or a bond (or the keyboard focus on an atom, or on the bond just walked), a key acts on
//! that object without selecting it first. The one table `TABLE` says which key does what; `Editor::key` reads it before the tool
//! keys. Every command is made of operations of the log (`bond.set`, `atom.set`, `chain`, `ring`, `sprout`), so a session with hover keys
//! replays natively to the same bytes and each key is one undo step. With the pointer over nothing and no focus the keys pick
//! their tools as ever, and so they do with a drawing tool active: the keys that already picked a tool act on the object only with
//! the select tool or the plain single-bond tool, which is the tool the page starts with (the Alt keys and the rings work with any
//! tool).

use crate::build;
use crate::editor::{Editor, Tool, FOCUS, REPAINT};
use crate::ops::Op;
use std::f64::consts::PI;

/// What a hover key acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The atom under the pointer, else the atom with the keyboard focus.
    Atom,
    /// The bond under the pointer, else the bond just walked with the keyboard.
    Bond,
}

/// What a hover key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// The bond takes this order (`bond.set o`).
    Order(u8),
    /// The bond takes this wedge mark (1 solid, 2 hashed, 3 wavy: `bond.set s`, with order 1); the same key again turns it around
    /// (`bond.set rev`).
    Wedge(u8),
    /// The atom takes this abbreviation (`atom.set lab`, a name of `label::ABBREVIATIONS`).
    Group(&'static str),
    /// A zigzag chain of this many bonds sprouts from the atom (`chain`, at the sprout angle).
    Chain(u8),
    /// A ring of this many atoms that shares the atom as one corner, a spiro or pendant ring (`ring`).
    Ring(u8),
    /// A ring of this many atoms fused on the bond (`ring` with `bond`), with alternating double bonds when the flag is set
    /// (benzene): the bond is one side of the new ring.
    Fuse(u8, bool),
    /// A ring of six atoms that shares the atom as one corner (`ring` with `atom`), with alternating double bonds when the flag
    /// is set (benzene). The key R; the rings of other sizes on an atom are `Ring` (Shift+digit).
    Six(bool),
    /// A new atom of this element sprouts from the atom on a bond of this order (`sprout`, at the sprout angle): a substituent in
    /// one key.
    Sprout(&'static str, u8),
    /// The charge of the atom goes up or down by one (`atom.set chg`). Not a row of the table: the keys `+` and `-` do it on
    /// the focused atom, else on the atom under the pointer (`Editor::focus_key`); a command so that the repeat key can do it again.
    Charge(i8),
    /// The atom takes this element (`atom.set el`). Not a row of the table: the letters of the elements set it
    /// (`Editor::element_key`); it is a command so that the repeat key can do it again.
    Element(&'static str),
}

/// What a hover key would do to its object.
enum Check {
    Go,
    Nothing,
    Refuse(&'static str),
}

/// One row of the table: the key (lower case, as `Editor::key` reads it), whether Shift or Alt is held, the command.
#[derive(Clone, Copy, Debug)]
pub struct Hot {
    pub target: Target,
    pub key: &'static str,
    pub shift: bool,
    pub alt: bool,
    /// Whether the focused atom counts when the pointer is over no atom. Not for a plain letter that picks a tool with the focus
    /// (`E` is the erase tool with an atom in focus: a tested meaning): those have an Alt twin that does.
    pub focus: bool,
    pub cmd: Cmd,
}

const fn row(target: Target, key: &'static str, shift: bool, alt: bool, cmd: Cmd) -> Hot {
    Hot {
        target,
        key,
        shift,
        alt,
        focus: !(matches!(cmd, Cmd::Group(_)) && !alt),
        cmd,
    }
}

use Target::{Atom, Bond};

/// The table of hover keys. Keys that stand for an element (C N O S P F H B I, Shift+C, Shift+B, Shift+S) are not here: they keep
/// setting the element. Over nothing, 1 2 3 W Shift+W Y M E Shift+F Shift+O keep picking their tools.
pub const TABLE: &[Hot] = &[
    row(Bond, "1", false, false, Cmd::Order(1)),
    row(Bond, "2", false, false, Cmd::Order(2)),
    row(Bond, "3", false, false, Cmd::Order(3)),
    row(Bond, "w", false, false, Cmd::Wedge(1)),
    row(Bond, "w", true, false, Cmd::Wedge(2)),
    row(Bond, "y", false, false, Cmd::Wedge(3)),
    row(Atom, "m", false, false, Cmd::Group("Me")),
    row(Atom, "e", false, false, Cmd::Group("Et")),
    row(Atom, "f", true, false, Cmd::Group("CF3")),
    row(Atom, "o", true, false, Cmd::Group("OH")),
    row(Atom, "m", false, true, Cmd::Group("Me")),
    row(Atom, "e", false, true, Cmd::Group("Et")),
    row(Atom, "f", true, true, Cmd::Group("CF3")),
    row(Atom, "o", true, true, Cmd::Group("OH")),
    row(Atom, "1", false, true, Cmd::Chain(1)),
    row(Atom, "2", false, true, Cmd::Chain(2)),
    row(Atom, "3", false, true, Cmd::Chain(3)),
    row(Atom, "4", false, true, Cmd::Chain(4)),
    row(Atom, "5", false, true, Cmd::Chain(5)),
    row(Atom, "6", false, true, Cmd::Chain(6)),
    row(Atom, "7", false, true, Cmd::Chain(7)),
    row(Atom, "8", false, true, Cmd::Chain(8)),
    row(Atom, "9", false, true, Cmd::Chain(9)),
    row(Atom, "3", true, false, Cmd::Ring(3)),
    row(Atom, "4", true, false, Cmd::Ring(4)),
    row(Atom, "5", true, false, Cmd::Ring(5)),
    row(Atom, "6", true, false, Cmd::Ring(6)),
    row(Atom, "7", true, false, Cmd::Ring(7)),
    row(Atom, "8", true, false, Cmd::Ring(8)),
    // rings on a bond: the same Shift+digit that adds a ring on an atom fuses one on the bond under the pointer; R is the ring
    // of six and Shift+R benzene, on a bond (fused) or on an atom (a corner)
    row(Bond, "3", true, false, Cmd::Fuse(3, false)),
    row(Bond, "4", true, false, Cmd::Fuse(4, false)),
    row(Bond, "5", true, false, Cmd::Fuse(5, false)),
    row(Bond, "6", true, false, Cmd::Fuse(6, false)),
    row(Bond, "7", true, false, Cmd::Fuse(7, false)),
    row(Bond, "8", true, false, Cmd::Fuse(8, false)),
    row(Bond, "r", false, false, Cmd::Fuse(6, false)),
    row(Bond, "r", true, false, Cmd::Fuse(6, true)),
    row(Atom, "r", false, false, Cmd::Six(false)),
    row(Atom, "r", true, false, Cmd::Six(true)),
    // Alt + the letter of an element: that element as a new substituent (the plain letter sets the element of the atom itself)
    row(Atom, "c", false, true, Cmd::Sprout("C", 1)),
    row(Atom, "n", false, true, Cmd::Sprout("N", 1)),
    row(Atom, "o", false, true, Cmd::Sprout("O", 1)),
    row(Atom, "s", false, true, Cmd::Sprout("S", 1)),
    row(Atom, "p", false, true, Cmd::Sprout("P", 1)),
    row(Atom, "f", false, true, Cmd::Sprout("F", 1)),
    row(Atom, "i", false, true, Cmd::Sprout("I", 1)),
    row(Atom, "b", false, true, Cmd::Sprout("B", 1)),
    row(Atom, "c", true, true, Cmd::Sprout("Cl", 1)),
    row(Atom, "b", true, true, Cmd::Sprout("Br", 1)),
    row(Atom, "s", true, true, Cmd::Sprout("Si", 1)),
    // `=`: a carbonyl oxygen (the key is typed with Shift on some layouts: both rows)
    row(Atom, "=", false, false, Cmd::Sprout("O", 2)),
    row(Atom, "=", true, false, Cmd::Sprout("O", 2)),
];

/// Whether a plain key of the table also picks a tool (or has another meaning) when it does not act on an object: those act on
/// the object only with the select tool or the plain single-bond tool. `=` has no other meaning.
fn contested(key: &str, shift: bool, alt: bool) -> bool {
    !alt && !matches!(key, "=" | "r")
        && !(shift && key.len() == 1 && key.as_bytes()[0].is_ascii_digit())
}

/// The row for a key, if any (`key` lower case).
pub fn find(target: Target, key: &str, shift: bool, alt: bool) -> Option<&'static Hot> {
    TABLE
        .iter()
        .find(|h| h.target == target && h.key == key && h.shift == shift && h.alt == alt)
}

/// The table for the help of the page: a JSON list of `{"target","key","shift","alt","focus","cmd","n"|"label"}` (keys of the page texts
/// are `draw2.hot.<cmd>`; Rust returns the keys and parameters, the page words them).
pub fn help_json() -> String {
    help_json_with(&crate::shortcuts::Shortcuts::default())
}

/// `help_json` with the keys as the settings leave them: each row also says `"keys"`, the chords that reach its command now
/// (`["Alt+O"]` without a map; the moved chords with one; empty when the command has no key), and, only for a row whose command the
/// map changed, `"moved"`: the text the page draws in place of the default key.
pub fn help_json_with(shortcuts: &crate::shortcuts::Shortcuts) -> String {
    let rows: Vec<String> = TABLE
        .iter()
        .map(|h| {
            let t = if h.target == Atom { "atom" } else { "bond" };
            let (cmd, param) = match h.cmd {
                Cmd::Order(n) => ("order", format!("\"n\":{n}")),
                Cmd::Wedge(n) => ("wedge", format!("\"n\":{n}")),
                Cmd::Group(l) => ("group", format!("\"label\":\"{l}\"")),
                Cmd::Chain(n) => ("chain", format!("\"n\":{n}")),
                Cmd::Ring(n) => ("ring", format!("\"n\":{n}")),
                Cmd::Fuse(n, false) => ("fuse", format!("\"n\":{n}")),
                Cmd::Fuse(n, true) => ("fuseBenzene", format!("\"n\":{n}")),
                Cmd::Six(false) => ("six", "\"n\":6".to_string()),
                Cmd::Six(true) => ("sixBenzene", "\"n\":6".to_string()),
                Cmd::Sprout(el, o) => ("sprout", format!("\"el\":\"{el}\",\"n\":{o}")),
                Cmd::Element(el) => ("element", format!("\"el\":\"{el}\"")),
                Cmd::Charge(d) => ("charge", format!("\"n\":{d}")),
            };
            let mods = if h.shift { crate::editor::SHIFT } else { 0 }
                | if h.alt { crate::editor::ALT } else { 0 };
            let written = crate::shortcuts::chord_text(h.key, mods);
            // `moved`: the text the help draws in place of the default key, only for a row whose command the map changed
            // (its chords with a comma between them, empty when it has none); a row the map does not touch has no such field
            let moved = shortcuts.moved(&written).map_or(String::new(), |now| {
                format!(
                    ",\"moved\":{}",
                    serde_json::Value::from(now.join(", ").as_str())
                )
            });
            let keys = match (crate::shortcuts::parse_chord(&written), shortcuts.moved(&written)) {
                (_, Some(now)) => now,
                // the sign `=` is one chord with or without Shift: its text is the chord's
                (Some((k, m)), None) => vec![crate::shortcuts::chord_text(&k, m)],
                (None, None) => vec![written],
            };
            let keys: Vec<String> = (keys.iter())
                .map(|k| serde_json::Value::from(k.as_str()).to_string())
                .collect();
            format!(
                "{{\"target\":\"{t}\",\"key\":\"{}\",\"shift\":{},\"alt\":{},\"focus\":{},\"cmd\":\"{cmd}\",{param},\"keys\":[{}]{moved}}}",
                h.key, h.shift, h.alt, h.focus, keys.join(",")
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// The key of a command as the help writes it (`Alt+O`, `Shift+R`, `=`), from its row of the table; empty when it has none.
fn key_text(target: Target, cmd: Cmd) -> String {
    (TABLE.iter())
        .find(|h| h.target == target && h.cmd == cmd)
        .map_or(String::new(), |h| {
            let (alt, shift) = (
                if h.alt { "Alt+" } else { "" },
                if h.shift { "Shift+" } else { "" },
            );
            format!("{alt}{shift}{}", h.key.to_uppercase())
        })
}

/// The commands of the hover keys that the menu of an atom, or of a bond, offers: a finger and a pen have no key, and a held
/// finger opens the menu. `(id of the item, its text, the command)`; the ids are stable (`hot.sprout.O`, `hot.fuse.6` ...).
pub(crate) fn menu_cmds(target: Target) -> Vec<(String, String, Cmd)> {
    let mut out = Vec::new();
    match target {
        Atom => {
            for el in ["C", "N", "O", "S", "F", "Cl", "Br"] {
                out.push((
                    format!("hot.sprout.{el}"),
                    format!("Add {el}"),
                    Cmd::Sprout(el, 1),
                ));
            }
            out.push(("hot.sprout.O2".into(), "Add =O".into(), Cmd::Sprout("O", 2)));
            out.push(("hot.six".into(), "Ring of six here".into(), Cmd::Six(false)));
            out.push((
                "hot.sixBenzene".into(),
                "Benzene ring here".into(),
                Cmd::Six(true),
            ));
            for n in [2, 3, 4] {
                out.push((
                    format!("hot.chain.{n}"),
                    format!("Chain of {n} bonds"),
                    Cmd::Chain(n),
                ));
            }
        }
        Bond => {
            out.push((
                "hot.fuseBenzene".into(),
                "Fuse a benzene ring".into(),
                Cmd::Fuse(6, true),
            ));
            for n in [6, 5, 3, 4, 7, 8] {
                out.push((
                    format!("hot.fuse.{n}"),
                    format!("Fuse a ring of {n}"),
                    Cmd::Fuse(n, false),
                ));
            }
        }
    }
    out
}

/// The group of the menu that holds the hover-key commands, and the item that does the last key command again: (id, text).
pub const MENU_GROUP: (&str, &str) = ("hot.add", "Grow");
pub const MENU_REPEAT: (&str, &str) = ("hot.repeat", "Repeat the last key command");

/// Every item the hover-key commands add to the menus of an atom and of a bond, as (id, text): the group, the items of an atom,
/// the items of a bond, Repeat. The page words an item from its catalog by the id (`draw2.ctx.<id>`); these are the texts the
/// catalog must hold (a test compares them).
pub fn menu_texts() -> Vec<(String, String)> {
    let own = |p: (&str, &str)| (p.0.to_string(), p.1.to_string());
    let mut out = vec![own(MENU_GROUP)];
    out.extend(
        (menu_cmds(Atom).into_iter())
            .chain(menu_cmds(Bond))
            .map(|(id, text, _)| (id, text)),
    );
    out.push(own(MENU_REPEAT));
    out
}

impl Editor {
    /// The items the menu of an atom or of a bond adds for the hover-key commands: a group "Grow" (substituents, rings and
    /// chains on an atom; fused rings on a bond; no other item of these menus starts with G, so its letter reaches it), each item enabled when the key would act (`hot_check`), with its key; and
    /// "Repeat", the last key command again on this object (the key G), enabled when there is one for this kind of object.
    pub(crate) fn hot_menu(&self, target: Target, id: u32) -> Vec<serde_json::Value> {
        use serde_json::json;
        let item = |id_: &str, label: &str, key: String, enabled: bool| {
            let mut v = json!({"id": id_, "label": label, "enabled": enabled});
            if !key.is_empty() {
                v["key"] = json!(key);
            }
            v
        };
        let kids: Vec<serde_json::Value> = (menu_cmds(target).into_iter())
            .map(|(i, label, cmd)| {
                let go = matches!(self.hot_check(cmd, id), Check::Go);
                item(&i, &label, key_text(target, cmd), go)
            })
            .collect();
        let again = self.last_hot.is_some_and(|cmd| {
            let on_bonds = matches!(cmd, Cmd::Order(_) | Cmd::Wedge(_) | Cmd::Fuse(..));
            on_bonds == (target == Bond) && matches!(self.hot_check(cmd, id), Check::Go)
        });
        vec![
            json!({"id": MENU_GROUP.0, "label": MENU_GROUP.1, "enabled": true, "children": kids}),
            item(MENU_REPEAT.0, MENU_REPEAT.1, "G".into(), again),
        ]
    }

    /// Runs an item of `hot_menu` on the object the menu is about: the command of the key, one undo step, said as the key says it.
    pub(crate) fn hot_menu_run(&mut self, item: &str, target: Target, id: u32) -> u32 {
        let cmd = match item {
            "hot.repeat" => self.last_hot,
            _ => (menu_cmds(target).into_iter())
                .find(|c| c.0 == item)
                .map(|c| c.2),
        };
        match cmd {
            Some(cmd) => match self.hot_check(cmd, id) {
                Check::Go => self.hot_run(cmd, id),
                Check::Nothing => 0,
                Check::Refuse(key) => {
                    self.error = key;
                    REPAINT
                }
            },
            None => 0,
        }
    }

    /// The atom a hover key acts on: under the pointer first; else, when the pointer is over nothing and the row takes it, the one with
    /// the focus (a pointer over a bond is over something: the focus is not used).
    fn hot_atom(&self, focus: bool) -> Option<u32> {
        let pointer = self.over.hover_atom;
        let rest = self
            .over
            .focus
            .filter(|_| focus && self.over.hover_bond.is_none());
        pointer.or(rest).filter(|&a| self.doc().atom(a).is_some())
    }

    /// The bond a hover key acts on: under the pointer first; else, when the pointer is over no atom, the bond just walked.
    fn hot_bond(&self) -> Option<u32> {
        let pointer = self.over.hover_bond;
        let walked = self
            .walked_bond()
            .filter(|_| self.over.hover_atom.is_none());
        pointer.or(walked).filter(|&b| self.doc().bond(b).is_some())
    }

    /// A hover key (`key` lower case): `None` when it is not one here (no row, or nothing under the pointer or in focus), so that the
    /// other bindings apply. One undo step, announced; a key that would change nothing takes no step and says so, and one that would
    /// lose something silently is refused with a keyed note and changes nothing.
    pub(crate) fn hot_key(&mut self, key: &str, shift: bool, alt: bool) -> Option<u32> {
        // a key that already picks a tool (digits, W, Y, M, E, Shift+F, Shift+O) acts on the object only with the select tool or the plain
        // single-bond tool (the tool the page starts with), so that the flow "pick a tool with the key, then click" of the drawing
        // tools is what it was; the Alt keys and the rings are new keys
        if contested(key, shift, alt) && !matches!(self.tool, Tool::Select | Tool::Bond(1, 0)) {
            return None;
        }
        let bond = self.hot_bond();
        // the ring keys R and Shift+R by the keyboard alone: with nothing under the pointer and a bond just walked, the ring is fused
        // on that bond (ring systems grow bond by bond); with a focus that came from nowhere it shares the focused atom
        let by_keys = self.over.hover_atom.is_none() && self.over.hover_bond.is_none();
        let walked_first = by_keys && bond.is_some() && key == "r" && !alt;
        let (h, id) = match (find(Atom, key, shift, alt), find(Bond, key, shift, alt)) {
            (_, Some(h)) if walked_first => (h, bond?),
            (Some(h), _) if self.hot_atom(h.focus).is_some() => (h, self.hot_atom(h.focus)?),
            (_, Some(h)) if bond.is_some() => (h, bond?),
            _ => return None,
        };
        let focused = if self.over.hover_atom.is_none() && h.target == Atom {
            FOCUS
        } else {
            0
        };
        Some(match self.hot_check(h.cmd, id) {
            // a ring fused by the keyboard: the focus goes to the far side of the new ring, so the same key again fuses the next
            Check::Go if by_keys && matches!(h.cmd, Cmd::Fuse(..)) => {
                let first = self.doc().next;
                let f = self.hot_run(h.cmd, id);
                f | self.focus_far_side(first)
            }
            Check::Go => self.hot_run(h.cmd, id) | focused,
            Check::Nothing => {
                self.said = ("draw2.say.hotNoChange", String::new());
                self.error = "";
                REPAINT
            }
            Check::Refuse(key) => {
                self.error = key;
                REPAINT
            }
        })
    }

    /// Whether the key changes the object, would lose something, or changes nothing.
    fn hot_check(&self, cmd: Cmd, id: u32) -> Check {
        let d = self.doc();
        match cmd {
            Cmd::Order(o) => {
                let Some(b) = d.bond(id) else {
                    return Check::Nothing;
                };
                let kind = b.kind();
                if b.o == o {
                    Check::Nothing
                } else if o != 1 && crate::bonddisp::single_only(&kind) {
                    // a dative or hydrogen bond is a single bond: another order would take the kind away
                    Check::Refuse("error.draw2.hotKind")
                } else {
                    Check::Go
                }
            }
            Cmd::Wedge(_) => match d.bond(id) {
                // a mark replaces the display kind (dashed, bold, dative ...): not silently
                Some(b) if !b.kind().is_empty() => Check::Refuse("error.draw2.hotKind"),
                _ => Check::Go,
            },
            Cmd::Group(label) => {
                let Some(a) = d.atom(id) else {
                    return Check::Nothing;
                };
                // the label stands for the group the atom is the attachment of: one bond at most, nothing of the atom's own to lose
                if d.neighbours(id).len() > 1 {
                    Check::Refuse("error.draw2.hotGroup")
                } else if a.chg != 0
                    || a.iso != 0
                    || a.rad != 0
                    || (a.el != "C" && a.lab.is_empty())
                {
                    Check::Refuse("error.draw2.hotAtom")
                } else if a.lab == label {
                    Check::Nothing
                } else {
                    Check::Go
                }
            }
            // a fused ring adds one bond at each end of the bond (a ring of three adds one atom bonded to both)
            Cmd::Fuse(..) => match d.bond(id) {
                Some(b) => {
                    let full = |a: u32| d.atom(a).is_none_or(|a| self.free_valence(a) < 1);
                    if full(b.a) || full(b.b) {
                        Check::Refuse("error.draw2.hotValence")
                    } else {
                        Check::Go
                    }
                }
                None => Check::Nothing,
            },
            Cmd::Chain(_) | Cmd::Ring(_) | Cmd::Six(_) | Cmd::Sprout(..) => {
                let new = match cmd {
                    Cmd::Ring(_) | Cmd::Six(_) => 2,
                    Cmd::Sprout(_, o) => u32::from(o),
                    _ => 1,
                };
                match d.atom(id) {
                    Some(a) if self.free_valence(a) < new => {
                        Check::Refuse("error.draw2.hotValence")
                    }
                    _ => Check::Go,
                }
            }
            // one more or one less, as far as a charge is written (-128..=127): the operation judges the rest
            Cmd::Charge(d) => match self.doc().atom(id) {
                Some(a) if a.chg.checked_add(d).is_some() => Check::Go,
                _ => Check::Nothing,
            },
            // what the letter of an element does to an atom: nothing when it is that element already, with no label over it
            Cmd::Element(el) => match d.atom(id) {
                Some(a) if a.el == el && a.lab.is_empty() => Check::Nothing,
                Some(_) => Check::Go,
                None => Check::Nothing,
            },
        }
    }

    /// The valence an atom has left for new bonds: the highest valence its element and charge allow, less what its bonds and radical
    /// electrons use; none on a labelled atom. An element with no known valence has no limit.
    fn free_valence(&self, a: &crate::doc::Atom) -> u32 {
        let used = self.doc().order_sum(a.id) + u32::from(a.rad);
        // a labelled atom is a group of its own: nothing is added to it
        if !a.lab.is_empty() {
            return 0;
        }
        match mzlab_mol::allowed_valences(&a.el, i32::from(a.chg))
            .into_iter()
            .max()
        {
            Some(v) => v.saturating_sub(used),
            None => u32::MAX,
        }
    }

    /// The operation of a command on one object, with what is said of it: `None` when the object is not there.
    fn hot_op(&self, cmd: Cmd, id: u32) -> Option<(Op, &'static str, String)> {
        Some(match cmd {
            Cmd::Order(o) => {
                let set = Op::BondSet {
                    id,
                    o: Some(o),
                    s: None,
                    pos: None,
                    k: None,
                    rev: false,
                };
                (set, "draw2.say.order", o.to_string())
            }
            Cmd::Wedge(s) => {
                let b = self.doc().bond(id)?;
                // the same wedge again turns it around; another order becomes single with the wedge
                let again = b.o == 1 && b.s == s;
                let set = Op::BondSet {
                    id,
                    o: (b.o != 1).then_some(1),
                    s: (!again).then_some(s),
                    pos: None,
                    k: None,
                    rev: again,
                };
                let say = if again {
                    "draw2.say.wedgeTurn"
                } else {
                    "draw2.say.wedge"
                };
                (set, say, "".to_string())
            }
            Cmd::Group(label) => {
                let set = Op::AtomSet {
                    map: None,
                    id,
                    el: None,
                    chg: None,
                    iso: None,
                    rad: None,
                    h: None,
                    lab: Some(label.into()),
                    lp: None,
                };
                (set, "draw2.say.label", label.to_string())
            }
            Cmd::Chain(n) => {
                let a = self.doc().atom(id)?;
                let deg = build::sprout_angle(self.doc(), id) * 180.0 / PI;
                let op = Op::Chain {
                    n,
                    atom: Some(id),
                    x: a.x,
                    y: a.y,
                    deg,
                };
                (op, "draw2.say.chain", n.to_string())
            }
            Cmd::Ring(n) => {
                let op = Op::Ring {
                    n,
                    arom: false,
                    atom: Some(id),
                    bond: None,
                    x: 0.0,
                    y: 0.0,
                };
                (op, "draw2.say.ring", n.to_string())
            }
            Cmd::Fuse(n, arom) => {
                let op = Op::Ring {
                    n,
                    arom,
                    atom: None,
                    bond: Some(id),
                    x: 0.0,
                    y: 0.0,
                };
                (op, "draw2.say.ring", n.to_string())
            }
            Cmd::Six(arom) => {
                let op = Op::Ring {
                    n: 6,
                    arom,
                    atom: Some(id),
                    bond: None,
                    x: 0.0,
                    y: 0.0,
                };
                (op, "draw2.say.ring", "6".to_string())
            }
            Cmd::Sprout(el, o) => {
                // the place is filled in here (the sprout point of the atom), as every sprout this editor makes carries it
                let at = build::sprout_point(self.doc(), id);
                let op = Op::Sprout {
                    atom: id,
                    el: el.into(),
                    o,
                    s: 0,
                    x: at.map(|p| p.0),
                    y: at.map(|p| p.1),
                };
                let say = if o == 2 {
                    "draw2.say.sproutDouble"
                } else {
                    "draw2.say.sprout"
                };
                (op, say, el.to_string())
            }
            Cmd::Charge(d) => {
                let chg = self.doc().atom(id)?.chg.saturating_add(d);
                let set = Op::AtomSet {
                    map: None,
                    id,
                    el: None,
                    chg: Some(chg),
                    iso: None,
                    rad: None,
                    h: None,
                    lab: None,
                    lp: None,
                };
                (set, "draw2.say.charge", chg.to_string())
            }
            Cmd::Element(el) => {
                let set = Op::AtomSet {
                    map: None,
                    id,
                    el: Some(el.into()),
                    chg: None,
                    iso: None,
                    rad: None,
                    h: None,
                    lab: None,
                    lp: None,
                };
                (set, "draw2.say.element", el.to_string())
            }
        })
    }

    pub(crate) fn hot_run(&mut self, cmd: Cmd, id: u32) -> u32 {
        let Some((op, say, what)) = self.hot_op(cmd, id) else {
            return 0;
        };
        let f = self.run(&[op], say, &what);
        if f & crate::editor::CHANGED != 0 {
            self.last_hot = Some(cmd);
        }
        f
    }

    /// Puts the focus on the side of a ring just made that is farthest from where it started: the middle two of the atoms made
    /// since the id `first` (a ring of three has one new atom: the focus goes to it and no bond counts as walked). Nothing new
    /// (every corner fell on an atom that was there): the focus stays.
    fn focus_far_side(&mut self, first: u32) -> u32 {
        let new: Vec<u32> = (self.doc().atoms.iter())
            .filter(|a| a.id >= first)
            .map(|a| a.id)
            .collect();
        match new.len() {
            0 => 0,
            1 => self.focus_on(Some(new[0]), None),
            k => self.focus_on(Some(new[k / 2]), Some(new[k / 2 - 1])),
        }
    }

    /// The ring keys with nothing to act on (no pointer over the drawing, no focus): a ring of six is placed, benzene when
    /// `arom`: at the origin on an empty canvas, else below what is drawn (where the Enter key places its first atom). The
    /// focus goes to it with one of its bonds as the bond walked, so the same key again fuses the next ring.
    pub(crate) fn place_ring(&mut self, arom: bool) -> u32 {
        let (x, y) = match self.doc().bounds() {
            Some(b) => ((b.0 + b.2) / 2.0, b.1 - 2.5),
            None => (0.0, 0.0),
        };
        let first = self.doc().next;
        let op = Op::Ring {
            n: 6,
            arom,
            atom: None,
            bond: None,
            x,
            y,
        };
        let f = self.run(&[op], "draw2.say.ring", "6");
        if f & crate::editor::CHANGED == 0 {
            return f;
        }
        self.last_hot = Some(Cmd::Fuse(6, arom));
        f | self.focus_far_side(first)
    }

    /// The repeat key: the last command of a hover key (or the last element set by a letter) again, on the object under the
    /// pointer; else on every selected atom (or bond, for a command of bonds) as one undo step; else on the focused atom or the
    /// bond just walked. All or nothing: one object the command would lose something on refuses it for all (the keyed note of
    /// that object); objects it changes nothing on are left out, and when it changes none the page says so.
    pub(crate) fn repeat_key(&mut self) -> u32 {
        let Some(cmd) = self.last_hot else {
            self.error = "error.draw2.repeatNone";
            return REPAINT;
        };
        let on_bonds = matches!(cmd, Cmd::Order(_) | Cmd::Wedge(_) | Cmd::Fuse(..));
        let d = self.doc();
        let (pointer, selected, focus) = if on_bonds {
            let sel: Vec<u32> = (self.over.sel_bonds.iter().copied())
                .filter(|&b| d.bond(b).is_some())
                .collect();
            let walked = self
                .walked_bond()
                .filter(|_| self.over.hover_atom.is_none());
            (self.over.hover_bond, sel, walked)
        } else {
            let sel: Vec<u32> = (self.over.sel_atoms.iter().copied())
                .filter(|&a| d.atom(a).is_some())
                .collect();
            let focus = self.over.focus.filter(|_| self.over.hover_bond.is_none());
            (self.over.hover_atom, sel, focus)
        };
        let by_focus = pointer.is_none() && selected.is_empty() && !on_bonds;
        let targets: Vec<u32> = match (pointer, selected.is_empty(), focus) {
            (Some(id), ..) => vec![id],
            (None, false, _) => selected,
            (None, true, Some(id)) => vec![id],
            (None, true, None) => {
                self.error = "error.draw2.repeatTarget";
                return REPAINT;
            }
        };
        let mut go = Vec::new();
        for &id in &targets {
            match self.hot_check(cmd, id) {
                Check::Go => go.push(id),
                Check::Nothing => {}
                Check::Refuse(key) => {
                    self.error = key;
                    return REPAINT;
                }
            }
        }
        let ops: Vec<(Op, &'static str, String)> =
            go.iter().filter_map(|&id| self.hot_op(cmd, id)).collect();
        let Some((_, say, what)) = ops.first().cloned() else {
            self.said = ("draw2.say.hotNoChange", String::new());
            self.error = "";
            return REPAINT;
        };
        // the same fields on several objects are one operation with the list of them (`ids`); a command whose operation differs
        // from object to object (a wedge that turns, a chain, a ring, a sprout) is one operation each, in the same step
        let uniform = matches!(cmd, Cmd::Order(_) | Cmd::Group(_) | Cmd::Element(_));
        let ops: Vec<Op> = if uniform && go.len() > 1 {
            vec![Op::Each {
                ids: go.clone(),
                pairs: Vec::new(),
                single: None,
                set: Box::new(ops[0].0.clone()),
            }]
        } else {
            ops.into_iter().map(|o| o.0).collect()
        };
        let f = if go.len() > 1 {
            self.run(&ops, "draw2.say.repeat", &go.len().to_string())
        } else {
            self.run(&ops, say, &what)
        };
        f | if by_focus { FOCUS } else { 0 }
    }

    /// Runs one key as if the pointer were over the atom (`(true, id)`) or the bond (`(false, id)`) `hover`, and the keyboard focus
    /// were on `focus` (an atom and the atom the focus came from): the replay field `keys`. The pointer is taken away again
    /// afterwards; the focus stays, as after a key of the page.
    pub fn key_over(
        &mut self,
        key: &str,
        mods: u32,
        hover: Option<(bool, u32)>,
        focus: Option<(u32, Option<u32>)>,
    ) -> u32 {
        let was = (self.over.hover_atom, self.over.hover_bond);
        match hover {
            Some((true, id)) => (self.over.hover_atom, self.over.hover_bond) = (Some(id), None),
            Some((false, id)) => (self.over.hover_atom, self.over.hover_bond) = (None, Some(id)),
            None => {}
        }
        if let Some((a, from)) = focus {
            self.focus_on(Some(a), from);
        }
        let f = self.key(key, mods);
        (self.over.hover_atom, self.over.hover_bond) = was;
        f
    }
}
