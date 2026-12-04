//! The keyboard shortcuts as a setting: the section `shortcuts` of the settings file,
//! `{"single_keys": true, "map": {"<chord>": "<command id>"}}`. One table, `COMMANDS`, names every shortcut of the drawing by an
//! id and its default chord; the settings, the help of the page and the schema read that one list. A key press is looked up
//! here first (`Shortcuts::resolve`) and reaches `Editor::key` as the default chord of its command, so a remapped key does, in
//! every context (over an atom, over a bond, over nothing, with the focus on an atom), exactly what the default key does.
//! With an empty map and `single_keys` true nothing is changed: the press goes on as it came.
//!
//! A chord is written `Ctrl+Alt+Shift+K`: the modifiers in that order, then the key as the page names it (`keyName` of the
//! page): a letter in upper case, a digit, or the name of a sign (`Plus`, `Minus`, `Equal`, `Comma`, `Period`, `Backslash`). Ctrl
//! stands for Ctrl or the Command key. Shift is not written with a sign: the sign already says it.

use crate::editor::{ALT, ALTGR, CTRL, SHIFT};
use serde_json::Value;

/// One shortcut: its id, its default chord as `Editor::key` reads it (the key in lower case and the modifier bits) and the
/// other default chords of the same command.
#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub id: &'static str,
    pub key: &'static str,
    pub mods: u32,
    pub also: &'static [(&'static str, u32)],
}

const fn c(id: &'static str, key: &'static str, mods: u32) -> Command {
    Command {
        id,
        key,
        mods,
        also: &[],
    }
}

const SA: u32 = SHIFT | ALT;
const SC: u32 = SHIFT | CTRL;

/// Every shortcut of the drawing that the map can move. A command is named after what its key does with nothing under the
/// pointer; over an atom or a bond the same key acts on that object (`hotkeys::TABLE`), and the command carries that meaning
/// with it. The keys of the interface are not here and cannot be moved: Enter, Escape, Tab, Delete, Backspace, the arrows,
/// Home, PageUp, PageDown, Space, F2, F10, the Menu key, Alt+arrows and Alt+[ ] (nudge and turn), [ ] of a patch under review.
pub const COMMANDS: &[Command] = &[
    c("undo", "z", CTRL),
    Command {
        id: "redo",
        key: "z",
        mods: SC,
        also: &[("y", CTRL)],
    },
    c("select.all", "a", CTRL),
    c("duplicate", "d", CTRL),
    c("clean", "l", CTRL),
    c("tool.select", "v", 0),
    c("tool.erase", "e", 0),
    c("tool.bond.1", "1", 0),
    c("tool.bond.2", "2", 0),
    c("tool.bond.3", "3", 0),
    c("tool.bond.up", "w", 0),
    c("tool.bond.down", "w", SHIFT),
    c("tool.bond.wavy", "y", 0),
    c("tool.charge.plus", "+", 0),
    c("tool.charge.minus", "-", 0),
    c("tool.lonepair", "u", 0),
    c("lonepairs.place", "u", SHIFT),
    c("tool.curve.full", "k", 0),
    c("tool.curve.half", "k", SHIFT),
    c("curve.bend.less", ",", 0),
    c("curve.bend.more", ".", 0),
    c("tool.arrow", "a", SHIFT),
    c("label", "l", 0),
    c("text", "t", 0),
    c("lens.cycle", "l", SHIFT),
    c("move.here", "m", 0),
    c("repeat", "g", 0),
    c("ring.six", "r", 0),
    c("ring.benzene", "r", SHIFT),
    c("ring.3", "3", SHIFT),
    c("ring.4", "4", SHIFT),
    c("ring.5", "5", SHIFT),
    c("ring.6", "6", SHIFT),
    c("ring.7", "7", SHIFT),
    c("ring.8", "8", SHIFT),
    c("tp.derive", "d", SHIFT),
    c("palettes.hide", "\\", 0),
    c("element.C", "c", 0),
    c("element.N", "n", 0),
    c("element.O", "o", 0),
    c("element.S", "s", 0),
    c("element.P", "p", 0),
    c("element.F", "f", 0),
    c("element.H", "h", 0),
    c("element.B", "b", 0),
    c("element.I", "i", 0),
    c("element.Cl", "c", SHIFT),
    c("element.Br", "b", SHIFT),
    c("element.Si", "s", SHIFT),
    c("group.CF3", "f", SHIFT),
    c("group.OH", "o", SHIFT),
    c("carbonyl", "=", 0),
    c("sprout.C", "c", ALT),
    c("sprout.N", "n", ALT),
    c("sprout.O", "o", ALT),
    c("sprout.S", "s", ALT),
    c("sprout.P", "p", ALT),
    c("sprout.F", "f", ALT),
    c("sprout.I", "i", ALT),
    c("sprout.B", "b", ALT),
    c("sprout.Cl", "c", SA),
    c("sprout.Br", "b", SA),
    c("sprout.Si", "s", SA),
    c("group.Me.alt", "m", ALT),
    c("group.Et.alt", "e", ALT),
    c("group.CF3.alt", "f", SA),
    c("group.OH.alt", "o", SA),
    c("chain.1", "1", ALT),
    c("chain.2", "2", ALT),
    c("chain.3", "3", ALT),
    c("chain.4", "4", ALT),
    c("chain.5", "5", ALT),
    c("chain.6", "6", ALT),
    c("chain.7", "7", ALT),
    c("chain.8", "8", ALT),
    c("chain.9", "9", ALT),
];

/// The chords the browser or the system keeps: a page never receives them, or must not take them. A map that names one is
/// refused. Copy, cut and paste reach the drawing as clipboard events of the system, not as keys.
pub const RESERVED: &[&str] = &[
    "Ctrl+C",
    "Ctrl+X",
    "Ctrl+V",
    "Ctrl+T",
    "Ctrl+Shift+T",
    "Ctrl+N",
    "Ctrl+Shift+N",
    "Ctrl+W",
    "Ctrl+Shift+W",
    "Ctrl+Q",
    "Ctrl+R",
    "Ctrl+Shift+R",
    "Ctrl+P",
    "Ctrl+S",
    "Ctrl+O",
    "Ctrl+F",
    "Ctrl+H",
    "Ctrl+J",
    "Ctrl+Plus",
    "Ctrl+Minus",
    "Ctrl+Equal",
    "Ctrl+0",
    "Ctrl+1",
    "Ctrl+2",
    "Ctrl+3",
    "Ctrl+4",
    "Ctrl+5",
    "Ctrl+6",
    "Ctrl+7",
    "Ctrl+8",
    "Ctrl+9",
];

/// The signs a chord names by a word, as (the key `Editor::key` reads, the word).
const SIGNS: [(&str, &str); 6] = [
    ("+", "Plus"),
    ("-", "Minus"),
    ("=", "Equal"),
    (",", "Comma"),
    (".", "Period"),
    ("\\", "Backslash"),
];

/// The key and the modifiers a press stands for, from what the layout typed (`key`) and the physical key (`code`, the name the browser gives:
/// `Digit1`, `KeyM`; empty for a field that keeps the typed character). The typed key is kept, except where a layout types
/// something else than the table's key on the key the table means:
/// - AltGr (`ALTGR`) with a typed character that is no ASCII letter or digit: the typed character, without AltGr, Ctrl and Alt
///   (`[` is AltGr+8 on a German layout and is the bracket, not the digit key; one browser adds Ctrl and Alt to it, another
///   nothing). AltGr with anything else: as if AltGr were not held.
/// - Ctrl or Command: the typed key. With Alt too, a sign of `SIGNS` typed on a key that is not the sign's own key (`own_key`)
///   was typed with AltGr, which some systems report as Ctrl with Alt: it is the plain sign, and the two modifiers are dropped.
/// - A digit key (`Digit0`-`Digit9`) with Alt: the physical digit (Alt types a symbol on some layouts).
/// - A digit key with Shift: the typed key when it is a digit on a layout whose digit row types symbols (`symbols`, AZERTY: it is
///   the digit, and the Shift is dropped; a layout is taken to be one only after a digit key alone typed a symbol) or a sign of `SIGNS` (`=` with Shift+0 on Italian and German layouts); otherwise the physical digit (`Shift+6`
///   types `^` on a US layout and is the sixth ring key).
/// - A digit key alone: the typed key when it is a digit or a sign of `SIGNS`; otherwise the physical digit (a layout whose digit
///   row types symbols or accented letters unshifted, such as AZERTY: `&` is the key of `1`).
/// - A letter key (`KeyA`-`KeyZ`) with Alt: the physical letter in lower case.
/// - Anything else: the typed key.
pub fn key_name(key: &str, code: &str, mods: u32, symbols: bool) -> (String, u32) {
    if mods & ALTGR != 0 {
        // a character typed with AltGr is that character, whatever key it sits on and whatever else the browser says is held
        let mods = mods & !ALTGR;
        let mut chars = key.chars();
        return match (chars.next(), chars.next()) {
            (Some(c), None) if !c.is_ascii_alphanumeric() => {
                (key.to_string(), mods & !(CTRL | ALT))
            }
            _ => key_name(key, code, mods, symbols),
        };
    }
    if mods & CTRL != 0 {
        // AltGr reaches a page as Ctrl with Alt on some systems: a sign typed with it on a key that is not the sign's own is
        // the plain sign (the backslash of German, French and Spanish keyboards), not a chord with Ctrl and Alt
        let altgr = mods & ALT != 0
            && !code.is_empty()
            && SIGNS.iter().any(|s| s.0 == key)
            && !own_key(key, code);
        let held = if altgr { CTRL | ALT } else { 0 };
        return (key.to_string(), mods & !held);
    }
    if let Some(d) = code
        .strip_prefix("Digit")
        .filter(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit())
    {
        let typed_ok = key.len() == 1
            && (key.as_bytes()[0].is_ascii_digit() || SIGNS.iter().any(|s| s.0 == key));
        if mods & ALT == 0 && typed_ok {
            // a digit typed with Shift is the digit, with no Shift (AZERTY); a sign keeps the modifiers it came with
            let shift = if symbols && key.as_bytes()[0].is_ascii_digit() {
                SHIFT
            } else {
                0
            };
            return (key.to_string(), mods & !shift);
        }
        return (d.to_string(), mods);
    }
    // the two bracket keys with Alt (the turn keys): Option on a Mac types a curly quote there, so the physical key says which
    // bracket it is, as it does for the letters; a bracket or a brace the layout did type is kept as typed
    if mods & ALT != 0 && !matches!(key, "[" | "]" | "{" | "}") {
        match code {
            "BracketLeft" => return ("[".to_string(), mods),
            "BracketRight" => return ("]".to_string(), mods),
            _ => {}
        }
    }
    match code.strip_prefix("Key") {
        Some(l) if mods & ALT != 0 && l.len() == 1 && l.as_bytes()[0].is_ascii_uppercase() => {
            (l.to_ascii_lowercase(), mods)
        }
        _ => (key.to_string(), mods),
    }
}

/// Whether the physical key `code` is the key that types the sign `key` without AltGr on a US layout: there a press with Ctrl
/// and Alt is a chord of those modifiers, not a sign typed with AltGr.
fn own_key(key: &str, code: &str) -> bool {
    matches!(
        (key, code),
        ("\\", "Backslash")
            | ("+" | "=", "Equal")
            | ("+", "NumpadAdd")
            | ("-", "Minus" | "NumpadSubtract")
            | (",", "Comma" | "NumpadComma")
            | (".", "Period" | "NumpadDecimal")
    )
}

/// Whether a key pressed on the drawing is one a browser takes for itself when the page lets it through: `'` and `/` open the
/// quick find of Firefox, which then has the keyboard, and the keys typed next go to its field and not to the drawing. The drawing
/// has no use of its own for the two keys; the page keeps them from the browser (`key` of the bridge says so with `HANDLED`).
/// Not with Ctrl or Alt (those chords are the browser's or the key map's), and not in a field, where the two characters are text.
pub fn browser_find_key(key: &str, mods: u32) -> bool {
    mods & (CTRL | ALT) == 0 && matches!(key, "'" | "/")
}

/// What a press shows of the layout: `Some(true)` when a digit key pressed alone typed a symbol or a letter (a digit row of
/// symbols, AZERTY), `Some(false)` when it typed its digit, `None` when the press shows nothing (a modifier is held, AltGr too, no digit key,
/// a named key, a sign).
pub fn digit_row_symbols(key: &str, code: &str, mods: u32) -> Option<bool> {
    let is_digit_key = code
        .strip_prefix("Digit")
        .is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit());
    if !is_digit_key || mods & (CTRL | ALT | SHIFT | ALTGR) != 0 || key.chars().count() != 1 {
        return None;
    }
    (!SIGNS.iter().any(|s| s.0 == key)).then(|| !key.as_bytes()[0].is_ascii_digit())
}

/// A key press as a chord: the key in lower case (a sign as it is typed) and the bits of Ctrl, Alt and Shift; `None` for a key
/// that is no part of a chord (a named key such as Enter, a character that is no ASCII letter, digit or sign of `SIGNS`). Shift is
/// dropped with a sign: the sign says it.
fn chord(key: &str, mods: u32) -> Option<(String, u32)> {
    let mut chars = key.chars();
    let (ch, None) = (chars.next()?, chars.next()) else {
        return None;
    };
    let mods = mods & (CTRL | ALT | SHIFT);
    if ch.is_ascii_alphanumeric() {
        return Some((ch.to_ascii_lowercase().to_string(), mods));
    }
    (SIGNS.iter().any(|s| s.0 == key)).then(|| (key.to_string(), mods & !SHIFT))
}

/// The text of a chord: `Ctrl+Alt+Shift+K`.
pub fn chord_text(key: &str, mods: u32) -> String {
    let mut out = String::new();
    for (bit, word) in [(CTRL, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+")] {
        if mods & bit != 0 {
            out.push_str(word);
        }
    }
    match SIGNS.iter().find(|s| s.0 == key) {
        Some(s) => out.push_str(s.1),
        None => out.push_str(&key.to_ascii_uppercase()),
    }
    out
}

/// Reads the text of a chord (the modifiers in any order and any case, `Cmd` and `Meta` for Ctrl; the key a letter, a digit, a
/// sign or the word of a sign). `None` for a text that is no chord.
pub fn parse_chord(text: &str) -> Option<(String, u32)> {
    let t = text.trim();
    // the key is the last part; a chord that ends in `+` has the sign `+` as its key
    let (head, key) = match t.strip_suffix('+') {
        Some(h) if t.len() == 1 || h.ends_with('+') => (h, "+"),
        _ => match t.rfind('+') {
            Some(i) => (&t[..=i], &t[i + 1..]),
            None => ("", t),
        },
    };
    let mut mods = 0;
    for word in head.split('+').filter(|w| !w.is_empty()) {
        mods |= match word.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "meta" => CTRL,
            "alt" | "option" => ALT,
            "shift" => SHIFT,
            _ => return None,
        };
    }
    let key = match SIGNS.iter().find(|s| s.1.eq_ignore_ascii_case(key)) {
        Some(s) => s.0,
        None => key,
    };
    chord(key, mods)
}

/// The command whose default chord (the first or another one) this is.
fn default_of(key: &str, mods: u32) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| {
        (c.key, c.mods) == (key, mods) || c.also.iter().any(|a| (a.0, a.1) == (key, mods))
    })
}

/// The command of an id.
pub fn command(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// What a key press becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// As it came: the map says nothing about it.
    Same,
    /// The default chord of the command the map gives it (the key and the modifier bits `Editor::key` reads).
    As(&'static str, u32),
    /// Nothing: the map took the key away from its command, or one-key shortcuts are off.
    Off,
}

/// The section `shortcuts` of the settings: whether the shortcuts of one key (no Ctrl, no Alt) are on, the map of the user
/// (chord as text, command id or "" for no command; in the order of the chords as text), and the keys of the section this version
/// does not know, kept to be written back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcuts {
    pub single_keys: bool,
    map: Vec<(String, String)>,
    unknown: Vec<(String, String)>,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            single_keys: true,
            map: Vec::new(),
            unknown: Vec::new(),
        }
    }
}

/// The refusal of a map, a chord or a command: `error.draw2.shortcut`, with the chord (or the text) that is refused.
pub type Refused = (&'static str, String);

const BAD: &str = "error.draw2.shortcut";

impl Shortcuts {
    /// The map of the user: (chord, command id or "").
    pub fn map(&self) -> &[(String, String)] {
        &self.map
    }

    /// Reads the `shortcuts` object of a settings file. Refused, with the chord: a chord that is none, one the browser keeps
    /// (`RESERVED`), the same chord written twice in two spellings, a command that is none, and a chord taken from a command
    /// that is left with no chord at all (two commands on one chord are never settled silently: the map must give the other
    /// command a chord, or take the key away from it by name, `"<chord>": ""`).
    pub fn read(v: &Value) -> Result<Shortcuts, Refused> {
        let mut s = Shortcuts::default();
        for (k, x) in v.as_object().ok_or((BAD, String::new()))? {
            match k.as_str() {
                "single_keys" => s.single_keys = x.as_bool().ok_or((BAD, k.clone()))?,
                "map" => {
                    for (chord, id) in x.as_object().ok_or((BAD, k.clone()))? {
                        let id = id.as_str().ok_or((BAD, chord.clone()))?;
                        let (key, mods) = parse_chord(chord).ok_or((BAD, chord.clone()))?;
                        let text = chord_text(&key, mods);
                        if s.map.iter().any(|e| e.0 == text) {
                            return Err((BAD, chord.clone()));
                        }
                        s.map.push((text, id.to_string()));
                    }
                }
                _ => s.unknown.push((k.clone(), x.to_string())),
            }
        }
        s.map.sort();
        s.check()?;
        Ok(s)
    }

    /// Whether the map holds: every chord free to use, every command one of the table, no command left without a chord by a
    /// chord another command took.
    fn check(&self) -> Result<(), Refused> {
        for (text, id) in &self.map {
            let refused = || (BAD, text.clone());
            if RESERVED.contains(&text.as_str()) || !(id.is_empty() || command(id).is_some()) {
                return Err(refused());
            }
            let (key, mods) = parse_chord(text).ok_or_else(refused)?;
            // the command this chord is a default of loses it to another command: it must keep a chord
            if let Some(owner) = default_of(&key, mods)
                && !id.is_empty()
                && owner.id != id
                && self.chords(owner).is_empty()
            {
                return Err(refused());
            }
        }
        Ok(())
    }

    /// The chords that reach a command now, as texts: its default chords that the map has not given away, then the chords the
    /// map gives it.
    pub fn chords(&self, cmd: &Command) -> Vec<String> {
        let mut out: Vec<String> = (std::iter::once((cmd.key, cmd.mods))
            .chain(cmd.also.iter().copied()))
        .map(|(k, m)| chord_text(k, m))
        .filter(|t| !self.map.iter().any(|e| &e.0 == t))
        .collect();
        out.extend(
            (self.map.iter())
                .filter(|e| e.1 == cmd.id)
                .map(|e| e.0.clone()),
        );
        out
    }

    /// The chords that reach a command now AND act: `chords`, less the shortcuts of one key (no Ctrl, no Alt) while they are
    /// off. What a menu, the help and a tooltip show as the key of a command; the fields of the Keys part and `json` keep
    /// `chords`, the chords as they are set.
    pub fn live(&self, cmd: &Command) -> Vec<String> {
        let mut out = self.chords(cmd);
        if !self.single_keys {
            out.retain(|t| parse_chord(t).is_some_and(|(_, m)| m & (CTRL | ALT) != 0));
        }
        out
    }

    /// Whether the settings leave every key as the table has it: no map, and the shortcuts of one key on.
    fn untouched(&self) -> bool {
        self.map.is_empty() && self.single_keys
    }

    /// One setting, as `--set shortcuts.<key>=<value>` gives it: `single_keys` takes `true` or `false` (`on`, `off`);
    /// `map.<chord>` takes a command id, the empty text (the chord does nothing) or `default` (the chord goes back to what it
    /// does without a map). The same refusals as `read`; a refusal changes nothing.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), Refused> {
        let value = value.trim();
        if key == "single_keys" {
            self.single_keys = match value {
                "true" | "on" => true,
                "false" | "off" => false,
                _ => return Err((BAD, value.to_string())),
            };
            return Ok(());
        }
        if let Some(id) = key.strip_prefix("keys.") {
            return self.assign(id, value);
        }
        let Some(text) = key.strip_prefix("map.") else {
            return Err(("error.draw2.set", key.to_string()));
        };
        let (k, m) = parse_chord(text).ok_or((BAD, text.to_string()))?;
        let text = chord_text(&k, m);
        let mut next = self.clone();
        next.map.retain(|e| e.0 != text);
        if value != "default" {
            next.map.push((text, value.to_string()));
            next.map.sort();
        }
        next.check()?;
        *self = next;
        Ok(())
    }

    /// `keys.<id>`: the chords of one command, all of them at once, as a text of chords with blanks or commas between them (the
    /// empty text: no chord). The map is rewritten so that exactly these chords reach the command: a default chord that is left
    /// out is taken away from it (`"<chord>": ""`), a chord that is not one of its defaults is given to it, a default chord that
    /// was taken away comes back. The same refusals as `read`, and one more: a default chord of the command that the map
    /// has given to another command cannot be named here (two commands on one chord). A refusal changes nothing.
    fn assign(&mut self, id: &str, text: &str) -> Result<(), Refused> {
        let cmd = command(id).ok_or((BAD, id.to_string()))?;
        let mut want: Vec<String> = Vec::new();
        for word in text.split([' ', ',']).filter(|w| !w.is_empty()) {
            let (k, m) = parse_chord(word).ok_or((BAD, word.to_string()))?;
            let t = chord_text(&k, m);
            if !want.contains(&t) {
                want.push(t);
            }
        }
        let defaults = Shortcuts::default().chords(cmd);
        let mut next = self.clone();
        next.map.retain(|e| e.1 != id);
        for d in &defaults {
            let held = next.map.iter().position(|e| &e.0 == d);
            match (want.contains(d), held) {
                // wanted and free, or not wanted and already taken away or given to another command: as it is
                (true, None) | (false, Some(_)) => {}
                (true, Some(i)) if next.map[i].1.is_empty() => {
                    next.map.remove(i);
                }
                (true, Some(_)) => return Err((BAD, d.clone())),
                (false, None) => next.map.push((d.clone(), String::new())),
            }
        }
        for t in want.iter().filter(|t| !defaults.contains(t)) {
            // a chord the map has given to another command stays that command's: two commands on one chord
            if next.map.iter().any(|e| &e.0 == t && !e.1.is_empty()) {
                return Err((BAD, t.clone()));
            }
            next.map.retain(|e| &e.0 != t);
            next.map.push((t.clone(), id.to_string()));
        }
        next.map.sort();
        next.check()?;
        *self = next;
        Ok(())
    }

    /// The `shortcuts` object as JSON text, `None` when it holds only the defaults. Fixed key order, the chords in the order of
    /// their texts: the same settings give the same bytes.
    pub fn to_text(&self) -> Option<String> {
        let mut pairs = self.unknown.clone();
        if !self.single_keys {
            pairs.push(("single_keys".into(), "false".into()));
        }
        if !self.map.is_empty() {
            let map: Vec<(String, String)> = (self.map.iter())
                .map(|(k, v)| (k.clone(), Value::from(v.as_str()).to_string()))
                .collect();
            pairs.push(("map".into(), crate::settings::object(map)));
        }
        (!pairs.is_empty()).then(|| crate::settings::object(pairs))
    }

    /// What a key press becomes (`key` as the page names it, the modifier bits). `focus`: an atom has the keyboard focus, so the
    /// letter of an element is the text typed into that atom and stays on when the shortcuts of one key are off.
    pub fn resolve(&self, key: &str, mods: u32, focus: bool) -> Press {
        if self.single_keys && self.map.is_empty() {
            return Press::Same;
        }
        let Some((k, m)) = chord(key, mods) else {
            return Press::Same;
        };
        let text = chord_text(&k, m);
        let mapped = self.map.iter().find(|e| e.0 == text);
        let cmd = match mapped {
            Some((_, id)) => match command(id) {
                Some(c) => Some(c),
                None => return Press::Off,
            },
            None => default_of(&k, m),
        };
        // a shortcut of one key (no Ctrl, no Alt) while they are off: nothing, but the letter of an element typed into the focused atom
        if !self.single_keys
            && m & (CTRL | ALT) == 0
            && let Some(c) = cmd
            && !(focus && c.id.starts_with("element."))
        {
            return Press::Off;
        }
        match (mapped, cmd) {
            (Some(_), Some(c)) => Press::As(c.key, c.mods),
            _ => Press::Same,
        }
    }

    /// The chords that reach, now, the command whose default chord is the text `key` (`Shift+W`, `1`, `+`, `Alt+O`: as the menus
    /// and the help write a key), as `live` gives them: a shortcut of one key is none of them while those are off. `None` when
    /// `key` is the default chord of no command (`Del`, `Ctrl+C`: not a key of the map), and when the settings say nothing
    /// about that command: the text then stands as it is written.
    pub fn moved(&self, key: &str) -> Option<Vec<String>> {
        self.moved_typed(key, false)
    }

    /// `moved` for the menu of the atom that has the keyboard focus (`typed`): the letter of an element is the text typed into
    /// that atom and stays on while the shortcuts of one key are off (`resolve`), so it is still shown there.
    fn moved_typed(&self, key: &str, typed: bool) -> Option<Vec<String>> {
        if self.untouched() {
            return None;
        }
        let (k, m) = parse_chord(key)?;
        let cmd = default_of(&k, m)?;
        let now = if typed && cmd.id.starts_with("element.") {
            self.chords(cmd)
        } else {
            self.live(cmd)
        };
        let defaults = Shortcuts::default().chords(cmd);
        (now != defaults).then_some(now)
    }

    /// Rewrites the `key` of every item of a menu (and of its `children`) that the settings changed: the first chord that
    /// reaches the command now, or no `key` at all when the command has none (a key the map took away, a shortcut of one key
    /// while those are off). Items whose key the settings do not touch stay byte for byte. `typed`: the menu is of the atom
    /// that has the keyboard focus, where the letter of an element stays on.
    pub fn relabel(&self, items: &mut [Value], typed: bool) {
        if self.untouched() {
            return;
        }
        for item in items {
            let moved = item
                .get("key")
                .and_then(Value::as_str)
                .and_then(|k| self.moved_typed(k, typed));
            if let (Some(now), Some(o)) = (moved, item.as_object_mut()) {
                match now.first() {
                    Some(chord) => o.insert("key".into(), Value::from(chord.as_str())),
                    None => o.remove("key"),
                };
            }
            if let Some(kids) = item.get_mut("children").and_then(Value::as_array_mut) {
                self.relabel(kids, typed);
            }
        }
    }

    /// A tooltip (the title of a button) with the keys the settings changed: each part in parentheses that is the default chord
    /// of a command whose keys changed (`Select and move (V)`) says the chords that reach the command now, with a comma between
    /// them, or is left out (with the space before it) when the command has no key (a shortcut of one key while those are off
    /// is no key). Anything else, and every text when the settings leave the keys alone, stays as written.
    pub fn retitle(&self, text: &str) -> String {
        if self.untouched() {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(open) = rest.find('(') {
            let Some(len) = rest[open..].find(')') else {
                break;
            };
            let inner = &rest[open + 1..open + len];
            match self.moved(inner) {
                Some(now) if now.is_empty() => {
                    out.push_str(rest[..open].strip_suffix(' ').unwrap_or(&rest[..open]));
                }
                Some(now) => {
                    out.push_str(&rest[..=open]);
                    out.push_str(&now.join(", "));
                    out.push(')');
                }
                None => out.push_str(&rest[..open + len + 1]),
            }
            rest = &rest[open + len + 1..];
        }
        out.push_str(rest);
        out
    }

    /// The list for the page and the help: `{"single_keys":bool,"reserved":[chord],"commands":[{"id","default":[chord],"keys":[chord]}]}`,
    /// the commands in the order of the table; `keys` are the chords that reach the command now.
    pub fn json(&self) -> String {
        let list = |v: Vec<String>| {
            let q: Vec<String> = v
                .iter()
                .map(|t| Value::from(t.as_str()).to_string())
                .collect();
            format!("[{}]", q.join(","))
        };
        let rows: Vec<String> = COMMANDS
            .iter()
            .map(|c| {
                format!(
                    r#"{{"id":"{}","default":{},"keys":{}}}"#,
                    c.id,
                    list(Shortcuts::default().chords(c)),
                    list(self.chords(c))
                )
            })
            .collect();
        format!(
            r#"{{"single_keys":{},"reserved":{},"commands":[{}]}}"#,
            self.single_keys,
            list(RESERVED.iter().map(|r| r.to_string()).collect()),
            rows.join(",")
        )
    }
}

#[cfg(test)]
mod key_name_tests {
    use super::*;

    #[test]
    fn a_digit_row_that_types_symbols_still_gives_the_digit_keys() {
        // AZERTY: `&` `é` `"` unshifted, the digits with Shift
        for (typed, code, digit) in [
            ("&", "Digit1", "1"),
            ("é", "Digit2", "2"),
            ("\"", "Digit3", "3"),
        ] {
            assert_eq!(key_name(typed, code, 0, true), (digit.to_string(), 0));
            assert_eq!(
                key_name(digit, code, SHIFT, true),
                (digit.to_string(), 0),
                "the digit typed with Shift is the plain digit"
            );
        }
    }

    #[test]
    fn the_us_layout_is_what_it_was() {
        assert_eq!(key_name("1", "Digit1", 0, true), ("1".to_string(), 0));
        assert_eq!(
            key_name("^", "Digit6", SHIFT, true),
            ("6".to_string(), SHIFT),
            "Shift+6 types ^ and is the sixth ring key"
        );
        assert_eq!(
            key_name("#", "Digit3", SHIFT, true),
            ("3".to_string(), SHIFT)
        );
        assert_eq!(
            key_name("¢", "Digit4", ALT, true),
            ("4".to_string(), ALT),
            "Alt+4 types a symbol on a Mac"
        );
        assert_eq!(key_name("µ", "KeyM", ALT, true), ("m".to_string(), ALT));
        assert_eq!(key_name("m", "KeyM", 0, true), ("m".to_string(), 0));
        assert_eq!(key_name("M", "KeyM", SHIFT, true), ("M".to_string(), SHIFT));
    }

    #[test]
    fn the_bracket_keys_with_alt_are_the_physical_keys() {
        // a Mac: Option+[ types a left curly quote, Option+] a right one, with Shift the closing ones
        for (typed, code, name) in [
            ("\u{201c}", "BracketLeft", "["),
            ("\u{2018}", "BracketRight", "]"),
        ] {
            assert_eq!(key_name(typed, code, ALT, false), (name.to_string(), ALT));
        }
        assert_eq!(
            key_name("\u{201d}", "BracketLeft", ALT | SHIFT, false),
            ("[".to_string(), ALT | SHIFT)
        );
        // a bracket or a brace the layout typed is kept (an Italian Mac types `[` with Option on that key; a layout may type `]` there)
        assert_eq!(
            key_name("[", "BracketLeft", ALT, false),
            ("[".to_string(), ALT)
        );
        assert_eq!(
            key_name("]", "BracketLeft", ALT, false),
            ("]".to_string(), ALT)
        );
        assert_eq!(
            key_name("{", "BracketLeft", ALT | SHIFT, false),
            ("{".to_string(), ALT | SHIFT)
        );
        // without Alt the key is what it types (the step field and the proposal read `[` and `]`), and Ctrl keeps the typed key
        assert_eq!(
            key_name("\u{e8}", "BracketLeft", 0, false),
            ("\u{e8}".to_string(), 0)
        );
        assert_eq!(
            key_name("\u{201c}", "BracketLeft", ALT | CTRL, false),
            ("\u{201c}".to_string(), ALT | CTRL)
        );
    }

    #[test]
    fn the_equal_sign_typed_with_shift_on_a_digit_key_is_kept() {
        // Italian and German layouts: Shift+0
        assert_eq!(
            key_name("=", "Digit0", SHIFT, true),
            ("=".to_string(), SHIFT)
        );
        assert_eq!(key_name("=", "Equal", 0, true), ("=".to_string(), 0));
        // a sign on a digit key of AZERTY keeps its meaning (`-` is the minus key, not the digit 6)
        assert_eq!(key_name("-", "Digit6", 0, true), ("-".to_string(), 0));
    }

    #[test]
    fn a_character_typed_with_altgr_is_the_character_and_not_the_digit_key() {
        // German: AltGr+8 types `[`. Linux and one browser on Windows say AltGr alone, another browser adds Ctrl and Alt
        for held in [ALTGR, ALTGR | CTRL | ALT] {
            assert_eq!(key_name("[", "Digit8", held, false), ("[".to_string(), 0));
            assert_eq!(key_name("€", "Digit5", held, false), ("€".to_string(), 0));
            assert_eq!(key_name("@", "KeyQ", held, false), ("@".to_string(), 0));
            assert_eq!(
                key_name("{", "BracketLeft", held | SHIFT, false),
                ("{".to_string(), SHIFT),
                "Italian: AltGr+Shift+e-grave"
            );
            // a field sends no code: the same
            assert_eq!(key_name("]", "", held, false), ("]".to_string(), 0));
        }
        // AltGr that types a plain letter or digit, or a named key: as if it were not held
        assert_eq!(key_name("z", "KeyZ", ALTGR, false), ("z".to_string(), 0));
        assert_eq!(
            key_name("z", "KeyZ", ALTGR | CTRL | ALT, false),
            ("z".to_string(), CTRL | ALT)
        );
        assert_eq!(
            key_name("Enter", "Enter", ALTGR, false),
            ("Enter".to_string(), 0)
        );
        // and the press says nothing of the digit row: a German layout is not taken for AZERTY
        assert_eq!(digit_row_symbols("[", "Digit8", ALTGR), None);
        assert_eq!(digit_row_symbols("&", "Digit1", 0), Some(true));
    }

    #[test]
    fn the_quick_find_keys_of_a_browser_are_kept_from_it_on_the_drawing() {
        assert!(browser_find_key("'", 0));
        assert!(browser_find_key("/", 0));
        assert!(
            browser_find_key("/", SHIFT),
            "a layout that types / with Shift"
        );
        assert!(!browser_find_key("/", CTRL));
        assert!(!browser_find_key("'", ALT));
        for other in ["a", "1", "?", "Enter", " ", "F3", ""] {
            assert!(!browser_find_key(other, 0), "{other}");
        }
    }

    #[test]
    fn ctrl_and_the_fields_keep_the_typed_key() {
        assert_eq!(key_name("z", "KeyZ", CTRL, true), ("z".to_string(), CTRL));
        assert_eq!(key_name("&", "Digit1", CTRL, true), ("&".to_string(), CTRL));
        assert_eq!(
            key_name("&", "", 0, true),
            ("&".to_string(), 0),
            "a text field sends no code"
        );
        assert_eq!(
            key_name("Enter", "Enter", 0, true),
            ("Enter".to_string(), 0)
        );
        assert_eq!(
            key_name("ArrowLeft", "ArrowLeft", ALT, true),
            ("ArrowLeft".to_string(), ALT)
        );
        assert_eq!(
            key_name("a", "Digit", 0, true),
            ("a".to_string(), 0),
            "a code that names no digit key"
        );
    }

    #[test]
    fn a_sign_typed_with_altgr_is_the_plain_sign() {
        let ca = CTRL | ALT;
        // the backslash of a German keyboard (AltGr and the key right of 0), of AZERTY (AltGr+8), of a Spanish one (AltGr and
        // the key left of 1): Windows reports AltGr as Ctrl with Alt
        for code in ["Minus", "Digit8", "Backquote", "IntlBackslash"] {
            for symbols in [false, true] {
                assert_eq!(
                    key_name("\\", code, ca, symbols),
                    ("\\".to_string(), 0),
                    "{code}"
                );
            }
        }
        assert_eq!(key_name("=", "Digit0", ca, false), ("=".to_string(), 0));
        assert_eq!(
            key_name("+", "Digit1", ca | SHIFT, false),
            ("+".to_string(), SHIFT),
            "Shift stays: the sign says it"
        );
        // on the sign's own key Ctrl with Alt is a chord of the key map, as it was
        for (key, code) in [
            ("\\", "Backslash"),
            ("=", "Equal"),
            ("+", "Equal"),
            ("+", "NumpadAdd"),
            ("-", "Minus"),
            (",", "Comma"),
            (".", "Period"),
        ] {
            assert_eq!(key_name(key, code, ca, false), (key.to_string(), ca));
        }
        // what is no sign of the table, a press without a physical key (a text field) and Ctrl alone are as they were
        assert_eq!(key_name("@", "KeyQ", ca, false), ("@".to_string(), ca));
        assert_eq!(key_name("[", "Digit8", ca, false), ("[".to_string(), ca));
        assert_eq!(key_name("\\", "", ca, false), ("\\".to_string(), ca));
        assert_eq!(
            key_name("\\", "Minus", CTRL, false),
            ("\\".to_string(), CTRL)
        );
        assert_eq!(key_name("h", "KeyH", ca, false), ("h".to_string(), ca));
    }

    #[test]
    fn a_typed_digit_with_shift_is_the_plain_digit_only_after_the_layout_showed_symbols() {
        // the events of a US keyboard driven without a typed shift character (a test driver) keep the ring key
        assert_eq!(
            key_name("6", "Digit6", SHIFT, false),
            ("6".to_string(), SHIFT)
        );
        assert_eq!(key_name("6", "Digit6", SHIFT, true), ("6".to_string(), 0));
    }

    #[test]
    fn a_plain_press_of_a_digit_key_shows_the_layout() {
        assert_eq!(digit_row_symbols("&", "Digit1", 0), Some(true));
        assert_eq!(digit_row_symbols("é", "Digit2", 0), Some(true));
        assert_eq!(digit_row_symbols("1", "Digit1", 0), Some(false));
        assert_eq!(digit_row_symbols("1", "Digit1", SHIFT), None);
        assert_eq!(digit_row_symbols("&", "Digit1", ALT), None);
        assert_eq!(
            digit_row_symbols("-", "Digit6", 0),
            None,
            "a sign shows nothing"
        );
        assert_eq!(digit_row_symbols("a", "KeyA", 0), None);
        assert_eq!(digit_row_symbols("Dead", "Digit1", 0), None);
    }
}
