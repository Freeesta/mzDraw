//! The PNG from the CLI route (QA, CLI bug hunt): `png` was a file only the page could write. The page asks the module what to draw
//! (`png_plan`), draws it on a canvas and hands the bytes back to be finished (`png_finish`); the request now has the same two
//! steps, `"out":"png-plan"` and `"out":"png"` with the pixels, so that a caller with any rasteriser makes the file the page makes.
//! The module still holds no rasteriser. Synthetic data only: the pixels are a 2 x 2 file written here.

use mzdraw::replay::replay_at;
use mzdraw::{pdf, png, Editor};
use serde_json::{json, Value};

fn crc(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    c ^ 0xFFFF_FFFF
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let body = [&kind[..], data].concat();
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend(&body);
    out.extend(crc(&body).to_be_bytes());
    out
}

/// What a rasteriser hands back: header, pixels, end (the pixels are not looked at by this crate).
fn pixels() -> Vec<u8> {
    let mut f = vec![137, 80, 78, 71, 13, 10, 26, 10];
    f.extend(chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0]));
    f.extend(chunk(b"IDAT", &[120, 156, 99, 0, 1, 0, 0, 5, 0, 1]));
    f.extend(chunk(b"IEND", &[]));
    f
}

const ALANINE: &str = "N[C@@H](C)C(=O)O";

fn ask(request: Value) -> Result<String, (String, i32)> {
    replay_at(&request.to_string(), 0)
        .map(|r| r.text)
        .map_err(|e| (e.to_json(), e.exit_code()))
}

#[test]
fn the_plan_of_the_request_is_the_plan_of_the_page() {
    let mut e = Editor::default();
    e.import(ALANINE).unwrap();
    e.set_style("acs-1996").unwrap();
    let got = ask(json!({ "import": ALANINE, "style": "acs-1996", "out": "png-plan" })).unwrap();
    assert_eq!(got, e.png_plan().json());
    let plan: Value = serde_json::from_str(&got).unwrap();
    let keys: Vec<&String> = plan.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        ["density", "format", "height", "paper", "svg", "width"]
    );
    assert_eq!(plan["format"], "png-plan/1");
    assert!(plan["svg"].as_str().unwrap().starts_with("<svg"));
    // 300 pixels per inch, in pixels per metre
    assert_eq!(plan["density"], 11811);
    assert!(plan["width"].as_u64().unwrap() > 1 && plan["height"].as_u64().unwrap() > 1);
}

#[test]
fn the_pixels_are_finished_as_the_page_finishes_them_and_the_file_opens_again() {
    let mut e = Editor::default();
    e.import(ALANINE).unwrap();
    let page = png::finish(&pixels(), e.doc(), e.png_plan().density).unwrap();
    let args = json!({ "pixels": pdf::base64(&pixels()) });
    let got = ask(json!({ "import": ALANINE, "out": "png", "args": args })).unwrap();
    assert_eq!(got, pdf::base64(&page), "the bytes of the page, in base64");
    // the file opens again as the drawing, through the CLI route too
    let back = ask(json!({ "import_base64": got })).unwrap();
    assert_eq!(back, e.doc().to_json());
    // the same request twice gives the same bytes
    assert_eq!(
        ask(json!({ "import": ALANINE, "out": "png", "args": args })).unwrap(),
        got
    );
    // the envelope carries it as its `out`
    let report =
        ask(json!({ "import": ALANINE, "out": "png", "args": args, "report": true })).unwrap();
    let report: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(
        (report["ok"].as_bool(), report["out"].as_str()),
        (Some(true), Some(got.as_str()))
    );
}

#[test]
fn a_request_without_pixels_or_with_bytes_that_are_no_png_says_so() {
    // nothing to finish: the request cannot mean it (4, the field named)
    let (err, code) = ask(json!({ "import": ALANINE, "out": "png" })).unwrap_err();
    assert_eq!(code, 4, "{err}");
    assert!(
        err.contains("error.draw2.request") && err.contains("\"field\":\"out\""),
        "{err}"
    );
    // pixels that are no base64, or no text, or args without pixels: an invalid request
    for args in [
        json!({ "pixels": "not base64!" }),
        json!({ "pixels": 7 }),
        json!({}),
    ] {
        let (err, code) =
            ask(json!({ "import": ALANINE, "out": "png", "args": args })).unwrap_err();
        assert_eq!(code, 4, "{err}");
    }
    // base64 of bytes that are not a PNG: refused in words (1)
    let args = json!({ "pixels": pdf::base64(b"not a png") });
    let (err, code) = ask(json!({ "import": ALANINE, "out": "png", "args": args })).unwrap_err();
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error.draw2.pngPlain"), "{err}");
    // `args` still belongs to the outputs that take some: a plan takes none
    let (_, code) = ask(json!({ "import": ALANINE, "out": "png-plan", "args": {} })).unwrap_err();
    assert_eq!(code, 4);
}
