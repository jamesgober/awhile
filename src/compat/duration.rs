//! Human-readable durations such as `1h 30m`.

use alloc::string::String;
use core::fmt;
use core::iter::Peekable;
use core::str::CharIndices;
use core::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 3_600;
const DAY: u64 = 86_400;
const WEEK: u64 = 7 * DAY;
/// 30.44 days.
const MONTH: u64 = 2_630_016;
/// 365.25 days.
const YEAR: u64 = 31_557_600;
const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Why a duration string was rejected.
///
/// The variants are the same as `humantime::DurationError`, so existing `match`
/// arms keep compiling. All positions are byte offsets into the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A character that cannot appear here, at this offset.
    InvalidCharacter(usize),
    /// A number was expected at this offset, for example in `2 hours min`.
    NumberExpected(usize),
    /// The unit after a number is not a known unit, or is missing.
    UnknownUnit {
        /// Offset of the first byte of the unit.
        start: usize,
        /// Offset one past the last byte of the unit.
        end: usize,
        /// The unit as written. Empty when the unit is missing.
        unit: String,
        /// The whole number in front of the unit.
        value: u64,
    },
    /// The value is too large, or has a fraction that cannot be held exactly
    /// (anything below 1ns, for example).
    NumberOverflow,
    /// The input is empty or only whitespace.
    Empty,
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}

// `core::error::Error` needs Rust 1.81, so only builds without `std` ask for it.
#[cfg(not(feature = "std"))]
impl core::error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidCharacter(offset) => write!(f, "invalid character at {offset}"),
            Error::NumberExpected(offset) => write!(f, "expected number at {offset}"),
            Error::UnknownUnit { unit, value, .. } if unit.is_empty() => {
                write!(f, "time unit needed, for example {value}sec or {value}ms")
            }
            Error::UnknownUnit { unit, .. } => write!(
                f,
                "unknown time unit {unit:?}, supported units: ns, us/µs, ms, sec, min, \
                 hours, days, weeks, months, years (and few variations)"
            ),
            Error::NumberOverflow => f.write_str(
                "number is too large or cannot be represented without a lack of precision \
                 (values below 1ns are not supported)",
            ),
            Error::Empty => f.write_str("value was empty"),
        }
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Nanosecond,
    Microsecond,
    Millisecond,
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "nanos" | "nsec" | "ns" => Unit::Nanosecond,
            "usec" | "us" | "µs" => Unit::Microsecond,
            "millis" | "msec" | "ms" => Unit::Millisecond,
            "seconds" | "second" | "secs" | "sec" | "s" => Unit::Second,
            "minutes" | "minute" | "min" | "mins" | "m" => Unit::Minute,
            "hours" | "hour" | "hr" | "hrs" | "h" => Unit::Hour,
            "days" | "day" | "d" => Unit::Day,
            "weeks" | "week" | "wk" | "wks" | "w" => Unit::Week,
            "months" | "month" | "M" => Unit::Month,
            "years" | "year" | "yr" | "yrs" | "y" => Unit::Year,
            _ => return None,
        })
    }

    /// `n` of this unit as `(seconds, nanoseconds)`.
    fn whole(self, n: u64) -> Option<(u64, u64)> {
        Some(match self {
            Unit::Nanosecond => (0, n),
            Unit::Microsecond => (0, n.checked_mul(1_000)?),
            Unit::Millisecond => (0, n.checked_mul(1_000_000)?),
            Unit::Second => (n, 0),
            Unit::Minute => (n.checked_mul(MINUTE)?, 0),
            Unit::Hour => (n.checked_mul(HOUR)?, 0),
            Unit::Day => (n.checked_mul(DAY)?, 0),
            Unit::Week => (n.checked_mul(WEEK)?, 0),
            Unit::Month => (n.checked_mul(MONTH)?, 0),
            Unit::Year => (n.checked_mul(YEAR)?, 0),
        })
    }

    /// `num / den` of this unit as `(seconds, nanoseconds)`, only if exact.
    ///
    /// Hours and longer must come out to whole seconds, as in humantime.
    fn fraction(self, num: u64, den: u64) -> Option<(u64, u64)> {
        let exact = |scale: u64| {
            let value = num.checked_mul(scale)?;
            (value % den == 0).then(|| value / den)
        };
        Some(match self {
            Unit::Nanosecond => return None,
            Unit::Microsecond => (0, exact(1_000)?),
            Unit::Millisecond => (0, exact(1_000_000)?),
            Unit::Second => (0, exact(NANOS_PER_SEC)?),
            Unit::Minute => (0, exact(MINUTE * NANOS_PER_SEC)?),
            Unit::Hour => (exact(HOUR)?, 0),
            Unit::Day => (exact(DAY)?, 0),
            Unit::Week => (exact(WEEK)?, 0),
            Unit::Month => (exact(MONTH)?, 0),
            Unit::Year => (exact(YEAR)?, 0),
        })
    }
}

fn add(total: Duration, (secs, nanos): (u64, u64)) -> Option<Duration> {
    let nanos = u64::from(total.subsec_nanos()).checked_add(nanos)?;
    let secs = total
        .as_secs()
        .checked_add(secs)?
        .checked_add(nanos / NANOS_PER_SEC)?;
    // The remainder is below one second, so `Duration::new` cannot carry.
    Some(Duration::new(secs, (nanos % NANOS_PER_SEC) as u32))
}

fn is_unit_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == 'µ'
}

fn push_digit(value: u64, digit: u32) -> Result<u64, Error> {
    value
        .checked_mul(10)
        .and_then(|v| v.checked_add(u64::from(digit)))
        .ok_or(Error::NumberOverflow)
}

struct Parser<'a> {
    src: &'a str,
    chars: Peekable<CharIndices<'a>>,
}

impl Parser<'_> {
    /// Offset of the next unread character.
    fn offset(&mut self) -> usize {
        self.chars.peek().map_or(self.src.len(), |&(i, _)| i)
    }

    /// Skips whitespace and reads the first digit of a number, if there is one.
    fn first_digit(&mut self) -> Result<Option<u64>, Error> {
        for (i, c) in self.chars.by_ref() {
            if let Some(d) = c.to_digit(10) {
                return Ok(Some(u64::from(d)));
            }
            if !c.is_whitespace() {
                return Err(Error::NumberExpected(i));
            }
        }
        Ok(None)
    }

    /// Reads the digits after a decimal point, up to the unit.
    ///
    /// Returns `(numerator, denominator)`.
    fn fraction(&mut self, point: usize) -> Result<(u64, u64), Error> {
        let (mut num, mut den) = (0u64, 1u64);
        // Offset reported for a bad character.
        let mut mark = point;
        while let Some(&(_, c)) = self.chars.peek() {
            if is_unit_char(c) {
                break;
            }
            self.chars.next();
            if let Some(d) = c.to_digit(10) {
                den = den.checked_mul(10).ok_or(Error::NumberOverflow)?;
                num = push_digit(num, d)?;
            } else if !c.is_whitespace() {
                return Err(Error::InvalidCharacter(mark));
            }
            mark = self.offset();
        }
        if den == 1 {
            return Err(Error::InvalidCharacter(mark));
        }
        Ok((num, den))
    }

    fn parse(mut self) -> Result<Duration, Error> {
        let mut total = Duration::ZERO;
        let mut n = self.first_digit()?.ok_or(Error::Empty)?;
        loop {
            // The rest of the number. Whitespace inside it is ignored.
            let mut frac = None;
            while let Some(&(i, c)) = self.chars.peek() {
                if is_unit_char(c) {
                    break;
                }
                self.chars.next();
                if let Some(d) = c.to_digit(10) {
                    n = push_digit(n, d)?;
                } else if c == '.' {
                    frac = Some(self.fraction(i)?);
                    break;
                } else if !c.is_whitespace() {
                    return Err(Error::InvalidCharacter(i));
                }
            }

            // The unit ends at whitespace, at the next number, or at the end.
            let start = self.offset();
            let mut end = self.src.len();
            let mut next = None;
            for (i, c) in self.chars.by_ref() {
                if let Some(d) = c.to_digit(10) {
                    end = i;
                    next = Some(u64::from(d));
                    break;
                } else if c.is_whitespace() {
                    end = i;
                    break;
                } else if !is_unit_char(c) {
                    return Err(Error::InvalidCharacter(i));
                }
            }

            let name = &self.src[start..end];
            let unit = Unit::from_name(name).ok_or_else(|| Error::UnknownUnit {
                start,
                end,
                unit: String::from(name),
                value: n,
            })?;
            total = unit
                .whole(n)
                .and_then(|part| add(total, part))
                .ok_or(Error::NumberOverflow)?;
            if let Some((num, den)) = frac {
                total = unit
                    .fraction(num, den)
                    .and_then(|part| add(total, part))
                    .ok_or(Error::NumberOverflow)?;
            }

            n = match next {
                Some(n) => n,
                None => match self.first_digit()? {
                    Some(n) => n,
                    None => return Ok(total),
                },
            };
        }
    }
}

/// Parses a duration such as `1h 30m` or `2days 4h 15s`.
///
/// The input is one or more spans, each a number followed by a unit. Spans are
/// added together, in any order, with or without spaces. A number may have a
/// decimal fraction (`1.5s`). The single string `0` is also accepted.
///
/// | Units | Length |
/// |---|---|
/// | `nanos`, `nsec`, `ns` | nanosecond |
/// | `usec`, `us`, `µs` | microsecond |
/// | `millis`, `msec`, `ms` | millisecond |
/// | `seconds`, `second`, `secs`, `sec`, `s` | second |
/// | `minutes`, `minute`, `mins`, `min`, `m` | 60 s |
/// | `hours`, `hour`, `hrs`, `hr`, `h` | 3600 s |
/// | `days`, `day`, `d` | 86 400 s |
/// | `weeks`, `week`, `wks`, `wk`, `w` | 7 days |
/// | `months`, `month`, `M` | 30.44 days |
/// | `years`, `year`, `yrs`, `yr`, `y` | 365.25 days |
///
/// # Errors
///
/// Returns [`DurationError`](crate::DurationError) for input outside this
/// grammar, and [`NumberOverflow`](crate::DurationError::NumberOverflow) for
/// values that do not fit a [`Duration`] exactly.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use awhile::{DurationError, parse_duration};
///
/// assert_eq!(parse_duration("2h 37min"), Ok(Duration::from_secs(9420)));
/// assert_eq!(parse_duration("1.5s"), Ok(Duration::from_millis(1500)));
/// assert_eq!(parse_duration("5 parsecs").unwrap_err(), DurationError::UnknownUnit {
///     start: 2,
///     end: 9,
///     unit: "parsecs".into(),
///     value: 5,
/// });
/// ```
pub fn parse_duration(s: &str) -> Result<Duration, Error> {
    if s == "0" {
        return Ok(Duration::ZERO);
    }
    Parser {
        src: s,
        chars: s.char_indices().peekable(),
    }
    .parse()
}

/// A [`Duration`] ready to be displayed. Made by [`format_duration`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct FormattedDuration(Duration);

impl FormattedDuration {
    /// The duration being formatted.
    pub fn get_ref(&self) -> &Duration {
        &self.0
    }
}

/// Formats a duration as, for example, `2h 37m`.
///
/// The output parses back to the same value with [`parse_duration`].
///
/// ```
/// use std::time::Duration;
/// use awhile::format_duration;
///
/// assert_eq!(format_duration(Duration::from_secs(9420)).to_string(), "2h 37m");
/// assert_eq!(format_duration(Duration::from_millis(32)).to_string(), "32ms");
/// assert_eq!(format_duration(Duration::ZERO).to_string(), "0s");
/// ```
pub fn format_duration(val: Duration) -> FormattedDuration {
    FormattedDuration(val)
}

impl fmt::Display for FormattedDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let secs = self.0.as_secs();
        let nanos = u64::from(self.0.subsec_nanos());
        if secs == 0 && nanos == 0 {
            return f.write_str("0s");
        }

        let in_year = secs % YEAR;
        let in_month = in_year % MONTH;
        let in_day = in_month % DAY;
        let micro = if cfg!(feature = "mu") { "µs" } else { "us" };
        // (value, unit, takes a plural "s")
        let parts = [
            (secs / YEAR, "year", true),
            (in_year / MONTH, "month", true),
            (in_month / DAY, "day", true),
            (in_day / HOUR, "h", false),
            (in_day % HOUR / MINUTE, "m", false),
            (in_day % MINUTE, "s", false),
            (nanos / 1_000_000, "ms", false),
            (nanos / 1_000 % 1_000, micro, false),
            (nanos % 1_000, "ns", false),
        ];

        // Separate writes are measurably faster than one with four arguments.
        let mut started = false;
        for (value, unit, plural) in parts {
            if value > 0 {
                if started {
                    f.write_str(" ")?;
                }
                write!(f, "{value}{unit}")?;
                if plural && value > 1 {
                    f.write_str("s")?;
                }
                started = true;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    fn secs(s: u64) -> Result<Duration, Error> {
        Ok(Duration::from_secs(s))
    }

    #[test]
    fn test_parse_duration_every_unit_name_has_its_length() {
        let table: &[(&[&str], Duration)] = &[
            (&["nanos", "nsec", "ns"], Duration::from_nanos(1)),
            (&["usec", "us", "µs"], Duration::from_micros(1)),
            (&["millis", "msec", "ms"], Duration::from_millis(1)),
            (
                &["seconds", "second", "secs", "sec", "s"],
                Duration::from_secs(1),
            ),
            (
                &["minutes", "minute", "min", "mins", "m"],
                Duration::from_secs(60),
            ),
            (
                &["hours", "hour", "hr", "hrs", "h"],
                Duration::from_secs(3600),
            ),
            (&["days", "day", "d"], Duration::from_secs(86_400)),
            (
                &["weeks", "week", "wk", "wks", "w"],
                Duration::from_secs(604_800),
            ),
            (&["months", "month", "M"], Duration::from_secs(2_630_016)),
            (
                &["years", "year", "yr", "yrs", "y"],
                Duration::from_secs(31_557_600),
            ),
        ];
        for (names, length) in table {
            for name in *names {
                let input = alloc::format!("17{name}");
                assert_eq!(parse_duration(&input), Ok(*length * 17), "{input}");
            }
        }
    }

    #[test]
    fn test_parse_duration_empty_and_blank_input_is_empty_error() {
        assert_eq!(parse_duration(""), Err(Error::Empty));
        assert_eq!(parse_duration(" \t\n"), Err(Error::Empty));
        assert_eq!(parse_duration("0"), secs(0));
    }

    #[test]
    fn test_parse_duration_errors_point_at_the_problem() {
        assert_eq!(parse_duration("  x"), Err(Error::NumberExpected(2)));
        assert_eq!(parse_duration("1h  x"), Err(Error::NumberExpected(4)));
        assert_eq!(parse_duration("12_s"), Err(Error::InvalidCharacter(2)));
        assert_eq!(parse_duration("1h-"), Err(Error::InvalidCharacter(2)));
        assert_eq!(parse_duration("1.s"), Err(Error::InvalidCharacter(1)));
        assert_eq!(
            parse_duration("5"),
            Err(Error::UnknownUnit {
                start: 1,
                end: 1,
                unit: String::new(),
                value: 5
            })
        );
    }

    #[test]
    fn test_parse_duration_overflow_is_an_error_not_a_panic() {
        // humantime 2.4.0 panics on this input.
        assert_eq!(
            parse_duration("18446744073709551615s 1000000000ns"),
            Err(Error::NumberOverflow)
        );
        assert_eq!(
            parse_duration("18446744073709551616s"),
            Err(Error::NumberOverflow)
        );
        assert_eq!(
            parse_duration("18446744073709551615m"),
            Err(Error::NumberOverflow)
        );
        assert_eq!(parse_duration("0.5ns"), Err(Error::NumberOverflow));
        assert_eq!(parse_duration("0.0000000001s"), Err(Error::NumberOverflow));
        assert_eq!(
            parse_duration("18446744073709551615s 999999999ns"),
            Ok(Duration::MAX)
        );
    }

    #[test]
    fn test_format_duration_round_trips_extremes() {
        for value in [Duration::ZERO, Duration::from_nanos(1), Duration::MAX] {
            let text = format_duration(value).to_string();
            assert_eq!(parse_duration(&text), Ok(value), "{text}");
        }
    }
}
