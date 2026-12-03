//! `parse_duration` never panics, agrees with humantime, and round-trips.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &str| {
    let ours = awhile::parse_duration(input);
    if let Ok(value) = ours {
        let text = awhile::format_duration(value).to_string();
        assert_eq!(awhile::parse_duration(&text), Ok(value));
        assert_eq!(text, humantime::format_duration(value).to_string());
    }
    // humantime 2.4.0 panics when nanoseconds carry past `u64::MAX` seconds,
    // and libFuzzer stops on any panic. Such input needs twenty digits.
    let digits = input.bytes().filter(u8::is_ascii_digit).count();
    if digits >= 20 {
        return;
    }
    match (ours, humantime::parse_duration(input)) {
        (Ok(a), Ok(b)) => assert_eq!(a, b),
        // Compare messages; only this variant's position differs by design.
        (Err(a), Err(b)) => {
            if !matches!(a, awhile::DurationError::NumberExpected(_)) {
                assert_eq!(a.to_string(), b.to_string());
            } else {
                assert!(matches!(b, humantime::DurationError::NumberExpected(_)));
            }
        }
        (a, b) => panic!("{a:?} vs {b:?}"),
    }
});
