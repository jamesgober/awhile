# Performance

`awhile` is not meant to be faster than `humantime`, and mostly it is not. The aim was to be close
enough that switching costs nothing noticeable.

## Results

Median of three runs, 2026-12-02. Lower is better.

| Benchmark | Input | awhile | humantime 2.4.0 |
|---|---|---|---|
| `parse_duration` | `1h 30m` | 19.2 ns | 19.2 ns |
| `parse_duration` | `2years 1month 15days 5h 59m 1s 123ms 456us 789ns` | 111 ns | 106 ns |
| `format_duration` | the same value as the long input above, roughly | 215 ns | 205 ns |
| `parse_rfc3339` | `2018-02-14T00:28:07.133456789Z` | 18.7 ns | 16.3 ns |
| `format_rfc3339` | a time with a fraction | 38.0 ns | 36.5 ns |

Runs on this machine varied by up to about 10%, so differences of that size say little.
`parse_rfc3339` was slower in every run, by 1 to 3 ns. Part of that is the stricter time zone check.

## Method

- AMD Ryzen 9 9950X3D, 128 GB, Windows 11 (10.0.26200).
- Rust 1.95.0, `x86_64-pc-windows-msvc`, release profile of this crate (fat LTO, one codegen unit).
- The machine was not idle; other builds were running.
- Both crates get the same input in the same process (`benches/bench.rs`).

```bash
cargo bench --bench bench -- --warm-up-time 1 --measurement-time 3
```
