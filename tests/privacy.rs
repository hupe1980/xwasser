//! Texts of the report never come back in findings or errors.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{complete, open, rec};
use xwasser::{EditError, Element, Report, Value, Version, check, read};

const SECRET: &str = "Geheim, Erika";

/// Every element and attribute with its path.
fn places(element: Element<'_>, path: &str, all: &mut Vec<String>) {
    let join = |name: &str| {
        if path.is_empty() || path == "/" { format!("{path}{name}") } else { format!("{path}/{name}") }
    };
    all.extend(element.attributes().map(|(name, _)| join(&format!("@{name}"))));
    let mut names: Vec<&str> = Vec::new();
    for child in element.children() {
        names.push(child.name());
        let number = names.iter().filter(|name| **name == child.name()).count();
        let path = join(&format!("{}[{number}]", child.name()));
        if child.children().next().is_none() {
            all.push(path.clone());
        }
        places(child, &path, all);
    }
}

#[test]
fn findings_do_not_repeat_texts() {
    let mut full = complete(Version::V1_0_1);
    full.set("probe[1]/analyseergebnisParameter[1]/parameterauspraegung", open("10001-4", "1")).unwrap();
    full.set("probe[1]/kommentar", "x").unwrap();
    // The laboratory found something, so that the findings about its rating are there too.
    full.set("probe[1]/analyseergebnisParameter[1]/bewertungUntersuchungswert", "1020").unwrap();
    full.set("probe[1]/analyseergebnisParameter[1]/einheitDesUntersuchungswerts/code", "1220").unwrap();
    assert!(check(&full).findings.iter().any(|f| f.code == "laboratory-rating"));
    let mut all = Vec::new();
    places(full.element("/").unwrap(), "/", &mut all);
    assert!(all.len() > 80);
    for path in all {
        let mut report = full.clone();
        match report.set(&path, SECRET) {
            Ok(()) => {}
            Err(EditError::Fixed { .. } | EditError::Shape { .. }) => continue,
            Err(error) => panic!("{path}: {error}"),
        }
        let said = format!("{:?}", check(&report));
        assert!(!said.contains("Geheim") && !said.contains("Erika"), "{path}");
    }
}

#[test]
fn errors_do_not_repeat_texts() {
    let mut report: Report = complete(Version::V1_0_1);
    let errors = [
        report.set("titel", format!("{SECRET}\u{1}")),
        report.set("titel", rec(&[("name", SECRET)])),
        report.set("probe[1]", SECRET),
        report.set("gesamtbewertung/@listVersionID", SECRET),
        report.set("probe[1]/medium", Value::from(SECRET)).and(report.set("probe", SECRET)),
    ];
    for error in errors {
        let error = error.unwrap_err();
        assert!(!format!("{error} {error:?}").contains("Geheim"), "{error}");
    }
    let broken = format!("<a><b>{SECRET}</c></a>");
    let error = read(broken.as_bytes()).unwrap_err();
    assert!(!format!("{error} {error:?}").contains("Geheim"));
}

#[test]
fn findings_about_the_message_do_not_repeat_texts() {
    let mut report = complete(Version::V1_0_1);
    let mut set = |path: &str, value: &str| report.set(path, value).unwrap();
    set("/nachrichtenkopf.g2g/leser/kennung", SECRET);
    set("/nachrichtenkopf.g2g/autor/kennung", "lab:Geheim");
    set("auftraggeber/auftraggeberID", "DUMMY Geheim");
    set("korrekturvermerk", SECRET);
    report.add("/vorgang/anlage", rec(&[("@dokumentID", "Geheim"), ("name", SECRET)])).unwrap();
    let check = check(&report);
    for code in ["address", "placeholder", "correction", "unused-attachment"] {
        assert!(check.findings.iter().any(|f| f.code == code), "{code}");
    }
    assert!(!format!("{check:?}").contains("Geheim"));
}
