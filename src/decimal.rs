//! Exact decimal numbers: compared as written, never rounded.

use std::cmp::Ordering;

/// `±digits · 10^exponent`, without trailing zeros in `digits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Decimal {
    negative: bool,
    digits: u128,
    exponent: i32,
}

/// Exponents beyond this are no measurement, and the arithmetic below stays far from an overflow.
const MAX_EXPONENT: i32 = 1_000_000;

impl Decimal {
    pub(crate) const ZERO: Decimal = Decimal { negative: false, digits: 0, exponent: 0 };

    pub(crate) const ONE: Decimal = Decimal { negative: false, digits: 1, exponent: 0 };

    fn new(negative: bool, mut digits: u128, mut exponent: i32) -> Self {
        if digits == 0 {
            return Self::ZERO;
        }
        while digits % 10 == 0 {
            digits /= 10;
            exponent += 1;
        }
        Decimal { negative, digits, exponent }
    }

    /// Reads the form of `xs:double` and `xs:decimal`. `None` for `NaN`, `INF`, anything that is no
    /// number, and numbers with more digits than can be held exactly.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim_matches([' ', '\t', '\r', '\n']);
        let (mantissa, power) = match text.split_once(['e', 'E']) {
            Some((mantissa, power)) => (mantissa, power.parse::<i32>().ok()?),
            None => (text, 0),
        };
        if power.abs() > MAX_EXPONENT {
            return None;
        }
        let (negative, mantissa) = match mantissa.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, mantissa.strip_prefix('+').unwrap_or(mantissa)),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if whole.is_empty() && fraction.is_empty() {
            return None;
        }
        // Zeros at the end of a fraction say nothing about the size and must not use up digits.
        let fraction = fraction.trim_end_matches('0');
        let mut digits: u128 = 0;
        for byte in whole.bytes().chain(fraction.bytes()) {
            if !byte.is_ascii_digit() {
                return None;
            }
            digits = digits.checked_mul(10)?.checked_add(u128::from(byte - b'0'))?;
        }
        let scale = i32::try_from(fraction.len()).ok()?;
        Some(Self::new(negative, digits, power.checked_sub(scale)?))
    }

    pub(crate) fn is_zero(self) -> bool {
        self.digits == 0
    }

    pub(crate) fn is_negative(self) -> bool {
        self.negative
    }

    /// With a comma and without an exponent; `None` if that would be longer than any measurement.
    pub(crate) fn german(self) -> Option<String> {
        let digits = self.digits.to_string();
        let sign = if self.negative { "-" } else { "" };
        let zeros = usize::try_from(self.exponent.unsigned_abs()).ok().filter(|zeros| *zeros <= 40)?;
        if self.exponent >= 0 {
            return Some(format!("{sign}{digits}{}", "0".repeat(zeros)));
        }
        let digits = format!("{digits:0>width$}", width = zeros + 1);
        let (whole, fraction) = digits.split_at(digits.len() - zeros);
        Some(format!("{sign}{whole},{fraction}"))
    }

    pub(crate) fn times(self, factor: u32) -> Option<Self> {
        Some(Self::new(self.negative, self.digits.checked_mul(factor.into())?, self.exponent))
    }

    pub(crate) fn plus(self, other: Self) -> Option<Self> {
        if self.is_zero() || other.is_zero() {
            return Some(if self.is_zero() { other } else { self });
        }
        let exponent = self.exponent.min(other.exponent);
        let signed = |d: Self| -> Option<i128> {
            let digits = d.digits.checked_mul(10u128.checked_pow(d.exponent.abs_diff(exponent))?)?;
            let digits = i128::try_from(digits).ok()?;
            Some(if d.negative { -digits } else { digits })
        };
        let sum = signed(self)?.checked_add(signed(other)?)?;
        Some(Self::new(sum < 0, sum.unsigned_abs(), exponent))
    }

    /// The largest whole number below this one; for counts, where "< 1" is 0.
    pub(crate) fn whole_below(self) -> Option<Self> {
        let floor = self.floor()?;
        if floor == self { floor.plus(Self::new(true, 1, 0)) } else { Some(floor) }
    }

    /// The smallest whole number above this one.
    pub(crate) fn whole_above(self) -> Option<Self> {
        self.floor()?.plus(Self::new(false, 1, 0))
    }

    /// Only for numbers that are not negative.
    fn floor(self) -> Option<Self> {
        if self.negative {
            return None;
        }
        if self.exponent >= 0 {
            return Some(self);
        }
        let digits = 10u128.checked_pow(self.exponent.unsigned_abs()).map_or(0, |power| self.digits / power);
        Some(Self::new(false, digits, 0))
    }

    fn compare_size(self, other: Self) -> Ordering {
        if self.is_zero() || other.is_zero() {
            return self.digits.cmp(&other.digits);
        }
        // At most 38.
        let length = |d: Self| d.digits.ilog10() as i32;
        let place = |d: Self| length(d) + d.exponent;
        // With the first digit at the same place, the shorter one can be filled up with zeros to the
        // length of the longer one, which is known to fit.
        place(self).cmp(&place(other)).then_with(|| {
            let long = length(self).max(length(other));
            let fill =
                |d: Self| d.digits.saturating_mul(10u128.saturating_pow((long - length(d)).unsigned_abs()));
            fill(self).cmp(&fill(other))
        })
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (false, false) => self.compare_size(*other),
            (true, true) => other.compare_size(*self),
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn d(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    #[test]
    fn compares_exactly() {
        for same in
            ["0.010", "0.01", "1E-2", "+.01", "10e-3", " 0.01000000000000000000000000000000000000000000000 "]
        {
            assert_eq!(d(same).cmp(&d("0.010")), Ordering::Equal, "{same}");
        }
        assert!(d("0.01000000000000000000001") > d("0.010"));
        assert!(d("0.00999999999999999999999") < d("0.010"));
        assert!(d("1e30") > d("999999999999999999999999999999"));
        assert!(d("123456789012345678901234567890123456789") > d("1"));
        assert!(d("340282366920938463463374607431768211455") > d("34e37"));
        assert!(d("-1") < d("0") && d("-2") < d("-1") && d("-1") < d("1"));
        assert!(d("0") < d("1e-900000") && d("-0") == d("0"));
    }

    #[test]
    fn refuses_what_it_cannot_hold() {
        for text in
            ["", ".", "-", "NaN", "INF", "-INF", "1,2", "1e", "e5", "1e999999999", "0x1", "1 2", "1.2.3"]
        {
            assert_eq!(Decimal::parse(text), None, "{text}");
        }
        assert_eq!(Decimal::parse(&"1234567890".repeat(6)), None);
    }

    #[test]
    fn adds_and_multiplies() {
        assert_eq!(d("0.1").plus(d("0.2")), Some(d("0.3")));
        assert_eq!(d("49").times(3).unwrap().plus(d("0.06").times(50).unwrap()), Some(d("150")));
        assert_eq!(d("5").plus(d("-5")), Some(Decimal::ZERO));
        assert_eq!(d("1e900000").plus(d("1")), None);
    }

    #[test]
    fn german_text() {
        for (number, text) in
            [("0.00012", "0,00012"), ("1200", "1200"), ("12.5", "12,5"), ("-0.5", "-0,5"), ("0", "0")]
        {
            assert_eq!(d(number).german().as_deref(), Some(text));
        }
        assert_eq!(d("1e900000").german(), None);
    }

    #[test]
    fn counts_whole_numbers() {
        assert_eq!(d("1").whole_below(), Some(d("0")));
        assert_eq!(d("1.5").whole_below(), Some(d("1")));
        assert_eq!(d("100").whole_below(), Some(d("99")));
        assert_eq!(d("0.3").whole_below(), Some(d("0")));
        assert_eq!(d("100").whole_above(), Some(d("101")));
        assert_eq!(d("0.3").whole_above(), Some(d("1")));
    }
}
