# Security

`awhile` reads text that usually comes from somewhere the program does not control: a config file, a command line, a header, a database column. A parser that panics, hangs or allocates without bound on such text takes the calling service down, so for this crate that is a security bug, even though the code is safe Rust.

## Reporting

Report a vulnerability privately through GitHub's security advisories for `jamesgober/awhile`, or by email to me@jamesgober.com. Please include the version, the features in use, and the input that triggers it.

## What the crate guarantees

- **No panic on any input.** Every parser returns a value or an error, for any `&str`, including invalid positions, huge numbers, non-ASCII text and a million bytes of digits. Every formatter writes text for any `Duration` and for any `SystemTime`, and `Display` never fails.
- **No `unsafe`.** The crate is `#![forbid(unsafe_code)]`.
- **Bounded work.** Parsing is a single pass over the input with no backtracking and no recursion. The time is linear in the length of the input.
- **Bounded memory.** Parsing allocates only for the unit text inside an `UnknownUnit` error, which is at most the length of the input. Formatting does not allocate; it writes into the `Formatter` or a fixed buffer.
- **No overflow.** Every sum, product and conversion on input-controlled numbers is checked. A value that does not fit is `NumberOverflow` or `OutOfRange`, never a wrapped number.
- **Byte offsets in errors point inside the input**, on a character boundary.
- **No dependencies by default.** The only dependency the crate can have is `serde`, behind a feature.

## Where the crate differs from humantime, on purpose

These were found by running both crates on the same input. Each is a case where `humantime` 2.4.0 panics or reads text that is not a timestamp:

| Input | humantime 2.4.0 | awhile |
|---|---|---|
| `18446744073709551615s 1000000000ns` | panics | `NumberOverflow` |
| a time before 1970 passed to `format_rfc3339` | panics | `out-of-range` text |
| `2018-02-14T00:28:07.5+05:30` | read as UTC, the offset is ignored | error in the root functions, applied by `awhile::timestamp` |
| `2018-02-14T00:28:07Zjunk` | accepted | error |

The full list is in the [README](../README.md#compatibility-with-humantime).

## What the crate does not guarantee

- A timestamp read here is not authenticated. Do not use a parsed time as proof of when something happened without checking where the text came from.
- `Duration::MAX` and times near the edge of `SystemTime` are representable, so code that adds to a parsed value should use `checked_add`.
- The text `awhile` writes is stable across patch releases of the same crate version only for the functions that promise it: the root functions write `humantime`'s text. `Format` output is stable for the styles documented in the [API reference](./API.md), and new styles may be added.

## How it is checked

| What | How |
|---|---|
| Both parsers, on the same input as `humantime` | differential property tests (`tests/differential.rs`), 3 000 000 cases per property in CI |
| The `duration` and `timestamp` modules | property tests for round trips, bounds and no-panic (`tests/full.rs`) |
| Parsers and formatters on arbitrary bytes | fuzz targets `duration`, `rfc3339`, `rfc3339_weak`, `full_duration`, `full_timestamp`, `full_format`, 60 seconds each in CI |
| Undefined behaviour in the arithmetic | Miri, on x86_64 and on 32-bit i686 |
| Old compilers | the tests run on Rust 1.60, and the `no_std` build on 1.81 |
