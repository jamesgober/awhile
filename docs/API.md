<h1 align="center">
    <img width="99" alt="Rust logo" src="https://raw.githubusercontent.com/jamesgober/rust-collection/72baabd71f00e14aa9184efcb16fa3deddda3a0a/assets/rust-logo.svg">
    <br><b>awhile</b><br>
    <sub><sup>API REFERENCE</sup></sub>
</h1>
<div align="center">
    <sup>
        <a href="../README.md" title="Project Home"><b>HOME</b></a>
        <span>&nbsp;│&nbsp;</span>
        <a href="./README.md" title="Documentation"><b>DOCS</b></a>
        <span>&nbsp;│&nbsp;</span>
        <span>API</span>
    </sup>
</div>
<br>

## Table of contents

- [Features](#features)
- [Which function to use](#which-function-to-use)
- [Durations](#durations)
  - [`parse_duration`](#parse_duration)
  - [`format_duration`](#format_duration)
  - [`DurationError`](#durationerror)
  - [`Duration`](#duration)
- [`awhile::duration`](#awhileduration)
  - [`duration::parse` and `Parser`](#durationparse-and-parser)
  - [`Format`](#format)
  - [`Unit`, `Calendar`, `Style`, `Round`](#unit-calendar-style-round)
- [Timestamps](#timestamps)
  - [`parse_rfc3339` and `parse_rfc3339_weak`](#parse_rfc3339-and-parse_rfc3339_weak)
  - [`format_rfc3339` family](#format_rfc3339-family)
  - [`TimestampError`](#timestamperror)
  - [`Timestamp`](#timestamp)
- [`awhile::timestamp`](#awhiletimestamp)
  - [`timestamp::parse` and `parse_with_offset`](#timestampparse-and-parse_with_offset)
  - [`timestamp::Format` and `Offset`](#timestampformat-and-offset)
- [`serde` module](#serde-module)
  - [`serde::extended`](#serdeextended)
- [`VERSION`](#version)

## Features

| Feature | Default | Adds |
|---|---|---|
| `std` | yes | Timestamps. Without it the crate is `no_std` with `alloc`, durations only. |
| `serde` | no | The `awhile::serde` module. The only dependency the crate can have. |
| `mu` | no | Microseconds are formatted as `µs` instead of `us`. |

## Which function to use

The functions at the crate root are `humantime`'s. They read exactly what `humantime` 2.4 reads,
write exactly what it writes, and keep its quirks, so existing input keeps its meaning. Use them
when you are moving over from `humantime`, or when stored text has to keep loading.

The `awhile::duration` and `awhile::timestamp` modules are for new code. They read more forms,
refuse the sloppy ones, and let you choose what is written.

| You want | Use |
|---|---|
| The same text and behaviour as `humantime` | `parse_duration`, `format_duration`, `parse_rfc3339`, `format_rfc3339` |
| `PT1H30M`, `1:30:00`, `1 hour and 30 minutes`, or `0.0001h` | `duration::parse` |
| A bare `90` read as seconds, or a month of 30 days | `duration::Parser` |
| `3h 25m` instead of `3h 25m 41s 120ms`, or `01:30:00`, or `PT1H30M` | `duration::Format` |
| `+05:30` and other offsets, dates before 1970 | `timestamp::parse`, `timestamp::Format` |
| A field in a config file | `#[serde(with = "awhile::serde")]`, or `awhile::serde::extended` for the wider forms |

## Durations

### `parse_duration`

```rust,ignore
pub fn parse_duration(s: &str) -> Result<core::time::Duration, DurationError>
```

One or more spans, each a number and a unit, added together. Spans may come in any order, repeat,
and be written with or without spaces. A decimal fraction is allowed if the result is exact.
The string `0` is also accepted.

| Units | Length |
|---|---|
| `nanos`, `nsec`, `ns` | nanosecond |
| `usec`, `us`, `µs` | microsecond |
| `millis`, `msec`, `ms` | millisecond |
| `seconds`, `second`, `secs`, `sec`, `s` | second |
| `minutes`, `minute`, `mins`, `min`, `m` | 60 s |
| `hours`, `hour`, `hrs`, `hr`, `h` | 3600 s |
| `days`, `day`, `d` | 86 400 s |
| `weeks`, `week`, `wks`, `wk`, `w` | 7 days |
| `months`, `month`, `M` | 2 630 016 s (30.44 days) |
| `years`, `year`, `yrs`, `yr`, `y` | 31 557 600 s (365.25 days) |

Units are case sensitive: `M` is months and `m` is minutes.

Two rules come from humantime and are kept so existing input keeps its meaning:

- Whitespace inside a number is ignored: `1 000ms` is one second.
- A fraction of an hour or longer must come out to whole seconds: `0.5h` is accepted,
  `0.0001h` (0.36 s) is not.

```rust
use std::time::Duration;
use awhile::parse_duration;

assert_eq!(parse_duration("2days 4h"), Ok(Duration::from_secs(187_200)));
assert_eq!(parse_duration("1.5s"), Ok(Duration::from_millis(1500)));
assert_eq!(parse_duration("1m1m"), Ok(Duration::from_secs(120)));
```

### `format_duration`

```rust,ignore
pub fn format_duration(val: core::time::Duration) -> FormattedDuration
impl FormattedDuration { pub fn get_ref(&self) -> &core::time::Duration }
```

`FormattedDuration` implements `Display`, and `Debug`, `Clone`, `Copy`, `Eq`, `Ord`, `Hash` and
`Default`. The output uses `year`, `month` and `day` (with a
plural `s`), then `h`, `m`, `s`, `ms`, `us`, `ns`, and leaves out zero parts. Zero is `0s`.
The output always parses back to the same value. Writing it does not allocate.

```rust
use std::time::Duration;

let text = awhile::format_duration(Duration::from_secs(90_061)).to_string();
assert_eq!(text, "1day 1h 1m 1s");
```

### `DurationError`

```rust,ignore
pub enum DurationError {
    InvalidCharacter(usize),
    NumberExpected(usize),
    UnknownUnit { start: usize, end: usize, unit: String, value: u64 },
    NumberOverflow,
    Empty,
}
```

Same variants as `humantime::DurationError`. Positions are byte offsets into the input.
`NumberOverflow` covers both values too large for a `Duration` and fractions that cannot be held
exactly.

```rust
use awhile::{DurationError, parse_duration};

assert_eq!(parse_duration("1h-"), Err(DurationError::InvalidCharacter(2)));
assert_eq!(parse_duration("  x"), Err(DurationError::NumberExpected(2)));
assert_eq!(parse_duration("0.5ns"), Err(DurationError::NumberOverflow));
assert_eq!(parse_duration(""), Err(DurationError::Empty));
```

### `Duration`

```rust,ignore
pub struct Duration(/* core::time::Duration */);
impl Duration { pub const fn new(value: core::time::Duration) -> Self }
```

`FromStr` (as `parse_duration`), `Display` (as `format_duration`), `Deref` and `AsRef` to
`core::time::Duration`, `From` in both directions, and `Debug`, `Clone`, `Copy`, `Eq`, `Ord`,
`Hash`, `Default`. Use it where a library asks for `FromStr`, such as a `clap` argument. With the
`serde` feature it also implements `Serialize` and `Deserialize`, in the same text, with no
attribute.

```rust
let timeout: awhile::Duration = "90s".parse().unwrap();
assert_eq!(timeout.as_secs(), 90);
assert_eq!(timeout.to_string(), "1m 30s");
```

## `awhile::duration`

Always available, with or without `std`.

### `duration::parse` and `Parser`

```rust,ignore
pub fn parse(input: &str) -> Result<core::time::Duration, DurationError>
pub struct Parser { /* calendar, bare unit */ }
impl Parser {
    pub const fn new() -> Self
    pub const fn calendar(self, calendar: Calendar) -> Self
    pub const fn bare_unit(self, unit: Unit) -> Self
    pub fn parse(&self, input: &str) -> Result<core::time::Duration, DurationError>
}
```

`parse(input)` is `Parser::new().parse(input)`. It reads three forms:

**Spans**, such as `1h 30m`, `90 minutes` or `1 hour and 30 minutes`. This is everything
`parse_duration` reads, with these changes:

- More unit names: `nanosecond(s)`, `microsecond(s)`, `millisecond(s)`, `mo` and `mos` for months,
  and `μs` (Greek mu) next to `µs` (micro sign).
- Spans can be separated by spaces, a comma, or the word `and`, or run together (`1h30m`). A
  trailing separator is an error.
- A number is digits with an optional fraction: `1.5`, `.5`. Spaces inside a number are an error,
  so `1 2h` is not twelve hours.
- A fraction of any unit is read if it comes to a whole number of nanoseconds: `0.0001h` is
  360 ms. `0.5ns` is an error.
- Signs are not accepted. A `Duration` cannot be negative.

**ISO 8601**: `PT1H30M`, `P1DT12H`, `P2W`, `PT0.5S`. Letters may be lower case. `Y` and `M` before
the `T` are a year and a month, as set by the calendar. The parts go in the order the standard
gives and each appears once.

**Clock**: `1:30:00`, `01:30:00.25`. Hours of any length, then minutes and seconds of two digits,
each below 60.

`Parser` has two options:

| Option | Default | Effect |
|---|---|---|
| `calendar` | `Calendar::Mean` | A month is 30.44 days and a year 365.25 (as `humantime`), or with `Calendar::Days` 30 and 365 whole days |
| `bare_unit` | none | A lone number such as `90` is that many of the unit. Only the whole input can be a lone number, so `1h 30` is still an error. `0` is always accepted. |

Errors are `DurationError`, the same type as for `parse_duration`. A value that does not fit a
`Duration` is `NumberOverflow`.

```rust
use std::time::Duration;
use awhile::duration::{self, Calendar, Parser, Unit};

assert_eq!(duration::parse("PT1H30M"), Ok(Duration::from_secs(5400)));
assert_eq!(duration::parse("1:30:00"), Ok(Duration::from_secs(5400)));
assert_eq!(duration::parse("2h, 30min"), Ok(Duration::from_secs(9000)));
assert_eq!(duration::parse("0.0001h"), Ok(Duration::from_millis(360)));
assert!(duration::parse("1 2h").is_err());

let parser = Parser::new().calendar(Calendar::Days).bare_unit(Unit::Second);
assert_eq!(parser.parse("90"), Ok(Duration::from_secs(90)));
assert_eq!(parser.parse("1y"), Ok(Duration::from_secs(365 * 86_400)));
```

### `Format`

```rust,ignore
pub struct Format { /* style, calendar, largest, smallest, max_units, round */ }
impl Format {
    pub const fn new() -> Self
    pub const fn style(self, style: Style) -> Self
    pub const fn calendar(self, calendar: Calendar) -> Self
    pub const fn largest(self, unit: Unit) -> Self
    pub const fn smallest(self, unit: Unit) -> Self
    pub const fn max_units(self, count: usize) -> Self
    pub const fn round(self, round: Round) -> Self
    pub const fn display(self, value: core::time::Duration) -> Formatted
}
```

`Formatted` implements `Display`. Writing does not allocate. With no options set, the text is
what `format_duration` writes.

| Option | Default | Effect |
|---|---|---|
| `style` | `Short` | See [`Style`](#unit-calendar-style-round) |
| `largest` | years | The longest unit written. Anything longer is written in this unit: with `Unit::Hour`, three days is `72h`. |
| `smallest` | nanoseconds | The shortest unit written. Anything shorter is dropped or rounded. |
| `max_units` | 0, no limit | The most units written, counting from the first that is not zero. A zero in between still counts: `1h 0m 5s` limited to two is `1h`. |
| `round` | `Down` | What to do with what is left over: drop it, round to the nearest (half rounds up), or round up |
| `calendar` | `Mean` | How long a month and a year are |

If `smallest` is longer than `largest`, `largest` is raised to match. Weeks are written only when
they are the largest or the smallest unit. A duration that rounds to nothing is written as zero in
the smallest unit if that is a second or longer, and as `0s` otherwise. Rounding up carries
(`59m 40s` to the minute is `1h`) and stops at the longest `Duration`, so the text always reads
back. Months and years are mean lengths, so a carry into them is approximate.

`Clock` and `Iso` never write months or years, and write the sub-second part as a fraction of the
seconds, with no trailing zeros. `Clock` always writes hours, minutes and seconds, so it ignores
`largest` and `max_units`, and a `smallest` longer than a second counts as a second. `Iso` writes days
at most.

```rust
use std::time::Duration;
use awhile::duration::{Format, Round, Style, Unit};

let took = Duration::new(5_025, 600_000_000);
assert_eq!(Format::new().display(took).to_string(), "1h 23m 45s 600ms");
assert_eq!(Format::new().max_units(2).display(took).to_string(), "1h 23m");

let to_minute = Format::new().smallest(Unit::Minute).round(Round::Nearest);
assert_eq!(to_minute.display(took).to_string(), "1h 24m");

let long = Format::new().style(Style::Long).smallest(Unit::Second);
assert_eq!(long.display(took).to_string(), "1 hour 23 minutes 45 seconds");
assert_eq!(Format::new().style(Style::Iso).display(took).to_string(), "PT1H23M45.6S");
assert_eq!(Format::new().style(Style::Clock).display(took).to_string(), "01:23:45.6");
```

### `Unit`, `Calendar`, `Style`, `Round`

```rust,ignore
pub enum Unit { Nanosecond, Microsecond, Millisecond, Second, Minute, Hour, Day, Week, Month, Year }
#[non_exhaustive] pub enum Calendar { Mean, Days }
#[non_exhaustive] pub enum Style { Short, Compact, Long, Clock, Iso }
#[non_exhaustive] pub enum Round { Down, Nearest, Up }
```

`Unit` is ordered from shortest to longest, so `Unit::Hour < Unit::Day`.

| `Style` | Example | Notes |
|---|---|---|
| `Short` | `2days 3h 4m` | The `humantime` text. `µs` with the `mu` feature. |
| `Compact` | `2d3h4m` | No spaces. Months are `mo`, so `humantime` does not read it. |
| `Long` | `2 days 3 hours 4 minutes` | Singular for one |
| `Clock` | `51:04:05.25` | Hours, minutes, seconds |
| `Iso` | `P2DT3H4M5.25S` | ISO 8601, days at most. Zero is `PT0S`. |

What `Format` writes with no rounding is read back by `duration::parse` to the same value, in every
style, when the parser has the same calendar. The one exception is a number above 2^64, which the
parser refuses: a duration longer than about 584 years written in nanoseconds
(`largest(Unit::Nanosecond)`), 584 000 years in microseconds, or 584 million years in milliseconds.

```rust
use std::time::Duration;
use awhile::duration::{self, Format, Style};

let value = Duration::new(183_845, 250_000_000);
for style in [Style::Short, Style::Compact, Style::Long, Style::Clock, Style::Iso] {
    let text = Format::new().style(style).display(value).to_string();
    assert_eq!(duration::parse(&text), Ok(value));
}
```

## Timestamps

Needs the `std` feature. UTC only.

### `parse_rfc3339` and `parse_rfc3339_weak`

```rust,ignore
pub fn parse_rfc3339(s: &str) -> Result<std::time::SystemTime, TimestampError>
pub fn parse_rfc3339_weak(s: &str) -> Result<std::time::SystemTime, TimestampError>
```

| | `parse_rfc3339` | `parse_rfc3339_weak` |
|---|---|---|
| Date and time separator | `T` | `T` or space |
| Time zone | `Z` or `+00:00`, required | `Z`, `+00:00`, or nothing |
| Fraction | optional, any length, cut to nanoseconds | same |

Years run from 1970 to 9999. A leap second (`:60`) is read as `:59`. Like humantime, a decimal
point with no digits after it is accepted.

```rust
let strict = awhile::parse_rfc3339("2018-02-14T00:28:07.5Z").unwrap();
let weak = awhile::parse_rfc3339_weak("2018-02-14 00:28:07.5").unwrap();
assert_eq!(strict, weak);
assert!(awhile::parse_rfc3339_weak("2018-02-14 00:28:07.5+05:30").is_err());
```

### `format_rfc3339` family

```rust,ignore
pub fn format_rfc3339(t: SystemTime) -> Rfc3339Timestamp         // fraction only if not zero (9 digits)
pub fn format_rfc3339_seconds(t: SystemTime) -> Rfc3339Timestamp // no fraction
pub fn format_rfc3339_millis(t: SystemTime) -> Rfc3339Timestamp  // 3 digits
pub fn format_rfc3339_micros(t: SystemTime) -> Rfc3339Timestamp  // 6 digits
pub fn format_rfc3339_nanos(t: SystemTime) -> Rfc3339Timestamp   // 9 digits
impl Rfc3339Timestamp { pub fn get_ref(&self) -> &SystemTime }
```

Extra precision is cut off, not rounded. A time before 1970 or after the year 9999 displays as
`out-of-range`, which the parsers reject. Writing does not allocate.

```rust
use std::time::{Duration, UNIX_EPOCH};

let t = UNIX_EPOCH + Duration::from_millis(1_500);
assert_eq!(awhile::format_rfc3339_seconds(t).to_string(), "1970-01-01T00:00:01Z");
assert_eq!(awhile::format_rfc3339_micros(t).to_string(), "1970-01-01T00:00:01.500000Z");
```

### `TimestampError`

```rust,ignore
#[non_exhaustive]
pub enum TimestampError {
    OutOfRange(usize),    // a field outside its range; offset of the field
    InvalidDigit(usize),  // a digit was expected here
    InvalidFormat(usize), // too short, missing separator, or unsupported time zone
}
```

A `match` needs a catch-all arm, because variants may be added. `awhile::timestamp` returns the
same type.

```rust
use awhile::TimestampError;

let error = awhile::parse_rfc3339("2018-13-14T00:28:07Z").unwrap_err();
assert_eq!(error, TimestampError::OutOfRange(5));
assert_eq!(error.to_string(), "numeric component is out of range at 5");
```

### `Timestamp`

A `SystemTime` with `FromStr` (as `parse_rfc3339_weak`), `Display` (as `format_rfc3339`),
`Deref`, `AsRef`, `From` in both directions, and `Debug`, `Clone`, `Copy`, `Eq`, `Ord`, `Hash`.
`Timestamp::new` is a `const fn`. With the `serde` feature it implements `Serialize` and
`Deserialize` in the same text.

```rust
let at: awhile::Timestamp = "2018-02-16 00:31:37".parse().unwrap();
assert_eq!(at.to_string(), "2018-02-16T00:31:37Z");
```

## `awhile::timestamp`

Needs the `std` feature. RFC 3339 as the RFC writes it.

### `timestamp::parse` and `parse_with_offset`

```rust,ignore
pub fn parse(s: &str) -> Result<std::time::SystemTime, TimestampError>
pub fn parse_with_offset(s: &str) -> Result<(std::time::SystemTime, Offset), TimestampError>
```

The text is `YYYY-MM-DDThh:mm:ss`, an optional fraction, and a zone.

- The zone is required: `Z`, `z`, or an offset of the form `+hh:mm` or `-hh:mm`. The offset is
  applied, so `2018-02-14T05:58:07+05:30` is the instant `2018-02-14T00:28:07Z`. Nothing may follow
  the zone. `-00:00` means UTC with an unknown local offset and is read as UTC.
- `T` may also be `t` or a space.
- The fraction has at least one digit and any number of them. Digits past nanoseconds are dropped.
- Years are 0000 to 9999 as written, so `9999-12-31T23:59:59-08:00` is accepted. Dates before 1970 work where the platform's `SystemTime` can
  hold them (see [PLATFORM-NOTES.md](./PLATFORM-NOTES.md)). Otherwise the error is `OutOfRange(0)`.
- A leap second (`:60`) is accepted only as the last second of a UTC day at the end of June or
  December, and is read as `:59`.

`parse_with_offset` also returns the offset the text was written with.

```rust
use std::time::{Duration, UNIX_EPOCH};
use awhile::timestamp::{self, Offset};

let at = timestamp::parse("2018-02-14T05:58:07+05:30").unwrap();
assert_eq!(at, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
assert!(timestamp::parse("2018-02-14T00:28:07").is_err()); // no zone
assert!(timestamp::parse("2018-02-14T00:28:60Z").is_err()); // not a leap second

let (_, offset) = timestamp::parse_with_offset("2018-02-14T05:58:07+05:30").unwrap();
assert_eq!(offset, Offset::from_minutes(330).unwrap());
```

### `timestamp::Format` and `Offset`

```rust,ignore
pub struct Offset(/* minutes east of UTC */);
impl Offset {
    pub const UTC: Offset;
    pub const fn from_minutes(minutes: i16) -> Option<Offset>   // None if a day or more
    pub const fn minutes(self) -> i16
}

pub struct Format { /* precision, offset */ }
impl Format {
    pub const fn new() -> Self
    pub const fn precision(self, precision: Precision) -> Self
    pub const fn offset(self, offset: Offset) -> Self
    pub fn display(self, time: SystemTime) -> Result<Formatted, TimestampError>
}
#[non_exhaustive] pub enum Precision { Smart, Seconds, Millis, Micros, Nanos }
```

`Formatted` implements `Display`; writing does not allocate. The defaults are UTC and
`Precision::Smart`, which writes no fraction when it is zero and nine digits otherwise: the text
`format_rfc3339` writes. Extra digits are cut, not rounded.

`display` returns `OutOfRange(0)` when the date, as seen from the offset, is outside 0000 to 9999.
Nothing is written for a time that cannot be written, and `Display` never panics.

```rust
use std::time::{Duration, UNIX_EPOCH};
use awhile::timestamp::{Format, Offset, Precision};

let at = UNIX_EPOCH + Duration::new(1_518_568_087, 133_000_000);
let pacific = Offset::from_minutes(-480).unwrap();
let text = Format::new().precision(Precision::Millis).offset(pacific).display(at).unwrap();
assert_eq!(text.to_string(), "2018-02-13T16:28:07.133-08:00");

let before = UNIX_EPOCH - Duration::from_secs(1);
assert_eq!(Format::new().display(before).unwrap().to_string(), "1969-12-31T23:59:59Z");
```

## `serde` module

Needs the `serde` feature. Values are strings in the forms above. Supported types: `Duration`,
`Option<Duration>`, and with `std`, `SystemTime` and `Option<SystemTime>`.

| Item | Use |
|---|---|
| `serialize`, `deserialize` | `#[serde(with = "awhile::serde")]` |
| `option::serialize`, `option::deserialize` | `#[serde(with = "awhile::serde::option")]` |
| `Serde<T>` | Inside other types: `Vec<Serde<Duration>>`. Derefs to `T`; `into_inner`, `From<T>` |

An `Option` field also needs `#[serde(default)]` if the key may be missing. Deserializing errors
name the problem and its position. Serializing a time before 1970 or after 9999 is an error.

```rust
use std::time::Duration;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Config {
    #[serde(with = "awhile::serde")]
    timeout: Duration,
    #[serde(default, with = "awhile::serde")]
    retry: Option<Duration>,
}

let config: Config = serde_json::from_str(r#"{"timeout":"7d"}"#).unwrap();
assert_eq!(serde_json::to_string(&config).unwrap(), r#"{"timeout":"7days","retry":null}"#);
```

The text read is exactly what `parse_duration` and `parse_rfc3339_weak` read, which is what
`humantime-serde` reads.

### `serde::extended`

The same items (`serialize`, `deserialize`, `option`, `Serde<T>`), reading more: durations with
[`duration::parse`](#durationparse-and-parser) and timestamps with
[`timestamp::parse`](#timestampparse-and-parse_with_offset). What is written is the same as the plain
module writes, except that a `SystemTime` from the year 0 to 1969 can be written.

```rust
use std::time::{Duration, SystemTime};
use serde::Deserialize;

#[derive(Deserialize)]
struct Job {
    #[serde(with = "awhile::serde::extended")]
    every: Duration,
    #[serde(default, with = "awhile::serde::extended::option")]
    starts: Option<SystemTime>,
}

let job: Job = serde_json::from_str(
    r#"{"every": "PT1H30M", "starts": "2018-02-14T05:58:07+05:30"}"#,
).unwrap();
assert_eq!(job.every, Duration::from_secs(5400));
assert!(job.starts.is_some());
```

It is stricter where the full parsers are: `1 2h` is an error, and a timestamp needs its zone.
Use the plain module for values that already exist in files.

## `VERSION`

```rust,ignore
pub const VERSION: &str
```

The crate version.
