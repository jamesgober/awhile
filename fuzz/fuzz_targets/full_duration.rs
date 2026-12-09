//! `awhile::duration::parse` never panics, and what it reads is written and read back.
#![no_main]

use awhile::duration::{Calendar, Format, Parser, Style, Unit};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &str| {
    for calendar in [Calendar::Mean, Calendar::Days] {
        for parser in [
            Parser::new().calendar(calendar),
            Parser::new().calendar(calendar).bare_unit(Unit::Millisecond),
        ] {
            let value = match parser.parse(input) {
                Ok(value) => value,
                Err(_) => continue,
            };
            for style in [Style::Short, Style::Compact, Style::Long, Style::Clock, Style::Iso] {
                let text = Format::new().style(style).calendar(calendar).display(value).to_string();
                assert_eq!(Parser::new().calendar(calendar).parse(&text), Ok(value), "{text}");
            }
        }
    }
    // Everything the root parser reads is read the same way, unless it is a
    // fraction it refuses or has a space inside a number.
    if let Ok(root) = awhile::parse_duration(input) {
        let has_space_in_number = input
            .split(|c: char| c.is_ascii_alphabetic() || c == 'µ')
            .any(|part| part.trim().contains(char::is_whitespace));
        if !has_space_in_number {
            assert_eq!(awhile::duration::parse(input), Ok(root), "{input:?}");
        }
    }
});
