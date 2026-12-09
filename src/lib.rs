//! Parse and format human-readable durations and RFC 3339 timestamps.
//!
//! The function names, wrapper types and accepted grammar follow
//! [`humantime`](https://docs.rs/humantime) 2.4, so moving a crate over is mostly
//! replacing `humantime::` with `awhile::`. The README lists every difference.
//!
//! ```
//! # #[cfg(feature = "std")] {
//! use std::time::{Duration, UNIX_EPOCH};
//!
//! let timeout = awhile::parse_duration("1h 30m").unwrap();
//! assert_eq!(timeout, Duration::from_secs(5400));
//! assert_eq!(awhile::format_duration(timeout).to_string(), "1h 30m");
//!
//! let at = awhile::parse_rfc3339("2018-02-14T00:28:07Z").unwrap();
//! assert_eq!(at, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
//! assert_eq!(awhile::format_rfc3339(at).to_string(), "2018-02-14T00:28:07Z");
//! # }
//! ```
//!
//! The [`duration`] and `timestamp` modules are for new code. They read more
//! forms (ISO 8601, `1:30:00`, real UTC offsets, dates before 1970), refuse the
//! sloppy ones, and write only as much as you ask for.
//!
//! ```
//! # #[cfg(feature = "std")] {
//! use std::time::Duration;
//! use awhile::duration::{self, Format};
//!
//! assert_eq!(duration::parse("PT1H30M"), Ok(Duration::from_secs(5400)));
//!
//! let took = Duration::new(5_025, 600_000_000);
//! assert_eq!(Format::new().max_units(2).display(took).to_string(), "1h 23m");
//! # }
//! ```
//!
//! # Features
//!
//! * `std` (default): timestamps and `Timestamp`. Without it the crate is
//!   `no_std`, needs `alloc`, and covers durations only.
//! * `serde`: the `awhile::serde` module for `#[serde(with = "awhile::serde")]`,
//!   `awhile::serde::extended`, and `Serialize` and `Deserialize` for
//!   [`Duration`] and `Timestamp`.
//! * `mu`: format microseconds as `µs` instead of `us`.

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(missing_debug_implementations, unreachable_pub)]

extern crate alloc;

mod compat;
pub mod duration;
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub mod serde;
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub mod timestamp;
mod wrapper;

pub use crate::compat::duration::{
    format_duration, parse_duration, Error as DurationError, FormattedDuration,
};
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub use crate::compat::timestamp::{
    format_rfc3339, format_rfc3339_micros, format_rfc3339_millis, format_rfc3339_nanos,
    format_rfc3339_seconds, parse_rfc3339, parse_rfc3339_weak, Error as TimestampError,
    Rfc3339Timestamp,
};
pub use crate::wrapper::Duration;
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub use crate::wrapper::Timestamp;

// Compile and run the examples in the README and API reference.
#[cfg(all(doctest, feature = "std", feature = "serde"))]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../docs/API.md")]
struct DocExamples;

/// Version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
