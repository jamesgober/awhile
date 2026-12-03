//! `parse_rfc3339_weak` never panics, accepts nothing humantime rejects, and
//! agrees with it on every value.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &str| {
    match (awhile::parse_rfc3339_weak(input), humantime::parse_rfc3339_weak(input)) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a, b);
            let text = awhile::format_rfc3339_nanos(a).to_string();
            assert_eq!(text, humantime::format_rfc3339_nanos(a).to_string());
            assert_eq!(awhile::parse_rfc3339_weak(&text), Ok(a));
        }
        (Err(_), Err(_)) => {}
        // By design: a bad time zone is refused instead of read as UTC.
        (Err(awhile::TimestampError::InvalidFormat(at)), Ok(_)) => {
            assert!(!matches!(&input.as_bytes()[at..], b"" | b"Z" | b"+00:00"));
        }
        (a, b) => panic!("{a:?} vs {b:?}"),
    }
});
