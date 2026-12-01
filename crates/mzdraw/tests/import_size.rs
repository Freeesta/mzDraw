//! The size limit of an import (`io::MAX_ATOMS`): every format that is read as a structure text is refused above it with
//! `error.draw2.importSize`, before the layout runs, in time that grows with the text; below it nothing changes. And the import of a
//! drawing that has its coordinates grows with its size, not with its square (the classes of the stereo marks were quadratic).
//! Synthetic structures only. Times are the CPU time of the thread, compared as ratios (`support/timing.rs`), never against a clock.

#[path = "support/timing.rs"]
mod timing;

use mzdraw::io::{import, IMPORT_SIZE, MAX_ATOMS};
use mzdraw::Document;
use mzlab_mol::{Coords, Mol};
use std::time::Duration;

/// A molecule from SMILES with coordinates along a zigzag (no layout runs on it), whatever its shape: atoms in the order of the text.
fn placed(smiles: &str) -> Mol {
    let mut m = Mol::from_smiles(smiles).unwrap();
    let xy = (0..m.atoms.len())
        .map(|i| vec![i as f64 * 1.3, if i % 2 == 0 { 0.0 } else { 0.75 }])
        .collect();
    m.coords = Some(Coords {
        dim: 2,
        xy,
        from: "synthetic".into(),
    });
    m
}

fn chain(n: usize) -> Mol {
    placed(&"C".repeat(n))
}

fn drawn(n: usize) -> Document {
    Document::from_mol(&chain(n)).0
}

/// `n` atoms of benzene rings joined in a row, hexagons one after the other along x (placed by hand: the layout of `mzlab-mol` is
/// what this file keeps out of the timing).
fn rings(n: usize) -> Mol {
    let units = n / 6;
    let mut smiles = String::from("c1ccccc1");
    for _ in 1..units {
        smiles += "-c1ccccc1";
    }
    let mut m = Mol::from_smiles(&smiles).unwrap();
    let xy = (0..m.atoms.len())
        .map(|i| {
            let (unit, k) = ((i / 6) as f64, (i % 6) as f64);
            let a = k * std::f64::consts::PI / 3.0;
            vec![unit * 3.0 + a.cos(), a.sin()]
        })
        .collect();
    m.coords = Some(Coords {
        dim: 2,
        xy,
        from: "synthetic".into(),
    });
    m
}

/// A molfile (V2000: at most 999 atoms) of a chain.
fn v2000(n: usize) -> String {
    assert!(n <= 999);
    let t = chain(n).to_molfile("synthetic");
    assert!(t.contains("V2000"));
    t
}

/// Texts of `n` atoms, one per format that reads a structure text, as (name, text); formats that put at most 999 atoms in a record
/// (V2000, RXN, SDF) are built of records.
fn texts(n: usize) -> Vec<(&'static str, String)> {
    let records = |n: usize| -> Vec<String> {
        let mut left = n;
        let mut out = Vec::new();
        while left > 0 {
            let k = left.min(999);
            out.push(v2000(k));
            left -= k;
        }
        out
    };
    let d = drawn(n);
    let rxn = {
        // one reactant and the rest products: the structures of the sides, in 999-atom records
        let mut all = records(n);
        let first = all.remove(0);
        let mut t = format!(
            "$RXN\n\n  synthetic\n\n{:3}{:3}\n$MOL\n{first}",
            1,
            all.len()
        );
        for r in &all {
            t += &format!("$MOL\n{r}");
        }
        t
    };
    vec![
        ("smiles", "C".repeat(n)),
        ("v3000", d.to_molfile_v3000()),
        ("sdf", records(n).join("$$$$\n") + "$$$$\n"),
        ("rxn", rxn),
        ("ket", d.to_ket()),
        ("cdxml", d.to_cdxml()),
        ("cml", d.to_cml()),
    ]
}

#[test]
fn a_file_above_the_cap_is_refused_with_its_key_in_every_format() {
    for (name, text) in texts(MAX_ATOMS + 1) {
        assert_eq!(import(&text).map(|_| ()), Err(IMPORT_SIZE), "{name}");
    }
    assert_eq!(IMPORT_SIZE, "error.draw2.importSize");
}

#[test]
fn a_file_at_the_cap_is_read_as_before() {
    // the formats that carry coordinates (a SMILES at the cap is read too, with its layout: the next test, a smaller one, covers it)
    for (name, text) in texts(MAX_ATOMS) {
        if name == "smiles" {
            continue;
        }
        let (d, info) = import(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(d.atoms.len(), MAX_ATOMS, "{name}");
        assert!(!info.placeholder, "{name}");
    }
}

#[test]
fn a_smiles_below_the_cap_is_laid_out_and_one_above_it_is_not() {
    let (d, info) = import(&"C".repeat(500)).unwrap();
    assert!(info.placeholder && d.atoms.len() == 500);
    assert_eq!(import(&"C".repeat(MAX_ATOMS + 1)).err(), Some(IMPORT_SIZE));
}

#[test]
fn the_cap_is_counted_over_all_the_records_of_a_file() {
    // 64 lines a little over a 64th of the cap: each record is small, the file is not
    let lines = format!("{}\n", "C".repeat(MAX_ATOMS / 64 + 1)).repeat(64);
    assert_eq!(import(&lines).err(), Some(IMPORT_SIZE));
    // a molfile record too: seven records of 999 atoms
    let sdf = vec![v2000(999); MAX_ATOMS / 999 + 1].join("$$$$\n") + "$$$$\n";
    assert_eq!(import(&sdf).err(), Some(IMPORT_SIZE));
    // a reaction SMILES counts both sides
    let reaction = format!(
        "{}>>{}",
        "C".repeat(MAX_ATOMS / 2),
        "C".repeat(MAX_ATOMS / 2 + 1)
    );
    assert_eq!(import(&reaction).err(), Some(IMPORT_SIZE));
    // the same text a little smaller is read
    let ok = format!("{}\n", "C".repeat(10)).repeat(64);
    assert_eq!(import(&ok).unwrap().0.atoms.len(), 640);
}

#[test]
fn a_document_of_the_page_has_no_such_limit() {
    // `mzdraw/1` is no structure text: it is what the page saves and what a log builds, and it is read as it was
    let d = drawn(MAX_ATOMS + 1000);
    let (back, info) = import(&d.to_json()).unwrap();
    assert_eq!(
        (back.atoms.len(), info.format),
        (MAX_ATOMS + 1000, "mzdraw")
    );
}

#[test]
fn the_refusal_does_not_read_the_file() {
    // linear in the size of the text, whatever the format: eight times the atoms is at most eight times and a half the time (a
    // quadratic refusal would be sixteen times)
    for (name, small, big) in {
        let (a, b) = (texts(2 * MAX_ATOMS), texts(8 * MAX_ATOMS));
        a.into_iter()
            .zip(b)
            .map(|((n, a), (_, b))| (n, a, b))
            .collect::<Vec<_>>()
    } {
        let refuse = |t: &str| {
            timing::best_of(1, 3, || {
                assert_eq!(import(t).err(), Some(IMPORT_SIZE));
            })
        };
        let (s, b) = (refuse(&small), refuse(&big));
        eprintln!("{name}: 2x cap {s:?}, 8x cap {b:?}");
        assert!(
            b.as_secs_f64() < 8.5 * s.as_secs_f64() + 0.005,
            "{name}: {s:?} for twice the cap, {b:?} for eight times"
        );
    }
}

#[test]
fn a_smiles_above_the_cap_is_refused_before_the_layout_that_costs_the_time() {
    // the refusal of a long SMILES costs less than the layout of a short one: the layout of a chain is quadratic, the refusal reads
    // the text once
    let (refused, laid_out) = timing::best_of_pair(
        1,
        3,
        || {
            assert_eq!(
                import(&"C".repeat(100 * MAX_ATOMS)).err(),
                Some(IMPORT_SIZE)
            );
        },
        || {
            import(&"C".repeat(MAX_ATOMS / 2)).unwrap();
        },
    );
    eprintln!("refused 100x cap {refused:?}, laid out half the cap {laid_out:?}");
    assert!(refused < laid_out);
}

/// A growth test: four times the atoms takes less than eight times the time (linear is four, quadratic sixteen); the little extra
/// takes up what the clock cannot resolve. The two imports are taken in turns on the CPU clock of the thread (after one that is not
/// timed), the least of each is the cost, and the rounds go on (5 at least, 30 at most) until the bound holds: noise only adds time,
/// so a loaded machine that slowed the big runs for a while gets the rounds it needs to have a clean one, and a quadratic import
/// breaks the bound in every round and fails after the last.
fn grows_like_the_size(what: &str, small: &str, big: &str) {
    let within = |t: &[Duration; 2]| t[1].as_secs_f64() < 8.0 * t[0].as_secs_f64() + 0.005;
    let t = timing::best_of_set(
        1,
        5,
        30,
        &mut [
            &mut || {
                import(small).unwrap();
            },
            &mut || {
                import(big).unwrap();
            },
        ],
        within,
    );
    eprintln!(
        "{what}: {:?} then {:?}, ratio {:.2}",
        t[0],
        t[1],
        t[1].as_secs_f64() / t[0].as_secs_f64()
    );
    assert!(
        within(&t),
        "{what}: {:?} for a quarter of the atoms, {:?}",
        t[0],
        t[1]
    );
}

#[test]
fn the_import_of_a_drawing_with_coordinates_grows_with_its_size_up_to_the_cap() {
    // a little under the cap: the texts below add a few atoms of their own
    let (a, b) = ((MAX_ATOMS - 8) / 4, MAX_ATOMS - 8);
    // rings: the double bonds of the rings are looked at for the stereo marks of the drawing (that search was one pass over the
    // molecule for each of them)
    grows_like_the_size(
        "rings (V3000)",
        &Document::from_mol(&rings(a)).0.to_molfile_v3000(),
        &Document::from_mol(&rings(b)).0.to_molfile_v3000(),
    );
    // a long chain with an end `C(C)=C`: the two methyls are equal, and the classes of the atoms are refined to the other end of
    // the chain to know it
    let alk = |n: usize| placed(&format!("CC(C)=C{}", "C".repeat(n))).to_molfile("synthetic");
    grows_like_the_size("a long chain with a double bond", &alk(a), &alk(b));
    // wedges: a stereo centre at every fourth atom
    let stereo =
        |n: usize| placed(&format!("C{}", "[C@H](F)(Cl)".repeat(n / 4))).to_molfile("synthetic");
    grows_like_the_size("a stereo centre every fourth atom", &stereo(a), &stereo(b));
}

/// A reaction data file: one molecule record after another (`$MFMT`), each a V2000 molfile of at most 999 atoms.
fn rdf(n: usize) -> String {
    let mut left = n;
    let mut out = String::from("$RDFILE 1\n");
    while left > 0 {
        let k = left.min(999);
        out += &format!("$MFMT\n{}", v2000(k));
        left -= k;
    }
    out
}

/// A Marvin document with the atoms in array form (`atomID`, `elementType`, `x2`, `y2` as lists), in one molecule.
fn mrv(n: usize) -> String {
    let ids: Vec<String> = (1..=n).map(|i| format!("a{i}")).collect();
    let xs: Vec<String> = (0..n).map(|i| format!("{}", i as f64 * 1.5)).collect();
    format!(
        "<cml><MDocument><MChemicalStruct><molecule molID=\"m1\"><atomArray atomID=\"{}\" elementType=\"{}\" x2=\"{}\" y2=\"{}\"/></molecule></MChemicalStruct></MDocument></cml>",
        ids.join(" "),
        vec!["C"; n].join(" "),
        xs.join(" "),
        vec!["0"; n].join(" ")
    )
}

#[test]
fn a_record_of_v2000_holds_at_most_999_atoms_so_it_reaches_the_cap_only_in_a_file_of_records() {
    // one V2000 record is read as it was (it can never be above the cap)
    let (d, info) = import(&v2000(999)).unwrap();
    assert_eq!((d.atoms.len(), info.records), (999, 1));
    // the records of an SDF, a reaction file and a data file add up: just at the cap, and one atom above it
    let sdf = |n: usize| {
        let mut left = n;
        let mut records = Vec::new();
        while left > 0 {
            let k = left.min(999);
            records.push(v2000(k));
            left -= k;
        }
        records.join("$$$$\n") + "$$$$\n"
    };
    assert_eq!(import(&sdf(MAX_ATOMS)).unwrap().0.atoms.len(), MAX_ATOMS);
    assert_eq!(import(&sdf(MAX_ATOMS + 1)).err(), Some(IMPORT_SIZE));
}

#[test]
fn a_data_file_and_a_marvin_document_are_refused_above_the_cap_and_read_at_it() {
    assert_eq!(import(&rdf(MAX_ATOMS)).unwrap().0.atoms.len(), MAX_ATOMS);
    assert_eq!(import(&rdf(MAX_ATOMS + 1)).err(), Some(IMPORT_SIZE));
    let (d, info) = import(&mrv(MAX_ATOMS)).unwrap();
    assert_eq!((d.atoms.len(), info.format), (MAX_ATOMS, "cml"));
    assert_eq!(import(&mrv(MAX_ATOMS + 1)).err(), Some(IMPORT_SIZE));
}

#[test]
fn the_refusal_names_its_two_numbers_for_the_page_and_the_cli() {
    // the CLI route: the line on stderr carries `max` (the limit) and `atoms` (what was counted when it was crossed)
    let request = serde_json::json!({ "import": "C".repeat(MAX_ATOMS + 1) }).to_string();
    let line = mzdraw::replay::replay_at(&request, 0)
        .unwrap_err()
        .to_json();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(v["error_key"], IMPORT_SIZE);
    assert_eq!(v["class"], "refused");
    assert_eq!(v["params"]["max"], MAX_ATOMS);
    assert_eq!(v["params"]["atoms"], MAX_ATOMS + 1);
    // a file of records counts the atoms of the records read up to the one that crossed the limit
    let lines = format!("{}\n", "C".repeat(MAX_ATOMS / 64 + 1)).repeat(64);
    let request = serde_json::json!({ "import": lines }).to_string();
    let v: serde_json::Value = serde_json::from_str(
        &mzdraw::replay::replay_at(&request, 0)
            .unwrap_err()
            .to_json(),
    )
    .unwrap();
    let atoms = v["params"]["atoms"].as_u64().unwrap() as usize;
    assert!(
        atoms > MAX_ATOMS && atoms <= 64 * (MAX_ATOMS / 64 + 1),
        "{atoms}"
    );
    // the same two numbers are what the bridge gives the page
    assert_eq!(
        mzdraw::io::size_params(),
        format!("{{\"max\":{MAX_ATOMS},\"atoms\":{atoms}}}")
    );
    // a refusal of another kind has no such params
    let other = mzdraw::replay::replay_at(r#"{"import":"C(C"}"#, 0)
        .unwrap_err()
        .to_json();
    assert!(!other.contains("\"max\""), "{other}");
}

#[test]
fn the_text_of_the_page_takes_both_numbers_from_the_params_and_writes_none() {
    let lang = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/lang/mzdraw.js"
    ))
    .unwrap();
    let line = lang
        .lines()
        .find(|l| l.contains("\"error.draw2.importSize\""))
        .expect("the page has a text for the key");
    assert!(line.contains("{max}") && line.contains("{atoms}"), "{line}");
    // the whole message, after the key and its colon (the text itself has a colon)
    let text = line.split_once("\": ").map(|(_, t)| t).unwrap();
    assert!(text.contains("reads: nothing was drawn"), "{text}");
    assert!(!text.chars().any(|c| c.is_ascii_digit()), "{text}");
}
