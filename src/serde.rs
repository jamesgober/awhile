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
//!
//! [`awhile::Duration`](crate::Duration) and [`awhile::Timestamp`](crate::Timestamp)
//! implement `Serialize` and `Deserialize` themselves, in the same text form, so a
//! field of those types needs no attribute.
//!
//! The text read here is exactly what [`parse_duration`](crate::parse_duration)
//! and [`parse_rfc3339_weak`](crate::parse_rfc3339_weak) read, which is what
//! `humantime-serde` reads. The [`extended`] module reads more: ISO 8601, clock
//! and long forms for durations, and real offsets for timestamps.

use ::serde::{de, Deserialize, Deserializer, Serialize, Serializer};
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

macro_rules! wrapper {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name<T>(T);

        impl<T> $name<T> {
            /// Returns the wrapped value.
            pub fn into_inner(self) -> T {
                self.0
            }
        }

        impl<T: fmt::Debug> fmt::Debug for $name<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl<T> Deref for $name<T> {
            type Target = T;
            fn deref(&self) -> &T {
                &self.0
            }
        }

        impl<T> DerefMut for $name<T> {
            fn deref_mut(&mut self) -> &mut T {
                &mut self.0
            }
        }

        impl<T> From<T> for $name<T> {
            fn from(value: T) -> Self {
                Self(value)
            }
        }
    };
}

wrapper! {
    /// A wrapper that makes `Serialize` and `Deserialize` use the text form.
    Serde
}

/// The grammar the root functions read.
struct Root;
/// The grammar of the [`extended`] module.
struct Full;

/// The two types that have a text form, in each grammar. Private, so it can
/// change freely.
trait Text<K>: Sized {
    const EXPECTING: &'static str;
    type Error: fmt::Display;
    fn parse(s: &str) -> Result<Self, Self::Error>;
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
}

fn write_duration<S: Serializer>(value: &Duration, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(&crate::format_duration(*value))
}

impl Text<Root> for Duration {
    const EXPECTING: &'static str = "a duration";
    type Error = crate::DurationError;

    fn parse(s: &str) -> Result<Self, Self::Error> {
        crate::parse_duration(s)
    }

    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        write_duration(self, s)
    }
}

impl Text<Full> for Duration {
    const EXPECTING: &'static str = "a duration";
    type Error = crate::DurationError;

    fn parse(s: &str) -> Result<Self, Self::Error> {
        crate::duration::parse(s)
    }

    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        write_duration(self, s)
    }
}

#[cfg(feature = "std")]
impl Text<Root> for SystemTime {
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

#[cfg(feature = "std")]
impl Text<Full> for SystemTime {
    const EXPECTING: &'static str = "a timestamp";
    type Error = crate::TimestampError;

    fn parse(s: &str) -> Result<Self, Self::Error> {
        crate::timestamp::parse(s)
    }

    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match crate::timestamp::Format::new().display(*self) {
            Ok(text) => s.collect_str(&text),
            Err(_) => Err(::serde::ser::Error::custom(
                "time is before the year 0 or after the year 9999",
            )),
        }
    }
}

/// "a duration (unknown time unit ...)"
struct Reason<'a, E>(&'static str, &'a E);

impl<E: fmt::Display> de::Expected for Reason<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.0, self.1)
    }
}

struct TextVisitor<T, K>(PhantomData<(T, K)>);

impl<T: Text<K>, K> de::Visitor<'_> for TextVisitor<T, K> {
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
    ($wrapper:ident, $kind:ty, $ty:ty) => {
        impl<'de> Deserialize<'de> for $wrapper<$ty> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                d.deserialize_str(TextVisitor::<$ty, $kind>(PhantomData))
                    .map($wrapper)
            }
        }

        impl<'de> Deserialize<'de> for $wrapper<Option<$ty>> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let value = Option::<$wrapper<$ty>>::deserialize(d)?;
                Ok($wrapper(value.map($wrapper::into_inner)))
            }
        }

        impl Serialize for $wrapper<$ty> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                <$ty as Text<$kind>>::write(&self.0, s)
            }
        }

        impl Serialize for $wrapper<&$ty> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                <$ty as Text<$kind>>::write(self.0, s)
            }
        }

        impl Serialize for $wrapper<Option<$ty>> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                $wrapper(&self.0).serialize(s)
            }
        }

        impl Serialize for $wrapper<&Option<$ty>> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                match self.0 {
                    Some(value) => s.serialize_some(&$wrapper(value)),
                    None => s.serialize_none(),
                }
            }
        }
    };
}

impls!(Serde, Root, Duration);
#[cfg(feature = "std")]
impls!(Serde, Root, SystemTime);

// The wrapper types serialize as their text, with no attribute.
impl Serialize for crate::Duration {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        <Duration as Text<Root>>::write(self, s)
    }
}

impl<'de> Deserialize<'de> for crate::Duration {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Serde::<Duration>::deserialize(d)?;
        Ok(Self::from(value.into_inner()))
    }
}

#[cfg(feature = "std")]
impl Serialize for crate::Timestamp {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        <SystemTime as Text<Root>>::write(self, s)
    }
}

#[cfg(feature = "std")]
impl<'de> Deserialize<'de> for crate::Timestamp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Serde::<SystemTime>::deserialize(d)?;
        Ok(Self::from(value.into_inner()))
    }
}

/// Reads more than the plain module does. For fields in new config formats.
///
/// A field is written the same way as with the plain module, and read with
/// [`awhile::duration::parse`](crate::duration::parse) and, for timestamps,
/// [`awhile::timestamp::parse`](crate::timestamp::parse). Everything the plain
/// module reads is read here too, apart from the cases where the full parsers
/// are stricter (`1 2h` is an error, and a timestamp needs its zone).
///
/// ```
/// # #[cfg(feature = "std")] {
/// use std::time::{Duration, SystemTime};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Job {
///     #[serde(with = "awhile::serde::extended")]
///     every: Duration,
///     #[serde(default, with = "awhile::serde::extended::option")]
///     starts: Option<SystemTime>,
/// }
///
/// let job: Job = serde_json::from_str(
///     r#"{"every": "PT1H30M", "starts": "2018-02-14T05:58:07+05:30"}"#,
/// ).unwrap();
/// assert_eq!(job.every, Duration::from_secs(5400));
/// assert!(job.starts.is_some());
/// # }
/// ```
pub mod extended {
    use super::{Deref, DerefMut, Text};
    use super::{Duration, Full, PhantomData, TextVisitor};
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer};
    use core::fmt;
    #[cfg(feature = "std")]
    use std::time::SystemTime;

    wrapper! {
        /// A wrapper that makes `Serialize` and `Deserialize` use the text form,
        /// reading the full grammar.
        Serde
    }

    /// Deserializes a value written as text, in the full grammar.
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

    /// Serializes a value as text. The text is the same as the plain module's.
    ///
    /// # Errors
    ///
    /// The serializer's error, or an error for a `SystemTime` before the year 0
    /// or after the year 9999.
    pub fn serialize<T, S>(value: &T, s: S) -> Result<S::Ok, S::Error>
    where
        for<'a> Serde<&'a T>: Serialize,
        S: Serializer,
    {
        Serde::from(value).serialize(s)
    }

    /// The same as the parent functions, typed for an `Option` field.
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

    impls!(Serde, Full, Duration);
    #[cfg(feature = "std")]
    impls!(Serde, Full, SystemTime);
}
