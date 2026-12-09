//! `cargo run --example extended -- "PT1H30M"`
//!
//! Reads a duration in any form `awhile::duration::parse` accepts, then writes it
//! several ways, and shows a timestamp with an offset.

use std::time::{Duration, UNIX_EPOCH};

use awhile::duration::{self, Format, Round, Style, Unit};
use awhile::timestamp::{self, Offset};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "1h 23m 45s 600ms".into());
    let value = duration::parse(&input)?;

    println!("default:   {}", Format::new().display(value));
    println!("two units: {}", Format::new().max_units(2).display(value));
    let to_minute = Format::new().smallest(Unit::Minute).round(Round::Nearest);
    println!("to minute: {}", to_minute.display(value));
    println!(
        "long:      {}",
        Format::new().style(Style::Long).display(value)
    );
    println!(
        "clock:     {}",
        Format::new().style(Style::Clock).display(value)
    );
    println!(
        "iso 8601:  {}",
        Format::new().style(Style::Iso).display(value)
    );

    let at = timestamp::parse("2018-02-14T05:58:07+05:30")?;
    assert_eq!(at, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
    let local = timestamp::Format::new().offset(Offset::from_minutes(-480).unwrap());
    println!("{}", local.display(at)?);
    Ok(())
}
