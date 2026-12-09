//! Durations with more than the humantime grammar: ISO 8601 and clock input,
//! exact fractions of any unit, long unit names, and control over the output.
//!
//! The functions at the crate root ([`parse_duration`](crate::parse_duration),
//! [`format_duration`](crate::format_duration)) keep humantime's behaviour exactly.
//! This module is for new code that wants more.
//!
//! ```
//! use std::time::Duration;
//! use awhile::duration::{self, Format, Style, Unit};
//!
//! // Reads everything the root parser reads, plus ISO 8601, clock and long forms.
//! assert_eq!(duration::parse("PT1H30M"), Ok(Duration::from_secs(5400)));
//! assert_eq!(duration::parse("1:30:00"), Ok(Duration::from_secs(5400)));
//! assert_eq!(duration::parse("1 hour and 30 minutes"), Ok(Duration::from_secs(5400)));
//!
//! // Shows only what a person needs.
//! let took = Duration::new(3 * 3600 + 25 * 60 + 41, 120_000_000);
//! let rough = Format::new().max_units(2);
//! assert_eq!(rough.display(took).to_string(), "3h 25m");
//! let exact = Format::new().style(Style::Long).smallest(Unit::Second);
//! assert_eq!(exact.display(took).to_string(), "3 hours 25 minutes 41 seconds");
//! ```

use alloc::string::String;
use core::fmt;
use core::time::Duration;

use crate::DurationError as Error;

const NANOS_PER_SEC: u128 = 1_000_000_000;
/// `Duration::MAX` in nanoseconds.
const MAX_NANOS: u128 = u64::MAX as u128 * NANOS_PER_SEC + 999_999_999;

/// A unit of time.
///
/// Ordered from the shortest to the longest, so `Unit::Hour < Unit::Day`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// One billionth of a second.
    Nanosecond,
    /// One millionth of a second.
    Microsecond,
    /// One thousandth of a second.
    Millisecond,
    /// A second.
    Second,
    /// 60 seconds.
    Minute,
    /// 60 minutes.
    Hour,
    /// 24 hours.
    Day,
    /// 7 days.
    Week,
    /// A month, as set by [`Calendar`].
    Month,
    /// A year, as set by [`Calendar`].
    Year,
}

impl Unit {
    /// Length of the unit in nanoseconds.
    const fn nanos(self, calendar: Calendar) -> u128 {
        const DAY: u128 = 86_400 * NANOS_PER_SEC;
        match self {
            Unit::Nanosecond => 1,
            Unit::Microsecond => 1_000,
            Unit::Millisecond => 1_000_000,
            Unit::Second => NANOS_PER_SEC,
            Unit::Minute => 60 * NANOS_PER_SEC,
            Unit::Hour => 3_600 * NANOS_PER_SEC,
            Unit::Day => DAY,
            Unit::Week => 7 * DAY,
            Unit::Month => match calendar {
                Calendar::Days => 30 * DAY,
                _ => 2_630_016 * NANOS_PER_SEC,
            },
            Unit::Year => match calendar {
                Calendar::Days => 365 * DAY,
                _ => 31_557_600 * NANOS_PER_SEC,
            },
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "nanosecond" | "nanoseconds" | "nanos" | "nsec" | "ns" => Unit::Nanosecond,
            "microsecond" | "microseconds" | "usec" | "us" | "µs" | "μs" => Unit::Microsecond,
            "millisecond" | "milliseconds" | "millis" | "msec" | "ms" => Unit::Millisecond,
            "seconds" | "second" | "secs" | "sec" | "s" => Unit::Second,
            "minutes" | "minute" | "min" | "mins" | "m" => Unit::Minute,
            "hours" | "hour" | "hr" | "hrs" | "h" => Unit::Hour,
            "days" | "day" | "d" => Unit::Day,
            "weeks" | "week" | "wk" | "wks" | "w" => Unit::Week,
            "months" | "month" | "mo" | "mos" | "M" => Unit::Month,
            "years" | "year" | "yr" | "yrs" | "y" => Unit::Year,
            _ => return None,
        })
    }
}

/// How long a month and a year are.
///
/// Both have to be defined, because they are not a fixed number of days. The
/// default is the one humantime uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Calendar {
    /// A month is 30.44 days and a year is 365.25 days.
    Mean,
    /// A month is 30 days and a year is 365 days.
    Days,
}

impl Default for Calendar {
    fn default() -> Self {
        Calendar::Mean
    }
}

/// Reads durations. Made with [`Parser::new`] and adjusted with its methods.
///
/// What it accepts, apart from the three forms below, is what
/// [`parse_duration`](crate::parse_duration) accepts. Where the two differ the
/// difference is listed here.
///
/// **Spans**, such as `1h 30m`, `90 minutes` or `1 hour and 30 minutes`:
///
/// * Units can be written out (`milliseconds`, `microseconds`, `nanoseconds`)
///   and `mo` or `mos` are months. `μs` (Greek mu) is accepted next to `µs`
///   (micro sign).
/// * Spans can be separated by spaces, a comma, or the word `and`, or run
///   together as in `1h30m`. A trailing separator is an error.
/// * A number is digits with an optional fraction, such as `1.5` or `.5`. Spaces
///   inside a number are an error (`1 2h` is not twelve hours).
/// * A fraction of any unit is read as long as the result is a whole number of
///   nanoseconds, so `0.0001h` is 360 ms and `0.5ns` is an error.
/// * Signs are not accepted, because a [`Duration`] cannot be negative.
///
/// **ISO 8601**, such as `PT1H30M`, `P1DT12H` or `P2W`. `Y` and `M` before the
/// `T` are a year and a month, as set by [`Calendar`].
///
/// **Clock**, such as `1:30:00` or `01:30:00.25`: hours of any length, then
/// minutes and seconds of two digits each.
///
/// ```
/// use std::time::Duration;
/// use awhile::duration::{Calendar, Parser, Unit};
///
/// let parser = Parser::new().calendar(Calendar::Days).bare_unit(Unit::Second);
/// assert_eq!(parser.parse("1y"), Ok(Duration::from_secs(365 * 86_400)));
/// assert_eq!(parser.parse("90"), Ok(Duration::from_secs(90)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Parser {
    calendar: Calendar,
    bare: Option<Unit>,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    /// A parser with the defaults: [`Calendar::Mean`], and no unit for a bare number.
    pub const fn new() -> Self {
        Parser {
            calendar: Calendar::Mean,
            bare: None,
        }
    }

    /// Sets how long a month and a year are, in the text and in ISO 8601.
    #[must_use]
    pub const fn calendar(mut self, calendar: Calendar) -> Self {
        self.calendar = calendar;
        self
    }

    /// Reads a lone number, such as `90`, as that many of `unit`.
    ///
    /// Without this a lone number is an error, except `0`. Only the whole input
    /// can be a lone number: `1h 30` is still an error.
    #[must_use]
    pub const fn bare_unit(mut self, unit: Unit) -> Self {
        self.bare = Some(unit);
        self
    }

    /// Reads a duration. See the [type](Parser) for what is accepted.
    ///
    /// # Errors
    ///
    /// [`DurationError`](crate::DurationError), with the offset of the problem
    /// in bytes where it has one. A value that does not fit a [`Duration`], or
    /// that is not a whole number of nanoseconds, is
    /// [`NumberOverflow`](crate::DurationError::NumberOverflow).
    ///
    /// ```
    /// use std::time::Duration;
    /// use awhile::duration::Parser;
    ///
    /// let parser = Parser::new();
    /// assert_eq!(parser.parse("1.5h"), Ok(Duration::from_secs(5400)));
    /// assert!(parser.parse("1 2h").is_err());
    /// ```
    pub fn parse(&self, input: &str) -> Result<Duration, Error> {
        let mut at = Cursor { src: input, pos: 0 };
        at.skip_space();
        let total = match at.peek() {
            None => return Err(Error::Empty),
            Some('-' | '+') => return Err(Error::InvalidCharacter(at.pos)),
            Some('P' | 'p') => self.iso(&mut at)?,
            Some(_) if at.is_clock() => self.clock(&mut at)?,
            Some(_) => self.spans(&mut at)?,
        };
        // Most input fits in 64 bits of nanoseconds, where division is cheap.
        if let Ok(small) = u64::try_from(total) {
            return Ok(Duration::new(
                small / 1_000_000_000,
                (small % 1_000_000_000) as u32,
            ));
        }
        let secs = total / NANOS_PER_SEC;
        if secs > u128::from(u64::MAX) {
            return Err(Error::NumberOverflow);
        }
        Ok(Duration::new(secs as u64, (total % NANOS_PER_SEC) as u32))
    }

    /// `1h 30m`, `90 minutes`, `1 hour and 30 minutes`.
    fn spans(&self, at: &mut Cursor<'_>) -> Result<u128, Error> {
        let mut total = 0u128;
        let mut first = true;
        loop {
            let number = at.number(false)?;
            at.skip_space();
            let start = at.pos;
            at.take_while(is_unit_char);
            let name = &at.src[start..at.pos];

            if name.is_empty() {
                match at.peek() {
                    None => {}
                    Some(c) if c.is_ascii_digit() || c == '.' => {}
                    Some(_) => return Err(Error::InvalidCharacter(at.pos)),
                }
                let alone = first && at.peek().is_none();
                if alone && number.is_zero() {
                    return Ok(0);
                }
                return match self.bare.filter(|_| alone) {
                    Some(unit) => number.of(unit, self.calendar),
                    None => Err(Error::UnknownUnit {
                        start,
                        end: start,
                        unit: String::new(),
                        value: number.whole,
                    }),
                };
            }
            let unit = Unit::from_name(name).ok_or_else(|| Error::UnknownUnit {
                start,
                end: at.pos,
                unit: String::from(name),
                value: number.whole,
            })?;
            total = total
                .checked_add(number.of(unit, self.calendar)?)
                .ok_or(Error::NumberOverflow)?;

            match at.peek() {
                None => return Ok(total),
                Some(c) if c.is_whitespace() || c.is_ascii_digit() || c == ',' => {}
                Some(_) => return Err(Error::InvalidCharacter(at.pos)),
            }
            at.skip_space();
            let mut separated = false;
            if at.peek() == Some(',') {
                at.bump();
                at.skip_space();
                separated = true;
            }
            if at.word_and() {
                at.pos += 3;
                at.skip_space();
                separated = true;
            }
            if at.peek().is_none() {
                return if separated {
                    Err(Error::NumberExpected(at.pos))
                } else {
                    Ok(total)
                };
            }
            first = false;
        }
    }

    /// `PT1H30M`, `P1DT12H`, `P2W`.
    fn iso(&self, at: &mut Cursor<'_>) -> Result<u128, Error> {
        at.bump();
        let mut total = 0u128;
        let mut time = false;
        // Dates go Y M W D (0 to 3) and times H M S (0 to 2), each at most once.
        let mut last: Option<u8> = None;
        let mut any = false;
        let mut time_parts = 0;
        loop {
            match at.peek() {
                None => break,
                Some(c) if c.is_whitespace() => {
                    at.skip_space();
                    if at.peek().is_some() {
                        return Err(Error::InvalidCharacter(at.pos));
                    }
                    break;
                }
                Some('T' | 't') if !time => {
                    at.bump();
                    time = true;
                    last = None;
                    continue;
                }
                _ => {}
            }
            let number = at.number(true)?;
            let designator = at.pos;
            let letter = match at.bump() {
                Some(c) => c.to_ascii_uppercase(),
                None => {
                    return Err(Error::UnknownUnit {
                        start: designator,
                        end: designator,
                        unit: String::new(),
                        value: number.whole,
                    })
                }
            };
            let (rank, unit) = match (time, letter) {
                (false, 'Y') => (0, Unit::Year),
                (false, 'M') => (1, Unit::Month),
                (false, 'W') => (2, Unit::Week),
                (false, 'D') => (3, Unit::Day),
                (true, 'H') => (0, Unit::Hour),
                (true, 'M') => (1, Unit::Minute),
                (true, 'S') => (2, Unit::Second),
                _ => return Err(Error::InvalidCharacter(designator)),
            };
            if last.map_or(false, |l| rank <= l) {
                return Err(Error::InvalidCharacter(designator));
            }
            last = Some(rank);
            any = true;
            time_parts += u32::from(time);
            total = total
                .checked_add(number.of(unit, self.calendar)?)
                .ok_or(Error::NumberOverflow)?;
        }
        if !any || (time && time_parts == 0) {
            return Err(Error::NumberExpected(at.pos));
        }
        Ok(total)
    }

    /// `1:30:00`, `01:30:00.25`.
    fn clock(&self, at: &mut Cursor<'_>) -> Result<u128, Error> {
        let hours = at.number_digits_only()?;
        at.expect(':')?;
        let minutes = at.two_digits(59)?;
        at.expect(':')?;
        let seconds = at.two_digits(59)?;
        let fraction = if at.peek() == Some('.') {
            at.number_fraction()?
        } else {
            Number::whole(0)
        };
        at.skip_space();
        if at.peek().is_some() {
            return Err(Error::InvalidCharacter(at.pos));
        }
        let mut total = hours.of(Unit::Hour, self.calendar)?;
        total += u128::from(minutes) * Unit::Minute.nanos(self.calendar);
        total += u128::from(seconds) * Unit::Second.nanos(self.calendar);
        total
            .checked_add(fraction.of(Unit::Second, self.calendar)?)
            .ok_or(Error::NumberOverflow)
    }
}

/// Reads a duration with the defaults of [`Parser::new`].
///
/// This is the same as `Parser::new().parse(input)`. It reads everything
/// [`parse_duration`](crate::parse_duration) reads, plus ISO 8601, clock and
/// long forms; see [`Parser`] for the list.
///
/// # Errors
///
/// As for [`Parser::parse`].
///
/// ```
/// use std::time::Duration;
///
/// assert_eq!(awhile::duration::parse("P1DT2H"), Ok(Duration::from_secs(93_600)));
/// assert_eq!(awhile::duration::parse("2h, 30min"), Ok(Duration::from_secs(9000)));
/// ```
pub fn parse(input: &str) -> Result<Duration, Error> {
    Parser::new().parse(input)
}

fn is_unit_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == 'µ' || c == 'μ'
}

/// A number as read: the whole part and an exact fraction `num / den`.
struct Number {
    whole: u64,
    num: u128,
    den: u128,
}

impl Number {
    fn whole(whole: u64) -> Self {
        Number {
            whole,
            num: 0,
            den: 1,
        }
    }

    fn is_zero(&self) -> bool {
        self.whole == 0 && self.num == 0
    }

    /// This many of `unit`, in nanoseconds. Fails unless the result is exact.
    fn of(&self, unit: Unit, calendar: Calendar) -> Result<u128, Error> {
        let size = unit.nanos(calendar);
        let whole = u128::from(self.whole)
            .checked_mul(size)
            .ok_or(Error::NumberOverflow)?;
        if self.den == 1 {
            return Ok(whole);
        }
        let scaled = self.num.checked_mul(size).ok_or(Error::NumberOverflow)?;
        if scaled % self.den != 0 {
            return Err(Error::NumberOverflow);
        }
        whole
            .checked_add(scaled / self.den)
            .ok_or(Error::NumberOverflow)
    }
}

fn push_digit(value: u64, digit: u32) -> Result<u64, Error> {
    value
        .checked_mul(10)
        .and_then(|v| v.checked_add(u64::from(digit)))
        .ok_or(Error::NumberOverflow)
}

struct Cursor<'a> {
    src: &'a str,
    pos: usize,
}

impl Cursor<'_> {
    #[inline]
    fn peek(&self) -> Option<char> {
        match self.src.as_bytes().get(self.pos) {
            Some(&byte) if byte < 0x80 => Some(char::from(byte)),
            Some(_) => self.src[self.pos..].chars().next(),
            None => None,
        }
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn take_while(&mut self, keep: fn(char) -> bool) {
        while self.peek().map_or(false, keep) {
            self.bump();
        }
    }

    fn skip_space(&mut self) {
        self.take_while(char::is_whitespace);
    }

    /// Whether the input at the cursor is the word `and`, standing alone.
    fn word_and(&self) -> bool {
        let rest = &self.src[self.pos..];
        rest.starts_with("and")
            && rest[3..].chars().next().map_or(true, |c| {
                c.is_whitespace() || c.is_ascii_digit() || c == '.'
            })
    }

    /// Whether digits followed by `:` start here.
    fn is_clock(&self) -> bool {
        let rest = &self.src[self.pos..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest.as_bytes().get(digits) == Some(&b':')
    }

    fn expect(&mut self, wanted: char) -> Result<(), Error> {
        let at = self.pos;
        match self.bump() {
            Some(c) if c == wanted => Ok(()),
            Some(_) => Err(Error::InvalidCharacter(at)),
            None => Err(Error::NumberExpected(at)),
        }
    }

    fn two_digits(&mut self, max: u64) -> Result<u64, Error> {
        let mut value = 0;
        for _ in 0..2 {
            let at = self.pos;
            match self.bump().and_then(|c| c.to_digit(10)) {
                Some(d) => value = value * 10 + u64::from(d),
                None if at >= self.src.len() => return Err(Error::NumberExpected(at)),
                None => return Err(Error::InvalidCharacter(at)),
            }
        }
        if value > max {
            return Err(Error::NumberOverflow);
        }
        Ok(value)
    }

    /// Digits only, at least one.
    fn number_digits_only(&mut self) -> Result<Number, Error> {
        let start = self.pos;
        let mut whole = 0u64;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            whole = push_digit(whole, d)?;
            self.bump();
        }
        if self.pos == start {
            return Err(Error::NumberExpected(start));
        }
        Ok(Number::whole(whole))
    }

    /// A fraction starting at the `.`, as a number below one.
    fn number_fraction(&mut self) -> Result<Number, Error> {
        let point = self.pos;
        self.bump();
        let (mut num, mut den) = (0u128, 1u128);
        let (mut zeros, mut digits) = (0u32, 0u32);
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            digits += 1;
            if d == 0 {
                // Trailing zeros change nothing, so only count them for now.
                zeros += 1;
            } else {
                for _ in 0..zeros {
                    num = num.checked_mul(10).ok_or(Error::NumberOverflow)?;
                    den = den.checked_mul(10).ok_or(Error::NumberOverflow)?;
                }
                zeros = 0;
                num = num
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(u128::from(d)))
                    .ok_or(Error::NumberOverflow)?;
                den = den.checked_mul(10).ok_or(Error::NumberOverflow)?;
            }
            self.bump();
        }
        if digits == 0 {
            return Err(Error::InvalidCharacter(point));
        }
        Ok(Number { whole: 0, num, den })
    }

    /// `12`, `1.5` or `.5`. With `comma`, `,` also starts the fraction.
    fn number(&mut self, comma: bool) -> Result<Number, Error> {
        let start = self.pos;
        let mut number = Number::whole(0);
        if self.peek().map_or(false, |c| c.is_ascii_digit()) {
            number = self.number_digits_only()?;
        }
        let has_whole = self.pos > start;
        match self.peek() {
            Some('.') => {}
            Some(',') if comma => {}
            _ if has_whole => return Ok(number),
            _ => return Err(Error::NumberExpected(start)),
        }
        let fraction = self.number_fraction()?;
        number.num = fraction.num;
        number.den = fraction.den;
        Ok(number)
    }
}

/// How the pieces of a duration are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Style {
    /// `1h 30m`, `2days 4h`. The text [`format_duration`](crate::format_duration) writes.
    Short,
    /// `1h30m`, `2d4h`, with no spaces. Months are `mo`.
    Compact,
    /// `1 hour 30 minutes`, `2 days 4 hours`.
    Long,
    /// `01:30:00`, `100:00:00.25`: hours, minutes and seconds, with a fraction
    /// if it is needed. Months and years are never written, so a long span is
    /// a large number of hours.
    Clock,
    /// ISO 8601: `PT1H30M`, `P2DT4H`. Days at most, never months or years.
    Iso,
}

/// What to do with the part of a duration that is too small to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Round {
    /// Drop it.
    Down,
    /// Round to the nearest, and up when it is exactly half.
    Nearest,
    /// Round up when there is any of it.
    Up,
}

/// Writes durations. Made with [`Format::new`] and adjusted with its methods.
///
/// By default it writes everything, in the [`Short`](Style::Short) style, which
/// is the text [`format_duration`](crate::format_duration) writes. Months and
/// years are the mean ones ([`Calendar::Mean`]).
///
/// The methods work together. `largest` and `smallest` set the range of units
/// that may appear, `max_units` limits how many may appear starting from the
/// first one that is not zero, and `round` says what to do with the rest.
///
/// ```
/// use std::time::Duration;
/// use awhile::duration::{Format, Round, Style, Unit};
///
/// let took = Duration::new(5_025, 600_000_000);
/// assert_eq!(Format::new().display(took).to_string(), "1h 23m 45s 600ms");
///
/// let to_minute = Format::new().smallest(Unit::Minute).round(Round::Nearest);
/// assert_eq!(to_minute.display(took).to_string(), "1h 24m");
///
/// let hours_only = Format::new().largest(Unit::Hour).style(Style::Compact);
/// assert_eq!(hours_only.display(Duration::from_secs(90_000)).to_string(), "25h");
///
/// assert_eq!(Format::new().style(Style::Iso).display(took).to_string(), "PT1H23M45.6S");
/// assert_eq!(Format::new().style(Style::Clock).display(took).to_string(), "01:23:45.6");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Format {
    style: Style,
    calendar: Calendar,
    largest: Unit,
    smallest: Unit,
    max_units: usize,
    round: Round,
}

impl Default for Format {
    fn default() -> Self {
        Self::new()
    }
}

impl Format {
    /// The defaults: everything, in the [`Short`](Style::Short) style.
    pub const fn new() -> Self {
        Format {
            style: Style::Short,
            calendar: Calendar::Mean,
            largest: Unit::Year,
            smallest: Unit::Nanosecond,
            max_units: 0,
            round: Round::Down,
        }
    }

    /// Sets the [`Style`].
    #[must_use]
    pub const fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// Sets how long a month and a year are.
    #[must_use]
    pub const fn calendar(mut self, calendar: Calendar) -> Self {
        self.calendar = calendar;
        self
    }

    /// The longest unit that may be written. Anything longer is written in this
    /// unit: with `Unit::Hour`, three days is `72h`. The default is years.
    ///
    /// Weeks are written only when they are the largest or the smallest unit.
    #[must_use]
    pub const fn largest(mut self, unit: Unit) -> Self {
        self.largest = unit;
        self
    }

    /// The shortest unit that may be written. Anything shorter is dropped or
    /// rounded, as [`round`](Format::round) says. The default is nanoseconds.
    ///
    /// If it is longer than the largest unit, the largest is raised to match.
    /// The [`Clock`](Style::Clock) style always writes seconds, so for it a
    /// unit longer than a second is read as a second.
    #[must_use]
    pub const fn smallest(mut self, unit: Unit) -> Self {
        self.smallest = unit;
        self
    }

    /// The most units to write, counting from the first one that is not zero.
    /// Units in between count even when they are zero, so `1h 0m 5s` with a
    /// limit of two is `1h`. Zero, the default, means no limit.
    #[must_use]
    pub const fn max_units(mut self, count: usize) -> Self {
        self.max_units = count;
        self
    }

    /// What to do with what is left over. The default is [`Round::Down`].
    ///
    /// Rounding up can carry: `59m 40s` to the minute is `1h`. Months and years
    /// are mean lengths, so the carry into them is approximate.
    #[must_use]
    pub const fn round(mut self, round: Round) -> Self {
        self.round = round;
        self
    }

    /// Writes `value` with these settings.
    ///
    /// ```
    /// use std::time::Duration;
    /// use awhile::duration::Format;
    ///
    /// let text = Format::new().max_units(1).display(Duration::from_secs(5400));
    /// assert_eq!(text.to_string(), "1h");
    /// ```
    pub const fn display(self, value: Duration) -> Formatted {
        Formatted {
            format: self,
            value,
        }
    }
}

/// A [`Duration`] ready to be displayed. Made by [`Format::display`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Formatted {
    format: Format,
    value: Duration,
}

const ORDER: [Unit; 10] = [
    Unit::Year,
    Unit::Month,
    Unit::Week,
    Unit::Day,
    Unit::Hour,
    Unit::Minute,
    Unit::Second,
    Unit::Millisecond,
    Unit::Microsecond,
    Unit::Nanosecond,
];

/// The units chosen for a format, and the amount of each.
struct Split {
    units: [Unit; 10],
    amounts: [u128; 10],
    len: usize,
}

impl Split {
    fn amount(&self, unit: Unit) -> u128 {
        (0..self.len)
            .find(|&i| self.units[i] == unit)
            .map_or(0, |i| self.amounts[i])
    }

    /// Splits `total` nanoseconds over the first `len` units. The first takes
    /// everything it can, and what is left goes to the next. Returns what is
    /// left after the last.
    fn fill(&mut self, mut total: u128, len: usize, calendar: Calendar) -> u128 {
        self.len = len;
        for i in 0..len {
            let size = self.units[i].nanos(calendar);
            self.amounts[i] = total / size;
            total %= size;
        }
        total
    }
}

impl Formatted {
    fn split(&self) -> Split {
        let f = self.format;
        let (mut largest, mut smallest) = (f.largest, f.smallest);
        if smallest > largest {
            largest = smallest;
        }
        match f.style {
            Style::Clock => {
                largest = Unit::Hour;
                smallest = smallest.min(Unit::Second);
            }
            Style::Iso => {
                largest = largest.max(Unit::Second).min(Unit::Day);
                smallest = smallest.min(Unit::Day);
            }
            _ => {}
        }
        // Clock and ISO write sub-second units as a fraction of the seconds, so
        // those units become one extra column after the seconds.
        let fraction = matches!(f.style, Style::Clock | Style::Iso) && smallest < Unit::Second;
        let weeks = largest == Unit::Week || smallest == Unit::Week;
        let mut split = Split {
            units: [Unit::Second; 10],
            amounts: [0; 10],
            len: 0,
        };
        let mut count = 0;
        for unit in ORDER {
            let wanted = unit <= largest
                && unit >= smallest
                && (unit != Unit::Week || weeks)
                && !(fraction && unit < Unit::Second);
            if wanted {
                split.units[count] = unit;
                count += 1;
            }
        }
        if fraction {
            split.units[count] = smallest;
            count += 1;
        }

        let total = u128::from(self.value.as_secs()) * NANOS_PER_SEC
            + u128::from(self.value.subsec_nanos());
        split.fill(total, count, f.calendar);

        // Where to stop: the limit counts from the first unit that is not zero.
        let limit = if f.max_units == 0 || f.style == Style::Clock {
            count
        } else {
            match (0..count).find(|&i| split.amounts[i] > 0) {
                Some(first) => count.min(first.saturating_add(f.max_units)),
                None => count,
            }
        };
        let left = split.fill(total, limit, f.calendar);
        if left > 0 && limit > 0 {
            let size = split.units[limit - 1].nanos(f.calendar);
            let up = match f.round {
                Round::Down => false,
                Round::Nearest => left >= size - left,
                Round::Up => true,
            };
            // Rounding up never goes past the longest `Duration`, which has to read back.
            let rounded = total - left + size;
            if up && rounded <= MAX_NANOS {
                split.fill(rounded, limit, f.calendar);
            }
        }
        split
    }
}

fn name(style: Style, unit: Unit, amount: u128) -> &'static str {
    let micro = if cfg!(feature = "mu") { "µs" } else { "us" };
    let many = amount != 1;
    match (style, unit) {
        (Style::Short, Unit::Year) => ["year", "years"][usize::from(many)],
        (Style::Short, Unit::Month) => ["month", "months"][usize::from(many)],
        (Style::Short, Unit::Week) => ["week", "weeks"][usize::from(many)],
        (Style::Short, Unit::Day) => ["day", "days"][usize::from(many)],
        (Style::Compact, Unit::Year) => "y",
        (Style::Compact, Unit::Month) => "mo",
        (Style::Compact, Unit::Week) => "w",
        (Style::Compact, Unit::Day) => "d",
        (Style::Long, Unit::Year) => [" year", " years"][usize::from(many)],
        (Style::Long, Unit::Month) => [" month", " months"][usize::from(many)],
        (Style::Long, Unit::Week) => [" week", " weeks"][usize::from(many)],
        (Style::Long, Unit::Day) => [" day", " days"][usize::from(many)],
        (Style::Long, Unit::Hour) => [" hour", " hours"][usize::from(many)],
        (Style::Long, Unit::Minute) => [" minute", " minutes"][usize::from(many)],
        (Style::Long, Unit::Second) => [" second", " seconds"][usize::from(many)],
        (Style::Long, Unit::Millisecond) => [" millisecond", " milliseconds"][usize::from(many)],
        (Style::Long, Unit::Microsecond) => [" microsecond", " microseconds"][usize::from(many)],
        (Style::Long, Unit::Nanosecond) => [" nanosecond", " nanoseconds"][usize::from(many)],
        (_, Unit::Hour) => "h",
        (_, Unit::Minute) => "m",
        (_, Unit::Second) => "s",
        (_, Unit::Millisecond) => "ms",
        (_, Unit::Microsecond) => micro,
        (_, Unit::Nanosecond) => "ns",
        // Clock and ISO write no names, so this is not reached.
        (_, Unit::Day | Unit::Week | Unit::Month | Unit::Year) => "",
    }
}

/// The digits after the point for `nanos` below a second, without trailing zeros.
fn write_fraction(f: &mut fmt::Formatter<'_>, nanos: u128) -> fmt::Result {
    if nanos == 0 {
        return Ok(());
    }
    let mut digits = [b'0'; 9];
    let mut rest = nanos;
    for slot in digits.iter_mut().rev() {
        *slot = b'0' + (rest % 10) as u8;
        rest /= 10;
    }
    let used = digits.iter().rposition(|&d| d != b'0').map_or(0, |i| i + 1);
    f.write_str(".")?;
    // Every byte is an ASCII digit.
    f.write_str(core::str::from_utf8(&digits[..used]).map_err(|_| fmt::Error)?)
}

impl fmt::Display for Formatted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let style = self.format.style;
        let split = self.split();
        match style {
            Style::Clock => {
                let nanos = split.amount(Unit::Millisecond) * 1_000_000
                    + split.amount(Unit::Microsecond) * 1_000
                    + split.amount(Unit::Nanosecond);
                write!(
                    f,
                    "{:02}:{:02}:{:02}",
                    split.amount(Unit::Hour),
                    split.amount(Unit::Minute),
                    split.amount(Unit::Second)
                )?;
                write_fraction(f, nanos)
            }
            Style::Iso => {
                let nanos = split.amount(Unit::Millisecond) * 1_000_000
                    + split.amount(Unit::Microsecond) * 1_000
                    + split.amount(Unit::Nanosecond);
                let (days, hours) = (split.amount(Unit::Day), split.amount(Unit::Hour));
                let (minutes, seconds) = (split.amount(Unit::Minute), split.amount(Unit::Second));
                if days + hours + minutes + seconds + nanos == 0 {
                    return f.write_str("PT0S");
                }
                f.write_str("P")?;
                if days > 0 {
                    write!(f, "{days}D")?;
                }
                if hours + minutes + seconds + nanos > 0 {
                    f.write_str("T")?;
                }
                if hours > 0 {
                    write!(f, "{hours}H")?;
                }
                if minutes > 0 {
                    write!(f, "{minutes}M")?;
                }
                if seconds + nanos > 0 {
                    write!(f, "{seconds}")?;
                    write_fraction(f, nanos)?;
                    f.write_str("S")?;
                }
                Ok(())
            }
            _ => {
                let mut started = false;
                for i in 0..split.len {
                    let amount = split.amounts[i];
                    if amount == 0 {
                        continue;
                    }
                    if started && style != Style::Compact {
                        f.write_str(" ")?;
                    }
                    write!(f, "{amount}")?;
                    f.write_str(name(style, split.units[i], amount))?;
                    started = true;
                }
                if !started {
                    // Nothing to show: zero, in the smallest unit if that is a second or more.
                    let unit = if split.len > 0 && split.units[split.len - 1] >= Unit::Second {
                        split.units[split.len - 1]
                    } else {
                        Unit::Second
                    };
                    f.write_str("0")?;
                    f.write_str(name(style, unit, 0))?;
                }
                Ok(())
            }
        }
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
    fn test_parse_spans_separators_and_names() {
        assert_eq!(parse("1h30m"), secs(5400));
        assert_eq!(parse("1h, 30m"), secs(5400));
        assert_eq!(parse("1h and 30m"), secs(5400));
        assert_eq!(parse("1h, and 30m"), secs(5400));
        assert_eq!(parse("1h and30m"), secs(5400));
        assert_eq!(parse("1 hour 30 minutes"), secs(5400));
        assert_eq!(parse("500 milliseconds"), Ok(Duration::from_millis(500)));
        assert_eq!(parse("2 microseconds"), Ok(Duration::from_micros(2)));
        assert_eq!(parse("1 nanosecond"), Ok(Duration::from_nanos(1)));
        assert_eq!(parse("3μs"), Ok(Duration::from_micros(3)));
        assert_eq!(parse("3µs"), Ok(Duration::from_micros(3)));
        assert_eq!(parse("2mo"), Ok(Duration::from_secs(2 * 2_630_016)));
    }

    #[test]
    fn test_parse_fractions_are_exact_for_every_unit() {
        assert_eq!(parse("0.0001h"), Ok(Duration::from_millis(360)));
        assert_eq!(parse(".5s"), Ok(Duration::from_millis(500)));
        assert_eq!(parse("0.5d"), secs(43_200));
        assert_eq!(parse("1.5ms"), Ok(Duration::from_micros(1500)));
        assert_eq!(parse("1.50000s"), Ok(Duration::from_millis(1500)));
        assert_eq!(parse("0.5ns"), Err(Error::NumberOverflow));
        assert_eq!(parse("0.0000000001s"), Err(Error::NumberOverflow));
        // More digits than any exact value can have.
        assert_eq!(
            parse(&alloc::format!("0.{}1s", "0".repeat(60))),
            Err(Error::NumberOverflow)
        );
        assert_eq!(
            parse(&alloc::format!("1.5{}s", "0".repeat(60))),
            Ok(Duration::from_millis(1500))
        );
    }

    #[test]
    fn test_parse_rejects_what_the_root_parser_only_tolerates() {
        assert_eq!(
            parse("1 2h"),
            Err(Error::UnknownUnit {
                start: 2,
                end: 2,
                unit: String::new(),
                value: 1
            })
        );
        assert!(parse("1. 5s").is_err());
        assert!(parse("1h,").is_err());
        assert!(parse("1h and").is_err());
        assert!(parse("1h,, 2m").is_err());
        assert!(parse("1h and and 2m").is_err());
        assert_eq!(parse("-1s"), Err(Error::InvalidCharacter(0)));
        assert_eq!(parse("+1s"), Err(Error::InvalidCharacter(0)));
        assert_eq!(parse(""), Err(Error::Empty));
        assert_eq!(parse("  \t"), Err(Error::Empty));
    }

    #[test]
    fn test_parse_bare_numbers() {
        assert_eq!(parse("0"), secs(0));
        assert!(parse("90").is_err());
        let seconds = Parser::new().bare_unit(Unit::Second);
        assert_eq!(seconds.parse("90"), secs(90));
        assert_eq!(seconds.parse("1.5"), Ok(Duration::from_millis(1500)));
        assert!(seconds.parse("1h 30").is_err());
        let millis = Parser::new().bare_unit(Unit::Millisecond);
        assert_eq!(millis.parse("250"), Ok(Duration::from_millis(250)));
    }

    #[test]
    fn test_parse_iso_8601() {
        assert_eq!(parse("PT1H30M"), secs(5400));
        assert_eq!(parse("pt1h30m"), secs(5400));
        assert_eq!(parse("P1DT12H"), secs(129_600));
        assert_eq!(parse("P2W"), secs(1_209_600));
        assert_eq!(parse("PT0.5S"), Ok(Duration::from_millis(500)));
        assert_eq!(parse("PT0,5S"), Ok(Duration::from_millis(500)));
        assert_eq!(parse("P1Y"), secs(31_557_600));
        assert_eq!(parse("P1M"), secs(2_630_016));
        assert_eq!(parse("PT1M"), secs(60));
        assert_eq!(
            Parser::new().calendar(Calendar::Days).parse("P1Y1M"),
            secs(395 * 86_400)
        );
        for bad in [
            "P", "PT", "P1DT", "P1H", "PT1D", "P1D1Y", "PT1M1H", "P1", "PT1", "P1DD", "-P1D",
            "P1D T1H",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn test_parse_clock() {
        assert_eq!(parse("1:30:00"), secs(5400));
        assert_eq!(parse("01:30:00"), secs(5400));
        assert_eq!(parse("100:00:01"), secs(360_001));
        assert_eq!(parse("0:00:00.25"), Ok(Duration::from_millis(250)));
        assert_eq!(parse("00:00:00.000000001"), Ok(Duration::from_nanos(1)));
        for bad in [
            "1:30",
            "1:3:00",
            "1:30:0",
            "1:60:00",
            "1:00:60",
            "1:30:00.",
            "1:30:00x",
            "1:30:00.0000000001",
            ":30:00",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn test_parse_extremes() {
        assert_eq!(
            parse("18446744073709551615s 999999999ns"),
            Ok(Duration::MAX)
        );
        assert_eq!(
            parse("18446744073709551615s 1000000000ns"),
            Err(Error::NumberOverflow)
        );
        assert_eq!(parse("18446744073709551616s"), Err(Error::NumberOverflow));
        assert_eq!(parse("18446744073709551615y"), Err(Error::NumberOverflow));
        assert_eq!(parse("584542046091y"), Err(Error::NumberOverflow));
    }

    fn show(format: Format, secs: u64, nanos: u32) -> String {
        format.display(Duration::new(secs, nanos)).to_string()
    }

    #[test]
    fn test_format_default_is_the_root_text() {
        for value in [
            Duration::ZERO,
            Duration::from_nanos(1),
            Duration::from_nanos(1_001_001),
            Duration::from_secs(59),
            Duration::from_secs(5400),
            Duration::new(99_999_999, 999_999_999),
            Duration::MAX,
        ] {
            assert_eq!(
                Format::new().display(value).to_string(),
                crate::format_duration(value).to_string()
            );
        }
    }

    #[test]
    fn test_format_limits_and_rounding() {
        let f = Format::new();
        assert_eq!(show(f.max_units(1), 5025, 0), "1h");
        assert_eq!(show(f.max_units(2), 5025, 0), "1h 23m");
        // A zero in between still counts as a unit.
        assert_eq!(show(f.max_units(2), 3605, 0), "1h");
        assert_eq!(show(f.smallest(Unit::Minute), 5025, 0), "1h 23m");
        assert_eq!(
            show(f.smallest(Unit::Minute).round(Round::Nearest), 5039, 0),
            "1h 24m"
        );
        assert_eq!(
            show(f.smallest(Unit::Minute).round(Round::Nearest), 5009, 0),
            "1h 23m"
        );
        assert_eq!(
            show(f.smallest(Unit::Minute).round(Round::Nearest), 5010, 0),
            "1h 24m"
        );
        assert_eq!(
            show(f.smallest(Unit::Minute).round(Round::Up), 5001, 0),
            "1h 24m"
        );
        assert_eq!(
            show(f.smallest(Unit::Minute).round(Round::Up), 5040, 0),
            "1h 24m"
        );
        // The carry goes all the way up.
        assert_eq!(
            show(f.smallest(Unit::Minute).round(Round::Nearest), 3599, 0),
            "1h"
        );
        assert_eq!(
            show(f.max_units(1).round(Round::Nearest), 86_399, 0),
            "1day"
        );
        assert_eq!(show(f.max_units(1).round(Round::Up), 3601, 0), "2h");
        // Rounding to nothing is zero in the smallest unit.
        assert_eq!(show(f.smallest(Unit::Minute), 20, 0), "0m");
        assert_eq!(show(f.smallest(Unit::Second), 0, 400_000_000), "0s");
        assert_eq!(
            show(
                f.smallest(Unit::Second).round(Round::Nearest),
                0,
                600_000_000
            ),
            "1s"
        );
        assert_eq!(show(f.smallest(Unit::Millisecond), 0, 0), "0s");
        assert_eq!(show(f.largest(Unit::Hour), 90_000, 0), "25h");
        assert_eq!(show(f.largest(Unit::Minute), 7_261, 0), "121m 1s");
        assert_eq!(
            show(f.largest(Unit::Week), 1_300_000, 0),
            "2weeks 1day 1h 6m 40s"
        );
        assert_eq!(
            show(
                f.largest(Unit::Month).calendar(Calendar::Days),
                40 * 86_400,
                0
            ),
            "1month 10days"
        );
        assert_eq!(show(f.calendar(Calendar::Days), 365 * 86_400, 0), "1year");
        // Smaller than the largest means the largest is raised.
        assert_eq!(
            show(f.largest(Unit::Second).smallest(Unit::Hour), 7_300, 0),
            "2h"
        );
    }

    #[test]
    fn test_format_styles() {
        let (secs, nanos) = (2 * 86_400 + 3 * 3600 + 4 * 60 + 5, 6_007_008);
        let micro = if cfg!(feature = "mu") { "µs" } else { "us" };
        assert_eq!(
            show(Format::new(), secs, nanos),
            alloc::format!("2days 3h 4m 5s 6ms 7{micro} 8ns")
        );
        assert_eq!(
            show(Format::new().style(Style::Compact), secs, nanos),
            alloc::format!("2d3h4m5s6ms7{micro}8ns")
        );
        assert_eq!(
            show(Format::new().style(Style::Long), secs, nanos),
            "2 days 3 hours 4 minutes 5 seconds 6 milliseconds 7 microseconds 8 nanoseconds"
        );
        assert_eq!(
            show(Format::new().style(Style::Long), 61, 0),
            "1 minute 1 second"
        );
        assert_eq!(show(Format::new().style(Style::Long), 0, 0), "0 seconds");
        assert_eq!(show(Format::new().style(Style::Compact), 0, 0), "0s");
        assert_eq!(
            show(
                Format::new().style(Style::Compact),
                31_557_600 + 2_630_016,
                0
            ),
            "1y1mo"
        );
        assert_eq!(
            show(Format::new().style(Style::Iso), secs, nanos),
            "P2DT3H4M5.006007008S"
        );
        assert_eq!(show(Format::new().style(Style::Iso), 0, 0), "PT0S");
        assert_eq!(show(Format::new().style(Style::Iso), 86_400, 0), "P1D");
        assert_eq!(
            show(Format::new().style(Style::Iso), 0, 500_000_000),
            "PT0.5S"
        );
        assert_eq!(
            show(
                Format::new().style(Style::Iso).largest(Unit::Hour),
                90_000,
                0
            ),
            "PT25H"
        );
        assert_eq!(
            show(Format::new().style(Style::Iso), 31_557_600, 0),
            "P365DT6H"
        );
        assert_eq!(show(Format::new().style(Style::Clock), 0, 0), "00:00:00");
        assert_eq!(
            show(Format::new().style(Style::Clock), secs, nanos),
            "51:04:05.006007008"
        );
        assert_eq!(
            show(Format::new().style(Style::Clock), 360_000, 250_000_000),
            "100:00:00.25"
        );
        assert_eq!(
            show(
                Format::new()
                    .style(Style::Clock)
                    .smallest(Unit::Second)
                    .round(Round::Nearest),
                59,
                600_000_000
            ),
            "00:01:00"
        );
        assert_eq!(
            show(
                Format::new()
                    .style(Style::Clock)
                    .smallest(Unit::Millisecond),
                1,
                999_900_000
            ),
            "00:00:01.999"
        );
    }

    #[test]
    fn test_format_output_parses_back() {
        let values = [
            Duration::ZERO,
            Duration::from_nanos(1),
            Duration::new(86_399, 999_999_999),
            Duration::new(31_557_600 * 3 + 2_630_016 * 5 + 86_400 * 9 + 3_661, 1_001),
            Duration::MAX,
        ];
        for style in [
            Style::Short,
            Style::Compact,
            Style::Long,
            Style::Clock,
            Style::Iso,
        ] {
            for calendar in [Calendar::Mean, Calendar::Days] {
                let format = Format::new().style(style).calendar(calendar);
                for value in values {
                    let text = format.display(value).to_string();
                    let parsed = Parser::new().calendar(calendar).parse(&text);
                    assert_eq!(parsed, Ok(value), "{style:?} {text}");
                }
            }
        }
    }
}
