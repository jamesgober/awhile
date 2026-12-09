# Architecture

How `awhile` is put together, for someone changing it. The public contract is in [API.md](./API.md).

## Two layers

The crate has two parsers for each of durations and timestamps, on purpose.

- **The root functions** (`parse_duration`, `format_duration`, `parse_rfc3339`, the `format_rfc3339*` family, the wrappers and `awhile::serde`) behave exactly like `humantime` 2.4.0, apart from the differences in the README. They are fixed: a change to what they accept or write changes the meaning of text people already have.
- **The `duration` and `timestamp` modules** are for new code. They are free to be stricter and to read more, because nobody depends on their quirks yet.

The two layers share no parsing code. A shared parser would have to carry both sets of rules, and the test that matters is that the compatible layer matches `humantime` on every input. The date arithmetic is written twice, once for 1970 to 9999 in `u64` and once for the full range in `i64`. Each is tested against its own inverse for every day, and the two against each other across the range.

## Module tree

```
src/
  lib.rs              crate docs, lint attributes, re-exports
  compat/
    duration.rs       parse_duration, format_duration, DurationError
    timestamp.rs      the rfc3339 functions, TimestampError
  duration.rs         Parser, Format, Unit, Calendar, Style, Round   (always built)
  timestamp.rs        parse, parse_with_offset, Format, Offset       (feature std)
  wrapper.rs          Duration and Timestamp, with FromStr and Display
  serde.rs            the serde module and serde::extended           (feature serde)
tests/
  differential.rs     the root functions against humantime, on the same input
  full.rs             the duration and timestamp modules
  serde.rs            every serde shape
fuzz/                 six cargo-fuzz targets
compat/               a runnable comparison with jiff's duration helper
perf/                 benchmarks: this checkout, awhile 0.1.0 and humantime in one binary
```

## Duration parsing

`duration::Parser` reads the input with a cursor over the `&str`, so every offset is a byte offset on a character boundary. It looks at the first character to pick one of three forms: `P` for ISO 8601, digits followed by `:` for the clock form, anything else for spans. Every form adds into one `u128` count of nanoseconds, with checked arithmetic, and converts to a `Duration` once at the end.

A number is a whole part in a `u64` and an exact fraction `num/den` in `u128`, with trailing zeros left out. A fraction of a unit is accepted only if `num * unit / den` is a whole number of nanoseconds. That one rule gives `0.0001h` and refuses `0.5ns`, with no floating point anywhere.

## Duration formatting

`Format` splits the duration over a list of columns, one per unit between `largest` and `smallest`. Each column takes everything it can from what is left, from the longest unit to the shortest. The same function is used to round: it finds the column where the output stops (the unit limit counts from the first column that is not zero), splits the duration down to that column, and if the remainder says to round up, splits again the duration plus one unit of that column. Splitting again is what makes the carry work all the way up, and a cap at the longest `Duration` keeps the text readable.

`Clock` and `Iso` use the same columns, with one extra column for the fraction of a second when `smallest` is shorter than a second.

`format_duration` at the root is a separate, shorter path, because it has one job and the benchmarks hold it to `humantime`'s speed.

## Timestamps

The calendar is Howard Hinnant's days-from-civil and civil-from-days, on whole days counted from 0000-03-01. A time is held as signed seconds from 1970-01-01 plus nanoseconds; the conversion to `SystemTime` uses `checked_add` and `checked_sub`, so a time the platform cannot hold is an error and never a panic. `Format::display` checks the range first and returns a `Formatted` that cannot fail, which is why its `Display` writes into a fixed 35-byte buffer.

## Serde

`awhile::serde` and `awhile::serde::extended` share one private trait, `Text<K>`, where `K` is the grammar (`Root` or `Full`). `Serde<T>` and `extended::Serde<T>` are made by the same macro. The visitor for a value is the same for both grammars; only the `parse` function behind it differs.

## How it is tested

The root functions are tested against `humantime` 2.4.0 on generated input: valid spans, random strings, strings built from the pieces of the grammar, and timestamps with one character changed. Every difference the README lists is written out as code in the test, so a new one fails it. The modules are tested for what they promise: what is written is read back, rounding stays within one unit of the smallest, nothing panics, and the root and full parsers agree where they should. The fuzz targets check the same properties on whatever the fuzzer finds.
