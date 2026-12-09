//! The `awhile::duration` and `awhile::timestamp` modules: how they relate to
//! the root functions, and that what they write can be read back.
//!
//! `AWHILE_CASES` sets the number of generated cases per property.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use awhile::duration::{self, Calendar, Format, Parser, Round, Style, Unit};
use awhile::timestamp::{self, Offset, Precision};
use awhile::DurationError;
use proptest::prelude::*;

fn config() -> ProptestConfig {
    let cases = std::env::var("AWHILE_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(if cfg!(miri) { 8 } else { 20_000 });
    ProptestConfig {
        cases,
        failure_persistence: None,
        max_global_rejects: 1_000_000,
        max_local_rejects: 1_000_000,
        ..ProptestConfig::default()
    }
}

/// Length of each unit in nanoseconds, written out here independently of the crate.
fn nanos(unit: Unit, calendar: Calendar) -> u128 {
    const SEC: u128 = 1_000_000_000;
    match (unit, calendar) {
        (Unit::Nanosecond, _) => 1,
        (Unit::Microsecond, _) => 1_000,
        (Unit::Millisecond, _) => 1_000_000,
        (Unit::Second, _) => SEC,
        (Unit::Minute, _) => 60 * SEC,
        (Unit::Hour, _) => 3_600 * SEC,
        (Unit::Day, _) => 86_400 * SEC,
        (Unit::Week, _) => 7 * 86_400 * SEC,
        (Unit::Month, Calendar::Days) => 30 * 86_400 * SEC,
        (Unit::Month, _) => 2_630_016 * SEC,
        (Unit::Year, Calendar::Days) => 365 * 86_400 * SEC,
        (Unit::Year, _) => 31_557_600 * SEC,
    }
}

fn total(d: Duration) -> u128 {
    u128::from(d.as_secs()) * 1_000_000_000 + u128::from(d.subsec_nanos())
}

const UNITS: [Unit; 10] = [
    Unit::Nanosecond,
    Unit::Microsecond,
    Unit::Millisecond,
    Unit::Second,
    Unit::Minute,
    Unit::Hour,
    Unit::Day,
    Unit::Week,
    Unit::Month,
    Unit::Year,
];

fn any_duration() -> impl Strategy<Value = Duration> {
    prop_oneof![
        (any::<u64>(), 0u32..1_000_000_000).prop_map(|(s, n)| Duration::new(s, n)),
        (0u64..100_000_000, 0u32..1_000_000_000).prop_map(|(s, n)| Duration::new(s, n)),
        (0u64..200_000, Just(0u32)).prop_map(|(s, n)| Duration::new(s, n)),
        (0u64..10, 0u32..1_000_000_000).prop_map(|(s, n)| Duration::new(s, n)),
        Just(Duration::MAX),
        Just(Duration::ZERO),
    ]
}

fn any_calendar() -> impl Strategy<Value = Calendar> {
    prop_oneof![Just(Calendar::Mean), Just(Calendar::Days)]
}

fn any_style() -> impl Strategy<Value = Style> {
    prop_oneof![
        Just(Style::Short),
        Just(Style::Compact),
        Just(Style::Long),
        Just(Style::Clock),
        Just(Style::Iso),
    ]
}

fn any_unit() -> impl Strategy<Value = Unit> {
    proptest::sample::select(&UNITS[..])
}

fn any_round() -> impl Strategy<Value = Round> {
    prop_oneof![Just(Round::Down), Just(Round::Nearest), Just(Round::Up)]
}

fn any_format() -> impl Strategy<Value = (Format, Calendar, Unit)> {
    (
        any_style(),
        any_calendar(),
        any_unit(),
        any_unit(),
        0usize..5,
        any_round(),
    )
        .prop_map(|(style, calendar, largest, smallest, max_units, round)| {
            let format = Format::new()
                .style(style)
                .calendar(calendar)
                .largest(largest)
                .smallest(smallest)
                .max_units(max_units)
                .round(round);
            (format, calendar, largest)
        })
}

/// Well-formed spans with no space inside a number.
fn spans() -> impl Strategy<Value = String> {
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
        spans
            .into_iter()
            .map(|(n, a, u, b)| format!("{n}{a}{u}{b}"))
            .collect()
    })
}

/// Pieces of any grammar the parser knows, joined at random.
fn soup() -> impl Strategy<Value = String> {
    let pieces: &[&str] = &[
        "0",
        "1",
        "59",
        "60",
        "9",
        "18446744073709551615",
        "18446744073709551616",
        ".",
        ".5",
        ",",
        ", ",
        " ",
        "  ",
        "and",
        " and ",
        ":",
        "::",
        "P",
        "T",
        "PT",
        "p",
        "t",
        "Y",
        "M",
        "W",
        "D",
        "H",
        "S",
        "d",
        "h",
        "m",
        "s",
        "ms",
        "µs",
        "μs",
        "ns",
        "mo",
        "years",
        "hours",
        "minutes",
        "-",
        "+",
        "é",
        "١",
        "\u{a0}",
        "x",
    ];
    proptest::collection::vec(proptest::sample::select(pieces), 0..14)
        .prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(config())]

    /// Everything the root parser reads is read the same way here, unless the
    /// value is a fraction the root parser refuses.
    #[test]
    fn test_parse_agrees_with_the_root_parser(input in spans()) {
        let root = awhile::parse_duration(&input);
        let full = duration::parse(&input);
        match (&root, &full) {
            (Ok(a), Ok(b)) => prop_assert_eq!(a, b, "{:?}", input),
            (Err(a), Err(b)) => prop_assert_eq!(a, b, "{:?}", input),
            (Err(DurationError::NumberOverflow), Ok(_)) => {}
            _ => prop_assert!(false, "{:?}: {:?} vs {:?}", input, root, full),
        }
    }

    /// Nothing panics, and no byte offset in an error points outside the input.
    #[test]
    fn test_parse_survives_anything(input in prop_oneof![soup(), "\\PC{0,40}".prop_map(String::from)]) {
        for parser in [
            Parser::new(),
            Parser::new().bare_unit(Unit::Second).calendar(Calendar::Days),
        ] {
            match parser.parse(&input) {
                Ok(_) | Err(DurationError::Empty | DurationError::NumberOverflow) => {}
                Err(DurationError::InvalidCharacter(at) | DurationError::NumberExpected(at)) => {
                    prop_assert!(at <= input.len() && input.is_char_boundary(at), "{:?}", input);
                }
                Err(DurationError::UnknownUnit { start, end, unit, .. }) => {
                    prop_assert!(start <= end && end <= input.len(), "{:?}", input);
                    prop_assert_eq!(&input[start..end], unit.as_str());
                }
            }
        }
    }

    /// What is written without rounding is read back as the same value, in every
    /// style.
    #[test]
    fn test_written_durations_read_back(value in any_duration(), style in any_style(), calendar in any_calendar()) {
        let text = Format::new().style(style).calendar(calendar).display(value).to_string();
        let parsed = Parser::new().calendar(calendar).parse(&text);
        prop_assert_eq!(parsed, Ok(value), "{}", text);
    }

    /// Whatever the settings, the output reads back, and writing that value
    /// again gives the same text: it is already on the grid the settings set.
    #[test]
    fn test_rounded_durations_are_on_the_grid(value in any_duration(), (format, calendar, largest) in any_format()) {
        // A duration of more than about 570 years, counted in nanoseconds, is
        // a number too long for the parser, which reads at most 2^64.
        prop_assume!(largest >= Unit::Second || value.as_secs() < 18_000_000_000);
        let text = format.display(value).to_string();
        let parsed = Parser::new().calendar(calendar).parse(&text);
        prop_assert!(parsed.is_ok(), "{}: {:?}", text, parsed);
        let again = format.display(parsed.unwrap()).to_string();
        prop_assert_eq!(&again, &text);
    }

    /// With no unit limit the error is below one smallest unit, in the
    /// direction the rounding says. This needs a grid where every unit is a
    /// whole number of the smallest, which is true for the days calendar down
    /// to days and for the mean calendar down to seconds.
    #[test]
    fn test_rounding_error_is_bounded(
        value in any_duration().prop_filter("room to round up", |v| total(*v) + 400 * 86_400 * 1_000_000_000 <= total(Duration::MAX)),
        (calendar, smallest) in prop_oneof![
            proptest::sample::select(&UNITS[..4]).prop_map(|u| (Calendar::Mean, u)),
            proptest::sample::select(&UNITS[..7]).prop_map(|u| (Calendar::Days, u)),
        ],
        round in any_round(),
        style in prop_oneof![Just(Style::Short), Just(Style::Compact), Just(Style::Long)],
    ) {
        let format = Format::new().style(style).calendar(calendar).smallest(smallest).round(round);
        let text = format.display(value).to_string();
        let parsed = total(Parser::new().calendar(calendar).parse(&text).unwrap());
        let (before, size) = (total(value), nanos(smallest, calendar));
        match round {
            Round::Down => prop_assert!(parsed <= before && before - parsed < size, "{}", text),
            Round::Up => prop_assert!(parsed >= before && parsed - before < size, "{}", text),
            Round::Nearest => {
                let error = parsed.abs_diff(before);
                prop_assert!(error * 2 <= size, "{}", text);
            }
            _ => unreachable!("a new rounding mode needs a case here"),
        }
    }

    /// The text never has more units than the limit.
    #[test]
    fn test_max_units_is_respected(value in any_duration(), limit in 1usize..5, round in any_round()) {
        let text = Format::new().style(Style::Compact).max_units(limit).round(round).display(value).to_string();
        let spans = text.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).count();
        prop_assert!(spans <= limit, "{}", text);
    }

    /// Writing with the defaults is the root text.
    #[test]
    fn test_default_format_is_the_root_text(value in any_duration()) {
        prop_assert_eq!(
            Format::new().display(value).to_string(),
            awhile::format_duration(value).to_string()
        );
    }
}

fn any_time() -> impl Strategy<Value = SystemTime> {
    prop_oneof![
        (0u64..253_402_300_800, 0u32..1_000_000_000),
        // Where they are written with a day of month near the edges of the range.
        (253_402_300_000u64..253_402_300_800, 0u32..1_000_000_000),
        (0u64..90_000, 0u32..1_000_000_000),
    ]
    .prop_filter_map("not representable", |(secs, nanos)| {
        UNIX_EPOCH.checked_add(Duration::new(secs, nanos))
    })
}

fn any_offset() -> impl Strategy<Value = Offset> {
    (-1439i16..1440).prop_map(|m| Offset::from_minutes(m).unwrap())
}

fn any_precision() -> impl Strategy<Value = Precision> {
    prop_oneof![
        Just(Precision::Smart),
        Just(Precision::Seconds),
        Just(Precision::Millis),
        Just(Precision::Micros),
        Just(Precision::Nanos),
    ]
}

proptest! {
    #![proptest_config(config())]

    /// In UTC the text is the root text, and it reads back with both parsers.
    #[test]
    fn test_timestamp_utc_agrees_with_the_root_functions(time in any_time()) {
        let root = awhile::format_rfc3339(time).to_string();
        let full = timestamp::Format::new().display(time).unwrap().to_string();
        prop_assert_eq!(&root, &full);
        prop_assert_eq!(timestamp::parse(&full), Ok(time));
        prop_assert_eq!(awhile::parse_rfc3339(&full), Ok(time));
    }

    /// Any offset and precision: the text reads back to the same instant and
    /// offset, with only the digits the precision drops lost.
    #[test]
    fn test_timestamp_round_trips_with_any_offset(time in any_time(), offset in any_offset(), precision in any_precision()) {
        let format = timestamp::Format::new().offset(offset).precision(precision);
        // The offset can move the date past the edge of the range.
        let text = match format.display(time) {
            Ok(text) => text.to_string(),
            Err(_) => return Ok(()),
        };
        let (back, got) = timestamp::parse_with_offset(&text).unwrap();
        prop_assert_eq!(got, offset);
        let grain = match precision {
            Precision::Seconds => 1_000_000_000,
            Precision::Millis => 1_000_000,
            Precision::Micros => 1_000,
            _ => 1,
        };
        let sub = time.duration_since(UNIX_EPOCH).unwrap().subsec_nanos();
        let expected = time - Duration::from_nanos(u64::from(sub % grain));
        prop_assert_eq!(back, expected, "{}", text);
    }

    /// Parsing never panics, and what it accepts it can write and read again.
    #[test]
    fn test_timestamp_parse_survives_anything(input in timestamp_like()) {
        if let Ok((time, offset)) = timestamp::parse_with_offset(&input) {
            let text = timestamp::Format::new().offset(offset).precision(Precision::Nanos).display(time);
            if let Ok(text) = text {
                prop_assert_eq!(timestamp::parse(&text.to_string()), Ok(time));
            }
        }
    }

    #[test]
    fn test_timestamp_parse_survives_any_string(input in "\\PC{0,40}") {
        let _ = timestamp::parse(&input);
    }

    /// On canonical text from 1970 on, with a `Z`, the root parser and this one agree.
    #[test]
    fn test_timestamp_agrees_with_the_root_parser_on_canonical_text(
        year in 1970u32..10_000, month in 0u32..14, day in 0u32..33, hour in 0u32..25,
        minute in 0u32..61, second in 0u32..60, fraction in proptest::option::of("[0-9]{1,12}"),
    ) {
        let fraction = fraction.map_or(String::new(), |f| format!(".{f}"));
        let input = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{fraction}Z");
        let root = awhile::parse_rfc3339(&input);
        let full = timestamp::parse(&input);
        match (root, full) {
            (Ok(a), Ok(b)) => prop_assert_eq!(a, b, "{}", input),
            (Err(_), Err(_)) => {}
            (root, full) => prop_assert!(false, "{}: {:?} vs {:?}", input, root, full),
        }
    }
}

/// Strings shaped like timestamps, with every field free to be wrong.
fn timestamp_like() -> impl Strategy<Value = String> {
    let year = prop_oneof![1960u32..2100, 0u32..10_000];
    let fields = (year, 0u32..15, 0u32..34, 0u32..26, 0u32..62, 0u32..63);
    let separator = proptest::sample::select(&["T", "T", "T", " ", "t", "_"][..]);
    let tail = prop_oneof![
        proptest::sample::select(
            &[
                "", "Z", "z", "+00:00", "-00:00", "+05:30", "-23:59", "+24:00", "+00:60", "+0000",
                "Zx", "Z+00:00", "+00:00Z", ".", ".Z", " Z", "é", "−05:30",
            ][..]
        )
        .prop_map(String::from),
        ("[0-9]{0,12}", "(Z|z|[+-][0-9]{2}:[0-9]{2}|[Z+0-9:x]{0,8})?")
            .prop_map(|(frac, zone)| format!(".{frac}{zone}")),
    ];
    (fields, separator, tail).prop_map(|((y, mo, d, h, mi, s), sep, tail)| {
        format!("{y:04}-{mo:02}-{d:02}{sep}{h:02}:{mi:02}:{s:02}{tail}")
    })
}

#[test]
fn test_named_cases_from_the_issue_trackers() {
    // Zone-less input is not read as UTC.
    assert!(timestamp::parse("2022-07-12T12:01:48").is_err());
    // Junk after the zone.
    assert!(timestamp::parse("2018-02-14T00:28:07Z!!!!Z").is_err());
    assert!(timestamp::parse("2018-02-14T00:28:07.5+01:00Z").is_err());
    // An offset after a fraction is applied, not ignored.
    let a = timestamp::parse("2018-02-14T00:28:07.5+01:00").unwrap();
    let b = timestamp::parse("2018-02-13T23:28:07.5Z").unwrap();
    assert_eq!(a, b);
    // An empty fraction, and a leap second at the wrong time.
    assert!(timestamp::parse("2018-02-14T00:28:07.Z").is_err());
    assert!(timestamp::parse("2018-02-14T00:28:60Z").is_err());
    // Fractions of an hour that are exact, and ones that are not.
    assert_eq!(duration::parse("0.0001h"), Ok(Duration::from_millis(360)));
    assert_eq!(duration::parse("0.00001d"), Ok(Duration::from_millis(864)));
    assert!(duration::parse("0.0000000000001d").is_err());
    // A space inside a number.
    assert!(duration::parse("1 2h").is_err());
    assert!(duration::parse("1. 5s").is_err());
    // Bare numbers.
    assert!(duration::parse("3600").is_err());
    assert_eq!(
        Parser::new().bare_unit(Unit::Second).parse("3600"),
        Ok(Duration::from_secs(3600))
    );
    // Month against minute.
    assert_eq!(duration::parse("1M"), Ok(Duration::from_secs(2_630_016)));
    assert_eq!(duration::parse("1m"), Ok(Duration::from_secs(60)));
    // Largest N units.
    let rough = Format::new().max_units(1);
    assert_eq!(
        rough
            .display(Duration::new(3 * 86_400 + 7_200, 5))
            .to_string(),
        "3days"
    );
    // Duration::MAX.
    let max = Format::new().display(Duration::MAX).to_string();
    assert_eq!(duration::parse(&max), Ok(Duration::MAX));
}

#[test]
fn test_every_unit_name_in_every_style_reads_back() {
    for unit in UNITS {
        let one = Duration::from_nanos(
            u64::try_from(nanos(unit, Calendar::Mean).min(u128::from(u64::MAX))).unwrap(),
        );
        for style in [Style::Short, Style::Compact, Style::Long] {
            let text = Format::new()
                .style(style)
                .largest(unit)
                .smallest(unit)
                .display(one)
                .to_string();
            if nanos(unit, Calendar::Mean) <= u128::from(u64::MAX) {
                assert_eq!(duration::parse(&text), Ok(one), "{unit:?} {style:?} {text}");
            }
        }
    }
}

#[test]
fn test_very_long_input_is_handled_without_panic() {
    let n = if cfg!(miri) { 2_000 } else { 1_000_000 };
    let inputs = [
        "9".repeat(n),
        " ".repeat(n),
        "1s ".repeat(n / 3),
        "1s, and ".repeat(n / 8),
        format!("1.{}s", "0".repeat(n)),
        format!("1.{}1s", "0".repeat(n)),
        format!("PT{}S", "1".repeat(n)),
        format!("{}:00:00", "1".repeat(n)),
        "é".repeat(n),
        format!("1h{}", ",".repeat(n)),
    ];
    for input in &inputs {
        let _ = duration::parse(input);
        let _ = Parser::new().bare_unit(Unit::Second).parse(input);
        let _ = awhile::parse_duration(input);
    }
    // A million spans add up without overflow.
    let ones = "1s ".repeat(n / 3);
    assert_eq!(
        duration::parse(&ones),
        Ok(Duration::from_secs((n / 3) as u64))
    );
    let stamps = [
        format!("2018-02-14T00:28:07.{}Z", "9".repeat(n)),
        format!("2018-02-14T00:28:07{}", "Z".repeat(n)),
        "9".repeat(n),
        "é".repeat(n),
    ];
    for input in &stamps {
        let _ = timestamp::parse(input);
    }
    assert!(timestamp::parse(&stamps[0]).is_ok());
}
