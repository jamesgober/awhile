//! Serde support, a replacement for the `humantime-serde` crate.
//!
//! Works for `Duration` and `Option<Duration>`, and with the `std` feature for
//! `SystemTime` and `Option<SystemTime>`.
//!
//! ```
//! # #[cfg(feature = "std")] {
//! use std::time::{Duration, SystemTime};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Serialize, Deserialize)]
//! struct Config {
//!     #[serde(with = "awhile::serde")]
//!     timeout: Duration,
//!     #[serde(default, with = "awhile::serde")]
//!     retry: Option<Duration>,
//!     #[serde(default, with = "awhile::serde")]
//!     since: Option<SystemTime>,
//! }
//!
//! let config: Config = serde_json::from_str(r#"{"timeout": "1m 30s"}"#).unwrap();
//! assert_eq!(config.timeout, Duration::from_secs(90));
//! assert_eq!(config.retry, None);
//! # }
//! ```
//!
//! Inside other types, use the [`Serde`] wrapper:
//!
//! ```
//! use std::time::Duration;
//! use awhile::serde::Serde;
//!
//! let waits: Vec<Serde<Duration>> = serde_json::from_str(r#"["1s", "2s"]"#).unwrap();
//! assert_eq!(*waits[1], Duration::from_secs(2));
//! ```

use ::serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use core::fmt;
use core::marker::PhantomData;
use core::ops::{Deref, DerefMut};
use core::time::Duration;
#[cfg(feature = "std")]
use std::time::SystemTime;

/// Deserializes a value written as text.
///
/// # Errors
///
/// The deserializer's error if the value is not a string in the expected form.
pub fn deserialize<'de, T, D>(d: D) -> Result<T, D::Error>
where
    Serde<T>: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Serde::deserialize(d).map(Serde::into_inner)
}

/// Serializes a value as text.
///
/// # Errors
///
/// The serializer's error, or an error for a `SystemTime` before 1970 or after
/// the year 9999.
pub fn serialize<T, S>(value: &T, s: S) -> Result<S::Ok, S::Error>
where
    for<'a> Serde<&'a T>: Serialize,
    S: Serializer,
{
    Serde::from(value).serialize(s)
}

/// The same as the parent functions, typed for an `Option` field. Mirrors
/// `humantime_serde::option`. Plain `awhile::serde` handles options too.
pub mod option {
    use super::Serde;
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// Serializes an optional value as text or null.
    ///
    /// # Errors
    ///
    /// As for [`serialize`](super::serialize).
    pub fn serialize<T, S>(value: &Option<T>, s: S) -> Result<S::Ok, S::Error>
    where
        for<'a> Serde<&'a T>: Serialize,
        S: Serializer,
    {
        value.as_ref().map(Serde::from).serialize(s)
    }

    /// Deserializes text or null.
    ///
    /// # Errors
    ///
    /// As for [`deserialize`](super::deserialize).
    pub fn deserialize<'de, T, D>(d: D) -> Result<Option<T>, D::Error>
    where
        Serde<T>: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let value = Option::<Serde<T>>::deserialize(d)?;
        Ok(value.map(Serde::into_inner))
    }
}

/// A wrapper that makes `Serialize` and `Deserialize` use the text form.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Serde<T>(T);

impl<T> Serde<T> {
    /// Returns the wrapped value.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T: fmt::Debug> fmt::Debug for Serde<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T> Deref for Serde<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Serde<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> From<T> for Serde<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

/// The two types that have a text form. Private, so it can change freely.
trait Text: Sized {
    const EXPECTING: &'static str;
    type Error: fmt::Display;
    fn parse(s: &str) -> Result<Self, Self::Error>;
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
}

impl Text for Duration {
    const EXPECTING: &'static str = "a duration";
    type Error = crate::DurationError;

    fn parse(s: &str) -> Result<Self, Self::Error> {
        crate::parse_duration(s)
    }

    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&crate::format_duration(*self))
    }
}

#[cfg(feature = "std")]
impl Text for SystemTime {
    const EXPECTING: &'static str = "a timestamp";
    type Error = crate::TimestampError;

    fn parse(s: &str) -> Result<Self, Self::Error> {
        crate::parse_rfc3339_weak(s)
    }

    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let text = crate::format_rfc3339(*self);
        if !text.is_representable() {
            return Err(::serde::ser::Error::custom(
                "time is before 1970 or after the year 9999",
            ));
        }
        s.collect_str(&text)
    }
}

/// "a duration (unknown time unit ...)"
struct Reason<'a, E>(&'static str, &'a E);

impl<E: fmt::Display> de::Expected for Reason<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.0, self.1)
    }
}

struct TextVisitor<T>(PhantomData<T>);

impl<T: Text> de::Visitor<'_> for TextVisitor<T> {
    type Value = T;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(T::EXPECTING)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<T, E> {
        T::parse(v).map_err(|e| E::invalid_value(de::Unexpected::Str(v), &Reason(T::EXPECTING, &e)))
    }
}

// `Option<T>` and `&T` never implement `Text`, so these impls do not overlap.
macro_rules! impls {
    ($ty:ty) => {
        impl<'de> Deserialize<'de> for Serde<$ty> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                d.deserialize_str(TextVisitor(PhantomData)).map(Serde)
            }
        }

        impl<'de> Deserialize<'de> for Serde<Option<$ty>> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let value = Option::<Serde<$ty>>::deserialize(d)?;
                Ok(Serde(value.map(Serde::into_inner)))
            }
        }

        impl Serialize for Serde<$ty> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                Text::write(&self.0, s)
            }
        }

        impl Serialize for Serde<&$ty> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                Text::write(self.0, s)
            }
        }

        impl Serialize for Serde<Option<$ty>> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                Serde(&self.0).serialize(s)
            }
        }

        impl Serialize for Serde<&Option<$ty>> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                match self.0 {
                    Some(value) => s.serialize_some(&Serde(value)),
                    None => s.serialize_none(),
                }
            }
        }
    };
}

impls!(Duration);
#[cfg(feature = "std")]
impls!(SystemTime);
