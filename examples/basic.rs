//! `cargo run --example basic -- "1h 30m"`

use std::time::SystemTime;

fn main() -> Result<(), awhile::DurationError> {
    let input = std::env::args().nth(1).unwrap_or_else(|| "1h 30m".into());
    let duration = awhile::parse_duration(&input)?;
    println!("{} seconds", duration.as_secs_f64());
    println!("{}", awhile::format_duration(duration));
    println!("now: {}", awhile::format_rfc3339_seconds(SystemTime::now()));
    Ok(())
}
