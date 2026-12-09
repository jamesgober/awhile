//! `awhile::timestamp::parse` never panics, and what it reads is written and read back.
//!
//! The input is also built into the shape of a timestamp, so most runs get past
//! the date and time and reach the fraction and the zone.
#![no_main]

use awhile::timestamp::{self, Format, Precision};
use libfuzzer_sys::fuzz_target;

fn check(input: &str) {
    let (time, offset) = match timestamp::parse_with_offset(input) {
        Ok(parsed) => parsed,
        Err(_) => return,
    };
    assert_eq!(timestamp::parse(input), Ok(time));
    let format = Format::new().offset(offset).precision(Precision::Nanos);
    // The offset can put the written date outside 0000 to 9999.
    if let Ok(text) = format.display(time) {
        assert_eq!(
            timestamp::parse_with_offset(&text.to_string()),
            Ok((time, offset))
        );
    }
    // UTC text in the root range is the same text the root functions write.
    if let Ok(text) = Format::new().display(time) {
        let root = awhile::format_rfc3339(time).to_string();
        if root != "out-of-range" {
            assert_eq!(text.to_string(), root);
        }
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        check(text);
    }
    if data.len() < 8 {
        return;
    }
    let year = u16::from_le_bytes([data[0], data[1]]) % 10_000;
    let (month, day) = (data[2] % 14, data[3] % 33);
    let (hour, minute, second) = (data[4] % 26, data[5] % 62, data[6] % 63);
    let separator = ['T', 't', ' '][usize::from(data[7]) % 3];
    let tail = String::from_utf8_lossy(&data[8..]);
    check(&format!(
        "{year:04}-{month:02}-{day:02}{separator}{hour:02}:{minute:02}:{second:02}{tail}"
    ));
});
