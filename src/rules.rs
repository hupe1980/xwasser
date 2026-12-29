//! The Business Rules of the platform SHAPTH, as far as one report can show them.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::check::{Findings, Judgement, Severity, Verdict};
use crate::date::Moment;
use crate::limits::{LEGIONELLA, Limits};
use crate::report::{Measurement, Report, Sample};
use crate::schema::{GUIDE, join};
use crate::tree::{Id, ROOT, trim};

const DEPENDENT: &str = "SHAPTH Business Rules 3.2, Stand 27.08.2026";
const LIMITS: &str = "SHAPTH Business Rules 5.1, Stand 27.08.2026";
const EXPECTED: &str = "SHAPTH Business Rules 3.3, Stand 27.08.2026";
const ADDRESSES: &str = "XWasser-Spezifikation 1.0.1, Kapitel 6: Kennung";
const VERSIONS: &str = "XWasser-Spezifikation 1.0.1, Klasse Pruefbericht";
const MESSAGE: &str = "XWasser-Spezifikation 1.0.1, Attribut test";
const RATINGS: &str = "Bewertung des Labors";
const PLAUSIBLE: &str = "SHAPTH Business Rules 5.3, Stand 27.08.2026";

/// Codes of `parameterauspraegung` that mean "other".
#[rustfmt::skip]
const OTHER: &[&str] = &[
    "10001-4", "10002-10", "10003-4", "10004-10", "10005-8", "10006-6", "10007-6", "10008-8", "10009-6", "10010-6",
    "10011-4", "10012-7", "10013-8", "10014-4", "10015-7", "10016-8", "10019-4", "10020-10", "10021-5", "10022-4",
    "10023-10", "10024-5",
];

fn is_true(text: Option<&str>) -> bool {
    matches!(text, Some("true" | "1"))
}

fn is_false(text: Option<&str>) -> bool {
    matches!(text, Some("false" | "0"))
}

/// How severe a broken rule of the platform is: with `gefahrInVerzug` it does not apply them.
pub(crate) fn severity(report: &Report) -> Severity {
    if is_true(report.get("gefahrInVerzug").map(trim)) { Severity::Note } else { Severity::MayReject }
}

struct Rules<'a, 'f, 'r> {
    report: &'a Report,
    findings: &'f mut Findings<'r>,
    severity: Severity,
}

pub(crate) fn check(
    report: &Report,
    limits: &Limits,
    findings: &mut Findings<'_>,
    not_run: &mut Vec<String>,
) {
    let severity = severity(report);
    let mut rules = Rules { report, findings, severity };
    let mut judgements = limits.results.iter();
    let mut any_exceeded = false;
    for sample in report.samples() {
        let mut exceeded = false;
        let mut said = Vec::new();
        for result in sample.results() {
            if let Some(judgement) = judgements.next() {
                if rules.result(&result, judgement) {
                    said.push(result.id);
                }
                exceeded |= judgement.verdict == Verdict::Exceeded;
            }
        }
        for sum in limits.over_sums.iter().filter(|sum| sum.sample == sample.number()) {
            exceeded = true;
            let missing =
                |result: &Measurement<'_>| sum.unexplained == Some(result.id) && !said.contains(&result.id);
            if let Some(largest) = sample.results().find(missing) {
                rules.missing_remark(&largest);
                said.push(largest.id);
            }
        }
        rules.sample(&sample, exceeded);
        any_exceeded |= exceeded;
    }
    rules.report(any_exceeded);
    rules.addresses();
    rules.version();
    rules.test();
    if severity == Severity::Note {
        not_run.push(
            "gefahrInVerzug ist true: SHAPTH setzt damit seine fachlichen Prüfungen aus. \
             Verstöße gegen die Business Rules sind deshalb nur Hinweise."
                .into(),
        );
    }
    not_run.push(
        "Ob die Kennungen von Behörden, Untersuchungsstellen, Betreibern, Anlagen, Objekten und \
         Probennahmestellen in den Registern von SHAPTH stehen, kann nur SHAPTH prüfen. Fehlen sie dort, \
         lehnt es den Bericht ab."
            .into(),
    );
}

impl Rules<'_, '_, '_> {
    fn text<'t>(&self, id: Id, name: &str) -> Option<&'t str>
    where
        Self: 't,
    {
        self.report.tree.child(id, name).and_then(|id| self.report.tree.value(id)).map(trim)
    }

    /// The element is missing although another one asks for it.
    fn require(&mut self, id: Id, path: &str, name: &str, because: &str) {
        self.ask(self.severity, DEPENDENT, (id, path), name, because);
    }

    fn ask(&mut self, severity: Severity, source: &'static str, at: (Id, &str), name: &str, because: &str) {
        let (id, path) = at;
        if self.report.tree.child(id, name).is_none_or(|id| {
            let tree = &self.report.tree;
            tree.node(id).children.is_empty() && trim(tree.text(id)).is_empty()
        }) {
            let text = format!("{name} fehlt. {because}");
            self.findings.add("missing-dependent", severity, (id, join(path, name)), source, text);
        }
    }

    fn missing_remark(&mut self, result: &Measurement<'_>) {
        let text = "parameterauffaelligkeit fehlt. Bei einem überschrittenen Grenzwert muss dort eine Erklärung stehen.";
        let at = (result.id, join(&result.path(), "parameterauffaelligkeit"));
        self.findings.add("missing-remark", self.severity, at, LIMITS, text.into());
    }

    /// Whether the remark is missing.
    fn result(&mut self, result: &Measurement<'_>, judgement: &Judgement) -> bool {
        let (id, path) = (result.id, judgement.path.as_str());
        let exceeded = judgement.verdict == Verdict::Exceeded;
        let rated =
            matches!(result.rating(), Some("1020" | "1030" | "1040")) && judgement.verdict != Verdict::Within;
        let missing = (exceeded || rated) && result.remark().is_none_or(str::is_empty);
        if missing {
            self.missing_remark(result);
        }
        match result.rating() {
            Some("1080") => {
                let because = "Das ist Pflicht bei der Bewertung 1080 (kleiner als die Bestimmungsgrenze).";
                self.require(id, path, "bestimmungsgrenzeLoQ", because);
                self.require(id, path, "ergaenzungZumUntersuchungswertParameter", because);
            }
            Some("1070") if result.qualifier().is_none_or(str::is_empty) => {
                let text = "ergaenzungZumUntersuchungswertParameter fehlt. Ohne sie sieht die Nachweisgrenze wie ein Messwert aus.";
                let at = (id, join(path, "ergaenzungZumUntersuchungswertParameter"));
                self.findings.add("sign-missing", Severity::Note, at, DEPENDENT, text.into());
            }
            _ => {}
        }
        if is_false(result.get("akkreditierteDurchfuehrungAnalyse")) {
            let because = "Bei einer Analyse außerhalb der Akkreditierung muss dort stehen, welche Schritte das betrifft und warum.";
            self.require(id, path, "kommentar", because);
        }
        if result.parameter().is_some_and(|code| LEGIONELLA.contains(&code)) {
            self.require(id, path, "ausgewertetesAnsatzvolumen", "Das ist Pflicht bei Legionella spec.");
        }
        if self.text(id, "parameterauspraegung").is_some_and(|code| OTHER.contains(&code)) {
            self.require(
                id,
                path,
                "parameterwertErgaenzung",
                "Das ist Pflicht bei der Ausprägung „sonstiges“.",
            );
        }
        let tree = &self.report.tree;
        let mut methods = tree.named(id, "untersuchungsverfahren").filter_map(|id| tree.value(id)).map(trim);
        if methods.any(|code| matches!(code, "3190" | "3200" | "9010")) {
            let because =
                "Das ist Pflicht bei Testkit (3190), Hausverfahren (3200) und sonstigen Verfahren (9010).";
            self.require(id, path, "ergaenzungZumUntersuchungsverfahren", because);
        }
        missing
    }

    fn sample(&mut self, sample: &Sample<'_>, exceeded: bool) {
        let (id, path) = (sample.id, sample.path());
        let tree = &self.report.tree;
        match self.text(id, "medium") {
            Some("9010") => {
                let because = "Das ist Pflicht beim Medium „sonstiges“ (9010).";
                self.require(id, &path, "ergaenzungZumMedium", because);
            }
            Some("2010") => {
                let because = "Dort soll stehen, warum keine Probe genommen wurde (Medium 2010).";
                self.ask(Severity::Note, EXPECTED, (id, &path), "ergaenzungZumMedium", because);
            }
            _ => {}
        }
        if tree
            .named(id, "probennahmeverfahren")
            .filter_map(|id| tree.value(id))
            .any(|code| trim(code) == "9010")
        {
            let because = "Das ist Pflicht beim Probennahmeverfahren „sonstiges“ (9010).";
            self.require(id, &path, "kommentarZurProbennahme", because);
        }
        if tree.child(id, "probenentnahmegeraet").is_some() {
            let because = "Das ist Pflicht, wenn ein Probenentnahmegerät angegeben ist.";
            self.require(id, &path, "desinfektionProbenentnahmegeraetDurchgefuehrt", because);
        }
        if is_false(self.text(id, "akkreditierteDurchfuehrungDerProbennahme")) {
            let because = "Bei einer Probennahme außerhalb der Akkreditierung muss dort stehen, welche Schritte das betrifft und warum.";
            self.require(id, &path, "kommentar", because);
        }
        if exceeded && self.text(id, "konformitaetsbewertungDerProbe") == Some("1010") {
            let text = "Die Probe ist als „ohne Abweichung“ bewertet, aber mindestens ein Grenzwert ist überschritten.";
            let at = (id, join(&path, "konformitaetsbewertungDerProbe"));
            self.findings.add("rating-contradicts", Severity::Note, at, "TrinkwV", text.into());
        }
        self.duplicates(sample);
        self.times(id, &path);
    }

    fn duplicates(&mut self, sample: &Sample<'_>) {
        let mut seen: HashMap<&str, String> = HashMap::new();
        for result in sample.results() {
            let Some(code) = result.parameter().filter(|code| !code.is_empty()) else { continue };
            if let Some(first) = seen.get(code) {
                let text = format!("Dieser Parameter steht schon in derselben Probe: {first}.");
                let at = (result.id, result.path());
                self.findings.add("duplicate-parameter", self.severity, at, PLAUSIBLE, text);
            } else {
                seen.insert(code, result.path());
            }
        }
    }

    fn times(&mut self, id: Id, path: &str) {
        const STEPS: [(&str, &str); 4] = [
            ("zeitpunktProbennahme", "die Probennahme"),
            ("eingangProbeBeiUntersuchungsstelle", "der Eingang bei der Untersuchungsstelle"),
            ("beginnLabortaetigkeitAnalytik", "der Beginn der Analytik"),
            ("abschlussLabortaetigkeitAnalytik", "der Abschluss der Analytik"),
        ];
        let times = STEPS.map(|(name, words)| (name, words, self.text(id, name).and_then(Moment::parse)));
        let mut before: Option<(&str, Moment)> = None;
        for (name, words, moment) in times {
            let Some(moment) = moment else { continue };
            if let Some((earlier, _)) = before.filter(|(_, earlier)| moment.surely_before(*earlier)) {
                let text =
                    format!("Zeitliche Reihenfolge: {words} liegt vor dem Zeitpunkt davor ({earlier}).");
                let element = self.report.tree.child(id, name).unwrap_or(id);
                self.findings.add("time-order", self.severity, (element, join(path, name)), PLAUSIBLE, text);
            }
            before = Some((words, moment));
        }
    }

    /// Without the right sender and receiver the message does not arrive, urgent or not.
    fn addresses(&mut self) {
        let tree = &self.report.tree;
        let laboratory = tree
            .child(self.report.body, "beauftragteUntersuchungsstelle")
            .and_then(|id| tree.child(id, "zugelasseneUntersuchungsstelleID"));
        let commissioned = laboratory.map(|id| (id, trim(tree.text(id))));
        if let Some((id, "")) = commissioned {
            let text = "zugelasseneUntersuchungsstelleID ist leer. Dort gehört die SHAPTH-ID der Untersuchungsstelle hin.";
            let path = "beauftragteUntersuchungsstelle/zugelasseneUntersuchungsstelleID";
            self.findings.add("address", Severity::MayReject, (id, path.into()), GUIDE, text.into());
        }
        for (side, whose) in [("leser", "des Empfängers"), ("autor", "des Absenders")] {
            let header = tree.child(ROOT, "nachrichtenkopf.g2g");
            let address = header.and_then(|id| tree.child(id, side)).and_then(|id| tree.child(id, "kennung"));
            let Some(id) = address else { continue };
            let at = (id, format!("/nachrichtenkopf.g2g/{side}/kennung"));
            let known = trim(tree.text(id)).split_once(':');
            let right = |kind: &str| matches!(kind, "lab" | "ghb" | "mlb" | "olb" | "wsp" | "whp");
            match known.filter(|(kind, id)| right(kind) && !trim(id).is_empty()) {
                None => {
                    let text = format!(
                        "Die Kennung {whose} braucht ein Präfix und dahinter die ID: lab: (Labor), \
                         ghb: (Gesundheitsamt), mlb: oder olb: (Landesbehörde), wsp: (Betreiber) oder \
                         whp:shapth (SHAPTH selbst)."
                    );
                    self.findings.add("address", Severity::MayReject, at, ADDRESSES, text);
                }
                Some((kind, sender)) if kind == "lab" && side == "autor" => {
                    if commissioned.is_some_and(|(_, id)| !id.is_empty() && id != trim(sender)) {
                        let text = "Der Absender ist eine andere Untersuchungsstelle als die beauftragte im \
                                    Bericht (zugelasseneUntersuchungsstelleID). Beide sollten zusammenpassen.";
                        self.findings.add("address", Severity::Note, at, GUIDE, text.into());
                    }
                }
                Some(_) => {}
            }
        }
    }

    fn test(&mut self) {
        if self.report.tree.attribute(ROOT, "test").is_some_and(|text| !trim(text).is_empty()) {
            let text = "Die Nachricht ist als Test gekennzeichnet (Attribut test). In der Produktion darf sie \
                        nicht verarbeitet werden.";
            self.findings.add("test-message", Severity::Note, (ROOT, "/@test".into()), MESSAGE, text.into());
        }
    }

    fn version(&mut self) {
        const VERSION: &str = "versionsnummer";
        const NOTE: &str = "korrekturvermerk";
        let body = self.report.body;
        let tree = &self.report.tree;
        let Some(id) = tree.child(body, VERSION) else { return };
        let corrected = self.text(body, NOTE).is_some_and(|text| !text.is_empty());
        let text = trim(tree.text(id));
        let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            // Said already: no whole number.
            return;
        }
        let order = match digits.trim_start_matches('0') {
            "" => Ordering::Less,
            _ if text.starts_with('-') => Ordering::Less,
            "1" => Ordering::Equal,
            _ => Ordering::Greater,
        };
        if order.is_lt() {
            let text = "Die versionsnummer beginnt mit 1 und steigt mit jeder neuen Fassung.";
            self.findings.add("version", self.severity, (id, VERSION.into()), VERSIONS, text.into());
        } else if order.is_eq() && corrected {
            let text = "Es gibt einen korrekturvermerk, aber die versionsnummer ist 1. Eine Korrektur braucht \
                        eine höhere, bei gleicher pruefberichtUUID.";
            self.findings.add("correction", Severity::Note, (id, VERSION.into()), VERSIONS, text.into());
        } else if order.is_gt()
            && !corrected
            && !is_true(self.text(body, "pruefberichtEnthaeltTeilergebnisse"))
        {
            let text = "korrekturvermerk fehlt. Ist diese Fassung eine Korrektur, muss dort stehen, was sich \
                        geändert hat und warum.";
            self.findings.add("correction", Severity::Note, (body, NOTE.into()), VERSIONS, text.into());
        }
        if corrected {
            const CHANGED: &str = "wurdeDerParameterKorrigiert";
            let mut results = self.report.samples().flat_map(|sample| sample.results());
            if let Some(result) = results.find(|result| tree.child(result.id, CHANGED).is_none()) {
                let text = "wurdeDerParameterKorrigiert fehlt. Bei einer Korrektur muss bei jedem Ergebnis \
                            stehen, ob es geändert wurde.";
                let at = (result.id, join(&result.path(), CHANGED));
                self.findings.add("correction", Severity::Note, at, VERSIONS, text.into());
            }
        }
    }

    fn report(&mut self, exceeded: bool) {
        let body = self.report.body;
        match self.text(body, "gesamtbewertung") {
            Some("1010" | "1020") => {
                let because =
                    "Das ist Pflicht bei der Gesamtbewertung mit Klärungsbedarf (1010) oder Mängeln (1020).";
                self.require(body, "", "auffaelligkeiten", because);
                if self.text(body, "auffaelligkeiten").is_some() && !self.findings.any_duty() {
                    let text = "Das Labor sieht in diesem Bericht Mängel oder Klärungsbedarf. Bitte auffaelligkeiten \
                                und die Kommentare lesen.";
                    let at = (body, "gesamtbewertung".into());
                    self.findings.add("laboratory-rating", Severity::Note, at, RATINGS, text.into());
                }
            }
            Some("1030" | "1040") if exceeded => {
                let text = "Der Bericht ist als „ohne Abweichung“ bewertet, aber mindestens ein Grenzwert ist überschritten.";
                let at = (body, "gesamtbewertung".into());
                self.findings.add("rating-contradicts", Severity::Note, at, "TrinkwV", text.into());
            }
            _ => {}
        }
        let released = is_true(self.text(body, "freigabeUebermittlungBetreiber"));
        let client = self.report.get("auftraggeber/auftraggeberart").map(trim);
        if client == Some("1030") && !released {
            let text = "freigabeUebermittlungBetreiber muss true sein, wenn der Auftrag im Namen des Betreibers erteilt ist (auftraggeberart 1030).";
            let at = (body, "freigabeUebermittlungBetreiber".into());
            self.findings.add("wrong-dependent", self.severity, at, DEPENDENT, text.into());
        }
        if released
            && self
                .report
                .get("/zusatzinformationen/zustaendigeBehoerdeID[1]")
                .is_none_or(|id| trim(id).is_empty())
        {
            let text =
                "zustaendigeBehoerdeID fehlt. Sie ist Pflicht, wenn freigabeUebermittlungBetreiber true ist.";
            let at = (ROOT, "/zusatzinformationen/zustaendigeBehoerdeID".into());
            self.findings.add("missing-dependent", self.severity, at, DEPENDENT, text.into());
        }
    }
}
