//! The humantime-compatible functions. They are re-exported at the crate root.

pub(crate) mod duration;
#[cfg(feature = "std")]
pub(crate) mod timestamp;
