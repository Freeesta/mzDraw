//! The display list as an SVG file: the same primitives the page paints, with the palette of the file. Deterministic text (numbers
//! to 2 decimals), no editor overlay. The size of everything comes from a `Style`.

use crate::doc::{Document, ObjKind};
use crate::scene::{self, Overlay, View};
use crate::settings::Style;
use mzlab_mol::fixed;

/// File colours by colour index (ink, then the overlay colours that a file never uses, then N, O, S, halogens, P, the focus ring,
/// and the two the diff lens uses: the accent token and the muted ink, the light-theme values of the page: 6.9:1 and 6.7:1 on white).
pub(crate) const PALETTE: [&str; 13] = [
    "#000000", "#000000", "#000000", "#000000", "#000000", "#2040c0", "#c02020", "#8a6d00",
    "#1f7a1f", "#b05a00", "#000000", "#2d5d8c", "#5c5850",
];

/// The colour of an index of the display list: a token of the palette, or an explicit colour (`ink`, a negative index).
pub(crate) fn paint(index: f32) -> String {
    crate::ink::hex_of(index).unwrap_or_else(|| PALETTE[index as usize % PALETTE.len()].to_string())
}

/// A number with at most two decimals, trailing zeros left out. Written through `mzlab_mol::fixed`: one `f64` given to the
/// formatter of the standard library (`{}`, `to_string`) pulls its float formatting into the module.
pub(crate) fn num(v: f32) -> String {
    let s = fixed(v as f64, 2);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

/// The JSON text of the carried document as the content of an element. serde_json already writes the control characters as
/// `\u00XX`; U+FFFE and U+FFFF, which XML 1.0 does not allow, are written the same way (JSON reads them back as the same
/// character, so the document is not changed).
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\u{fffe}', "\\ufffe")
        .replace('\u{ffff}', "\\uffff")
}

/// The attributes of the root that name the picture for assistive technology (SVG 1.1 plus WAI-ARIA Graphics: the role, the
/// two elements that label it, the language of their text).
fn access(id: &str) -> String {
    format!(" role=\"img\" aria-labelledby=\"t-{id} d-{id}\" xml:lang=\"en\"")
}

/// A short deterministic name for the ids of the two elements: FNV-1a (32 bits) of the text alternative and the document, in
/// hex, so two saved SVGs inlined in one page do not share ids unless they are the same drawing (then their texts are the same).
/// The document is hashed under the id of its first version, so that renaming the product does not change the ids.
fn short_hash(doc: &Document, title: &str, desc: &str) -> String {
    use crate::brand::{DOCUMENT_ID, FIRST_DOCUMENT_ID};
    let json = doc.to_json().replacen(
        &format!("\"format\":\"{DOCUMENT_ID}\""),
        &format!("\"format\":\"{FIRST_DOCUMENT_ID}\""),
        1,
    );
    let mut h: u32 = 0x811c_9dc5;
    for b in title
        .bytes()
        .chain([0])
        .chain(desc.bytes())
        .chain([0])
        .chain(json.bytes())
    {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    let mut s = String::new();
    for i in (0..8).rev() {
        s.push(char::from(
            b"0123456789abcdef"[(h >> (4 * i) & 15) as usize],
        ));
    }
    s
}

/// The `title` and `desc` elements, first children of the root, and the attributes of the root that point at them.
fn alternative(doc: &Document) -> (String, String) {
    let (title, desc) = crate::outline::alternative(doc);
    let id = short_hash(doc, &title, &desc);
    (
        access(&id),
        format!(
            "<title id=\"t-{id}\">{}</title>\n<desc id=\"d-{id}\">{}</desc>\n",
            crate::xml::escape(&title),
            crate::xml::escape(&desc)
        ),
    )
}

/// Where an SVG written by this program carries its document: the `metadata` element whose id is the slug (a name in use or an
/// earlier one, for a reader).
fn carrier(slug: &str) -> (String, &'static str) {
    (format!("<metadata id=\"{slug}\">"), "</metadata>")
}

/// The SVG with its document inside (the document as the text of a `metadata` element, after the opening tag): the picture can be
/// opened again and edited (an empty drawing too: it opens as an empty drawing). A viewer does not show the element.
pub fn carrying(svg: String, doc: &Document) -> String {
    let Some(at) = svg.find('\n') else {
        return svg;
    };
    let (head, body) = svg.split_at(at + 1);
    let (open, close) = carrier(crate::brand::SLUG);
    format!("{head}{open}{}{close}\n{body}", escape(&doc.to_json()))
}

/// The document an SVG carries: `None` when it carries none (an SVG of another program), else the document or the key of what is
/// wrong with it.
pub fn carried(svg: &str) -> Option<Result<Document, &'static str>> {
    let (from, close) = crate::brand::slugs().find_map(|s| {
        let (open, close) = carrier(s);
        Some((svg.find(&open)? + open.len(), close))
    })?;
    let to = from + svg[from..].find(close)?;
    let json = (svg[from..to].replace("&lt;", "<"))
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    Some(Document::from_json(&json))
}

/// The whole document as an SVG of its own size in the default style (an empty document gives an empty 1x1 drawing).
pub fn to_svg(doc: &Document) -> String {
    to_svg_styled(doc, &Style::default())
}

/// The whole document as an SVG in a style. One unit of the drawing is one point and the size is written in points, so the file
/// prints at the true size of the style (a bond of `acs-1996` is 14.4 pt long on paper).
pub fn to_svg_styled(doc: &Document, style: &Style) -> String {
    drawn(doc, style).0
}

/// `to_svg_styled` with the calculated values the editor holds (`values::Entry`): the numbers of `display.values` that need an engine
/// are drawn only for the structures they are held for.
pub fn to_svg_measured(doc: &Document, style: &Style, measured: &[crate::values::Entry]) -> String {
    drawn_with(doc, style, measured, &[]).0
}

/// `to_svg_measured` with the CIP labels the editor holds (`display.cip`, drawn only when the style has it on).
pub fn to_svg_full(
    doc: &Document,
    style: &Style,
    measured: &[crate::values::Entry],
    cip: &[crate::cip::CipLabel],
) -> String {
    drawn_with(doc, style, measured, cip).0
}

/// The display list of the whole drawing in a style, in points, with the width and the height of the page (`None` for an empty
/// document). SVG and PDF are written from it.
pub(crate) fn laid_out_with(
    doc: &Document,
    style: &Style,
    measured: &[crate::values::Entry],
    cip: &[crate::cip::CipLabel],
) -> Option<(scene::Scene, f64, f64)> {
    let (mut x0, mut y0, mut x1, y1) = doc.bounds()?;
    let scale = style.bond_length;
    let m = style.metrics(scale, false);
    // the calculated values under the structures take room: the page grows to hold them
    let captions = crate::values::captions_titled(
        doc,
        style.values,
        &style.adducts,
        measured,
        crate::values::Legend::of(style),
    );
    let cf = crate::values::caption_font(m.font);
    for c in &captions {
        let depth = crate::values::caption_first(scale, cf, c.below)
            + c.lines.len().saturating_sub(1) as f64 * crate::values::caption_step(cf)
            + cf * 0.3;
        y0 = y0.min(c.y - depth / scale);
        let half = c
            .lines
            .iter()
            .map(|l| scene::width(l, cf))
            .fold(0.0, f64::max)
            / 2.0
            / scale;
        x0 = x0.min(c.x - half);
        x1 = x1.max(c.x + half);
    }
    // a text runs to the right of its anchor
    for o in doc.objects.iter().filter(|o| o.t == ObjKind::Text) {
        let w = if o.runs.is_empty() {
            scene::width(&o.text, m.font)
        } else {
            crate::runs::layout(&o.runs, m.font, m.small / m.font).width()
        };
        x1 = x1.max(o.x + w / scale);
        // the lines below the first one
        let below = o.runs.iter().filter(|r| r.br).count() as f64 * m.font * 1.25;
        y0 = y0.min(o.y - below / scale);
    }
    // labels can stick out by about two characters on each side
    let pad = scale * 0.5 + m.font * 1.6;
    let view = View {
        scale,
        ox: pad - x0 * scale,
        oy: pad + y1 * scale,
    };
    let (w, h) = ((x1 - x0) * scale + 2.0 * pad, (y1 - y0) * scale + 2.0 * pad);
    let over = Overlay {
        captions,
        cip: if style.cip { cip.to_vec() } else { Vec::new() },
        ..Overlay::default()
    };
    Some((scene::build(doc, view, &over, m), w, h))
}

/// `to_svg_styled` with the width and the height of the drawing in points.
pub(crate) fn drawn(doc: &Document, style: &Style) -> (String, f64, f64) {
    drawn_with(doc, style, &[], &[])
}

pub(crate) fn drawn_with(
    doc: &Document,
    style: &Style,
    measured: &[crate::values::Entry],
    cip: &[crate::cip::CipLabel],
) -> (String, f64, f64) {
    let Some((sc, w, h)) = laid_out_with(doc, style, measured, cip) else {
        let (attrs, elements) = alternative(doc);
        let empty = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\" viewBox=\"0 0 1 1\"{attrs}>\n{elements}</svg>\n"
        );
        return (empty, 1.0, 1.0);
    };
    // the size as the file states it (two decimals)
    let size = ((w * 100.0).round() / 100.0, (h * 100.0).round() / 100.0);
    let (w, h) = (num(w as f32), num(h as f32));
    let (attrs, elements) = alternative(doc);
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\" font-family=\"Arial, Helvetica, sans-serif\" stroke-linecap=\"round\"{attrs}>\n"
    );
    s.push_str(&elements);
    let d = &sc.data;
    let mut i = 0;
    while i < d.len() {
        let op = d[i];
        if op == scene::LINE {
            s.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
                num(d[i + 1]), num(d[i + 2]), num(d[i + 3]), num(d[i + 4]), paint(d[i + 6]), num(d[i + 5])
            ));
            i += 7;
        } else if op == scene::ROT {
            // the text of a sloped arrow, set along the shaft
            s.push_str(&format!(
                "<g transform=\"rotate({} {} {})\">\n",
                num(d[i + 3]),
                num(d[i + 1]),
                num(d[i + 2])
            ));
            i += 4;
        } else if op == scene::UNROT {
            s.push_str("</g>\n");
            i += 1;
        } else if op == scene::TEXT {
            let anchor = if d[i + 6] == 0.0 { "middle" } else { "start" };
            s.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\">{}</text>\n",
                num(d[i + 1]), num(d[i + 2]), num(d[i + 3]), paint(d[i + 4]), crate::xml::escape(&sc.strings[d[i + 5] as usize])
            ));
            i += 7;
        } else if op == scene::TEXTX {
            let face = d[i + 7] as u8;
            let mut style = String::new();
            for (bit, attr) in [
                (1, " font-weight=\"bold\""),
                (2, " font-style=\"italic\""),
                (4, " text-decoration=\"underline\""),
            ] {
                if face & bit != 0 {
                    style.push_str(attr);
                }
            }
            let font = &sc.strings[d[i + 9] as usize];
            if !font.is_empty() {
                style.push_str(&format!(" font-family=\"{}\"", crate::xml::escape(font)));
            }
            let fill = if d[i + 8] < 0.0 {
                paint(d[i + 4])
            } else {
                format!("#{:06x}", d[i + 8] as u32)
            };
            let anchor = if d[i + 6] == 0.0 { "middle" } else { "start" };
            s.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{fill}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\"{style}>{}</text>\n",
                num(d[i + 1]), num(d[i + 2]), num(d[i + 3]), crate::xml::escape(&sc.strings[d[i + 5] as usize])
            ));
            i += 13;
        } else if op == scene::TRI {
            s.push_str(&format!(
                "<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\"/>\n",
                num(d[i + 1]),
                num(d[i + 2]),
                num(d[i + 3]),
                num(d[i + 4]),
                num(d[i + 5]),
                num(d[i + 6]),
                paint(d[i + 7])
            ));
            i += 8;
        } else if op == scene::DISC {
            // a filled dot: in a file only the lone pairs are dots (the selection and the marks are overlays an export has not)
            s.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>\n",
                num(d[i + 1]),
                num(d[i + 2]),
                num(d[i + 3]),
                paint(d[i + 4])
            ));
            i += 5;
        } else if op == scene::RECT {
            i += 6;
        } else {
            i += 5;
        }
    }
    s.push_str("</svg>\n");
    (s, size.0, size.1)
}
