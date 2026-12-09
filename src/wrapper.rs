//! Newtypes with `FromStr` and `Display`, for argument parsers and config types.

use core::fmt;
use core::ops::Deref;
use core::str::FromStr;
use core::time::Duration as StdDuration;
#[cfg(feature = "std")]
use std::time::SystemTime;

use crate::compat::duration::{self, format_duration, parse_duration};
#[cfg(feature = "std")]
use crate::compat::timestamp::{self, format_rfc3339, parse_rfc3339_weak};

/// A [`core::time::Duration`] that parses with [`parse_duration`] and displays
/// with [`format_duration`].
///
/// ```
/// use std::time::Duration;
///
/// let parsed: awhile::Duration = "12h 5min 2ns".parse().unwrap();
/// assert_eq!(Duration::from(parsed), Duration::new(12 * 3600 + 5 * 60, 2));
/// assert_eq!(parsed.to_string(), "12h 5m 2ns");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Duration(StdDuration);

impl Duration {
    /// Wraps a standard duration. Usable in `const` items.
    ///
    /// ```
    /// const TIMEOUT: awhile::Duration =
    ///     awhile::Duration::new(std::time::Duration::from_secs(60));
    /// assert_eq!(TIMEOUT.as_secs(), 60);
    /// ```
    pub const fn new(value: StdDuration) -> Self {
        Self(value)
    }
}

impl AsRef<StdDuration> for Duration {
    fn as_ref(&self) -> &StdDuration {
        &self.0
    }
}

impl Deref for Duration {
    type Target = StdDuration;
    fn deref(&self) -> &StdDuration {
        &self.0
    }
}

impl From<Duration> for StdDuration {
    fn from(value: Duration) -> Self {
        value.0
    }
}

impl From<StdDuration> for Duration {
    fn from(value: StdDuration) -> Self {
        Self(value)
    }
}

impl FromStr for Duration {
    type Err = duration::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_duration(s).map(Self)
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        format_duration(self.0).fmt(f)
    }
}

/// A [`SystemTime`] that parses with [`parse_rfc3339_weak`] and displays with
/// [`format_rfc3339`].
///
/// A time before 1970 or after the year 9999 displays as `out-of-range`, which
/// does not parse. Use [`timestamp::Format`](crate::timestamp::Format) when that
/// can happen: it returns an error instead of text.
///
/// ```
/// let parsed: awhile::Timestamp = "2018-02-16 00:31:37".parse().unwrap();
/// assert_eq!(parsed.to_string(), "2018-02-16T00:31:37Z");
/// ```
#[cfg(feature = "std")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(SystemTime);

#[cfg(feature = "std")]
impl Timestamp {
    /// Wraps a [`SystemTime`]. Usable in `const` items.
    ///
    /// ```
    /// const EPOCH: awhile::Timestamp = awhile::Timestamp::new(std::time::UNIX_EPOCH);
    /// assert_eq!(EPOCH.to_string(), "1970-01-01T00:00:00Z");
    /// ```
    pub const fn new(value: SystemTime) -> Self {
        Self(value)
    }
}

#[cfg(feature = "std")]
impl AsRef<SystemTime> for Timestamp {
    fn as_ref(&self) -> &SystemTime {
        &self.0
    }
}

#[cfg(feature = "std")]
impl Deref for Timestamp {
    type Target = SystemTime;
    fn deref(&self) -> &SystemTime {
        &self.0
    }
}

#[cfg(feature = "std")]
impl From<Timestamp> for SystemTime {
    fn from(value: Timestamp) -> Self {
        value.0
    }
}

#[cfg(feature = "std")]
impl From<SystemTime> for Timestamp {
    fn from(value: SystemTime) -> Self {
        Self(value)
    }
}

#[cfg(feature = "std")]
impl FromStr for Timestamp {
    type Err = timestamp::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_rfc3339_weak(s).map(Self)
    }
}

#[cfg(feature = "std")]
impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        format_rfc3339(self.0).fmt(f)
    }
}
