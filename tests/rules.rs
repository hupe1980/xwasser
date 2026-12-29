//! One report that breaks each Business Rule, and one that keeps it.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{BOTH, RESULT, codes, complete, found, open, result, with};
use xwasser::{Report, Severity, Value, Version, check};

fn at(name: &str) -> String {
    format!("{RESULT}/{name}")
}

fn set(report: &mut Report, path: &str, value: impl Into<Value>) {
    report.set(path, value).unwrap();
}

#[test]
fn a_complete_report_is_clean() {
    for version in BOTH {
        let check = check(&complete(version));
        assert_eq!(codes(&check), []);
        assert!(check.is_clean());
        // What the check cannot see is said, once each.
        assert!(check.not_run.iter().any(|text| text.contains("Registern von SHAPTH")));
        assert!(check.not_run.iter().any(|text| text.contains("shapth-parameter")));
    }
}

/// Chemistry, microbiology and Legionella as a laboratory reports them, and nothing to complain about.
#[test]
fn a_usual_report_has_no_finding() {
    let cold = [
        ("15015", "1010", "0.0010", "1310"),
        ("15025", "", "0.34", "1310"),
        ("15038", "", "0.0021", "1310"),
        ("12005", "", "18.4", "1310"),
        ("12006", "1010", "0.020", "1310"),
        ("12025", "", "0.21", "1310"),
        ("11008", "", "7.62", "9020"),
        ("11015", "", "612", "1420"),
        ("11000", "", "11.8", ""),
        ("80001", "", "0", "1160"),
        ("80000", "", "0", "1160"),
        ("80045", "", "4", "1180"),
        ("80046", "", "0", "1180"),
        ("11028", "", "0.12", "1220"),
    ];
    for version in BOTH {
        let mut report = complete(version);
        report.remove(RESULT).unwrap();
        for (number, (parameter, sign, value, unit)) in cold.into_iter().enumerate() {
            report
                .add("probe[1]/analyseergebnisParameter", result(number, parameter, sign, value, unit))
                .unwrap();
        }
        let mut warm = report.clone();
        warm.set("probe[1]/medium", open("1090", "1")).unwrap();
        warm.set("probe[1]/analyseergebnisParameter", Value::list([result(1, "80048", "1010", "1", "1160")]))
            .unwrap();
        set(&mut warm, &at("bewertungUntersuchungswert"), "1080");
        set(&mut warm, &at("bestimmungsgrenzeLoQ"), "1");
        set(&mut warm, &at("ausgewertetesAnsatzvolumen"), "100");
        for report in [report, warm] {
            let check = check(&report);
            assert_eq!(codes(&check), []);
            assert!(check.is_complete(), "{:?}", check.results);
        }
    }
}

type Edit = fn(&mut Report);

/// What makes the rule apply, the code and path of the finding, and what keeps the rule.
#[test]
fn dependent_fields() {
    let cases: &[(Edit, &str, &str, Edit)] = &[
        (
            |r| set(r, &at("bewertungUntersuchungswert"), "1080"),
            "missing-dependent",
            &at("bestimmungsgrenzeLoQ"),
            |r| {
                set(r, &at("bestimmungsgrenzeLoQ"), "0.002");
                set(r, &at("ergaenzungZumUntersuchungswertParameter"), "1010");
            },
        ),
        (
            |r| set(r, &at("bewertungUntersuchungswert"), "1070"),
            "sign-missing",
            &at("ergaenzungZumUntersuchungswertParameter"),
            |r| set(r, &at("ergaenzungZumUntersuchungswertParameter"), "1020"),
        ),
        (
            |r| set(r, &at("akkreditierteDurchfuehrungAnalyse"), false),
            "missing-dependent",
            &at("kommentar"),
            |r| set(r, &at("kommentar"), "Probenvorbereitung"),
        ),
        (
            |r| set(r, RESULT, result(1, "80048", "", "0", "1160")),
            "missing-dependent",
            &at("ausgewertetesAnsatzvolumen"),
            |r| set(r, &at("ausgewertetesAnsatzvolumen"), "100"),
        ),
        (
            |r| set(r, &at("parameterauspraegung"), open("10001-4", "1")),
            "missing-dependent",
            &at("parameterwertErgaenzung"),
            |r| set(r, &at("parameterwertErgaenzung"), "leicht gelb"),
        ),
        (
            |r| set(r, &at("untersuchungsverfahren[1]"), open("3200", "3")),
            "missing-dependent",
            &at("ergaenzungZumUntersuchungsverfahren"),
            |r| set(r, &at("ergaenzungZumUntersuchungsverfahren"), "Hausverfahren 7"),
        ),
        (
            |r| set(r, "probe[1]/medium", open("9010", "1")),
            "missing-dependent",
            "probe[1]/ergaenzungZumMedium",
            |r| set(r, "probe[1]/ergaenzungZumMedium", "Eis"),
        ),
        (
            |r| set(r, "probe[1]/probennahmeverfahren[1]", open("9010", "3")),
            "missing-dependent",
            "probe[1]/kommentarZurProbennahme",
            |r| set(r, "probe[1]/kommentarZurProbennahme", "Schöpfprobe"),
        ),
        (
            |r| set(r, "probe[1]/probenentnahmegeraet", open("1010", "1")),
            "missing-dependent",
            "probe[1]/desinfektionProbenentnahmegeraetDurchgefuehrt",
            |r| set(r, "probe[1]/desinfektionProbenentnahmegeraetDurchgefuehrt", false),
        ),
        (
            |r| set(r, "probe[1]/akkreditierteDurchfuehrungDerProbennahme", false),
            "missing-dependent",
            "probe[1]/kommentar",
            |r| set(r, "probe[1]/kommentar", "Transport"),
        ),
        (
            |r| set(r, "gesamtbewertung", "1020"),
            "missing-dependent",
            "auffaelligkeiten",
            |r| set(r, "auffaelligkeiten", "Mangel am Hahn"),
        ),
        (
            |r| set(r, "auftraggeber/auftraggeberart", "1030"),
            "wrong-dependent",
            "freigabeUebermittlungBetreiber",
            |r| {
                set(r, "freigabeUebermittlungBetreiber", true);
                set(r, "/zusatzinformationen/zustaendigeBehoerdeID", "TEST-2");
            },
        ),
        (
            |r| set(r, "freigabeUebermittlungBetreiber", true),
            "missing-dependent",
            "/zusatzinformationen/zustaendigeBehoerdeID",
            |r| set(r, "/zusatzinformationen/zustaendigeBehoerdeID", "TEST-2"),
        ),
    ];
    for version in BOTH {
        for (break_it, code, path, keep_it) in cases {
            let mut report = complete(version);
            break_it(&mut report);
            let broken = check(&report);
            let finding = broken.findings.iter().find(|f| f.code == *code && f.path == *path);
            let finding = finding.unwrap_or_else(|| panic!("{code} {path}: {:?}", codes(&broken)));
            assert!(finding.source.contains("Business Rules 3.2"), "{path}");
            keep_it(&mut report);
            // What the laboratory found stays.
            let left = check(&report).findings;
            assert!(left.iter().all(|f| f.code == "laboratory-rating"), "{path}");
        }
    }
}

#[test]
fn an_exceeded_limit_needs_a_remark() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, RESULT, result(1, "15015", "", "0.012", "1310"));
    set(&mut report, &at("bewertungUntersuchungswert"), "1020");
    set(&mut report, "probe[1]/konformitaetsbewertungDerProbe", "1020");
    set(&mut report, "gesamtbewertung", "1020");
    set(&mut report, "auffaelligkeiten", "Blei zu hoch");
    let remark = at("parameterauffaelligkeit");
    assert_eq!(codes(&check(&report)), [("limit-exceeded", RESULT), ("missing-remark", remark.as_str())]);
    set(&mut report, &remark, "Hausanschluss aus Blei");
    assert_eq!(codes(&check(&report)), [("limit-exceeded", RESULT)]);
}

#[test]
fn the_same_parameter_twice_in_a_sample() {
    let mut report = complete(Version::V1_0_1);
    let path =
        report.add("probe[1]/analyseergebnisParameter", result(2, "15015", "", "0.003", "1310")).unwrap();
    assert_eq!(path, "probe[1]/analyseergebnisParameter[2]");
    assert_eq!(codes(&check(&report)), [("duplicate-parameter", path.as_str())]);
    set(&mut report, &path, result(2, "15025", "", "0.3", "1310"));
    assert_eq!(codes(&check(&report)), []);
}

#[test]
fn times_in_their_order() {
    let mut report = complete(Version::V1_0_1);
    let begin = "probe[1]/beginnLabortaetigkeitAnalytik";
    set(&mut report, begin, "2026-06-15T11:59:00+02:00");
    assert_eq!(codes(&check(&report)), [("time-order", begin)]);
    // The same moment in another time zone is no fault, and without a zone it is not sure.
    set(&mut report, begin, "2026-06-15T10:00:00Z");
    assert_eq!(codes(&check(&report)), []);
    set(&mut report, begin, "2026-06-15T11:59:00");
    assert_eq!(codes(&check(&report)), []);
}

#[test]
fn danger_suspends_the_rules_but_not_the_limits() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, "gefahrInVerzug", true);
    set(&mut report, &at("untersuchungswertParameter"), "0.5");
    let check = check(&report);
    assert_eq!(found(&check, "limit-exceeded")[0].severity, Severity::Duty);
    assert_eq!(found(&check, "missing-remark")[0].severity, Severity::Note);
    assert!(check.not_run.iter().any(|text| text.contains("gefahrInVerzug")));
}

#[test]
fn every_finding_can_be_acted_on() {
    // A finding's path works in `set`, also when the element is missing.
    let mut report = complete(Version::V1_0_1);
    set(&mut report, &at("akkreditierteDurchfuehrungAnalyse"), false);
    set(&mut report, "gesamtbewertung", "1010");
    report.remove("titel").unwrap();
    report.add("objekt", with(vec![("@id", "K1".into()), ("artObjekt", open("1010", "1"))])).unwrap();
    let findings = check(&report).findings;
    assert_eq!(findings.len(), 4);
    for finding in findings {
        set(&mut report, &finding.path, "Text");
    }
    assert_eq!(codes(&check(&report)), [("laboratory-rating", "gesamtbewertung")]);
}

const SENDER: &str = "/nachrichtenkopf.g2g/autor/kennung";
const RECEIVER: &str = "/nachrichtenkopf.g2g/leser/kennung";
const LABORATORY: &str = "beauftragteUntersuchungsstelle/zugelasseneUntersuchungsstelleID";

#[test]
fn sender_and_receiver() {
    for version in BOTH {
        for path in [SENDER, RECEIVER] {
            for wrong in ["psw:TEST-1", "TEST-1", "lab:", "ghb: ", "", ":TEST-1", "LAB:TEST-1"] {
                let mut report = complete(version);
                set(&mut report, path, wrong);
                // Without the address the message does not arrive, urgent or not.
                for urgent in [false, true] {
                    set(&mut report, "gefahrInVerzug", urgent);
                    let check = check(&report);
                    assert_eq!(codes(&check), [("address", path)], "{wrong}");
                    assert_eq!(check.findings[0].severity, Severity::MayReject);
                }
            }
            for right in [" lab:TEST-1 ", "ghb:TEST-1", "wsp:TEST:1", "mlb:1", "olb:1", "whp:shapth"] {
                let mut report = complete(version);
                set(&mut report, path, right);
                assert_eq!(codes(&check(&report)), [], "{right}");
            }
        }
    }
}

#[test]
fn the_sender_is_the_laboratory_of_the_report() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, SENDER, "lab:TEST-9");
    let other = check(&report);
    assert_eq!(codes(&other), [("address", SENDER)]);
    assert_eq!(other.findings[0].severity, Severity::Note);
    // A supplier passes a report on.
    set(&mut report, SENDER, "wsp:TEST-9");
    assert_eq!(codes(&check(&report)), []);
    set(&mut report, SENDER, "lab:TEST-1");
    set(&mut report, LABORATORY, " ");
    let empty = check(&report);
    assert_eq!(codes(&empty), [("address", LABORATORY)]);
    assert_eq!(empty.findings[0].severity, Severity::MayReject);
}

#[test]
fn placeholders_of_a_template() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, "auftraggeber/auftraggeberID", "<DUMMY-SHAPTH-ID>");
    set(&mut report, RECEIVER, "ghb:<DUMMY-SHAPTH-ID>");
    set(&mut report, "/@produkthersteller", "DUMMY GmbH");
    set(&mut report, "gefahrInVerzug", true);
    let check = check(&report);
    let places = ["/@produkthersteller", RECEIVER, "auftraggeber/auftraggeberID"];
    assert_eq!(codes(&check), places.map(|path| ("placeholder", path)));
    assert!(check.findings.iter().all(|f| f.severity == Severity::MayReject));
}

fn attachment(id: &str) -> Value {
    with(vec![
        ("@dokumentID", id.into()),
        ("dokumentTyp", open("1010", "1")),
        ("name", "Lageplan".into()),
        (
            "dokumentRepraesentation",
            // Base64 is never searched for a placeholder.
            with(vec![
                ("@dokumentRepraesentationID", format!("{id}-1").into()),
                ("mimeType", "text/plain".into()),
                ("inhalt", "DUMMYDUMMYAA".into()),
            ]),
        ),
    ])
}

#[test]
fn attachments_nobody_refers_to() {
    let mut report = complete(Version::V1_0_1);
    for id in ["A1", "A2", "A3"] {
        report.add("/vorgang/anlage", attachment(id)).unwrap();
    }
    report.add("anhang", "A1").unwrap();
    report.add("probe[1]/anhang", "A3").unwrap();
    let check = check(&report);
    assert_eq!(codes(&check), [("unused-attachment", "/vorgang/anlage[2]")]);
    assert_eq!(check.findings[0].severity, Severity::Note);
}

#[test]
fn versions_and_corrections() {
    let changed = at("wurdeDerParameterKorrigiert");
    let said = |version: &str, partial: bool, note: bool, marked: bool, urgent: bool| {
        let mut report = complete(Version::V1_0_1);
        set(&mut report, "versionsnummer", version);
        set(&mut report, "pruefberichtEnthaeltTeilergebnisse", partial);
        set(&mut report, "gefahrInVerzug", urgent);
        if note {
            set(&mut report, "korrekturvermerk", "Blei neu bestimmt");
        }
        if marked {
            set(&mut report, &changed, true);
        }
        let findings = check(&report).findings;
        findings.into_iter().map(|f| (f.code, f.path, f.severity)).collect::<Vec<_>>()
    };
    let one = |code, path: &str, severity| vec![(code, path.to_owned(), severity)];
    let note = Severity::Note;
    for low in ["0", "-1", "-00", "-99999999999999999999"] {
        assert_eq!(
            said(low, false, false, false, false),
            one("version", "versionsnummer", Severity::MayReject)
        );
        assert_eq!(said(low, false, false, false, true), one("version", "versionsnummer", note));
    }
    assert_eq!(said("1", false, false, false, false), []);
    assert_eq!(said("1", false, true, true, false), one("correction", "versionsnummer", note));
    assert_eq!(said("2", false, false, false, false), one("correction", "korrekturvermerk", note));
    assert_eq!(said("99999999999999999999", true, false, false, false), []);
    assert_eq!(said("+01", false, false, false, false), []);
    assert_eq!(said("2", true, false, false, false), []);
    assert_eq!(said("2", false, true, false, false), one("correction", &changed, note));
    assert_eq!(said("2", false, true, true, false), []);
}

#[test]
fn no_sample_was_taken() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, "probe[1]/medium", open("2010", "2"));
    let missing = check(&report);
    assert_eq!(codes(&missing), [("missing-dependent", "probe[1]/ergaenzungZumMedium")]);
    assert_eq!(missing.findings[0].severity, Severity::Note);
    set(&mut report, "probe[1]/ergaenzungZumMedium", "Hahn nicht zugänglich");
    assert_eq!(codes(&check(&report)), []);
}

#[test]
fn clean_in_part_is_a_rating_too() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, RESULT, result(1, "15015", "", "0.012", "1310"));
    set(&mut report, "gesamtbewertung", "1040");
    assert!(codes(&check(&report)).contains(&("rating-contradicts", "gesamtbewertung")));
}

#[test]
fn a_test_message_says_so() {
    let mut report = complete(Version::V1_0_1);
    set(&mut report, "/@test", "Probelauf");
    assert_eq!(codes(&check(&report)), [("test-message", "/@test")]);
    assert!(check(&report).is_clean());
}
