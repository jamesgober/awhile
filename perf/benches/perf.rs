//! The same inputs through this checkout, awhile 0.1.0 and humantime 2.4.0,
//! in one binary. Then the functions that only this checkout has.

use std::fmt::Write;
use std::time::{Duration, UNIX_EPOCH};

use awhile::duration::{Format, Round, Style, Unit};
use awhile::timestamp;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn same_functions(c: &mut Criterion) {
    let short = "1h 30m";
    let long = "2years 1month 15days 5h 59m 1s 123ms 456us 789ns";
    let stamp = "2018-02-14T00:28:07.133456789Z";
    let duration = Duration::new(68_000_000, 123_456_789);
    let time = UNIX_EPOCH + Duration::new(1_518_568_087, 133_456_700);
    let mut out = String::with_capacity(128);

    macro_rules! trio {
        ($name:literal, |$k:ident| $body:expr) => {{
            let mut group = c.benchmark_group($name);
            group.bench_function("awhile", |b| {
                use awhile as $k;
                b.iter(|| $body)
            });
            group.bench_function("awhile 0.1.0", |b| {
                use awhile_010 as $k;
                b.iter(|| $body)
            });
            group.bench_function("humantime", |b| {
                use humantime as $k;
                b.iter(|| $body)
            });
            group.finish();
        }};
    }

    trio!("parse_duration/short", |k| k::parse_duration(black_box(short)));
    trio!("parse_duration/long", |k| k::parse_duration(black_box(long)));
    trio!("format_duration", |k| {
        out.clear();
        let _ = write!(out, "{}", k::format_duration(black_box(duration)));
        black_box(out.len())
    });
    trio!("parse_rfc3339", |k| k::parse_rfc3339(black_box(stamp)));
    trio!("format_rfc3339", |k| {
        out.clear();
        let _ = write!(out, "{}", k::format_rfc3339(black_box(time)));
        black_box(out.len())
    });
}

fn new_functions(c: &mut Criterion) {
    let duration = Duration::new(68_000_000, 123_456_789);
    let time = UNIX_EPOCH + Duration::new(1_518_568_087, 133_456_700);
    let mut out = String::with_capacity(128);
    let mut group = c.benchmark_group("new");

    group.bench_function("duration::parse spans", |b| {
        b.iter(|| awhile::duration::parse(black_box("2years 1month 15days 5h 59m 1s 123ms 456us 789ns")))
    });
    group.bench_function("duration::parse iso", |b| {
        b.iter(|| awhile::duration::parse(black_box("P2Y1M15DT5H59M1.123456789S")))
    });
    group.bench_function("duration::parse clock", |b| {
        b.iter(|| awhile::duration::parse(black_box("1234:56:07.123456789")))
    });
    group.bench_function("duration::parse words", |b| {
        b.iter(|| awhile::duration::parse(black_box("3 hours, 25 minutes and 41 seconds")))
    });
    for (name, format) in [
        ("default", Format::new()),
        ("two units", Format::new().max_units(2)),
        ("long", Format::new().style(Style::Long)),
        ("iso", Format::new().style(Style::Iso)),
        ("clock", Format::new().style(Style::Clock)),
        ("to the minute", Format::new().smallest(Unit::Minute).round(Round::Nearest)),
    ] {
        group.bench_function(format!("Format {name}"), |b| {
            b.iter(|| {
                out.clear();
                let _ = write!(out, "{}", format.display(black_box(duration)));
                black_box(out.len())
            })
        });
    }
    group.bench_function("timestamp::parse utc", |b| {
        b.iter(|| timestamp::parse(black_box("2018-02-14T00:28:07.133456789Z")))
    });
    group.bench_function("timestamp::parse offset", |b| {
        b.iter(|| timestamp::parse(black_box("2018-02-14T05:58:07.133456789+05:30")))
    });
    group.bench_function("timestamp::Format", |b| {
        let format = timestamp::Format::new();
        b.iter(|| {
            out.clear();
            let _ = write!(out, "{}", format.display(black_box(time)).unwrap());
            black_box(out.len())
        })
    });
    group.finish();
}

criterion_group!(benches, same_functions, new_functions);
criterion_main!(benches);
