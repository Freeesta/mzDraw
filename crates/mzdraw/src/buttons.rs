//! What the command palettes of the page hold and which of their buttons are pressed or disabled (`buttons/1`). The page builds
//! its buttons from this and paints the two lists; it decides neither (rule 2). The tools palette is `tool_groups`; where each
//! palette is, is `palettes`.

use crate::editor::{Editor, Tool};
use crate::tool_groups::{Slot, GROUPS, SLOTS};
use serde_json::{json, Value};

/// A palette of the page: its buttons in order, and the icon of its head when it is collapsed. The general palette of tools has
/// neither: its places and groups are `tool_groups` (`slots` of `palettes`).
pub struct Palette {
    pub id: &'static str,
    pub general: bool,
    pub items: &'static [&'static str],
    pub head: &'static str,
}

/// The palettes, in the order the page builds them (the order of the Tab key).
pub const PALETTES: [Palette; 5] = [
    Palette {
        id: "tools",
        general: true,
        items: &[],
        head: "",
    },
    Palette {
        id: "file",
        general: false,
        items: &["open", "save", "saveas", "clear", "prefs", "palettes"],
        head: "open",
    },
    Palette {
        id: "history",
        general: false,
        items: &["undo", "redo"],
        head: "undo",
    },
    Palette {
        id: "edit",
        general: false,
        items: &[
            "cut",
            "copy",
            "paste",
            "duplicate",
            "all",
            "rotate-l",
            "rotate-r",
            "flip-h",
            "flip-v",
            "colour",
            "arrange",
            "scheme-orient",
        ],
        head: "more",
    },
    Palette {
        id: "view",
        general: false,
        items: &["zoom-out", "zoom-in", "fit"],
        head: "fit",
    },
];

/// The buttons that run no command but open a list of their own, and the icon of each.
pub const OPENERS: [(&str, &str); 5] = [
    ("saveas", "formats"),
    ("palettes", "palettes"),
    ("prefs", "gear"),
    ("colour", "colour"),
    ("arrange", "align:left"),
];

/// The list of Arrange: the palette it belongs to, its buttons, then its typed entries.
pub const ARRANGE: (&str, &[&str], &[&str]) = (
    "edit",
    &[
        "clean",
        "core:align",
        "align:left",
        "align:centre",
        "align:right",
        "align:top",
        "align:middle",
        "align:bottom",
        "distribute:h",
        "distribute:v",
    ],
    &["rotate", "scale"],
);

/// The Palettes menu: its columns after the name, each the heading and the action of `palettes::Layout` a tick runs.
pub const MENU: [(&str, &str); 3] = [
    ("shown", "hidden"),
    ("collapsed", "collapsed"),
    ("row", "orient"),
];

/// The switch that is no tool: "bring the selection to a click".
pub const MOVE_HERE: &str = "move-here";

/// The buttons whose command can be refused by the state of the editor: they are disabled then.
pub const GATED: [&str; 6] = ["undo", "redo", "cut", "copy", "duplicate", "paste"];

/// The buttons of the page that stay pressed while they are in use: every tool of the tools palette, and `move-here`. A member of a
/// group that is a command (a scheme row, a table) is not one.
pub fn toggles() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let mut add = |c: &'static str| {
        if (c == MOVE_HERE || Tool::parse(c).is_some()) && !out.contains(&c) {
            out.push(c);
        }
    };
    for s in &SLOTS {
        match s {
            Slot::Tool(t) => add(t),
            Slot::Group(g) => g.members.iter().for_each(|m| add(m)),
        }
    }
    GROUPS
        .iter()
        .for_each(|g| g.members.iter().for_each(|m| add(m)));
    out
}

impl Editor {
    /// The commands whose button is pressed now: the tool in use, and `move-here` while it is on.
    pub fn pressed_buttons(&self) -> Vec<String> {
        let mut out = vec![self.tool.name()];
        if self.move_here {
            out.push(MOVE_HERE.into());
        }
        out
    }

    /// The gated commands that would do nothing now: no step to undo or redo, nothing selected, nothing to paste.
    pub fn disabled_buttons(&self) -> Vec<&'static str> {
        let selected =
            self.over.sel_atoms.len() + self.over.sel_bonds.len() + self.over.sel_objs.len() > 0;
        GATED
            .into_iter()
            .filter(|c| match *c {
                "undo" => !self.session.can_undo(),
                "redo" => !self.session.can_redo(),
                "paste" => self.clipboard(crate::brand::SLUG).is_empty(),
                _ => !selected,
            })
            .collect()
    }

    /// `buttons/1`: `{"format","palettes":[{"id","general","items","head"}],"openers":[[button,icon]],"arrange":{"palette","items","fields"},
    /// "menu":[[heading,action]],"toggles":[cmd],"gated":[cmd],"pressed":[cmd],"disabled":[cmd]}`. Everything but the last two
    /// lists is the same for every drawing.
    pub fn buttons_json(&self) -> String {
        let pairs =
            |l: &[(&str, &str)]| -> Vec<Value> { l.iter().map(|(a, b)| json!([a, b])).collect() };
        json!({
            "format": "buttons/1",
            "palettes": PALETTES.iter().map(|p| json!({"id": p.id, "general": p.general, "items": p.items, "head": p.head})).collect::<Vec<_>>(),
            "openers": pairs(&OPENERS),
            "arrange": {"palette": ARRANGE.0, "items": ARRANGE.1, "fields": ARRANGE.2},
            "menu": pairs(&MENU),
            "toggles": toggles(),
            "gated": GATED,
            "pressed": self.pressed_buttons(),
            "disabled": self.disabled_buttons(),
        })
        .to_string()
    }
}
