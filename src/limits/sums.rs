//! Limits for a sum: added up from the results, exactly.
//!
//! What is below the limit of quantification is not counted, as the annexes say. Nitrate and nitrite
//! have no such rule; there the whole range counts.

use std::collections::HashMap;

use super::range::{Range, range};
use super::table::{
    ALL_PESTICIDES, B_AND_K, Bound, LOOK_ALIKES, NITRATE_AND_NITRITE, PAH, Row, SUMS, Unit, limit_of, row_of,
};
use super::{FACTS, Setting, applicable, decide, judge, limit_texts, over_reference};
use crate::check::Verdict;
use crate::decimal::Decimal;
use crate::parameters::{Group, Parameters};
use crate::report::{Measurement, Sample};
use crate::tree::Id;

/// One sum in a sample.
pub(super) struct Total<'a> {
    pub(super) row: &'static Row,
    code: &'static str,
    /// The results in it; the one that adds most comes first.
    pub(super) parts: Vec<Measurement<'a>>,
    /// The same, in order.
    ids: Vec<Id>,
    /// The verdict on the sum: as reported, or else as added up.
    pub(super) verdict: Verdict,
    /// The report has the sum itself.
    pub(super) reported: bool,
    /// It is too much, and no other finding says so.
    pub(super) exceeded: bool,
    /// Such as `0,00012 mg/l`; `None` if it cannot be added up or has no unit.
    pub(super) value: Option<String>,
    pub(super) limit: String,
    /// The reference value that the parts exceed.
    pub(super) reference: Option<String>,
    /// A sum in the report exceeds it, which is said there.
    pub(super) reference_reported: bool,
    /// The reported sums that are less than their parts.
    pub(super) too_small: Vec<Measurement<'a>>,
}

impl Total<'_> {
    pub(super) fn has(&self, id: Id) -> bool {
        self.ids.binary_search(&id).is_ok()
    }

    /// Nitrate, nitrite and pesticides have their own limits too; the others only this one.
    pub(super) fn parts_have_limits(&self) -> bool {
        self.code == NITRATE_AND_NITRITE || self.code == ALL_PESTICIDES
    }
}

/// So that nitrate and nitrite can be added without fractions.
fn weight(code: &str) -> u32 {
    match code {
        "12005" => 3,
        "12006" => 50,
        _ => 1,
    }
}

type Results<'a> = HashMap<&'a str, Vec<Measurement<'a>>>;

pub(super) fn totals<'a>(
    sample: &Sample<'a>,
    setting: &Setting<'a>,
    parameters: Option<&Parameters>,
) -> Vec<Total<'a>> {
    if !setting.is_drinking_water() || setting.repeated.is_some() || setting.day().is_err() {
        return Vec::new();
    }
    let mut results = Results::new();
    for result in sample.results() {
        if let Some(code) = result.parameter() {
            // Measured online, it is nitrate all the same.
            results.entry(if code == "12030" { "12005" } else { code }).or_default().push(result);
        }
    }
    let mut totals = Vec::new();
    for (sum, parts) in SUMS {
        if parts.iter().any(|(part, _)| results.contains_key(part)) {
            totals.extend(total(
                sum,
                parts.iter().map(|(code, _)| *code),
                false,
                &results,
                setting,
                parameters,
            ));
        }
    }
    if let Some(list) = parameters {
        // Heptachlorepoxid is one substance in the annex and two in the name of the list.
        let one_limit = |code: &str| row_of(code).is_some();
        let group = |code: &str| match list.get(code).filter(|_| code != ALL_PESTICIDES)?.group() {
            Group::PesticideSum if one_limit(code) => Some(Group::Pesticide),
            group => Some(group),
        };
        let twin = |code: &str| LOOK_ALIKES.iter().any(|(codes, _)| codes.contains(&code));
        let one = |code: &&str| group(code) == Some(Group::Pesticide) && !twin(code);
        let mut parts: Vec<&str> = results.keys().copied().filter(one).collect();
        parts.sort_unstable();
        // Several substances in one number: nobody knows which of them are here a second time.
        let mixed = results.keys().any(|code| match group(code) {
            Some(Group::PesticideSum) => true,
            Some(Group::Pesticide) => twin(code),
            _ => false,
        });
        if !parts.is_empty() {
            totals.extend(total(ALL_PESTICIDES, parts.into_iter(), mixed, &results, setting, parameters));
        }
    }
    totals
}

fn total<'a, 'c>(
    code: &'static str,
    codes: impl Iterator<Item = &'c str>,
    more: bool,
    results: &Results<'a>,
    setting: &Setting<'a>,
    parameters: Option<&Parameters>,
) -> Option<Total<'a>> {
    let row = row_of(code)?;
    let limits = applicable(row, setting);
    if limits.is_empty() {
        return None; // not in force yet
    }
    let scale = if code == NITRATE_AND_NITRITE { 150 } else { 1 };
    let limit = limit_of(row);
    let mut parts: Vec<(Decimal, Measurement<'a>)> = Vec::new();
    let mut sum = Some(if more { Range::UNKNOWN } else { Range::exactly(Decimal::ZERO) });
    let mut alone = false;
    let mut amount = |part: &str| {
        let mut largest: Option<Range> = None;
        for result in results.get(part).into_iter().flatten() {
            let one = counted(result, limit.filter(|_| scale == 1));
            parts.push((one.low.times(weight(part)).unwrap_or(Decimal::ZERO), *result));
            largest = Some(largest.map_or(one, |other| other.larger(one)));
        }
        largest
    };
    let b_and_k = if code == PAH { amount(B_AND_K) } else { None };
    for part in codes.filter(|part| *part != B_AND_K) {
        let one = match (part, b_and_k) {
            // Counted with the other of the two.
            ("22015", Some(_)) => continue,
            ("22014", Some(both)) => {
                let known: Option<Range> = [amount("22014"), amount("22015")]
                    .into_iter()
                    .flatten()
                    .try_fold(Range::exactly(Decimal::ZERO), Range::plus);
                known.map(|known| known.larger(both))
            }
            _ => amount(part),
        };
        let one = one.unwrap_or(Range::UNKNOWN).times(weight(part));
        alone |= scale > 1 && one.is_some_and(|one| one.side(Bound::AtMost("1"), None, scale).is_out());
        sum = sum.zip(one).and_then(|(sum, one)| sum.plus(one));
    }
    // The first of equal ones stays the first.
    parts.sort_by(|(a, _), (b, _)| b.cmp(a));
    let parts: Vec<_> = parts.into_iter().map(|(_, part)| part).collect();
    let mut ids: Vec<Id> = parts.iter().map(|part| part.id).collect();
    ids.sort_unstable();
    let added = sum.map_or(Verdict::NotChecked, |sum| decide(&limits, &sum, None, scale, row, setting).0);

    let itself = results.get(code).map(Vec::as_slice).unwrap_or_default();
    let mut reported = None;
    let reference = sum.and_then(|sum| over_reference(&limits, &sum, scale, row, setting));
    let mut reference_reported = false;
    let mut too_small = Vec::new();
    for result in itself {
        let outcome = judge(result, setting, parameters, &[]);
        let said = outcome.verdict;
        if said == Verdict::NotChecked && outcome.reference.is_none() {
            continue;
        }
        let Some(range) = range(result, row.unit).ok() else { continue };
        reference_reported |= outcome.reference.is_some();
        // More than rounding explains, or too much although the sum says otherwise.
        let least = sum.and_then(|sum| sum.low.times(10));
        let most = range.high.and_then(|high| high.times(11)?.times(scale));
        let more = least.zip(most).is_some_and(|(least, most)| least > most);
        let too_much = added == Verdict::Exceeded || reference.is_some();
        if more || (too_much && said == Verdict::Within) {
            too_small.push(*result);
        } else if said != Verdict::NotChecked && reported != Some(Verdict::Exceeded) {
            reported = Some(said);
        }
    }
    let verdict = reported.unwrap_or(added);
    let value = sum.filter(|_| scale == 1).and_then(|sum| {
        let words = match (sum.above, sum.high) {
            (true, _) => "mehr als ",
            (false, None) => "mindestens ",
            _ => "",
        };
        Some(format!("{words}{} {}", sum.low.german()?, row.unit.name()))
    });
    Some(Total {
        row,
        code,
        parts,
        ids,
        verdict,
        reported: !itself.is_empty(),
        exceeded: verdict == Verdict::Exceeded && added == verdict && !alone && {
            let said = |result| judge(result, setting, parameters, &[]).verdict == Verdict::Exceeded;
            !itself.iter().any(said)
        },
        value,
        limit: limit_texts(&limits, row).join("; "),
        reference,
        reference_reported,
        too_small,
    })
}

/// What one result adds to a sum. Below the limit of quantification that is nothing, unless this limit
/// itself is already more than the sum may be.
fn counted(result: &Measurement<'_>, limit: Option<Decimal>) -> Range {
    let clear = result.report.tree.repeated(result.id, FACTS).is_none();
    let range = range(result, Unit::MgPerL)
        .ok()
        .filter(|range| clear && Unit::MgPerL.accepts(result.unit()) && !range.low.is_negative());
    let Some(range) = range else { return Range::UNKNOWN };
    let quantified = !range.below || result.qualifier() == Some("1045");
    if !quantified && range.high.zip(limit).is_some_and(|(high, limit)| high <= limit) {
        return Range::exactly(Decimal::ZERO);
    }
    range
}
