//! UTC timestamps in RFC 3339 form, such as `2018-02-14T00:28:07Z`.

use core::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 10000-01-01T00:00:00Z, the first instant with a five-digit year.
const END_SECONDS: u64 = 253_402_300_800;
/// Days from 0000-03-01 to 1970-01-01.
const EPOCH_DAYS: u64 = 719_468;
/// Days in the 400-year Gregorian cycle.
const ERA_DAYS: u64 = 146_097;
/// Written by [`Rfc3339Timestamp`] for a time it cannot represent.
const OUT_OF_RANGE: &str = "out-of-range";

/// Why a timestamp string was rejected.
///
/// The variant names match `humantime::TimestampError`. Each one also carries
/// the byte offset in the input where the problem is. More variants may be added,
/// so a `match` needs a catch-all arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A field is outside its range, for example month 13 or a year before
    /// 1970. The offset is the start of the field.
    OutOfRange(usize),
    /// A digit was expected at this offset.
    InvalidDigit(usize),
    /// The shape is wrong: too short, a missing separator, or a time zone other
    /// than `Z` or `+00:00`.
    InvalidFormat(usize),
}

impl std::error::Error for Error {}

impl Error {
    /// The same error with its offset moved back to the start of the character
    /// it points into, so `&input[..offset]` never panics.
    pub(crate) fn within(self, s: &str) -> Self {
        let back = |mut at: usize| {
            at = at.min(s.len());
            while !s.is_char_boundary(at) {
                at -= 1;
            }
            at
        };
        match self {
            Error::OutOfRange(at) => Error::OutOfRange(back(at)),
            Error::InvalidDigit(at) => Error::InvalidDigit(back(at)),
            Error::InvalidFormat(at) => Error::InvalidFormat(back(at)),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, offset) = match self {
            Error::OutOfRange(at) => ("numeric component is out of range", at),
            Error::InvalidDigit(at) => ("bad character where digit is expected", at),
            Error::InvalidFormat(at) => ("timestamp format is invalid", at),
        };
        write!(f, "{what} at {offset}")
    }
}

fn digit(b: &[u8], at: usize) -> Result<u64, Error> {
    match b.get(at) {
        Some(c @ b'0'..=b'9') => Ok(u64::from(c - b'0')),
        _ => Err(Error::InvalidDigit(at)),
    }
}

fn two_digits(b: &[u8], at: usize) -> Result<u64, Error> {
    Ok(digit(b, at)? * 10 + digit(b, at + 1)?)
}

fn is_leap_year(year: u64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Days from 1970-01-01 to the given date, which must not be earlier.
fn days_from_civil(year: u64, month: u64, day: u64) -> u64 {
    // Count years from March, so the leap day is the last day of the year.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year / 400;
    let year_of_era = year % 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * ERA_DAYS + day_of_era - EPOCH_DAYS
}

/// The inverse of [`days_from_civil`]: `(year, month, day)`.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let days = days + EPOCH_DAYS;
    let era = days / ERA_DAYS;
    let doe = days % ERA_DAYS;
    let year_of_era = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let day_of_year = doe - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    (year, month, day)
}

/// Parses an RFC 3339 timestamp in UTC, such as `2018-02-14T00:28:07.133Z`.
///
/// The date and time are separated by `T`, and the string ends in `Z` or
/// `+00:00`. Any number of fraction digits is accepted; digits past nanoseconds
/// are dropped. A leap second (`:60`) is read as `:59`. Other time zones are not
/// supported.
///
/// # Errors
///
/// Returns [`TimestampError`](crate::TimestampError) for any other input, and
/// for dates before 1970 or after the year 9999.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
///
/// let at = awhile::parse_rfc3339("2018-02-14T00:28:07Z").unwrap();
/// assert_eq!(at, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
/// assert!(awhile::parse_rfc3339("2018-02-14 00:28:07").is_err());
/// ```
pub fn parse_rfc3339(s: &str) -> Result<SystemTime, Error> {
    strict(s).map_err(|error| error.within(s))
}

fn strict(s: &str) -> Result<SystemTime, Error> {
    let b = s.as_bytes();
    if b.len() < "2018-02-14T00:28:07Z".len() {
        return Err(Error::InvalidFormat(b.len()));
    }
    if b[10] != b'T' {
        return Err(Error::InvalidFormat(10));
    }
    if !s.ends_with('Z') && !s.ends_with("+00:00") {
        return Err(Error::InvalidFormat(b.len()));
    }
    weak(s)
}

/// Parses a looser form meant for people to type: `2018-02-14 00:28:07`.
///
/// Accepts everything [`parse_rfc3339`] does, and also a space instead of `T`
/// and a missing time zone. The time is always read as UTC.
///
/// # Errors
///
/// As for [`parse_rfc3339`].
///
/// ```
/// let weak = awhile::parse_rfc3339_weak("2018-02-14 00:28:07").unwrap();
/// assert_eq!(weak, awhile::parse_rfc3339("2018-02-14T00:28:07Z").unwrap());
/// ```
pub fn parse_rfc3339_weak(s: &str) -> Result<SystemTime, Error> {
    weak(s).map_err(|error| error.within(s))
}

fn weak(s: &str) -> Result<SystemTime, Error> {
    let b = s.as_bytes();
    if b.len() < "2018-02-14T00:28:07".len() {
        return Err(Error::InvalidFormat(b.len()));
    }
    for (at, ok) in [
        (4, b[4] == b'-'),
        (7, b[7] == b'-'),
        (10, b[10] == b'T' || b[10] == b' '),
        (13, b[13] == b':'),
        (16, b[16] == b':'),
    ] {
        if !ok {
            return Err(Error::InvalidFormat(at));
        }
    }
    let year = two_digits(b, 0)? * 100 + two_digits(b, 2)?;
    let month = two_digits(b, 5)?;
    let day = two_digits(b, 8)?;
    let hour = two_digits(b, 11)?;
    let minute = two_digits(b, 14)?;
    let second = two_digits(b, 17)?;

    for (at, ok) in [
        (0, year >= 1970),
        (11, hour <= 23),
        (14, minute <= 59),
        (17, second <= 60),
        (5, (1..=12).contains(&month)),
    ] {
        if !ok {
            return Err(Error::OutOfRange(at));
        }
    }
    let month_length = match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day == 0 || day > month_length {
        return Err(Error::OutOfRange(8));
    }

    let mut nanos = 0;
    let mut zone = 19;
    if b.get(zone) == Some(&b'.') {
        zone += 1;
        let mut scale = 100_000_000;
        while let Some(c @ b'0'..=b'9') = b.get(zone) {
            nanos += scale * u32::from(c - b'0');
            scale /= 10;
            zone += 1;
        }
    }
    match &b[zone..] {
        b"" | b"Z" | b"+00:00" => {}
        // Directly after the seconds, anything else is a bad time zone.
        _ if zone == 19 => return Err(Error::InvalidFormat(zone)),
        // A six-byte offset such as `+05:30`.
        rest @ [b'+', ..] if rest.len() == 6 => return Err(Error::InvalidFormat(zone)),
        _ => return Err(Error::InvalidDigit(zone)),
    }

    let second = second.min(59);
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second;
    // Only fails where `SystemTime` is too narrow for the date.
    UNIX_EPOCH
        .checked_add(Duration::new(seconds, nanos))
        .ok_or(Error::OutOfRange(0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Precision {
    Smart,
    Seconds,
    Millis,
    Micros,
    Nanos,
}

/// A [`SystemTime`] ready to be displayed. Made by [`format_rfc3339`] and its
/// siblings.
///
/// RFC 3339 output here covers 1970-01-01 to the end of the year 9999. A time
/// outside that range displays as `out-of-range`, which neither parser accepts.
/// Displaying never panics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rfc3339Timestamp(SystemTime, Precision);

impl Rfc3339Timestamp {
    /// The time being formatted.
    pub fn get_ref(&self) -> &SystemTime {
        &self.0
    }

    /// Time since 1970, if it can be written with a four-digit year.
    fn since_epoch(&self) -> Option<Duration> {
        let since = self.0.duration_since(UNIX_EPOCH).ok()?;
        Some(since).filter(|d| d.as_secs() < END_SECONDS)
    }

    #[cfg(feature = "serde")]
    pub(crate) fn is_representable(&self) -> bool {
        self.since_epoch().is_some()
    }
}

impl fmt::Display for Rfc3339Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let since = match self.since_epoch() {
            Some(since) => since,
            None => return f.write_str(OUT_OF_RANGE),
        };
        let secs = since.as_secs();
        let nanos = since.subsec_nanos();
        let (year, month, day) = civil_from_days(secs / 86_400);

        let mut buf = *b"0000-00-00T00:00:00.000000000Z";
        let mut put = |end: usize, width: usize, mut value: u64| {
            for slot in buf[end - width..end].iter_mut().rev() {
                *slot = b'0' + (value % 10) as u8;
                value /= 10;
            }
        };
        put(4, 4, year);
        put(7, 2, month);
        put(10, 2, day);
        put(13, 2, secs / 3_600 % 24);
        put(16, 2, secs / 60 % 60);
        put(19, 2, secs % 60);

        let digits = match self.1 {
            Precision::Seconds => 0,
            Precision::Smart if nanos == 0 => 0,
            Precision::Millis => 3,
            Precision::Micros => 6,
            Precision::Smart | Precision::Nanos => 9,
        };
        let end = if digits == 0 {
            19
        } else {
            put(
                20 + digits,
                digits,
                u64::from(nanos) / 10u64.pow(9 - digits as u32),
            );
            20 + digits
        };
        buf[end] = b'Z';

        // Every byte written above is ASCII.
        f.write_str(core::str::from_utf8(&buf[..=end]).map_err(|_| fmt::Error)?)
    }
}

/// Formats a time as `2018-02-14T00:28:07Z`, in UTC.
///
/// Fraction digits are written only when they are not zero, and then all nine.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
///
/// let at = UNIX_EPOCH + Duration::from_secs(1_518_568_087);
/// assert_eq!(awhile::format_rfc3339(at).to_string(), "2018-02-14T00:28:07Z");
/// ```
pub fn format_rfc3339(system_time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(system_time, Precision::Smart)
}

/// Like [`format_rfc3339`], never with a fraction.
///
/// ```
/// let at = std::time::UNIX_EPOCH;
/// assert_eq!(awhile::format_rfc3339_seconds(at).to_string(), "1970-01-01T00:00:00Z");
/// ```
pub fn format_rfc3339_seconds(system_time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(system_time, Precision::Seconds)
}

/// Like [`format_rfc3339`], always with three fraction digits.
///
/// ```
/// let at = std::time::UNIX_EPOCH;
/// assert_eq!(awhile::format_rfc3339_millis(at).to_string(), "1970-01-01T00:00:00.000Z");
/// ```
pub fn format_rfc3339_millis(system_time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(system_time, Precision::Millis)
}

/// Like [`format_rfc3339`], always with six fraction digits.
///
/// ```
/// let at = std::time::UNIX_EPOCH;
/// assert_eq!(awhile::format_rfc3339_micros(at).to_string(), "1970-01-01T00:00:00.000000Z");
/// ```
pub fn format_rfc3339_micros(system_time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(system_time, Precision::Micros)
}

/// Like [`format_rfc3339`], always with nine fraction digits.
///
/// ```
/// let at = std::time::UNIX_EPOCH;
/// assert_eq!(awhile::format_rfc3339_nanos(at).to_string(), "1970-01-01T00:00:00.000000000Z");
/// ```
pub fn format_rfc3339_nanos(system_time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(system_time, Precision::Nanos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_civil_from_days_inverts_days_from_civil_for_every_day() {
        let last = END_SECONDS / 86_400;
        // Miri is slow; a prime step still reaches every month and leap rule.
        let step = if cfg!(miri) { 997 } else { 1 };
        for days in (0..last).step_by(step) {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(last - 1), (9999, 12, 31));
    }

    #[test]
    fn test_parse_rfc3339_errors_point_at_the_problem() {
        let weak = parse_rfc3339_weak;
        assert_eq!(weak(""), Err(Error::InvalidFormat(0)));
        assert_eq!(weak("2018/02-14T00:28:07Z"), Err(Error::InvalidFormat(4)));
        assert_eq!(weak("2018-0x-14T00:28:07Z"), Err(Error::InvalidDigit(6)));
        assert_eq!(weak("2018-13-14T00:28:07Z"), Err(Error::OutOfRange(5)));
        assert_eq!(weak("2018-02-29T00:28:07Z"), Err(Error::OutOfRange(8)));
        assert_eq!(weak("1969-12-31T23:59:59Z"), Err(Error::OutOfRange(0)));
        assert_eq!(weak("2018-02-14T24:00:00Z"), Err(Error::OutOfRange(11)));
        assert_eq!(
            weak("2018-02-14T00:28:07.1x2Z"),
            Err(Error::InvalidDigit(21))
        );
    }

    #[test]
    fn test_parse_rfc3339_weak_bad_zone_is_rejected() {
        // humantime 2.4.0 accepts each of these and reads it as UTC.
        for input in [
            "2018-02-14T00:28:07Zjunk",
            "2018-02-14T00:28:07Z+0:0",
            "2018-02-14T00:28:07.5+05:30",
            "2018-02-14 00:28:07.5+xxxxx",
        ] {
            assert!(
                matches!(parse_rfc3339_weak(input), Err(Error::InvalidFormat(_))),
                "{input}"
            );
        }
        assert!(parse_rfc3339("2018-02-14T00:28:07.5+05:30Z").is_err());
    }

    #[test]
    fn test_format_rfc3339_unrepresentable_time_does_not_panic() {
        let before = UNIX_EPOCH.checked_sub(Duration::from_secs(1));
        let after = UNIX_EPOCH.checked_add(Duration::from_secs(END_SECONDS));
        for time in [before, after].into_iter().flatten() {
            assert_eq!(format_rfc3339(time).to_string(), OUT_OF_RANGE);
        }
        assert!(parse_rfc3339_weak(OUT_OF_RANGE).is_err());
    }
}
