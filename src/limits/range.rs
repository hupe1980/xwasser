//! What a result can be, and how that compares with a limit.

use super::table::{Bound, CLASSES, LEGIONELLA, Unit, unit_text};
use crate::decimal::Decimal;
use crate::report::Measurement;
use crate::tree::trim;

/// Every value the result can be: from `low` to `high`; `None` has no end.
#[derive(Debug, Clone, Copy)]
pub(super) struct Range {
    pub(super) low: Decimal,
    /// `low` itself is not in it.
    pub(super) above: bool,
    pub(super) high: Option<Decimal>,
    /// `high` itself is not in it.
    pub(super) below: bool,
}

/// How a result compares with one limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    In,
    Out,
    Unclear,
}

impl Side {
    pub(super) fn is_out(self) -> bool {
        self == Side::Out
    }
}

impl Range {
    pub(super) const fn exactly(value: Decimal) -> Self {
        Range { low: value, above: false, high: Some(value), below: false }
    }

    /// From nothing to below this.
    const fn up_to(high: Decimal) -> Self {
        Range { low: Decimal::ZERO, above: false, high: Some(high), below: true }
    }

    const fn from_at_least(low: Decimal, above: bool) -> Self {
        Range { low, above, high: None, below: false }
    }

    pub(super) const UNKNOWN: Range = Range::from_at_least(Decimal::ZERO, false);

    pub(super) fn times(self, factor: u32) -> Option<Self> {
        let high = match self.high {
            Some(high) => Some(high.times(factor)?),
            None => None,
        };
        Some(Range { low: self.low.times(factor)?, high, ..self })
    }

    pub(super) fn plus(self, other: Self) -> Option<Self> {
        let high = match (self.high, other.high) {
            (Some(a), Some(b)) => Some(a.plus(b)?),
            _ => None,
        };
        let low = self.low.plus(other.low)?;
        Some(Range { low, above: self.above || other.above, high, below: self.below || other.below })
    }

    /// Two results for one thing: too much if one is, within only if both are.
    pub(super) fn larger(self, other: Self) -> Self {
        let ((low, above), (high, below)) = (
            (self.low, self.above).max((other.low, other.above)),
            match (self.high, other.high) {
                (Some(a), Some(b)) => {
                    let (high, reached) = (a, !self.below).max((b, !other.below));
                    (Some(high), !reached)
                }
                _ => (None, false),
            },
        );
        Range { low, above, high, below }
    }

    fn at_most(&self, limit: Decimal) -> Side {
        if self.high.is_some_and(|high| high <= limit) {
            Side::In
        } else if self.low > limit || (self.above && self.low >= limit) {
            Side::Out
        } else {
            Side::Unclear
        }
    }

    fn at_least(&self, limit: Decimal) -> Side {
        if self.low >= limit {
            Side::In
        } else if self.high.is_some_and(|high| high < limit || (self.below && high <= limit)) {
            Side::Out
        } else {
            Side::Unclear
        }
    }

    /// Only whole numbers can be counted: "< 1" is 0 and "> 100" at least 101.
    fn of_count(&self) -> Option<(Decimal, Option<Decimal>)> {
        let low = if self.above { self.low.whole_above()? } else { self.low };
        let high = match self.high {
            Some(high) if self.below => Some(high.whole_below()?),
            other => other,
        };
        Some((low, high))
    }

    /// Not a single organism.
    pub(super) fn is_none_at_all(&self) -> bool {
        self.of_count().is_some_and(|(_, high)| high.is_some_and(Decimal::is_zero))
    }

    /// Compares a count in one volume with a limit in another. A smaller volume can prove too many
    /// organisms, but never that there are few enough.
    fn count(&self, volume: u32, limit: Decimal, limit_volume: u32, reached: bool) -> Option<Side> {
        let (low, high) = self.of_count()?;
        let limit_here = limit.times(volume)?;
        let too_many = low.times(limit_volume)?;
        let out = too_many > limit_here || (reached && too_many == limit_here);
        // With a limit of none at all, one in a larger volume says nothing about the smaller one.
        if out && (volume <= limit_volume || !limit.is_zero()) {
            return Some(Side::Out);
        }
        if let Some(high) = high {
            let few = high.times(limit_volume)?;
            let within = few < limit_here || (!reached && few == limit_here);
            if within && volume >= limit_volume {
                return Some(Side::In);
            }
        }
        Some(Side::Unclear)
    }

    /// `scale` is how many times larger this range is than the unit of the limit.
    pub(super) fn side(&self, bound: Bound, volume: Option<u32>, scale: u32) -> Side {
        let number = Decimal::parse;
        let side = match bound {
            Bound::AtMost(limit) => {
                number(limit).and_then(|limit| limit.times(scale)).map(|limit| self.at_most(limit))
            }
            Bound::Between(low, high) => number(low).zip(number(high)).map(|(low, high)| {
                match (self.at_least(low), self.at_most(high)) {
                    (Side::In, Side::In) => Side::In,
                    (Side::Out, _) | (_, Side::Out) => Side::Out,
                    _ => Side::Unclear,
                }
            }),
            Bound::Count(limit, of) => {
                volume.zip(number(limit)).and_then(|(v, limit)| self.count(v, limit, of, false))
            }
            Bound::Reached(limit, of) => {
                volume.zip(number(limit)).and_then(|(v, limit)| self.count(v, limit, of, true))
            }
            Bound::Words(_) | Bound::Open => None,
        };
        side.unwrap_or(Side::Unclear)
    }
}

const NOT_A_NUMBER: &str = "Der Messwert ist keine Zahl, die sich vergleichen lässt.";

const NOT_DETERMINED: &str = "Der Parameter wurde nicht bestimmt.";

type Reason = &'static str;

fn usable(text: Option<&str>) -> Result<Option<Decimal>, Reason> {
    match text.filter(|text| !text.is_empty()) {
        None => Ok(None),
        Some(text) => Decimal::parse(text).map(Some).ok_or(NOT_A_NUMBER),
    }
}

fn positive(number: Option<Decimal>) -> Option<Decimal> {
    number.filter(|n| !n.is_zero() && !n.is_negative())
}

/// The limit of quantification: both fields can hold it. If they differ, the larger one is safe.
pub(super) fn quantification(result: &Measurement<'_>) -> Result<Option<Decimal>, Reason> {
    let own = positive(usable(result.get("bestimmungsgrenzeLoQ"))?);
    let value = if result.qualifier() == Some("1010") { usable(result.value())? } else { None };
    Ok(own.max(positive(value)))
}

const CONTRADICTION: &str = "Befund und Messwert widersprechen sich.";

/// Found or not found, in the volume of the parameter. A sign or a value must say the same.
fn class(result: &Measurement<'_>) -> Result<Range, Reason> {
    let found = found(result).ok_or("Der Befund fehlt (parameterauspraegung).")?;
    let none = match (result.qualifier(), usable(result.value())?) {
        (None, None) => !found,
        (None, Some(value)) => value.is_zero(),
        _ => signed(result, Unit::Count)?.is_none_at_all(),
    };
    match (found, none) {
        (true, false) => Ok(Range::from_at_least(Decimal::ONE, false)),
        (false, true) => Ok(Range::exactly(Decimal::ZERO)),
        _ => Err(CONTRADICTION),
    }
}

fn found(result: &Measurement<'_>) -> Option<bool> {
    // For every germ of the list that has classes: `-1` found, `-2` not found.
    let code = result.parameter().filter(|code| code.starts_with("80"))?;
    match trim(result.get("parameterauspraegung")?).strip_prefix(code)? {
        "-1" => Some(true),
        "-2" => Some(false),
        _ => None,
    }
}

/// The range of a result, or why there is none.
pub(super) fn range(result: &Measurement<'_>, unit: Unit) -> Result<Range, Reason> {
    match (result.rating(), result.qualifier()) {
        (Some("1060"), _) => return Err(NOT_DETERMINED),
        (Some("1070" | "1080"), None) => {
            return Err(
                "Das Labor bewertet den Wert als kleiner als die Nachweis- oder Bestimmungsgrenze, aber \
                 ergaenzungZumUntersuchungswertParameter fehlt. Die Zahl ist also kein Messwert.",
            );
        }
        (Some("1070" | "1080"), Some("1040" | "1046")) => {
            return Err("Bewertung und Vorzeichen des Messwerts widersprechen sich.");
        }
        (None | Some("1010" | "1020" | "1030" | "1040" | "1050" | "1070" | "1080"), _) => {}
        _ => return Err("Der Code in bewertungUntersuchungswert fehlt oder ist unbekannt."),
    }
    if result.parameter().is_some_and(|code| CLASSES.contains(&code)) || found(result).is_some() {
        class(result)
    } else {
        signed(result, unit)
    }
}

/// The value with its sign.
fn signed(result: &Measurement<'_>, unit: Unit) -> Result<Range, Reason> {
    let up_to = Range::up_to;
    let value = usable(result.value())?;
    let below = matches!(result.qualifier(), Some("1010" | "1020" | "1045" | "1050"));
    // Below less than nothing: no sign makes the number possible.
    if let Some(value) = value.filter(|value| below && value.is_negative()) {
        return Ok(Range::exactly(value));
    }
    match result.qualifier() {
        None => {
            let value = value.ok_or("Es gibt keinen Messwert.")?;
            // Smaller than what can be measured: the number itself is no measurement.
            // What was counted was counted, and pH has no such limit.
            let measured = !matches!(unit, Unit::Count | Unit::None);
            let limit = quantification(result).ok().flatten().filter(|limit| measured && value < *limit);
            Ok(limit.filter(|_| !value.is_negative()).map_or(Range::exactly(value), up_to))
        }
        Some("1010") => quantification(result)?
            .map(up_to)
            .ok_or("Der Wert ist kleiner als die Bestimmungsgrenze, aber diese fehlt."),
        Some("1020" | "1045") => {
            positive(value).map(up_to).ok_or("Der Wert ist kleiner als eine Grenze, aber diese fehlt.")
        }
        Some("1040" | "1046") => {
            let low = value.ok_or("Der Wert ist größer als eine Grenze, aber diese fehlt.")?;
            Ok(Range::from_at_least(low, true))
        }
        Some("1050") => match quantification(result)? {
            limit if positive(value).is_some_and(|value| limit.is_none_or(|limit| value > limit)) => {
                Err(CONTRADICTION)
            }
            Some(limit) => Ok(up_to(limit)),
            // Nothing grew in the whole volume. For Legionella the method decides how much that proves.
            None if unit == Unit::Count && !result.parameter().is_some_and(|p| LEGIONELLA.contains(&p)) => {
                Ok(Range::exactly(Decimal::ZERO))
            }
            None => Err(
                "Nicht nachweisbar, aber bestimmungsgrenzeLoQ fehlt. Ohne sie lässt sich das nicht vergleichen.",
            ),
        },
        Some("1030") => {
            Err("Das Ergebnis ist kleiner als die Summe der Einzelwerte. Das ist kein vergleichbarer Wert.")
        }
        Some("1060") => Err(NOT_DETERMINED),
        Some("1070") => Err("Der Wert ist nicht auswertbar."),
        Some(_) => Err("Der Code in ergaenzungZumUntersuchungswertParameter fehlt oder ist unbekannt."),
    }
}

/// `0.0100` to `0,0100`; `None` for what is no number, because then it could be any text.
fn german(number: &str) -> Option<String> {
    Decimal::parse(number)?;
    // Longer than any measurement: no use in a message.
    (number.len() <= 40).then(|| number.replace('.', ","))
}

pub(super) fn shown(result: &Measurement<'_>) -> Option<String> {
    if result.rating() == Some("1060") {
        return Some("nicht bestimmt".into());
    }
    let sign = match result.qualifier() {
        Some("1010" | "1020" | "1030" | "1045") => "< ",
        Some("1040" | "1046") => "> ",
        Some("1050") => return Some("nicht nachweisbar".into()),
        Some("1060") => return Some("nicht bestimmt".into()),
        Some("1070") => return Some("nicht auswertbar".into()),
        None if found(result).is_some() => {
            return found(result)
                .map(|found| if found { "nachgewiesen" } else { "nicht nachgewiesen" }.into());
        }
        _ => "",
    };
    let number = german(result.value()?)?;
    let unit = result.unit().and_then(unit_text).map(|unit| format!(" {unit}")).unwrap_or_default();
    Some(format!("{sign}{number}{unit}"))
}

pub(super) fn limit_text(bound: Bound, unit: Unit) -> String {
    let comma = |number: &str| number.replace('.', ",");
    let of = |volume: u32| match volume {
        1 => "ml".to_owned(),
        volume => format!("{volume} ml"),
    };
    match bound {
        Bound::AtMost(limit) => format!("höchstens {} {}", comma(limit), unit.name()).trim_end().to_owned(),
        Bound::Between(low, high) => format!("{} bis {}", comma(low), comma(high)),
        Bound::Count(limit, volume) => format!("höchstens {limit}/{}", of(volume)),
        Bound::Reached(limit, volume) => format!("weniger als {limit}/{}", of(volume)),
        Bound::Words(words) => words.into(),
        Bound::Open => String::new(),
    }
}
