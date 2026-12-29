//! Days and times as XML Schema writes them. No clock: the caller's report brings every date.

use std::fmt;

/// A day of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Day {
    pub(crate) year: i32,
    pub(crate) month: u8,
    pub(crate) day: u8,
}

impl Day {
    pub(crate) const fn new(year: i32, month: u8, day: u8) -> Self {
        Day { year, month, day }
    }

    fn parse(text: &str) -> Option<Self> {
        let (negative, digits) = text.strip_prefix('-').map_or((false, text), |rest| (true, rest));
        let (rest, day) = digits.rsplit_once('-')?;
        let (year, month) = rest.rsplit_once('-')?;
        // More than six digits are allowed by XML Schema and are no date of a sample.
        if !(4..=6).contains(&year.len()) || (year.len() > 4 && year.starts_with('0')) {
            return None;
        }
        let year = i32::try_from(number(year, year.len())?).ok()?;
        let (month, day) = (number(month, 2)?, number(day, 2)?);
        let year = if negative { -year } else { year };
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let last = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => return None,
        };
        if day == 0 || day > last || year == 0 {
            return None;
        }
        Some(Day { year, month: u8::try_from(month).ok()?, day: u8::try_from(day).ok()? })
    }

    /// Days since 1970-01-01.
    fn number(self) -> i64 {
        let (year, month) = (i64::from(self.year), i64::from(self.month));
        let (year, month) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
        let era = year.div_euclid(400);
        let of_era = year.rem_euclid(400);
        let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    fn from_number(number: i64) -> Option<Self> {
        let shifted = number + 719_468;
        let era = shifted.div_euclid(146_097);
        let of_era = shifted.rem_euclid(146_097);
        let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let day = of_year - (153 * month + 2) / 5 + 1;
        let (year, month) = if month < 10 { (year, month + 3) } else { (year + 1, month - 9) };
        Some(Day {
            year: i32::try_from(year + era * 400).ok()?,
            month: u8::try_from(month).ok()?,
            day: u8::try_from(day).ok()?,
        })
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}.{:02}.{:04}", self.day, self.month, self.year)
    }
}

/// A time as written: day, time of day, and the offset from UTC if there is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Moment {
    pub(crate) day: Day,
    nanoseconds: u64,
    offset_minutes: Option<i32>,
}

const DAY: i128 = 86_400_000_000_000;
const MINUTE: i128 = 60_000_000_000;

impl Moment {
    /// `xs:dateTime`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (day, rest) = text.trim_matches([' ', '\t', '\r', '\n']).split_once('T')?;
        let day = Day::parse(day)?;
        let (time, offset_minutes) = split_offset(rest)?;
        let mut fields = time.splitn(3, ':');
        let (hour, minute, second) = (fields.next()?, fields.next()?, fields.next()?);
        let (second, fraction) = match second.split_once('.') {
            Some((_, "")) => return None,
            Some(split) => split,
            None => (second, ""),
        };
        if !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (hour, minute, second) = (number(hour, 2)?, number(minute, 2)?, number(second, 2)?);
        let mut nanoseconds = 0;
        let mut place = 100_000_000;
        for digit in fraction.bytes().take(9) {
            nanoseconds += u64::from(digit - b'0') * place;
            place /= 10;
        }
        let seconds = u64::from(hour * 3600 + minute * 60 + second);
        nanoseconds += seconds * 1_000_000_000;
        if minute > 59 || second > 59 {
            return None;
        }
        // 24:00:00 is the beginning of the next day.
        if hour >= 24 {
            if nanoseconds != 86_400_000_000_000 {
                return None;
            }
            let day = Day::from_number(day.number() + 1)?;
            return Some(Moment { day, nanoseconds: 0, offset_minutes });
        }
        Some(Moment { day, nanoseconds, offset_minutes })
    }

    /// The day in Germany. Every change of a limit falls on a 12 January, so winter time is right
    /// wherever it matters; without an offset it is the day as written.
    pub(crate) fn day_in_germany(self) -> Option<Day> {
        match self.offset_minutes {
            None => Some(self.day),
            Some(offset) => {
                let shifted = i128::from(self.nanoseconds) + i128::from(60 - offset) * MINUTE;
                Day::from_number(self.day.number() + i64::try_from(shifted.div_euclid(DAY)).ok()?)
            }
        }
    }

    /// Whether this is surely before `other`. 00:00 stands for an unknown time, then only the days
    /// count; with an offset on one side only, up to 14 hours are open.
    pub(crate) fn surely_before(self, other: Self) -> bool {
        if self.nanoseconds == 0 || other.nanoseconds == 0 {
            return self.day < other.day
                && (self.offset_minutes == other.offset_minutes || self.apart(other) > DAY);
        }
        let open = if self.offset_minutes.is_some() == other.offset_minutes.is_some() {
            0
        } else {
            14 * 60 * MINUTE
        };
        self.apart(other) > open
    }

    fn apart(self, other: Self) -> i128 {
        let instant = |m: Self| {
            i128::from(m.day.number()) * DAY + i128::from(m.nanoseconds)
                - i128::from(m.offset_minutes.unwrap_or(0)) * MINUTE
        };
        instant(other) - instant(self)
    }
}

/// `xs:date`.
pub(crate) fn is_date(text: &str) -> bool {
    // The offset follows the day; its sign is a `-` too, so it is looked for behind the day.
    let split = text.char_indices().filter(|(_, c)| *c == '-').map(|(i, _)| i).filter(|i| *i > 0).nth(1);
    let Some(end) = split.map(|i| i + 3) else { return false };
    match (text.get(..end), text.get(end..)) {
        (Some(day), Some(offset)) => {
            Day::parse(day).is_some() && split_offset(offset).is_some_and(|(rest, _)| rest.is_empty())
        }
        _ => false,
    }
}

fn number(text: &str, length: usize) -> Option<u32> {
    if text.len() != length || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Splits `Z` or `±hh:mm` from the end.
fn split_offset(text: &str) -> Option<(&str, Option<i32>)> {
    if let Some(rest) = text.strip_suffix('Z') {
        return Some((rest, Some(0)));
    }
    let Some(at) = text.rfind(['+', '-']) else { return Some((text, None)) };
    let (rest, offset) = (text.get(..at)?, text.get(at..)?);
    let (hours, minutes) = offset.get(1..)?.split_once(':')?;
    let minutes = number(hours, 2)? * 60 + number(minutes, 2).filter(|m| *m < 60)?;
    if minutes > 14 * 60 {
        return None;
    }
    let minutes = i32::try_from(minutes).ok()?;
    Some((rest, Some(if offset.starts_with('-') { -minutes } else { minutes })))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn m(text: &str) -> Moment {
        Moment::parse(text).unwrap()
    }

    #[test]
    fn reads_only_real_times() {
        assert_eq!(m("2027-01-12T08:15:00").day.to_string(), "12.01.2027");
        assert_eq!(m("2027-01-12T24:00:00").day.to_string(), "13.01.2027");
        assert_eq!(m("2028-02-29T00:00:00.5+01:00").day.to_string(), "29.02.2028");
        for text in [
            "2027-02-29T08:00:00",
            "2027-13-01T08:00:00",
            "2027-1-1T08:00:00",
            "2027-01-12",
            "2027-01-12T8:00:00",
            "2027-01-12T08:00",
            "2027-01-12T24:00:01",
            "2027-01-12T08:60:00",
            "2027-01-12T08:00:00.",
            "2027-01-12T08:00:00+15:00",
            "12.01.2027",
            "",
            "T",
            "2027-01-12T08:00:00+1:00",
            "0000-01-01T00:00:00",
        ] {
            assert_eq!(Moment::parse(text), None, "{text}");
        }
        for text in ["2027-01-12", "2027-01-12Z", "2027-01-12+01:00", "2027-01-12-05:00", "-0044-03-15"] {
            assert!(is_date(text), "{text}");
        }
        for text in ["2027-01-32", "2027-01", "2027-01-12T00:00:00", "", "---", "äöü-ä-ö", "2027-01-1ä"]
        {
            assert!(!is_date(text), "{text}");
        }
    }

    #[test]
    fn finds_the_day_in_germany() {
        let day = |text| m(text).day_in_germany().unwrap();
        assert_eq!(day("2028-01-11T23:30:00Z"), Day::new(2028, 1, 12));
        assert_eq!(day("2028-01-11T23:30:00+01:00"), Day::new(2028, 1, 11));
        assert_eq!(day("2028-01-12T00:30:00+02:00"), Day::new(2028, 1, 11));
        assert_eq!(day("2028-01-11T23:30:00"), Day::new(2028, 1, 11));
        assert_eq!(day("2027-12-31T23:59:59Z"), Day::new(2028, 1, 1));
    }

    #[test]
    fn counts_days_both_ways() {
        for number in (-1_000_000..1_000_000).step_by(37) {
            assert_eq!(Day::from_number(number).unwrap().number(), number);
        }
        assert_eq!(Day::new(1970, 1, 1).number(), 0);
    }

    #[test]
    fn orders_only_what_is_sure() {
        assert!(m("2027-01-12T08:00:00").surely_before(m("2027-01-12T08:00:01")));
        assert!(!m("2027-01-12T08:00:00").surely_before(m("2027-01-12T08:00:00")));
        // Unknown time of arrival on the day of the sample.
        assert!(!m("2027-01-12T00:00:00").surely_before(m("2027-01-12T08:00:00")));
        assert!(m("2027-01-11T00:00:00").surely_before(m("2027-01-12T08:00:00")));
        // 08:00Z is 09:00+01:00.
        assert!(!m("2027-01-12T08:30:00+01:00").surely_before(m("2027-01-12T07:00:00Z")));
        assert!(!m("2027-01-12T08:00:00").surely_before(m("2027-01-12T09:00:00Z")));
        assert!(m("2027-01-10T08:00:00").surely_before(m("2027-01-12T09:00:00Z")));
    }
}
