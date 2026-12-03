//! awhile against humantime 2.4.0, on the same inputs.
//!
//! Every input must give the same result, apart from the differences listed in
//! the README. Each of those is spelled out here as code, so a new difference
//! fails the test.
//!
//! `AWHILE_CASES` sets the number of generated cases per property.

use std::panic::catch_unwind;
use std::time::{Duration, UNIX_EPOCH};

use proptest::prelude::*;

fn config() -> ProptestConfig {
    let cases = std::env::var("AWHILE_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(if cfg!(miri) { 8 } else { 20_000 });
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// What awhile must return where humantime returns `theirs`.
fn expected_duration(input: &str, theirs: humantime::DurationError) -> awhile::DurationError {
    use awhile::DurationError as Ours;
    use humantime::DurationError as Theirs;
    match theirs {
        Theirs::InvalidCharacter(at) => Ours::InvalidCharacter(at),
        // Difference: awhile points at the offending character, not at the
        // whitespace in front of it.
        Theirs::NumberExpected(at) => {
            let rest = &input[at..];
            Ours::NumberExpected(at + rest.len() - rest.trim_start().len())
        }
        Theirs::UnknownUnit {
            start,
            end,
            unit,
            value,
        } => Ours::UnknownUnit {
            start,
            end,
            unit,
            value,
        },
        Theirs::NumberOverflow => Ours::NumberOverflow,
        Theirs::Empty => Ours::Empty,
    }
}

fn check_duration(input: &str) {
    let ours = awhile::parse_duration(input);
    match catch_unwind(|| humantime::parse_duration(input)) {
        Ok(Ok(value)) => assert_eq!(ours, Ok(value), "{input:?}"),
        Ok(Err(error)) => {
            let text = error.to_string();
            let expected = expected_duration(input, error);
            // The messages match too, except for the moved position.
            if !matches!(expected, awhile::DurationError::NumberExpected(_)) {
                assert_eq!(expected.to_string(), text, "{input:?}");
            }
            assert_eq!(ours, Err(expected), "{input:?}");
        }
        // Difference: humantime 2.4.0 panics when nanoseconds carry past
        // `u64::MAX` seconds.
        Err(_) => assert_eq!(
            ours,
            Err(awhile::DurationError::NumberOverflow),
            "{input:?}"
        ),
    }
}

/// Whether the time zone part is one awhile refuses and humantime lets through.
fn has_loose_zone(input: &str) -> bool {
    let b = input.as_bytes();
    let mut at = 19;
    if b.get(at) == Some(&b'.') {
        at += 1;
        while matches!(b.get(at), Some(b'0'..=b'9')) {
            at += 1;
        }
    }
    !matches!(b.get(at..), Some(b"" | b"Z" | b"+00:00"))
}

fn same_kind(ours: awhile::TimestampError, theirs: humantime::TimestampError) -> bool {
    use awhile::TimestampError as Ours;
    use humantime::TimestampError as Theirs;
    matches!(
        (ours, theirs),
        (Ours::OutOfRange(_), Theirs::OutOfRange)
            | (Ours::InvalidDigit(_), Theirs::InvalidDigit)
            | (Ours::InvalidFormat(_), Theirs::InvalidFormat)
    )
}

/// Where humantime stops at 2038: 32-bit targets other than Windows and wasm.
const STOPS_AT_2038: bool = cfg!(all(
    target_pointer_width = "32",
    not(target_os = "windows"),
    not(all(target_arch = "wasm32", not(target_os = "emscripten")))
));

fn check_timestamp(input: &str) {
    let pairs = [
        (
            awhile::parse_rfc3339(input),
            humantime::parse_rfc3339(input),
        ),
        (
            awhile::parse_rfc3339_weak(input),
            humantime::parse_rfc3339_weak(input),
        ),
    ];
    for (ours, theirs) in pairs {
        match (ours, theirs) {
            (Ok(a), Ok(b)) => assert_eq!(a, b, "{input:?}"),
            // Difference: dates past 2038 are not cut off on 32-bit targets.
            (Ok(time), Err(humantime::TimestampError::OutOfRange)) if STOPS_AT_2038 => {
                let limit = Duration::from_secs(i32::MAX as u64);
                assert!(
                    time.duration_since(UNIX_EPOCH).unwrap() > limit,
                    "{input:?}"
                );
            }
            (
                Err(awhile::TimestampError::InvalidFormat(_)),
                Err(humantime::TimestampError::OutOfRange),
            ) if STOPS_AT_2038 => assert!(has_loose_zone(input), "{input:?}"),
            (Err(a), Err(b)) => assert!(same_kind(a, b), "{input:?}: {a:?} vs {b:?}"),
            // Difference: a bad time zone is refused instead of read as UTC.
            (Err(awhile::TimestampError::InvalidFormat(_)), Ok(_)) => {
                assert!(has_loose_zone(input), "{input:?}");
            }
            (ours, theirs) => panic!("{input:?}: {ours:?} vs {theirs:?}"),
        }
    }
}

/// Pieces that duration strings are made of, valid and not.
const PIECES: &[&str] = &[
    "0",
    "1",
    "9",
    "60",
    "1000",
    "999999999",
    "1000000000",
    "18446744073709551615",
    "18446744073709551616",
    "5124095576030431",
    " ",
    "  ",
    "\t",
    "\u{a0}",
    "\u{2003}",
    ".",
    ".5",
    ".000001",
    ".0000000000000000000001",
    "ns",
    "nsec",
    "nanos",
    "us",
    "µs",
    "usec",
    "μs",
    "ms",
    "msec",
    "millis",
    "s",
    "sec",
    "secs",
    "second",
    "seconds",
    "m",
    "min",
    "mins",
    "minute",
    "minutes",
    "h",
    "hr",
    "hrs",
    "hour",
    "hours",
    "d",
    "day",
    "days",
    "w",
    "wk",
    "wks",
    "week",
    "weeks",
    "M",
    "month",
    "months",
    "y",
    "yr",
    "yrs",
    "year",
    "years",
    "S",
    "H",
    "x",
    "q",
    "-",
    "+",
    ",",
    ":",
    "_",
    "é",
    "١",
];

fn duration_soup() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(PIECES), 0..12)
        .prop_map(|parts| parts.concat())
}

/// Well-formed spans, so the accepting paths are exercised often.
fn duration_spans() -> impl Strategy<Value = String> {
    let number = prop_oneof![
        (0u64..10_000).prop_map(|n| n.to_string()),
        any::<u64>().prop_map(|n| n.to_string()),
        (0u64..100, 0u32..1_000_000).prop_map(|(a, b)| format!("{a}.{b}")),
        (0u64..100, "[0-9]{1,22}").prop_map(|(a, b)| format!("{a}.{b}")),
    ];
    let unit = proptest::sample::select(
        &[
            "ns", "us", "µs", "ms", "s", "sec", "m", "min", "h", "hours", "d", "days", "w", "M",
            "month", "y", "years",
        ][..],
    );
    let space = proptest::sample::select(&["", " ", "  "][..]);
    proptest::collection::vec((number, space.clone(), unit, space), 1..6).prop_map(|spans| {
        let spans: Vec<String> = spans
            .into_iter()
            .map(|(n, a, u, b)| format!("{n}{a}{u}{b}"))
            .collect();
        spans.concat()
    })
}

/// Strings shaped like timestamps, with every field free to be wrong.
fn timestamp_like() -> impl Strategy<Value = String> {
    let year = prop_oneof![1960u32..2100, 0u32..10_000];
    let fields = (year, 0u32..15, 0u32..34, 0u32..26, 0u32..62, 0u32..63);
    let separator = proptest::sample::select(&["T", "T", "T", " ", "t", "_"][..]);
    let tail = prop_oneof![
        proptest::sample::select(
            &[
                "", "Z", "z", "+00:00", "-00:00", "+05:30", "+0000", "Zx", "Z+00:00", "+00:00Z",
                ".", ".Z", " Z", "é",
            ][..]
        )
        .prop_map(String::from),
        ("[0-9]{0,12}", "(Z|\\+00:00|\\+.{5}|[Z+0-9:x]{0,8})?")
            .prop_map(|(frac, zone)| format!(".{frac}{zone}")),
    ];
    (fields, separator, tail).prop_map(|((y, mo, d, h, mi, s), sep, tail)| {
        format!("{y:04}-{mo:02}-{d:02}{sep}{h:02}:{mi:02}:{s:02}{tail}")
    })
}

/// A valid-looking string with one character replaced.
fn damaged_timestamp() -> impl Strategy<Value = String> {
    (
        timestamp_like(),
        any::<prop::sample::Index>(),
        any::<char>(),
    )
        .prop_map(|(s, at, c)| {
            let mut chars: Vec<char> = s.chars().collect();
            let at = at.index(chars.len());
            chars[at] = c;
            chars.into_iter().collect()
        })
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn test_parse_duration_matches_humantime_on_pieces(input in duration_soup()) {
        check_duration(&input);
    }

    #[test]
    fn test_parse_duration_matches_humantime_on_spans(input in duration_spans()) {
        check_duration(&input);
    }

    #[test]
    fn test_parse_duration_matches_humantime_on_any_string(input in "\\PC{0,40}") {
        check_duration(&input);
    }

    #[test]
    fn test_format_duration_matches_humantime(secs in any::<u64>(), small in 0u64..100_000_000, nanos in 0u32..1_000_000_000) {
        for value in [Duration::new(secs, nanos), Duration::new(small, nanos), Duration::new(small, 0)] {
            let text = awhile::format_duration(value).to_string();
            let mut theirs = humantime::format_duration(value).to_string();
            // humantime is built without its `mu` feature here.
            if cfg!(feature = "mu") {
                theirs = theirs.replace("us", "µs");
            }
            prop_assert_eq!(&text, &theirs);
            prop_assert_eq!(awhile::parse_duration(&text), Ok(value));
        }
    }

    #[test]
    fn test_parse_rfc3339_matches_humantime_on_shaped_input(input in timestamp_like()) {
        check_timestamp(&input);
    }

    #[test]
    fn test_parse_rfc3339_matches_humantime_on_damaged_input(input in damaged_timestamp()) {
        check_timestamp(&input);
    }

    #[test]
    fn test_parse_rfc3339_matches_humantime_on_any_string(input in "\\PC{0,40}") {
        check_timestamp(&input);
    }

    #[test]
    fn test_format_rfc3339_matches_humantime(secs in 0u64..253_402_300_800, nanos in prop_oneof![Just(0u32), 0u32..1_000_000_000]) {
        let time = match UNIX_EPOCH.checked_add(Duration::new(secs, nanos)) {
            Some(time) => time,
            None => return Ok(()),
        };
        let pairs = [
            (awhile::format_rfc3339(time).to_string(), humantime::format_rfc3339(time).to_string()),
            (awhile::format_rfc3339_seconds(time).to_string(), humantime::format_rfc3339_seconds(time).to_string()),
            (awhile::format_rfc3339_millis(time).to_string(), humantime::format_rfc3339_millis(time).to_string()),
            (awhile::format_rfc3339_micros(time).to_string(), humantime::format_rfc3339_micros(time).to_string()),
            (awhile::format_rfc3339_nanos(time).to_string(), humantime::format_rfc3339_nanos(time).to_string()),
        ];
        for (ours, theirs) in &pairs {
            prop_assert_eq!(ours, theirs);
        }
        prop_assert_eq!(awhile::parse_rfc3339(&pairs[0].0), Ok(time));
    }
}

#[test]
fn test_known_edges_match_humantime() {
    for input in [
        "",
        " ",
        "0",
        " 0",
        "0 ",
        "00",
        "0s",
        "1",
        "1 2 s",
        "1 000ms",
        "1.5",
        "1.s",
        "1.!",
        "1..s",
        "1.5.s",
        ".5s",
        "1 .5 s",
        "1h30",
        "1h 30m",
        "1hh",
        "1h.5m",
        "1µ s",
        "0.0001h",
        "0.001h",
        "0.5d",
        "0.000001d",
        "0.1y",
        "0.5M",
        "1.5ns",
        "0.0ns",
        "  x",
        "1s  x",
        "1s\u{2003}x",
        "18446744073709551615s 1000000000ns",
        "18446744073709551615s 999999999ns 1ns",
        "999999999ns 18446744073709551615s 1ns",
    ] {
        check_duration(input);
    }
    for input in [
        "1970-01-01T00:00:00Z",
        "9999-12-31T23:59:59.999999999Z",
        "2016-12-31T23:59:60Z",
        "2018-02-14T00:28:07Z",
        "2018-02-14 00:28:07+00:00",
        "2018-02-14T00:28:07.+00:00",
        "2018-02-14T00:28:07.1234567891234Z",
        "2018-02-14T00:28:07Zabcde",
        "2018-02-14T00:28:07Zabcdef",
        "2018-02-14T00:28:07.5+05:30",
        "2018-02-14T00:28:07.5Z+0:00Z",
        "2018-02-14T00:28:0é",
    ] {
        check_timestamp(input);
    }
}

#[test]
fn test_format_rfc3339_every_day_matches_humantime() {
    // Every day from 1970 to 9999, at a time of day that moves.
    let step = if cfg!(miri) { 9973 } else { 1 };
    let (mut ours, mut theirs) = (String::new(), String::new());
    for day in (0..2_932_897u64).step_by(step) {
        let secs = day * 86_400 + day % 86_400;
        let time = match UNIX_EPOCH.checked_add(Duration::from_secs(secs)) {
            Some(time) => time,
            None => return,
        };
        use std::fmt::Write;
        ours.clear();
        theirs.clear();
        write!(ours, "{}", awhile::format_rfc3339(time)).unwrap();
        write!(theirs, "{}", humantime::format_rfc3339(time)).unwrap();
        assert_eq!(ours, theirs);
        assert_eq!(awhile::parse_rfc3339(&ours), Ok(time), "{ours}");
    }
}

#[test]
fn test_wrappers_match_humantime() {
    let ours: awhile::Duration = "2days 3h".parse().unwrap();
    let theirs: humantime::Duration = "2days 3h".parse().unwrap();
    assert_eq!(*ours, *theirs);
    assert_eq!(ours.to_string(), theirs.to_string());

    let ours: awhile::Timestamp = "2018-02-16 00:31:37".parse().unwrap();
    let theirs: humantime::Timestamp = "2018-02-16 00:31:37".parse().unwrap();
    assert_eq!(*ours, *theirs);
    assert_eq!(ours.to_string(), theirs.to_string());
}
