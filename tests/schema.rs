//! The structure of the standard.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{BOTH, RESULT, codes, complete, complete_xml, found, rec, uuid};
use xwasser::{Severity, Verdict, Version, check, read};

/// Changes the text of the file, and gives the findings.
fn after(from: &str, to: &str) -> Vec<(&'static str, String, Option<usize>)> {
    let xml = complete_xml(Version::V1_0_1);
    assert!(xml.contains(from), "{from}");
    let check = check(&read(xml.replacen(from, to, 1).as_bytes()).unwrap());
    check.findings.iter().map(|f| (f.code, f.path.clone(), f.line)).collect()
}

fn one(from: &str, to: &str) -> (&'static str, String) {
    let mut found = after(from, to);
    assert_eq!(found.len(), 1, "{to}: {found:?}");
    let (code, path, line) = found.remove(0);
    assert!(line.is_some());
    (code, path)
}

#[test]
fn one_finding_for_one_fault() {
    let is = |found: (&'static str, String), code: &str, path: &str| {
        assert_eq!((found.0, found.1.as_str()), (code, path));
    };
    let title = "<xwas:titel>Prüfbericht zum Testen</xwas:titel>";
    is(one(title, ""), "missing", "titel");
    is(one(title, &format!("{title}{title}")), "too-many", "titel[2]");
    is(one(title, &format!("{title}<xwas:neu/>")), "unknown-element", "neu");
    is(one(title, &format!("{title}<titel/>")), "unknown-element", "titel[2]");
    let foreign = one(title, &format!("{title}<f:titel xmlns:f=\"urn:f\"/>"));
    is(foreign, "unknown-element", "");
    is(one(title, &format!("{title}Text")), "text", "");
    is(one(title, "<xwas:titel>Pru\u{308}fbericht – neu</xwas:titel>"), "character", "titel");
    is(one("<xwas:titel>", "<xwas:titel id=\"x\">"), "unknown-attribute", "titel/@id");
    is(one("<xwas:versionsnummer>1", "<xwas:versionsnummer>1.5"), "invalid-value", "versionsnummer");
    is(one(&uuid(903), "keine"), "invalid-value", "pruefberichtUUID");
    is(one(&uuid(903), &format!(" {}", uuid(903))), "invalid-value", "pruefberichtUUID");
    is(one("<code>1030<", "<code>1099<"), "unknown-code", "gesamtbewertung/code");
    is(
        one("gesamtbewertung\" listVersionID=\"2\"", "gesamtbewertung\" listVersionID=\"1\""),
        "fixed-value",
        "gesamtbewertung/@listVersionID",
    );
    is(one(" id=\"E1\"", ""), "missing-attribute", &format!("{RESULT}/@id"));
    is(one(" id=\"E1\"", " id=\"P1\""), "duplicate-id", &format!("{RESULT}/@id"));
    let attachments = "<xwas:anlage dokumentID=\"D1\"/>".repeat(2);
    let twice = after("</xwas:vorgang>", &format!("{attachments}</xwas:vorgang>"));
    assert!(twice.iter().any(|(code, path, _)| {
        (*code, path.as_str()) == ("duplicate-id", "/vorgang/anlage[2]/@dokumentID")
    }));
    is(one(">U1<", ">U2<"), "unknown-reference", &format!("{RESULT}/zugelasseneUntersuchungsstelle"));
    is(one("standard=\"XWasser\"", "standard=\"XWasse\""), "fixed-value", "/@standard");
    is(one("standard=\"XWasser\"", "standard=\" XWasser \""), "fixed-value", "/@standard");
}

/// An element that only looks like the value is not used as one.
#[test]
fn a_foreign_value_is_no_value() {
    let tag = "xwas:untersuchungswertParameter";
    let xml = complete_xml(Version::V1_0_1);
    let own = format!("<{tag}>0.002</{tag}>");
    let foreign = "<f:untersuchungswertParameter xmlns:f=\"urn:f\">0.001</f:untersuchungswertParameter>";
    assert!(xml.contains(&own));
    for (now, verdict) in [
        (foreign.to_owned(), Verdict::NotChecked),
        (format!("{foreign}{}", own.replace("0.002", "0.012")), Verdict::Exceeded),
    ] {
        let check = check(&read(xml.replace(&own, &now).as_bytes()).unwrap());
        assert_eq!(check.results[0].verdict, verdict);
        assert_eq!(found(&check, "unknown-element").len(), 1);
    }
}

#[test]
fn order_and_choice() {
    let xml = complete_xml(Version::V1_0_1);
    let title = "<xwas:titel>Prüfbericht zum Testen</xwas:titel>";
    let moved =
        xml.replace(title, "").replace("<xwas:auftragsnummer>", &format!("{title}<xwas:auftragsnummer>"));
    let check = check(&read(moved.as_bytes()).unwrap());
    assert_eq!(found(&check, "order").len(), 1, "{:?}", codes(&check));
    assert_eq!(check.findings.len(), 1, "said once: {:?}", codes(&check));
    assert_eq!(check.findings[0].severity, Severity::Reject);

    let plan = "<xwas:vorgangType><xwas:jahresbericht id=\"J1\"/>";
    assert!(
        after("<xwas:vorgangType>", plan)
            .iter()
            .any(|(code, path, _)| *code == "choice" && path == "/vorgang/vorgangType")
    );
}

#[test]
fn the_order_at_the_top_differs_between_the_versions() {
    for version in BOTH {
        let mut report = complete(version);
        report.set("/zusatzinformationen/zustaendigeBehoerdeID", "TEST-2").unwrap();
        assert_eq!(codes(&check(&report)), []);
        let xml = String::from_utf8(report.write().unwrap()).unwrap();
        let first = xml.find("<xwas:zusatzinformationen").unwrap() < xml.find("<xwas:vorgang>").unwrap();
        assert_eq!(first, version == Version::V1_0_1);
    }
}

#[test]
fn all_faults_at_once() {
    let mut report = complete(Version::V1_0_1);
    report.remove("titel").unwrap();
    report.set("swVersion", "1 – 2").unwrap();
    report.set("probe[1]/zeitpunktProbennahme", "15.06.2026").unwrap();
    report.set("probe[1]/konformitaetsbewertungDerProbe", "9").unwrap();
    assert_eq!(check(&report).findings.len(), 4);
}

#[test]
fn a_line_is_that_of_the_element() {
    let xml = complete_xml(Version::V1_0_1).replace("0.002", "0,002");
    let line = xml.lines().position(|line| line.contains("0,002")).unwrap() + 1;
    let check = check(&read(xml.as_bytes()).unwrap());
    assert_eq!(found(&check, "invalid-value")[0].line, Some(line));
    // An element that is new has no line.
    let mut report = complete(Version::V1_0_1);
    report.set("versionsnummer", "x").unwrap();
    assert_eq!(xwasser::check(&report).findings[0].line, None);
}

#[test]
fn empty_reports_say_what_is_missing() {
    for version in BOTH {
        let mut report = xwasser::Report::new(version, "Testprogramm", "Testlabor").unwrap();
        report.add("probe", rec(&[("@id", "P1")])).unwrap();
        let check = check(&report);
        assert!(check.findings.iter().all(|f| f.code.starts_with("missing")), "{:?}", codes(&check));
        assert!(check.findings.len() > 30);
        assert!(check.not_run.iter().any(|text| text.contains("kein Ergebnis")));
    }
}

/// A path of a finding leads to the element it is about, also between others that do not belong there.
#[test]
fn paths_lead_to_the_element() {
    let title = "<xwas:titel>Prüfbericht zum Testen</xwas:titel>";
    let xml = complete_xml(Version::V1_0_1)
        .replace(title, &format!("<titel>a</titel><neu>1</neu>{title}<neu>2</neu>"));
    let report = read(xml.as_bytes()).unwrap();
    let check = check(&report);
    let found: Vec<_> = found(&check, "unknown-element").iter().map(|f| report.get(&f.path)).collect();
    assert_eq!(found, [Some("a"), Some("1"), Some("2")]);
}

#[test]
fn a_named_type_is_said_to_be_unchecked() {
    let typed = "<xwas:titel xsi:type=\"xwas:T\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">";
    let xml = complete_xml(Version::V1_0_1).replace("<xwas:titel>", typed);
    let checked = check(&read(xml.as_bytes()).unwrap());
    assert_eq!(codes(&checked), []);
    assert!(checked.not_run.iter().any(|text| text.contains("xsi:type")));
    let nil = after("<xwas:titel>", &typed.replace("xsi:type", "xsi:nil"));
    assert_eq!((nil[0].0, nil[0].1.as_str()), ("unknown-attribute", "titel"));
}
