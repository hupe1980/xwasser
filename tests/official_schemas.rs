//! Compares the structure check with the official schemas, on thousands of altered reports.
//!
//! The schemas may not be part of this repository. With a folder that has them as `1.0.0/`, `1.0.1/`
//! and `external/`, and with `xmllint`:
//!
//! ```sh
//! XWASSER_SCHEMAS=/path/to/schemas cargo test --release --test official_schemas -- --ignored --nocapture
//! ```
//!
//! Nothing is loaded from the network.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use common::{BOTH, codes, complete, open, rec, result, with};
use xwasser::{Report, Severity, Value, Version, check, read};

/// More of the standard than a normal report has.
fn rich(version: Version) -> Report {
    let mut report = complete(version);
    let address = |id: &str| {
        rec(&[
            ("@id", id),
            ("strasse", "Testweg"),
            ("hausnummer", "1"),
            ("postleitzahl", "00000"),
            ("ort", "Teststadt"),
        ])
    };
    let mut set = |path: &str, value: Value| {
        report.set(path, value).unwrap_or_else(|error| panic!("{path}: {error}"));
    };
    set("/@produktversion", "1".into());
    set("/@test", "true".into());
    set("/zusatzinformationen/zustaendigeBehoerdeID", "TEST-2".into());
    set("freigabeUebermittlungBetreiber", true.into());
    set("versionsnummer", "2".into());
    set("korrekturvermerk", "Zweites Ergebnis ergänzt".into());
    set("probe[1]/analyseergebnisParameter[1]/wurdeDerParameterKorrigiert", false.into());
    set("auffaelligkeiten", Value::list(["eins", "zwei"]));
    set("zeitpunktUebermittlungAnSHAPTH", "2026-06-20T12:00:00Z".into());
    set("kommentar", "Ein Kommentar".into());
    set("ortDerLabortaetigkeiten", address("D1"));
    set(
        "anlageNachTrinkwV",
        with(vec![
            ("@id", "T1".into()),
            ("artAnlage", "1010".into()),
            ("nameDerAnlage", "Testanlage".into()),
        ]),
    );
    set(
        "objekt",
        with(vec![("@id", "K1".into()), ("artObjekt", open("1010", "1")), ("nameObjekt", "Testhaus".into())]),
    );
    set("probennahmestelle[1]/objektID", "K1".into());
    set("probennahmestelle[1]/stockwerkProbennahmestelle", "-1".into());
    set(
        "probennahmestelle[1]/mediumAnDerProbennahmestelle",
        Value::list([open("1080", "1"), open("1090", "1")]),
    );
    set(
        "probennahmestelle[2]",
        with(vec![
            ("@id", "S2".into()),
            ("nameProbennahmestelle", "Speicher".into()),
            ("kategorieProbennahmestelle", "1010".into()),
        ]),
    );
    set(
        "probennehmer[2]",
        with(vec![
            ("@id", "N2".into()),
            ("probennehmer", with(vec![("zustaendigeBehoerde", rec(&[("laenderkuerzel", "DEBY")]))])),
        ]),
    );
    let measured = "probe[1]/analyseergebnisParameter[2]";
    set(measured, result(2, "80048", "1010", "1", "1160"));
    set(&format!("{measured}/ausgewertetesAnsatzvolumen"), "100".into());
    set(&format!("{measured}/verknuepfteParameter"), "E1".into());
    set(&format!("{measured}/wurdeDerParameterKorrigiert"), true.into());
    set(&format!("{measured}/messunsicherheitUntersuchungswertRelativ"), "1.5E1".into());
    set(&format!("{measured}/bestimmungsgrenzeLoQ"), "1".into());
    set("probe[1]/konservierungDerProbe", Value::list(["Natriumthiosulfat", "Kühlung"]));
    set("probe[1]/angelieferteProbe", false.into());
    report
}

/// Values at the edges of the simple types of XML Schema and of DIN 91379.
const VALUES: &[&str] = &[
    "",
    " ",
    "1",
    "01",
    "+1",
    "-1",
    "1.",
    ".5",
    "1,5",
    "1e3",
    "1E+3",
    "1e",
    "INF",
    "+INF",
    "NaN",
    "true",
    "TRUE",
    " true ",
    "0",
    "2026-02-29",
    "2024-02-29T24:00:00",
    "2026-06-15T08:00:00",
    "2026-06-15T08:00:00.123456789Z",
    "2026-06-15T08:00:00+14:00",
    "2026-06-15T08:00:00+14:01",
    "2026-06-15T08:00",
    "2026-06-15T23:59:60",
    "-0001-01-01T00:00:00",
    "0000-01-01T00:00:00",
    "12026-01-01T00:00:00",
    "2026-13-01T00:00:00",
    "2026-06-15t08:00:00",
    "2026",
    "26",
    "00000000-0000-4000-8000-00000000000A",
    " 00000000-0000-4000-8000-00000000000A ",
    " XWasser ",
    "00000000-0000-4000-8000-00000000000",
    "{00000000-0000-4000-8000-000000000001}",
    "1010",
    "1010 ",
    "1099",
    "9010",
    "a b",
    "ä1",
    "a:b",
    "-a",
    "a-b.c",
    "QUJD",
    "QUI=",
    "QUJ=",
    "QQ==",
    "QUJ",
    "a\u{308}",
    "K\u{fc}che",
    "\u{2013}",
    "\u{201e}x\u{201c}",
    "\u{20ac}",
    "\u{b5}g/l",
    "\u{b2}",
    "\u{3b1}",
    "\u{430}",
    "\u{1f600}",
    "M\u{302}",
    "M\u{302}\u{308}",
    "\u{a0}",
    "a&#13;b",
    "a&#10;b",
    "a&#9;b",
    "\u{2019}",
    "'",
    "&lt;",
    "~",
    "\u{7f}",
    "\u{ad}",
];

/// Where a written element starts and ends, line by line; the writer puts each on its own line.
fn blocks(lines: &[&str]) -> Vec<(usize, usize)> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut all = Vec::new();
    for (start, line) in lines.iter().enumerate().skip(2) {
        let text = line.trim_start();
        if !text.starts_with('<') || text.starts_with("</") {
            continue;
        }
        let single = text.ends_with("/>") || text.contains("</");
        let end = if single {
            Some(start)
        } else {
            (start + 1..lines.len())
                .find(|at| indent(lines[*at]) == indent(line) && lines[*at].trim_start().starts_with("</"))
        };
        all.extend(end.map(|end| (start, end)));
    }
    all
}

/// Every report that differs from this one in one place, with a word on what was done.
fn altered(xml: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = xml.lines().collect();
    let mut all = vec![("as it is".to_owned(), xml.to_owned())];
    let mut push = |what: String, parts: &[&[&str]]| all.push((what, parts.concat().join("\n")));
    let blocks = blocks(&lines);
    for &(start, end) in &blocks {
        let (before, block, after) = (&lines[..start], &lines[start..=end], &lines[end + 1..]);
        let what = |did: &str| format!("line {}: {did}: {}", start + 1, block[0].trim());
        push(what("removed"), &[before, after]);
        push(what("twice"), &[before, block, block, after]);
        let other = lines.get(start).map(|line| line.replacen('<', "<!-- c --><", 1)).unwrap_or_default();
        push(what("comment"), &[before, &[&other], &block[1..], after]);
        push(what("text behind"), &[before, block, &["text"], after]);
        push(what("unknown behind"), &[before, block, &["<neu/>"], after]);
        if let Some((_, next)) = blocks.iter().find(|(s, _)| *s == end + 1) {
            push(what("swapped"), &[before, &lines[end + 1..=*next], block, &lines[next + 1..]]);
        }
        if start == end {
            let line = block[0];
            if let (Some(open), Some(close)) = (line.find('>'), line.rfind("</")) {
                for value in VALUES {
                    let line = format!("{}{value}{}", &line[..=open], &line[close..]);
                    push(what(&format!("{value:?}")), &[before, &[&line], after]);
                }
            }
        }
    }
    for (start, line) in lines.iter().enumerate().skip(1) {
        let mut from = 0;
        while let Some(at) = line[from..].find("=\"").map(|at| from + at) {
            let end = at + 2 + line[at + 2..].find('"').unwrap();
            let name = line[..at].rfind(' ').unwrap();
            from = end + 1;
            if line[name..at].contains("xmlns") || line[name..at].contains("xsi") {
                continue;
            }
            let what = |did: &str| format!("line {}: {did}: {}", start + 1, &line[name + 1..=end]);
            let mut put = |did: &str, new: &str| {
                let line = format!("{}{new}{}", &line[..name], &line[end + 1..]);
                push(what(did), &[&lines[..start], &[&line], &lines[start + 1..]]);
            };
            put("removed", "");
            put("unknown", &format!("{} neu=\"1\"", &line[name..=end]));
            for value in VALUES {
                put(&format!("{value:?}"), &format!("{}{value}\"", &line[name..at + 2]));
            }
        }
    }
    all
}

fn validate(schema: &Path, catalog: &Path, files: &[PathBuf]) -> Vec<bool> {
    let output = Command::new("xmllint")
        .args(["--noout", "--nonet", "--schema"])
        .arg(schema)
        .args(files)
        .env("XML_CATALOG_FILES", catalog)
        .stdout(Stdio::null())
        .output()
        .expect("xmllint is installed");
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    let mut verdicts = BTreeMap::new();
    for line in said.lines() {
        if let Some(file) = line.strip_suffix(" validates") {
            verdicts.insert(file.to_owned(), true);
        } else if let Some(file) = line.strip_suffix(" fails to validate") {
            verdicts.insert(file.to_owned(), false);
        }
    }
    let of = |file: &PathBuf| {
        *verdicts.get(&*file.to_string_lossy()).unwrap_or_else(|| panic!("no verdict: {said:.2000}"))
    };
    files.iter().map(of).collect()
}

fn catalog(schemas: &Path, folder: &Path) -> PathBuf {
    let external = schemas.join("external");
    let uri = |name: &str| format!("file://{}", external.join(name).display()).replace(' ', "%20");
    let entries: String = [
        ("https://xoev.de/schemata/din/91379/2022-08/din-norm-91379-datatypes.xsd", "din-norm-91379-datatypes.xsd"),
        (
            "http://xoev.de/schemata/basisnachricht/unqualified/g2g/1_1/xoev-basisnachricht-unqualified-g2g_1.1.xsd",
            "xoev-basisnachricht-unqualified-g2g_1.1.xsd",
        ),
        ("http://xoev.de/schemata/code/1_0/xoev-code.xsd", "xoev-code.xsd"),
        ("https://www.w3.org/TR/xmldsig-core/xmldsig-core-schema.xsd", "xmldsig-core-schema.xsd"),
    ]
    .iter()
    .map(|(address, name)| format!("<system systemId=\"{address}\" uri=\"{0}\"/><uri name=\"{address}\" uri=\"{0}\"/>", uri(name)))
    .collect();
    let path = folder.join("catalog.xml");
    let xml = format!("<catalog xmlns=\"urn:oasis:names:tc:entity:xmlns:xml:catalog\">{entries}</catalog>");
    fs::write(&path, xml).unwrap();
    path
}

/// Alters one report in every place and gives the number of cases and the differences.
fn compare(name: &str, xml: &str, schemas: &Path, catalog: &Path, folder: &Path) -> (usize, Vec<String>) {
    let mut differences = Vec::new();
    let version = read(xml.as_bytes()).unwrap().version();
    let schema = schemas.join(version.as_str()).join("xwasser.xsd");
    let cases = altered(xml);
    fs::create_dir_all(folder).unwrap();
    let files: Vec<PathBuf> = (0..cases.len()).map(|at| folder.join(format!("{at}.xml"))).collect();
    for (file, (_, xml)) in files.iter().zip(&cases) {
        fs::write(file, xml).unwrap();
    }
    let theirs: Vec<bool> = thread::scope(|scope| {
        let schema = &schema;
        let parts: Vec<_> = files
            .chunks(files.len() / 3 + 1)
            .map(|part| scope.spawn(move || validate(schema, catalog, part)))
            .collect();
        parts.into_iter().flat_map(|part| part.join().unwrap()).collect()
    });
    for ((what, xml), theirs) in cases.iter().zip(theirs) {
        let ours = match read(xml.as_bytes()) {
            Ok(report) => {
                let check = check(&report);
                let faults: Vec<_> =
                    check.findings.into_iter().filter(|f| f.severity == Severity::Reject).collect();
                // References are part of XML, but this validator does not follow them.
                let only_references =
                    !faults.is_empty() && faults.iter().all(|f| f.code == "unknown-reference");
                if only_references && theirs {
                    continue;
                }
                faults.first().map(|f| format!("{} {}", f.code, f.path))
            }
            Err(error) => Some(error.to_string()),
        };
        // This validator takes "1e" for a number, which XML Schema does not, and it has the letters
        // of an older edition of XML, in which an identifier cannot be a euro sign or a smiley.
        let known = what.contains(": \"1e\":")
            || (what.contains(": id=") && (what.contains('€') || what.contains('😀')));
        if ours.is_none() != theirs && !known {
            differences.push(format!("{name}, {what}: schema says {theirs}, we say {ours:?}"));
        }
    }
    (cases.len(), differences)
}

#[test]
#[ignore = "needs the official schemas and xmllint"]
fn the_same_verdict_as_the_official_schemas() {
    let schemas = PathBuf::from(std::env::var("XWASSER_SCHEMAS").expect("XWASSER_SCHEMAS names the folder"));
    let schemas = schemas.canonicalize().unwrap();
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("official_schemas");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let catalog = catalog(&schemas, &folder);

    let mut bases: Vec<(String, String)> = Vec::new();
    for version in BOTH {
        let report = rich(version);
        assert_eq!(codes(&check(&report)), [("test-message", "/@test")]);
        bases
            .push((format!("own {}", version.as_str()), String::from_utf8(report.write().unwrap()).unwrap()));
    }

    let done: Vec<(usize, Vec<String>)> = thread::scope(|scope| {
        let (schemas, catalog, folder) = (&schemas, &catalog, &folder);
        let one = |(number, (name, xml)): (usize, &'_ (String, String))| {
            let (name, xml) = (name.clone(), xml.clone());
            scope.spawn(move || compare(&name, &xml, schemas, catalog, &folder.join(number.to_string())))
        };
        let running: Vec<_> = bases.iter().enumerate().map(one).collect();
        running.into_iter().map(|part| part.join().unwrap()).collect()
    });
    let count: usize = done.iter().map(|(count, _)| count).sum();
    let differences: Vec<String> = done.into_iter().flat_map(|(_, differences)| differences).collect();
    println!("{count} reports, {} differences", differences.len());
    let _ = fs::remove_dir_all(&folder);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
