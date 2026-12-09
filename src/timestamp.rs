//! RFC 3339 timestamps with real offsets and dates before 1970.
//!
//! The functions at the crate root ([`parse_rfc3339`](crate::parse_rfc3339),
//! [`format_rfc3339`](crate::format_rfc3339)) keep humantime's behaviour exactly,
//! which is UTC only and 1970 to 9999. This module follows RFC 3339 itself:
//!
//! * the offset is read and applied, so `2018-02-14T05:58:07+05:30` is the same
//!   instant as `2018-02-14T00:28:07Z`;
//! * `t`, `z` and a space instead of `T` are accepted;
//! * years are 0000 to 9999, so dates before 1970 work (where the platform's
//!   [`SystemTime`] can hold them);
//! * the zone is required, and nothing may follow it;
//! * a leap second is accepted only where the RFC allows one.
//!
//! ```
//! use std::time::{Duration, UNIX_EPOCH};
//! use awhile::timestamp::{self, Format, Offset};
//!
//! let at = timestamp::parse("2018-02-14T05:58:07+05:30").unwrap();
//! assert_eq!(at, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
//!
//! let ist = Offset::from_minutes(330).unwrap();
//! let text = Format::new().offset(ist).display(at).unwrap();
//! assert_eq!(text.to_string(), "2018-02-14T05:58:07+05:30");
//!
//! let old = timestamp::parse("1969-07-20T20:17:40Z").unwrap();
//! assert_eq!(Format::new().display(old).unwrap().to_string(), "1969-07-20T20:17:40Z");
//! ```

use core::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::TimestampError as Error;

/// 0000-01-01T00:00:00Z as seconds from the epoch.
const MIN_SECONDS: i64 = -62_167_219_200;
/// 10000-01-01T00:00:00Z as seconds from the epoch, the first time not written.
const END_SECONDS: i64 = 253_402_300_800;
const DAY: i64 = 86_400;

/// A fixed offset from UTC, in minutes. East of UTC is positive.
///
/// RFC 3339 writes it as `+05:30`, `-08:00` or `Z`. The offset is less than a
/// day, and a whole number of minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Offset(i16);

impl Offset {
    /// UTC, written `Z`.
    pub const UTC: Offset = Offset(0);

    /// An offset of `minutes` east of UTC, or `None` if it is a day or more.
    ///
    /// ```
    /// use awhile::timestamp::Offset;
    ///
    /// assert_eq!(Offset::from_minutes(-480).unwrap().minutes(), -480);
    /// assert!(Offset::from_minutes(1440).is_none());
    /// ```
    pub const fn from_minutes(minutes: i16) -> Option<Offset> {
        if minutes > -1440 && minutes < 1440 {
            Some(Offset(minutes))
        } else {
            None
        }
    }

    /// Minutes east of UTC.
    pub const fn minutes(self) -> i16 {
        self.0
    }
}

impl fmt::Display for Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 == 0 {
            return f.write_str("Z");
        }
        let sign = if self.0 < 0 { '-' } else { '+' };
        let minutes = self.0.unsigned_abs();
        write!(f, "{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

/// Days from 1970-01-01 to the given date. Years before 1970 give negative days.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Count years from March, so the leap day is the last day of the year.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The inverse of [`days_from_civil`]: `(year, month, day)`.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let year_of_era = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let day_of_year = doe - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = era * 400 + year_of_era + i64::from(month <= 2);
    (year, month, day)
}

fn digit(b: &[u8], at: usize) -> Result<i64, Error> {
    match b.get(at) {
        Some(c @ b'0'..=b'9') => Ok(i64::from(c - b'0')),
        _ => Err(Error::InvalidDigit(at)),
    }
}

fn two_digits(b: &[u8], at: usize) -> Result<i64, Error> {
    Ok(digit(b, at)? * 10 + digit(b, at + 1)?)
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// The time `secs` seconds and `nanos` nanoseconds from the epoch.
fn system_time(secs: i64, nanos: u32) -> Option<SystemTime> {
    if secs >= 0 {
        UNIX_EPOCH.checked_add(Duration::new(secs as u64, nanos))
    } else {
        UNIX_EPOCH
            .checked_sub(Duration::from_secs(secs.unsigned_abs()))?
            .checked_add(Duration::from_nanos(u64::from(nanos)))
    }
}

/// Reads an RFC 3339 timestamp and returns the instant.
///
/// The offset is applied. Use [`parse_with_offset`] to also get the offset
/// that was written.
///
/// # Errors
///
/// [`TimestampError`](crate::TimestampError), with the byte offset of the
/// problem. A date as written outside 0000 to 9999, or an instant the platform's
/// [`SystemTime`] cannot hold, is [`OutOfRange`](crate::TimestampError::OutOfRange).
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
///
/// let utc = awhile::timestamp::parse("2018-02-14T00:28:07Z").unwrap();
/// let ist = awhile::timestamp::parse("2018-02-14t05:58:07.000+05:30").unwrap();
/// assert_eq!(utc, ist);
/// assert_eq!(utc, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
///
/// // The zone is required.
/// assert!(awhile::timestamp::parse("2018-02-14T00:28:07").is_err());
/// ```
pub fn parse(s: &str) -> Result<SystemTime, Error> {
    parse_with_offset(s).map(|(time, _)| time)
}

/// Like [`parse`], and also returns the offset the text was written with.
///
/// `Z` and `-00:00` (UTC, local offset unknown) both give [`Offset::UTC`].
///
/// ```
/// use awhile::timestamp::{self, Offset};
///
/// let (_, offset) = timestamp::parse_with_offset("2018-02-14T05:58:07+05:30").unwrap();
/// assert_eq!(offset, Offset::from_minutes(330).unwrap());
/// ```
///
/// # Errors
///
/// As for [`parse`].
pub fn parse_with_offset(s: &str) -> Result<(SystemTime, Offset), Error> {
    read(s).map_err(|error| error.within(s))
}

fn read(s: &str) -> Result<(SystemTime, Offset), Error> {
    let b = s.as_bytes();
    if b.len() < "2018-02-14T00:28:07Z".len() {
        return Err(Error::InvalidFormat(b.len()));
    }
    for (at, ok) in [
        (4, b[4] == b'-'),
        (7, b[7] == b'-'),
        (10, matches!(b[10], b'T' | b't' | b' ')),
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

    // Left to right, so the offset is that of the first field that is wrong.
    if !(1..=12).contains(&month) {
        return Err(Error::OutOfRange(5));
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
    for (at, ok) in [(11, hour <= 23), (14, minute <= 59), (17, second <= 60)] {
        if !ok {
            return Err(Error::OutOfRange(at));
        }
    }

    let mut nanos = 0u32;
    let mut at = 19;
    if b[at] == b'.' {
        at += 1;
        let digits = at;
        let mut scale = 100_000_000;
        while let Some(c @ b'0'..=b'9') = b.get(at) {
            // Digits past nanoseconds are dropped.
            nanos += scale * u32::from(c - b'0');
            scale /= 10;
            at += 1;
        }
        if at == digits {
            return Err(Error::InvalidDigit(at));
        }
    }

    let offset = match &b[at..] {
        b"Z" | b"z" => Offset::UTC,
        [sign @ (b'+' | b'-'), rest @ ..] if rest.len() == 5 => {
            let (hh, mm) = (two_digits(b, at + 1)?, two_digits(b, at + 4)?);
            if b[at + 3] != b':' {
                return Err(Error::InvalidFormat(at + 3));
            }
            if hh > 23 {
                return Err(Error::OutOfRange(at + 1));
            }
            if mm > 59 {
                return Err(Error::OutOfRange(at + 4));
            }
            let minutes = (hh * 60 + mm) as i16;
            Offset(if *sign == b'-' { -minutes } else { minutes })
        }
        _ => return Err(Error::InvalidFormat(at)),
    };

    let local =
        days_from_civil(year, month, day) * DAY + hour * 3_600 + minute * 60 + second.min(59);
    let utc = local - i64::from(offset.0) * 60;
    if second == 60 {
        // A leap second is the last second of a UTC day, at the end of June or December.
        let (_, m, d) = civil_from_days(utc.div_euclid(DAY));
        if utc.rem_euclid(DAY) != DAY - 1 || (m, d) != (6, 30) && (m, d) != (12, 31) {
            return Err(Error::OutOfRange(17));
        }
    }
    // The date as written is always 0000 to 9999. The instant may be a few hours
    // outside that, which is fine where `SystemTime` can hold it.
    let time = system_time(utc, nanos).ok_or(Error::OutOfRange(0))?;
    Ok((time, offset))
}

/// How many fraction digits to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Precision {
    /// Nothing when the fraction is zero, otherwise all nine digits. What
    /// [`format_rfc3339`](crate::format_rfc3339) writes.
    Smart,
    /// No fraction.
    Seconds,
    /// Three digits.
    Millis,
    /// Six digits.
    Micros,
    /// Nine digits.
    Nanos,
}

/// Writes timestamps. Made with [`Format::new`] and adjusted with its methods.
///
/// By default it writes UTC with [`Precision::Smart`], the same text as
/// [`format_rfc3339`](crate::format_rfc3339).
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use awhile::timestamp::{Format, Offset, Precision};
///
/// let at = UNIX_EPOCH + Duration::new(1_518_568_087, 133_000_000);
/// let format = Format::new().precision(Precision::Millis).offset(Offset::from_minutes(-480).unwrap());
/// assert_eq!(format.display(at).unwrap().to_string(), "2018-02-13T16:28:07.133-08:00");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Format {
    precision: Precision,
    offset: Offset,
}

impl Default for Format {
    fn default() -> Self {
        Self::new()
    }
}

impl Format {
    /// UTC, [`Precision::Smart`].
    pub const fn new() -> Self {
        Format {
            precision: Precision::Smart,
            offset: Offset::UTC,
        }
    }

    /// Sets the fraction digits to write.
    #[must_use]
    pub const fn precision(mut self, precision: Precision) -> Self {
        self.precision = precision;
        self
    }

    /// Writes the time as seen from this offset.
    #[must_use]
    pub const fn offset(mut self, offset: Offset) -> Self {
        self.offset = offset;
        self
    }

    /// Prepares `time` for display.
    ///
    /// # Errors
    ///
    /// [`OutOfRange`](crate::TimestampError::OutOfRange) if the date, as seen
    /// from the offset, is not in 0000 to 9999. Nothing is ever written for a
    /// time that cannot be written.
    ///
    /// ```
    /// use std::time::{Duration, UNIX_EPOCH};
    /// use awhile::timestamp::Format;
    ///
    /// let far = UNIX_EPOCH + Duration::from_secs(300_000_000_000);
    /// assert!(Format::new().display(far).is_err());
    /// ```
    pub fn display(self, time: SystemTime) -> Result<Formatted, Error> {
        let range = Error::OutOfRange(0);
        let (secs, nanos) = match time.duration_since(UNIX_EPOCH) {
            Ok(after) => (
                i64::try_from(after.as_secs()).map_err(|_| range)?,
                after.subsec_nanos(),
            ),
            Err(error) => {
                let before = error.duration();
                let secs = -i64::try_from(before.as_secs()).map_err(|_| range)?;
                match before.subsec_nanos() {
                    0 => (secs, 0),
                    n => (secs - 1, 1_000_000_000 - n),
                }
            }
        };
        let local = secs
            .checked_add(i64::from(self.offset.0) * 60)
            .filter(|local| (MIN_SECONDS..END_SECONDS).contains(local))
            .ok_or(range)?;
        Ok(Formatted {
            local,
            nanos,
            format: self,
        })
    }
}

/// A time ready to be displayed. Made by [`Format::display`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Formatted {
    /// Seconds from the epoch to the local date and time, as if it were UTC.
    local: i64,
    nanos: u32,
    format: Format,
}

impl fmt::Display for Formatted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil_from_days(self.local.div_euclid(DAY));
        let time = self.local.rem_euclid(DAY);

        let mut buf = [b'0'; 35];
        let mut put = |end: usize, width: usize, mut value: i64| {
            for slot in buf[end - width..end].iter_mut().rev() {
                *slot = b'0' + (value % 10) as u8;
                value /= 10;
            }
        };
        put(4, 4, year);
        put(7, 2, month);
        put(10, 2, day);
        put(13, 2, time / 3_600);
        put(16, 2, time / 60 % 60);
        put(19, 2, time % 60);
        buf[4] = b'-';
        buf[7] = b'-';
        buf[10] = b'T';
        buf[13] = b':';
        buf[16] = b':';

        let digits = match self.format.precision {
            Precision::Seconds => 0,
            Precision::Smart if self.nanos == 0 => 0,
            Precision::Millis => 3,
            Precision::Micros => 6,
            Precision::Smart | Precision::Nanos => 9,
        };
        let mut end = 19;
        if digits > 0 {
            buf[19] = b'.';
            let mut value = u64::from(self.nanos) / 10u64.pow(9 - digits as u32);
            for slot in buf[20..20 + digits].iter_mut().rev() {
                *slot = b'0' + (value % 10) as u8;
                value /= 10;
            }
            end = 20 + digits;
        }
        let minutes = self.format.offset.0;
        if minutes == 0 {
            buf[end] = b'Z';
            end += 1;
        } else {
            let magnitude = minutes.unsigned_abs();
            buf[end] = if minutes < 0 { b'-' } else { b'+' };
            buf[end + 1] = b'0' + (magnitude / 600) as u8;
            buf[end + 2] = b'0' + (magnitude / 60 % 10) as u8;
            buf[end + 3] = b':';
            buf[end + 4] = b'0' + (magnitude % 60 / 10) as u8;
            buf[end + 5] = b'0' + (magnitude % 10) as u8;
            end += 6;
        }
        // Every byte written above is ASCII.
        f.write_str(core::str::from_utf8(&buf[..end]).map_err(|_| fmt::Error)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    fn at(secs: i64) -> SystemTime {
        system_time(secs, 0).unwrap()
    }

    /// Windows cannot hold a time before 1601, so the earliest dates are not
    /// available everywhere.
    fn reaches_year_zero() -> bool {
        system_time(MIN_SECONDS, 0).is_some()
    }

    fn show(secs: i64) -> alloc::string::String {
        Format::new().display(at(secs)).unwrap().to_string()
    }

    #[test]
    fn test_civil_from_days_inverts_days_from_civil_for_every_day() {
        let first = MIN_SECONDS / DAY;
        let last = END_SECONDS / DAY;
        // Miri is slow; a prime step still reaches every month and leap rule.
        let step = if cfg!(miri) { 997 } else { 1 };
        for days in (first..last).step_by(step) {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
        assert_eq!(civil_from_days(first), (0, 1, 1));
        assert_eq!(civil_from_days(last - 1), (9999, 12, 31));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn test_days_from_civil_agrees_with_the_root_functions() {
        // The root functions are an independent implementation for 1970 to 9999.
        let mut secs = 0;
        while secs < END_SECONDS {
            let text = crate::format_rfc3339_seconds(at(secs)).to_string();
            assert_eq!(show(secs), text);
            assert_eq!(parse(&text), Ok(at(secs)));
            secs += if cfg!(miri) {
                86_400 * 997 + 7
            } else {
                86_400 * 7 + 3_661
            };
        }
    }

    #[test]
    fn test_parse_offsets_are_applied() {
        let utc = parse("2018-02-14T00:28:07Z").unwrap();
        for text in [
            "2018-02-14T05:58:07+05:30",
            "2018-02-13T16:28:07-08:00",
            "2018-02-14T00:28:07+00:00",
            "2018-02-14T00:28:07-00:00",
            "2018-02-14t00:28:07z",
            "2018-02-14 00:28:07Z",
            "2018-02-14T23:58:07+23:30",
            "2018-02-13T00:29:07-23:59",
        ] {
            assert_eq!(parse(text), Ok(utc), "{text}");
        }
        assert_eq!(
            parse_with_offset("2018-02-14T05:58:07+05:30").unwrap().1,
            Offset(330)
        );
        assert_eq!(
            parse_with_offset("2018-02-14T00:28:07-00:00").unwrap().1,
            Offset::UTC
        );
    }

    #[test]
    fn test_parse_fractions_keep_nine_digits_and_drop_the_rest() {
        let base = at(1_518_568_087);
        assert_eq!(
            parse("2018-02-14T00:28:07.5Z"),
            Ok(base + Duration::from_millis(500))
        );
        assert_eq!(
            parse("2018-02-14T00:28:07.123456789Z"),
            Ok(base + Duration::from_nanos(123_456_789))
        );
        assert_eq!(
            parse("2018-02-14T00:28:07.1234567899999Z"),
            Ok(base + Duration::from_nanos(123_456_789))
        );
        assert!(parse("2018-02-14T00:28:07.Z").is_err());
    }

    #[test]
    fn test_parse_before_1970_and_the_edges_of_the_range() {
        assert_eq!(parse("1969-12-31T23:59:59Z"), Ok(at(-1)));
        assert_eq!(
            parse("1969-12-31T23:59:59.5Z"),
            Ok(at(-1) + Duration::from_millis(500))
        );
        assert_eq!(parse("9999-12-31T23:59:59Z"), Ok(at(END_SECONDS - 1)));
        // The date as written is what counts: this instant is in the year 10000.
        assert_eq!(parse("9999-12-31T23:59:59-00:01"), Ok(at(END_SECONDS + 59)));
        assert_eq!(parse("10000-01-01T00:00:00Z"), Err(Error::InvalidFormat(4)));
        assert_eq!(parse("1900-02-29T00:00:00Z"), Err(Error::OutOfRange(8)));
        assert_eq!(parse("1700-02-28T00:00:00Z"), Ok(at(-8_515_324_800)));
        if reaches_year_zero() {
            assert_eq!(parse("0000-01-01T00:00:00Z"), Ok(at(MIN_SECONDS)));
            assert_eq!(
                parse("0000-02-29T00:00:00Z"),
                Ok(at(MIN_SECONDS + 59 * DAY))
            );
            assert_eq!(parse("0001-01-01T00:00:00Z"), Ok(at(-62_135_596_800)));
        } else {
            assert_eq!(parse("0000-01-01T00:00:00Z"), Err(Error::OutOfRange(0)));
        }
        // The date as written counts, so an offset can put the instant just
        // outside 0000 to 9999.
        if reaches_year_zero() {
            assert_eq!(parse("0000-01-01T00:00:00+00:01"), Ok(at(MIN_SECONDS - 60)));
        } else {
            assert_eq!(
                parse("0000-01-01T00:00:00+00:01"),
                Err(Error::OutOfRange(0))
            );
        }
        assert_eq!(
            parse("9999-12-31T23:59:59-08:00"),
            Ok(at(END_SECONDS - 1 + 8 * 3_600))
        );
    }

    #[test]
    fn test_what_format_writes_at_the_edges_parse_reads() {
        // Every offset, at the last second of 9999 and just past it, and at the
        // first of 0000 and just before it.
        for minutes in (-1_439..=1_439).step_by(7).chain([-1_439, 1_439]) {
            let offset = Offset::from_minutes(minutes).unwrap();
            let format = Format::new().offset(offset);
            for secs in [
                END_SECONDS - 1,
                END_SECONDS + 30,
                MIN_SECONDS,
                MIN_SECONDS - 30,
            ] {
                if let Some(time) = system_time(secs, 0) {
                    if let Ok(text) = format.display(time) {
                        assert_eq!(
                            parse(&text.to_string()),
                            Ok(time),
                            "{text} at offset {minutes}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn test_error_offsets_are_left_to_right_and_on_a_boundary() {
        assert_eq!(parse("2018-13-45T25:00:00Z"), Err(Error::OutOfRange(5)));
        assert_eq!(parse("2018-02-45T25:00:00Z"), Err(Error::OutOfRange(8)));
        assert_eq!(parse("2018-02-14T25:61:00Z"), Err(Error::OutOfRange(11)));
        fn at(error: Error) -> usize {
            match error {
                Error::OutOfRange(at) | Error::InvalidDigit(at) | Error::InvalidFormat(at) => at,
            }
        }
        for input in [
            "２０１８-02-14T00:28:07Z",
            "2018-02-14T00:28:07é",
            "é018-02-14T00:28:07Z",
        ] {
            let offsets = [
                at(parse(input).unwrap_err()),
                at(crate::parse_rfc3339(input).unwrap_err()),
                at(crate::parse_rfc3339_weak(input).unwrap_err()),
            ];
            for offset in offsets {
                assert!(input.is_char_boundary(offset), "{input}: {offset}");
            }
        }
    }

    #[test]
    fn test_parse_leap_second_only_where_the_rfc_allows() {
        let end_of_june = parse("2016-06-30T23:59:59Z").unwrap();
        assert_eq!(parse("2016-06-30T23:59:60Z"), Ok(end_of_june));
        assert_eq!(parse("2016-12-31T23:59:60Z"), parse("2016-12-31T23:59:59Z"));
        // The same instant written with an offset.
        assert_eq!(parse("2016-07-01T05:29:60+05:30"), Ok(end_of_june));
        for bad in [
            "2016-06-30T23:58:60Z",
            "2016-06-30T22:59:60Z",
            "2016-07-01T00:00:60Z",
            "2016-05-31T23:59:60Z",
            "2016-06-30T23:59:60+01:00",
        ] {
            assert_eq!(parse(bad), Err(Error::OutOfRange(17)), "{bad}");
        }
    }

    #[test]
    fn test_parse_errors_point_at_the_problem() {
        assert_eq!(parse(""), Err(Error::InvalidFormat(0)));
        assert_eq!(parse("2018-02-14T00:28:07"), Err(Error::InvalidFormat(19)));
        assert_eq!(parse("2018/02-14T00:28:07Z"), Err(Error::InvalidFormat(4)));
        assert_eq!(parse("2018-02-14X00:28:07Z"), Err(Error::InvalidFormat(10)));
        assert_eq!(parse("2018-0x-14T00:28:07Z"), Err(Error::InvalidDigit(6)));
        assert_eq!(parse("2018-13-14T00:28:07Z"), Err(Error::OutOfRange(5)));
        assert_eq!(parse("2018-02-14T24:00:00Z"), Err(Error::OutOfRange(11)));
        assert_eq!(
            parse("2018-02-14T00:28:07+24:00"),
            Err(Error::OutOfRange(20))
        );
        assert_eq!(
            parse("2018-02-14T00:28:07+00:60"),
            Err(Error::OutOfRange(23))
        );
        for bad in [
            "2018-02-14T00:28:07Zjunk",
            "2018-02-14T00:28:07ZZ",
            "2018-02-14T00:28:07+0530",
            "2018-02-14T00:28:07+05",
            "2018-02-14T00:28:07+05:30Z",
            "2018-02-14T00:28:07 +05:30",
            "2018-02-14T00:28:07+05-30",
            "2018-02-14T00:28:07+5:30",
            "2018-02-14T00:28:07.5",
            "2018-02-14T00:28:07−05:30",
            "２０１８-02-14T00:28:07Z",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn test_format_before_1970_and_with_offsets() {
        assert_eq!(show(-1), "1969-12-31T23:59:59Z");
        if reaches_year_zero() {
            assert_eq!(show(MIN_SECONDS), "0000-01-01T00:00:00Z");
        }
        assert_eq!(show(END_SECONDS - 1), "9999-12-31T23:59:59Z");
        let half = at(-1) + Duration::from_millis(500);
        assert_eq!(
            Format::new().display(half).unwrap().to_string(),
            "1969-12-31T23:59:59.500000000Z"
        );
        let format = Format::new()
            .offset(Offset(-330))
            .precision(Precision::Millis);
        assert_eq!(
            format.display(half).unwrap().to_string(),
            "1969-12-31T18:29:59.500-05:30"
        );
        assert_eq!(
            Format::new()
                .offset(Offset(1))
                .display(at(0))
                .unwrap()
                .to_string(),
            "1970-01-01T00:01:00+00:01"
        );
        assert_eq!(
            Format::new()
                .offset(Offset(-1))
                .display(at(0))
                .unwrap()
                .to_string(),
            "1969-12-31T23:59:00-00:01"
        );
    }

    #[test]
    fn test_format_out_of_range_is_an_error_not_text() {
        assert_eq!(
            Format::new().display(at(END_SECONDS)),
            Err(Error::OutOfRange(0))
        );
        if let Some(before) = system_time(MIN_SECONDS - 1, 0) {
            assert_eq!(Format::new().display(before), Err(Error::OutOfRange(0)));
        }
        // The offset moves the date across the edge.
        let last = at(END_SECONDS - 1);
        assert!(Format::new().offset(Offset(1)).display(last).is_err());
        assert!(Format::new().offset(Offset(-1)).display(last).is_ok());
        if let Some(first) = system_time(MIN_SECONDS, 0) {
            assert!(Format::new().offset(Offset(-1)).display(first).is_err());
            assert!(Format::new().offset(Offset(1)).display(first).is_ok());
        }
    }

    #[test]
    fn test_format_parses_back_for_every_offset_and_precision() {
        let time = at(1_518_568_087) + Duration::from_nanos(123_456_789);
        for minutes in (-1439..1440).step_by(if cfg!(miri) { 211 } else { 7 }) {
            for precision in [
                Precision::Smart,
                Precision::Seconds,
                Precision::Millis,
                Precision::Micros,
                Precision::Nanos,
            ] {
                let format = Format::new().offset(Offset(minutes)).precision(precision);
                let text = format.display(time).unwrap().to_string();
                let (back, offset) = parse_with_offset(&text).unwrap();
                assert_eq!(offset, Offset(minutes), "{text}");
                let lost = match precision {
                    Precision::Seconds => Duration::from_nanos(123_456_789),
                    Precision::Millis => Duration::from_nanos(456_789),
                    Precision::Micros => Duration::from_nanos(789),
                    _ => Duration::ZERO,
                };
                assert_eq!(back + lost, time, "{text}");
            }
        }
    }

    #[test]
    fn test_offset_display_and_limits() {
        assert_eq!(Offset::UTC.to_string(), "Z");
        assert_eq!(Offset(330).to_string(), "+05:30");
        assert_eq!(Offset(-1439).to_string(), "-23:59");
        assert_eq!(Offset::from_minutes(1439), Some(Offset(1439)));
        assert_eq!(Offset::from_minutes(-1440), None);
        assert_eq!(Offset::default(), Offset::UTC);
    }
}
