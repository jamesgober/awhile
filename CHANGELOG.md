<h1 align="center">
    <img width="90px" height="auto" src="https://raw.githubusercontent.com/jamesgober/jamesgober/main/media/icons/hexagon-3.svg" alt="Triple Hexagon">
    <br><b>CHANGELOG</b>
</h1>
<p>
  All notable changes to <code>awhile</code> are documented in this file. The format is based on <a href="https://keepachangelog.com/en/1.1.0/">Keep a Changelog</a>,
  and this project adheres to <a href="https://semver.org/spec/v2.0.0.html">Semantic Versioning</a>.
</p>

---

## [Unreleased]

## [0.9.0] - 2026-12-09

The last step before 1.0. The `humantime` functions are unchanged. This release adds two modules
for new code, and one breaking change to an error type.

### Added

- `awhile::duration`: `parse` and `Parser` read ISO 8601 (`PT1H30M`), clock time (`1:30:00`),
  `1 hour and 30 minutes`, exact fractions of any unit (`0.0001h`), long unit names and `μs`.
  A space inside a number is an error. `Parser` sets the calendar (a month and a year of 30.44 and
  365.25 days, or 30 and 365) and the unit of a bare number.
- `awhile::duration::Format` writes durations with a style (`Short`, `Compact`, `Long`, `Clock`,
  `Iso`), the largest and smallest unit, a limit on the number of units, and rounding.
- `awhile::timestamp`: `parse` and `parse_with_offset` apply a UTC offset, accept `t`, `z` and a
  space, require the zone, accept a leap second only where RFC 3339 does, and read years 0000 to
  9999. `Format` writes with an `Offset` and a `Precision` and returns an error, never text, for a
  time it cannot write.
- `awhile::serde::extended`, the same as `awhile::serde` but reading the wider forms.
- `Serialize` and `Deserialize` for `awhile::Duration` and `awhile::Timestamp`.
- `Timestamp::new` as a `const fn`. `FormattedDuration` and `Rfc3339Timestamp` are `Copy`, `Eq` and
  `Hash`, and `FormattedDuration` is `Ord` and `Default`.
- A test that runs `awhile::serde` and `humantime-serde` 1.1.1 on the same input.
- Three fuzz targets for the new modules, and `perf/`, a benchmark of this version, 0.1.0 and
  `humantime` in one binary.
- `docs/ARCHITECTURE.md`, `docs/PLATFORM-NOTES.md` and `docs/SECURITY.md`.

### Changed

- **Breaking:** `TimestampError` is `#[non_exhaustive]`. A `match` on it needs a catch-all arm.
- Benchmarks moved from `benches/` to `perf/`, which has its own manifest. `cargo bench` at the root
  no longer runs them; use `cargo bench --manifest-path perf/Cargo.toml`. The crate no longer has
  `criterion` as a dev-dependency.

## [0.1.0] - 2026-12-03

First version.

### Added

- `parse_duration`, `format_duration`, `parse_rfc3339`, `parse_rfc3339_weak` and the
  `format_rfc3339*` functions, with the names and grammar of humantime 2.4.
- `Duration` and `Timestamp` wrappers, `DurationError` and `TimestampError`.
- `serde` feature with the `awhile::serde` module, in place of `humantime-serde`.
- `no_std` (with `alloc`) support for durations, and the `mu` feature.
- Builds on Rust 1.60 and newer; 1.81 and newer without `std`.

[Unreleased]: https://github.com/jamesgober/awhile/compare/v0.9.0...HEAD
[0.9.0]: https://github.com/jamesgober/awhile/compare/v0.1.0...v0.9.0
[0.1.0]: https://github.com/jamesgober/awhile/releases/tag/v0.1.0
