//! Reading: what is taken, what is refused, and input made to hurt.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::time::{Duration, Instant};

use common::{BOTH, complete_xml, uuid};
use xwasser::{Parameters, ParametersError, ReadError, Value, Version, check, read};

#[test]
fn both_versions() {
    for version in BOTH {
        let report = read(complete_xml(version).as_bytes()).unwrap();
        assert_eq!(report.version(), version);
        assert_eq!(report.get("titel"), Some("Prüfbericht zum Testen"));
        assert_eq!(report.get("/nachrichtenkopf.g2g/leser/name"), Some("Teststelle"));
        assert_eq!(report.get("pruefberichtUUID"), Some(uuid(903).as_str()));
        assert_eq!(report.get("probe[1]/medium"), Some("1080"));
        assert_eq!(report.get("probe/medium/@listVersionID"), Some("3"));
        assert_eq!(report.get("probe[2]/medium"), None);
        assert_eq!(report.get("probe[0]"), None);
        assert_eq!(report.get("probe[1"), None);
        assert_eq!(report.get("/@version"), Some(version.as_str()));
        let sample = report.samples().next().unwrap();
        assert_eq!((sample.water(), sample.place(), sample.number()), (Some("1080"), Some("1010"), 1));
        let result = sample.results().next().unwrap();
        assert_eq!(result.path(), common::RESULT);
        assert_eq!(
            (result.parameter(), result.value(), result.unit()),
            (Some("15015"), Some("0.002"), Some("1310"))
        );
        assert_eq!((result.qualifier(), result.rating(), result.remark()), (None, Some("1010"), None));
        assert_eq!(report.element(&result.path()).unwrap().attributes().next(), Some(("id", "E1")));
    }
}

#[test]
fn all_elements_at_a_path() {
    let report = common::complete(Version::V1_0_1);
    let names = |path: &str| report.elements(path).iter().map(|e| e.name().to_owned()).collect::<Vec<_>>();
    assert_eq!(names("probe"), ["probe"]);
    assert_eq!(names("probe[1]/titelProbe"), ["titelProbe"]);
    assert_eq!(names("/vorgang"), ["vorgang"]);
    assert_eq!(names("/"), ["vorgang.transportieren.2010"]);
    assert_eq!(names(""), ["pruefbericht"]);
    assert!(names("probe[2]").is_empty() && names("/titel").is_empty() && names("titel/@id").is_empty());
    let water = report.element("probe[1]/medium").unwrap();
    assert!(water.is_record() && !water.is_repeatable());
    assert_eq!(water.code(), Some("1080"));
    let title = report.element("titel").unwrap();
    assert!(!title.is_record() && title.code().is_none());
}

#[test]
fn other_prefixes_are_the_same_message() {
    let xml = complete_xml(Version::V1_0_1);
    let other = xml.replace("xwas:", "w:").replace("xmlns:xwas", "xmlns:w");
    assert!(check(&read(other.as_bytes()).unwrap()).is_clean());
    // The namespace of the standard as the default one: elements without a namespace say so.
    let default = xml.replace("xwas:", "").replace("xmlns:xwas", "xmlns");
    let report = read(default.as_bytes()).unwrap();
    assert!(check(&report).findings.iter().any(|f| f.text.contains("Namensraum")), "code is in no namespace");
}

#[test]
fn what_is_refused() {
    let xml = complete_xml(Version::V1_0_1);
    let refused = |text: &str| read(text.as_bytes()).unwrap_err();
    assert_eq!(refused(""), ReadError::NotXml { line: 1, column: 1 });
    let end = xml.trim_end().len();
    for length in [end / 4, end / 2, end - 1] {
        assert_eq!(read(&xml.as_bytes()[..length]).unwrap_err(), ReadError::CutOff, "{length} bytes");
    }
    assert_eq!(read("<a>ü".as_bytes().split_last().unwrap().1).unwrap_err(), ReadError::CutOff);
    assert!(matches!(refused("<a><b></a>"), ReadError::NotXml { .. }));
    assert_eq!(refused("<a/>"), ReadError::NotXWasser);
    assert_eq!(refused(&xml.replace("main/V1_0_1", "main/V0_9_0")), ReadError::OtherVersion);
    assert_eq!(refused(&xml.replace("transportieren.2010", "transportieren.2020")), ReadError::OtherMessage);
    assert_eq!(
        refused(
            &xml.replace("xwas:pruefbericht>", "xwas:jahresbericht>")
                .replace("xwas:pruefbericht ", "xwas:jahresbericht ")
        ),
        ReadError::NoReport
    );
    assert_eq!(read(b"\xff\xfe<\0a\0").unwrap_err(), ReadError::NotUtf8);
    for no_xml in [&b"%PDF-1.7\n%\xe2\xe3"[..], b"PK\x03\x04", b"Blei;0,002", b""] {
        assert!(read(no_xml).unwrap_err().to_string().contains("keine XML-Datei"));
    }
}

#[test]
fn another_encoding_is_refused_and_not_guessed() {
    let xml = complete_xml(Version::V1_0_1);
    let latin = xml.replace("encoding=\"UTF-8\"", "encoding=\"ISO-8859-1\"");
    assert_eq!(read(latin.as_bytes()).unwrap_err(), ReadError::NotUtf8);
    // Nothing but ASCII is the same in both.
    assert!(read(latin.replace('ü', "ue").as_bytes()).is_ok());
}

#[test]
fn input_made_to_hurt() {
    let quick = |xml: String| {
        let start = Instant::now();
        let error = read(xml.as_bytes()).err();
        assert!(start.elapsed() < Duration::from_secs(10));
        error
    };
    assert_eq!(read(&vec![b' '; 100_000_001]).unwrap_err(), ReadError::TooLarge);
    assert_eq!(Parameters::read(&vec![b' '; 50_000_001]).unwrap_err(), ParametersError::TooLarge);
    let entities = "<!DOCTYPE a [<!ENTITY a \"aaaa\"><!ENTITY b \"&a;&a;\">]><a>&b;</a>";
    assert_eq!(quick(entities.into()), Some(ReadError::Dtd));
    assert_eq!(quick("<!DOCTYPE a SYSTEM \"file:///etc/passwd\"><a/>".into()), Some(ReadError::Dtd));
    let xml = complete_xml(Version::V1_0_1);
    let deep = format!("{}{}", "<a>".repeat(100_000), "</a>".repeat(100_000));
    let nested = xml.replace("<xwas:probe ", &format!("{deep}<xwas:probe "));
    assert_eq!(quick(nested), Some(ReadError::TooDeep));
    assert!(quick("<a>".repeat(200_000)).is_some());
    let many = "<a/>".repeat(5_000_001);
    assert_eq!(quick(xml.replace("<xwas:probe ", &format!("{many}<xwas:probe "))), Some(ReadError::TooLarge));
}

/// Small files that would take minutes if one step looked at everything again and again.
#[test]
fn small_files_that_cost_much() {
    let xml = complete_xml(Version::V1_0_1);
    let title = "<xwas:titel>";
    let quick = |xml: &str| {
        let start = Instant::now();
        let read = read(xml.as_bytes()).map(|report| check(&report).findings.len());
        let took = start.elapsed();
        assert!(took < Duration::from_secs(5), "{took:?}");
        read
    };
    let in_title = |text: &str| xml.replace(title, &format!("{title}{text}"));
    assert!(quick(&in_title(&" <!---->".repeat(100_000))).is_ok(), "space between comments");
    assert!(
        quick(&in_title(&format!("{}<!---->", "x".repeat(100)).repeat(100_000))).is_ok(),
        "a text in pieces"
    );
    let attributes: String = (0..40_000).map(|n| format!(" a{n}=''")).collect();
    assert_eq!(quick(&xml.replace(title, &format!("<xwas:titel{attributes}>"))), Err(ReadError::TooLarge));
    let spaces: String = (0..99).map(|n| format!(" xmlns:a{n}='u{n}'")).collect();
    let nested = format!("{}{}", format!("<a{spaces}>").repeat(40), "<a xmlns:b='b'/>".repeat(20_000));
    let nested = format!("{nested}{}", "</a>".repeat(40));
    assert!(quick(&xml.replace(title, &format!("{nested}{title}"))).is_ok(), "namespaces in scope");
    let point = "<xwas:probennahmestelle id=\"X\"/>".repeat(20_000);
    let sample = "<xwas:probe><xwas:probennahmestelle>Y</xwas:probennahmestelle></xwas:probe>".repeat(20_000);
    let many = xml.replacen("<xwas:probe ", &format!("{point}{sample}<xwas:probe "), 1);
    assert!(quick(&many).is_ok(), "samples and sampling points");
    let number = 50_000;
    let attachments: String = (0..number)
        .map(|n| format!("<xwas:anlage dokumentID=\"D{n}\"><xwas:name>DUMMY</xwas:name></xwas:anlage>"))
        .collect();
    let references: String =
        (0..number).step_by(2).map(|n| format!("<xwas:anhang>D{n}</xwas:anhang>")).collect();
    let many = xml
        .replace("</xwas:vorgang>", &format!("{attachments}</xwas:vorgang>"))
        .replace("</xwas:pruefbericht>", &format!("{references}</xwas:pruefbericht>"));
    let report = read(many.as_bytes()).unwrap();
    let start = Instant::now();
    let found = check(&report).findings;
    let took = start.elapsed();
    assert!(took < Duration::from_secs(2), "attachments and references: {took:?}");
    let count = |code| found.iter().filter(|f| f.code == code).count();
    assert_eq!((count("unused-attachment"), count("placeholder")), (number / 2, number));
}

/// What only looks like many attributes or deep nesting is accepted.
#[test]
fn the_scan_before_reading_refuses_nothing_good() {
    let xml = complete_xml(Version::V1_0_1);
    let title = "<xwas:titel>";
    let open = "<a b='1'>".repeat(100);
    for good in [
        format!("{title}<!-- {open} '\" -->"),
        format!("{title}<![CDATA[{open} '\"]]>"),
        format!("<?pi {open}?>{title}"),
        format!("{}{title}", "<a b='>' c=\"/\" />".repeat(1_000)),
        format!("{}{title}", "<a b='1'></a>".repeat(1_000)),
    ] {
        assert!(read(xml.replace(title, &good).as_bytes()).is_ok(), "{}", &good[..40]);
    }
}

/// Each step takes about ten times as long for ten times the results, not a hundred times.
#[test]
fn time_grows_with_the_size_only() {
    const RESULTS: &str = "probe[1]/analyseergebnisParameter";
    let time = |results: usize, code: &str| {
        let all = Value::list((1..=results).map(|n| common::result(n, code, "", "51", "1310")));
        let mut report = common::complete(Version::V1_0_1);
        report.set(RESULTS, all.clone()).unwrap();
        let file = report.write().unwrap();
        let mut half = read(&file).unwrap();
        for number in (1..=results).rev().step_by(2) {
            half.remove(&format!("{RESULTS}[{number}]")).unwrap();
        }
        let once = || {
            let (all, mut half) = (all.clone(), half.clone());
            let start = Instant::now();
            assert!(check(&read(&file).unwrap()).findings.len() >= results);
            assert!(half.write().unwrap().len() < file.len());
            half.set(RESULTS, all).unwrap();
            assert!(half.write().unwrap().len() > file.len() / 2);
            start.elapsed()
        };
        once().min(once()).min(once())
    };
    // Lead stands for itself, nitrate is part of a sum.
    for code in ["15015", "12005"] {
        let (small, large) = (time(200, code), time(2_000, code));
        assert!(large < small * 50, "{code}: {small:?} {large:?}");
    }
}

#[test]
fn a_large_report_is_accepted() {
    let results = (1..=5_000).map(|n| common::result(n, "15015", "", "0.002", "1310"));
    let mut report = common::complete(Version::V1_0_1);
    report.set("probe[1]/analyseergebnisParameter", Value::list(results)).unwrap();
    let content = "QUFB".repeat(3_500_000);
    let attachment = common::with(vec![
        ("@dokumentRepraesentationID", "R1".into()),
        ("mimeType", "application/pdf".into()),
        ("inhalt", content.as_str().into()),
    ]);
    report
        .add(
            "/vorgang/anlage",
            common::with(vec![
                ("@dokumentID", "D1".into()),
                ("name", "Bericht".into()),
                ("dokumentRepraesentation", attachment),
            ]),
        )
        .unwrap();
    let report = read(&report.write().unwrap()).unwrap();
    assert_eq!(check(&report).results.len(), 5_000);
    let path = "/vorgang/anlage[1]/dokumentRepraesentation[1]/inhalt";
    assert_eq!(report.get(path).map(str::len), Some(content.len()));
}

#[test]
fn text_in_pieces_is_one_text() {
    let xml = complete_xml(Version::V1_0_1);
    let title = "Prüfbericht zum Testen";
    for pieces in [
        "Prüf<!-- - -->bericht zum Testen",
        "Pr&#252;fbericht zum Testen",
        "Prüfbericht<![CDATA[ zum ]]>Testen",
    ] {
        let report = read(xml.replace(title, pieces).as_bytes()).unwrap();
        assert_eq!(report.get("titel"), Some(title), "{pieces}");
    }
}
