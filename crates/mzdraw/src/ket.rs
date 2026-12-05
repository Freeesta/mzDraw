//! KET, the JSON drawing format of Ketcher and Indigo, written and read from its published schema. Out: one molecule node with
//! every atom (abbreviations expanded, R groups as `rg-label` atoms, wedges as bond `stereo`), arrows, plus signs and texts as
//! root nodes. In: the molecules of the file become one V3000 record for the strict reader of `mzlab-mol`, through the same door
//! as a molfile (`formats::prepare`), so R groups, query atoms and bonds and S-groups are treated and reported the same way; the
//! root nodes mzDraw does not draw are counted, never dropped in silence.

use crate::doc::{round4, Document, ObjKind, Writer, WEDGE_DOWN, WEDGE_UP};
use crate::io::Imported;
use crate::label::{self, Kind};
use serde_json::Value;

/// `"x":..,"y":..,"z":0`, the inside of a KET point.
fn point(x: f64, y: f64) -> String {
    format!(r#""x":{},"y":{},"z":0"#, Value::from(x), Value::from(y))
}

/// `[x,y,0]`, a KET location.
fn location(x: f64, y: f64) -> String {
    format!("[{},{},0]", Value::from(x), Value::from(y))
}

/// The Draft.js style names of KET's rich text for the styles a run can carry (underline, fonts, sizes and colours have no name here).
const STYLES: [&str; 4] = ["BOLD", "ITALIC", "SUBSCRIPT", "SUPERSCRIPT"];

fn style_flags(r: &crate::runs::Run) -> [bool; 4] {
    [r.b, r.i, r.sub, r.sup]
}

/// A KET text node: the content is the raw content of the rich-text editor Ketcher keeps its texts in, one block per line, the
/// bold, italic, subscript and superscript parts as `inlineStyleRanges` (offsets in UTF-16 units, as that editor counts).
fn text_node(s: &str, runs: &[crate::runs::Run], x: f64, y: f64) -> String {
    type Line<'a> = (String, Vec<(usize, usize, &'a str)>);
    let lines: Vec<Line> = if runs.is_empty() {
        s.lines().map(|l| (l.to_string(), Vec::new())).collect()
    } else {
        runs.split(|r| r.br)
            .map(|line| {
                let (mut text, mut ranges) = (String::new(), Vec::new());
                for r in line {
                    let at = text.encode_utf16().count();
                    text.push_str(&r.t);
                    let len = r.t.encode_utf16().count();
                    for (k, on) in style_flags(r).into_iter().enumerate() {
                        if on {
                            ranges.push((at, len, STYLES[k]));
                        }
                    }
                }
                (text, ranges)
            })
            .collect()
    };
    let blocks: Vec<String> = (lines.iter())
        .map(|(l, ranges)| {
            let ranges: Vec<String> = ranges
                .iter()
                .map(|(o, n, st)| format!(r#"{{"offset":{o},"length":{n},"style":"{st}"}}"#))
                .collect();
            format!(
                r#"{{"text":{},"type":"unstyled","depth":0,"inlineStyleRanges":[{}],"entityRanges":[],"data":{{}}}}"#,
                Value::from(l.as_str()),
                ranges.join(",")
            )
        })
        .collect();
    let content = format!(r#"{{"blocks":[{}],"entityMap":{{}}}}"#, blocks.join(","));
    format!(
        r#"{{"type":"text","data":{{"content":{},"position":{{{}}}}}}}"#,
        Value::from(content),
        point(x, y)
    )
}

impl Document {
    /// The whole canvas as a KET text (written by hand, as the document is).
    pub fn to_ket(&self) -> String {
        let m = self.to_mol();
        let mut atoms = Vec::new();
        for (i, a) in m.atoms.iter().enumerate() {
            let p = m.coords.as_ref().and_then(|c| c.xy.get(i));
            let (x, y) = p.map_or((0.0, 0.0), |p| (p[0], p[1]));
            let drawn = self.atoms.get(i);
            let mut w = Writer("{".into());
            match drawn.and_then(|d| label::kind(&d.lab)) {
                Some(Kind::R(n)) => {
                    w.text("type", "rg-label");
                    let refs = if n == 0 {
                        String::new()
                    } else {
                        format!("\"rg-{n}\"")
                    };
                    w.raw("$refs", &format!("[{refs}]"));
                }
                _ => {
                    w.text("label", &a.el);
                    // the molfile codes of a radical: 2 one unpaired electron, 3 two
                    for (key, v) in [
                        ("charge", i64::from(a.chg)),
                        ("isotope", i64::from(a.iso)),
                        ("radical", i64::from(a.rad.min(2)) + i64::from(a.rad > 0)),
                    ] {
                        if v != 0 {
                            w.int(key, v);
                        }
                    }
                    if let Some(h) = drawn.filter(|d| d.lab.is_empty()).and_then(|d| d.h) {
                        w.int("implicitHCount", i64::from(h));
                    }
                }
            }
            if let Some(d) = drawn.filter(|d| d.map != 0) {
                w.int("mapping", i64::from(d.map));
            }
            // the enhanced-stereo group of the atom, as the schema writes it: `abs`, `&1`, `or2`
            if let Some(label) = drawn.and_then(|d| stereo_label(&d.stg())) {
                w.text("stereoLabel", &label);
            }
            w.raw("location", &location(x, y));
            atoms.push(w.0 + "}");
        }
        let mut bonds = Vec::new();
        let index = self.index_map();
        for (k, b) in m.bonds.iter().enumerate() {
            let ends = (self.bonds.get(k).filter(|d| d.s != 0))
                .and_then(|d| Some((d.s, *index.get(&d.a)?, *index.get(&d.b)?)));
            // a dative (type 9) and a hydrogen bond (type 10) run from the first atom to the second
            let link = (self.bonds.get(k)).and_then(|d| match d.kind().as_str() {
                "dative" => Some((9, d)),
                "hbond" => Some((10, d)),
                _ => None,
            });
            if let Some((t, d)) = link
                && let (Some(i), Some(j)) = (index.get(&d.a), index.get(&d.b))
            {
                bonds.push(format!(r#"{{"type":{t},"atoms":[{i},{j}]}}"#));
                continue;
            }
            bonds.push(match ends {
                // a wedge starts at its narrow end
                Some((s, narrow, wide)) => {
                    let stereo = match s {
                        WEDGE_UP => 1,
                        WEDGE_DOWN => 6,
                        _ => 4,
                    };
                    format!(r#"{{"type":1,"atoms":[{narrow},{wide}],"stereo":{stereo}}}"#)
                }
                // a double bond whose E/Z is unknown: `stereo` 3 (a value of the schema's enum; the molfile code of "either" on a double bond)
                None if b.o == 2 && self.bonds.get(k).is_some_and(|d| d.either()) => {
                    format!(r#"{{"type":2,"atoms":[{},{}],"stereo":3}}"#, b.a, b.b)
                }
                None => format!(r#"{{"type":{},"atoms":[{},{}]}}"#, b.o, b.a, b.b),
            });
        }
        let mut nodes = Vec::new();
        let mut molecule = String::new();
        if !atoms.is_empty() {
            nodes.push(r#"{"$ref":"mol0"}"#.to_string());
            molecule = format!(
                r#","mol0":{{"type":"molecule","atoms":[{}],"bonds":[{}]}}"#,
                atoms.join(","),
                bonds.join(",")
            );
        }
        for o in &self.objects {
            match o.t {
                ObjKind::Arrow => {
                    nodes.push(format!(
                        r#"{{"type":"arrow","data":{{"mode":"open-angle","pos":[{{{}}},{{{}}}]}}}}"#,
                        point(o.x, o.y),
                        point(o.x2, o.y2)
                    ));
                    if !o.text.is_empty() {
                        // KET has no text on an arrow: it is written as a text above its middle
                        let (x, y) = ((o.x + o.x2) / 2.0, (o.y + o.y2) / 2.0 + 0.5);
                        nodes.push(text_node(&o.text, &o.runs, round4(x), round4(y)));
                    }
                }
                ObjKind::Plus => nodes.push(format!(
                    r#"{{"type":"plus","location":{}}}"#,
                    location(o.x, o.y)
                )),
                ObjKind::Text => nodes.push(text_node(&o.text, &o.runs, o.x, o.y)),
                // KET has no curved arrow between atoms and lone pairs: listed in the loss manifest, not written
                ObjKind::Curve => {}
            }
        }
        format!(r#"{{"root":{{"nodes":[{}]}}{molecule}}}"#, nodes.join(","))
    }
}

/// The `stereoLabel` of a KET atom for an enhanced-stereo group of the document: `abs` is `abs`, `andN` is `&N`, `orN` is `orN`
/// (the pattern of the schema: `abs`, or `&` or `or` and a number). `None` for no group.
fn stereo_label(stg: &str) -> Option<String> {
    match stg.strip_prefix("and") {
        Some(n) => Some(format!("&{n}")),
        None => (!stg.is_empty()).then(|| stg.to_string()),
    }
}

/// The group of the document for the `stereoLabel` of a KET atom, `None` for a text that is none (`&0`, `rac1`, a number over
/// the limit of the document): the reader counts it as not kept.
fn stereo_group(label: &str) -> Option<String> {
    // only the three forms of the schema: `and1` is the document's own word, not a label of this format
    let g = match label.strip_prefix('&') {
        Some(n) => format!("and{n}"),
        None if label == "abs" || label.starts_with("or") => label.to_string(),
        None => return None,
    };
    crate::doc::stg_valid(&g).then_some(g)
}

/// A coordinate of a KET point, by name or by place.
fn coord(p: &Value, name: &str, place: usize) -> f64 {
    let v = p.get(name).or_else(|| p.get(place));
    v.and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// The text of a KET text node (the lines of its rich-text content, or the content as it is), its runs (the bold, italic, subscript
/// and superscript ranges of its blocks, a line break between blocks; none for a text with no such range) and how many ranges
/// were left out. The counts are checked before any work: a text with more characters or lines than a text can hold keeps its
/// plain text and loses its ranges (counted), and the ranges of a block are swept once (a difference array), so the time is
/// linear in the size of the text and of its ranges.
fn content(data: &Value) -> (String, Vec<crate::runs::Run>, usize) {
    let raw = data["content"].as_str().unwrap_or_default();
    let rich: Option<Value> = serde_json::from_str(raw).ok();
    let Some(blocks) = rich.as_ref().and_then(|r| r["blocks"].as_array()) else {
        return (raw.into(), Vec::new(), 0);
    };
    let texts: Vec<&str> = blocks.iter().filter_map(|b| b["text"].as_str()).collect();
    let text = texts.join("\n");
    let ranges = |b: &Value| b["inlineStyleRanges"].as_array().map_or(0, Vec::len);
    let all: usize = blocks.iter().map(ranges).sum();
    let chars: usize = texts.iter().map(|t| t.chars().count()).sum();
    if chars > crate::runs::MAX_CHARS || texts.len() > crate::runs::MAX_LINES {
        return (text, Vec::new(), usize::from(all > 0));
    }
    let mut runs = Vec::new();
    for (n, block) in blocks.iter().enumerate() {
        let Some(line) = block["text"].as_str() else {
            continue;
        };
        if n > 0 {
            runs.push(crate::runs::Run::line());
        }
        // per style, the ranges that start and end at each UTF-16 position of the block
        let units = line.encode_utf16().count();
        let mut diff = vec![[0i32; 4]; units + 1];
        for r in block["inlineStyleRanges"].as_array().into_iter().flatten() {
            let k = match r["style"].as_str() {
                Some("BOLD") => 0,
                Some("ITALIC") => 1,
                Some("SUBSCRIPT") => 2,
                Some("SUPERSCRIPT") => 3,
                _ => continue,
            };
            let start = (r["offset"].as_u64().unwrap_or(0) as usize).min(units);
            let end = start
                .saturating_add(r["length"].as_u64().unwrap_or(0) as usize)
                .min(units);
            diff[start][k] += 1;
            diff[end][k] -= 1;
        }
        let (mut depth, mut at) = ([0i32; 4], 0usize);
        for c in line.chars() {
            for k in 0..4 {
                depth[k] += diff[at][k];
            }
            let mut run = crate::runs::Run::plain(&c.to_string());
            (run.b, run.i, run.sub, run.sup) =
                (depth[0] > 0, depth[1] > 0, depth[2] > 0, depth[3] > 0);
            run.sup &= !run.sub;
            runs.push(run);
            // every UTF-16 unit passed brings the ranges that start there (a character above U+FFFF is two units)
            at += c.len_utf16();
            if c.len_utf16() == 2 {
                for k in 0..4 {
                    depth[k] += diff[at - 1][k];
                }
            }
        }
    }
    let runs = crate::runs::canon(runs);
    if runs.iter().any(crate::runs::Run::styled) {
        (crate::runs::plain(&runs), runs, 0)
    } else {
        (text, Vec::new(), 0)
    }
}

/// Reads a KET text (already parsed: `v` has a `root`). The error is an i18n key.
pub(crate) fn from_ket(v: &Value, info: &mut Imported) -> Result<Document, &'static str> {
    let nodes = v["root"]["nodes"].as_array().ok_or("error.draw2.ket")?;
    let (mut atoms, mut bonds, mut objects) = (Vec::new(), Vec::new(), Vec::new());
    // the enhanced-stereo group each atom carries (`stereoLabel`): no group is assumed for an atom without one, whatever else the
    // file says (E20); a label that is no group is counted, by its text, as not kept
    let mut groups: Vec<(usize, String)> = Vec::new();
    // the counts of implicit hydrogens the file states: atom index and count
    let mut hydrogens: Vec<(usize, u8)> = Vec::new();
    let mut odd = std::collections::BTreeSet::new();
    let mut far: (f64, usize, bool) = (0.0, 0, false);
    for node in nodes {
        let kind = node["type"].as_str().unwrap_or_default();
        let data = &node["data"];
        if let Some(mol) = node["$ref"]
            .as_str()
            .map(|r| &v[r])
            .filter(|m| m["type"] == "molecule")
        {
            let base = atoms.len();
            for a in mol["atoms"].as_array().ok_or("error.draw2.ket")? {
                let (x, y) = (coord(&a["location"], "x", 0), coord(&a["location"], "y", 1));
                for (c, is_y) in [(x, false), (y, true)] {
                    if c.abs() > far.0.abs() {
                        far = (c, atoms.len(), is_y);
                    }
                }
                // as text through `fixed`: an `f64` given to the formatter of the standard library pulls its float formatting into the module
                let (x, y) = (mzlab_mol::fixed(x, 4), mzlab_mol::fixed(y, 4));
                let int = |k: &str| {
                    a[k].as_i64()
                        .filter(|v| (-999..=999).contains(v))
                        .unwrap_or(0)
                };
                // the atom-to-atom map of a reaction
                let map = match a.get("mapping").filter(|v| !v.is_null()) {
                    None => 0,
                    Some(v) => match v.as_u64() {
                        Some(m) if m <= u64::from(crate::doc::MAX_MAP) => m,
                        // negative, above the limit or no whole number: counted, read as no map
                        _ => {
                            info.maps_left += 1;
                            0
                        }
                    },
                };
                if let Some(l) = a["stereoLabel"].as_str() {
                    match stereo_group(l) {
                        Some(g) => groups.push((atoms.len(), g)),
                        None => {
                            odd.insert(l.to_string());
                        }
                    }
                }
                let label = a["label"].as_str().unwrap_or("A");
                let plain = mzlab_mol::is_element(label);
                let mut line = match a["type"].as_str() {
                    Some("rg-label") => {
                        let n = a["$refs"][0].as_str().and_then(|r| r.strip_prefix("rg-"));
                        let n = n.filter(|n| n.bytes().all(|b| b.is_ascii_digit()));
                        format!(
                            "R# {x} {y} 0 {map}{}",
                            n.map_or(String::new(), |n| format!(" RGROUPS=(1 {n})"))
                        )
                    }
                    // an atom list, or a label that is no element, is a query atom
                    Some(_) => format!("A {x} {y} 0 {map}"),
                    None => format!("{} {x} {y} 0 {map}", if plain { label } else { "A" }),
                };
                for (key, name) in [("charge", "CHG"), ("radical", "RAD"), ("isotope", "MASS")] {
                    if int(key) != 0 {
                        line += &format!(" {name}={}", int(key));
                    }
                }
                // the count of implicit hydrogens the file states for a plain atom
                if let Some(h) = (a["implicitHCount"].as_u64())
                    .filter(|_| plain && a["type"].is_null())
                    .and_then(|h| u8::try_from(h).ok())
                {
                    hydrogens.push((atoms.len(), h));
                }
                atoms.push(line);
            }
            for b in mol["bonds"].as_array().map_or(&[][..], |b| b) {
                let end = |k: usize| b["atoms"][k].as_u64().map(|i| i as usize + base + 1);
                let (Some(i), Some(j)) = (end(0), end(1)) else {
                    return Err("error.draw2.ket");
                };
                // a bond without a type, or of a type beyond the molfile ones (and the dative 9 and the hydrogen 10), is a query bond
                let order = b["type"]
                    .as_u64()
                    .filter(|t| (1..=10).contains(t))
                    .unwrap_or(8);
                let cfg = match b["stereo"].as_u64() {
                    Some(3) if order == 2 => " CFG=2",
                    Some(1) => " CFG=1",
                    Some(6) => " CFG=3",
                    Some(4) => " CFG=2",
                    _ => "",
                };
                bonds.push(format!("{order} {i} {j}{cfg}"));
            }
            info.sgroups += mol["sgroups"].as_array().map_or(0, Vec::len);
        } else if kind == "arrow" || kind == "plus" || kind == "text" {
            let p = &data["pos"];
            let (t, from, to, (text, runs, adjusted)) = match kind {
                "arrow" => (ObjKind::Arrow, &p[0], &p[1], (String::new(), Vec::new(), 0)),
                "plus" => (
                    ObjKind::Plus,
                    &node["location"],
                    &Value::Null,
                    (String::new(), Vec::new(), 0),
                ),
                _ => (
                    ObjKind::Text,
                    data.get("position").unwrap_or(&p[0]),
                    &Value::Null,
                    content(data),
                ),
            };
            info.runs_adjusted += adjusted;
            objects.push((
                t,
                [
                    coord(from, "x", 0),
                    coord(from, "y", 1),
                    coord(to, "x", 0),
                    coord(to, "y", 1),
                ],
                text,
                runs,
            ));
        } else {
            // an R-group definition, a shape, an image, a multi-tailed arrow
            info.other += 1;
        }
    }
    info.stereo_groups += odd.len();
    let mut d = crate::formats::assemble_grouped(
        &atoms,
        &bonds,
        &groups,
        objects,
        far,
        info,
        "error.draw2.ket",
    )?;
    crate::formats::settle_hydrogens(&mut d, &hydrogens);
    Ok(d)
}
