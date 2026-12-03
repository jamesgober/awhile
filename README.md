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
    It covers duration parsing and formatting, UTC timestamps, <code>FromStr</code> and <code>Display</code> wrappers, and optional <code>serde</code> support. It builds on Rust 1.60 and newer.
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
| 7 | `TimestampError` | unit variants | each variant carries a byte offset, and the message ends in ` at N` |
| 8 | Serde error for a bad string | says what was expected | also says why |

Kept as they are, because changing them would change what existing input means: whitespace inside a
number is ignored (`1 000ms` is one second), and a fraction of an hour or longer must come out to
whole seconds (`0.5d` is accepted, `0.0001h` is not).

## Migrating from humantime

**1. Change the dependencies.**

```toml
# before
humantime = "2"
humantime-serde = "1"

# after; leave out the feature if you did not use humantime-serde
awhile = { version = "0.1", features = ["serde"] }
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
- A `match` on `TimestampError` needs `(_)` on each variant. `DurationError` matches as before.
- `humantime_serde::re` has no equivalent.
- If you enabled the `mu` feature of `humantime`, enable `mu` on `awhile`.
- If your public API exposes `humantime` types, such as `humantime::DurationError`, changing them
  is a breaking change for your users.
- `awhile` needs Rust 1.60, the same as `humantime` 2.4. Without the `std` feature it needs 1.81.

## Features

- Parses and formats `std::time::Duration` and, in UTC, `std::time::SystemTime`.
- `Duration` and `Timestamp` wrappers with `FromStr` and `Display`.
- Errors name the problem and, in most cases, the byte offset.
- No `unsafe` and no required dependencies.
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

Version 0.1.0 is not on crates.io yet. Once it is:

```toml
[dependencies]
awhile = "0.1"

# or, with serde support
awhile = { version = "0.1", features = ["serde"] }

# or, durations only, without std (needs Rust 1.81)
awhile = { version = "0.1", default-features = false }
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

## Status

**Version 0.1.0**, not yet published. The `humantime` API is implemented. The API may still change
before 1.0.

## Performance

Parity with `humantime`, not an improvement. In our benchmarks `awhile` was within 2 ns on every
input and slightly behind on each. Speed is not a reason to switch. The numbers, machine and command
are in [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Documentation & Resources

- [Documentation index](docs/README.md)
- [API reference](docs/API.md)
- [Performance](docs/PERFORMANCE.md)
- [Changelog](CHANGELOG.md)
- [Example](examples/basic.rs): `cargo run --example basic -- "1h 30m"`
- [Benchmarks](benches/bench.rs): the same inputs through both crates

## Troubleshooting

<details>
  <summary><b>A timestamp with an offset such as <code>+02:00</code> is rejected</b></summary>
  <p>Only UTC is supported, as in humantime. Convert it first, or use a calendar library such as jiff.</p>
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

### Development Setup

```bash
git clone https://github.com/jamesgober/awhile.git
cd awhile
cargo test --all-features
cargo bench --bench bench
cargo clippy --all-targets --all-features -- -D warnings
```

The current stable toolchain is enough for this. To build on 1.60, copy `ci/msrv.lock` to
`Cargo.lock` first; the CI workflow shows the full steps.

## Contributing

Bug reports and pull requests are welcome. A difference from `humantime` that is not in the table
above is a bug. Before sending a change, run `cargo fmt --all`,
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
