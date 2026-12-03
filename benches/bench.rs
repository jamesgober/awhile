//! The same inputs through awhile and humantime.

use std::hint::black_box;
use std::time::{Duration, UNIX_EPOCH};

use criterion::{Criterion, criterion_group, criterion_main};

fn bench(c: &mut Criterion) {
    let short = "1h 30m";
    let long = "2years 1month 15days 5h 59m 1s 123ms 456us 789ns";
    let stamp = "2018-02-14T00:28:07.133456789Z";
    let duration = Duration::new(68_000_000, 123_456_789);
    let time = UNIX_EPOCH + Duration::new(1_518_568_087, 133_456_700);

    macro_rules! pair {
        ($name:literal, |$krate:ident| $body:expr) => {{
            let mut group = c.benchmark_group($name);
            group.bench_function("awhile", |b| {
                use awhile as $krate;
                b.iter(|| $body)
            });
            group.bench_function("humantime", |b| {
                use humantime as $krate;
                b.iter(|| $body)
            });
            group.finish();
        }};
    }

    let mut out = String::with_capacity(128);

    pair!("parse_duration/short", |k| k::parse_duration(black_box(
        short
    )));
    pair!("parse_duration/long", |k| k::parse_duration(black_box(
        long
    )));
    pair!("format_duration", |k| {
        use std::fmt::Write;
        out.clear();
        let _ = write!(out, "{}", k::format_duration(black_box(duration)));
        black_box(out.len())
    });
    pair!("parse_rfc3339", |k| k::parse_rfc3339(black_box(stamp)));
    pair!("format_rfc3339", |k| {
        use std::fmt::Write;
        out.clear();
        let _ = write!(out, "{}", k::format_rfc3339(black_box(time)));
        black_box(out.len())
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
