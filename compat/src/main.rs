//! Deserializes the same strings into `std::time::Duration` twice, once with
//! `awhile::serde` and once with jiff's helper,
//! `jiff::fmt::serde::unsigned_duration::required`, and checks which strings
//! each accepts. Exits with an error if any result differs from the table below.
//!
//! ```text
//! cargo run --manifest-path compat/Cargo.toml
//! ```

use std::process::ExitCode;
use std::time::Duration;

use serde::Deserialize;

#[derive(Deserialize)]
struct Awhile(#[serde(with = "awhile::serde")] Duration);

#[derive(Deserialize)]
struct Jiff(#[serde(with = "jiff::fmt::serde::unsigned_duration::required")] Duration);

#[derive(Clone, Copy)]
enum Accepts {
    Both,
    OnlyAwhile,
    OnlyJiff,
}

const CASES: &[(&str, &str, Accepts)] = &[
    ("common", "250ms", Accepts::Both),
    ("common", "90s", Accepts::Both),
    ("common", "1h 30m", Accepts::Both),
    ("days", "7d", Accepts::OnlyAwhile),
    ("days", "1 day", Accepts::OnlyAwhile),
    ("weeks", "2weeks", Accepts::OnlyAwhile),
    ("months", "1 month", Accepts::OnlyAwhile),
    ("months", "1M", Accepts::OnlyAwhile),
    ("years", "1y", Accepts::OnlyAwhile),
    ("bare zero", "0", Accepts::OnlyAwhile),
    ("repeated unit", "1h 1h", Accepts::OnlyAwhile),
    ("out of order", "1m 1h", Accepts::OnlyAwhile),
    ("ISO 8601", "PT1H30M", Accepts::OnlyJiff),
    ("clock form", "01:30:00", Accepts::OnlyJiff),
    ("commas", "2 hours, 30 minutes", Accepts::OnlyJiff),
];

/// Calendar units that jiff's `Span` type parses, although the helper does not.
const SPAN_CASES: &[&str] = &["7d", "1 day", "2weeks", "1 month", "1y"];

fn show(result: &Result<Duration, serde_json::Error>) -> String {
    match result {
        Ok(duration) => awhile::format_duration(*duration).to_string(),
        Err(error) => format!("error: {error}"),
    }
}

fn main() -> ExitCode {
    let mut failures = 0;

    for &(kind, input, expected) in CASES {
        let json = format!("\"{input}\"");
        let ours = serde_json::from_str::<Awhile>(&json).map(|v| v.0);
        let theirs = serde_json::from_str::<Jiff>(&json).map(|v| v.0);

        let as_expected = match (expected, &ours, &theirs) {
            (Accepts::Both, Ok(a), Ok(b)) => a == b,
            (Accepts::OnlyAwhile, Ok(_), Err(_)) => true,
            (Accepts::OnlyJiff, Err(_), Ok(_)) => true,
            _ => false,
        };
        if !as_expected {
            failures += 1;
        }

        let mark = if as_expected { "" } else { "  <- UNEXPECTED" };
        println!("{kind}: {input:?}{mark}");
        println!("    awhile      {}", show(&ours));
        println!("    jiff 1.1.0  {}", show(&theirs));
    }

    println!("\njiff::Span:");
    for &input in SPAN_CASES {
        match input.parse::<jiff::Span>() {
            Ok(span) => println!("    {input:?} parses as {span}"),
            Err(error) => {
                failures += 1;
                println!("    {input:?} UNEXPECTED error: {error}");
            }
        }
    }

    if failures == 0 {
        println!("\nAll results are as expected.");
        ExitCode::SUCCESS
    } else {
        println!("\n{failures} unexpected result(s).");
        ExitCode::FAILURE
    }
}
