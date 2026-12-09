//! The `serde` module: round trips, options, errors.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use awhile::serde::Serde;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Config {
    #[serde(with = "awhile::serde")]
    timeout: Duration,
    #[serde(default, with = "awhile::serde")]
    retry: Option<Duration>,
    #[serde(with = "awhile::serde")]
    since: SystemTime,
    #[serde(default, with = "awhile::serde::option")]
    until: Option<SystemTime>,
}

#[test]
fn test_serde_round_trip_with_values_present() {
    let json = r#"{"timeout":"15 seconds","retry":"7d","since":"2018-05-11 18:28:30","until":"2018-05-11T18:28:30Z"}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.timeout, Duration::from_secs(15));
    assert_eq!(config.retry, Some(Duration::from_secs(7 * 86_400)));
    assert_eq!(
        config.since,
        UNIX_EPOCH + Duration::from_secs(1_526_063_310)
    );
    assert_eq!(
        serde_json::to_string(&config).unwrap(),
        r#"{"timeout":"15s","retry":"7days","since":"2018-05-11T18:28:30Z","until":"2018-05-11T18:28:30Z"}"#
    );
}

#[test]
fn test_serde_option_missing_and_null_are_none() {
    for json in [
        r#"{"timeout":"1s","since":"2018-05-11T18:28:30Z"}"#,
        r#"{"timeout":"1s","since":"2018-05-11T18:28:30Z","retry":null,"until":null}"#,
    ] {
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!((config.retry, config.until), (None, None));
        let written = serde_json::to_string(&config).unwrap();
        assert!(written.contains(r#""retry":null"#), "{written}");
    }
}

#[test]
fn test_serde_error_says_what_and_where() {
    let error = serde_json::from_str::<Serde<Duration>>(r#""5 parsecs""#).unwrap_err();
    let text = error.to_string();
    assert!(text.contains(r#"invalid value: string "5 parsecs", expected a duration"#));
    assert!(text.contains(r#"unknown time unit "parsecs""#), "{text}");

    let error = serde_json::from_str::<Serde<SystemTime>>(r#""2018-13-01T00:00:00Z""#);
    let text = error.unwrap_err().to_string();
    assert!(text.contains("out of range at 5"), "{text}");
}

#[test]
fn test_serde_wrong_type_is_an_error() {
    assert!(serde_json::from_str::<Serde<Duration>>("5").is_err());
    assert!(serde_json::from_str::<Serde<SystemTime>>("null").is_err());
}

#[test]
fn test_serde_unrepresentable_time_is_an_error_not_a_panic() {
    let before = UNIX_EPOCH.checked_sub(Duration::from_secs(1)).unwrap();
    let error = serde_json::to_string(&Serde::from(before)).unwrap_err();
    assert!(error.to_string().contains("before 1970"));
    assert!(serde_json::to_string(&Serde::from(Some(before))).is_err());
}

#[test]
fn test_serde_wrapper_in_collections() {
    let list: Vec<Serde<Option<Duration>>> = serde_json::from_str(r#"["1m",null]"#).unwrap();
    assert_eq!(*list[0], Some(Duration::from_secs(60)));
    assert_eq!(list[1].into_inner(), None);
    assert_eq!(serde_json::to_string(&list).unwrap(), r#"["1m",null]"#);
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Plain {
    wait: awhile::Duration,
    at: awhile::Timestamp,
    #[serde(default)]
    again: Option<awhile::Duration>,
}

#[test]
fn test_serde_wrapper_types_need_no_attribute() {
    let json = r#"{"wait":"1h 30m","at":"2018-05-11 18:28:30","again":"1s"}"#;
    let plain: Plain = serde_json::from_str(json).unwrap();
    assert_eq!(
        plain.wait,
        awhile::Duration::from(Duration::from_secs(5400))
    );
    assert_eq!(
        serde_json::to_string(&plain).unwrap(),
        r#"{"wait":"1h 30m","at":"2018-05-11T18:28:30Z","again":"1s"}"#
    );
    let none: Plain = serde_json::from_str(r#"{"wait":"1s","at":"2018-05-11T18:28:30Z"}"#).unwrap();
    assert_eq!(none.again, None);
    let error =
        serde_json::from_str::<Plain>(r#"{"wait":"1 fortnight","at":"2018-05-11T18:28:30Z"}"#);
    assert!(error.unwrap_err().to_string().contains("unknown time unit"));
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Full {
    #[serde(with = "awhile::serde::extended")]
    every: Duration,
    #[serde(default, with = "awhile::serde::extended::option")]
    grace: Option<Duration>,
    #[serde(with = "awhile::serde::extended")]
    starts: SystemTime,
    #[serde(default, with = "awhile::serde::extended::option")]
    ends: Option<SystemTime>,
}

#[test]
fn test_serde_extended_reads_more_and_writes_the_same_text() {
    let json = r#"{"every":"PT1H30M","grace":"1 minute and 30 seconds","starts":"2018-05-11T23:58:30+05:30","ends":"1969-07-20T20:17:40Z"}"#;
    let full: Full = serde_json::from_str(json).unwrap();
    assert_eq!(full.every, Duration::from_secs(5400));
    assert_eq!(full.grace, Some(Duration::from_secs(90)));
    assert_eq!(full.starts, UNIX_EPOCH + Duration::from_secs(1_526_063_310));
    if let Some(ends) = full.ends {
        assert_eq!(ends, UNIX_EPOCH - Duration::new(14_182_940, 0));
    }
    assert_eq!(
        serde_json::to_string(&full).unwrap(),
        format!(
            r#"{{"every":"1h 30m","grace":"1m 30s","starts":"2018-05-11T18:28:30Z","ends":{}}}"#,
            if full.ends.is_some() {
                r#""1969-07-20T20:17:40Z""#
            } else {
                "null"
            }
        )
    );
}

#[test]
fn test_serde_extended_is_stricter_where_the_full_parsers_are() {
    use awhile::serde::extended;
    assert!(
        serde_json::from_str::<extended::Serde<SystemTime>>(r#""2018-05-11 18:28:30""#).is_err()
    );
    assert!(serde_json::from_str::<Serde<SystemTime>>(r#""2018-05-11 18:28:30""#).is_ok());
    assert!(serde_json::from_str::<extended::Serde<Duration>>(r#""1 2h""#).is_err());
    assert!(serde_json::from_str::<Serde<Duration>>(r#""1 2h""#).is_ok());
    let error = serde_json::from_str::<extended::Serde<Duration>>(r#""PT""#).unwrap_err();
    assert!(error.to_string().contains("expected a duration"), "{error}");
}

#[test]
fn test_serde_extended_serializing_an_unwritable_time_is_an_error() {
    use awhile::serde::extended;
    let far = UNIX_EPOCH + Duration::from_secs(300_000_000_000);
    let error = serde_json::to_string(&extended::Serde::from(far)).unwrap_err();
    assert!(error.to_string().contains("year 9999"), "{error}");
}
