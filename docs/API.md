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
- [Durations](#durations)
  - [`parse_duration`](#parse_duration)
  - [`format_duration`](#format_duration)
  - [`DurationError`](#durationerror)
  - [`Duration`](#duration)
- [Timestamps](#timestamps)
  - [`parse_rfc3339` and `parse_rfc3339_weak`](#parse_rfc3339-and-parse_rfc3339_weak)
  - [`format_rfc3339` family](#format_rfc3339-family)
  - [`TimestampError`](#timestamperror)
  - [`Timestamp`](#timestamp)
- [`serde` module](#serde-module)
- [`VERSION`](#version)

## Features

| Feature | Default | Adds |
|---|---|---|
| `std` | yes | Timestamps. Without it the crate is `no_std` with `alloc`, durations only. |
| `serde` | no | The `awhile::serde` module. The only dependency the crate can have. |
| `mu` | no | Microseconds are formatted as `µs` instead of `us`. |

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

`FormattedDuration` implements `Display`. The output uses `year`, `month` and `day` (with a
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
`Hash`, `Default`. Use it where a library asks for `FromStr`, such as a `clap` argument.

```rust
let timeout: awhile::Duration = "90s".parse().unwrap();
assert_eq!(timeout.as_secs(), 90);
assert_eq!(timeout.to_string(), "1m 30s");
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
pub enum TimestampError {
    OutOfRange(usize),    // a field outside its range; offset of the field
    InvalidDigit(usize),  // a digit was expected here
    InvalidFormat(usize), // too short, missing separator, or unsupported time zone
}
```

```rust
use awhile::TimestampError;

let error = awhile::parse_rfc3339("2018-13-14T00:28:07Z").unwrap_err();
assert_eq!(error, TimestampError::OutOfRange(5));
assert_eq!(error.to_string(), "numeric component is out of range at 5");
```

### `Timestamp`

A `SystemTime` with `FromStr` (as `parse_rfc3339_weak`), `Display` (as `format_rfc3339`),
`Deref`, `AsRef`, `From` in both directions, and `Debug`, `Clone`, `Copy`, `Eq`, `Ord`, `Hash`.

```rust
let at: awhile::Timestamp = "2018-02-16 00:31:37".parse().unwrap();
assert_eq!(at.to_string(), "2018-02-16T00:31:37Z");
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

## `VERSION`

```rust,ignore
pub const VERSION: &str
```

The crate version.
