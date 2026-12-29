//! A made-up report for the tests: no real laboratory, plant or person.
#![allow(dead_code, clippy::unwrap_used, clippy::indexing_slicing)]

use xwasser::{Check, Finding, Judgement, Report, Value, Version, check};

pub const BOTH: [Version; 2] = [Version::V1_0_0, Version::V1_0_1];
pub const SAMPLE: &str = "probe[1]";
pub const RESULT: &str = "probe[1]/analyseergebnisParameter[1]";

pub fn rec(fields: &[(&str, &str)]) -> Value {
    Value::record(fields.iter().copied())
}

pub fn with(fields: Vec<(&str, Value)>) -> Value {
    Value::record(fields)
}

/// A code whose list has an open version.
pub fn open(code: &str, version: &str) -> Value {
    rec(&[("code", code), ("@listVersionID", version)])
}

/// A UUID that is easy to see through.
pub fn uuid(number: usize) -> String {
    format!("00000000-0000-4000-8000-{number:012}")
}

/// One complete result: parameter, sign, value, unit. An empty text leaves a part out.
pub fn result(number: usize, parameter: &str, sign: &str, value: &str, unit: &str) -> Value {
    let mut fields = vec![
        ("@id", format!("E{number}").into()),
        ("analyseergebnisParameterID", uuid(number).into()),
        ("zugelasseneUntersuchungsstelle", "U1".into()),
        ("akkreditierteDurchfuehrungAnalyse", true.into()),
        ("zugelasseneDurchfuehrungAnalyse", true.into()),
        ("untersuchungsverfahren", open("1010", "3")),
        ("untersuchterParameter", open(parameter, "5")),
        ("parameterDurchBetreiberUntersucht", false.into()),
        ("bewertungUntersuchungswert", "1010".into()),
    ];
    if !value.is_empty() {
        fields.push(("untersuchungswertParameter", value.into()));
    }
    if !unit.is_empty() {
        fields.push(("einheitDesUntersuchungswerts", open(unit, "2")));
    }
    if !sign.is_empty() {
        fields.push(("ergaenzungZumUntersuchungswertParameter", sign.into()));
    }
    with(fields)
}

fn authority(id: &str) -> Value {
    with(vec![
        ("verzeichnisdienst", open("DVDV", "3")),
        ("kennung", id.into()),
        ("name", "Teststelle".into()),
    ])
}

fn lab() -> Value {
    with(vec![("organisation", rec(&[("@id", "O1")]))])
}

/// A report that keeps every rule: one sample of cold drinking water with a little lead in it.
pub fn complete(version: Version) -> Report {
    let mut report = Report::new(version, "Testprogramm", "Testlabor").unwrap();
    let mut set = |path: &str, value: Value| report.set(path, value).unwrap();
    set("/nachrichtenkopf.g2g/identifikation.nachricht/nachrichtenUUID", uuid(901).into());
    set(
        "/nachrichtenkopf.g2g/identifikation.nachricht/erstellungszeitpunkt",
        "2026-06-20T12:00:00+02:00".into(),
    );
    set("/nachrichtenkopf.g2g/leser", authority("ghb:TEST-2"));
    set("/nachrichtenkopf.g2g/autor", authority("lab:TEST-1"));
    set("/vorgang/identifikationVorgang/vorgangsID", uuid(902).into());
    set("@id", "B1".into());
    for (name, value) in [
        ("versionsnummer", "1"),
        ("auftragsnummer", "A-1"),
        ("pruefberichtGemVorgabenAkkredition", "true"),
        ("titel", "Prüfbericht zum Testen"),
        ("gesamtbewertung", "1030"),
        ("zeitpunktValidierungPruefbericht", "2026-06-20T11:00:00+02:00"),
        ("pruefberichtIDLabor", "L-1"),
        ("swVersion", "1"),
        ("sprachePruefbericht", "DE"),
        ("rechtlicherDisclaimer", "Nur ein Test."),
        ("gefahrInVerzug", "false"),
    ] {
        set(name, value.into());
    }
    set("pruefberichtUUID", uuid(903).into());
    set(
        "probennahmestelle",
        with(vec![
            ("@id", "S1".into()),
            ("nameProbennahmestelle", "Zapfhahn".into()),
            ("kategorieProbennahmestelle", "1010".into()),
        ]),
    );
    set("probennehmer", with(vec![("@id", "N1".into()), ("probennehmer", lab_without_id())]));
    set("fuerValidierungVerantwortlichePerson", rec(&[("@id", "V1")]));
    set("auftraggeber", with(vec![("auftraggeberart", "1010".into()), ("auftraggeber", lab())]));
    set("beauftragteUntersuchungsstelle/zugelasseneUntersuchungsstelleID", "TEST-1".into());
    set("ortDerLabortaetigkeiten", rec(&[("@id", "D1")]));
    set(
        "zugelasseneUntersuchungsstelle",
        rec(&[("@id", "U1"), ("zugelasseneUntersuchungsstelleID", "TEST-1")]),
    );
    set(
        "probe",
        with(vec![
            ("@id", "P1".into()),
            ("probeID", uuid(904).into()),
            ("probennahmestelle", "S1".into()),
            ("titelProbe", "Kaltwasser".into()),
            ("analyseergebnisParameter", result(1, "15015", "", "0.002", "1310")),
            ("anlassDerUntersuchung", open("1010", "3")),
            ("medium", open("1080", "3")),
            ("akkreditierteDurchfuehrungDerProbennahme", true.into()),
            ("zeitpunktProbennahme", "2026-06-15T08:00:00+02:00".into()),
            ("probennahmeverfahren", open("1010", "4")),
            ("eingangProbeBeiUntersuchungsstelle", "2026-06-15T12:00:00+02:00".into()),
            ("beginnLabortaetigkeitAnalytik", "2026-06-15T13:00:00+02:00".into()),
            ("abschlussLabortaetigkeitAnalytik", "2026-06-18T13:00:00+02:00".into()),
            ("konformitaetsbewertungDerProbe", "1010".into()),
            ("probeID_ausLabor", "L-1-1".into()),
        ]),
    );
    report
}

fn lab_without_id() -> Value {
    with(vec![("organisation", Value::Record(Vec::new()))])
}

/// [`complete`] as a file.
pub fn complete_xml(version: Version) -> String {
    String::from_utf8(complete(version).write().unwrap()).unwrap()
}

pub fn found<'a>(check: &'a Check, code: &str) -> Vec<&'a Finding> {
    check.findings.iter().filter(|f| f.code == code).collect()
}

/// What a finding is about, for short comparisons.
pub fn codes(check: &Check) -> Vec<(&str, &str)> {
    check.findings.iter().map(|f| (f.code, f.path.as_str())).collect()
}

/// Judges a single result, sampled on this day in this water at this kind of place.
pub fn judge(day: &str, medium: &str, place: &str, result: Value) -> Judgement {
    let mut report = complete(Version::V1_0_1);
    report.set("probe[1]/zeitpunktProbennahme", format!("{day}T08:00:00+01:00")).unwrap();
    report.set("probe[1]/medium", open(medium, "1")).unwrap();
    report.set("probennahmestelle[1]/kategorieProbennahmestelle", place).unwrap();
    report.set(RESULT, result).unwrap();
    let mut results = check(&report).results;
    assert_eq!(results.len(), 1);
    results.remove(0)
}
