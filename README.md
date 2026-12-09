<h1 align="center">
    <img width="99" alt="Rust logo" src="https://raw.githubusercontent.com/jamesgober/rust-collection/72baabd71f00e14aa9184efcb16fa3deddda3a0a/assets/rust-logo.svg">
    <br>
    <b>awhile</b>
    <br>
    <sub>
        <sup>HUMAN-READABLE DURATIONS AND TIMESTAMPS</sup>
    </sub>
</h1>

<p align="center">
    <a href="https://crates.io/crates/awhile"><img src="https://img.shields.io/crates/v/awhile.svg" alt="Crates.io"></a>
    <a href="https://crates.io/crates/awhile" alt="Download"><img alt="Crates.io Downloads" src="https://img.shields.io/crates/d/awhile?color=%230099ff"></a>
    <a href="https://docs.rs/awhile"><img src="https://docs.rs/awhile/badge.svg" alt="Documentation"></a>
    <a href="https://github.com/jamesgober/awhile/actions"><img alt="GitHub CI" src="https://github.com/jamesgober/awhile/actions/workflows/ci.yml/badge.svg"></a>
    <a href="https://github.com/rust-lang/rfcs/blob/master/text/2495-min-rust-version.md"><img alt="MSRV" src="https://img.shields.io/badge/MSRV-1.60%2B-blue"></a>
    <a href="#license"><img src="https://img.shields.io/badge/license-Apache--2.0%20OR%20MIT-blue.svg" alt="License"></a>
</p>

<p align="center">
    <b>Human-readable durations and RFC 3339 timestamps for Rust</b>
    <br>
    <i>The humantime API, with no required dependencies</i>
</p>

<br>

<p>
    <strong>awhile</strong> parses and formats durations such as <code>1h 30m</code> and RFC 3339 timestamps, with the function names and grammar of <a href="https://crates.io/crates/humantime"><code>humantime</code></a> and no required dependencies.
</p>

<p>
    It is meant to replace <code>humantime</code> and <code>humantime-serde</code> without changing how your program reads its input. The few places where it behaves differently are listed below, and tests run both crates on the same input.
</p>

<p>
    For new code there is more. The <code>duration</code> and <code>timestamp</code> modules read ISO 8601 (<code>PT1H30M</code>), clock time (<code>1:30:00</code>), <code>1 hour and 30 minutes</code>, real UTC offsets and dates before 1970, and write only as much as you ask for: the two largest units, rounded to the minute, as ISO 8601. It builds on Rust 1.60 and newer.
</p>

```rust
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let timeout = awhile::parse_duration("2days 4h 15s")?;
    assert_eq!(timeout, Duration::from_secs(2 * 86_400 + 4 * 3_600 + 15));
    assert_eq!(awhile::format_duration(timeout).to_string(), "2days 4h 15s");
    let at = awhile::parse_rfc3339("2018-02-14T00:28:07Z")?;
    println!("{}", awhile::format_rfc3339_millis(at));
    Ok(())
}
```

## Compatibility with humantime

The reference is `humantime` 2.4.0 and `humantime-serde` 1.1.1.

For durations, `awhile` accepts the same strings and returns the same values, and formats every
`Duration` to the same text. For timestamps, it returns the same value for every string it accepts
and formats every time from 1970 through 9999 to the same text. Apart from number 6 below, it
accepts nothing that `humantime` rejects. Differential property tests and fuzz targets run both
crates on the same input to check this.

The differences, all deliberate:

| # | Case | humantime 2.4.0 | awhile |
|---|---|---|---|
| 1 | A time zone other than `Z` or `+00:00` after a fraction, such as `...07.5+05:30` | read as UTC | `InvalidFormat` error |
| 2 | Extra text after `Z`, such as `...07Zjunk` | ignored | `InvalidFormat` error |
| 3 | A duration whose nanoseconds carry past `u64::MAX` seconds, such as `18446744073709551615s 1000000000ns` | panics | `NumberOverflow` error |
| 4 | Position in `NumberExpected` when whitespace comes first, as in `"  x"` | before the whitespace (0) | at the character (2) |
| 5 | Displaying a time before 1970 or after 9999 | panics before 1970, formatting error after 9999 | writes `out-of-range`; serde returns an error |
| 6 | Dates after 2038 on 32-bit non-Windows targets | `OutOfRange` | accepted up to 9999 where the platform can hold them |
| 7 | `TimestampError` | unit variants | each variant carries a byte offset, the message ends in ` at N`, and the enum is `#[non_exhaustive]` |
| 8 | Serde error for a bad string | says what was expected | also says why |

Kept as they are in the functions at the crate root, because changing them would change what
existing input means: whitespace inside a number is ignored (`1 000ms` is one second), and a
fraction of an hour or longer must come out to whole seconds (`0.5d` is accepted, `0.0001h` is
not). `awhile::duration::parse` is stricter about both. See [Beyond humantime](#beyond-humantime).

## Migrating from humantime

**1. Change the dependencies.**

```toml
# before
humantime = "2"
humantime-serde = "1"

# after; leave out the feature if you did not use humantime-serde
awhile = { version = "0.9", features = ["serde"] }
```

**2. Replace the paths**, `humantime_serde` first. With `git` and GNU `sed`:

```bash
git grep -lE 'humantime(_serde)?' -- '*.rs' | xargs sed -i -e 's/\bhumantime_serde\b/awhile::serde/g' -e 's/\bhumantime::/awhile::/g'
```

That covers function calls, `use` lines, `humantime::Duration` and `Timestamp` as `clap` argument
types, and `#[serde(with = "humantime_serde")]`, which becomes `#[serde(with = "awhile::serde")]`.

**3. Check the rest by hand.**

- Read the diff. A module of your own named `humantime` or `humantime_serde` is renamed too, and a
  bare `use humantime;` is not matched.
- A `match` on `TimestampError` needs `(_)` on each variant and a catch-all arm. `DurationError`
  matches as before.
- `humantime_serde::re` has no equivalent.
- If you enabled the `mu` feature of `humantime`, enable `mu` on `awhile`.
- If your public API exposes `humantime` types, such as `humantime::DurationError`, changing them
  is a breaking change for your users.
- `awhile` needs Rust 1.60, the same as `humantime` 2.4. Without the `std` feature it needs 1.81.

## Beyond humantime

The functions at the crate root do what `humantime` does. The `awhile::duration` and
`awhile::timestamp` modules are for new code, and each name in them is separate from the root
functions, so nothing above changes.

```rust
use std::time::{Duration, UNIX_EPOCH};
use awhile::duration::{self, Format, Round, Style, Unit};
use awhile::timestamp::{self, Offset};

# fn main() -> Result<(), Box<dyn std::error::Error>> {
// Reads more forms, and is strict about the sloppy ones.
assert_eq!(duration::parse("PT1H30M")?, Duration::from_secs(5400));
assert_eq!(duration::parse("1:30:00")?, Duration::from_secs(5400));
assert_eq!(duration::parse("1 hour and 30 minutes")?, Duration::from_secs(5400));
assert_eq!(duration::parse("0.0001h")?, Duration::from_millis(360));
assert!(duration::parse("1 2h").is_err());

// Writes what you ask for.
let took = Duration::new(5_025, 600_000_000);
assert_eq!(Format::new().max_units(2).display(took).to_string(), "1h 23m");
let to_minute = Format::new().smallest(Unit::Minute).round(Round::Nearest);
assert_eq!(to_minute.display(took).to_string(), "1h 24m");
assert_eq!(Format::new().style(Style::Iso).display(took).to_string(), "PT1H23M45.6S");

// Reads and applies offsets, and handles dates before 1970.
let at = timestamp::parse("2018-02-14T05:58:07+05:30")?;
assert_eq!(at, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
let ist = Offset::from_minutes(330).unwrap();
let text = timestamp::Format::new().offset(ist).display(at)?;
assert_eq!(text.to_string(), "2018-02-14T05:58:07+05:30");
# Ok(())
# }
```

What `duration::parse` reads and `Format` writes is in the [API reference](docs/API.md#awhileduration).
It reads everything `parse_duration` reads, except that it refuses a space inside a number.

### What it does not do

Each of these was asked for somewhere, and left out on purpose.

- **Time zones by name, local time, daylight saving.** That needs a time zone database or an
  operating system call. Offsets are fixed numbers, and you give them. Use `jiff` for the rest.
- **Negative durations and `ago`.** A `std::time::Duration` cannot be negative, and a signed type of
  its own would be a second thing to learn. A sign is an error.
- **Units that ignore case.** `M` is a month of 30.44 days and `m` is a minute, so a lower case `M`
  would be a silent mistake of sixty times.
- **Unit names in other languages, and a decimal comma.** That needs locale data. A comma separates
  spans (`1h, 30m`), except in ISO 8601, where the standard allows it as a decimal mark.
- **`infinity` and `never`.** Keep that in your own type, as an `Option<Duration>`.
- **Decimal output such as `1.5h`.** Use `max_units` and `round`, which say how rough the answer is.
- **Weeks in the default output.** `humantime` does not write them, and the text has to read back.
  `largest(Unit::Week)` writes them when you ask.
- **A bare `90` read as seconds by default.** It is an error unless you choose the unit with
  `Parser::bare_unit`, because the unit is a guess that is easy to get wrong.
- **Numeric seconds in serde, sequences and maps in one call.** `serde_with` reads numbers.
  `Vec<Serde<Duration>>` handles a list.
- **`clap`, `schemars` and `chrono` integrations.** Each would be a dependency with its own minimum
  Rust version. `awhile::Duration` already works where `FromStr` is wanted.

## Features

- Parses and formats `std::time::Duration` and `std::time::SystemTime`, with the `humantime` text or
  with more forms and more control.
- `Duration` and `Timestamp` wrappers with `FromStr` and `Display`, and with `serde`, `Serialize` and
  `Deserialize`.
- Errors name the problem and, in most cases, the byte offset.
- No `unsafe`, no required dependencies, and no panic on any input.
- Optional `serde` support. Durations also work without `std` (`alloc` is needed).

## Why Choose awhile?

`awhile` is for projects that use `humantime`, want the same small API, and do not want migration
work. Changing over is the dependency swap and search-and-replace above.

`humantime` was archived in 2026 and is listed as unmaintained
([RUSTSEC-2026-0542](https://rustsec.org/advisories/RUSTSEC-2026-0542)). Its own README points
people to [`jiff`](https://crates.io/crates/jiff). If you are starting something new, or need time
zones or calendar arithmetic, take that advice.

Moving to `jiff` can change which input is accepted. As of jiff 1.1.0, deserializing into a
`std::time::Duration` with `#[serde(with = "jiff::fmt::serde::unsigned_duration::required")]`
rejects the following, all of which `awhile::serde` accepts:

- days, weeks, months and years, such as `7d`, `1 day`, `2weeks`, `1 month`, `1M` and `1y`
- a bare `0`
- repeated units, such as `1h 1h`, and units out of order, such as `1m 1h`

So a config file containing `7d` stops loading. Leaving out calendar units is deliberate in `jiff`,
because the length of a day or a month can depend on the date, and `jiff::Span` parses them. The
difference goes both ways: that helper accepts input that `awhile` rejects, such as `PT1H30M`,
`01:30:00` and `2 hours, 30 minutes`.

[`compat/`](compat/src/main.rs) runs each of these strings through both. It needs Rust 1.85:

```bash
cargo run --manifest-path compat/Cargo.toml
```

## Installation

```toml
[dependencies]
awhile = "0.9"

# or, with serde support
awhile = { version = "0.9", features = ["serde"] }

# or, durations only, without std (needs Rust 1.81)
awhile = { version = "0.9", default-features = false }
```

## Quick Start

A command-line value and a config field:

```rust
use std::time::Duration;
use serde::Deserialize;

#[derive(Deserialize)]
struct Config {
    #[serde(with = "awhile::serde")]
    timeout: Duration,
    #[serde(default, with = "awhile::serde")]
    retry: Option<Duration>,
}

# fn main() -> Result<(), Box<dyn std::error::Error>> {
// Anything that takes `FromStr`, such as a clap argument:
let from_args: awhile::Duration = "1h 30m".parse()?;
assert_eq!(from_args.as_secs(), 5400);

let config: Config = serde_json::from_str(r#"{"timeout": "250ms"}"#)?;
assert_eq!(config.timeout, Duration::from_millis(250));
assert_eq!(config.retry, None);
# Ok(())
# }
```

A config field that should also read `PT30S` and `2018-02-14T05:58:07+05:30` uses
`awhile::serde::extended` in the same way.

## Status

**Version 0.9.0** is the last step before 1.0. The `humantime` API is complete and the new modules
are in. I expect the API to be what 1.0 is, unless testing shows a problem. The one breaking change
since 0.1.0 is that `TimestampError` is `#[non_exhaustive]`.

## Performance

Parity with `humantime`, not an improvement. The functions at the crate root ran within about 3 ns
of `humantime` on every input, and at the same speed as 0.1.0. Speed is not a reason to switch. The
new `duration` and `timestamp` functions cost more, since they read more forms. The numbers, the
machine and the command to rerun them are in [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Documentation & Resources

- [Documentation index](docs/README.md)
- [API reference](docs/API.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Platform notes](docs/PLATFORM-NOTES.md)
- [Performance](docs/PERFORMANCE.md)
- [Security](docs/SECURITY.md)
- [Changelog](CHANGELOG.md)
- [Example](examples/basic.rs): `cargo run --example basic -- "1h 30m"`
- [Example](examples/extended.rs): `cargo run --example extended -- "PT1H30M"`
- [Benchmarks](perf/benches/perf.rs): this version, 0.1.0 and `humantime` on the same inputs

## Troubleshooting

<details>
  <summary><b>A timestamp with an offset such as <code>+02:00</code> is rejected</b></summary>
  <p><code>parse_rfc3339</code> reads only UTC, as in humantime. Use <code>awhile::timestamp::parse</code>, which applies the offset.</p>
</details>

<details>
  <summary><b><code>0.0001h</code> or <code>PT1H</code> is rejected</b></summary>
  <p>The root <code>parse_duration</code> reads what humantime reads. Use <code>awhile::duration::parse</code>.</p>
</details>

<details>
  <summary><b><code>"90"</code> is rejected, a unit is needed</b></summary>
  <p>Say what the number is: <code>Parser::new().bare_unit(Unit::Second)</code>. Without a unit the number could be anything.</p>
</details>

<details>
  <summary><b>Parsing a date before 1970 fails on Windows</b></summary>
  <p>A <code>SystemTime</code> on Windows starts in 1601. See the <a href="docs/PLATFORM-NOTES.md">platform notes</a>.</p>
</details>

<details>
  <summary><b><code>1M</code> and <code>1m</code> give very different values</b></summary>
  <p>Units are case sensitive. <code>M</code> is a month of 30.44 days, <code>m</code> is a minute.</p>
</details>

<details>
  <summary><b>A missing <code>Option</code> field fails to deserialize</b></summary>
  <p>With <code>#[serde(with = ...)]</code>, serde also needs <code>#[serde(default)]</code> for a key that may be absent.</p>
</details>

## Version Compatibility

- **Rust**: 1.60 or newer. Without the `std` feature, 1.81 or newer.
- **Edition**: 2021.
- **Platforms**: Linux, macOS and Windows.
- **API stability**: 0.x releases may change the API. Changes are listed in the changelog.
- **Features**: `std` (default), `serde`, `mu`.
- **Semver**: the `duration` and `timestamp` modules follow the same version as the rest. Output of the root functions is `humantime`'s text and does not change.

### Development Setup

```bash
git clone https://github.com/jamesgober/awhile.git
cd awhile
cargo test --all-features
cargo bench --manifest-path perf/Cargo.toml
cargo clippy --all-targets --all-features -- -D warnings
```

The current stable toolchain is enough for this. To build on 1.60, copy `ci/msrv.lock` to
`Cargo.lock` first; the CI workflow shows the full steps.

## Contributing

Bug reports and pull requests are welcome. A difference from `humantime` that is not in the table
above is a bug in the root functions. Before sending a change, run `cargo fmt --all`,
`cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --all-features`.

<div id="license">
    <h2>License</h2>
    <p><b>awhile</b> is dual-licensed under either of:</p>
    <ul>
        <li><b>Apache License, Version 2.0</b>: see <a href="./LICENSE-APACHE" title="Apache-2.0 License">LICENSE-APACHE</a> or <a href="http://www.apache.org/licenses/LICENSE-2.0" title="Apache-2.0 License" target="_blank">apache.org/licenses/LICENSE-2.0</a></li>
        <li><b>MIT License</b>: see <a href="./LICENSE-MIT" title="MIT License">LICENSE-MIT</a> or <a href="https://opensource.org/licenses/MIT" title="MIT License" target="_blank">opensource.org/licenses/MIT</a></li>
    </ul>
    <p>at your option. The API and duration grammar follow <code>humantime</code>, by the humantime developers.</p>
    <h3>Contribution</h3>
    <p>Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in <b>awhile</b> by you, as defined in the Apache-2.0 license, shall be dual-licensed as above, without any additional terms or conditions.</p>
    <p>Unless required by applicable law or agreed to in writing, software distributed under the Licenses is distributed on an <b>"AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND</b>, either express or implied.</p>
</div>

<div align="center">
  <h2></h2>
  <sup>COPYRIGHT <small>&copy;</small> 2026 <strong>JAMES GOBER.</strong></sup>
</div>
