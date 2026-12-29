//! New reports.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{BOTH, codes, complete};
use xwasser::{Report, Version, check, read};

#[test]
fn a_new_report_is_complete_and_reads_back() {
    for version in BOTH {
        let report = complete(version);
        assert_eq!(codes(&check(&report)), []);
        let written = report.write().unwrap();
        let again = read(&written).unwrap();
        assert_eq!(again.version(), version);
        assert_eq!(codes(&check(&again)), []);
        assert_eq!(again.write().unwrap(), written);
    }
}

#[test]
fn the_versions_differ_where_the_standard_does() {
    let rating = "probe[1]/analyseergebnisParameter[1]/bewertungUntersuchungswert/@listVersionID";
    assert_eq!(complete(Version::V1_0_0).get(rating), Some("1"));
    assert_eq!(complete(Version::V1_0_1).get(rating), Some("2"));
}

#[test]
fn any_order_of_edits_gives_the_order_of_the_standard() {
    let mut report = Report::new(Version::V1_0_1, "Testprogramm", "Testlabor").unwrap();
    for name in ["swVersion", "titel", "versionsnummer", "kommentar", "auftragsnummer"] {
        report.set(name, "1").unwrap();
    }
    assert!(!codes(&check(&report)).iter().any(|(code, _)| *code == "order"));
    let names: Vec<&str> = report.element("").unwrap().children().map(|e| e.name()).collect();
    assert_eq!(names, ["versionsnummer", "auftragsnummer", "titel", "swVersion", "kommentar"]);
}

#[test]
fn a_draft_can_be_written_and_read() {
    let report = Report::new(Version::V1_0_1, "Testprogramm", "Testlabor").unwrap();
    let again = read(&report.write().unwrap()).unwrap();
    assert!(!check(&again).is_clean());
    assert!(Report::new(Version::V1_0_1, "a\u{0}", "b").is_err());
}
