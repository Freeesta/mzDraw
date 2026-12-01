//! The palettes of the page and the export defaults: the objects `layout` and `export` of the settings file `mzdraw-settings/1`
//! (`docs/mzdraw-ui.md` §4-§5). Every group of actions is a palette that is docked on an edge of the page or floats over it.
//! Where each palette is, its orientation, its order along an edge, snapping and clamping are decided here; the page sends
//! the measured size of each palette and the pointer or key events on its handle, and paints the rectangles it gets back.
//!
//! A layout is a preset (chosen by the width of the viewport unless one is named) with the user's changes on top, one entry
//! per palette that differs; only the changes are written, so a file stays short and a new preset still applies to what the
//! user did not move. Keys and palette ids this version does not know are kept and written back.

use crate::doc::Writer;
use crate::tool_groups::{rows_for, Group, Heads, Slot, SLOTS};
use serde_json::Value;

/// An edge of the page a palette is docked on, or none (`Float`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dock {
    Left,
    Right,
    Top,
    Bottom,
    Float,
}

impl Dock {
    pub fn name(self) -> &'static str {
        match self {
            Dock::Left => "left",
            Dock::Right => "right",
            Dock::Top => "top",
            Dock::Bottom => "bottom",
            Dock::Float => "float",
        }
    }

    fn parse(s: &str) -> Option<Dock> {
        [
            Dock::Left,
            Dock::Right,
            Dock::Top,
            Dock::Bottom,
            Dock::Float,
        ]
        .into_iter()
        .find(|d| d.name() == s)
    }

    /// A palette docked at the top or the bottom is a row; left or right, a column.
    fn horizontal(self) -> Option<bool> {
        match self {
            Dock::Top | Dock::Bottom => Some(true),
            Dock::Left | Dock::Right => Some(false),
            Dock::Float => None,
        }
    }
}

/// The built-in layouts, by the width of the viewport: `desktop` from 900 px, `tablet` from 600 px, `phone` below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Desktop,
    Tablet,
    Phone,
}

impl Preset {
    pub fn name(self) -> &'static str {
        match self {
            Preset::Desktop => "desktop",
            Preset::Tablet => "tablet",
            Preset::Phone => "phone",
        }
    }

    fn parse(s: &str) -> Option<Preset> {
        [Preset::Desktop, Preset::Tablet, Preset::Phone]
            .into_iter()
            .find(|p| p.name() == s)
    }

    pub fn for_width(w: f64) -> Preset {
        if w >= 900.0 {
            Preset::Desktop
        } else if w >= 600.0 {
            Preset::Tablet
        } else {
            Preset::Phone
        }
    }
}

/// `v` kept between `lo` and `hi` (`lo <= hi`); NaN gives `lo`. Not `f64::clamp`, whose check of its bounds links the
/// formatting of floats into the module, which is a lot of `.wasm` for a bound check (`tools/build_site.sh` prints the real size).
fn within(v: f64, lo: f64, hi: f64) -> f64 {
    // a NaN compares false both ways: it is taken as the low bound, never passed on
    if v.is_nan() || v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// The largest viewport side, in pixels: what the page sends is kept within it, so every position written stays within what
/// `Layout::read` takes (1e6).
const MAX_VIEW: f64 = 100_000.0;

/// A point of the page, or none when a coordinate is not a finite number.
fn point(x: f64, y: f64) -> Option<(f64, f64)> {
    (x.is_finite() && y.is_finite()).then(|| {
        (
            within(x, -MAX_VIEW, MAX_VIEW),
            within(y, -MAX_VIEW, MAX_VIEW),
        )
    })
}

/// The palettes of the page in their desktop place: id, edge, order along it, collapsed to its head.
pub const PALETTES: [(&str, Dock, u32, bool); 11] = [
    ("tools", Dock::Left, 1, false),
    ("file", Dock::Top, 1, false),
    ("history", Dock::Top, 2, false),
    ("edit", Dock::Top, 3, true),
    ("view", Dock::Top, 4, false),
    ("structure", Dock::Right, 1, false),
    ("style", Dock::Right, 2, false),
    ("data", Dock::Right, 3, true),
    ("annotation", Dock::Right, 4, true),
    ("check", Dock::Right, 5, false),
    ("keys", Dock::Right, 6, true),
];

/// The least width the canvas keeps beside the columns of the palettes, and the least height a cut palette is left (the line of its title, scrolling inside).
const MIN_CANVAS: f64 = 240.0;
const MIN_CUT: f64 = 24.0;

/// The height every palette taller than it is cut to so that the heights fit in `room` (the others keep theirs), never below
/// `MIN_CUT`: the water level of the heights.
fn water_level(hs: &[f64], room: f64) -> f64 {
    let mut s: Vec<f64> = hs.to_vec();
    crate::m::sort_by(&mut s, |a, b| a < b);
    let (mut left, mut n) = (room, s.len() as f64);
    for v in s {
        if v * n <= left {
            left -= v;
            n -= 1.0;
        } else {
            break;
        }
    }
    if n == 0.0 {
        f64::MAX
    } else {
        (left / n).floor().max(MIN_CUT)
    }
}

/// The palettes of the layouts before the general tools palette: their tools are groups of `tools` now (`tool_groups`). A stored
/// layout that names them is read as the new default for the tools, with the note `draw2.layout.migrated`.
pub const LEGACY: [&str; 5] = ["bonds", "rings", "atoms", "charges", "objects"];

const SIDE: [&str; 6] = ["structure", "style", "data", "annotation", "check", "keys"];

/// One palette as it is: where, how and whether it shows. `x`, `y` are page pixels of a floating palette.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub id: String,
    pub dock: Dock,
    pub order: u32,
    pub x: f64,
    pub y: f64,
    pub horizontal: bool,
    pub collapsed: bool,
    pub hidden: bool,
}

/// The palettes of a preset.
pub fn preset(p: Preset) -> Vec<Palette> {
    PALETTES
        .iter()
        .map(|&(id, dock, order, collapsed)| {
            let side = SIDE.contains(&id);
            // a phone docks the tools in a second row at the top; tablet and phone hide the side groups (a drawer)
            let (dock, order) = match (p, dock) {
                (Preset::Phone, Dock::Left) => (Dock::Top, order + 10),
                _ => (dock, order),
            };
            Palette {
                id: id.to_string(),
                dock,
                order,
                x: 0.0,
                y: 0.0,
                horizontal: dock.horizontal().unwrap_or(false),
                collapsed,
                hidden: side && p != Preset::Desktop,
            }
        })
        .collect()
}

/// What the user changed of one palette, field by field, over the place its preset gives it. Kept apart from the preset, so a
/// change reads the same whatever preset the width of the viewport picks.
#[derive(Clone, Debug, Default, PartialEq)]
struct Change {
    id: String,
    dock: Option<Dock>,
    order: Option<u32>,
    at: Option<(f64, f64)>,
    horizontal: Option<bool>,
    collapsed: Option<bool>,
    hidden: Option<bool>,
    /// Keys of the entry this version does not know, as JSON text, written back as read.
    unknown: Vec<(String, String)>,
}

impl Change {
    fn apply(&self, p: &mut Palette) {
        p.dock = self.dock.unwrap_or(p.dock);
        p.order = self.order.unwrap_or(p.order);
        (p.x, p.y) = self.at.unwrap_or((p.x, p.y));
        p.horizontal = p
            .dock
            .horizontal()
            .or(self.horizontal)
            .unwrap_or(p.horizontal);
        p.collapsed = self.collapsed.unwrap_or(p.collapsed);
        p.hidden = self.hidden.unwrap_or(p.hidden);
    }
}

/// A palette laid out: its rectangle in page pixels and how to paint it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub dock: Dock,
    pub horizontal: bool,
    pub collapsed: bool,
    pub hidden: bool,
    /// The height was cut to fit the column (the palette scrolls inside); the page puts `h` as its maximum height.
    pub capped: bool,
}

/// A palette held by the pointer or moved by the keyboard: where the grab is on it and the palette as it was before.
#[derive(Clone, Debug)]
struct Grab {
    id: String,
    dx: f64,
    dy: f64,
    start: Palette,
    /// Held by a pointer (not a keyboard move): a key does not take it over.
    pointer: bool,
    /// Where the pointer landed, in page pixels.
    from: (f64, f64),
    /// The pointer has gone farther than `DRAG_START` from where it landed (a keyboard move counts as moved): until then the
    /// palette stays where it is, and a release is a click, not a move.
    moved: bool,
}

/// How far in pixels a pointer goes from where it landed on a handle before it drags the palette; a click with a little
/// jitter is a click.
pub const DRAG_START: f64 = 4.0;

/// The layout: a preset (`None`: chosen by the width of the viewport) and the user's changes, by palette.
#[derive(Clone, Debug)]
pub struct Layout {
    pub preset: Option<Preset>,
    /// Distance in pixels under which a palette snaps to an edge or to another palette.
    pub snap: f64,
    /// Every palette hidden at once (the key `\`), to see the whole canvas.
    pub all_hidden: bool,
    /// What the user changed, by palette; a palette in its preset place has no entry.
    changed: Vec<Change>,
    /// Entries of palettes this version does not know and keys of the object it does not know, as JSON text.
    unknown_entries: Vec<String>,
    unknown_keys: Vec<(String, String)>,
    /// The face of each group of the tools palette: the member used last (`tool_groups`); and the faces of groups this version
    /// does not know, as JSON text.
    heads: Heads,
    unknown_heads: Vec<(String, String)>,
    /// `slots_json` for the faces it was written with: a layout runs on every frame of a drag, the faces change rarely.
    slots_cache: Option<(Heads, String)>,
    /// The layout read had palettes of the layouts before the general tools palette: they were dropped and the tools take their
    /// default place (the page says so once, with `draw2.layout.migrated`).
    pub migrated: bool,
    /// The viewport and the sizes of the palettes the page measured last.
    view: (f64, f64),
    sizes: Vec<(String, f64, f64)>,
    grab: Option<Grab>,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            preset: None,
            snap: 12.0,
            all_hidden: false,
            changed: Vec::new(),
            unknown_entries: Vec::new(),
            unknown_keys: Vec::new(),
            heads: Heads::default(),
            unknown_heads: Vec::new(),
            slots_cache: None,
            migrated: false,
            view: (1280.0, 800.0),
            sizes: Vec::new(),
            grab: None,
        }
    }
}

impl PartialEq for Layout {
    /// Two layouts are the same when they write the same settings.
    fn eq(&self, o: &Self) -> bool {
        self.to_text() == o.to_text()
    }
}

const ERR: &str = "error.draw2.layout";

impl Layout {
    /// Takes the settings of another layout and keeps what the page measured (the viewport and the sizes).
    pub fn replace(&mut self, other: Layout) {
        let (view, sizes) = (self.view, std::mem::take(&mut self.sizes));
        *self = Layout {
            view,
            sizes,
            ..other
        };
    }

    /// The preset in use.
    pub fn current(&self) -> Preset {
        self.preset.unwrap_or(Preset::for_width(self.view.0))
    }

    /// Every palette as it is now: the preset with the user's changes.
    pub fn palettes(&self) -> Vec<Palette> {
        let mut all = preset(self.current());
        for c in &self.changed {
            if let Some(p) = all.iter_mut().find(|p| p.id == c.id) {
                c.apply(p);
            }
        }
        all
    }

    fn palette(&self, id: &str) -> Option<Palette> {
        self.palettes().into_iter().find(|p| p.id == id)
    }

    /// Keeps what differs between a palette and its preset place, or forgets the change when there is no difference.
    fn put(&mut self, p: Palette) {
        let Some(b) = preset(self.current()).into_iter().find(|b| b.id == p.id) else {
            return;
        };
        let differs = |x: bool| x.then_some(());
        let float = p.dock == Dock::Float;
        let c = Change {
            id: p.id.clone(),
            dock: differs(p.dock != b.dock).map(|_| p.dock),
            order: differs(!float && p.order != b.order).map(|_| p.order),
            at: float.then_some((p.x, p.y)),
            horizontal: float.then_some(p.horizontal),
            collapsed: differs(p.collapsed != b.collapsed).map(|_| p.collapsed),
            hidden: differs(p.hidden != b.hidden).map(|_| p.hidden),
            unknown: (self.changed.iter().find(|x| x.id == p.id))
                .map_or(Vec::new(), |x| x.unknown.clone()),
        };
        self.changed.retain(|x| x.id != p.id);
        if c != (Change {
            id: p.id,
            ..Default::default()
        }) {
            self.changed.push(c);
        }
    }

    /// Reads the `layout` object of a settings file; a value of the wrong kind is refused with `error.draw2.layout`.
    pub fn read(v: &Value) -> Result<Layout, &'static str> {
        let o = v.as_object().ok_or(ERR)?;
        let mut l = Layout::default();
        for (k, x) in o {
            match k.as_str() {
                "preset" => {
                    let s = x.as_str().ok_or(ERR)?;
                    l.preset = if s == "auto" {
                        None
                    } else {
                        Some(Preset::parse(s).ok_or(ERR)?)
                    };
                }
                "snap" => l.snap = x.as_f64().filter(|s| (0.0..=64.0).contains(s)).ok_or(ERR)?,
                "all_hidden" => l.all_hidden = x.as_bool().ok_or(ERR)?,
                "heads" => {
                    for (g, m) in x.as_object().ok_or(ERR)? {
                        if Group::named(g).is_none() {
                            l.unknown_heads.push((g.clone(), m.to_string()));
                        } else {
                            l.heads.set(g, m.as_str().ok_or(ERR)?)?;
                        }
                    }
                }
                "palettes" => {
                    for e in x.as_array().ok_or(ERR)? {
                        let id = e.get("id").and_then(Value::as_str).ok_or(ERR)?;
                        // a palette of the layouts before the general tools palette: its tools are groups of `tools` now
                        if LEGACY.contains(&id) {
                            l.migrated = true;
                            continue;
                        }
                        if PALETTES.iter().all(|p| p.0 != id) {
                            l.unknown_entries.push(e.to_string());
                            continue;
                        }
                        let entry = e.as_object().ok_or(ERR)?;
                        let mut c = Change {
                            id: id.to_string(),
                            ..Default::default()
                        };
                        let (mut x, mut y) = (None, None);
                        for (f, v) in entry {
                            let num = || {
                                v.as_f64()
                                    .filter(|n| n.is_finite() && n.abs() <= 1e6)
                                    .ok_or(ERR)
                            };
                            match f.as_str() {
                                "dock" => {
                                    c.dock = Some(Dock::parse(v.as_str().ok_or(ERR)?).ok_or(ERR)?)
                                }
                                "order" => {
                                    c.order =
                                        Some(v.as_u64().filter(|n| *n <= 1000).ok_or(ERR)? as u32)
                                }
                                "x" => x = Some(num()?),
                                "y" => y = Some(num()?),
                                "orient" => {
                                    c.horizontal = Some(match v.as_str() {
                                        Some("h") => true,
                                        Some("v") => false,
                                        _ => return Err(ERR),
                                    })
                                }
                                "collapsed" => c.collapsed = Some(v.as_bool().ok_or(ERR)?),
                                "hidden" => c.hidden = Some(v.as_bool().ok_or(ERR)?),
                                "id" => {}
                                _ => c.unknown.push((f.clone(), v.to_string())),
                            }
                        }
                        if c.dock == Some(Dock::Float) {
                            c.at = Some((x.unwrap_or(0.0), y.unwrap_or(0.0)));
                            c.horizontal = Some(c.horizontal.unwrap_or(false));
                        } else {
                            c.horizontal = None;
                        }
                        l.changed.retain(|o| o.id != c.id);
                        l.changed.push(c);
                    }
                }
                _ => l.unknown_keys.push((k.clone(), x.to_string())),
            }
        }
        // the old tools palette could be collapsed to its head; the general one never is
        if l.migrated {
            for c in l.changed.iter_mut().filter(|c| c.id == "tools") {
                c.collapsed = None;
            }
            l.changed.retain(|c| {
                *c != Change {
                    id: c.id.clone(),
                    ..Default::default()
                }
            });
        }
        Ok(l)
    }

    /// The `layout` object as JSON text: what was kept unknown, the preset, the snap distance and the changes only. `None`
    /// for a layout with nothing to say (no file grows a `layout` it does not need).
    pub fn to_text(&self) -> Option<String> {
        let mut o = Writer("{".into());
        for (k, v) in &self.unknown_keys {
            o.raw(k, v);
        }
        if let Some(p) = self.preset {
            o.text("preset", p.name());
        }
        if self.snap != 12.0 {
            o.num("snap", self.snap);
        }
        if self.all_hidden {
            o.raw("all_hidden", "true");
        }
        if !self.heads.is_empty() || !self.unknown_heads.is_empty() {
            let mut h = Writer("{".into());
            for (g, m) in self.heads.entries() {
                h.text(g, m);
            }
            for (g, m) in &self.unknown_heads {
                h.raw(g, m);
            }
            o.raw("heads", &(h.0 + "}"));
        }
        let mut list: Vec<String> = Vec::new();
        for c in &self.changed {
            let mut e = Writer("{".into());
            e.text("id", &c.id);
            if let Some(d) = c.dock {
                e.text("dock", d.name());
            }
            if let Some(n) = c.order {
                e.int("order", n as i64);
            }
            if let Some((x, y)) = c.at {
                e.num("x", x);
                e.num("y", y);
            }
            if let Some(h) = c.horizontal {
                e.text("orient", if h { "h" } else { "v" });
            }
            if let Some(b) = c.collapsed {
                e.raw("collapsed", if b { "true" } else { "false" });
            }
            if let Some(b) = c.hidden {
                e.raw("hidden", if b { "true" } else { "false" });
            }
            for (k, v) in &c.unknown {
                e.raw(k, v);
            }
            list.push(e.0 + "}");
        }
        list.extend(self.unknown_entries.iter().cloned());
        if !list.is_empty() {
            o.raw("palettes", &format!("[{}]", list.join(",")));
        }
        (o.0.len() > 1).then(|| o.0 + "}")
    }

    /// One setting, as `--set layout.<key>=<value>` gives it: `preset` (`auto`, `desktop`, `tablet`, `phone`), `snap`, or
    /// `reset`. The error is an i18n key and changes nothing.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        let v = value.trim();
        match key {
            "preset" if v == "auto" => self.preset = None,
            "preset" => self.preset = Some(Preset::parse(v).ok_or(ERR)?),
            "snap" => {
                self.snap = v
                    .parse()
                    .ok()
                    .filter(|s| (0.0..=64.0).contains(s))
                    .ok_or(ERR)?
            }
            "reset" => self.reset(),
            // the face of a group of the tools palette: `heads.bonds=bond:wavy`
            k if k.starts_with("heads.") => {
                self.heads.set(&k["heads.".len()..], v)?;
            }
            _ => return Err("error.draw2.set"),
        }
        Ok(())
    }

    /// Back to the preset: every change forgotten, every palette shown.
    pub fn reset(&mut self) {
        self.changed.clear();
        self.all_hidden = false;
        self.heads.clear();
        self.grab = None;
    }

    /// Lays the palettes out in a viewport of `w` x `h` pixels, with the sizes the page measured (`id`, width, height; a
    /// palette not measured yet counts as 44 x 44). Docked palettes line up along their edge in their order, wrapping to a
    /// new row or column when the edge is full; the top and bottom rows span the width, the columns fill what is between.
    /// A floating palette is kept inside the viewport. Returns every palette, hidden ones too, and the free area left for
    /// the canvas (x, y, width, height).
    ///
    /// No two shown palettes overlap while the columns can hold them (even with the side groups cut to the line of their title). A floating
    /// palette that finds no free place on the page (neither beside its neighbours nor on the 8 px grid, nor by putting all the floating
    /// palettes again from the top left) is laid out in the right column, as a docked one, for as long as the viewport leaves it no place; its
    /// stored place is untouched, so it floats again where it was when there is room.
    pub fn arrange(
        &mut self,
        w: f64,
        h: f64,
        sizes: &[(String, f64, f64)],
    ) -> (Vec<Rect>, [f64; 4]) {
        let mut forced: Vec<String> = Vec::new();
        loop {
            let (out, area, failed) = self.arrange_with(w, h, sizes, &forced);
            let more: Vec<String> = failed
                .into_iter()
                .filter(|id| !forced.contains(id))
                .collect();
            if more.is_empty() {
                return (out, area);
            }
            forced.extend(more);
        }
    }

    /// `arrange` with the palettes of `forced` laid out in the right column; also the floating palettes that found no place.
    fn arrange_with(
        &mut self,
        w: f64,
        h: f64,
        sizes: &[(String, f64, f64)],
        forced: &[String],
    ) -> (Vec<Rect>, [f64; 4], Vec<String>) {
        let dock_of = |p: &Palette| {
            if forced.contains(&p.id) {
                Dock::Right
            } else {
                p.dock
            }
        };
        // a viewport that is not a finite number keeps the last one; any other is kept between 1 and MAX_VIEW pixels
        let (w, h) = match point(w, h) {
            Some((w, h)) => (within(w, 1.0, MAX_VIEW), within(h, 1.0, MAX_VIEW)),
            None => self.view,
        };
        self.view = (w, h);
        if !sizes.is_empty() {
            self.sizes = sizes.to_vec();
        }
        let size = |id: &str| {
            self.sizes
                .iter()
                .find(|s| s.0 == id)
                .map_or((44.0, 44.0), |s| (within(s.1, 0.0, w), within(s.2, 0.0, h)))
        };
        let mut all = self.palettes();
        crate::m::sort_by(&mut all, |a, b| (a.order, &a.id) < (b.order, &b.id));
        let shown = |p: &Palette| !p.hidden && !self.all_hidden;
        let mut out: Vec<Rect> = Vec::new();
        let rect = |p: &Palette, x: f64, y: f64, (pw, ph): (f64, f64)| Rect {
            id: p.id.clone(),
            x,
            y,
            w: pw,
            h: ph,
            dock: dock_of(p),
            horizontal: p.horizontal,
            collapsed: p.collapsed,
            hidden: !shown(p),
            capped: false,
        };
        // rows: the top from the top down, the bottom from the bottom up
        let row = |edge: Dock, out: &mut Vec<Rect>| -> f64 {
            let (mut x, mut used, mut line) = (0.0, 0.0, 0.0f64);
            for p in all.iter().filter(|p| dock_of(p) == edge && shown(p)) {
                let s = size(&p.id);
                if x > 0.0 && x + s.0 > w {
                    (x, used, line) = (0.0, used + line, 0.0);
                }
                let y = if edge == Dock::Top {
                    used
                } else {
                    h - used - s.1
                };
                out.push(rect(p, x, y, s));
                x += s.0;
                line = line.max(s.1);
            }
            used + line
        };
        let top = row(Dock::Top, &mut out);
        let bottom = row(Dock::Bottom, &mut out).min(h - top);
        // a column packs its palettes top down and wraps into a further column when the edge is full; where a further column would
        // leave the canvas less than MIN_CANVAS (or push the columns of the two sides onto each other), the column stays one and the
        // side palettes that do not fit are cut to the room left, each scrolling inside itself: no two palettes ever overlap
        let column = |edge: Dock, other: f64, out: &mut Vec<Rect>| -> f64 {
            let list: Vec<&Palette> = all
                .iter()
                .filter(|p| dock_of(p) == edge && shown(p))
                .collect();
            let room = (h - top - bottom).max(0.0);
            let pack = |hs: &[f64]| -> (Vec<(f64, f64)>, f64) {
                let (mut y, mut used, mut line) = (top, 0.0, 0.0f64);
                let mut at = Vec::new();
                for (p, ph) in list.iter().zip(hs) {
                    let pw = size(&p.id).0;
                    if y > top && y + ph > h - bottom {
                        (y, used, line) = (top, used + line, 0.0);
                    }
                    at.push((used, y));
                    y += ph;
                    line = line.max(pw);
                }
                (at, used + line)
            };
            let mut hs: Vec<f64> = list.iter().map(|p| size(&p.id).1).collect();
            let (_, width) = pack(&hs);
            let mut capped = vec![false; hs.len()];
            if width + other > w - MIN_CANVAS && hs.iter().sum::<f64>() > room {
                let squeeze: Vec<bool> =
                    list.iter().map(|p| SIDE.contains(&p.id.as_str())).collect();
                let fixed: f64 = hs.iter().zip(&squeeze).filter(|x| !x.1).map(|x| *x.0).sum();
                let cuttable: Vec<f64> = hs
                    .iter()
                    .zip(&squeeze)
                    .filter(|x| *x.1)
                    .map(|x| *x.0)
                    .collect();
                let level = water_level(&cuttable, room - fixed);
                for ((ph, c), s) in hs.iter_mut().zip(capped.iter_mut()).zip(&squeeze) {
                    if *s && *ph > level {
                        (*ph, *c) = (level, true);
                    }
                }
            }
            let (at, width) = pack(&hs);
            for (i, p) in list.iter().enumerate() {
                let (pw, _) = size(&p.id);
                let (used, y) = at[i];
                let x = if edge == Dock::Left {
                    used
                } else {
                    w - used - pw
                };
                let mut r = rect(p, x, y, (pw, hs[i]));
                r.capped = capped[i];
                out.push(r);
            }
            width
        };
        let left = column(Dock::Left, 0.0, &mut out);
        let right = column(Dock::Right, left, &mut out).min(w - left);
        // a floating palette stays where it was dropped, inside the viewport; where that lies over another palette it moves to the nearest
        // place beside it (flush against an edge of what it overlaps, else the nearest free spot of an 8 px grid) that is free, so that no two
        // palettes ever overlap. The largest go first (a small one finds a place between the others more easily). If some palette finds no
        // place that way, they are all put again in the first free spot from the top left, row by row.
        let held = self.grab.as_ref().map(|g| g.id.clone());
        let mut floats: Vec<&Palette> = all
            .iter()
            .filter(|p| dock_of(p) == Dock::Float && shown(p))
            .collect();
        floats.sort_by(|a, b| {
            let (sa, sb) = (size(&a.id), size(&b.id));
            (sb.0 * sb.1).total_cmp(&(sa.0 * sa.1))
        });
        let hits = |s: (f64, f64), x: f64, y: f64, out: &[Rect]| {
            out.iter().any(|r| {
                !r.hidden
                    && x < r.x + r.w - 0.01
                    && r.x < x + s.0 - 0.01
                    && y < r.y + r.h - 0.01
                    && r.y < y + s.1 - 0.01
            })
        };
        // `scan`: the first free place from the top left instead of the nearest one; returns whether every palette found a free place
        let place = |scan: bool, out: &mut Vec<Rect>| -> Vec<String> {
            let mut failed: Vec<String> = Vec::new();
            for p in &floats {
                let s = size(&p.id);
                let (mx, my) = ((w - s.0).max(0.0), (h - s.1).max(0.0));
                let (x, y) = (within(p.x, 0.0, mx), within(p.y, 0.0, my));
                let (mut bx, mut by) = (x, y);
                // the palette in the hand follows the pointer wherever it is, over others too; it is placed when it is let go
                let free = held.as_deref() == Some(p.id.as_str()) || !hits(s, x, y, out);
                if !free || scan {
                    let mut best: Option<(f64, f64, f64)> = None;
                    if !scan {
                        let mut cands: Vec<(f64, f64)> =
                            vec![(0.0, 0.0), (mx, 0.0), (0.0, my), (mx, my)];
                        for r in out.iter().filter(|r| !r.hidden) {
                            for (cx, cy) in [
                                (r.x + r.w, y),
                                (r.x - s.0, y),
                                (x, r.y + r.h),
                                (x, r.y - s.1),
                                (r.x + r.w, r.y),
                                (r.x - s.0, r.y),
                                (r.x, r.y + r.h),
                                (r.x, r.y - s.1),
                            ] {
                                cands.push((within(cx, 0.0, mx), within(cy, 0.0, my)));
                            }
                        }
                        for (cx, cy) in cands {
                            let d = (cx - x) * (cx - x) + (cy - y) * (cy - y);
                            if best.is_none_or(|b| d < b.0) && !hits(s, cx, cy, out) {
                                best = Some((d, cx, cy));
                            }
                        }
                    }
                    if best.is_none() {
                        let mut gy = 0.0;
                        'rows: while gy <= my + 0.001 {
                            let mut gx = 0.0;
                            while gx <= mx + 0.001 {
                                let (cx, cy) = (gx.min(mx), gy.min(my));
                                let d = (cx - x) * (cx - x) + (cy - y) * (cy - y);
                                if !hits(s, cx, cy, out) {
                                    if scan {
                                        best = Some((d, cx, cy));
                                        break 'rows;
                                    }
                                    if best.is_none_or(|b| d < b.0) {
                                        best = Some((d, cx, cy));
                                    }
                                }
                                gx += 8.0;
                            }
                            gy += 8.0;
                        }
                    }
                    match best {
                        Some((_, cx, cy)) => (bx, by) = (cx, cy),
                        None => failed.push(p.id.clone()),
                    }
                }
                out.push(rect(p, bx, by, s));
            }
            failed
        };
        let docked = out.len();
        let mut failed = place(false, &mut out);
        if !failed.is_empty() {
            out.truncate(docked);
            failed = place(true, &mut out);
        }
        // a viewport too small for every edge to wrap in: the palettes overlap rather than leave it
        for r in out.iter_mut() {
            r.x = within(r.x, 0.0, (w - r.w).max(0.0));
            r.y = within(r.y, 0.0, (h - r.h).max(0.0));
        }
        for p in all.iter().filter(|p| !shown(p)) {
            out.push(rect(p, 0.0, 0.0, size(&p.id)));
        }
        // on a viewport smaller than its palettes the free area is empty, and it starts inside the viewport
        let area = [
            left.min(w),
            top.min(h),
            (w - left - right).max(0.0),
            (h - top - bottom).max(0.0),
        ];
        (out, area, failed)
    }

    /// The rectangle of a palette in the last layout.
    fn rect_of(&mut self, id: &str) -> Option<Rect> {
        let (w, h) = self.view;
        self.arrange(w, h, &[])
            .0
            .into_iter()
            .find(|r| r.id == id && !r.hidden)
    }

    /// The pointer lands on the handle of a palette at (`x`, `y`) page pixels. False when there is no such palette shown.
    pub fn press(&mut self, id: &str, x: f64, y: f64) -> bool {
        let (Some((x, y)), Some(r), Some(p)) = (point(x, y), self.rect_of(id), self.palette(id))
        else {
            return false;
        };
        self.grab = Some(Grab {
            id: id.to_string(),
            dx: x - r.x,
            dy: y - r.y,
            start: p,
            pointer: true,
            from: (x, y),
            moved: false,
        });
        true
    }

    /// The held palette follows the pointer, floating, snapped to the edges and lined up with the palettes it comes near.
    pub fn drag(&mut self, x: f64, y: f64) -> bool {
        let (Some((x, y)), Some(g)) = (point(x, y), self.grab.clone()) else {
            return false;
        };
        if !g.moved {
            // under the threshold nothing moves
            if (x - g.from.0).hypot(y - g.from.1) < DRAG_START {
                return false;
            }
            if let Some(held) = self.grab.as_mut() {
                held.moved = true;
            }
        }
        let Some(mut p) = self.palette(&g.id) else {
            return false;
        };
        let (pw, ph) = self.rect_of(&g.id).map_or((44.0, 44.0), |r| (r.w, r.h));
        let (nx, ny) = self.snapped(&g.id, x - g.dx, y - g.dy, pw, ph);
        p.dock = Dock::Float;
        (p.x, p.y) = (nx, ny);
        self.put(p);
        true
    }

    /// Snaps a palette of `pw` x `ph` at (`x`, `y`) to the edges of the viewport and to the sides of the other shown palettes
    /// within the snap distance (flush side by side, or aligned on the same line), then keeps it inside the viewport.
    fn snapped(&mut self, id: &str, x: f64, y: f64, pw: f64, ph: f64) -> (f64, f64) {
        let (w, h) = self.view;
        let (rects, _) = self.arrange(w, h, &[]);
        let s = self.snap;
        let near = |v: f64, targets: &[f64]| {
            targets
                .iter()
                .map(|t| (t, (v - t).abs()))
                .filter(|(_, d)| *d < s)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(t, _)| *t)
        };
        let mut xs = vec![0.0, w - pw];
        let mut ys = vec![0.0, h - ph];
        for r in rects.iter().filter(|r| r.id != id && !r.hidden) {
            xs.extend([r.x + r.w, r.x - pw, r.x, r.x + r.w - pw]);
            ys.extend([r.y + r.h, r.y - ph, r.y, r.y + r.h - ph]);
        }
        let nx = near(x, &xs).unwrap_or(x);
        let ny = near(y, &ys).unwrap_or(y);
        (
            within(nx, 0.0, (w - pw).max(0.0)),
            within(ny, 0.0, (h - ph).max(0.0)),
        )
    }

    /// The pointer lets go: a palette within the snap distance of an edge docks there, in the place along the edge that its
    /// position gives; else it stays where it floats.
    pub fn release(&mut self, x: f64, y: f64) -> bool {
        // a release that follows no drag is a click: nothing moved, nothing changes
        if self.grab.as_ref().is_some_and(|g| g.pointer && !g.moved) && point(x, y).is_some() {
            let far = self
                .grab
                .as_ref()
                .is_some_and(|g| (x - g.from.0).hypot(y - g.from.1) >= DRAG_START);
            if !far {
                self.grab = None;
                return false;
            }
        }
        // a release at a point that is not a number ends the grab where the palette was
        if point(x, y).is_none() {
            return match self.grab.take() {
                Some(g) => {
                    self.put(g.start);
                    true
                }
                None => false,
            };
        }
        if !self.drag(x, y) {
            return self.cancel();
        }
        // docked while it is still the one in the hand: the place it is judged at is where the pointer put it, not where it would be moved to
        if let Some(id) = self.grab.as_ref().map(|g| g.id.clone()) {
            self.dock_if_near(&id);
        }
        self.grab = None;
        true
    }

    /// Puts the held palette back where it was before the grab.
    /// False when nothing was moved (a click on the handle).
    pub fn cancel(&mut self) -> bool {
        match self.grab.take() {
            Some(g) if g.pointer && !g.moved => false,
            Some(g) => {
                self.put(g.start);
                true
            }
            None => false,
        }
    }

    /// The end of a keyboard move (the focus left the palette): the palette is let go where it is and, if that lies over another, placed
    /// beside it. A palette held by the pointer is the pointer's until it is let go.
    pub fn settle(&mut self) -> bool {
        if self.grab.as_ref().is_some_and(|g| !g.pointer) {
            self.grab = None;
            return true;
        }
        false
    }

    /// The edge a floating palette touches (within the snap distance), the nearest one first.
    fn touching(&mut self, id: &str) -> Option<Dock> {
        let r = self.rect_of(id)?;
        let (w, h) = self.view;
        let s = self.snap.max(1.0);
        [
            (Dock::Left, r.x),
            (Dock::Top, r.y),
            (Dock::Right, w - r.x - r.w),
            (Dock::Bottom, h - r.y - r.h),
        ]
        .into_iter()
        .filter(|(_, d)| *d < s)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(e, _)| e)
    }

    fn dock_if_near(&mut self, id: &str) {
        if let Some(edge) = self.touching(id) {
            self.dock_at(id, edge);
        }
    }

    /// Docks a palette on an edge, in the place its position along the edge gives, and numbers that edge again.
    fn dock_at(&mut self, id: &str, edge: Dock) {
        let Some(here) = self.rect_of(id) else { return };
        let (w, h) = self.view;
        let (rects, _) = self.arrange(w, h, &[]);
        // a full edge wraps into rows or columns: the place along the edge is (which row or column, from the edge out; where
        // along it), so the palettes of two columns are never interleaved
        let place = |r: &Rect| match edge {
            Dock::Left => (r.x, r.y),
            Dock::Right => (w - r.x - r.w, r.y),
            Dock::Top => (r.y, r.x),
            _ => (h - r.y - r.h, r.x),
        };
        let mut line: Vec<((f64, f64), String)> = rects
            .iter()
            .filter(|r| r.dock == edge && r.id != id && !r.hidden)
            .map(|r| (place(r), r.id.clone()))
            .collect();
        let (cross, along) = place(&here);
        line.push(((cross.max(0.0), along - 0.5), id.to_string()));
        crate::m::sort_by(&mut line, |a, b| {
            let (ca, cb) = ((a.0 .0).round(), (b.0 .0).round());
            ca < cb || (ca == cb && a.0 .1 < b.0 .1)
        });
        // the hidden palettes of the edge are numbered after the shown ones, in their old order, so no two share a number
        let mut hidden: Vec<(u32, String)> = (self.palettes().into_iter())
            .filter(|p| p.dock == edge && p.id != id && (p.hidden || self.all_hidden))
            .map(|p| (p.order, p.id))
            .collect();
        crate::m::sort_by(&mut hidden, |a, b| a.0 < b.0);
        let mut n = 0;
        for pid in line.iter().map(|l| &l.1).chain(hidden.iter().map(|h| &h.1)) {
            n += 1;
            if let Some(mut p) = self.palette(pid) {
                p.dock = edge;
                p.order = n;
                p.horizontal = edge.horizontal().unwrap_or(p.horizontal);
                self.put(p);
            }
        }
    }

    /// A key on the focused handle of a palette: the arrows move it 8 pixels (32 with Shift), floating; `enter` docks it on
    /// the nearest edge, or floats a docked one where it is; `escape` puts it back where the keyboard move began. False for
    /// any other key.
    pub fn key(&mut self, id: &str, key: &str, shift: bool) -> bool {
        // a palette held by the pointer is the pointer's until it is let go
        if self.grab.as_ref().is_some_and(|g| g.pointer) {
            return false;
        }
        let step = if shift { 32.0 } else { 8.0 };
        let (dx, dy) = match key {
            "arrowleft" => (-step, 0.0),
            "arrowright" => (step, 0.0),
            "arrowup" => (0.0, -step),
            "arrowdown" => (0.0, step),
            "enter" => {
                // the rectangle is read while the palette is still the one in the hand (a floating one is where it was put, not beside others)
                let Some(r) = self.rect_of(id) else {
                    self.grab = None;
                    return false;
                };
                let Some(mut p) = self.palette(id) else {
                    return false;
                };
                if p.dock == Dock::Float {
                    let (w, h) = self.view;
                    let edge = [
                        (Dock::Left, r.x),
                        (Dock::Top, r.y),
                        (Dock::Right, w - r.x - r.w),
                        (Dock::Bottom, h - r.y - r.h),
                    ]
                    .into_iter()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(Dock::Left, |e| e.0);
                    self.dock_at(id, edge);
                    self.grab = None;
                } else {
                    let start = p.clone();
                    p.dock = Dock::Float;
                    (p.x, p.y) = (r.x, r.y);
                    self.put(p);
                    // floated where it is: it stays there, over the others that moved up, until the focus leaves it (`settle`)
                    self.grab = Some(Grab {
                        id: id.to_string(),
                        dx: 0.0,
                        dy: 0.0,
                        start,
                        pointer: false,
                        from: (0.0, 0.0),
                        moved: true,
                    });
                }
                return true;
            }
            "escape" => return self.cancel(),
            _ => return false,
        };
        let Some(r) = self.rect_of(id) else {
            return false;
        };
        let Some(mut p) = self.palette(id) else {
            return false;
        };
        if self.grab.as_ref().is_none_or(|g| g.id != id) {
            self.grab = Some(Grab {
                id: id.to_string(),
                dx: 0.0,
                dy: 0.0,
                start: p.clone(),
                pointer: false,
                from: (0.0, 0.0),
                moved: true,
            });
        }
        // a keyboard step is smaller than the snap distance: it is only kept inside the viewport
        let (w, h) = self.view;
        let (x, y) = (
            within(r.x + dx, 0.0, (w - r.w).max(0.0)),
            within(r.y + dy, 0.0, (h - r.h).max(0.0)),
        );
        p.dock = Dock::Float;
        (p.x, p.y) = (x, y);
        self.put(p);
        true
    }

    /// Shows or hides a palette, collapses or expands it, or turns a floating one between row and column.
    pub fn toggle(&mut self, id: &str, what: &str) -> bool {
        let Some(mut p) = self.palette(id) else {
            return false;
        };
        match what {
            "hidden" => p.hidden = !p.hidden,
            // the general tools palette is always whole: its groups fold into their own lists
            "collapsed" if p.id != "tools" => p.collapsed = !p.collapsed,
            "orient" if p.dock == Dock::Float => p.horizontal = !p.horizontal,
            _ => return false,
        }
        self.put(p);
        true
    }

    /// The layout as JSON for the page: `{"preset", "all_hidden", "area": [x, y, w, h], "palettes": [{"id", "x", "y", "w", "h",
    /// "dock", "horizontal", "collapsed", "hidden", "capped"}]}`.
    /// `rows` is the number of places along the general tools palette (`tool_groups::rows_for`): 8 on a tall page, fewer on a short one.
    pub fn arranged_json(&mut self, w: f64, h: f64, sizes: &[(String, f64, f64)]) -> String {
        let (rects, area) = self.arrange(w, h, sizes);
        // the places along the general tools palette follow the room it has: the height between the top and the bottom rows when
        // it stands on a side, the height of the page when it floats, the width of the page when it lies
        let (vw, vh) = self.view;
        let rows = match rects.iter().find(|r| r.id == "tools") {
            Some(r) if r.horizontal => rows_for(vw),
            Some(r) if matches!(r.dock, Dock::Left | Dock::Right) => rows_for(area[3]),
            _ => rows_for(vh),
        };
        // the palette a pointer is dragging, and the edge it docks on if let go now (the one `release` uses)
        let held = (self.grab.clone())
            .filter(|g| g.pointer && g.moved)
            .map(|g| g.id);
        let hint = held.clone().and_then(|id| self.touching(&id));
        let bool = |b: bool| if b { "true" } else { "false" };
        let list: Vec<String> = rects
            .iter()
            .map(|r| {
                let mut e = Writer("{".into());
                e.text("id", &r.id);
                for (k, v) in [("x", r.x), ("y", r.y), ("w", r.w), ("h", r.h)] {
                    e.num(k, v);
                }
                e.text("dock", r.dock.name());
                e.raw("horizontal", bool(r.horizontal));
                e.raw("collapsed", bool(r.collapsed));
                e.raw("hidden", bool(r.hidden));
                e.raw("capped", bool(r.capped));
                // only a floating palette turns between a row and a column
                e.raw("can_turn", bool(r.dock == Dock::Float));
                e.raw("can_collapse", bool(r.id != "tools"));
                // the keys of the palette: along it, and across it to open the list of a group (along the edge it is docked on)
                let (next, prev, across) = match (r.horizontal, r.dock) {
                    (true, Dock::Bottom) => ("ArrowRight", "ArrowLeft", "ArrowUp"),
                    (true, _) => ("ArrowRight", "ArrowLeft", "ArrowDown"),
                    (false, Dock::Right) => ("ArrowDown", "ArrowUp", "ArrowLeft"),
                    (false, _) => ("ArrowDown", "ArrowUp", "ArrowRight"),
                };
                e.text("next", next);
                e.text("prev", prev);
                e.text("across", across);
                e.0 + "}"
            })
            .collect();
        let mut o = Writer("{".into());
        o.text("preset", self.current().name());
        o.raw("all_hidden", bool(self.all_hidden));
        let area: Vec<String> = area.iter().map(|v| Value::from(*v).to_string()).collect();
        o.raw("area", &format!("[{}]", area.join(",")));
        o.text("held", held.as_deref().unwrap_or(""));
        o.text("hint_edge", hint.map_or("", |d| d.name()));
        o.raw("palettes", &format!("[{}]", list.join(",")));
        if self.slots_cache.as_ref().is_none_or(|c| c.0 != self.heads) {
            self.slots_cache = Some((self.heads.clone(), self.slots_json()));
        }
        let slots = self.slots_cache.as_ref().map_or("[]", |c| c.1.as_str());
        o.raw("slots", slots);
        o.int("rows", rows as i64);
        o.0 + "}"
    }

    /// What the general tools palette holds, place by place, column after column: `{"cmd"}` for a tool on its own, or `{"group",
    /// "face", "icon", "members", "keep", "fields", "owns"}` for a group (`tool_groups`), with the face it shows now.
    pub fn slots_json(&self) -> String {
        let strs = |l: &[&str]| Value::from(l.to_vec()).to_string();
        let list: Vec<String> = SLOTS
            .iter()
            .map(|s| {
                let mut e = Writer("{".into());
                match s {
                    Slot::Tool(t) => e.text("cmd", t),
                    Slot::Group(g) => {
                        e.text("group", g.id);
                        e.text("face", &self.heads.face(g));
                        e.text("icon", g.icon);
                        e.raw("members", &strs(g.members));
                        e.raw("keep", &strs(g.keep));
                        e.raw("fields", &strs(g.fields));
                        e.text("owns", g.owns);
                        e.raw("grid", if g.grid { "true" } else { "false" });
                    }
                }
                e.0 + "}"
            })
            .collect();
        format!("[{}]", list.join(","))
    }

    /// A tool has been chosen: when it is a member of a group of the tools palette, it becomes the face of its group. True when a
    /// face changed (the page lays the palettes out again and keeps the settings).
    pub fn note_tool(&mut self, tool: &str) -> bool {
        self.heads.note(tool)
    }

    /// The groups whose button stands for the tool in use (the page marks them with `aria-current`).
    pub fn pressed(&self, tool: &str) -> Vec<&'static str> {
        crate::tool_groups::GROUPS
            .into_iter()
            .filter(|g| g.pressed(tool))
            .map(|g| g.id)
            .collect()
    }

    /// The face of a group now (its first when none was used), `None` for a name that is no group.
    pub fn face(&self, group: &str) -> Option<String> {
        Group::named(group).map(|g| self.heads.face(g))
    }
}

/// Reads the sizes the page measured, `[[id, width, height], ...]`; anything else is no size.
pub fn sizes_of(json: &str) -> Vec<(String, f64, f64)> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    (v.as_array().into_iter().flatten())
        .filter_map(|e| {
            let id = e.get(0)?.as_str()?;
            let (w, h) = (e.get(1)?.as_f64()?, e.get(2)?.as_f64()?);
            (w.is_finite() && h.is_finite()).then(|| (id.to_string(), w.max(0.0), h.max(0.0)))
        })
        .collect()
}

/// The formats a drawing is saved in (`Editor::save`, and `png` through the page's rasteriser, `pdf` as bytes).
pub const FORMATS: [&str; 13] = [
    "svg",
    "png",
    "pdf",
    crate::brand::SLUG,
    "molfile",
    "molfile-v3000",
    "sdf",
    "smiles",
    "ket",
    "cdxml",
    "cml",
    "rxn",
    "log",
];

/// The `export` object: what one click on Save writes (`default`) and on what (`background`: `white` or `none`).
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    pub default: String,
    pub background: String,
    unknown: Vec<(String, String)>,
}

impl Default for Export {
    fn default() -> Self {
        Export {
            default: "svg".into(),
            background: "white".into(),
            unknown: Vec::new(),
        }
    }
}

impl Export {
    /// Reads the `export` object of a settings file; a format or background that is none is refused with
    /// `error.draw2.export`.
    pub fn read(v: &Value) -> Result<Export, &'static str> {
        let mut e = Export::default();
        for (k, x) in v.as_object().ok_or("error.draw2.export")? {
            match k.as_str() {
                "default" | "background" => {
                    let s = x.as_str().ok_or("error.draw2.export")?;
                    e.set(k, s)?;
                }
                _ => e.unknown.push((k.clone(), x.to_string())),
            }
        }
        Ok(e)
    }

    /// One setting, as `--set export.<key>=<value>` gives it. The error is an i18n key and changes nothing.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        let v = value.trim();
        match key {
            // the document under the slug of an earlier name is the document: written again under the current one
            "default" if crate::brand::is_doc_kind(v) => self.default = crate::brand::SLUG.into(),
            "default" if FORMATS.contains(&v) => self.default = v.into(),
            "background" if v == "white" || v == "none" => self.background = v.into(),
            "default" | "background" => return Err("error.draw2.export"),
            _ => return Err("error.draw2.set"),
        }
        Ok(())
    }

    /// The `export` object as JSON text, `None` when it holds only the defaults.
    pub fn to_text(&self) -> Option<String> {
        let mut o = Writer("{".into());
        for (k, v) in &self.unknown {
            o.raw(k, v);
        }
        if self.background != "white" {
            o.text("background", &self.background);
        }
        if self.default != "svg" {
            o.text("default", &self.default);
        }
        (o.0.len() > 1).then(|| o.0 + "}")
    }

    /// What one click on Save writes, for the page: `{"background", "default"}`.
    pub fn to_json(&self) -> String {
        let mut o = Writer("{".into());
        o.text("background", &self.background);
        o.text("default", &self.default);
        o.0 + "}"
    }
}
