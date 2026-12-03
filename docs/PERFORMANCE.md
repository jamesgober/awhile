# Performance

`awhile` performs on par with `humantime`. It is not faster: it was slightly behind on all five
benchmarks. The aim was to be close enough that switching costs nothing noticeable.

## Results

Median of three runs, 2026-12-02. Lower is better.

| Benchmark | Input | awhile | humantime 2.4.0 |
|---|---|---|---|
| `parse_duration` | `1h 30m` | 13.0 ns | 12.6 ns |
| `parse_duration` | `2years 1month 15days 5h 59m 1s 123ms 456us 789ns` | 61.5 ns | 59.7 ns |
| `format_duration` | the same value as the long input above, roughly | 131 ns | 130 ns |
| `parse_rfc3339` | `2018-02-14T00:28:07.133456789Z` | 13.7 ns | 11.7 ns |
| `format_rfc3339` | a time with a fraction | 32.6 ns | 31.7 ns |

Single runs on this machine sometimes strayed far from the median (up to about 50%), so small
differences say little. `parse_rfc3339` has the widest gap that held in every run, about 2 ns.

## Method

- AMD Ryzen 9 9950X3D, 128 GB, Windows 11 (10.0.26200).
- Rust 1.100.0, criterion 0.4.0, `x86_64-pc-windows-msvc`, release profile of this crate (fat LTO, one codegen unit).
- The machine was not idle; other builds were running.
- Both crates get the same input in the same process (`benches/bench.rs`).

```bash
cargo bench --bench bench -- --warm-up-time 1 --measurement-time 3
```
