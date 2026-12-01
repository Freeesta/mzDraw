//! CIP labels with the real engine (`cip` of mzLab through the glue, rdkit-compare 6): the labels by document ids, the picture of
//! the glue door, the page, and the golden file `tests/data/log/cip.json` (section `values`: through the glue door; `MZDRAW_BLESS=1
//! cargo test -p mzdraw-wasm --test cip` rewrites it after a wanted change). Synthetic structures only.

use mzdraw::Editor;
use mzdraw_wasm::glue;
use serde_json::{json, Value};

#[path = "../../mzdraw/tests/support/timing.rs"]
mod timing;

fn labels(smiles: &str) -> Vec<(u32, u32, String)> {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    glue::cip_labels(e.doc())
        .unwrap()
        .labels
        .into_iter()
        .map(|l| (l.atom, l.bond, l.text))
        .collect()
}

#[test]
fn the_engine_labels_by_document_ids() {
    // (S)-alanine drawn from SMILES: atom 2 is the centre (ids follow the SMILES order from 1)
    assert_eq!(labels("C[C@H](N)C(=O)O"), [(2, 0, "S".to_string())]);
    assert_eq!(labels("C[C@@H](N)C(=O)O"), [(2, 0, "R".to_string())]);
    // (E)-but-2-ene: the double bond is the label's (bond ids after the atoms: 5, 6, 7; the double bond is the second)
    let e = labels("C/C=C/C");
    assert_eq!(e.len(), 1);
    assert_eq!((e[0].0, e[0].2.as_str()), (0, "E"));
    let mut ed = Editor::default();
    ed.import("C/C=C/C").unwrap();
    let b = ed.doc().bonds.iter().find(|b| b.id == e[0].1).unwrap();
    assert_eq!(b.o, 2, "the label is on the double bond");
    assert_eq!(labels(r"C/C=C\C")[0].2, "Z");
    // no stereo, no label
    assert!(labels("CCO").is_empty());
}

#[test]
fn the_glue_door_draws_them_and_the_page_too() {
    let req = json!({"import": "C/C=C/C[C@H](N)C(=O)O", "set": ["display.cip=on"], "out": "svg"})
        .to_string();
    let svg = glue::replay(&req).unwrap();
    assert!(svg.contains(">(S)<") && svg.contains(">(E)<"), "{svg}");
    // the plain core replay draws none
    let plain = mzdraw::replay::replay(&req).unwrap();
    assert!(!plain.contains(">(S)<"));
    // an editor with the glue's labeller (what the page has) draws the same picture
    let mut e = Editor::default();
    e.import("C/C=C/C[C@H](N)C(=O)O").unwrap();
    e.labeller = Some(glue::cip_labels);
    e.set("display.cip=on").unwrap();
    assert_eq!(e.save("svg").unwrap(), svg);
    assert!(
        e.lost_on_save("svg").is_empty(),
        "the engine is there: nothing lost"
    );
}

#[test]
fn the_golden_requests_give_the_recorded_bytes() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/log/cip.json");
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let bless = std::env::var("MZDRAW_BLESS").is_ok();
    for case in file["values"].as_array_mut().unwrap().iter_mut() {
        let got = glue::replay(&case["request"].to_string()).unwrap();
        if bless {
            case["out"] = json!(got);
        }
        assert_eq!(case["out"], json!(got), "{}", case["name"]);
    }
    if bless {
        std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap() + "\n").unwrap();
    }
}

#[test]
fn the_labels_of_many_structures_cost_their_sum_with_the_real_engine() {
    // the record of the review: a structure with two open double bonds and open ring centres, 8 and 40 times. Given whole, the
    // engine took 108 s for 8 (exponential in the open sites); given one structure at a time, 40 cost about five times 8. The least
    // CPU time of runs taken in turns, no wall-clock bound
    let one = "CC(C)C=CC(=O)NC1CCC(CC1)C=CC";
    let editor = |n: usize| {
        let mut e = Editor::default();
        e.import(&vec![one; n].join(".")).unwrap();
        e.labeller = Some(glue::cip_labels);
        e.set("display.cip=on").unwrap();
        e
    };
    let (a, b) = (editor(8), editor(40));
    let (small, large) = timing::best_of_pair(
        1,
        3,
        || drop(mzdraw::cip::label(a.doc(), glue::cip_labels)),
        || drop(mzdraw::cip::label(b.doc(), glue::cip_labels)),
    );
    assert!(
        large.as_nanos() <= 10 * small.as_nanos(),
        "8 structures {small:?}, 40 structures {large:?}"
    );
    // nothing refused, nothing capped: these structures are within the caps
    let done = b.cip_labelled();
    assert_eq!((done.capped, done.failed), (0, 0));
    // one structure joined four times over (20 open sites, once past a cap that is gone): given to the engine, which tests only
    // the elements the drawing defines; there is none, so no label and nothing lost
    let mut e = Editor::default();
    // (each copy's last carbon bonds to the next copy's first: one chain)
    e.import(&format!("{}C", one.repeat(4))).unwrap();
    e.labeller = Some(glue::cip_labels);
    e.set("display.cip=on").unwrap();
    let done = e.cip_labelled();
    assert_eq!(mzdraw::layout::pieces(e.doc()).len(), 1);
    assert_eq!(done, mzdraw::cip::Labelled::default());
    assert!(e.cip_notes().is_empty());
    // the CLI (the glue door): nothing in `lost`
    let req = json!({"import": e.doc().to_json(), "set": ["display.cip=on"], "out": "svg", "report": true});
    let r: Value = serde_json::from_str(&glue::replay(&req.to_string()).unwrap()).unwrap();
    assert_eq!(r["lost"], Value::Null, "{r}");
}

/// The amide of the review with its two centres and two double bonds drawn (defined), and without (open).
const DEFINED: &str = "CC(C)/C=C/C(=O)N[C@H]1CC[C@H](CC1)/C=C/C";
const OPEN: &str = "CC(C)C=CC(=O)NC1CCC(CC1)C=CC";

fn drawn(smiles: &str) -> Editor {
    let mut e = Editor::default();
    e.import(smiles).unwrap();
    e.labeller = Some(glue::cip_labels);
    e.set("display.cip=on").unwrap();
    e
}

/// A dodecahedranyl group, and the same with one carbon-13 (the two differ only deep in the cage: the digraph of a centre between
/// them passes the node cap of the engine).
fn cages() -> (String, String) {
    let cage = "C12C3C4C5C1C6C7C2C8C3C9C4C%10C5C6C%11C7C8C9C%10%11".to_string();
    let heavy = cage.replace("C%10%11", "[13CH]%10%11");
    (cage, heavy)
}

#[test]
fn the_engine_alone_is_cheap_on_open_sites_and_the_cap_on_them_is_gone() {
    // pin-bump-3 measured it, pin-bump-4 acts on it: `cip/1` tests only the defined elements of each piece. Given whole, records
    // whose sites are all open cost their sum
    let (a, b) = (drawn(&[OPEN; 8].join(".")), drawn(&[OPEN; 40].join(".")));
    let (small, large) = timing::best_of_pair(
        1,
        3,
        || drop(glue::cip_labels(a.doc())),
        || drop(glue::cip_labels(b.doc())),
    );
    assert!(
        large.as_nanos() <= 10 * small.as_nanos(),
        "8 copies {small:?}, 40 copies {large:?}"
    );
    // a structure with one drawn centre and 60 open ones (once capped at 16 open sites, without a label): labelled now
    let e = drawn(&format!("C[C@H](F){}C", "C(O)".repeat(60)));
    let done = e.cip_labelled();
    assert_eq!(
        (done.labels.len(), done.capped, e.cip_notes().len()),
        (1, 0, 0)
    );
    assert_eq!(
        (done.labels[0].atom, done.labels[0].text.as_str()),
        (2, "S")
    );
    // five drawn centres among thirty open ring and chain atoms: every drawn one labelled
    let e = drawn(&format!(
        "C[C@H](F)[C@H](Cl)[C@@H](Br)C1CCC(CC1)C1CCC(CC1)C1CCC(CC1){}C[C@H](F)[C@H](O)C",
        "C(C)".repeat(24)
    ));
    assert_eq!((e.cip_labelled().labels.len(), e.cip_notes().len()), (5, 0));
}

#[test]
fn open_sites_beside_defined_ones_cost_no_more_than_the_work_limit_of_the_engine() {
    // what the cap on open sites guarded: a joined piece with defined and many open sites. The engine refuses it at its own work
    // limit, as it refuses a piece of defined sites alone that the old cap let through (eight joined copies, 8 open sites): the
    // cost of the first is bounded by a multiple of the second (CPU time, the least of runs taken in turns; no wall-clock bound)
    let reached = drawn(&DEFINED.repeat(8));
    let guarded = drawn(&format!("{DEFINED}{}C", OPEN.repeat(20)));
    for e in [&reached, &guarded] {
        let r = glue::cip_labels(e.doc()).unwrap_err();
        assert_eq!((r.key, r.stage), (mzdraw::cip::TOO_COMPLEX, "sites"));
        assert_eq!(r.atoms, e.doc().atoms.len());
    }
    let (old, new) = timing::best_of_pair(
        1,
        3,
        || drop(glue::cip_labels(reached.doc())),
        || drop(glue::cip_labels(guarded.doc())),
    );
    assert!(
        new.as_nanos() <= 4 * old.as_nanos(),
        "defined alone {old:?}, with 101 open sites {new:?}"
    );
}

#[test]
fn the_refusals_of_the_real_engine_are_lost_items_by_key_stage_and_atoms() {
    let lost = |smiles: &str| -> Value {
        let req =
            json!({"import": smiles, "set": ["display.cip=on"], "out": "svg", "report": true});
        let r: Value = serde_json::from_str(&glue::replay(&req.to_string()).unwrap()).unwrap();
        assert_eq!(r["ok"], json!(true), "{r}");
        r["lost"].clone()
    };
    // past the work limit of a stage: eight joined copies at `sites`, six at `labels`; with a labelled structure beside them,
    // which keeps its label
    let text = format!(
        "{}.{}.C[C@H](N)C(=O)O",
        DEFINED.repeat(8),
        DEFINED.repeat(6)
    );
    assert_eq!(
        lost(&text),
        json!([
            {"key": "draw2.export.cipTooComplex", "n": 1, "stage": "labels", "atoms": 102},
            {"key": "draw2.export.cipTooComplex", "n": 1, "stage": "sites", "atoms": 136},
        ])
    );
    let e = drawn(&text);
    assert_eq!(e.cip_labelled().labels.len(), 1);
    assert_eq!(e.cip_notes(), [(mzdraw::cip::TOO_COMPLEX, 2)]);
    // past the node cap of the label digraphs: a centre between two cages, twice (two structures, one item)
    let (cage, heavy) = cages();
    let one = format!("F[C@H]({cage}){heavy}");
    assert_eq!(
        lost(&format!("{one}.{one}")),
        json!([{"key": "draw2.export.cipDigraphTooBig", "n": 2, "stage": "digraph", "atoms": 42}])
    );
    // a centre past the cap beside one that is labelled: the label is drawn, the centre left out is counted
    let two = format!("F[C@H](Cl)C[C@H]({cage}){heavy}");
    let e = drawn(&two);
    let done = e.cip_labelled();
    assert_eq!((done.labels.len(), done.centres.as_slice()), (1, &[5][..]));
    assert_eq!(
        lost(&two),
        json!([{"key": "draw2.export.cipCentresCapped", "n": 1}])
    );
    // more atoms than the engine labels (404, under the 500 of the editor): its answer has no label and says `skip`; it was
    // taken for "no stereo" before
    let polyol = format!("OC{}CO", "[C@H](O)".repeat(200));
    assert_eq!(
        lost(&polyol),
        json!([{"key": "draw2.export.cipSkipped", "n": 1, "stage": "tooBig", "atoms": 404}])
    );
    // the same polyol at 150 centres is labelled whole
    let e = drawn(&format!("OC{}CO", "[C@H](O)".repeat(150)));
    assert_eq!(
        (e.cip_labelled().labels.len(), e.cip_notes().len()),
        (150, 0)
    );
}
