# Platform notes

What differs by platform, and what `awhile` does about it. Durations do not depend on the platform. Everything below is about `std::time::SystemTime`, which the timestamp functions read and write.

## The range of `SystemTime`

`SystemTime` is a platform type, and the range of times it can hold differs:

| Platform | Earliest | Latest | Resolution |
|---|---|---|---|
| Linux, macOS, and other Unix, 64-bit | far before year 0 | far after year 9999 | 1 ns |
| Unix, 32-bit | the same: the seconds are held in 64 bits | the same | 1 ns |
| Windows | 1601-01-01 | about year 30828 | 100 ns |
| WebAssembly (`wasm32-wasi`) | far before year 0 | far after year 9999 | 1 ns |
| Targets with no system clock in `std` (such as `wasm32-unknown-unknown`) | not tested; `SystemTime` there may start at 1970 | not tested | not tested |

`awhile` never panics on a time the platform cannot hold. When a date is outside what `SystemTime` can represent, the parsers return `TimestampError::OutOfRange(0)`, and `awhile::timestamp::Format::display` does the same. So `awhile::timestamp::parse("0000-01-01T00:00:00Z")` works on Linux and is an error on Windows, which has no time before 1601. Use dates from 1601 on where the code has to run on both.

## Resolution

On Windows a `SystemTime` counts in 100 ns steps. Parsing `2018-02-14T00:28:07.123456789Z` there gives `...07.123456700Z` when written back with nine digits. That is `std`, not `awhile`; the text is read to the nanosecond and the platform keeps what it can. A time that has been through `SystemTime` once writes and reads back exactly.

## 32-bit targets

`humantime` stops at the year 2038 on 32-bit targets other than Windows and WebAssembly, because it takes the limit of a 32-bit `time_t`. `awhile` does not. A `SystemTime` there holds 64-bit seconds in memory, so the timestamp functions work to the year 9999. The 32-bit `time_t` only matters when a time is handed to the operating system, which `awhile` does not do. The CI runs Miri on i686 for this.

## Without `std`

The `duration` module and the root duration functions work with `alloc` only. Timestamps need `std`, because `SystemTime` is in `std`. The `no_std` build needs Rust 1.81, which is where `core::error::Error` became stable.

## Time zones

Only fixed numeric offsets are read and written. `awhile` does not read a time zone database or the operating system's zone, so it cannot write a time in `Europe/Paris`. Work out the offset with a calendar library and pass it as an `Offset`.
