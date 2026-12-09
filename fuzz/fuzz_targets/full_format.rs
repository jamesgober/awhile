//! Whatever the settings, what `Format` writes can be read back, and is already
//! on the grid the settings set.
#![no_main]

use awhile::duration::{Calendar, Format, Parser, Round, Style, Unit};
use libfuzzer_sys::fuzz_target;
use std::time::Duration;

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

fuzz_target!(|data: &[u8]| {
    if data.len() < 20 {
        return;
    }
    let secs = u64::from_le_bytes(data[0..8].try_into().unwrap());
    let nanos = u32::from_le_bytes(data[8..12].try_into().unwrap()) % 1_000_000_000;
    let style = [Style::Short, Style::Compact, Style::Long, Style::Clock, Style::Iso][usize::from(data[12]) % 5];
    let calendar = [Calendar::Mean, Calendar::Days][usize::from(data[13]) % 2];
    let largest = UNITS[usize::from(data[14]) % 10];
    let smallest = UNITS[usize::from(data[15]) % 10];
    let max_units = usize::from(data[16]) % 6;
    let round = [Round::Down, Round::Nearest, Round::Up][usize::from(data[17]) % 3];
    let value = Duration::new(secs, nanos);

    let format = Format::new()
        .style(style)
        .calendar(calendar)
        .largest(largest)
        .smallest(smallest)
        .max_units(max_units)
        .round(round);
    let text = format.display(value).to_string();
    // Hundreds of billions of years counted in nanoseconds make a number the
    // parser, which reads at most 2^64, cannot hold.
    if largest < Unit::Second && secs >= 18_000_000_000 {
        return;
    }
    let parsed = Parser::new().calendar(calendar).parse(&text).expect(&text);
    assert_eq!(format.display(parsed).to_string(), text);
});
