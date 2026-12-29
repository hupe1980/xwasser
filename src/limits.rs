//! The limits of the drinking water ordinance (TrinkwV 2023) and the verdict on each result.
//!
//! A result is a range and a limit is a set: "< 0.010" is every value from 0 to below 0.010, and if the
//! report does not say which of several limits applies, all of them can. The whole range on the right
//! side of all is within, on the wrong side of all exceeded. Everything else is not checked.

use crate::check::{Findings, Judgement, Severity, Verdict};
use crate::date::{Day, Moment};
use crate::decimal::Decimal;
use crate::parameters::{Group, Parameters};
use crate::report::{Measurement, Report, Sample};
use crate::tree::{Id, trim};

mod range;
mod sums;
mod table;

use range::{Range, Side, limit_text, quantification, range, shown};
use sums::{Total, totals};
pub(crate) use table::LEGIONELLA;
use table::{
    Bound, LOOK_ALIKES, Limit, PESTICIDE, PLACES, Part, Place, Row, SUMS, Unit, VOLUMES, WITHOUT, WORDS,
    WORKS, row_of, volume,
};

/// What is known about a sample.
struct Setting<'a> {
    day: Option<Day>,
    water: Option<&'a str>,
    /// Where the sample can be from, by code.
    places: Vec<&'a str>,
    /// Something of the sample is there twice.
    repeated: Option<&'static str>,
    /// The report has a plant that supplies itself or is mobile, or names no plant at all.
    small_plant: bool,
}

/// The ordinance in this version is in force since this day.
const IN_FORCE: Day = Day::new(2023, 6, 24);

impl<'a> Setting<'a> {
    fn new(sample: &Sample<'a>, small_plant: bool) -> Self {
        let water = sample.water();
        let mut places = match sample.place().filter(|place| PLACES.contains(place)) {
            Some(place) => vec![place],
            None => PLACES.to_vec(),
        };
        // Water straight after treatment has the limits of the waterworks, wherever else it is said to be from.
        if water == Some("1050") && !places.contains(&WORKS) {
            places.push(WORKS);
        }
        let facts = ["zeitpunktProbennahme", "medium", "probennahmestelle"];
        Setting {
            day: sample.taken_at().and_then(Moment::parse).and_then(Moment::day_in_germany),
            water,
            places,
            repeated: sample.report.tree.repeated(sample.id, &facts),
            small_plant,
        }
    }

    /// Treated, mixed cold and warm, cold, warm.
    fn is_drinking_water(&self) -> bool {
        matches!(self.water, Some("1050" | "1020" | "1080" | "1090"))
    }

    /// The day the limits depend on, or why there is none.
    fn day(&self) -> Result<Day, String> {
        match self.day {
            None => {
                Err("Der Tag der Probennahme fehlt oder ist ungültig. Davon hängt der Grenzwert ab.".into())
            }
            Some(day) if day < IN_FORCE => {
                Err(format!("Diese Fassung der TrinkwV gilt erst für Proben ab dem {IN_FORCE}."))
            }
            Some(day) => Ok(day),
        }
    }
}

struct Outcome {
    verdict: Verdict,
    name: Option<String>,
    part: Option<Part>,
    limit: Option<String>,
    reason: Option<String>,
    /// The value cannot be; most likely a slip of the keyboard.
    impossible: bool,
    /// The reference value that is exceeded at the waterworks or in the network.
    reference: Option<String>,
    /// The limit of quantification, if it is too high for the limit.
    coarse: Option<String>,
}

impl Outcome {
    fn new(verdict: Verdict, name: Option<&str>, reason: impl Into<String>) -> Self {
        Outcome {
            verdict,
            name: name.map(Into::into),
            part: None,
            limit: None,
            reason: Some(reason.into()),
            impossible: false,
            reference: None,
            coarse: None,
        }
    }
}

/// Why no water can have this value. What is only unusual is not in here.
fn impossible(row: &Row, range: &Range) -> Option<&'static str> {
    let beyond = |end| range.low > end || (range.above && range.low == end);
    match row.name {
        "pH-Wert" => (range.low.is_negative() || Decimal::parse("14").is_some_and(beyond))
            .then_some("Ein pH-Wert liegt zwischen 0 und 14."),
        // Water that sets calcite free instead of dissolving it has a value below zero.
        "Calcitlösekapazität" => None,
        _ => range.low.is_negative().then_some("Dieser Wert kann nicht negativ sein."),
    }
}

/// What the verdict on a result depends on.
const FACTS: &[&str] = &[
    "untersuchterParameter",
    "untersuchungswertParameter",
    "einheitDesUntersuchungswerts",
    "ergaenzungZumUntersuchungswertParameter",
    "bestimmungsgrenzeLoQ",
    "bewertungUntersuchungswert",
    "parameterauspraegung",
];

/// The limits of a row that can apply to the sample; none before the first is in force, or elsewhere.
fn applicable(row: &Row, setting: &Setting<'_>) -> Vec<&'static Limit> {
    let dated = |l: &Limit| {
        setting.day.is_some_and(|day| {
            l.from.is_none_or(|from| day >= from) && l.until.is_none_or(|until| day < until)
        })
    };
    let placed = |l: &Limit| setting.places.iter().any(|place| l.place.holds(place));
    // Colony counts of small plants: only where there is one.
    let possible = |l: &Limit| !matches!(l.bound, Bound::Count("1000", _)) || setting.small_plant;
    row.limits.iter().filter(|l| dated(l) && placed(l) && possible(l)).collect()
}

fn limit_texts(limits: &[&Limit], row: &Row) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for l in limits {
        let text = match (limit_text(l.bound, row.unit), l.condition, limits.len()) {
            (text, "", _) | (text, _, 1) => text,
            (text, condition, _) if text.is_empty() => condition.into(),
            (text, condition, _) => format!("{text} ({condition})"),
        };
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    texts
}

/// Compares every value the result can have with every limit that can apply.
fn decide(
    limits: &[&Limit],
    range: &Range,
    volume: Option<u32>,
    scale: u32,
    row: &Row,
    setting: &Setting<'_>,
) -> (Verdict, Option<&'static str>) {
    let sides: Vec<Side> = limits.iter().map(|l| range.side(l.bound, volume, scale)).collect();
    // An open condition only softens a limit: what keeps every number is within.
    let mut numbers = limits.iter().zip(&sides).filter(|(l, _)| !matches!(l.bound, Bound::Open));
    if numbers.all(|(_, side)| *side == Side::In) {
        return (Verdict::Within, None);
    }
    // Where the sample can be from a place without a limit, nothing is proved.
    let everywhere = setting.places.iter().all(|place| limits.iter().any(|l| l.place.holds(place)));
    if everywhere && sides.iter().all(|side| side.is_out()) {
        return (Verdict::Exceeded, None);
    }
    let reason = if limits.len() > 1 || !everywhere {
        "Es hängt von Angaben ab, die nicht im Bericht stehen, welcher Grenzwert gilt."
    } else if row.unit == Unit::Count {
        "Aus dieser Zahl in diesem Volumen folgt weder, dass der Grenzwert eingehalten ist, noch, dass er überschritten ist."
    } else if range.below {
        "Der Wert ist kleiner als eine Grenze, die über dem Grenzwert liegt. Er kann eingehalten oder überschritten sein."
    } else {
        "Der Wert ist nur nach unten begrenzt. Er kann eingehalten oder überschritten sein."
    };
    (Verdict::NotChecked, Some(reason))
}

/// The reference value that is exceeded, if the sample is surely from before the taps.
fn over_reference(
    limits: &[&Limit],
    range: &Range,
    scale: u32,
    row: &Row,
    setting: &Setting<'_>,
) -> Option<String> {
    if !setting.places.iter().all(|place| Place::BeforeTap.holds(place)) {
        return None;
    }
    let mut references = limits.iter().filter(|l| l.place == Place::BeforeTap);
    references.find(|l| range.side(l.bound, None, scale).is_out()).map(|l| limit_text(l.bound, row.unit))
}

/// Annex 7: a method must be able to measure 30 percent of the limit. It has other numbers for sums,
/// chromium and pesticides, which are not compared here.
fn coarse(result: &Measurement<'_>, row: &Row, limits: &[&Limit]) -> Option<String> {
    let other = ["Chrom", "Aldrin", "Dieldrin", "Heptachlor", "Heptachlorepoxid", "Calcitlösekapazität"];
    let single = row.unit == Unit::MgPerL
        && matches!(row.part, Part::Two1 | Part::Two2 | Part::Three1)
        && !other.contains(&row.name)
        && !row.parameters.is_empty()
        && !row.parameters.iter().any(|code| SUMS.iter().any(|(sum, _)| sum == code))
        && row.name != "Pestizide-gesamt";
    let explained = result.get("kommentar").is_some_and(|text| !text.is_empty());
    if !single || explained || !row.unit.accepts(result.unit()) {
        return None;
    }
    let limit = limits.iter().find_map(|l| match l.bound {
        Bound::AtMost(limit) => Decimal::parse(limit),
        _ => None,
    })?;
    let own = quantification(result).ok().flatten()?;
    if own.times(10)? > limit.times(3)? { own.german() } else { None }
}

fn is_radioactive(code: &str) -> bool {
    code.len() == 5 && code.starts_with("190")
}

fn judge(
    result: &Measurement<'_>,
    setting: &Setting<'_>,
    parameters: Option<&Parameters>,
    totals: &[Total<'_>],
) -> Outcome {
    let not = |name: Option<&str>, reason: &str| Outcome::new(Verdict::NotChecked, name, reason);
    let none = |name: Option<&str>, reason: &str| Outcome::new(Verdict::NoLimit, name, reason);
    let Some(code) = result.parameter().filter(|code| !code.is_empty()) else {
        return not(None, "Der Parameter fehlt.");
    };
    let listed = parameters.and_then(|p| p.get(code));
    let found = row_of(code);
    let without = WITHOUT.iter().find(|(known, _)| *known == code);
    let summed = SUMS.iter().flat_map(|(_, parts)| *parts).find(|(part, _)| *part == code);
    let summed = summed.filter(|_| found.is_none());
    let name = found
        .map(|row| row.name)
        .or(summed.map(|(_, name)| *name))
        .or(without.map(|(_, name)| *name))
        .or(listed.map(|p| p.name()));

    if let Some(twice) = setting.repeated.or_else(|| result.report.tree.repeated(result.id, FACTS)) {
        return not(name, &format!("{twice} steht mehrmals da. Es ist offen, was gilt."));
    }
    if without.is_some() {
        return none(name, WITHOUT_LIMIT);
    }
    // No water has such a value, whatever its kind.
    let kind = found.or(summed.map(|_| &PESTICIDE));
    if let Some(reason) = kind.and_then(|row| impossible(row, &range(result, row.unit).ok()?)) {
        return Outcome { impossible: true, ..not(name, reason) };
    }
    // The kind of water comes first: a limit for drinking water says nothing about a river.
    match (setting.water, found) {
        (Some("1060"), Some(row)) if row.part == Part::Three3 => {}
        (Some("1010" | "1040"), Some(row)) if row.part == Part::Three3 => {
            let as_raw_water = compare(result, code, name, row, setting);
            if as_raw_water.verdict == Verdict::Within {
                return as_raw_water;
            }
            return not(
                name,
                "Der Referenzwert gilt für Rohwasser aus einem Oberflächengewässer (§ 36 TrinkwV). Laut medium ist offen, ob die Probe welches ist.",
            );
        }
        _ if setting.is_drinking_water() => {
            if found.is_some_and(|row| row.part == Part::Three3) {
                return none(name, "Der Referenzwert gilt nur für Rohwasser.");
            }
        }
        // Untreated water can be drinking water too, for example from a private well (§ 2 Nr. 1).
        (Some("1010" | "1040" | "1060" | "1070"), _) if setting.places != [WORKS] => {
            return not(
                name,
                "Laut medium ist es kein fertiges Trinkwasser, laut Probennahmestelle kann es aber welches sein.",
            );
        }
        (Some("1010" | "1030" | "1040" | "1060" | "1070"), _) => {
            return none(name, "Die Grenzwerte gelten für Trinkwasser. Diese Probe ist keines.");
        }
        (Some("2010"), _) => return not(name, "Laut medium wurde keine Probe genommen."),
        (Some(_), _) => return not(name, "Es ist offen, ob die Probe Trinkwasser ist (medium)."),
        (None, _) => {
            return not(
                name,
                "Die Art des Wassers fehlt: medium steht weder bei der Probe noch eindeutig bei der Probennahmestelle.",
            );
        }
    }
    if let Some((_, reason)) = LOOK_ALIKES.iter().find(|(codes, _)| codes.contains(&code)) {
        return not(name, reason);
    }
    let group = listed.map(|p| p.group());
    let row = match (found, group) {
        (Some(row), _) => row,
        _ if summed.is_some() => {
            return match setting.day() {
                Ok(_) => part_of_sum(result, name, totals),
                Err(reason) => not(name, &reason),
            };
        }
        (None, Some(Group::Pesticide)) => &PESTICIDE,
        (None, Some(Group::PesticideSum)) => {
            return not(name, "Summe mehrerer Pestizide: Der Grenzwert gilt für jedes einzeln.");
        }
        (None, Some(Group::OtherMetabolite)) => {
            return none(name, "Nicht relevanter Metabolit: Der Grenzwert für Pestizide gilt dafür nicht.");
        }
        (None, Some(Group::Radioactive)) => return not(name, RADIOACTIVE),
        (None, _) if is_radioactive(code) => return not(name, RADIOACTIVE),
        (None, Some(Group::Microbe)) => return without_a_number(result, name),
        (None, Some(Group::Other)) => {
            let sounds_like_a_limit = name.is_some_and(|name| {
                let words = name.split_whitespace().map(|w| w.trim_matches([',', ';', '(', ')']));
                words.map(str::to_lowercase).any(|word| WORDS.contains(&word.as_str()))
            });
            if sounds_like_a_limit {
                return not(name, "Für diesen Parameter ist noch nicht entschieden, ob ein Grenzwert gilt.");
            }
            return none(name, WITHOUT_LIMIT);
        }
        (None, None) if parameters.is_some() => {
            return not(None, "Diesen Parameter gibt es in der Parameterliste nicht.");
        }
        (None, None) => {
            return not(
                None,
                "Dieser Parameter ist keinem Grenzwert zugeordnet. Pestizide erkennt die Prüfung nur mit der Parameterliste.",
            );
        }
    };
    compare(result, code, name, row, setting)
}

/// A germ that the annexes give no limit for, here.
fn without_a_number(result: &Measurement<'_>, name: Option<&str>) -> Outcome {
    if range(result, Unit::Count).is_ok_and(|range| range.is_none_at_all()) {
        let reason = "Dafür gibt es hier keinen Grenzwert, und es wurde nichts gefunden.";
        return Outcome::new(Verdict::NoLimit, name, reason);
    }
    let reason = "Dafür gibt es hier keinen Grenzwert, aber Krankheitserreger dürfen nicht in schädlicher \
                  Konzentration enthalten sein (§ 6 Abs. 1 TrinkwV). Das kann diese Prüfung nicht beurteilen.";
    Outcome::new(Verdict::NotChecked, name, reason)
}

const WITHOUT_LIMIT: &str = "Die Anlagen 1 bis 3 der TrinkwV nennen dafür keinen Grenzwert.";

const RADIOACTIVE: &str = "Radioaktive Stoffe (Anlage 4 TrinkwV) beurteilt diese Prüfung nicht.";

/// Compares a result with the limits of its row.
fn compare(
    result: &Measurement<'_>,
    code: &str,
    name: Option<&str>,
    row: &'static Row,
    setting: &Setting<'_>,
) -> Outcome {
    // For closed containers annex 1 has the same parameters again in its second part.
    let part = if row.part == Part::One1 && setting.places == ["1020"] { Part::One2 } else { row.part };
    let of_part =
        |verdict, reason: String| Outcome { part: Some(part), ..Outcome::new(verdict, name, reason) };
    let day = match setting.day() {
        Ok(day) => day,
        Err(reason) => return of_part(Verdict::NotChecked, reason),
    };
    let limits = applicable(row, setting);
    if limits.is_empty() {
        let later = row.limits.iter().filter_map(|l| l.from).min().filter(|from| *from > day);
        return match later {
            Some(from) => {
                of_part(Verdict::NoLimit, format!("Der Grenzwert gilt erst für Proben ab dem {from}."))
            }
            // Pseudomonas aeruginosa has one for closed containers only.
            None => without_a_number(result, name),
        };
    }
    let text = limit_texts(&limits, row).join("; ");
    let coarse = coarse(result, row, &limits);
    let all = |verdict, reason: Option<&str>| Outcome {
        verdict,
        name: name.map(Into::into),
        part: Some(part),
        limit: Some(text.clone()),
        reason: reason.map(Into::into),
        impossible: false,
        reference: None,
        coarse: coarse.clone(),
    };
    if limits.iter().all(|l| matches!(l.bound, Bound::Words(_))) {
        // Of a smell the rating is the result; what is measured or counted needs a value too.
        if let Some(reason) = range(result, row.unit).err().filter(|_| row.unit != Unit::None) {
            return all(Verdict::NotChecked, Some(reason));
        }
        if matches!(result.qualifier(), Some("1060" | "1070")) {
            return all(Verdict::NotChecked, Some("Es gibt keinen Messwert, den das Labor bewerten konnte."));
        }
        if matches!(result.rating(), Some("1010" | "1020" | "1030" | "1040" | "1050")) {
            let reason = "Die TrinkwV nennt hier keine Zahl. Es zählt die Bewertung des Labors.";
            return all(Verdict::ByLaboratory, Some(reason));
        }
        let reason = "Die TrinkwV nennt hier keine Zahl, und das Labor hat den Wert nicht bewertet.";
        return all(Verdict::NotChecked, Some(reason));
    }
    let unit = result.unit();
    let is_class = table::CLASSES.contains(&code);
    if !row.unit.accepts(unit) && !(is_class && matches!(unit, None | Some("9020"))) {
        let other = format!("Die Einheit passt nicht zum Grenzwert in {}.", row.unit.name());
        let reason = match unit {
            None => "Die Einheit fehlt.",
            Some(_) if row.unit == Unit::Count => "Aus der Einheit geht kein Volumen hervor.",
            Some(_) if row.unit.name().is_empty() => "Die Einheit passt nicht zum Parameter.",
            Some(_) => &other,
        };
        return all(Verdict::NotChecked, Some(reason));
    }
    let named = VOLUMES.iter().find(|(codes, _)| codes.contains(&code)).map(|(_, volume)| *volume);
    let volume = volume(unit).or(named.filter(|_| is_class));
    if row.unit == Unit::Count && named != volume {
        let reason = "Der Name des Parameters und die Einheit nennen verschiedene Volumen.";
        return all(Verdict::NotChecked, Some(reason));
    }
    let range = match range(result, row.unit) {
        Ok(range) => range,
        Err(reason) => return all(Verdict::NotChecked, Some(reason)),
    };
    // A pesticide, which only the list knows.
    if let Some(reason) = impossible(row, &range) {
        return Outcome { impossible: true, ..all(Verdict::NotChecked, Some(reason)) };
    }
    let (verdict, reason) = decide(&limits, &range, volume, 1, row, setting);
    let reference = over_reference(&limits, &range, 1, row, setting);
    Outcome { reference, ..all(verdict, reason) }
}

/// The limit is for the sum: as it is in the sample, or added up.
fn part_of_sum(result: &Measurement<'_>, name: Option<&str>, totals: &[Total<'_>]) -> Outcome {
    let mut reason = "Der Grenzwert gilt für die Summe, nicht für den einzelnen Stoff.".to_owned();
    for total in totals.iter().filter(|total| total.has(result.id)) {
        let sum = total.row.name;
        if total.verdict == Verdict::NotChecked {
            let missing = if total.reported {
                "Sie lässt sich hier nicht beurteilen."
            } else {
                "Diese Angabe fehlt in der Probe, und aus den Einzelwerten folgt sie nicht."
            };
            let reason = format!("Der Grenzwert gilt für {sum}. {missing}");
            return Outcome::new(Verdict::NotChecked, name, reason);
        }
        if let Some(value) = total.value.as_ref().filter(|_| !total.reported) {
            reason.push_str(&format!(
                " {sum}, aus den Einzelwerten berechnet: {value}, zulässig ist {}.",
                total.limit
            ));
        }
    }
    Outcome::new(Verdict::NoLimit, name, reason)
}

/// A sum that is too much although no result says so.
pub(crate) struct OverSum {
    pub(crate) sample: usize,
    /// The result that adds most, if none in the sum has a remark. One explanation is enough for all.
    pub(crate) unexplained: Option<Id>,
}

/// What the limits say about a report.
pub(crate) struct Limits {
    pub(crate) results: Vec<Judgement>,
    /// Every limit was compared.
    pub(crate) complete: bool,
    pub(crate) over_sums: Vec<OverSum>,
}

pub(crate) fn check(
    report: &Report,
    parameters: Option<&Parameters>,
    findings: &mut Findings<'_>,
    not_run: &mut Vec<String>,
) -> Limits {
    let tree = &report.tree;
    let mut plants = tree
        .named(report.body, "anlageNachTrinkwV")
        .map(|plant| tree.child(plant, "artAnlage").and_then(|kind| tree.value(kind)))
        .peekable();
    // c: own supply, d: mobile. Other codes and missing ones leave it open.
    let small_plant = plants.peek().is_none()
        || !plants.all(|kind| matches!(kind, Some("1010" | "1020" | "1050" | "1060")));
    // A rule of the platform, unlike the limits; so it is suspended with the others.
    let severity = crate::rules::severity(report);
    let mut results = Vec::new();
    let mut complete = true;
    let mut over_sums = Vec::new();
    for sample in report.samples() {
        let setting = Setting::new(&sample, small_plant);
        let totals = totals(&sample, &setting, parameters);
        let taken_at = sample.taken_at().map(trim).filter(|at| at.len() <= 40 && Moment::parse(at).is_some());
        for result in sample.results() {
            let mut outcome = judge(&result, &setting, parameters, &totals);
            let refuted = |total: &Total<'_>| total.too_small.iter().any(|sum| sum.id == result.id);
            if outcome.verdict == Verdict::Within && totals.iter().any(refuted) {
                outcome.verdict = Verdict::NotChecked;
                outcome.reason = Some("Die Einzelwerte ergeben zusammen mehr als diese Summe.".into());
            }
            let code = |text: Option<&str>| text.filter(|code| is_code(code)).map(Into::into);
            let number = |text: &&str| text.len() <= 40 && Decimal::parse(text).is_some();
            let judgement = Judgement {
                path: result.path(),
                sample: sample.number(),
                taken_at: taken_at.map(Into::into),
                parameter: code(result.parameter()),
                name: outcome.name,
                value: result.value().filter(number).map(Into::into),
                qualifier: code(result.qualifier()),
                unit: code(result.unit()),
                measured: shown(&result),
                verdict: outcome.verdict,
                limit: outcome.limit,
                source: outcome.part.map(Part::source),
                reason: outcome.reason,
            };
            if outcome.impossible {
                impossible_value(&result, &judgement, severity, findings);
            }
            if let Some(reference) = &outcome.reference {
                let value = judgement.measured.as_deref().unwrap_or("Der Wert ist zu hoch");
                over_a_reference(&result, &named(&judgement), value, reference, findings);
            }
            if let Some(own) = &outcome.coarse {
                let text = format!(
                    "{}: Die Bestimmungsgrenze {own} mg/l ist höher als 30 Prozent des Grenzwerts. Warum, gehört in kommentar.",
                    named(&judgement)
                );
                let at = (result.id, crate::schema::join(&judgement.path, "kommentar"));
                findings.add("quantification-limit", Severity::Note, at, "TrinkwV Anlage 7 Teil I", text);
            }
            // Said already, or right although each value alone is within its limit.
            let of_sum = |total: &Total<'_>| {
                let too_much = total.verdict == Verdict::Exceeded
                    || total.reference.is_some()
                    || total.reference_reported;
                // A part with a limit of its own that was not compared is another matter.
                let own = judgement.verdict == Verdict::NotChecked && total.parts_have_limits();
                too_much && !own && total.has(result.id)
            };
            let said = outcome.impossible
                || outcome.reference.is_some() && judgement.verdict == Verdict::NotChecked
                || totals.iter().any(of_sum);
            if !said || judgement.verdict == Verdict::Exceeded {
                let summed = totals.iter().any(|total| total.has(result.id));
                report_result(&result, &judgement, outcome.part, &setting, summed, findings);
            }
            results.push(judgement);
        }
        for total in &totals {
            report_total(total, findings);
            if total.exceeded {
                let explained =
                    total.parts.iter().any(|part| part.remark().is_some_and(|remark| !remark.is_empty()));
                let largest = total.parts.first().map(|part| part.id);
                over_sums
                    .push(OverSum { sample: sample.number(), unexplained: largest.filter(|_| !explained) });
            }
            if total.verdict == Verdict::NotChecked && !total.reported && total.parts_have_limits() {
                complete = false;
                not_run.push(format!(
                    "{} in Probe {}: nicht berechnet, weil ein Wert fehlt oder nicht genau genug ist.",
                    total.row.name,
                    sample.number()
                ));
            }
        }
    }
    if results.is_empty() {
        not_run.push(
            "Der Bericht enthält kein Ergebnis. Es gab nichts mit einem Grenzwert zu vergleichen.".into(),
        );
    } else {
        not_run.push(
            "Abweichende Werte, die ein Gesundheitsamt für ein Gebiet festgelegt oder zugelassen hat, \
             stehen nicht im Bericht und sind nicht berücksichtigt."
                .into(),
        );
    }
    complete &= !results.is_empty() && results.iter().all(|r: &Judgement| r.verdict != Verdict::NotChecked);
    Limits { results, complete, over_sums }
}

/// Codes are short; anything else in their place may be any text and is not repeated.
fn is_code(text: &str) -> bool {
    (1..=10).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// What was added up: too much, over a reference value, or more than the reported sum.
fn report_total(total: &Total<'_>, findings: &mut Findings<'_>) {
    let Some(first) = total.parts.first() else { return };
    let name = total.row.name;
    let at = || (first.id, first.path());
    let source = total.row.part.source();
    for itself in &total.too_small {
        let sum = total.value.as_ref().map(|value| format!(": {value}")).unwrap_or_default();
        let text = format!("{name}: Die Einzelwerte ergeben zusammen mehr als diese Summe{sum}.");
        findings.add("sum-contradicts", Severity::Note, (itself.id, itself.path()), source, text);
    }
    if total.exceeded {
        let much = match &total.value {
            Some(value) => {
                format!("{name}, aus den Einzelwerten berechnet: {value}, zulässig ist {}.", total.limit)
            }
            None => format!("{name} ist größer als 1."),
        };
        let text = format!("{much} {}", total.row.part.duty());
        findings.add("limit-exceeded", Severity::Duty, at(), source, text);
    }
    if let Some(reference) = total.reference.as_ref().filter(|_| !total.reference_reported) {
        let value = total.value.as_deref().unwrap_or("Der Wert ist zu hoch");
        over_a_reference(first, name, value, reference, findings);
    }
}

fn impossible_value(
    result: &Measurement<'_>,
    judgement: &Judgement,
    severity: Severity,
    findings: &mut Findings<'_>,
) {
    const VALUE: &str = "untersuchungswertParameter";
    let text = format!(
        "{}: {} kann nicht stimmen. {} Bitte Dezimalpunkt und Vorzeichen prüfen.",
        named(judgement),
        judgement.measured.as_deref().unwrap_or("Der Messwert"),
        judgement.reason.as_deref().unwrap_or_default(),
    );
    let element = result.report.tree.child(result.id, VALUE).unwrap_or(result.id);
    let at = (element, crate::schema::join(&judgement.path, VALUE));
    findings.add("impossible-value", severity, at, "SHAPTH, bekannte Fehler, SHAPTH2-597", text);
}

/// The name of the parameter, or else its code.
fn named(judgement: &Judgement) -> String {
    match (&judgement.name, &judgement.parameter) {
        (Some(name), _) => name.clone(),
        (None, Some(code)) => format!("Parameter {code}"),
        (None, None) => "Unbekannter Parameter".into(),
    }
}

fn over_a_reference(
    result: &Measurement<'_>,
    name: &str,
    value: &str,
    reference: &str,
    findings: &mut Findings<'_>,
) {
    let text = format!(
        "{name}: {value}, der Referenzwert vor den Entnahmestellen ist {reference}. Der Betreiber muss diesen \
         Parameter unverzüglich an der Übergabe in die Trinkwasserinstallation oder an der Entnahmestelle \
         weiter untersuchen (§ 48 Abs. 5 TrinkwV)."
    );
    findings.add("reference-exceeded", Severity::Duty, (result.id, result.path()), Part::Two2.source(), text);
}

const LABORATORY: &str = "Bewertung des Labors";

/// What the laboratory says about its value, together with the verdict.
fn report_result(
    result: &Measurement<'_>,
    judgement: &Judgement,
    part: Option<Part>,
    setting: &Setting<'_>,
    summed: bool,
    findings: &mut Findings<'_>,
) {
    let name = named(judgement);
    let at = || (result.id, judgement.path.clone());
    let mut contradicts = |text: String| {
        let path = crate::schema::join(&judgement.path, "bewertungUntersuchungswert");
        findings.add("rating-contradicts", Severity::Note, (result.id, path), "TrinkwV", text);
    };
    let over = matches!(result.rating(), Some("1020" | "1030" | "1040"));
    let odd = result.rating() == Some("1050");
    match (judgement.verdict, part) {
        (Verdict::NotChecked, _) if over => {
            // The duty depends on the parameter, also where nothing was compared.
            let part = part.or_else(|| result.parameter().and_then(row_of).map(|row| row.part));
            let duty = part.map_or(
                "Eine Überschreitung muss der Betreiber unverzüglich dem Gesundheitsamt anzeigen, bei \
                 radioaktiven Stoffen der zuständigen Behörde (§ 47 Abs. 1 TrinkwV).",
                Part::duty,
            );
            let text = format!(
                "{name}: Das Labor bewertet den Wert als überschritten. Diese Prüfung konnte ihn nicht vergleichen. {duty}"
            );
            findings.add("laboratory-rating", Severity::Duty, at(), LABORATORY, text);
        }
        (Verdict::ByLaboratory, Some(part)) if over || odd => {
            let text = format!("{name}: Das Labor bewertet den Wert als nicht in Ordnung. {}", part.duty());
            findings.add("laboratory-rating", Severity::Duty, at(), LABORATORY, text);
        }
        (Verdict::NoLimit, _) if over && summed => {
            contradicts(format!(
                "{name}: Das Labor bewertet den Wert als überschritten. Der Grenzwert gilt aber für die Summe, und sie hält ihn ein."
            ));
        }
        (Verdict::NoLimit, _) if over => {
            let duty = match setting.water {
                Some("1030") => {
                    contradicts(format!(
                        "{name}: Das Labor bewertet den Wert als überschritten, die Probe ist aber kein Trinkwasser."
                    ));
                    return;
                }
                _ if setting.is_drinking_water() => {
                    "Die Anlagen der TrinkwV nennen keinen Grenzwert, der hier gilt; das Gesundheitsamt kann aber \
                     einen Höchstwert festgelegt haben. Dann muss der Betreiber die Überschreitung unverzüglich \
                     anzeigen (§ 47 Abs. 1 Nr. 4 und 6 TrinkwV)."
                }
                _ => {
                    "Kann diese Belastung des Rohwassers zu einer Überschreitung im Trinkwasser führen, muss der \
                     Betreiber sie unverzüglich dem Gesundheitsamt anzeigen (§ 47 Abs. 2 Nr. 2 TrinkwV)."
                }
            };
            let text = format!("{name}: Das Labor bewertet den Wert als überschritten. {duty}");
            findings.add("laboratory-rating", Severity::Duty, at(), LABORATORY, text);
        }
        (Verdict::NoLimit | Verdict::NotChecked, _) if odd => {
            let text = format!("{name}: Das Labor bewertet den Wert als auffällig.");
            findings.add("laboratory-rating", Severity::Note, at(), LABORATORY, text);
        }
        (Verdict::Exceeded, Some(part)) => {
            let value = judgement.measured.as_deref().unwrap_or("Der Wert ist zu lang für diese Meldung");
            let limit = judgement.limit.as_deref().unwrap_or_default();
            if result.rating() == Some("1010") {
                contradicts(format!(
                    "{name}: Das Labor bewertet den Wert als unauffällig, er überschreitet aber den Grenzwert."
                ));
            }
            let text = format!("{name}: {value}, zulässig ist {limit}. {}", part.duty());
            findings.add("limit-exceeded", Severity::Duty, at(), part.source(), text);
        }
        (Verdict::Within, _) if over => {
            contradicts(format!(
                "{name}: Das Labor bewertet den Wert als überschritten, er hält den Grenzwert aber ein."
            ));
        }
        _ => {}
    }
}
