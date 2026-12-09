//! `awhile::serde` against `humantime-serde` 1.1.1: the same values in, the same
//! text out, and the same strings refused.

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Ours {
    #[serde(with = "awhile::serde")]
    duration: Duration,
    #[serde(default, with = "awhile::serde::option")]
    maybe: Option<Duration>,
    #[serde(with = "awhile::serde")]
    time: SystemTime,
}

#[derive(Serialize, Deserialize)]
struct Theirs {
    #[serde(with = "humantime_serde")]
    duration: Duration,
    #[serde(default, with = "humantime_serde")]
    maybe: Option<Duration>,
    #[serde(with = "humantime_serde")]
    time: SystemTime,
}

// Not here: `18446744073709551615s 1000000000ns`, which panics in humantime and is
// an error in awhile.
const DURATIONS: &[&str] = &[
    "0",
    "1s",
    "1h 30m",
    "2days 4h",
    "1.5s",
    "1 000ms",
    "1m1m",
    "18446744073709551615s",
    "0.5ns",
    "1h-",
    "  x",
    "",
    "5",
    "1 hour",
    "3m 2",
    "9999999999999999999999y",
];

const TIMES: &[&str] = &[
    "2018-02-14T00:28:07Z",
    "2018-02-14T00:28:07.133456789Z",
    "2018-02-14 00:28:07",
    "2018-02-14T00:28:07+00:00",
    "1970-01-01T00:00:00Z",
    "9999-12-31T23:59:59Z",
    "2018-02-14T00:28:07+05:30",
    "2018-02-14T00:28:07Zjunk",
    "2018-13-14T00:28:07Z",
    "2018-02-14",
    "",
];

fn json(duration: &str, time: &str) -> String {
    format!(r#"{{"duration":"{duration}","time":"{time}"}}"#)
}

#[test]
fn test_durations_read_and_write_as_humantime_serde_does() {
    for input in DURATIONS {
        let text = json(input, "2018-02-14T00:28:07Z");
        let ours: Result<Ours, _> = serde_json::from_str(&text);
        let theirs: Result<Theirs, _> = serde_json::from_str(&text);
        match (ours, theirs) {
            (Ok(ours), Ok(theirs)) => {
                assert_eq!(ours.duration, theirs.duration, "{input:?}");
                assert_eq!(ours.maybe, theirs.maybe, "{input:?}");
                assert_eq!(
                    serde_json::to_string(&ours).unwrap(),
                    serde_json::to_string(&theirs).unwrap(),
                    "{input:?}"
                );
            }
            (Err(_), Err(_)) => {}
            (ours, theirs) => panic!(
                "{input:?}: ours ok={} theirs ok={}",
                ours.is_ok(),
                theirs.is_ok()
            ),
        }
    }
}

#[test]
fn test_times_read_and_write_as_humantime_serde_does() {
    for input in TIMES {
        let text = json("1s", input);
        let ours: Result<Ours, _> = serde_json::from_str(&text);
        let theirs: Result<Theirs, _> = serde_json::from_str(&text);
        match (ours, theirs) {
            (Ok(ours), Ok(theirs)) => {
                assert_eq!(ours.time, theirs.time, "{input:?}");
                assert_eq!(
                    serde_json::to_string(&ours).unwrap(),
                    serde_json::to_string(&theirs).unwrap(),
                    "{input:?}"
                );
            }
            (Err(_), Err(_)) => {}
            (ours, theirs) => {
                // The documented differences: a zone other than Z or +00:00, and
                // anything after the zone, are errors here and silently UTC there.
                if input.contains("+05:30") || input.contains("junk") {
                    assert!(ours.is_err() && theirs.is_ok(), "{input:?}");
                } else {
                    // On 32-bit targets humantime stops at the year 2038, and
                    // awhile reads the time.
                    assert!(
                        cfg!(target_pointer_width = "32")
                            && input.starts_with("9999")
                            && ours.is_ok()
                            && theirs.is_err(),
                        "{input:?}: ours ok={} theirs ok={}",
                        ours.is_ok(),
                        theirs.is_ok()
                    );
                }
            }
        }
    }
}

#[test]
fn test_option_and_missing_key_match() {
    for text in [
        r#"{"duration":"1s","time":"2018-02-14T00:28:07Z"}"#,
        r#"{"duration":"1s","maybe":null,"time":"2018-02-14T00:28:07Z"}"#,
        r#"{"duration":"1s","maybe":"2m","time":"2018-02-14T00:28:07Z"}"#,
    ] {
        let ours: Ours = serde_json::from_str(text).unwrap();
        let theirs: Theirs = serde_json::from_str(text).unwrap();
        assert_eq!(ours.maybe, theirs.maybe, "{text}");
    }
}
