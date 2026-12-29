//! The official parameter list, here a small one of our own in the same format.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{RESULT, codes, complete, result};
use xwasser::Verdict::{Exceeded, NoLimit, NotChecked, Within};
use xwasser::{Parameters, ParametersError, Version, check_with};

/// Code, name, group, TEIS code, Octoware key.
const LIST: &[[&str; 5]] = &[
    ["15015", "Blei", "Schwermetalle", "1000", "PB"],
    ["31000", "Testpestizid", "Pestizide", "2000", "TP"],
    ["31001", "Testpestizid A + B", "Pestizide", "2001", ""],
    ["32000", "Testmetabolit", "Nicht relevante Metabolite", "2000", ""],
    ["40000", "Teststoff", "Andere", "", ""],
    ["41000", "Nitrat, neues Verfahren", "Anionen", "", ""],
    ["80057", "Testkeim", "Mikrobiologie", "", ""],
    ["19013", "Testnuklid", "Radioaktivität", "", ""],
    ["31002", "Zweites Testpestizid", "Pestizide", "", ""],
    ["30016", "cis- + trans-Heptachlorepoxid", "Pestizide", "", ""],
    ["30003", "Pestizide gesamt", "Pestizide", "", ""],
];

fn list() -> String {
    let rows: String = LIST
        .iter()
        .map(|row| {
            let columns =
                ["SHAPTH-Parameter-ID", "Parameter", "Stoffgruppe", "TEIS-Code", "Octoware-Schluessel"];
            let values: String = columns
                .iter()
                .zip(row)
                .map(|(name, value)| {
                    format!("<Value ColumnRef=\"{name}\"><SimpleValue>{value}</SimpleValue></Value>")
                })
                .collect();
            format!("<Row>{values}</Row>")
        })
        .collect();
    format!(
        "<gc:CodeList xmlns:gc=\"http://docs.oasis-open.org/codelist/ns/genericode/1.0/\"><SimpleCodeList>{rows}</SimpleCodeList></gc:CodeList>"
    )
}

#[test]
fn finds_parameters() {
    let list = Parameters::read(list().as_bytes()).unwrap();
    assert_eq!(list.iter().count(), LIST.len());
    assert_eq!(list.get("15015").map(|p| (p.name(), p.octoware())), Some(("Blei", "PB")));
    assert!(list.get("1").is_none());
    let codes: Vec<&str> = list.by_teis("2000").map(|p| p.code()).collect();
    assert_eq!(codes, ["31000", "32000"], "one old code, two new ones");
    assert_eq!(list.by_octoware("TP").count(), 1);
    assert_eq!(list.by_teis("").count() + list.by_octoware("").count(), 0);
}

#[test]
fn judges_pesticides() {
    let list = Parameters::read(list().as_bytes()).unwrap();
    let mut report = complete(Version::V1_0_1);
    let mut of = |parameter: &str, value: &str| {
        report.set(RESULT, result(1, parameter, "", value, "1310")).unwrap();
        let mut check = check_with(&report, &list);
        check.findings.retain(|f| f.code == "unknown-code");
        (check.results[0].verdict, check.findings.len())
    };
    assert_eq!(of("31000", "0.00010"), (Within, 0));
    assert_eq!(of("31000", "0.00011"), (Exceeded, 0));
    assert_eq!(of("31001", "0.00001"), (NotChecked, 0));
    assert_eq!(of("32000", "1"), (NoLimit, 0));
    assert_eq!(of("40000", "1"), (NoLimit, 0));
    assert_eq!(of("41000", "1"), (NotChecked, 0), "a new code for something with a limit");
    assert_eq!(of("80057", "1"), (NotChecked, 0), "germs");
    assert_eq!(of("80057", "0"), (NoLimit, 0), "none were found");
    assert_eq!(of("19013", "1"), (NotChecked, 0), "radioactive");
    assert_eq!(of("99999", "1"), (NotChecked, 1));
    assert_eq!(of("15015", "0.002"), (Within, 0));
}

#[test]
fn the_list_is_no_longer_said_to_be_missing() {
    let list = Parameters::read(list().as_bytes()).unwrap();
    let check = check_with(&complete(Version::V1_0_1), &list);
    assert_eq!(codes(&check), []);
    assert!(
        !check
            .not_run
            .iter()
            .any(|text| text.contains("shapth-parameter,") || text.contains("shapth-parameter."))
    );
}

#[test]
fn refuses_other_files() {
    assert_eq!(Parameters::read(b"x").unwrap_err(), ParametersError::NotXml);
    assert_eq!(Parameters::read(b"<a/>").unwrap_err(), ParametersError::NotTheList);
    assert_eq!(Parameters::read(b"<!DOCTYPE a><a/>").unwrap_err(), ParametersError::NotXml);
    assert_eq!(
        Parameters::read(list().replace("Parameter\"", "Name\"").as_bytes()).unwrap_err(),
        ParametersError::NotTheList
    );
}

#[test]
fn adds_up_pesticides() {
    let list = Parameters::read(list().as_bytes()).unwrap();
    let of = |results: &[(&str, &str, &str)]| {
        let mut report = complete(Version::V1_0_1);
        report.remove(RESULT).unwrap();
        for (number, (parameter, sign, value)) in results.iter().enumerate() {
            let value = result(number + 1, parameter, sign, value, "1310");
            report.add("probe[1]/analyseergebnisParameter", value).unwrap();
        }
        let check = check_with(&report, &list);
        let over = |f: &&xwasser::Finding| f.code == "limit-exceeded" && f.text.contains("Pestizide-gesamt");
        (check.findings.iter().filter(over).count(), check.is_complete())
    };
    assert_eq!(of(&[("31000", "", "0.0001"), ("31002", "1010", "0.00002")]), (0, true));
    assert_eq!(of(&[("31000", "", "0.0003"), ("31002", "", "0.0003")]), (1, true));
    assert_eq!(of(&[("31000", "", "0.0001"), ("31002", "1060", "")]), (0, false));
    // Too much together does not silence a value that could not be compared.
    let mut report = complete(Version::V1_0_1);
    report.set(RESULT, result(1, "31000", "", "0.0006", "1310")).unwrap();
    let second = report.add("probe[1]/analyseergebnisParameter", result(2, "31002", "", "0.3", "")).unwrap();
    report.set(&format!("{second}/bewertungUntersuchungswert"), "1020").unwrap();
    assert!(check_with(&report, &list).findings.iter().any(|f| f.code == "laboratory-rating"));
    // Two forms of one substance with a limit of its own.
    assert_eq!(of(&[("31000", "", "0.00005"), ("30016", "1010", "0.00001")]), (0, true));
    assert_eq!(of(&[("31000", "", "0.00049"), ("30016", "", "0.00003")]), (1, true));
    // Said by the laboratory: once is enough.
    assert_eq!(of(&[("31000", "", "0.0003"), ("31002", "", "0.0003"), ("30003", "", "0.0006")]), (1, true));
}

#[test]
fn germs_found_or_not_found() {
    let list = Parameters::read(list().as_bytes()).unwrap();
    let of = |class: &str, sign: &str, value: &str| {
        let mut report = complete(Version::V1_0_1);
        report.set(RESULT, result(1, "80057", sign, value, "1460")).unwrap();
        let class = common::open(&format!("80057{class}"), "5");
        report.set(&format!("{RESULT}/parameterauspraegung"), class).unwrap();
        check_with(&report, &list).results[0].verdict
    };
    assert_eq!(of("-2", "", ""), NoLimit);
    assert_eq!(of("-1", "", ""), NotChecked);
    assert_eq!(of("-1", "1050", ""), NotChecked, "found and not found");
    assert_eq!(of("-1", "", "0"), NotChecked);
}
