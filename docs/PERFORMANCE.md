# Performance

The functions at the crate root run at the speed of `humantime` and of `awhile` 0.1.0. They are not faster. `humantime` is ahead on `parse_rfc3339` by about 2 ns, and that gap held in every run. The new `awhile::duration` and `awhile::timestamp` functions cost more than the root ones, because they read more forms and do exact arithmetic on fractions.

## Results

Median of three runs, 2026-12-09, in nanoseconds per call. Lower is better.

| Benchmark | Input | this version | 0.1.0 | humantime 2.4.0 |
|---|---|---|---|---|
| `parse_duration` | `1h 30m` | 13.0 | 12.9 | 12.4 |
| `parse_duration` | `2years 1month 15days 5h 59m 1s 123ms 456us 789ns` | 60.3 | 63.3 | 59.1 |
| `format_duration` | 68 000 000 s 123 456 789 ns | 130 | 138 | 128 |
| `parse_rfc3339` | `2018-02-14T00:28:07.133456789Z` | 13.5 | 13.5 | 11.5 |
| `format_rfc3339` | a time with a nine digit fraction | 32.0 | 31.6 | 30.5 |

The new functions, for the same inputs where there is a matching root function:

| Benchmark | Input | ns |
|---|---|---|
| `duration::parse` | the long input above | 115 |
| `duration::parse` | `P2Y1M15DT5H59M1.123456789S` | 73 |
| `duration::parse` | `1234:56:07.123456789` | 45 |
| `duration::parse` | `3 hours, 25 minutes and 41 seconds` | 53 |
| `duration::Format` default | 68 000 000 s 123 456 789 ns | 149 |
| `duration::Format` with `max_units(2)` | the same | 59 |
| `duration::Format` long style | the same | 150 |
| `duration::Format` ISO 8601 | the same | 94 |
| `duration::Format` clock | the same | 81 |
| `duration::Format` to the minute, nearest | the same | 100 |
| `timestamp::parse`, UTC | `2018-02-14T00:28:07.133456789Z` | 14.1 |
| `timestamp::parse`, with offset | `2018-02-14T05:58:07.133456789+05:30` | 15.9 |
| `timestamp::Format` | a time with a fraction | 33.2 |

Differences of a few percent between the first two columns are noise: the root functions in this version and in 0.1.0 are the same code, built into the same binary. Single runs strayed by up to 10 percent from the median.

## Method

- AMD Ryzen 9 9950X3D, 128 GB, Windows 11 (10.0.26300), `x86_64-pc-windows-msvc`.
- Rust 1.100.0, criterion 0.5, the release profile of this crate (fat LTO, one codegen unit).
- This version, 0.1.0 and `humantime` 2.4.0 are built into one binary, and get the same input in the same process, in the order shown. Formatting writes into a reused `String`, so the cost of the allocation is left out.
- The machine was not idle: other builds were running.
- The benchmark crate is `perf/`, with its own manifest, so the crate itself has no benchmark dependency.

To run it:

```bash
cargo bench --manifest-path perf/Cargo.toml -- --warm-up-time 1 --measurement-time 3
```
