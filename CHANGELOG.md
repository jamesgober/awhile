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

## [0.1.0] - 2026-12-03

First version.

### Added

- `parse_duration`, `format_duration`, `parse_rfc3339`, `parse_rfc3339_weak` and the
  `format_rfc3339*` functions, with the names and grammar of humantime 2.4.
- `Duration` and `Timestamp` wrappers, `DurationError` and `TimestampError`.
- `serde` feature with the `awhile::serde` module, in place of `humantime-serde`.
- `no_std` (with `alloc`) support for durations, and the `mu` feature.
- Builds on Rust 1.60 and newer; 1.81 and newer without `std`.

[Unreleased]: https://github.com/jamesgober/awhile/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/jamesgober/awhile/releases/tag/v0.1.0
