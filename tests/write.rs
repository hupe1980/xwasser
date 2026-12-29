//! Writing: what is not changed stays as it is, byte for byte.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{BOTH, RESULT, codes, complete, complete_xml, open, rec, result, with};
use xwasser::{EditError, Report, Value, Verdict, Version, WriteError, check, read};

fn text(report: &Report) -> String {
    String::from_utf8(report.write().unwrap()).unwrap()
}

/// The same report as programs write it in the wild.
fn styles() -> Vec<String> {
    let xml = complete_xml(Version::V1_0_1);
    let flat: String = xml.lines().map(str::trim).collect();
    vec![
        xml.clone(),
        flat,
        format!("\u{feff}{xml}"),
        xml.replace('\n', "\r\n"),
        xml.replace("  ", "\t"),
        xml.replace("xwas:", "w:").replace("xmlns:xwas", "xmlns:w"),
        xml.replace('"', "'"),
        xml.replace("<xwas:titel>Prüf", "<!-- > --><?pi x?><xwas:titel><![CDATA[Prüf]]>")
            .replace("id=\"P1\"", "id = \"P1\"\n  "),
        format!("{xml}<!-- end -->\n"),
    ]
}

#[test]
fn not_changed_is_the_same() {
    for xml in styles() {
        let report = read(xml.as_bytes()).unwrap();
        assert_eq!(text(&report), xml);
    }
}

#[test]
fn a_change_touches_only_its_place() {
    for xml in styles() {
        let mut report = read(xml.as_bytes()).unwrap();
        report.set(&format!("{RESULT}/untersuchungswertParameter"), "0.003").unwrap();
        assert_eq!(text(&report), xml.replace("0.002", "0.003"));
        assert_eq!(codes(&check(&read(text(&report).as_bytes()).unwrap())), []);
    }
}

#[test]
fn removing_nothing_is_no_change() {
    let xml = complete_xml(Version::V1_0_1);
    let mut report = read(xml.as_bytes()).unwrap();
    report.set("auffaelligkeiten", Value::List(Vec::new())).unwrap();
    assert_eq!(text(&report), xml);
}

#[test]
fn a_corrected_value_counts_at_once() {
    let xml = complete_xml(Version::V1_0_1).replace(">0.002<", ">0.012<");
    let mut report = read(xml.as_bytes()).unwrap();
    assert_eq!(check(&report).results[0].verdict, Verdict::Exceeded);
    report.set(&format!("{RESULT}/untersuchungswertParameter"), "0.002").unwrap();
    assert_eq!(report.samples().next().unwrap().results().next().unwrap().value(), Some("0.002"));
    assert_eq!(check(&report).results[0].verdict, Verdict::Within);
    let again = read(text(&report).as_bytes()).unwrap();
    assert_eq!(check(&again).results[0].verdict, Verdict::Within);
}

#[test]
fn a_new_element_looks_like_its_neighbours() {
    let line = "<xwas:parameterauffaelligkeit>A &lt; B</xwas:parameterauffaelligkeit>";
    for (at, xml) in styles().into_iter().enumerate() {
        let mut report = read(xml.as_bytes()).unwrap();
        report.set(&format!("{RESULT}/parameterauffaelligkeit"), "A < B").unwrap();
        let written = text(&report);
        let line = if at == 5 { line.replace("xwas:", "w:") } else { line.into() };
        // Without the new line it is the old file.
        let start = written.find(&line).unwrap();
        let space = written[..start].len() - written[..start].trim_end().len();
        let old = format!("{}{}", &written[..start - space], &written[start + line.len()..]);
        assert_eq!(old, xml);
        let own_indent = xml[..xml.find("untersuchungswertParameter>").unwrap()].rfind('<').unwrap();
        let expected = own_indent - xml[..own_indent].trim_end().len();
        assert_eq!(space, expected, "style {at}");
        assert!(check(&read(written.as_bytes()).unwrap()).is_clean());
        // Taken out again, the file is as it was.
        report.remove(&format!("{RESULT}/parameterauffaelligkeit")).unwrap();
        assert_eq!(text(&report), xml);
    }
}

#[test]
fn removing_and_adding() {
    for version in BOTH {
        let xml = complete_xml(version);
        let mut report = read(xml.as_bytes()).unwrap();
        let path = report
            .add("probe[1]/analyseergebnisParameter", result(2, "12025", "1010", "0.10", "1310"))
            .unwrap();
        assert_eq!(codes(&check(&report)), []);
        let written = text(&report);
        assert_eq!(codes(&check(&read(written.as_bytes()).unwrap())), []);
        assert_eq!(written.lines().count(), xml.lines().count() + 23, "pretty like the rest");
        report.remove(&path).unwrap();
        assert_eq!(text(&report), xml);
        report.remove(RESULT).unwrap();
        assert_eq!(codes(&check(&report)), [("missing", "probe[1]/analyseergebnisParameter")]);
        report.add("probe[1]/analyseergebnisParameter", result(1, "15015", "", "0.002", "1310")).unwrap();
        assert_eq!(codes(&check(&read(text(&report).as_bytes()).unwrap())), []);
    }
}

#[test]
fn attributes() {
    let xml = complete_xml(Version::V1_0_1);
    let mut report = read(xml.as_bytes()).unwrap();
    report.set("/@test", "true \"1\" & <2>").unwrap();
    report.set("/@produkt", "Neu").unwrap();
    let written = text(&report);
    assert!(written.contains("test=\"true &quot;1&quot; &amp; &lt;2&gt;\""), "{written}");
    let again = read(written.as_bytes()).unwrap();
    assert_eq!((again.get("/@test"), again.get("/@produkt")), (Some("true \"1\" & <2>"), Some("Neu")));
    report.remove("/@test").unwrap();
    report.set("/@produkt", "Testprogramm").unwrap();
    assert_eq!(text(&report), xml);
}

#[test]
fn a_new_code_drops_the_old_name() {
    let xml =
        complete_xml(Version::V1_0_1).replace("<code>15015</code>", "<code>15015</code><name>Blei</name>");
    let mut report = read(xml.as_bytes()).unwrap();
    let parameter = format!("{RESULT}/untersuchterParameter");
    report.set(&parameter, "15015").unwrap();
    assert_eq!(report.get(&format!("{parameter}/name")), Some("Blei"), "the same code");
    report.set(&parameter, "15025").unwrap();
    assert_eq!(report.get(&format!("{parameter}/name")), None);
    assert_eq!(report.get(&format!("{parameter}/@listVersionID")), Some("5"));
    assert_eq!(text(&report), complete_xml(Version::V1_0_1).replace("15015", "15025"));
}

#[test]
fn a_signed_report_is_not_written_with_a_wrong_signature() {
    let signature =
        "<ds:Signature xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"><ds:SignedInfo/></ds:Signature>";
    let xml = complete_xml(Version::V1_0_1);
    let signed = xml.replace(
        "</xwas:vorgang.transportieren.2010>",
        &format!("{signature}</xwas:vorgang.transportieren.2010>"),
    );
    let mut report = read(signed.as_bytes()).unwrap();
    assert!(check(&report).not_run.iter().any(|text| text.contains("Signatur")));
    assert_eq!(text(&report), signed);
    report.set("titel", "Neu").unwrap();
    assert_eq!(report.write(), Err(WriteError::Signed));
    report.remove("/Signature").unwrap();
    let written = text(&report);
    assert!(!written.contains("Signature") && written.contains(">Neu<"));
    assert_eq!(codes(&check(&read(written.as_bytes()).unwrap())), []);
}

#[test]
fn a_refused_edit_changes_nothing() {
    let xml = complete_xml(Version::V1_0_1);
    let mut report = read(xml.as_bytes()).unwrap();
    let bad_deep = || {
        with(vec![
            ("@id", "P2".into()),
            ("titelProbe", "Zweite".into()),
            ("analyseergebnisParameter", with(vec![("@id", "E2".into()), ("kommentar", "\u{0}".into())])),
        ])
    };
    let cases: Vec<(&str, Value)> = vec![
        ("titel", "a\u{b}".into()),
        ("titl", "a".into()),
        ("titel[2]", "a".into()),
        ("titel/x", "a".into()),
        ("titel/@id", "a".into()),
        ("", "a".into()),
        ("/", "a".into()),
        ("/vorgang", rec(&[])),
        ("/vorgang/vorgangType/pruefbericht", rec(&[])),
        ("probe[3]/titelProbe", "a".into()),
        ("probe[1]//titelProbe", "a".into()),
        ("probe[x]", "a".into()),
        ("probe[2]", bad_deep()),
        ("probe[1]", bad_deep()),
        ("probe", Value::list([bad_deep()])),
        ("probe[2]", rec(&[("titelProbe", "a"), ("titelProbe", "b")])),
        ("probe[1]/probengefaess", "1010".into()),
        ("titel", Value::list(["a", "b"])),
        ("gesamtbewertung", rec(&[("code", "1010"), ("@listURI", "x")])),
        ("gesamtbewertung/@listVersionID", "9".into()),
        ("/@version", "1.0.0".into()),
        ("betreiber[1]/x/y", "a".into()),
    ];
    for (path, value) in cases {
        let error = report.set(path, value).expect_err(path);
        assert!(!error.to_string().is_empty());
        assert_eq!(text(&report), xml, "{path}");
    }
    assert!(report.add("titel", "a").is_err() && report.add("probe[1]", rec(&[])).is_err());
    assert!(
        report.remove("probe[7]").is_err()
            && report.remove("/vorgang").is_err()
            && report.remove("titel/@id").is_err()
    );
    assert_eq!(text(&report), xml);
    // After all that, a good edit works.
    report.set("titel", "Neu").unwrap();
    assert_eq!(text(&report), xml.replace("Prüfbericht zum Testen", "Neu"));
}

#[test]
fn errors_help() {
    let mut report = complete(Version::V1_0_1);
    let error = report.set("gesamtBewertung", "1010").unwrap_err();
    assert_eq!(
        error,
        EditError::Unknown { path: "gesamtBewertung".into(), similar: Some("gesamtbewertung") }
    );
    assert!(error.to_string().contains("Gemeint ist vielleicht gesamtbewertung."));
    let error = report.set("probe[1]/probengefaess", "1010").unwrap_err();
    let list = "urn:xoev-de:xwasser:codeliste:probengefaess";
    assert_eq!(error, EditError::ListVersion { path: "probe[1]/probengefaess[1]".into(), list: Some(list) });
    assert!(error.to_string().contains(list) && error.to_string().contains("@listVersionID"));
    report.add("probe", rec(&[("@id", "P2")])).unwrap();
    assert_eq!(report.set("probe/titelProbe", "a"), Err(EditError::Ambiguous { path: "probe".into() }));
}

#[test]
fn ascii_files_with_another_encoding_stay_ascii() {
    let xml = complete_xml(Version::V1_0_1).replace("UTF-8", "ISO-8859-1").replace('ü', "&#252;");
    let mut report = read(xml.as_bytes()).unwrap();
    report.set("probe[1]/titelProbe", "Küche €").unwrap();
    let written = text(&report);
    assert!(written.is_ascii());
    assert_eq!(read(written.as_bytes()).unwrap().get("probe[1]/titelProbe"), Some("Küche €"));
}

#[test]
fn any_text_comes_back() {
    let mut report = read(complete_xml(Version::V1_0_1).as_bytes()).unwrap();
    for value in ["", " a ", "]]>", "&amp;", "a\r\nb\tc", "<!-- x -->", "\u{10000}é", "'\"'"] {
        report.set("titel", value).unwrap();
        report.set("/@produkt", value).unwrap();
        let again = read(text(&report).as_bytes()).unwrap();
        assert_eq!(again.get("titel"), Some(value));
        assert_eq!(again.get("/@produkt"), Some(value));
    }
}

#[test]
fn lists_replace_lists() {
    let xml = complete_xml(Version::V1_0_1);
    let mut report = read(xml.as_bytes()).unwrap();
    report.set("auffaelligkeiten", Value::list(["eins", "zwei"])).unwrap();
    assert_eq!(report.get("auffaelligkeiten[2]"), Some("zwei"));
    report.set("auffaelligkeiten", Value::list(["drei"])).unwrap();
    assert_eq!(report.get("auffaelligkeiten"), Some("drei"));
    report.set("auffaelligkeiten", Value::List(Vec::new())).unwrap();
    assert_eq!(text(&report), xml);
    report
        .set("probe[1]/anlassDerUntersuchung", Value::list([open("1010", "2"), open("1020", "2")]))
        .unwrap();
    assert_eq!(codes(&check(&read(text(&report).as_bytes()).unwrap())), []);
}

#[test]
fn the_same_value_again_is_no_change() {
    let xml = complete_xml(Version::V1_0_1);
    let signed = xml.replace(
        "</xwas:vorgang>",
        "</xwas:vorgang><Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"/>",
    );
    let mut report = read(signed.as_bytes()).unwrap();
    for path in ["titel", "gesamtbewertung", "@id", "probe[1]/@id", RESULT] {
        if let Some(same) = report.get(path).map(str::to_owned).filter(|_| path != RESULT) {
            report.set(path, same).unwrap();
        }
    }
    assert_eq!(text(&report), signed);
    report.set("titel", "Neu").unwrap();
    assert!(report.write().is_err());
}

#[test]
fn an_empty_list_makes_nothing() {
    let mut report = complete(Version::V1_0_1);
    let before = text(&report);
    report.set("anlageNachTrinkwV[1]/artAnlage", Value::List(vec![])).unwrap();
    assert_eq!(text(&report), before);
    for path in ["probe[1]//anlassDerUntersuchung", "//probe", "probe[1]/anlassDerUntersuchung[1]"] {
        let list = Value::list([open("1010", "3")]);
        assert!(matches!(report.set(path, list), Err(EditError::Path { .. })), "{path}");
    }
    assert_eq!(text(&report), before);
}

#[test]
fn numbers_are_values() {
    let mut report = complete(Version::V1_0_1);
    report.set("versionsnummer", 2_i32).unwrap();
    report.set("versionsnummer", 3_u32).unwrap();
    assert_eq!(report.get("versionsnummer"), Some("3"));
}

#[test]
fn a_path_that_is_a_slip() {
    let report = complete(Version::V1_0_1);
    for path in ["", "/", "titel", "korrekturvermerk", "probe[7]/kommentar", "/@test", "probe[1]/@id"] {
        assert_eq!(report.knows(path), Ok(()), "{path}");
    }
    for (path, meant) in [("titl", "titel"), ("probe[1]/titelprobe", "titelProbe"), ("probe[1]/@ID", "id")] {
        assert!(
            matches!(report.knows(path), Err(EditError::Unknown { similar, .. }) if similar == Some(meant)),
            "{path}"
        );
    }
    assert!(report.knows("titel/code").is_err() && report.knows("titel/@id").is_err());
    assert!(matches!(report.knows("probe[0]"), Err(EditError::Path { .. })));
}

#[test]
fn an_element_knows_its_path() {
    let report = complete(Version::V1_0_1);
    for path in ["", "titel", RESULT, "/nachrichtenkopf.g2g/leser/name", "/vorgang"] {
        assert_eq!(report.element(path).unwrap().path(), path);
    }
    assert_eq!(report.elements("probe")[0].path(), "probe[1]");
    let point = report.samples().next().unwrap().sampling_point().unwrap().path();
    assert_eq!(report.get(&format!("{point}/nameProbennahmestelle")), Some("Zapfhahn"));
}
